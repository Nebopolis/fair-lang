//! The kind of a node of the outline: its facts are its methods, and a crate
//! above states its own of each kind on the kind's marker in `part_kind`.

use fair_base::{Is, facts};

use crate::store::OutlinedArena;

/// The kind of a keyed node: its form keyword, or a folder's `via` line.
/// The ids table spells it by its `NAME`, and a node part holds it. A
/// crate above the language states its own facts of each kind on the
/// kind's type in `part_kind`, as a row it reads with `PartKind::facts`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Is)]
#[is(facts = PartKindFacts, named, has)]
pub enum PartKind {
    /// A section.
    Section,
    /// A record.
    Record,
    /// An enum.
    Enum,
    /// A type.
    Type,
    /// A unit.
    Unit,
    /// A const.
    Const,
    /// A var.
    Var,
    /// A function.
    Fn,
    /// An effect.
    Effect,
    /// A machine.
    Machine,
    /// A machine's transition.
    Transition,
    /// A case of a transition or a function.
    Case,
    /// A rule.
    Rule,
    /// An interface.
    Interface,
    /// An interface's op.
    Op,
    /// An interface a type provides: its `provides` line, an unnamed node.
    Provision,
    /// A provider's definition of an op, an unnamed node under its provision.
    Provided,
    /// A component.
    Component,
    /// A flow.
    Flow,
    /// A folder's top-level `via` line, an unnamed node with its own row. A
    /// deliverable the model reads there is keyed by it.
    Via,
}

impl PartKind {
    /// The kind of a node of the arena `arena` holds.
    pub(crate) const fn of_arena(arena: OutlinedArena) -> PartKind {
        match arena {
            OutlinedArena::Section(_) => PartKind::Section,
            OutlinedArena::Record(_) => PartKind::Record,
            OutlinedArena::Enum(_) => PartKind::Enum,
            OutlinedArena::Alias(_) => PartKind::Type,
            OutlinedArena::Unit(_) => PartKind::Unit,
            OutlinedArena::Const(_) | OutlinedArena::Value(_) => PartKind::Const,
            OutlinedArena::Var(_) => PartKind::Var,
            OutlinedArena::Fn(_) => PartKind::Fn,
            OutlinedArena::Effect(_) => PartKind::Effect,
            OutlinedArena::Machine(_) => PartKind::Machine,
            OutlinedArena::Transition(_) => PartKind::Transition,
            OutlinedArena::Rule(_) => PartKind::Rule,
            OutlinedArena::Interface(_) => PartKind::Interface,
            OutlinedArena::Op(_) | OutlinedArena::Method(_) => PartKind::Op,
            OutlinedArena::Provides(_) => PartKind::Provision,
            OutlinedArena::Answer(_) => PartKind::Provided,
            OutlinedArena::Component(_) => PartKind::Component,
            OutlinedArena::Flow(_) => PartKind::Flow,
        }
    }
}

/// What the language states of each kind of node.
#[facts(of = PartKind)]
pub(crate) trait PartKindFacts: Is<PartKind> {
    /// The kind's name, as the ids table spells it.
    const NAME: &'static str;
    /// A node that declares a type, which a brief lists once at its end.
    const IS_TYPE: bool;
    /// What a node calls or reads for a value, which a tile brief restates.
    const IS_CALLED: bool;
    /// A leaf of the design's shape: what the control path or a rule may reach.
    const IS_LEAF: bool;
    /// A root of the design's control path: a machine, a component or a flow.
    const ON_PATH: bool;
    /// A state machine.
    const IS_MACHINE: bool;
    /// A section.
    const IS_SECTION: bool;
    /// A record.
    const IS_RECORD: bool;
    /// A const.
    const IS_CONST: bool;
    /// A case.
    const IS_CASE: bool;
    /// A rule.
    const IS_RULE: bool;
    /// An interface.
    const IS_INTERFACE: bool;
    /// An interface's op.
    const IS_OP: bool;
}

/// One row per kind: its name, and its structural predicates.
macro_rules! part_kind_facts {
    ($($kind:ident: $name:literal, $ty:literal, $called:literal, $leaf:literal, $on_path:literal, $machine:literal, $section:literal, $record:literal, $konst:literal, $case:literal, $rule:literal, $iface:literal, $op:literal;)*) => {$(
        impl PartKindFacts for part_kind::$kind {
            const NAME: &'static str = $name;
            const IS_TYPE: bool = $ty;
            const IS_CALLED: bool = $called;
            const IS_LEAF: bool = $leaf;
            const ON_PATH: bool = $on_path;
            const IS_MACHINE: bool = $machine;
            const IS_SECTION: bool = $section;
            const IS_RECORD: bool = $record;
            const IS_CONST: bool = $konst;
            const IS_CASE: bool = $case;
            const IS_RULE: bool = $rule;
            const IS_INTERFACE: bool = $iface;
            const IS_OP: bool = $op;
        }
    )*};
}

part_kind_facts! {
    Section: "section", false, false, false, false, false, true, false, false, false, false, false, false;
    Record: "record", true, false, true, false, false, false, true, false, false, false, false, false;
    Enum: "enum", true, false, true, false, false, false, false, false, false, false, false, false;
    Type: "type", true, false, true, false, false, false, false, false, false, false, false, false;
    Unit: "unit", true, false, true, false, false, false, false, false, false, false, false, false;
    Const: "const", false, true, true, false, false, false, false, true, false, false, false, false;
    Var: "var", false, false, true, false, false, false, false, false, false, false, false, false;
    Fn: "fn", false, true, true, false, false, false, false, false, false, false, false, false;
    Effect: "effect", false, true, true, false, false, false, false, false, false, false, false, false;
    Machine: "machine", false, false, false, true, true, false, false, false, false, false, false, false;
    Transition: "transition", false, false, false, false, false, false, false, false, false, false, false, false;
    Case: "case", false, false, false, false, false, false, false, false, true, false, false, false;
    Rule: "rule", false, false, false, false, false, false, false, false, false, true, false, false;
    Interface: "interface", true, false, true, false, false, false, false, false, false, false, true, false;
    Op: "op", false, false, true, false, false, false, false, false, false, false, false, true;
    Provision: "provision", false, false, true, false, false, false, false, false, false, false, false, false;
    Provided: "provided", false, true, true, false, false, false, false, false, false, false, false, false;
    Component: "component", false, false, false, true, false, false, false, false, false, false, false, false;
    Flow: "flow", false, false, false, true, false, false, false, false, false, false, false, false;
    Via: "via", false, false, false, false, false, false, false, false, false, false, false, false;
}
