//! A v1 receipt identifies the installed product, but not the surrounding
//! Installer. The independent digest must come from original release custody.
use super::*;

const APP: &str = "RadishLex Installer.app";
const RESOURCE: &str = "Contents/Resources/InstallPayload";

pub(super) fn check_tree(
    payload: &Path,
    expected: &str,
) -> Result<PathBuf, MacOsInstallAdapterError> {
    let changed = || error(MacOsInstallAdapterErrorCode::ProductChanged);
    let app = payload.ancestors().nth(3).ok_or_else(changed)?;
    if expected.len() != 64
        || app.file_name().and_then(|s| s.to_str()) != Some(APP)
        || app.join(RESOURCE) != payload
        || !payload.is_dir()
        || payload.canonicalize().map_err(|_| changed())? != payload
        || inspect_bundle_tree(app)?.sha256() != expected
    {
        return Err(changed());
    }
    Ok(app.to_owned())
}

pub fn verify_maintenance_installer(
    payload_root: &Path,
    expected: &str,
) -> Result<(), MacOsInstallAdapterError> {
    let app = check_tree(payload_root, expected)?;
    inspect_community_ad_hoc_application(&app, "org.radishlex.installer.macos")?;
    check_tree(payload_root, expected)?;
    Ok(())
}

impl MacOsProductInstallAdapter {
    pub fn bind_maintenance_installer(
        &mut self,
        expected: &str,
    ) -> Result<(), MacOsInstallAdapterError> {
        if self.maintenance_installer.is_some() {
            return Err(error(MacOsInstallAdapterErrorCode::InvalidOperation));
        }
        verify_maintenance_installer(self.payload.root(), expected)?;
        self.maintenance_installer = Some(expected.to_owned());
        Ok(())
    }

    pub fn recheck_maintenance_installer(&self) -> Result<(), MacOsInstallAdapterError> {
        let expected = self
            .maintenance_installer
            .as_deref()
            .ok_or_else(|| error(MacOsInstallAdapterErrorCode::InvalidOperation))?;
        verify_maintenance_installer(self.payload.root(), expected)
    }
}
