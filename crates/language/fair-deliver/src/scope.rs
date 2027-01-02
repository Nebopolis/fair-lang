//! The one scope rule: a deliverable on a folder covers that folder and each
//! folder under it, less a folder that declares a deliverable of the same
//! kind; a covering kind's named value covers what it names. A grouping
//! deliverable's members are the deliverables of the kind it groups that
//! its folders hold. Two deliverables whose kinds write a place the same way
//! are not declared on one folder, so a folder and a form that writes
//! places name one deliverable at most. A named value is declared on no
//! folder: it is named by its own key, so a folder may hold any number of
//! them.
//!
//! A check belongs to the nearest deliverable whose scope holds its folder.
//! Among the deliverables declared on that one folder, it belongs to a code
//! package first, else a grouping deliverable, else another covering
//! deliverable: a package's check before its workspace's, and a workspace's
//! before a page's. The group, member and public-member queries read the
//! scopes resolved here.

use fair_names::codes::CheckCode;
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use fair_base::{
    Cited, CitedText, DesignHome, FolderPath, KeptFolder, Located, Name, NodeKey, PartKey,
    PathRefused, Refusing, RepoDir, RepoEntry, RepoPath, Word as _,
};
use fair_interp::library::Folders;
use fair_lang_base::{Diags, Reported};
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::value::{ModelPartial, ModelValue};
use fair_syntax::NodeRef;

use crate::check::ReservedCheck;
use crate::kinds::sealed::{CoveringScope, GroupingScope, Scoping as _};
use crate::kinds::{CoverOn, DeclRef, Scope, Ships, StatedScope};
use crate::{
    CheckName, CodeFolder, Covering, DeclaredCheck, DeliverReach, DeliverReads, FieldValue, Form,
    Grouping, HeadedFile, HeadedPath, HeadedTarget, Kind, KindDecl, KindField, KindName,
    PlainFolder, Rule, WrittenCheck,
};

/// A covering deliverable, as [`DeliverableOf::covered`] gives it: the
/// folder that declares it with its scope, so a view of its sections
/// reads the parts it covers by type.
#[derive(Clone, Copy, Debug)]
pub struct Covered<'d> {
    folder: &'d FolderPath,
    covering: &'d CoveringScope,
}

impl<'d> Covered<'d> {
    /// Whether this deliverable's reader sees a node in `folder` whose top-level declaration has export flag `exported`.
    #[must_use]
    pub fn sees(&self, folder: &FolderPath, exported: bool) -> bool {
        match self.covering.reach {
            DeliverReach::Internals => true,
            DeliverReach::Public => folder == self.folder || exported,
        }
    }

    /// The parts this deliverable covers.
    #[must_use]
    pub const fn parts(&self) -> &'d BTreeSet<PartKey> {
        &self.covering.parts
    }

    /// Whether this deliverable's reader is shown a provisional mark: a reader
    /// of public exports sees only holes, and a reader of internals sees all.
    #[must_use]
    pub const fn shows_provisional(&self, is_hole: bool) -> bool {
        match self.covering.reach {
            DeliverReach::Internals => true,
            DeliverReach::Public => is_hole,
        }
    }
}

/// A deliverable a design declares: its key, its kind and the declaration it was read by, the folder that declares it, where what it ships lies, its scope resolved, its own fields' values, and where the line that declares it is written. What it ships and its scope are read only by its kind's declaration ([`Deliverables::of`]) or its form ([`Deliverables::shipping`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Deliverable {
    /// Its key: the id in the ids table of the line that declares it, its `via` line on a folder or its named value. The ties, the carry record, the layers' state, a plan's stages and a code selector each key the deliverable by it, so each follows a rename or a move of its folder.
    pub key: NodeKey,
    /// Its kind.
    pub kind: KindName,
    /// The folder that declares it: the folder it is an attribute of, or the folder of its named value's file.
    pub folder: FolderPath,
    /// Where the line that declares it is written.
    pub at: Located,
    decl: DeclRef,
    ships: Ships,
    scope: Scope,
    fields: BTreeMap<Name, FieldValue>,
}

impl Deliverable {
    /// Whether its scope holds the design folder `folder`.
    #[must_use]
    pub fn holds(&self, folder: &FolderPath) -> bool {
        self.scope.holds(folder)
    }

    /// The truth its field `field` holds, else the default the field declares, as for a field of another kind: the one read of a deliverable's field.
    #[must_use]
    pub fn truth(&self, field: &KindField) -> bool {
        field.ty.truth(self.fields.get(&field.name))
    }

    /// The check codes its field `field` holds, else none: the one read of a field that holds a set of them.
    #[must_use]
    pub fn checks(&self, field: &KindField) -> BTreeSet<CheckCode> {
        field.ty.codes(self.fields.get(&field.name))
    }

    /// The enumerated choice variant its field `field` holds, else the field's default; none for non-choice fields.
    #[must_use]
    pub fn choice(&self, field: &KindField) -> Option<Name> {
        field.ty.choice_value(self.fields.get(&field.name))
    }

    /// The text strings its field `field` holds, else empty.
    #[must_use]
    pub fn texts(&self, field: &KindField) -> BTreeSet<String> {
        field.ty.text_values(self.fields.get(&field.name))
    }

    /// The text strings held by a text-list field named `name`, else empty.
    #[must_use]
    pub fn texts_of(&self, name: &Name) -> BTreeSet<String> {
        crate::FieldType::texts().text_values(self.fields.get(name))
    }

    /// The boolean value held by a bool field named `name`, defaulting to `false`.
    #[must_use]
    pub fn truth_of(&self, name: &Name) -> bool {
        crate::FieldType::bool(false).truth(self.fields.get(name))
    }

    /// The enumerated choice variant held by a choice field named `name`, else none.
    #[must_use]
    pub fn choice_of(&self, name: &Name) -> Option<Name> {
        self.fields.get(name).and_then(FieldValue::variant).cloned()
    }

    /// Each of its fields that takes one of a few words, with the word it holds.
    #[must_use]
    pub fn choices(&self) -> BTreeMap<Name, Name> {
        let held = self.fields.iter();
        held.filter_map(|(name, value)| Some((name.clone(), value.variant()?.clone())))
            .collect()
    }

    /// Each of its fields that was given a text, with that text.
    #[must_use]
    pub fn text_by_field(&self) -> BTreeMap<Name, String> {
        let held = self.fields.iter();
        held.filter_map(|(name, value)| Some((name, value.string()?)))
            .filter(|(_, text)| !text.is_empty())
            .map(|(name, text)| (name.clone(), text.to_owned()))
            .collect()
    }

    /// The text string its field `field` holds, else empty.
    #[must_use]
    pub fn text(&self, field: &KindField) -> &str {
        field.ty.text_value(self.fields.get(&field.name))
    }

    /// The text string held by a text field named `name`, else empty.
    #[must_use]
    pub fn text_of(&self, name: &Name) -> &str {
        crate::FieldType::text().text_value(self.fields.get(name))
    }

    /// The resolved design parts held by a names field `field`, else empty.
    #[must_use]
    pub fn names(&self, field: &KindField) -> BTreeSet<PartKey> {
        field.ty.name_values(self.fields.get(&field.name))
    }

    /// The resolved design parts held by a names field named `name`, else empty.
    #[must_use]
    pub fn names_of(&self, name: &Name) -> BTreeSet<PartKey> {
        crate::FieldType::names().name_values(self.fields.get(name))
    }

    /// The check codes every field of it that holds a set of them names, together.
    #[must_use]
    pub fn shown_checks(&self) -> BTreeSet<CheckCode> {
        (self.fields.values())
            .filter_map(FieldValue::codes)
            .flatten()
            .collect()
    }

    /// It as a covering deliverable, where its scope covers parts of the design.
    #[must_use]
    pub fn covered(&self) -> Option<Covered<'_>> {
        self.scope.covers().map(|covering| Covered {
            folder: &self.folder,
            covering,
        })
    }

    /// The repository entry where what this deliverable ships lies.
    #[must_use]
    pub fn entry(&self) -> RepoEntry {
        self.ships.entry()
    }

    /// How near a deliverable whose scope holds a folder stands to it: the
    /// one declared on the deepest folder, then by its scope's order.
    fn rank(&self) -> (usize, Reverse<u8>) {
        (
            self.folder.names().len(),
            Reverse(self.scope.order(self.ships.is_code_folder())),
        )
    }
}

/// A deliverable of the kind its declaration `decl` declares, with what it ships and its scope typed by that declaration's form `F` and scope rule `R`. Only [`Deliverables::of`] and the readers built on it give one, so no caller asks a deliverable which form it ships or which rule its scope follows.
#[derive(Debug)]
pub struct DeliverableOf<'d, F: Form, R: Rule> {
    deliverable: &'d Deliverable,
    ships: &'d F::Ships,
    scope: &'d R::Scope,
    decl: &'static KindDecl<F, R>,
}

#[expect(
    clippy::expl_impl_clone_on_copy,
    reason = "a derive bounds what the fields refer to, which a reference does not need"
)]
impl<F: Form, R: Rule> Clone for DeliverableOf<'_, F, R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<F: Form, R: Rule> Copy for DeliverableOf<'_, F, R> {}

impl<'d, F: Form, R: Rule> DeliverableOf<'d, F, R> {
    /// `one` as a deliverable of `decl`; none where it was read by another declaration. The one read of a deliverable by its kind's declaration.
    fn read(
        decl: &'static KindDecl<F, R>,
        one: &'d Deliverable,
    ) -> Option<DeliverableOf<'d, F, R>> {
        if !one.decl.is(decl) {
            return None;
        }
        Some(DeliverableOf {
            deliverable: one,
            ships: F::of(&one.ships)?,
            scope: R::of(&one.scope)?,
            decl,
        })
    }

    /// The deliverable.
    #[must_use]
    pub const fn deliverable(&self) -> &'d Deliverable {
        self.deliverable
    }

    /// What it ships in the repository.
    #[must_use]
    pub const fn ships(&self) -> &'d F::Ships {
        self.ships
    }

    /// Its kind's declaration.
    #[must_use]
    pub const fn decl(&self) -> &'static KindDecl<F, R> {
        self.decl
    }
}

impl<'d, F: Form> DeliverableOf<'d, F, Grouping> {
    /// The folders of the members a folder outside its scope may import.
    #[must_use]
    pub const fn public(&self) -> &'d BTreeSet<FolderPath> {
        self.scope.public()
    }
}

impl<'d, F: Form> DeliverableOf<'d, F, Covering> {
    /// It as a covering deliverable: its folder with what its scope holds.
    #[must_use]
    pub const fn covered(&self) -> Covered<'d> {
        Covered {
            folder: &self.deliverable.folder,
            covering: self.scope,
        }
    }
}

/// A deliverable of the form `F`, with what it ships read by that form. Only [`Deliverables::shipping`] and [`Deliverables::on`] give one.
#[derive(Clone, Copy, Debug)]
pub struct Shipping<'d, F: Form> {
    key: &'d NodeKey,
    ships: &'d F::Ships,
}

impl<'d, F: Form> Shipping<'d, F> {
    /// `one` as a deliverable of the form `F`; none where it ships by another form.
    fn read(one: &'d Deliverable) -> Option<Shipping<'d, F>> {
        Some(Shipping {
            key: &one.key,
            ships: F::of(&one.ships)?,
        })
    }

    /// The deliverable's key, which a place inside it names.
    #[must_use]
    pub const fn key(&self) -> &'d NodeKey {
        self.key
    }

    /// What it ships.
    #[must_use]
    pub const fn ships(&self) -> &'d F::Ships {
        self.ships
    }
}

/// A folder `via` line, or a named value, as the design reads it: the deliverable it writes, or the error it rests on.
#[derive(Clone, Debug)]
pub enum DeliverLine {
    /// The deliverable the line writes.
    Written(Box<WrittenDeliverable>),
    /// The line declares no deliverable because it rests on an error.
    Failed(FailedLine),
    /// The line or check declares nothing because a value of it did not
    /// compute.
    Unread(UnreadValue),
}

/// A value a deliverable or a check rests on that did not compute, so it declares nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnreadValue {
    /// The key of the line or check, where it has one.
    pub key: Option<NodeKey>,
    /// The node of the model it is.
    pub node: NodeRef,
    /// The value, as a finding names it.
    pub what: CitedText<Cited>,
    /// Why it was not read.
    pub why: CitedText<Cited>,
}

/// A folder `via` line that declares no deliverable because it rests on an error, which it reports itself.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FailedLine {
    /// The key of the line.
    pub key: NodeKey,
    /// The node of the model the line is.
    pub node: NodeRef,
    /// The error it rests on.
    pub why: Reported,
}

/// A deliverable as a design writes it, before its scope resolves. Only
/// [`read`] builds one, so its kind, its scope statement and its fields
/// agree. As read, it holds what it ships, or why its path ships nothing;
/// [`resolve`] keeps those that ship.
#[derive(Clone, Debug)]
pub struct WrittenDeliverable(Written<Result<Ships, Unshipped>>);

/// Why a deliverable's path, read from the design's folder, ships nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Unshipped {
    /// The path, as written from `home`, names no place of the repository, as
    /// the verdict says.
    Outside {
        written: String,
        why: PathRefused,
        home: DesignHome,
    },
    /// The path names this file, none for the repository's top, which is
    /// not of its kind's form.
    Form(Option<RepoPath>),
    /// The path, as written, lies where [`KeptFolder::refuses`] says it may
    /// not, for this reason.
    Kept {
        written: String,
        why: Refusing,
        home: DesignHome,
    },
}

/// A deliverable as written, holding `S` of what it ships.
#[derive(Clone, Debug)]
struct Written<S> {
    key: NodeKey,
    kind: Kind,
    ships: S,
    stated: StatedScope,
    fields: BTreeMap<Name, FieldValue>,
    at: Located,
    node: NodeRef,
}

impl<S> Written<S> {
    /// The folder that declares it.
    fn folder(&self) -> &FolderPath {
        match &self.stated {
            StatedScope::Grouping { on, .. }
            | StatedScope::Covering {
                on: CoverOn::Folder(on) | CoverOn::Named { folder: on, .. },
                ..
            } => on,
        }
    }

    /// Whether it is declared on its folder, as a folder attribute.
    const fn on_folder(&self) -> bool {
        !matches!(
            self.stated,
            StatedScope::Covering {
                on: CoverOn::Named { .. },
                ..
            }
        )
    }
}

/// Why [`resolve`] left a deliverable out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LeftOutCause {
    /// An earlier deliverable on its folder writes a place the same way.
    Place,
    /// Its path is left out: absolute, climbing above the repository's top,
    /// holding a step no path holds, not of the form its kind declares, or
    /// in a folder the host keeps.
    Path,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum LeftOutWhy {
    Place {
        folder: FolderPath,
        ships: Ships,
    },
    Path {
        kind: KindName,
        path: Unshipped,
        decl: DeclRef,
    },
}

/// A deliverable [`resolve`] left out, with where its line is and why.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct LeftOut {
    /// The key of the line that declares it.
    key: NodeKey,
    /// The node of the model the line that declares it is.
    pub(crate) node: NodeRef,
    why: LeftOutWhy,
}

impl LeftOut {
    /// Why it was left out: for its place or for its path.
    #[must_use]
    pub(crate) const fn cause(&self) -> LeftOutCause {
        match self.why {
            LeftOutWhy::Place { .. } => LeftOutCause::Place,
            LeftOutWhy::Path { .. } => LeftOutCause::Path,
        }
    }
}

fair_base::words!(LeftOut: crate::FindingCites {
    LeftOut { why: LeftOutWhy::Place { folder, ships }, .. } => [
        "the folder ", cite(&RepoDir::from(folder)),
        " declares two deliverables whose places are ", text(ships.place()),
    ],
    LeftOut { why: LeftOutWhy::Path { path: Unshipped::Form(None), kind, decl }, .. } => [
        "the path the repository's top of this ", text(kind), " is not ", text(decl.names()),
    ],
    LeftOut { why: LeftOutWhy::Path { path: Unshipped::Form(Some(file)), kind, decl }, .. } => [
        "the path ", cite(file), " of this ", text(kind), " is not ", text(decl.names()),
    ],
    LeftOut { why: LeftOutWhy::Path { path: Unshipped::Outside { written, why, home }, kind, .. }, .. } => [
        "the path \"", text(written), "\" of this ", text(kind),
        " is read from ", text(home.dir().word()), " and ", text(why.word()),
    ],
    LeftOut { why: LeftOutWhy::Path { path: Unshipped::Kept { written, why: Refusing::Kept(kept), .. }, kind, .. }, .. } => [
        "the path \"", text(written), "\" of this ", text(kind), " lies in ",
        cite(&kept.dir()), ", which the host keeps: a deliverable's path lies outside ",
        cite(&KeptFolder::Design.dir()), " and ", cite(&KeptFolder::Shared.dir()),
        ", except an ephemeral plain folder (not a code folder or a file) strictly under ",
        cite(&KeptFolder::Shared.dir()),
    ],
    LeftOut { why: LeftOutWhy::Path { path: Unshipped::Kept { written, why: Refusing::OwnDesign, home }, kind, .. }, .. } => [
        "the path \"", text(written), "\" of this ", text(kind), " lies in ",
        cite(home.dir()), ", the design's own folder: a deliverable's path lies outside it",
    ],
});

/// What a deliverable record's value is read with: its fields as the
/// evaluator gave them, where it is declared, the design's folders, and how
/// a node the record names is keyed.
pub struct ReadDeliverable<'a> {
    /// The record the value is of.
    pub record: Declared<'a, kind::Record>,
    /// The record's value, as far as the evaluator computed it.
    pub value: &'a ModelPartial<'a>,
    /// The `deliver` module's own fields the readers read.
    pub roles: &'a DeliverReads<'a>,
    /// The key of the line that declares it.
    pub key: NodeKey,
    /// Where that line is written.
    pub at: Located,
    /// The node of the model that line is.
    pub node: NodeRef,
    /// On a folder, or as a named value in a file of the folder.
    pub on: DeclaredOn,
    /// The design's folders.
    pub folders: Folders<'a>,
    /// Where the design's folder sits, which its path is read from.
    pub home: &'a DesignHome,
    /// How a node a value names is keyed.
    pub parts: &'a dyn PartsOf,
}

impl<'a> ReadDeliverable<'a> {
    /// The value of the record's field `field`.
    pub(crate) fn field(
        &self,
        field: Declared<'a, kind::Field>,
    ) -> Result<ModelValue<'a>, UnreadDeliverable> {
        self.value.field(field).ok_or(UnreadDeliverable::Field)
    }

    /// The set the record's field `field` holds.
    pub(crate) fn set(
        &self,
        field: Declared<'a, kind::Field>,
    ) -> Result<Vec<ModelValue<'a>>, UnreadDeliverable> {
        self.field(field)?.members().ok_or(UnreadDeliverable::Field)
    }

    /// The value of the field the kind's record declares by `name`.
    fn own(&self, name: &Name) -> Result<ModelValue<'a>, UnreadDeliverable> {
        let field = (self.record.member(name)).and_then(Declared::as_kind::<kind::Field>);
        let field = field.ok_or(UnreadDeliverable::Field)?;
        self.value.field(field).ok_or(UnreadDeliverable::Field)
    }
}

/// Where a deliverable record's value is declared.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DeclaredOn {
    /// As a folder attribute of this folder.
    Folder(FolderPath),
    /// As a named value in a file of this folder.
    Named(FolderPath),
}

/// How the design a deliverable is read from keys the nodes its values
/// name, which fair-deliver cannot see: fair-lang gives it from its keyed
/// design.
pub trait PartsOf {
    /// The part a value of `NAME` names: a folder, or a keyed node.
    fn part(&self, value: &ModelValue<'_>) -> Option<PartKey>;
}

/// Why a deliverable record's value does not read as a deliverable.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnreadDeliverable {
    /// A field its kind's record gives is missing or holds no value of the
    /// field's type, which only a record the language left untyped holds.
    Field,
}

/// The deliverable of `kind` a value of its record states, declared as
/// `value` says: its scope statement and its fields, each read by the
/// field the module declares.
///
/// # Errors
/// A field the kind's record gives does not hold a value of its type.
pub fn read(
    kind: &Kind,
    value: &ReadDeliverable<'_>,
) -> Result<WrittenDeliverable, UnreadDeliverable> {
    let path = value.field(value.roles.fields.deliverable_path)?;
    let Some(text) = path.text_value() else {
        return Err(UnreadDeliverable::Field);
    };
    let home = value.home;
    let ships = if let Some(ships) = kind.ships(text, home) {
        Ok(ships)
    } else {
        Err(match home.dir().resolve(text) {
            Ok(_) => Unshipped::Form(home.dir().resolve_file(text)),
            Err(why) => Unshipped::Outside {
                written: text.to_owned(),
                why,
                home: home.clone(),
            },
        })
    };
    let (DeclaredOn::Folder(folder) | DeclaredOn::Named(folder)) = value.on.clone();
    let stated = kind.stated(value, folder)?;
    let ephemeral = matches!(
        stated,
        StatedScope::Covering {
            ephemeral: true,
            ..
        }
    );
    let ships = ships.and_then(|ships| {
        match KeptFolder::refuses(ships.deliverable_place(), ephemeral, home) {
            Some(why) => Err(Unshipped::Kept {
                written: text.to_owned(),
                why,
                home: home.clone(),
            }),
            None => Ok(ships),
        }
    });
    let mut fields = BTreeMap::new();
    for declared in kind.fields() {
        let read = declared.ty.read(&value.own(&declared.name)?, value.parts);
        fields.insert(declared.name.clone(), read.ok_or(UnreadDeliverable::Field)?);
    }
    Ok(WrittenDeliverable(Written {
        key: value.key,
        kind: kind.clone(),
        ships,
        stated,
        fields,
        at: value.at.clone(),
        node: value.node,
    }))
}

/// The deliverables a design declares, each with its scope resolved over the folder tree, and its checks, each given to the nearest deliverable whose scope holds its folder.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Deliverables {
    all: Vec<Deliverable>,
    /// The deliverables declared on each folder as its attribute, in file and line order, of which one at most writes a place each way.
    declared_on: BTreeMap<FolderPath, Vec<NodeKey>>,
    checks: Vec<DeclaredCheck>,
    reserved: Vec<ReservedCheck>,
    /// The keys of the nodes that declare a check, reserved ones too.
    check_nodes: BTreeSet<NodeKey>,
    left_out: Vec<LeftOut>,
    /// The lines that declare no deliverable because each rests on an error it reports itself.
    failed: Vec<FailedLine>,
    /// The lines and checks that declare nothing because a value of each did not compute.
    unread: Vec<UnreadValue>,
}

/// The deliverables `lines` write over `folders`, the design's folder tree, in
/// file and line order, each scope resolved by its kind's scope rule, with
/// `checks`. One whose path is absolute, climbs above the repository's top,
/// holds a step no path holds, is not of the form its kind declares or lies
/// where [`KeptFolder::refuses`] refuses it, or a later
/// one declared on a folder where an earlier one writes a place the same way,
/// is [`LeftOut`]; a line that rests on an error is kept apart as failed.
#[must_use]
pub fn resolve(
    folders: &BTreeSet<FolderPath>,
    lines: Vec<DeliverLine>,
    checks: Vec<WrittenCheck>,
) -> Deliverables {
    let (mut written, mut failed, mut unread) = (Vec::new(), Vec::new(), Vec::new());
    for line in lines {
        match line {
            DeliverLine::Written(one) => written.push(*one),
            DeliverLine::Failed(one) => failed.push(one),
            DeliverLine::Unread(one) => unread.push(one),
        }
    }
    written.sort_by(|a, b| a.0.at.cmp(&b.0.at));
    let (kept, left_out) = keep(written);
    let mut declared_on: BTreeMap<FolderPath, Vec<NodeKey>> = BTreeMap::new();
    for one in &kept {
        if one.on_folder() {
            (declared_on.entry(one.folder().clone()).or_default()).push(one.key);
        }
    }
    // The folders a deliverable on `folder` of `kind` covers: its own and
    // each under it, less those under another of its kind below it.
    let whole = |kind: &KindName, folder: &FolderPath| -> BTreeSet<FolderPath> {
        let below: Vec<&FolderPath> = (kept.iter())
            .filter(|other| other.on_folder() && other.kind.name() == kind)
            .map(Written::folder)
            .filter(|other| *other != folder && other.lies_in(folder))
            .collect();
        (folders.iter())
            .filter(|one| one.lies_in(folder))
            .filter(|one| !below.iter().any(|other| one.lies_in(other)))
            .cloned()
            .collect()
    };
    let all: Vec<Deliverable> = (kept.iter())
        .map(|one| {
            let (name, folder) = (one.kind.name(), one.folder());
            let scope = match &one.stated {
                StatedScope::Grouping { public, of, .. } => {
                    let held = whole(name, folder);
                    let members = (kept.iter())
                        .filter(|member| member.kind.is(of))
                        .filter(|member| held.contains(member.folder()))
                        .map(|member| member.key)
                        .collect();
                    Scope::grouping(GroupingScope {
                        folders: held,
                        members,
                        public: public.clone(),
                    })
                }
                StatedScope::Covering {
                    on,
                    reach,
                    ephemeral,
                } => Scope::covering(CoveringScope::stated(on, *reach, *ephemeral, || {
                    whole(name, folder)
                })),
            };
            Deliverable {
                key: one.key,
                kind: name.clone(),
                folder: folder.clone(),
                decl: one.kind.decl(),
                ships: one.ships.clone(),
                scope,
                at: one.at.clone(),
                fields: one.fields.clone(),
            }
        })
        .collect();
    let mut reserved = Vec::new();
    let check_nodes = checks.iter().filter_map(|check| check.key).collect();
    let checks = (checks.into_iter())
        .filter_map(|check| {
            let Some(name) = CheckName::of(check.path) else {
                reserved.push(ReservedCheck { node: check.node });
                return None;
            };
            let of = (all.iter().filter(|one| one.scope.holds(&check.folder)))
                .max_by_key(|one| one.rank())
                .map(|one| one.key);
            Some(DeclaredCheck {
                of,
                name,
                program: check.program,
                args: check.args,
                at: check.at,
            })
        })
        .collect();
    Deliverables {
        all,
        declared_on,
        checks,
        reserved,
        check_nodes,
        left_out,
        failed,
        unread,
    }
}

/// `written`, in order, parted into those kept and those [`LeftOut`] for a
/// path not of their kind's form or for a place an earlier deliverable on the
/// same folder writes the same way.
fn keep(written: Vec<WrittenDeliverable>) -> (Vec<Written<Ships>>, Vec<LeftOut>) {
    let (mut kept, mut left_out) = (Vec::<Written<Ships>>::new(), Vec::new());
    for WrittenDeliverable(one) in written {
        let Written {
            key,
            kind,
            ships,
            stated,
            fields,
            at,
            node,
        } = one;
        let ships = match ships {
            Ok(ships) => ships,
            Err(path) => {
                left_out.push(LeftOut {
                    key,
                    node,
                    why: LeftOutWhy::Path {
                        kind: kind.name().clone(),
                        path,
                        decl: kind.decl(),
                    },
                });
                continue;
            }
        };
        let one = Written {
            key,
            kind,
            ships,
            stated,
            fields,
            at,
            node,
        };
        let earlier = (kept.iter())
            .filter(|other| one.on_folder() && other.on_folder() && other.folder() == one.folder())
            .find(|other| other.ships.places_as(&one.ships));
        if earlier.is_some() {
            left_out.push(LeftOut {
                key: one.key,
                node: one.node,
                why: LeftOutWhy::Place {
                    folder: one.folder().clone(),
                    ships: one.ships,
                },
            });
            continue;
        }
        kept.push(one);
    }
    (kept, left_out)
}

impl Deliverables {
    /// Each deliverable, in file and line order.
    pub fn iter(&self) -> impl Iterator<Item = &Deliverable> {
        self.all.iter()
    }

    /// The deliverable `key` names.
    #[must_use]
    pub fn get(&self, key: &NodeKey) -> Option<&Deliverable> {
        self.all.iter().find(|one| one.key == *key)
    }

    /// Whether `key` names a node that declares a deliverable, whether it ships or was left out, or a check: the project's own, which no layer carries.
    #[must_use]
    pub fn declares(&self, key: &NodeKey) -> bool {
        self.get(key).is_some()
            || self.check_nodes.contains(key)
            || self.failed.iter().any(|one| one.key == *key)
            || self.unread.iter().any(|one| one.key == Some(*key))
            || self.left_out.iter().any(|one| one.key == *key)
    }

    /// The keys of every deliverable the design declares that ships nothing: those left out, those whose line rests on an error and those with a value not read.
    #[must_use]
    pub fn unplaced(&self) -> BTreeSet<NodeKey> {
        (self.left_out.iter().map(|one| one.key))
            .chain(self.failed.iter().map(|one| one.key))
            .chain(self.unread.iter().filter_map(|one| one.key))
            .collect()
    }

    /// Whether `self` and `other` declare the same deliverables, checks,
    /// left-out lines, and failed lines regardless of internal `FileId` numbering.
    #[must_use]
    pub fn same_as(&self, other: &Deliverables) -> bool {
        if self.all != other.all
            || self.declared_on != other.declared_on
            || self.check_nodes != other.check_nodes
            || self.checks.len() != other.checks.len()
            || self.left_out.len() != other.left_out.len()
            || self.failed.len() != other.failed.len()
            || self.unread.len() != other.unread.len()
            || !self
                .unread
                .iter()
                .zip(&other.unread)
                .all(|(a, b)| a.key == b.key && a.what == b.what && a.why == b.why)
            || !self.reserved.is_empty()
            || !other.reserved.is_empty()
        {
            return false;
        }
        let mut checks_a: Vec<&DeclaredCheck> = self.checks.iter().collect();
        let mut checks_b: Vec<&DeclaredCheck> = other.checks.iter().collect();
        checks_a.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.name.cmp(&b.name)));
        checks_b.sort_by(|a, b| a.at.cmp(&b.at).then_with(|| a.name.cmp(&b.name)));
        if checks_a != checks_b {
            return false;
        }
        if !self
            .left_out
            .iter()
            .zip(&other.left_out)
            .all(|(a, b)| a.key == b.key && a.why == b.why)
        {
            return false;
        }
        let mut failed_a: Vec<_> = self.failed.iter().map(FailedKey::of).collect();
        let mut failed_b: Vec<_> = other.failed.iter().map(FailedKey::of).collect();
        failed_a.sort();
        failed_b.sort();
        failed_a == failed_b
    }

    /// Each deliverable of the form `F`, in file and line order, with what it ships read by that form.
    pub fn shipping<F: Form>(&self) -> impl Iterator<Item = Shipping<'_, F>> {
        self.all.iter().filter_map(Shipping::read)
    }

    /// Each deliverable of the kind `decl` declares, in file and line order, each with what it ships and its scope by the declaration's types: the one reader of what a deliverable ships and of its scope.
    pub fn of<F: Form, R: Rule>(
        &self,
        decl: &'static KindDecl<F, R>,
    ) -> impl Iterator<Item = DeliverableOf<'_, F, R>> {
        (self.all.iter()).filter_map(move |one| DeliverableOf::read(decl, one))
    }

    /// The deliverables `group` groups, its members, in file and line order: the one rule of which packages a workspace groups, typed by the declaration of the kind its kind groups.
    pub fn members_of<'s>(
        &'s self,
        group: DeliverableOf<'s, PlainFolder, Grouping>,
    ) -> impl Iterator<Item = DeliverableOf<'s, CodeFolder, Covering>> + 's {
        let of = group.decl.scope.of;
        (self.members(group.scope)).filter_map(move |one| DeliverableOf::read(of, one))
    }

    /// The deliverables of the kind a grouping deliverable of `scope` groups that its folders hold, in file and line order.
    fn members<'s>(&'s self, scope: &'s GroupingScope) -> impl Iterator<Item = &'s Deliverable> {
        (self.all.iter()).filter(|one| scope.members.contains(&one.key))
    }

    /// The deliverable of the form `F` declared on the design folder `folder`, as a code selector names a code folder by its folder.
    #[must_use]
    pub fn on<F: Form>(&self, folder: &FolderPath) -> Option<Shipping<'_, F>> {
        let keys = self.declared_on.get(folder)?;
        (keys.iter())
            .filter_map(|key| self.get(key))
            .find_map(Shipping::read)
    }

    /// The deliverable of the form `F` keyed by `key`.
    #[must_use]
    pub fn shipping_key<F: Form>(&self, key: &NodeKey) -> Option<Shipping<'_, F>> {
        self.get(key).and_then(Shipping::read)
    }

    /// The grouping deliverable whose scope holds `folder`, with its scope,
    /// picking the deepest matching folder when grouping deliverables nest.
    fn group_holding(&self, folder: &FolderPath) -> Option<(&Deliverable, &GroupingScope)> {
        (self.all.iter())
            .filter(|one| one.scope.holds(folder))
            .filter_map(|one| Some((one, Grouping::of(&one.scope)?)))
            .max_by_key(|(one, _)| one.rank())
    }

    /// Every check, in file and line order.
    #[must_use]
    pub fn checks(&self) -> &[DeclaredCheck] {
        &self.checks
    }

    /// The check `name` names.
    #[must_use]
    pub fn check(&self, name: &CheckName) -> Option<&DeclaredCheck> {
        self.checks.iter().find(|check| check.name == *name)
    }

    /// The entry of each covering deliverable whose `ephemeral` field holds, which the job's checkout keeps and git does not, so every check's stage copies it in.
    #[must_use]
    pub fn ephemeral_folders(&self) -> Vec<fair_base::RepoEntry> {
        (self.all.iter())
            .filter(|one| {
                one.scope
                    .covers()
                    .is_some_and(|covering| covering.ephemeral)
            })
            .map(Deliverable::entry)
            .collect()
    }

    /// The entry of each covering deliverable that ships no code: each page or headed target, and each plain folder that covers the design and [`Deliverables::ephemeral_folders`] does not name.
    #[must_use]
    pub fn uncoded_entries(&self) -> Vec<fair_base::RepoEntry> {
        let ephemeral = self.ephemeral_folders();
        (self.all.iter())
            .filter(|one| one.scope.covers().is_some())
            .filter(|one| {
                Shipping::<HeadedFile>::read(one).is_some()
                    || Shipping::<HeadedTarget>::read(one).is_some_and(|target| {
                        matches!(target.ships(), HeadedPath::File(_))
                            || !ephemeral.contains(&one.entry())
                    })
                    || (Shipping::<PlainFolder>::read(one).is_some()
                        && !ephemeral.contains(&one.entry()))
            })
            .map(Deliverable::entry)
            .collect()
    }
}

/// `FileId`-independent comparison key for a [`FailedLine`].
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct FailedKey<'a> {
    key: NodeKey,
    code: Option<&'static fair_base::DeclaredCode>,
    severity: Option<fair_base::Severity>,
    what: Option<&'a fair_lang_base::Message>,
    span: Option<(u32, u32)>,
}

impl FailedKey<'_> {
    fn of(line: &FailedLine) -> FailedKey<'_> {
        let diag = Diags::of(&line.why).into_iter().next();
        FailedKey {
            key: line.key,
            code: diag.map(fair_lang_base::Diag::code),
            severity: diag.map(fair_lang_base::Diag::severity),
            what: diag.map(fair_lang_base::Diag::what),
            span: diag.map(|d| (d.at().start(), d.at().end())),
        }
    }
}

/// Each deliverable left out for its place or its path, with where it is declared.
#[must_use]
pub(crate) fn left_out(delivered: &Deliverables) -> &[LeftOut] {
    &delivered.left_out
}

/// Each line or check that declares nothing because a value of it did not compute.
#[must_use]
pub(crate) fn unread(delivered: &Deliverables) -> &[UnreadValue] {
    &delivered.unread
}

/// Each check left out for taking the design check's name, with where it is declared.
#[must_use]
pub(crate) fn reserved(delivered: &Deliverables) -> &[ReservedCheck] {
    &delivered.reserved
}

/// The `path` of a deliverable of the repository folder `dir`, written
/// from the folder of the design at `home` as its form reads it back.
pub(crate) fn deliverable_path(home: &DesignHome, dir: &RepoDir) -> String {
    dir.written_from(home.dir())
}

impl Deliverables {
    /// The folder of the grouping deliverable whose scope holds `folder`.
    #[must_use]
    pub fn group_of(&self, folder: &FolderPath) -> Option<&FolderPath> {
        self.group_holding(folder).map(|(group, _)| &group.folder)
    }

    /// The folder of the member whose scope holds `folder`.
    #[must_use]
    pub fn member_of(&self, folder: &FolderPath) -> Option<&FolderPath> {
        let (_, scope) = self.group_holding(folder)?;
        let member = (self.members(scope)).find(|one| one.scope.holds(folder));
        member.map(|one| &one.folder)
    }

    /// The folders of the members the grouping deliverable of `group` names public.
    #[must_use]
    pub fn public_of(&self, group: &FolderPath) -> Vec<&FolderPath> {
        let grouping = (self.all.iter())
            .filter(|one| one.folder == *group)
            .find_map(|one| Grouping::of(&one.scope));
        grouping
            .into_iter()
            .flat_map(|scope| &scope.public)
            .collect()
    }
}
