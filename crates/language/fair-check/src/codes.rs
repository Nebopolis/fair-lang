//! The codes of the findings the checks state, each kind declared here
//! where no lower crate states it, and the code of each kind whose checks
//! ask goals that says a goal is not decided.

use fair_base::{Codes, DeclaredCode, KindCode};
use fair_sema::codes::MachinesCode;
use fair_types::codes::TypesCode;

/// The codes of a kind whose checks ask goals. One code of the kind says
/// that a goal is not decided, and the goals of each form break under
/// codes of their own.
pub(crate) trait GoalCode: KindCode {
    /// The code of the finding where a goal of the kind is not decided.
    const UNDECIDED: Self;
}

impl GoalCode for TypesCode {
    const UNDECIDED: TypesCode = TypesCode::Undecided;
}

impl GoalCode for MachinesCode {
    const UNDECIDED: MachinesCode = MachinesCode::Undecided;
}

impl GoalCode for AttrsCode {
    const UNDECIDED: AttrsCode = AttrsCode::Undecided;
}

impl GoalCode for StepsCode {
    const UNDECIDED: StepsCode = StepsCode::Undecided;
}

impl GoalCode for CompositionCode {
    const UNDECIDED: CompositionCode = CompositionCode::Undecided;
}

impl GoalCode for ModelCode {
    const UNDECIDED: ModelCode = ModelCode::Undecided;
}

/// Whether `code` belongs to one of the proved-rule kinds (`steps`, `machines`, `model`, `composition`).
#[must_use]
pub fn is_proved_code(code: &DeclaredCode) -> bool {
    [
        StepsCode::DECLARED,
        MachinesCode::DECLARED,
        ModelCode::DECLARED,
        CompositionCode::DECLARED,
    ]
    .iter()
    .any(|kind| kind.contains(&code))
}

/// Every kind of finding this crate declares, in the order the reference
/// lists them.
pub const KINDS: &[&[&DeclaredCode]] = &[
    AttrsCode::DECLARED,
    ModelCode::DECLARED,
    OpenCode::DECLARED,
    StepsCode::DECLARED,
    FlowsCode::DECLARED,
    CompositionCode::DECLARED,
    SecretsCode::DECLARED,
    WorldCode::DECLARED,
    LevelsCode::DECLARED,
    RefinementCode::DECLARED,
    JourneysCode::DECLARED,
    ProcessCode::DECLARED,
    FramesCode::DECLARED,
    WaitsCode::DECLARED,
    LoadCode::DECLARED,
    CostCode::DECLARED,
    DeliverCode::DECLARED,
    ShapesCode::DECLARED,
    SurfaceCode::DECLARED,
    CheckerCode::DECLARED,
];

/// The codes of the `surface` kind: a command of a `cli.program`, an op
/// `via http.route`, a record `via http.headers` or a result variant
/// `via http.status` written so that a program or a client cannot read it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "surface")]
pub(crate) enum SurfaceCode {
    /// Two commands of one program that take the same word, two arguments of
    /// one command written as one option, or two headers of one request
    /// written under one name.
    #[codes(code = "clash", severity = Error)]
    Clash,
    /// A field `via cli.group` whose type holds no record.
    #[codes(code = "ungrouped", severity = Error)]
    Ungrouped,
    /// A positional argument after one that may be left out or is a list.
    #[codes(code = "order", severity = Error)]
    Order,
    /// A positional argument among a program's options, or a field of a
    /// record `via http.headers` that goes in the query or the body.
    #[codes(code = "global", severity = Error)]
    Global,
    /// An argument `via cli.env` written once for each element or entry, or
    /// two arguments of one command that take one environment variable.
    #[codes(code = "env", severity = Error)]
    Env,
    /// A header whose type is a record or a map.
    #[codes(code = "header", severity = Error)]
    Header,
    /// A query parameter that is also a hole of its route's path, or whose
    /// type is a record or a map.
    #[codes(code = "query", severity = Error)]
    Query,
    /// A field that is the whole body beside another field of that body, or
    /// a field left for the body of a get or delete route.
    #[codes(code = "body", severity = Error)]
    Body,
    /// A result variant that carries a field at a status that has no body.
    #[codes(code = "empty", severity = Error)]
    Empty,
    /// An `http.headers` that no request carries: on an interface that is
    /// no `http.service`, or on a flow that carries no op `via http.route`.
    #[codes(code = "unsent", severity = Error)]
    Unsent,
}

/// The codes of the `checker` kind: what the checker could not ask for a
/// fault of its own.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "checker")]
pub(crate) enum CheckerCode {
    /// A goal the checker could not ask, or a value it read of a form its
    /// type rules out: a fault of its own lowering, of the solver or of its
    /// reading, which no design change answers.
    #[codes(code = "fault", severity = Error)]
    Fault,
}

/// The codes of the `attrs` kind: where each attribute stands, what each
/// node inherits, and how a written one narrows the one it inherits.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "attrs")]
pub(crate) enum AttrsCode {
    /// A record after `via` that is no attribute type.
    #[codes(code = "no_type", severity = Error)]
    NoType,
    /// An attribute on a kind of node its `on` does not list.
    #[codes(code = "place", severity = Error)]
    Place,
    /// An attribute written twice on one node that is not repeatable.
    #[codes(code = "repeated", severity = Error)]
    Repeated,
    /// Two attributes on one node that conflict, by `conflicts` or as two lifespans.
    #[codes(code = "conflicts", severity = Error)]
    Conflicts,
    /// A field of an attribute in effect that nothing gives a value.
    #[codes(code = "missing", severity = Error)]
    Missing,
    /// A field that neither equals nor narrows the one it inherits.
    #[codes(code = "widens", severity = Error)]
    Widens,
    /// A narrowing the checker cannot decide.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
    /// A rule `via holds_by` names that shows nothing of what carries it.
    #[codes(code = "no_reason", severity = Error)]
    NoReason,
    /// A `via met_by` that states no answer of what carries it.
    #[codes(code = "no_answer", severity = Error)]
    NoAnswer,
    /// A function `via reads_held` that does not take a single held parameter.
    #[codes(code = "reads_held", severity = Error)]
    ReadsHeld,
}

/// The codes of the `model` kind: rules over the model's declarations,
/// expanded and decided.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "model")]
pub(crate) enum ModelCode {
    /// A value that breaks a rule.
    #[codes(code = "breaks", graded)]
    Breaks,
    /// A rule the checker cannot decide on a value.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
}

/// The codes of the `open` kind: what is not known, holes and silent functions.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "open")]
pub(crate) enum OpenCode {
    /// A hole over a finite set with no `interim`.
    #[codes(code = "interim", severity = Error)]
    Interim,
    /// A function with no definition, no contract and no `via observed`:
    /// a question until the design states what it gives.
    #[codes(code = "silent", severity = Note)]
    Silent,
}

/// The codes of the `steps` kind: state, step and event rules after every
/// step in every world.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "steps")]
pub(crate) enum StepsCode {
    /// A step that breaks a rule.
    #[codes(code = "breaks", graded)]
    Breaks,
    /// A rule the checker cannot decide after a step, or one of what steps
    /// leave where the design states no step it is of.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
    /// A rule nothing is asked of: no step takes what its `when` names.
    #[codes(code = "unasked", severity = Warning)]
    Unasked,
    /// A fact, part of what a function or an op with no body is or so outside
    /// the design, of which the search did not decide whether it conflicts with
    /// what else the design says.
    #[codes(code = "stated_undecided", severity = Error)]
    StatedUndecided,
    /// A rule or a law that holds at each value up to the size `via upto`
    /// states it is checked to, and is not shown past it.
    #[codes(code = "up_to", severity = Gap)]
    UpTo,
    /// A component or folder living in no lifespan whose steps write a place
    /// that outlives memory, or a rule naming a lifespan event that no
    /// lifespan in the design has.
    #[codes(code = "no_lifespan", severity = Error)]
    NoLifespan,
    /// A start rule (`:=` or `:∈` on a lifespan event) that targets a place
    /// not starting anew in that lifespan.
    #[codes(code = "start_place", severity = Error)]
    StartPlace,
}

/// The codes of the `flows` kind: flow ends, the items each flow carries,
/// and what `send` raises.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "flows")]
pub(crate) enum FlowsCode {
    /// An op a flow carries to a receiver that serves it nowhere, which
    /// the design may leave open.
    #[codes(code = "unserved", severity = Note)]
    Unserved,
    /// An event or record a flow carries to a receiver that takes it
    /// nowhere.
    #[codes(code = "untaken", severity = Warning)]
    Untaken,
    /// A `send` that no flow from its component carries.
    #[codes(code = "uncarried", severity = Warning)]
    Uncarried,
    /// An event a flow carries that no `send` raises, or that the world
    /// raises from a component that is not the outside.
    #[codes(code = "unraised", severity = Warning)]
    Unraised,
    /// An event a flow carries from a component with no machine that is
    /// not the outside, which nothing sends, times or observes, and which
    /// the design may leave open.
    #[codes(code = "unsent", severity = Note)]
    Unsent,
    /// An event of a machine that nothing brings.
    #[codes(code = "unbrought", severity = Note)]
    Unbrought,
    /// An op a component calls that no flow from it carries.
    #[codes(code = "unrouted", severity = Warning)]
    Unrouted,
    /// An op called that no component serves.
    #[codes(code = "unowned", severity = Warning)]
    Unowned,
    /// A send or a call of an op a flow carries that a provider's writing
    /// definition makes and no rule of its op names.
    #[codes(code = "unnamed", severity = Error)]
    Unnamed,
}

/// The codes of the `composition` kind: what reaches each machine's states
/// along the flows, and the rules over two instances of one machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "composition")]
pub(crate) enum CompositionCode {
    /// An op a machine takes that no flow carries to its component.
    #[codes(code = "unraised", severity = Warning)]
    Unraised,
    /// A transition no item reaches.
    #[codes(code = "unreached", severity = Warning)]
    Unreached,
    /// A step that breaks a rule across instances or composed steps.
    #[codes(code = "breaks", graded)]
    Breaks,
    /// A rule the checker cannot decide across instances.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
}

/// The codes of the `secrets` kind, std.secret's: where a secret may go.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "secrets")]
pub(crate) enum SecretsCode {
    /// A secret a flow carries out of the component it stays in.
    #[codes(code = "leak", severity = Error)]
    Leak,
    /// A value that says where a secret may go, which did not compute,
    /// so where the secret goes was not checked.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
}

/// The codes of the `world` kind, std.observed's: what a fact or an
/// observed value names as the outside, and the version a fact holds from.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "world")]
pub(crate) enum WorldCode {
    /// A fact or observed value whose `of` names no outside.
    #[codes(code = "outside", severity = Error)]
    Outside,
    /// A rule that is a fact of the outside and says only what the design defines.
    #[codes(code = "own", severity = Error)]
    Own,
    /// A fact that holds from a later version than the design assumes.
    #[codes(code = "version", severity = Error)]
    Version,
    /// An observed value that names its source by both `by` and `of`.
    #[codes(code = "by", severity = Warning)]
    By,
    /// A project component or node writes a path owned by an outside component (`world.owns`).
    #[codes(code = "clobbers", severity = Error)]
    Clobbers,
    /// Two `must` guarantees in a `world` folder share an occasion with no disjoint `when` guard.
    #[codes(code = "overlap", severity = Warning)]
    Overlap,
    /// A value of a fact, an observed value or an outside, which did not
    /// compute, so it was not checked.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
}

/// The codes of the `levels` kind (`std.world.level`): disallowed forms or cross-level references.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "levels")]
pub(crate) enum LevelsCode {
    /// A form disallowed at this folder's declared abstraction level.
    #[codes(code = "form", severity = Error)]
    Form,
    /// A `world` folder referencing a non-outside component from a lower level.
    #[codes(code = "reach", severity = Error)]
    Reach,
    /// A folder's level that did not compute, so the folder was read as detail.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
}

/// The codes of the `refinement` kind (`std.world.part_of`): component boundary flow conservation.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "refinement")]
pub(crate) enum RefinementCode {
    /// A component participates in a `world.part_of` cycle.
    #[codes(code = "cycle", severity = Error)]
    Cycle,
    /// An external incoming flow on a refined component is served by no refining part.
    #[codes(code = "uncovered_ingress", severity = Error)]
    UncoveredIngress,
    /// An external outgoing flow on a refined component is emitted by no refining part.
    #[codes(code = "uncovered_egress", severity = Error)]
    UncoveredEgress,
    /// A refining part has an external flow with an outside component unlisted on the refined component.
    #[codes(code = "unlisted_boundary", severity = Error)]
    UnlistedBoundary,
    /// A component whose `world.part_of` did not compute, so what it refines was not checked.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
}

/// The codes of the `journeys` kind (`std.world.journey`): end-to-end reachability.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "journeys")]
pub(crate) enum JourneysCode {
    /// A declared journey has no directed flow or step path from `from` to `to`.
    #[codes(code = "broken", severity = Error)]
    Broken,
    /// A journey that did not compute, so its path was not looked for.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
}

/// The codes of the `process` kind, std.process's: an op made by exec ends
/// its machine's step and machine.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "process")]
pub(crate) enum ProcessCode {
    /// A step by exec that does not end its machine, or a call that follows it.
    #[codes(code = "exec", severity = Error)]
    Exec,
}

/// The codes of the `frames` kind, std.store's: a framed component's step
/// writes only what its frame names.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "frames")]
pub(crate) enum FramesCode {
    /// A step that writes what its frame omits.
    #[codes(code = "writes", severity = Error)]
    Writes,
    /// A frame that did not compute, so the component's writes were not
    /// checked.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
}

/// The codes of the `waits` kind, std.time's: a responsive component's step
/// makes no call that waits, and an op's server answers within the op's limit.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "waits")]
pub(crate) enum WaitsCode {
    /// A responsive step that calls something that waits.
    #[codes(code = "blocks", severity = Error)]
    Blocks,
    /// A call of an op that its server may answer after the op's limit.
    #[codes(code = "late", severity = Error)]
    Late,
}

/// The codes of the `load` kind, std.load's: the calls the flows to a
/// component bring to hold at once fit its capacity, and no flow whose
/// calls grow without bound reaches a capacity or a quota.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "load")]
pub(crate) enum LoadCode {
    /// A component whose flows bring more calls at once than it holds.
    #[codes(code = "over", severity = Error)]
    Over,
    /// A flow whose calls grow without bound, from or to a component with a
    /// capacity or on a quota: a bounded number of calls upstream exhausts it.
    #[codes(code = "unbounded", severity = Error)]
    Unbounded,
    /// A flow to a component with a capacity whose load the check cannot compute.
    #[codes(code = "unknown", severity = Warning)]
    Unknown,
    /// A `load.fan_out` that states a bound on calls that grow without bound.
    #[codes(code = "conflict", severity = Warning)]
    Conflict,
}

/// The codes of the `cost` kind, std.cost's: in every state the design
/// allows, a budgeted command reads no factor twice in one product, and no
/// product past its budget's ceiling, and makes its calls to other
/// services the same way.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "cost")]
pub(crate) enum CostCode {
    /// A command that reads, or makes calls in, a product with a factor
    /// to a power of 2 or more: an error, and expected where it is tolerated.
    #[codes(code = "blowup", graded)]
    Blowup,
    /// A command that reads, or makes calls in, a product with a factor
    /// past its budget's ceiling: an error, and expected where it is tolerated.
    #[codes(code = "over_budget", graded)]
    OverBudget,
    /// A command whose calls on a quota grow with a factor: an error, and
    /// expected where it is tolerated.
    #[codes(code = "rate", graded)]
    Rate,
    /// A command under a time limit whose calls grow with a factor, so it
    /// cannot finish for a large input: an error, and expected where it is
    /// tolerated.
    #[codes(code = "unfinished", graded)]
    Unfinished,
    /// A command within its budget whose cost in some state rests on a
    /// limit a transition breaks, many times what the state's guard
    /// implies: a warning, and expected where it is tolerated.
    #[codes(code = "regime", graded)]
    Regime,
    /// A command whose calls grow with a factor and go on after its
    /// caller stops waiting: a warning, and expected where it is tolerated.
    #[codes(code = "outlives", graded)]
    Outlives,
    /// A command that has no body and no `cost.uses` or `cost.runs`, or calls
    /// a function or op whose reads are not known.
    #[codes(code = "unknown", severity = Error)]
    Unknown,
    /// A command whose body or budget has no meaning the check reads, a
    /// field whose union joins nothing, or a tolerance that names a field
    /// whose factor makes no breach of its kind it covers, or names none.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
}

/// The codes of the `deliver` kind: what the language reads of the
/// deliverables a design declares, beside the rules of the `deliver` module.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "deliver")]
pub(crate) enum DeliverCode {
    /// Two deliverables whose kinds write a place the same way, declared
    /// on one folder.
    #[codes(code = "place", severity = Error)]
    Place,
    /// A deliverable whose path is absolute, climbs above the repository's
    /// top, holds a step no path holds, is not of the form its kind
    /// declares, or lies in a folder the host keeps. It is left out.
    #[codes(code = "path", severity = Error)]
    Path,
    /// A check that takes `design`, the design check's name, so no caller can run it.
    #[codes(code = "check", severity = Error)]
    Check,
    /// A value of a deliverable or a check, which did not compute, so it
    /// was not checked and declares nothing.
    #[codes(code = "undecided", severity = Error)]
    Undecided,
}

/// The codes of the `shapes` kind: structural shape coherence and hollow-contract checks.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "shapes")]
pub(crate) enum ShapesCode {
    /// A record or enum whose shape duplicates another folder's declaration.
    #[codes(code = "duplicate", severity = Warning)]
    Duplicate,
    /// A rule whose `then` is trivially true, or a rule/callable containing a tautological subexpression or constant branch condition.
    #[codes(code = "tautology", severity = Error)]
    Tautology,
    /// An internal record carrying `etc` without `via wire`, `via observed`, or `via world.below`.
    #[codes(code = "open_record", severity = Warning)]
    OpenRecord,
    /// A `?` hole constant referenced by no non-tautological rule, transition, or function.
    #[codes(code = "unused_hole", severity = Warning)]
    UnusedHole,
    /// A function or callable whose body is a constant-output match, degenerate boolean, or unused-parameter wrapper.
    #[codes(code = "degenerate_fn", severity = Error)]
    DegenerateFn,
    /// A non-`pub` standalone function taking `>= 3` `bool` parameters and returning `bool` with no domain record, enum, map, set, or list parameter.
    #[codes(code = "bool_table", severity = Error)]
    BoolTable,
    /// A `must` rule whose `then` clause reduces to ground literal calls with no domain, state, const, or meaningfully used quantified variable expressions.
    #[codes(code = "literal_rule", severity = Error)]
    LiteralRule,
    /// A non-header `#` comment in a `.fair` file used as freeform prose instead of `.fair` semantics.
    #[codes(code = "prose_comment", severity = Error)]
    ProseComment,
}
