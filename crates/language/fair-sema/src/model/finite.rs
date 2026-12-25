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
        (self.domain.iter())
            .filter(|_| self.values == FieldValues::Count)
            .filter_map(|value| value.parse().ok().map(|n| (n, value)))
    }

    /// The value of a count that `n` is read as: itself, or the last value where `n` is past it;
    /// none where the field is no count or `n` is below its least.
    fn count_read_as(&self, n: i128) -> Option<&String> {
        let mut last = None;
        for (value, said) in self.counts() {
            if value == n {
                return Some(said);
            }
            if value > n {
                return None;
            }
            last = Some(said);
        }
        last
    }

    /// The last value of a count, which stands for itself and every value past it; none for any
    /// other field.
    #[must_use]
    pub fn last_count(&self) -> Option<&String> {
        self.counts().last().map(|(_, said)| said)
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
        self.eval_in(phase, fields, &BTreeMap::new())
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
        let at = |of: &BTreeMap<&str, &str>, name: &str, value: &str| {
            of.get(name).is_some_and(|cur| *cur == value)
        };
        match self {
            StateExpr::True => true,
            StateExpr::False => false,
            StateExpr::PhaseIs(v) => phase == v,
            StateExpr::FieldIs { field, value } => at(fields, field, value),
            StateExpr::InputIs { input, value } => at(inputs, input, value),
            StateExpr::Not(inner) => !inner.eval_in(phase, fields, inputs),
            StateExpr::And(items) => items.iter().all(|e| e.eval_in(phase, fields, inputs)),
            StateExpr::Or(items) => items.iter().any(|e| e.eval_in(phase, fields, inputs)),
            StateExpr::Implies(lhs, rhs) => {
                !lhs.eval_in(phase, fields, inputs) || rhs.eval_in(phase, fields, inputs)
            }
        }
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
        let mut read = BTreeSet::new();
        self.referenced_inputs(&mut read);
        let read = inputs.iter().filter(|input| read.contains(&input.name));
        each_value(read)
            .is_none_or(|worlds| (worlds.iter()).any(|world| self.eval_in(phase, fields, world)))
    }

    /// Collects every finite state field name referenced by this expression.
    pub fn referenced_fields(&self, out: &mut BTreeSet<String>) {
        self.referenced(&mut |expr| {
            if let StateExpr::FieldIs { field, .. } = expr {
                out.insert(field.clone());
            }
        });
    }

    /// Whether this expression reads an input.
    #[must_use]
    pub fn reads_input(&self) -> bool {
        let mut read = BTreeSet::new();
        self.referenced_inputs(&mut read);
        !read.is_empty()
    }

    /// Collects the path of every input this expression reads.
    pub fn referenced_inputs(&self, out: &mut BTreeSet<String>) {
        self.referenced(&mut |expr| {
            if let StateExpr::InputIs { input, .. } = expr {
                out.insert(input.clone());
            }
        });
    }

    /// This expression, over the state after the `earlier` calls of a step, as one over the state
    /// before the step: none where one of them leaves more than one value of a field it reads.
    fn after(self, earlier: &BTreeMap<String, FieldNext>) -> Option<StateExpr> {
        let each = |items: Vec<StateExpr>| -> Option<Vec<StateExpr>> {
            items.into_iter().map(|item| item.after(earlier)).collect()
        };
        Some(match self {
            StateExpr::FieldIs { field, value } => match earlier.get(&field) {
                Some(next) => next.gives(&value)?,
                None => StateExpr::FieldIs { field, value },
            },
            StateExpr::True
            | StateExpr::False
            | StateExpr::PhaseIs(_)
            | StateExpr::InputIs { .. } => self,
            StateExpr::Not(inner) => negate_expr(inner.after(earlier)?),
            StateExpr::And(items) => StateExpr::And(each(items)?),
            StateExpr::Or(items) => StateExpr::Or(each(items)?),
            StateExpr::Implies(lhs, rhs) => {
                StateExpr::Implies(Box::new(lhs.after(earlier)?), Box::new(rhs.after(earlier)?))
            }
        })
    }

    /// Calls `each` on every comparison of a field or an input this expression holds.
    fn referenced(&self, each: &mut impl FnMut(&StateExpr)) {
        match self {
            StateExpr::True | StateExpr::False | StateExpr::PhaseIs(_) => {}
            StateExpr::FieldIs { .. } | StateExpr::InputIs { .. } => each(self),
            StateExpr::Not(inner) => inner.referenced(each),
            StateExpr::And(items) | StateExpr::Or(items) => {
                for item in items {
                    item.referenced(each);
                }
            }
            StateExpr::Implies(lhs, rhs) => {
                lhs.referenced(each);
                rhs.referenced(each);
            }
        }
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
    let mut values: Vec<BTreeMap<&str, &str>> = vec![BTreeMap::new()];
    for spec in specs {
        if values.len().saturating_mul(spec.domain.len()) > MOST_VALUES {
            return None;
        }
        values = (values.iter())
            .flat_map(|known| {
                spec.domain.iter().map(move |value| {
                    let mut next = known.clone();
                    next.insert(spec.name.as_str(), value.as_str());
                    next
                })
            })
            .collect();
    }
    Some(values)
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
        let mut read = BTreeSet::new();
        self.referenced_inputs(&mut read);
        let read = inputs.iter().filter(|input| read.contains(&input.name));
        let Some(worlds) = each_value(read) else {
            return field.domain.iter().map(String::as_str).collect();
        };
        let mut values = Vec::new();
        for world in &worlds {
            for value in self.values_in(field, phase, known, world) {
                if !values.contains(&value) {
                    values.push(value);
                }
            }
        }
        values
    }

    /// As [`FieldNext::values`], where the step took `inputs`, each by its path.
    fn values_in<'s>(
        &'s self,
        field: &'s StateFieldSpec,
        phase: &str,
        known: &BTreeMap<&str, &str>,
        inputs: &BTreeMap<&str, &str>,
    ) -> Vec<&'s str> {
        let domain = || field.domain.iter().map(String::as_str);
        match self {
            FieldNext::Set(value) if field.domain.contains(value) => vec![value.as_str()],
            FieldNext::Set(_) | FieldNext::Any => domain().collect(),
            FieldNext::Exclude(value) => domain().filter(|other| other != value).collect(),
            FieldNext::Among(values) => domain()
                .filter(|value| values.iter().any(|one| one == value))
                .collect(),
            FieldNext::When {
                branches,
                otherwise,
            } => (branches.iter())
                .find(|(cond, _)| cond.eval_in(phase, known, inputs))
                .map_or(otherwise.as_ref(), |(_, next)| next)
                .values_in(field, phase, known, inputs),
        }
    }

    /// Collects every finite state field name referenced by conditional branch guards.
    pub fn referenced_fields(&self, out: &mut BTreeSet<String>) {
        self.conditions(&mut |cond| cond.referenced_fields(out));
    }

    /// Collects the path of every input referenced by conditional branch guards.
    pub fn referenced_inputs(&self, out: &mut BTreeSet<String>) {
        self.conditions(&mut |cond| cond.referenced_inputs(out));
    }

    /// Calls `each` on the condition of every branch.
    fn conditions(&self, each: &mut impl FnMut(&StateExpr)) {
        if let FieldNext::When {
            branches,
            otherwise,
        } = self
        {
            for (cond, next) in branches {
                each(cond);
                next.conditions(each);
            }
            otherwise.conditions(each);
        }
    }

    /// Whether it updates the field at every state, and not only where a `when` holds.
    fn at_every_state(&self) -> bool {
        !matches!(self, FieldNext::When { otherwise, .. } if **otherwise == FieldNext::Any)
    }

    /// Whether it leaves one value in each state for each value of the inputs it reads.
    #[must_use]
    pub fn leaves_one(&self) -> bool {
        match self {
            FieldNext::Set(_) => true,
            FieldNext::Exclude(_) | FieldNext::Among(_) | FieldNext::Any => false,
            FieldNext::When {
                branches,
                otherwise,
            } => otherwise.leaves_one() && branches.iter().all(|(_, next)| next.leaves_one()),
        }
    }

    /// Where a field this updates holds `value` after it, over the state before it; none where
    /// it leaves more than one value.
    fn gives(&self, value: &str) -> Option<StateExpr> {
        match self {
            FieldNext::Set(set) if set == value => Some(StateExpr::True),
            FieldNext::Set(_) => Some(StateExpr::False),
            FieldNext::Exclude(_) | FieldNext::Among(_) | FieldNext::Any => None,
            FieldNext::When {
                branches,
                otherwise,
            } => {
                let mut given = otherwise.gives(value)?;
                for (cond, next) in branches.iter().rev() {
                    given = either(cond, next.gives(value)?, given);
                }
                Some(given)
            }
        }
    }

    /// This update of a call as one of the whole step, whose `earlier` calls updated the state it
    /// is over: none where one of them leaves more than one value of a field it reads.
    fn after(self, earlier: &BTreeMap<String, FieldNext>) -> Option<FieldNext> {
        let FieldNext::When {
            branches,
            otherwise,
        } = self
        else {
            return Some(self);
        };
        let branches = (branches.into_iter())
            .map(|(cond, next)| Some((cond.after(earlier)?, next.after(earlier)?)))
            .collect::<Option<Vec<_>>>()?;
        Some(FieldNext::When {
            branches,
            otherwise: Box::new(otherwise.after(earlier)?),
        })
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
        match &self.premise {
            Some(premise) => {
                StateExpr::Implies(Box::new(premise.clone()), Box::new(self.consequent.clone()))
            }
            None => self.consequent.clone(),
        }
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
        write!(
            f,
            "it states what holds between the calls `{}` and `{}` of one step, and a tour sees the crate's state only before and after a step",
            self.after, self.before
        )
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
        f.write_str(match self {
            VarOut::Shared => {
                "an effect that writes it is not called by the machine's steps alone, so it may change where the model does not follow it"
            }
            VarOut::NameTaken => {
                "a field of the machine's state record, or another var the model holds, has its name"
            }
        })
    }
}

impl fmt::Display for ModelLoss {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ModelLoss::Guard { step } => {
                write!(
                    f,
                    "the guard of `{step}`, which the model does not read whole"
                )
            }
            ModelLoss::Update { rule } => {
                write!(
                    f,
                    "the update `{rule}`, which the model does not read whole"
                )
            }
            ModelLoss::Rule { rule } => {
                write!(f, "the rule `{rule}`, which the model does not check")
            }
            ModelLoss::Exit { step } => {
                write!(
                    f,
                    "the exit `{step}`, after which the model follows nothing"
                )
            }
            ModelLoss::Open { state, event } => write!(
                f,
                "`{state}` on `{event}`, which no case answers at every input, so the model asks nothing there"
            ),
            ModelLoss::Between(between) => {
                write!(f, "the rule `{}`: {between}", between.rule)
            }
            ModelLoss::Var { var, why, rules } => {
                let rules: Vec<String> = rules.iter().map(|rule| format!("`{rule}`")).collect();
                write!(
                    f,
                    "the design var `{var}`, which the model does not hold since {why}, so it reads none of the rules over it ({})",
                    rules.join(", ")
                )
            }
            ModelLoss::Error { at, error } => write!(f, "what rests on the error at {at}: {error}"),
        }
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
        let guard = (!self.guard_whole).then(|| ModelLoss::Guard {
            step: self.said.clone(),
        });
        guard
            .into_iter()
            .chain((self.lost.iter()).map(|rule| ModelLoss::Update { rule: rule.clone() }))
            .chain(self.between.iter().cloned().map(ModelLoss::Between))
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
        (self.sets.iter()).all(|(field, next)| match (&self.update.when, next) {
            (None, Some(next)) => updates.get(field) == Some(next),
            (None, None) => !updates.contains_key(field),
            (Some(when), Some(next)) => matches!(
                updates.get(field),
                Some(FieldNext::When { branches, .. })
                    if branches.iter().any(|(cond, then)| cond == when && then == next)
            ),
            (Some(_), None) => false,
        })
    }

    /// Whether `updates`, once a later call is read, write over each field it sets or keeps with
    /// an update that holds at every state, so the state after the step holds that call's and
    /// not this rule's; a field a later call updates only where a `when` holds is not.
    fn written_over(&self, updates: &BTreeMap<String, FieldNext>) -> bool {
        (self.sets.iter())
            .all(|(field, _)| updates.get(field).is_some_and(FieldNext::at_every_state))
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
    let model = machine.model();
    let record = machine.state_record()?;
    let stated = model.signed().shapes().invariant(record.id())?;
    model.bodies().open(stated).ok().flatten()
}

/// Each name a case of `machine` binds to a field of its event or an input of its op, where that
/// value is one of a finite type, which a guard reads as an input of its step. One event's value
/// is one input whatever each case names it.
fn event_values(machine: MachineRef<'_>) -> Vec<(LocalRef<'_>, StateFieldSpec)> {
    let model = machine.model();
    let symbols = model.signed().names().symbols();
    let mut brought: Vec<(LocalRef<'_>, StateFieldSpec)> = Vec::new();
    for step in machine.steps() {
        let Ok(StepGuard::Case(case)) = step.step_guard() else {
            continue;
        };
        let bound: Vec<(LocalRef<'_>, String)> = match case.on() {
            StepOn::Event(pat) => {
                let Pat::Test(Test::Arm(Constructed::Variant(event), fields), _) = pat.form()
                else {
                    continue;
                };
                let event = symbols.path(event.symbol());
                (fields.iter())
                    .filter_map(|(field, pat)| {
                        let Pat::Bind(local) = pat.form() else {
                            return None;
                        };
                        let name = symbols.get(field.symbol()).name();
                        Some((local, format!("{event}.{name}")))
                    })
                    .collect()
            }
            StepOn::Op(served) => {
                let op = symbols.path(served.op.symbol());
                (served.inputs.iter())
                    .filter_map(|bound| bound.local())
                    .map(|local| (local, format!("{op}.{}", local.name())))
                    .collect()
            }
        };
        for (local, name) in bound {
            if brought.iter().any(|(known, _)| *known == local) {
                continue;
            }
            if let Some((values, domain)) = finite_domain(model, local.ty()) {
                let spec = StateFieldSpec {
                    name,
                    values,
                    domain,
                    default: None,
                    var: None,
                };
                brought.push((local, spec));
            }
        }
    }
    brought
}

/// Each fn of `model` with no parameter whose value is any of a finite type, with no `where`
/// (`fn f → bool ∈ bool`): a value the design leaves to the world, which a guard that calls it
/// reads as an input of its step.
fn world_inputs(model: &super::Modelled) -> BTreeMap<FnId, StateFieldSpec> {
    let sigs = model.signed().sigs();
    let mut inputs = BTreeMap::new();
    for function in model.declared::<kind::Fn>() {
        let id = function.id();
        if !sigs.of(id).is_ok_and(|sig| sig.params.is_empty()) {
            continue;
        }
        let Ok(Some(body)) = model.bodies().open(id) else {
            continue;
        };
        let Form::Undecided(Undecided::Among {
            of: Domain::Type(ty),
            holds: None,
        }) = body.root().form()
        else {
            continue;
        };
        let Some((values, domain)) = finite_domain(model, ty) else {
            continue;
        };
        let name = function.path().to_string();
        inputs.insert(
            id,
            StateFieldSpec {
                name,
                values,
                domain,
                default: None,
                var: None,
            },
        );
    }
    inputs
}

/// What values `ty` takes, and their names, where they are few: `bool`'s or a payloadless enum's.
fn finite_domain(model: &super::Modelled, ty: TyId) -> Option<(FieldValues, Vec<String>)> {
    let types = model.signed().types();
    if matches!(
        types.kind(types.unrefined(ty)),
        TyForm::Base(kinds::BaseOf(Base::Bool))
    ) {
        return Some((
            FieldValues::Bool,
            vec!["false".to_owned(), "true".to_owned()],
        ));
    }
    let names = model.signed().names();
    let ways = model.signed().records().ways(types, ty).ok()?;
    let (_, variants) = ways.enumerated()?;
    if variants.iter().any(|v| names.layouts().carries(*v)) {
        return None;
    }
    let symbols = names.symbols();
    let vals = (variants.iter())
        .map(|v| symbols.get(v.symbol()).name().to_string())
        .collect();
    Some((FieldValues::Named, vals))
}

/// The least value of `ty` where it is `int` refined below by a number (`int where self ≥ 0`).
fn count_least(model: &super::Modelled, ty: TyId) -> Option<i128> {
    let types = model.signed().types();
    let TyForm::Refined(refined) = types.kind(ty) else {
        return None;
    };
    if !matches!(
        types.kind(types.unrefined(ty)),
        TyForm::Base(kinds::BaseOf(Base::Num(NumBase::Int)))
    ) {
        return None;
    }
    let Ok(Some(condition)) = model.bodies().open(refined.by) else {
        return None;
    };
    let itself = condition.itself()?;
    let is_itself =
        |term: TermRef<'_>| matches!(read_past(term).form(), Form::Local(local) if local == itself);
    (condition.root().conjuncts().into_iter())
        .filter_map(|term| {
            let Form::Op(Operation::Order(order, _, [l, r])) = read_past(term).form() else {
                return None;
            };
            let (order, bound) = if is_itself(l) {
                (order, r)
            } else if is_itself(r) {
                (order.flipped(), l)
            } else {
                return None;
            };
            let bound = number_of(bound, model, 0)?;
            match order {
                Ordered::AtLeast => Some(bound),
                Ordered::Greater => bound.checked_add(1),
                Ordered::Less | Ordered::AtMost => None,
            }
        })
        .max()
}

/// The whole number `term` is where the design writes it: a literal with no unit, a const whose
/// value is one, or the negation of one.
fn number_of(term: TermRef<'_>, model: &super::Modelled, depth: usize) -> Option<i128> {
    match read_past(term).form() {
        Form::Known(Written::Number(lit))
            if lit.unit.is_none() && lit.value.places() == 0 && lit.value.exponent().is_none() =>
        {
            i128::try_from(lit.value.digits()).ok()
        }
        Form::Atom(Atom::Const(id)) if depth < 8 => {
            let Ok(Some(value)) = model.bodies().open(Valued::Const(id)) else {
                return None;
            };
            number_of(value.root(), model, depth + 1)
        }
        Form::Op(Operation::Neg(_, of)) => number_of(of, model, depth)?.checked_neg(),
        _ => None,
    }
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
        match self.order {
            None => n == self.to,
            Some(Ordered::Less) => n < self.to,
            Some(Ordered::AtMost) => n <= self.to,
            Some(Ordered::Greater) => n > self.to,
            Some(Ordered::AtLeast) => n >= self.to,
        }
    }

    /// The least value from which it tells no two values apart.
    fn last(self) -> i128 {
        match self.order {
            Some(Ordered::Less | Ordered::AtLeast) => self.to,
            None | Some(Ordered::AtMost | Ordered::Greater) => self.to.saturating_add(1),
        }
    }
}

/// Whether the inclusive integer span `low..=high` has at least two values and fits within [`MOST_VALUES`] without signed overflow.
fn count_span_fits(low: i128, high: i128) -> bool {
    high > low
        && high
            .checked_sub(low)
            .is_some_and(|span| span < MOST_VALUES as i128)
}

impl<'m> FiniteContext<'m> {
    /// Builds finite-field context for `machine`.
    #[must_use]
    pub fn of(machine: MachineRef<'m>) -> FiniteContext<'m> {
        let doer = machine.doer();
        let state_place = machine.state().clone();
        let state_field = state_place.path().last().copied();
        let mut fields = BTreeMap::new();
        let mut counts = BTreeMap::new();
        let model = machine.model();
        let sigs = model.signed().sigs();

        if let Some(rec) = machine.state_record() {
            for member in rec.members() {
                let Some(field) = member.as_kind::<kind::Field>() else {
                    continue;
                };
                if Some(field.id()) == state_field {
                    continue;
                }
                let Ok(ty) = sigs.of(field.id()).copied() else {
                    continue;
                };
                let first = field.sound();
                let name = field.name().to_string();
                let Some((spec, count)) = held_spec(
                    model,
                    ty,
                    name,
                    first.as_ref().map(Opened::<ValueParts>::root),
                    None,
                ) else {
                    continue;
                };
                let place = doer.under(&[field.id()]);
                if let Some(count) = count {
                    counts.insert(place.clone(), count);
                }
                fields.insert(place, spec);
            }
        }

        let mut vars_out = Vec::new();
        for var in model.declared::<kind::Var>() {
            let place = var.place();
            let Ok(ty) = sigs.of(var.id()).copied() else {
                continue;
            };
            if place.root() == doer.root() {
                continue;
            }
            let Some((spec, count)) =
                held_spec(model, ty, var.name().to_string(), None, Some(var.path()))
            else {
                continue;
            };
            let rules = rules_over(machine, &doer, &place);
            if rules.is_empty() {
                continue;
            }
            let why = if (fields.values()).any(|field: &StateFieldSpec| field.name == spec.name) {
                Some(VarOut::NameTaken)
            } else if !written_only_by(machine, var) {
                Some(VarOut::Shared)
            } else {
                None
            };
            if let Some(why) = why {
                vars_out.push(ModelLoss::Var {
                    var: var.path(),
                    why,
                    rules,
                });
                continue;
            }
            if let Some(count) = count {
                counts.insert(place.clone(), count);
            }
            fields.insert(place, spec);
        }

        let mut context = FiniteContext {
            machine,
            doer,
            state_place,
            fields,
            vars_out,
            inputs: Arc::new(world_inputs(model)),
            brought: Arc::new(event_values(machine)),
            passed: Vec::new(),
            condition: record_condition(machine),
        };
        context.bound_counts(counts);
        context
    }

    /// Gives each count its values, from its least to the last the design tells apart, and drops one with too many. `counts` holds each by its place, with its least value and its default.
    fn bound_counts(&mut self, counts: BTreeMap<Place, (i128, Option<i128>)>) {
        let lasts = self.count_lasts();
        for (place, (least, default)) in counts {
            let Some(spec) = self.fields.get_mut(&place) else {
                continue;
            };
            match lasts.get(&spec.name) {
                Some(&last) if count_span_fits(least, last) => {
                    spec.domain = (least..=last).map(|n| n.to_string()).collect();
                    spec.default = default.and_then(|n| spec.count_read_as(n).cloned());
                }
                _ => {
                    self.fields.remove(&place);
                }
            }
        }
    }

    /// The last value of each count that a comparison of it with a number tells apart, over the
    /// guards of the machine's steps, the rules of the effects they call and the machine's rules,
    /// through each call of a fn with no argument; a count no such comparison reads has none.
    fn count_lasts(&self) -> BTreeMap<String, i128> {
        let model = self.machine.model();
        let mut read: Vec<TermRef<'m>> = Vec::new();
        for step in self.machine.steps() {
            if let Ok(StepGuard::Case(case)) = step.step_guard() {
                read.extend(case.holds());
                read.extend(case.fails());
            }
            for (callee, _, _) in step.calls() {
                let Some(effect) = callee.declared().as_kind::<kind::Effect>() else {
                    continue;
                };
                let Some(doer) = effect.any().as_kind::<kind::DoerDecl>() else {
                    continue;
                };
                for rule in doer.rules() {
                    if let Ok(Some(contract)) = model.bodies().open(rule.id()) {
                        read.extend(contract.when());
                        read.push(contract.then());
                    }
                }
            }
        }
        read.extend(self.condition.map(|stated| stated.root()));
        for rule in self.machine.declared().rules() {
            if let Ok(Some(contract)) = model.bodies().open(rule.id()) {
                let claim = contract.premised();
                read.push(claim.consequent);
                read.extend(claim.premise);
            }
        }
        let mut lasts = BTreeMap::new();
        let mut open: Vec<(TermRef<'m>, usize)> = read.into_iter().map(|term| (term, 0)).collect();
        while let Some((term, depth)) = open.pop() {
            for under in term.descendants() {
                for primed in [false, true] {
                    if let Some((name, compared)) = self.count_compared(under, primed) {
                        let last = lasts.entry(name).or_insert(compared.last());
                        *last = (*last).max(compared.last());
                    }
                }
                if let Form::Call(Callee::Fn(function), _, args) = under.form()
                    && args.is_empty()
                    && depth < 8
                    && let Ok(Some(body)) = model.bodies().open(function)
                {
                    open.push((body.root(), depth + 1));
                }
            }
        }
        lasts
    }

    /// This context as the rules of an effect are read under one call of it, which passes `args`
    /// for `params`. An argument that reads the state is left out, since an earlier call of the
    /// step may have changed what it reads.
    fn passing(&self, params: &[LocalRef<'m>], args: &[TermRef<'m>]) -> FiniteContext<'m> {
        let passed = (params.iter().copied().zip(args.iter().copied()))
            .filter(|(_, arg)| {
                !(arg.descendants().iter())
                    .any(|under| self.field_of_machine_place(*under).is_some())
            })
            .collect();
        FiniteContext {
            passed,
            ..self.clone()
        }
    }

    /// `term` past what only says its type, and for a parameter of the call read, what the call
    /// passes for it.
    fn read_as_passed(&self, term: TermRef<'m>) -> TermRef<'m> {
        let term = read_past(term);
        let Form::Local(local) = term.form() else {
            return term;
        };
        (self.passed.iter())
            .find(|(param, _)| *param == local)
            .map_or(term, |(_, arg)| read_past(*arg))
    }

    /// The one value of a finite type `term` is where the design writes it.
    fn value_of(&self, term: TermRef<'m>) -> Option<String> {
        const_value_of(self.read_as_passed(term), self.machine.model())
    }

    /// The input a call of `function` with no argument reads, where it is one.
    fn input(&self, function: FnId) -> Option<&StateFieldSpec> {
        self.inputs.get(&function)
    }

    /// Each input a step may read, as many times as a case binds it.
    fn any_inputs(&self) -> impl Iterator<Item = &StateFieldSpec> {
        (self.inputs.values()).chain(self.brought.iter().map(|(_, spec)| spec))
    }

    /// Lowers one step's finite guard and effect postcondition updates.
    #[must_use]
    pub fn step(&self, step: StepRef<'m>) -> FiniteStep {
        let mut lost = Vec::new();
        let mut between = Vec::new();
        let (guard, guard_whole) = self.step_guard(step);
        let (updates, reads) = self.step_updates(step, &mut lost, &mut between);
        FiniteStep {
            guard,
            guard_whole,
            updates,
            reads,
            lost,
            between,
            said: fair_base::Plainly(&step.said()).to_string(),
        }
    }

    /// Lowers all `rule ... for M` state invariants and filters `fields` to those actively used.
    #[must_use]
    pub fn finish(&self, steps: &[FiniteStep]) -> FiniteMachine {
        let mut invariants = Vec::new();
        let mut losses = Vec::new();

        for rule in self.machine.declared().rules().filter(Declared::is_must) {
            match self.invariant(rule) {
                Some((premise, consequent)) => invariants.push(MachineInvariant {
                    name: rule.path(),
                    premise,
                    consequent,
                }),
                None => losses.push(ModelLoss::Rule { rule: rule.path() }),
            }
        }

        let mut used = BTreeSet::new();
        let mut read = BTreeSet::new();
        for inv in &invariants {
            inv.expr().referenced_fields(&mut used);
        }
        for step in steps {
            if let Some(g) = &step.guard {
                g.referenced_fields(&mut used);
                g.referenced_inputs(&mut read);
            }
            for (field, next) in &step.updates {
                used.insert(field.clone());
                next.referenced_fields(&mut used);
                next.referenced_inputs(&mut read);
            }
        }

        // The fields of the state record first, then the design vars.
        let mut fields: Vec<StateFieldSpec> = self
            .fields
            .values()
            .filter(|f| used.contains(&f.name))
            .cloned()
            .collect();
        fields.sort_by_key(|field| field.var.is_some());
        losses.extend(self.vars_out.iter().cloned());
        let mut inputs: Vec<StateFieldSpec> = Vec::new();
        for input in self.any_inputs() {
            if read.contains(&input.name) && !inputs.contains(input) {
                inputs.push(input.clone());
            }
        }

        let (within, within_whole) = self.within(&used);
        FiniteMachine {
            fields,
            inputs,
            within,
            within_whole,
            invariants,
            losses,
        }
    }

    /// Each part of what the state record states of itself that lowers and reads only fields among
    /// `used`, and whether no other part reads one of them.
    fn within(&self, used: &BTreeSet<String>) -> (Vec<StateExpr>, bool) {
        let (mut within, mut whole) = (Vec::new(), true);
        for part in (self.condition.iter()).flat_map(|stated| stated.root().conjuncts()) {
            let mut read = BTreeSet::new();
            let expr = self.lower_state(part);
            if let Some(expr) = &expr {
                expr.referenced_fields(&mut read);
            }
            match expr {
                Some(expr) if read.is_subset(used) => push_conjunct(&mut within, expr),
                _ => {
                    whole &= !(part.descendants().iter()).any(|under| {
                        match self.field_of_machine_place(*under) {
                            Some(FieldRef::Field(name)) => used.contains(&name),
                            Some(FieldRef::Phase) => true,
                            Some(FieldRef::Input(_)) | None => false,
                        }
                    });
                }
            }
        }
        (within, whole)
    }

    /// Lowers `term` as a predicate of the state alone, none where it reads an input, which no
    /// state holds.
    fn lower_state(&self, term: TermRef<'m>) -> Option<StateExpr> {
        let expr = self.lower_expr(term)?;
        (!expr.reads_input()).then_some(expr)
    }

    /// The machine rule `rule` as its premise, none where it has none, and its consequent, each a
    /// state predicate; none where it has an event occasion, takes inputs or has a part that does
    /// not lower.
    fn invariant(&self, rule: Declared<'m, kind::Rule>) -> Option<(Option<StateExpr>, StateExpr)> {
        if !rule.on_events().is_empty() {
            return None;
        }
        let Ok(Some(contract)) = self.machine.model().bodies().open(rule.id()) else {
            return None;
        };
        let claim = contract.premised();
        if !claim.inputs.is_empty() {
            return None;
        }
        let consequent = self.lower_state(claim.consequent)?;
        let premise = (claim.premise.into_iter())
            .map(|term| self.lower_state(term))
            .collect::<Option<Vec<StateExpr>>>()?;
        Some((
            (!premise.is_empty()).then(|| simplify_and(premise)),
            consequent,
        ))
    }

    /// The step's guard as far as it lowers, and whether it lowers whole.
    fn step_guard(&self, step: StepRef<'m>) -> (Option<StateExpr>, bool) {
        let case = match step.step_guard() {
            Ok(StepGuard::Case(case)) => case,
            Ok(StepGuard::Always | StepGuard::Untaken) => return (None, true),
            Err(_) => return (None, false),
        };
        let mut whole = !case.tests_pattern();
        let mut conjuncts = Vec::new();
        for term in case.holds() {
            match self.lower_conjuncts(term, &mut whole) {
                Some(expr) => push_conjunct(&mut conjuncts, expr),
                None => whole = false,
            }
        }
        for term in case.fails() {
            if let Some(expr) = self.lower_failed(term, &mut whole) {
                push_conjunct(&mut conjuncts, expr);
            }
        }
        if conjuncts.is_empty() {
            (None, whole)
        } else {
            (Some(simplify_and(conjuncts)), whole)
        }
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
        let mut updates = BTreeMap::new();
        // Each rule read whole that held once its own call was read, with that call and the
        // first later call after which it no longer held.
        let mut held: Vec<(ReadRule, NodePath, Option<NodePath>)> = Vec::new();
        let mut before: Option<NodePath> = None;
        let written: Vec<CallRef<'m>> = (step.planned_calls().into_iter().flatten())
            .filter_map(Result::ok)
            .map(|(_, call)| call)
            .collect();
        for (at, (callee, _, _)) in step.calls().enumerate() {
            let call = callee.path();
            let Some(effect) = callee.declared().as_kind::<kind::Effect>() else {
                before = Some(call);
                continue;
            };
            let (mut read, mut asserts) = (Vec::new(), Vec::new());
            let args: Vec<TermRef<'m>> = (written.get(at))
                .filter(|written| written.callee.symbol() == effect.sym())
                .map_or_else(Vec::new, |written| written.args().collect());
            self.apply_effect_updates((effect, &args), &mut updates, &mut read, &mut asserts, lost);
            for (rule, _, broken) in &mut held {
                if broken.is_none() && !rule.held_by(&updates) {
                    *broken = Some(call.clone());
                }
            }
            for rule in read {
                if rule.held_by(&updates) {
                    held.push((rule, call.clone(), None));
                } else {
                    lost.push(rule.update.rule);
                }
            }
            for rule in asserts {
                match &before {
                    Some(after) => between.push(Between {
                        rule,
                        after: after.clone(),
                        before: call.clone(),
                    }),
                    None => lost.push(rule),
                }
            }
            before = Some(call);
        }
        let mut reads = Vec::new();
        for (rule, after, broken) in held {
            if rule.held_by(&updates) {
                reads.push(rule.update);
            } else if let (Some(before), true) = (broken, rule.written_over(&updates)) {
                between.push(Between {
                    rule: rule.update.rule,
                    after,
                    before,
                });
            } else {
                lost.push(rule.update.rule);
            }
        }
        (updates, reads)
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
        let mut effect_updates: BTreeMap<String, FieldNext> = BTreeMap::new();
        // Mark finite fields listed in `writes` as potentially modified unless pinned by a rule.
        if let Some(opened) = effect.sound() {
            for term in opened.writes() {
                if let Some(FieldRef::Field(name)) = self.field_of_effect_place(term, false) {
                    effect_updates.entry(name).or_insert(FieldNext::Any);
                }
            }
        }
        // Apply unconditional and conditional `must` postcondition rules under the effect.
        let model = self.machine.model();
        let mut cond_branches: BTreeMap<String, Vec<(StateExpr, FieldNext)>> = BTreeMap::new();
        if let Some(doer) = effect.any().as_kind::<kind::DoerDecl>() {
            for rule in doer.rules() {
                if !rule.is_must() {
                    continue;
                }
                let Ok(Some(contract)) = model.bodies().open(rule.id()) else {
                    lost.push(rule.path());
                    continue;
                };
                let then_term = contract.then();
                let mut stepped = BTreeSet::new();
                let called = self.passing(&contract.params(), args);
                let (mut read_whole, when, sets) = if let Some(when_term) = contract.when() {
                    let when_expr = called.lower_expr(when_term);
                    let Some(when_expr) = when_expr.and_then(|when| when.after(updates)) else {
                        lost.push(rule.path());
                        continue;
                    };
                    let (whole, sets) = called.sets_where(then_term, updates, &mut stepped);
                    for (field, next) in &sets {
                        if let Some(next) = next {
                            let branches = cond_branches.entry(field.clone()).or_default();
                            branches.push((when_expr.clone(), next.clone()));
                        }
                    }
                    (whole, Some(when_expr), sets)
                } else {
                    let (whole, sets) =
                        called.sets_always(then_term, updates, &mut effect_updates, &mut stepped);
                    (whole, None, sets)
                };
                let below_last: Vec<StateExpr> = (stepped.into_iter())
                    .filter_map(|name| {
                        let past = self.count(&name)?.last_count()?.clone();
                        Some(negate_expr(StateExpr::FieldIs {
                            field: name,
                            value: past,
                        }))
                    })
                    .collect();
                let exact = (!below_last.is_empty()).then(|| simplify_and(below_last));
                let exact = exact.map(|exact| exact.after(updates));
                read_whole &= exact != Some(None);
                if read_whole {
                    read.push(ReadRule {
                        update: ReadUpdate {
                            rule: rule.path(),
                            when,
                            exact: exact.flatten(),
                        },
                        sets,
                    });
                } else if primes_nothing(then_term) {
                    asserts.push(rule.path());
                } else {
                    lost.push(rule.path());
                }
            }
        }
        for (field, branches) in cond_branches {
            let current = effect_updates.get(&field);
            if matches!(current, None | Some(FieldNext::Any)) {
                effect_updates.insert(
                    field,
                    FieldNext::When {
                        branches,
                        otherwise: Box::new(FieldNext::Any),
                    },
                );
            }
        }
        for (field, next) in effect_updates {
            updates.insert(field, next);
        }
    }

    /// What `term`, stated under a `when` after the `earlier` calls of the step, sets of each field,
    /// with each count it steps or keeps into `stepped`, and whether that is all it states.
    fn sets_where(
        &self,
        term: TermRef<'m>,
        earlier: &BTreeMap<String, FieldNext>,
        stepped: &mut BTreeSet<String>,
    ) -> (bool, Sets) {
        // Each finite field starts as `Any`, so a field the rule keeps is one it removes.
        let mut updates: BTreeMap<String, FieldNext> = (self.fields.values())
            .map(|field| (field.name.clone(), FieldNext::Any))
            .collect();
        let mut whole = self.collect_primed_updates(term, &mut updates, stepped);
        let mut sets: Sets = (self.fields.values())
            .filter(|field| !updates.contains_key(&field.name))
            .map(|field| (field.name.clone(), None))
            .collect();
        for (field, next) in updates {
            if next == FieldNext::Any {
                continue;
            }
            match next.after(earlier) {
                Some(next) => sets.push((field, Some(next))),
                None => whole = false,
            }
        }
        (whole, sets)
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
        let before = updates.clone();
        let mut whole = self.collect_primed_updates(term, updates, stepped);
        let mut sets: Sets = (before.keys())
            .filter(|field| !updates.contains_key(*field))
            .map(|field| (field.clone(), None))
            .collect();
        for (field, next) in updates {
            if before.get(field) == Some(next) {
                continue;
            }
            let after = next.clone().after(earlier);
            whole &= after.is_some();
            *next = after.unwrap_or(FieldNext::Any);
            sets.push((field.clone(), Some(next.clone())));
        }
        (whole, sets)
    }

    /// Reads the primed finite-field updates `term` states into `updates`, with each count it
    /// steps or keeps into `stepped`, and says whether it read every conjunct.
    fn collect_primed_updates(
        &self,
        term: TermRef<'m>,
        updates: &mut BTreeMap<String, FieldNext>,
        stepped: &mut BTreeSet<String>,
    ) -> bool {
        let term = read_past(term);
        if let Some((name, next, steps)) = self.count_next(term) {
            if steps {
                stepped.insert(name.clone());
            }
            updates.insert(name, next);
            return true;
        }
        match term.form() {
            Form::Op(Operation::Logic(Logic::And, [l, r])) => {
                let left = self.collect_primed_updates(l, updates, stepped);
                let right = self.collect_primed_updates(r, updates, stepped);
                left && right
            }
            // `true` states no update: it holds of every next state.
            Form::Known(Written::Truth(true)) => true,
            Form::Op(Operation::Not { of, .. }) => {
                let inner = read_past(of);
                if let Some(FieldRef::Field(name)) = self.field_of_effect_place(inner, true)
                    && self.is_bool_field(&name)
                {
                    updates.insert(name, FieldNext::Set("false".to_owned()));
                    true
                } else if let Form::Op(Operation::Equal(_, _, [l, r])) = inner.form()
                    && let Some((name, val)) = self.primed_field_eq(l, r)
                {
                    if self.is_bool_field(&name) {
                        let opp = if val == "true" { "false" } else { "true" };
                        updates.insert(name, FieldNext::Set(opp.to_owned()));
                    } else {
                        updates.insert(name, FieldNext::Exclude(val));
                    }
                    true
                } else {
                    false
                }
            }
            Form::Op(Operation::Equal(_, _, [l, r])) => {
                if let Some((name, val)) = self.primed_field_eq(l, r) {
                    updates.insert(name, FieldNext::Set(val));
                    true
                } else if let Some(name) = self.primed_field_same(l, r) {
                    if self.count(&name).is_some() {
                        stepped.insert(name.clone());
                    }
                    updates.remove(&name);
                    true
                } else {
                    self.primed_field_read(l, r, updates)
                }
            }
            Form::Op(Operation::Logic(Logic::Iff, [l, r])) => self.primed_field_read(l, r, updates),
            _ => {
                if let Some(FieldRef::Field(name)) = self.field_of_effect_place(term, true)
                    && self.is_bool_field(&name)
                {
                    updates.insert(name, FieldNext::Set("true".to_owned()));
                    true
                } else {
                    false
                }
            }
        }
    }

    fn primed_field_eq(&self, l: TermRef<'m>, r: TermRef<'m>) -> Option<(String, String)> {
        if let Some(FieldRef::Field(name)) = self.field_of_effect_place(l, true)
            && let Some(val) = self.value_of(r)
        {
            return Some((name, val));
        }
        if let Some(FieldRef::Field(name)) = self.field_of_effect_place(r, true)
            && let Some(val) = self.value_of(l)
        {
            return Some((name, val));
        }
        None
    }

    /// Reads that one of `l` and `r`, a field after the step, holds what the other reads of the
    /// state before it and of its inputs, into `updates`, and says whether it does.
    fn primed_field_read(
        &self,
        l: TermRef<'m>,
        r: TermRef<'m>,
        updates: &mut BTreeMap<String, FieldNext>,
    ) -> bool {
        let found = [(l, r), (r, l)].into_iter().find_map(|(after, read)| {
            let FieldRef::Field(name) = self.field_of_effect_place(after, true)? else {
                return None;
            };
            let field = self.fields.values().find(|field| field.name == name)?;
            let mut branches = Vec::new();
            match field.values {
                FieldValues::Bool => branches.push((self.lower_expr(read)?, "true")),
                FieldValues::Named => {
                    let read = self.finite_read(read)?;
                    for value in field.domain.iter().skip(1) {
                        branches.push((read.clone().equals(value.clone()), value));
                    }
                }
                FieldValues::Count => return None,
            }
            let branches = (branches.into_iter())
                .map(|(cond, value)| (cond, FieldNext::Set(value.to_owned())))
                .collect();
            let otherwise = Box::new(FieldNext::Set(field.domain.first()?.clone()));
            Some((
                name,
                FieldNext::When {
                    branches,
                    otherwise,
                },
            ))
        });
        let Some((name, next)) = found else {
            return false;
        };
        updates.insert(name, next);
        true
    }

    fn primed_field_same(&self, l: TermRef<'m>, r: TermRef<'m>) -> Option<String> {
        if let Some(FieldRef::Field(lp)) = self.field_of_effect_place(l, true)
            && let Some(FieldRef::Field(ru)) = self.field_of_effect_place(r, false)
            && lp == ru
        {
            return Some(lp);
        }
        if let Some(FieldRef::Field(rp)) = self.field_of_effect_place(r, true)
            && let Some(FieldRef::Field(lu)) = self.field_of_effect_place(l, false)
            && rp == lu
        {
            return Some(rp);
        }
        None
    }

    fn is_bool_field(&self, name: &str) -> bool {
        self.fields
            .values()
            .any(|f| f.name == name && f.values == FieldValues::Bool)
    }

    /// The count named `name`, where the model holds one.
    fn count(&self, name: &str) -> Option<&StateFieldSpec> {
        (self.fields.values()).find(|f| f.name == name && f.values == FieldValues::Count)
    }

    /// The count `term` reads, before the step or after it where `primed`, with the whole number
    /// added to it (`n + 1`).
    fn count_read(&self, term: TermRef<'m>, primed: bool) -> Option<(String, i128)> {
        let model = self.machine.model();
        let term = read_past(term);
        if let Form::Op(Operation::Arith(op @ (Arith::Add | Arith::Sub), _, [l, r])) = term.form() {
            let (count, number) = match (self.count_read(l, primed), op) {
                (Some(count), _) => (count, number_of(r, model, 0)?),
                (None, Arith::Add) => (self.count_read(r, primed)?, number_of(l, model, 0)?),
                (None, _) => return None,
            };
            let (name, added) = count;
            let added = if op == Arith::Add {
                added.checked_add(number)
            } else {
                added.checked_sub(number)
            };
            return Some((name, added?));
        }
        match self.field_of_effect_place(term, primed)? {
            FieldRef::Field(name) if self.count(&name).is_some() => Some((name, 0)),
            FieldRef::Phase | FieldRef::Field(_) | FieldRef::Input(_) => None,
        }
    }

    /// `term` as a comparison of a count, before the step or after it where `primed`, with a
    /// number: the count's name and what it states of the count alone.
    fn count_compared(&self, term: TermRef<'m>, primed: bool) -> Option<(String, Compared)> {
        let model = self.machine.model();
        let (order, l, r) = match read_past(term).form() {
            Form::Op(Operation::Order(order, _, [l, r])) => (Some(order), l, r),
            Form::Op(Operation::Equal(_, _, [l, r])) => (None, l, r),
            _ => return None,
        };
        let ((name, added), order, number) = if let Some(count) = self.count_read(l, primed) {
            (count, order, r)
        } else {
            (self.count_read(r, primed)?, order.map(Ordered::flipped), l)
        };
        let to = number_of(number, model, 0)?.checked_sub(added)?;
        Some((name, Compared { order, to }))
    }

    /// Where the count `name` holds `compared`, over its values.
    fn count_holds(&self, name: &str, compared: Compared) -> StateExpr {
        let held: Vec<StateExpr> = (self.count(name).into_iter())
            .flat_map(StateFieldSpec::counts)
            .filter(|(n, _)| compared.holds(*n))
            .map(|(_, value)| StateExpr::FieldIs {
                field: name.to_owned(),
                value: value.clone(),
            })
            .collect();
        let every = self.count(name).map_or(0, |count| count.domain.len());
        match held.len() {
            0 => StateExpr::False,
            n if n == every => StateExpr::True,
            1 => held.into_iter().next().unwrap_or(StateExpr::False),
            _ => StateExpr::Or(held),
        }
    }

    /// The update `term` states of a count after the step: the values it may take, or a step up
    /// by a whole number from its value before, with whether it is such a step, which the model
    /// holds exactly only below the count's last value.
    fn count_next(&self, term: TermRef<'m>) -> Option<(String, FieldNext, bool)> {
        let (term, negated) = match read_past(term).form() {
            Form::Op(Operation::Not { of, .. }) => (read_past(of), true),
            _ => (term, false),
        };
        if let Some((name, compared)) = self.count_compared(term, true) {
            let values: Vec<String> = (self.count(&name)?.counts())
                .filter(|(n, _)| compared.holds(*n) != negated)
                .map(|(_, value)| value.clone())
                .collect();
            let next = match (compared.order, negated, values.as_slice()) {
                (_, _, []) => return None,
                (None, false, [one]) => FieldNext::Set(one.clone()),
                _ => FieldNext::Among(values),
            };
            return Some((name, next, false));
        }
        let Form::Op(Operation::Equal(_, _, [l, r])) = term.form() else {
            return None;
        };
        if negated {
            return None;
        }
        let (name, by) = [(l, r), (r, l)].into_iter().find_map(|(after, before)| {
            let (name, 0) = self.count_read(after, true)? else {
                return None;
            };
            let (from, by) = self.count_read(before, false)?;
            (from == name && by > 0).then_some((name, by))
        })?;
        let count = self.count(&name)?;
        let last = count.last_count()?.clone();
        let branches = (count.counts())
            .filter(|(_, value)| **value != last)
            .map(|(n, value)| {
                let next = n.checked_add(by).and_then(|n| count.count_read_as(n));
                let cond = StateExpr::FieldIs {
                    field: name.clone(),
                    value: value.clone(),
                };
                (cond, FieldNext::Set(next.unwrap_or(&last).clone()))
            })
            .collect();
        let next = FieldNext::When {
            branches,
            otherwise: Box::new(FieldNext::Set(last)),
        };
        Some((name, next, true))
    }

    fn lower_expr(&self, term: TermRef<'m>) -> Option<StateExpr> {
        self.lower_expr_depth(term, None, 0)
    }

    /// Lowers the conjuncts of `term` that lower, dropping the others, and clears `whole` when
    /// it drops one.
    fn lower_conjuncts(&self, term: TermRef<'m>, whole: &mut bool) -> Option<StateExpr> {
        self.lower_expr_depth(term, Some(whole), 0)
    }

    /// Lowers that `term` is false, as each part of that which lowers, and clears `whole` when
    /// it drops one.
    fn lower_failed(&self, term: TermRef<'m>, whole: &mut bool) -> Option<StateExpr> {
        if let Some(expr) = self.lower_expr(term) {
            return Some(negate_expr(expr));
        }
        *whole = false;
        let parts = match read_past(term).form() {
            Form::Op(Operation::Not { of, .. }) => [self.lower_conjuncts(of, whole), None],
            Form::Op(Operation::Logic(Logic::Or, [l, r])) => {
                [self.lower_failed(l, whole), self.lower_failed(r, whole)]
            }
            Form::Op(Operation::Logic(Logic::Implies, [l, r])) => {
                [self.lower_conjuncts(l, whole), self.lower_failed(r, whole)]
            }
            _ => return None,
        };
        let mut conjuncts = Vec::new();
        for part in parts.into_iter().flatten() {
            push_conjunct(&mut conjuncts, part);
        }
        (!conjuncts.is_empty()).then(|| simplify_and(conjuncts))
    }

    fn lower_expr_depth(
        &self,
        term: TermRef<'m>,
        mut partial: Option<&mut bool>,
        depth: usize,
    ) -> Option<StateExpr> {
        let term = self.read_as_passed(term);
        let model = self.machine.model();
        match term.form() {
            Form::Known(Written::Truth(true)) => Some(StateExpr::True),
            Form::Known(Written::Truth(false)) => Some(StateExpr::False),
            Form::Call(Callee::Fn(fn_id), _, args)
                if args.is_empty() && depth < 8 && self.input(fn_id).is_none() =>
            {
                let Ok(Some(callable)) = model.bodies().open(fn_id) else {
                    return None;
                };
                self.lower_expr_depth(callable.root(), partial, depth + 1)
            }
            Form::Op(Operation::Not { of, .. }) => {
                let inner = self.lower_expr_depth(of, None, depth)?;
                Some(negate_expr(inner))
            }
            Form::Op(Operation::Logic(Logic::And, [l, r])) => {
                let left = self.lower_expr_depth(l, partial.as_deref_mut(), depth);
                let right = self.lower_expr_depth(r, partial.as_deref_mut(), depth);
                match (left, right) {
                    (Some(a), Some(b)) => {
                        let mut items = Vec::new();
                        push_conjunct(&mut items, a);
                        push_conjunct(&mut items, b);
                        Some(simplify_and(items))
                    }
                    (Some(one), None) | (None, Some(one)) => {
                        let whole = partial?;
                        *whole = false;
                        Some(one)
                    }
                    (None, None) => None,
                }
            }
            Form::Op(Operation::Logic(Logic::Or, [l, r])) => {
                let left = self.lower_expr_depth(l, None, depth)?;
                let right = self.lower_expr_depth(r, None, depth)?;
                Some(StateExpr::Or(vec![left, right]))
            }
            Form::Op(Operation::Logic(Logic::Implies, [l, r])) => {
                let left = self.lower_expr_depth(l, None, depth)?;
                let right = self.lower_expr_depth(r, None, depth)?;
                Some(StateExpr::Implies(Box::new(left), Box::new(right)))
            }
            Form::Op(Operation::Logic(Logic::Iff, [l, r])) => {
                let left = self.lower_expr_depth(l, None, depth)?;
                let right = self.lower_expr_depth(r, None, depth)?;
                Some(StateExpr::And(vec![
                    StateExpr::Implies(Box::new(left.clone()), Box::new(right.clone())),
                    StateExpr::Implies(Box::new(right), Box::new(left)),
                ]))
            }
            Form::Op(Operation::Equal(..) | Operation::Order(..)) => self.lower_compared(term),
            Form::Op(Operation::Member {
                elem,
                of: MemberIn::Collection(coll, _),
                ..
            }) => {
                let fref = self.finite_read(elem)?;
                let Form::Op(Operation::Set(items) | Operation::List(items)) =
                    read_past(coll).form()
                else {
                    return None;
                };
                let mut alts = Vec::with_capacity(items.len());
                for item in items {
                    let val = self.value_of(item)?;
                    alts.push(fref.clone().equals(val));
                }
                if alts.is_empty() {
                    Some(StateExpr::False)
                } else {
                    Some(StateExpr::Or(alts))
                }
            }
            _ => {
                let read = self.finite_read(term)?;
                let is_bool = match &read {
                    FieldRef::Phase => false,
                    FieldRef::Field(name) => self.is_bool_field(name),
                    FieldRef::Input(name) => (self.any_inputs())
                        .any(|input| input.name == *name && input.values == FieldValues::Bool),
                };
                is_bool.then(|| read.equals("true".to_owned()))
            }
        }
    }

    /// `term`, an `=` or an order, as a state predicate: of a count with a number, or of the
    /// phase, a finite field or an input with one of its values.
    fn lower_compared(&self, term: TermRef<'m>) -> Option<StateExpr> {
        if let Some((name, compared)) = self.count_compared(term, false) {
            return Some(self.count_holds(&name, compared));
        }
        let Form::Op(Operation::Equal(_, _, [l, r])) = term.form() else {
            return None;
        };
        [(l, r), (r, l)].into_iter().find_map(|(read, value)| {
            let fref = self.finite_read(read)?;
            Some(fref.equals(self.value_of(value)?))
        })
    }

    /// The phase, finite field or input `term` reads.
    fn finite_read(&self, term: TermRef<'m>) -> Option<FieldRef> {
        let input = match self.read_as_passed(term).form() {
            Form::Call(Callee::Fn(fn_id), _, args) if args.is_empty() => Some(self.input(fn_id)?),
            Form::Local(local) => (self.brought.iter())
                .find(|(bound, _)| *bound == local)
                .map(|(_, spec)| spec),
            _ => None,
        };
        match input {
            Some(input) => Some(FieldRef::Input(input.name.clone())),
            None => self.field_of_machine_place(term),
        }
    }

    fn field_of_place(&self, place: &Place) -> Option<FieldRef> {
        if *place == self.state_place {
            return Some(FieldRef::Phase);
        }
        let spec = self.fields.get(place)?;
        Some(FieldRef::Field(spec.name.clone()))
    }

    fn field_of_machine_place(&self, term: TermRef<'m>) -> Option<FieldRef> {
        self.field_of_effect_place(term, false)
    }

    fn field_of_effect_place(&self, term: TermRef<'m>, primed: bool) -> Option<FieldRef> {
        let itself = self.condition.and_then(|stated| stated.itself());
        // The record's own condition reads each field of the record as one of `self`.
        if !primed
            && let Some(path) = read_past(term).place().map(|read| read.viewed())
            && let PlaceRoot::Local(local) = path.root
            && itself == Some(local)
        {
            return self.field_of_place(&self.doer.under(&path.fields));
        }
        self.field_of_place(&effect_place(&self.doer, term, primed)?)
    }
}

/// The place `term` reads in an effect's rule, where `doer` is the instance, after the step where
/// `primed`.
fn effect_place(doer: &Place, term: TermRef<'_>, primed: bool) -> Option<Place> {
    let term = read_past(term);
    if !primed {
        return Place::of(&term.place()?, doer);
    }
    let Form::Primed(path) = term.form() else {
        return None;
    };
    match path.root {
        PlaceRoot::Held(held) => Some(Place::at(Root::of(held), &path.fields)),
        PlaceRoot::Local(local) if local.binds_instance() => Some(doer.under(&path.fields)),
        PlaceRoot::Local(_) => None,
    }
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
    if let Some((values, domain)) = finite_domain(model, ty) {
        let default = first.and_then(|term| const_value_of(term, model));
        let spec = StateFieldSpec {
            name,
            values,
            domain,
            default,
            var,
        };
        return Some((spec, None));
    }
    let least = count_least(model, ty)?;
    let default = first.and_then(|term| number_of(term, model, 0));
    let spec = StateFieldSpec {
        name,
        values: FieldValues::Count,
        domain: Vec::new(),
        default: None,
        var,
    };
    Some((spec, Some((least, default))))
}

/// The `must` rules of the effects the steps of `machine` call, whose instance is `doer`, that
/// read or set `place` or a place under it.
fn rules_over(machine: MachineRef<'_>, doer: &Place, place: &Place) -> Vec<NodePath> {
    let model = machine.model();
    let mut rules = BTreeSet::new();
    for step in machine.steps() {
        for (callee, _, _) in step.calls() {
            let Some(effect) = callee.declared().as_kind::<kind::Effect>() else {
                continue;
            };
            let Some(decl) = effect.any().as_kind::<kind::DoerDecl>() else {
                continue;
            };
            for rule in decl.rules().filter(Declared::is_must) {
                let Ok(Some(contract)) = model.bodies().open(rule.id()) else {
                    continue;
                };
                let terms = contract.when().into_iter().chain([contract.then()]);
                let reads = terms.flat_map(TermRef::descendants).any(|term| {
                    [false, true].into_iter().any(|primed| {
                        effect_place(doer, term, primed).is_some_and(|at| place.holds(&at))
                    })
                });
                if reads {
                    rules.insert(rule.path());
                }
            }
        }
    }
    rules.into_iter().collect()
}

/// Whether the steps of `machine` make every write of `var`: each effect whose `writes` names it
/// is called by them and by no other caller, and no method and no op's line names it.
fn written_only_by(machine: MachineRef<'_>, var: Declared<'_, kind::Var>) -> bool {
    let model = machine.model();
    let names_it = |vars: Vec<(Declared<'_, kind::Var>, NodeRef)>| {
        vars.iter().any(|(written, _)| written.id() == var.id())
    };
    if model
        .declared::<kind::Method>()
        .any(|method| names_it(method.written_vars()))
    {
        return false;
    }
    let op_writes = model.declared::<kind::Op>().any(|op| {
        (op.writes().and_then(|reach| reach.places())).is_some_and(|places| {
            places
                .iter()
                .any(|at| at.var().is_some_and(|v| v.id() == var.id()))
        })
    });
    if op_writes {
        return false;
    }
    let calls = model.calls();
    let steps = Caller::Machine(machine.declared().id());
    let made = calls.callees(steps);
    (model.declared::<kind::Effect>())
        .filter(|effect| names_it(effect.written_vars()))
        .all(|effect| {
            let writer = Caller::Body(Routine::Effect(effect.id()));
            made.contains(&writer)
                && (calls.callers())
                    .all(|caller| caller == steps || !calls.callees(caller).contains(&writer))
        })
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
        match self {
            FieldRef::Phase => StateExpr::PhaseIs(value),
            FieldRef::Field(field) => StateExpr::FieldIs { field, value },
            FieldRef::Input(input) => StateExpr::InputIs { input, value },
        }
    }
}

/// Whether `term` names no place after the step: a claim of the state before its call.
fn primes_nothing(term: TermRef<'_>) -> bool {
    !(term.descendants().iter()).any(|under| matches!(under.form(), Form::Primed(_)))
}

fn const_value_of(term: TermRef<'_>, model: &super::Modelled) -> Option<String> {
    let term = read_past(term);
    match term.form() {
        Form::Known(Written::Truth(b)) => Some(if b { "true" } else { "false" }.to_owned()),
        Form::Op(Operation::Make {
            of: Constructed::Variant(v),
            fields,
            ..
        }) if fields.is_empty() => Some(
            model
                .signed()
                .names()
                .symbols()
                .get(v.symbol())
                .name()
                .to_string(),
        ),
        _ => None,
    }
}

/// `then` where `cond` holds, and `otherwise` where it does not.
fn either(cond: &StateExpr, then: StateExpr, otherwise: StateExpr) -> StateExpr {
    if then == otherwise {
        return then;
    }
    let both = |cond: StateExpr, held: StateExpr| match held {
        StateExpr::True => cond,
        StateExpr::False => StateExpr::False,
        held => StateExpr::And(vec![cond, held]),
    };
    let ways = [
        both(cond.clone(), then),
        both(negate_expr(cond.clone()), otherwise),
    ];
    let mut ways: Vec<StateExpr> = (ways.into_iter())
        .filter(|way| *way != StateExpr::False)
        .collect();
    match ways.len() {
        1 => ways.remove(0),
        _ => StateExpr::Or(ways),
    }
}

fn negate_expr(expr: StateExpr) -> StateExpr {
    match expr {
        StateExpr::True => StateExpr::False,
        StateExpr::False => StateExpr::True,
        StateExpr::Not(inner) => *inner,
        other => StateExpr::Not(Box::new(other)),
    }
}

fn push_conjunct(out: &mut Vec<StateExpr>, expr: StateExpr) {
    match expr {
        StateExpr::True => {}
        StateExpr::And(items) => {
            for item in items {
                push_conjunct(out, item);
            }
        }
        other => out.push(other),
    }
}

fn simplify_and(mut items: Vec<StateExpr>) -> StateExpr {
    if items.is_empty() {
        StateExpr::True
    } else if items.len() == 1 {
        items.pop().unwrap_or(StateExpr::True)
    } else {
        StateExpr::And(items)
    }
}
