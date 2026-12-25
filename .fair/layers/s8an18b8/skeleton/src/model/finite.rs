//! Finite-domain state extraction for model checking (`fair-target-verify`).
//!
//! Extracts finite-domain fields (`bool`, payloadless `enum`s and counts the design bounds) of a
//! machine's state record, the inputs its steps read, finite-state transition guards,
//! effect postcondition updates, and `rule ... for M` state invariants.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::sync::Arc;

use fair_base::NodePath;
use fair_names::symbols::{FnId, Group as _, Routine};
use fair_syntax::NodeRef;
use fair_terms::{
    Arith, Atom, CallRef, Callee, Constructed, Domain, Form, LocalRef, Logic, MemberIn, Operation,
    Ordered, Pat, PlaceRoot, TermRef, Test, Undecided, Written,
};
use fair_types::kind::{Base, TyForm, TyId, kinds};
use fair_types::num::NumBase;

use super::declared::{Declared, kind};
use super::handles::{MachineRef, StepGuard, StepRef};
use super::place::{Place, Root};
use crate::calls::Caller;
use crate::elaborated::HasTerms as _;
use crate::form::{CondParts, StepOn, ValueParts, Valued};
use crate::term::{Opened, read_past};

/// What values a field of the model, or an input, takes.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum FieldValues {
    /// `bool`'s, `["false", "true"]` (emitted as `BOOLEAN` in TLA+).
    Bool,
    /// The variants of a payloadless enum, by name in declaration order.
    Named,
    /// A whole number the design bounds: each value from the least its type allows to the last
    /// any comparison the model reads tells apart, in decimal, the last standing for itself and
    /// every value past it.
    Count,
}

/// A finite-domain field of a machine's state record (excluding the primary phase field), or an
/// input its steps read.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct StateFieldSpec {
    /// Field name on the state record, or the input's path: its fn's, or its event's with the name
    /// the event gives it.
    pub name: String,
    /// What values it takes.
    pub values: FieldValues,
    /// Finite set of value names in declaration order (`["false", "true"]` for `bool`).
    pub domain: Vec<String>,
    /// Explicit default value from the record field declaration, if any, as one of `domain`.
    pub default: Option<String>,
    /// The path of the design `var` it is, where it is one beside the state record rather than a
    /// field of it or an input.
    pub var: Option<NodePath>,
}

impl StateFieldSpec {
    /// Each value of a count with its number, least first; none for any other field.
    fn counts(&self) -> impl Iterator<Item = (i128, &String)> {
        todo!()
    }

    /// The value of a count that `n` is read as: itself, or the last value where `n` is past it;
    /// none where the field is no count or `n` is below its least.
    fn count_read_as(&self, n: i128) -> Option<&String> {
        todo!()
    }

    /// The last value of a count, which stands for itself and every value past it; none for any
    /// other field.
    #[must_use]
    pub fn last_count(&self) -> Option<&String> {
        todo!()
    }
}

/// A finite-domain boolean expression over a machine's phase and state fields.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum StateExpr {
    /// Constant `true`.
    True,
    /// Constant `false`.
    False,
    /// Primary state equals `variant`.
    PhaseIs(String),
    /// Finite state field equals `value` (`"true"`/`"false"` or enum variant name).
    FieldIs {
        /// Field name.
        field: String,
        /// Expected value name.
        value: String,
    },
    /// The step's input, a value the design leaves to the world or the step's event brings,
    /// equals `value`.
    InputIs {
        /// The input's path, as [`StateFieldSpec::name`] gives it.
        input: String,
        /// Expected value name.
        value: String,
    },
    /// Logical negation.
    Not(Box<StateExpr>),
    /// Logical conjunction.
    And(Vec<StateExpr>),
    /// Logical disjunction.
    Or(Vec<StateExpr>),
    /// Logical implication (`lhs => rhs`).
    Implies(Box<StateExpr>, Box<StateExpr>),
}

impl StateExpr {
    /// Evaluates this expression, which reads no input, against a concrete `(phase, fields)`
    /// state.
    #[must_use]
    pub fn eval(&self, phase: &str, fields: &BTreeMap<&str, &str>) -> bool {
        todo!()
    }

    /// Evaluates this expression against a concrete `(phase, fields)` state and the `inputs` of
    /// one step, each by its path.
    #[must_use]
    pub fn eval_in(
        &self,
        phase: &str,
        fields: &BTreeMap<&str, &str>,
        inputs: &BTreeMap<&str, &str>,
    ) -> bool {
        todo!()
    }

    /// Whether this expression holds at `(phase, fields)` for some value of the `inputs` it
    /// reads, which the world gives afresh at each step; where they have more than [`MOST_VALUES`]
    /// values, it may.
    #[must_use]
    pub fn may_hold(
        &self,
        phase: &str,
        fields: &BTreeMap<&str, &str>,
        inputs: &[StateFieldSpec],
    ) -> bool {
        todo!()
    }

    /// Collects every finite state field name referenced by this expression.
    pub fn referenced_fields(&self, out: &mut BTreeSet<String>) {
        todo!()
    }

    /// Whether this expression reads an input.
    #[must_use]
    pub fn reads_input(&self) -> bool {
        todo!()
    }

    /// Collects the path of every input this expression reads.
    pub fn referenced_inputs(&self, out: &mut BTreeSet<String>) {
        todo!()
    }

    /// This expression, over the state after the `earlier` calls of a step, as one over the state
    /// before the step: none where one of them leaves more than one value of a field it reads.
    fn after(self, earlier: &BTreeMap<String, FieldNext>) -> Option<StateExpr> {
        todo!()
    }

    /// Calls `each` on every comparison of a field or an input this expression holds.
    fn referenced(&self, each: &mut impl FnMut(&StateExpr)) {
        todo!()
    }
}

/// The most values of finite fields or inputs taken together that [`each_value`] lists.
pub const MOST_VALUES: usize = 4096;

/// Each value of `specs` together, by each one's name, none where they have more than
/// [`MOST_VALUES`].
#[must_use]
pub fn each_value<'a>(
    specs: impl IntoIterator<Item = &'a StateFieldSpec>,
) -> Option<Vec<BTreeMap<&'a str, &'a str>>> {
    todo!()
}

/// How a transition step updates one finite state field.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum FieldNext {
    /// Postcondition pins the field to a single finite value.
    Set(String),
    /// Postcondition excludes one finite value (`f' ≠ val`).
    Exclude(String),
    /// Postcondition pins the field to one of these values (`n' > 0` of a count).
    Among(Vec<String>),
    /// Conditional postcondition branches (`when cond then next`), falling back to `otherwise`.
    When {
        /// Ordered conditional branches evaluated against the state before the step and the
        /// inputs it took.
        branches: Vec<(StateExpr, FieldNext)>,
        /// Fallback update when no branch condition holds.
        otherwise: Box<FieldNext>,
    },
    /// Effect writes the field without pinning a single finite value.
    Any,
}

impl FieldNext {
    /// The values `field` may hold after a step that updates it so, taken in the state whose
    /// phase is `phase` and whose finite fields hold `known`, for some value of the `inputs` it
    /// reads: each of its domain where the update names a value it has none of, or where those
    /// inputs have more than [`MOST_VALUES`] values.
    #[must_use]
    pub fn values<'s>(
        &'s self,
        field: &'s StateFieldSpec,
        phase: &str,
        known: &BTreeMap<&str, &str>,
        inputs: &[StateFieldSpec],
    ) -> Vec<&'s str> {
        todo!()
    }

    /// As [`FieldNext::values`], where the step took `inputs`, each by its path.
    fn values_in<'s>(
        &'s self,
        field: &'s StateFieldSpec,
        phase: &str,
        known: &BTreeMap<&str, &str>,
        inputs: &BTreeMap<&str, &str>,
    ) -> Vec<&'s str> {
        todo!()
    }

    /// Collects every finite state field name referenced by conditional branch guards.
    pub fn referenced_fields(&self, out: &mut BTreeSet<String>) {
        todo!()
    }

    /// Collects the path of every input referenced by conditional branch guards.
    pub fn referenced_inputs(&self, out: &mut BTreeSet<String>) {
        todo!()
    }

    /// Calls `each` on the condition of every branch.
    fn conditions(&self, each: &mut impl FnMut(&StateExpr)) {
        todo!()
    }

    /// Whether it updates the field at every state, and not only where a `when` holds.
    fn at_every_state(&self) -> bool {
        todo!()
    }

    /// Whether it leaves one value in each state for each value of the inputs it reads.
    #[must_use]
    pub fn leaves_one(&self) -> bool {
        todo!()
    }

    /// Where a field this updates holds `value` after it, over the state before it; none where
    /// it leaves more than one value.
    fn gives(&self, value: &str) -> Option<StateExpr> {
        todo!()
    }

    /// This update of a call as one of the whole step, whose `earlier` calls updated the state it
    /// is over: none where one of them leaves more than one value of a field it reads.
    fn after(self, earlier: &BTreeMap<String, FieldNext>) -> Option<FieldNext> {
        todo!()
    }
}

/// A lowered state invariant (`rule ... for M`) checked by the model checker.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct MachineInvariant {
    /// Rule path.
    pub name: NodePath,
    /// Its premise ([`crate::term::Opened::premised`]) as one state predicate, none where it
    /// holds at every state.
    pub premise: Option<StateExpr>,
    /// What it states where its premise holds.
    pub consequent: StateExpr,
}

impl MachineInvariant {
    /// The whole rule as one state predicate over phase and finite fields.
    #[must_use]
    pub fn expr(&self) -> StateExpr {
        todo!()
    }
}

/// A `must` rule of an effect a step calls that the model reads whole as the step's update.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct ReadUpdate {
    /// Rule path.
    pub rule: NodePath,
    /// Its `when` as a state predicate over the state before the step, none where the update
    /// holds at every state.
    pub when: Option<StateExpr>,
    /// Where the model holds its update exactly, over the state before the step: none where it
    /// does at every state, else where each count it steps or keeps is below its last value,
    /// which stands for more values than one.
    pub exact: Option<StateExpr>,
}

/// What a machine's finite model leaves out of what its design states, so that nothing checks
/// it there.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum ModelLoss {
    /// A step whose guard holds a condition the model cannot read: the model lets the step be
    /// taken, and passed over, without it.
    Guard {
        /// The step in words.
        step: String,
    },
    /// A `must` rule of an effect a step calls that the model does not read whole: what it
    /// does not read leaves the fields the effect writes free.
    Update {
        /// Rule path.
        rule: NodePath,
    },
    /// A `must` rule of the machine that the model does not check.
    Rule {
        /// Rule path.
        rule: NodePath,
    },
    /// A step that ends the run, after which the model follows nothing.
    Exit {
        /// The step in words.
        step: String,
    },
    /// A state and an event or op that no transition and no `otherwise` answers for some
    /// input, where the model asks nothing of the step.
    Open {
        /// State name.
        state: String,
        /// Event or op path.
        event: String,
    },
    /// A rule of a step's call that states what holds between two calls of the step.
    Between(Between),
    /// A design `var` the rules of the machine's effects read or set, of a type the model could
    /// hold, which it does not hold.
    Var {
        /// The var's path.
        var: NodePath,
        /// Why the model does not hold it.
        why: VarOut,
        /// The `must` rules of the machine's effects that read or set it.
        rules: Vec<NodePath>,
    },
    /// An error of the design that the machine rests on, so nothing found of the model is found
    /// of the machine.
    Error {
        /// The file and line it stands at.
        at: String,
        /// What it says.
        error: String,
    },
}

/// A rule of a step's call that states what holds between two calls of the step, after one and
/// before the next: a later call of the step writes over what it sets, or it primes nothing and
/// so states what holds before its own call, which is not the step's first.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Between {
    /// Rule path.
    pub rule: NodePath,
    /// The call after which it holds.
    pub after: NodePath,
    /// The call before which it holds.
    pub before: NodePath,
}

impl fmt::Display for Between {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// Why a machine's model does not hold a design `var` of a type it could hold.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum VarOut {
    /// A call other than one of the machine's steps writes it, so it may change between two of
    /// them.
    Shared,
    /// A field of the machine's state record has its name.
    NameTaken,
}

impl fmt::Display for VarOut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl fmt::Display for ModelLoss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// Extracted finite-domain model metadata for one machine.
#[derive(Clone, Debug, Default)]
pub struct FiniteMachine {
    /// Modeled finite-domain state fields (only those with defaults or referenced by guards,
    /// updates, or invariants).
    pub fields: Vec<StateFieldSpec>,
    /// The inputs its guards and updates read, which the world gives afresh at each step: each
    /// call of a fn with no argument whose value is any of a finite type, and each value of a
    /// finite type the step's event brings.
    pub inputs: Vec<StateFieldSpec>,
    /// What the state record states of itself (`record ... where`), as far as it lowers.
    pub within: Vec<StateExpr>,
    /// Whether `within` is all the record states of the fields the model holds.
    pub within_whole: bool,
    /// Lowered `rule ... for M` state invariants.
    pub invariants: Vec<MachineInvariant>,
    /// The `must` rules of the machine that do not lower to invariants.
    pub losses: Vec<ModelLoss>,
}

/// Extracted finite-domain guard and field updates for one transition step.
#[derive(Clone, Debug, Default)]
pub struct FiniteStep {
    /// Lowered finite-state guard predicate, if any.
    pub guard: Option<StateExpr>,
    /// Whether `guard` is the step's whole guard, so the step is taken exactly where it holds.
    pub guard_whole: bool,
    /// Ordered finite-field updates implied by the step's `do` calls.
    pub updates: BTreeMap<String, FieldNext>,
    /// The rules of its calls that `updates` reads whole and holds in the state after the step.
    pub reads: Vec<ReadUpdate>,
    /// The `must` rules of its calls whose update the model does not read whole, or cannot hold
    /// in the state after the step.
    pub lost: Vec<NodePath>,
    /// The `must` rules of its calls that state what holds between two of them, which cost the
    /// step nothing, since the model still holds the state after it.
    pub between: Vec<Between>,
    /// The step in words.
    said: String,
}

impl FiniteStep {
    /// What of the step's guard and of its calls' rules the model leaves out.
    pub fn losses(&self) -> impl Iterator<Item = ModelLoss> + '_ {
        todo!()
    }
}

/// A rule of an effect a step calls, read whole, with what it sets.
struct ReadRule {
    update: ReadUpdate,
    sets: Sets,
}

/// What a rule sets of each field it speaks of: a value, or none where it keeps the field.
type Sets = Vec<(String, Option<FieldNext>)>;

impl ReadRule {
    /// Whether `updates`, the step's updates once every call is read, hold what it sets: an
    /// unconditional rule's value, or its branch under its `when`. A field a conditional rule
    /// keeps has no branch the model can hold.
    fn held_by(&self, updates: &BTreeMap<String, FieldNext>) -> bool {
        todo!()
    }

    /// Whether `updates`, once a later call is read, write over each field it sets or keeps with
    /// an update that holds at every state, so the state after the step holds that call's and
    /// not this rule's; a field a later call updates only where a `when` holds is not.
    fn written_over(&self, updates: &BTreeMap<String, FieldNext>) -> bool {
        todo!()
    }
}

/// Lookup table for resolving machine state/field reads in terms.
#[derive(Clone)]
pub struct FiniteContext<'m> {
    machine: MachineRef<'m>,
    doer: Place,
    state_place: Place,
    /// Each finite field of the state record, by its place under the instance, and each design
    /// var the model holds, by its own place.
    fields: BTreeMap<Place, StateFieldSpec>,
    /// Each design var of a type the model could hold that it leaves out.
    vars_out: Vec<ModelLoss>,
    /// Each input a step may read, by its fn: see [`world_inputs`].
    inputs: Arc<BTreeMap<FnId, StateFieldSpec>>,
    /// Each input a step may read of its event, by the name its case binds: see
    /// [`event_values`].
    brought: Arc<Vec<(LocalRef<'m>, StateFieldSpec)>>,
    /// What the call whose rule is read passes, by the parameter the rule reads it as: see
    /// [`FiniteContext::passing`].
    passed: Vec<(LocalRef<'m>, TermRef<'m>)>,
    /// What the state record states of itself, where it does.
    condition: Option<Opened<'m, CondParts>>,
}

/// What the record that holds the state of `machine` states of itself, where it does.
fn record_condition(machine: MachineRef<'_>) -> Option<Opened<'_, CondParts>> {
    todo!()
}

/// Each name a case of `machine` binds to a field of its event or an input of its op, where that
/// value is one of a finite type, which a guard reads as an input of its step. One event's value
/// is one input whatever each case names it.
fn event_values(machine: MachineRef<'_>) -> Vec<(LocalRef<'_>, StateFieldSpec)> {
    todo!()
}

/// Each fn of `model` with no parameter whose value is any of a finite type, with no `where`
/// (`fn f → bool ∈ bool`): a value the design leaves to the world, which a guard that calls it
/// reads as an input of its step.
fn world_inputs(model: &super::Modelled) -> BTreeMap<FnId, StateFieldSpec> {
    todo!()
}

/// What values `ty` takes, and their names, where they are few: `bool`'s or a payloadless enum's.
fn finite_domain(model: &super::Modelled, ty: TyId) -> Option<(FieldValues, Vec<String>)> {
    todo!()
}

/// The least value of `ty` where it is `int` refined below by a number (`int where self ≥ 0`).
fn count_least(model: &super::Modelled, ty: TyId) -> Option<i128> {
    todo!()
}

/// The whole number `term` is where the design writes it: a literal with no unit, a const whose
/// value is one, or the negation of one.
fn number_of(term: TermRef<'_>, model: &super::Modelled, depth: usize) -> Option<i128> {
    todo!()
}

/// A comparison of a count with a number, read as of the count alone: `x ⋈ to`, `=` where
/// `order` is none.
#[derive(Clone, Copy)]
struct Compared {
    order: Option<Ordered>,
    to: i128,
}

impl Compared {
    /// Whether the count's value `n` holds it.
    fn holds(self, n: i128) -> bool {
        todo!()
    }

    /// The least value from which it tells no two values apart.
    fn last(self) -> i128 {
        todo!()
    }
}

/// Whether the inclusive integer span `low..=high` has at least two values and fits within [`MOST_VALUES`] without signed overflow.
fn count_span_fits(low: i128, high: i128) -> bool {
    todo!()
}

impl<'m> FiniteContext<'m> {
    /// Builds finite-field context for `machine`.
    #[must_use]
    pub fn of(machine: MachineRef<'m>) -> FiniteContext<'m> {
        todo!()
    }

    /// Gives each count its values, from its least to the last the design tells apart, and drops one with too many. `counts` holds each by its place, with its least value and its default.
    fn bound_counts(&mut self, counts: BTreeMap<Place, (i128, Option<i128>)>) {
        todo!()
    }

    /// The last value of each count that a comparison of it with a number tells apart, over the
    /// guards of the machine's steps, the rules of the effects they call and the machine's rules,
    /// through each call of a fn with no argument; a count no such comparison reads has none.
    fn count_lasts(&self) -> BTreeMap<String, i128> {
        todo!()
    }

    /// This context as the rules of an effect are read under one call of it, which passes `args`
    /// for `params`. An argument that reads the state is left out, since an earlier call of the
    /// step may have changed what it reads.
    fn passing(&self, params: &[LocalRef<'m>], args: &[TermRef<'m>]) -> FiniteContext<'m> {
        todo!()
    }

    /// `term` past what only says its type, and for a parameter of the call read, what the call
    /// passes for it.
    fn read_as_passed(&self, term: TermRef<'m>) -> TermRef<'m> {
        todo!()
    }

    /// The one value of a finite type `term` is where the design writes it.
    fn value_of(&self, term: TermRef<'m>) -> Option<String> {
        todo!()
    }

    /// The input a call of `function` with no argument reads, where it is one.
    fn input(&self, function: FnId) -> Option<&StateFieldSpec> {
        todo!()
    }

    /// Each input a step may read, as many times as a case binds it.
    fn any_inputs(&self) -> impl Iterator<Item = &StateFieldSpec> {
        todo!()
    }

    /// Lowers one step's finite guard and effect postcondition updates.
    #[must_use]
    pub fn step(&self, step: StepRef<'m>) -> FiniteStep {
        todo!()
    }

    /// Lowers all `rule ... for M` state invariants and filters `fields` to those actively used.
    #[must_use]
    pub fn finish(&self, steps: &[FiniteStep]) -> FiniteMachine {
        todo!()
    }

    /// Each part of what the state record states of itself that lowers and reads only fields among
    /// `used`, and whether no other part reads one of them.
    fn within(&self, used: &BTreeSet<String>) -> (Vec<StateExpr>, bool) {
        todo!()
    }

    /// Lowers `term` as a predicate of the state alone, none where it reads an input, which no
    /// state holds.
    fn lower_state(&self, term: TermRef<'m>) -> Option<StateExpr> {
        todo!()
    }

    /// The machine rule `rule` as its premise, none where it has none, and its consequent, each a
    /// state predicate; none where it has an event occasion, takes inputs or has a part that does
    /// not lower.
    fn invariant(&self, rule: Declared<'m, kind::Rule>) -> Option<(Option<StateExpr>, StateExpr)> {
        todo!()
    }

    /// The step's guard as far as it lowers, and whether it lowers whole.
    fn step_guard(&self, step: StepRef<'m>) -> (Option<StateExpr>, bool) {
        todo!()
    }

    /// The step's updates, and the rules they read whole and hold once every call is read. A rule
    /// read whole that another rule of its call pins against is lost. One a later call writes
    /// over, at every state, holds only between the two calls, as does a rule that primes nothing
    /// of a call that is not the step's first; the state after the step still holds the rest. One
    /// a later call writes over only where a `when` holds is lost.
    fn step_updates(
        &self,
        step: StepRef<'m>,
        lost: &mut Vec<NodePath>,
        between: &mut Vec<Between>,
    ) -> (BTreeMap<String, FieldNext>, Vec<ReadUpdate>) {
        todo!()
    }

    /// Reads the `writes` and `must` rules of `effect`, called with `args`, into `updates`, which
    /// hold those of the calls before it: each rule read whole into `read`, each that primes
    /// nothing and is not read into `asserts`, and each other into `lost`.
    fn apply_effect_updates(
        &self,
        (effect, args): (Declared<'m, kind::Effect>, &[TermRef<'m>]),
        updates: &mut BTreeMap<String, FieldNext>,
        read: &mut Vec<ReadRule>,
        asserts: &mut Vec<NodePath>,
        lost: &mut Vec<NodePath>,
    ) {
        todo!()
    }

    /// What `term`, stated under a `when` after the `earlier` calls of the step, sets of each field,
    /// with each count it steps or keeps into `stepped`, and whether that is all it states.
    fn sets_where(
        &self,
        term: TermRef<'m>,
        earlier: &BTreeMap<String, FieldNext>,
        stepped: &mut BTreeSet<String>,
    ) -> (bool, Sets) {
        todo!()
    }

    /// As [`FiniteContext::sets_where`] of a `term` that holds at every state, which it reads into
    /// `updates`, those of its call.
    fn sets_always(
        &self,
        term: TermRef<'m>,
        earlier: &BTreeMap<String, FieldNext>,
        updates: &mut BTreeMap<String, FieldNext>,
        stepped: &mut BTreeSet<String>,
    ) -> (bool, Sets) {
        todo!()
    }

    /// Reads the primed finite-field updates `term` states into `updates`, with each count it
    /// steps or keeps into `stepped`, and says whether it read every conjunct.
    fn collect_primed_updates(
        &self,
        term: TermRef<'m>,
        updates: &mut BTreeMap<String, FieldNext>,
        stepped: &mut BTreeSet<String>,
    ) -> bool {
        todo!()
    }

    fn primed_field_eq(&self, l: TermRef<'m>, r: TermRef<'m>) -> Option<(String, String)> {
        todo!()
    }

    /// Reads that one of `l` and `r`, a field after the step, holds what the other reads of the
    /// state before it and of its inputs, into `updates`, and says whether it does.
    fn primed_field_read(
        &self,
        l: TermRef<'m>,
        r: TermRef<'m>,
        updates: &mut BTreeMap<String, FieldNext>,
    ) -> bool {
        todo!()
    }

    fn primed_field_same(&self, l: TermRef<'m>, r: TermRef<'m>) -> Option<String> {
        todo!()
    }

    fn is_bool_field(&self, name: &str) -> bool {
        todo!()
    }

    /// The count named `name`, where the model holds one.
    fn count(&self, name: &str) -> Option<&StateFieldSpec> {
        todo!()
    }

    /// The count `term` reads, before the step or after it where `primed`, with the whole number
    /// added to it (`n + 1`).
    fn count_read(&self, term: TermRef<'m>, primed: bool) -> Option<(String, i128)> {
        todo!()
    }

    /// `term` as a comparison of a count, before the step or after it where `primed`, with a
    /// number: the count's name and what it states of the count alone.
    fn count_compared(&self, term: TermRef<'m>, primed: bool) -> Option<(String, Compared)> {
        todo!()
    }

    /// Where the count `name` holds `compared`, over its values.
    fn count_holds(&self, name: &str, compared: Compared) -> StateExpr {
        todo!()
    }

    /// The update `term` states of a count after the step: the values it may take, or a step up
    /// by a whole number from its value before, with whether it is such a step, which the model
    /// holds exactly only below the count's last value.
    fn count_next(&self, term: TermRef<'m>) -> Option<(String, FieldNext, bool)> {
        todo!()
    }

    fn lower_expr(&self, term: TermRef<'m>) -> Option<StateExpr> {
        todo!()
    }

    /// Lowers the conjuncts of `term` that lower, dropping the others, and clears `whole` when
    /// it drops one.
    fn lower_conjuncts(&self, term: TermRef<'m>, whole: &mut bool) -> Option<StateExpr> {
        todo!()
    }

    /// Lowers that `term` is false, as each part of that which lowers, and clears `whole` when
    /// it drops one.
    fn lower_failed(&self, term: TermRef<'m>, whole: &mut bool) -> Option<StateExpr> {
        todo!()
    }

    fn lower_expr_depth(
        &self,
        term: TermRef<'m>,
        mut partial: Option<&mut bool>,
        depth: usize,
    ) -> Option<StateExpr> {
        todo!()
    }

    /// `term`, an `=` or an order, as a state predicate: of a count with a number, or of the
    /// phase, a finite field or an input with one of its values.
    fn lower_compared(&self, term: TermRef<'m>) -> Option<StateExpr> {
        todo!()
    }

    /// The phase, finite field or input `term` reads.
    fn finite_read(&self, term: TermRef<'m>) -> Option<FieldRef> {
        todo!()
    }

    fn field_of_place(&self, place: &Place) -> Option<FieldRef> {
        todo!()
    }

    fn field_of_machine_place(&self, term: TermRef<'m>) -> Option<FieldRef> {
        todo!()
    }

    fn field_of_effect_place(&self, term: TermRef<'m>, primed: bool) -> Option<FieldRef> {
        todo!()
    }
}

/// The place `term` reads in an effect's rule, where `doer` is the instance, after the step where
/// `primed`.
fn effect_place(doer: &Place, term: TermRef<'_>, primed: bool) -> Option<Place> {
    todo!()
}

/// A count's least value, and its first value where its declaration writes one.
type CountFrom = (i128, Option<i128>);

/// The spec of a field or var named `name` of type `ty`, where the model can hold it, with
/// `first`, the value its declaration writes, as its default; and for a count, where it starts.
/// A count has no values yet, so the reading of its bounds finds it.
fn held_spec(
    model: &super::Modelled,
    ty: TyId,
    name: String,
    first: Option<TermRef<'_>>,
    var: Option<NodePath>,
) -> Option<(StateFieldSpec, Option<CountFrom>)> {
    todo!()
}

/// The `must` rules of the effects the steps of `machine` call, whose instance is `doer`, that
/// read or set `place` or a place under it.
fn rules_over(machine: MachineRef<'_>, doer: &Place, place: &Place) -> Vec<NodePath> {
    todo!()
}

/// Whether the steps of `machine` make every write of `var`: each effect whose `writes` names it
/// is called by them and by no other caller, and no method and no op's line names it.
fn written_only_by(machine: MachineRef<'_>, var: Declared<'_, kind::Var>) -> bool {
    todo!()
}

#[derive(Clone)]
enum FieldRef {
    Phase,
    Field(String),
    /// An input, by its path.
    Input(String),
}

impl FieldRef {
    fn equals(self, value: String) -> StateExpr {
        todo!()
    }
}

/// Whether `term` names no place after the step: a claim of the state before its call.
fn primes_nothing(term: TermRef<'_>) -> bool {
    todo!()
}

fn const_value_of(term: TermRef<'_>, model: &super::Modelled) -> Option<String> {
    todo!()
}

/// `then` where `cond` holds, and `otherwise` where it does not.
fn either(cond: &StateExpr, then: StateExpr, otherwise: StateExpr) -> StateExpr {
    todo!()
}

fn negate_expr(expr: StateExpr) -> StateExpr {
    todo!()
}

fn push_conjunct(out: &mut Vec<StateExpr>, expr: StateExpr) {
    todo!()
}

fn simplify_and(mut items: Vec<StateExpr>) -> StateExpr {
    todo!()
}
