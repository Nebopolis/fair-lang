//! Std's texts as std's reader lays them out, why std is not the std the
//! checker is built for, and the modules of std that names' resolver places
//! around every file.

use std::collections::BTreeMap;
use std::sync::Arc;

use fair_base::{FolderPath, Name};
use fair_lang_base::{Diag, Diagnosed, Diags, Reported};

use crate::language::{Discharge, LANGUAGE, NodeKind, OwnEnum as _, ProcessEvent};
use crate::symbols::{Group as _, ModuleId, Sym, SymbolKind, Symbols};

/// The module of std whose names every file sees with no `use`.
const CORE: &str = "core";
/// The namespace under which built-in `fair-extra` world models are mounted (`extra.*`).
pub const EXTRA: &str = "extra";

/// Std's texts as std's reader lays them out: each module's text, the
/// one module a design's files see by its bare name, any optional
/// `extra.*` third-party world-model modules, and each imported project.
#[derive(Clone, Debug)]
pub struct StdFiles {
    files: BTreeMap<Name, Arc<str>>,
    extra: BTreeMap<Name, Arc<str>>,
    imported: BTreeMap<Name, ImportedProject>,
    pub(crate) bare: Name,
}

/// Another project's `.fair` files, mounted as they stand under `extra.NAME`:
/// each folder keeps its path, its files name each other's folders from the
/// project's own top, and only its `pub` nodes are seen from outside a folder.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ImportedProject {
    /// The name it is mounted under.
    pub name: Name,
    /// Each file's folder from the project's top, and its text.
    pub files: Vec<(FolderPath, Arc<str>)>,
}

impl StdFiles {
    /// Std's files so far: the language's own module `std.language`
    /// (`language.fair`), written from the built-in enums by
    /// `OwnEnum::declaration`, whose module `bare` a design's files see by
    /// its bare name (today `deliver`). The resolver makes the language's
    /// scope the outermost one, around `core`'s, for std's files and every
    /// design's, so every file sees `node_kind`, `discharge` and
    /// `process_event` unqualified, as it sees `std.core`'s names. Std's
    /// read fails with `StdError::NoModule` when no module's text has the
    /// name `bare`.
    #[must_use]
    pub fn new(bare: Name) -> StdFiles {
        let text = [
            NodeKind::declaration(),
            Discharge::declaration(),
            ProcessEvent::declaration(),
        ]
        .concat();
        let mut files = BTreeMap::new();
        files.insert(
            fair_base::fixed!(Name, LANGUAGE),
            format!("# fair\n{text}").into(),
        );
        StdFiles {
            files,
            extra: BTreeMap::new(),
            imported: BTreeMap::new(),
            bare,
        }
    }

    /// Adds std's module `std.NAME`, one file of `text`, beside those added.
    ///
    /// # Errors
    /// [`StdError::DuplicateModule`] where std already holds a module named `name`.
    pub fn module(&mut self, name: Name, text: impl Into<Arc<str>>) -> Result<&mut Self, StdError> {
        if self.files.contains_key(&name) {
            return Err(StdError::DuplicateModule(name));
        }
        self.files.insert(name, text.into());
        Ok(self)
    }

    /// Adds an extra world-model module `extra.NAME`, one file of `text`.
    ///
    /// # Errors
    /// [`StdError::DuplicateModule`] where extra already holds a module named `name`.
    pub fn extra_module(
        &mut self,
        name: Name,
        text: impl Into<Arc<str>>,
    ) -> Result<&mut Self, StdError> {
        if self.extra.contains_key(&name) {
            return Err(StdError::DuplicateModule(name));
        }
        self.extra.insert(name, text.into());
        Ok(self)
    }

    /// Mounts `project` under `extra.NAME`.
    ///
    /// # Errors
    /// [`StdError::DuplicateModule`] where extra already holds a module or a project of its name.
    pub fn import(&mut self, project: ImportedProject) -> Result<&mut Self, StdError> {
        if self.extra.contains_key(&project.name) || self.imported.contains_key(&project.name) {
            return Err(StdError::DuplicateModule(project.name));
        }
        self.imported.insert(project.name.clone(), project);
        Ok(self)
    }

    /// Each file of each imported project, by its folder from std's top and its text.
    pub fn imported_texts(&self) -> impl Iterator<Item = (FolderPath, &str)> {
        self.imported.values().flat_map(|project| {
            project.files.iter().map(|(folder, text)| {
                let steps = [fair_base::fixed!(Name, EXTRA), project.name.clone()];
                let steps = steps.into_iter().chain(folder.names().iter().cloned());
                (FolderPath::of(steps), &**text)
            })
        })
    }

    /// The top folder, from std's, of the imported project that holds `folder`.
    pub(crate) fn project_of(&self, folder: &FolderPath) -> Option<FolderPath> {
        let [extra, name, ..] = folder.names() else {
            return None;
        };
        (extra.as_str() == EXTRA && self.imported.contains_key(name))
            .then(|| FolderPath::of([extra.clone(), name.clone()]))
    }

    /// Each extra module, by its name and its text, in name order.
    pub fn extra_texts(&self) -> impl Iterator<Item = (&Name, &str)> {
        self.extra.iter().map(|(name, text)| (name, &**text))
    }

    /// Each file, by its module's name and its text, in the order std is
    /// read: the language's own module first, then the others in name order,
    /// then the bare one.
    pub fn texts(&self) -> impl Iterator<Item = (&Name, &str)> {
        let own = fair_base::fixed!(Name, LANGUAGE);
        let language = self.files.get_key_value(&own);
        let rest = (self.files.iter())
            .filter(|(name, _)| name.as_str() != LANGUAGE && **name != self.bare);
        let bare = self
            .files
            .get_key_value(&self.bare)
            .filter(|(name, _)| name.as_str() != LANGUAGE);
        (language.into_iter().chain(rest).chain(bare)).map(|(name, text)| (name, &**text))
    }

    /// Each module by its name and text: every module but the bare one in
    /// name order, the language's own among them, then the bare one.
    pub fn in_name_order(&self) -> impl Iterator<Item = (&Name, &str)> {
        let rest = self.files.iter().filter(|(name, _)| **name != self.bare);
        let bare = self.files.get_key_value(&self.bare);
        rest.chain(bare).map(|(name, text)| (name, &**text))
    }
}

/// Why std is not the std the checker is built for.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum StdError {
    /// std has no module of this name.
    NoModule(Name),
    /// std adds a module of this name more than once.
    DuplicateModule(Name),
    /// std carries no `given` of this word, which the checker reads.
    Missing {
        /// The role's word.
        word: &'static str,
        /// What the declaration is to be.
        wants: SymbolKind,
    },
    /// An enum of std lacks a variant the checker reads.
    MissingVariant {
        /// The enum's word.
        of: &'static str,
        /// The missing variant's word.
        variant: &'static str,
    },
    /// An enum of std has a variant the checker has no case for.
    Extra {
        /// The enum's word.
        of: &'static str,
        /// The variant.
        variant: Name,
    },
    /// A module of std has the name of a declaration of `std.core` or of
    /// `std.language`, so a file that imports the module whole would lose
    /// the declaration.
    Shadows {
        /// The module.
        module: Name,
        /// The declaration, by its name.
        declaration: Name,
        /// The module of std it is declared in.
        hidden: Name,
    },
    /// The `given` marks of std's declarations have these faults.
    Marks(Vec<Reported>),
    /// std's declarations and their signatures hold these errors, each
    /// with the module it is in.
    Faults(Vec<(FolderPath, Diag)>),
}

// Why std is not the std the checker is built for.
fair_base::error!(StdError: fair_base::Cited {
    StdError::NoModule(module) => ["std has no module `", text(module.as_str()), "`"],
    StdError::DuplicateModule(module) => ["std adds module `", text(module.as_str()), "` twice"],
    StdError::Missing { word, wants } => [
        "std marks no ", text(wants.text()), " `given ", text(word), "`",
    ],
    StdError::MissingVariant { of, variant } => [
        "`", text(of), "` lacks the variant `", text(variant), "`",
    ],
    StdError::Extra { of, variant } => [
        "`", text(of), "` has the variant `", text(variant.as_str()), "`, which the checker does not know",
    ],
    StdError::Shadows { module, declaration, hidden } => [
        "the module `std.", text(module.as_str()), "` has the name of `std.", text(hidden.as_str()), ".",
        text(declaration.as_str()), "`, which every file sees",
    ],
    StdError::Marks(faults) => [
        "std's marks have errors",
        each(Diags::of(faults), "", |diag| [
            "\n", text(diag.code()), ": ", then(diag.what()),
        ]),
    ],
    StdError::Faults(faults) => [
        "std or an imported project has errors",
        each(faults, "", |(module, diag)| [
            "\nstd.", text(module.shown()), ": ", text(diag.code()), ": ",
            then(diag.what()),
        ]),
    ],
});

/// The modules of std names' resolver places around every file, found once
/// while std is read and held by std's `DeclaredFiles`; a design's names
/// read std's through its ground. Which module is bare has one answer, never
/// an `Option`.
#[derive(Clone, Copy, Debug, Diagnosed)]
pub(crate) struct StdModules {
    /// std itself, which `use std.m` reads a module of.
    pub(crate) std: ModuleId,
    /// `std.core`, whose names every file sees.
    pub(crate) core: ModuleId,
    /// `std.language`, the language's own enums, whose names every file sees.
    pub(crate) language: ModuleId,
    /// The module a design's files see by its bare name.
    pub(crate) bare: ModuleId,
    /// Optional `extra` namespace holding built-in third-party world models (`use extra.m`).
    pub(crate) extra: Option<ModuleId>,
}

impl StdModules {
    /// The modules of `std`, found among `symbols` before any line of std is
    /// declared: the folder `std` is, `std.core`, `std.language`, the
    /// module named `bare`, and optionally `extra`.
    ///
    /// # Errors
    /// std has none of the required modules.
    pub(crate) fn find(
        symbols: &Symbols,
        std: ModuleId,
        bare: &Name,
    ) -> Result<StdModules, StdError> {
        let under = |name: &str| module(symbols, std.symbol(), name);
        let core = under(CORE).ok_or(StdError::NoModule(fair_base::fixed!(Name, CORE)))?;
        let language =
            under(LANGUAGE).ok_or(StdError::NoModule(fair_base::fixed!(Name, LANGUAGE)))?;
        let bare = under(bare.as_str()).ok_or_else(|| StdError::NoModule(bare.clone()))?;
        let extra = under(EXTRA);
        Ok(StdModules {
            std,
            core,
            language,
            bare,
            extra,
        })
    }
}

/// The module of std named `name`, where std has one.
fn module(symbols: &Symbols, std: Sym, name: &str) -> Option<ModuleId> {
    let found = symbols.child(std, &name.parse::<Name>().ok()?)?;
    ModuleId::of(found)
}
