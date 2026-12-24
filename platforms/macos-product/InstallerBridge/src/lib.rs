//! Versioned native bridge between the AppKit Installer and the Rust driver/executor.

#![deny(unsafe_op_in_unsafe_fn)]

use std::path::Path;

use radishlex_ime_product_install::{
    inspect_install_status, InstallOperationKind, InstallReceipt, InstallReceiptStore,
    InstallState, InstallStatusDecision, InstallStatusResult, ProductArtifactIdentity,
    VerifiedInstallRoot,
};
use radishlex_ime_product_upgrade::{
    ProductRelease as UpgradeProductRelease, UpgradeCandidateValidationReport,
    UpgradeCoordinatorCheckpoint, UpgradePostSwitchValidationReport,
    UpgradeRollbackValidationEvidence,
};
use radishlex_macos_installer_driver::{
    authorize_installer_action, AuthorizedInstallerIntent, InstallerAction,
    InstallerAuthorizationError, InstallerManualPrompt, InstallerProductSituation,
    InstallerStableError, InstallerUserAuthorization, InstallerViewPhase, InstallerViewSnapshot,
    INSTALLER_VIEW_CONTRACT_VERSION,
};
use radishlex_macos_installer_executor::{
    execute_authorized_intent_with_upgrade_bootstrap,
    inspect_installer_view_with_recovery as inspect_installer_view, InstallerExecutionError,
    InstallerExecutionSummary, InstallerOperationIdSource, InstallerPreflightPort,
    InstallerProgramPort, SystemInstallerOperationIdSource, UpgradeCoordinatorPort,
};
use radishlex_macos_product_install::{CodeSignatureRequirements, MacOsProductInstallAdapter};
use radishlex_macos_upgrade_coordinator::{
    MacOsProductPreflightAdapter, MacOsUpgradeCoordinatorAdapter,
};

mod bootstrap;
mod maintenance;
mod preparation;
mod prepared;
use bootstrap::InstallerBootstrapContext;
#[cfg(test)]
use bootstrap::InstallerBootstrapError;

pub const INSTALLER_BRIDGE_CONTRACT_VERSION: u32 = 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallerBridgeDispatch {
    Refreshed(InstallerViewSnapshot),
    Executed(InstallerExecutionSummary),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallerBridgeError {
    Authorization(InstallerAuthorizationError),
    Execution(InstallerExecutionError),
    Prepared(radishlex_macos_installer_executor::PreparationExecutionError),
    Cancellation(radishlex_macos_installer_executor::CancellationExecutionError),
}

#[allow(clippy::too_many_arguments)]
pub fn dispatch_installer_action<P, F, I, U>(
    data_root: impl AsRef<Path>,
    expected_owner_id: u32,
    product_situation: InstallerProductSituation,
    initial: AuthorizedInstallerIntent,
    authorization: InstallerUserAuthorization,
    install_store: &InstallReceiptStore,
    programs: &mut P,
    preflight: &mut F,
    operation_ids: &mut I,
    upgrade: &mut U,
) -> Result<InstallerBridgeDispatch, InstallerBridgeError>
where
    P: InstallerProgramPort,
    F: InstallerPreflightPort,
    I: InstallerOperationIdSource,
    U: UpgradeCoordinatorPort,
{
    let data_root = data_root.as_ref();
    let action = initial.action();
    let intent = if action == InstallerAction::BeginFirstInstall
        && initial.first_install_binding().is_none()
    {
        // The missing-root authorization was obtained before exclusive creation.
        // An unreceipted root can never issue a second authorization. The
        // executor requires the creator's pinned store under the outer guard.
        if !authorization.explicit_action_confirmed
            || product_situation != InstallerProductSituation::NotInstalled
            || inspect_install_status(data_root, expected_owner_id).decision()
                != InstallStatusDecision::ReadyNoInstallState
        {
            return Err(InstallerBridgeError::Authorization(
                InstallerAuthorizationError::ActionNotOffered,
            ));
        }
        initial
    } else {
        let snapshot = inspect_installer_view(data_root, expected_owner_id, product_situation);
        let intent = authorize_installer_action(snapshot, action, authorization)
            .map_err(InstallerBridgeError::Authorization)?;
        if action == InstallerAction::Refresh {
            return Ok(InstallerBridgeDispatch::Refreshed(snapshot));
        }
        if initial != intent
            && [initial, intent].iter().any(|item| {
                matches!(
                    item.operation_kind(),
                    Some(
                        InstallOperationKind::FirstInstall
                            | InstallOperationKind::Repair
                            | InstallOperationKind::RemovePrograms
                    )
                )
            })
        {
            return Err(InstallerBridgeError::Authorization(
                InstallerAuthorizationError::ActionNotOffered,
            ));
        }
        intent
    };
    execute_authorized_intent_with_upgrade_bootstrap(
        intent,
        install_store,
        data_root,
        expected_owner_id,
        programs,
        preflight,
        operation_ids,
        upgrade,
    )
    .map(InstallerBridgeDispatch::Executed)
    .map_err(InstallerBridgeError::Execution)
}

#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RadishLexInstallerBridgeSnapshotV1 {
    pub contract_version: u32,
    pub phase: u32,
    pub primary_action: u32,
    pub secondary_action: u32,
    pub stable_error: u32,
    pub operation_kind: u32,
    pub receipt_state: u32,
    pub progress_step: u32,
    pub manual_prompt: u32,
}

pub const fn encode_installer_snapshot(
    snapshot: InstallerViewSnapshot,
) -> RadishLexInstallerBridgeSnapshotV1 {
    RadishLexInstallerBridgeSnapshotV1 {
        contract_version: snapshot.version(),
        phase: phase_value(snapshot.phase()),
        primary_action: action_value(snapshot.primary_action()),
        secondary_action: action_value(snapshot.secondary_action()),
        stable_error: error_value(snapshot.stable_error()),
        operation_kind: operation_value(snapshot.operation_kind()),
        receipt_state: state_value(snapshot.receipt_state()),
        progress_step: snapshot.progress_step() as u32,
        manual_prompt: prompt_value(snapshot.manual_prompt()),
    }
}

#[no_mangle]
pub extern "C" fn radishlex_installer_bridge_contract_version() -> u32 {
    INSTALLER_BRIDGE_CONTRACT_VERSION
}

#[no_mangle]
pub extern "C" fn radishlex_installer_bridge_snapshot_v1() -> RadishLexInstallerBridgeSnapshotV1 {
    production_snapshot()
}

#[no_mangle]
pub extern "C" fn radishlex_installer_bridge_perform_v1(
    action: u32,
    authorization_flags: u32,
) -> RadishLexInstallerBridgeSnapshotV1 {
    let displayed = maintenance::take_displayed();
    let Some(action) = decode_action(action) else {
        return unavailable_snapshot(InstallerStableError::UnknownDriverResult);
    };
    let Some(authorization) = decode_authorization(authorization_flags) else {
        return unavailable_snapshot(InstallerStableError::UnknownDriverResult);
    };
    production_perform(action, authorization, displayed)
}

fn production_snapshot() -> RadishLexInstallerBridgeSnapshotV1 {
    maintenance::take_displayed();
    match ProductionInstallerEnvironment::discover() {
        Ok(environment) => maintenance::present(&environment),
        Err(error) => unavailable_snapshot(error),
    }
}

fn production_perform(
    action: InstallerAction,
    authorization: InstallerUserAuthorization,
    displayed: Option<maintenance::Displayed>,
) -> RadishLexInstallerBridgeSnapshotV1 {
    if action == InstallerAction::Refresh {
        return production_snapshot();
    }
    let environment = match ProductionInstallerEnvironment::discover() {
        Ok(environment) => environment,
        Err(error) => return unavailable_snapshot(error),
    };
    let intent = match authorize_installer_action(environment.snapshot, action, authorization) {
        Ok(intent) => intent,
        Err(_) => return unavailable_snapshot(InstallerStableError::UnknownDriverResult),
    };
    let installer_pin = match maintenance::confirm(displayed, &environment, intent) {
        Ok(pin) => pin,
        Err(error) => {
            return encode_installer_snapshot(
                environment.snapshot.with_recovery_inspection_error(error),
            )
        }
    };
    // Validate the host assembly before creating a private first-install
    // root. The actual process and capacity inspection still runs under lock.
    let mut preflight =
        match MacOsProductPreflightAdapter::load(&environment.context.product_root()) {
            Ok(preflight) => preflight,
            Err(_) => {
                return unavailable_snapshot(InstallerStableError::ProductIdentityUnavailable)
            }
        };
    let mut programs = match environment.load_program_adapter(action) {
        Ok(programs) => programs,
        Err(_) => {
            return unavailable_snapshot(InstallerStableError::ProductIdentityUnavailable);
        }
    };
    if let Some(pin) = installer_pin {
        if programs.bind_maintenance_installer(&pin).is_err() {
            return encode_installer_snapshot(
                environment.snapshot.with_recovery_inspection_error(
                    InstallerStableError::ProductIdentityUnavailable,
                ),
            );
        }
    }
    let store_result =
        if action == InstallerAction::ContinuePreparedUpgrade || preparation::is_action(action) {
            VerifiedInstallRoot::verify(
                environment.context.data_root(),
                environment.context.owner_id(),
            )
            .and_then(InstallReceiptStore::open_existing)
            .map_err(|_| ())
        } else {
            programs.open_install_store().map_err(|_| ())
        };
    let store = match store_result {
        Ok(store) => store,
        Err(_) => return unavailable_snapshot(InstallerStableError::UnknownDriverResult),
    };
    if preparation::is_action(action) {
        let result = preparation::dispatch(
            &store,
            &programs,
            &mut preflight,
            &environment.context.product_root(),
            action,
            authorization,
        );
        return project_action_result(result, production_snapshot());
    }
    let mut operation_ids = SystemInstallerOperationIdSource;
    if action == InstallerAction::ContinuePreparedUpgrade {
        let result = prepared::dispatch(
            &store,
            &mut programs,
            &mut preflight,
            &environment.context.product_root(),
            authorization,
        );
        return project_action_result(result, production_snapshot());
    }
    let mut upgrade = if intent.operation_kind() == Some(InstallOperationKind::Upgrade) {
        let current = match store.load_for_recovery_inspection() {
            Ok(Some(receipt)) => receipt,
            _ => return unavailable_snapshot(InstallerStableError::UnknownDriverResult),
        };
        let source_root = match select_upgrade_source_root(&current, |source| {
            programs.upgrade_source_product_root(source)
        }) {
            Ok(source_root) => source_root,
            Err(error) => return unavailable_snapshot(error),
        };
        let adapter = match MacOsUpgradeCoordinatorAdapter::load(
            source_root,
            &environment.context.product_root(),
        ) {
            Ok(adapter) => adapter,
            Err(_) => {
                return unavailable_snapshot(InstallerStableError::ProductIdentityUnavailable)
            }
        };
        ProductionUpgradePort::Available(Box::new(adapter))
    } else {
        ProductionUpgradePort::Unavailable
    };
    let result = dispatch_installer_action(
        environment.context.data_root(),
        environment.context.owner_id(),
        environment.product_situation,
        intent,
        authorization,
        &store,
        &mut programs,
        &mut preflight,
        &mut operation_ids,
        &mut upgrade,
    );
    project_action_result(result, production_snapshot())
}

fn project_action_result<T>(
    result: Result<T, InstallerBridgeError>,
    mut refreshed: RadishLexInstallerBridgeSnapshotV1,
) -> RadishLexInstallerBridgeSnapshotV1 {
    let Err(error) = result else {
        return refreshed;
    };
    maintenance::take_displayed();
    let failure_code = match error {
        InstallerBridgeError::Authorization(_) => "authorization_failed",
        InstallerBridgeError::Execution(error) => error.code(),
        InstallerBridgeError::Prepared(error) => error.code(),
        InstallerBridgeError::Cancellation(error) => error.code(),
    };
    eprintln!("RadishLex Installer action failed: {failure_code}");

    // A receipt describes durable progress, not the outcome of this action.
    // Keep that progress visible without offering another mutation after failure.
    refreshed.phase = phase_value(InstallerViewPhase::Blocked);
    refreshed.primary_action = action_value(InstallerAction::Refresh);
    refreshed.secondary_action = action_value(InstallerAction::None);
    refreshed.manual_prompt = prompt_value(InstallerManualPrompt::None);
    if refreshed.stable_error == error_value(InstallerStableError::None) {
        refreshed.stable_error = error_value(InstallerStableError::UnknownDriverResult);
    }
    refreshed
}

struct ProductionInstallerEnvironment {
    fresh_root: bool,
    context: InstallerBootstrapContext,
    requirements: CodeSignatureRequirements,
    target_product: ProductArtifactIdentity,
    product_situation: InstallerProductSituation,
    snapshot: InstallerViewSnapshot,
}

impl ProductionInstallerEnvironment {
    fn discover() -> Result<Self, InstallerStableError> {
        let context = InstallerBootstrapContext::discover()
            .map_err(|_| InstallerStableError::ProductIdentityUnavailable)?;
        let requirements = context
            .release_requirements()
            .map_err(|_| InstallerStableError::ProductIdentityUnavailable)?;
        let target_product = MacOsProductInstallAdapter::inspect_payload_product(
            &context.payload_root(),
            requirements.clone(),
        )
        .map_err(|_| InstallerStableError::ProductIdentityUnavailable)?;
        let status = inspect_install_status(context.data_root(), context.owner_id());
        let fresh_root = status.decision() == InstallStatusDecision::ReadyFirstLaunch;
        let blocked = inspect_installer_view(
            context.data_root(),
            context.owner_id(),
            InstallerProductSituation::IdentityUnavailable,
        );
        if blocked.offers(InstallerAction::ContinuePreparedUpgrade) {
            let result = MacOsProductInstallAdapter::load(
                &context.payload_root(),
                context.user_home(),
                context.owner_id(),
                requirements.clone(),
            )
            .map_err(|_| InstallerStableError::ProductIdentityUnavailable)
            .and_then(|adapter| {
                let store = VerifiedInstallRoot::verify(context.data_root(), context.owner_id())
                    .and_then(InstallReceiptStore::open_existing)
                    .map_err(|_| InstallerStableError::InvalidReceipt)?;
                let observation =
                    radishlex_macos_installer_executor::inspect_prepared_upgrade_continuation(
                        &store,
                    )
                    .map_err(|_| InstallerStableError::InvalidReceipt)?
                    .ok_or(InstallerStableError::InvalidReceipt)?;
                if adapter.target_product() != &target_product {
                    return Err(InstallerStableError::ProductIdentityUnavailable);
                }
                adapter
                    .verify_prepared_upgrade_material_readonly(observation.install_receipt())
                    .map_err(|_| InstallerStableError::ProductIdentityUnavailable)?;
                if radishlex_macos_installer_executor::inspect_prepared_upgrade_continuation(&store)
                    .map_err(|_| InstallerStableError::InvalidReceipt)?
                    .as_ref()
                    != Some(&observation)
                {
                    return Err(InstallerStableError::RootIdentityChanged);
                }
                Ok(())
            });
            let snapshot = match result {
                Ok(()) => blocked,
                Err(error) => blocked.with_recovery_inspection_error(error),
            };
            return Ok(Self {
                fresh_root,
                context,
                requirements,
                target_product,
                product_situation: InstallerProductSituation::IdentityUnavailable,
                snapshot,
            });
        }
        if matches!(
            blocked.phase(),
            InstallerViewPhase::PreparingSource
                | InstallerViewPhase::CancellationRequested
                | InstallerViewPhase::CancellationFinishingSource
                | InstallerViewPhase::CancellationPreserving
        ) {
            let result =
                Self::preparation_view(&context, requirements.clone(), &target_product, blocked);
            let snapshot = match result {
                Ok(view) => view,
                Err(error) => blocked.with_recovery_inspection_error(error),
            };
            return Ok(Self {
                fresh_root,
                context,
                requirements,
                target_product,
                product_situation: InstallerProductSituation::IdentityUnavailable,
                snapshot,
            });
        }
        if status.decision() == InstallStatusDecision::FailedClosed
            || blocked.stable_error() == InstallerStableError::OperationActive
        {
            return Ok(Self {
                fresh_root,
                context,
                requirements,
                target_product,
                product_situation: InstallerProductSituation::IdentityUnavailable,
                snapshot: blocked,
            });
        }
        let product_situation =
            inspect_product_situation(&context, requirements.clone(), &target_product, status)?;
        let mut snapshot =
            inspect_installer_view(context.data_root(), context.owner_id(), product_situation);
        if (snapshot.operation_kind() == Some(InstallOperationKind::FirstInstall)
            || maintenance::offered(snapshot))
            && (inspect_install_status(context.data_root(), context.owner_id()) != status
                || (maintenance::offered(snapshot)
                    && snapshot.maintenance_binding() != status.receipt_binding()))
        {
            return Err(InstallerStableError::RootIdentityChanged);
        }
        // WAL preparation is the sole production upgrade entry. A missing or
        // invalid preparation prerequisite cannot expose the old bootstrap.
        if snapshot.offers(InstallerAction::BeginUpgrade)
            || (snapshot.offers(InstallerAction::RetryOperation)
                && product_situation == InstallerProductSituation::OlderReleaseInstalled)
        {
            snapshot = match Self::preparation_view(
                &context,
                requirements.clone(),
                &target_product,
                snapshot,
            ) {
                Ok(view) => view,
                Err(error) => snapshot.with_recovery_inspection_error(error),
            };
        }
        Ok(Self {
            fresh_root,
            context,
            requirements,
            target_product,
            product_situation,
            snapshot,
        })
    }

    fn preparation_view(
        context: &InstallerBootstrapContext,
        requirements: CodeSignatureRequirements,
        target: &ProductArtifactIdentity,
        view: InstallerViewSnapshot,
    ) -> Result<InstallerViewSnapshot, InstallerStableError> {
        let programs = MacOsProductInstallAdapter::load(
            &context.payload_root(),
            context.user_home(),
            context.owner_id(),
            requirements,
        )
        .map_err(|_| InstallerStableError::ProductIdentityUnavailable)?;
        if programs.target_product() != target {
            return Err(InstallerStableError::ProductIdentityUnavailable);
        }
        let store = VerifiedInstallRoot::verify(context.data_root(), context.owner_id())
            .and_then(InstallReceiptStore::open_existing)
            .map_err(|_| InstallerStableError::InvalidReceipt)?;
        preparation::project(&store, &programs, &context.product_root(), view)
    }

    fn load_program_adapter(
        &self,
        action: InstallerAction,
    ) -> Result<MacOsProductInstallAdapter, ()> {
        let result = if action == InstallerAction::BeginFirstInstall && self.fresh_root {
            MacOsProductInstallAdapter::prepare_first_install(
                &self.context.payload_root(),
                self.context.user_home(),
                self.context.owner_id(),
                self.requirements.clone(),
            )
        } else {
            MacOsProductInstallAdapter::load(
                &self.context.payload_root(),
                self.context.user_home(),
                self.context.owner_id(),
                self.requirements.clone(),
            )
        };
        let adapter = result.map_err(|_| ())?;
        if adapter.target_product() != &self.target_product {
            return Err(());
        }
        Ok(adapter)
    }
}

fn inspect_product_situation(
    context: &InstallerBootstrapContext,
    requirements: CodeSignatureRequirements,
    target_product: &ProductArtifactIdentity,
    status: InstallStatusResult,
) -> Result<InstallerProductSituation, InstallerStableError> {
    match status.decision() {
        // Maintenance and handoff states were handled before this ordinary
        // route. Never infer ownership of a prior empty or populated root.
        InstallStatusDecision::ReadyNoInstallState => {
            return Err(InstallerStableError::ManualRecoveryRequired);
        }
        InstallStatusDecision::ReadyFirstLaunch => {
            let absent = MacOsProductInstallAdapter::first_install_targets_are_absent(
                context.user_home(),
                context.owner_id(),
            )
            .map_err(|_| InstallerStableError::ProductIdentityUnavailable)?;
            return if absent {
                Ok(InstallerProductSituation::NotInstalled)
            } else {
                Err(InstallerStableError::ManualRecoveryRequired)
            };
        }
        InstallStatusDecision::OperationInProgress
            if status.operation_kind() != Some(InstallOperationKind::FirstInstall) =>
        {
            return Ok(InstallerProductSituation::IdentityUnavailable);
        }
        InstallStatusDecision::FailedClosed => return Err(InstallerStableError::InvalidReceipt),
        _ => {}
    }
    let mut adapter = MacOsProductInstallAdapter::load(
        &context.payload_root(),
        context.user_home(),
        context.owner_id(),
        requirements,
    )
    .map_err(|_| InstallerStableError::ProductIdentityUnavailable)?;
    if adapter.target_product() != target_product {
        return Err(InstallerStableError::ProductIdentityUnavailable);
    }
    let store = adapter
        .open_install_store()
        .map_err(|_| InstallerStableError::InvalidReceipt)?;
    let receipt = store
        .load_for_product_inspection(status)
        .map_err(|_| InstallerStableError::InvalidReceipt)?;
    let expected = receipt.installed_product();
    let Some(installed) = expected else {
        adapter
            .verify_first_install_material(&store, Some(&receipt), None)
            .map_err(|_| InstallerStableError::ManualRecoveryRequired)?;
        return Ok(if receipt.state().is_terminal() {
            InstallerProductSituation::NotInstalled
        } else {
            InstallerProductSituation::IdentityUnavailable
        });
    };
    adapter
        .verify_installed_product(expected)
        .map_err(|_| InstallerStableError::ProductIdentityUnavailable)?;
    let installed_release = installed.release();
    let target_release = target_product.release();
    if installed_release == target_release {
        Ok(InstallerProductSituation::MatchingReleaseInstalled)
    } else if installed_release.build_number() < target_release.build_number() {
        Ok(InstallerProductSituation::OlderReleaseInstalled)
    } else if installed_release.build_number() > target_release.build_number() {
        Ok(InstallerProductSituation::NewerReleaseInstalled)
    } else {
        Err(InstallerStableError::ProductIdentityUnavailable)
    }
}

fn select_upgrade_source_root<'a>(
    receipt: &InstallReceipt,
    lookup: impl FnOnce(&ProductArtifactIdentity) -> Option<&'a Path>,
) -> Result<&'a Path, InstallerStableError> {
    let source = if !receipt.state().is_terminal()
        && receipt.operation_kind() == InstallOperationKind::Upgrade
    {
        receipt.source_product()
    } else {
        receipt.installed_product()
    }
    .ok_or(InstallerStableError::ProductIdentityUnavailable)?;
    lookup(source).ok_or(InstallerStableError::DriverUnavailable)
}

#[derive(Debug)]
enum ProductionUpgradePort {
    Available(Box<MacOsUpgradeCoordinatorAdapter>),
    Unavailable,
}

impl UpgradeCoordinatorPort for ProductionUpgradePort {
    fn confirm_quiescence(&mut self, checkpoint: UpgradeCoordinatorCheckpoint) -> bool {
        match self {
            Self::Available(adapter) => adapter.confirm_quiescence(checkpoint),
            Self::Unavailable => false,
        }
    }

    fn validate_candidate(
        &mut self,
        target_release: &UpgradeProductRelease,
        target_schema_version: i64,
    ) -> UpgradeCandidateValidationReport {
        match self {
            Self::Available(adapter) => {
                adapter.validate_candidate(target_release, target_schema_version)
            }
            Self::Unavailable => UpgradeCandidateValidationReport::manager_failed(),
        }
    }

    fn validate_post_switch(
        &mut self,
        target_release: &UpgradeProductRelease,
        target_schema_version: i64,
    ) -> UpgradePostSwitchValidationReport {
        match self {
            Self::Available(adapter) => {
                adapter.validate_post_switch(target_release, target_schema_version)
            }
            Self::Unavailable => UpgradePostSwitchValidationReport::manager_failed(),
        }
    }

    fn validate_restored_source(
        &mut self,
        source_release: &UpgradeProductRelease,
        source_schema_version: i64,
    ) -> Option<UpgradeRollbackValidationEvidence> {
        match self {
            Self::Available(adapter) => {
                adapter.validate_restored_source(source_release, source_schema_version)
            }
            Self::Unavailable => None,
        }
    }
}

fn decode_action(value: u32) -> Option<InstallerAction> {
    match value {
        1 => Some(InstallerAction::Refresh),
        2 => Some(InstallerAction::BeginFirstInstall),
        3 => Some(InstallerAction::BeginUpgrade),
        4 => Some(InstallerAction::BeginRepair),
        5 => Some(InstallerAction::ConfirmQuiescence),
        6 => Some(InstallerAction::ResumeOperation),
        7 => Some(InstallerAction::RetryOperation),
        8 => Some(InstallerAction::RemovePrograms),
        9 => Some(InstallerAction::AbortPreSwitchUpgrade),
        10 => Some(InstallerAction::ContinuePreparedUpgrade),
        11 => Some(InstallerAction::BeginSourcePreparation),
        12 => Some(InstallerAction::ResumeSourcePreparation),
        13 => Some(InstallerAction::PreservePreparationCancellation),
        _ => None,
    }
}

fn decode_authorization(flags: u32) -> Option<InstallerUserAuthorization> {
    const EXPLICIT: u32 = 1 << 0;
    const DATA_RETENTION: u32 = 1 << 1;
    const NEUTRAL_INPUT_SOURCE: u32 = 1 << 2;
    const MANAGER_CLOSED: u32 = 1 << 3;
    const KNOWN: u32 = EXPLICIT | DATA_RETENTION | NEUTRAL_INPUT_SOURCE | MANAGER_CLOSED;
    if flags & !KNOWN != 0 {
        return None;
    }
    Some(InstallerUserAuthorization {
        explicit_action_confirmed: flags & EXPLICIT != 0,
        data_retention_acknowledged: flags & DATA_RETENTION != 0,
        neutral_input_source_selected: flags & NEUTRAL_INPUT_SOURCE != 0,
        manager_closed: flags & MANAGER_CLOSED != 0,
    })
}

fn unavailable_snapshot(error: InstallerStableError) -> RadishLexInstallerBridgeSnapshotV1 {
    RadishLexInstallerBridgeSnapshotV1 {
        contract_version: INSTALLER_VIEW_CONTRACT_VERSION,
        phase: phase_value(InstallerViewPhase::Blocked),
        primary_action: action_value(InstallerAction::Refresh),
        secondary_action: action_value(InstallerAction::None),
        stable_error: error_value(error),
        operation_kind: 0,
        receipt_state: 0,
        progress_step: 0,
        manual_prompt: prompt_value(InstallerManualPrompt::None),
    }
}

const fn phase_value(phase: InstallerViewPhase) -> u32 {
    match phase {
        InstallerViewPhase::Ready => 1,
        InstallerViewPhase::AwaitingUserAction => 2,
        InstallerViewPhase::InProgress => 3,
        InstallerViewPhase::Completed => 4,
        InstallerViewPhase::RecoveryAvailable => 5,
        InstallerViewPhase::Blocked => 6,
        InstallerViewPhase::PreparingSource => 7,
        InstallerViewPhase::CancellationRequested => 8,
        InstallerViewPhase::CancellationFinishingSource => 9,
        InstallerViewPhase::CancellationPreserving => 10,
        InstallerViewPhase::CancellationAwaitingQualification => 11,
        InstallerViewPhase::CancellationCompleted => 12,
    }
}

const fn action_value(action: InstallerAction) -> u32 {
    match action {
        InstallerAction::None => 0,
        InstallerAction::Refresh => 1,
        InstallerAction::BeginFirstInstall => 2,
        InstallerAction::BeginUpgrade => 3,
        InstallerAction::BeginRepair => 4,
        InstallerAction::ConfirmQuiescence => 5,
        InstallerAction::ResumeOperation => 6,
        InstallerAction::RetryOperation => 7,
        InstallerAction::RemovePrograms => 8,
        InstallerAction::AbortPreSwitchUpgrade => 9,
        InstallerAction::ContinuePreparedUpgrade => 10,
        InstallerAction::BeginSourcePreparation => 11,
        InstallerAction::ResumeSourcePreparation => 12,
        InstallerAction::PreservePreparationCancellation => 13,
    }
}

const fn error_value(error: InstallerStableError) -> u32 {
    match error {
        InstallerStableError::None => 0,
        InstallerStableError::OperationActive => 1,
        InstallerStableError::UnsafeDataRoot => 2,
        InstallerStableError::UnsafeStateDirectory => 3,
        InstallerStableError::InterruptedReceipt => 4,
        InstallerStableError::InvalidReceipt => 5,
        InstallerStableError::UnexpectedStateObject => 6,
        InstallerStableError::RootIdentityChanged => 7,
        InstallerStableError::Io => 8,
        InstallerStableError::InstalledReleaseIsNewer => 9,
        InstallerStableError::ProductIdentityUnavailable => 10,
        InstallerStableError::ManualRecoveryRequired => 11,
        InstallerStableError::DriverUnavailable => 12,
        InstallerStableError::UnknownDriverResult => 13,
    }
}

const fn prompt_value(prompt: InstallerManualPrompt) -> u32 {
    match prompt {
        InstallerManualPrompt::None => 0,
        InstallerManualPrompt::SelectNeutralInputSourceAndCloseManager => 1,
    }
}

const fn operation_value(operation: Option<InstallOperationKind>) -> u32 {
    match operation {
        None => 0,
        Some(InstallOperationKind::FirstInstall) => 1,
        Some(InstallOperationKind::Upgrade) => 2,
        Some(InstallOperationKind::Repair) => 3,
        Some(InstallOperationKind::RemovePrograms) => 4,
    }
}

const fn state_value(state: Option<InstallState>) -> u32 {
    match state {
        None => 0,
        Some(InstallState::Prepared) => 1,
        Some(InstallState::Quiesced) => 2,
        Some(InstallState::TargetStaged) => 3,
        Some(InstallState::SourcePreserved) => 4,
        Some(InstallState::ManagerCommitted) => 5,
        Some(InstallState::ProgramsCommitted) => 6,
        Some(InstallState::DataCoordinating) => 7,
        Some(InstallState::DataSettled) => 8,
        Some(InstallState::FinalVerified) => 9,
        Some(InstallState::Completed) => 10,
        Some(InstallState::AbortedPreserved) => 11,
        Some(InstallState::RollbackRequired) => 12,
        Some(InstallState::ProgramsRestored) => 13,
        Some(InstallState::RolledBack) => 14,
    }
}

#[cfg(test)]
mod tests;
