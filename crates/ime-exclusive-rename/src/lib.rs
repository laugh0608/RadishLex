//! No-replace rename relative to pinned parent directories. The caller is
//! responsible for validating the source entry and syncing both directories.
#![cfg(unix)]

pub mod guard;

use std::ffi::CString;
use std::fs::{File, OpenOptions};
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::os::unix::io::AsRawFd;
use std::path::Path;

fn entry(path: &Path, expected_parent: (u64, u64)) -> io::Result<(File, CString)> {
    let invalid = || io::Error::from(io::ErrorKind::InvalidInput);
    let parent = path.parent().ok_or_else(invalid)?;
    let name = path.file_name().ok_or_else(invalid)?;
    if !path.is_absolute() || path.as_os_str() != parent.join(name).as_os_str() {
        return Err(invalid());
    }
    let directory = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW)
        .open(parent)?;
    let metadata = directory.metadata()?;
    if (metadata.dev(), metadata.ino()) != expected_parent {
        return Err(invalid());
    }
    Ok((
        directory,
        CString::new(name.as_bytes()).map_err(|_| invalid())?,
    ))
}

/// Parent identities are the device and inode captured by the transaction.
/// Never emulate exclusivity with a separate existence check.
pub fn rename_exclusive(
    source: &Path,
    source_parent: (u64, u64),
    target: &Path,
    target_parent: (u64, u64),
) -> io::Result<()> {
    if source_parent.0 != target_parent.0 {
        return Err(io::Error::from_raw_os_error(libc::EXDEV));
    }
    let (from, old) = entry(source, source_parent)?;
    let (to, new) = entry(target, target_parent)?;
    // SAFETY: both File handles and both NUL-terminated single components stay
    // alive for the call. Neither syscall retains pointers.
    #[cfg(target_os = "macos")]
    let result = unsafe {
        libc::renameatx_np(
            from.as_raw_fd(),
            old.as_ptr(),
            to.as_raw_fd(),
            new.as_ptr(),
            libc::RENAME_EXCL,
        )
    };
    #[cfg(target_os = "linux")]
    let result = unsafe {
        libc::syscall(
            libc::SYS_renameat2,
            from.as_raw_fd(),
            old.as_ptr(),
            to.as_raw_fd(),
            new.as_ptr(),
            libc::RENAME_NOREPLACE,
        )
    };
    #[cfg(any(target_os = "macos", target_os = "linux"))]
    if result == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
    #[cfg(not(any(target_os = "macos", target_os = "linux")))]
    {
        let _ = (from, old, to, new);
        Err(io::ErrorKind::Unsupported.into())
    }
}

#[cfg(all(test, any(target_os = "macos", target_os = "linux")))]
mod tests {
    use super::*;
    use std::fs::{self, DirBuilder};
    use std::os::unix::fs::DirBuilderExt;

    #[test]
    fn refuses_existing_empty_target_and_replaced_parent() {
        let root = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("radishlex-exclusive-{}", std::process::id()));
        DirBuilder::new().mode(0o700).create(&root).unwrap();
        let source = root.join("source");
        let target = root.join("target");
        fs::create_dir(&source).unwrap();
        fs::create_dir(&target).unwrap();
        let id = |path: &Path| {
            let m = fs::symlink_metadata(path).unwrap();
            (m.dev(), m.ino())
        };
        let parent = id(&root);
        let original = id(&source);
        let occupied = id(&target);
        assert_eq!(
            rename_exclusive(&source, parent, &target, parent)
                .unwrap_err()
                .kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(id(&target), occupied);
        assert_eq!(id(&source), original);
        fs::remove_dir(&target).unwrap();
        assert!(rename_exclusive(&source, parent, &target, occupied).is_err());
        assert_eq!(id(&source), original);
        rename_exclusive(&source, parent, &target, parent).unwrap();
        assert_eq!(id(&target), original);
        fs::remove_dir(&target).unwrap();
        fs::remove_dir(&root).unwrap();
    }
}
