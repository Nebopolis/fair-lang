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
    /// Nodes of a kind inside a declaration.
    #[role(optional)]
    Inside,
    /// Immediate enclosing declaration of a node.
    #[role(optional)]
    OwnerOf,
    /// Folder in which a node is declared, or the node itself when it is a folder.
    #[role(optional)]
    FolderOf,
    /// Folders and `extra.*` modules imported by a folder.
    #[role(optional)]
    ImportsOf,
    /// Transition cases and served-op rules of a machine or component.
    #[role(optional)]
    StepsOf,
    /// Events or ops taken by a transition case or rule.
    #[role(optional)]
    TakesOf,
    /// Step-making callees called by a step, rule, effect, op, or definition, in order.
    #[role(optional)]
    CallsOf,
    /// Items sent directly by a step, rule, effect, op, or definition.
    #[role(optional)]
    SendsOf,
    /// Record holding a machine's state, where its state is a field of a record.
    #[role(optional)]
    RunsOver,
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
    /// Laid-out fields of a record or variant, in written order.
    #[role(optional)]
    FieldsOf,
    /// Whether a field declares a default value.
    #[role(optional)]
    HasDefault,
    /// Hole names of a template.
    #[role(optional)]
    HolesOf,
    /// Name of a declaration as written in the design.
    #[role(optional)]
    WrittenName,
    /// Whether one node appears before another in the design.
    #[role(optional)]
    Precedes,
    /// Whether `none` is a value of a type.
    #[role(optional)]
    IsOptional,
    /// Whether a type (beside `none` and refinements) is a list or set.
    #[role(optional)]
    IsCollection,
    /// Whether a type (beside `none` and refinements) is a map.
    #[role(optional)]
    IsMap,
    /// The record that lays out a type (beside `none` and refinements), if any.
    #[role(optional)]
    RecordOf,
    /// Items (ops, events, and records) a flow may carry, expanding `etc`.
    #[role(optional)]
    Carries,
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
    /// The mark of a record whose declared values hold mutable state that stays
    /// as it was after any process (lifespan) ends.
    #[role(record, optional)]
    Held,
    /// The mark of a function that reads what a held argument holds.
    #[role(record, optional)]
    ReadsHeld,
    /// The mark of a rule that gives advice text when broken.
    #[role(record, optional)]
    RuleAdvice,
    /// The advice text field of `rule_advice`.
    #[role(field, optional)]
    RuleAdviceSay,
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
    /// The mark of a function that says the most a call of an op or effect waits.
    #[role(record)]
    EndsWithin,
    /// The mark of a function that says the most after which an event comes.
    #[role(record)]
    ComesWithin,
    /// The mark of a function that says whether an effect waits on something outside the design.
    #[role(record)]
    WaitsOutside,
    /// The mark of a function that says whether a caller goes on without an op or effect.
    #[role(record)]
    NotWaited,
    /// The mark of a var or a field that a start of its lifespan leaves as
    /// it was.
    #[role(record, optional)]
    Kept,
    /// The node an edge of a graph leads from.
    #[role(field, optional)]
    EdgeFrom,
    /// The node an edge of a graph leads to.
    #[role(field, optional)]
    EdgeTo,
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
    /// The mark of a record that a written text may build.
    #[role(record)]
    FromText,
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
