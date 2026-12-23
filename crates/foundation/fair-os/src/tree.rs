//! A working tree on disk on the [`Files`] and [`FilesWrite`] pathway.

use std::collections::BTreeSet;
use std::io::ErrorKind;
use std::path::{Path, PathBuf};

use fair_base::{
    DirName, Fails as _, Failure, FileChanges, FileWrites, Files, FilesWrite, OwnWords as _,
    PathChange, RepoDir, RepoPath, Sink, Spelt, Unreadable, Unwritten,
};

use crate::file::PartFile;
use crate::{Disk, OsError};

/// A working tree on disk that reads files through [`Files`] and applies
/// whole-file writes through [`FilesWrite`], carrying [`FileChanges`] across
/// writes.
#[derive(Clone, Debug)]
pub struct WorkingTree {
    root: Option<PathBuf>,
    mount: Option<(RepoDir, PathBuf)>,
    skip_dirs: Vec<RepoDir>,
    skip_names: Vec<DirName>,
    changes: Option<FileChanges>,
}

impl WorkingTree {
    /// A working tree rooted at `root` on disk.
    #[must_use]
    pub fn at(root: PathBuf) -> WorkingTree {
        WorkingTree {
            root: Some(root),
            mount: None,
            skip_dirs: Vec::new(),
            skip_names: Vec::new(),
            changes: None,
        }
    }

    /// A working tree where paths under `prefix` map to `dir` on disk and
    /// paths outside `prefix` map to `root` when present.
    #[must_use]
    pub fn mounted(root: Option<PathBuf>, prefix: RepoDir, dir: PathBuf) -> WorkingTree {
        WorkingTree {
            root,
            mount: Some((prefix, dir)),
            skip_dirs: Vec::new(),
            skip_names: Vec::new(),
            changes: None,
        }
    }

    /// Leaves `dirs` out when listing paths outside a mount.
    #[must_use]
    pub fn skip_dirs(mut self, dirs: impl IntoIterator<Item = RepoDir>) -> WorkingTree {
        self.skip_dirs.extend(dirs);
        self
    }

    /// Leaves directories with any name in `names` out when listing paths
    /// outside a mount.
    #[must_use]
    pub fn skip_names(mut self, names: impl IntoIterator<Item = DirName>) -> WorkingTree {
        self.skip_names.extend(names);
        self
    }

    /// Where `path` lives on disk along with its containing root or mount folder; none when it
    /// lies outside the mount and there is no root folder.
    fn on_disk_rooted(&self, path: &RepoPath) -> Option<(&Path, PathBuf)> {
        if let Some((prefix, dir)) = &self.mount
            && let Some(rest) = prefix.holds(path)
        {
            return Some((dir.as_path(), dir.join(rest.as_str())));
        }
        let root = self.root.as_deref()?;
        Some((root, root.join(path.as_str())))
    }

    /// Whether walking outside the mount leaves `dir` out.
    fn skips(&self, dir: &RepoDir) -> bool {
        if let Some((prefix, _)) = &self.mount
            && dir == prefix
        {
            return true;
        }
        dir.name()
            .is_some_and(|name| self.skip_names.iter().any(|skip| *skip == name))
            || self.skip_dirs.contains(dir)
    }

    /// Lists paths under `dir` outside the mount.
    fn outside(&self, dir: &RepoDir) -> Result<Vec<RepoPath>, Unreadable> {
        let Some(root) = &self.root else {
            return Ok(Vec::new());
        };
        let start = root.join(dir.path_text());
        if !Disk::is_folder(&start) {
            return Ok(Vec::new());
        }
        let mut found = BTreeSet::new();
        let mount_dir = self.mount.as_ref().map(|(_, dir)| dir.as_path());
        walk(
            &start,
            dir,
            &|path, folder| mount_dir.is_some_and(|dir| path == dir) || self.skips(folder),
            &mut found,
        )
        .map_err(|err| Unreadable::listing(dir, err.failure(), err.words()))?;
        Ok(found.into_iter().collect())
    }

    /// Whether a file lies under `dir` outside the mount.
    fn has_outside(&self, dir: &RepoDir) -> Result<bool, Unreadable> {
        let Some(root) = &self.root else {
            return Ok(false);
        };
        let start = root.join(dir.path_text());
        if !Disk::is_folder(&start) {
            return Ok(false);
        }
        let mount_dir = self.mount.as_ref().map(|(_, dir)| dir.as_path());
        has_under(&start, dir, &|path, folder| {
            mount_dir.is_some_and(|dir| path == dir) || self.skips(folder)
        })
        .map_err(|err| Unreadable::listing(dir, err.failure(), err.words()))
    }
}

/// Walks `dir` on disk as `at`, recording each file's repository path in `out`
/// and entering no folder `skips` names.
fn walk(
    dir: &Path,
    at: &RepoDir,
    skips: &dyn Fn(&Path, &RepoDir) -> bool,
    out: &mut BTreeSet<RepoPath>,
) -> Result<(), OsError> {
    let named =
        |path: &Path| Spelt::<RepoPath>::of_os(path.strip_prefix(dir).ok()?.as_os_str()).ok();
    let skip = |folder: &Path| {
        (named(folder).and_then(|name| RepoDir::named(name.as_str())))
            .is_none_or(|name| skips(folder, &at.below(&name)))
    };
    for file in Disk::files_under(dir, skip)? {
        if let Some(name) = named(&file) {
            out.insert(at.join(&name));
        }
    }
    Ok(())
}

/// Whether `dir` on disk as `at` holds a file with a valid repository path, stopping at the first found.
fn has_under(
    dir: &Path,
    at: &RepoDir,
    skips: &dyn Fn(&Path, &RepoDir) -> bool,
) -> Result<bool, OsError> {
    let named =
        |path: &Path| Spelt::<RepoPath>::of_os(path.strip_prefix(dir).ok()?.as_os_str()).ok();
    let skip = |folder: &Path| {
        (named(folder).and_then(|name| RepoDir::named(name.as_str())))
            .is_none_or(|name| skips(folder, &at.below(&name)))
    };
    Disk::has_file_under(dir, skip, |file| named(file).is_some())
}

/// Why the disk did not read or write a file at a path the error cites.
struct DiskIo(ErrorKind);

fair_base::words!(DiskIo: fair_base::Cited {
    DiskIo(kind) => [text(kind)],
});

/// A path had no backing directory in a mounted tree without a root.
struct NoRoot;

fair_base::words!(NoRoot: fair_base::Cited {
    NoRoot => ["no backing folder"],
});

impl Files for WorkingTree {
    fn open(&self, path: &RepoPath, into: &mut Sink<'_>) -> Result<bool, Unreadable> {
        let Some((base, at)) = self.on_disk_rooted(path) else {
            return Ok(false);
        };
        match Disk::ensure_no_symlink_components(base, &at) {
            Ok(()) => {}
            Err(err) if err.io_kind() == ErrorKind::InvalidInput => return Ok(false),
            Err(err) => {
                return Err(Unreadable::unread(path, err.failure(), err.words()));
            }
        }
        match Disk::open(&at, into) {
            Ok(read) => Ok(read),
            Err(err) if err.kind() == std::io::ErrorKind::IsADirectory => Ok(false),
            Err(err) => Err(Unreadable::unread(
                path,
                Failure::IO,
                DiskIo(err.kind()).words(),
            )),
        }
    }

    fn paths(&self, dir: &RepoDir) -> Result<Vec<RepoPath>, Unreadable> {
        if let Some((prefix, mount_dir)) = &self.mount {
            if let Some(rel) = prefix.holds_dir(dir) {
                let start = mount_dir.join(rel.path_text());
                if !Disk::is_folder(&start) {
                    return Ok(Vec::new());
                }
                let mut found = BTreeSet::new();
                walk(&start, dir, &|_, _| false, &mut found)
                    .map_err(|err| Unreadable::listing(dir, err.failure(), err.words()))?;
                return Ok(found.into_iter().collect());
            }
            if prefix.lies_in(dir) {
                let mut found = BTreeSet::new();
                if Disk::is_folder(mount_dir) {
                    walk(mount_dir, prefix, &|_, _| false, &mut found)
                        .map_err(|err| Unreadable::listing(prefix, err.failure(), err.words()))?;
                }
                found.extend(self.outside(dir)?);
                return Ok(found.into_iter().collect());
            }
        }
        self.outside(dir)
    }

    fn is_file(&self, path: &RepoPath) -> Result<bool, Unreadable> {
        let Some((base, at)) = self.on_disk_rooted(path) else {
            return Ok(false);
        };
        match Disk::ensure_no_symlink_components(base, &at) {
            Ok(()) => {}
            Err(err) if err.io_kind() == ErrorKind::InvalidInput => return Ok(false),
            Err(err) => {
                return Err(Unreadable::unread(path, err.failure(), err.words()));
            }
        }
        Disk::is_file_checked(&at)
            .map_err(|err| Unreadable::unread(path, err.failure(), err.words()))
    }

    fn is_dir(&self, dir: &RepoDir) -> Result<bool, Unreadable> {
        if let Some((prefix, mount_dir)) = &self.mount {
            if let Some(rel) = prefix.holds_dir(dir) {
                let start = mount_dir.join(rel.path_text());
                if !Disk::is_folder(&start) {
                    return Ok(false);
                }
                return has_under(&start, dir, &|_, _| false)
                    .map_err(|err| Unreadable::listing(dir, err.failure(), err.words()));
            }
            if prefix.lies_in(dir) {
                if Disk::is_folder(mount_dir)
                    && has_under(mount_dir, prefix, &|_, _| false)
                        .map_err(|err| Unreadable::listing(prefix, err.failure(), err.words()))?
                {
                    return Ok(true);
                }
                return self.has_outside(dir);
            }
        }
        self.has_outside(dir)
    }

    fn changes(&self) -> Option<&FileChanges> {
        self.changes.as_ref()
    }
}

/// Directories created while staging a batch of writes, removed innermost-first
/// if staging fails before commit.
#[derive(Default)]
struct NewDirs(Vec<PathBuf>);

impl NewDirs {
    /// Creates `dir` and any missing ancestors, recording newly created
    /// directories for rollback on drop unless [`NewDirs::keep`] is called.
    fn make(&mut self, dir: &Path) -> Result<(), OsError> {
        let mut missing = Vec::new();
        let mut cur = Some(dir);
        while let Some(path) = cur {
            if path.as_os_str().is_empty() || Disk::exists(path) {
                break;
            }
            missing.push(path.to_path_buf());
            cur = path.parent();
        }
        if !missing.is_empty() {
            Disk::make_dir(dir)?;
            // `missing` is innermost-first; append in reverse so pop/drop removes deepest first.
            for path in missing.into_iter().rev() {
                self.0.push(path);
            }
        }
        Ok(())
    }

    /// Commits the created directories so drop leaves them in place.
    fn keep(&mut self) {
        self.0.clear();
    }
}

impl Drop for NewDirs {
    fn drop(&mut self) {
        while let Some(dir) = self.0.pop() {
            let _ = std::fs::remove_dir(dir);
        }
    }
}

impl FilesWrite for WorkingTree {
    type Next = WorkingTree;

    fn write_files(&self, writes: &FileWrites) -> Result<WorkingTree, Unwritten> {
        // Drop order: `parts` drops before `created_dirs`, so temp files are removed before empty dirs.
        let mut created_dirs = NewDirs::default();
        let mut parts: Vec<(&RepoPath, PartFile)> = Vec::new();
        let mut removals: Vec<(&RepoPath, PathBuf)> = Vec::new();
        let mut changes = FileChanges::new();
        for (path, file) in writes.entries() {
            let (base, at) = self
                .on_disk_rooted(path)
                .ok_or_else(|| Unwritten::write(path, Failure::IO, NoRoot.words()))?;
            Disk::ensure_no_symlink_components(base, &at)
                .map_err(|err| Unwritten::write(path, err.failure(), err.words()))?;
            let existed = Disk::is_file(&at);
            match file {
                Some(printed) => {
                    if existed
                        && let Ok(found) = Disk::read::<fair_form::Printout>(&at)
                        && found.present().ok().flatten().as_ref() == Some(printed)
                    {
                        continue;
                    }
                    if let Some(parent) = at.parent() {
                        created_dirs
                            .make(parent)
                            .map_err(|err| Unwritten::write(path, err.failure(), err.words()))?;
                    }
                    let part = PartFile::write(&at, printed)
                        .map_err(|err| Unwritten::write(path, err.failure(), err.words()))?;
                    parts.push((path, part));
                    changes.record(
                        path.clone(),
                        if existed {
                            PathChange::Changed
                        } else {
                            PathChange::Added
                        },
                    );
                }
                None => {
                    if existed {
                        removals.push((path, at));
                        changes.record(path.clone(), PathChange::Removed);
                    }
                }
            }
        }
        created_dirs.keep();
        for (path, part) in parts {
            part.put()
                .map_err(|err| Unwritten::write(path, err.failure(), err.words()))?;
        }
        for (path, at) in removals {
            Disk::remove_file(&at)
                .map_err(|err| Unwritten::remove(path, err.failure(), err.words()))?;
        }
        Ok(WorkingTree {
            changes: Some(changes),
            ..self.clone()
        })
    }
}

#[cfg(test)]
mod tests {
    use fair_base::FilesAs as _;
    use fair_form::{Format, Print, Printer, Raw};

    use super::*;
    use crate::file::WholeFile as _;

    #[derive(Clone, Debug, PartialEq, Eq)]
    struct Text(String);

    impl Format for Text {
        type Fault = fair_form::Fault;

        fn read(raw: Raw<'_>) -> Result<Text, fair_form::Fault> {
            Ok(Text(raw.text()?.to_owned()))
        }
    }

    impl Print for Text {
        fn print(&self, out: &mut Printer<'_>) -> std::io::Result<()> {
            out.text(&self.0);
            Ok(())
        }
    }

    #[test]
    fn write_files_reports_added_changed_and_removed_and_reads_back() {
        let dir = tempfile::tempdir().unwrap();
        let tree = WorkingTree::at(dir.path().to_path_buf());
        let a = fair_base::fixed!(RepoPath, "design/a.fair");
        let b = fair_base::fixed!(RepoPath, "design/sub/b.fair");

        let mut first = FileWrites::new();
        first.write(a.clone(), &Text("one".to_owned())).unwrap();
        first.write(b.clone(), &Text("two".to_owned())).unwrap();
        let rev1 = tree.write_files(&first).unwrap();

        let changes1 = rev1.changes().unwrap();
        assert_eq!(changes1.get(&a), Some(PathChange::Added));
        assert_eq!(changes1.get(&b), Some(PathChange::Added));
        assert_eq!(
            rev1.read_as::<Text>(&a).unwrap().present().unwrap(),
            Some(Text("one".to_owned()))
        );
        assert_eq!(
            rev1.paths(&fair_base::fixed!(RepoDir, "design")).unwrap(),
            vec![a.clone(), b.clone()]
        );

        let mut second = FileWrites::new();
        second
            .write(a.clone(), &Text("updated".to_owned()))
            .unwrap();
        second.remove(b.clone());
        second.remove(fair_base::fixed!(RepoPath, "design/missing.fair"));
        let rev2 = rev1.write_files(&second).unwrap();

        let changes2 = rev2.changes().unwrap();
        assert_eq!(changes2.get(&a), Some(PathChange::Changed));
        assert_eq!(changes2.get(&b), Some(PathChange::Removed));
        assert_eq!(changes2.len(), 2);
        assert_eq!(
            rev2.read_as::<Text>(&a).unwrap().present().unwrap(),
            Some(Text("updated".to_owned()))
        );
        assert!(!rev2.is_file(&b).unwrap());
    }

    #[test]
    fn mounted_tree_remaps_prefix_and_skips_configured_outside_dirs() {
        let top = tempfile::tempdir().unwrap();
        let custom_design = top.path().join("my-design");
        let ignored = top.path().join("target");
        Disk::make_dir(&custom_design).unwrap();
        Disk::make_dir(&ignored).unwrap();
        top.path()
            .join("src.rs")
            .write_whole(&Text("fn main() {}".to_owned()))
            .unwrap();
        ignored
            .join("build.rs")
            .write_whole(&Text("ignored".to_owned()))
            .unwrap();

        let tree = WorkingTree::mounted(
            Some(top.path().to_path_buf()),
            fair_base::fixed!(RepoDir, "design"),
            custom_design.clone(),
        )
        .skip_names([fair_base::fixed!(DirName, "target")]);

        let fair = fair_base::fixed!(RepoPath, "design/app.fair");
        let mut writes = FileWrites::new();
        writes
            .write(fair.clone(), &Text("record A".to_owned()))
            .unwrap();
        let next = tree.write_files(&writes).unwrap();

        assert!(Disk::is_file(&custom_design.join("app.fair")));
        assert_eq!(
            next.paths(&RepoDir::TOP).unwrap(),
            vec![fair.clone(), fair_base::fixed!(RepoPath, "src.rs")]
        );
        assert_eq!(
            next.paths(&fair_base::fixed!(RepoDir, "design")).unwrap(),
            vec![fair]
        );
    }
}
