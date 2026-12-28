//! Metadata-only legacy v1 cases. The fixture never creates a database.
use super::*;
use radishlex_ime_product_upgrade::{UpgradeFilesystemErrorCode, VerifiedDataRoot};

fn installed() -> Fixture {
    let mut f = Fixture::new(product("1.0.0", 1, 0));
    f.begin_and_confirm(
        InstallerProductSituation::NotInstalled,
        InstallerAction::BeginFirstInstall,
    );
    f.programs.target_product = product("2.0.0", 2, 1);
    f
}

fn planned(f: &Fixture) -> InstallReceipt {
    let installed = f.receipt();
    InstallReceipt::new(
        "abcdef0123456789abcdef0123456789",
        Some(installed.operation_id().to_owned()),
        InstallOperationKind::Upgrade,
        f.store.root_identity().clone(),
        installed.installed_product().cloned(),
        Some(f.programs.target_product.clone()),
    )
    .unwrap()
}

fn prepared(f: &Fixture) -> (InstallReceipt, UpgradeReceiptStore) {
    let outer = planned(f);
    let g = f.store.acquire_guard().unwrap();
    f.store.persist(&g, &outer).unwrap();
    let store =
        UpgradeReceiptStore::open(VerifiedDataRoot::verify(&f.data_root, f.owner_id).unwrap())
            .unwrap();
    let inner = UpgradeReceipt::new(
        outer.operation_id(),
        None,
        UpgradeProductRelease::new("1.0.0", 1).unwrap(),
        UpgradeProductRelease::new("2.0.0", 2).unwrap(),
        None,
        UserDb::supported_schema_version(),
        vec![store.data_root_identity().clone()],
    )
    .unwrap();
    store
        .persist(&store.acquire_guard().unwrap(), &inner)
        .unwrap();
    (outer, store)
}

#[test]
fn detached_outer_and_foreign_root_never_create_inner_state() {
    let mut f = installed();
    let foreign = installed();
    let outer = planned(&f);
    let original = f.receipt();
    for other in [&f, &foreign] {
        assert!(bootstrap_upgrade_receipt(&outer, &other.data_root, other.owner_id).is_err());
        assert!(!other.data_root.join(".radishlex-upgrade-v1").exists());
    }
    let intent = f.authorize(
        InstallerProductSituation::OlderReleaseInstalled,
        InstallerAction::BeginUpgrade,
    );
    assert_eq!(
        execute_authorized_intent_with_upgrade_bootstrap(
            intent,
            &f.store,
            &foreign.data_root,
            foreign.owner_id,
            &mut f.programs,
            &mut f.preflight,
            &mut f.operation_ids,
            &mut TestUpgradePort,
        ),
        Err(InstallerExecutionError::InvalidIntent)
    );
    assert_eq!(
        f.execute(intent, &mut NoUpgradeExecution),
        Err(InstallerExecutionError::UpgradeContextRequired)
    );
    assert_eq!(f.receipt(), original);
    assert!(!foreign.data_root.join(".radishlex-upgrade-v1").exists());
}

#[test]
fn independent_bootstrap_reloads_current_outer_under_both_guards() {
    let f = installed();
    let (outer, store) = prepared(&f);
    let reload = || bootstrap_upgrade_receipt(&outer, &f.data_root, f.owner_id);
    let g = f.store.acquire_guard().unwrap();
    assert!(reload().is_err());
    drop(g);
    let g = store.acquire_guard().unwrap();
    assert!(reload().is_err());
    drop(g);
    assert_eq!(
        reload().unwrap().receipt().operation_id(),
        outer.operation_id()
    );
    assert_eq!(f.receipt(), outer);
    assert!(!f.data_root.join("userdb.sqlite3").exists());
}

struct ObserveGuards<'a> {
    outer: &'a InstallReceiptStore,
    data: &'a UpgradeReceiptStore,
    calls: usize,
    replace: bool,
}

impl InstallerPreflightPort for ObserveGuards<'_> {
    fn inspect_preflight(
        &mut self,
        _: &ProductArtifactIdentity,
    ) -> Result<InstallerPreflightEvidence, InstallerExecutionError> {
        self.calls += 1;
        assert_eq!(
            self.outer.acquire_guard().unwrap_err().code(),
            InstallFilesystemErrorCode::OperationAlreadyActive
        );
        assert_eq!(
            self.data.acquire_guard().unwrap_err().code(),
            UpgradeFilesystemErrorCode::OperationAlreadyActive
        );
        if self.replace {
            let root = self.outer.data_root_path();
            let state = root.join(".radishlex-upgrade-v1");
            fs::rename(&state, root.join("saved-inner")).unwrap();
            create_directory(&state, 0o700);
        } else if self.calls == 2 {
            return Err(InstallerExecutionError::PreflightNotProven);
        }
        InstallerPreflightEvidence::new(1)
    }
}

#[test]
fn legacy_resume_holds_both_guards_through_preflight_and_rechecks_before_writing() {
    for replace in [false, true] {
        let mut f = installed();
        let (outer, store) = prepared(&f);
        let intent = f.authorize(
            InstallerProductSituation::OlderReleaseInstalled,
            InstallerAction::ConfirmQuiescence,
        );
        let mut observer = ObserveGuards {
            outer: &f.store,
            data: &store,
            calls: 0,
            replace,
        };
        let result = execute_authorized_intent_with_upgrade_bootstrap(
            intent,
            &f.store,
            &f.data_root,
            f.owner_id,
            &mut f.programs,
            &mut observer,
            &mut f.operation_ids,
            &mut TestUpgradePort,
        );
        if replace {
            assert_eq!(observer.calls, 1);
            assert_eq!(
                result,
                Err(InstallerExecutionError::UpgradeFilesystem(
                    UpgradeFilesystemErrorCode::IdentityChanged
                ))
            );
            assert_eq!(f.receipt(), outer);
        } else {
            assert_eq!(observer.calls, 2);
            assert_eq!(result, Err(InstallerExecutionError::PreflightNotProven));
            assert_eq!(f.receipt().state(), InstallState::Quiesced);
            // A progressed outer can never recreate missing inner authority.
            fs::rename(
                f.data_root.join(".radishlex-upgrade-v1"),
                f.root.join("held"),
            )
            .unwrap();
            assert!(bootstrap_upgrade_receipt(&f.receipt(), &f.data_root, f.owner_id).is_err());
            assert!(!f.data_root.join(".radishlex-upgrade-v1").exists());
        }
        assert!(!f.data_root.join("userdb.sqlite3").exists());
    }
}

#[test]
fn legacy_begin_refuses_occupied_data_before_replacing_outer() {
    let mut f = installed();
    let previous = f.receipt();
    let intent = f.authorize(
        InstallerProductSituation::OlderReleaseInstalled,
        InstallerAction::BeginUpgrade,
    );
    let store =
        UpgradeReceiptStore::open(VerifiedDataRoot::verify(&f.data_root, f.owner_id).unwrap())
            .unwrap();
    let inner = UpgradeReceipt::new(
        "abcdef0123456789abcdef0123456789",
        None,
        UpgradeProductRelease::new("1.0.0", 1).unwrap(),
        UpgradeProductRelease::new("2.0.0", 2).unwrap(),
        None,
        UserDb::supported_schema_version(),
        vec![store.data_root_identity().clone()],
    )
    .unwrap();
    let guard = store.acquire_guard().unwrap();
    store.persist(&guard, &inner).unwrap();
    assert!(f
        .execute_with_upgrade_bootstrap(intent, &mut TestUpgradePort)
        .is_err());
    assert_eq!(f.receipt(), previous);
    drop(guard);
    assert!(f
        .execute_with_upgrade_bootstrap(intent, &mut TestUpgradePort)
        .is_err());
    assert_eq!(f.receipt(), previous);
    assert_eq!(store.load().unwrap(), Some(inner));
    assert!(!f.data_root.join("userdb.sqlite3").exists());
}
