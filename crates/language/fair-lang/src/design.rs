//! A design: its files read into trees over std, which answer questions.
//! Its formatted texts come from the trees alone, and its diagnostics, its
//! model and its check from the stages after, each built once when first
//! asked. Every error is kept where it belongs: in the tree of the line
//! that did not read, or with the name that names nothing. Each file has
//! the one text it is written as.

use std::collections::BTreeMap;
use std::fmt;
use std::num::NonZeroU32;
use std::sync::{Arc, OnceLock};

use fair_base::{
    Cited, CitedText, DesignPath, Files, FolderPath, Located, Name, NodeKey, NodePath, PartKey,
    RepoDir, StatedFinding, TiedNode, Unreadable,
};
use fair_check::{Asking, ModelCheck};
use fair_deliver::{Deliverables, DeliveredDesign};
use fair_edit::{Described, DoubtedTarget, Keyed};
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::library::Delivered as _;
use fair_names::standard::StdError;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::value::{ModelNoValue, ModelValue};
use fair_sema::model::view::ViewLayout;

use crate::checked::{LanguageFindings, Unjoined};
use crate::declares::Declares;
use crate::uses::Uses;
use crate::{
    Checked, DesignChange, DesignFiles, DesignParts, DesignText, Error, Finding, FindingCites,
    FixedValue, Formatted, Ledger, Modelled, NodeLabel, NodeName, OpenItem, Part, Sheet, Shown,
    Std, costs, found, views,
};

/// One literal value stated by a `const` node.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum ConstLiteral {
    /// A text or a number, as it is written.
    Word(String),
    /// A duration, in whole milliseconds.
    Millis(i128),
}

impl fmt::Display for ConstLiteral {
    /// A duration is written in the largest unit it is a whole number of.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConstLiteral::Word(word) => f.write_str(word),
            ConstLiteral::Millis(ms) => {
                let units = [
                    (86_400_000, "d"),
                    (3_600_000, "h"),
                    (60_000, "m"),
                    (1000, "s"),
                ];
                let (size, unit) = (units.into_iter())
                    .find(|(size, _)| *ms != 0 && ms % size == 0)
                    .unwrap_or((1, "ms"));
                write!(f, "{}{unit}", ms / size)
            }
        }
    }
}

/// The evaluated value of a `const` node that evaluates to a literal or a
/// list or set of literals, as shown in diagnostics and checked against prose.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct ConstStated {
    shown: CitedText<Cited>,
    /// The literals stated by this constant.
    pub literals: Vec<ConstLiteral>,
}

impl fmt::Display for ConstStated {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&fair_base::Plainly(&self.shown), f)
    }
}

impl fair_base::TypedText for ConstStated {
    type Ref = Cited;

    fn render<T: fair_base::Render<Cited> + ?Sized>(&self, to: &mut T) -> fmt::Result {
        self.shown.render(to)
    }
}

/// The files of one design, read into trees over std. It answers each
/// question from the stages that question reads, and builds each of those
/// stages once, when it is first asked. A view takes what a caller knows
/// beside the design through `Notes`.
#[derive(Clone)]
pub struct Design {
    pub(crate) read: Arc<DesignRead>,
}

struct BareDesign {
    interpreted: Interpreted,
}

/// A design's `.fair` files and ids table, read and keyed, and the stages
/// built of them that the checks and the views read.
pub(crate) struct DesignRead {
    std: Std,
    /// The files read and keyed, with the parts and the outline.
    keyed: Keyed,
    /// The files through every stage over std, with std's natives and no
    /// deliverables yet, built when first asked.
    designed: OnceLock<BareDesign>,
    /// The post-modelling stage: interpretation bound to resolved deliverables,
    /// built once when first asked.
    delivered: OnceLock<DeliveredDesign>,
    /// Every name the design's own files write, built when first asked.
    uses: OnceLock<Uses>,
    /// The check as the facade's values, with what its ledger says.
    found: OnceLock<(Unjoined, Ledger)>,
    /// What the cost check reads of each command `via cost.budget`,
    /// computed without running the full design check and proof ledger.
    costs: OnceLock<Vec<costs::Placed>>,
    /// What the std the design reads lacks of what the readers read, which
    /// the load of std rules out, shown as a finding.
    fault: OnceLock<StdError>,
    /// What each node rests on that the design leaves open.
    pub(crate) marks: OnceLock<views::Marks>,
    /// The nodes a ties table is written against.
    pub(crate) tied: OnceLock<BTreeMap<NodeKey, TiedNode>>,
}

impl fmt::Debug for Design {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let files: Vec<&DesignPath> = self.files().paths().collect();
        f.debug_struct("Design")
            .field("files", &files)
            .finish_non_exhaustive()
    }
}

impl Design {
    /// The language version declared by this design (`project.fair`), if valid.
    #[must_use]
    pub fn version(&self) -> Option<crate::LanguageVersion> {
        self.read.keyed.version()
    }

    /// Whether this design's `project.fair` or `meta/ids.tsv` failed its exact-match version check.
    #[must_use]
    pub fn has_version_mismatch(&self) -> bool {
        self.read.keyed.has_version_mismatch()
    }

    /// Reads `files`, each the text of the file at its path, and follows
    /// the ids table to each node's key. A file is read whole whatever it
    /// holds: a line that does not read keeps its place in the file's tree
    /// and holds its error.
    #[must_use]
    pub fn load(std: &Std, files: DesignFiles) -> Design {
        let keyed = Keyed::read(std.language(), files);
        Design::of(std.clone(), keyed)
    }

    /// Reads `files` like [`Design::load`], allowing any `deliver.<kind>` declarations whose
    /// kind is not registered in `std` to check as open placeholder deliverables with a note
    /// rather than failing name resolution.
    ///
    /// # Errors
    /// [`Error::Std`] when reloading `std` with the discovered placeholder kinds fails.
    pub fn load_allowing_unregistered(std: &Std, files: DesignFiles) -> Result<Design, Error> {
        let keyed = Keyed::read(std.language(), files);
        let unregistered = unregistered_deliverable_kinds(&keyed, std.kinds());
        let std = std.with_unregistered(&unregistered)?;
        Ok(Design::of(std, keyed))
    }

    /// Reads every `.fair` file and the ids table under the design folder from `files`.
    ///
    /// # Errors
    /// A design file under the design folder does not read or is not UTF-8.
    pub fn read(std: &Std, files: &(impl Files + ?Sized)) -> Result<Design, Unreadable> {
        Design::read_in(std, files, &RepoDir::from(&FolderPath::top()))
    }

    /// Reads every `.fair` file and the ids table under `dir` from `files`.
    ///
    /// # Errors
    /// A design file under `dir` does not read or is not UTF-8.
    pub fn read_in(
        std: &Std,
        files: &(impl Files + ?Sized),
        dir: &RepoDir,
    ) -> Result<Design, Unreadable> {
        let files = DesignFiles::read_from(files, dir)?;
        Ok(Design::load(std, files))
    }

    /// Reads every `.fair` file and the ids table under `dir` from `files`, allowing
    /// unregistered `deliver.<kind>` declarations as open placeholders.
    ///
    /// # Errors
    /// A design file under `dir` cannot be read, or reloading `std` fails.
    pub fn read_in_allowing_unregistered(
        std: &Std,
        files: &(impl Files + ?Sized),
        dir: &RepoDir,
    ) -> Result<Result<Design, Error>, Unreadable> {
        let files = DesignFiles::read_from(files, dir)?;
        Ok(Design::load_allowing_unregistered(std, files))
    }

    /// Deliverable kind names declared in this design that were not registered in `std`.
    #[must_use]
    pub fn unregistered_deliverables(&self) -> &[Name] {
        self.read.std.unregistered()
    }

    /// Reloads this design from `files`, reading only changed design files when
    /// `files` carries [`fair_base::FileChanges`] and returning this design
    /// unchanged when no design text file changed.
    ///
    /// # Errors
    /// A changed design file under the design folder does not read or is not UTF-8.
    pub fn reload(&self, files: &(impl Files + ?Sized)) -> Result<Design, Unreadable> {
        let dir = RepoDir::from(&FolderPath::top());
        match self.files().reload(files, &dir)? {
            None => Ok(self.clone()),
            Some(updated) => Ok(self.load_again(updated)),
        }
    }

    /// Reads `files` as the design this one has become. A file at a path
    /// this design knows keeps its id, so what names a node by its file
    /// still names it after a file is added or removed.
    #[must_use]
    pub(crate) fn load_again(&self, files: DesignFiles) -> Design {
        Design::of(self.read.std.clone(), self.read.keyed.again(files))
    }

    fn of(std: Std, keyed: Keyed) -> Design {
        let read = DesignRead {
            std,
            keyed,
            designed: OnceLock::new(),
            delivered: OnceLock::new(),
            uses: OnceLock::new(),
            found: OnceLock::new(),
            costs: OnceLock::new(),
            fault: OnceLock::new(),
            marks: OnceLock::new(),
            tied: OnceLock::new(),
        };
        Design {
            read: Arc::new(read),
        }
    }

    /// Its files read, keyed, and the model, parts and names read of them.
    pub(crate) fn keyed(&self) -> &Keyed {
        &self.read.keyed
    }

    /// Its files as they were read.
    pub(crate) fn sheets(&self) -> impl Iterator<Item = Sheet<'_>> + Clone {
        self.read.keyed.sheets()
    }

    /// Each hole a node leaves its value or definition as, as an open item.
    fn holes(&self) -> Vec<OpenItem> {
        self.keyed()
            .holes()
            .map(|(part, node)| {
                OpenItem::hole((part, self.files().home()), node, self.resting(node.key))
            })
            .collect()
    }

    /// The nodes that rest on the node `key`, and the must rules among
    /// them, `(nodes, must_rules)`.
    pub(crate) fn resting(&self, key: NodeKey) -> (usize, usize) {
        let resting = self.uses().reaching([key]);
        let must = |at: &&NodeKey| **at != key && self.node(**at).is_some_and(|node| node.must);
        let must_rules = resting.iter().filter(must).count();
        (resting.len().saturating_sub(1), must_rules)
    }

    /// The language it was read over.
    #[must_use]
    pub fn std(&self) -> &Std {
        &self.read.std
    }

    /// The `.fair` files and ids table it was read from.
    #[must_use]
    pub fn files(&self) -> &DesignFiles {
        self.read.keyed.files()
    }

    /// The design files with a line that does not read.
    #[must_use]
    pub fn unread(&self) -> &[DesignPath] {
        self.read.keyed.unread()
    }

    /// How the node `key` reads in text a person reads and writes nothing
    /// back from, such as a generated document: its path, or the nearest
    /// named node above it and its head line. [`Design::shown`] gives the
    /// name a reader writes back.
    #[must_use]
    pub fn label(&self, key: NodeKey) -> Option<&NodeLabel> {
        self.node(key).map(|node| &node.label)
    }

    /// The keyed node `key` as a part.
    #[must_use]
    pub fn node(&self, key: NodeKey) -> Option<&fair_edit::NodePart> {
        self.part(&PartKey::Section(key))?.as_node()
    }

    /// Where the keyed node `key` is written, with the name it is shown by.
    pub(crate) fn located(&self, key: NodeKey) -> Option<(Located, Option<NodePath>)> {
        let part = self.part(&PartKey::Section(key))?;
        let node = part.as_node()?;
        Some((part.at(), node.label.path().cloned()))
    }

    /// The part `key`.
    #[must_use]
    pub fn part(&self, key: &PartKey) -> Option<&Part> {
        self.read_parts().get(key)
    }

    /// Every part: each keyed node and each folder.
    #[must_use]
    pub fn parts(&self) -> &[Part] {
        self.read_parts().all()
    }

    /// The parts of the file `file`.
    #[must_use]
    pub(crate) fn parts_in(&self, file: &DesignPath) -> &[Part] {
        self.read_parts().of_file(file)
    }

    /// What changed from `before` to this design, part by part.
    #[must_use]
    pub fn changes(&self, before: &Design) -> Vec<Described> {
        let keyed = &self.read.keyed;
        keyed.changes(|| self.modelled(), &before.read.keyed, || before.modelled())
    }

    /// The nodes added, changed or removed from `before` to this design: the keys of [`Design::changes`], and each node with a name that stands for something else now, such as one a `use` line brings from another folder.
    #[must_use]
    pub fn changed_nodes(&self, before: &Design) -> std::collections::BTreeSet<NodeKey> {
        if self.files() == before.files() {
            return std::collections::BTreeSet::new();
        }
        let mut changed = crate::same::read_anew(before, self);
        changed.extend(self.changes(before).iter().filter_map(Described::node_key));
        changed
    }

    /// Whether the edit from `before` to this design changes the settings of its deliverables alone: both read whole, some part changed, and each part that changed is a node that declares a deliverable in one of the two.
    #[must_use]
    pub fn changes_only_deliverables(&self, before: &Design) -> bool {
        if !self.unread().is_empty() || !before.unread().is_empty() {
            return false;
        }
        let declares: std::collections::BTreeSet<NodeKey> = (before.deliverables().iter())
            .chain(self.deliverables().iter())
            .map(|deliverable| deliverable.key)
            .collect();
        let changes = self.changes(before);
        !changes.is_empty()
            && (changes.iter())
                .all(|change| change.node_key().is_some_and(|key| declares.contains(&key)))
            && crate::same::read_anew(before, self).is_subset(&declares)
    }

    /// Whether this design's model has been built.
    #[cfg(feature = "fixture")]
    #[must_use]
    pub fn is_modelled(&self) -> bool {
        self.read.designed.get().is_some()
    }

    /// Each deliverable the design declares, with its kind, path, resolved
    /// scope and fields, and each check with the deliverable it belongs to.
    #[must_use]
    pub fn deliverables(&self) -> &Deliverables {
        self.delivered().deliverables()
    }

    /// The post-modelling stage: deliverables resolved in `designed`,
    /// and the interpretation bound to those deliverables.
    fn delivered(&self) -> &DeliveredDesign {
        self.read.delivered.get_or_init(|| {
            let bare = self.designed();
            let read = self.declares().delivery(self.std().kinds());
            let read = read.unwrap_or_else(|why| {
                let _ = self.read.fault.set(why);
                Deliverables::default()
            });
            let deliverables = Arc::new(read);
            DeliveredDesign::new(&bare.interpreted, deliverables)
        })
    }

    /// The design read with its keys and its model.
    fn declares(&self) -> Declares<'_> {
        Declares {
            keyed: &self.read.keyed,
            within: &self.designed().interpreted,
            uses: self.uses(),
        }
    }

    fn read_parts(&self) -> &DesignParts {
        self.read.keyed.parts()
    }

    /// The design through every stage, each over std, with std's natives
    /// and no deliverables, which the deliverables are read in.
    fn designed(&self) -> &BareDesign {
        (self.read.designed).get_or_init(|| {
            let std = &self.read.std;
            let parsed = self.read.keyed.parsed().clone();
            let designed = std.loaded().design(std.codes(), parsed);
            BareDesign {
                interpreted: designed.interpreted,
            }
        })
    }

    /// The design through every stage, each over std, with its
    /// deliverables: what the checks read.
    pub(crate) fn interpreted(&self) -> &Interpreted {
        self.delivered().interpreted()
    }

    /// The bare interpreted design (matching `modelled()` and `uses()`).
    pub(crate) fn bare_interpreted(&self) -> &Interpreted {
        &self.designed().interpreted
    }

    /// The design through every stage, each over std.
    #[must_use]
    pub(crate) fn modelled(&self) -> &Modelled {
        self.designed().interpreted.model()
    }

    /// Every question the checks ask of the design, as data a reader outside
    /// the checker can prove or refute.
    ///
    /// # Errors
    /// When std lacks a declaration the checks read.
    pub fn questions(&self) -> Result<fair_core::question::Questions, Error> {
        Ok(self.recorded_questions()?.0)
    }

    /// [`Self::questions`], with the place of each goal's row in the ledger.
    fn recorded_questions(&self) -> Result<(fair_core::question::Questions, Vec<usize>), Error> {
        let mut recorder = fair_core::Recorder::over(self.interpreted());
        let mut rows = Vec::new();
        fair_check::goals(self, &mut |asked| {
            rows.push(asked.row);
            recorder.goal(asked.goal, found::goal_place(self, &asked));
        })
        .map_err(|err| Error(crate::error::Failed::Std(err)))?;
        Ok((recorder.recorded(), rows))
    }

    /// [`Self::questions`], each goal with what the checker decides of it, for
    /// a reader that decides them itself and compares.
    ///
    /// # Errors
    /// When std lacks a declaration the checks read, or the checker has no
    /// row for a goal recorded.
    pub fn judged_questions(&self) -> Result<fair_core::question::Questions, Error> {
        let (mut questions, places) = self.recorded_questions()?;
        let rows = self.ledger().rows();
        for (goal, place) in questions.goals.iter_mut().zip(places) {
            let Some(row) = rows.get(place) else {
                let (decided, recorded) = (rows.len(), place);
                return Err(Error(crate::error::Failed::NoRow { decided, recorded }));
            };
            let verdict = match row.outcome() {
                // Its questions ask of every state the rules allow.
                crate::RowOutcome::Holds(crate::EvidenceKind::Runs) => "holds along every run",
                crate::RowOutcome::Holds(_) => "holds",
                crate::RowOutcome::Breaks => "breaks",
                crate::RowOutcome::Undecided(_) => "undecided",
                crate::RowOutcome::Faulted => "faulted",
                crate::RowOutcome::Assumed
                | crate::RowOutcome::OfCall
                | crate::RowOutcome::NotAsked => "not asked",
            };
            goal.verdict = vec![verdict.to_owned()];
        }
        Ok(questions)
    }

    /// Questions whose answers are known: that calls of each function of the
    /// design, and of std's where `with_std`, give what evaluation gives
    /// them, at most `each` of one function. A reader of questions that does
    /// not find them so gives a form another meaning.
    #[must_use]
    pub fn known_questions(&self, with_std: bool, each: usize) -> fair_core::question::Questions {
        crate::samples::questions(self.bare_interpreted(), with_std, each)
    }

    /// The laws of std a question may be given, as the facts of one question.
    #[must_use]
    pub fn std_law_questions(&self) -> fair_core::question::Questions {
        let mut recorder = fair_core::Recorder::over(self.bare_interpreted());
        recorder.std_laws();
        recorder.recorded()
    }

    /// Every name the design's own files write, read once.
    pub(crate) fn uses(&self) -> &Uses {
        (self.read.uses).get_or_init(|| Uses::new(&self.read.keyed, self.modelled()))
    }

    /// Each keyed node named by `key`'s own lines, together with its enclosing ancestor nodes.
    pub fn reads_and_ancestors(&self, key: NodeKey) -> impl Iterator<Item = NodeKey> + '_ {
        self.uses()
            .reads(key)
            .flat_map(|target| std::iter::once(target).chain(self.keyed().ancestors(target)))
    }

    /// The keyed nodes other than `key` whose own lines name `key` or one of its members.
    pub fn readers(&self, key: NodeKey) -> impl Iterator<Item = NodeKey> + '_ {
        self.uses().readers(key)
    }

    /// Each field of `key` that a keyed node other than `key` names in its own lines, with those nodes.
    #[must_use]
    pub fn field_readers(
        &self,
        key: NodeKey,
    ) -> BTreeMap<Name, std::collections::BTreeSet<NodeKey>> {
        let is_field = |node| {
            (self.modelled().named_at(node))
                .is_some_and(|decl| decl.as_kind::<kind::Field>().is_some())
        };
        let mut readers: BTreeMap<Name, std::collections::BTreeSet<NodeKey>> = BTreeMap::new();
        for one in self.uses().all() {
            if !one.declares
                && one.to == Some(key)
                && let Some(within) = one.within.filter(|within| *within != key)
                && is_field(one.node)
            {
                readers
                    .entry(one.written.clone())
                    .or_default()
                    .insert(within);
            }
        }
        readers
    }

    /// The declaration the keyed node `key` declares.
    pub(crate) fn declared(&self, key: NodeKey) -> Option<Declared<'_, Any>> {
        self.modelled().declared_at(self.uses().node(key)?)
    }

    /// The evaluated value of the `const` node `key` and the text or number
    /// literals it states, when it evaluates to a literal or a list or set of
    /// literals.
    #[must_use]
    pub fn const_stated(&self, key: NodeKey) -> Option<ConstStated> {
        let (decl, _, value) = self.const_evaluated(key)?;
        let value = value.ok()?;
        let model = self.delivered().interpreted().model();
        let &ty = model.signed().sigs().of(decl.id()).ok()?;
        if let Some(millis) = fair_interp::vectors::stated_millis(model, &value, ty) {
            let literals: Vec<_> = millis.into_iter().map(ConstLiteral::Millis).collect();
            let words: Vec<String> = literals.iter().map(ToString::to_string).collect();
            return Some(ConstStated {
                shown: CitedText::from(&words.join(", ")),
                literals,
            });
        }
        let literals = (value.raw().literals()?.into_iter())
            .map(|literal| ConstLiteral::Word(literal.to_string()))
            .collect();
        Some(ConstStated {
            shown: value.said(),
            literals,
        })
    }

    /// The value the design fixes of the `const` node `key`, in the forms a reader of code states
    /// a constant in; none where `key` declares no const or the design leaves its value open.
    #[must_use]
    pub fn fixed_value(&self, key: NodeKey) -> Option<FixedValue> {
        let (decl, root, value) = self.const_evaluated(key)?;
        if crate::reach::left_open(root) {
            return None;
        }
        let model = self.delivered().interpreted().model();
        let &ty = model.signed().sigs().of(decl.id()).ok()?;
        Some(fair_interp::vectors::fixed_value(model, &value, ty))
    }

    /// The `const` the node `key` declares, its body, and the body's value as the interpreter
    /// computes it.
    fn const_evaluated(
        &self,
        key: NodeKey,
    ) -> Option<(
        Declared<'_, kind::Const>,
        fair_terms::TermRef<'_>,
        Result<ModelValue<'_>, ModelNoValue<'_>>,
    )> {
        let delivered = self.delivered().interpreted();
        let decl =
            (delivered.model().declared_at(self.uses().node(key)?)?).as_kind::<kind::Const>()?;
        let root = decl.sound()?.root();
        let value = fair_interp::eval::Eval::over(delivered).value(root);
        Some((decl, root, value))
    }

    /// Evaluates a concrete `.fair` expression `expr` in the scope of `folder`
    /// (with optional `use ...` header lines in `uses`) using `fair-interp`
    /// and returns its canonical printed value.
    ///
    /// # Errors
    /// Returns a human-readable message when the expression fails to parse,
    /// elaborate, typecheck, or evaluate to a concrete value.
    pub fn eval_expr_in(
        &self,
        folder: &FolderPath,
        uses: &[String],
        expr: &str,
    ) -> Result<String, String> {
        use fair_base::Parts as _;
        use fair_form::Format as _;

        let mut files = self.files().clone();
        let stem = fair_base::fixed!(Name, "fair_eval_probe");
        let path = DesignPath::of(folder, &stem);
        let mut source = String::from("# fair\n");
        for line in uses {
            source.push_str(line);
            source.push('\n');
        }
        source.push_str("fn fair_eval_probe(fair_eval_unit: bool) = ((");
        source.push_str(expr);
        source.push_str(") = (");
        source.push_str(expr);
        source.push_str("))\n");
        let text = fair_edit::DesignText::read_bytes(source.as_bytes())
            .map_err(|e| format!("invalid eval source: {e}"))?;
        files.put(&fair_base::TextFile::Fair(path), text);
        let temp = Design::load(self.std(), files);
        let probe_path = NodePath::under(folder.names().iter().cloned(), stem);
        let delivered = temp.delivered().interpreted();
        let Some((node_ref, _)) = delivered.model().selected(&probe_path) else {
            return Err(format!("failed to resolve eval probe `{probe_path}`"));
        };
        let Some(decl) = delivered
            .model()
            .declared_at(node_ref)
            .and_then(Declared::as_kind::<kind::Fn>)
        else {
            return Err("eval probe did not elaborate as a fn".to_owned());
        };
        let Some(sound) = delivered.model().bodies().open(decl.id()).ok().flatten() else {
            let notes: Vec<String> = temp
                .unjoined()
                .findings()
                .map(ToString::to_string)
                .filter(|s| s.contains("fair_eval_probe"))
                .collect();
            let detail = if notes.is_empty() {
                String::new()
            } else {
                format!(": {}", notes.join("; "))
            };
            return Err(format!("expression failed to typecheck `{expr}`{detail}"));
        };
        let target = sound
            .root()
            .form()
            .all_parts()
            .into_iter()
            .next()
            .ok_or_else(|| format!("eval probe did not elaborate equality for `{expr}`"))?;
        let value = fair_interp::eval::Eval::over(delivered)
            .value(target)
            .map_err(|e| format!("evaluation failed for `{expr}`: {e:?}"))?;
        Ok(fair_base::Plainly(&value.said()).to_string())
    }

    /// Evaluates a batch of concrete `.fair` expressions in the same `(folder, uses)` scope,
    /// loading the temporary probe design once for the whole batch.
    #[must_use]
    pub fn eval_exprs_in(
        &self,
        folder: &FolderPath,
        uses: &[String],
        exprs: &[&str],
    ) -> Vec<Result<String, String>> {
        if exprs.is_empty() {
            return Vec::new();
        }
        if exprs.len() == 1 {
            return vec![self.eval_expr_in(folder, uses, exprs[0])];
        }
        let probed = self.probed(&[crate::probes::ProbeGroup {
            folder,
            uses,
            exprs: (exprs.iter())
                .map(|&expr| crate::probes::Probe { expr, ty: None })
                .collect(),
        }]);
        let delivered = probed.design.delivered().interpreted();
        let mut eval = fair_interp::eval::Eval::over(delivered);
        (exprs.iter().enumerate())
            .map(|(index, expr)| {
                let value = probed.with_expr(delivered.model(), index, |target| {
                    eval.value(target)
                        .map(|value| fair_base::Plainly(&value.said()).to_string())
                        .map_err(|e| format!("evaluation failed for `{expr}`: {e:?}"))
                });
                value
                    .map_err(|why| format!("{why} (`{expr}`)"))
                    .and_then(|value| value)
            })
            .collect()
    }

    /// The design's check: what every check of the language finds, each a
    /// finding keyed by node keys and names, its diagnostics among them,
    /// and the findings `stated` that the crates above the language state
    /// of the design, with each accept and expect the design declares
    /// applied once over them all. Against `base`, the design at a fork, it finds what
    /// each folder's interface changed. A tool with no findings of its own
    /// states none.
    #[must_use]
    pub fn check(
        &self,
        base: Option<&Design>,
        stated: Vec<StatedFinding<FindingCites>>,
    ) -> Checked {
        self.check_with_limits(base, stated, crate::ProverLimits::defaults())
    }

    /// The design's check with custom solver work and timeline point budgets.
    #[must_use]
    pub fn check_with_limits(
        &self,
        base: Option<&Design>,
        stated: Vec<StatedFinding<FindingCites>>,
        limits: crate::ProverLimits,
    ) -> Checked {
        let found = if limits.is_default() {
            self.unjoined().clone()
        } else {
            self.compute_found(limits).0
        };
        self.checked(found, base, stated)
    }

    /// Makes the design's check from what `last`, an earlier check, showed: it
    /// asks only the goals that did not hold there or a change since reaches.
    /// Everything the check says is what it says with every goal asked. Gives
    /// how many goals it took from `last`, none where the design is checked
    /// already or where the reach of the change is not known.
    #[must_use]
    pub fn check_since(&self, last: &Shown) -> usize {
        let Some(asking) = Asking::of(self).ok().filter(|_| !self.has_found()) else {
            return 0;
        };
        let still = last.still(self, &asking).unwrap_or_default();
        let taken = still.len();
        let limits = crate::ProverLimits::defaults();
        let checked = asking.checked(limits, self.std().each(), still);
        let _ = self.read.found.set(self.found_of(Ok(checked)));
        taken
    }

    /// What the design's check shows, for the check of a later change of the
    /// design to start from. None where a file of the design does not read.
    #[must_use]
    pub fn check_shown(&self) -> Option<Shown> {
        Shown::of(self)
    }

    /// The design's check of the node or folder `path` names alone: of the
    /// findings of [`Design::check`], those [`Checked::scope`] of `path` gives
    /// and those that keep a file from being read. It decides only the goals
    /// such a finding can come from, and says nothing of what the design leaves
    /// open. Of a path that names nothing it finds nothing, and its
    /// [`Checked::scope`] says so.
    #[must_use]
    pub fn check_on(
        &self,
        path: &NodePath,
        base: Option<&Design>,
        stated: Vec<StatedFinding<FindingCites>>,
    ) -> Checked {
        let Ok(region) = self.region_of(path) else {
            let nothing = LanguageFindings::of(self, Vec::new());
            return Unjoined::new(nothing, Vec::new()).joined(self, Vec::new());
        };
        let lines = self.lines_of(&region);
        let checked = if self.has_found() || lines.is_empty() {
            self.check(base, stated)
        } else {
            let selection = fair_check::GoalSelection::PlacesOnly(lines);
            let [found] = Design::findings_selected([(self, &selection)]);
            self.checked(Unjoined::new(found, Vec::new()), base, stated)
        };
        checked.on(&region)
    }

    /// The check that `found` makes with what `base` and `stated` add to it.
    fn checked(
        &self,
        mut found: Unjoined,
        base: Option<&Design>,
        stated: Vec<StatedFinding<FindingCites>>,
    ) -> Checked {
        if let Some(base) = base {
            let paired = Pairs { base, now: self };
            let changed = fair_check::interfaces(base, self, &paired);
            found.add(LanguageFindings::of(
                self,
                changed.findings().map(|one| found::finding(&one)),
            ));
        }
        let stated = self.placed(stated);
        found.joined(self, stated)
    }

    /// Each error of what the design says that is found with no goal asked of the prover: what does
    /// not read, name, type or fit together. A design with none can still break a rule. A node
    /// with no key and a fault of the ids table are not among them, as neither changes what the
    /// design says.
    #[must_use]
    pub fn errors(&self) -> Vec<Finding> {
        let staged = fair_check::staged(self);
        let found = staged.iter().map(|one| found::finding(&one));
        let errors = found.filter(|one| one.severity().is_error());
        LanguageFindings::of(self, errors).into_vec()
    }

    /// The findings a crate above the language stated, each placed in this design, keyed and weighed, with no other check's findings and no accept or expect applied.
    #[must_use]
    pub fn placed(&self, stated: Vec<StatedFinding<FindingCites>>) -> Vec<Finding> {
        (stated.into_iter())
            .map(|one| Finding::stated(self, one))
            .collect()
    }

    /// The design folders whose names a file of `folder` imports by a `use`
    /// line, std's modules left out, each with the folder of the member of
    /// a grouping deliverable whose scope holds it, where one does: the one
    /// read of a folder's imports and of a folder's member, which the
    /// deliverables' rules read too.
    ///
    /// # Errors
    /// [`Error::NoFolder`] where `folder` is no folder of the design.
    pub fn imports(
        &self,
        folder: &FolderPath,
    ) -> Result<BTreeMap<FolderPath, Option<FolderPath>>, Error> {
        if self.part(&PartKey::Folder(folder.clone())).is_none() {
            return Err(Error(crate::error::Failed::NoFolder(folder.clone())));
        }
        let delivered = self.deliverables();
        let folders = self.designed().interpreted.folders();
        let imported = folders.map_or_else(std::collections::BTreeSet::new, |folders| {
            folders.imports(folder)
        });
        Ok((imported.into_iter())
            .map(|one| {
                let member = delivered.member_of(&one).cloned();
                (one, member)
            })
            .collect())
    }

    /// What the design leaves open, the most reached first.
    #[must_use]
    pub fn open(&self) -> &[OpenItem] {
        self.found().0.open()
    }

    /// What the language's own checks find, with no accept applied.
    pub(crate) fn unjoined(&self) -> &Unjoined {
        &self.found().0
    }

    /// Runs the prover with per-goal profiling enabled and `limits`, optionally
    /// filtering goals before proving by substring on file location or enclosing node path.
    ///
    /// # Errors
    /// When std lacks a required check declaration.
    pub(crate) fn profile(
        &self,
        filter: Option<&str>,
        limits: crate::ProverLimits,
    ) -> Result<Vec<found::ProfileRow>, Error> {
        let checked = fair_check::check_profiled(self, limits, fair_check::one_by_one, |span| {
            filter.is_none_or(|needle| found::matches_filter(self, span, needle))
        })
        .map_err(|err| Error(crate::error::Failed::Std(err)))?;
        Ok(checked.rows().map(|row| found::profile_row(&row)).collect())
    }

    /// What the check's ledger says of each goal, from the render that
    /// gave the check's findings.
    #[must_use]
    pub fn ledger(&self) -> &Ledger {
        &self.found().1
    }

    /// What the check's ledger says of each goal under `limits`.
    pub(crate) fn ledger_with_limits(&self, limits: crate::ProverLimits) -> Ledger {
        if limits.is_default() {
            self.ledger().clone()
        } else {
            self.compute_found(limits).1
        }
    }

    /// What the cost check reads of each command `via cost.budget`.
    pub(crate) fn costed(&self) -> &[costs::Placed] {
        self.read
            .costs
            .get_or_init(|| match fair_check::costs(self) {
                Ok(costed) => costed
                    .iter()
                    .filter_map(|cost| costs::placed(self, cost))
                    .collect(),
                Err(why) => {
                    let _ = self.read.fault.set(why);
                    Vec::new()
                }
            })
    }

    /// The check and its ledger as the facade's values, made once with default limits.
    fn found(&self) -> &(Unjoined, Ledger) {
        self.read
            .found
            .get_or_init(|| self.compute_found(crate::ProverLimits::defaults()))
    }

    /// Whether the default-limits full check has already been computed on this design.
    pub(crate) fn has_found(&self) -> bool {
        self.read.found.get().is_some()
    }

    /// Whether `self` and `other` were loaded over the same [`Std`] instance.
    pub(crate) fn same_std(&self, other: &Design) -> bool {
        self.read.std.same(&other.read.std)
    }

    /// Runs the language check of each design of `asked`, proving only goals
    /// matched by its selection, returning only language findings without open
    /// items, ledger rows, or cost tables. The std of the first decides the
    /// goals of all.
    pub(crate) fn findings_selected<const N: usize>(
        asked: [(&Design, &fair_check::GoalSelection); N],
    ) -> [LanguageFindings; N] {
        let each = (asked.first()).map_or(fair_check::one_by_one as _, |(one, _)| one.std().each());
        let mut designs = asked.into_iter().map(|(design, _)| design);
        fair_check::findings_selected(asked, each).map(|found| {
            let Some(design) = designs.next() else {
                unreachable!("one is found for each design asked")
            };
            let findings = match found {
                Ok(core) => core.iter().map(|one| found::finding(&one)).collect(),
                Err(why) => {
                    let _ = design.read.fault.set(why);
                    Vec::new()
                }
            };
            design.finalize_findings(findings)
        })
    }

    /// Computes the language check and ledger under `limits`.
    fn compute_found(&self, limits: crate::ProverLimits) -> (Unjoined, Ledger) {
        self.found_of(fair_check::check_with_limits(
            self,
            limits,
            self.std().each(),
        ))
    }

    /// The check `core` of this design and its ledger as the facade's values.
    fn found_of(&self, core: Result<ModelCheck<'_, Design>, StdError>) -> (Unjoined, Ledger) {
        let (findings, mut open, rows) = match core {
            Ok(core) => {
                let _ = self.read.costs.get_or_init(|| {
                    (core.costs().iter())
                        .filter_map(|cost| costs::placed(self, cost))
                        .collect()
                });
                (
                    core.findings().map(|one| found::finding(&one)).collect(),
                    core.open().map(|item| found::open(&item)).collect(),
                    core.rows().map(|row| found::row(&row)).collect(),
                )
            }
            Err(why) => {
                let _ = self.read.fault.set(why);
                (Vec::new(), Vec::new(), Vec::new())
            }
        };
        open.extend(self.holes());
        open.sort_by(|a, b| {
            (b.nodes.cmp(&a.nodes))
                .then_with(|| a.at.cmp(&b.at))
                .then_with(|| a.kind.cmp(&b.kind))
                .then_with(|| a.place.cmp(&b.place))
        });
        let findings = self.finalize_findings(findings);
        (Unjoined::new(findings, open), Ledger { rows })
    }

    fn finalize_findings(&self, mut findings: Vec<Finding>) -> LanguageFindings {
        findings.extend(found::followed(self));
        let home = self.files().home();
        findings
            .extend((self.read.fault.get().into_iter()).map(|why| Finding::std_fault(why, home)));
        if !self.read.std.unregistered().is_empty() {
            for (at, place, kind) in unregistered_deliverable_sites(self) {
                findings.push(Finding::unregistered_deliverable((&at, home), place, &kind));
            }
        }
        LanguageFindings::of(self, findings)
    }

    /// Each file whose stored spelling differs from its one text, and the
    /// ids table with a key minted for every node that has none, from the
    /// seed of its files. The table follows the nodes as fmt writes them.
    /// Edited unnamed nodes keep their keys by their places in `since`, the
    /// design as it last stood.
    ///
    /// # Errors
    /// Where a file does not read, so fmt writes nothing.
    pub fn fmt(&self, since: Option<&Design>) -> Result<DesignChange, Error> {
        self.formatted(since, None)
    }

    /// What [`Design::fmt`] writes where `named` holds every key that something
    /// outside the design names, such as a tie. Rows that several changed nodes
    /// could take, and that `named` holds none of, go, and those nodes get keys
    /// of their own, since no one knows them by the old.
    ///
    /// # Errors
    /// Where a file does not read, so fmt writes nothing.
    pub fn fmt_known(
        &self,
        since: Option<&Design>,
        named: &std::collections::BTreeSet<NodeKey>,
    ) -> Result<DesignChange, Error> {
        self.formatted(since, Some(named))
    }

    fn formatted(
        &self,
        since: Option<&Design>,
        named: Option<&std::collections::BTreeSet<NodeKey>>,
    ) -> Result<DesignChange, Error> {
        let formatted: Formatted = (self.read.keyed)
            .fmt(since.map(Design::keyed), named)
            .map_err(Error::edit)?;
        Ok(DesignChange::formatted(formatted))
    }

    /// What `change` leaves in doubt: a finding for each node that could own
    /// any of several rows of the ids table, so it has no key.
    #[must_use]
    pub fn doubts_after(&self, change: &DesignChange) -> Vec<Finding> {
        let after = self.load_again(change.onto(self.files()));
        (found::followed(&after))
            .filter(|found| {
                found.key().code == fair_names::codes::NamesCode::RowAmbiguous.declared()
            })
            .collect()
    }

    /// The ids table [`Design::fmt`] writes, its files left as they are, so
    /// a node no row keys has the key fmt mints it: nothing where the table
    /// it holds keys every node already.
    ///
    /// # Errors
    /// Where a file does not read, so no key is minted.
    pub fn minted(&self, since: Option<&Design>) -> Result<DesignChange, Error> {
        Ok(self.fmt(since)?.ids())
    }

    /// The ids table [`Design::minted`] writes over `held`, a table written
    /// beside this design, such as a formatter's in a checkout: where
    /// `held` is this design's table as fmt writes it with rows added only
    /// for nodes no row keys, `held` itself, so those rows keep their keys
    /// and a node it leaves unkeyed is minted over it in turn; else what
    /// [`Design::minted`] writes.
    ///
    /// # Errors
    /// Where a file does not read, so no key is minted.
    pub fn minted_over(
        &self,
        since: Option<&Design>,
        held: &DesignText,
    ) -> Result<DesignChange, Error> {
        let mut files = self.files().clone();
        files.put(&fair_base::TextFile::Ids, held.clone());
        let over = self.load_again(files);
        if !over.keyed().adds_rows_of_unkeyed(self.keyed()) {
            return self.minted(since);
        }
        Ok(DesignChange::between(self.files(), over.files()))
    }

    /// The design read over the ids table [`Design::minted`] writes; none
    /// where the table it holds keys every node already.
    ///
    /// # Errors
    /// Where a file does not read, so no key is minted.
    pub fn keyed_whole(&self, since: Option<&Design>) -> Result<Option<Design>, Error> {
        let minted = self.minted(since)?;
        Ok((!minted.is_empty()).then(|| self.load_again(minted.onto(self.files()))))
    }

    /// Resolves `target` (as `FILE:LINE` under the design folder, or the path or name of
    /// a doubted named node) to the file and line of a node whose `ids.tsv` row
    /// is in doubt.
    ///
    /// # Errors
    /// Where `target` names no doubted node.
    pub fn doubted(&self, target: &DoubtedTarget) -> Result<(DesignPath, NonZeroU32), Error> {
        self.keyed().doubted_at(target).map_err(Error::edit)
    }

    /// The key of the node the path `path` selects, read from the design's
    /// top folder, and the member of that node the path ends at, where it
    /// names a field, variant or subset. The member is placed by the rule a
    /// hold's selector places it by; a hold's line reads its path by scope
    /// from its own file.
    #[must_use]
    pub fn selected(&self, path: &NodePath) -> Option<(NodeKey, Option<Name>)> {
        let (node, member) = self.modelled().selected(path)?;
        Some((self.read.keyed.key_of(node)?, member))
    }

    /// The key of the node `name` names, by the language's one rule.
    ///
    /// # Errors
    /// Where it names no node or several.
    pub fn resolve(&self, name: &NodeName) -> Result<NodeKey, Error> {
        self.keyed().named(name).map_err(Error::edit)
    }

    /// Each line where `output`, the text a command wrote, departs from the
    /// layout of the view `name` names, in line order; none where it fits.
    ///
    /// # Errors
    /// Where `name` names no node, a node that is no view laid out at a
    /// command, or a view whose layout does not read.
    pub fn view_output(
        &self,
        name: &NodeName,
        output: &crate::CommandOutput,
    ) -> Result<Vec<crate::OutputMisfit>, Error> {
        use crate::error::Failed;
        let key = self.resolve(name)?;
        let record = ViewLayout::record(self.modelled());
        let read = self
            .declares()
            .each(record, |value| Some(ViewLayout::read(value)))
            .into_iter()
            .find(|view| view.key == Some(key))
            .map(|view| view.value);
        match read {
            Some(Ok(Some(layout))) => Ok(layout.misfits(&output.0)),
            Some(Err(why)) => Err(Error(Failed::UnreadLayout(self.node_at(key), why))),
            Some(Ok(None)) | None => Err(Error(Failed::NotLaidOut(self.node_at(key)))),
        }
    }
}

/// Which declaration of the design `now` is the base design's, by the key
/// the ids table gives both. A member the table keys as part of its owner,
/// such as an enum's subset, is the member of its name and kind under the
/// owner's pair.
struct Pairs<'b, 'n> {
    base: &'b Design,
    now: &'n Design,
}

impl<'b, 'n> fair_check::Paired<'b, 'n> for Pairs<'b, 'n> {
    fn now(&self, was: Declared<'b, Any>) -> Option<Declared<'n, Any>> {
        if let Some(key) = was.at().and_then(|node| self.base.uses().keyed(node)) {
            let at = self.now.uses().node(key)?;
            return self.now.modelled().any_declared_at(at);
        }
        let owner = was
            .above()
            .filter(|owner| owner.as_kind::<kind::Module>().is_none())?;
        let member = self.now(owner)?.member(was.name());
        member.filter(|member| member.kind() == was.kind())
    }
}

/// The checks run over a design and its interpretation, so each finding is
/// placed in the design it was found in.
impl fair_check::HoldsModel for Design {
    fn interpreted(&self) -> &Interpreted {
        self.interpreted()
    }
}

/// Built-in declarations in `std/deliver.fair` that are never unregistered deliverable kinds.
const DELIVER_BUILTINS: &[&str] = &[
    "deliverable",
    "grouping",
    "covering",
    "check",
    "deliver_reach",
    "folders",
    "imports",
    "group_of",
    "member_of",
    "public_of",
    "d_public_members",
];

struct DeliverKindScan<'a> {
    known: &'a fair_deliver::Kinds,
    found: Vec<(fair_syntax::NodeRef, Name)>,
}

impl DeliverKindScan<'_> {
    fn check_record(&mut self, record: fair_syntax::InStore<'_, fair_syntax::Path>) {
        let mut steps = record.steps();
        let (Some((_, first)), Some((_, second)), None) =
            (steps.next(), steps.next(), steps.next())
        else {
            return;
        };
        if first.as_str() != "deliver" {
            return;
        }
        if DELIVER_BUILTINS.contains(&second.as_str()) {
            return;
        }
        if self.known.has_name(second) {
            return;
        }
        self.found.push((record.last(), second.clone()));
    }
}

impl<'p> fair_syntax::TopFold<'p> for DeliverKindScan<'_> {
    type Out = ();

    fn use_(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::UseDecl>) {}

    fn part(&mut self, part: fair_syntax::InStore<'p, fair_syntax::PartLine>) {
        part.fold(self);
    }

    fn flow(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::FlowDecl>) {}

    fn decl(&mut self, _exported: bool, decl: fair_syntax::InStore<'p, fair_syntax::Decl>) {
        decl.fold(self);
    }
}

impl<'p> fair_syntax::PartFold<'p> for DeliverKindScan<'_> {
    type Out = ();

    fn via(&mut self, attr: fair_syntax::InStore<'p, fair_syntax::Attr>) {
        self.check_record(attr.record());
    }

    fn given(&mut self, _word: fair_syntax::Node<'p, Name>) {}
}

impl<'p> fair_syntax::DeclFold<'p> for DeliverKindScan<'_> {
    type Out = ();

    fn section(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::SectionDecl>) {}
    fn record(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::RecordDecl>) {}
    fn enum_(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::EnumDecl>) {}
    fn alias(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::AliasDecl>) {}
    fn unit(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::UnitDecl>) {}
    fn const_(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::ConstDecl>) {}
    fn var(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::VarDecl>) {}
    fn fn_(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::FnDecl>) {}
    fn effect(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::EffectDecl>) {}
    fn machine(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::MachineDecl>) {}
    fn rule(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::RuleDecl>) {}
    fn interface(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::InterfaceDecl>) {}
    fn component(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::ComponentDecl>) {}

    fn value(&mut self, decl: fair_syntax::Node<'p, fair_syntax::ValueDecl>) {
        if let Ok(head) = decl.head() {
            self.check_record(head.record());
        }
    }
}

/// Scans every file in `keyed` for top-level `deliver.<kind>` declarations whose kind is not
/// built-in and not registered in `known`.
fn scan_unregistered_deliverables(
    keyed: &Keyed,
    known: &fair_deliver::Kinds,
) -> Vec<(fair_syntax::NodeRef, Name)> {
    let mut scan = DeliverKindScan {
        known,
        found: Vec::new(),
    };
    for (_, source) in keyed.parsed().sources() {
        for line in source.file().lines() {
            line.fold(&mut scan);
        }
    }
    scan.found
}

/// Unique unregistered `deliver.<kind>` names referenced in `keyed`, in appearance order.
fn unregistered_deliverable_kinds(keyed: &Keyed, known: &fair_deliver::Kinds) -> Vec<Name> {
    let mut names = Vec::new();
    for (_, kind) in scan_unregistered_deliverables(keyed, known) {
        if !names.contains(&kind) {
            names.push(kind);
        }
    }
    names
}

/// Every unregistered `deliver.<kind>` declaration site in `design`, placed for note reporting.
fn unregistered_deliverable_sites(design: &Design) -> Vec<(Located, crate::FindingPlace, Name)> {
    let mut sites = Vec::new();
    for (node, kind) in scan_unregistered_deliverables(design.keyed(), design.std().kinds()) {
        let Some(span) = design.keyed().parsed().span(node) else {
            continue;
        };
        let Some(at) = design.keyed().located(span) else {
            continue;
        };
        let place = found::place(design, node);
        sites.push((at, place, kind));
    }
    sites
}

impl fair_check::HoldsDelivered for Design {
    fn delivered(&self) -> &DeliveredDesign {
        self.delivered()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use fair_base::{DesignFile, TextFile};
    use fair_edit::{DesignText, DesignTexts as _, TextOfDesign as _};
    use fair_form::Format as _;

    use super::*;
    use crate::Declarations;

    fn design_text(text: &str) -> DesignText {
        DesignText::read_bytes(text.as_bytes()).unwrap_or_else(|why| panic!("{why}"))
    }

    /// Std loaded over the language's own test kinds.
    fn loaded() -> Std {
        let kinds = fair_deliver::fixture::kinds().unwrap_or_else(|why| panic!("{why:?}"));
        let declarations =
            Declarations::new(kinds, Vec::new()).unwrap_or_else(|why| panic!("{why:?}"));
        Std::load(&declarations).unwrap_or_else(|why| panic!("{why}"))
    }

    fn design(std: &Std, files: &[(&str, &str)]) -> Design {
        let file = |(path, text): &(&str, &str)| {
            let path = path
                .parse::<DesignPath>()
                .unwrap_or_else(|why| panic!("{path}: {why}"));
            (DesignFile::fair(path), design_text(text))
        };
        Design::load(std, files.iter().map(file).collect())
    }

    /// The design files `files` with the ids table `ids`.
    fn with_ids(files: &DesignFiles, ids: Option<&str>) -> DesignFiles {
        let fair = (files.texts().iter())
            .filter(|(file, _)| file.as_fair().is_some())
            .map(|(file, text)| (DesignFile::from(file.clone()), text.clone()));
        fair.chain(ids.map(|ids| (DesignFile::IDS, design_text(ids))))
            .collect()
    }

    #[test]
    fn a_file_that_reads_is_formatted_and_one_that_does_not_stops_fmt() {
        let std = loaded();
        let loose = "#fair\nrecord job{key:int,etc}\n";
        let bad = "# fair\nrecord job { key }\nvar fleet: int\n";
        let files = [("jobs/a.fair", loose), ("b.fair", "# fair\n")];
        let formatted = design(&std, &files).fmt(None);
        let formatted = formatted.unwrap_or_else(|why| panic!("{why}"));
        let texts: Vec<_> = (formatted.files().iter())
            .filter(|(file, _)| file.as_fair().is_some())
            .map(|(file, text)| (file.to_string(), text.as_ref().map_or("", DesignText::text)))
            .collect();
        assert_eq!(
            texts,
            [(
                "jobs/a.fair".to_owned(),
                "# fair\nrecord job { key: int, etc }\n"
            )]
        );
        let read = design(&std, &[files[0], files[1], ("c/bad.fair", bad)]);
        let refused = read.fmt(None).err().map(|why| why.to_string());
        assert_eq!(
            refused.as_deref(),
            Some("fmt writes nothing while a file does not read: `design/c/bad.fair`")
        );
        let unread: Vec<String> = read.unread().iter().map(ToString::to_string).collect();
        assert_eq!(unread, ["c/bad.fair"]);
    }

    /// The ids table minted for the one file `text`.
    fn minted_ids(std: &Std, text: &str) -> String {
        let unkeyed = design(std, &[("a/x.fair", text)]);
        let minted = unkeyed.minted(None).unwrap_or_else(|why| panic!("{why}"));
        let ids = minted.files().get(&TextFile::Ids).cloned().flatten();
        let ids = ids.unwrap_or_else(|| panic!("an ids table minted for {text}"));
        ids.text().to_owned()
    }

    /// The design of the one file `text`, keyed by `ids`.
    fn keyed(std: &Std, text: &str, ids: &str) -> Design {
        let unkeyed = design(std, &[("a/x.fair", text)]);
        Design::load(std, with_ids(unkeyed.files(), Some(ids)))
    }

    /// The codes of the interfaces findings of `design` against `base`.
    fn interface_codes(design: &Design, base: &Design) -> Vec<String> {
        let checked = design.check(Some(base), Vec::new());
        let interfaces = fair_base::fixed!(Name, "interfaces");
        (checked.findings().iter())
            .map(|f| f.key().code)
            .filter(|code| code.is_word(&interfaces))
            .map(ToString::to_string)
            .collect()
    }

    #[test]
    fn a_contract_narrows_what_a_function_gives_as_a_refinement_does() {
        let std = loaded();
        let text = "# fair\npub fn level(n: int) → (int where self > 0)\n";
        let ids = minted_ids(&std, text);
        let base = keyed(&std, text, &ids);
        let restated = "# fair\npub fn level(n: int) → int\n  rule r_above must then result > 0\n";
        let now = keyed(&std, restated, &ids);
        let wider = keyed(&std, "# fair\npub fn level(n: int) → int\n", &ids);
        assert_eq!(interface_codes(&now, &base), Vec::<&str>::new());
        assert_eq!(interface_codes(&wider, &base), ["interfaces.widened"]);
    }

    #[test]
    fn an_enum_subset_stays_an_export_until_it_is_removed() {
        let std = loaded();
        let text =
            "# fair\npub enum found = absent | other | real\n  subset stale = absent | other\n";
        let ids = minted_ids(&std, text);
        let (base, same) = (keyed(&std, text, &ids), keyed(&std, text, &ids));
        let removed = keyed(
            &std,
            "# fair\npub enum found = absent | other | real\n",
            &ids,
        );
        assert_eq!(interface_codes(&same, &base), Vec::<&str>::new());
        assert_eq!(interface_codes(&removed, &base), ["interfaces.removed"]);
        // The removed export's name is resolved in the base design's symbols, where it stands.
        let checked = removed.check(Some(&base), Vec::new());
        let interfaces = fair_base::fixed!(Name, "interfaces");
        let said: Vec<String> = (checked.findings().iter())
            .filter(|f| f.key().code.is_word(&interfaces))
            .map(|f| fair_base::Plainly(f.text()).to_string())
            .collect();
        assert_eq!(
            said,
            ["`a.found.stale` was an export at the base and is no export now"]
        );
    }

    #[test]
    fn a_provision_and_its_answers_stay_exports_until_removed() {
        let std = loaded();
        let text = concat!(
            "# fair\n",
            "pub interface Word\n",
            "  op word() → text\n",
            "pub record Tag { raw: text }\n",
            "  provides Word\n",
            "    op word = this.raw\n",
        );
        let ids = minted_ids(&std, text);
        let (base, same) = (keyed(&std, text, &ids), keyed(&std, text, &ids));
        assert_eq!(interface_codes(&same, &base), Vec::<&str>::new());
        let removed = keyed(
            &std,
            "# fair\npub interface Word\n  op word() → text\npub record Tag { raw: text }\n",
            &ids,
        );
        assert_eq!(
            interface_codes(&removed, &base),
            ["interfaces.removed", "interfaces.removed"]
        );
    }

    #[test]
    fn each_finding_shows_itself_under_a_key_of_its_own() {
        let std = loaded();
        let text =
            "# fair\nrecord r { u: nothing, v: neither }\nfn f(x: int) → int = missing + gone\n";
        let unkeyed = design(&std, &[("jobs/x.fair", text)]);
        let keyed = unkeyed
            .keyed_whole(None)
            .unwrap_or_else(|why| panic!("{why}"));
        let keyed = keyed.unwrap_or_else(|| panic!("a key minted for each node"));
        let shown = |design: &Design| -> Vec<(String, String)> {
            (design.unjoined().findings())
                .map(|f| (fair_base::Word::word(f.key()).to_string(), f.to_string()))
                .collect()
        };
        for found in [shown(&unkeyed), shown(&keyed)] {
            let keys: BTreeSet<&str> = found.iter().map(|(key, _)| key.as_str()).collect();
            assert_eq!(keys.len(), found.len(), "{found:#?}");
        }
        let keys: Vec<String> = shown(&unkeyed).into_iter().map(|(key, _)| key).collect();
        assert_eq!(
            keys,
            [
                "names.unresolved|jobs/x.fair/record#1@0.14-0.21|whole",
                "names.unresolved|jobs/x.fair/record#1@0.26-0.33|whole",
                "names.unresolved|jobs/x.fair/fn#1@0.21-0.28|whole",
                "names.unresolved|jobs/x.fair/fn#1@0.31-0.35|whole",
                "names.no_row|jobs/x.fair/record#1|row",
                "names.no_row|jobs/x.fair/fn#1|row",
            ]
        );
        let f_name: NodeName = "f".parse().unwrap_or_else(|why| panic!("{why}"));
        assert!(keyed.resolve(&f_name).is_ok());
    }

    #[test]
    fn a_node_reads_a_records_fields_where_it_selects_or_builds_one_and_names_a_type_otherwise() {
        let std = loaded();
        let text = "# fair\n\
            enum Shape = page { at: int } | blank\n\
            pub opaque record Link { inner: Shape }\n  \
              pub op is_page(self) → bool = self.inner is page\n\
            fn page_of(link: Link) → int? = (\n  \
              match link.inner\n  \
              | Shape.page { @at } → at\n  \
              | _ → none\n\
            )\n\
            fn made(at: int) → Link = Link { inner = Shape.page { at } }\n\
            fn passed(link: Link) → Link = link\n";
        let keyed = (design(&std, &[("ties/ties.fair", text)]).keyed_whole(None))
            .unwrap_or_else(|why| panic!("{why}"))
            .unwrap_or_else(|| panic!("a key minted for each node"));
        let key = |name: &str| {
            let name: NodeName = name.parse().unwrap_or_else(|why| panic!("{why}"));
            keyed
                .resolve(&name)
                .unwrap_or_else(|why| panic!("{name}: {why}"))
        };
        let shown = |keys: Vec<NodeKey>| -> BTreeSet<String> {
            (keys.into_iter())
                .map(|at| keyed.shown(at).cited().to_string())
                .collect()
        };
        let link = key("ties.Link");
        let fields = keyed.field_readers(link);
        assert_eq!(
            fields.keys().map(ToString::to_string).collect::<Vec<_>>(),
            ["inner"]
        );
        assert_eq!(
            shown(fields.into_values().flatten().collect()),
            ["ties.Link.is_page", "ties.made", "ties.page_of"]
                .map(str::to_owned)
                .into()
        );
        assert_eq!(
            shown(keyed.readers(link).collect()),
            [
                "ties.Link.is_page",
                "ties.made",
                "ties.page_of",
                "ties.passed"
            ]
            .map(str::to_owned)
            .into()
        );
        let shape = key("ties.Shape");
        assert_eq!(
            shown(keyed.readers(shape).collect()),
            [
                "ties.Link",
                "ties.Link.is_page",
                "ties.made",
                "ties.page_of"
            ]
            .map(str::to_owned)
            .into()
        );
    }

    #[test]
    fn eval_expr_in_evaluates_folder_functions_and_reports_errors() {
        let std = loaded();
        let src = "# fair\nfn double(n: int) → int = n × 2\n";
        let d = design(&std, &[("math/ops.fair", src)]);
        let folder: FolderPath = "math".parse().unwrap_or_else(|why| panic!("{why}"));

        let val = d
            .eval_expr_in(&folder, &[], "double(21)")
            .unwrap_or_else(|why| panic!("{why}"));
        assert_eq!(val, "42");

        let with_use = d
            .eval_expr_in(
                &folder,
                &["use std.strings { words }".to_owned()],
                "length(words(\"a b c\"))",
            )
            .unwrap_or_else(|why| panic!("{why}"));
        assert_eq!(with_use, "3");

        let err = d.eval_expr_in(&folder, &[], "double(\"not an int\")");
        assert!(err.is_err(), "expected typecheck failure, got {err:?}");
    }

    #[test]
    fn a_profile_decides_each_goal_its_filter_keeps_and_weighs_the_work() {
        let std = loaded();
        let kept = "# fair\npub fn up(n: int) → int = n + 1\n  rule r_up must then result > n\n\
                    pub fn down(n: int) → int = n - 1\n  rule r_down must then result > n\n";
        let other = "# fair\npub fn same(n: int) → int = n\n  rule r_same must then result = n\n";
        let d = design(&std, &[("kept/a.fair", kept), ("other/b.fair", other)]);
        let rows = d
            .profile(Some("kept"), crate::ProverLimits::defaults())
            .unwrap_or_else(|why| panic!("{why}"));
        let decided: Vec<(String, String)> = (rows.iter())
            .map(|row| (row.at.to_string(), row.became.to_string()))
            .collect();
        assert_eq!(
            decided,
            [
                ("kept/a.fair:3".to_owned(), "holds".to_owned()),
                ("kept/a.fair:5".to_owned(), "breaks".to_owned())
            ]
        );
        for row in &rows {
            let work = row.profile.as_ref().map_or(0, |profile| profile.total_work);
            assert!(work > 0, "{} weighs no work", row.at);
        }
    }

    fn bare_std() -> Std {
        let empty = fair_deliver::Kinds::new(Vec::new()).unwrap_or_else(|why| panic!("{why:?}"));
        let declarations =
            Declarations::new(empty, Vec::new()).unwrap_or_else(|why| panic!("{why:?}"));
        Std::load(&declarations).unwrap_or_else(|why| panic!("{why}"))
    }

    #[test]
    fn standalone_mode_checks_unregistered_deliverables_with_notes() {
        let bare = bare_std();
        let files: DesignFiles = [
            (
                DesignFile::fair("project.fair".parse().unwrap_or_else(|why| panic!("{why}"))),
                design_text(
                    "# fair 1.0\n\
                     via deliver.workspace { path = \"..\", public = { core } }\n",
                ),
            ),
            (
                DesignFile::fair("core/core.fair".parse().unwrap_or_else(|why| panic!("{why}"))),
                design_text(
                    "# fair\n\
                     via deliver.code { path = \"../crates/core\", adopted = true, lang = rust }\n\
                     pub fn inc(n: int) → int = n + 1\n  \
                       rule r_inc must then result > n\n",
                ),
            ),
            (
                DesignFile::fair("verify/suite.fair".parse().unwrap_or_else(|why| panic!("{why}"))),
                design_text(
                    "# fair\n\
                     via deliver.verify { path = \"../verify\", accepted_tests = false, covers = { core } }\n\
                     deliver.page guide { path = \"../README.md\", about = \"Overview\", covers = { core } }\n",
                ),
            ),
        ]
        .into_iter()
        .collect();

        // Strict loading still rejects unregistered deliverable kinds.
        let strict = Design::load(&bare, files.clone());
        let strict_checked = strict.check(None, Vec::new());
        assert!(
            strict_checked
                .findings()
                .iter()
                .any(|f| f.severity() == fair_base::Severity::Error),
            "strict load should report errors on unregistered deliverable kinds"
        );

        // Standalone loading checks the design cleanly and emits informational notes.
        let unkeyed =
            Design::load_allowing_unregistered(&bare, files).unwrap_or_else(|why| panic!("{why}"));
        let standalone = unkeyed
            .keyed_whole(None)
            .unwrap_or_else(|why| panic!("{why}"))
            .unwrap_or_else(|| panic!("expected ids minted"));
        let checked = standalone.check(None, Vec::new());
        let errors_or_warnings: Vec<_> = checked
            .findings()
            .iter()
            .filter(|f| f.severity().fails())
            .collect();
        assert!(
            errors_or_warnings.is_empty(),
            "unexpected errors/warnings: {errors_or_warnings:#?}"
        );
        let notes: Vec<String> = checked
            .findings()
            .iter()
            .filter(|f| f.severity() == fair_base::Severity::Note)
            .map(ToString::to_string)
            .collect();
        assert_eq!(notes.len(), 4, "expected 4 unregistered notes: {notes:#?}");
        assert!(notes.iter().any(|n| n.contains("deliver.workspace")));
        assert!(notes.iter().any(|n| n.contains("deliver.code")));
        assert!(notes.iter().any(|n| n.contains("deliver.verify")));
        assert!(notes.iter().any(|n| n.contains("deliver.page")));
    }

    #[test]
    fn standalone_mode_still_catches_rule_and_framework_field_errors() {
        let bare = bare_std();
        // Standard deliver framework fields (such as `path: path`) are still typechecked.
        let bad_path_files: DesignFiles = [(
            DesignFile::fair(
                "badpath/a.fair"
                    .parse()
                    .unwrap_or_else(|why| panic!("{why}")),
            ),
            design_text(
                "# fair\n\
                 via deliver.code { path = 42, lang = rust }\n",
            ),
        )]
        .into_iter()
        .collect();
        let bad_path = Design::load_allowing_unregistered(&bare, bad_path_files)
            .unwrap_or_else(|why| panic!("{why}"));
        let bad_path_checked = bad_path.check(None, Vec::new());
        assert!(
            bad_path_checked.findings().iter().any(|f| f
                .key()
                .code
                .to_string()
                .starts_with("types.")),
            "expected type error on invalid `path` field, got: {:#?}",
            bad_path_checked.findings()
        );

        // Real errors inside a design with unregistered deliverables are still caught.
        let broken_files: DesignFiles = [(
            DesignFile::fair("bad/bad.fair".parse().unwrap_or_else(|why| panic!("{why}"))),
            design_text(
                "# fair\n\
                 via deliver.code { path = \"../crates/bad\", lang = rust }\n\
                 pub fn broken(n: int) → int = n - 1\n  \
                   rule r_broken must then result > n\n",
            ),
        )]
        .into_iter()
        .collect();
        let broken = Design::load_allowing_unregistered(&bare, broken_files)
            .unwrap_or_else(|why| panic!("{why}"));
        let broken_checked = broken.check(None, Vec::new());
        assert!(
            broken_checked
                .findings()
                .iter()
                .any(|f| f.severity() == fair_base::Severity::Error),
            "expected broken rule error to still be caught"
        );
    }
}
