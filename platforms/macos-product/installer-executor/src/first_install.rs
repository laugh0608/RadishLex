//! The first receipt, reinstallation after removal and continuation of a
//! partially installed pair have different proof obligations.
use super::*;
use radishlex_ime_product_install::InstallReceiptBinding;

pub(super) fn check_current(
    store: &InstallReceiptStore,
    guard: &InstallProcessGuard,
    expected: Option<&InstallReceipt>,
) -> Result<Option<InstallReceiptBinding>, InstallerExecutionError> {
    let observed = store
        .load_guarded_with_binding(guard)
        .map_err(|e| InstallerExecutionError::InstallFilesystem(e.code()))?;
    if observed.as_ref().map(|(receipt, _)| receipt) != expected {
        return Err(InstallerExecutionError::InvalidIntent);
    }
    Ok(observed.map(|(_, binding)| binding))
}

fn verify(
    store: &InstallReceiptStore,
    guard: &InstallProcessGuard,
    programs: &impl InstallerProgramPort,
    current: Option<&InstallReceipt>,
    binding: Option<InstallReceiptBinding>,
    planned: Option<&InstallReceipt>,
) -> Result<(), InstallerExecutionError> {
    if check_current(store, guard, current)? != binding
        || current.is_some_and(|receipt| {
            receipt.manual_recovery_required()
                || (receipt.state().is_terminal()
                    && receipt.first_install_reentry_target() != Some(programs.target_product()))
                || (receipt.operation_kind() == InstallOperationKind::FirstInstall
                    && receipt.target_product() != Some(programs.target_product()))
        })
    {
        return Err(InstallerExecutionError::InvalidIntent);
    }
    programs.verify_first_install_material(store, current, planned)?;
    match current {
        None => store.verify_first_publication(),
        Some(receipt)
            if receipt.operation_kind() == InstallOperationKind::FirstInstall
                && receipt.previous_operation_id().is_none() =>
        {
            store.verify_install_only_root()
        }
        Some(_) => Ok(()),
    }
    .map_err(|e| InstallerExecutionError::InstallFilesystem(e.code()))?;
    maintenance_inspection::require_no_maintenance(store)?;
    if check_current(store, guard, current)? != binding {
        return Err(InstallerExecutionError::InvalidIntent);
    }
    Ok(())
}

pub(super) fn plan(
    intent: AuthorizedInstallerIntent,
    store: &InstallReceiptStore,
    guard: &InstallProcessGuard,
    current: Option<&InstallReceipt>,
    programs: &impl InstallerProgramPort,
    preflight: &mut impl InstallerPreflightPort,
    operation_ids: &mut impl InstallerOperationIdSource,
) -> Result<InstallReceipt, InstallerExecutionError> {
    match (
        intent.action(),
        current.map(|r| (r.operation_kind(), r.state())),
    ) {
        (
            InstallerAction::BeginFirstInstall,
            None | Some((InstallOperationKind::RemovePrograms, InstallState::Completed)),
        )
        | (
            InstallerAction::RetryOperation,
            Some((
                InstallOperationKind::FirstInstall,
                InstallState::AbortedPreserved | InstallState::RolledBack,
            )),
        ) => {}
        _ => return Err(InstallerExecutionError::InvalidIntent),
    }
    let check = |planned| {
        verify(
            store,
            guard,
            programs,
            current,
            intent.first_install_binding(),
            planned,
        )
    };
    check(None)?;
    let target = programs.target_product().clone();
    preflight.inspect_preflight(&target)?;
    check(None)?;
    let receipt = InstallReceipt::new(
        operation_ids.next_operation_id()?,
        current.map(|r| r.operation_id().to_owned()),
        InstallOperationKind::FirstInstall,
        store.root_identity().clone(),
        None,
        Some(target),
    )
    .map_err(|_| InstallerExecutionError::InvalidState)?;
    check(Some(&receipt))?;
    Ok(receipt)
}

pub(super) fn inspect_preflight(
    store: &InstallReceiptStore,
    guard: &InstallProcessGuard,
    receipt: &InstallReceipt,
    programs: &impl InstallerProgramPort,
    preflight: &mut impl InstallerPreflightPort,
) -> Result<InstallerPreflightEvidence, InstallerExecutionError> {
    if ordinary_maintenance::applies(receipt.operation_kind()) {
        return ordinary_maintenance::inspect_preflight(store, guard, receipt, programs, preflight);
    }
    if receipt.operation_kind() != InstallOperationKind::FirstInstall {
        return preflight.inspect_preflight(programs.target_product());
    }
    let binding = check_current(store, guard, Some(receipt))?;
    let check = || verify(store, guard, programs, Some(receipt), binding, None);
    check()?;
    let evidence = preflight.inspect_preflight(programs.target_product())?;
    check()?;
    Ok(evidence)
}
