//! Obligation ledger and machine specification export for model checking.
//!
//! [`Design::obligations`] lists every rule declared in the design with its
//! grade (`must`/`should`/`may`), declared discharge mechanism (`check`,
//! `model`/`proof`, `test`, `review`, `assumption`, `open`), and verdict
//! against a [`Checked`] run.
//!
//! [`Design::machines`] exports every state machine's finite transition graph
//! and attached rules as plain data so external targets (such as
//! `fair-target-verify`) can lower `.fair` machines to TLA+ and check them
//! without reaching into internal language crates.

use fair_base::{NodeKey, NodePath, Parts as _, ShortHash};
use fair_names::language::Discharge;
use fair_names::symbols::Group as _;
use fair_names::symbols::{FieldId, RecordId};
use fair_sema::form::KeptRule;
use fair_sema::model::declared::{Any, Declared, kind};
pub use fair_sema::model::finite::{
    Between, FieldNext, FieldValues, MachineInvariant, ModelLoss, ReadUpdate, StateExpr,
    StateFieldSpec, VarOut, each_value,
};
use fair_sema::model::finite::{FiniteContext, FiniteStep, MOST_VALUES};
pub use fair_sema::model::handles::UntakenPair;
use fair_sema::model::handles::{StepRef, StepTaking};
use fair_sema::term::Opened;
use fair_syntax::NodeRef;
use fair_terms::{
    Arm, Atom, Form, HoleLimit, Operation, Pat, TermRef, Test, Undecided, Viewed, Written,
};
use fair_types::asks::{Ask, PartStep, RefineId};
use fair_types::kind::{TyForm, TyId};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use crate::{Checked, Design, RowOutcome};

pub(crate) mod inventory;
use inventory::{RuleDecision, RuleInventory};

/// How an obligation is discharged according to its rule declaration.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ObligationDischarge {
    /// Decided directly by the language checker (`by check`).
    Check,
    /// Accepted as an external assumption (`by assumption` or `observed.fact`).
    Assumption,
    /// No valid discharge stated yet.
    Open,
}

impl fmt::Display for ObligationDischarge {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// Current status of an obligation against a [`Checked`] run.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ObligationStatus {
    /// Checked, and the design shows it at each goal asked of it.
    Discharged,
    /// One or more checker findings failed on this rule.
    Failed,
    /// The check does not show it: it is undecided, states what a function with no body gives, is
    /// checked up to a size, is a `may`, or is not asked.
    Open,
    /// It says what a call of an effect, an op or a function with no body does. Every goal over
    /// the call takes it as given, and the code alone can show it.
    OfCall,
    /// Declared as an explicit external assumption.
    Assumption,
}

impl fmt::Display for ObligationStatus {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// One row of a design's obligation ledger.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Obligation {
    /// Fully qualified path of the rule.
    pub rule: NodePath,
    /// Strength (`must` or `should`/`may`).
    pub must: bool,
    /// Declared discharge mechanism.
    pub discharge: ObligationDischarge,
    /// Current status against the checked run.
    pub status: ObligationStatus,
    /// Whether this rule carries `observed.fact`.
    pub world_fact: bool,
}

/// Summary audit of a design's formality and external assumptions.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct DesignAudit {
    /// Total rules declared by the design.
    pub total_rules: usize,
    /// Rules the check shows from the rest of the design.
    pub proved_rules: usize,
    /// Rules the check neither shows nor finds broken.
    pub open_rules: Vec<NodePath>,
    /// Rules that say what a call does, which the code alone can show.
    pub call_rules: Vec<NodePath>,
    /// Rules discharged `by assumption` or marked `observed.fact`.
    pub assumptions: Vec<NodePath>,
    /// Failed rules.
    pub failed_rules: Vec<NodePath>,
    /// Total state machines declared by the design.
    pub total_machines: usize,
    /// Total transitions across all declared machines.
    pub total_transitions: usize,
}

impl DesignAudit {
    /// How many rules there are, and what became of them, in words.
    #[must_use]
    pub fn rules_said(&self) -> String {
        todo!()
    }
}

/// One directed transition edge of a state machine.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct MachineTransition {
    /// Source state name.
    pub from: String,
    /// Triggering event or op name.
    pub event: String,
    /// Destination state name.
    pub to: String,
    /// Whether the step has a `when` guard condition.
    pub guarded: bool,
    /// Declared calls (ops, effects, or routines) made during this step.
    pub calls: Vec<String>,
    /// Lowered finite-state guard predicate for this step, if any.
    pub guard_expr: Option<StateExpr>,
    /// Whether the implementation must take it wherever `guard_expr` holds: its transition is
    /// `must` and its guard lowers whole. A `may` or `should` one, or one whose guard lowers in
    /// part, is allowed and not required.
    pub binds: bool,
    /// Lowered finite-field postcondition updates from this step's `do` calls.
    pub field_updates: BTreeMap<String, FieldNext>,
    /// The rules of the step's `do` calls that `field_updates` reads whole and holds.
    pub reads: Vec<ReadUpdate>,
    /// The `must` rules of the step's `do` calls whose update the model does not read whole, or
    /// cannot hold after the step.
    pub lost_updates: Vec<NodePath>,
    /// Whether `guard_expr` is the step's whole guard.
    pub guard_whole: bool,
}

/// A case of a machine that lands in no state: one written `→ refuse` or `→ exit`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct MachineCase {
    /// Source state name.
    pub from: String,
    /// Triggering event or op name.
    pub event: String,
    /// Lowered finite-state guard predicate, if any.
    pub guard_expr: Option<StateExpr>,
    /// Whether the case answers its pair wherever `guard_expr` holds, as
    /// [`MachineTransition::binds`] says.
    pub binds: bool,
}

/// A state and an event or op of a machine, with what its design says of the pair where no
/// case takes it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MachinePair {
    /// State name.
    pub state: String,
    /// Event or op path.
    pub event: String,
    /// What the design says of it where no case takes it.
    pub untaken: UntakenPair,
}

/// A rule standing on a state machine.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MachineRule {
    /// Rule path.
    pub name: NodePath,
    /// Whether the rule is `must`.
    pub must: bool,
    /// Declared discharge mechanism.
    pub discharge: ObligationDischarge,
}

/// The nodes that hold one machine's state ([`Design::machine_state_nodes`]).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StateNodes {
    /// The machine's path.
    pub machine: String,
    /// The record its state is a field of.
    pub record: Option<NodeKey>,
    /// The enum whose variants are its states.
    pub states: Option<NodeKey>,
}

/// A finite state machine specification exported from a [`Design`]. One whose machine cannot be
/// read holds its name and, in `losses`, the errors that say why.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct MachineSpec {
    /// Machine path.
    pub name: NodePath,
    /// Hosting component path, if declared.
    pub component: Option<NodePath>,
    /// Upper-level machine this machine refines, if any.
    pub refines: Option<NodePath>,
    /// Declared field names on the machine's state record, if any.
    pub state_fields: Vec<String>,
    /// The one of `state_fields` that holds the machine's state, where it is a field of a record.
    pub phase_field: Option<String>,
    /// Modeled finite-domain fields on the state record, then the design vars beside it that the
    /// machine's steps alone write.
    pub finite_fields: Vec<StateFieldSpec>,
    /// The inputs its guards and updates read, each named by its fn's path: a value of a finite
    /// type the design leaves to the world, which may differ at each step.
    pub inputs: Vec<StateFieldSpec>,
    /// What the state record states of itself, each part a predicate over the phase and the
    /// finite fields that holds in every state.
    pub within: Vec<StateExpr>,
    /// Whether `within` is all the record states of the finite fields.
    pub within_whole: bool,
    /// All state variant names in declaration order.
    pub states: Vec<String>,
    /// Initial state names.
    pub initial: Vec<String>,
    /// Terminal state names.
    pub terminal: Vec<String>,
    /// Event and op names accepted by the machine.
    pub events: Vec<String>,
    /// Explicit transitions (`from --[event]--> to`).
    pub transitions: Vec<MachineTransition>,
    /// The cases written `→ refuse`.
    pub refusals: Vec<MachineCase>,
    /// The cases written `→ exit`, which end the run.
    pub exits: Vec<MachineCase>,
    /// Each state with each event or op, and what the design says of the pair where no case
    /// takes it.
    pub pairs: Vec<MachinePair>,
    /// Rules attached to this machine.
    pub rules: Vec<MachineRule>,
    /// Lowered finite-state invariants (`rule ... for M`) for model checking.
    pub invariants: Vec<MachineInvariant>,
    /// What the finite model leaves out of the design, each once.
    pub losses: Vec<ModelLoss>,
    /// Those of `losses` that cost no statement of the set: each step that ends the run, and each
    /// pair no case answers at every input.
    pub unstated: Vec<ModelLoss>,
}

/// The tag of a rule's statements.
const RULE: &str = "rule";

/// The id of the statement of `node` whole, one that takes no arm of a match, as `tag` names
/// its kind.
fn whole_id(tag: &str, node: &str) -> String {
    todo!()
}

/// The id of the statement of the rule `rule` whole: what a check of its claim at once takes.
pub(crate) fn rule_statement_id(rule: &str) -> String {
    todo!()
}

impl MachineTransition {
    /// This transition with each conjunct of its guard that reads an input left out, binding only
    /// where its guard reads none, and each update that reads one free: the reading its id is
    /// numbered by.
    fn read_without_inputs(&self) -> MachineTransition {
        todo!()
    }
}

impl MachineSpec {
    /// The id of the statement of each of its transitions, in order: `machine:<machine>.<from>.
    /// <event>.<to>`, and `#<n>` after it for the `n`th transition of the same states and event.
    /// They are numbered in the order of their readings without inputs, so a guard's inputs move
    /// no other transition's number; where inputs split one such reading into several, the first
    /// keeps its number and the others take the next numbers after the rest.
    pub(crate) fn transition_ids(&self) -> Vec<String> {
        todo!()
    }
}

fn map_discharge(discharge: Option<Discharge>, world_fact: bool) -> ObligationDischarge {
    todo!()
}

/// What a transition is of (its event, its calls and, once its machine is read whole, what holds
/// the machine's state) and the step that first makes it.
type MadeBy<'m> = (Vec<Declared<'m, Any>>, StepRef<'m>);

/// The cases and losses of one machine's steps, gathered step by step.
#[derive(Default)]
struct MachineSteps<'m> {
    events: BTreeSet<String>,
    /// Each transition with what it is of and the step that first makes it.
    transitions: BTreeMap<MachineTransition, MadeBy<'m>>,
    refusals: BTreeSet<MachineCase>,
    exits: BTreeSet<MachineCase>,
    finite: Vec<FiniteStep>,
    losses: BTreeSet<ModelLoss>,
    /// The exits, which cost no statement.
    exit_losses: BTreeSet<ModelLoss>,
}

impl<'m> MachineSteps<'m> {
    fn take(&mut self, step: StepRef<'m>, finite: &FiniteContext<'_>) {
        todo!()
    }
}

/// Each of `pairs` whose answer where no case takes it is `untaken`, and that no case of
/// `transitions` and `cases` which binds takes for every value of the finite `fields` and of the
/// `inputs` its guards read.
fn untaken<'p>(
    (pairs, untaken): (&'p [MachinePair], UntakenPair),
    transitions: impl Iterator<Item = &'p MachineTransition>,
    cases: impl Iterator<Item = &'p MachineCase>,
    of: (&'p [StateFieldSpec], &'p [StateFieldSpec]),
) -> impl Iterator<Item = &'p MachinePair> {
    todo!()
}

impl MachineSpec {
    /// The pairs the machine may stay on by `otherwise stay`: those some value of its fields and
    /// inputs leaves to no case.
    pub fn stays(&self) -> impl Iterator<Item = &MachinePair> {
        todo!()
    }

    /// Each error of the machine's design, after its place ([`Design::errors`]). Where there is
    /// one, this spec holds only what reads of the machine.
    pub fn errors(&self) -> impl Iterator<Item = String> + '_ {
        todo!()
    }
}

/// The spec of `machine`, whose model does not read: its name and the errors `losses`.
fn unmodelled(machine: Declared<'_, kind::Machine>, losses: Vec<ModelLoss>) -> MachineSpec {
    todo!()
}

/// Whether one of `guards` holds in `state` for every value of the finite `fields` and `inputs`
/// they read, a guard of none holding always.
fn answers_every_value(
    state: &str,
    guards: &[Option<&StateExpr>],
    of: (&[StateFieldSpec], &[StateFieldSpec]),
) -> bool {
    todo!()
}

/// The finite fields and the inputs one step may hold, each by its name.
type Values<'a> = (BTreeMap<&'a str, &'a str>, BTreeMap<&'a str, &'a str>);

/// Each value of the finite `fields` and `inputs` that `guards` read, with the fields in
/// `updated`: the only ones whose values can change what the guards and those updates give.
/// None where they have more than [`MOST_VALUES`] values together.
fn read_values<'a>(
    (fields, inputs): (&'a [StateFieldSpec], &'a [StateFieldSpec]),
    guards: impl Iterator<Item = &'a StateExpr>,
    updated: &BTreeSet<String>,
) -> Option<Vec<Values<'a>>> {
    todo!()
}

impl Design {
    /// Builds the obligation ledger over every rule declared by this design against `checked`.
    #[must_use]
    pub fn obligations(&self, checked: &Checked) -> Vec<Obligation> {
        todo!()
    }

    /// Audits formality across the design: external assumptions and state
    /// machine counts.
    #[must_use]
    pub fn audit(&self, checked: &Checked) -> DesignAudit {
        todo!()
    }

    /// Exports every state machine declared by this design as a plain [`MachineSpec`].
    #[must_use]
    pub fn machines(&self) -> Vec<MachineSpec> {
        todo!()
    }

    /// Exports every keyed state machine declared by this design alongside its [`NodeKey`].
    pub(crate) fn keyed_machines(&self) -> Vec<(NodeKey, MachineSpec)> {
        todo!()
    }

    /// The design's errors as what the model of each of its machines leaves out. An error hides
    /// what it breaks, so nobody can tell which machines read it.
    fn errors_as_losses(&self) -> Vec<ModelLoss> {
        todo!()
    }

    /// Every state machine declared by this design, with what each of its transitions is of (its
    /// event, its calls, and what holds the machine's state, [`machine_state`]) and its step.
    fn machines_of(&self) -> Vec<(Option<NodeKey>, MachineSpec, Vec<MadeBy<'_>>)> {
        todo!()
    }

    /// The nodes that hold the state of each machine the design declares: the record its state
    /// is a field of and the enum of its states, each where the design declares one.
    #[must_use]
    pub fn machine_state_nodes(&self) -> Vec<StateNodes> {
        todo!()
    }

    /// The statement set of the nodes in `scope`, every node where `scope` is empty, as
    /// [`Design::emit_rust_oracle`] reads its scope: each branch of each body, each law, each
    /// contract, each record invariant and the two sides of each comparison against a named
    /// constant, beside what `pub opaque` records, `machine` transitions and `std.*` attributes
    /// (budgets among them) oblige, the refinements of each field and op result the code must
    /// carry, and the value of each `const` the code must carry whose value the design fixes.
    #[must_use]
    pub fn derived_obligations(&self, scope: &BTreeSet<NodeKey>) -> Vec<DerivedObligation> {
        todo!()
    }

    /// The statements with their terms, also accounting for rejected rules in a preview.
    pub(crate) fn statement_terms(
        &self,
        scope: &BTreeSet<NodeKey>,
        inventory: Option<&mut RuleInventory>,
    ) -> Vec<(DerivedObligation, Option<Term<'_>>)> {
        todo!()
    }

    /// What a verification suite asks of the nodes in `scope` until it asks each statement: the
    /// obligations of `pub opaque` records, `machine` transitions and `std.*` attributes, and one
    /// statement whole, under its `when`, for each rule and each op the code's callers reach.
    #[must_use]
    pub fn asked_obligations(&self, scope: &BTreeSet<NodeKey>) -> Vec<DerivedObligation> {
        todo!()
    }

    fn obligations_in(
        &self,
        scope: &BTreeSet<NodeKey>,
        cut: Cut,
        inventory: Option<&mut RuleInventory>,
    ) -> Vec<(DerivedObligation, Option<Term<'_>>)> {
        todo!()
    }

    /// Deterministically derives negative verification cases directly from `.fair` declarations:
    /// - `pub opaque record` -> `compile_fail` reject
    /// - `via must_use` -> `compile_fail` reject
    /// - `via reject { kind = ... }` -> reject of the declared `reject_kind`
    /// - non-`pub` `record` / `enum` declarations inside folders that also export `pub` items ->
    ///   private export rejection
    #[must_use]
    pub fn derived_negatives(&self) -> Vec<DerivedNegative> {
        todo!()
    }

    /// Deterministically derives caller-restriction specifications from `.fair` `via restrict`
    /// attributes so `deliver.verify` can generate `boundaries.tsv` with zero hand-written TSV.
    #[must_use]
    pub fn derived_restrictions(&self) -> Vec<DerivedRestriction> {
        todo!()
    }

    /// Lists all non-`pub` `record` and `enum` type names declared inside `folder` (excluding
    /// state-machine internal phase/event/state scaffolding).
    #[must_use]
    pub fn private_types_in_part(&self, part: &crate::Part) -> Option<(NodeKey, String)> {
        todo!()
    }

    fn attr_target_node(
        &self,
        attr: fair_sema::model::lines::AttrRef<'_>,
    ) -> Option<(String, Option<NodeKey>)> {
        todo!()
    }

    fn collect_std_attr_obligations<'s>(&'s self, out: &mut Set<'s>) {
        todo!()
    }

    /// For each `const` the code must carry whose value the design fixes, that the code's
    /// constant has that value.
    fn collect_const_value_statements<'s>(&'s self, out: &mut Set<'s>) {
        todo!()
    }

    /// The key of the node `at` declares, as the oracle keys its scope.
    fn statement_key(&self, at: Option<NodeRef>) -> Option<NodeKey> {
        todo!()
    }

    /// Each fn, inherent op and answer: a branch statement for each leaf arm of its body, or a
    /// contract statement for each leaf arm of its `where`, and none for an op with no body.
    fn collect_callable_statements<'s>(&'s self, cut: Cut, out: &mut Set<'s>) {
        todo!()
    }

    /// What the body `root` of `callable` states, and the term it states: its `where` where it
    /// has one, the body otherwise. None for a computed fn, one outside code, and an op with no
    /// body.
    fn callable_statement<'b>(
        &self,
        callable: Declared<'_, kind::CallableDecl>,
        root: TermRef<'b>,
    ) -> Option<(Stated, TermRef<'b>)> {
        todo!()
    }

    /// Keep each source rule in the preview, even if its claim cannot be opened or checked.
    fn collect_rule_statements<'s>(
        &'s self,
        scope: &BTreeSet<NodeKey>,
        cut: Cut,
        out: &mut Set<'s>,
        mut inventory: Option<&mut RuleInventory>,
    ) {
        todo!()
    }

    /// What a rule states under its premise, before splitting it into regions.
    fn rule_statement(
        &self,
        rule: Declared<'_, kind::Rule>,
        parts: &Opened<'_, KeptRule>,
        key: NodeKey,
    ) -> Stated {
        todo!()
    }

    /// Each record the design declares with a `where`, with the refinement it states.
    pub(crate) fn record_invariants(&self) -> Vec<(Declared<'_, kind::Record>, RefineId)> {
        todo!()
    }

    /// Each record's `where`: one invariant statement.
    fn collect_invariant_statements<'s>(&'s self, out: &mut Set<'s>) {
        todo!()
    }

    /// What owes the refinement `ask` states of a part of a value ([`fair_types::SignedFiles::asks`]):
    /// the one answer to which statement states it of what the crate hands back.
    pub(crate) fn owes(&self, ask: &Ask) -> Owes {
        todo!()
    }

    /// Each field of a record or enum the code carries, the result of each fn, inherent op and
    /// provided answer it carries, and each const it carries whose value the design leaves open,
    /// whose type asks a refinement it owes ([`Self::owes`]): one refinement statement, which
    /// every value of it the crate hands back must meet.
    fn collect_refinement_statements<'s>(&'s self, out: &mut Set<'s>) {
        todo!()
    }

    /// The refinement statement `refinement:<path>` of what `holder` declares at `at`, its own
    /// field or its own value, of the type `ty`: of the refinements `ty` asks that `owed` owes, or
    /// that no field below owes, with each refinement's term at its part of the value where it
    /// opens. It is a statement of `holder`'s node. None where the code need not carry `holder` or
    /// `ty` asks none.
    fn refinement_statement<'s>(
        &'s self,
        holder: Declared<'s, Any>,
        at: Declared<'s, Any>,
        ty: TyId,
        owed: Owes,
        source: &str,
    ) -> Option<(DerivedObligation, Option<Term<'s>>)> {
        todo!()
    }

    /// One statement for each region of `stated` and each leaf arm of each match in it, where `cut`
    /// splits it, and one for `stated` whole otherwise, each with its region.
    fn split<'b>(
        &self,
        statement: &Stated,
        stated: TermRef<'b>,
        cut: Cut,
        mut source: Option<&mut inventory::RuleSource>,
    ) -> Vec<(DerivedObligation, Region<'b>)> {
        todo!()
    }

    /// The stateful walk of [`Design::split`] over a region, the stated term or an arm's value:
    /// the region is a statement unless it is a match itself, and each arm of each match in it
    /// pushes the guards that lead to it, as the design writes them, and its step: the match's
    /// place among the region's matches, and the arm's index.
    fn leaves<'b>(
        &self,
        term: TermRef<'b>,
        steps: &mut Vec<Step<'b>>,
        guards: &mut Vec<String>,
        out: &mut Vec<Leaf<'b>>,
    ) {
        todo!()
    }

    /// Each arm of the match `at` in its region, under the guards that lead to it.
    fn arm_leaves<'b>(
        &self,
        at: Step<'b>,
        subjects: &[TermRef<'b>],
        arms: &[Arm<Viewed<'b>>],
        steps: &mut Vec<Step<'b>>,
        guards: &mut Vec<String>,
        out: &mut Vec<Leaf<'b>>,
    ) {
        todo!()
    }

    /// What taking `arm` asks, each as the design writes it and whether it must hold: a test of a
    /// subject by a pattern that can fail (a `true`/`false` pattern asks the subject itself), and
    /// the arm's `when`.
    fn arm_pieces(&self, subjects: &[TermRef<'_>], arm: &Arm<Viewed<'_>>) -> Vec<(String, bool)> {
        todo!()
    }

    /// The two sides of each comparison against a named constant in `read`, the terms of the
    /// node `node` states, each comparison with its side holding and failing.
    fn constant_sides<'b>(
        &self,
        node: &str,
        key: NodeKey,
        read: &[TermRef<'b>],
    ) -> Vec<(TermRef<'b>, [DerivedObligation; 2])> {
        todo!()
    }

    /// The term `term` as the design writes it, on one line: its expression, the name of the
    /// local it reads, or the field it reads of a term said so.
    fn said(&self, term: TermRef<'_>) -> Option<String> {
        todo!()
    }
}

/// An empty scope on the legacy APIs means the whole design.
fn in_scope(scope: &BTreeSet<NodeKey>, key: Option<NodeKey>) -> bool {
    todo!()
}

/// Whether a stated term gives a statement for each leaf arm, or one for it whole.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Cut {
    Leaves,
    Whole,
}

/// What every statement split from one stated term shares.
struct Stated {
    tag: &'static str,
    node: String,
    key: NodeKey,
    kind: ObligationKind,
    given: Vec<String>,
    whole: String,
}

/// One region of a stated term, with the step at each match on its path and the guards that lead
/// to it.
struct Leaf<'b> {
    steps: Vec<Step<'b>>,
    guards: Vec<String>,
    value: TermRef<'b>,
}

/// The arm a region's path takes of one match.
#[derive(Clone, Copy)]
pub(crate) struct Step<'b> {
    /// The match's place among its region's matches.
    place: usize,
    /// The match.
    pub(crate) matched: TermRef<'b>,
    /// The index of the arm it takes, where no arm before it that a value of both takes does.
    pub(crate) arm: usize,
}

/// A region of the stated term `stated`: its value under each arm its path takes, in the term
/// around it.
pub(crate) struct Region<'b> {
    pub(crate) stated: TermRef<'b>,
    pub(crate) steps: Vec<Step<'b>>,
}

/// What a statement of the set states, as the model's terms.
pub(crate) enum Term<'b> {
    /// A region of what the body or `where` of the op `op` states of its answer.
    Op {
        op: Declared<'b, Any>,
        region: Region<'b>,
    },
    /// A region of the claim of `rule`, under its premise.
    Rule {
        rule: Declared<'b, kind::Rule>,
        premise: Option<TermRef<'b>>,
        region: Region<'b>,
    },
    /// The retained clauses of a rejected rule and their premises, for classification alone.
    MixedRule {
        rule: Declared<'b, kind::Rule>,
        terms: Vec<TermRef<'b>>,
        inputs: Vec<TyId>,
    },
    /// A comparison against a named constant in what `within` states, on the side `holds` says.
    Side {
        comparison: TermRef<'b>,
        /// What states the comparison, over every input: the kind of statement it makes and its
        /// term whole, an op's, a rule's or a record's `where`.
        within: (ObligationKind, Box<Term<'b>>),
    },
    /// Each predicate that holds of each value `of` hands back, itself or one of its fields, or
    /// of a part of it, as the statement's id and spec say.
    Predicate {
        of: Declared<'b, Any>,
        /// Each predicate, with the path to the part of the value it holds of.
        holds: Vec<(Vec<PartStep>, TermRef<'b>)>,
    },
    /// A statement of these declarations that states no term: an opaque record, a `std.*`
    /// attribute or a const's value.
    Of(Vec<Declared<'b, Any>>),
    /// A machine's transition.
    Transition(Transition<'b>),
}

/// A transition of a machine, as its statement reads it.
pub(crate) struct Transition<'b> {
    /// Its event, its calls and its state's record.
    pub(crate) of: Vec<Declared<'b, Any>>,
}

/// Each statement of a set, with its term where it resolves.
type Set<'b> = BTreeMap<DerivedObligation, Option<Term<'b>>>;

/// Adds `statement` with `term` to `out`, where it holds no such statement yet.
fn put<'b>(out: &mut Set<'b>, statement: DerivedObligation, term: Option<Term<'b>>) {
    todo!()
}

/// Adds each side of `sides`, comparisons against a named constant in what the statement of
/// `kind` whose term `within` gives states, to `out`.
fn put_sides<'b>(
    out: &mut Set<'b>,
    (kind, within): (ObligationKind, impl Fn() -> Term<'b>),
    sides: Vec<(TermRef<'b>, [DerivedObligation; 2])>,
) {
    todo!()
}

impl<'b> Region<'b> {
    /// The region of `stated` whole, on no arm of any match in it.
    fn whole(stated: TermRef<'b>) -> Self {
        todo!()
    }
}

/// Adds the refinement statement `stated`, where there is one, to `out`.
fn put_stated<'b>(out: &mut Set<'b>, stated: Option<(DerivedObligation, Option<Term<'b>>)>) {
    todo!()
}

/// The field of the state record that holds the state of `machine`, where a record does.
fn phase_field(machine: Declared<'_, kind::Machine>) -> Option<String> {
    todo!()
}

/// What holds the state of `machine`: the record its state is a field of, else its one instance.
pub(crate) fn machine_state(machine: Declared<'_, kind::Machine>) -> Declared<'_, Any> {
    todo!()
}

/// Each match in `term` outside another match's arms, in the order written, a match before the
/// matches in its subjects.
fn matches_in(term: TermRef<'_>) -> Vec<TermRef<'_>> {
    todo!()
}

/// The terms a rule states: its `when` and its `then`.
fn rule_read<'b>(parts: &Opened<'b, KeptRule>) -> Vec<TermRef<'b>> {
    todo!()
}

/// `text` where it must hold, its negation where it must fail.
fn written(text: &str, holds: bool) -> String {
    todo!()
}

/// The term `term` reads the value of, past narrowing and coercion.
pub(crate) fn peel(mut term: TermRef<'_>) -> TermRef<'_> {
    todo!()
}

/// The id of the invariant statement of the record at `path`.
pub(crate) fn invariant_id(path: &str) -> String {
    todo!()
}

/// The id of the refinement statement of the field or op result at `path`.
pub(crate) fn refinement_id(path: &str) -> String {
    todo!()
}

/// What owes a refinement a value's type asks of a part of it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Owes {
    /// The record whose `where` it is: its invariant.
    Invariant(RecordId),
    /// The field whose own line names it, written there or through an alias: the last such on
    /// the path to the part.
    Field(FieldId),
    /// The value whose type is asked: an op's result, which owes it, or a parameter, which bounds
    /// the inputs and owes nothing.
    Value,
}

/// The part of a value `path` reaches, in words; none for the value itself.
fn part_said(signed: &fair_types::SignedFiles, path: &[PartStep]) -> Option<String> {
    todo!()
}

pub(crate) fn decl_is_outside_code(
    model: &fair_sema::model::Modelled,
    decl: Declared<'_, Any>,
) -> bool {
    todo!()
}

fn collapse_ws(text: &str) -> String {
    todo!()
}

/// Category of a deterministic verification obligation derived directly from `.fair` + `std.*`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ObligationKind {
    /// `pub opaque record` must forbid external construction and non-`pub` field access.
    OpaqueType,
    /// Declared `machine` transition that live traces must conform to and cover.
    MachineTransition,
    /// `std.cost.*` algorithmic complexity, budget, or resource-lifetime contract.
    CostContract,
    /// `std.clock.*` responsiveness, timer, timeout, or cancellation contract.
    ClockContract,
    /// `std.load.*` retry, rate, fan-out, or capacity contract.
    LoadContract,
    /// `std.store.*` persistence, wire-compatibility, compaction, or frame contract.
    StoreContract,
    /// `std.process.*` process-group, pipe, detach, or exec contract.
    ProcessContract,
    /// `std.lock.*` ownership or lock-lifecycle contract.
    LockContract,
    /// `std.world.*` path ownership or touch boundary contract.
    WorldContract,
    /// `std.must_use` return-value consumption contract.
    MustUse,
    /// `std.reject` compile-time, schema, or API rejection contract.
    RejectContract,
    /// `std.restrict` cross-module caller restriction contract.
    RestrictContract,
    /// One leaf arm of a fn's, inherent op's or answer's body, under the guards that lead to it,
    /// or the whole body where it does not branch. Obligation files written before it read it as
    /// `interface_op`.
    #[serde(alias = "interface_op")]
    Branch,
    /// A non-trivial `must` rule not nested under an op, under its `when`. Obligation files
    /// written before it read it as `rule_contract`.
    #[serde(alias = "rule_contract")]
    Law,
    /// An op's `where` postcondition, or a `must` rule nested under an op under its `when`, one
    /// for each leaf arm where it is a match.
    Contract,
    /// What a record's `where` states of every value of it.
    Invariant,
    /// What the refinements a field's type or an op's result type asks state of every value of
    /// it the code hands back.
    Refinement,
    /// One side of a comparison against a named constant: the comparison holding, or failing.
    /// The case for each side sits next to the constant, so the two sides bound it.
    ConstantSide,
    /// A `const` the code must carry, whose value the design fixes: the code's constant has that
    /// value.
    ConstValue,
}

impl ObligationKind {
    /// Whether a crate test's `tests` row may name a statement of this kind.
    ///
    /// Excludes static host-read checks (`opaque:`, `std.must_use:`, `std.reject:`,
    /// `std.restrict:`) that the verifier checks directly from code and exports.
    #[must_use]
    pub const fn is_test_nameable(self) -> bool {
        todo!()
    }
}

impl fmt::Display for ObligationKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// One negative verification case derived directly from `.fair` declarations and attributes.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct DerivedNegative {
    /// Deterministic unique identifier.
    pub id: String,
    /// Qualified `.fair` node path.
    pub node: String,
    /// Optional stable `NodeKey`.
    pub key: Option<NodeKey>,
    /// Rejection kind (`compile_fail`, `schema_reject`, `api_reject`).
    pub kind: String,
    /// Deterministic description of the rejected construct.
    pub snippet: String,
}

/// One cross-module caller restriction derived from `.fair` `via restrict`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct DerivedRestriction {
    /// Qualified `.fair` node or folder path carrying `via restrict`.
    pub node: String,
    /// Optional stable `NodeKey` of the restricted node.
    pub key: Option<NodeKey>,
    /// True when attached to a folder or section (restricts package dependency),
    /// false when attached to a record/enum/fn/op (restricts carried symbol calls).
    pub is_scope: bool,
    /// Allowed `.fair` caller region paths (e.g. `"repository.project"`).
    pub callers: BTreeSet<String>,
    /// Original attribute clause text.
    pub spec: String,
}

/// One structured verification obligation derived directly from a `.fair` design.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Serialize, Deserialize)]
pub struct DerivedObligation {
    /// Deterministic unique identifier for this obligation.
    pub id: String,
    /// Qualified `.fair` node path from which this obligation was derived.
    pub node: String,
    /// Optional stable `NodeKey` of the declaring `.fair` node (omitted from wire output).
    #[serde(skip)]
    pub key: Option<NodeKey>,
    /// Obligation category.
    pub kind: ObligationKind,
    /// Originating `.fair` construct or `std.*` attribute path.
    pub source: String,
    /// Deterministic specification clause derived from `.fair`.
    pub spec: String,
    /// The input condition: each guard that must hold, as the design writes it. Empty where the
    /// statement holds at every input.
    #[serde(default)]
    pub condition: Vec<String>,
}

impl DerivedObligation {
    /// The header of the columns its `Display` writes.
    pub const COLUMNS: &str = "id\tkind\tcondition\tstatement";

    /// What it states on one line: its statement, after its input condition where it has one.
    #[must_use]
    pub fn text(&self) -> String {
        todo!()
    }

    /// The hash of its id, kind and text, which moves when one of them does and not when only the
    /// layout of its design text does. The declarations it reads are not folded in, since an
    /// enclosing node's fingerprint moves with every edit under it.
    #[must_use]
    pub fn fingerprint(&self) -> ShortHash {
        todo!()
    }

    /// Its guards joined on one line, none where it holds at every input.
    fn condition_line(&self) -> Option<String> {
        todo!()
    }
}

/// A statement written over several lines, as one line.
fn one_line(text: &str) -> String {
    todo!()
}

impl fmt::Display for DerivedObligation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

fn classify_std_attr(path: &str) -> Option<(ObligationKind, String)> {
    todo!()
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, BTreeSet};

    use fair_base::{DesignFile, DesignPath};
    use fair_form::Format as _;

    use crate::{Declarations, Design, DesignText, ObligationKind, Std, fixture};

    /// The design of the one file `a/a.fair` holding `text`, with its keys minted.
    pub(super) fn keyed_design(text: &str) -> Design {
        todo!()
    }

    #[test]
    fn statement_set_states_invariants_constant_sides_laws_and_contracts() {
        todo!()
    }

    #[test]
    fn sibling_matches_under_a_conjunction_add_their_arms() {
        todo!()
    }

    #[test]
    fn an_op_a_record_provides_is_stated_under_the_record_and_the_interface() {
        todo!()
    }

    #[test]
    fn a_match_in_an_arm_states_its_arms_under_the_guards_above_them() {
        todo!()
    }

    #[test]
    fn asked_obligations_state_a_branching_op_whole() {
        todo!()
    }

    #[test]
    fn deliverable_keeps_the_involution_beside_a_tautological_conjunct() {
        todo!()
    }

    pub(super) fn mixed_rules() -> Design {
        todo!()
    }

    #[test]
    fn derived_obligations_skip_tautological_subexpr_and_literal_only_rules() {
        todo!()
    }

    #[test]
    fn derived_obligations_expand_cost_budget_into_scaling_contract() {
        todo!()
    }
}
