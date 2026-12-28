//! Bind ordinary repair/removal to the displayed receipt and original
//! assembly without changing the decoding rules for historical v1 receipts.
use super::*;
use radishlex_ime_product_install::InstallReceiptBinding;

pub(super) fn applies(kind: InstallOperationKind) -> bool {
    matches!(
        kind,
        InstallOperationKind::Repair | InstallOperationKind::RemovePrograms
    )
}

fn verify(
    store: &InstallReceiptStore,
    guard: &InstallProcessGuard,
    programs: &impl InstallerProgramPort,
    current: &InstallReceipt,
    binding: InstallReceiptBinding,
    planned: Option<&InstallReceipt>,
) -> Result<(), InstallerExecutionError> {
    let unchanged = || {
        if first_install::check_current(store, guard, Some(current))? != Some(binding) {
            return Err(InstallerExecutionError::InvalidIntent);
        }
        maintenance_inspection::require_no_maintenance(store)
    };
    unchanged()?;
    let product = programs.target_product();
    let matches = if current.state().is_terminal() {
        current.installed_product() == Some(product)
    } else {
        current.source_product() == Some(product)
            && match current.operation_kind() {
                InstallOperationKind::Repair => current.target_product() == Some(product),
                InstallOperationKind::RemovePrograms => current.target_product().is_none(),
                _ => false,
            }
    };
    if !matches || current.manual_recovery_required() {
        return Err(InstallerExecutionError::InvalidIntent);
    }
    programs.verify_maintenance_material(store, current, planned)?;
    unchanged()
}

pub(super) fn plan(
    intent: AuthorizedInstallerIntent,
    store: &InstallReceiptStore,
    guard: &InstallProcessGuard,
    current: Option<&InstallReceipt>,
    programs: &impl InstallerProgramPort,
    preflight: &mut impl InstallerPreflightPort,
    ids: &mut impl InstallerOperationIdSource,
) -> Result<InstallReceipt, InstallerExecutionError> {
    let invalid = InstallerExecutionError::InvalidIntent;
    let current = current.ok_or(invalid)?;
    let binding = intent.maintenance_binding().ok_or(invalid)?;
    let kind = intent
        .operation_kind()
        .filter(|k| applies(*k))
        .ok_or(invalid)?;
    if !current.state().is_terminal()
        || !action_for_new_operation(kind, intent.action(), current.installed_product().is_none())
        || (intent.action() == InstallerAction::RetryOperation
            && (current.operation_kind() != kind
                || !matches!(
                    current.state(),
                    InstallState::AbortedPreserved | InstallState::RolledBack
                )))
    {
        return Err(invalid);
    }
    let check = |planned| verify(store, guard, programs, current, binding, planned);
    check(None)?;
    let target = programs.target_product().clone();
    preflight.inspect_preflight(&target)?;
    check(None)?;
    let planned = InstallReceipt::new(
        ids.next_operation_id()?,
        Some(current.operation_id().to_owned()),
        kind,
        store.root_identity().clone(),
        current.installed_product().cloned(),
        (kind == InstallOperationKind::Repair).then_some(target),
    )
    .map_err(|_| InstallerExecutionError::InvalidState)?;
    check(Some(&planned))?;
    Ok(planned)
}

pub(super) fn inspect_preflight(
    store: &InstallReceiptStore,
    guard: &InstallProcessGuard,
    receipt: &InstallReceipt,
    programs: &impl InstallerProgramPort,
    preflight: &mut impl InstallerPreflightPort,
) -> Result<InstallerPreflightEvidence, InstallerExecutionError> {
    let binding = first_install::check_current(store, guard, Some(receipt))?
        .ok_or(InstallerExecutionError::InvalidIntent)?;
    let check = || verify(store, guard, programs, receipt, binding, None);
    check()?;
    let result = preflight.inspect_preflight(programs.target_product())?;
    check()?;
    Ok(result)
}
