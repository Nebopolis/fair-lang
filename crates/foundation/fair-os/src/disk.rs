//! What the disk holds at a path, and the moves, links and modes a caller
//! makes there.
//!
//! Links: the questions [`Disk::exists`], [`Disk::is_file`] and
//! [`Disk::is_folder`] follow a last link, as a reader of the path meets
//! it, so a link to a folder is a folder and a link to nothing is nothing.
//! [`Disk::list`] opens the folder at `path` (following a link at `path`
//! itself, returning each entry unfollowed). [`Disk::facts`] and
//! [`Disk::files_under`] read a path itself and follow no link: a link is a
//! link, and a walk never enters one.

use std::ffi::OsStr;
use std::fs;
use std::io::{self, ErrorKind, Read as _, Write as _};
use std::os::unix::fs::{MetadataExt as _, PermissionsExt as _};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

use fair_base::Resolved;
use fair_form::{Format, Print};
use serde::{Deserialize, Serialize};

use crate::{Disk, OsError, Processes, Run, Runner as _, WholeFile as _};

/// One entry of a folder.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    path: PathBuf,
}

impl Entry {
    /// Its path: the folder's path joined with its name.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Its name in the folder.
    #[must_use]
    pub fn name(&self) -> &OsStr {
        self.path.file_name().unwrap_or_default()
    }
}

/// What the disk says of a path itself, read once, a last link not followed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Facts {
    len: u64,
    mode: u32,
    modified: SystemTime,
    identity: (u64, u64),
    target: Option<PathBuf>,
}

impl Facts {
    /// Its length in bytes.
    #[must_use]
    pub fn len(&self) -> u64 {
        self.len
    }

    /// Whether it holds no bytes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// Its permission bits.
    #[must_use]
    pub fn mode(&self) -> u32 {
        self.mode & 0o7777
    }

    /// When its bytes last changed.
    #[must_use]
    pub fn modified(&self) -> SystemTime {
        self.modified
    }

    /// Its device and inode, which tell two files at one path apart.
    #[must_use]
    pub fn identity(&self) -> (u64, u64) {
        self.identity
    }

    /// The path a link holds; none for anything but a link.
    #[must_use]
    pub fn target(&self) -> Option<&Path> {
        self.target.as_deref()
    }
}

/// `result`, none where nothing is at `path`, else an error naming `path`.
fn there<T>(path: &Path, result: io::Result<T>) -> Result<Option<T>, OsError> {
    match result {
        Ok(value) => Ok(Some(value)),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(None),
        Err(error) => Err(OsError::not_seen(path.to_path_buf(), error.kind())),
    }
}

impl Disk {
    /// Whether anything is at `path`, a last link followed. A path that does not read is not there.
    #[must_use]
    pub fn exists(path: &Path) -> bool {
        fs::metadata(path).is_ok()
    }

    /// Whether a file is at `path`, a last link followed. A path that does not read holds no file.
    #[must_use]
    pub fn is_file(path: &Path) -> bool {
        fs::metadata(path).is_ok_and(|meta| meta.is_file())
    }

    /// Whether a file is at `path`, a last link followed, propagating non-`NotFound` OS errors such as permission denial.
    pub(crate) fn is_file_checked(path: &Path) -> Result<bool, OsError> {
        Ok(there(path, fs::metadata(path))?.is_some_and(|meta| meta.is_file()))
    }

    /// Whether a folder is at `path`, a last link followed. A path that does not read holds no folder.
    #[must_use]
    pub fn is_folder(path: &Path) -> bool {
        fs::metadata(path).is_ok_and(|meta| meta.is_dir())
    }

    /// The entries of the folder at `path`; none when no folder is there.
    ///
    /// # Errors
    /// The folder is there and does not list.
    pub fn list(path: &Path) -> Result<Option<Vec<Entry>>, OsError> {
        let Some(entries) = there(path, fs::read_dir(path))? else {
            return Ok(None);
        };
        let mut listed = Vec::new();
        for entry in entries {
            let entry =
                entry.map_err(|error| OsError::not_seen(path.to_path_buf(), error.kind()))?;
            listed.push(Entry { path: entry.path() });
        }
        Ok(Some(listed))
    }

    /// Each regular file under the folder at `root`, in order, entering no folder `skip` names and skipping symbolic links; none when nothing is at `root`.
    ///
    /// # Errors
    /// A folder under it does not list, as one removed during the walk.
    pub fn files_under(root: &Path, skip: impl Fn(&Path) -> bool) -> Result<Vec<PathBuf>, OsError> {
        let mut files = Vec::new();
        let Some(meta) = there(root, fs::symlink_metadata(root))? else {
            return Ok(files);
        };
        if !meta.is_dir() {
            return Ok(files);
        }
        let mut folders = vec![root.to_path_buf()];
        while let Some(folder) = folders.pop() {
            let unseen = |error: io::Error| OsError::not_seen(folder.clone(), error.kind());
            for entry in fs::read_dir(&folder).map_err(unseen)? {
                let entry = entry.map_err(unseen)?;
                let kind = entry.file_type().map_err(unseen)?;
                let path = entry.path();
                if kind.is_dir() {
                    if !skip(&path) {
                        folders.push(path);
                    }
                } else if kind.is_file() {
                    files.push(path);
                }
            }
        }
        files.sort();
        Ok(files)
    }

    /// Whether a regular file lies under the folder at `root` whose path passes `keep`, stopping at the first found and entering no folder `skip` names and skipping symbolic links.
    ///
    /// # Errors
    /// A folder under it does not list, as one removed during the walk.
    pub(crate) fn has_file_under(
        root: &Path,
        skip: impl Fn(&Path) -> bool,
        keep: impl Fn(&Path) -> bool,
    ) -> Result<bool, OsError> {
        let Some(meta) = there(root, fs::symlink_metadata(root))? else {
            return Ok(false);
        };
        if !meta.is_dir() {
            return Ok(false);
        }
        let mut folders = vec![root.to_path_buf()];
        while let Some(folder) = folders.pop() {
            let unseen = |error: io::Error| OsError::not_seen(folder.clone(), error.kind());
            for entry in fs::read_dir(&folder).map_err(unseen)? {
                let entry = entry.map_err(unseen)?;
                let kind = entry.file_type().map_err(unseen)?;
                let path = entry.path();
                if kind.is_dir() {
                    if !skip(&path) {
                        folders.push(path);
                    }
                } else if kind.is_file() && keep(&path) {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    /// Verifies that `target` lies inside `root` (with no `..` traversal) and that no existing
    /// path component strictly below `root` up to and including `target` is a symbolic link.
    ///
    /// # Errors
    /// Returns [`ErrorKind::InvalidInput`] if `target` escapes `root` or crosses a symbolic link,
    /// or the underlying I/O error if a component cannot be inspected.
    pub fn ensure_no_symlink_components(root: &Path, target: &Path) -> Result<(), OsError> {
        let rel = target
            .strip_prefix(root)
            .map_err(|_| OsError::not_written(target.to_path_buf(), ErrorKind::InvalidInput))?;
        let mut cur = root.to_path_buf();
        for component in rel.components() {
            match component {
                std::path::Component::Normal(part) => {
                    cur.push(part);
                    match fs::symlink_metadata(&cur) {
                        Ok(meta) if meta.file_type().is_symlink() => {
                            return Err(OsError::not_written(cur, ErrorKind::InvalidInput));
                        }
                        Ok(_) => {}
                        Err(error) if error.kind() == ErrorKind::NotFound => break,
                        Err(error) => return Err(OsError::not_seen(cur, error.kind())),
                    }
                }
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir
                | std::path::Component::RootDir
                | std::path::Component::Prefix(_) => {
                    return Err(OsError::not_written(
                        target.to_path_buf(),
                        ErrorKind::InvalidInput,
                    ));
                }
            }
        }
        Ok(())
    }

    /// What is at `path` itself, a last link not followed; none when nothing is there.
    ///
    /// # Errors
    /// Something is there and does not read.
    pub fn facts(path: &Path) -> Result<Option<Facts>, OsError> {
        let Some(meta) = there(path, fs::symlink_metadata(path))? else {
            return Ok(None);
        };
        let target = if meta.file_type().is_symlink() {
            there(path, fs::read_link(path))?
        } else {
            None
        };
        Ok(Some(Facts {
            len: meta.len(),
            mode: meta.mode(),
            modified: meta.modified().unwrap_or(SystemTime::UNIX_EPOCH),
            identity: (meta.dev(), meta.ino()),
            target,
        }))
    }

    /// `path` with each link and `..` resolved; none when nothing is there.
    ///
    /// # Errors
    /// A part of it does not read.
    pub fn resolved(path: &Path) -> Result<Option<Resolved>, OsError> {
        Ok(there(path, fs::canonicalize(path))?.map(Resolved::read_off_disk))
    }

    /// `path` with each link and `..` resolved where it resolves, else as given.
    #[must_use]
    pub fn real(path: &Path) -> PathBuf {
        fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
    }

    /// Removes the file or link at `path`; nothing when none is there.
    ///
    /// # Errors
    /// It is there and cannot be removed.
    pub fn remove_file(path: &Path) -> Result<(), OsError> {
        match fs::remove_file(path) {
            Err(error) if error.kind() != ErrorKind::NotFound => {
                Err(OsError::not_written(path.to_path_buf(), error.kind()))
            }
            _ => Ok(()),
        }
    }

    /// Moves `from` to `to`, replacing a file there.
    ///
    /// # Errors
    /// The move fails.
    pub fn rename(from: &Path, to: &Path) -> Result<(), OsError> {
        fs::rename(from, to).map_err(|error| OsError::not_written(from.to_path_buf(), error.kind()))
    }

    /// Makes `at` a symbolic link to `to`.
    ///
    /// # Errors
    /// The link cannot be made, as when something is at `at`.
    pub fn link(at: &Path, to: &Path) -> Result<(), OsError> {
        std::os::unix::fs::symlink(to, at)
            .map_err(|error| OsError::not_written(at.to_path_buf(), error.kind()))
    }

    /// Sets the permission bits of `path`.
    ///
    /// # Errors
    /// The bits cannot be set.
    pub fn set_mode(path: &Path, mode: u32) -> Result<(), OsError> {
        fs::set_permissions(path, fs::Permissions::from_mode(mode))
            .map_err(|error| OsError::not_written(path.to_path_buf(), error.kind()))
    }

    /// Ensures a regular file at `path` has execute bits matching its read bits (falling back to
    /// `0o755` if no read bits are set). Does nothing for missing paths, symlinks, non-regular
    /// files, or files that already have any execute bit set.
    ///
    /// # Errors
    /// The file metadata cannot be read or permissions cannot be updated.
    pub fn ensure_executable(path: &Path) -> Result<bool, OsError> {
        let Some(meta) = there(path, fs::symlink_metadata(path))? else {
            return Ok(false);
        };
        let mode = meta.mode() & 0o7777;
        if !meta.is_file() || mode & 0o111 != 0 {
            return Ok(false);
        }
        let exec_bits = (mode & 0o444) >> 2;
        let next = if exec_bits == 0 {
            0o755
        } else {
            mode | exec_bits
        };
        Disk::set_mode(path, next)?;
        Ok(true)
    }

    /// Calls `set_permissions` on the open descriptor when `path` is a non-executable regular file
    /// starting with `#!`.
    ///
    /// # Errors
    /// Metadata or bytes cannot be read or permissions cannot be updated.
    pub fn mark_shebang_executable(path: &Path) -> Result<bool, OsError> {
        let Some(lmeta) = there(path, fs::symlink_metadata(path))? else {
            return Ok(false);
        };
        let mode = lmeta.mode() & 0o7777;
        if !lmeta.is_file() || mode & 0o111 != 0 {
            return Ok(false);
        }
        let mut file = match fs::File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::NotFound => return Ok(false),
            Err(error) => return Err(OsError::not_seen(path.to_path_buf(), error.kind())),
        };
        let fmeta = file
            .metadata()
            .map_err(|error| OsError::not_seen(path.to_path_buf(), error.kind()))?;
        if !fmeta.is_file() || fmeta.dev() != lmeta.dev() || fmeta.ino() != lmeta.ino() {
            return Ok(false);
        }
        let fmode = fmeta.mode() & 0o7777;
        if fmode & 0o111 != 0 {
            return Ok(false);
        }
        let mut head = [0u8; 2];
        match file.read_exact(&mut head) {
            Ok(()) if &head == b"#!" => {
                let exec_bits = (fmode & 0o444) >> 2;
                let next = if exec_bits == 0 {
                    0o755
                } else {
                    fmode | exec_bits
                };
                file.set_permissions(fs::Permissions::from_mode(next))
                    .map_err(|error| OsError::not_written(path.to_path_buf(), error.kind()))?;
                Ok(true)
            }
            Ok(()) => Ok(false),
            Err(error) if error.kind() == ErrorKind::UnexpectedEof => Ok(false),
            Err(error) => Err(OsError::not_seen(path.to_path_buf(), error.kind())),
        }
    }

    /// Formats Rust source text through `rustfmt --edition <edition> --emit stdout` via stdin/stdout.
    /// Returns `None` if `rustfmt` is unavailable, times out, or fails to parse/format.
    #[must_use]
    pub fn format_rust_source(source: &str, edition: &str) -> Option<String> {
        Self::format_rust_source_in(None, source, edition)
    }

    fn format_rust_source_in(dir: Option<&Path>, source: &str, edition: &str) -> Option<String> {
        #[derive(PartialEq, Eq)]
        struct RustSource(String);
        impl Format for RustSource {
            type Fault = fair_form::Fault;
            fn read(raw: fair_form::Raw<'_>) -> Result<RustSource, Self::Fault> {
                Ok(RustSource(raw.text()?.to_owned()))
            }
        }
        impl Print for RustSource {
            fn print(&self, out: &mut fair_form::Printer<'_>) -> io::Result<()> {
                out.write_all(self.0.as_bytes())
            }
        }
        let mut cmd = Command::new("rustfmt");
        cmd.arg("--edition")
            .arg(edition)
            .arg("--emit")
            .arg("stdout");
        if let Some(dir) = dir {
            cmd.current_dir(dir);
        }
        let input = RustSource(source.to_owned());
        let run = Run::new(cmd, Duration::from_secs(30)).stdin(&input).ok()?;
        let end = Processes.wait(run).ok()?;
        let stdout = end.whole_stdout().ok()?;
        let formatted = stdout.read::<RustSource>()?.ok()?;
        Some(formatted.0)
    }

    /// Formats a single `.rs` file through `rustfmt`'s stdin/stdout mode so `rustfmt` never follows
    /// `mod child;` declarations to rewrite sibling files outside a task's write grant.
    pub fn format_rust_file(dir: &Path, abs: &Path) {
        #[derive(PartialEq, Eq)]
        struct RustSource(String);
        impl Format for RustSource {
            type Fault = fair_form::Fault;
            fn read(raw: fair_form::Raw<'_>) -> Result<RustSource, Self::Fault> {
                Ok(RustSource(raw.text()?.to_owned()))
            }
        }
        impl Print for RustSource {
            fn print(&self, out: &mut fair_form::Printer<'_>) -> io::Result<()> {
                out.write_all(self.0.as_bytes())
            }
        }
        let Ok(read) = Disk::read::<RustSource>(abs) else {
            return;
        };
        let Ok(Some(source)) = read.present() else {
            return;
        };
        let Some(formatted) = Self::format_rust_source_in(Some(dir), &source.0, "2024") else {
            return;
        };
        if formatted != source.0 {
            let _ = abs.write_whole(&RustSource(formatted));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Disk;
    use crate::{Scratch, WholeFile as _};
    use fair_form::Whole;

    #[test]
    fn ensure_and_shebang_executable_set_bits_matching_read_bits() {
        let scratch = Scratch::new().unwrap();
        let script = scratch.path().join("adapter");
        script
            .write_whole(&Whole("#!/usr/bin/env bash\nexit 0\n".to_owned()))
            .unwrap();
        Disk::set_mode(&script, 0o644).unwrap();

        let plain = scratch.path().join("notes.txt");
        plain
            .write_whole(&Whole("# fair 1.0\n".to_owned()))
            .unwrap();
        Disk::set_mode(&plain, 0o644).unwrap();

        assert!(Disk::mark_shebang_executable(&script).unwrap());
        assert!(!Disk::mark_shebang_executable(&plain).unwrap());
        assert_eq!(Disk::facts(&script).unwrap().unwrap().mode(), 0o755);
        assert_eq!(Disk::facts(&plain).unwrap().unwrap().mode(), 0o644);

        let private = scratch.path().join("private");
        private
            .write_whole(&Whole("#!/bin/sh\nexit 0\n".to_owned()))
            .unwrap();
        Disk::set_mode(&private, 0o600).unwrap();
        assert!(Disk::ensure_executable(&private).unwrap());
        assert_eq!(Disk::facts(&private).unwrap().unwrap().mode(), 0o700);
        // Second call is a no-op once executable.
        assert!(!Disk::ensure_executable(&private).unwrap());
    }
}
