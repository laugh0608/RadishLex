//! Restartable execution of authorized RadishLex macOS Installer intents.

#![forbid(unsafe_code)]

use std::fmt;
use std::path::Path;

use radishlex_ime_product_install::{
    commit_program_removal, commit_program_target, finish_source_preservation,
    finish_target_staging, preserve_program_source, resume_install_finalization,
    InstallFilesystemErrorCode, InstallFinalizationError, InstallFinalizationPort,
    InstallOperationKind, InstallProcessGuard, InstallProgramValidationPort, InstallReceipt,
    InstallReceiptStore, InstallState, ProductArtifactIdentity, ProgramComponent,
    ProgramSwitchErrorCode, ProgramSwitchStore,
};
pub use radishlex_ime_product_upgrade::UpgradeCoordinatorPort;
use radishlex_ime_product_upgrade::{UpgradeProcessGuard, UpgradeReceipt, UpgradeReceiptStore};
use radishlex_macos_installer_driver::{AuthorizedInstallerIntent, InstallerAction};
use radishlex_macos_product_install::{MacOsInstallAdapterErrorCode, MacOsProductInstallAdapter};
use radishlex_macos_product_install_coordinator::{
    resume_install_data_coordination, resume_upgrade_install_finalization,
    InstallDataCoordinationDisposition, InstallDataCoordinationError,
    InstallProductFinalizationError,
};
use radishlex_macos_upgrade_coordinator::{MacOsProductPreflightAdapter, MacOsUpgradeAdapterError};

mod bootstrap;
mod cancellation_authorization;
mod cancellation_execution;
mod cancellation_observation;
mod first_install;
mod maintenance_inspection;
mod ordinary_maintenance;
mod preparation_continuation;
mod prepared_execution;
pub use prepared_execution::{
    authorize_prepared_upgrade_resume, continue_prepared_upgrade,
    inspect_prepared_upgrade_continuation, resume_prepared_upgrade, PreparedUpgradeData,
    PreparedUpgradeObservation, PreparedUpgradeResumeAuthorization, PreparedUpgradeSummary,
};
mod preparation_execution;
mod preparation_inspection;
pub use preparation_continuation::{
    admit_prepared_continuation, authorize_prepared_continuation,
    PreparedContinuationAuthorization, PreparedContinuationTask,
};
pub use preparation_inspection::{inspect_source_preparation, SourcePreparationObservation};
mod recovery;
pub use bootstrap::{
    bootstrap_upgrade_receipt, BootstrappedUpgradeReceipt, UpgradeBootstrapError,
    UpgradeBootstrapErrorCode,
};
pub use cancellation_authorization::{
    authorize_cancellation_release, CancellationQuiescenceFailure, CancellationTaskAuthorization,
    CancellationTaskAuthorizationError, CancellationTaskControl,
    MacOsCancellationQuiescenceAuthority,
};
pub use cancellation_execution::{
    authorize_cancellation_preservation, finish_preparation_cancellation,
    preserve_preparation_cancellation, CancellationExecutionError,
    CancellationPreservationAuthorization,
};
pub use cancellation_observation::{
    CancellationProductObservationFailure, CancellationQuiescenceAuthority,
    MacOsCancellationProductAuthority,
};
pub use preparation_execution::{
    authorize_preparation_resume, authorize_source_preparation, prepare_upgrade_source,
    PreparationExecutionError, PreparationTaskAuthorization, PreparationTaskAuthorizationError,
    PreparationTaskControl,
};
mod preparation_rebinding;
pub use preparation_rebinding::rebind_prepared_upgrade;
pub use recovery::inspect_installer_view_with_recovery;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstallerPreflightEvidence {
    available_bytes: u64,
}

impl InstallerPreflightEvidence {
    pub fn new(available_bytes: u64) -> Result<Self, InstallerExecutionError> {
        if available_bytes == 0 {
            return Err(InstallerExecutionError::PreflightNotProven);
        }
        Ok(Self { available_bytes })
    }

    pub const fn available_bytes(self) -> u64 {
        self.available_bytes
    }
}

pub trait InstallerPreflightPort {
    fn inspect_preflight(
        &mut self,
        target_product: &ProductArtifactIdentity,
    ) -> Result<InstallerPreflightEvidence, InstallerExecutionError>;
}

impl InstallerPreflightPort for MacOsProductPreflightAdapter {
    fn inspect_preflight(
        &mut self,
        target_product: &ProductArtifactIdentity,
    ) -> Result<InstallerPreflightEvidence, InstallerExecutionError> {
        if !self.matches_release(
            target_product.release().product_version(),
            target_product.release().build_number(),
        ) {
            return Err(InstallerExecutionError::Preflight(
                MacOsUpgradeAdapterError::ProductChanged,
            ));
        }
        let summary = self
            .inspect_preflight()
            .map_err(InstallerExecutionError::Preflight)?;
        InstallerPreflightEvidence::new(summary.available_bytes())
    }
}

pub trait InstallerOperationIdSource {
    fn next_operation_id(&mut self) -> Result<String, InstallerExecutionError>;
}

#[derive(Debug, Default)]
pub struct SystemInstallerOperationIdSource;

impl InstallerOperationIdSource for SystemInstallerOperationIdSource {
    fn next_operation_id(&mut self) -> Result<String, InstallerExecutionError> {
        let mut bytes = [0_u8; 16];
        getrandom::getrandom(&mut bytes)
            .map_err(|_| InstallerExecutionError::OperationIdUnavailable)?;
        let mut output = String::with_capacity(32);
        for byte in bytes {
            use std::fmt::Write as _;
            write!(&mut output, "{byte:02x}")
                .map_err(|_| InstallerExecutionError::OperationIdUnavailable)?;
        }
        Ok(output)
    }
}

pub trait InstallerProgramPort: InstallFinalizationPort + InstallProgramValidationPort {
    fn target_product(&self) -> &ProductArtifactIdentity;

    fn verify_maintenance_material(
        &self,
        _store: &InstallReceiptStore,
        _current: &InstallReceipt,
        _planned: Option<&InstallReceipt>,
    ) -> Result<(), InstallerExecutionError> {
        Err(InstallerExecutionError::InvalidIntent)
    }

    fn verify_first_install_material(
        &self,
        store: &InstallReceiptStore,
        current: Option<&InstallReceipt>,
        planned: Option<&InstallReceipt>,
    ) -> Result<(), InstallerExecutionError>;

    fn verify_recovery_material(
        &mut self,
        _manager: &ProgramSwitchStore,
        _input_method: &ProgramSwitchStore,
        _receipt: &InstallReceipt,
    ) -> Result<(), InstallerExecutionError> {
        Err(InstallerExecutionError::InvalidState)
    }

    fn open_program_store(
        &self,
        receipt_store: &InstallReceiptStore,
        guard: &InstallProcessGuard,
        component: ProgramComponent,
        receipt: &InstallReceipt,
    ) -> Result<ProgramSwitchStore, InstallerExecutionError>;

    fn verify_and_record_source(
        &self,
        receipt_store: &InstallReceiptStore,
        guard: &InstallProcessGuard,
        program_store: &ProgramSwitchStore,
        receipt: &mut InstallReceipt,
    ) -> Result<(), InstallerExecutionError>;

    fn prepare_and_record_staged(
        &self,
        receipt_store: &InstallReceiptStore,
        guard: &InstallProcessGuard,
        program_store: &ProgramSwitchStore,
        receipt: &mut InstallReceipt,
    ) -> Result<(), InstallerExecutionError>;
}

impl InstallerProgramPort for MacOsProductInstallAdapter {
    fn verify_maintenance_material(
        &self,
        store: &InstallReceiptStore,
        current: &InstallReceipt,
        planned: Option<&InstallReceipt>,
    ) -> Result<(), InstallerExecutionError> {
        self.recheck_maintenance_installer()
            .and_then(|()| {
                MacOsProductInstallAdapter::verify_maintenance_material(
                    self, store, current, planned,
                )
            })
            .map_err(|e| InstallerExecutionError::InstallAdapter(e.code()))
    }

    fn verify_first_install_material(
        &self,
        store: &InstallReceiptStore,
        current: Option<&InstallReceipt>,
        planned: Option<&InstallReceipt>,
    ) -> Result<(), InstallerExecutionError> {
        self.verify_first_install_material(store, current, planned)
            .map_err(|e| InstallerExecutionError::InstallAdapter(e.code()))
    }

    fn target_product(&self) -> &ProductArtifactIdentity {
        self.target_product()
    }

    fn verify_recovery_material(
        &mut self,
        manager: &ProgramSwitchStore,
        input_method: &ProgramSwitchStore,
        receipt: &InstallReceipt,
    ) -> Result<(), InstallerExecutionError> {
        for program in [manager, input_method] {
            self.verify_program_recovery_material(program, receipt)
                .map_err(|error| InstallerExecutionError::InstallAdapter(error.code()))?;
        }
        Ok(())
    }

    fn open_program_store(
        &self,
        receipt_store: &InstallReceiptStore,
        guard: &InstallProcessGuard,
        component: ProgramComponent,
        receipt: &InstallReceipt,
    ) -> Result<ProgramSwitchStore, InstallerExecutionError> {
        self.open_program_store(receipt_store, guard, component, receipt)
            .map_err(|error| InstallerExecutionError::InstallAdapter(error.code()))
    }

    fn verify_and_record_source(
        &self,
        receipt_store: &InstallReceiptStore,
        guard: &InstallProcessGuard,
        program_store: &ProgramSwitchStore,
        receipt: &mut InstallReceipt,
    ) -> Result<(), InstallerExecutionError> {
        self.verify_and_record_source(receipt_store, guard, program_store, receipt)
            .map_err(|error| InstallerExecutionError::InstallAdapter(error.code()))
    }

    fn prepare_and_record_staged(
        &self,
        receipt_store: &InstallReceiptStore,
        guard: &InstallProcessGuard,
        program_store: &ProgramSwitchStore,
        receipt: &mut InstallReceipt,
    ) -> Result<(), InstallerExecutionError> {
        self.prepare_and_record_staged(receipt_store, guard, program_store, receipt)
            .map_err(|error| InstallerExecutionError::InstallAdapter(error.code()))
    }
}

pub struct InstallerUpgradeContext<'a, P> {
    install_store: &'a InstallReceiptStore,
    install_guard: &'a InstallProcessGuard,
    upgrade_guard: &'a UpgradeProcessGuard,
    install_receipt: &'a mut InstallReceipt,
    manager: &'a ProgramSwitchStore,
    input_method: &'a ProgramSwitchStore,
    available_bytes: u64,
    programs: &'a mut P,
}

pub trait InstallerUpgradeExecution<P: InstallerProgramPort> {
    fn resume_upgrade(
        &mut self,
        context: InstallerUpgradeContext<'_, P>,
    ) -> Result<(), InstallerExecutionError>;
}

pub struct BoundUpgradeExecution<'a, U> {
    upgrade_store: &'a UpgradeReceiptStore,
    upgrade_receipt: &'a mut UpgradeReceipt,
    upgrade_port: &'a mut U,
}

impl<'a, U> BoundUpgradeExecution<'a, U> {
    pub fn new(
        upgrade_store: &'a UpgradeReceiptStore,
        upgrade_receipt: &'a mut UpgradeReceipt,
        upgrade_port: &'a mut U,
    ) -> Self {
        Self {
            upgrade_store,
            upgrade_receipt,
            upgrade_port,
        }
    }
}

impl<P, U> InstallerUpgradeExecution<P> for BoundUpgradeExecution<'_, U>
where
    P: InstallerProgramPort,
    U: UpgradeCoordinatorPort,
{
    fn resume_upgrade(
        &mut self,
        context: InstallerUpgradeContext<'_, P>,
    ) -> Result<(), InstallerExecutionError> {
        let InstallerUpgradeContext {
            install_store,
            install_guard,
            upgrade_guard,
            install_receipt,
            manager,
            input_method,
            available_bytes,
            programs,
        } = context;
        self.upgrade_store
            .verify_current(upgrade_guard, self.upgrade_receipt)
            .map_err(|error| InstallerExecutionError::UpgradeFilesystem(error.code()))?;
        if recovery::is_pre_switch_abort(self.upgrade_receipt) {
            return Err(InstallerExecutionError::InvalidIntent);
        }
        if matches!(
            install_receipt.state(),
            InstallState::DataSettled | InstallState::FinalVerified | InstallState::Completed
        ) {
            resume_upgrade_install_finalization(
                install_store,
                install_guard,
                install_receipt,
                manager,
                input_method,
                self.upgrade_store,
                upgrade_guard,
                self.upgrade_receipt,
                programs,
            )
            .map_err(InstallerExecutionError::UpgradeFinalization)?;
            return Ok(());
        }
        let summary = resume_install_data_coordination(
            install_store,
            install_guard,
            install_receipt,
            manager,
            input_method,
            self.upgrade_store,
            upgrade_guard,
            self.upgrade_receipt,
            available_bytes,
            self.upgrade_port,
            programs,
        )
        .map_err(InstallerExecutionError::DataCoordination)?;
        if summary.disposition() == InstallDataCoordinationDisposition::DataSettled {
            resume_upgrade_install_finalization(
                install_store,
                install_guard,
                install_receipt,
                manager,
                input_method,
                self.upgrade_store,
                upgrade_guard,
                self.upgrade_receipt,
                programs,
            )
            .map_err(InstallerExecutionError::UpgradeFinalization)?;
        }
        Ok(())
    }
}

#[derive(Debug, Default)]
pub struct NoUpgradeExecution;

impl<P: InstallerProgramPort> InstallerUpgradeExecution<P> for NoUpgradeExecution {
    fn resume_upgrade(
        &mut self,
        _context: InstallerUpgradeContext<'_, P>,
    ) -> Result<(), InstallerExecutionError> {
        Err(InstallerExecutionError::UpgradeContextRequired)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallerExecutionDisposition {
    AwaitingUserAction,
    Completed,
    AbortedPreserved,
    RolledBack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstallerExecutionSummary {
    disposition: InstallerExecutionDisposition,
    operation_kind: InstallOperationKind,
    state: InstallState,
}

impl InstallerExecutionSummary {
    pub const fn disposition(self) -> InstallerExecutionDisposition {
        self.disposition
    }

    pub const fn operation_kind(self) -> InstallOperationKind {
        self.operation_kind
    }

    pub const fn state(self) -> InstallState {
        self.state
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallerExecutionError {
    InvalidIntent,
    InvalidState,
    PreflightNotProven,
    OperationIdUnavailable,
    UpgradeContextRequired,
    InstallFilesystem(InstallFilesystemErrorCode),
    ProgramSwitch(ProgramSwitchErrorCode),
    InstallAdapter(MacOsInstallAdapterErrorCode),
    Preflight(MacOsUpgradeAdapterError),
    DataCoordination(InstallDataCoordinationError),
    InstallFinalization(InstallFinalizationError),
    UpgradeFinalization(InstallProductFinalizationError),
    UpgradeFilesystem(radishlex_ime_product_upgrade::UpgradeFilesystemErrorCode),
    UpgradeBootstrap(UpgradeBootstrapErrorCode),
    RecoveryEvidence(radishlex_macos_product_install::RecoveryEvidenceError),
}

impl fmt::Display for InstallerExecutionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::InvalidIntent => "Installer intent is stale or invalid",
            Self::InvalidState => "Installer transaction state is inconsistent",
            Self::PreflightNotProven => "Installer platform preflight was not proven",
            Self::OperationIdUnavailable => "Installer operation identity is unavailable",
            Self::UpgradeContextRequired => "Installer upgrade context is unavailable",
            Self::InstallFilesystem(_) => "Installer receipt filesystem failure",
            Self::ProgramSwitch(_) => "Installer program switch failure",
            Self::InstallAdapter(_) => "Installer product adapter failure",
            Self::Preflight(_) => "Installer product preflight failure",
            Self::DataCoordination(_) => "Installer data coordination failure",
            Self::InstallFinalization(_) => "Installer finalization failure",
            Self::UpgradeFinalization(_) => "Installer upgrade finalization failure",
            Self::UpgradeFilesystem(_) => "Installer upgrade receipt filesystem failure",
            Self::UpgradeBootstrap(_) => "Installer upgrade receipt bootstrap failure",
            Self::RecoveryEvidence(_) => "Installer recovery preservation evidence failure",
        })
    }
}

impl std::error::Error for InstallerExecutionError {}

impl InstallerExecutionError {
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidIntent => "invalid_intent",
            Self::InvalidState => "invalid_state",
            Self::PreflightNotProven => "preflight_not_proven",
            Self::OperationIdUnavailable => "operation_id_unavailable",
            Self::UpgradeContextRequired => "upgrade_context_required",
            Self::InstallFilesystem(_) => "install_filesystem_failure",
            Self::ProgramSwitch(_) => "program_switch_failure",
            Self::InstallAdapter(_) => "install_adapter_failure",
            Self::Preflight(_) => "preflight_failure",
            Self::DataCoordination(_) => "data_coordination_failure",
            Self::InstallFinalization(_) => "install_finalization_failure",
            Self::UpgradeFinalization(_) => "upgrade_finalization_failure",
            Self::UpgradeFilesystem(_) => "upgrade_filesystem_failure",
            Self::UpgradeBootstrap(_) => "upgrade_bootstrap_failure",
            Self::RecoveryEvidence(_) => "recovery_evidence_failure",
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn execute_authorized_intent_with_upgrade_bootstrap<P, F, I, U>(
    intent: AuthorizedInstallerIntent,
    install_store: &InstallReceiptStore,
    data_root: impl AsRef<Path>,
    expected_owner_id: u32,
    programs: &mut P,
    preflight: &mut F,
    operation_ids: &mut I,
    upgrade_port: &mut U,
) -> Result<InstallerExecutionSummary, InstallerExecutionError>
where
    P: InstallerProgramPort,
    F: InstallerPreflightPort,
    I: InstallerOperationIdSource,
    U: UpgradeCoordinatorPort,
{
    reject_dedicated_action(intent.action())?;
    let data_root = data_root.as_ref();
    if data_root.as_os_str() != install_store.data_root_path().as_os_str()
        || expected_owner_id != install_store.root_identity().owner_id()
    {
        return Err(InstallerExecutionError::InvalidIntent);
    }
    if intent.action() == InstallerAction::AbortPreSwitchUpgrade {
        return recovery::execute_pre_switch_recovery(
            intent,
            install_store,
            data_root,
            expected_owner_id,
            programs,
            preflight,
            upgrade_port,
        );
    }
    if intent.operation_kind() != Some(InstallOperationKind::Upgrade) {
        return execute_authorized_intent(
            intent,
            install_store,
            programs,
            preflight,
            operation_ids,
            &mut NoUpgradeExecution,
        );
    }
    // Ordinary v1 compatibility only. Production new upgrades enter the
    // dedicated WAL preparation path. Never release the outer guard to
    // create or reload a data receipt, or reacquire data after program work.
    let (outer_guard, current) = lock_current(intent, install_store)?;
    let begin = intent.action() == InstallerAction::BeginUpgrade;
    let outer = if begin {
        let previous = current
            .as_ref()
            .ok_or(InstallerExecutionError::InvalidIntent)?;
        let planned = plan_upgrade(
            intent,
            install_store,
            previous,
            programs.target_product(),
            preflight,
            operation_ids,
        )?;
        install_store
            .verify_current(&outer_guard, previous)
            .map_err(|e| InstallerExecutionError::InstallFilesystem(e.code()))?;
        planned
    } else {
        let receipt = resume_existing(intent, current)?;
        if receipt.target_product() != Some(programs.target_product())
            || radishlex_macos_product_install::PreSwitchRecoveryEvidence::load(data_root, &receipt)
                .map_err(InstallerExecutionError::RecoveryEvidence)?
                .is_some()
        {
            return Err(InstallerExecutionError::InvalidIntent);
        }
        receipt
    };
    let boot_error = |e: UpgradeBootstrapError| InstallerExecutionError::UpgradeBootstrap(e.code());
    let (store, inner_guard) =
        bootstrap::lock_data(install_store, &outer_guard, &outer).map_err(boot_error)?;
    if begin {
        if store
            .load_guarded(&inner_guard)
            .map_err(|e| InstallerExecutionError::UpgradeFilesystem(e.code()))?
            .is_some()
        {
            return Err(InstallerExecutionError::InvalidState);
        }
        install_store
            .persist(&outer_guard, &outer)
            .map_err(|e| InstallerExecutionError::InstallFilesystem(e.code()))?;
    }
    let mut inner =
        bootstrap::bootstrap_guarded(install_store, &outer_guard, &outer, &store, &inner_guard)
            .map_err(boot_error)?;
    if begin {
        return summary(&outer);
    }
    if recovery::is_pre_switch_abort(&inner) {
        return Err(InstallerExecutionError::InvalidIntent);
    }
    let mut bound = BoundUpgradeExecution::new(&store, &mut inner, upgrade_port);
    resume_locked(
        install_store,
        &outer_guard,
        outer,
        programs,
        preflight,
        &mut bound,
        Some((&store, &inner_guard)),
    )
}

fn lock_current(
    intent: AuthorizedInstallerIntent,
    install_store: &InstallReceiptStore,
) -> Result<(InstallProcessGuard, Option<InstallReceipt>), InstallerExecutionError> {
    if intent.action() == InstallerAction::Refresh || !intent.requires_platform_preflight() {
        return Err(InstallerExecutionError::InvalidIntent);
    }
    let guard = install_store
        .acquire_guard()
        .map_err(|error| InstallerExecutionError::InstallFilesystem(error.code()))?;
    maintenance_inspection::require_no_maintenance(install_store)?;
    let current = install_store
        .load_guarded_with_binding(&guard)
        .map_err(|error| InstallerExecutionError::InstallFilesystem(error.code()))?;
    if intent.operation_kind() == Some(InstallOperationKind::FirstInstall)
        && current.as_ref().map(|(_, binding)| *binding) != intent.first_install_binding()
    {
        return Err(InstallerExecutionError::InvalidIntent);
    }
    if intent
        .operation_kind()
        .is_some_and(ordinary_maintenance::applies)
        && (intent.maintenance_binding().is_none()
            || current.as_ref().map(|(_, binding)| *binding) != intent.maintenance_binding())
    {
        return Err(InstallerExecutionError::InvalidIntent);
    }
    Ok((guard, current.map(|(receipt, _)| receipt)))
}

pub fn execute_authorized_intent<P, F, I, U>(
    intent: AuthorizedInstallerIntent,
    install_store: &InstallReceiptStore,
    programs: &mut P,
    preflight: &mut F,
    operation_ids: &mut I,
    upgrade: &mut U,
) -> Result<InstallerExecutionSummary, InstallerExecutionError>
where
    P: InstallerProgramPort,
    F: InstallerPreflightPort,
    I: InstallerOperationIdSource,
    U: InstallerUpgradeExecution<P>,
{
    reject_dedicated_action(intent.action())?;
    // Without an inner store the generic entry cannot prove dual exclusion.
    if intent.operation_kind() == Some(InstallOperationKind::Upgrade) {
        return Err(InstallerExecutionError::UpgradeContextRequired);
    }
    let (guard, current) = lock_current(intent, install_store)?;
    if begins_new_operation(intent.action()) {
        let receipt = if intent.operation_kind() == Some(InstallOperationKind::FirstInstall) {
            first_install::plan(
                intent,
                install_store,
                &guard,
                current.as_ref(),
                programs,
                preflight,
                operation_ids,
            )?
        } else {
            ordinary_maintenance::plan(
                intent,
                install_store,
                &guard,
                current.as_ref(),
                programs,
                preflight,
                operation_ids,
            )?
        };
        install_store
            .persist(&guard, &receipt)
            .map_err(|e| InstallerExecutionError::InstallFilesystem(e.code()))?;
        return summary(&receipt);
    }
    let receipt = resume_existing(intent, current)?;
    resume_locked(
        install_store,
        &guard,
        receipt,
        programs,
        preflight,
        upgrade,
        None,
    )
}

type LockedData<'a> = (&'a UpgradeReceiptStore, &'a UpgradeProcessGuard);

fn verify_data_binding(
    data: Option<LockedData<'_>>,
    outer: &InstallReceipt,
) -> Result<(), InstallerExecutionError> {
    if let Some((store, guard)) = data {
        let inner = store
            .load_guarded(guard)
            .map_err(|e| InstallerExecutionError::UpgradeFilesystem(e.code()))?
            .ok_or(InstallerExecutionError::InvalidState)?;
        bootstrap::verify_existing_upgrade_binding(outer, &inner, store)
            .map_err(|e| InstallerExecutionError::UpgradeBootstrap(e.code()))?;
    }
    Ok(())
}

fn resume_locked<P, F, U>(
    install_store: &InstallReceiptStore,
    guard: &InstallProcessGuard,
    mut receipt: InstallReceipt,
    programs: &mut P,
    preflight: &mut F,
    upgrade: &mut U,
    data: Option<LockedData<'_>>,
) -> Result<InstallerExecutionSummary, InstallerExecutionError>
where
    P: InstallerProgramPort,
    F: InstallerPreflightPort,
    U: InstallerUpgradeExecution<P>,
{
    if receipt.state() == InstallState::Prepared {
        let evidence =
            first_install::inspect_preflight(install_store, guard, &receipt, programs, preflight)?;
        if evidence.available_bytes() == 0 {
            return Err(InstallerExecutionError::PreflightNotProven);
        }
        verify_data_binding(data, &receipt)?;
        receipt
            .advance(InstallState::Quiesced)
            .map_err(|_| InstallerExecutionError::InvalidState)?;
        install_store
            .persist(guard, &receipt)
            .map_err(|error| InstallerExecutionError::InstallFilesystem(error.code()))?;
    }

    let evidence =
        first_install::inspect_preflight(install_store, guard, &receipt, programs, preflight)?;
    verify_data_binding(data, &receipt)?;
    drive_operation(
        install_store,
        guard,
        &mut receipt,
        evidence.available_bytes(),
        programs,
        upgrade,
        data,
    )?;
    summary(&receipt)
}

fn plan_upgrade<F, I>(
    intent: AuthorizedInstallerIntent,
    install_store: &InstallReceiptStore,
    previous: &InstallReceipt,
    target_product: &ProductArtifactIdentity,
    preflight: &mut F,
    operation_ids: &mut I,
) -> Result<InstallReceipt, InstallerExecutionError>
where
    F: InstallerPreflightPort,
    I: InstallerOperationIdSource,
{
    let source = previous.installed_product();
    if !previous.state().is_terminal()
        || intent.operation_kind() != Some(InstallOperationKind::Upgrade)
        || !action_for_new_operation(
            InstallOperationKind::Upgrade,
            intent.action(),
            source.is_none(),
        )
    {
        return Err(InstallerExecutionError::InvalidIntent);
    }
    preflight.inspect_preflight(target_product)?;
    InstallReceipt::new(
        operation_ids.next_operation_id()?,
        Some(previous.operation_id().to_owned()),
        InstallOperationKind::Upgrade,
        install_store.root_identity().clone(),
        source.cloned(),
        Some(target_product.clone()),
    )
    .map_err(|_| InstallerExecutionError::InvalidState)
}

fn resume_existing(
    intent: AuthorizedInstallerIntent,
    current: Option<InstallReceipt>,
) -> Result<InstallReceipt, InstallerExecutionError> {
    let receipt = current.ok_or(InstallerExecutionError::InvalidIntent)?;
    if receipt.state().is_terminal()
        || intent.operation_kind() != Some(receipt.operation_kind())
        || !matches!(
            intent.action(),
            InstallerAction::ConfirmQuiescence | InstallerAction::ResumeOperation
        )
        || (intent.action() == InstallerAction::ConfirmQuiescence
            && receipt.state() != InstallState::Prepared)
        || (intent.action() == InstallerAction::ResumeOperation
            && receipt.state() == InstallState::Prepared)
    {
        return Err(InstallerExecutionError::InvalidIntent);
    }
    Ok(receipt)
}

fn drive_operation<P, U>(
    install_store: &InstallReceiptStore,
    guard: &InstallProcessGuard,
    receipt: &mut InstallReceipt,
    available_bytes: u64,
    programs: &mut P,
    upgrade: &mut U,
    data: Option<LockedData<'_>>,
) -> Result<(), InstallerExecutionError>
where
    P: InstallerProgramPort,
    U: InstallerUpgradeExecution<P>,
{
    let manager =
        programs.open_program_store(install_store, guard, ProgramComponent::Manager, receipt)?;
    let input_method = programs.open_program_store(
        install_store,
        guard,
        ProgramComponent::InputMethod,
        receipt,
    )?;
    loop {
        verify_data_binding(data, receipt)?;
        match receipt.state() {
            InstallState::Quiesced => {
                // Once both source identities are durable, removal can already
                // have moved either bundle. The adapter has checked both slots.
                // Replay the exclusive move + both syncs, never re-record an
                // absent original. Missing evidence still requires both sources.
                use radishlex_ime_product_install::InstallArtifactSlot;
                let removing_recorded = receipt.operation_kind()
                    == InstallOperationKind::RemovePrograms
                    && receipt
                        .artifact(InstallArtifactSlot::SourceManager)
                        .is_some()
                    && receipt
                        .artifact(InstallArtifactSlot::SourceInputMethod)
                        .is_some();
                for store in [&manager, &input_method] {
                    if !removing_recorded
                        && receipt.operation_kind() != InstallOperationKind::FirstInstall
                    {
                        programs.verify_and_record_source(install_store, guard, store, receipt)?;
                    }
                    if receipt.operation_kind() != InstallOperationKind::RemovePrograms {
                        programs.prepare_and_record_staged(install_store, guard, store, receipt)?;
                    }
                }
                if receipt.operation_kind() == InstallOperationKind::RemovePrograms {
                    preserve_sources(install_store, guard, &manager, &input_method, receipt)?;
                } else {
                    finish_target_staging(install_store, guard, &manager, &input_method, receipt)
                        .map_err(|error| InstallerExecutionError::ProgramSwitch(error.code()))?;
                }
            }
            InstallState::TargetStaged => {
                if receipt.operation_kind() == InstallOperationKind::FirstInstall {
                    commit_program_target(install_store, guard, &manager, receipt)
                        .map_err(|error| InstallerExecutionError::ProgramSwitch(error.code()))?;
                } else {
                    preserve_sources(install_store, guard, &manager, &input_method, receipt)?;
                }
            }
            InstallState::SourcePreserved => {
                commit_component(install_store, guard, &manager, receipt)?;
            }
            InstallState::ManagerCommitted => {
                commit_component(install_store, guard, &input_method, receipt)?;
            }
            InstallState::ProgramsCommitted
            | InstallState::DataCoordinating
            | InstallState::DataSettled
            | InstallState::RollbackRequired
            | InstallState::ProgramsRestored
            | InstallState::FinalVerified
                if receipt.operation_kind() == InstallOperationKind::Upgrade =>
            {
                upgrade.resume_upgrade(InstallerUpgradeContext {
                    install_store,
                    install_guard: guard,
                    upgrade_guard: data
                        .ok_or(InstallerExecutionError::UpgradeContextRequired)?
                        .1,
                    install_receipt: receipt,
                    manager: &manager,
                    input_method: &input_method,
                    available_bytes,
                    programs,
                })?;
            }
            InstallState::ProgramsCommitted | InstallState::FinalVerified => {
                resume_install_finalization(
                    install_store,
                    guard,
                    receipt,
                    &manager,
                    &input_method,
                    programs,
                )
                .map_err(InstallerExecutionError::InstallFinalization)?;
            }
            InstallState::Completed | InstallState::AbortedPreserved | InstallState::RolledBack => {
                return Ok(())
            }
            InstallState::Prepared => return Err(InstallerExecutionError::InvalidState),
            InstallState::DataCoordinating
            | InstallState::DataSettled
            | InstallState::RollbackRequired
            | InstallState::ProgramsRestored => {
                return Err(InstallerExecutionError::InvalidState);
            }
        }
    }
}

fn preserve_sources(
    install_store: &InstallReceiptStore,
    guard: &InstallProcessGuard,
    manager: &ProgramSwitchStore,
    input_method: &ProgramSwitchStore,
    receipt: &mut InstallReceipt,
) -> Result<(), InstallerExecutionError> {
    for store in [manager, input_method] {
        preserve_program_source(install_store, guard, store, receipt)
            .map_err(|error| InstallerExecutionError::ProgramSwitch(error.code()))?;
    }
    finish_source_preservation(install_store, guard, manager, input_method, receipt)
        .map_err(|error| InstallerExecutionError::ProgramSwitch(error.code()))
}

fn commit_component(
    install_store: &InstallReceiptStore,
    guard: &InstallProcessGuard,
    store: &ProgramSwitchStore,
    receipt: &mut InstallReceipt,
) -> Result<(), InstallerExecutionError> {
    let result = if receipt.operation_kind() == InstallOperationKind::RemovePrograms {
        commit_program_removal(install_store, guard, store, receipt)
    } else {
        commit_program_target(install_store, guard, store, receipt)
    };
    result.map_err(|error| InstallerExecutionError::ProgramSwitch(error.code()))
}

fn begins_new_operation(action: InstallerAction) -> bool {
    matches!(
        action,
        InstallerAction::BeginFirstInstall
            | InstallerAction::BeginUpgrade
            | InstallerAction::BeginRepair
            | InstallerAction::RetryOperation
            | InstallerAction::RemovePrograms
    )
}

fn action_for_new_operation(
    kind: InstallOperationKind,
    action: InstallerAction,
    source_absent: bool,
) -> bool {
    matches!(
        (kind, action, source_absent),
        (
            InstallOperationKind::Upgrade,
            InstallerAction::BeginUpgrade | InstallerAction::RetryOperation,
            false
        ) | (
            InstallOperationKind::Repair,
            InstallerAction::BeginRepair | InstallerAction::RetryOperation,
            false
        ) | (
            InstallOperationKind::RemovePrograms,
            InstallerAction::RemovePrograms | InstallerAction::RetryOperation,
            false
        )
    )
}

fn summary(receipt: &InstallReceipt) -> Result<InstallerExecutionSummary, InstallerExecutionError> {
    let disposition = match receipt.state() {
        InstallState::Prepared => InstallerExecutionDisposition::AwaitingUserAction,
        InstallState::Completed => InstallerExecutionDisposition::Completed,
        InstallState::AbortedPreserved => InstallerExecutionDisposition::AbortedPreserved,
        InstallState::RolledBack => InstallerExecutionDisposition::RolledBack,
        _ => return Err(InstallerExecutionError::InvalidState),
    };
    Ok(InstallerExecutionSummary {
        disposition,
        operation_kind: receipt.operation_kind(),
        state: receipt.state(),
    })
}

#[cfg(test)]
mod tests;

#[cfg(test)]
#[path = "cancellation_authorization_fixture.rs"]
mod cancellation_fixture;

fn reject_dedicated_action(action: InstallerAction) -> Result<(), InstallerExecutionError> {
    if matches!(
        action,
        InstallerAction::ContinuePreparedUpgrade
            | InstallerAction::BeginSourcePreparation
            | InstallerAction::ResumeSourcePreparation
            | InstallerAction::PreservePreparationCancellation
    ) {
        return Err(InstallerExecutionError::InvalidIntent);
    }
    Ok(())
}
