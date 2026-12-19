//! Cancellation finalization is separate from material preservation. Only the
//! qualified-source step may move the last active request out of the data gate.
use super::*;

pub(super) const CANCELLATION_RELEASE: &str = "cancellation-release.json";
const PROOF_TEMP: &str = "cancellation-release.json.tmp";
const REQUEST: &str = "preparation-cancellation.json";
const ARCHIVE: &str = "cancellation-archive.json";
const OUTER_STATE: &str = ".radishlex-install-v1";
const OUTER_HISTORY: &str = ".radishlex-install-history-v1";

#[path = "cancellation_release_record.rs"]
mod record;
pub(super) use record::EncodedCancellationProof;
pub use record::{CancellationPredecessorKind, CancellationReleaseReceipt};
#[path = "cancellation_release_evidence.rs"]
pub(super) mod evidence;
#[path = "cancellation_release_persistence.rs"]
mod persistence;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancellationReleaseCheckpoint {
    Begin,
    SourceVerified,
    ProofCreated,
    ProofWritten,
    ProofFileSynced,
    ProofPublished,
    ProofDirectorySynced,
    BeforeArchiveMove,
    ArchiveFileSynced,
    ArchiveMoved,
    ArchiveTargetSynced,
    ArchiveSourceSynced,
    BeforeIndexWrite,
    IndexCreated,
    IndexWritten,
    IndexFileSynced,
    IndexPublished,
    IndexDirectorySynced,
    Ready,
    BeforeMarkerMove,
    MarkerFileSynced,
    MarkerMoved,
    MarkerTargetSynced,
    MarkerSourceSynced,
    Released,
}
use CancellationReleaseCheckpoint as CP;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CancellationReleaseRequirement {
    Preserve,
    QualifiedSource,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MarkerLocation {
    Active,
    History,
}

/// An interrupted finalization may re-enter with its request already moved.
/// Pin that starting location and the published index for this attempt only.
#[derive(Clone, Copy)]
enum ReleasePass<'a> {
    Preserve,
    Qualified {
        initial: MarkerLocation,
        index: &'a PreparationFileIdentity,
    },
}

/// Hold the real outer guard before the data guard. At every call revalidate
/// canonical old/new outer receipts, exact source programs and quiescence.
/// QualifiedSource additionally requires independent, identity-bound old-binary
/// gate/open/learning/restart qualification for this source schema. A UI flag or
/// synthetic qualification is not production authority. No production port is
/// supplied by the core, and a preserved archive alone cannot satisfy this port.
pub trait CancellationReleasePort {
    fn confirm_authority_and_quiescence(
        &mut self,
        proof: &CancellationReleaseReceipt,
        checkpoint: CancellationReleaseCheckpoint,
        requirement: CancellationReleaseRequirement,
    ) -> bool;
}

pub struct CancellationReleaseStore {
    journal: PreparationJournalStore,
}
impl CancellationReleaseStore {
    pub fn open_existing(root: VerifiedDataRoot) -> Result<Self> {
        let value = Self {
            journal: PreparationJournalStore {
                store: UpgradeReceiptStore::open_existing_directory(root)?,
            },
        };
        value.validate_active()?;
        Ok(value)
    }
    pub fn acquire_guard(&self) -> Result<UpgradeProcessGuard> {
        self.validate_active()?;
        Ok(self.journal.store.acquire_directory_guard()?)
    }

    /// Verify a fully published, still pending proof and its source/history under
    /// the existing inner guard. This entry has no mutation port and performs
    /// no SQLite open, equivalence query, fsync or marker release. The outer
    /// guard, installed products and task authorization belong to the caller.
    pub fn verify_cancellation_observation(
        &self,
        guard: &UpgradeProcessGuard,
        expected: &CancellationReleaseReceipt,
        hasher: &impl PreparationHasher,
    ) -> Result<()> {
        hasher.before_read(0).map_err(|_| Error::Io)?;
        self.journal.verify_guard(guard)?;
        let (actual, ready) = self.inspect_pending(expected.operation_id(), hasher)?;
        if !ready || actual != *expected {
            return Err(Error::EvidenceChanged);
        }
        self.journal.verify_guard(guard)?;
        hasher.before_read(0).map_err(|_| Error::Io)?;
        Ok(())
    }
    fn history(&self) -> ReleaseHistory<'_> {
        ReleaseHistory {
            journal: &self.journal,
        }
    }
    fn active(&self, name: &str) -> PathBuf {
        self.journal.store.state_directory.join(name)
    }
    fn directory(&self, operation: &str) -> PathBuf {
        self.journal.store.root.path.join(HISTORY).join(operation)
    }
    fn unique(&self, source: &Path, target: &Path) -> Result<PathBuf> {
        match (path_exists(source)?, path_exists(target)?) {
            (true, false) => Ok(source.to_owned()),
            (false, true) => Ok(target.to_owned()),
            _ => Err(Error::EvidenceChanged),
        }
    }
    fn marker_location(&self, operation: &str) -> Result<MarkerLocation> {
        let active = self.active(REQUEST);
        let archived = self.directory(operation).join(REQUEST);
        if self.unique(&active, &archived)? == active {
            Ok(MarkerLocation::Active)
        } else {
            Ok(MarkerLocation::History)
        }
    }
    fn validate_active(&self) -> Result<()> {
        self.journal.store.revalidate()?;
        for entry in fs::read_dir(&self.journal.store.state_directory).map_err(|_| Error::Io)? {
            let entry = entry.map_err(|_| Error::Io)?;
            if entry.file_name() != REQUEST && entry.file_name() != ARCHIVE {
                return Err(Error::EvidenceChanged);
            }
            self.journal.private_metadata(&entry.path())?;
        }
        Ok(())
    }
    pub(in super::super) fn inspect_pending(
        &self,
        operation: &str,
        hasher: &impl PreparationHasher,
    ) -> Result<(CancellationReleaseReceipt, bool)> {
        if !valid_id(operation) || !path_exists(&self.active(REQUEST))? {
            return Err(Error::InvalidPhase);
        }
        let path = self.directory(operation).join(CANCELLATION_RELEASE);
        let identity = self.journal.evidence(&path, hasher)?;
        let encoded = self.history().read_cancellation(&path, hasher)?;
        let proof = encoded.receipt();
        if proof.operation_id() != operation {
            return Err(Error::EvidenceChanged);
        }
        let index = self.history().load_index(hasher)?;
        let published = self.verify_live_readonly(proof, Some(&identity), None, hasher)?;
        let expected_index = published.as_ref().or_else(|| {
            proof
                .previous_index
                .as_ref()
                .map(|previous| &previous.identity)
        });
        if self.journal.evidence(&path, hasher)? != identity
            || index.as_ref().map(|value| &value.identity) != expected_index
            || self.history().load_index(hasher)? != index
            || self.marker_location(operation)? != MarkerLocation::Active
            || (published.is_some() && path_exists(&self.active(ARCHIVE))?)
        {
            return Err(Error::EvidenceChanged);
        }
        Ok((encoded.into_receipt(), published.is_some()))
    }

    /// Persist a complete immutable proof, seal the archive and publish the one
    /// lifecycle locator. The request remains active and startup stays blocked.
    pub fn prepare_cancellation_release(
        &self,
        guard: &UpgradeProcessGuard,
        operation: &str,
        port: &mut impl CancellationReleasePort,
        hasher: &impl PreparationHasher,
    ) -> Result<CancellationReleaseReceipt> {
        if !valid_id(operation) {
            return Err(Error::EvidenceChanged);
        }
        self.journal.verify_guard(guard)?;
        self.validate_active()?;
        if !path_exists(&self.active(REQUEST))? {
            return Err(Error::InvalidPhase);
        }
        let path = self.directory(operation).join(CANCELLATION_RELEASE);
        let (proof, mut identity) =
            if let Some(identity) = self.history().optional_file(&path, hasher)? {
                let proof = self
                    .history()
                    .read_cancellation(&path, hasher)?
                    .into_receipt();
                (proof, Some(identity))
            } else {
                let archive_path = self.active(ARCHIVE);
                let archive_identity = self.journal.evidence(&archive_path, hasher)?;
                // Existing preservation reader verifies all bound materials before
                // any finalization file is introduced into its strict namespace.
                let root = VerifiedDataRoot::verify(
                    &self.journal.store.root.path,
                    self.journal.store.root.expected_owner_id,
                )?;
                let store = CancellationArchiveStore::open_existing(root)?;
                let archive = store
                    .load_guarded(guard, hasher)?
                    .ok_or(Error::InvalidPhase)?;
                let prep = archive.request.preparation();
                let inventory = if prep.binding().previous_data_operation_id.is_none()
                    && prep.previous_release_index_identity().is_none()
                {
                    PreviousInventory::empty(
                        &self.journal,
                        operation,
                        prep.binding().previous_install_operation_id.as_deref(),
                    )?
                } else {
                    self.journal.load_previous_inventory(prep, hasher)?
                };
                let previous = self.history().load_index(hasher)?;
                let proof = CancellationReleaseReceipt::new(
                    archive,
                    archive_identity,
                    inventory.receipt,
                    previous,
                )?;
                (proof, None)
            };
        if proof.operation_id() != operation {
            return Err(Error::EvidenceChanged);
        }
        self.checkpoint(
            guard,
            &proof,
            identity.as_ref(),
            None,
            port,
            hasher,
            CP::Begin,
            ReleasePass::Preserve,
        )?;
        self.verify_source_equivalence(&proof)?;
        self.checkpoint(
            guard,
            &proof,
            identity.as_ref(),
            None,
            port,
            hasher,
            CP::SourceVerified,
            ReleasePass::Preserve,
        )?;
        if identity.is_none() {
            identity = Some(self.write_proof(guard, &proof, port, hasher)?);
        }
        let identity = identity.ok_or(Error::EvidenceChanged)?;
        self.sync_file(&path, &identity, hasher)?;
        sync_directory(&self.directory(operation))?;
        self.move_material(
            guard,
            &proof,
            &identity,
            ReleasePass::Preserve,
            port,
            hasher,
        )?;
        self.publish_index(guard, &proof, &identity, port, hasher)?;
        self.checkpoint(
            guard,
            &proof,
            Some(&identity),
            None,
            port,
            hasher,
            CP::Ready,
            ReleasePass::Preserve,
        )?;
        Ok(proof)
    }
    /// Separate final step. Without qualified source authority this retains the
    /// last marker, even when a cancel_ready proof and index have been published.
    pub fn finish_cancellation_release(
        self,
        guard: &UpgradeProcessGuard,
        operation: &str,
        port: &mut impl CancellationReleasePort,
        hasher: &impl PreparationHasher,
    ) -> Result<(UpgradeReceiptStore, CancellationReleaseReceipt)> {
        if !valid_id(operation) {
            return Err(Error::EvidenceChanged);
        }
        self.journal.verify_guard(guard)?;
        self.validate_active()?;
        let path = self.directory(operation).join(CANCELLATION_RELEASE);
        let identity = self.journal.evidence(&path, hasher)?;
        let proof = self
            .history()
            .read_cancellation(&path, hasher)?
            .into_receipt();
        if proof.operation_id() != operation {
            return Err(Error::EvidenceChanged);
        }
        let index = self.require_index(&proof, hasher)?;
        if path_exists(&self.active(ARCHIVE))? {
            return Err(Error::InvalidPhase);
        }
        let pass = ReleasePass::Qualified {
            initial: self.marker_location(operation)?,
            index: &index,
        };
        self.checkpoint(
            guard,
            &proof,
            Some(&identity),
            None,
            port,
            hasher,
            CP::Begin,
            pass,
        )?;
        self.verify_source_equivalence(&proof)?;
        self.checkpoint(
            guard,
            &proof,
            Some(&identity),
            None,
            port,
            hasher,
            CP::SourceVerified,
            pass,
        )?;
        self.move_material(guard, &proof, &identity, pass, port, hasher)?;
        self.checkpoint(
            guard,
            &proof,
            Some(&identity),
            None,
            port,
            hasher,
            CP::Released,
            pass,
        )?;
        if self.journal.store.load_guarded(guard)?.is_some() {
            return Err(Error::EvidenceChanged);
        }
        Ok((self.journal.store, proof))
    }
    fn require_index(
        &self,
        proof: &CancellationReleaseReceipt,
        hasher: &impl PreparationHasher,
    ) -> Result<PreparationFileIdentity> {
        let actual = self
            .history()
            .load_index(hasher)?
            .ok_or(Error::EvidenceChanged)?;
        if actual.index
            != self
                .history()
                .cancellation_index(&proof.encoded()?, hasher)?
        {
            return Err(Error::EvidenceChanged);
        }
        Ok(actual.identity)
    }
    #[allow(clippy::too_many_arguments)]
    fn checkpoint(
        &self,
        guard: &UpgradeProcessGuard,
        proof: &CancellationReleaseReceipt,
        identity: Option<&PreparationFileIdentity>,
        temporary: Option<(&Path, &PreparationFileIdentity)>,
        port: &mut impl CancellationReleasePort,
        hasher: &impl PreparationHasher,
        point: CP,
        pass: ReleasePass<'_>,
    ) -> Result<()> {
        let (requirement, expected_marker, pinned_index) = match pass {
            ReleasePass::Preserve => (
                CancellationReleaseRequirement::Preserve,
                MarkerLocation::Active,
                None,
            ),
            ReleasePass::Qualified { initial, index } => {
                let marker = match point {
                    CP::Begin
                    | CP::SourceVerified
                    | CP::BeforeMarkerMove
                    | CP::MarkerFileSynced => initial,
                    CP::MarkerMoved
                    | CP::MarkerTargetSynced
                    | CP::MarkerSourceSynced
                    | CP::Released => MarkerLocation::History,
                    _ => return Err(Error::InvalidPhase),
                };
                (
                    CancellationReleaseRequirement::QualifiedSource,
                    marker,
                    Some(index),
                )
            }
        };
        let verify = || {
            let index = self.verify_live(guard, proof, identity, temporary, hasher)?;
            let archive_active = path_exists(&self.active(ARCHIVE))?;
            match point {
                CP::ArchiveMoved
                | CP::ArchiveTargetSynced
                | CP::ArchiveSourceSynced
                | CP::BeforeIndexWrite
                | CP::IndexCreated
                | CP::IndexWritten
                | CP::IndexFileSynced
                    if archive_active =>
                {
                    return Err(Error::EvidenceChanged)
                }
                CP::IndexPublished | CP::IndexDirectorySynced | CP::Ready if index.is_none() => {
                    return Err(Error::EvidenceChanged);
                }
                _ => {}
            }
            if pinned_index.is_some_and(|expected| index.as_ref() != Some(expected))
                || self.marker_location(proof.operation_id())? != expected_marker
            {
                return Err(Error::EvidenceChanged);
            }
            Ok((index, archive_active))
        };
        let before = verify()?;
        if !port.confirm_authority_and_quiescence(proof, point, requirement) {
            return Err(Error::AuthorityNotProven);
        }
        if verify()? != before {
            return Err(Error::EvidenceChanged);
        }
        Ok(())
    }
}
