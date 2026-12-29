use std::fs::{self, File, OpenOptions};
use std::io;
use std::path::{Path, PathBuf};

#[cfg(unix)]
use std::os::unix::fs::{DirBuilderExt, PermissionsExt};

const LOCK_FILE: &str = "profile.lock";

/// Why a profile writer lock could not be held.
#[derive(Debug)]
pub enum LockError {
    /// Another Mailbox process owns the profile.
    InUse { path: PathBuf },
    /// The lock file or its directory could not be opened or locked.
    Io { path: PathBuf, source: io::Error },
}

impl std::fmt::Display for LockError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InUse { path } => write!(f, "profile in use: {}", path.display()),
            Self::Io { path, source } => write!(f, "profile lock {}: {source}", path.display()),
        }
    }
}

impl std::error::Error for LockError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::InUse { .. } => None,
            Self::Io { source, .. } => Some(source),
        }
    }
}

/// Exclusive writer ownership of one profile home.
///
/// Holds the advisory lock on `profile.lock` and, with [`ProfileLock::acquire_with_legacy_dir`],
/// the directory lock the old `Instance` takes. Drop releases both.
#[derive(Debug)]
pub struct ProfileLock {
    _file: File,
    _legacy_dir: Option<File>,
}

impl ProfileLock {
    /// Takes the new writer lock on `<home>/profile.lock`.
    pub fn acquire(home: &Path) -> Result<Self, LockError> {
        ensure_home(home)?;
        let path = home.join(LOCK_FILE);
        let file = open_lock_file(&path)?;
        try_lock_file(&file, &path)?;
        Ok(Self {
            _file: file,
            _legacy_dir: None,
        })
    }

    /// Takes both the new writer lock and the legacy directory lock.
    ///
    /// An unmodified old binary locks the profile directory in `Instance::acquire_with`. Taking
    /// the same directory lock here blocks that binary and lets it forward activation instead.
    pub fn acquire_with_legacy_dir(home: &Path) -> Result<Self, LockError> {
        let mut lock = Self::acquire(home)?;
        let dir_path = home.to_path_buf();
        let dir = File::open(&dir_path).map_err(|source| LockError::Io {
            path: dir_path.clone(),
            source,
        })?;
        match dir.try_lock() {
            Ok(()) => {
                lock._legacy_dir = Some(dir);
                Ok(lock)
            }
            Err(fs::TryLockError::WouldBlock) => Err(LockError::InUse { path: dir_path }),
            Err(fs::TryLockError::Error(source)) => Err(LockError::Io {
                path: dir_path,
                source,
            }),
        }
    }
}

fn ensure_home(home: &Path) -> Result<(), LockError> {
    let path = home.to_path_buf();
    let mut builder = fs::DirBuilder::new();
    builder.recursive(true);
    #[cfg(unix)]
    builder.mode(0o700);
    builder.create(&path).map_err(|source| LockError::Io {
        path: path.clone(),
        source,
    })
}

fn open_lock_file(path: &Path) -> Result<File, LockError> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(path)
        .map_err(|source| LockError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    #[cfg(unix)]
    file.set_permissions(fs::Permissions::from_mode(0o600))
        .map_err(|source| LockError::Io {
            path: path.to_path_buf(),
            source,
        })?;
    Ok(file)
}

fn try_lock_file(file: &File, path: &Path) -> Result<(), LockError> {
    match file.try_lock() {
        Ok(()) => Ok(()),
        Err(fs::TryLockError::WouldBlock) => Err(LockError::InUse {
            path: path.to_path_buf(),
        }),
        Err(fs::TryLockError::Error(source)) => Err(LockError::Io {
            path: path.to_path_buf(),
            source,
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn second_acquire_fails_until_the_first_drops() {
        let dir = tempfile::tempdir().unwrap();
        let first = ProfileLock::acquire(dir.path()).unwrap();
        assert!(matches!(
            ProfileLock::acquire(dir.path()),
            Err(LockError::InUse { .. })
        ));
        drop(first);
        ProfileLock::acquire(dir.path()).unwrap();
    }

    #[test]
    fn legacy_directory_lock_blocks_and_is_blocked() {
        let dir = tempfile::tempdir().unwrap();
        let held = fs::File::open(dir.path()).unwrap();
        held.try_lock().unwrap();
        assert!(matches!(
            ProfileLock::acquire_with_legacy_dir(dir.path()),
            Err(LockError::InUse { .. })
        ));
        drop(held);

        let lock = ProfileLock::acquire_with_legacy_dir(dir.path()).unwrap();
        let other = fs::File::open(dir.path()).unwrap();
        assert!(matches!(
            other.try_lock(),
            Err(fs::TryLockError::WouldBlock)
        ));
        drop(lock);
        other.try_lock().unwrap();
    }

    #[test]
    fn lock_file_is_private_and_home_is_private() {
        let parent = tempfile::tempdir().unwrap();
        let home = parent.path().join("profile");
        let _lock = ProfileLock::acquire(&home).unwrap();
        let file = fs::metadata(home.join(LOCK_FILE)).unwrap();
        assert_eq!(file.permissions().mode() & 0o777, 0o600);
        let dir = fs::metadata(&home).unwrap();
        assert_eq!(dir.permissions().mode() & 0o777, 0o700);
    }

    #[test]
    fn symlinked_home_uses_the_same_lock() {
        let parent = tempfile::tempdir().unwrap();
        let real = parent.path().join("real");
        fs::create_dir(&real).unwrap();
        let alias = parent.path().join("alias");
        std::os::unix::fs::symlink(&real, &alias).unwrap();
        let first = ProfileLock::acquire(&real).unwrap();
        assert!(matches!(
            ProfileLock::acquire(&alias),
            Err(LockError::InUse { .. })
        ));
        drop(first);
        ProfileLock::acquire(&alias).unwrap();
    }

    #[test]
    fn stale_empty_lock_file_does_not_block() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(LOCK_FILE), b"").unwrap();
        ProfileLock::acquire(dir.path()).unwrap();
    }
}
