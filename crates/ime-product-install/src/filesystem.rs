use radishlex_ime_exclusive_rename::guard::{
    inspect_socket, DirectoryIdentity, GuardError, GuardSocket, SocketIdentity,
};
use std::fmt;
use std::fs::{self, DirBuilder, File, Metadata, OpenOptions};
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::{DirBuilderExt, FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
#[cfg(test)]
use std::os::unix::net::UnixListener;
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};

use crate::{
    evaluate_install_startup_receipt, InstallReceipt, InstallRootIdentity,
    InstallStartupGateDecision, InstallStartupGateErrorCode, InstallStartupGateResult,
    InstallState, InstallStatusDecision, InstallStatusResult, RunningProgramIdentity,
    MAX_INSTALL_RECEIPT_BYTES,
};

const STATE_DIRECTORY_NAME: &str = ".radishlex-install-v1";
const RECEIPT_FILE_NAME: &str = "receipt.json";
const STAGED_RECEIPT_FILE_NAME: &str = "receipt.json.tmp";

mod first_install;
pub use first_install::InstallReceiptBinding;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InstallFilesystemErrorCode {
    UnsafeDataRoot,
    UnsafeStateDirectory,
    UnexpectedStateObject,
    InvalidReceipt,
    InvalidReceiptReplacement,
    InterruptedReceiptWrite,
    OperationAlreadyActive,
    IdentityChanged,
    Io,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InstallFilesystemError {
    code: InstallFilesystemErrorCode,
}

impl InstallFilesystemError {
    const fn new(code: InstallFilesystemErrorCode) -> Self {
        Self { code }
    }

    pub const fn code(self) -> InstallFilesystemErrorCode {
        self.code
    }
}

impl fmt::Display for InstallFilesystemError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self.code {
            InstallFilesystemErrorCode::UnsafeDataRoot => "install data root is unsafe",
            InstallFilesystemErrorCode::UnsafeStateDirectory => "install state directory is unsafe",
            InstallFilesystemErrorCode::UnexpectedStateObject => {
                "install state directory contains an unexpected object"
            }
            InstallFilesystemErrorCode::InvalidReceipt => "install receipt is invalid",
            InstallFilesystemErrorCode::InvalidReceiptReplacement => {
                "install receipt replacement is invalid"
            }
            InstallFilesystemErrorCode::InterruptedReceiptWrite => {
                "install receipt write requires recovery"
            }
            InstallFilesystemErrorCode::OperationAlreadyActive => {
                "another install operation is active"
            }
            InstallFilesystemErrorCode::IdentityChanged => "install filesystem identity changed",
            InstallFilesystemErrorCode::Io => "install filesystem operation failed",
        })
    }
}

impl std::error::Error for InstallFilesystemError {}

pub struct VerifiedInstallRoot {
    path: PathBuf,
    expected_owner_id: u32,
    identity: InstallRootIdentity,
}

impl fmt::Debug for VerifiedInstallRoot {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("VerifiedInstallRoot")
            .field("expected_owner_id", &self.expected_owner_id)
            .field("identity", &self.identity)
            .finish()
    }
}

impl VerifiedInstallRoot {
    pub fn verify(
        path: impl AsRef<Path>,
        expected_owner_id: u32,
    ) -> Result<Self, InstallFilesystemError> {
        let path = path.as_ref();
        if !path.is_absolute()
            || path
                .components()
                .any(|part| matches!(part, Component::CurDir | Component::ParentDir))
        {
            return Err(error(InstallFilesystemErrorCode::UnsafeDataRoot));
        }
        let canonical = fs::canonicalize(path)
            .map_err(|_| error(InstallFilesystemErrorCode::UnsafeDataRoot))?;
        if canonical != path {
            return Err(error(InstallFilesystemErrorCode::UnsafeDataRoot));
        }
        let metadata = fs::symlink_metadata(path)
            .map_err(|_| error(InstallFilesystemErrorCode::UnsafeDataRoot))?;
        verify_private_directory(&metadata, expected_owner_id, 0o700)
            .map_err(|_| error(InstallFilesystemErrorCode::UnsafeDataRoot))?;
        let identity = root_identity(&metadata)
            .map_err(|_| error(InstallFilesystemErrorCode::UnsafeDataRoot))?;
        Ok(Self {
            path: path.to_path_buf(),
            expected_owner_id,
            identity,
        })
    }

    pub fn identity(&self) -> &InstallRootIdentity {
        &self.identity
    }

    fn revalidate(&self) -> Result<(), InstallFilesystemError> {
        let canonical = fs::canonicalize(&self.path)
            .map_err(|_| error(InstallFilesystemErrorCode::IdentityChanged))?;
        if canonical != self.path {
            return Err(error(InstallFilesystemErrorCode::IdentityChanged));
        }
        let metadata = fs::symlink_metadata(&self.path)
            .map_err(|_| error(InstallFilesystemErrorCode::IdentityChanged))?;
        verify_private_directory(&metadata, self.expected_owner_id, 0o700)
            .map_err(|_| error(InstallFilesystemErrorCode::IdentityChanged))?;
        if root_identity(&metadata).ok().as_ref() != Some(&self.identity) {
            return Err(error(InstallFilesystemErrorCode::IdentityChanged));
        }
        Ok(())
    }
}

pub struct InstallReceiptStore {
    first_publication: AtomicBool,
    root: VerifiedInstallRoot,
    state_directory: PathBuf,
    state_directory_identity: DirectoryIdentity,
    guard_socket_path: PathBuf,
}

impl InstallReceiptStore {
    pub fn open(root: VerifiedInstallRoot) -> Result<Self, InstallFilesystemError> {
        root.revalidate()?;
        let state_directory = root.path.join(STATE_DIRECTORY_NAME);
        match DirBuilder::new().mode(0o700).create(&state_directory) {
            Ok(()) => {
                fs::set_permissions(&state_directory, fs::Permissions::from_mode(0o700))
                    .map_err(|_| error(InstallFilesystemErrorCode::Io))?;
                sync_directory(&root.path)?;
            }
            Err(io_error) if io_error.kind() == ErrorKind::AlreadyExists => {}
            Err(_) => return Err(error(InstallFilesystemErrorCode::Io)),
        }
        let metadata = fs::symlink_metadata(&state_directory)
            .map_err(|_| error(InstallFilesystemErrorCode::UnsafeStateDirectory))?;
        verify_private_directory(&metadata, root.expected_owner_id, 0o700)
            .map_err(|_| error(InstallFilesystemErrorCode::UnsafeStateDirectory))?;
        let guard_socket_path = build_guard_socket_path(&root.identity, root.expected_owner_id)?;
        let store = Self {
            first_publication: AtomicBool::new(false),
            root,
            state_directory,
            state_directory_identity: DirectoryIdentity::from_metadata(&metadata),
            guard_socket_path,
        };
        store.revalidate()?;
        store.validate_known_entries()?;
        Ok(store)
    }

    /// Fixed verified root for composition-layer read-only checks under our guard.
    pub fn data_root_path(&self) -> &Path {
        &self.root.path
    }

    pub fn root_identity(&self) -> &InstallRootIdentity {
        &self.root.identity
    }

    /// Opens an existing transaction without creating or changing any object.
    pub fn open_existing(root: VerifiedInstallRoot) -> Result<Self, InstallFilesystemError> {
        root.revalidate()?;
        let state_directory = root.path.join(STATE_DIRECTORY_NAME);
        let metadata = fs::symlink_metadata(&state_directory)
            .map_err(|_| error(InstallFilesystemErrorCode::UnsafeStateDirectory))?;
        verify_private_directory(&metadata, root.expected_owner_id, 0o700)?;
        let store = Self {
            first_publication: AtomicBool::new(false),
            guard_socket_path: build_guard_socket_path(&root.identity, root.expected_owner_id)?,
            root,
            state_directory,
            state_directory_identity: DirectoryIdentity::from_metadata(&metadata),
        };
        store.revalidate()?;
        store.validate_known_entries()?;
        Ok(store)
    }

    /// Inspects a receipt without removing a stale guard or changing transaction state.
    pub fn load_for_recovery_inspection(
        &self,
    ) -> Result<Option<InstallReceipt>, InstallFilesystemError> {
        self.inspect_bound_receipt()
            .map(|record| record.map(|(receipt, _)| receipt))
    }

    fn inspect_bound_receipt(
        &self,
    ) -> Result<Option<(InstallReceipt, InstallReceiptBinding)>, InstallFilesystemError> {
        let _directory = self.observe_directory()?;
        self.validate_known_entries()?;
        if path_exists(&self.staged_receipt_path())? {
            return Err(error(InstallFilesystemErrorCode::InterruptedReceiptWrite));
        }
        let guard = self.inspection_guard_identity()?;
        let receipt = self.read_bound_receipt()?;
        if self.inspection_guard_identity()? != guard {
            return Err(error(InstallFilesystemErrorCode::IdentityChanged));
        }
        Ok(receipt)
    }

    fn inspection_guard_identity(&self) -> Result<Option<SocketIdentity>, InstallFilesystemError> {
        self.revalidate()?;
        inspect_socket(&self.guard_socket_path, self.root.expected_owner_id).map_err(guard_error)
    }

    pub fn acquire_guard(&self) -> Result<InstallProcessGuard, InstallFilesystemError> {
        self.revalidate()?;
        self.validate_known_entries()?;
        let socket = self
            .state_directory_identity
            .acquire(&self.state_directory, &self.guard_socket_path)
            .map_err(guard_error)?;
        self.revalidate()?;
        socket.revalidate().map_err(guard_error)?;
        Ok(InstallProcessGuard {
            socket,
            root_identity: self.root.identity.clone(),
            state_directory_identity: self.state_directory_identity,
        })
    }

    fn observe_directory(&self) -> Result<File, InstallFilesystemError> {
        let directory = self
            .state_directory_identity
            .observe(&self.state_directory)
            .map_err(guard_error)?;
        self.revalidate()?;
        Ok(directory)
    }

    pub fn load(&self) -> Result<Option<InstallReceipt>, InstallFilesystemError> {
        let _directory = self.observe_directory()?;
        self.load_uncontended()
            .map(|current| current.map(|(receipt, _, _)| receipt))
    }

    /// The caller holds the shared directory descriptor. Legacy writers
    /// only publish a socket, so check it without connecting.
    fn load_uncontended(
        &self,
    ) -> Result<Option<(InstallReceipt, Vec<u8>, FileIdentity)>, InstallFilesystemError> {
        self.revalidate()?;
        self.validate_known_entries()?;
        if path_exists(&self.staged_receipt_path())? {
            return Err(error(InstallFilesystemErrorCode::InterruptedReceiptWrite));
        }
        if path_exists(&self.guard_path())? {
            let metadata = fs::symlink_metadata(self.guard_path())
                .map_err(|_| error(InstallFilesystemErrorCode::IdentityChanged))?;
            verify_private_socket(&metadata, self.root.expected_owner_id)?;
            return Err(error(InstallFilesystemErrorCode::OperationAlreadyActive));
        }
        self.load_current_internal()
    }

    pub fn load_guarded(
        &self,
        guard: &InstallProcessGuard,
    ) -> Result<Option<InstallReceipt>, InstallFilesystemError> {
        self.load_guarded_with_binding(guard)
            .map(|record| record.map(|(receipt, _)| receipt))
    }

    pub fn load_guarded_with_binding(
        &self,
        guard: &InstallProcessGuard,
    ) -> Result<Option<(InstallReceipt, InstallReceiptBinding)>, InstallFilesystemError> {
        self.verify_guard(guard)?;
        self.validate_known_entries()?;
        if path_exists(&self.staged_receipt_path())? {
            return Err(error(InstallFilesystemErrorCode::InterruptedReceiptWrite));
        }
        let record = self.read_bound_receipt()?;
        self.verify_guard(guard)?;
        Ok(record)
    }

    pub fn persist(
        &self,
        guard: &InstallProcessGuard,
        receipt: &InstallReceipt,
    ) -> Result<(), InstallFilesystemError> {
        self.revalidate()?;
        if !guard.belongs_to(self) {
            return Err(error(InstallFilesystemErrorCode::IdentityChanged));
        }
        guard.revalidate()?;
        self.validate_known_entries()?;
        if path_exists(&self.staged_receipt_path())? {
            return Err(error(InstallFilesystemErrorCode::InterruptedReceiptWrite));
        }
        validate_receipt_root(receipt, &self.root.identity)?;
        let next_bytes = receipt
            .encode()
            .map_err(|_| error(InstallFilesystemErrorCode::InvalidReceipt))?;
        let current = self.load_current_internal()?;
        if let Some((current_receipt, current_bytes, _)) = &current {
            if current_bytes == &next_bytes {
                return Ok(());
            }
            if !receipt.can_replace(current_receipt) {
                return Err(error(InstallFilesystemErrorCode::InvalidReceiptReplacement));
            }
        } else if receipt.state() != InstallState::Prepared
            || receipt.previous_operation_id.is_some()
        {
            return Err(error(InstallFilesystemErrorCode::InvalidReceiptReplacement));
        }
        let first_publication = current.is_none()
            && receipt.operation_kind() == crate::InstallOperationKind::FirstInstall;
        if first_publication {
            if !self.first_publication.swap(false, Ordering::Relaxed) {
                return Err(error(InstallFilesystemErrorCode::InvalidReceiptReplacement));
            }
            self.verify_install_only_root()?;
        }

        let staged_path = self.staged_receipt_path();
        let mut staged = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&staged_path)
            .map_err(|io_error| {
                if io_error.kind() == ErrorKind::AlreadyExists {
                    error(InstallFilesystemErrorCode::InterruptedReceiptWrite)
                } else {
                    error(InstallFilesystemErrorCode::Io)
                }
            })?;
        staged
            .set_permissions(fs::Permissions::from_mode(0o600))
            .map_err(|_| error(InstallFilesystemErrorCode::Io))?;
        staged
            .write_all(&next_bytes)
            .map_err(|_| error(InstallFilesystemErrorCode::Io))?;
        staged
            .sync_all()
            .map_err(|_| error(InstallFilesystemErrorCode::Io))?;
        let staged_metadata = staged
            .metadata()
            .map_err(|_| error(InstallFilesystemErrorCode::Io))?;
        verify_private_file(&staged_metadata, self.root.expected_owner_id)?;
        if staged_metadata.len() != next_bytes.len() as u64 {
            return Err(error(InstallFilesystemErrorCode::IdentityChanged));
        }
        let staged_identity = FileIdentity::from_metadata(&staged_metadata);

        self.revalidate()?;
        guard.revalidate()?;
        match (&current, self.load_current_internal()?) {
            (None, None) => {}
            (
                Some((_, expected_bytes, expected_identity)),
                Some((_, actual_bytes, actual_identity)),
            ) if expected_bytes == &actual_bytes && expected_identity == &actual_identity => {}
            _ => return Err(error(InstallFilesystemErrorCode::IdentityChanged)),
        }
        if first_publication {
            self.publish_first_receipt(guard, &next_bytes, staged_identity)?;
        } else {
            fs::rename(&staged_path, self.receipt_path())
                .map_err(|_| error(InstallFilesystemErrorCode::Io))?;
        }
        sync_directory(&self.state_directory)?;
        let (stored, stored_bytes, stored_identity) = self
            .load_current_internal()?
            .ok_or_else(|| error(InstallFilesystemErrorCode::IdentityChanged))?;
        if stored != *receipt || stored_bytes != next_bytes || stored_identity != staged_identity {
            return Err(error(InstallFilesystemErrorCode::IdentityChanged));
        }
        if first_publication {
            self.verify_install_only_root()?;
            self.verify_guard(guard)?;
        }
        Ok(())
    }

    pub fn verify_guard(&self, guard: &InstallProcessGuard) -> Result<(), InstallFilesystemError> {
        self.revalidate()?;
        if !guard.belongs_to(self) {
            return Err(error(InstallFilesystemErrorCode::IdentityChanged));
        }
        guard.revalidate()
    }

    pub fn verify_current(
        &self,
        guard: &InstallProcessGuard,
        receipt: &InstallReceipt,
    ) -> Result<(), InstallFilesystemError> {
        self.verify_guard(guard)?;
        self.validate_known_entries()?;
        if path_exists(&self.staged_receipt_path())? {
            return Err(error(InstallFilesystemErrorCode::InterruptedReceiptWrite));
        }
        let stored = self
            .load_current_internal()?
            .map(|(stored, _, _)| stored)
            .ok_or_else(|| error(InstallFilesystemErrorCode::InvalidReceipt))?;
        if stored != *receipt {
            return Err(error(InstallFilesystemErrorCode::InvalidReceiptReplacement));
        }
        Ok(())
    }

    fn revalidate(&self) -> Result<(), InstallFilesystemError> {
        self.root.revalidate()?;
        let metadata = fs::symlink_metadata(&self.state_directory)
            .map_err(|_| error(InstallFilesystemErrorCode::IdentityChanged))?;
        verify_private_directory(&metadata, self.root.expected_owner_id, 0o700)
            .map_err(|_| error(InstallFilesystemErrorCode::IdentityChanged))?;
        if self.state_directory_identity != DirectoryIdentity::from_metadata(&metadata) {
            return Err(error(InstallFilesystemErrorCode::IdentityChanged));
        }
        Ok(())
    }

    fn validate_known_entries(&self) -> Result<(), InstallFilesystemError> {
        for entry in fs::read_dir(&self.state_directory)
            .map_err(|_| error(InstallFilesystemErrorCode::Io))?
        {
            let name = entry
                .map_err(|_| error(InstallFilesystemErrorCode::Io))?
                .file_name();
            if name != RECEIPT_FILE_NAME && name != STAGED_RECEIPT_FILE_NAME {
                return Err(error(InstallFilesystemErrorCode::UnexpectedStateObject));
            }
        }
        Ok(())
    }

    fn load_current_internal(
        &self,
    ) -> Result<Option<(InstallReceipt, Vec<u8>, FileIdentity)>, InstallFilesystemError> {
        let Some((bytes, identity)) =
            read_private_file(&self.receipt_path(), self.root.expected_owner_id)?
        else {
            return Ok(None);
        };
        let receipt = InstallReceipt::decode(&bytes)
            .map_err(|_| error(InstallFilesystemErrorCode::InvalidReceipt))?;
        validate_receipt_root(&receipt, &self.root.identity)?;
        Ok(Some((receipt, bytes, identity)))
    }

    fn receipt_path(&self) -> PathBuf {
        self.state_directory.join(RECEIPT_FILE_NAME)
    }

    fn staged_receipt_path(&self) -> PathBuf {
        self.state_directory.join(STAGED_RECEIPT_FILE_NAME)
    }

    fn guard_path(&self) -> PathBuf {
        self.guard_socket_path.clone()
    }
}

pub struct InstallProcessGuard {
    socket: GuardSocket,
    root_identity: InstallRootIdentity,
    state_directory_identity: DirectoryIdentity,
}

impl fmt::Debug for InstallProcessGuard {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("InstallProcessGuard")
            .field("root_identity", &self.root_identity)
            .field("state_directory_identity", &self.state_directory_identity)
            .finish()
    }
}

impl InstallProcessGuard {
    fn belongs_to(&self, store: &InstallReceiptStore) -> bool {
        self.root_identity == store.root.identity
            && self.state_directory_identity == store.state_directory_identity
            && self.socket.path() == store.guard_socket_path
    }

    fn revalidate(&self) -> Result<(), InstallFilesystemError> {
        self.socket.revalidate().map_err(guard_error)
    }
}

fn guard_error(e: GuardError) -> InstallFilesystemError {
    error(match e {
        GuardError::Changed => InstallFilesystemErrorCode::IdentityChanged,
        GuardError::Busy => InstallFilesystemErrorCode::OperationAlreadyActive,
        GuardError::Io => InstallFilesystemErrorCode::Io,
    })
}

pub fn inspect_install_startup_gate(
    data_root: impl AsRef<Path>,
    expected_owner_id: u32,
    running: &RunningProgramIdentity,
) -> InstallStartupGateResult {
    inspect_install_startup_gate_with(data_root, expected_owner_id, || Some(running.clone()))
}

pub fn inspect_install_startup_gate_with<F>(
    data_root: impl AsRef<Path>,
    expected_owner_id: u32,
    running_identity: F,
) -> InstallStartupGateResult
where
    F: FnOnce() -> Option<RunningProgramIdentity>,
{
    let data_root = data_root.as_ref();
    if !data_root.is_absolute()
        || data_root
            .components()
            .any(|part| matches!(part, Component::CurDir | Component::ParentDir))
    {
        return failed(InstallStartupGateErrorCode::UnsafeDataRoot);
    }
    match fs::symlink_metadata(data_root) {
        Err(io_error) if io_error.kind() == ErrorKind::NotFound => {
            return allowed(InstallStartupGateDecision::AllowedFirstLaunch, None);
        }
        Err(_) => return failed(InstallStartupGateErrorCode::Io),
        Ok(_) => {}
    }
    let root = match VerifiedInstallRoot::verify(data_root, expected_owner_id) {
        Ok(root) => root,
        Err(_) => return failed(InstallStartupGateErrorCode::UnsafeDataRoot),
    };
    let guard_path = match build_guard_socket_path(root.identity(), expected_owner_id) {
        Ok(path) => path,
        Err(_) => return failed(InstallStartupGateErrorCode::UnsafeStateDirectory),
    };
    match fs::symlink_metadata(&guard_path) {
        Ok(metadata) => {
            if verify_private_socket(&metadata, expected_owner_id).is_err() {
                return failed(InstallStartupGateErrorCode::RootIdentityChanged);
            }
            return InstallStartupGateResult {
                decision: InstallStartupGateDecision::BlockedInstallInProgress,
                error_code: InstallStartupGateErrorCode::ActiveGuard,
                receipt_state: None,
            };
        }
        Err(io_error) if io_error.kind() == ErrorKind::NotFound => {}
        Err(_) => return failed(InstallStartupGateErrorCode::Io),
    }

    let state_directory = data_root.join(STATE_DIRECTORY_NAME);
    let state_metadata = match fs::symlink_metadata(&state_directory) {
        Err(io_error) if io_error.kind() == ErrorKind::NotFound => {
            return allowed(InstallStartupGateDecision::AllowedNoInstallState, None);
        }
        Err(_) => return failed(InstallStartupGateErrorCode::Io),
        Ok(metadata) => metadata,
    };
    if verify_private_directory(&state_metadata, expected_owner_id, 0o700).is_err() {
        return failed(InstallStartupGateErrorCode::UnsafeStateDirectory);
    }
    let store = InstallReceiptStore {
        first_publication: AtomicBool::new(false),
        guard_socket_path: guard_path,
        root,
        state_directory,
        state_directory_identity: DirectoryIdentity::from_metadata(&state_metadata),
    };
    let _directory = match store.observe_directory() {
        Ok(file) => file,
        Err(e) if e.code() == InstallFilesystemErrorCode::OperationAlreadyActive => {
            return InstallStartupGateResult {
                decision: InstallStartupGateDecision::BlockedInstallInProgress,
                error_code: InstallStartupGateErrorCode::ActiveGuard,
                receipt_state: None,
            };
        }
        Err(e) => return failed(map_startup_error(e.code())),
    };
    match store.load_uncontended() {
        Ok(None) => allowed(InstallStartupGateDecision::AllowedNoInstallState, None),
        Ok(Some((receipt, _, _))) if !receipt.state().is_terminal() => InstallStartupGateResult {
            decision: InstallStartupGateDecision::BlockedInstallInProgress,
            error_code: InstallStartupGateErrorCode::InstallInProgress,
            receipt_state: Some(receipt.state()),
        },
        Ok(Some((receipt, _, _)))
            if receipt.operation_kind() == crate::InstallOperationKind::RemovePrograms
                && receipt.state() == InstallState::Completed =>
        {
            InstallStartupGateResult {
                decision: InstallStartupGateDecision::FailedClosed,
                error_code: InstallStartupGateErrorCode::RemovedProgram,
                receipt_state: Some(receipt.state()),
            }
        }
        Ok(Some(observed)) => {
            let Some(running) = running_identity() else {
                return failed(InstallStartupGateErrorCode::ProgramIdentityChanged);
            };
            // The identity callback can outlive an observation. Recheck the
            // exact receipt object, including its bytes, under the same lock.
            match store.load_uncontended() {
                Ok(Some(current)) if current == observed => {
                    evaluate_install_startup_receipt(&current.0, &running)
                }
                Ok(_) => failed(InstallStartupGateErrorCode::RootIdentityChanged),
                Err(e) => failed(map_startup_error(e.code())),
            }
        }
        Err(error) => failed(map_startup_error(error.code())),
    }
}

pub fn inspect_install_status(
    data_root: impl AsRef<Path>,
    expected_owner_id: u32,
) -> InstallStatusResult {
    let data_root = data_root.as_ref();
    if !data_root.is_absolute()
        || data_root
            .components()
            .any(|part| matches!(part, Component::CurDir | Component::ParentDir))
    {
        return failed_status(InstallStartupGateErrorCode::UnsafeDataRoot);
    }
    match fs::symlink_metadata(data_root) {
        Err(io_error) if io_error.kind() == ErrorKind::NotFound => {
            return ready_status(InstallStatusDecision::ReadyFirstLaunch);
        }
        Err(_) => return failed_status(InstallStartupGateErrorCode::Io),
        Ok(_) => {}
    }
    let root = match VerifiedInstallRoot::verify(data_root, expected_owner_id) {
        Ok(root) => root,
        Err(_) => return failed_status(InstallStartupGateErrorCode::UnsafeDataRoot),
    };
    let guard_path = match build_guard_socket_path(root.identity(), expected_owner_id) {
        Ok(path) => path,
        Err(_) => return failed_status(InstallStartupGateErrorCode::UnsafeStateDirectory),
    };
    let state_directory = data_root.join(STATE_DIRECTORY_NAME);
    let state_metadata = match fs::symlink_metadata(&state_directory) {
        Err(io_error) if io_error.kind() == ErrorKind::NotFound => {
            return match inspect_socket(&guard_path, expected_owner_id) {
                Ok(_) => ready_status(InstallStatusDecision::ReadyNoInstallState),
                Err(GuardError::Busy) => active_status(),
                Err(e) => failed_status(map_startup_error(guard_error(e).code())),
            };
        }
        Err(_) => return failed_status(InstallStartupGateErrorCode::Io),
        Ok(metadata) => metadata,
    };
    if verify_private_directory(&state_metadata, expected_owner_id, 0o700).is_err() {
        return failed_status(InstallStartupGateErrorCode::UnsafeStateDirectory);
    }
    let store = InstallReceiptStore {
        first_publication: AtomicBool::new(false),
        guard_socket_path: guard_path,
        root,
        state_directory,
        state_directory_identity: DirectoryIdentity::from_metadata(&state_metadata),
    };
    match store.inspect_bound_receipt() {
        Err(e) if e.code() == InstallFilesystemErrorCode::OperationAlreadyActive => active_status(),
        Ok(None) => ready_status(InstallStatusDecision::ReadyNoInstallState),
        Ok(Some((receipt, binding))) => InstallStatusResult {
            receipt_binding: Some(binding),
            decision: if receipt.state().is_terminal() {
                InstallStatusDecision::TerminalReceipt
            } else {
                InstallStatusDecision::OperationInProgress
            },
            error_code: if receipt.state().is_terminal() {
                InstallStartupGateErrorCode::None
            } else {
                InstallStartupGateErrorCode::InstallInProgress
            },
            operation_kind: Some(receipt.operation_kind()),
            receipt_state: Some(receipt.state()),
            failure_code: receipt.failure_code(),
            manual_recovery_required: receipt.manual_recovery_required(),
        },
        Err(error) => failed_status(map_startup_error(error.code())),
    }
}

const fn active_status() -> InstallStatusResult {
    InstallStatusResult {
        decision: InstallStatusDecision::OperationInProgress,
        error_code: InstallStartupGateErrorCode::ActiveGuard,
        receipt_binding: None,
        operation_kind: None,
        receipt_state: None,
        failure_code: None,
        manual_recovery_required: false,
    }
}

const fn ready_status(decision: InstallStatusDecision) -> InstallStatusResult {
    InstallStatusResult {
        decision,
        error_code: InstallStartupGateErrorCode::None,
        receipt_binding: None,
        operation_kind: None,
        receipt_state: None,
        failure_code: None,
        manual_recovery_required: false,
    }
}

const fn failed_status(error_code: InstallStartupGateErrorCode) -> InstallStatusResult {
    InstallStatusResult {
        decision: InstallStatusDecision::FailedClosed,
        error_code,
        receipt_binding: None,
        operation_kind: None,
        receipt_state: None,
        failure_code: None,
        manual_recovery_required: false,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct FileIdentity {
    device_id: u64,
    inode: u64,
    owner_id: u32,
    mode: u32,
    link_count: u64,
    byte_len: u64,
}

impl FileIdentity {
    fn from_metadata(metadata: &Metadata) -> Self {
        Self {
            device_id: metadata.dev(),
            inode: metadata.ino(),
            owner_id: metadata.uid(),
            mode: metadata.mode() & 0o7777,
            link_count: metadata.nlink(),
            byte_len: metadata.len(),
        }
    }
}

fn validate_receipt_root(
    receipt: &InstallReceipt,
    root: &InstallRootIdentity,
) -> Result<(), InstallFilesystemError> {
    if receipt.root_identity() == root {
        Ok(())
    } else {
        Err(error(InstallFilesystemErrorCode::IdentityChanged))
    }
}

fn root_identity(metadata: &Metadata) -> Result<InstallRootIdentity, InstallFilesystemError> {
    InstallRootIdentity::new(
        metadata.dev(),
        metadata.ino(),
        metadata.uid(),
        metadata.mode() & 0o7777,
    )
    .map_err(|_| error(InstallFilesystemErrorCode::UnsafeDataRoot))
}

fn verify_private_directory(
    metadata: &Metadata,
    expected_owner_id: u32,
    expected_mode: u32,
) -> Result<(), InstallFilesystemError> {
    if !metadata.file_type().is_dir()
        || metadata.uid() != expected_owner_id
        || metadata.mode() & 0o7777 != expected_mode
        || metadata.nlink() == 0
    {
        return Err(error(InstallFilesystemErrorCode::UnsafeStateDirectory));
    }
    Ok(())
}

fn verify_private_file(
    metadata: &Metadata,
    expected_owner_id: u32,
) -> Result<(), InstallFilesystemError> {
    if !metadata.file_type().is_file()
        || metadata.uid() != expected_owner_id
        || metadata.mode() & 0o7777 != 0o600
        || metadata.nlink() != 1
        || metadata.len() > MAX_INSTALL_RECEIPT_BYTES as u64
    {
        return Err(error(InstallFilesystemErrorCode::InvalidReceipt));
    }
    Ok(())
}

fn verify_private_socket(
    metadata: &Metadata,
    expected_owner_id: u32,
) -> Result<(), InstallFilesystemError> {
    if !metadata.file_type().is_socket()
        || metadata.uid() != expected_owner_id
        || metadata.mode() & 0o7777 != 0o600
        || metadata.nlink() != 1
    {
        return Err(error(InstallFilesystemErrorCode::IdentityChanged));
    }
    Ok(())
}

fn build_guard_socket_path(
    root: &InstallRootIdentity,
    expected_owner_id: u32,
) -> Result<PathBuf, InstallFilesystemError> {
    let guard_root = [Path::new("/private/tmp"), Path::new("/tmp")]
        .into_iter()
        .find_map(|candidate| {
            let canonical = fs::canonicalize(candidate).ok()?;
            if canonical != candidate {
                return None;
            }
            let metadata = fs::symlink_metadata(candidate).ok()?;
            if metadata.file_type().is_dir()
                && metadata.uid() == 0
                && metadata.mode() & 0o7777 == 0o1777
            {
                Some(candidate.to_path_buf())
            } else {
                None
            }
        })
        .ok_or_else(|| error(InstallFilesystemErrorCode::UnsafeStateDirectory))?;
    Ok(guard_root.join(format!(
        "rlx-install-{expected_owner_id}-{:x}-{:x}.sock",
        root.device_id(),
        root.inode()
    )))
}

fn read_private_file(
    path: &Path,
    expected_owner_id: u32,
) -> Result<Option<(Vec<u8>, FileIdentity)>, InstallFilesystemError> {
    let before = match fs::symlink_metadata(path) {
        Ok(metadata) => metadata,
        Err(io_error) if io_error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(error(InstallFilesystemErrorCode::Io)),
    };
    verify_private_file(&before, expected_owner_id)?;
    let before_identity = FileIdentity::from_metadata(&before);
    let mut file = File::open(path).map_err(|_| error(InstallFilesystemErrorCode::Io))?;
    if FileIdentity::from_metadata(
        &file
            .metadata()
            .map_err(|_| error(InstallFilesystemErrorCode::Io))?,
    ) != before_identity
    {
        return Err(error(InstallFilesystemErrorCode::IdentityChanged));
    }
    let mut bytes = Vec::with_capacity(before.len() as usize);
    Read::by_ref(&mut file)
        .take(MAX_INSTALL_RECEIPT_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| error(InstallFilesystemErrorCode::Io))?;
    if bytes.len() > MAX_INSTALL_RECEIPT_BYTES {
        return Err(error(InstallFilesystemErrorCode::InvalidReceipt));
    }
    let after = fs::symlink_metadata(path)
        .map_err(|_| error(InstallFilesystemErrorCode::IdentityChanged))?;
    if FileIdentity::from_metadata(&after) != before_identity {
        return Err(error(InstallFilesystemErrorCode::IdentityChanged));
    }
    Ok(Some((bytes, before_identity)))
}

fn allowed(
    decision: InstallStartupGateDecision,
    state: Option<InstallState>,
) -> InstallStartupGateResult {
    InstallStartupGateResult {
        decision,
        error_code: InstallStartupGateErrorCode::None,
        receipt_state: state,
    }
}

fn failed(error_code: InstallStartupGateErrorCode) -> InstallStartupGateResult {
    InstallStartupGateResult {
        decision: InstallStartupGateDecision::FailedClosed,
        error_code,
        receipt_state: None,
    }
}

fn map_startup_error(code: InstallFilesystemErrorCode) -> InstallStartupGateErrorCode {
    match code {
        InstallFilesystemErrorCode::UnsafeDataRoot => InstallStartupGateErrorCode::UnsafeDataRoot,
        InstallFilesystemErrorCode::UnsafeStateDirectory => {
            InstallStartupGateErrorCode::UnsafeStateDirectory
        }
        InstallFilesystemErrorCode::UnexpectedStateObject => {
            InstallStartupGateErrorCode::UnexpectedStateObject
        }
        InstallFilesystemErrorCode::InvalidReceipt
        | InstallFilesystemErrorCode::InvalidReceiptReplacement => {
            InstallStartupGateErrorCode::InvalidReceipt
        }
        InstallFilesystemErrorCode::InterruptedReceiptWrite => {
            InstallStartupGateErrorCode::InterruptedReceipt
        }
        InstallFilesystemErrorCode::OperationAlreadyActive => {
            InstallStartupGateErrorCode::ActiveGuard
        }
        InstallFilesystemErrorCode::IdentityChanged => {
            InstallStartupGateErrorCode::RootIdentityChanged
        }
        InstallFilesystemErrorCode::Io => InstallStartupGateErrorCode::Io,
    }
}

fn sync_directory(path: &Path) -> Result<(), InstallFilesystemError> {
    File::open(path)
        .and_then(|directory| directory.sync_all())
        .map_err(|_| error(InstallFilesystemErrorCode::Io))
}

fn path_exists(path: &Path) -> Result<bool, InstallFilesystemError> {
    match fs::symlink_metadata(path) {
        Ok(_) => Ok(true),
        Err(io_error) if io_error.kind() == ErrorKind::NotFound => Ok(false),
        Err(_) => Err(error(InstallFilesystemErrorCode::Io)),
    }
}

const fn error(code: InstallFilesystemErrorCode) -> InstallFilesystemError {
    InstallFilesystemError::new(code)
}

#[cfg(test)]
mod tests;
