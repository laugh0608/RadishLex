//! The platform proves exclusive creation of the data root. This layer owns
//! the state directory, the private receipt slot and publication under guard.
use super::*;

impl InstallReceiptStore {
    /// Only for a root just created by this call's installer. Never adopt an
    /// existing directory, even if it is private and appears empty.
    pub fn create_for_first_install(
        root: VerifiedInstallRoot,
    ) -> Result<Self, InstallFilesystemError> {
        root.revalidate()?;
        require_empty(&root.path)?;
        let path = root.path.join(STATE_DIRECTORY_NAME);
        root.revalidate()?;
        DirBuilder::new().mode(0o700).create(&path).map_err(|e| {
            error(match e.kind() {
                ErrorKind::AlreadyExists => InstallFilesystemErrorCode::UnexpectedStateObject,
                _ => InstallFilesystemErrorCode::Io,
            })
        })?;
        let store = Self::open_existing(root)?;
        sync_directory(&store.state_directory)?;
        sync_directory(&store.root.path)?;
        require_empty(&store.state_directory)?;
        store.verify_install_only_root()?;
        Ok(store)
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
