//! The platform selects the fixed paths. The core exclusively creates both
//! private directories and issues a one-use publication handle.
use super::*;
use crate::InstallOperationKind;
use std::collections::hash_map::RandomState;
use std::hash::BuildHasher;
use std::sync::OnceLock;

/// Ephemeral binding for a read-only projection and its guarded execution.
/// It is neither serialized nor included in platform diagnostics.
#[derive(Clone, Copy, PartialEq, Eq)]
pub struct InstallReceiptBinding {
    operation_id: [u8; 32],
    previous_operation_id: Option<[u8; 32]>,
    operation_kind: InstallOperationKind,
    state: InstallState,
    root: (u64, u64),
    directory: DirectoryIdentity,
    file: FileIdentity,
    observed_bytes: u64,
}

impl fmt::Debug for InstallReceiptBinding {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InstallReceiptBinding")
            .finish_non_exhaustive()
    }
}

impl InstallReceiptStore {
    /// Inspect the same receipt that produced the Installer's status. Normal
    /// program startup continues to use the stricter no-socket observation.
    pub fn load_for_product_inspection(
        &self,
        status: InstallStatusResult,
    ) -> Result<InstallReceipt, InstallFilesystemError> {
        let changed = || error(InstallFilesystemErrorCode::IdentityChanged);
        let expected = status.receipt_binding().ok_or_else(changed)?;

        // A crash while preparing a retry or reinstall can leave a stale
        // guard beside its *terminal* predecessor, before the new prepared
        // receipt exists. Inspect it exactly as for an interrupted install.
        let recovery = match expected.operation_kind {
            InstallOperationKind::FirstInstall => expected.state != InstallState::Completed,
            InstallOperationKind::RemovePrograms => expected.state == InstallState::Completed,
            _ => false,
        };
        let (receipt, observed) = if recovery {
            self.inspect_bound_receipt()?.ok_or_else(changed)?
        } else {
            let _directory = self.observe_directory()?;
            let (receipt, bytes, file) = self.load_uncontended()?.ok_or_else(changed)?;
            self.bind_receipt(receipt, file, &bytes)?
        };
        if observed != expected {
            return Err(changed());
        }
        Ok(receipt)
    }

    pub(super) fn read_bound_receipt(
        &self,
    ) -> Result<Option<(InstallReceipt, InstallReceiptBinding)>, InstallFilesystemError> {
        let Some((receipt, bytes, file)) = self.load_current_internal()? else {
            return Ok(None);
        };
        self.bind_receipt(receipt, file, &bytes).map(Some)
    }

    fn bind_receipt(
        &self,
        receipt: InstallReceipt,
        file: FileIdentity,
        bytes: &[u8],
    ) -> Result<(InstallReceipt, InstallReceiptBinding), InstallFilesystemError> {
        // Process-local change detector for in-place, same-length edits. Never
        // persisted or used as evidence of authenticity. Under the guard the
        // executor additionally compares the complete canonical receipt.
        static PROJECTION: OnceLock<RandomState> = OnceLock::new();
        let operation = |id: &str| {
            id.as_bytes()
                .try_into()
                .map_err(|_| error(InstallFilesystemErrorCode::InvalidReceipt))
        };
        let root = self.root_identity();
        let binding = InstallReceiptBinding {
            operation_id: operation(receipt.operation_id())?,
            previous_operation_id: receipt.previous_operation_id().map(operation).transpose()?,
            operation_kind: receipt.operation_kind(),
            state: receipt.state(),
            root: (root.device_id(), root.inode()),
            directory: self.state_directory_identity,
            file,
            observed_bytes: PROJECTION.get_or_init(RandomState::new).hash_one(bytes),
        };
        Ok((receipt, binding))
    }

    /// Open neither prior root nor prior state, including empty directories.
    /// A failed attempt deliberately leaves any new directories in place.
    pub fn create_for_first_install(
        data_root: impl AsRef<Path>,
        expected_owner_id: u32,
    ) -> Result<Self, InstallFilesystemError> {
        let data_root = data_root.as_ref();
        let unsafe_root = || error(InstallFilesystemErrorCode::UnsafeDataRoot);
        let parent = data_root.parent().ok_or_else(unsafe_root)?;
        if !data_root.is_absolute()
            || data_root.file_name().is_none()
            || data_root
                .components()
                .any(|part| matches!(part, Component::CurDir | Component::ParentDir))
        {
            return Err(unsafe_root());
        }
        let inspect_parent = || {
            let metadata = fs::symlink_metadata(parent).map_err(|_| unsafe_root())?;
            if !metadata.is_dir()
                || metadata.uid() != expected_owner_id
                || metadata.mode() & 0o022 != 0
                || fs::canonicalize(parent).map_err(|_| unsafe_root())? != parent
            {
                return Err(unsafe_root());
            }
            Ok(DirectoryIdentity::from_metadata(&metadata))
        };
        let expected_parent = inspect_parent()?;
        create_private_directory(data_root)?;
        let root = VerifiedInstallRoot::verify(data_root, expected_owner_id)?;
        if inspect_parent()? != expected_parent {
            return Err(error(InstallFilesystemErrorCode::IdentityChanged));
        }
        sync_directory(data_root)?;
        sync_directory(parent)?;
        root.revalidate()?;
        require_empty(&root.path)?;
        let path = root.path.join(STATE_DIRECTORY_NAME);
        root.revalidate()?;
        create_private_directory(&path)?;
        let store = Self::open_existing(root)?;
        sync_directory(&store.state_directory)?;
        sync_directory(&store.root.path)?;
        if inspect_parent()? != expected_parent {
            return Err(error(InstallFilesystemErrorCode::IdentityChanged));
        }
        require_empty(&store.state_directory)?;
        store.verify_install_only_root()?;
        store.first_publication.store(true, Ordering::Relaxed);
        Ok(store)
    }

    /// Only the exclusive creator can publish once. The flag is local to
    /// this non-cloneable handle and never reconstructed from disk.
    pub fn verify_first_publication(&self) -> Result<(), InstallFilesystemError> {
        if !self.first_publication.load(Ordering::Relaxed) {
            return Err(error(InstallFilesystemErrorCode::InvalidReceiptReplacement));
        }
        self.verify_install_only_root()?;
        require_empty(&self.state_directory)
    }

    /// Fresh installation before first launch permits no user data, history
    /// or inner transaction. Reinstallation has an explicit predecessor.
    pub fn verify_install_only_root(&self) -> Result<(), InstallFilesystemError> {
        self.revalidate()?;
        for entry in
            fs::read_dir(&self.root.path).map_err(|_| error(InstallFilesystemErrorCode::Io))?
        {
            if entry
                .map_err(|_| error(InstallFilesystemErrorCode::Io))?
                .file_name()
                != STATE_DIRECTORY_NAME
            {
                return Err(error(InstallFilesystemErrorCode::UnexpectedStateObject));
            }
        }
        self.validate_known_entries()?;
        self.revalidate()
    }

    pub(super) fn publish_first_receipt(
        &self,
        guard: &InstallProcessGuard,
        expected: &[u8],
        staged_identity: FileIdentity,
    ) -> Result<(), InstallFilesystemError> {
        self.verify_install_only_root()?;
        let staged = self.staged_receipt_path();
        let (bytes, identity) = read_private_file(&staged, self.root.expected_owner_id)?
            .ok_or_else(|| error(InstallFilesystemErrorCode::IdentityChanged))?;
        if bytes != expected || identity != staged_identity {
            return Err(error(InstallFilesystemErrorCode::IdentityChanged));
        }
        self.verify_guard(guard)?;
        let state = self.state_directory_identity;
        let parent = (state.device_id, state.inode);
        radishlex_ime_exclusive_rename::rename_exclusive(
            &staged,
            parent,
            &self.receipt_path(),
            parent,
        )
        .map_err(|e| {
            error(match e.kind() {
                ErrorKind::AlreadyExists | ErrorKind::InvalidInput => {
                    InstallFilesystemErrorCode::IdentityChanged
                }
                _ => InstallFilesystemErrorCode::Io,
            })
        })?;
        if path_exists(&staged)? {
            return Err(error(InstallFilesystemErrorCode::IdentityChanged));
        }
        Ok(())
    }
}

fn create_private_directory(path: &Path) -> Result<(), InstallFilesystemError> {
    DirBuilder::new().mode(0o700).create(path).map_err(|e| {
        error(match e.kind() {
            ErrorKind::AlreadyExists => InstallFilesystemErrorCode::UnexpectedStateObject,
            _ => InstallFilesystemErrorCode::Io,
        })
    })
}

fn require_empty(directory: &Path) -> Result<(), InstallFilesystemError> {
    if fs::read_dir(directory)
        .and_then(|mut entries| entries.next().transpose())
        .map_err(|_| error(InstallFilesystemErrorCode::Io))?
        .is_some()
    {
        return Err(error(InstallFilesystemErrorCode::UnexpectedStateObject));
    }
    Ok(())
}
