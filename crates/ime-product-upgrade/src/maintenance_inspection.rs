//! Read-only persisted maintenance progress, never execution or startup authority.
use super::*;
use crate::PreparationFileIdentity;

const REQUEST: &str = "preparation-cancellation.json";
const SOURCE: &str = "cancellation-source.json";
const ARCHIVE: &str = "cancellation-archive.json";
const PROOF: &str = "cancellation-release.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MaintenancePhase {
    Preparing,
    PreparationHandedOff,
    PreparationTerminalRelease,
    CancellationRequested,
    CancellationFinishingSource,
    CancellationPreserving,
    CancellationAwaitingQualification,
    /// Historical request location only. The last rename can outlive a failed
    /// directory sync or qualification callback, with the same visible layout.
    CancellationReleased,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MaintenanceInspection {
    phase: MaintenancePhase,
    preparation: PreparationReceipt,
    handed_off_receipt: Option<UpgradeReceipt>,
    terminal_release: Option<TerminalReleaseReceipt>,
    cancellation_outer: Option<CancellationOuterBinding>,
}

impl MaintenanceInspection {
    pub fn phase(&self) -> MaintenancePhase {
        self.phase
    }

    pub fn preparation(&self) -> &PreparationReceipt {
        &self.preparation
    }

    pub fn handed_off_receipt(&self) -> Option<&UpgradeReceipt> {
        self.handed_off_receipt.as_ref()
    }
    pub fn terminal_release(&self) -> Option<&TerminalReleaseReceipt> {
        self.terminal_release.as_ref()
    }

    /// Canonical outer bytes whose exact active/archive positions were checked
    /// by the cancellation reader. This never grants mutation or final release.
    pub fn cancellation_outer(&self) -> Option<&CancellationOuterBinding> {
        self.cancellation_outer.as_ref()
    }
}

/// Inspect fixed private records and their physical evidence without creating
/// directories, acquiring guards, opening SQLite or acknowledging durability.
/// A released result describes preserved history; it is not source qualification.
pub fn inspect_maintenance(
    root: impl AsRef<Path>,
    owner: u32,
    hasher: &impl PreparationHasher,
) -> Result<Option<MaintenanceInspection>> {
    let root = root.as_ref();
    if !root.is_absolute()
        || root
            .components()
            .any(|part| matches!(part, Component::CurDir | Component::ParentDir))
    {
        return Err(PreparationJournalError::IdentityChanged.into());
    }
    if !path_exists(root)? {
        return Ok(None);
    }
    let verified = VerifiedDataRoot::verify(root, owner)?;
    if !path_exists(&root.join(STATE_DIRECTORY_NAME))? {
        if path_exists(&root.join(HISTORY))? {
            return Err(Error::EvidenceChanged);
        }
        return Ok(None);
    }
    let journal = PreparationJournalStore {
        store: UpgradeReceiptStore::open_existing_directory(verified)?,
    };
    let _directory = journal.store.observe_directory()?;
    let guard = journal.store.inspection_guard_identity()?;
    let before = inspection_stamp(&journal, hasher)?;
    let result = inspect_existing(&journal, hasher)?;
    if inspect_existing(&journal, hasher)? != result
        || inspection_stamp(&journal, hasher)? != before
        || journal.store.inspection_guard_identity()? != guard
    {
        return Err(Error::EvidenceChanged);
    }
    journal.store.revalidate()?;
    Ok(result)
}

pub(super) fn inspection_stamp(
    journal: &PreparationJournalStore,
    hasher: &impl PreparationHasher,
) -> Result<Vec<(PathBuf, PreparationFileIdentity)>> {
    let mut entries = Vec::new();
    for entry in fs::read_dir(&journal.store.state_directory).map_err(|_| Error::Io)? {
        let path = entry.map_err(|_| Error::Io)?.path();
        entries.push((path.clone(), journal.evidence(&path, hasher)?));
    }
    let index = journal
        .store
        .root
        .path
        .join(HISTORY)
        .join("latest-release.json");
    if path_exists(&index)? {
        entries.push((index.clone(), journal.evidence(&index, hasher)?));
    }
    let active = journal.path(RECEIPT_FILE_NAME);
    if path_exists(&active)? {
        let receipt = UpgradeReceipt::decode(&journal.read_history_bytes(&active)?)
            .map_err(|_| Error::EvidenceChanged)?;
        let proof = journal
            .store
            .root
            .path
            .join(HISTORY)
            .join(receipt.operation_id())
            .join("preparation.json");
        if path_exists(&proof)? {
            entries.push((proof.clone(), journal.evidence(&proof, hasher)?));
        }
    }
    entries.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(entries)
}

// Refine only the error. Failed v1 validation must never enable a new task.
fn classify_predecessor_error(
    journal: &PreparationJournalStore,
    hasher: &impl PreparationHasher,
    error: UpgradeFilesystemError,
) -> Error {
    if error.code() != UpgradeFilesystemErrorCode::InvalidSwitchState {
        return error.into();
    }
    let Ok((Some(previous), _)) = journal.inspect_preparation_predecessor(hasher) else {
        return error.into();
    };
    match journal
        .store
        .root
        .inspect_preparation_source(Some(&previous))
    {
        Err(Error::MissingRecordedDatabase) => Error::MissingRecordedDatabase,
        _ => error.into(),
    }
}

fn inspect_existing(
    journal: &PreparationJournalStore,
    hasher: &impl PreparationHasher,
) -> Result<Option<MaintenanceInspection>> {
    let verified = || {
        VerifiedDataRoot::verify(
            &journal.store.root.path,
            journal.store.root.expected_owner_id,
        )
    };
    let result = if path_exists(&journal.path(REQUEST))? {
        let identity = journal.evidence(&journal.path(REQUEST), hasher)?;
        let request = PreparationCancellationRequest::decode(
            &journal.read_history_bytes(&journal.path(REQUEST))?,
        )?;
        let operation = &request.preparation().binding().operation_id;
        let proof = journal
            .store
            .root
            .path
            .join(HISTORY)
            .join(operation)
            .join(PROOF);
        let result = if path_exists(&proof)? {
            let store = CancellationReleaseStore::open_existing(verified()?)?;
            let (proof, awaiting) = store.inspect_pending(operation, hasher)?;
            MaintenanceInspection {
                phase: if awaiting {
                    MaintenancePhase::CancellationAwaitingQualification
                } else {
                    MaintenancePhase::CancellationPreserving
                },
                preparation: proof.preparation().clone(),
                handed_off_receipt: None,
                terminal_release: None,
                cancellation_outer: Some(proof.archive().outer().clone()),
            }
        } else if path_exists(&journal.path(ARCHIVE))? {
            let store = CancellationArchiveStore::open_existing(verified()?)?;
            let record = store
                .inspect_record(hasher)?
                .ok_or(Error::EvidenceChanged)?;
            MaintenanceInspection {
                phase: MaintenancePhase::CancellationPreserving,
                preparation: record.request().preparation().clone(),
                handed_off_receipt: None,
                terminal_release: None,
                cancellation_outer: Some(record.outer().clone()),
            }
        } else {
            let store = PreparationCancellationStore::open_existing(verified()?)?;
            let (request, source) = store.inspect_request_and_source(hasher)?;
            let phase = match source.as_ref().map(|value| value.phase()) {
                None => MaintenancePhase::CancellationRequested,
                Some(CancellationSourcePhase::Finishing) => {
                    MaintenancePhase::CancellationFinishingSource
                }
                Some(CancellationSourcePhase::SourceReady) => {
                    MaintenancePhase::CancellationPreserving
                }
            };
            MaintenanceInspection {
                phase,
                preparation: request.preparation().clone(),
                handed_off_receipt: None,
                terminal_release: None,
                cancellation_outer: None,
            }
        };
        if journal.evidence(&journal.path(REQUEST), hasher)? != identity {
            return Err(Error::EvidenceChanged);
        }
        result
    } else if path_exists(&journal.path(JOURNAL))? {
        journal.validate_entries()?;
        journal.reject_staged_record()?;
        let record = journal
            .read_record()?
            .ok_or(Error::EvidenceChanged)?
            .receipt;
        if record.handoff_intent().is_some() {
            journal.verify_handoff_files(hasher, &record)?;
            return Ok(Some(MaintenanceInspection {
                phase: MaintenancePhase::Preparing,
                preparation: record,
                handed_off_receipt: None,
                terminal_release: None,
                cancellation_outer: None,
            }));
        }
        if record.phase() == PreparationPhase::Reserved {
            journal.inspect_reserved_inventory(&record, hasher)?;
        } else {
            journal.load_verified_previous_inventory(&record, hasher)?;
        }
        if record.snapshot_identity().is_some() {
            journal.verify_snapshot(&record, hasher)?;
        } else if path_exists(&journal.path(PREPARATION_SNAPSHOT))? {
            return Err(Error::EvidenceChanged);
        }
        // Never open a pager while observing preparation. Physical checks do
        // not stand in for the coordinator's logical equivalence verification.
        let family = journal.read_family(hasher)?;
        if !files::same_object(&family.database, &record.initial_source().database) {
            return Err(Error::EvidenceChanged);
        }
        match record.phase() {
            PreparationPhase::Reserved if family != *record.initial_source() => {
                return Err(Error::EvidenceChanged)
            }
            PreparationPhase::SnapshotReady if Some(&family) != record.maintenance_source() => {
                return Err(Error::EvidenceChanged)
            }
            PreparationPhase::SourcePrepared
            | PreparationPhase::PreviousArchived
            | PreparationPhase::HandoffReady
                if record.prepared_source() != Some(&family.database)
                    || family.wal.is_some()
                    || family.shm.is_some()
                    || family.journal.is_some() =>
            {
                return Err(Error::EvidenceChanged);
            }
            _ => {}
        }
        MaintenanceInspection {
            phase: MaintenancePhase::Preparing,
            preparation: record,
            handed_off_receipt: None,
            terminal_release: None,
            cancellation_outer: None,
        }
    } else if path_exists(&journal.path("terminal-release.json"))? {
        let record = TerminalReleaseReceipt::decode(
            &journal.read_history_bytes(&journal.path("terminal-release.json"))?,
        )?;
        let store = TerminalReleaseStore::open_existing(verified()?)?;
        let (release, preparation) =
            store.inspect_terminal_release_readonly(&record.binding().operation_id, hasher)?;
        MaintenanceInspection {
            phase: MaintenancePhase::PreparationTerminalRelease,
            preparation,
            handed_off_receipt: Some(release.data_receipt().clone()),
            terminal_release: Some(release),
            cancellation_outer: None,
        }
    } else {
        // No record is not a first-use fallback for orphaned cancellation slots.
        if path_exists(&journal.path(ARCHIVE))?
            || path_exists(&journal.path(SOURCE))?
            || path_exists(&journal.path("terminal-release.json"))?
        {
            return Err(Error::EvidenceChanged);
        }
        let history = journal.store.root.path.join(HISTORY);
        let has_history = path_exists(&history)?;
        if has_history {
            journal.history_directory(&history)?;
        }
        // A first legacy inventory can leave only the validated shared parent
        // before reservation. Never treat an occupied history as empty.
        if !has_history
            || (path_exists(&journal.path(RECEIPT_FILE_NAME))?
                && fs::read_dir(&history)
                    .map_err(|_| Error::Io)?
                    .next()
                    .is_none())
        {
            if journal
                .store
                .load_for_recovery_inspection()
                .map_err(|error| classify_predecessor_error(journal, hasher, error))?
                .is_some_and(|receipt| receipt.previous_operation_id().is_some())
            {
                return Err(Error::EvidenceChanged);
            }
            return Ok(None);
        }
        if path_exists(&journal.path(RECEIPT_FILE_NAME))? {
            let current = journal
                .store
                .load_for_recovery_inspection()?
                .ok_or(Error::EvidenceChanged)?;
            let proof = journal
                .store
                .root
                .path
                .join(HISTORY)
                .join(current.operation_id())
                .join("preparation.json");
            if path_exists(&proof)? {
                let record = journal.read_handoff_proof(current.operation_id(), hasher)?;
                journal.verify_completed_handoff(&record, &current, hasher)?;
                return Ok(Some(MaintenanceInspection {
                    phase: MaintenancePhase::PreparationHandedOff,
                    preparation: record,
                    handed_off_receipt: Some(current),
                    terminal_release: None,
                    cancellation_outer: None,
                }));
            }
        }
        let store = TerminalReleaseStore::open_existing(verified()?)?;
        let latest = store.inspect_latest_lifecycle(hasher)?;
        if path_exists(&journal.path(RECEIPT_FILE_NAME))? {
            let current = journal
                .store
                .load_for_recovery_inspection()?
                .ok_or(Error::EvidenceChanged)?;
            if !current.state().is_terminal()
                || latest
                    .as_ref()
                    .and_then(LifecycleReleaseReceipt::data_receipt)
                    != Some(&current)
            {
                return Err(Error::EvidenceChanged);
            }
            return Ok(None);
        }
        if fs::read_dir(&journal.store.state_directory)
            .map_err(|_| Error::Io)?
            .next()
            .is_some()
        {
            return Err(Error::EvidenceChanged);
        }
        match latest {
            Some(LifecycleReleaseReceipt::Cancellation(proof)) => MaintenanceInspection {
                phase: MaintenancePhase::CancellationReleased,
                preparation: proof.preparation().clone(),
                handed_off_receipt: None,
                terminal_release: None,
                cancellation_outer: Some(proof.archive().outer().clone()),
            },
            _ => return Ok(None),
        }
    };
    Ok(Some(result))
}
