use std::fmt;
use std::fs;
use std::io::ErrorKind;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use radishlex_ime_product_install::{
    InstallOperationKind, InstallProcessGuard, InstallReceipt, InstallReceiptStore, InstallState,
    VerifiedInstallRoot,
};
use radishlex_ime_product_upgrade::{
    ProductRelease, UpgradeArtifactIdentity, UpgradeArtifactSlot, UpgradeFilesystemErrorCode,
    UpgradeProcessGuard, UpgradeReceipt, UpgradeReceiptStore, VerifiedDataRoot,
};
use radishlex_ime_userdb::{UserDb, UserDbSchemaCompatibility};

const USERDB_FILE_NAME: &str = "userdb.sqlite3";
const SETTINGS_FILE_NAME: &str = "manager-settings.json";
const RIME_DIRECTORY_NAME: &str = "Rime";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UpgradeBootstrapErrorCode {
    InvalidInstallReceipt,
    DataRootIdentityChanged,
    UnsafeDataObject,
    UnsupportedUserDatabase,
    ReceiptBindingChanged,
    UpgradeFilesystem(UpgradeFilesystemErrorCode),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct UpgradeBootstrapError {
    code: UpgradeBootstrapErrorCode,
}

impl UpgradeBootstrapError {
    const fn new(code: UpgradeBootstrapErrorCode) -> Self {
        Self { code }
    }

    pub const fn code(self) -> UpgradeBootstrapErrorCode {
        self.code
    }

    pub const fn stable_code(self) -> &'static str {
        match self.code {
            UpgradeBootstrapErrorCode::InvalidInstallReceipt => "invalid_install_receipt",
            UpgradeBootstrapErrorCode::DataRootIdentityChanged => "data_root_identity_changed",
            UpgradeBootstrapErrorCode::UnsafeDataObject => "unsafe_data_object",
            UpgradeBootstrapErrorCode::UnsupportedUserDatabase => "unsupported_user_database",
            UpgradeBootstrapErrorCode::ReceiptBindingChanged => "receipt_binding_changed",
            UpgradeBootstrapErrorCode::UpgradeFilesystem(_) => "upgrade_filesystem_failure",
        }
    }
}

impl fmt::Display for UpgradeBootstrapError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.stable_code())
    }
}

impl std::error::Error for UpgradeBootstrapError {}

pub struct BootstrappedUpgradeReceipt {
    store: UpgradeReceiptStore,
    receipt: UpgradeReceipt,
}

impl BootstrappedUpgradeReceipt {
    pub fn store(&self) -> &UpgradeReceiptStore {
        &self.store
    }

    pub fn receipt(&self) -> &UpgradeReceipt {
        &self.receipt
    }

    pub fn receipt_mut(&mut self) -> &mut UpgradeReceipt {
        &mut self.receipt
    }

    pub fn into_parts(self) -> (UpgradeReceiptStore, UpgradeReceipt) {
        (self.store, self.receipt)
    }
}

pub fn bootstrap_upgrade_receipt(
    install_receipt: &InstallReceipt,
    data_root: impl AsRef<Path>,
    expected_owner_id: u32,
) -> Result<BootstrappedUpgradeReceipt, UpgradeBootstrapError> {
    let changed = || error(UpgradeBootstrapErrorCode::ReceiptBindingChanged);
    let root = VerifiedInstallRoot::verify(data_root, expected_owner_id)
        .map_err(|_| error(UpgradeBootstrapErrorCode::DataRootIdentityChanged))?;
    if root.identity() != install_receipt.root_identity() {
        return Err(error(UpgradeBootstrapErrorCode::DataRootIdentityChanged));
    }
    let outer = InstallReceiptStore::open_existing(root).map_err(|_| changed())?;
    let guard = outer.acquire_guard().map_err(|_| changed())?;
    outer
        .verify_current(&guard, install_receipt)
        .map_err(|_| changed())?;
    super::maintenance_inspection::require_no_maintenance(&outer).map_err(|_| changed())?;
    if radishlex_macos_product_install::PreSwitchRecoveryEvidence::load(
        outer.data_root_path(),
        install_receipt,
    )
    .map_err(|_| changed())?
    .is_some()
    {
        return Err(changed());
    }
    let (store, inner) = lock_data(&outer, &guard, install_receipt)?;
    let receipt = bootstrap_guarded(&outer, &guard, install_receipt, &store, &inner)?;
    Ok(BootstrappedUpgradeReceipt { store, receipt })
}

/// Verify the actual outer root before opening even an empty state directory.
/// Only a prepared operation can still be missing its initial data receipt.
pub(super) fn lock_data(
    outer: &InstallReceiptStore,
    guard: &InstallProcessGuard,
    receipt: &InstallReceipt,
) -> Result<(UpgradeReceiptStore, UpgradeProcessGuard), UpgradeBootstrapError> {
    if receipt.operation_kind() != InstallOperationKind::Upgrade
        || receipt.state().is_terminal()
        || receipt.root_identity() != outer.root_identity()
    {
        return Err(error(UpgradeBootstrapErrorCode::InvalidInstallReceipt));
    }
    outer
        .verify_guard(guard)
        .map_err(|_| error(UpgradeBootstrapErrorCode::ReceiptBindingChanged))?;
    let root = VerifiedDataRoot::verify(outer.data_root_path(), outer.root_identity().owner_id())
        .map_err(map_filesystem)?;
    verify_outer_root_binding(receipt, root.identity())?;
    let store = if receipt.state() == InstallState::Prepared {
        UpgradeReceiptStore::open(root)
    } else {
        UpgradeReceiptStore::open_existing(root)
    }
    .map_err(map_filesystem)?;
    verify_outer_root_binding(receipt, store.data_root_identity())?;
    let inner = store.acquire_guard().map_err(map_filesystem)?;
    Ok((store, inner))
}

pub(super) fn bootstrap_guarded(
    outer: &InstallReceiptStore,
    outer_guard: &InstallProcessGuard,
    install_receipt: &InstallReceipt,
    store: &UpgradeReceiptStore,
    guard: &UpgradeProcessGuard,
) -> Result<UpgradeReceipt, UpgradeBootstrapError> {
    let verify_outer = || {
        outer
            .verify_current(outer_guard, install_receipt)
            .map_err(|_| error(UpgradeBootstrapErrorCode::ReceiptBindingChanged))
    };
    verify_outer()?;
    verify_outer_root_binding(install_receipt, store.data_root_identity())?;
    let receipt = match store.load_guarded(guard).map_err(map_filesystem)? {
        Some(current) => {
            verify_existing_upgrade_binding(install_receipt, &current, store)?;
            current
        }
        None if install_receipt.state() == InstallState::Prepared => {
            let invalid = || error(UpgradeBootstrapErrorCode::InvalidInstallReceipt);
            let expected = new_upgrade_receipt(
                install_receipt,
                outer.data_root_path(),
                outer.root_identity().owner_id(),
                store,
                upgrade_release(
                    install_receipt
                        .source_product()
                        .ok_or_else(invalid)?
                        .release(),
                )?,
                upgrade_release(
                    install_receipt
                        .target_product()
                        .ok_or_else(invalid)?
                        .release(),
                )?,
            )?;
            verify_outer()?;
            store.persist(guard, &expected).map_err(map_filesystem)?;
            expected
        }
        None => return Err(error(UpgradeBootstrapErrorCode::ReceiptBindingChanged)),
    };
    verify_outer()?;
    store
        .verify_current(guard, &receipt)
        .map_err(map_filesystem)?;
    Ok(receipt)
}

fn new_upgrade_receipt(
    install_receipt: &InstallReceipt,
    data_root: &Path,
    expected_owner_id: u32,
    store: &UpgradeReceiptStore,
    source_release: ProductRelease,
    target_release: ProductRelease,
) -> Result<UpgradeReceipt, UpgradeBootstrapError> {
    let database_path = data_root.join(USERDB_FILE_NAME);
    let database_identity = private_file_identity(
        &database_path,
        expected_owner_id,
        UpgradeArtifactSlot::SourceDatabase,
    )?;
    let inspection = UserDb::inspect_file(&database_path)
        .map_err(|_| error(UpgradeBootstrapErrorCode::UnsupportedUserDatabase))?;
    if inspection.compatibility == UserDbSchemaCompatibility::Future {
        return Err(error(UpgradeBootstrapErrorCode::UnsupportedUserDatabase));
    }
    let mut artifacts = vec![store.data_root_identity().clone(), database_identity];
    if let Some(settings) = optional_private_file_identity(
        data_root.join(SETTINGS_FILE_NAME),
        expected_owner_id,
        UpgradeArtifactSlot::SourceSettings,
    )? {
        artifacts.push(settings);
    }
    if let Some(rime_root) = optional_private_directory_identity(
        data_root.join(RIME_DIRECTORY_NAME),
        expected_owner_id,
        UpgradeArtifactSlot::RimeRoot,
    )? {
        artifacts.push(rime_root);
    }
    UpgradeReceipt::new(
        install_receipt.operation_id(),
        None,
        source_release,
        target_release,
        Some(inspection.schema_version),
        inspection.supported_schema_version,
        artifacts,
    )
    .map_err(|_| error(UpgradeBootstrapErrorCode::InvalidInstallReceipt))
}

pub(super) fn verify_existing_upgrade_binding(
    outer: &InstallReceipt,
    inner: &UpgradeReceipt,
    store: &UpgradeReceiptStore,
) -> Result<(), UpgradeBootstrapError> {
    let source = outer
        .source_product()
        .ok_or_else(|| error(UpgradeBootstrapErrorCode::InvalidInstallReceipt))?;
    let target = outer
        .target_product()
        .ok_or_else(|| error(UpgradeBootstrapErrorCode::InvalidInstallReceipt))?;
    verify_outer_root_binding(outer, store.data_root_identity())?;
    if !persisted_receipt_binding_matches(
        inner,
        outer,
        store.data_root_identity(),
        &upgrade_release(source.release())?,
        &upgrade_release(target.release())?,
    ) {
        return Err(error(UpgradeBootstrapErrorCode::ReceiptBindingChanged));
    }
    Ok(())
}

fn persisted_receipt_binding_matches(
    current: &UpgradeReceipt,
    install_receipt: &InstallReceipt,
    data_root: &UpgradeArtifactIdentity,
    source_release: &ProductRelease,
    target_release: &ProductRelease,
) -> bool {
    current.operation_id() == install_receipt.operation_id()
        && current.previous_operation_id().is_none()
        && current.source_release() == source_release
        && current.target_release() == target_release
        && current.target_schema_version() == UserDb::supported_schema_version()
        && current.artifacts().iter().any(|artifact| {
            // Directory link counts change as operation evidence directories
            // are added. Match the same stable identity as the receipt store.
            artifact.slot() == UpgradeArtifactSlot::DataRoot
                && artifact.device_id() == data_root.device_id()
                && artifact.inode() == data_root.inode()
                && artifact.owner_id() == data_root.owner_id()
                && artifact.mode() == data_root.mode()
        })
}

fn verify_outer_root_binding(
    install_receipt: &InstallReceipt,
    data_root: &UpgradeArtifactIdentity,
) -> Result<(), UpgradeBootstrapError> {
    let outer = install_receipt.root_identity();
    if data_root.slot() != UpgradeArtifactSlot::DataRoot
        || outer.device_id() != data_root.device_id()
        || outer.inode() != data_root.inode()
        || outer.owner_id() != data_root.owner_id()
        || outer.mode() != data_root.mode()
    {
        return Err(error(UpgradeBootstrapErrorCode::DataRootIdentityChanged));
    }
    Ok(())
}

fn upgrade_release(
    release: &radishlex_ime_product_install::ProductRelease,
) -> Result<ProductRelease, UpgradeBootstrapError> {
    ProductRelease::new(release.product_version(), release.build_number())
        .map_err(|_| error(UpgradeBootstrapErrorCode::InvalidInstallReceipt))
}

fn optional_private_file_identity(
    path: PathBuf,
    expected_owner_id: u32,
    slot: UpgradeArtifactSlot,
) -> Result<Option<UpgradeArtifactIdentity>, UpgradeBootstrapError> {
    match fs::symlink_metadata(&path) {
        Ok(_) => private_file_identity(&path, expected_owner_id, slot).map(Some),
        Err(io_error) if io_error.kind() == ErrorKind::NotFound => Ok(None),
        Err(_) => Err(error(UpgradeBootstrapErrorCode::UnsafeDataObject)),
    }
}

fn private_file_identity(
    path: &Path,
    expected_owner_id: u32,
    slot: UpgradeArtifactSlot,
) -> Result<UpgradeArtifactIdentity, UpgradeBootstrapError> {
    let metadata = fs::symlink_metadata(path)
        .map_err(|_| error(UpgradeBootstrapErrorCode::UnsafeDataObject))?;
    if !metadata.file_type().is_file()
        || metadata.file_type().is_symlink()
        || metadata.uid() != expected_owner_id
        || metadata.mode() & 0o777 != 0o600
        || metadata.nlink() != 1
    {
        return Err(error(UpgradeBootstrapErrorCode::UnsafeDataObject));
    }
    UpgradeArtifactIdentity::private_file(
        slot,
        metadata.dev(),
        metadata.ino(),
        metadata.uid(),
        metadata.len(),
    )
    .map_err(|_| error(UpgradeBootstrapErrorCode::UnsafeDataObject))
}

fn optional_private_directory_identity(
    path: PathBuf,
    expected_owner_id: u32,
    slot: UpgradeArtifactSlot,
) -> Result<Option<UpgradeArtifactIdentity>, UpgradeBootstrapError> {
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) => metadata,
        Err(io_error) if io_error.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(error(UpgradeBootstrapErrorCode::UnsafeDataObject)),
    };
    if !metadata.file_type().is_dir()
        || metadata.file_type().is_symlink()
        || metadata.uid() != expected_owner_id
        || metadata.mode() & 0o777 != 0o700
    {
        return Err(error(UpgradeBootstrapErrorCode::UnsafeDataObject));
    }
    UpgradeArtifactIdentity::private_directory(
        slot,
        metadata.dev(),
        metadata.ino(),
        metadata.uid(),
        metadata.nlink(),
    )
    .map(Some)
    .map_err(|_| error(UpgradeBootstrapErrorCode::UnsafeDataObject))
}

const fn error(code: UpgradeBootstrapErrorCode) -> UpgradeBootstrapError {
    UpgradeBootstrapError::new(code)
}

fn map_filesystem(
    error: radishlex_ime_product_upgrade::UpgradeFilesystemError,
) -> UpgradeBootstrapError {
    UpgradeBootstrapError::new(UpgradeBootstrapErrorCode::UpgradeFilesystem(error.code()))
}
