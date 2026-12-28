//! Admission at the fixed user-domain installation paths. A missing receipt
//! alone never establishes an unused data root.
use super::*;
use radishlex_ime_product_install::{
    InstallArtifactSlot as Slot, INPUT_METHOD_BUNDLE_NAME, MANAGER_BUNDLE_NAME,
};
use std::os::unix::ffi::OsStrExt;

const TRANSACTION_PREFIX: &str = ".radishlex-install-";
const PROGRAMS: [(&str, &str); 2] = [
    (MANAGER_PARENT, MANAGER_BUNDLE_NAME),
    (INPUT_METHOD_PARENT, INPUT_METHOD_BUNDLE_NAME),
];

impl MacOsProductInstallAdapter {
    pub fn first_install_targets_are_absent(
        home: &Path,
        owner_id: u32,
    ) -> Result<bool, MacOsInstallAdapterError> {
        let before = ancestors(home, owner_id)?;
        Ok(path_is_absent(&home.join(DATA_ROOT))?
            && empty_program_slots(home, owner_id)?
            && before == ancestors(home, owner_id)?
            && path_is_absent(&home.join(DATA_ROOT))?)
    }

    pub fn prepare_first_install(
        payload_root: &Path,
        home: &Path,
        owner_id: u32,
        requirements: CodeSignatureRequirements,
    ) -> Result<Self, MacOsInstallAdapterError> {
        Self::prepare_first_install_with_services(
            payload_root,
            home,
            owner_id,
            Box::new(CodesignCodeSignatureVerifier::new(requirements)),
            Box::new(DittoBundleCopier),
        )
    }

    pub(super) fn prepare_first_install_with_services(
        payload_root: &Path,
        home: &Path,
        owner_id: u32,
        signature_verifier: Box<dyn MacOsCodeSignatureVerifier>,
        copier: Box<dyn BundleCopier>,
    ) -> Result<Self, MacOsInstallAdapterError> {
        let before = ancestors(home, owner_id)?;
        let created = prepare_user_layout(home, owner_id)?;
        let mut product =
            Self::load_with_services(payload_root, home, owner_id, signature_verifier, copier)?;
        if !product.layout.matches_data_root(created.root_identity())
            || ancestors(home, owner_id)? != before
            || !empty_program_slots(home, owner_id)?
        {
            return Err(error(MacOsInstallAdapterErrorCode::UnsafeTarget));
        }
        created
            .verify_first_publication()
            .map_err(|_| error(MacOsInstallAdapterErrorCode::UnsafeTarget))?;
        product.origin = InstallOrigin::Fresh(Some(created));
        Ok(product)
    }
}

fn ancestors(
    home: &Path,
    owner_id: u32,
) -> Result<[DirectoryIdentity; 3], MacOsInstallAdapterError> {
    let library = home.join("Library");
    Ok([
        verify_directory(
            home,
            owner_id,
            None,
            MacOsInstallAdapterErrorCode::UnsafeUserHome,
        )?,
        verify_directory(
            &library,
            owner_id,
            None,
            MacOsInstallAdapterErrorCode::UnsafeTarget,
        )?,
        verify_directory(
            &library.join("Application Support"),
            owner_id,
            None,
            MacOsInstallAdapterErrorCode::UnsafeTarget,
        )?,
    ])
}

fn empty_program_slots(home: &Path, owner_id: u32) -> Result<bool, MacOsInstallAdapterError> {
    for (parent, bundle) in PROGRAMS {
        let path = home.join(parent);
        if path_is_absent(&path)? {
            continue;
        }
        let verify = || {
            verify_directory(
                &path,
                owner_id,
                None,
                MacOsInstallAdapterErrorCode::UnsafeTarget,
            )
        };
        let identity = verify()?;
        if !path_is_absent(&path.join(bundle))? || !transactions_absent_except(&path, None)? {
            return Ok(false);
        }
        if verify()? != identity {
            return Err(error(MacOsInstallAdapterErrorCode::UnsafeTarget));
        }
    }
    Ok(true)
}

// Check only the reserved namespace. Invalid UTF-8 and different casing of
// the prefix must not hide a transaction on a case-insensitive volume.
fn reserved_name(name: &[u8]) -> bool {
    name.get(..TRANSACTION_PREFIX.len())
        .is_some_and(|part| part.eq_ignore_ascii_case(TRANSACTION_PREFIX.as_bytes()))
}

#[test]
fn reserved_transaction_names_are_compared_as_bytes() {
    assert!(reserved_name(b".radishlex-install-\xff"));
    assert!(reserved_name(b".RADISHLEX-INSTALL-"));
    assert!(!reserved_name(b"radishlex-install-"));
    assert!(!reserved_name(b".other"));
}

fn transactions_absent_except(
    parent: &Path,
    allowed_id: Option<&str>,
) -> Result<bool, MacOsInstallAdapterError> {
    let allowed = allowed_id.map(|id| format!("{TRANSACTION_PREFIX}{id}"));
    for item in fs::read_dir(parent).map_err(|_| error(MacOsInstallAdapterErrorCode::Io))? {
        let name = item
            .map_err(|_| error(MacOsInstallAdapterErrorCode::Io))?
            .file_name();
        if reserved_name(name.as_bytes())
            && !allowed
                .as_ref()
                .is_some_and(|expected| name.as_bytes() == expected.as_bytes())
        {
            return Ok(false);
        }
    }
    Ok(true)
}

pub(super) fn prepare_user_layout(
    home: &Path,
    owner_id: u32,
) -> Result<InstallReceiptStore, MacOsInstallAdapterError> {
    let before = ancestors(home, owner_id)?;
    if !MacOsProductInstallAdapter::first_install_targets_are_absent(home, owner_id)? {
        return Err(error(MacOsInstallAdapterErrorCode::UnsafeTarget));
    }
    let library = home.join("Library");
    ensure_private_directory(&home.join(MANAGER_PARENT), home, owner_id, None)?;
    ensure_private_directory(&home.join(INPUT_METHOD_PARENT), &library, owner_id, None)?;
    if ancestors(home, owner_id)? != before || !empty_program_slots(home, owner_id)? {
        return Err(error(MacOsInstallAdapterErrorCode::UnsafeTarget));
    }
    let store = InstallReceiptStore::create_for_first_install(home.join(DATA_ROOT), owner_id)
        .map_err(|_| error(MacOsInstallAdapterErrorCode::CoreRejected))?;
    if ancestors(home, owner_id)? != before {
        return Err(error(MacOsInstallAdapterErrorCode::UnsafeTarget));
    }
    Ok(store)
}

fn ensure_private_directory(
    path: &Path,
    parent: &Path,
    owner_id: u32,
    exact_mode: Option<u32>,
) -> Result<(), MacOsInstallAdapterError> {
    match fs::DirBuilder::new().mode(0o700).create(path) {
        Ok(()) => sync_directory(parent)?,
        Err(io_error) if io_error.kind() == ErrorKind::AlreadyExists => {}
        Err(_) => return Err(error(MacOsInstallAdapterErrorCode::Io)),
    }
    verify_directory(
        path,
        owner_id,
        exact_mode,
        MacOsInstallAdapterErrorCode::UnsafeTarget,
    )
    .map(|_| ())
}

// Query and execution use the same physical checks. The executor additionally
// verifies the actual guarded receipt on each side of platform callbacks.
impl MacOsProductInstallAdapter {
    pub fn verify_first_install_material(
        &self,
        store: &InstallReceiptStore,
        current: Option<&InstallReceipt>,
        planned: Option<&InstallReceipt>,
    ) -> Result<(), MacOsInstallAdapterError> {
        self.verify_data_root(store.root_identity())?;
        let before = ancestors(&self.layout.home, self.layout.owner_id)?;
        let target = self.revalidate_target_product()?;
        if let Some(next) = planned {
            if next.operation_kind() != InstallOperationKind::FirstInstall
                || next.state() != InstallState::Prepared
                || next.target_product() != Some(&target)
                || next.root_identity() != store.root_identity()
                || next.previous_operation_id() != current.map(InstallReceipt::operation_id)
            {
                return Err(error(MacOsInstallAdapterErrorCode::InvalidOperation));
            }
            for (parent, _) in PROGRAMS {
                let path = self.layout.home.join(parent).join(transaction_name(next));
                if !path_is_absent(&path)? {
                    return Err(error(MacOsInstallAdapterErrorCode::UnsafeTarget));
                }
            }
        }
        match (&self.origin, current) {
            (InstallOrigin::Fresh(None), None) => {
                store
                    .verify_first_publication()
                    .map_err(|_| error(MacOsInstallAdapterErrorCode::UnsafeTarget))?;
                if !empty_program_slots(&self.layout.home, self.layout.owner_id)? {
                    return Err(error(MacOsInstallAdapterErrorCode::UnsafeTarget));
                }
            }
            (InstallOrigin::Existing, Some(receipt))
                if receipt.root_identity() == store.root_identity()
                    && !receipt.manual_recovery_required() =>
            {
                match (receipt.operation_kind(), receipt.state()) {
                    (InstallOperationKind::RemovePrograms, InstallState::Completed) => {
                        self.verify_removal_backups(receipt)?;
                    }
                    (InstallOperationKind::FirstInstall, state)
                        if receipt.target_product() == Some(&target)
                            && (receipt.first_install_reentry_target() == Some(&target)
                                || (!state.is_terminal() && planned.is_none())) =>
                    {
                        if receipt.previous_operation_id().is_none() {
                            store
                                .verify_install_only_root()
                                .map_err(|_| error(MacOsInstallAdapterErrorCode::UnsafeTarget))?;
                        }
                        self.verify_first_install_progress(receipt)?;
                    }
                    _ => return Err(error(MacOsInstallAdapterErrorCode::InvalidOperation)),
                }
            }
            _ => return Err(error(MacOsInstallAdapterErrorCode::InvalidOperation)),
        }
        if ancestors(&self.layout.home, self.layout.owner_id)? != before {
            return Err(error(MacOsInstallAdapterErrorCode::UnsafeTarget));
        }
        self.verify_data_root(store.root_identity())
    }

    fn verify_removal_backups(
        &self,
        receipt: &InstallReceipt,
    ) -> Result<(), MacOsInstallAdapterError> {
        let source = receipt
            .first_install_reentry_target()
            .filter(|source| *source == self.target_product())
            .ok_or_else(|| error(MacOsInstallAdapterErrorCode::ProductChanged))?;
        self.verify_installed_product(None)?;
        for (component, slot) in [
            (ProgramComponent::Manager, Slot::BackupManager),
            (ProgramComponent::InputMethod, Slot::BackupInputMethod),
        ] {
            let store = ProgramSwitchStore::open_existing(
                self.layout.program_target(component)?,
                receipt.operation_id(),
            )
            .map_err(|_| error(MacOsInstallAdapterErrorCode::CoreRejected))?;
            if !path_is_absent(store.staged_bundle_path())? {
                return Err(error(MacOsInstallAdapterErrorCode::InvalidOperation));
            }
            let backup = store.source_backup_bundle_path();
            self.verify_continuation_inode(backup, receipt.artifact(slot), false)?;
            self.verify_program(backup, source.program(component))?;
            self.verify_continuation_inode(backup, receipt.artifact(slot), false)?;
        }
        self.verify_installed_product(None)
    }

    fn verify_first_install_progress(
        &self,
        receipt: &InstallReceipt,
    ) -> Result<(), MacOsInstallAdapterError> {
        let state = receipt.state();
        let mut manager_transaction = false;
        let mut manager_staged = false;
        for (component, staged_slot, installed_slot) in [
            (
                ProgramComponent::Manager,
                Slot::StagedManager,
                Slot::InstalledManager,
            ),
            (
                ProgramComponent::InputMethod,
                Slot::StagedInputMethod,
                Slot::InstalledInputMethod,
            ),
        ] {
            let target = self.layout.program_target(component)?;
            let parent = target
                .target_path()
                .parent()
                .ok_or_else(|| error(MacOsInstallAdapterErrorCode::UnsafeTarget))?;
            if receipt.previous_operation_id().is_none()
                && !transactions_absent_except(parent, Some(receipt.operation_id()))?
            {
                return Err(error(MacOsInstallAdapterErrorCode::UnsafeTarget));
            }
            let evidence = receipt.artifact(staged_slot);
            let installed = !path_is_absent(target.target_path())?;
            let has_transaction = !path_is_absent(&parent.join(transaction_name(receipt)))?;
            if component == ProgramComponent::Manager {
                manager_transaction = has_transaction;
            }
            if !has_transaction {
                if installed
                    || manager_staged
                    || evidence.is_some()
                    || !matches!(
                        state,
                        InstallState::Prepared
                            | InstallState::Quiesced
                            | InstallState::AbortedPreserved
                    )
                {
                    return Err(error(MacOsInstallAdapterErrorCode::InvalidOperation));
                }
                continue;
            }
            if !manager_transaction
                || state == InstallState::Prepared
                || receipt.failure_after_state() == Some(InstallState::Prepared)
            {
                return Err(error(MacOsInstallAdapterErrorCode::InvalidOperation));
            }
            let program = ProgramSwitchStore::open_existing(target, receipt.operation_id())
                .map_err(|_| error(MacOsInstallAdapterErrorCode::CoreRejected))?;
            if !path_is_absent(program.source_backup_bundle_path())? {
                return Err(error(MacOsInstallAdapterErrorCode::InvalidOperation));
            }
            let staged = !path_is_absent(program.staged_bundle_path())?;
            if component == ProgramComponent::Manager {
                manager_staged = staged;
            }
            if staged
                && component == ProgramComponent::InputMethod
                && receipt.artifact(Slot::StagedManager).is_none()
            {
                return Err(error(MacOsInstallAdapterErrorCode::InvalidOperation));
            }
            // A rename may be durable just before the corresponding artifact
            // or phase write. Only the component currently committing can be
            // on either side. An already recorded install cannot move back.
            let acceptable = match state {
                InstallState::Quiesced => !installed && (staged || evidence.is_none()),
                InstallState::AbortedPreserved => !installed && staged == evidence.is_some(),
                InstallState::RolledBack => !installed && staged && evidence.is_some(),
                InstallState::TargetStaged if component == ProgramComponent::InputMethod => {
                    staged && !installed
                }
                InstallState::ManagerCommitted if component == ProgramComponent::Manager => {
                    installed && !staged
                }
                InstallState::TargetStaged | InstallState::ManagerCommitted => installed != staged,
                InstallState::ProgramsCommitted | InstallState::FinalVerified => {
                    installed && !staged
                }
                _ => false,
            };
            if !acceptable
                || (state != InstallState::RolledBack
                    && !installed
                    && receipt.artifact(installed_slot).is_some())
            {
                return Err(error(MacOsInstallAdapterErrorCode::InvalidOperation));
            }
            if installed || staged {
                let path = if installed {
                    program.target_path()
                } else {
                    program.staged_bundle_path()
                };
                let pending_copy = state == InstallState::Quiesced && staged;
                self.verify_continuation_inode(path, evidence, pending_copy)?;
                self.verify_program(path, self.target_product.program(component))?;
                if staged {
                    self.copier.verify_staged_bundle_metadata(path)?;
                }
                self.verify_continuation_inode(path, evidence, pending_copy)?;
            }
        }
        Ok(())
    }
}

fn transaction_name(receipt: &InstallReceipt) -> String {
    format!("{TRANSACTION_PREFIX}{}", receipt.operation_id())
}
