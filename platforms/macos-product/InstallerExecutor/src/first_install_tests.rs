use super::*;
use radishlex_ime_product_install::InstallFailureCode;

fn begin(fixture: &mut Fixture) -> AuthorizedInstallerIntent {
    let situation = InstallerProductSituation::NotInstalled;
    let action = fixture.authorize(situation, InstallerAction::BeginFirstInstall);
    fixture.execute(action, &mut NoUpgradeExecution).unwrap();
    fixture.authorize(situation, InstallerAction::ConfirmQuiescence)
}

fn replace_receipt(path: &Path, saved: &Path) {
    // Keep both objects alive so the original inode cannot be recycled.
    fs::rename(path, saved).unwrap();
    fs::copy(saved, path).unwrap();
    assert_ne!(
        fs::metadata(saved).unwrap().ino(),
        fs::metadata(path).unwrap().ino()
    );
    assert_eq!(fs::read(saved).unwrap(), fs::read(path).unwrap());
}

struct ReturningPreflight<F>(F);
impl<F: FnMut()> InstallerPreflightPort for ReturningPreflight<F> {
    fn inspect_preflight(
        &mut self,
        _: &ProductArtifactIdentity,
    ) -> Result<InstallerPreflightEvidence, InstallerExecutionError> {
        (self.0)();
        InstallerPreflightEvidence::new(u64::MAX)
    }
}

fn run_with_callback(
    fixture: &mut Fixture,
    intent: AuthorizedInstallerIntent,
    callback: impl FnMut(),
) -> Result<InstallerExecutionSummary, InstallerExecutionError> {
    execute_authorized_intent(
        intent,
        &fixture.store,
        &mut fixture.programs,
        &mut ReturningPreflight(callback),
        &mut fixture.operation_ids,
        &mut NoUpgradeExecution,
    )
}

#[test]
fn first_install_binds_identical_receipt_bytes_before_lock_and_after_each_preflight() {
    for when in 0..=2 {
        let mut fixture = Fixture::new(product("1.0.0", 1, 0));
        let intent = begin(&mut fixture);
        let receipt = fixture.data_root.join(".radishlex-install-v1/receipt.json");
        let saved = fixture.root.join("saved-receipt");
        let id = fixture.receipt().operation_id().to_owned();
        if when == 0 {
            replace_receipt(&receipt, &saved);
        }
        let mut calls = 0;
        let result = run_with_callback(&mut fixture, intent, || {
            calls += 1;
            if calls == when {
                replace_receipt(&receipt, &saved);
            }
        });
        assert!(result.is_err(), "accepted receipt replacement at {when}");
        assert_eq!(calls, when);
        let current = fixture.receipt();
        assert_eq!(current.operation_id(), id);
        assert_eq!(
            current.state(),
            if when == 2 {
                InstallState::Quiesced
            } else {
                InstallState::Prepared
            }
        );
        assert!(current.artifacts().is_empty());
        for parent in [
            &fixture.programs.manager_parent,
            &fixture.programs.input_method_parent,
        ] {
            assert!(fs::read_dir(parent).unwrap().next().is_none());
        }
    }
}

#[test]
fn first_install_confirmation_rejects_repacked_payload_and_preserves_prepared() {
    let mut fixture = Fixture::new(product("1.0.0", 1, 0));
    let intent = begin(&mut fixture);
    let original = fixture.receipt();
    let calls = fixture.preflight.calls;
    fixture.programs.target_product = product("1.0.0", 1, 1);
    assert!(fixture.execute(intent, &mut NoUpgradeExecution).is_err());
    assert_eq!(fixture.receipt(), original);
    assert_eq!(fixture.preflight.calls, calls);
}

#[test]
fn first_install_preflight_cannot_introduce_a_program_target_or_data() {
    for name in ["existing-data", "Manager", "InputMethod"] {
        let mut fixture = Fixture::new(product("1.0.0", 1, 0));
        let intent = fixture.authorize(
            InstallerProductSituation::NotInstalled,
            InstallerAction::BeginFirstInstall,
        );
        let intruder = match name {
            "Manager" => fixture.programs.target_path(ProgramComponent::Manager),
            "InputMethod" => fixture.programs.target_path(ProgramComponent::InputMethod),
            _ => fixture.data_root.join(name),
        };
        let result = run_with_callback(&mut fixture, intent, || {
            fs::write(&intruder, b"retained").unwrap()
        });
        assert!(result.is_err(), "accepted {name}");
        assert_eq!(fs::read(&intruder).unwrap(), b"retained");
        assert!(fixture.store.load().unwrap().is_none());
    }
}

#[test]
fn first_install_retry_requires_the_aborted_receipt_and_chains_a_new_operation() {
    let mut fixture = Fixture::new(product("1.0.0", 1, 0));
    begin(&mut fixture);
    let mut previous = fixture.receipt();
    previous
        .abort_preserved(InstallFailureCode::InsufficientSpace)
        .unwrap();
    let guard = fixture.store.acquire_guard().unwrap();
    fixture.store.persist(&guard, &previous).unwrap();
    drop(guard);
    let retry = fixture.authorize(
        InstallerProductSituation::NotInstalled,
        InstallerAction::RetryOperation,
    );
    fixture.execute(retry, &mut NoUpgradeExecution).unwrap();
    let retried = fixture.receipt();
    assert_eq!(retried.state(), InstallState::Prepared);
    assert_eq!(
        retried.previous_operation_id(),
        Some(previous.operation_id())
    );
    assert_ne!(retried.operation_id(), previous.operation_id());
}

#[test]
fn first_install_after_completed_removal_keeps_the_existing_data_root() {
    let mut fixture = Fixture::new(product("1.0.0", 1, 0));
    fixture.begin_and_confirm(
        InstallerProductSituation::NotInstalled,
        InstallerAction::BeginFirstInstall,
    );
    let marker = fixture.data_root.join("retained");
    fs::write(&marker, b"synthetic opaque content").unwrap();
    let identity = fs::metadata(&marker).unwrap().ino();
    fixture.begin_and_confirm(
        InstallerProductSituation::MatchingReleaseInstalled,
        InstallerAction::RemovePrograms,
    );
    let removed = fixture.receipt();
    let ids = fixture.operation_ids.ids.clone();
    let calls = fixture.preflight.calls;
    for foreign in [product("1.0.0", 1, 1), product("2.0.0", 2, 1)] {
        fixture.programs.target_product = foreign;
        let intent = fixture.authorize(
            InstallerProductSituation::NotInstalled,
            InstallerAction::BeginFirstInstall,
        );
        assert_eq!(
            fixture.execute(intent, &mut NoUpgradeExecution),
            Err(InstallerExecutionError::InvalidIntent)
        );
        assert_eq!(fixture.receipt(), removed);
        assert_eq!(fixture.preflight.calls, calls);
        assert_eq!(fixture.operation_ids.ids, ids);
    }
    fixture.programs.target_product = removed.source_product().unwrap().clone();
    let result = fixture.begin_and_confirm(
        InstallerProductSituation::NotInstalled,
        InstallerAction::BeginFirstInstall,
    );
    assert_eq!(result.state(), InstallState::Completed);
    assert_eq!(
        fixture.receipt().previous_operation_id(),
        Some(removed.operation_id())
    );
    assert_eq!(fs::metadata(&marker).unwrap().ino(), identity);
    assert_eq!(fs::read(&marker).unwrap(), b"synthetic opaque content");
}

#[test]
fn reinstall_rechecks_the_retained_receipt_and_slots_after_operation_id_generation() {
    const NEW: &str = "22222222222222222222222222222222";
    struct Occupy(PathBuf);
    impl InstallerOperationIdSource for Occupy {
        fn next_operation_id(&mut self) -> Result<String, InstallerExecutionError> {
            fs::write(&self.0, b"competing material").unwrap();
            Ok(NEW.to_owned())
        }
    }
    let mut f = Fixture::new(product("1.0.0", 1, 0));
    f.begin_and_confirm(
        InstallerProductSituation::NotInstalled,
        InstallerAction::BeginFirstInstall,
    );
    f.begin_and_confirm(
        InstallerProductSituation::MatchingReleaseInstalled,
        InstallerAction::RemovePrograms,
    );
    let previous = f.receipt();
    let path = f.data_root.join(".radishlex-install-v1/receipt.json");
    let identity = fs::metadata(&path).unwrap().ino();
    for (index, parent) in [
        f.programs.manager_parent.clone(),
        f.programs.input_method_parent.clone(),
    ]
    .into_iter()
    .enumerate()
    {
        let slot = parent.join(format!(".radishlex-install-{NEW}"));
        let intent = f.authorize(
            InstallerProductSituation::NotInstalled,
            InstallerAction::BeginFirstInstall,
        );
        let result = execute_authorized_intent(
            intent,
            &f.store,
            &mut f.programs,
            &mut f.preflight,
            &mut Occupy(slot.clone()),
            &mut NoUpgradeExecution,
        );
        assert!(result.is_err());
        assert_eq!(f.receipt(), previous);
        assert_eq!(fs::metadata(&path).unwrap().ino(), identity);
        assert_eq!(fs::read(&slot).unwrap(), b"competing material");
        fs::rename(slot, f.root.join(format!("retained-{index}"))).unwrap();
    }
    let intent = f.authorize(
        InstallerProductSituation::NotInstalled,
        InstallerAction::BeginFirstInstall,
    );
    let pending = f
        .data_root
        .join(".radishlex-upgrade-v1/preparation-cancellation.json");
    let result = run_with_callback(&mut f, intent, || {
        create_directory(pending.parent().unwrap(), 0o700);
        fs::write(&pending, b"{}\n").unwrap();
        fs::set_permissions(&pending, fs::Permissions::from_mode(0o600)).unwrap();
    });
    assert!(result.is_err());
    assert_eq!(f.receipt(), previous);
    assert_eq!(fs::metadata(path).unwrap().ino(), identity);
    assert_eq!(fs::read(pending).unwrap(), b"{}\n");
}

#[test]
fn reloaded_empty_store_cannot_reuse_a_missing_root_authorization() {
    let mut f = Fixture::new(product("1.0.0", 1, 0));
    let begin = f.authorize(
        InstallerProductSituation::NotInstalled,
        InstallerAction::BeginFirstInstall,
    );
    f.store = InstallReceiptStore::open_existing(
        radishlex_ime_product_install::VerifiedInstallRoot::verify(&f.data_root, f.owner_id)
            .unwrap(),
    )
    .unwrap();
    let before = f.operation_ids.ids.clone();
    assert!(f.execute(begin, &mut NoUpgradeExecution).is_err());
    assert_eq!(f.preflight.calls, 0);
    assert_eq!(f.operation_ids.ids, before);
    assert!(f.store.load().unwrap().is_none());
}
