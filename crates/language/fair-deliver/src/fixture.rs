//! The language's own test kinds, which its cases and tests load over with
//! no target: a `crate` and a `workspace` that groups it, which ship
//! folders, and a `page`, which ships one file. Each target declares its
//! own kinds, and no shipped crate reads these.

use std::sync::{Arc, OnceLock};

use fair_base::{Codes, FolderPath, Name};
use fair_interp::interp::interpreted::Interpreted;
use fair_sema::model::Modelled;
use fair_std::{DeliverModule, Std};
use fair_syntax::{FileIds, Language, Parsed};

use crate::{
    CodeFolder, Covering, Error, Extension, FieldType, Grouping, HeadedFile, KindDecl, KindField,
    KindName, Kinds, LayerName, PlainFolder,
};

/// The codes the test kinds' crate states.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Codes)]
#[codes(word = "code")]
pub(crate) enum CrateCode {
    /// A crate whose folder holds files and no manifest of its language, or whose manifest does not read.
    #[codes(code = "manifest", severity = Warning)]
    Manifest,
    /// A registry dependency of a crate's manifest that the design's imports do not name.
    #[codes(code = "dependency", severity = Warning)]
    Dependency,
}

/// A crate's one field of its own: only ties read it.
pub static TIES_ONLY: KindField = KindField {
    name: fair_base::fixed!(Name, "ties_only"),
    ty: FieldType::bool(false),
    about: "only ties read the crate, so no layer writes there",
};

/// A page's one field of its own: the codes of findings it states.
pub static FINDINGS: KindField = KindField {
    name: fair_base::fixed!(Name, "findings"),
    ty: FieldType::checks(),
    about: "the check kinds and codes whose findings the page states",
};

/// The test kinds' crate: a Rust package, carried from the parts its scope covers.
pub static CRATE: KindDecl<CodeFolder, Covering> = KindDecl {
    name: fair_base::fixed!(KindName, "crate"),
    about: "a Rust crate: the package at its path, carried from the design parts it covers",
    fields: &[&TIES_ONLY],
    scope: Covering,
    form: CodeFolder,
    codes: CrateCode::DECLARED,
};

/// The test kinds' workspace: a Cargo workspace whose members are the crates its folders hold.
pub static WORKSPACE: KindDecl<PlainFolder, Grouping> = KindDecl {
    name: fair_base::fixed!(KindName, "workspace"),
    about: "a Cargo workspace: its manifest at its path, whose members are the crates its folders hold",
    fields: &[],
    scope: Grouping { of: &CRATE },
    form: PlainFolder,
    codes: &[],
};

/// The test kinds' page: a Markdown page written from the parts it covers.
pub static PAGE: KindDecl<HeadedFile, Covering> = KindDecl {
    name: fair_base::fixed!(KindName, "page"),
    about: "a Markdown page at its path, written from the parts of the design it covers",
    fields: &[&FINDINGS],
    scope: Covering,
    form: HeadedFile {
        extensions: &[fair_base::fixed!(Extension, "md")],
    },
    codes: &[],
};

/// The crate's layers, in the order they run.
const CRATE_LAYERS: &[LayerName] = &[
    fair_base::fixed!(LayerName, "module_map"),
    fair_base::fixed!(LayerName, "skeleton"),
    fair_base::fixed!(LayerName, "bodies"),
    fair_base::fixed!(LayerName, "ties"),
];

/// The page's layers, in the order they run.
const PAGE_LAYERS: &[LayerName] = &[fair_base::fixed!(LayerName, "document")];

/// The three kinds, each with its layers, as the language is loaded over them in its cases and tests.
///
/// # Errors
/// A kind does not read, or two share a name, a layer or a code.
pub fn kinds() -> Result<Kinds, Error> {
    Kinds::new(vec![
        (&CRATE, CRATE_LAYERS.to_vec()),
        (&WORKSPACE, Vec::new()),
        (&PAGE, PAGE_LAYERS.to_vec()),
    ])
}

/// The `deliver` module over the three kinds, as std is read with it in the
/// language's tests.
///
/// # Errors
/// The kinds do not read ([`kinds`]).
pub fn module() -> Result<DeliverModule, Error> {
    Ok(crate::deliver_module(&kinds()?))
}

/// The language every test reads by, and std as it ships over the language's
/// test kinds, read once.
fn loaded() -> &'static (Arc<Language>, Std) {
    static STD: OnceLock<(Arc<Language>, Std)> = OnceLock::new();
    STD.get_or_init(|| {
        let language = Arc::new(Language::new());
        let Ok(deliver) = module() else {
            panic!("the test kinds read");
        };
        let std = match Std::read(&language, deliver) {
            Ok(std) => std,
            Err(err) => panic!("std reads: {err:?}"),
        };
        (language, std)
    })
}

/// The language every test reads by.
#[must_use]
pub fn language() -> &'static Arc<Language> {
    &loaded().0
}

/// Std as it ships over the language's test kinds, read once.
#[must_use]
pub fn std() -> &'static Std {
    &loaded().1
}

/// A test design read over [`std`], with its bare interpretation and the
/// ids table mapping each file path to its `FileId`.
#[derive(Debug)]
pub struct FixtureDesign {
    /// The design modelled over std and interpreted with std's natives.
    pub interpreted: Interpreted,
    /// The file ids minted for each written path.
    pub ids: FileIds<String>,
}

impl FixtureDesign {
    /// The design's finished model.
    #[must_use]
    pub fn model(&self) -> &Arc<Modelled> {
        self.interpreted.model()
    }
}

/// Reads `files`, each a path under the top folder and its `.fair` text, over
/// [`std`].
///
/// # Panics
/// A file's folder prefix is not a valid [`FolderPath`].
#[must_use]
pub fn design<'t>(files: &[(&str, &'t str)]) -> FixtureDesign {
    let mut ids = FileIds::design();
    let file = |(path, text): &(&str, &'t str)| {
        let folder = path.rsplit_once('/').map_or("", |(folder, _)| folder);
        let Ok(folder) = folder.parse::<FolderPath>() else {
            panic!("a folder path: {folder}");
        };
        ((*path).to_owned(), folder, *text)
    };
    let parsed = Parsed::read(
        language(),
        FolderPath::top().name(),
        &mut ids,
        files.iter().map(file),
    );
    let designed = std().design(&[], parsed);
    FixtureDesign {
        interpreted: designed.interpreted,
        ids,
    }
}
