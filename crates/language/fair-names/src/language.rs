//! The language's own enums: the ones Rust decides by, whose declaration
//! the language writes from their Rust variants into `std.language`, the
//! module every file sees unqualified.

use std::collections::BTreeMap;
use std::fmt;
use std::hash::Hash;

use fair_base::Name;
use fair_lang_base::{Diagnosed, Diags, Id, Leaf};
use fair_lang_derive::OwnEnum;
use fair_syntax::{FlowDecl, MadeLine, NodeId, Transition};

use crate::marks::{Marks, Words};
use crate::standard::StdError;
use crate::symbols::{
    AliasId, AnswerId, AnyOp, ComponentId, Constant, EffectId, EnumId, FieldId, FnId, Group as _,
    InterfaceId, MachineId, ModuleId, ProvisionId, RecordId, RuleId, SectionId, SymbolKind,
    Symbols, UnitId, VarId, VariantId,
};

/// The name of std's module of the language's own enums.
pub(crate) const LANGUAGE: &str = "language";

/// An enum whose variants Rust decides by: its Rust variants are its only
/// list, and its owner writes its declaration from them. Derived.
pub trait OwnEnum: Copy + Ord + Hash + fmt::Debug + 'static {
    /// The enum's word: its Rust name in snake case.
    const WORD: &'static str;
    /// The enum's word as a validated identifier.
    const NAME: Name;
    /// The enum's word as a mark: the one a declaration of it carries as
    /// `given <word>`.
    const WORDS: Words;
    /// Every variant, in the order of the enum.
    const VARIANTS: &'static [Self];

    /// The variant's word: its Rust name in snake case.
    fn word(self) -> &'static str;

    /// The variant's word as a validated identifier.
    fn name(self) -> Name;

    /// `enum <word> = <variant> | ...`, built as a syntax tree and printed by
    /// `fair-syntax`'s printer, with `given <word>`.
    #[must_use]
    fn declaration() -> String {
        let variants: Vec<Name> = Self::VARIANTS
            .iter()
            .map(|variant| variant.name())
            .collect();
        MadeLine::given_enum(Self::NAME, &variants).map_or_else(String::new, |line| line.print())
    }
}

/// An [`OwnEnum`] declared by a library module rather than `std.language`,
/// whose [`Cases`] table is found on demand through
/// [`DeclaredFiles::library_cases`](crate::layer::DeclaredFiles::library_cases).
/// The language's own enums ([`Discharge`], [`NodeKind`], [`ProcessEvent`]) do
/// not implement this trait: their tables are built once when std is declared.
pub trait LibraryEnum: OwnEnum {}

/// How a rule is shown to hold: the name after its `by`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf, OwnEnum)]
pub enum Discharge {
    /// A check of the checker.
    Check,
}

/// What a rule rests on: the checker, or the outside world where it carries
/// std's `observed.fact`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub enum Warrant {
    /// The checker decides it.
    Check,
    /// The source it names: it is a fact of the outside world.
    Fact,
}

impl Warrant {
    /// Whether the checker decides a rule that rests on it.
    #[must_use]
    pub const fn checks(self) -> bool {
        matches!(self, Warrant::Check)
    }

    /// Whether a rule that rests on it is a fact of the outside world.
    #[must_use]
    pub const fn is_fact(self) -> bool {
        matches!(self, Warrant::Fact)
    }
}

impl From<Discharge> for Warrant {
    fn from(by: Discharge) -> Warrant {
        match by {
            Discharge::Check => Warrant::Check,
        }
    }
}

/// The words a trace says of who shows a rule.
impl fmt::Display for Warrant {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match *self {
            Warrant::Check => f.write_str("by check: the step check decides it"),
            Warrant::Fact => f.write_str("a fact of the outside world: its source answers for it"),
        }
    }
}

/// What happens to the process of a component, which a rule's `when` names
/// as an occasion.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, OwnEnum)]
pub enum ProcessEvent {
    /// The process starts again.
    Restarted,
    /// The process stops part way through a step.
    Crashed,
}

impl ProcessEvent {
    /// Whether the process stops part way through a step, after any of the
    /// calls it makes.
    #[must_use]
    pub const fn stops_mid_step(self) -> bool {
        match self {
            ProcessEvent::Restarted => false,
            ProcessEvent::Crashed => true,
        }
    }
}

/// One of the language's own enums, found by its mark, with the variant of
/// each of its cases.
#[derive(Clone, Debug)]
pub struct Cases<E: OwnEnum> {
    of: EnumId,
    by_variant: BTreeMap<VariantId, E>,
    by_case: BTreeMap<E, VariantId>,
}

impl<E: OwnEnum> Diagnosed for Cases<E> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {}
}

impl<E: OwnEnum> Cases<E> {
    /// The enum.
    #[must_use]
    pub const fn enumeration(&self) -> EnumId {
        self.of
    }

    /// The case `of` is, where it is a variant of the enum.
    #[must_use]
    pub fn case(&self, of: VariantId) -> Option<E> {
        self.by_variant.get(&of).copied()
    }

    /// The variant of `of`.
    ///
    /// # Panics
    /// Never: the table has a variant for every case, or std did not load.
    #[must_use]
    pub fn variant(&self, of: E) -> VariantId {
        self.by_case[&of]
    }

    /// The enum marked `given <E::WORD>`, with the variant of each case and no
    /// other variant.
    pub(crate) fn find(symbols: &Symbols, marks: &Marks) -> Result<Cases<E>, StdError> {
        let marked = marks.marked(E::WORD, SymbolKind::Enum, false)?;
        let of = (marked.iter())
            .find_map(|sym| EnumId::of(*sym))
            .unwrap_or_else(|| {
                unreachable!("`Marks::marked` holds a declaration of the kind it was asked for")
            });
        let mut found = Cases {
            of,
            by_variant: BTreeMap::new(),
            by_case: BTreeMap::new(),
        };
        for case in E::VARIANTS {
            let name = case.name();
            let variant = symbols.child(of.symbol(), &name).and_then(VariantId::of);
            let variant = variant.ok_or(StdError::MissingVariant {
                of: E::WORD,
                variant: case.word(),
            })?;
            found.by_variant.insert(variant, *case);
            found.by_case.insert(*case, variant);
        }
        let extra = (symbols.variants(of).iter()).find(|id| !found.by_variant.contains_key(*id));
        match extra {
            Some(extra) => Err(StdError::Extra {
                of: E::WORD,
                variant: symbols.get(*extra).name().clone(),
            }),
            None => Ok(found),
        }
    }
}

/// The kinds of node an attribute may stand on, each with the payload a
/// [`Holder`](crate::symbols::Holder) of that kind narrows to: the enum
/// `NodeKind` and `Holder::kind`.
macro_rules! nodes {
    ($($(#[$doc:meta])* $kind:ident($payload:ty),)*) => {
        /// The kinds of node an attribute may stand on, in the order of
        /// std's `node_kind`.
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf, OwnEnum)]
        pub enum NodeKind {
            $( $(#[$doc])* $kind, )*
        }

        impl crate::symbols::Holder {
            /// The kind of node it is, where std names a kind it is one of.
            #[must_use]
            pub fn kind(self) -> Option<NodeKind> {
                $(if <$payload as crate::symbols::OfHolder>::of_holder(self).is_some() {
                    return Some(NodeKind::$kind);
                })*
                None
            }
        }
    };
}

nodes! {
    /// A record.
    Record(RecordId),
    /// A field.
    Field(FieldId),
    /// An enum.
    Enum(EnumId),
    /// A variant.
    Variant(VariantId),
    /// A function.
    Fn(FnId),
    /// An effect.
    Effect(EffectId),
    /// A machine.
    Machine(MachineId),
    /// A transition of a machine.
    Transition(NodeId<Id<Transition>>),
    /// A rule.
    Rule(RuleId),
    /// An interface.
    Interface(InterfaceId),
    /// An op.
    Op(AnyOp),
    /// An interface a type provides.
    Provision(ProvisionId),
    /// A provider's definition of an op.
    Provided(AnswerId),
    /// A flow.
    Flow(NodeId<Id<FlowDecl>>),
    /// A component.
    Component(ComponentId),
    /// A var.
    Var(VarId),
    /// A const or a declared value.
    Const(Constant),
    /// A section.
    Section(SectionId),
    /// A folder, or a module of std.
    Folder(ModuleId),
    /// A unit.
    Unit(UnitId),
    /// A type.
    Type(AliasId),
}

#[cfg(test)]
mod tests {
    use super::{Discharge, NodeKind, OwnEnum, ProcessEvent};

    #[test]
    fn a_declaration_spells_each_keyword_in_backticks() {
        let kinds = NodeKind::declaration();
        assert_eq!(
            kinds,
            "enum node_kind =\n  | `record`\n  | field\n  | `enum`\n  | variant\n  | `fn`\n  | `effect`\n  | `machine`\n  | transition\n  | `rule`\n  | `interface`\n  | `op`\n  | provision\n  | provided\n  | `flow`\n  | `component`\n  | `var`\n  | `const`\n  | `section`\n  | folder\n  | `unit`\n  | `type`\n  given node_kind\n"
        );
        assert_eq!(
            Discharge::declaration(),
            "enum discharge = check\n  given discharge\n"
        );
        assert_eq!(
            ProcessEvent::declaration(),
            "enum process_event = restarted | crashed\n  given process_event\n"
        );
    }
}
