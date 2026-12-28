use super::*;
use radishlex_ime_product_install::{
    preserve_program_source_with_faults, InstallFailureCode, ProgramSwitchAction,
    ProgramSwitchBoundary, ProgramSwitchFaultInjector, ProgramSwitchFaultPoint,
};
use std::collections::BTreeMap;

const ACTIONS: [InstallerAction; 2] = [
    InstallerAction::BeginRepair,
    InstallerAction::RemovePrograms,
];
const MATCHING: InstallerProductSituation = InstallerProductSituation::MatchingReleaseInstalled;
const RECEIPT: &str = ".radishlex-install-v1/receipt.json";

fn installed() -> Fixture {
    let mut f = Fixture::new(product("1.0.0", 1, 0));
    f.begin_and_confirm(
        InstallerProductSituation::NotInstalled,
        InstallerAction::BeginFirstInstall,
    );
    f
}

fn prepared(action: InstallerAction) -> Fixture {
    let mut f = installed();
    let intent = f.authorize(MATCHING, action);
    f.execute(intent, &mut NoUpgradeExecution).unwrap();
    assert_eq!(f.receipt().state(), InstallState::Prepared);
    f
}

fn changed_manifest() -> ProductArtifactIdentity {
    let original = product("1.0.0", 1, 0);
    ProductArtifactIdentity::new(
        original.product_id(),
        original.release().clone(),
        hash('f'),
        original.program(ProgramComponent::Manager).clone(),
        original.program(ProgramComponent::InputMethod).clone(),
    )
    .unwrap()
}

// Include empty transaction directories, backup locations, receipt bytes and
// program markers. An identical file at a replacement inode is a change too.
type Snapshot = BTreeMap<PathBuf, (u64, u32, Vec<u8>)>;

fn snapshot(root: &Path) -> Snapshot {
    let mut entries = Snapshot::new();
    for entry in fs::read_dir(root).unwrap() {
        let path = entry.unwrap().path();
        let meta = fs::symlink_metadata(&path).unwrap();
        let bytes = if meta.is_dir() {
            entries.extend(snapshot(&path));
            Vec::new()
        } else {
            fs::read(&path).unwrap()
        };
        entries.insert(path, (meta.ino(), meta.mode(), bytes));
    }
    entries
}

fn rejected_without_writes(f: &mut Fixture, intent: AuthorizedInstallerIntent) {
    let before = snapshot(&f.root);
    assert!(f.execute(intent, &mut NoUpgradeExecution).is_err());
    assert_eq!(snapshot(&f.root), before);
}

#[test]
fn same_release_different_assembly_is_rejected_at_begin_retry_and_confirmation() {
    for action in ACTIONS {
        for replacement in [changed_manifest(), product("1.0.0", 1, 1)] {
            let mut f = installed();
            f.programs.target_product = replacement.clone();
            let begin = f.authorize(MATCHING, action);
            rejected_without_writes(&mut f, begin);

            let mut f = prepared(action);
            f.programs.target_product = replacement;
            let confirm = f.authorize(MATCHING, InstallerAction::ConfirmQuiescence);
            rejected_without_writes(&mut f, confirm);

            let mut aborted = f.receipt();
            aborted
                .abort_preserved(InstallFailureCode::InsufficientSpace)
                .unwrap();
            let guard = f.store.acquire_guard().unwrap();
            f.store.persist(&guard, &aborted).unwrap();
            drop(guard);
            let retry = f.authorize(MATCHING, InstallerAction::RetryOperation);
            rejected_without_writes(&mut f, retry);
        }
    }
}

#[test]
fn legacy_same_release_repair_is_readable_but_must_not_advance() {
    let mut f = installed();
    let installed = f.receipt();
    f.programs.target_product = changed_manifest();
    let legacy = InstallReceipt::new(
        f.operation_ids.next_operation_id().unwrap(),
        Some(installed.operation_id().to_owned()),
        InstallOperationKind::Repair,
        installed.root_identity().clone(),
        installed.installed_product().cloned(),
        Some(f.programs.target_product.clone()),
    )
    .expect("v1 same-release repair");
    fs::write(f.data_root.join(RECEIPT), legacy.encode().unwrap()).unwrap();
    assert_eq!(f.receipt(), legacy);
    let confirm = f.authorize(MATCHING, InstallerAction::ConfirmQuiescence);
    rejected_without_writes(&mut f, confirm);
}

#[test]
fn confirmation_is_bound_to_operation_and_bytes_even_at_same_inode_and_length() {
    for action in ACTIONS {
        for change_id in [true, false] {
            let mut f = prepared(action);
            let intent = f.authorize(MATCHING, InstallerAction::ConfirmQuiescence);
            let current = f.receipt();
            let mut id = current.operation_id().to_owned();
            if change_id {
                id = f.operation_ids.next_operation_id().unwrap();
            } else {
                // Both products and the active installer agree on the replacement.
                // Only the original authorization detects the changed record.
                f.programs.target_product = changed_manifest();
            }
            let replacement = InstallReceipt::new(
                id,
                current.previous_operation_id().map(str::to_owned),
                current.operation_kind(),
                current.root_identity().clone(),
                Some(f.programs.target_product.clone()),
                current
                    .target_product()
                    .map(|_| f.programs.target_product.clone()),
            )
            .unwrap();
            let path = f.data_root.join(RECEIPT);
            let before = fs::metadata(&path).unwrap();
            fs::write(&path, replacement.encode().unwrap()).unwrap();
            let after = fs::metadata(&path).unwrap();
            assert_eq!((after.ino(), after.len()), (before.ino(), before.len()));
            assert_ne!(current, replacement);
            assert_eq!(f.receipt(), replacement);
            rejected_without_writes(&mut f, intent);
        }
    }
}

struct ReplaceReceipt {
    path: PathBuf,
    inode: Option<u64>,
}

impl ReplaceReceipt {
    fn replace(&mut self) {
        assert!(self.inode.is_none());
        let copy = self.path.with_extension("replacement");
        fs::copy(&self.path, &copy).unwrap();
        self.inode = Some(fs::metadata(&copy).unwrap().ino());
        fs::rename(copy, &self.path).unwrap();
    }
}

impl InstallerPreflightPort for ReplaceReceipt {
    fn inspect_preflight(
        &mut self,
        _: &ProductArtifactIdentity,
    ) -> Result<InstallerPreflightEvidence, InstallerExecutionError> {
        self.replace();
        InstallerPreflightEvidence::new(u64::MAX)
    }
}

impl InstallerOperationIdSource for ReplaceReceipt {
    fn next_operation_id(&mut self) -> Result<String, InstallerExecutionError> {
        self.replace();
        Ok("abababababababababababababababab".into())
    }
}

#[test]
fn callbacks_cannot_replace_even_an_identical_receipt_before_first_write() {
    for action in ACTIONS {
        for at_id in [false, true] {
            let mut f = installed();
            let intent = f.authorize(MATCHING, action);
            let mut expected = snapshot(&f.root);
            let mut callback = ReplaceReceipt {
                path: f.data_root.join(RECEIPT),
                inode: None,
            };
            let result = if at_id {
                execute_authorized_intent(
                    intent,
                    &f.store,
                    &mut f.programs,
                    &mut f.preflight,
                    &mut callback,
                    &mut NoUpgradeExecution,
                )
            } else {
                execute_authorized_intent(
                    intent,
                    &f.store,
                    &mut f.programs,
                    &mut callback,
                    &mut f.operation_ids,
                    &mut NoUpgradeExecution,
                )
            };
            assert!(result.is_err());
            let replacement = callback.inode.expect("callback must have run");
            let receipt = expected.get_mut(&callback.path).unwrap();
            assert_ne!(receipt.0, replacement);
            receipt.0 = replacement;
            assert_eq!(snapshot(&f.root), expected);
        }
    }
}

struct StopAt(ProgramSwitchBoundary);

impl ProgramSwitchFaultInjector for StopAt {
    fn should_fail(&mut self, point: ProgramSwitchFaultPoint) -> bool {
        point == ProgramSwitchFaultPoint::new(ProgramSwitchAction::PreserveSource, self.0)
    }
}

#[test]
fn remove_resumes_after_each_component_move_sync_and_backup_receipt() {
    for stop in [ProgramComponent::Manager, ProgramComponent::InputMethod] {
        for boundary in [
            Some(ProgramSwitchBoundary::AfterRename),
            Some(ProgramSwitchBoundary::AfterTargetDirectorySync),
            Some(ProgramSwitchBoundary::AfterSourceDirectorySync),
            None, // Backup evidence persisted, source_preserved not yet published.
        ] {
            let mut f = prepared(InstallerAction::RemovePrograms);
            let guard = f.store.acquire_guard().unwrap();
            let (mut receipt, _) = f.store.load_guarded_with_binding(&guard).unwrap().unwrap();
            receipt.advance(InstallState::Quiesced).unwrap();
            f.store.persist(&guard, &receipt).unwrap();
            let stores =
                [ProgramComponent::Manager, ProgramComponent::InputMethod].map(|component| {
                    let store = f
                        .programs
                        .open_program_store(&f.store, &guard, component, &receipt)
                        .unwrap();
                    record_program_source(&f.store, &guard, &store, &mut receipt).unwrap();
                    let inode = fs::metadata(store.target_path()).unwrap().ino();
                    (store, inode)
                });
            for (store, _) in &stores {
                if store.component() == stop {
                    if let Some(point) = boundary {
                        let error = preserve_program_source_with_faults(
                            &f.store,
                            &guard,
                            store,
                            &mut receipt,
                            &mut StopAt(point),
                        )
                        .unwrap_err();
                        assert_eq!(error.code(), ProgramSwitchErrorCode::FaultInjected);
                    } else {
                        preserve_program_source(&f.store, &guard, store, &mut receipt).unwrap();
                    }
                    break;
                }
                preserve_program_source(&f.store, &guard, store, &mut receipt).unwrap();
            }
            drop(guard);
            assert_eq!(f.receipt().state(), InstallState::Quiesced);
            assert!(!f.programs.target_path(stop).exists());
            let resume = f.authorize(MATCHING, InstallerAction::ResumeOperation);
            let summary = f.execute(resume, &mut NoUpgradeExecution).unwrap();
            assert_eq!(summary.state(), InstallState::Completed);
            assert_eq!(f.receipt().operation_id(), receipt.operation_id());
            for (store, inode) in stores {
                assert!(!store.target_path().exists());
                assert!(!store.staged_bundle_path().exists());
                assert_eq!(
                    fs::metadata(store.source_backup_bundle_path())
                        .unwrap()
                        .ino(),
                    inode
                );
            }
        }
    }
}
