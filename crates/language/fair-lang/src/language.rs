//! The language and std, read and modelled once over what the crates above
//! the language declare: the kinds of deliverable and every kind of
//! finding, the language's own among them, with no word declared twice.

use std::collections::BTreeMap;
use std::fmt::{self, Write as _};
use std::sync::Arc;

use fair_base::{DeclaredCode, Digest, Name, NodePath, Twice};
use fair_check::EachBelow;
use fair_deliver::Kinds;
use fair_edit::{DesignFiles, DesignTexts as _, SpanIndex, TextOfDesign as _};
use fair_lang_base::{FileId, Span};
use fair_names::marks::Words;
use fair_names::standard::{ImportedProject, StdError};
use fair_names::symbols::SymbolKind;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_syntax::Language;

use crate::imported::Libraries;
use crate::topics::{STD, Topics};
use crate::{Error, KeepsChecks, StdModule, Topic, TopicWord, checked};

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
        let declarations = Declarations { kinds, codes };
        let mut lists = LANGUAGE.to_vec();
        lists.extend(declarations.declared());
        let ours = |code: &DeclaredCode| language_codes().any(|one| one.kind() == code.kind());
        match DeclaredCode::twice(&lists) {
            None => Ok(declarations),
            Some(Twice::Spelled(code)) => Err(Error(crate::error::Failed::TwoCodes(code))),
            Some(Twice::Word(code)) if ours(code) => {
                Err(Error(crate::error::Failed::LanguageWord(code)))
            }
            Some(Twice::Word(code) | Twice::Mixed(code)) => {
                Err(Error(crate::error::Failed::TwoWords(code)))
            }
        }
    }

    /// The kinds.
    #[must_use]
    pub(crate) fn kinds(&self) -> &Kinds {
        &self.kinds
    }

    /// Every kind of finding the language is loaded over beside its own:
    /// the kinds of deliverable's, then the other crates', kind by kind.
    fn declared(&self) -> impl Iterator<Item = &'static [&'static DeclaredCode]> + '_ {
        let kinds = self.kinds.codes().into_iter();
        kinds.chain(self.codes.iter().copied())
    }
}

/// How many kinds the language's own reading and checks state.
const LANGUAGE_KINDS: usize = 4
    + fair_names::codes::KINDS.len()
    + fair_types::codes::KINDS.len()
    + fair_elab::codes::KINDS.len()
    + fair_sema::codes::KINDS.len()
    + fair_check::KINDS.len();

/// Every kind the language's own reading and checks state: the reader's,
/// the names', the types', the elaborator's, the model's, the checks',
/// deliverables', std's own faults, and imported libraries' faults.
const LANGUAGE: [&[&DeclaredCode]; LANGUAGE_KINDS] = {
    let crates: [&[&[&DeclaredCode]]; 9] = [
        &[fair_syntax::ParseCode::DECLARED],
        fair_names::codes::KINDS,
        fair_types::codes::KINDS,
        fair_elab::codes::KINDS,
        fair_sema::codes::KINDS,
        fair_check::KINDS,
        &[fair_deliver::CODES],
        &[checked::StdCode::DECLARED],
        &[crate::imported::ImportsCode::DECLARED],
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
    LANGUAGE.into_iter().flatten().copied()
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
    libraries: Arc<Libraries>,
    unregistered: Arc<[Name]>,
    places: Arc<StdPlaces>,
    each: EachBelow,
    kept: Option<Arc<dyn KeepsChecks>>,
}

/// The words of every vocabulary a mark of std or of a design may carry: the
/// core's, the library's and the deliverables'. The one list kept in step with
/// them.
pub(crate) fn all_words() -> Vec<Words> {
    let core = fair_sema::std_items::CORE_WORDS.iter();
    let rest = (fair_std::words().iter()).chain(fair_deliver::words());
    core.chain(rest).copied().collect()
}

impl fmt::Debug for Std {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Std")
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
        let language = Arc::new(Language::new());
        Self::load_with(&language, declarations, &[], Arc::default(), &[])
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
        let mut libraries = Libraries::new();
        for (name, files) in imports {
            libraries.insert(
                name.clone(),
                files.clone(),
                std::collections::BTreeSet::new(),
            );
        }
        self.with_libraries(&libraries)
    }

    /// This std with every library in `libraries` mounted under `extra.<name>`,
    /// in place of any library it has mounted. Preserves dependency edges between
    /// libraries so checks verify each library over the libraries it imports in turn.
    ///
    /// # Errors
    /// [`Error::Std`] if a library fails to read or takes an existing `extra.*` name.
    pub fn with_libraries(&self, libraries: &Libraries) -> Result<Std, Error> {
        self.mount_libraries(libraries, false)
    }

    /// As [`Std::with_libraries`], also allowing unregistered `deliver.<kind>` declarations
    /// inside the mounted libraries as open placeholders (for standalone checking).
    ///
    /// # Errors
    /// [`Error::Std`] if a library fails to read or takes an existing `extra.*` name.
    pub fn with_libraries_allowing_unregistered(
        &self,
        libraries: &Libraries,
    ) -> Result<Std, Error> {
        self.mount_libraries(libraries, true)
    }

    fn mount_libraries(
        &self,
        libraries: &Libraries,
        allow_unregistered: bool,
    ) -> Result<Std, Error> {
        let mounted = |(name, files): (&Name, &DesignFiles)| ImportedProject {
            name: name.clone(),
            files: (files.texts().iter())
                .filter_map(|(file, text)| {
                    let folder = file.as_fair()?.folder().clone();
                    Some((folder, Arc::from(text.text())))
                })
                .collect(),
        };
        let imports: Vec<ImportedProject> = libraries.files().map(mounted).collect();
        let mut unregistered: Vec<Name> = self.unregistered.to_vec();
        if allow_unregistered {
            for (_, files) in libraries.files() {
                for kind in crate::design::unregistered_deliverable_kinds_in_files(
                    &self.language,
                    files,
                    self.declarations.kinds(),
                ) {
                    if !unregistered.contains(&kind) {
                        unregistered.push(kind);
                    }
                }
            }
        }
        if *imports == *self.imports
            && *libraries == *self.libraries
            && *unregistered == *self.unregistered
        {
            return Ok(self.clone());
        }
        let std = Self::load_with(
            &self.language,
            &self.declarations,
            &imports,
            Arc::new(libraries.clone()),
            &unregistered,
        )?;
        Ok(self.checking_as(std))
    }

    /// The libraries mounted in this std, with their dependency edges.
    pub(crate) fn libraries(&self) -> &Libraries {
        &self.libraries
    }

    /// `std`, with the checks of the designs read over it run and kept as over
    /// this one.
    fn checking_as(&self, std: Std) -> Std {
        Std {
            each: self.each,
            kept: self.kept.clone(),
            ..std
        }
    }

    /// Returns a copy of this std allowing the named unregistered deliverable kinds as open
    /// placeholder records under `deliver`, so standalone checks validate standard `deliver`
    /// framework fields without rejecting target-specific fields.
    ///
    /// # Errors
    /// [`Error::Std`] if std fails to reload with the placeholder records.
    pub fn with_unregistered(&self, kinds: &[Name]) -> Result<Std, Error> {
        let mut combined: Vec<Name> = self.unregistered.to_vec();
        for kind in kinds {
            if !self.declarations.kinds().has_name(kind) && !combined.contains(kind) {
                combined.push(kind.clone());
            }
        }
        if combined.len() == self.unregistered.len() {
            return Ok(self.clone());
        }
        let std = Self::load_with(
            &self.language,
            &self.declarations,
            &self.imports,
            Arc::clone(&self.libraries),
            &combined,
        )?;
        Ok(self.checking_as(std))
    }

    /// Unregistered deliverable kind names allowed by this std instance.
    #[must_use]
    pub fn unregistered(&self) -> &[Name] {
        &self.unregistered
    }

    /// Whether `self` and `other` share the same loaded `Std` instance.
    pub(crate) fn same(&self, other: &Std) -> bool {
        Arc::ptr_eq(&self.places, &other.places)
            && self
                .loaded
                .interpreted()
                .model()
                .is(other.loaded.interpreted().model())
    }

    fn load_with(
        language: &Arc<Language>,
        declarations: &Declarations,
        imports: &[ImportedProject],
        libraries: Arc<Libraries>,
        unregistered: &[Name],
    ) -> Result<Std, Error> {
        let deliver =
            fair_deliver::deliver_module_with_unregistered(declarations.kinds(), unregistered);
        let std = fair_std::Std::read_with_imports(language, deliver, imports)
            .map_err(|why| Error(crate::error::Failed::Std(why)))?;
        let model = std.interpreted().model();
        let faults: Vec<_> = model.mark_faults(&all_words()).collect();
        if !faults.is_empty() {
            return Err(Error(crate::error::Failed::Std(StdError::Marks(faults))));
        }
        fair_deliver::declared(model).map_err(|why| Error(crate::error::Failed::Std(why)))?;
        let declared = declarations.declared().flatten().copied();
        let every: Arc<[&'static DeclaredCode]> = language_codes().chain(declared).collect();
        Ok(Std {
            places: Arc::new(StdPlaces::of(&std)),
            language: Arc::clone(language),
            codes: every,
            loaded: std,
            declarations: declarations.clone(),
            imports: imports.into(),
            libraries,
            unregistered: unregistered.into(),
            each: fair_check::one_by_one,
            kept: None,
        })
    }

    /// This std, with the goals of each design read over it decided by `each`.
    /// The language starts no thread, so they are decided one after another
    /// where nothing is given.
    #[must_use]
    pub fn deciding_by(mut self, each: EachBelow) -> Std {
        self.each = each;
        self
    }

    /// What decides the goals of a design read over it.
    pub(crate) const fn each(&self) -> EachBelow {
        self.each
    }

    /// This std, with the check of each design read over it made from the
    /// nearest that `kept` holds, and kept there. A design the language makes
    /// to try a change starts from one too and is not kept. The language reads
    /// and writes no disk, so each check asks every goal where nothing is given.
    #[must_use]
    pub fn keeping_checks(mut self, kept: Arc<dyn KeepsChecks>) -> Std {
        self.kept = Some(kept);
        self
    }

    /// Where the checks of the designs read over it are kept.
    pub(crate) fn kept(&self) -> Option<&dyn KeepsChecks> {
        self.kept.as_deref()
    }

    /// The digest of the text it was read from, with the projects it imports.
    pub(crate) fn text_sum(&self) -> Digest {
        let modules: Vec<(&Name, &str)> = self.loaded.modules().collect();
        Digest::of(format!("{modules:?}{:?}", self.imports).as_bytes())
    }

    /// Std as read, which every design is read over.
    pub(crate) const fn loaded(&self) -> &fair_std::Std {
        &self.loaded
    }

    /// Where each of std's declarations is written.
    pub(crate) fn places(&self) -> &StdPlaces {
        &self.places
    }

    /// Whether `code` is one of the declarations it was loaded over.
    pub(crate) fn declares(&self, code: &'static DeclaredCode) -> bool {
        (self.declarations.declared()).any(|kind| kind.contains(&code))
    }

    /// The kinds of deliverable it was loaded over.
    #[must_use]
    pub fn kinds(&self) -> &Kinds {
        self.declarations.kinds()
    }

    /// The language reference on `topic`, as this std was loaded: the
    /// index, the grammar, every code of a finding with the declared ones
    /// among them, std's names, or a std module's source, the `deliver`
    /// module's with each kind's record.
    #[must_use]
    pub fn reference(&self, topic: &Topic) -> ReferencePart {
        ReferencePart(match &topic.0 {
            Topics::Index => {
                let mut out =
                    String::from("grammar: the grammar of the language, every form it reads\n");
                out.push_str(
                    "kinds: every kind of finding the check reports, with what each code is\n",
                );
                out.push_str(
                    "std: the names each std module declares, and the functions the check computes\n",
                );
                for (module, _) in self.modules() {
                    let _ = writeln!(out, "{STD}.{module}: the std module `{STD}.{module}`");
                }
                out
            }
            Topics::Grammar => self.language().reference(),
            Topics::Kinds => {
                let declared = self.declarations.declared().flatten().copied();
                let mut out = String::new();
                for code in language_codes().chain(declared) {
                    let _ = writeln!(out, "{code}: {}", code.says().trim());
                }
                out
            }
            Topics::Std => (self.names().iter()).fold(String::new(), |mut out, module| {
                let _ = writeln!(out, "{module}");
                out
            }),
            Topics::Module(module) => (self.modules().into_iter())
                .find(|(name, _)| *name == module.name().as_str())
                .map_or_default(|(_, text)| text.to_owned()),
        })
    }
}

/// A part of the language reference, in the language's words, which only [`Std::reference`] makes.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize)]
#[serde(transparent)]
pub struct ReferencePart(String);

impl std::fmt::Display for ReferencePart {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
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
        let Some(word) = word else {
            return Ok(Topic(Topics::Index));
        };
        let topic = match word.0.as_ref() {
            "grammar" => Some(Topic(Topics::Grammar)),
            "kinds" => Some(Topic(Topics::Kinds)),
            STD => Some(Topic(Topics::Std)),
            other => other
                .strip_prefix("std.")
                .and_then(|name| name.parse::<Name>().ok())
                .filter(|name| {
                    self.modules()
                        .iter()
                        .any(|(module, _)| *module == name.as_str())
                })
                .map(|name| Topic(Topics::Module(StdModule(name)))),
        };
        topic.ok_or_else(|| Error(crate::error::Failed::NoTopic(word.clone())))
    }

    /// Each module of std by its name and text, the `deliver` module's
    /// among them.
    fn modules(&self) -> Vec<(&str, &str)> {
        (self.loaded.modules())
            .map(|(module, text)| (module.as_str(), text))
            .collect()
    }

    /// The language every design is read and written by.
    pub(crate) const fn language(&self) -> &Arc<Language> {
        &self.language
    }

    /// The finding codes the language and the output targets in use
    /// declare, which an `accept` line may name.
    pub(crate) fn codes(&self) -> &[&'static DeclaredCode] {
        &self.codes
    }

    /// std's names: each module, with the records, enums, types, functions,
    /// effects, machines, components and interfaces it declares at its top,
    /// each kind in the order written, and the functions the check computes
    /// apart. Its `Display` is the one printer, a line of Markdown each.
    #[must_use]
    pub fn names(&self) -> Vec<StdModuleNames> {
        let model = self.loaded.interpreted().model();
        let mut out = Vec::new();
        for (module, _) in self.loaded.modules() {
            let Some(folder) = model.std_module(module) else {
                continue;
            };
            // The bare module's names vary with the project's kinds.
            if model.bare_module() == folder {
                continue;
            }
            let module = module.clone();
            let top: Vec<Declared<'_, Any>> = (model.declared::<Any>())
                .filter(|d| {
                    d.above() == Some(folder.any()) && d.as_kind::<kind::Module>().is_none()
                })
                .collect();
            let name = |d: &Declared<'_, Any>| d.name().clone();
            let computed =
                |d: &Declared<'_, Any>| d.as_kind::<kind::Fn>().is_some_and(|f| f.is_computed());
            let kinds = REFERENCE_KINDS
                .iter()
                .map(|&(kind, _)| {
                    let each = (top.iter()).filter(|d| d.kind() == kind && !computed(d));
                    (kind, each.map(name).collect::<Vec<_>>())
                })
                .filter(|(_, names)| !names.is_empty())
                .collect();
            out.push(StdModuleNames {
                module,
                kinds,
                computed: top.iter().filter(|d| computed(d)).map(name).collect(),
            });
        }
        out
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
        self.kinds
            .iter()
            .flat_map(|(_, names)| names)
            .chain(&self.computed)
    }

    /// Whether this module declares `name` at its top.
    #[must_use]
    pub fn declares(&self, name: &Name) -> bool {
        self.names().any(|one| one == name)
    }
}

/// The module's line of the reference: `` - `std.NAME`: records `a`, `b`; computed `c`. ``
impl fmt::Display for StdModuleNames {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names = |names: &[Name]| {
            let quoted: Vec<String> = names.iter().map(|name| format!("`{name}`")).collect();
            quoted.join(", ")
        };
        let label = |kind: SymbolKind| {
            REFERENCE_KINDS
                .iter()
                .find_map(|&(one, word)| (one == kind).then_some(word))
                .unwrap_or("")
        };
        let mut parts: Vec<String> = (self.kinds.iter())
            .map(|(kind, each)| format!("{} {}", label(*kind), names(each)))
            .collect();
        if !self.computed.is_empty() {
            parts.push(format!("computed {}", names(&self.computed)));
        }
        write!(f, "- `{STD}.{}`: {}.", self.module, parts.join("; "))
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
        let model = std.interpreted().model();
        let mut items = Vec::new();
        let mut modules = BTreeMap::new();
        for decl in model.declared::<Any>() {
            let Some(node) = decl.at() else {
                continue;
            };
            let span = model.span(node);
            items.push((span, decl.path()));
            modules
                .entry(span.file())
                .or_insert_with(|| decl.module().path());
        }
        StdPlaces {
            spans: SpanIndex::build(items),
            modules,
            root: model.std_root().path(),
        }
    }

    /// The declaration of std written over the first byte of `span`, the
    /// innermost, else the module of its file, else std itself.
    pub(crate) fn over(&self, span: Span) -> NodePath {
        self.spans
            .innermost(span)
            .map(|(path, _)| path.clone())
            .or_else(|| self.modules.get(&span.file()).cloned())
            .unwrap_or_else(|| self.root.clone())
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
        let file = FileId::of_std(0);
        let std_name = fair_base::fixed!(Name, "std");
        let outer = NodePath::under([std_name.clone()], fair_base::fixed!(Name, "outer"));
        let inner = NodePath::under(
            [std_name.clone(), fair_base::fixed!(Name, "outer")],
            fair_base::fixed!(Name, "inner"),
        );
        let outer_span = Span::between(file, 0, 40);
        let inner_span = Span::between(file, 0, 12);

        for entries in [
            [(outer_span, outer.clone()), (inner_span, inner.clone())],
            [(inner_span, inner.clone()), (outer_span, outer.clone())],
        ] {
            let places = StdPlaces {
                spans: SpanIndex::build(entries.clone()),
                modules: BTreeMap::new(),
                root: NodePath::under([], std_name.clone()),
            };
            let direct = SpanIndex::build(entries);

            let at_shared_start = Span::between(file, 0, 4);
            let inside_inner = Span::between(file, 4, 8);
            let past_inner = Span::between(file, 16, 20);

            assert_eq!(places.over(at_shared_start), inner);
            assert_eq!(
                direct.innermost(at_shared_start).map(|(p, _)| p.clone()),
                Some(inner.clone())
            );
            assert_eq!(places.over(inside_inner), inner);
            assert_eq!(
                direct.innermost(inside_inner).map(|(p, _)| p.clone()),
                Some(inner.clone())
            );
            assert_eq!(places.over(past_inner), outer);
            assert_eq!(
                direct.innermost(past_inner).map(|(p, _)| p.clone()),
                Some(outer.clone())
            );
        }
    }

    #[test]
    fn core_reads_design_is_answered_per_function() {
        assert!(!CoreNative::Reach.reads_design());

        let Ok(kinds) = fair_deliver::fixture::kinds() else {
            panic!("fixture kinds read");
        };
        let Ok(declarations) = Declarations::new(kinds, Vec::new()) else {
            panic!("declarations load");
        };
        let Ok(std) = Std::load(&declarations) else {
            panic!("std loads");
        };
        let model = std.loaded().interpreted().model();
        let vocab = model.vocab();
        let fn_by_name = |name: Name| {
            let Some(found) = model
                .declared::<kind::Fn>()
                .find(|decl| *decl.name() == name)
            else {
                panic!("std fn {name} not found");
            };
            found.id()
        };
        assert!(vocab.reads_design(fn_by_name(fair_base::fixed!(Name, "sees"))));
        assert!(!vocab.reads_design(fn_by_name(fair_base::fixed!(Name, "length"))));
        assert!(!vocab.reads_design(fn_by_name(fair_base::fixed!(Name, "reach"))));
        assert!(!vocab.reads_design(fn_by_name(fair_base::fixed!(Name, "spell_wire"))));
    }
}
