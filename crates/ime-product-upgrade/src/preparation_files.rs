use std::io::Seek;

use crate::{PreparationFamily, PreparationFileIdentity};

use super::*;

impl VerifiedDataRoot {
    /// Metadata only, before offering or starting a new WAL preparation. Never
    /// use this to classify a maintenance journal during resume or cancellation.
    /// The physical size gives a lower bound. Recompute with the logical
    /// snapshot size during protected preparation.
    pub fn inspect_preparation_source(
        &self,
        predecessor: Option<&UpgradeReceipt>,
    ) -> Result<SourcePreparationSpaceBudget> {
        self.revalidate()?;
        let source = self.path.join("userdb.sqlite3");
        let present = path_exists(&source)?;
        for suffix in ["-wal", "-shm"] {
            let path = sidecar(&source, suffix);
            if path_exists(&path)? {
                self.preparation_file_metadata(&path)?;
                if !present {
                    return Err(Error::Maintenance(UserDbMaintenanceError::SidecarRemaining));
                }
            }
        }
        if path_exists(&sidecar(&source, "-journal"))? {
            return Err(Error::Maintenance(UserDbMaintenanceError::SidecarRemaining));
        }
        let settings = self.preparation_settings_bytes()?;
        self.revalidate()?;
        if !present {
            return Err(
                if predecessor.is_some_and(|r| {
                    r.artifacts()
                        .iter()
                        .any(|a| a.slot() == crate::UpgradeArtifactSlot::SourceDatabase)
                }) {
                    Error::MissingRecordedDatabase
                } else {
                    Error::UnprovenDatabaseAbsence
                },
            );
        }
        let bytes = self.preparation_file_metadata(&source)?.len();
        SourcePreparationSpaceBudget::required(bytes, settings)
    }

    fn preparation_settings_bytes(&self) -> Result<u64> {
        let settings = self.path.join("manager-settings.json");
        if path_exists(&settings)? {
            Ok(self.preparation_file_metadata(&settings)?.len())
        } else {
            Ok(0)
        }
    }

    fn preparation_file_metadata(&self, path: &Path) -> Result<Metadata> {
        let metadata = fs::symlink_metadata(path).map_err(|_| Error::EvidenceChanged)?;
        if !metadata.file_type().is_file()
            || metadata.dev() != self.identity.device_id()
            || metadata.uid() != self.expected_owner_id
            || metadata.mode() & 0o7777 != 0o600
            || metadata.nlink() != 1
        {
            return Err(Error::EvidenceChanged);
        }
        Ok(metadata)
    }
}

impl PreparationJournalStore {
    /// An empty destination is part of the cancellation proof. Check the pinned
    /// source and use the kernel's no-replace operation, including for files
    /// crossing the two state directories. Callers verify full hashes around
    /// the move and keep their own directory sync and recovery checkpoints.
    pub(super) fn move_cancellation_file(
        &self,
        source: &Path,
        from: &PreparationDirectoryIdentity,
        target: &Path,
        to: &PreparationDirectoryIdentity,
        expected: &PreparationFileIdentity,
    ) -> Result<()> {
        let verify = |path: &Path| {
            let metadata = self.private_metadata(path)?;
            if metadata.dev() != expected.device_id
                || metadata.ino() != expected.inode
                || metadata.len() != expected.byte_len
            {
                return Err(Error::EvidenceChanged);
            }
            Ok(())
        };
        verify(source)?;
        radishlex_ime_exclusive_rename::rename_exclusive(
            source,
            (from.device_id, from.inode),
            target,
            (to.device_id, to.inode),
        )
        .map_err(|error| match error.kind() {
            ErrorKind::AlreadyExists | ErrorKind::InvalidInput => Error::EvidenceChanged,
            _ => Error::Io,
        })?;
        if path_exists(source)? {
            return Err(Error::EvidenceChanged);
        }
        verify(target)
    }

    /// One bounded observation: the returned digest describes exactly the
    /// returned bytes. Nothing survives a callback, write or later invocation.
    /// Check both the open descriptor and the private pathname before/after;
    /// hashing an independently reopened stream would not bind the decoded bytes.
    pub(super) fn read_verified_history(
        &self,
        path: &Path,
        hasher: &impl PreparationHasher,
    ) -> Result<(PreparationFileIdentity, Vec<u8>)> {
        hasher.before_read(0).map_err(|_| Error::Io)?;
        let before = self.private_metadata(path)?;
        if before.len() > MAX_PREPARATION_RECEIPT_BYTES as u64 {
            return Err(Error::EvidenceChanged);
        }
        hasher
            .before_read(MAX_PREPARATION_RECEIPT_BYTES as u64 + 1)
            .map_err(|_| Error::Io)?;
        let mut file = File::open(path).map_err(|_| Error::Io)?;
        if stamp(&file.metadata().map_err(|_| Error::Io)?) != stamp(&before) {
            return Err(Error::EvidenceChanged);
        }
        let mut bytes = Vec::new();
        (&mut file)
            .take(MAX_PREPARATION_RECEIPT_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|_| Error::Io)?;
        if bytes.len() as u64 != before.len() {
            return Err(Error::EvidenceChanged);
        }
        let mut source = bytes.as_slice();
        let digest = hasher.sha256(&mut source).map_err(|_| Error::Io)?;
        if !source.is_empty()
            || stamp(&file.metadata().map_err(|_| Error::Io)?) != stamp(&before)
            || stamp(&self.private_metadata(path)?) != stamp(&before)
        {
            return Err(Error::EvidenceChanged);
        }
        Ok((
            PreparationFileIdentity {
                device_id: before.dev(),
                inode: before.ino(),
                owner_id: before.uid(),
                mode: before.mode() & 0o7777,
                link_count: before.nlink(),
                byte_len: before.len(),
                sha256: digest.iter().map(|byte| format!("{byte:02x}")).collect(),
            },
            bytes,
        ))
    }

    pub(super) fn evidence(
        &self,
        path: &Path,
        hasher: &impl PreparationHasher,
    ) -> Result<PreparationFileIdentity> {
        hasher.before_read(0).map_err(|_| Error::Io)?;
        let before = self.private_metadata(path)?;
        let mut file = File::open(path).map_err(|_| Error::Io)?;
        if stamp(&file.metadata().map_err(|_| Error::Io)?) != stamp(&before) {
            return Err(Error::EvidenceChanged);
        }
        let digest = hasher.sha256(&mut file).map_err(|_| Error::Io)?;
        if file.stream_position().map_err(|_| Error::Io)? != before.len()
            || stamp(&file.metadata().map_err(|_| Error::Io)?) != stamp(&before)
            || stamp(&self.private_metadata(path)?) != stamp(&before)
        {
            return Err(Error::EvidenceChanged);
        }
        Ok(PreparationFileIdentity {
            device_id: before.dev(),
            inode: before.ino(),
            owner_id: before.uid(),
            mode: before.mode() & 0o7777,
            link_count: before.nlink(),
            byte_len: before.len(),
            sha256: digest.iter().map(|byte| format!("{byte:02x}")).collect(),
        })
    }

    pub(super) fn private_metadata(&self, path: &Path) -> Result<Metadata> {
        self.store.root.preparation_file_metadata(path)
    }

    pub(super) fn family(&self, hasher: &impl PreparationHasher) -> Result<PreparationFamily> {
        let family = self.read_family(hasher)?;
        if family.journal.is_some() {
            return Err(Error::Maintenance(UserDbMaintenanceError::SidecarRemaining));
        }
        Ok(family)
    }

    pub(super) fn read_family(&self, hasher: &impl PreparationHasher) -> Result<PreparationFamily> {
        let source = self.source_path();
        let optional = |suffix: &str| -> Result<Option<PreparationFileIdentity>> {
            let path = sidecar(&source, suffix);
            if path_exists(&path)? {
                Ok(Some(self.evidence(&path, hasher)?))
            } else {
                Ok(None)
            }
        };
        let family = PreparationFamily {
            database: self.evidence(&source, hasher)?,
            wal: optional("-wal")?,
            shm: optional("-shm")?,
            journal: optional("-journal")?,
        };
        let mut inodes = std::collections::BTreeSet::new();
        for file in [
            Some(&family.database),
            family.wal.as_ref(),
            family.shm.as_ref(),
            family.journal.as_ref(),
        ]
        .into_iter()
        .flatten()
        {
            if !inodes.insert(file.inode) {
                return Err(Error::EvidenceChanged);
            }
        }
        Ok(family)
    }

    pub(super) fn source_path(&self) -> PathBuf {
        self.store.root.path.join("userdb.sqlite3")
    }

    pub(super) fn verify_snapshot(
        &self,
        record: &PreparationReceipt,
        hasher: &impl PreparationHasher,
    ) -> Result<()> {
        let path = self.path(PREPARATION_SNAPSHOT);
        no_sidecars(&path)?;
        let identity = self.evidence(&path, hasher)?;
        if record.snapshot_identity() != Some(&identity) {
            return Err(Error::EvidenceChanged);
        }
        Ok(())
    }

    pub(super) fn budget(
        &self,
        logical_bytes: u64,
        port: &mut impl SourcePreparationPort,
    ) -> Result<SourcePreparationSpaceBudget> {
        let settings_bytes = self.store.root.preparation_settings_bytes()?;
        let source_bytes = self.private_metadata(&self.source_path())?.len();
        SourcePreparationSpaceBudget::evaluate(
            logical_bytes.max(source_bytes),
            settings_bytes,
            port.available_bytes().ok_or(Error::InsufficientSpace)?,
        )
    }
}

pub(super) fn no_sidecars(path: &Path) -> Result<()> {
    for suffix in ["-wal", "-shm", "-journal"] {
        if path_exists(&sidecar(path, suffix))? {
            return Err(Error::EvidenceChanged);
        }
    }
    Ok(())
}

fn sidecar(path: &Path, suffix: &str) -> PathBuf {
    let mut path = path.as_os_str().to_os_string();
    path.push(suffix);
    path.into()
}

fn stamp(metadata: &Metadata) -> (FileIdentity, i64, i64, i64, i64) {
    (
        FileIdentity::from_metadata(metadata),
        metadata.mtime(),
        metadata.mtime_nsec(),
        metadata.ctime(),
        metadata.ctime_nsec(),
    )
}

pub(super) fn same_object(a: &PreparationFileIdentity, b: &PreparationFileIdentity) -> bool {
    a.device_id == b.device_id
        && a.inode == b.inode
        && a.owner_id == b.owner_id
        && a.mode == b.mode
        && a.link_count == b.link_count
}

pub(super) fn readonly_family(before: &PreparationFamily, after: &PreparationFamily) -> Result<()> {
    if before.database != after.database
        || before.journal.is_some()
        || after.journal.is_some()
        || before
            .wal
            .as_ref()
            .is_some_and(|wal| after.wal.as_ref() != Some(wal))
        || (before.wal.is_none() && after.wal.as_ref().is_some_and(|wal| wal.byte_len != 0))
    {
        return Err(Error::EvidenceChanged);
    }
    Ok(())
}
