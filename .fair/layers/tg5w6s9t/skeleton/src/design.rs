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
    FixedValue, Formatted, Ledger, Modelled, NodeLabel, NodeName, OpenItem, Part, Sheet, Std,
    costs, found, views,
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
        todo!()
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
        todo!()
    }
}

impl fair_base::TypedText for ConstStated {
    type Ref = Cited;

    fn render<T: fair_base::Render<Cited> + ?Sized>(&self, to: &mut T) -> fmt::Result {
        todo!()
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
        todo!()
    }
}

impl Design {
    /// The language version declared by this design (`project.fair`), if valid.
    #[must_use]
    pub fn version(&self) -> Option<crate::LanguageVersion> {
        todo!()
    }

    /// Whether this design's `project.fair` or `meta/ids.tsv` failed its exact-match version check.
    #[must_use]
    pub fn has_version_mismatch(&self) -> bool {
        todo!()
    }

    /// Reads `files`, each the text of the file at its path, and follows
    /// the ids table to each node's key. A file is read whole whatever it
    /// holds: a line that does not read keeps its place in the file's tree
    /// and holds its error.
    #[must_use]
    pub fn load(std: &Std, files: DesignFiles) -> Design {
        todo!()
    }

    /// Reads `files` like [`Design::load`], allowing any `deliver.<kind>` declarations whose
    /// kind is not registered in `std` to check as open placeholder deliverables with a note
    /// rather than failing name resolution.
    ///
    /// # Errors
    /// [`Error::Std`] when reloading `std` with the discovered placeholder kinds fails.
    pub fn load_allowing_unregistered(std: &Std, files: DesignFiles) -> Result<Design, Error> {
        todo!()
    }

    /// Reads every `.fair` file and the ids table under the design folder from `files`.
    ///
    /// # Errors
    /// A design file under the design folder does not read or is not UTF-8.
    pub fn read(std: &Std, files: &(impl Files + ?Sized)) -> Result<Design, Unreadable> {
        todo!()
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
        todo!()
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
        todo!()
    }

    /// Deliverable kind names declared in this design that were not registered in `std`.
    #[must_use]
    pub fn unregistered_deliverables(&self) -> &[Name] {
        todo!()
    }

    /// Reloads this design from `files`, reading only changed design files when
    /// `files` carries [`fair_base::FileChanges`] and returning this design
    /// unchanged when no design text file changed.
    ///
    /// # Errors
    /// A changed design file under the design folder does not read or is not UTF-8.
    pub fn reload(&self, files: &(impl Files + ?Sized)) -> Result<Design, Unreadable> {
        todo!()
    }

    /// Reads `files` as the design this one has become. A file at a path
    /// this design knows keeps its id, so what names a node by its file
    /// still names it after a file is added or removed.
    #[must_use]
    pub(crate) fn load_again(&self, files: DesignFiles) -> Design {
        todo!()
    }

    fn of(std: Std, keyed: Keyed) -> Design {
        todo!()
    }

    /// Its files read, keyed, and the model, parts and names read of them.
    pub(crate) fn keyed(&self) -> &Keyed {
        todo!()
    }

    /// Its files as they were read.
    pub(crate) fn sheets(&self) -> impl Iterator<Item = Sheet<'_>> + Clone {
        todo!()
    }

    /// Each hole a node leaves its value or definition as, as an open item.
    fn holes(&self) -> Vec<OpenItem> {
        todo!()
    }

    /// The nodes that rest on the node `key`, and the must rules among
    /// them, `(nodes, must_rules)`.
    pub(crate) fn resting(&self, key: NodeKey) -> (usize, usize) {
        todo!()
    }

    /// The language it was read over.
    #[must_use]
    pub fn std(&self) -> &Std {
        todo!()
    }

    /// The `.fair` files and ids table it was read from.
    #[must_use]
    pub fn files(&self) -> &DesignFiles {
        todo!()
    }

    /// The design files with a line that does not read.
    #[must_use]
    pub fn unread(&self) -> &[DesignPath] {
        todo!()
    }

    /// How the node `key` reads in text a person reads and writes nothing
    /// back from, such as a generated document: its path, or the nearest
    /// named node above it and its head line. [`Design::shown`] gives the
    /// name a reader writes back.
    #[must_use]
    pub fn label(&self, key: NodeKey) -> Option<&NodeLabel> {
        todo!()
    }

    /// The keyed node `key` as a part.
    #[must_use]
    pub fn node(&self, key: NodeKey) -> Option<&fair_edit::NodePart> {
        todo!()
    }

    /// Where the keyed node `key` is written, with the name it is shown by.
    pub(crate) fn located(&self, key: NodeKey) -> Option<(Located, Option<NodePath>)> {
        todo!()
    }

    /// The part `key`.
    #[must_use]
    pub fn part(&self, key: &PartKey) -> Option<&Part> {
        todo!()
    }

    /// Every part: each keyed node and each folder.
    #[must_use]
    pub fn parts(&self) -> &[Part] {
        todo!()
    }

    /// The parts of the file `file`.
    #[must_use]
    pub(crate) fn parts_in(&self, file: &DesignPath) -> &[Part] {
        todo!()
    }

    /// What changed from `before` to this design, part by part.
    #[must_use]
    pub fn changes(&self, before: &Design) -> Vec<Described> {
        todo!()
    }

    /// The nodes added, changed or removed from `before` to this design: the keys of [`Design::changes`], and each node with a name that stands for something else now, such as one a `use` line brings from another folder.
    #[must_use]
    pub fn changed_nodes(&self, before: &Design) -> std::collections::BTreeSet<NodeKey> {
        todo!()
    }

    /// Whether the edit from `before` to this design changes the settings of its deliverables alone: both read whole, some part changed, and each part that changed is a node that declares a deliverable in one of the two.
    #[must_use]
    pub fn changes_only_deliverables(&self, before: &Design) -> bool {
        todo!()
    }

    /// Whether this design's model has been built.
    #[cfg(feature = "fixture")]
    #[must_use]
    pub fn is_modelled(&self) -> bool {
        todo!()
    }

    /// Each deliverable the design declares, with its kind, path, resolved
    /// scope and fields, and each check with the deliverable it belongs to.
    #[must_use]
    pub fn deliverables(&self) -> &Deliverables {
        todo!()
    }

    /// The post-modelling stage: deliverables resolved in `designed`,
    /// and the interpretation bound to those deliverables.
    fn delivered(&self) -> &DeliveredDesign {
        todo!()
    }

    /// The design read with its keys and its model.
    fn declares(&self) -> Declares<'_> {
        todo!()
    }

    fn read_parts(&self) -> &DesignParts {
        todo!()
    }

    /// The design through every stage, each over std, with std's natives
    /// and no deliverables, which the deliverables are read in.
    fn designed(&self) -> &BareDesign {
        todo!()
    }

    /// The design through every stage, each over std, with its
    /// deliverables: what the checks read.
    pub(crate) fn interpreted(&self) -> &Interpreted {
        todo!()
    }

    /// The bare interpreted design (matching `modelled()` and `uses()`).
    pub(crate) fn bare_interpreted(&self) -> &Interpreted {
        todo!()
    }

    /// The design through every stage, each over std.
    #[must_use]
    pub(crate) fn modelled(&self) -> &Modelled {
        todo!()
    }

    /// Every question the checks ask of the design, as data a reader outside
    /// the checker can prove or refute.
    ///
    /// # Errors
    /// When std lacks a declaration the checks read.
    pub fn questions(&self) -> Result<fair_core::question::Questions, Error> {
        todo!()
    }

    /// [`Self::questions`], with the place of each goal's row in the ledger.
    fn recorded_questions(&self) -> Result<(fair_core::question::Questions, Vec<usize>), Error> {
        todo!()
    }

    /// [`Self::questions`], each goal with what the checker decides of it, for
    /// a reader that decides them itself and compares.
    ///
    /// # Errors
    /// When std lacks a declaration the checks read, or the checker has no
    /// row for a goal recorded.
    pub fn judged_questions(&self) -> Result<fair_core::question::Questions, Error> {
        todo!()
    }

    /// Questions whose answers are known: that calls of each function of the
    /// design, and of std's where `with_std`, give what evaluation gives
    /// them, at most `each` of one function. A reader of questions that does
    /// not find them so gives a form another meaning.
    #[must_use]
    pub fn known_questions(&self, with_std: bool, each: usize) -> fair_core::question::Questions {
        todo!()
    }

    /// The laws of std a question may be given, as the facts of one question.
    #[must_use]
    pub fn std_law_questions(&self) -> fair_core::question::Questions {
        todo!()
    }

    /// Every name the design's own files write, read once.
    pub(crate) fn uses(&self) -> &Uses {
        todo!()
    }

    /// Each keyed node named by `key`'s own lines, together with its enclosing ancestor nodes.
    pub fn reads_and_ancestors(&self, key: NodeKey) -> impl Iterator<Item = NodeKey> + '_ {
        todo!()
    }

    /// The keyed nodes other than `key` whose own lines name `key` or one of its members.
    pub fn readers(&self, key: NodeKey) -> impl Iterator<Item = NodeKey> + '_ {
        todo!()
    }

    /// Each field of `key` that a keyed node other than `key` names in its own lines, with those nodes.
    #[must_use]
    pub fn field_readers(
        &self,
        key: NodeKey,
    ) -> BTreeMap<Name, std::collections::BTreeSet<NodeKey>> {
        todo!()
    }

    /// The declaration the keyed node `key` declares.
    pub(crate) fn declared(&self, key: NodeKey) -> Option<Declared<'_, Any>> {
        todo!()
    }

    /// The evaluated value of the `const` node `key` and the text or number
    /// literals it states, when it evaluates to a literal or a list or set of
    /// literals.
    #[must_use]
    pub fn const_stated(&self, key: NodeKey) -> Option<ConstStated> {
        todo!()
    }

    /// The value the design fixes of the `const` node `key`, in the forms a reader of code states
    /// a constant in; none where `key` declares no const or the design leaves its value open.
    #[must_use]
    pub fn fixed_value(&self, key: NodeKey) -> Option<FixedValue> {
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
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
        todo!()
    }

    /// The design's check with custom solver work and timeline point budgets.
    #[must_use]
    pub fn check_with_limits(
        &self,
        base: Option<&Design>,
        stated: Vec<StatedFinding<FindingCites>>,
        limits: crate::ProverLimits,
    ) -> Checked {
        todo!()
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
        todo!()
    }

    /// The check that `found` makes with what `base` and `stated` add to it.
    fn checked(
        &self,
        mut found: Unjoined,
        base: Option<&Design>,
        stated: Vec<StatedFinding<FindingCites>>,
    ) -> Checked {
        todo!()
    }

    /// Each error of what the design says that is found with no goal asked of the prover: what does
    /// not read, name, type or fit together. A design with none can still break a rule. A node
    /// with no key and a fault of the ids table are not among them, as neither changes what the
    /// design says.
    #[must_use]
    pub fn errors(&self) -> Vec<Finding> {
        todo!()
    }

    /// The findings a crate above the language stated, each placed in this design, keyed and weighed, with no other check's findings and no accept or expect applied.
    #[must_use]
    pub fn placed(&self, stated: Vec<StatedFinding<FindingCites>>) -> Vec<Finding> {
        todo!()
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
        todo!()
    }

    /// What the design leaves open, the most reached first.
    #[must_use]
    pub fn open(&self) -> &[OpenItem] {
        todo!()
    }

    /// What the language's own checks find, with no accept applied.
    pub(crate) fn unjoined(&self) -> &Unjoined {
        todo!()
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
        todo!()
    }

    /// What the check's ledger says of each goal, from the render that
    /// gave the check's findings.
    #[must_use]
    pub fn ledger(&self) -> &Ledger {
        todo!()
    }

    /// What the check's ledger says of each goal under `limits`.
    pub(crate) fn ledger_with_limits(&self, limits: crate::ProverLimits) -> Ledger {
        todo!()
    }

    /// What the cost check reads of each command `via cost.budget`.
    pub(crate) fn costed(&self) -> &[costs::Placed] {
        todo!()
    }

    /// The check and its ledger as the facade's values, made once with default limits.
    fn found(&self) -> &(Unjoined, Ledger) {
        todo!()
    }

    /// Whether the default-limits full check has already been computed on this design.
    pub(crate) fn has_found(&self) -> bool {
        todo!()
    }

    /// Whether `self` and `other` were loaded over the same [`Std`] instance.
    pub(crate) fn same_std(&self, other: &Design) -> bool {
        todo!()
    }

    /// Runs the language check of each design of `asked`, proving only goals
    /// matched by its selection, returning only language findings without open
    /// items, ledger rows, or cost tables. The std of the first decides the
    /// goals of all.
    pub(crate) fn findings_selected<const N: usize>(
        asked: [(&Design, &fair_check::GoalSelection); N],
    ) -> [LanguageFindings; N] {
        todo!()
    }

    /// Computes the language check and ledger under `limits`.
    fn compute_found(&self, limits: crate::ProverLimits) -> (Unjoined, Ledger) {
        todo!()
    }

    fn finalize_findings(&self, mut findings: Vec<Finding>) -> LanguageFindings {
        todo!()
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
        todo!()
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
        todo!()
    }

    fn formatted(
        &self,
        since: Option<&Design>,
        named: Option<&std::collections::BTreeSet<NodeKey>>,
    ) -> Result<DesignChange, Error> {
        todo!()
    }

    /// What `change` leaves in doubt: a finding for each node that could own
    /// any of several rows of the ids table, so it has no key.
    #[must_use]
    pub fn doubts_after(&self, change: &DesignChange) -> Vec<Finding> {
        todo!()
    }

    /// The ids table [`Design::fmt`] writes, its files left as they are, so
    /// a node no row keys has the key fmt mints it: nothing where the table
    /// it holds keys every node already.
    ///
    /// # Errors
    /// Where a file does not read, so no key is minted.
    pub fn minted(&self, since: Option<&Design>) -> Result<DesignChange, Error> {
        todo!()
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
        todo!()
    }

    /// The design read over the ids table [`Design::minted`] writes; none
    /// where the table it holds keys every node already.
    ///
    /// # Errors
    /// Where a file does not read, so no key is minted.
    pub fn keyed_whole(&self, since: Option<&Design>) -> Result<Option<Design>, Error> {
        todo!()
    }

    /// Resolves `target` (as `FILE:LINE` under the design folder, or the path or name of
    /// a doubted named node) to the file and line of a node whose `ids.tsv` row
    /// is in doubt.
    ///
    /// # Errors
    /// Where `target` names no doubted node.
    pub fn doubted(&self, target: &DoubtedTarget) -> Result<(DesignPath, NonZeroU32), Error> {
        todo!()
    }

    /// The key of the node the path `path` selects, read from the design's
    /// top folder, and the member of that node the path ends at, where it
    /// names a field, variant or subset. The member is placed by the rule a
    /// hold's selector places it by; a hold's line reads its path by scope
    /// from its own file.
    #[must_use]
    pub fn selected(&self, path: &NodePath) -> Option<(NodeKey, Option<Name>)> {
        todo!()
    }

    /// The key of the node `name` names, by the language's one rule.
    ///
    /// # Errors
    /// Where it names no node or several.
    pub fn resolve(&self, name: &NodeName) -> Result<NodeKey, Error> {
        todo!()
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
        todo!()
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
        todo!()
    }
}

/// The checks run over a design and its interpretation, so each finding is
/// placed in the design it was found in.
impl fair_check::HoldsModel for Design {
    fn interpreted(&self) -> &Interpreted {
        todo!()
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
        todo!()
    }
}

impl<'p> fair_syntax::TopFold<'p> for DeliverKindScan<'_> {
    type Out = ();

    fn use_(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::UseDecl>) {
        todo!()
    }

    fn part(&mut self, part: fair_syntax::InStore<'p, fair_syntax::PartLine>) {
        todo!()
    }

    fn flow(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::FlowDecl>) {
        todo!()
    }

    fn decl(&mut self, _exported: bool, decl: fair_syntax::InStore<'p, fair_syntax::Decl>) {
        todo!()
    }
}

impl<'p> fair_syntax::PartFold<'p> for DeliverKindScan<'_> {
    type Out = ();

    fn via(&mut self, attr: fair_syntax::InStore<'p, fair_syntax::Attr>) {
        todo!()
    }

    fn given(&mut self, _word: fair_syntax::Node<'p, Name>) {
        todo!()
    }
}

impl<'p> fair_syntax::DeclFold<'p> for DeliverKindScan<'_> {
    type Out = ();

    fn section(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::SectionDecl>) {
        todo!()
    }
    fn record(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::RecordDecl>) {
        todo!()
    }
    fn enum_(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::EnumDecl>) {
        todo!()
    }
    fn alias(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::AliasDecl>) {
        todo!()
    }
    fn unit(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::UnitDecl>) {
        todo!()
    }
    fn const_(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::ConstDecl>) {
        todo!()
    }
    fn var(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::VarDecl>) {
        todo!()
    }
    fn fn_(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::FnDecl>) {
        todo!()
    }
    fn effect(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::EffectDecl>) {
        todo!()
    }
    fn machine(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::MachineDecl>) {
        todo!()
    }
    fn rule(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::RuleDecl>) {
        todo!()
    }
    fn interface(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::InterfaceDecl>) {
        todo!()
    }
    fn component(&mut self, _decl: fair_syntax::Node<'p, fair_syntax::ComponentDecl>) {
        todo!()
    }

    fn value(&mut self, decl: fair_syntax::Node<'p, fair_syntax::ValueDecl>) {
        todo!()
    }
}

/// Scans every file in `keyed` for top-level `deliver.<kind>` declarations whose kind is not
/// built-in and not registered in `known`.
fn scan_unregistered_deliverables(
    keyed: &Keyed,
    known: &fair_deliver::Kinds,
) -> Vec<(fair_syntax::NodeRef, Name)> {
    todo!()
}

/// Unique unregistered `deliver.<kind>` names referenced in `keyed`, in appearance order.
fn unregistered_deliverable_kinds(keyed: &Keyed, known: &fair_deliver::Kinds) -> Vec<Name> {
    todo!()
}

/// Every unregistered `deliver.<kind>` declaration site in `design`, placed for note reporting.
fn unregistered_deliverable_sites(design: &Design) -> Vec<(Located, crate::FindingPlace, Name)> {
    todo!()
}

impl fair_check::HoldsDelivered for Design {
    fn delivered(&self) -> &DeliveredDesign {
        todo!()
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
        todo!()
    }

    /// Std loaded over the language's own test kinds.
    fn loaded() -> Std {
        todo!()
    }

    fn design(std: &Std, files: &[(&str, &str)]) -> Design {
        todo!()
    }

    /// The design files `files` with the ids table `ids`.
    fn with_ids(files: &DesignFiles, ids: Option<&str>) -> DesignFiles {
        todo!()
    }

    #[test]
    fn a_file_that_reads_is_formatted_and_one_that_does_not_stops_fmt() {
        todo!()
    }

    /// The ids table minted for the one file `text`.
    fn minted_ids(std: &Std, text: &str) -> String {
        todo!()
    }

    /// The design of the one file `text`, keyed by `ids`.
    fn keyed(std: &Std, text: &str, ids: &str) -> Design {
        todo!()
    }

    /// The codes of the interfaces findings of `design` against `base`.
    fn interface_codes(design: &Design, base: &Design) -> Vec<String> {
        todo!()
    }

    #[test]
    fn a_contract_narrows_what_a_function_gives_as_a_refinement_does() {
        todo!()
    }

    #[test]
    fn an_enum_subset_stays_an_export_until_it_is_removed() {
        todo!()
    }

    #[test]
    fn a_provision_and_its_answers_stay_exports_until_removed() {
        todo!()
    }

    #[test]
    fn each_finding_shows_itself_under_a_key_of_its_own() {
        todo!()
    }

    #[test]
    fn a_node_reads_a_records_fields_where_it_selects_or_builds_one_and_names_a_type_otherwise() {
        todo!()
    }

    #[test]
    fn eval_expr_in_evaluates_folder_functions_and_reports_errors() {
        todo!()
    }

    #[test]
    fn a_profile_decides_each_goal_its_filter_keeps_and_weighs_the_work() {
        todo!()
    }

    fn bare_std() -> Std {
        todo!()
    }

    #[test]
    fn standalone_mode_checks_unregistered_deliverables_with_notes() {
        todo!()
    }

    #[test]
    fn standalone_mode_still_catches_rule_and_framework_field_errors() {
        todo!()
    }
}
