//! The roles the core reads std's declarations by, each a word a declaration
//! of std carries as `given <word>`.

use fair_lang_base::{Diagnosed, Leaf};
use fair_lang_derive::Role;

/// The functions of std that read the design's own nodes, each a row of the
/// checker's `model_call`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf, Role)]
#[role(fn)]
pub enum ModelFn {
    /// Every op of the design.
    Ops,
    /// The ops of one interface.
    OpsOf,
    /// Every flow of the design.
    Flows,
    /// The components that refine a given component.
    #[role(optional)]
    RefinedBy,
    /// The values the design declares of a record type.
    #[role(optional)]
    Declared,
    /// The fields of a record.
    Fields,
    /// The states of a machine.
    States,
    /// The types a type names.
    Types,
    /// The attribute of a type that a node carries in effect.
    AttrOf,
    /// The name of a member as the wire spells it.
    NameOf,
    /// The lines a view's layout writes of a list of values.
    ViewLines,
    /// Nodes of a kind inside a declaration.
    #[role(optional)]
    Inside,
    /// Immediate enclosing declaration of a node.
    #[role(optional)]
    OwnerOf,
    /// Folders and `extra.*` modules imported by a folder.
    #[role(optional)]
    ImportsOf,
    /// Transition cases and served-op rules of a machine or component.
    #[role(optional)]
    StepsOf,
    /// Step-making callees called by a step, rule, effect, op, or definition, in order.
    #[role(optional)]
    CallsOf,
    /// Places read by a step, rule, effect, function, op, or definition.
    #[role(optional)]
    ReadsOf,
    /// Places written by a step, rule, effect, op, or definition.
    #[role(optional)]
    WritesOf,
    /// Whether a transition case ends its machine (`exit` or terminal state).
    #[role(optional)]
    EndsMachine,
    /// Components whose machines or rules serve an op.
    #[role(optional)]
    ServedBy,
    /// Functions, ops, consts, and rules in words with no body or value that a node rests on.
    #[role(optional)]
    OpenIn,
    /// Records and fields carried forward along a flow.
    #[role(optional)]
    CarriedTo,
    /// Records and fields answered back along a flow.
    #[role(optional)]
    CarriedBack,
    /// Records and fields held at any depth in a declaration.
    #[role(optional)]
    HeldIn,
    /// Items (ops, events, and records) a flow may carry, expanding `etc`.
    #[role(optional)]
    Carries,
    /// Ops and event variants that start a transition case or rule.
    #[role(optional)]
    TakesOf,
    /// Event variants and records sent by a step, rule, effect, op, or definition.
    #[role(optional)]
    SendsOf,
    /// Nested collection walks made by a function, op, or provided definition.
    #[role(optional)]
    WalksOf,
    /// Records held directly as members of a collection field.
    #[role(optional)]
    ElementsOf,
}

/// The functions of std that read when an occasion last took place.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(fn)]
pub enum HistoryFn {
    /// The time since an occasion last took place.
    Since,
    /// The moment an occasion last took place.
    Last,
}

/// What the model of a design reads of std: the attribute records, the
/// records and fields that mark what a library fills, and the functions the
/// library gives.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
pub enum ModelRole {
    /// The mark of a record that is an attribute type.
    #[role(record)]
    Attr,
    /// The kinds of node an attribute type may stand on.
    #[role(field)]
    AttrOn,
    /// Whether a node may carry more than one attribute of a type.
    #[role(field)]
    AttrRepeatable,
    /// The attribute types an attribute type may not share a node with.
    #[role(field)]
    AttrConflicts,
    /// Whether an attribute of a type reaches the nodes under its node.
    #[role(field)]
    AttrReaches,
    /// The mark of an effect whose call is a step of a machine.
    #[role(record)]
    StepOf,
    /// The machine an effect marked `step_of` steps.
    #[role(field)]
    StepOfMachine,
    /// The event a call of an effect marked `step_of` takes.
    #[role(field)]
    StepOfOn,
    /// The mark of an attribute type whose carriers live one lifespan.
    #[role(record)]
    Lifespan,
    /// The event of each start anew of a lifespan.
    #[role(field)]
    LifespanEnds,
    /// The optional event of an end that cuts a step of a lifespan.
    #[role(field)]
    LifespanCuts,
    /// The mark of a machine that says where a run of it may rest.
    #[role(record)]
    Rests,
    /// The states a run may rest in.
    #[role(field)]
    RestsAt,
    /// The mark of a flow that promises how items arrive.
    #[role(record)]
    Delivers,
    /// What a `via delivers` flow promises of arrivals.
    #[role(field)]
    DeliversAs,
    /// The effect that sends a value along the flows from its component.
    #[role(effect)]
    Send,
    /// The function that gives the one member of a set, which `the x ∈ S where P` calls.
    #[role(fn)]
    TheOne,
    /// The moment of the step being taken.
    #[role(var)]
    Now,
    /// A function of the library whose value the run gives of its arguments.
    #[role(fn, many, optional)]
    Run,
    /// The mark of a function whose value states which collections a function or op reads through.
    #[role(record)]
    ReadsThrough,
    /// The mark of a fact the world decides.
    #[role(record, optional)]
    Observed,
    /// The mark of a component that is the outside.
    #[role(record, optional)]
    Outside,
    /// The mark of a world fact about an outside component (`std.observed.fact`).
    #[role(record, optional)]
    Fact,
    /// Declares a component refines a higher-level component (`std.world.part_of`).
    #[role(record, optional)]
    ComponentRefines,
    /// The target component field of `std.world.part_of`.
    #[role(field, optional)]
    RefinesOf,
    /// The mark of an event its own component's timer raises.
    #[role(record, optional)]
    Timer,
    /// How long a timer waits before it raises its event.
    #[role(field, optional)]
    TimerAfter,
    /// The mark of an op, effect, function, flow or folder whose call is
    /// given up after a time.
    #[role(record, optional)]
    Limit,
    /// How long a caller waits before it gives a call up.
    #[role(field, optional)]
    LimitMost,
    /// The mark of an op, effect or function whose program is not waited for.
    #[role(record, optional)]
    Detached,
    /// The mark of an effect whose call blocks the caller.
    #[role(record, optional)]
    Blocking,
    /// The mark of a var or a field that a start of its lifespan leaves as
    /// it was.
    #[role(record, optional)]
    Kept,
    /// A log of the store.
    #[role(record, optional)]
    Log,
    /// Whether a log of the store is kept in memory or on disk.
    #[role(field, optional)]
    LogKept,
    /// The node an edge of a graph leads from.
    #[role(field, optional)]
    EdgeFrom,
    /// The node an edge of a graph leads to.
    #[role(field, optional)]
    EdgeTo,
    /// The mark of an enum or interface whose variants or ops are a
    /// program's commands.
    #[role(record, optional)]
    CliProgram,
    /// The record whose fields every command of a program takes.
    #[role(field, optional)]
    CliProgramOptions,
    /// The mark of a field that is an argument written by its place.
    #[role(record, optional)]
    CliPositional,
    /// The mark of a field whose record's fields are the command's
    /// arguments.
    #[role(record, optional)]
    CliGroup,
    /// Whether a group's options are written with its field's name before
    /// theirs.
    #[role(field, optional)]
    CliGroupPrefixed,
    /// The mark of a field that takes an environment variable's value where
    /// it is not written.
    #[role(record, optional)]
    CliEnv,
    /// The name of the environment variable.
    #[role(field, optional)]
    CliEnvName,
    /// The mark of an interface whose ops are served over HTTP.
    #[role(record, optional)]
    HttpService,
    /// The mark of an interface or a flow whose calls carry a record's
    /// fields as headers.
    #[role(record, optional)]
    HttpHeaders,
    /// The record whose fields are those headers.
    #[role(field, optional)]
    HttpHeadersFrom,
    /// The mark of an op served over HTTP at one route.
    #[role(record, optional)]
    HttpRoute,
    /// The template a route's op is served at.
    #[role(field, optional)]
    HttpRoutePath,
    /// The method a route's op is served by.
    #[role(field, optional)]
    HttpRouteMethod,
    /// The mark of a method that sends no body.
    #[role(record, optional)]
    HttpBodiless,
    /// The mark of a field that is a query parameter.
    #[role(record, optional)]
    HttpQuery,
    /// The mark of a field that is a request header.
    #[role(record, optional)]
    HttpHeader,
    /// The name a header is written under.
    #[role(field, optional)]
    HttpHeaderName,
    /// The mark of a field whose value is the whole body.
    #[role(record, optional)]
    HttpBody,
    /// The mark of a result variant that answers with a status.
    #[role(record, optional)]
    HttpStatus,
    /// The status a result variant answers with.
    #[role(field, optional)]
    HttpStatusCode,
    /// The mark of a view.
    #[role(record)]
    View,
    /// The surface a view is at.
    #[role(field)]
    ViewAt,
    /// The members a view shows.
    #[role(field)]
    ViewShows,
    /// How a command writes the elements of its answer as lines.
    #[role(field)]
    ViewLayout,
    /// The type a view shows the values of.
    #[role(field)]
    ViewOf,
    /// The mark of a variant written on a command line as a word of its own.
    #[role(record, optional)]
    CliWord,
    /// That word.
    #[role(field, optional)]
    CliWordName,
}

/// The core's functions std's natives compute, each by its word.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Role)]
pub enum CoreNative {
    /// The function that gives every node a path of edges leads to.
    #[role(fn, optional)]
    Reach,
    /// The function that spells a name as a wire case does, which `name_of`
    /// calls.
    #[role(fn)]
    SpellWire,
}

impl CoreNative {
    /// Whether this core native reads the design being evaluated, decided for each.
    #[must_use]
    pub const fn reads_design(self) -> bool {
        match self {
            CoreNative::Reach | CoreNative::SpellWire => false,
        }
    }
}

/// What the interpretation reads of std: the marks of laws and uniqueness,
/// and the wire's spelling.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
pub(crate) enum InterpRole {
    /// The mark of a function whose body holds for every value of its
    /// parameters.
    #[role(record)]
    Law,
    /// The spelling a format writes the members of a record or enum in.
    #[role(record)]
    Wire,
    /// The case a wire spells names in.
    #[role(field)]
    WireCaseField,
    /// The one spelling an outside format writes a member in.
    #[role(record)]
    WireName,
    /// That spelling.
    #[role(field)]
    WireNameText,
    /// The mark of a field no two members of a collection share the value
    /// of, which the types of collections are read by.
    #[role(record)]
    Unique,
    /// The mark of a rule or a law checked at each value up to a size.
    #[role(record)]
    Upto,
    /// That size.
    #[role(field)]
    UptoSize,
    /// The mark of what names the rules that show it.
    #[role(record)]
    HoldsBy,
    /// Those rules.
    #[role(field)]
    HoldsByRules,
    /// The mark of a function with no body that states one answer that meets its contract.
    #[role(record)]
    MetBy,
    /// That answer.
    #[role(field)]
    MetByAnswer,
}
