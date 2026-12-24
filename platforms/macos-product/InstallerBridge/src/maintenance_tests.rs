//! Synthetic v1 receipts exercise the same projection and confirmation as AppKit.
use super::*;
use crate::maintenance::{check_displayed, installer_pin, project, take_displayed, verify_product};
use radishlex_ime_product_install::{
    InstallArtifactEvidence, InstallArtifactSlot as Slot, InstallFailureCode,
    ProgramFilesystemIdentity,
};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;

const UNAVAILABLE: InstallerStableError = InstallerStableError::ProductIdentityUnavailable;
const CHANGED: InstallerStableError = InstallerStableError::RootIdentityChanged;
const MATCHING: InstallerProductSituation = InstallerProductSituation::MatchingReleaseInstalled;

fn receipt(f: &TestFixture, kind: InstallOperationKind, marker: char) -> InstallReceipt {
    let source = product_at("1.0.0", 1, marker);
    let target = match kind {
        InstallOperationKind::Upgrade => Some(product_at("1.1.0", 2, '9')),
        InstallOperationKind::RemovePrograms => None,
        _ => Some(source.clone()),
    };
    InstallReceipt::new(
        "00112233445566778899aabbccddeeff",
        None,
        kind,
        f.store.root_identity().clone(),
        (kind != InstallOperationKind::FirstInstall).then_some(source),
        target,
    )
    .unwrap()
}

fn completed(f: &TestFixture) -> InstallReceipt {
    let mut r = receipt(f, InstallOperationKind::FirstInstall, '0');
    r.advance(InstallState::Quiesced).unwrap();
    for (slot, component, inode, next) in [
        (Slot::StagedManager, ProgramComponent::Manager, 100, None),
        (
            Slot::StagedInputMethod,
            ProgramComponent::InputMethod,
            101,
            Some(InstallState::TargetStaged),
        ),
        (
            Slot::InstalledManager,
            ProgramComponent::Manager,
            100,
            Some(InstallState::ManagerCommitted),
        ),
        (
            Slot::InstalledInputMethod,
            ProgramComponent::InputMethod,
            101,
            Some(InstallState::ProgramsCommitted),
        ),
    ] {
        let object =
            ProgramFilesystemIdentity::new(r.root_identity().device_id(), inode, f.owner_id, 0o755)
                .unwrap();
        r.record_artifact(
            InstallArtifactEvidence::new(slot, product().program(component).clone(), object)
                .unwrap(),
        )
        .unwrap();
        if let Some(state) = next {
            r.advance(state).unwrap();
        }
    }
    r.advance(InstallState::FinalVerified).unwrap();
    r.advance(InstallState::Completed).unwrap();
    r
}

fn write_receipt(f: &TestFixture, receipt: &InstallReceipt) -> InstallerViewSnapshot {
    let path = f.data_root.join(".radishlex-install-v1/receipt.json");
    let mut file = fs::OpenOptions::new()
        .create(true)
        .truncate(true)
        .write(true)
        .mode(0o600)
        .open(path)
        .unwrap();
    file.write_all(&receipt.encode().unwrap()).unwrap();
    file.sync_all().unwrap();
    inspect_installer_view(&f.data_root, f.owner_id, MATCHING)
}

#[test]
fn only_one_exact_lowercase_installer_pin_is_accepted() {
    let parse = |args: &[&str]| installer_pin(args.iter().map(std::ffi::OsString::from));
    let flag = |digest: &str| format!("--maintenance-installer-sha256={digest}");
    let valid = flag(&hash('a'));
    assert_eq!(parse(&[&valid]), Ok(hash('a')));
    for argv in [
        vec![],
        vec![valid.as_str(), valid.as_str()],
        vec![valid.as_str(), "--other"],
        vec!["--maintenance-installer-sha256"],
    ] {
        assert_eq!(parse(&argv), Err(UNAVAILABLE));
    }
    for invalid in [
        String::new(),
        hash('A'),
        hash('g'),
        "0".repeat(63),
        "f".repeat(65),
    ] {
        assert_eq!(parse(&[&flag(&invalid)]), Err(UNAVAILABLE));
    }
}

#[test]
fn repair_remove_retry_confirm_and_resume_require_the_displayed_record_once() {
    let f = TestFixture::new();
    let mut cases = vec![
        (completed(&f), InstallerAction::BeginRepair),
        (completed(&f), InstallerAction::RemovePrograms),
    ];
    for kind in [
        InstallOperationKind::Repair,
        InstallOperationKind::RemovePrograms,
    ] {
        let mut r = receipt(&f, kind, '0');
        cases.push((r.clone(), InstallerAction::ConfirmQuiescence));
        r.advance(InstallState::Quiesced).unwrap();
        cases.push((r.clone(), InstallerAction::ResumeOperation));
        r.abort_preserved(InstallFailureCode::SourceArtifactInvalid)
            .unwrap();
        cases.push((r.clone(), InstallerAction::RetryOperation));
        cases.push((r, InstallerAction::RemovePrograms));
    }
    for (r, action) in cases {
        assert_eq!(verify_product(&r, &product()), Ok(()));
        assert_eq!(
            verify_product(&r, &product_at("1.0.0", 1, 'a')),
            Err(UNAVAILABLE)
        );
        let view = write_receipt(&f, &r);
        let intent = authorize_installer_action(view, action, confirmed()).unwrap();
        let blocked = project(view, || Err(UNAVAILABLE));
        assert_eq!(blocked.phase, phase_value(InstallerViewPhase::Blocked));
        assert_eq!(blocked.stable_error, error_value(UNAVAILABLE));
        assert_eq!(
            blocked.secondary_action,
            action_value(InstallerAction::None)
        );
        assert_eq!(
            blocked.operation_kind,
            operation_value(view.operation_kind())
        );
        assert!(take_displayed().is_none());
        let confirm = |pin| check_displayed(take_displayed(), view, intent, || Ok(pin));
        assert_eq!(
            project(view, || Ok(hash('a'))),
            encode_installer_snapshot(view)
        );
        assert_eq!(confirm(hash('b')), Err(UNAVAILABLE));
        project(view, || Ok(hash('a')));
        assert_eq!(confirm(hash('a')), Ok(Some(hash('a'))));
        assert_eq!(confirm(hash('a')), Err(UNAVAILABLE));
    }
}

#[test]
fn changed_receipt_blocks_confirmation_and_dispatch_before_writes() {
    let mut f = TestFixture::new();
    let path = f.data_root.join(".radishlex-install-v1/receipt.json");
    let original = receipt(&f, InstallOperationKind::Repair, '0');
    for change_operation in [false, true] {
        let view = write_receipt(&f, &original);
        let intent =
            authorize_installer_action(view, InstallerAction::ConfirmQuiescence, confirmed())
                .unwrap();
        project(view, || Ok(hash('a')));
        let before = fs::metadata(&path).unwrap();
        let changed = if change_operation {
            InstallReceipt::new(
                "ffeeddccbbaa99887766554433221100",
                None,
                InstallOperationKind::Repair,
                f.store.root_identity().clone(),
                Some(product()),
                Some(product()),
            )
            .unwrap()
        } else {
            receipt(&f, InstallOperationKind::Repair, 'b')
        };
        let next = write_receipt(&f, &changed);
        assert_eq!(fs::metadata(&path).unwrap().ino(), before.ino());
        assert_eq!(fs::metadata(&path).unwrap().len(), before.len());
        assert_eq!(
            check_displayed(take_displayed(), next, intent, || Ok(hash('a'))),
            Err(CHANGED)
        );
        assert_eq!(
            dispatch_installer_action(
                &f.data_root,
                f.owner_id,
                MATCHING,
                intent,
                confirmed(),
                &f.store,
                &mut f.programs,
                &mut f.preflight,
                &mut f.operation_ids,
                &mut UnusedUpgradePort,
            ),
            Err(InstallerBridgeError::Authorization(
                InstallerAuthorizationError::ActionNotOffered
            ))
        );
        assert_eq!(fs::read(&path).unwrap(), changed.encode().unwrap());
        assert_eq!(fs::metadata(&path).unwrap().ino(), before.ino());
    }
}

#[test]
fn secondary_removal_and_shared_actions_do_not_redirect_to_another_operation() {
    let f = TestFixture::new();
    let repair = write_receipt(&f, &receipt(&f, InstallOperationKind::Repair, '0'));
    project(repair, || Ok(hash('a')));
    let mut upgrade = receipt(&f, InstallOperationKind::Upgrade, '0');
    let view = write_receipt(&f, &upgrade);
    let confirm =
        authorize_installer_action(view, InstallerAction::ConfirmQuiescence, confirmed()).unwrap();
    assert_eq!(
        check_displayed(take_displayed(), view, confirm, || panic!()),
        Err(CHANGED)
    );
    assert_eq!(project(view, || panic!()), encode_installer_snapshot(view));
    assert_eq!(
        check_displayed(take_displayed(), view, confirm, || panic!()),
        Ok(None)
    );
    upgrade
        .abort_preserved(InstallFailureCode::SourceArtifactInvalid)
        .unwrap();
    let retry = write_receipt(&f, &upgrade);
    let without_pin = project(retry, || Err(UNAVAILABLE));
    assert_eq!(
        without_pin.primary_action,
        action_value(InstallerAction::RetryOperation)
    );
    assert_eq!(
        without_pin.secondary_action,
        action_value(InstallerAction::None)
    );
    let remove =
        authorize_installer_action(retry, InstallerAction::RemovePrograms, confirmed()).unwrap();
    assert_eq!(
        check_displayed(take_displayed(), retry, remove, || Ok(hash('a'))),
        Err(UNAVAILABLE)
    );
    project(retry, || Ok(hash('a')));
    assert_eq!(
        check_displayed(take_displayed(), retry, remove, || Ok(hash('a'))),
        Ok(Some(hash('a')))
    );
    for unrelated in [f.initial, retry.with_source_preparation(true, true)] {
        assert_eq!(
            project(unrelated, || panic!()),
            encode_installer_snapshot(unrelated)
        );
    }
}

#[test]
fn legacy_repacked_repair_remains_readable_but_cannot_continue_with_either_product() {
    let f = TestFixture::new();
    let repacked = product_at("1.0.0", 1, 'b');
    let original = InstallReceipt::new(
        "00112233445566778899aabbccddeeff",
        None,
        InstallOperationKind::Repair,
        f.store.root_identity().clone(),
        Some(product()),
        Some(repacked.clone()),
    )
    .unwrap();
    let bytes = original.encode().unwrap();
    let legacy = InstallReceipt::decode(&bytes).unwrap();
    assert_eq!(verify_product(&legacy, &product()), Err(UNAVAILABLE));
    assert_eq!(verify_product(&legacy, &repacked), Err(UNAVAILABLE));
    assert_eq!(legacy.encode().unwrap(), bytes);
}

#[test]
fn failed_action_refresh_and_invalid_flags_invalidate_the_previous_display() {
    let f = TestFixture::new();
    let view = write_receipt(&f, &completed(&f));
    let refreshed = project(view, || Ok(hash('a')));
    let failure: Result<(), _> = Err(InstallerBridgeError::Authorization(
        InstallerAuthorizationError::ActionNotOffered,
    ));
    assert_eq!(
        project_action_result(failure, refreshed).phase,
        phase_value(InstallerViewPhase::Blocked)
    );
    assert!(take_displayed().is_none());
    project(view, || Ok(hash('a')));
    project(view, || Err(UNAVAILABLE));
    assert!(take_displayed().is_none());
    project(view, || Ok(hash('a')));
    project(f.initial, || panic!());
    assert!(take_displayed().is_none());
    project(view, || Ok(hash('a')));
    let result =
        radishlex_installer_bridge_perform_v1(action_value(InstallerAction::BeginRepair), u32::MAX);
    assert_eq!(
        result.stable_error,
        error_value(InstallerStableError::UnknownDriverResult)
    );
    assert!(take_displayed().is_none());
}
