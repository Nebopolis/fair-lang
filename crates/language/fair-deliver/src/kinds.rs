//! The kinds the targets in use declare: each read once, the set checked
//! for names and layers two kinds share, the record each writes into the
//! `deliver` module, and one record per kind.

use std::fmt;

use fair_base::{DeclaredCode, DesignHome, FolderPath, Name, RepoDir, RepoPath};
use fair_names::language::OwnEnum as _;
use fair_names::marks::{Role as _, Words};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Declared, kind};
use fair_std::DeliverModule;
use fair_syntax::{MadeLine, MadeValue};

use crate::error::Failed;
use crate::fields::DeliverRole;
use crate::scope::{ReadDeliverable, UnreadDeliverable, deliverable_path};
use crate::{DeliverReach, Error, Extension, FieldType, FieldValue, KindName, LayerName};

/// The seals of the forms, the scope rules and a declaration, with what a deliverable ships and what its scope holds.
#[expect(
    unnameable_types,
    reason = "the seal of the forms, the scope rules and a declaration, with the values they read"
)]
pub(crate) mod sealed;

pub(crate) use sealed::{CoverOn, Scope, Ships, StatedScope};

/// A field a kind declares beyond those its scope rule's record gives: its name, its type, and what it states.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct KindField {
    /// Its name, as the design writes it.
    pub name: Name,
    /// Its type.
    pub ty: FieldType,
    /// What it states, the clarify of the field in the kind's record.
    pub about: &'static str,
}

/// What a kind's deliverables ship and what ties do with them, the type its declaration carries: [`CodeFolder`], [`PlainFolder`] or [`HeadedFile`]. Each form reads a deliverable's path by itself, once, and gives what a deliverable ships only by it ([`crate::Deliverables::shipping`]).
///
/// No form is another crate's:
///
/// ```compile_fail,E0277
/// #[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// struct Forged;
/// impl fair_deliver::Form for Forged {
///     type Ships = fair_base::RepoDir;
/// }
/// ```
pub trait Form: sealed::Shipper + Copy + fmt::Debug + Eq + Send + Sync + 'static {
    /// What a deliverable of the form ships: a folder, [`RepoDir`], or one file, [`RepoPath`].
    type Ships: Clone + fmt::Debug + Eq + Send + Sync + 'static;
}

/// A folder whose files ties read as code, as a crate's: a place in it is a file's path under the folder.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CodeFolder;

/// A folder ties name nothing of, as a workspace's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlainFolder;

/// One file whose name ends in `.EXT`, for one of its extensions, matched without case, and whose sections ties place nodes in by their headings, as a page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeadedFile {
    /// The extensions its file's name may end in.
    pub extensions: &'static [Extension],
}

/// What a [`HeadedTarget`] deliverable ships: either one headed file (such as `README.md`)
/// or a folder of headed files (such as `docs/`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HeadedPath {
    /// A single headed file.
    File(RepoPath),
    /// A folder of headed files.
    Folder(RepoDir),
}

impl HeadedPath {
    /// Returns the file path when this target ships a single file.
    #[must_use]
    pub const fn as_file(&self) -> Option<&RepoPath> {
        match self {
            HeadedPath::File(file) => Some(file),
            HeadedPath::Folder(_) => None,
        }
    }

    /// Returns the folder path when this target ships a directory of files.
    #[must_use]
    pub const fn as_folder(&self) -> Option<&RepoDir> {
        match self {
            HeadedPath::File(_) => None,
            HeadedPath::Folder(dir) => Some(dir),
        }
    }
}

/// Either one headed file ending in one of `extensions` (matched without case) or a folder of
/// headed files whose sections ties place nodes in by their headings.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HeadedTarget {
    /// The extensions a single-file path may end in.
    pub extensions: &'static [Extension],
}

impl Form for CodeFolder {
    type Ships = RepoDir;
}

impl Form for PlainFolder {
    type Ships = RepoDir;
}

impl Form for HeadedFile {
    type Ships = RepoPath;
}

impl Form for HeadedTarget {
    type Ships = HeadedPath;
}

/// How a kind's deliverables take the design, the type its declaration carries: [`Grouping`] or [`Covering`]. Each marker pairs with a [`fair_std::ScopeRule`] case.
pub trait Rule: sealed::Scoping + Copy + fmt::Debug + Eq + Send + Sync + 'static {}

/// The type-level marker for [`fair_std::ScopeRule::Grouping`], naming the
/// code-folder kind `of` whose deliverables are its members.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Grouping {
    /// The declaration of the kind it groups.
    pub of: &'static KindDecl<CodeFolder, Covering>,
}

/// The type-level marker for [`fair_std::ScopeRule::Covering`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Covering;

impl Rule for Grouping {}

impl Rule for Covering {}

/// A kind of deliverable as its target declares it for the language: its name, what it is, its own fields, its scope rule, what it ships and what ties do with it, and the codes of the findings its layers state. Its form `F` and its scope rule `R` are types, so what a layer of it is handed is typed by them ([`crate::DeliverableOf`]).
#[derive(Debug, PartialEq, Eq)]
pub struct KindDecl<F: Form, R: Rule> {
    /// Its name, a plain lowercase word, as `deliver.code` writes it: [`KindName::fixed`] in a declaration's initializer fails to compile on a word that is not plain.
    pub name: KindName,
    /// What a deliverable of it is, the clarify of its record.
    pub about: &'static str,
    /// Its own fields.
    pub fields: &'static [&'static KindField],
    /// How its deliverables take the design.
    pub scope: R,
    /// What its deliverables ship and what ties do with them, which the language checks once as it reads each path.
    pub form: F,
    /// The codes of the findings its layers state, which an `accept` reads beside the table's.
    pub codes: &'static [&'static DeclaredCode],
}

/// A kind's declaration with its form and scope rule hidden, as [`Kinds::new`] reads every kind in one list. Implemented for every [`KindDecl`] and no other type.
pub trait AnyDecl: sealed::Declaration + fmt::Debug + Send + Sync + 'static {}

impl<F: Form, R: Rule> AnyDecl for KindDecl<F, R> {}

/// A kind's declaration as a deliverable keeps the one it was read by, so it pairs with a declaration by type: one declaration equals only itself.
#[derive(Clone, Copy, Debug)]
pub(crate) struct DeclRef(&'static dyn AnyDecl);

impl DeclRef {
    /// Whether it is `decl`.
    pub(crate) fn is<F: Form, R: Rule>(self, decl: &KindDecl<F, R>) -> bool {
        self.0.same(decl)
    }

    /// What a path of its form names, as a finding words it.
    pub(crate) fn names(self) -> impl fmt::Display + use<> {
        fmt::from_fn(move |f| self.0.names(f))
    }
}

/// Two are equal where both are one declaration, as [`DeclRef::is`] reads it.
impl PartialEq for DeclRef {
    fn eq(&self, other: &DeclRef) -> bool {
        self.0.same(other.0.any())
    }
}

impl Eq for DeclRef {}

/// A kind as the language takes it: its declaration, its name and its fields' names read once, and the names of its layers in order, which a hold's `on` names. Only [`Kinds::new`] makes one, so every kind is read once, in a checked set.
///
/// No caller reads a declaration on its own:
///
/// ```compile_fail,E0624
/// fn read(decl: &'static dyn fair_deliver::AnyDecl) {
///     let _ = fair_deliver::Kind::new(decl, Vec::new());
/// }
/// ```
#[derive(Clone, Debug)]
pub struct Kind {
    name: KindName,
    decl: DeclRef,
    layers: Vec<LayerName>,
}

impl Kind {
    /// The kind `decl` declares, whose layers are named `layers` in order.
    ///
    /// # Errors
    /// A field is declared twice. A field that takes a name its scope rule's
    /// record gives, which `fair-std` holds, fails std's load as a field twice.
    fn new(decl: &'static dyn AnyDecl, layers: Vec<LayerName>) -> Result<Kind, Error> {
        let name = decl.name().clone();
        let fields = decl.fields();
        for (at, field) in fields.iter().enumerate() {
            if fields[..at].iter().any(|had| had.name == field.name) {
                return Err(Error(Failed::FieldTwice {
                    kind: name,
                    field: field.name.clone(),
                }));
            }
        }
        Ok(Kind {
            name,
            decl: DeclRef(decl),
            layers,
        })
    }

    /// Whether `decl` is its declaration.
    pub(crate) fn is<F: Form, R: Rule>(&self, decl: &KindDecl<F, R>) -> bool {
        self.decl.is(decl)
    }

    /// Its declaration, which each deliverable of it keeps.
    pub(crate) const fn decl(&self) -> DeclRef {
        self.decl
    }

    /// Its own fields.
    #[must_use]
    pub(crate) fn fields(&self) -> &'static [&'static KindField] {
        self.decl.0.fields()
    }

    /// Its name.
    #[must_use]
    pub fn name(&self) -> &KindName {
        &self.name
    }

    /// Whether a deliverable of it may be a named value that names what it covers, as only a covering kind's may.
    #[must_use]
    pub fn named(&self) -> bool {
        self.decl.0.named()
    }

    /// What a deliverable of it ships whose path, from the folder of the design at `home`, is `written`, read by its form; none where the path climbs out of the repository or is not of the form.
    pub(crate) fn ships(&self, written: &str, home: &DesignHome) -> Option<Ships> {
        self.decl.0.ships(written, home.dir())
    }

    /// What the record value `value` states of a deliverable's scope, declared on `folder`, read by its scope rule.
    pub(crate) fn stated(
        &self,
        value: &ReadDeliverable<'_>,
        folder: FolderPath,
    ) -> Result<StatedScope, UnreadDeliverable> {
        self.decl.0.stated(value, folder)
    }

    /// Writes its record into `module`, by its scope rule, with each of its
    /// own fields.
    fn write(&self, module: &mut DeliverModule) {
        let mut record = self.decl.0.open(module);
        for field in self.fields() {
            field.ty.declare(&mut record, &field.name, field.about);
        }
    }

    /// The attribute `deliver.KIND` of a folder, with `items`.
    fn line(&self, items: Vec<(Name, MadeValue)>) -> MadeLine {
        MadeLine::attribute(DeliverModule::attribute(self.name.name()), items)
    }
}

/// A kind of a checked set as its declaration's type gives it, which only [`Kinds::declared`] finds: what a tool writes a line of the kind by.
#[derive(Clone, Copy, Debug)]
pub struct KindOf<'k, F: Form, R: Rule> {
    kind: &'k Kind,
    decl: &'static KindDecl<F, R>,
}

impl<F: Form, R: Rule> KindOf<'_, F, R> {
    /// Its declaration.
    #[must_use]
    pub fn decl(&self) -> &'static KindDecl<F, R> {
        self.decl
    }
}

impl KindOf<'_, CodeFolder, Covering> {
    /// The line that declares a deliverable of it on the folder `folder` in
    /// the design at `home`: `via deliver.KIND { path = "../PATH", FIELD =
    /// VALUE }`, with each of its own fields `values` gives.
    #[must_use]
    pub fn line(
        &self,
        home: &DesignHome,
        folder: &RepoDir,
        values: &[(&KindField, FieldValue)],
    ) -> MadeLine {
        let mut items = vec![path_item(home, folder)];
        for field in self.kind.fields() {
            if let Some((_, value)) = values.iter().find(|(of, _)| of == field) {
                items.push((field.name.clone(), value.made()));
            }
        }
        self.kind.line(items)
    }
}

impl KindOf<'_, PlainFolder, Grouping> {
    /// The line that declares a deliverable of it on the folder `folder` in
    /// the design at `home`: `via deliver.KIND { path = "../PATH", public =
    /// { .. } }`, naming the members of `public` that a folder outside it may
    /// import.
    #[must_use]
    pub fn line(&self, home: &DesignHome, folder: &RepoDir, public: Vec<Name>) -> MadeLine {
        self.kind.line(vec![
            path_item(home, folder),
            (fair_base::fixed!(Name, "public"), MadeValue::names(public)),
        ])
    }
}

/// The `path` item of a deliverable of the repository folder `dir`, of the design at `home`.
fn path_item(home: &DesignHome, dir: &RepoDir) -> (Name, MadeValue) {
    (
        fair_base::fixed!(Name, "path"),
        MadeValue::text(&deliverable_path(home, dir)),
    )
}

/// The kinds of the targets the language is loaded over, checked once: no two share a name or a layer's name, and each grouping kind's set holds the kind it groups. It writes each kind's record into the `deliver` module std is read with, which spreads its scope rule's record, adds its fields, and is an attribute of a folder. A checked set always writes a module that reads, so std's read with it fails for no cause of the set's.
#[derive(Clone, Debug)]
pub struct Kinds {
    kinds: Vec<Kind>,
}

impl Kinds {
    /// The kinds `declared` declare, in order, each with its layers' names in the order they run: the one read of a kind's declaration.
    ///
    /// # Errors
    /// A kind does not read ([`Kind::new`]), two kinds share a name or a layer's name, or the set does not hold the kind a grouping kind groups.
    pub fn new(declared: Vec<(&'static dyn AnyDecl, Vec<LayerName>)>) -> Result<Kinds, Error> {
        let kinds: Vec<Kind> = (declared.into_iter())
            .map(|(decl, layers)| Kind::new(decl, layers))
            .collect::<Result<_, _>>()?;
        for (at, kind) in kinds.iter().enumerate() {
            let before = &kinds[..at];
            if before.iter().any(|other| other.name == kind.name) {
                return Err(Error(Failed::TwoKinds(kind.name.clone())));
            }
            let mut taken: Vec<&LayerName> =
                before.iter().flat_map(|other| &other.layers).collect();
            for layer in &kind.layers {
                if taken.contains(&layer) {
                    return Err(Error(Failed::TwoLayers(layer.clone())));
                }
                taken.push(layer);
            }
        }
        for kind in &kinds {
            if let Some(of) = kind.decl.0.groups()
                && !kinds.iter().any(|other| other.is(of))
            {
                return Err(Error(Failed::Groups {
                    kind: kind.name.clone(),
                    of: of.name.clone(),
                }));
            }
        }
        Ok(Kinds { kinds })
    }

    /// Each kind, in order.
    pub fn iter(&self) -> impl Iterator<Item = &Kind> {
        self.kinds.iter()
    }

    /// Whether a registered kind has the given name.
    #[must_use]
    pub fn has_name(&self, name: &Name) -> bool {
        self.kinds.iter().any(|kind| kind.name.name() == name)
    }

    /// The kind `decl` declares, typed by its declaration; none where the set does not hold it.
    #[must_use]
    pub fn declared<F: Form, R: Rule>(
        &self,
        decl: &'static KindDecl<F, R>,
    ) -> Option<KindOf<'_, F, R>> {
        let kind = self.kinds.iter().find(|kind| kind.is(decl))?;
        Some(KindOf { kind, decl })
    }

    /// The layer `name` names among the kinds' layers.
    #[must_use]
    pub fn layer(&self, name: &Name) -> Option<&LayerName> {
        let mut layers = self.kinds.iter().flat_map(|kind| &kind.layers);
        layers.find(|layer| layer.name() == name)
    }

    /// The finding codes the kinds declare, kind by kind, each kind's as it
    /// declares them, so a word two kinds declare is found where the
    /// language is loaded.
    #[must_use]
    pub fn codes(&self) -> Vec<&'static [&'static DeclaredCode]> {
        let codes = self.kinds.iter().map(|kind| kind.decl.0.codes());
        codes.filter(|codes| !codes.is_empty()).collect()
    }
}

/// The record of `kind` in `model`'s `deliver` module, written by [`deliver_module`].
#[must_use]
pub fn kind_record<'m>(kind: &Kind, model: &'m Modelled) -> Option<Declared<'m, kind::Record>> {
    model
        .bare_module()
        .member(kind.name.name())
        .and_then(Declared::as_kind::<kind::Record>)
}

/// The `deliver` module over `kinds`: the module's own enum, then each
/// kind's record in order, which std is read with.
#[must_use]
pub fn deliver_module(kinds: &Kinds) -> DeliverModule {
    deliver_module_with_unregistered(kinds, &[])
}

/// The `deliver` module over `kinds`, plus open placeholder records for any
/// `unregistered` deliverable kinds allowed in standalone checking mode.
#[must_use]
pub fn deliver_module_with_unregistered(kinds: &Kinds, unregistered: &[Name]) -> DeliverModule {
    DeliverModule::build::<DeliverReach>(|module| {
        for kind in &kinds.kinds {
            kind.write(module);
        }
        for kind in unregistered {
            module.unregistered(kind);
        }
    })
}

/// The words of the `deliver` module's own vocabularies, for the load's mark
/// check: its fields and its enum. Its given functions are std's natives'.
#[must_use]
pub const fn words() -> &'static [Words] {
    &[DeliverRole::WORDS, DeliverReach::WORDS]
}
