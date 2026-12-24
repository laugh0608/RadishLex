//! Bind AppKit's displayed repair or removal to one confirmation without
//! sending a receipt, path or Installer identity through the v1 ABI.
use super::*;
use radishlex_macos_product_install::verify_maintenance_installer;
use std::cell::Cell;
use std::ffi::OsString;

const UNAVAILABLE: InstallerStableError = InstallerStableError::ProductIdentityUnavailable;

pub(super) struct Displayed {
    view: InstallerViewSnapshot,
    pin: String,
}

// AppKit displays and confirms on the same thread. Another thread, an
// interrupted refresh or a second confirmation cannot borrow its authority.
thread_local! {
    static DISPLAYED: Cell<Option<Displayed>> = const { Cell::new(None) };
}

pub(super) fn take_displayed() -> Option<Displayed> {
    DISPLAYED.with(Cell::take)
}

pub(super) fn installer_pin(
    mut arguments: impl Iterator<Item = OsString>,
) -> Result<String, InstallerStableError> {
    let arg = arguments.next().ok_or(UNAVAILABLE)?;
    let digest = arg
        .to_str()
        .and_then(|text| text.strip_prefix("--maintenance-installer-sha256="))
        .ok_or(UNAVAILABLE)?;
    if arguments.next().is_some()
        || digest.len() != 64
        || !digest
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(UNAVAILABLE);
    }
    Ok(digest.to_owned())
}

fn applies(view: InstallerViewSnapshot, action: InstallerAction) -> bool {
    match action {
        InstallerAction::BeginRepair | InstallerAction::RemovePrograms => true,
        InstallerAction::ConfirmQuiescence
        | InstallerAction::ResumeOperation
        | InstallerAction::RetryOperation => matches!(
            view.operation_kind(),
            Some(InstallOperationKind::Repair | InstallOperationKind::RemovePrograms)
        ),
        _ => false,
    }
}

pub(super) fn offered(view: InstallerViewSnapshot) -> bool {
    applies(view, view.primary_action()) || applies(view, view.secondary_action())
}

pub(super) fn verify_product(
    receipt: &InstallReceipt,
    target: &ProductArtifactIdentity,
) -> Result<(), InstallerStableError> {
    let matches = if receipt.state().is_terminal() {
        receipt.installed_product() == Some(target)
    } else {
        receipt.source_product() == Some(target)
            && match receipt.operation_kind() {
                InstallOperationKind::Repair => receipt.target_product() == Some(target),
                InstallOperationKind::RemovePrograms => receipt.target_product().is_none(),
                _ => false,
            }
    };
    matches.then_some(()).ok_or(UNAVAILABLE)
}

fn observed_pin(
    environment: &ProductionInstallerEnvironment,
) -> Result<String, InstallerStableError> {
    let context = &environment.context;
    let pin = installer_pin(std::env::args_os().skip(1))?;
    let binding = environment
        .snapshot
        .maintenance_binding()
        .ok_or(UNAVAILABLE)?;
    let store = VerifiedInstallRoot::verify(context.data_root(), context.owner_id())
        .and_then(InstallReceiptStore::open_existing)
        .map_err(|_| InstallerStableError::InvalidReceipt)?;
    let receipt = store
        .load_for_recovery_inspection()
        .map_err(|_| InstallerStableError::InvalidReceipt)?
        .ok_or(InstallerStableError::InvalidReceipt)?;
    verify_product(&receipt, &environment.target_product)?;
    if inspect_install_status(context.data_root(), context.owner_id()).receipt_binding()
        != Some(binding)
    {
        return Err(InstallerStableError::RootIdentityChanged);
    }
    Ok(pin)
}

pub(super) fn present(
    environment: &ProductionInstallerEnvironment,
) -> RadishLexInstallerBridgeSnapshotV1 {
    project(environment.snapshot, || {
        let pin = observed_pin(environment)?;
        verify_maintenance_installer(&environment.context.payload_root(), &pin)
            .map_err(|_| UNAVAILABLE)?;
        Ok(pin)
    })
}

pub(super) fn project(
    view: InstallerViewSnapshot,
    inspect: impl FnOnce() -> Result<String, InstallerStableError>,
) -> RadishLexInstallerBridgeSnapshotV1 {
    take_displayed();
    let mut rendered = encode_installer_snapshot(view);
    if offered(view) {
        match inspect() {
            Ok(pin) => DISPLAYED.with(|slot| slot.set(Some(Displayed { view, pin }))),
            Err(error) if applies(view, view.primary_action()) => {
                return encode_installer_snapshot(view.with_recovery_inspection_error(error));
            }
            // A missing maintenance pin cannot block a separate upgrade.
            Err(_) => rendered.secondary_action = action_value(InstallerAction::None),
        }
    }
    rendered
}

pub(super) fn confirm(
    displayed: Option<Displayed>,
    environment: &ProductionInstallerEnvironment,
    intent: AuthorizedInstallerIntent,
) -> Result<Option<String>, InstallerStableError> {
    check_displayed(displayed, environment.snapshot, intent, || {
        observed_pin(environment)
    })
}

pub(super) fn check_displayed(
    displayed: Option<Displayed>,
    view: InstallerViewSnapshot,
    intent: AuthorizedInstallerIntent,
    inspect: impl FnOnce() -> Result<String, InstallerStableError>,
) -> Result<Option<String>, InstallerStableError> {
    let action = intent.action();
    // The shared confirm / resume / retry action may now refer to another kind.
    if !applies(view, action) {
        if displayed.is_some_and(|old| old.view.offers(action) && applies(old.view, action)) {
            return Err(InstallerStableError::RootIdentityChanged);
        }
        return Ok(None);
    }
    let old = displayed.ok_or(UNAVAILABLE)?;
    if old.view != view
        || !old.view.offers(action)
        || intent.maintenance_binding().is_none()
        || intent.maintenance_binding() != view.maintenance_binding()
    {
        return Err(InstallerStableError::RootIdentityChanged);
    }
    if inspect()? != old.pin {
        return Err(UNAVAILABLE);
    }
    Ok(Some(old.pin))
}
