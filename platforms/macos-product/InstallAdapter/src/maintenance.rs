//! Read-only admission for ordinary repair and removal. The executor binds
//! the guarded receipt and the Installer separately from these program checks.
use super::*;
use radishlex_ime_product_install::{InstallArtifactSlot as Slot, ProgramFilesystemIdentity};

#[derive(PartialEq, Eq)]
struct Position {
    transaction: Option<DirectoryIdentity>,
    target: Option<ProgramFilesystemIdentity>,
    staged: Option<ProgramFilesystemIdentity>,
    backup: Option<ProgramFilesystemIdentity>,
}

fn uses_transaction(receipt: &InstallReceipt) -> bool {
    receipt.state() != InstallState::Completed
        && matches!(
            receipt.operation_kind(),
            InstallOperationKind::Repair | InstallOperationKind::RemovePrograms
        )
}

fn invalid() -> MacOsInstallAdapterError {
    error(MacOsInstallAdapterErrorCode::InvalidOperation)
}

fn bundle_at(
    path: &Path,
    owner: u32,
    device: u64,
) -> Result<Option<ProgramFilesystemIdentity>, MacOsInstallAdapterError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(error(MacOsInstallAdapterErrorCode::Io)),
    };
    if !metadata.is_dir() || metadata.uid() != owner || metadata.dev() != device {
        return Err(error(MacOsInstallAdapterErrorCode::UnsafeTarget));
    }
    ProgramFilesystemIdentity::new(
        metadata.dev(),
        metadata.ino(),
        metadata.uid(),
        metadata.mode() & 0o7777,
    )
    .map(Some)
    .map_err(|_| error(MacOsInstallAdapterErrorCode::UnsafeTarget))
}

impl MacOsProductInstallAdapter {
    /// Check both programs without creating or acknowledging a transaction.
    /// A terminal receipt admits a fresh plan. A live receipt admits only
    /// continuation of its own operation, with no replacement plan.
    pub fn verify_maintenance_material(
        &self,
        store: &InstallReceiptStore,
        current: &InstallReceipt,
        planned: Option<&InstallReceipt>,
    ) -> Result<(), MacOsInstallAdapterError> {
        self.verify_data_root(store.root_identity())?;
        if current.root_identity() != store.root_identity() || current.manual_recovery_required() {
            return Err(invalid());
        }
        let product = self.revalidate_target_product()?;
        let operation = if current.state().is_terminal() {
            if current.installed_product() != Some(&product) {
                return Err(error(MacOsInstallAdapterErrorCode::ProductChanged));
            }
            if let Some(next) = planned {
                if !next.can_replace(current) || next.state() != InstallState::Prepared {
                    return Err(invalid());
                }
            }
            planned
        } else {
            if planned.is_some() {
                return Err(invalid());
            }
            Some(current)
        };
        if let Some(operation) = operation {
            let matches_target = match operation.operation_kind() {
                InstallOperationKind::Repair => operation.target_product() == Some(&product),
                InstallOperationKind::RemovePrograms => operation.target_product().is_none(),
                _ => false,
            };
            if !matches_target
                || operation.source_product() != Some(&product)
                || operation.previous_operation_id().is_none()
            {
                return Err(error(MacOsInstallAdapterErrorCode::ProductChanged));
            }
        }

        let inspect = |component| self.maintenance_position(component, current, planned);
        let (manager, manager_store) = inspect(ProgramComponent::Manager)?;
        let (input, input_store) = inspect(ProgramComponent::InputMethod)?;
        // Both transaction directories are opened, Manager first, before
        // recording either source or copying either staged program.
        if input.transaction.is_some() && manager.transaction.is_none()
            || (uses_transaction(current)
                && input.transaction.is_none()
                && (!current.artifacts().is_empty() || manager.staged.is_some()))
        {
            return Err(invalid());
        }
        for (component, position, transaction) in [
            (ProgramComponent::Manager, &manager, manager_store.as_ref()),
            (ProgramComponent::InputMethod, &input, input_store.as_ref()),
        ] {
            self.verify_maintenance_component(current, component, position, transaction)?;
        }
        // The second component's verification may have taken time. Check both
        // placements again, including any proposed transaction directory.
        if manager != inspect(ProgramComponent::Manager)?.0
            || input != inspect(ProgramComponent::InputMethod)?.0
        {
            return Err(error(MacOsInstallAdapterErrorCode::ProductChanged));
        }
        self.verify_data_root(store.root_identity())
    }

    fn maintenance_position(
        &self,
        component: ProgramComponent,
        current: &InstallReceipt,
        planned: Option<&InstallReceipt>,
    ) -> Result<(Position, Option<ProgramSwitchStore>), MacOsInstallAdapterError> {
        let target = self.layout.program_target(component)?;
        let parent = target.target_path().parent().ok_or_else(invalid)?;
        let device = fs::symlink_metadata(parent).map_err(|_| invalid())?.dev();
        let bundle = |path: &Path| bundle_at(path, self.layout.owner_id, device);
        let transaction =
            |r: &InstallReceipt| parent.join(format!(".radishlex-install-{}", r.operation_id()));
        if let Some(next) = planned {
            if !path_is_absent(&transaction(next))? {
                return Err(invalid());
            }
        }
        let mut position = Position {
            transaction: None,
            target: bundle(target.target_path())?,
            staged: None,
            backup: None,
        };
        // Prior successful operations are predecessors, not transactions to
        // resume. In particular an upgrade may retain a different old product.
        if !uses_transaction(current) {
            return Ok((position, None));
        }
        let directory = transaction(current);
        let phase = current.failure_after_state().unwrap_or(current.state());
        if path_is_absent(&directory)? {
            if !matches!(phase, InstallState::Prepared | InstallState::Quiesced) {
                return Err(invalid());
            }
            return Ok((position, None));
        }
        if phase == InstallState::Prepared {
            return Err(invalid());
        }
        let transaction = ProgramSwitchStore::open_existing(target, current.operation_id())
            .map_err(|_| error(MacOsInstallAdapterErrorCode::CoreRejected))?;
        self.verify_store_binding(&transaction, current)?;
        position.transaction = Some(verify_directory(
            &directory,
            self.layout.owner_id,
            Some(0o700),
            MacOsInstallAdapterErrorCode::UnsafeTarget,
        )?);
        position.staged = bundle(transaction.staged_bundle_path())?;
        position.backup = bundle(transaction.source_backup_bundle_path())?;
        Ok((position, Some(transaction)))
    }

    fn verify_maintenance_component(
        &self,
        receipt: &InstallReceipt,
        component: ProgramComponent,
        position: &Position,
        transaction: Option<&ProgramSwitchStore>,
    ) -> Result<(), MacOsInstallAdapterError> {
        use InstallState::*;
        let manager = component == ProgramComponent::Manager;
        let (source, staged, backup, installed) = if manager {
            (
                Slot::SourceManager,
                Slot::StagedManager,
                Slot::BackupManager,
                Slot::InstalledManager,
            )
        } else {
            (
                Slot::SourceInputMethod,
                Slot::StagedInputMethod,
                Slot::BackupInputMethod,
                Slot::InstalledInputMethod,
            )
        };
        let has = |slot| receipt.artifact(slot).is_some();
        let matches = |slot, actual: &Option<ProgramFilesystemIdentity>| {
            receipt.artifact(slot).map(|e| e.filesystem_identity()) == actual.as_ref()
        };
        let target = self.layout.target_path(component);
        let expected = self.target_product.program(component);
        let state = receipt.state();
        if state == Completed {
            if !matches(installed, &position.target) {
                return Err(invalid());
            }
            return self.verify_program(&target, expected);
        }

        let repair = receipt.operation_kind() == InstallOperationKind::Repair;
        let preserved = position.backup.is_some();
        if (has(source)
            && !manager
            && (!has(Slot::SourceManager) || (repair && !has(Slot::StagedManager))))
            || (has(staged) && !has(source))
        {
            return Err(invalid());
        }

        // Only one source rename can be ahead of its evidence. Manager's
        // backup must already be recorded when InputMethod starts moving.
        let valid_source = match state {
            RolledBack | AbortedPreserved => !preserved,
            Prepared => !preserved && !has(backup),
            Quiesced if repair => !preserved && !has(backup),
            TargetStaged if !repair => false,
            Quiesced | TargetStaged if preserved => {
                has(Slot::SourceManager)
                    && has(Slot::SourceInputMethod)
                    && (manager || has(Slot::BackupManager))
            }
            Quiesced | TargetStaged => !has(backup),
            SourcePreserved | ManagerCommitted | ProgramsCommitted | FinalVerified => {
                preserved && has(backup)
            }
            _ => false,
        };
        if !valid_source {
            return Err(invalid());
        }
        let source_path = if preserved {
            if !matches(source, &position.backup) {
                return Err(invalid());
            }
            transaction.ok_or_else(invalid)?.source_backup_bundle_path()
        } else {
            if has(source) && !matches(source, &position.target) {
                return Err(invalid());
            }
            &target
        };
        self.verify_program(source_path, expected)?;

        // After preservation the target path must be vacant until its own
        // commit. An installed evidence slot forbids moving back to staging.
        let moved = preserved && position.target.is_some();
        let staged_present = position.staged.is_some();
        if !repair {
            if moved || staged_present {
                return Err(invalid());
            }
            return Ok(());
        }
        let valid_target = match state {
            SourcePreserved if manager => moved || !has(installed),
            ManagerCommitted if !manager => moved || !has(installed),
            ManagerCommitted | ProgramsCommitted | FinalVerified => moved,
            _ => !moved,
        };
        if !valid_target || (moved && staged_present) {
            return Err(invalid());
        }
        if has(staged) {
            if !matches(
                staged,
                if moved {
                    &position.target
                } else {
                    &position.staged
                },
            ) {
                return Err(invalid());
            }
        } else if moved || (staged_present && !(state == Quiesced && has(source))) {
            return Err(invalid());
        }
        if staged_present {
            let path = transaction.ok_or_else(invalid)?.staged_bundle_path();
            // A rolled-back historical repair may have retained a different
            // same-release target. It is never a source for the new operation.
            let staged_product = receipt.target_product().ok_or_else(invalid)?;
            self.verify_program(path, staged_product.program(component))?;
            self.copier.verify_staged_bundle_metadata(path)?;
        } else if moved {
            self.verify_program(&target, expected)?;
        }
        Ok(())
    }
}
