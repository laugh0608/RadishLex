//! Shared filesystem primitives for the two product transaction guards.
//! macOS locks the state directory in addition to the legacy Unix socket.
//! Other Unix targets retain socket exclusion only.
use std::fs::{self, File, Metadata, OpenOptions};
use std::io::ErrorKind;
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuardError {
    Busy,
    Changed,
    Io,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DirectoryIdentity {
    pub device_id: u64,
    pub inode: u64,
    pub owner_id: u32,
    pub mode: u32,
}

impl DirectoryIdentity {
    pub fn from_metadata(metadata: &Metadata) -> Self {
        Self {
            device_id: metadata.dev(),
            inode: metadata.ino(),
            owner_id: metadata.uid(),
            mode: metadata.mode() & 0o7777,
        }
    }

    fn verify(self, metadata: &Metadata) -> Result<(), GuardError> {
        if !metadata.is_dir()
            || metadata.nlink() == 0
            || self.mode != 0o700
            || Self::from_metadata(metadata) != self
        {
            return Err(GuardError::Changed);
        }
        Ok(())
    }

    fn pin(self, path: &Path, exclusive: bool) -> Result<File, GuardError> {
        let flags = libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK;
        #[cfg(target_os = "macos")]
        let flags = flags
            | if exclusive {
                libc::O_EXLOCK
            } else {
                libc::O_SHLOCK
            };
        #[cfg(not(target_os = "macos"))]
        let _ = exclusive;
        let file = OpenOptions::new()
            .read(true)
            .custom_flags(flags)
            .open(path)
            .map_err(|e| match e.kind() {
                ErrorKind::WouldBlock => GuardError::Busy,
                ErrorKind::NotFound => GuardError::Changed,
                _ => GuardError::Io,
            })?;
        self.verify(&file.metadata().map_err(|_| GuardError::Changed)?)?;
        self.verify(&fs::symlink_metadata(path).map_err(|_| GuardError::Changed)?)?;
        Ok(file)
    }

    /// Keep this handle through the whole observation, including callbacks.
    pub fn observe(self, path: &Path) -> Result<File, GuardError> {
        self.pin(path, false)
    }

    pub fn acquire(self, path: &Path, socket: &Path) -> Result<GuardSocket, GuardError> {
        let directory = self.pin(path, true)?;
        let listener = match UnixListener::bind(socket) {
            Ok(listener) => listener,
            Err(e) if e.kind() == ErrorKind::AddrInUse => {
                let stale = inspect_socket(socket, self.owner_id)?.ok_or(GuardError::Changed)?;
                self.verify(&fs::symlink_metadata(path).map_err(|_| GuardError::Changed)?)?;
                stale.remove(socket)?;
                UnixListener::bind(socket).map_err(|e| match e.kind() {
                    ErrorKind::AddrInUse => GuardError::Busy,
                    _ => GuardError::Io,
                })?
            }
            Err(_) => return Err(GuardError::Io),
        };
        let initial = SocketIdentity::read(socket, self.owner_id)?;
        if fs::set_permissions(socket, fs::Permissions::from_mode(0o600)).is_err() {
            let _ = initial.remove(socket);
            return Err(GuardError::Io);
        }
        let bound = SocketIdentity::private(socket, self.owner_id)?;
        if (initial.device, initial.inode) != (bound.device, bound.inode) {
            return Err(GuardError::Changed);
        }
        Ok(GuardSocket {
            path: socket.to_owned(),
            identity: bound,
            _listener: listener,
            _directory: directory,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SocketIdentity {
    device: u64,
    inode: u64,
    owner: u32,
    mode: u32,
    size: u64,
    change: (i64, i64),
}

impl SocketIdentity {
    fn from_metadata(m: &Metadata, owner: u32) -> Result<Self, GuardError> {
        if !m.file_type().is_socket() || m.uid() != owner || m.nlink() != 1 {
            return Err(GuardError::Changed);
        }
        Ok(Self {
            device: m.dev(),
            inode: m.ino(),
            owner,
            mode: m.mode() & 0o7777,
            size: m.len(),
            change: (m.ctime(), m.ctime_nsec()),
        })
    }

    fn read(path: &Path, owner: u32) -> Result<Self, GuardError> {
        let metadata = fs::symlink_metadata(path).map_err(|_| GuardError::Changed)?;
        Self::from_metadata(&metadata, owner)
    }

    fn private(path: &Path, owner: u32) -> Result<Self, GuardError> {
        let identity = Self::read(path, owner)?;
        if identity.mode != 0o600 {
            return Err(GuardError::Changed);
        }
        Ok(identity)
    }

    fn verify(self, path: &Path) -> Result<(), GuardError> {
        if Self::read(path, self.owner)? != self {
            return Err(GuardError::Changed);
        }
        Ok(())
    }

    fn remove(self, path: &Path) -> Result<(), GuardError> {
        self.verify(path)?;
        fs::remove_file(path).map_err(|_| GuardError::Io)
    }
}

/// Status and recovery only. Startup gates must block on presence without connecting.
pub fn inspect_socket(path: &Path, owner: u32) -> Result<Option<SocketIdentity>, GuardError> {
    let metadata = match fs::symlink_metadata(path) {
        Ok(m) => m,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(None),
        Err(_) => return Err(GuardError::Io),
    };
    let before = SocketIdentity::from_metadata(&metadata, owner)?;
    if before.mode != 0o600 {
        return Err(GuardError::Changed);
    }
    match UnixStream::connect(path) {
        Err(e) if e.kind() == ErrorKind::ConnectionRefused => {}
        _ => return Err(GuardError::Busy),
    }
    before.verify(path)?;
    Ok(Some(before))
}

pub struct GuardSocket {
    path: PathBuf,
    identity: SocketIdentity,
    // Drop the listener before releasing the directory descriptor.
    _listener: UnixListener,
    _directory: File,
}

impl GuardSocket {
    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn revalidate(&self) -> Result<(), GuardError> {
        self.identity.verify(&self.path)
    }
}

impl Drop for GuardSocket {
    fn drop(&mut self) {
        // A changed socket belongs to neither this release nor stale recovery.
        let _ = self.identity.remove(&self.path);
    }
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;
    use std::os::unix::fs::DirBuilderExt;
    use std::process::Command;

    fn fixture(name: &str) -> (PathBuf, DirectoryIdentity) {
        let path = fs::canonicalize(std::env::temp_dir())
            .unwrap()
            .join(format!("rlx-guard-{name}-{}", std::process::id()));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        let id = DirectoryIdentity::from_metadata(&fs::metadata(&path).unwrap());
        (path, id)
    }

    #[test]
    fn stale_probe_and_release_never_adopt_a_replacement() {
        let (root, id) = fixture("replace");
        let socket = root.join("guard");
        let keep = root.join("retained");
        drop(UnixListener::bind(&socket).unwrap());
        fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)).unwrap();
        let stale = inspect_socket(&socket, id.owner_id).unwrap().unwrap();
        fs::rename(&socket, &keep).unwrap();
        let live = UnixListener::bind(&socket).unwrap();
        fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(stale.remove(&socket), Err(GuardError::Changed));
        assert!(matches!(id.acquire(&root, &socket), Err(GuardError::Busy)));
        assert!(UnixStream::connect(&socket).is_ok());
        drop(live);
        let held = id.acquire(&root, &socket).unwrap();
        fs::remove_file(&socket).unwrap();
        let newcomer = UnixListener::bind(&socket).unwrap();
        fs::set_permissions(&socket, fs::Permissions::from_mode(0o600)).unwrap();
        assert_eq!(held.revalidate(), Err(GuardError::Changed));
        drop(held);
        assert!(UnixStream::connect(&socket).is_ok());
        drop(newcomer);
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn directory_serializes_competing_names_across_processes() {
        const PARENT: &str = "RADISHLEX_TEST_GUARD_PARENT";
        if let Some(parent) = std::env::var_os(PARENT) {
            let root = PathBuf::from(parent);
            assert_eq!(
                root.parent(),
                Some(fs::canonicalize(std::env::temp_dir()).unwrap().as_path())
            );
            assert!(root
                .file_name()
                .unwrap()
                .to_str()
                .unwrap()
                .starts_with("rlx-guard-different-"));
            let id = DirectoryIdentity::from_metadata(&fs::metadata(&root).unwrap());
            assert!(matches!(id.observe(&root), Err(GuardError::Busy)));
            // A separate process must be excluded before attempting a bind.
            assert!(matches!(id.pin(&root, true), Err(GuardError::Busy)));
            return;
        }
        let (root, id) = fixture("different");
        let old = root.join("old");
        let new = root.join("new");
        let guard = id.acquire(&root, &old).unwrap();
        assert!(matches!(id.acquire(&root, &new), Err(GuardError::Busy)));
        assert!(!new.exists());
        let result = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "guard::tests::directory_serializes_competing_names_across_processes",
            ])
            .env(PARENT, &root)
            .output()
            .unwrap();
        assert!(
            result.status.success(),
            "{}",
            String::from_utf8_lossy(&result.stdout)
        );
        assert!(String::from_utf8_lossy(&result.stdout).contains("1 passed"));
        drop(guard);
        let first = id.observe(&root).unwrap();
        let second = id.observe(&root).unwrap();
        assert!(matches!(id.acquire(&root, &new), Err(GuardError::Busy)));
        drop((first, second));
        drop(id.acquire(&root, &new).unwrap());
        assert!(!new.exists() && !old.exists());
        fs::remove_dir(root).unwrap();
    }
}
