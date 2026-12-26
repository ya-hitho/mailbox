//! A folder's contents for a draft's zip, walked through open handles so that no link leads out
//! of the folder, even one made while the walk runs: Unix opens each entry relative to its open
//! folder with `O_NOFOLLOW`; Windows opens each entry as itself (not what a reparse point names),
//! leaves the reparse points out, and holds every folder on the path open without delete
//! sharing, so none of them can be renamed or replaced under the walk. An entry's type is always
//! the open handle's. Special files are left out. Only the folders on the current path are open
//! (a subfolder opens when the walk reaches it), so a wide folder cannot use up the handles.

use std::fs::File;
use std::io::Result;
use std::path::Path;

/// One part of a folder, in name order: each folder before its files, its files before its
/// subfolders. Paths start with the folder's own name and use `/`.
pub enum Part {
    Folder(String),
    File(File, String),
}

/// How deep the walk goes: one open handle per level.
const MAX_DEPTH: usize = 64;

/// Walks `dir` (the folder the person chose, which may itself be a link) under the name `name`.
/// `visit` returns `false` to stop the walk, which then returns `false`; a folder nested deeper
/// than [`MAX_DEPTH`] stops it too.
pub fn walk(dir: &Path, name: &str, visit: &mut dyn FnMut(Part) -> Result<bool>) -> Result<bool> {
    imp::walk(dir, name, visit)
}

mod imp {
    use super::{MAX_DEPTH, Part};
    use rustix::fs::{CWD, Dir, FileType, Mode, OFlags, fstat, openat};
    use std::fs::File;
    use std::io::Result;
    use std::os::fd::OwnedFd;
    use std::path::Path;

    pub fn walk(
        dir: &Path,
        name: &str,
        visit: &mut dyn FnMut(Part) -> Result<bool>,
    ) -> Result<bool> {
        let root = openat(
            CWD,
            dir,
            OFlags::RDONLY | OFlags::DIRECTORY | OFlags::CLOEXEC,
            Mode::empty(),
        )?;
        walk_fd(&root, name, 0, visit)
    }

    fn walk_fd(
        dir: &OwnedFd,
        prefix: &str,
        depth: usize,
        visit: &mut dyn FnMut(Part) -> Result<bool>,
    ) -> Result<bool> {
        if depth > MAX_DEPTH || !visit(Part::Folder(format!("{prefix}/")))? {
            return Ok(false);
        }
        let mut names = Vec::new();
        for entry in Dir::read_from(dir)? {
            let name = entry?.file_name().to_owned();
            if name.as_bytes() != b"." && name.as_bytes() != b".." {
                names.push(name);
            }
        }
        names.sort();
        let mut folders = Vec::new();
        // NONBLOCK: opening a pipe for reading would wait for a writer.
        let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::CLOEXEC | OFlags::NONBLOCK;
        for name in names {
            let path = format!("{prefix}/{}", name.to_string_lossy());
            let fd = match openat(dir, name.as_c_str(), flags, Mode::empty()) {
                Ok(fd) => fd,
                // A link, or a socket.
                Err(rustix::io::Errno::LOOP | rustix::io::Errno::NXIO) => continue,
                Err(e) => return Err(e.into()),
            };
            let kind = FileType::from_raw_mode(fstat(&fd)?.st_mode as _);
            if kind == FileType::Directory {
                folders.push((name, path));
            } else if kind == FileType::RegularFile && !visit(Part::File(File::from(fd), path))? {
                return Ok(false);
            }
        }
        let flags = OFlags::RDONLY | OFlags::DIRECTORY | OFlags::NOFOLLOW | OFlags::CLOEXEC;
        for (name, path) in folders {
            let fd = match openat(dir, name.as_c_str(), flags, Mode::empty()) {
                Ok(fd) => fd,
                // It became a link or a file, or went, since the listing.
                Err(
                    rustix::io::Errno::LOOP | rustix::io::Errno::NOTDIR | rustix::io::Errno::NOENT,
                ) => continue,
                Err(e) => return Err(e.into()),
            };
            if !walk_fd(&fd, &path, depth + 1, visit)? {
                return Ok(false);
            }
        }
        Ok(true)
    }
}
