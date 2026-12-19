use std::fs::{self, DirBuilder, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::sync::atomic::{AtomicU64, Ordering};

use crate::{
    InstallArtifactEvidence, InstallArtifactSlot, InstallFailureCode, InstallOperationKind,
    InstallReceipt, InstallStartupGateDecision, InstallStartupGateErrorCode, InstallState,
    InstallStatusDecision, ProductArtifactIdentity, ProductRelease, ProgramBundleIdentity,
    ProgramComponent, ProgramFilesystemIdentity, RunningProgramIdentity, INSTALL_PRODUCT_ID,
};

use super::*;

static SEQUENCE: AtomicU64 = AtomicU64::new(1);

struct Fixture {
    container: PathBuf,
    data_root: PathBuf,
    owner_id: u32,
}

impl Fixture {
    fn new(create_root: bool) -> Self {
        let container = fs::canonicalize(std::env::temp_dir())
            .expect("temp root")
            .join(format!(
                "radishlex-install-core-{}-{}",
                std::process::id(),
                SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
        DirBuilder::new()
            .mode(0o700)
            .create(&container)
            .expect("container");
        let owner_id = fs::metadata(&container).expect("metadata").uid();
        let data_root = container.join("RadishLex");
        if create_root {
            DirBuilder::new()
                .mode(0o700)
                .create(&data_root)
                .expect("data root");
        }
        Self {
            container,
            data_root,
            owner_id,
        }
    }

    fn store(&self) -> InstallReceiptStore {
        InstallReceiptStore::create_for_first_install(&self.data_root, self.owner_id)
            .expect("receipt store")
    }
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.container);
    }
}

fn hash(byte: char) -> String {
    byte.to_string().repeat(64)
}

fn product(version: &str, build: u64, marker: u8) -> ProductArtifactIdentity {
    let hex =
        |offset: u8| char::from_digit(u32::from(marker * 5 + offset), 16).expect("hex marker");
    ProductArtifactIdentity::new(
        INSTALL_PRODUCT_ID,
        ProductRelease::new(version, build).expect("release"),
        hash(hex(0)),
        ProgramBundleIdentity::new(
            ProgramComponent::Manager,
            "org.radishlex.manager",
            hash(hex(1)),
            hash(hex(2)),
        )
        .expect("Manager"),
        ProgramBundleIdentity::new(
            ProgramComponent::InputMethod,
            "org.radishlex.inputmethod",
            hash(hex(3)),
            hash(hex(4)),
        )
        .expect("InputMethod"),
    )
    .expect("product")
}

fn running(
    product: &ProductArtifactIdentity,
    component: ProgramComponent,
) -> RunningProgramIdentity {
    RunningProgramIdentity::new(
        product.release().clone(),
        product.program(component).clone(),
    )
    .expect("running")
}

fn first_install_receipt(store: &InstallReceiptStore) -> InstallReceipt {
    InstallReceipt::new(
        "00112233445566778899aabbccddeeff",
        None,
        InstallOperationKind::FirstInstall,
        store.root_identity().clone(),
        None,
        Some(product("0.1.0", 35, 1)),
    )
    .expect("receipt")
}

#[test]
fn recovery_inspection_preserves_missing_state_and_stale_guard() {
    let fixture = Fixture::new(true);
    assert!(InstallReceiptStore::open_existing(
        VerifiedInstallRoot::verify(&fixture.data_root, fixture.owner_id).unwrap()
    )
    .is_err());
    assert!(!fixture.data_root.join(STATE_DIRECTORY_NAME).exists());
    let fixture = Fixture::new(false);
    let store = fixture.store();
    let guard = store.acquire_guard().unwrap();
    let receipt = first_install_receipt(&store);
    store.persist(&guard, &receipt).unwrap();
    assert_eq!(
        store.load_for_recovery_inspection().unwrap_err().code(),
        InstallFilesystemErrorCode::OperationAlreadyActive
    );
    drop(guard);
    let socket = store.guard_path();
    let stale = UnixListener::bind(&socket).unwrap();
    fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)).unwrap();
    drop(stale);
    let before = fs::metadata(&socket).unwrap().ino();
    assert_eq!(store.load_for_recovery_inspection().unwrap(), Some(receipt));
    assert_eq!(fs::metadata(&socket).unwrap().ino(), before);
    drop(store.acquire_guard().unwrap());
    assert!(!socket.exists());
}

#[test]
fn first_install_product_inspection_keeps_stale_socket_and_rejects_replaced_receipts() {
    for state in [InstallState::AbortedPreserved, InstallState::Completed] {
        let f = Fixture::new(false);
        let store = f.store();
        let guard = store.acquire_guard().unwrap();
        let mut receipt = first_install_receipt(&store);
        store.persist(&guard, &receipt).unwrap();
        if state == InstallState::Completed {
            complete_first_install(&store, &guard, &mut receipt);
        } else {
            receipt
                .abort_preserved(InstallFailureCode::StagingFailed)
                .unwrap();
            store.persist(&guard, &receipt).unwrap();
        }
        drop(guard);
        let status = inspect_install_status(&f.data_root, f.owner_id);
        let socket = store.guard_path();
        let listener = UnixListener::bind(&socket).unwrap();
        fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)).unwrap();
        let inode = fs::metadata(&socket).unwrap().ino();
        let active = store.load_for_product_inspection(status);
        drop(listener);
        let observed = store.load_for_product_inspection(status);
        let still_present = fs::symlink_metadata(&socket).unwrap().ino();
        let startup = inspect_install_startup_gate(
            &f.data_root,
            f.owner_id,
            &running(receipt.target_product().unwrap(), ProgramComponent::Manager),
        );
        // Reclaim our synthetic socket through normal guard acquisition only.
        drop(store.acquire_guard().unwrap());
        assert_eq!(
            active.unwrap_err().code(),
            InstallFilesystemErrorCode::OperationAlreadyActive
        );
        assert_eq!(still_present, inode);
        assert_eq!(
            startup.decision(),
            InstallStartupGateDecision::BlockedInstallInProgress
        );
        assert_eq!(
            startup.error_code(),
            InstallStartupGateErrorCode::ActiveGuard
        );
        if state == InstallState::Completed {
            assert_eq!(
                observed.unwrap_err().code(),
                InstallFilesystemErrorCode::OperationAlreadyActive
            );
        } else {
            assert_eq!(observed.unwrap(), receipt);
        }
        assert_eq!(store.load_for_product_inspection(status).unwrap(), receipt);
        let saved = f.container.join("previous");
        fs::rename(store.receipt_path(), &saved).unwrap();
        write_private(&store.receipt_path(), &fs::read(&saved).unwrap());
        assert_eq!(
            store
                .load_for_product_inspection(status)
                .unwrap_err()
                .code(),
            InstallFilesystemErrorCode::IdentityChanged
        );
    }
}

#[test]
fn reinstall_inspection_preserves_stale_guard_and_binds_removal_predecessor() {
    let f = Fixture::new(false);
    let store = f.store();
    let mut removed = InstallReceipt::new(
        "ffeeddccbbaa99887766554433221100",
        Some("00112233445566778899aabbccddeeff".to_owned()),
        InstallOperationKind::RemovePrograms,
        store.root_identity().clone(),
        Some(product("0.1.0", 35, 1)),
        None,
    )
    .unwrap();
    removed.advance(InstallState::Quiesced).unwrap();
    for slot in [
        InstallArtifactSlot::SourceManager,
        InstallArtifactSlot::SourceInputMethod,
        InstallArtifactSlot::BackupManager,
        InstallArtifactSlot::BackupInputMethod,
    ] {
        removed.record_artifact(evidence(&removed, slot)).unwrap();
    }
    for state in [
        InstallState::SourcePreserved,
        InstallState::ManagerCommitted,
        InstallState::ProgramsCommitted,
        InstallState::FinalVerified,
        InstallState::Completed,
    ] {
        removed.advance(state).unwrap();
    }
    write_private(&store.receipt_path(), &removed.encode().unwrap());
    let socket = store.guard_path();
    drop(UnixListener::bind(&socket).unwrap());
    fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)).unwrap();
    let inode = fs::metadata(&socket).unwrap().ino();
    let status = inspect_install_status(&f.data_root, f.owner_id);
    let observed = store.load_for_product_inspection(status);
    let still_present = fs::symlink_metadata(&socket).unwrap().ino();
    drop(store.acquire_guard().unwrap());
    assert_eq!(still_present, inode);
    assert_eq!(observed.unwrap(), removed);
    let original = fs::metadata(store.receipt_path()).unwrap();
    removed.previous_operation_id = Some("1".repeat(32));
    fs::write(store.receipt_path(), removed.encode().unwrap()).unwrap();
    let changed = fs::metadata(store.receipt_path()).unwrap();
    assert_eq!(original.ino(), changed.ino());
    assert_eq!(original.len(), changed.len());
    assert_eq!(
        store
            .load_for_product_inspection(status)
            .unwrap_err()
            .code(),
        InstallFilesystemErrorCode::IdentityChanged
    );
}

fn evidence(receipt: &InstallReceipt, slot: InstallArtifactSlot) -> InstallArtifactEvidence {
    let product = if slot.is_target() {
        receipt.target_product().expect("target")
    } else {
        receipt.source_product().expect("source")
    };
    let inode = match slot {
        InstallArtifactSlot::StagedManager | InstallArtifactSlot::InstalledManager => 200,
        InstallArtifactSlot::StagedInputMethod | InstallArtifactSlot::InstalledInputMethod => 201,
        InstallArtifactSlot::SourceManager | InstallArtifactSlot::BackupManager => 100,
        InstallArtifactSlot::SourceInputMethod | InstallArtifactSlot::BackupInputMethod => 101,
    };
    InstallArtifactEvidence::new(
        slot,
        product.program(slot.component()).clone(),
        ProgramFilesystemIdentity::new(10, inode, receipt.root_identity().owner_id(), 0o755)
            .expect("filesystem identity"),
    )
    .expect("evidence")
}

fn complete_first_install(
    store: &InstallReceiptStore,
    guard: &InstallProcessGuard,
    receipt: &mut InstallReceipt,
) {
    receipt.advance(InstallState::Quiesced).expect("quiesced");
    store.persist(guard, receipt).expect("persist quiesced");
    for slot in [
        InstallArtifactSlot::StagedManager,
        InstallArtifactSlot::StagedInputMethod,
    ] {
        receipt
            .record_artifact(evidence(receipt, slot))
            .expect("staging");
        store.persist(guard, receipt).expect("persist staging");
    }
    receipt
        .advance(InstallState::TargetStaged)
        .expect("target staged");
    store
        .persist(guard, receipt)
        .expect("persist target staged");
    receipt
        .record_artifact(evidence(receipt, InstallArtifactSlot::InstalledManager))
        .expect("installed Manager");
    store
        .persist(guard, receipt)
        .expect("persist installed Manager");
    receipt
        .advance(InstallState::ManagerCommitted)
        .expect("Manager committed");
    store
        .persist(guard, receipt)
        .expect("persist Manager committed");
    receipt
        .record_artifact(evidence(receipt, InstallArtifactSlot::InstalledInputMethod))
        .expect("installed InputMethod");
    store
        .persist(guard, receipt)
        .expect("persist installed InputMethod");
    for state in [
        InstallState::ProgramsCommitted,
        InstallState::FinalVerified,
        InstallState::Completed,
    ] {
        receipt.advance(state).expect("state advances");
        store.persist(guard, receipt).expect("persist state");
    }
}

fn write_private(path: &Path, bytes: &[u8]) {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .expect("private file");
    file.write_all(bytes).expect("write");
    file.sync_all().expect("sync");
    fs::set_permissions(path, fs::Permissions::from_mode(0o600)).expect("mode");
}

#[test]
fn first_install_never_publishes_over_unowned_root_entries() {
    let fixture = Fixture::new(false);
    let store = fixture.store();
    let guard = store.acquire_guard().unwrap();
    let extra = fixture.data_root.join("unowned");
    write_private(&extra, b"synthetic prior data");
    let before = fs::symlink_metadata(&extra).unwrap().ino();
    let receipt = first_install_receipt(&store);
    assert_eq!(
        store.persist(&guard, &receipt).unwrap_err().code(),
        InstallFilesystemErrorCode::UnexpectedStateObject
    );
    assert_eq!(fs::symlink_metadata(&extra).unwrap().ino(), before);
    assert_eq!(fs::read(extra).unwrap(), b"synthetic prior data");
    assert!(store.load_guarded(&guard).unwrap().is_none());
    assert!(!store.staged_receipt_path().exists());
}

#[test]
fn initial_store_creation_does_not_adopt_an_empty_state_directory() {
    let fixture = Fixture::new(false);
    let root = || VerifiedInstallRoot::verify(&fixture.data_root, fixture.owner_id).unwrap();
    let store = InstallReceiptStore::create_for_first_install(&fixture.data_root, fixture.owner_id)
        .unwrap();
    let original = store.state_directory_identity;
    assert!(matches!(
        InstallReceiptStore::create_for_first_install(&fixture.data_root, fixture.owner_id),
        Err(e) if e.code() == InstallFilesystemErrorCode::UnexpectedStateObject
    ));
    assert_eq!(
        InstallReceiptStore::open_existing(root())
            .unwrap()
            .state_directory_identity,
        original
    );
    let guard = store.acquire_guard().unwrap();
    let first = first_install_receipt(&store);
    store.persist(&guard, &first).unwrap();
    assert_eq!(store.load_guarded(&guard).unwrap(), Some(first));
}

#[test]
fn first_receipt_publish_preserves_competing_files_and_rejects_staged_substitution() {
    for occupied in [true, false] {
        let fixture = Fixture::new(false);
        let store = fixture.store();
        let guard = store.acquire_guard().unwrap();
        let staged = store.staged_receipt_path();
        let receipt = store.receipt_path();
        let bytes = first_install_receipt(&store).encode().unwrap();
        write_private(&staged, &bytes);
        let read = |path: &Path| read_private_file(path, fixture.owner_id).unwrap().unwrap();
        let original = read(&staged);
        if occupied {
            write_private(&receipt, b"competing receipt");
        } else {
            fs::rename(&staged, fixture.container.join("saved")).unwrap();
            write_private(&staged, &bytes);
        }
        let before = read(&staged);
        let other = read_private_file(&receipt, fixture.owner_id).unwrap();
        assert_eq!(
            store
                .publish_first_receipt(&guard, &bytes, original.1)
                .unwrap_err()
                .code(),
            InstallFilesystemErrorCode::IdentityChanged
        );
        assert_eq!(read(&staged), before);
        assert_eq!(
            read_private_file(&receipt, fixture.owner_id).unwrap(),
            other
        );
        if !occupied {
            assert_eq!(read(&fixture.container.join("saved")), original);
        }
    }
}

#[test]
fn store_persists_canonical_receipt_and_guard_rejects_concurrency() {
    let fixture = Fixture::new(false);
    let store = fixture.store();
    let receipt = first_install_receipt(&store);
    let guard = store.acquire_guard().expect("guard");
    assert_eq!(
        store.acquire_guard().expect_err("concurrent guard").code(),
        InstallFilesystemErrorCode::OperationAlreadyActive
    );
    store.persist(&guard, &receipt).expect("persist");
    assert_eq!(
        store.load().expect_err("active guard").code(),
        InstallFilesystemErrorCode::OperationAlreadyActive
    );
    drop(guard);
    assert_eq!(store.load().expect("load"), Some(receipt));
}

#[test]
fn store_accepts_only_append_only_single_operation_replacements() {
    let fixture = Fixture::new(false);
    let store = fixture.store();
    let mut receipt = first_install_receipt(&store);
    let guard = store.acquire_guard().expect("guard");
    store.persist(&guard, &receipt).expect("initial");
    receipt.advance(InstallState::Quiesced).expect("quiesced");
    store.persist(&guard, &receipt).expect("state replacement");
    receipt
        .record_artifact(evidence(&receipt, InstallArtifactSlot::StagedManager))
        .expect("artifact");
    store
        .persist(&guard, &receipt)
        .expect("evidence replacement");

    let different = InstallReceipt::new(
        "ffeeddccbbaa99887766554433221100",
        None,
        InstallOperationKind::FirstInstall,
        store.root_identity().clone(),
        None,
        Some(product("0.1.0", 35, 1)),
    )
    .expect("different receipt");
    assert_eq!(
        store
            .persist(&guard, &different)
            .expect_err("operation replacement")
            .code(),
        InstallFilesystemErrorCode::InvalidReceiptReplacement
    );
}

#[test]
fn startup_gate_is_read_only_for_absent_and_empty_state() {
    let target = product("0.1.0", 35, 1);
    let running = running(&target, ProgramComponent::Manager);
    let absent = Fixture::new(false);
    assert_eq!(
        inspect_install_startup_gate(&absent.data_root, absent.owner_id, &running).decision(),
        InstallStartupGateDecision::AllowedFirstLaunch
    );
    assert!(!absent.data_root.exists());

    let empty = Fixture::new(true);
    assert_eq!(
        inspect_install_startup_gate(&empty.data_root, empty.owner_id, &running).decision(),
        InstallStartupGateDecision::AllowedNoInstallState
    );
    assert!(!empty.data_root.join(STATE_DIRECTORY_NAME).exists());
}

#[test]
fn status_inspection_projects_restart_state_without_creating_or_mutating() {
    let absent = Fixture::new(false);
    let first = inspect_install_status(&absent.data_root, absent.owner_id);
    assert_eq!(first.decision(), InstallStatusDecision::ReadyFirstLaunch);
    assert!(!absent.data_root.exists());

    let fixture = Fixture::new(true);
    let empty = inspect_install_status(&fixture.data_root, fixture.owner_id);
    assert_eq!(empty.decision(), InstallStatusDecision::ReadyNoInstallState);
    assert!(!fixture.data_root.join(STATE_DIRECTORY_NAME).exists());
    let fixture = Fixture::new(false);

    let store = fixture.store();
    let mut receipt = first_install_receipt(&store);
    let guard = store.acquire_guard().expect("guard");
    store.persist(&guard, &receipt).expect("persist prepared");
    assert_eq!(
        store.load_guarded(&guard).expect("guarded load"),
        Some(receipt.clone())
    );
    let active = inspect_install_status(&fixture.data_root, fixture.owner_id);
    assert_eq!(
        active.decision(),
        InstallStatusDecision::OperationInProgress
    );
    assert_eq!(
        active.error_code(),
        InstallStartupGateErrorCode::ActiveGuard
    );
    assert_eq!(active.operation_kind(), None);
    drop(guard);

    let stale_guard = UnixListener::bind(store.guard_path()).expect("stale guard");
    fs::set_permissions(store.guard_path(), fs::Permissions::from_mode(0o600))
        .expect("stale guard permissions");
    drop(stale_guard);
    let resumable = inspect_install_status(&fixture.data_root, fixture.owner_id);
    assert_eq!(
        resumable.decision(),
        InstallStatusDecision::OperationInProgress
    );
    assert_eq!(
        resumable.operation_kind(),
        Some(InstallOperationKind::FirstInstall)
    );
    assert_eq!(resumable.receipt_state(), Some(InstallState::Prepared));
    assert_eq!(resumable.failure_code(), None);
    assert!(!resumable.manual_recovery_required());
    assert!(store.guard_path().exists());
    fs::remove_file(store.guard_path()).expect("remove stale guard");

    let guard = store.acquire_guard().expect("completion guard");
    complete_first_install(&store, &guard, &mut receipt);
    drop(guard);
    let completed = inspect_install_status(&fixture.data_root, fixture.owner_id);
    assert_eq!(completed.decision(), InstallStatusDecision::TerminalReceipt);
    assert_eq!(completed.receipt_state(), Some(InstallState::Completed));
    assert_eq!(
        completed.operation_kind(),
        Some(InstallOperationKind::FirstInstall)
    );
}

#[test]
fn startup_gate_blocks_guard_and_nonterminal_then_matches_completed_target() {
    let fixture = Fixture::new(false);
    let store = fixture.store();
    let mut receipt = first_install_receipt(&store);
    let target = receipt.target_product().expect("target").clone();
    let running_input_method = running(&target, ProgramComponent::InputMethod);
    let guard = store.acquire_guard().expect("guard");
    store.persist(&guard, &receipt).expect("persist");
    assert_eq!(
        inspect_install_startup_gate(&fixture.data_root, fixture.owner_id, &running_input_method)
            .error_code(),
        InstallStartupGateErrorCode::ActiveGuard
    );
    assert_eq!(
        inspect_install_startup_gate_with(&fixture.data_root, fixture.owner_id, || {
            panic!("active guard must block before runtime identity")
        })
        .error_code(),
        InstallStartupGateErrorCode::ActiveGuard
    );
    drop(guard);
    assert_eq!(
        inspect_install_startup_gate(&fixture.data_root, fixture.owner_id, &running_input_method)
            .decision(),
        InstallStartupGateDecision::BlockedInstallInProgress
    );
    assert_eq!(
        inspect_install_startup_gate_with(&fixture.data_root, fixture.owner_id, || {
            panic!("nonterminal receipt must block before runtime identity")
        })
        .decision(),
        InstallStartupGateDecision::BlockedInstallInProgress
    );

    let guard = store.acquire_guard().expect("guard");
    complete_first_install(&store, &guard, &mut receipt);
    drop(guard);
    assert!(inspect_install_startup_gate(
        &fixture.data_root,
        fixture.owner_id,
        &running_input_method
    )
    .is_allowed());
    let drifted = running(&product("0.1.0", 35, 2), ProgramComponent::InputMethod);
    assert_eq!(
        inspect_install_startup_gate(&fixture.data_root, fixture.owner_id, &drifted).error_code(),
        InstallStartupGateErrorCode::ProgramIdentityChanged
    );
}

#[test]
fn startup_gate_rejects_interrupted_unknown_and_corrupt_state() {
    let target = product("0.1.0", 35, 1);
    let running = running(&target, ProgramComponent::Manager);

    let interrupted = Fixture::new(false);
    let interrupted_store = interrupted.store();
    write_private(&interrupted_store.staged_receipt_path(), b"interrupted\n");
    assert_eq!(
        inspect_install_startup_gate(&interrupted.data_root, interrupted.owner_id, &running)
            .error_code(),
        InstallStartupGateErrorCode::InterruptedReceipt
    );

    let unknown = Fixture::new(false);
    let unknown_store = unknown.store();
    write_private(&unknown_store.state_directory.join("unexpected"), b"x\n");
    assert_eq!(
        inspect_install_startup_gate(&unknown.data_root, unknown.owner_id, &running).error_code(),
        InstallStartupGateErrorCode::UnexpectedStateObject
    );

    let corrupt = Fixture::new(false);
    let corrupt_store = corrupt.store();
    write_private(&corrupt_store.receipt_path(), b"broken\n");
    assert_eq!(
        inspect_install_startup_gate(&corrupt.data_root, corrupt.owner_id, &running).error_code(),
        InstallStartupGateErrorCode::InvalidReceipt
    );
}

#[test]
fn startup_gate_rejects_receipt_bound_to_another_root() {
    let fixture = Fixture::new(false);
    let store = fixture.store();
    let target = product("0.1.0", 35, 1);
    let receipt = InstallReceipt::new(
        "00112233445566778899aabbccddeeff",
        None,
        InstallOperationKind::FirstInstall,
        crate::InstallRootIdentity::new(
            store.root_identity().device_id(),
            store.root_identity().inode() + 1,
            store.root_identity().owner_id(),
            0o700,
        )
        .expect("wrong root identity"),
        None,
        Some(target.clone()),
    )
    .expect("receipt");
    write_private(
        &store.receipt_path(),
        &receipt.encode().expect("receipt bytes"),
    );
    assert_eq!(
        inspect_install_startup_gate(
            &fixture.data_root,
            fixture.owner_id,
            &running(&target, ProgramComponent::Manager)
        )
        .error_code(),
        InstallStartupGateErrorCode::RootIdentityChanged
    );
}

#[test]
fn precommit_terminal_without_source_fails_closed_for_a_running_program() {
    let fixture = Fixture::new(false);
    let store = fixture.store();
    let mut receipt = first_install_receipt(&store);
    let target = receipt.target_product().expect("target").clone();
    let guard = store.acquire_guard().expect("guard");
    store.persist(&guard, &receipt).expect("persist prepared");
    receipt
        .abort_preserved(InstallFailureCode::TargetArtifactInvalid)
        .expect("abort");
    store.persist(&guard, &receipt).expect("persist");
    drop(guard);
    assert_eq!(
        inspect_install_startup_gate(
            &fixture.data_root,
            fixture.owner_id,
            &running(&target, ProgramComponent::Manager)
        )
        .error_code(),
        InstallStartupGateErrorCode::ProgramIdentityChanged
    );
}

#[test]
fn store_replaces_a_terminal_receipt_only_with_its_chained_operation() {
    let fixture = Fixture::new(false);
    let store = fixture.store();
    let mut completed = first_install_receipt(&store);
    let guard = store.acquire_guard().expect("guard");
    store.persist(&guard, &completed).expect("persist prepared");
    complete_first_install(&store, &guard, &mut completed);
    drop(guard);

    let next = InstallReceipt::new(
        "ffeeddccbbaa99887766554433221100",
        Some(completed.operation_id().to_owned()),
        InstallOperationKind::Upgrade,
        store.root_identity().clone(),
        completed.target_product().cloned(),
        Some(product("0.2.0", 36, 2)),
    )
    .expect("next receipt");
    let guard = store.acquire_guard().expect("guard");
    store
        .persist(&guard, &next)
        .expect("persist next operation");
    drop(guard);
    assert_eq!(store.load().expect("load"), Some(next));
}

#[cfg(target_os = "macos")]
#[test]
fn install_directory_exclusion_survives_socket_loss_and_spans_startup_observation() {
    let fixture = Fixture::new(false);
    let store = fixture.store();
    let mut record = first_install_receipt(&store);
    let target = running(record.target_product().unwrap(), ProgramComponent::Manager);
    let guard = store.acquire_guard().unwrap();
    store.persist(&guard, &record).unwrap();
    complete_first_install(&store, &guard, &mut record);
    fs::remove_file(store.guard_path()).unwrap();
    assert_eq!(
        store.verify_guard(&guard).unwrap_err().code(),
        InstallFilesystemErrorCode::IdentityChanged
    );
    assert_eq!(
        store.acquire_guard().unwrap_err().code(),
        InstallFilesystemErrorCode::OperationAlreadyActive
    );
    assert_eq!(
        store.load_for_recovery_inspection().unwrap_err().code(),
        InstallFilesystemErrorCode::OperationAlreadyActive
    );
    assert_eq!(
        inspect_install_status(&fixture.data_root, fixture.owner_id).error_code(),
        InstallStartupGateErrorCode::ActiveGuard
    );
    assert_eq!(
        inspect_install_startup_gate_with(&fixture.data_root, fixture.owner_id, || panic!(
            "blocked before callback"
        ))
        .error_code(),
        InstallStartupGateErrorCode::ActiveGuard
    );
    assert!(!store.guard_path().exists());
    drop(guard);
    assert!(
        inspect_install_startup_gate_with(&fixture.data_root, fixture.owner_id, || {
            assert_eq!(
                store.acquire_guard().unwrap_err().code(),
                InstallFilesystemErrorCode::OperationAlreadyActive
            );
            Some(target)
        })
        .is_allowed()
    );
    drop(store.acquire_guard().unwrap());
}

#[test]
fn install_v1_device_drift_cannot_rebind_a_terminal_receipt() {
    let fixture = Fixture::new(false);
    let store = fixture.store();
    let mut record = first_install_receipt(&store);
    let guard = store.acquire_guard().unwrap();
    store.persist(&guard, &record).unwrap();
    complete_first_install(&store, &guard, &mut record);
    drop(guard);
    let mut drifted = record.clone();
    drifted.root_identity.device_id += 1;
    let bytes = drifted.encode().unwrap();
    fs::write(store.receipt_path(), &bytes).unwrap();
    assert_eq!(
        inspect_install_startup_gate_with(&fixture.data_root, fixture.owner_id, || panic!(
            "wrong device"
        ))
        .error_code(),
        InstallStartupGateErrorCode::RootIdentityChanged
    );
    assert_eq!(
        inspect_install_status(&fixture.data_root, fixture.owner_id).error_code(),
        InstallStartupGateErrorCode::RootIdentityChanged
    );
    assert_eq!(
        store.load_for_recovery_inspection().unwrap_err().code(),
        InstallFilesystemErrorCode::IdentityChanged
    );
    let guard = store.acquire_guard().unwrap();
    assert_eq!(
        store.persist(&guard, &record).unwrap_err().code(),
        InstallFilesystemErrorCode::IdentityChanged
    );
    assert!(!store.staged_receipt_path().exists());
    assert_eq!(fs::read(store.receipt_path()).unwrap(), bytes);
}

#[test]
fn startup_observation_rechecks_legacy_socket_and_exact_receipt_after_callback() {
    for legacy_socket in [true, false] {
        let fixture = Fixture::new(false);
        let store = fixture.store();
        let mut record = first_install_receipt(&store);
        let guard = store.acquire_guard().unwrap();
        store.persist(&guard, &record).unwrap();
        complete_first_install(&store, &guard, &mut record);
        drop(guard);
        let result =
            inspect_install_startup_gate_with(&fixture.data_root, fixture.owner_id, || {
                if legacy_socket {
                    drop(UnixListener::bind(store.guard_path()).unwrap());
                    fs::set_permissions(store.guard_path(), fs::Permissions::from_mode(0o600))
                        .unwrap();
                } else {
                    fs::rename(
                        store.receipt_path(),
                        fixture.container.join("saved-receipt"),
                    )
                    .unwrap();
                    write_private(&store.receipt_path(), &record.encode().unwrap());
                }
                Some(running(
                    record.target_product().unwrap(),
                    ProgramComponent::Manager,
                ))
            });
        assert!(!result.is_allowed());
        if legacy_socket {
            assert_eq!(
                result.error_code(),
                InstallStartupGateErrorCode::ActiveGuard
            );
            fs::remove_file(store.guard_path()).unwrap();
        } else {
            assert_eq!(
                result.error_code(),
                InstallStartupGateErrorCode::RootIdentityChanged
            );
        }
    }
}

#[test]
fn reopening_or_reusing_a_store_cannot_issue_a_first_receipt() {
    let fixture = Fixture::new(false);
    let root = || VerifiedInstallRoot::verify(&fixture.data_root, fixture.owner_id).unwrap();
    let original =
        InstallReceiptStore::create_for_first_install(&fixture.data_root, fixture.owner_id)
            .unwrap();
    let first = first_install_receipt(&original);
    for reopened in [
        InstallReceiptStore::open_existing(root()).unwrap(),
        InstallReceiptStore::open(root()).unwrap(),
    ] {
        let guard = reopened.acquire_guard().unwrap();
        assert!(reopened.persist(&guard, &first).is_err());
        assert!(!reopened.receipt_path().exists());
        assert!(!reopened.staged_receipt_path().exists());
    }
    let guard = original.acquire_guard().unwrap();
    original.persist(&guard, &first).unwrap();
    let saved = fixture.container.join("preserved");
    fs::rename(original.receipt_path(), &saved).unwrap();
    assert!(original.persist(&guard, &first).is_err());
    assert_eq!(fs::read(saved).unwrap(), first.encode().unwrap());
    assert!(!original.receipt_path().exists());
    assert!(!original.staged_receipt_path().exists());
}

#[test]
fn exclusive_first_install_refuses_an_empty_root_or_aliased_parent_without_creating_state() {
    let prior = Fixture::new(true);
    let create = |path: &Path| InstallReceiptStore::create_for_first_install(path, prior.owner_id);
    let identity = fs::metadata(&prior.data_root).unwrap().ino();
    assert!(matches!(create(&prior.data_root),
        Err(e) if e.code() == InstallFilesystemErrorCode::UnexpectedStateObject));
    assert_eq!(fs::metadata(&prior.data_root).unwrap().ino(), identity);
    assert!(fs::read_dir(&prior.data_root).unwrap().next().is_none());

    let alias = prior.container.join("alias");
    std::os::unix::fs::symlink(&prior.data_root, &alias).unwrap();
    assert!(create(&alias.join("nested")).is_err());
    assert!(create(&prior.data_root.join("../nested")).is_err());
    assert!(InstallReceiptStore::create_for_first_install(
        prior.data_root.join("wrong-owner"),
        prior.owner_id.wrapping_add(1)
    )
    .is_err());
    fs::set_permissions(&prior.data_root, fs::Permissions::from_mode(0o777)).unwrap();
    assert!(create(&prior.data_root.join("unsafe")).is_err());
    assert!(fs::read_dir(&prior.data_root).unwrap().next().is_none());
    assert!(!prior.container.join("nested").exists());
}

#[test]
fn first_install_binding_rejects_a_new_state_directory_even_if_the_receipt_inode_survives() {
    let f = Fixture::new(false);
    let original = f.store();
    let receipt = first_install_receipt(&original);
    original
        .persist(&original.acquire_guard().unwrap(), &receipt)
        .unwrap();
    let before = inspect_install_status(&f.data_root, f.owner_id);
    let saved = f.container.join("saved-state");
    fs::rename(&original.state_directory, &saved).unwrap();
    let reopened =
        InstallReceiptStore::open(VerifiedInstallRoot::verify(&f.data_root, f.owner_id).unwrap())
            .unwrap();
    fs::rename(saved.join(RECEIPT_FILE_NAME), reopened.receipt_path()).unwrap();
    let after = inspect_install_status(&f.data_root, f.owner_id);
    assert_eq!(before.receipt_state(), after.receipt_state());
    assert_ne!(before.receipt_binding(), after.receipt_binding());
    assert!(!format!("{after:?}").contains(receipt.operation_id()));
    let (current, binding) = reopened
        .load_guarded_with_binding(&reopened.acquire_guard().unwrap())
        .unwrap()
        .unwrap();
    assert_eq!(Some(binding), after.receipt_binding());
    assert_eq!(current, receipt);
    assert!(original.acquire_guard().is_err());
}
