//! Reads the libraries a design names in `[imports.<name>]` of its
//! `meta/settings.toml`, following each library's own `[imports]` transitively.
//!
//! Call [`read_dir`] when reading a design folder from disk (`fair` CLI), or
//! [`follow`] when the caller already parsed the top design's `[imports]` table
//! (for example from a git tree or a larger settings file that embeds
//! [`fair_lang::ImportsTable`]).

#![forbid(unsafe_code, clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use fair_base::{DesignFile, FilesAs as _, FolderPath, Name, RepoDir, RepoPath};
use fair_form::{Fault, Format, Raw};
use fair_lang::{
    DesignFiles, ImportError, ImportFile, ImportSpec, ImportsFile, Libraries, project_version,
    read_imports,
};
use fair_os::{Disk, WorkingTree};

/// Plain UTF-8 text, used to read an imported library's `project.fair` header.
struct PlainText(String);

impl Format for PlainText {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<PlainText, Fault> {
        Ok(PlainText(raw.text()?.to_owned()))
    }
}

/// Reads `design_dir/meta/settings.toml` (passing over any key or table beside `[imports]`)
/// and follows every library it names, and those they name in turn.
///
/// Returns an empty [`Libraries`] when `meta/settings.toml` is absent or names no imports.
///
/// # Errors
/// [`ImportError`] when `meta/settings.toml` does not read, an import entry is invalid,
/// a library is missing or declares another language version than pinned, two libraries
/// clash on name or path, or libraries form a cycle.
pub fn read_dir(design_dir: &Path) -> Result<Libraries, ImportError> {
    let settings_path = design_dir.join("meta/settings.toml");
    let raw = Disk::read::<ImportsFile>(&settings_path)
        .map_err(|err| ImportError::io(settings_path.clone(), err.kind()))?;
    let file = ImportFile::Disk(settings_path);
    let imports = read_imports(raw, &file)?;
    if imports.is_empty() {
        return Ok(Libraries::new());
    }
    follow_with_file(design_dir, &imports, &file)
}

/// Follows every library named in `imports` relative to `design_dir`, and every library
/// those libraries import in turn.
///
/// Intended for callers (such as fairbanks) that already read the top design's
/// `meta/settings.toml` (from disk or a git tree) by embedding [`fair_lang::ImportsTable`].
/// Returns an empty [`Libraries`] with no disk I/O when `imports` is empty.
///
/// # Errors
/// [`ImportError`] when a library does not read or declares another language version
/// than pinned, two libraries clash on name or path, or libraries form a cycle.
pub fn follow(
    design_dir: &Path,
    imports: &BTreeMap<Name, ImportSpec>,
) -> Result<Libraries, ImportError> {
    if imports.is_empty() {
        return Ok(Libraries::new());
    }
    follow_with_file(design_dir, imports, &ImportFile::design())
}

fn follow_with_file(
    design_dir: &Path,
    imports: &BTreeMap<Name, ImportSpec>,
    top_file: &ImportFile,
) -> Result<Libraries, ImportError> {
    let top = canonical(design_dir)?;
    let mut state = Followed::default();
    state.follow_from(top_file, imports, &mut vec![top])?;
    Ok(state.libraries)
}

/// Canonical path of `path`, or `path` itself when nothing exists there yet.
fn canonical(path: &Path) -> Result<PathBuf, ImportError> {
    let resolved = Disk::resolved(path)
        .map_err(|err| ImportError::io(err.path().to_path_buf(), err.io_kind()))?;
    Ok(resolved.map_or_else(|| path.to_path_buf(), |dir| dir.to_path_buf()))
}

fn read_plain(
    file: &ImportFile,
    line: Option<usize>,
    path: &Path,
) -> Result<Option<String>, ImportError> {
    let text = Disk::read::<PlainText>(path)
        .map_err(|err| ImportError::io(path.to_path_buf(), err.kind()))?
        .present()
        .map_err(|fault| ImportError::unread(file.clone(), line, &fault.to_string()))?;
    Ok(text.map(|PlainText(s)| s))
}

/// Refuses the library at `dir` when its `project.fair` is missing or does not declare the version `import` pins.
fn pinned(
    from_file: &ImportFile,
    alias: &Name,
    import: &ImportSpec,
    dir: &Path,
) -> Result<(), ImportError> {
    let root = dir.join("project.fair");
    let path_line = import.path_line().or_else(|| import.alias_line());
    let version_line = import.version_line().or_else(|| import.alias_line());
    let (line, found) = match read_plain(from_file, path_line, &root)? {
        None => (
            path_line,
            format!("no `project.fair` at `{}`", root.display()),
        ),
        Some(text) => match project_version(&text) {
            Ok(actual) if actual == import.version() => return Ok(()),
            Ok(actual) => (version_line, format!("`# fair {actual}`")),
            Err(found) => (version_line, found),
        },
    };
    Err(ImportError::version_mismatch(
        from_file.clone(),
        line,
        alias.clone(),
        import.version(),
        found,
    ))
}

#[derive(Default)]
struct Followed {
    dirs: BTreeMap<Name, PathBuf>,
    libraries: Libraries,
}

impl Followed {
    fn follow_from(
        &mut self,
        from_file: &ImportFile,
        imports: &BTreeMap<Name, ImportSpec>,
        within: &mut Vec<PathBuf>,
    ) -> Result<(), ImportError> {
        for (alias, import) in imports {
            let from = within.last().map_or(Path::new(""), PathBuf::as_path);
            let dir = canonical(&from.join(import.path()))?;
            let line = import.path_line().or_else(|| import.alias_line());
            pinned(from_file, alias, import, &dir)?;
            if within.contains(&dir) {
                return Err(ImportError::cycle(from_file.clone(), line, alias.clone()));
            }
            let clash = (self.dirs.iter())
                .find(|(name, held_dir)| (*name == alias) != (**held_dir == dir))
                .map(|(held, held_path)| (held.clone(), held_path.clone()));
            if let Some((held, held_path)) = clash {
                return Err(ImportError::clash(
                    from_file.clone(),
                    line,
                    alias.clone(),
                    dir,
                    held,
                    held_path,
                ));
            }
            if self.dirs.contains_key(alias) {
                continue;
            }
            let top = RepoDir::from(&FolderPath::top());
            let tree = WorkingTree::mounted(None, top.clone(), dir.clone());
            let files = DesignFiles::read_from(&tree, &top)?;
            let lib_settings_file = ImportFile::Disk(dir.join("meta/settings.toml"));
            let raw_settings =
                tree.read_as::<ImportsFile>(&RepoPath::from(&DesignFile::Settings))?;
            let sub_imports = read_imports(raw_settings, &lib_settings_file)?;
            // Record this alias -> dir before recursing so a transitive import reusing
            // this alias for a different folder is caught as a clash.
            self.dirs.insert(alias.clone(), dir.clone());
            within.push(dir);
            self.follow_from(&lib_settings_file, &sub_imports, within)?;
            within.pop();
            let direct: BTreeSet<Name> = sub_imports.into_keys().collect();
            self.libraries.insert(alias.clone(), files, direct);
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;

    use fair_base::Name;
    use fair_form::Whole;
    use fair_lang::{ImportSpec, LanguageVersion};
    use fair_os::{Disk, Scratch, WholeFile as _};

    use super::{follow, read_dir};

    fn write(path: &Path, text: &str) {
        Disk::make_dir(path.parent().unwrap()).unwrap();
        path.write_whole(&Whole(text.to_owned())).unwrap();
    }

    fn name(text: &str) -> Name {
        text.parse().unwrap()
    }

    #[test]
    fn reads_direct_transitive_and_diamond_libraries_and_ignores_other_keys() {
        let scratch = Scratch::new().unwrap();
        let base = scratch.path().join("base/design");
        let left = scratch.path().join("left/design");
        let right = scratch.path().join("right/design");
        let app = scratch.path().join("app/design");

        write(
            &base.join("project.fair"),
            "# fair 1.0\npub const k: int = 1\n",
        );
        write(&base.join("meta/settings.toml"), "mode = \"tooled\"\n");

        write(&left.join("project.fair"), "# fair 1.0\n");
        write(
            &left.join("meta/settings.toml"),
            "mode = \"native\"\n[imports.base]\npath = \"../../base/design\"\nversion = \"1.0\"\n",
        );

        write(&right.join("project.fair"), "# fair 1.0\n");
        write(
            &right.join("meta/settings.toml"),
            "[imports.base]\npath = \"../../base/design\"\nversion = \"1.0\"\n",
        );

        write(&app.join("project.fair"), "# fair 1.0\n");
        write(
            &app.join("meta/settings.toml"),
            "mode = \"tooled\"\n\
             [imports.left]\npath = \"../../left/design\"\nversion = \"1.0\"\n\
             [imports.right]\npath = \"../../right/design\"\nversion = \"1.0\"\n",
        );

        let libs = read_dir(&app).unwrap();
        assert_eq!(libs.len(), 3);
        assert!(libs.get(&name("base")).unwrap().imports().is_empty());
        assert!(
            libs.get(&name("left"))
                .unwrap()
                .imports()
                .contains(&name("base"))
        );
        assert!(
            libs.get(&name("right"))
                .unwrap()
                .imports()
                .contains(&name("base"))
        );

        // `follow` works from pre-parsed specs (e.g. read from a git tree).
        let specs = BTreeMap::from([(
            name("left"),
            ImportSpec::new(
                std::path::PathBuf::from("../../left/design"),
                LanguageVersion::CURRENT,
            ),
        )]);
        let followed = follow(&app, &specs).unwrap();
        assert_eq!(followed.len(), 2);
        assert!(followed.get(&name("base")).is_some());

        // Absent settings returns empty immediately.
        let empty = scratch.path().join("empty/design");
        write(&empty.join("project.fair"), "# fair 1.0\n");
        assert!(read_dir(&empty).unwrap().is_empty());
    }

    #[test]
    fn refuses_cycles_clashes_and_version_mismatches_with_file_line_and_library() {
        let scratch = Scratch::new().unwrap();
        let a = scratch.path().join("a/design");
        let b = scratch.path().join("b/design");
        write(&a.join("project.fair"), "# fair 1.0\n");
        write(&b.join("project.fair"), "# fair 1.0\n");
        write(
            &a.join("meta/settings.toml"),
            "[imports.b]\npath = \"../../b/design\"\nversion = \"1.0\"\n",
        );
        write(
            &b.join("meta/settings.toml"),
            "\n[imports.a]\npath = \"../../a/design\"\nversion = \"1.0\"\n",
        );
        let err = read_dir(&a).unwrap_err();
        assert_eq!(err.line(), Some(3));
        let msg = err.to_string();
        assert!(
            msg.contains("b/design/meta/settings.toml:3:")
                && msg.contains("cycle")
                && msg.contains("`a`"),
            "{msg}"
        );

        // Two aliases for one folder.
        let clash_dir = scratch.path().join("clash/design");
        let target = scratch.path().join("target/design");
        write(&target.join("project.fair"), "# fair 1.0\n");
        write(&clash_dir.join("project.fair"), "# fair 1.0\n");
        write(
            &clash_dir.join("meta/settings.toml"),
            "[imports.one]\npath = \"../../target/design\"\nversion = \"1.0\"\n\
             [imports.two]\npath = \"../../target/design\"\nversion = \"1.0\"\n",
        );
        let err = read_dir(&clash_dir).unwrap_err();
        assert_eq!(err.line(), Some(5));
        let msg = err.to_string();
        assert!(
            msg.contains("one") && msg.contains("two") && msg.contains("meta/settings.toml:5:"),
            "{msg}"
        );

        // Same alias reused transitively for a different folder.
        let parent = scratch.path().join("parent/design");
        let child = scratch.path().join("child/design");
        let other = scratch.path().join("other/design");
        write(&parent.join("project.fair"), "# fair 1.0\n");
        write(&child.join("project.fair"), "# fair 1.0\n");
        write(&other.join("project.fair"), "# fair 1.0\n");
        write(
            &parent.join("meta/settings.toml"),
            "[imports.lib]\npath = \"../../child/design\"\nversion = \"1.0\"\n",
        );
        write(
            &child.join("meta/settings.toml"),
            "[imports.lib]\npath = \"../../other/design\"\nversion = \"1.0\"\n",
        );
        let err = read_dir(&parent).unwrap_err();
        let msg = err.to_string();
        assert!(msg.contains("`lib`") && msg.contains("one name"), "{msg}");

        // Version mismatch and missing project.fair.
        let wrong = scratch.path().join("wrong/design");
        let v2 = scratch.path().join("v2/design");
        write(&v2.join("project.fair"), "# fair 2.0\n");
        write(&wrong.join("project.fair"), "# fair 1.0\n");
        write(
            &wrong.join("meta/settings.toml"),
            "[imports.v2]\npath = \"../../v2/design\"\nversion = \"1.0\"\n",
        );
        let err = read_dir(&wrong).unwrap_err();
        assert_eq!(err.line(), Some(3));
        let msg = err.to_string();
        assert!(
            msg.contains("meta/settings.toml:3:")
                && msg.contains("`v2`")
                && msg.contains("# fair 2.0"),
            "{msg}"
        );

        let missing = scratch.path().join("missing/design");
        write(&missing.join("project.fair"), "# fair 1.0\n");
        write(
            &missing.join("meta/settings.toml"),
            "[imports.gone]\npath = \"../../nowhere/design\"\nversion = \"1.0\"\n",
        );
        let err = read_dir(&missing).unwrap_err();
        assert_eq!(err.line(), Some(2));
        let msg = err.to_string();
        assert!(
            msg.contains("meta/settings.toml:2:")
                && msg.contains("`gone`")
                && msg.contains("no `project.fair`"),
            "{msg}"
        );
    }
}
