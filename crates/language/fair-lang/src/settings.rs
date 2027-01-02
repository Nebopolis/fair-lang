//! Reading the `[imports]` table of a design's `meta/settings.toml` and reporting
//! faults in its entries, versions, cycles and names.
//!
//! This module does no I/O: it decodes TOML through `fair-form`'s [`LinedToml`]
//! and validates each `[imports.<name>]` entry with its 1-based line number.

use std::collections::BTreeMap;
use std::fmt;
use std::io::ErrorKind;
use std::ops::Range;
use std::path::{Path, PathBuf};

use fair_base::{DesignFile, Failure, Name, RepoPath, Unparsed, Unreadable};
use fair_form::{FileOf, LinedToml};
use fair_syntax::LanguageVersion;
use serde::Deserialize;
use serde::de::{self, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use toml::Spanned;

/// The settings file an [`ImportError`] names: this design's own `meta/settings.toml`
/// as a repository path, or a settings file on disk (such as a transitive library's).
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ImportFile {
    /// A file in this repository (typically `design/meta/settings.toml`).
    Design(RepoPath),
    /// A file on disk outside this design's repository path.
    Disk(PathBuf),
}

impl ImportFile {
    /// This design's own `meta/settings.toml`.
    #[must_use]
    pub fn design() -> ImportFile {
        ImportFile::Design(RepoPath::from(&DesignFile::Settings))
    }

    /// Its repository path when it is this design's own file.
    #[must_use]
    pub const fn as_repo_path(&self) -> Option<&RepoPath> {
        match self {
            ImportFile::Design(path) => Some(path),
            ImportFile::Disk(_) => None,
        }
    }
}

impl fmt::Display for ImportFile {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ImportFile::Design(path) => fmt::Display::fmt(path, f),
            ImportFile::Disk(path) => fmt::Display::fmt(&path.display(), f),
        }
    }
}

/// One `[imports.<name>]` entry read from `meta/settings.toml`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ImportSpec {
    path: PathBuf,
    version: LanguageVersion,
    alias_line: Option<usize>,
    path_line: Option<usize>,
    version_line: Option<usize>,
}

impl ImportSpec {
    /// An import entry pointing at `path` and pinning `version`, with no source line recorded.
    #[must_use]
    pub fn new(path: PathBuf, version: LanguageVersion) -> ImportSpec {
        ImportSpec {
            path,
            version,
            alias_line: None,
            path_line: None,
            version_line: None,
        }
    }

    /// The library's design folder path as written (absolute or relative to the importing design folder).
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.path
    }

    /// The `# fair MAJOR.MINOR` language version pinned for this library.
    #[must_use]
    pub const fn version(&self) -> LanguageVersion {
        self.version
    }

    /// The 1-based line of the import's table header or alias key, when read from TOML.
    #[must_use]
    pub const fn alias_line(&self) -> Option<usize> {
        self.alias_line
    }

    /// The 1-based line of the import's `path` value, when read from TOML.
    #[must_use]
    pub const fn path_line(&self) -> Option<usize> {
        self.path_line
    }

    /// The 1-based line of the import's `version` value, when read from TOML.
    #[must_use]
    pub const fn version_line(&self) -> Option<usize> {
        self.version_line
    }
}

/// A scalar string field value inside `[imports.<name>]`, distinguishing non-strings while keeping the exact span.
enum TextField {
    Text(String),
    NotText,
}

impl<'de> Deserialize<'de> for TextField {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct TextFieldVisitor;

        impl<'de> Visitor<'de> for TextFieldVisitor {
            type Value = TextField;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a string")
            }

            fn visit_str<E: de::Error>(self, v: &str) -> Result<TextField, E> {
                Ok(TextField::Text(v.to_owned()))
            }

            fn visit_string<E: de::Error>(self, v: String) -> Result<TextField, E> {
                Ok(TextField::Text(v))
            }

            fn visit_bool<E: de::Error>(self, _: bool) -> Result<TextField, E> {
                Ok(TextField::NotText)
            }

            fn visit_i64<E: de::Error>(self, _: i64) -> Result<TextField, E> {
                Ok(TextField::NotText)
            }

            fn visit_u64<E: de::Error>(self, _: u64) -> Result<TextField, E> {
                Ok(TextField::NotText)
            }

            fn visit_f64<E: de::Error>(self, _: f64) -> Result<TextField, E> {
                Ok(TextField::NotText)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<TextField, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(TextField::NotText)
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<TextField, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(TextField::NotText)
            }
        }

        deserializer.deserialize_any(TextFieldVisitor)
    }
}

/// Raw fields decoded from one `[imports.<name>]` entry.
enum RawEntry {
    Table {
        path: Option<Spanned<TextField>>,
        version: Option<Spanned<TextField>>,
        unknown: Option<Spanned<String>>,
    },
    NotTable,
}

impl<'de> Deserialize<'de> for RawEntry {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct RawEntryVisitor;

        impl<'de> Visitor<'de> for RawEntryVisitor {
            type Value = RawEntry;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an import table with `path` and `version`")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<RawEntry, A::Error> {
                let mut path = None;
                let mut version = None;
                let mut unknown = None;
                while let Some(key) = map.next_key::<Spanned<String>>()? {
                    match key.get_ref().as_str() {
                        "path" => {
                            if path.is_some() {
                                return Err(de::Error::duplicate_field("path"));
                            }
                            path = Some(map.next_value::<Spanned<TextField>>()?);
                        }
                        "version" => {
                            if version.is_some() {
                                return Err(de::Error::duplicate_field("version"));
                            }
                            version = Some(map.next_value::<Spanned<TextField>>()?);
                        }
                        _ => {
                            let _ = map.next_value::<IgnoredAny>()?;
                            if unknown.is_none() {
                                unknown = Some(key);
                            }
                        }
                    }
                }
                Ok(RawEntry::Table {
                    path,
                    version,
                    unknown,
                })
            }

            fn visit_bool<E: de::Error>(self, _: bool) -> Result<RawEntry, E> {
                Ok(RawEntry::NotTable)
            }

            fn visit_i64<E: de::Error>(self, _: i64) -> Result<RawEntry, E> {
                Ok(RawEntry::NotTable)
            }

            fn visit_u64<E: de::Error>(self, _: u64) -> Result<RawEntry, E> {
                Ok(RawEntry::NotTable)
            }

            fn visit_f64<E: de::Error>(self, _: f64) -> Result<RawEntry, E> {
                Ok(RawEntry::NotTable)
            }

            fn visit_str<E: de::Error>(self, _: &str) -> Result<RawEntry, E> {
                Ok(RawEntry::NotTable)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<RawEntry, A::Error> {
                while seq.next_element::<IgnoredAny>()?.is_some() {}
                Ok(RawEntry::NotTable)
            }
        }

        deserializer.deserialize_any(RawEntryVisitor)
    }
}

/// The `[imports]` table of `meta/settings.toml`, decoded with source spans.
///
/// Embed this as `#[serde(default)] imports: ImportsTable` inside another tool's
/// settings struct (keeping `#[serde(deny_unknown_fields)]` on the outer struct)
/// so the `[imports]` table is read by this reader alone.
#[derive(Default)]
pub struct ImportsTable(Vec<(Spanned<String>, Spanned<RawEntry>)>);

impl<'de> Deserialize<'de> for ImportsTable {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct ImportsTableVisitor;

        impl<'de> Visitor<'de> for ImportsTableVisitor {
            type Value = ImportsTable;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a table of `[imports.<name>]` entries")
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<ImportsTable, A::Error> {
                let mut entries = Vec::new();
                while let Some((alias, entry)) =
                    map.next_entry::<Spanned<String>, Spanned<RawEntry>>()?
                {
                    entries.push((alias, entry));
                }
                Ok(ImportsTable(entries))
            }
        }

        deserializer.deserialize_map(ImportsTableVisitor)
    }
}

impl ImportsTable {
    /// Validates every `[imports.<name>]` entry using `line_at` to map byte spans to 1-based lines in `file`.
    ///
    /// # Errors
    /// [`ImportError`] when an import name is invalid, an entry is not a table, a key inside an entry is unknown or missing, a value has the wrong type, `path` is empty, or `version` is not `MAJOR.MINOR`.
    pub fn read(
        self,
        file: &ImportFile,
        line_at: impl Fn(Option<Range<usize>>) -> Option<usize>,
    ) -> Result<BTreeMap<Name, ImportSpec>, ImportError> {
        let refused = |at: Option<Range<usize>>, why: ImportFault| {
            ImportError(ImportFailed::At {
                file: file.clone(),
                line: line_at(at),
                why: Box::new(why),
            })
        };
        let mut imports = BTreeMap::new();
        for (alias, entry) in self.0 {
            let alias_span = alias.span();
            let name = alias.get_ref().parse::<Name>().map_err(|_| {
                let why = Unparsed::new("valid `.fair` import name", alias.get_ref());
                refused(Some(alias_span.clone()), ImportFault::NoImportName(why))
            })?;
            let entry_span = entry.span();
            let (path_field, version_field, unknown) = match entry.into_inner() {
                RawEntry::Table {
                    path,
                    version,
                    unknown,
                } => (path, version, unknown),
                RawEntry::NotTable => {
                    return Err(refused(Some(entry_span), ImportFault::NotTable(name)));
                }
            };
            if let Some(bad_key) = unknown {
                return Err(refused(
                    Some(bad_key.span()),
                    ImportFault::UnknownKey {
                        alias: name,
                        key: bad_key.into_inner(),
                    },
                ));
            }
            let Some(path_spanned) = path_field else {
                return Err(refused(
                    Some(alias_span),
                    ImportFault::MissingKey {
                        alias: name,
                        key: "path",
                    },
                ));
            };
            let path_span = path_spanned.span();
            let TextField::Text(raw_path) = path_spanned.into_inner() else {
                return Err(refused(
                    Some(path_span),
                    ImportFault::NotString {
                        alias: name,
                        key: "path",
                    },
                ));
            };
            let trimmed_path = raw_path.trim();
            if trimmed_path.is_empty() {
                return Err(refused(Some(path_span), ImportFault::EmptyPath(name)));
            }
            let Some(version_spanned) = version_field else {
                return Err(refused(
                    Some(alias_span),
                    ImportFault::MissingKey {
                        alias: name,
                        key: "version",
                    },
                ));
            };
            let version_span = version_spanned.span();
            let TextField::Text(raw_version) = version_spanned.into_inner() else {
                return Err(refused(
                    Some(version_span),
                    ImportFault::NotString {
                        alias: name,
                        key: "version",
                    },
                ));
            };
            let version = raw_version.parse::<LanguageVersion>().map_err(|()| {
                let why = Unparsed::new("MAJOR.MINOR language version", &raw_version);
                refused(
                    Some(version_span.clone()),
                    ImportFault::NoImportVersion {
                        alias: name.clone(),
                        why,
                    },
                )
            })?;
            imports.insert(
                name,
                ImportSpec {
                    path: PathBuf::from(trimmed_path),
                    version,
                    alias_line: line_at(Some(alias_span)),
                    path_line: line_at(Some(path_span)),
                    version_line: line_at(Some(version_span)),
                },
            );
        }
        Ok(imports)
    }
}

/// The `[imports]` section of `meta/settings.toml`, passing over every other key and table.
#[derive(Default, Deserialize)]
pub struct ImportsSection {
    #[serde(default)]
    imports: ImportsTable,
}

/// A design's `meta/settings.toml` read for its `[imports]` table alone, passing over any table or key beside it.
pub type ImportsFile = LinedToml<ImportsSection>;

/// Reads the `[imports]` table from `read`, returning an empty map when the file is absent.
///
/// # Errors
/// [`ImportError`] when the file is not valid UTF-8 or TOML, or an `[imports.<name>]` entry is invalid.
pub fn read_imports(
    read: FileOf<ImportsFile>,
    file: &ImportFile,
) -> Result<BTreeMap<Name, ImportSpec>, ImportError> {
    let lined = match read.present() {
        Ok(Some(lined)) => lined,
        Ok(None) => return Ok(BTreeMap::new()),
        Err(fault) => {
            return Err(ImportError::unread(
                file.clone(),
                fault.line(),
                &fault.summary().to_string(),
            ));
        }
    };
    let (section, line_at) = lined.parts();
    section.imports.read(file, line_at)
}

/// Parses the `# fair MAJOR.MINOR` version header on line 1 of `project.fair`, if present.
///
/// # Errors
/// Returns a short description of what line 1 held instead of `# fair MAJOR.MINOR`.
pub fn project_version(text: &str) -> Result<LanguageVersion, String> {
    let first = text.lines().next().unwrap_or("").trim();
    let Some(rest) = first.strip_prefix("# fair") else {
        return Err(format!("`{first}` (missing `# fair MAJOR.MINOR`)"));
    };
    if !rest.is_empty() && !rest.starts_with(char::is_whitespace) {
        return Err(format!("`{first}` (missing `# fair MAJOR.MINOR`)"));
    }
    let ver = rest.trim();
    if ver.is_empty() {
        return Err("`# fair` with no version".to_owned());
    }
    ver.parse::<LanguageVersion>()
        .map_err(|()| format!("`{first}`"))
}

/// Why reading a design's `[imports]` settings or following its libraries failed.
#[derive(Clone, Debug, fair_base::SaidPhrase)]
pub struct ImportError(ImportFailed);

#[derive(Clone, Debug)]
enum ImportFailed {
    At {
        file: ImportFile,
        line: Option<usize>,
        why: Box<ImportFault>,
    },
    Io {
        path: PathBuf,
        kind: ErrorKind,
    },
    Unreadable(Unreadable),
}

#[derive(Clone, Debug)]
enum ImportFault {
    Unread {
        said: fair_base::CitedText<fair_base::Uncited>,
    },
    NoImportName(Unparsed),
    NotTable(Name),
    UnknownKey {
        alias: Name,
        key: String,
    },
    MissingKey {
        alias: Name,
        key: &'static str,
    },
    NotString {
        alias: Name,
        key: &'static str,
    },
    EmptyPath(Name),
    NoImportVersion {
        alias: Name,
        why: Unparsed,
    },
    VersionMismatch {
        alias: Name,
        expected: LanguageVersion,
        found: String,
    },
    Cycle {
        alias: Name,
    },
    Clash {
        alias: Name,
        path: PathBuf,
        held: Name,
        held_path: PathBuf,
    },
}

impl ImportError {
    /// A syntax or decode fault in `file` at `line`.
    #[must_use]
    pub fn unread(file: ImportFile, line: Option<usize>, said: &str) -> ImportError {
        ImportError(ImportFailed::At {
            file,
            line,
            why: Box::new(ImportFault::Unread {
                said: fair_base::CitedText::from(said),
            }),
        })
    }

    /// An I/O error reading `path`.
    #[must_use]
    pub const fn io(path: PathBuf, kind: ErrorKind) -> ImportError {
        ImportError(ImportFailed::Io { path, kind })
    }

    /// An unreadable file error from a design tree.
    #[must_use]
    pub const fn unreadable(why: Unreadable) -> ImportError {
        ImportError(ImportFailed::Unreadable(why))
    }

    /// The library's `project.fair` is missing or declares another version than `expected`.
    #[must_use]
    pub fn version_mismatch(
        file: ImportFile,
        line: Option<usize>,
        alias: Name,
        expected: LanguageVersion,
        found: String,
    ) -> ImportError {
        ImportError(ImportFailed::At {
            file,
            line,
            why: Box::new(ImportFault::VersionMismatch {
                alias,
                expected,
                found,
            }),
        })
    }

    /// Importing `alias` closes a cycle of libraries.
    #[must_use]
    pub fn cycle(file: ImportFile, line: Option<usize>, alias: Name) -> ImportError {
        ImportError(ImportFailed::At {
            file,
            line,
            why: Box::new(ImportFault::Cycle { alias }),
        })
    }

    /// Two libraries share one name or one library is imported under two names.
    #[must_use]
    pub fn clash(
        file: ImportFile,
        line: Option<usize>,
        alias: Name,
        path: PathBuf,
        held: Name,
        held_path: PathBuf,
    ) -> ImportError {
        ImportError(ImportFailed::At {
            file,
            line,
            why: Box::new(ImportFault::Clash {
                alias,
                path,
                held,
                held_path,
            }),
        })
    }

    /// The repository file at fault, when this error belongs to this design's own file.
    #[must_use]
    pub fn file(&self) -> Option<&RepoPath> {
        match &self.0 {
            ImportFailed::At { file, .. } => file.as_repo_path(),
            ImportFailed::Unreadable(why) => why.file(),
            ImportFailed::Io { .. } => None,
        }
    }

    /// The 1-based line at fault, when known.
    #[must_use]
    pub const fn line(&self) -> Option<usize> {
        match &self.0 {
            ImportFailed::At { line, .. } => *line,
            ImportFailed::Io { .. } | ImportFailed::Unreadable(_) => None,
        }
    }
}

impl fair_base::Fails for ImportError {
    fn failure(&self) -> Failure {
        match &self.0 {
            ImportFailed::At { .. } => Failure::INVALID,
            ImportFailed::Io { .. } => Failure::IO,
            ImportFailed::Unreadable(why) => why.failure(),
        }
    }
}

impl From<Unreadable> for ImportError {
    fn from(why: Unreadable) -> ImportError {
        ImportError(ImportFailed::Unreadable(why))
    }
}

fair_base::error!(ImportError(ImportFailed): crate::FindingCites {
    ImportFailed::At { file: ImportFile::Design(path), line: Some(line), why } => [
        cite(path), ":", text(line), ": ", source(why.as_ref()),
    ],
    ImportFailed::At { file: ImportFile::Design(path), line: None, why } => [
        cite(path), ": ", source(why.as_ref()),
    ],
    ImportFailed::At { file: ImportFile::Disk(path), line: Some(line), why } => [
        text(path.display()), ":", text(line), ": ", source(why.as_ref()),
    ],
    ImportFailed::At { file: ImportFile::Disk(path), line: None, why } => [
        text(path.display()), ": ", source(why.as_ref()),
    ],
    ImportFailed::Io { path, kind } => [text(path.display()), ": ", text(kind)],
    ImportFailed::Unreadable(why) => [source(why)],
});

fair_base::error!(ImportFault: crate::FindingCites {
    ImportFault::Unread { said } => [then(said)],
    ImportFault::NoImportName(why) => [source(why)],
    ImportFault::NotTable(alias) => [
        "import `", text(alias.as_str()), "` must be a table with `path` and `version`",
    ],
    ImportFault::UnknownKey { alias, key } => [
        "import `", text(alias.as_str()), "` has unknown key `", text(key),
        "` (expected `path` and `version`)",
    ],
    ImportFault::MissingKey { alias, key } => [
        "import `", text(alias.as_str()), "` is missing `", text(key), "`",
    ],
    ImportFault::NotString { alias, key } => [
        "import `", text(alias.as_str()), "`: `", text(key), "` must be a string",
    ],
    ImportFault::EmptyPath(alias) => [
        "import `", text(alias.as_str()), "` has an empty path",
    ],
    ImportFault::NoImportVersion { alias, why } => [
        "import `", text(alias.as_str()), "`: ", source(why),
    ],
    ImportFault::VersionMismatch { alias, expected, found } => [
        "import `", text(alias.as_str()), "` expects `# fair ", text(expected),
        "`, but its project.fair declares ", text(found),
    ],
    ImportFault::Cycle { alias } => [
        "import `", text(alias.as_str()), "` closes a cycle: its project imports the one that imports it",
    ],
    ImportFault::Clash { alias, path, held, held_path } => [
        "import `", text(alias.as_str()), "` is `", text(path.display()), "`, and import `",
        text(held.as_str()), "` is `", text(held_path.display()),
        "`: a project has one name in every design that imports it here",
    ],
});
