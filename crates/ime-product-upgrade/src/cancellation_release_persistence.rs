//! Exclusive writes retain unknown temporaries; bound renames can resume.
use super::*;

impl CancellationReleaseStore {
    pub(super) fn sync_file(
        &self,
        path: &Path,
        identity: &PreparationFileIdentity,
        hasher: &impl PreparationHasher,
    ) -> Result<()> {
        if self.journal.evidence(path, hasher)? != *identity {
            return Err(Error::EvidenceChanged);
        }
        let file = File::open(path).map_err(|_| Error::Io)?;
        let metadata = file.metadata().map_err(|_| Error::Io)?;
        if metadata.ino() != identity.inode || metadata.dev() != identity.device_id {
            return Err(Error::EvidenceChanged);
        }
        file.sync_all().map_err(|_| Error::Io)?;
        if self.journal.evidence(path, hasher)? != *identity {
            return Err(Error::EvidenceChanged);
        }
        Ok(())
    }
    pub(super) fn write_proof(
        &self,
        guard: &UpgradeProcessGuard,
        proof: &CancellationReleaseReceipt,
        port: &mut impl CancellationReleasePort,
        hasher: &impl PreparationHasher,
    ) -> Result<PreparationFileIdentity> {
        let directory = self.directory(proof.operation_id());
        let path = directory.join(CANCELLATION_RELEASE);
        let staged = directory.join(PROOF_TEMP);
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&staged)
            .map_err(|_| Error::Io)?;
        let created = self.journal.evidence(&staged, hasher)?;
        let metadata = file.metadata().map_err(|_| Error::Io)?;
        if metadata.ino() != created.inode || metadata.dev() != created.device_id {
            return Err(Error::EvidenceChanged);
        }
        self.checkpoint(
            guard,
            proof,
            None,
            Some((&staged, &created)),
            port,
            hasher,
            CP::ProofCreated,
            ReleasePass::Preserve,
        )?;
        let bytes = proof.encode()?;
        file.write_all(&bytes).map_err(|_| Error::Io)?;
        let written = self.journal.evidence(&staged, hasher)?;
        if !same_object(&created, &written) {
            return Err(Error::EvidenceChanged);
        }
        self.checkpoint(
            guard,
            proof,
            None,
            Some((&staged, &written)),
            port,
            hasher,
            CP::ProofWritten,
            ReleasePass::Preserve,
        )?;
        file.sync_all().map_err(|_| Error::Io)?;
        self.checkpoint(
            guard,
            proof,
            None,
            Some((&staged, &written)),
            port,
            hasher,
            CP::ProofFileSynced,
            ReleasePass::Preserve,
        )?;
        if path_exists(&path)?
            || self.journal.read_history_bytes(&staged)? != bytes
            || self.journal.evidence(&staged, hasher)? != written
        {
            return Err(Error::EvidenceChanged);
        }
        let operation = &proof.archive.directories[1];
        self.journal
            .move_cancellation_file(&staged, operation, &path, operation, &written)?;
        self.checkpoint(
            guard,
            proof,
            Some(&written),
            None,
            port,
            hasher,
            CP::ProofPublished,
            ReleasePass::Preserve,
        )?;
        sync_directory(&directory)?;
        self.checkpoint(
            guard,
            proof,
            Some(&written),
            None,
            port,
            hasher,
            CP::ProofDirectorySynced,
            ReleasePass::Preserve,
        )?;
        Ok(written)
    }
    pub(super) fn move_material(
        &self,
        guard: &UpgradeProcessGuard,
        proof: &CancellationReleaseReceipt,
        proof_identity: &PreparationFileIdentity,
        pass: ReleasePass<'_>,
        port: &mut impl CancellationReleasePort,
        hasher: &impl PreparationHasher,
    ) -> Result<()> {
        let (name, identity, points) = if matches!(pass, ReleasePass::Qualified { .. }) {
            (
                REQUEST,
                proof.archive.source.request_identity(),
                [
                    CP::BeforeMarkerMove,
                    CP::MarkerFileSynced,
                    CP::MarkerMoved,
                    CP::MarkerTargetSynced,
                    CP::MarkerSourceSynced,
                ],
            )
        } else {
            (
                ARCHIVE,
                &proof.archive_identity,
                [
                    CP::BeforeArchiveMove,
                    CP::ArchiveFileSynced,
                    CP::ArchiveMoved,
                    CP::ArchiveTargetSynced,
                    CP::ArchiveSourceSynced,
                ],
            )
        };
        self.checkpoint(
            guard,
            proof,
            Some(proof_identity),
            None,
            port,
            hasher,
            points[0],
            pass,
        )?;
        let source = self.active(name);
        let target = self.directory(proof.operation_id()).join(name);
        let location = self.unique(&source, &target)?;
        self.sync_file(&location, identity, hasher)?;
        self.checkpoint(
            guard,
            proof,
            Some(proof_identity),
            None,
            port,
            hasher,
            points[1],
            pass,
        )?;
        if location == source {
            if self.journal.evidence(&source, hasher)? != *identity {
                return Err(Error::EvidenceChanged);
            }
            self.journal.move_cancellation_file(
                &source,
                &proof.preparation().binding().state_directory,
                &target,
                &proof.archive.directories[1],
                identity,
            )?;
        }
        self.checkpoint(
            guard,
            proof,
            Some(proof_identity),
            None,
            port,
            hasher,
            points[2],
            pass,
        )?;
        sync_directory(&self.directory(proof.operation_id()))?;
        self.checkpoint(
            guard,
            proof,
            Some(proof_identity),
            None,
            port,
            hasher,
            points[3],
            pass,
        )?;
        sync_directory(&self.journal.store.state_directory)?;
        self.checkpoint(
            guard,
            proof,
            Some(proof_identity),
            None,
            port,
            hasher,
            points[4],
            pass,
        )
    }
    pub(super) fn publish_index(
        &self,
        guard: &UpgradeProcessGuard,
        proof: &CancellationReleaseReceipt,
        identity: &PreparationFileIdentity,
        port: &mut impl CancellationReleasePort,
        hasher: &impl PreparationHasher,
    ) -> Result<()> {
        self.checkpoint(
            guard,
            proof,
            Some(identity),
            None,
            port,
            hasher,
            CP::BeforeIndexWrite,
            ReleasePass::Preserve,
        )?;
        let root = self.journal.store.root.path.join(HISTORY);
        let path = root.join(INDEX);
        let expected = self
            .history()
            .cancellation_index(&proof.encoded()?, hasher)?;
        if let Some(current) = self.history().load_index(hasher)? {
            if current.index == expected {
                self.sync_file(&path, &current.identity, hasher)?;
                sync_directory(&root)?;
                return self.require_index(proof, hasher).map(|_| ());
            }
        }
        let staged = root.join(INDEX_TEMP);
        let mut file = OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&staged)
            .map_err(|_| Error::Io)?;
        let created = self.journal.evidence(&staged, hasher)?;
        let metadata = file.metadata().map_err(|_| Error::Io)?;
        if metadata.ino() != created.inode || metadata.dev() != created.device_id {
            return Err(Error::EvidenceChanged);
        }
        self.checkpoint(
            guard,
            proof,
            Some(identity),
            Some((&staged, &created)),
            port,
            hasher,
            CP::IndexCreated,
            ReleasePass::Preserve,
        )?;
        let bytes = encode(&expected)?;
        file.write_all(&bytes).map_err(|_| Error::Io)?;
        let written = self.journal.evidence(&staged, hasher)?;
        if !same_object(&created, &written) {
            return Err(Error::EvidenceChanged);
        }
        self.checkpoint(
            guard,
            proof,
            Some(identity),
            Some((&staged, &written)),
            port,
            hasher,
            CP::IndexWritten,
            ReleasePass::Preserve,
        )?;
        file.sync_all().map_err(|_| Error::Io)?;
        self.checkpoint(
            guard,
            proof,
            Some(identity),
            Some((&staged, &written)),
            port,
            hasher,
            CP::IndexFileSynced,
            ReleasePass::Preserve,
        )?;
        if self
            .history()
            .load_index_with_temp(hasher, Some(&written))?
            != proof.previous_index
            || self.journal.read_history_bytes(&staged)? != bytes
            || self.journal.evidence(&staged, hasher)? != written
        {
            return Err(Error::EvidenceChanged);
        }
        if proof.previous_index.is_none() {
            let history = &proof.archive.directories[0];
            self.journal
                .move_cancellation_file(&staged, history, &path, history, &written)?;
        } else {
            // The exact bound lifecycle head must be replaced atomically.
            fs::rename(&staged, &path).map_err(|_| Error::Io)?;
        }
        if self.journal.evidence(&path, hasher)? != written {
            return Err(Error::EvidenceChanged);
        }
        self.checkpoint(
            guard,
            proof,
            Some(identity),
            None,
            port,
            hasher,
            CP::IndexPublished,
            ReleasePass::Preserve,
        )?;
        sync_directory(&root)?;
        self.checkpoint(
            guard,
            proof,
            Some(identity),
            None,
            port,
            hasher,
            CP::IndexDirectorySynced,
            ReleasePass::Preserve,
        )?;
        self.require_index(proof, hasher).map(|_| ())
    }
}
