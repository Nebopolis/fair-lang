//! The language and std, read and modelled once over what the crates above
//! the language declare: the kinds of deliverable and every kind of
//! finding, the language's own among them, with no word declared twice.

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::sync::Arc;

use fair_base::{DeclaredCode, Name, NodePath, Twice};
use fair_check::EachBelow;
use fair_deliver::Kinds;
use fair_edit::{DesignFiles, DesignTexts as _, SpanIndex, TextOfDesign as _};
use fair_lang_base::{FileId, Span};
use fair_names::marks::Words;
use fair_names::standard::{ImportedProject, StdError};
use fair_names::symbols::SymbolKind;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_syntax::Language;

use crate::topics::{STD, Topics};
use crate::{Error, StdModule, Topic, TopicWord, checked};

/// What the language is loaded over, which the crates above it declare:
/// the kinds of deliverable of the output targets it is given, each with
/// its own finding codes, and the kinds of finding of the crates that state
/// findings without being a kind of deliverable, such as the ties' and the
/// project's. Each kind of finding is its own list, and no word is
/// declared twice across every kind, the language's own among them.
#[derive(Clone, Debug)]
pub struct Declarations {
    kinds: Kinds,
    codes: Vec<&'static [&'static DeclaredCode]>,
}

impl Declarations {
    /// The kinds `kinds`, with `codes`, the kinds of finding of crates that
    /// are no kind of deliverable, each list one kind as its crate declares
    /// it (`#[derive(Codes)]`'s `DECLARED`).
    ///
    /// # Errors
    /// [`Error::LanguageWord`] where a word one of the language's own kinds
    /// declares is declared again, [`Error::TwoWords`] where two kinds above
    /// the language declare one word or a list holds two words, and
    /// [`Error::TwoCodes`] where a list spells one code twice.
    pub fn new(
        kinds: Kinds,
        codes: Vec<&'static [&'static DeclaredCode]>,
    ) -> Result<Declarations, Error> {
        todo!()
    }

    /// The kinds.
    #[must_use]
    pub(crate) fn kinds(&self) -> &Kinds {
        todo!()
    }

    /// Every kind of finding the language is loaded over beside its own:
    /// the kinds of deliverable's, then the other crates', kind by kind.
    fn declared(&self) -> impl Iterator<Item = &'static [&'static DeclaredCode]> + '_ {
        todo!()
    }
}

/// How many kinds the language's own reading and checks state.
const LANGUAGE_KINDS: usize = 2
    + fair_names::codes::KINDS.len()
    + fair_types::codes::KINDS.len()
    + fair_elab::codes::KINDS.len()
    + fair_sema::codes::KINDS.len()
    + fair_check::KINDS.len();

/// Every kind the language's own reading and checks state: the reader's,
/// the names', the types', the elaborator's, the model's, the checks',
/// and std's own faults.
const LANGUAGE: [&[&DeclaredCode]; LANGUAGE_KINDS] = {
    let crates: [&[&[&DeclaredCode]]; 7] = [
        &[fair_syntax::ParseCode::DECLARED],
        fair_names::codes::KINDS,
        fair_types::codes::KINDS,
        fair_elab::codes::KINDS,
        fair_sema::codes::KINDS,
        fair_check::KINDS,
        &[checked::StdCode::DECLARED],
    ];
    let mut all: [&[&DeclaredCode]; LANGUAGE_KINDS] = [&[]; LANGUAGE_KINDS];
    let (mut at, mut each) = (0, 0);
    while each < crates.len() {
        let mut kind = 0;
        while kind < crates[each].len() {
            all[at] = crates[each][kind];
            at += 1;
            kind += 1;
        }
        each += 1;
    }
    all
};

// Two of the language's kinds under one word, or a code spelled twice, fail to compile.
const _: () = assert!(
    DeclaredCode::twice(&LANGUAGE).is_none(),
    "the language declares a word or a code twice"
);

/// Every code the language's own reading and checks state, kind by kind.
fn language_codes() -> impl Iterator<Item = &'static DeclaredCode> {
    todo!()
}

/// What every design is read and modelled over: std and the `deliver`
/// module, read and modelled once over the kinds of deliverable the output
/// targets in use declare, with the language it was read by and what the
/// language and its checks read of it. A cheap handle, which each design
/// holds.
#[derive(Clone)]
pub struct Std {
    language: Arc<Language>,
    codes: Arc<[&'static DeclaredCode]>,
    loaded: fair_std::Std,
    declarations: Declarations,
    imports: Arc<[ImportedProject]>,
    unregistered: Arc<[Name]>,
    places: Arc<StdPlaces>,
    each: EachBelow,
}

/// The words of every vocabulary a mark of std or of a design may carry: the
/// core's, the library's, the checks' and the deliverables'. The one list
/// kept in step with them.
pub(crate) fn all_words() -> Vec<Words> {
    todo!()
}

impl fmt::Debug for Std {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl Std {
    /// Makes the language ready to read designs over `declarations`: models
    /// std with the `deliver` module and a record per kind, reads an
    /// `accept` line's code against the table and every declared code, and
    /// a hold's `on` against the kinds' layers.
    ///
    /// # Errors
    /// [`Error::Std`] where std does not read and declare clean, which
    /// includes a kind's field named as its scope rule's record names one,
    /// or lacks a declaration the checks or the readers of deliverables
    /// read.
    pub fn load(declarations: &Declarations) -> Result<Std, Error> {
        todo!()
    }

    /// This std with the design files of each project of `imports` mounted
    /// under `extra.<name>`, in place of any project it has mounted.
    ///
    /// # Errors
    /// [`Error::Std`] if an imported project fails to read or takes an existing `extra.*` name.
    pub fn with_imports<'f>(
        &self,
        imports: impl IntoIterator<Item = (&'f Name, &'f DesignFiles)>,
    ) -> Result<Std, Error> {
        todo!()
    }

    /// Returns a copy of this std allowing the named unregistered deliverable kinds as open
    /// placeholder records under `deliver`, so standalone checks validate standard `deliver`
    /// framework fields without rejecting target-specific fields.
    ///
    /// # Errors
    /// [`Error::Std`] if std fails to reload with the placeholder records.
    pub fn with_unregistered(&self, kinds: &[Name]) -> Result<Std, Error> {
        todo!()
    }

    /// Unregistered deliverable kind names allowed by this std instance.
    #[must_use]
    pub fn unregistered(&self) -> &[Name] {
        todo!()
    }

    /// Whether `self` and `other` share the same loaded `Std` instance.
    pub(crate) fn same(&self, other: &Std) -> bool {
        todo!()
    }

    fn load_with(
        language: &Arc<Language>,
        declarations: &Declarations,
        imports: &[ImportedProject],
        unregistered: &[Name],
    ) -> Result<Std, Error> {
        todo!()
    }

    /// This std, with the goals of each design read over it decided by `each`.
    /// The language starts no thread, so they are decided one after another
    /// where nothing is given.
    #[must_use]
    pub fn deciding_by(mut self, each: EachBelow) -> Std {
        todo!()
    }

    /// What decides the goals of a design read over it.
    pub(crate) const fn each(&self) -> EachBelow {
        todo!()
    }

    /// Std as read, which every design is read over.
    pub(crate) const fn loaded(&self) -> &fair_std::Std {
        todo!()
    }

    /// Where each of std's declarations is written.
    pub(crate) fn places(&self) -> &StdPlaces {
        todo!()
    }

    /// Whether `code` is one of the declarations it was loaded over.
    pub(crate) fn declares(&self, code: &'static DeclaredCode) -> bool {
        todo!()
    }

    /// The kinds of deliverable it was loaded over.
    #[must_use]
    pub fn kinds(&self) -> &Kinds {
        todo!()
    }

    /// The language reference on `topic`, as this std was loaded: the
    /// index, the grammar, every code of a finding with the declared ones
    /// among them, std's names, or a std module's source, the `deliver`
    /// module's with each kind's record.
    #[must_use]
    pub fn reference(&self, topic: &Topic) -> ReferencePart {
        todo!()
    }
}

/// A part of the language reference, in the language's words, which only [`Std::reference`] makes.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(transparent)]
pub struct ReferencePart(String);

impl std::fmt::Display for ReferencePart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

// The language's words.
fair_base::typed_text!(ReferencePart);

impl Std {
    /// The part of the reference `word` names: the index for none,
    /// `grammar`, `kinds`, `std`, or `std.NAME` for a module std holds.
    ///
    /// # Errors
    /// [`Error::NoTopic`] where the word names no std module loaded here.
    pub fn topic(&self, word: Option<&TopicWord>) -> Result<Topic, Error> {
        todo!()
    }

    /// Each module of std by its name and text, the `deliver` module's
    /// among them.
    fn modules(&self) -> Vec<(&str, &str)> {
        todo!()
    }

    /// The language every design is read and written by.
    pub(crate) const fn language(&self) -> &Arc<Language> {
        todo!()
    }

    /// The finding codes the language and the output targets in use
    /// declare, which an `accept` line may name.
    pub(crate) fn codes(&self) -> &[&'static DeclaredCode] {
        todo!()
    }

    /// std's names: each module, with the records, enums, types, functions,
    /// effects, machines, components and interfaces it declares at its top,
    /// each kind in the order written, and the functions the check computes
    /// apart. Its `Display` is the one printer, a line of Markdown each.
    #[must_use]
    pub fn names(&self) -> Vec<StdModuleNames> {
        todo!()
    }
}

/// The declaration kinds std's reference lists, in the reference's order,
/// paired with the plural word each is listed under.
const REFERENCE_KINDS: &[(SymbolKind, &str)] = &[
    (SymbolKind::Record, "records"),
    (SymbolKind::Enum, "enums"),
    (SymbolKind::Alias, "types"),
    (SymbolKind::Fn, "functions"),
    (SymbolKind::Effect, "effects"),
    (SymbolKind::Machine, "machines"),
    (SymbolKind::Component, "components"),
    (SymbolKind::Interface, "interfaces"),
];

/// The names one std module declares at its top, by kind, as the language
/// reference lists them.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StdModuleNames {
    /// The module.
    pub module: Name,
    /// Each kind of declaration it holds, with its names in the order
    /// written, the kinds in the reference's order.
    kinds: Vec<(SymbolKind, Vec<Name>)>,
    /// The functions the check computes, apart.
    pub computed: Vec<Name>,
}

impl StdModuleNames {
    /// Every name this module declares at its top, computed functions included.
    pub fn names(&self) -> impl Iterator<Item = &Name> + '_ {
        todo!()
    }

    /// Whether this module declares `name` at its top.
    #[must_use]
    pub fn declares(&self, name: &Name) -> bool {
        todo!()
    }
}

/// The module's line of the reference: `` - `std.NAME`: records `a`, `b`; computed `c`. ``
impl fmt::Display for StdModuleNames {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// Where each of std's declarations is written, read once with std, so a
/// place in std's text is named by the innermost declaration over it.
pub(crate) struct StdPlaces {
    /// Each file's declarations indexed for innermost lookup.
    spans: SpanIndex<NodePath>,
    /// The module each file declares into.
    modules: BTreeMap<FileId, NodePath>,
    /// Std's own folder, which holds every module.
    root: NodePath,
}

impl StdPlaces {
    /// The places of `std`'s declarations.
    fn of(std: &fair_std::Std) -> StdPlaces {
        todo!()
    }

    /// The declaration of std written over the first byte of `span`, the
    /// innermost, else the module of its file, else std itself.
    pub(crate) fn over(&self, span: Span) -> NodePath {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use fair_base::{Name, NodePath};
    use fair_edit::SpanIndex;
    use fair_lang_base::{FileId, Span};
    use fair_sema::model::declared::kind;
    use fair_sema::std_items::role::CoreNative;

    use super::{Declarations, Std, StdPlaces};

    #[test]
    fn nested_std_declarations_starting_at_one_byte_agree_between_owners() {
        todo!()
    }

    #[test]
    fn core_reads_design_is_answered_per_function() {
        todo!()
    }
}
