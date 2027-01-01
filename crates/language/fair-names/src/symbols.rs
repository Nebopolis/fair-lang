//! Symbols: one for each declaration and each member a design names. A
//! symbol's id is the one way a later stage says "this declaration".

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Cited, CitedText, Is, IsUnit, Name, NodePath, facts};
use fair_lang_base::{Arena, Diagnosed, FileId, Fixed, Id, Leaf, Reported, Table};
// The derive goes beside the trait, so one import names both.
use fair_lang_derive::{Group, Layers};
use fair_syntax::{Expr, FlowDecl, NodeId, NodeRef, Stored, Transition};

use fair_core_ids::{LayerEntries, Layered, Mints, Owns, StageId};

/// The place of a symbol in the table that declared it, which no code
/// outside this file holds: a symbol travels as its kind's id or a [`Sym`].
type SymbolId = StageId<Symbols, Symbol>;

/// A named set of the symbol kinds, as a sum of their typed ids: a kind's
/// own id, or an enum that derives it, whose every variant holds one id
/// or one other group. A symbol is narrowed to a group once, where the
/// group's question is asked, and then matched.
pub trait Group: Copy + Ord + Into<Sym> {
    /// `sym` as one of the group, where its kind is one of the group's.
    fn of(sym: Sym) -> Option<Self>;

    /// The symbol, as one of any kind.
    fn symbol(self) -> Sym {
        self.into()
    }
}

/// A symbol's id that is known to be of one kind, whose facts it states.
/// Only the table makes one, where it declares a symbol of that kind.
pub trait SymView: Group + SymbolFacts + 'static {
    /// Where `id` is declared, as its kind's row in `symbols` says.
    fn at_in(symbols: &Symbols, id: Self) -> Self::At;
}

/// A symbol kind whose owner is part of the public symbol surface.
pub trait OwnedSym: SymView {
    /// What a symbol of the kind is declared under.
    type Owner: Above;

    /// What `id` is declared under, as its kind's row in `symbols` says.
    fn owner_in(symbols: &Symbols, id: Self) -> Self::Owner;

    /// The symbols of the kind declared under `owner` in `symbols`: in the
    /// order declared, and the first of each name.
    fn listed_under(
        symbols: &Symbols,
        owner: Self::Owner,
    ) -> Option<(&[Self], &BTreeMap<Name, Self>)>;
}

pub mod forms;
pub(crate) mod found_in;
pub(crate) mod reach;
use found_in::Members;
use reach::Vis;

/// A kind's own columns of the table: what each symbol is declared under
/// and where, and the symbols declared under each owner. Only this crate
/// reads and writes them, through the kind's id.
pub(crate) trait Column: SymView + Sized {
    type Owner: Above;
    fn made(id: SymbolId) -> Self;
    fn id(self) -> SymbolId;
    fn homes(homes: &Homes) -> &BTreeMap<Self, (Self::Owner, Self::At)>;
    fn homes_mut(homes: &mut Homes) -> &mut BTreeMap<Self, (Self::Owner, Self::At)>;
    fn under(lists: &Lists) -> &BTreeMap<Self::Owner, KindUnder<Self>>;
    fn under_mut(lists: &mut Lists) -> &mut BTreeMap<Self::Owner, KindUnder<Self>>;
}

/// What a symbol of one kind is declared under, as its kind's row says.
pub trait Above: Copy + Ord {
    /// The symbol it is: a top folder is under none.
    fn above(self) -> Option<Sym>;

    /// The symbol `owner` as an owner of the kind, where it may be one.
    fn owning(owner: Sym) -> Option<Self>;
}

// A name an expression binds is under the declaration whose expression it is, of any kind.
impl<G: Group> Above for G {
    fn above(self) -> Option<Sym> {
        Some(self.symbol())
    }

    fn owning(owner: Sym) -> Option<G> {
        G::of(owner)
    }
}

/// What a folder is declared under: another folder, or none for a top
/// folder and std's.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Diagnosed)]
pub struct ModuleOwner(Option<ModuleId>);

impl ModuleOwner {
    /// The owner of a top folder, and of std's.
    #[must_use]
    pub(crate) const fn top() -> ModuleOwner {
        ModuleOwner(None)
    }
}

impl From<ModuleId> for ModuleOwner {
    fn from(module: ModuleId) -> ModuleOwner {
        ModuleOwner(Some(module))
    }
}

impl Above for ModuleOwner {
    fn above(self) -> Option<Sym> {
        self.0.map(Sym::from)
    }

    fn owning(owner: Sym) -> Option<ModuleOwner> {
        ModuleId::of(owner).map(ModuleOwner::from)
    }
}

/// The symbols of one kind declared under one owner: in the order
/// declared, and the first of each name where the kind is named.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct KindUnder<V> {
    order: Vec<V>,
    named: BTreeMap<Name, V>,
}

impl<V> Default for KindUnder<V> {
    fn default() -> KindUnder<V> {
        KindUnder {
            order: Vec::new(),
            named: BTreeMap::new(),
        }
    }
}

/// Where a member that states its type is declared: its name, and the
/// type written for it, which signing reads. A type parameter's is the
/// default written for it, where one is.
#[derive(PartialEq, Eq, Debug, Diagnosed)]
pub struct TypedAt<N, T = Id<Expr>> {
    /// The name.
    pub name: NodeId<Id<N>>,
    /// The type written for it.
    pub ty: T,
}

impl<N, T: Copy> Clone for TypedAt<N, T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<N, T: Copy> Copy for TypedAt<N, T> {}

/// What every kind of symbol states about itself, each on the kind's own
/// id type. A new kind fails to compile until it states each.
#[facts(of = SymbolKind)]
pub trait SymbolFacts: IsUnit<SymbolKind> {
    /// The kind as a message says it.
    const TEXT: &'static str;
    /// One of the kind as a message says it, with its article.
    const ONE: &'static str;
    /// Whether a declaration of the kind enters a scope under its name, so
    /// that it may not take a name of `std.core`. A member read of its
    /// holder does not, and neither does a variant.
    const SCOPED: bool;
    /// Whether it is declared under its owner's name. A local is under no
    /// name: only the expression that binds it gives it.
    const NAMED: bool;
    /// Whether a declaration of the kind is a type of its own: a record, an enum, an alias, a unit or an interface. A subset and a type parameter stand where a type is asked, but declare none.
    const IS_TYPE: bool;
    /// Where a symbol of the kind is declared: the node of its own form,
    /// the name of a member, or a folder's no line.
    type At: Copy;
}

/// A kind declared by a form of its own, whose node is where it is declared.
pub trait Declares: SymView {
    /// The form that declares a symbol of the kind.
    type Decl: Stored;
}

/// A name that may name a record: a record, or an alias, which may stand
/// for one.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Group)]
pub(crate) enum MayBeRecord {
    /// A record.
    Record(RecordId),
    /// An alias.
    Alias(AliasId),
}

/// A name an expression binds, which only that expression reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Group)]
pub enum BoundName {
    /// A binder's.
    Ranged(RangedId),
    /// A pattern's.
    Bind(BindId),
    /// The form's.
    Form(FormNameId),
}

/// Where a member of a symbol of one kind is found, from its kind's row.
macro_rules! members {
    ($id:expr, Fields) => {
        Members::Fields($id)
    };
    ($id:expr, Payload) => {
        Members::Payload($id)
    };
    ($id:expr, Ops) => {
        Members::Ops($id)
    };
    ($id:expr, Alias) => {
        Members::Alias($id)
    };
    ($id:expr, Exported) => {
        Members::Exported
    };
    ($id:expr, Owned) => {
        Members::Owned
    };
    ($id:expr, Variants) => {
        Members::Variants
    };
    ($id:expr, Machine) => {
        Members::Machine
    };
    ($id:expr, Value) => {
        Members::Value
    };
    ($id:expr, None) => {
        Members::None
    };
}

/// Where a symbol of a kind is declared: the node of its own form, where
/// one declares it, and else what its row says.
macro_rules! at_of {
    ($decl:ty;) => {
        NodeId<Id<$decl>>
    };
    (; $at:ty) => {
        $at
    };
}

/// A symbol with the node of its own form, where one declares it.
macro_rules! decl_at {
    ($kind:ident, $id:expr, $symbols:expr, $decl:ty) => {
        Some(DeclAt::$kind($id, $symbols.at($id)))
    };
    ($kind:ident, $id:expr, $symbols:expr) => {
        None
    };
}

/// What a symbol of a kind is declared under: the public owner given in
/// `with_kinds!`, or [`RuleOwner`] for `Rule`, which stays crate-private.
macro_rules! owner_of {
    (Rule;) => {
        RuleOwner
    };
    ($kind:ident; $owner:ty) => {
        $owner
    };
}

/// Implements [`OwnedSym`] for each kind whose owner is public.
macro_rules! impl_owned {
    ($view:ident;) => {};
    ($view:ident; $owner:ty) => {
        impl OwnedSym for $view {
            type Owner = $owner;

            fn owner_in(symbols: &Symbols, id: $view) -> $owner {
                symbols.home_in(id).0
            }

            fn listed_under(
                symbols: &Symbols,
                owner: $owner,
            ) -> Option<(&[$view], &BTreeMap<Name, $view>)> {
                let listed = symbols.listed_in::<$view>(owner)?;
                Some((listed.order.as_slice(), &listed.named))
            }
        }
    };
}

macro_rules! kinds {
    ($(
        $(#[$doc:meta])*
        $kind:ident => $view:ident, $as:ident = $a:literal $text:literal,
            $(decl: $decl:ty,)? $(at: $at:ty,)? $(owner: $owner:ty,)?
            scoped: $scoped:literal, named: $named:literal, is_type: $is_type:literal, members: $members:ident,
    )*) => {
        /// A declaration and where it is.
        pub mod declared {
            use super::*;

            /// A symbol of a kind declared by a form of its own, with the
            /// node of that form that declares it.
            #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
            pub enum DeclAt {
                $($(
                    #[doc = concat!("The symbol and the node of its own form, where the declaration is ", $a, " ", $text, ".")]
                    $kind($view, NodeId<Id<$decl>>),
                )?)*
            }

            impl DeclAt {
                /// The symbol `id` with the node of its own form, where one
                /// declares it.
                pub(in crate::symbols) fn of(symbols: &Symbols, id: Sym) -> Option<DeclAt> {
                    match id.kind {
                        $( SymbolKind::$kind => decl_at!($kind, $view(id.id), symbols $(, $decl)?), )*
                    }
                }

                /// The symbol it declares.
                pub fn symbol(self) -> Sym {
                    match self {
                        $($( DeclAt::$kind(id, NodeId::<Id<$decl>> { .. }) => id.into(), )?)*
                    }
                }

                /// The node of its form.
                pub(in crate::symbols) fn node(self) -> NodeRef {
                    match self {
                        $($( DeclAt::$kind(_, at) => { let at: NodeId<Id<$decl>> = at; at.into() } )?)*
                    }
                }

                /// The file it is declared in.
                pub const fn file(self) -> FileId {
                    match self {
                        $($( DeclAt::$kind(_, NodeId::<Id<$decl>> { file, .. }) => file, )?)*
                    }
                }
            }
        }
        use declared::DeclAt;

        /// What each symbol is declared under and where, in its kind's own column.
        #[derive(Clone, Debug, Default, Diagnosed)]
        pub(crate) struct Homes {
            $( $as: BTreeMap<$view, (owner_of!($kind; $($owner)?), at_of!($($decl)?; $($at)?))>, )*
        }

        /// The symbols declared under each owner, in their kind's own column.
        #[derive(Clone, Debug, Default, Diagnosed)]
        pub(crate) struct Lists {
            $( $as: BTreeMap<owner_of!($kind; $($owner)?), KindUnder<$view>>, )*
        }

        impl Symbols {
            /// The symbol `id` with the node of its own form, where one declares it.
            fn decl_at(&self, id: Sym) -> Option<DeclAt> {
                DeclAt::of(self, id)
            }

            /// The node of the form that declares `id`, where a form of its
            /// own declares it.
            #[must_use]
            pub fn node(&self, id: impl Into<Sym>) -> Option<NodeRef> {
                self.decl_at(id.into()).map(DeclAt::node)
            }

            /// The node `symbol` belongs to, walking up from a member or subset
            /// to its owning node, with `last` as the member name where `symbol`
            /// is a member or subset.
            #[must_use]
            pub fn selection(&self, symbol: Sym, last: &Name) -> Option<(NodeRef, Option<Name>)> {
                let (mut at, mut member) = (Some(symbol), None);
                while let Some(symbol) = at {
                    match self.node(symbol) {
                        Some(node) if node.slot.of::<::fair_syntax::SubsetDecl>().is_none() => {
                            return Some((node, member));
                        }
                        _ => {
                            member = Some(last.clone());
                            at = symbol.above(self);
                        }
                    }
                }
                None
            }

            /// The first symbol of any kind declared under `owner` by `name`.
            #[must_use]
            pub fn child(&self, owner: impl Into<Sym>, name: &Name) -> Option<Sym> {
                let owner = owner.into();
                [$( self.named_under::<$view>(owner, name), )*].into_iter().flatten().min()
            }
        }


        $($(
            impl Declares for $view {
                type Decl = $decl;
            }
        )?)*

        /// What a symbol is.
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Is, Leaf)]
        #[is(facts = SymbolFacts)]
        pub enum  SymbolKind {
            $( $(#[$doc])* #[is(ty = $view)] $kind, )*
        }

        impl Sym {
            /// What it is declared under. Written by the kinds table, one arm per kind.
            pub fn above(self, symbols: &Symbols) -> Option<Sym> {
                match self.kind {
                    $( SymbolKind::$kind => Above::above(symbols.owner_of($view(self.id))), )*
                }
            }

            /// Where a member of the symbol is found.
            #[must_use]
            pub(crate) fn members(self) -> Members {
                match self.kind {
                    $( SymbolKind::$kind => members!($view(self.id), $members), )*
                }
            }
        }

        $(
            #[doc = concat!("The id of a symbol that is ", $a, " ", $text, ".")]
            #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
            pub struct $view(SymbolId);

            impl Column for $view {
                type Owner = owner_of!($kind; $($owner)?);

                fn made(id: SymbolId) -> $view {
                    $view(id)
                }

                fn id(self) -> SymbolId {
                    self.0
                }

                fn homes(
                    homes: &Homes,
                ) -> &BTreeMap<$view, (owner_of!($kind; $($owner)?), at_of!($($decl)?; $($at)?))> {
                    &homes.$as
                }

                fn homes_mut(
                    homes: &mut Homes,
                ) -> &mut BTreeMap<$view, (owner_of!($kind; $($owner)?), at_of!($($decl)?; $($at)?))> {
                    &mut homes.$as
                }

                fn under(lists: &Lists) -> &BTreeMap<owner_of!($kind; $($owner)?), KindUnder<$view>> {
                    &lists.$as
                }

                fn under_mut(
                    lists: &mut Lists,
                ) -> &mut BTreeMap<owner_of!($kind; $($owner)?), KindUnder<$view>> {
                    &mut lists.$as
                }
            }

            impl From<$view> for Sym {
                fn from(id: $view) -> Sym {
                    Sym { kind: SymbolKind::$kind, id: id.0 }
                }
            }

            impl Group for $view {
                fn of(sym: Sym) -> Option<$view> {
                    matches!(sym.kind, SymbolKind::$kind).then_some($view(sym.id))
                }
            }

            impl SymView for $view {
                fn at_in(symbols: &Symbols, id: $view) -> Self::At {
                    symbols.home_in(id).1
                }
            }

            impl_owned!($view; $($owner)?);

            impl SymbolFacts for $view {
                const TEXT: &'static str = $text;
                const ONE: &'static str = concat!($a, " ", $text);
                const SCOPED: bool = $scoped;
                const NAMED: bool = $named;
                const IS_TYPE: bool = $is_type;
                type At = at_of!($($decl)?; $($at)?);
            }
        )*
    };
}

/// Hands every kind's row to the macro `$then` names, as `with_computations!`
/// does for the natives: the kind, its id type, the name of its column, the words a message says it by, the form that declares it, where
/// it is declared, what it is declared under, and its facts. A stage that
/// holds a column of its own per kind writes its own table beside this one
/// and checks it against these rows, so a kind left out fails to compile.
/// The owner, declaration and position types are written by a path, so the
/// macro resolves at any call site; the id types are the names of
/// `fair_names::symbols`, which the call site imports.
/// Full internal table of every symbol kind, including resolution and
/// diagnostic metadata private to `fair-names`.
macro_rules! with_full_kinds {
    ($then:ident) => {
        $then! {
            /// A folder of a design, or a module of std.
            Module => ModuleId, as_module = "a" "folder", at: (),
                owner: $crate::symbols::ModuleOwner,
                scoped: false, named: true, is_type: false, members: Exported,
            /// A section of a file.
            Section => SectionId, as_section = "a" "section", decl: ::fair_syntax::SectionDecl,
                owner: $crate::symbols::DeclOwner,
                scoped: true, named: true, is_type: false, members: None,
            /// A record.
            Record => RecordId, as_record = "a" "record", decl: ::fair_syntax::RecordDecl,
                owner: $crate::symbols::DeclOwner,
                scoped: true, named: true, is_type: true, members: Fields,
            /// An enum.
            Enum => EnumId, as_enum = "an" "enum", decl: ::fair_syntax::EnumDecl,
                owner: $crate::symbols::DeclOwner,
                scoped: true, named: true, is_type: true, members: Variants,
            /// A variant of an enum or of an op's result.
            Variant => VariantId, as_variant = "a" "variant",
                at: ::fair_syntax::NodeId<::fair_lang_base::Id<::fair_base::Name>>,
                owner: $crate::symbols::VariantOwner,
                scoped: false, named: true, is_type: false, members: Payload,
            /// A named set of an enum's variants.
            Subset => SubsetId, as_subset = "a" "subset", decl: ::fair_syntax::SubsetDecl,
                owner: $crate::symbols::EnumId,
                scoped: false, named: true, is_type: false, members: None,
            /// A field of a record or of a variant.
            Field => FieldId, as_field = "a" "field",
                at: $crate::symbols::TypedAt<::fair_syntax::Member>,
                owner: $crate::symbols::FieldOwner,
                scoped: false, named: true, is_type: false, members: Value,
            /// A type alias.
            Alias => AliasId, as_alias = "a" "type", decl: ::fair_syntax::AliasDecl,
                owner: $crate::symbols::DeclOwner,
                scoped: true, named: true, is_type: true, members: Alias,
            /// A unit.
            Unit => UnitId, as_unit = "a" "unit", decl: ::fair_syntax::UnitDecl,
                owner: $crate::symbols::DeclOwner,
                scoped: true, named: true, is_type: true, members: None,
            /// A const.
            Const => ConstId, as_const = "a" "const", decl: ::fair_syntax::ConstDecl,
                owner: $crate::symbols::DeclOwner,
                scoped: true, named: true, is_type: false, members: Value,
            /// A var.
            Var => VarId, as_var = "a" "var", decl: ::fair_syntax::VarDecl,
                owner: $crate::symbols::DeclOwner,
                scoped: true, named: true, is_type: false, members: Value,
            /// A function.
            Fn => FnId, as_fn = "a" "fn", decl: ::fair_syntax::FnDecl,
                owner: $crate::symbols::DeclOwner,
                scoped: true, named: true, is_type: false, members: Owned,
            /// An effect.
            Effect => EffectId, as_effect = "an" "effect", decl: ::fair_syntax::EffectDecl,
                owner: $crate::symbols::DeclOwner,
                scoped: true, named: true, is_type: false, members: Owned,
            /// A machine.
            Machine => MachineId, as_machine = "a" "machine", decl: ::fair_syntax::MachineDecl,
                owner: $crate::symbols::DeclOwner,
                scoped: true, named: true, is_type: false, members: Machine,
            /// A rule.
            Rule => RuleId, as_rule = "a" "rule", decl: ::fair_syntax::RuleDecl,
                scoped: true, named: true, is_type: false, members: None,
            /// An interface.
            Interface => InterfaceId, as_interface = "an" "interface",
                decl: ::fair_syntax::InterfaceDecl,
                owner: $crate::symbols::DeclOwner,
                scoped: true, named: true, is_type: true, members: Ops,
            /// An op of an interface.
            Op => OpId, as_op = "an" "op", decl: ::fair_syntax::OpDecl,
                owner: $crate::symbols::InterfaceId,
                scoped: false, named: true, is_type: false, members: Owned,
            /// An inherent op of a record, enum, or type.
            Method => MethodId, as_method = "an" "op", decl: ::fair_syntax::MethodDecl,
                owner: $crate::symbols::Provider,
                scoped: false, named: true, is_type: false, members: Owned,
            /// An interface a type provides, by the interface's name.
            Provision => ProvisionId, as_provision = "a" "provision",
                decl: ::fair_syntax::ProvidesDecl,
                owner: $crate::symbols::Provider,
                scoped: false, named: false, is_type: false, members: Owned,
            /// A provider's definition of an op, by the op's name.
            Answer => AnswerId, as_answer = "a" "definition", decl: ::fair_syntax::AnswerDecl,
                owner: $crate::symbols::ProvisionId,
                scoped: false, named: false, is_type: false, members: Owned,
            /// A component.
            Component => ComponentId, as_component = "a" "component",
                decl: ::fair_syntax::ComponentDecl,
                owner: $crate::symbols::DeclOwner,
                scoped: true, named: true, is_type: false, members: Exported,
            /// A declared value of a record.
            Value => ValueId, as_value = "a" "value", decl: ::fair_syntax::ValueDecl,
                owner: $crate::symbols::DeclOwner,
                scoped: true, named: true, is_type: false, members: Value,
            /// A type parameter of a declaration.
            TypeParam => TypeParamId, as_type_param = "a" "type parameter",
                at: $crate::symbols::TypedAt<
                    ::fair_base::Name,
                    ::core::option::Option<::fair_lang_base::Id<::fair_syntax::Expr>>,
                >,
                owner: $crate::symbols::Generic,
                scoped: false, named: false, is_type: false, members: None,
            /// A parameter of a function, effect, or inherent op.
            Param => ParamId, as_param = "a" "parameter",
                at: $crate::symbols::TypedAt<
                    ::fair_base::Name,
                    ::core::option::Option<::fair_lang_base::Id<::fair_syntax::Expr>>,
                >,
                owner: $crate::symbols::Routine,
                scoped: false, named: true, is_type: false, members: Value,
            /// The member a machine runs one instance for.
            Each => EachId, as_each = "an" "instance member",
                at: ::fair_syntax::NodeId<::fair_lang_base::Id<::fair_base::Name>>,
                owner: $crate::symbols::MachineId,
                scoped: false, named: true, is_type: false, members: Value,
            /// A name a binder binds to each member it ranges over.
            Ranged => RangedId, as_ranged = "a" "bound name", at: ::fair_syntax::NodeRef,
                owner: $crate::symbols::Sym,
                scoped: false, named: false, is_type: false, members: Value,
            /// A name a pattern binds to what it matches.
            Bind => BindId, as_bind = "a" "binding", at: ::fair_syntax::NodeRef,
                owner: $crate::symbols::Sym,
                scoped: false, named: false, is_type: false, members: Value,
            /// A name the form an expression stands in binds: `self`, `result`.
            FormName => FormNameId, as_form_name = "a" "form name", at: ::fair_syntax::NodeRef,
                owner: $crate::symbols::Sym,
                scoped: false, named: false, is_type: false, members: Value,
        }
    };
}

/// Public symbol-kind table for downstream crates: only each kind's name, id
/// type, column ident, and optional syntax declaration node type.
#[macro_export]
macro_rules! with_kinds {
    ($then:ident) => {
        $then! {
            /// A folder of a design, or a module of std.
            Module => ModuleId, as_module;
            /// A section of a file.
            Section => SectionId, as_section, decl: ::fair_syntax::SectionDecl;
            /// A record.
            Record => RecordId, as_record, decl: ::fair_syntax::RecordDecl;
            /// An enum.
            Enum => EnumId, as_enum, decl: ::fair_syntax::EnumDecl;
            /// A variant of an enum or of an op's result.
            Variant => VariantId, as_variant;
            /// A named set of an enum's variants.
            Subset => SubsetId, as_subset, decl: ::fair_syntax::SubsetDecl;
            /// A field of a record or of a variant.
            Field => FieldId, as_field;
            /// A type alias.
            Alias => AliasId, as_alias, decl: ::fair_syntax::AliasDecl;
            /// A unit.
            Unit => UnitId, as_unit, decl: ::fair_syntax::UnitDecl;
            /// A const.
            Const => ConstId, as_const, decl: ::fair_syntax::ConstDecl;
            /// A var.
            Var => VarId, as_var, decl: ::fair_syntax::VarDecl;
            /// A function.
            Fn => FnId, as_fn, decl: ::fair_syntax::FnDecl;
            /// An effect.
            Effect => EffectId, as_effect, decl: ::fair_syntax::EffectDecl;
            /// A machine.
            Machine => MachineId, as_machine, decl: ::fair_syntax::MachineDecl;
            /// A rule.
            Rule => RuleId, as_rule, decl: ::fair_syntax::RuleDecl;
            /// An interface.
            Interface => InterfaceId, as_interface, decl: ::fair_syntax::InterfaceDecl;
            /// An op of an interface.
            Op => OpId, as_op, decl: ::fair_syntax::OpDecl;
            /// An inherent op of a record, enum, or type.
            Method => MethodId, as_method, decl: ::fair_syntax::MethodDecl;
            /// An interface a type provides, by the interface's name.
            Provision => ProvisionId, as_provision, decl: ::fair_syntax::ProvidesDecl;
            /// A provider's definition of an op, by the op's name.
            Answer => AnswerId, as_answer, decl: ::fair_syntax::AnswerDecl;
            /// A component.
            Component => ComponentId, as_component, decl: ::fair_syntax::ComponentDecl;
            /// A declared value of a record.
            Value => ValueId, as_value, decl: ::fair_syntax::ValueDecl;
            /// A type parameter of a declaration.
            TypeParam => TypeParamId, as_type_param;
            /// A parameter of a function or an effect.
            Param => ParamId, as_param;
            /// The member a machine runs one instance for.
            Each => EachId, as_each;
            /// A name a binder binds to each member it ranges over.
            Ranged => RangedId, as_ranged;
            /// A name a pattern binds to what it matches.
            Bind => BindId, as_bind;
            /// A name the form an expression stands in binds: `self`, `result`.
            FormName => FormNameId, as_form_name;
        }
    };
}

with_full_kinds!(kinds);

macro_rules! check_public_kinds {
    ($(
        $(#[$doc:meta])*
        $kind:ident => $view:ident, $as:ident $(, decl: $decl:ty)?;
    )*) => {
        const _: fn(SymbolKind) = |kind| match kind {
            $( SymbolKind::$kind => {
                let _: Option<$view> = None;
                $( let _: Option<$decl> = None; )?
            } )*
        };
    };
}

with_kinds!(check_public_kinds);

/// One symbol of any kind: the one value outside the table that stands
/// for a symbol whose kind is not fixed where it is held. Outside the
/// table it is read through its kind's facts and `Group::of`, so no code
/// branches on its kind by hand.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf)]
pub struct Sym {
    kind: SymbolKind,
    id: SymbolId,
}

// The group of every kind.
impl Group for Sym {
    fn of(sym: Sym) -> Option<Sym> {
        Some(sym)
    }
}

impl Sym {
    /// What its kind states about itself.
    #[must_use]
    pub const fn kind(self) -> SymbolKind {
        self.kind
    }

    const fn id(self) -> SymbolId {
        self.id
    }
}

// Symbols are in the order declared, whatever their kinds.
impl Ord for Sym {
    fn cmp(&self, other: &Sym) -> std::cmp::Ordering {
        self.id().cmp(&other.id())
    }
}

impl PartialOrd for Sym {
    fn partial_cmp(&self, other: &Sym) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

/// A declaration of a kind whose line may declare type parameters.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Group)]
pub enum Generic {
    /// A record.
    Record(RecordId),
    /// An enum.
    Enum(EnumId),
    /// A type alias.
    Alias(AliasId),
    /// A function.
    Fn(FnId),
    /// An effect.
    Effect(EffectId),
    /// An interface.
    Interface(InterfaceId),
    /// A provider's definition of an op, which declares none of its own.
    Answer(AnswerId),
    /// An inherent op of a record, enum, or type.
    Method(MethodId),
}

/// What a [`Holder`] may be narrowed to: a group of declarations, or one
/// kind of line.
pub trait OfHolder: Sized {
    /// The holder `holder` narrowed to it, where it is one.
    fn of_holder(holder: Holder) -> Option<Self>;
}

impl<G: Group> OfHolder for G {
    fn of_holder(holder: Holder) -> Option<G> {
        let Holder::Decl(decl) = holder else {
            return None;
        };
        G::of(decl)
    }
}

impl OfHolder for NodeId<Id<FlowDecl>> {
    fn of_holder(holder: Holder) -> Option<Self> {
        let Holder::Line(line) = holder else {
            return None;
        };
        line.as_flow()
    }
}

impl OfHolder for NodeId<Id<Transition>> {
    fn of_holder(holder: Holder) -> Option<Self> {
        let Holder::Line(line) = holder else {
            return None;
        };
        line.as_transition()
    }
}

/// A declaration std names a const node: a const, or a declared value.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Group)]
pub(crate) enum Constant {
    /// A const.
    Const(ConstId),
    /// A declared value of a record.
    Value(ValueId),
}

/// One declaration.
#[derive(Clone, Debug, Diagnosed)]
pub struct Symbol {
    kind: SymbolKind,
    name: Name,
    vis: Vis,
    realm: Realm,
}

// A symbol is the same in every version of a body, and holds no part of it.
impl Table for Symbol {
    type Ids = Fixed;
}

impl Symbol {
    /// Its name, which is shown and looked up and is no identity.
    #[must_use]
    pub const fn name(&self) -> &Name {
        &self.name
    }

    /// Whether another folder may name it: it is marked `pub`, or is a
    /// member of a node that is, or is std's.
    #[must_use]
    pub const fn exported(&self) -> bool {
        self.vis.is_exported()
    }

    /// Whether an imported project declares it.
    #[must_use]
    pub const fn is_imported(&self) -> bool {
        matches!(self.realm, Realm::Import)
    }

    /// Whose it is.
    #[must_use]
    pub(crate) const fn realm(&self) -> Realm {
        self.realm
    }
}

/// Every symbol of std and of a design, each under the symbol that owns it.
/// A design's layers go on from std's: the ids of the two are one space,
/// and a lookup reads whichever layer holds the symbol.
#[derive(Clone, Debug, Diagnosed, Layers)]
#[layers(on)]
pub struct Symbols(Layered<SymbolTable>);

/// The symbols one layer declares.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct SymbolTable {
    list: Arena<Symbol>,
    homes: Homes,
    lists: Lists,
    sections: BTreeMap<Sym, SectionId>,
    /// Each line that declares no symbol, and the declaration it stands in.
    lines: BTreeMap<LineAt, Sym>,
    /// The error of each declaration whose own line did not read.
    broken: BTreeMap<Sym, Reported>,
    /// The last name of each rule's `for` path, where the rule writes one.
    rule_for: BTreeMap<RuleId, NodeRef>,
    /// Each folder or module that declares at least one exported non-module symbol.
    exports: BTreeSet<ModuleId>,
}

impl LayerEntries for SymbolTable {
    fn after(below: &SymbolTable) -> SymbolTable {
        SymbolTable {
            list: Arena::after(below.list.next()),
            ..SymbolTable::default()
        }
    }
}

impl Owns<SymbolId> for SymbolTable {
    fn holds(&self, id: SymbolId) -> bool {
        self.list.holds(id.id(crate::NamesMint::TOKEN))
    }
}

/// Only `fair-names` holds [`crate::NamesMint`] to mint or unwrap symbol ids.
impl Mints<Symbol> for Symbols {
    type Mint = crate::NamesMint;
}

impl Symbols {
    /// The symbol `id` names, of any layer.
    ///
    /// # Panics
    /// `id` came from the table of another design that held more symbols.
    #[must_use]
    pub fn get(&self, id: impl Into<Sym>) -> &Symbol {
        self.read(id.into().id())
    }

    /// The symbol `id` names, in the layer that holds it.
    fn read(&self, id: SymbolId) -> &Symbol {
        self.0.holding(id).list.get(id.id(crate::NamesMint::TOKEN))
    }

    /// Every symbol of every layer, std's first, in the order declared.
    pub fn every_id(&self) -> impl Iterator<Item = Sym> + '_ {
        self.walk(self.0.layers().count())
    }

    /// Every symbol of the layers this table keeps: a design's own, and for
    /// std its whole. `every_id` also reaches std's under a design.
    pub fn ids(&self) -> impl Iterator<Item = Sym> + '_ {
        self.walk(self.0.kept().count())
    }

    /// The symbols of the nearest `layers` layers, farthest layer first.
    fn walk(&self, layers: usize) -> impl Iterator<Item = Sym> + '_ {
        let arenas: Vec<_> = self
            .0
            .layers()
            .take(layers)
            .map(|layer| StageId::arena_ids(crate::NamesMint::TOKEN, &layer.list))
            .collect();
        arenas.into_iter().rev().flatten().map(|id| Sym {
            kind: self.read(id).kind,
            id,
        })
    }

    /// Every symbol of the layers this table keeps that a form of its
    /// kind's own declares, with that form's node, in the order declared.
    pub(crate) fn decls(&self) -> impl Iterator<Item = DeclAt> + '_ {
        self.ids().filter_map(|id| self.decl_at(id))
    }

    /// What `id` is declared under, as its kind's row says.
    ///
    /// # Panics
    /// `id` came from the table of another design that held more symbols.
    #[must_use]
    pub fn owner<V: OwnedSym>(&self, id: V) -> V::Owner {
        V::owner_in(self, id)
    }

    /// What `id` is declared under, for any kind inside this crate.
    #[must_use]
    pub(crate) fn owner_of<V: Column>(&self, id: V) -> V::Owner {
        self.home_in(id).0
    }

    /// Whether `param` is a parameter of an effect or inherent op, which a step may write.
    #[must_use]
    pub fn effect_param(&self, param: ParamId) -> bool {
        match self.owner(param) {
            Routine::Effect(_) | Routine::Method(_) => true,
            Routine::Fn(_) | Routine::Answer(_) => false,
        }
    }

    /// All type parameters in scope for `of`, in order. An inherent op and a
    /// provider's definition of an op have their type's before their own.
    #[must_use]
    pub fn type_params_of(&self, of: Generic) -> Vec<TypeParamId> {
        let mut out = Vec::new();
        let on = match of {
            Generic::Method(method) => Some(self.owner(method)),
            Generic::Answer(answer) => Some(self.owner(self.owner(answer))),
            Generic::Record(_)
            | Generic::Enum(_)
            | Generic::Alias(_)
            | Generic::Fn(_)
            | Generic::Effect(_)
            | Generic::Interface(_) => None,
        };
        if let Some(on) = on {
            let parent = match on {
                Provider::Record(id) => Generic::Record(id),
                Provider::Enum(id) => Generic::Enum(id),
                Provider::Alias(id) => Generic::Alias(id),
            };
            out.extend_from_slice(self.under::<TypeParamId>(parent));
        }
        out.extend_from_slice(self.under::<TypeParamId>(of));
        out
    }

    /// Whether the design declares `id`, not std.
    #[must_use]
    pub fn is_design(&self, id: impl Into<Sym>) -> bool {
        self.get(id.into()).realm == Realm::Design
    }

    /// Every symbol the design declares, none of std's.
    pub fn design_ids(&self) -> impl Iterator<Item = Sym> + '_ {
        self.ids().filter(|id| self.is_design(*id))
    }

    /// Whether `owner`, a declaration of the design marked `pub`, names
    /// `named`, a declaration of the design not marked `pub`.
    #[must_use]
    pub fn exposes_hidden(&self, owner: Sym, named: Sym) -> bool {
        let (of, named) = (self.get(owner), self.get(named));
        let open = of.exported() && of.realm() == Realm::Design;
        let hidden = !named.exported() && named.realm() == Realm::Design;
        open && hidden
    }

    /// Where `id` is declared, as its kind's row says: the node of its own
    /// form, the name of a member, or a folder's no line.
    ///
    /// # Panics
    /// `id` came from the table of another design that held more symbols.
    #[must_use]
    pub fn at<V: SymView>(&self, id: V) -> V::At {
        V::at_in(self, id)
    }

    /// What `id` is declared under and where, in its kind's own column of
    /// the layer that declares it.
    fn home_in<V: Column>(&self, id: V) -> &(V::Owner, V::At) {
        &V::homes(&self.0.holding(id.id()).homes)[&id]
    }

    /// The symbols of the kind `V` declared under `owner`, in the order
    /// declared: a declaration's type parameters are `under::<TypeParamId>`.
    /// A member is declared in its owner's layer.
    #[must_use]
    pub fn under<V: OwnedSym>(&self, owner: impl Into<V::Owner>) -> &[V] {
        V::listed_under(self, owner.into()).map_or(&[], |(order, _)| order)
    }

    /// The state of the enum `of` written `name`: a variant or a subset
    /// declared under it.
    #[must_use]
    pub fn state(&self, of: EnumId, name: &Name) -> Option<Sym> {
        let found = self.child(of.symbol(), name)?;
        crate::layout::states::StateName::of(found).map(|_| found)
    }

    /// The first symbol of the kind `V` declared under `owner` by `name`.
    /// A kind that is not named is under no name: only the scope of its
    /// declaration, or the expression that binds it, gives it.
    #[must_use]
    pub fn named<V: OwnedSym>(&self, owner: V::Owner, name: &Name) -> Option<V> {
        V::listed_under(self, owner)?.1.get(name).copied()
    }

    /// The first symbol of the kind `V` declared under `owner` by each
    /// name, in the order of the names.
    pub(crate) fn by_name<V: Column>(&self, owner: V::Owner) -> impl Iterator<Item = V> + '_ {
        let listed = self.listed_in::<V>(owner).into_iter();
        listed.flat_map(|listed| listed.named.values().copied())
    }

    /// What the owner's own layer lists under it: a member is declared in
    /// its owner's layer. A top folder is under no symbol, and the nearest
    /// layer that declares any lists them.
    fn listed_in<V: Column>(&self, owner: V::Owner) -> Option<&KindUnder<V>> {
        match owner.above() {
            Some(of) => V::under(&self.0.holding(of.id()).lists).get(&owner),
            None => self
                .0
                .layers()
                .find_map(|layer| V::under(&layer.lists).get(&owner)),
        }
    }

    /// [`Symbols::named`], where `owner` may be an owner of the kind `V`.
    fn named_under<V: Column>(&self, owner: Sym, name: &Name) -> Option<Sym> {
        let owner = V::NAMED.then(|| V::Owner::owning(owner)).flatten()?;
        self.listed_in::<V>(owner)?
            .named
            .get(name)
            .copied()
            .map(Group::symbol)
    }

    /// The variants of the enum `of`, in the order written.
    #[must_use]
    pub fn variants(&self, of: EnumId) -> &[VariantId] {
        self.under(VariantOwner::Enum(of))
    }

    /// The declaration of the module `core` whose name a declaration of
    /// the kind `V` named `name` would take from it. A unit of core is
    /// read against a number, where only a unit is looked up, so only a
    /// unit takes its name.
    pub(crate) fn taken<V: SymView>(&self, core: ModuleId, name: &Name) -> Option<Sym> {
        let found = self.child(core, name)?;
        (UnitId::of(found).is_none() || V::of(found).is_some()).then_some(found)
    }

    /// The section a symbol's line stands in.
    #[must_use]
    pub(crate) fn section(&self, id: impl Into<Sym>) -> Option<SectionId> {
        let id = id.into();
        self.0
            .layers()
            .find_map(|layer| layer.sections.get(&id))
            .copied()
    }

    /// The declaration `line`, which declares no symbol, stands in: its
    /// machine, its section or its folder.
    #[must_use]
    pub(crate) fn within(&self, line: LineAt) -> Option<Sym> {
        self.0.layers().find_map(|layer| {
            layer.lines.get(&line).copied().or_else(|| match line {
                LineAt::Transition(t) => layer.lines.get(&LineAt::Case(t, 0)).copied(),
                LineAt::Flow(_) | LineAt::Case(..) => None,
            })
        })
    }

    /// Every line of the files of the layers this table keeps that
    /// declares no symbol, by its kind and then its node.
    pub fn lines(&self) -> impl Iterator<Item = LineAt> + '_ {
        let kept: Vec<&SymbolTable> = self.0.kept().collect();
        kept.into_iter()
            .rev()
            .flat_map(|layer| layer.lines.keys().copied())
    }

    /// Every line of every layer this table stands on, std and imported
    /// projects included.
    pub fn all_lines(&self) -> impl Iterator<Item = LineAt> + '_ {
        self.0
            .layers()
            .flat_map(|layer| layer.lines.keys().copied())
    }

    /// The error of `id`'s own line, where the line did not read, declares
    /// a name twice (on each holder of the name) or declares a name of
    /// `std.core` again: what the declaration holds is then not known, and
    /// a use of it rests on this error.
    #[must_use]
    pub fn broken(&self, id: impl Into<Sym>) -> Option<&Reported> {
        let id = id.into();
        self.0.layers().find_map(|layer| layer.broken.get(&id))
    }

    /// The symbol `found` a name was found to be, where what it names is
    /// known.
    ///
    /// # Errors
    /// The error of `found`'s own line: a use of it rests on that error.
    pub(crate) fn sound(&self, found: Sym) -> Result<Sym, &Reported> {
        self.broken(found).map_or(Ok(found), Err)
    }

    /// The error of the line of `id`, which signing stated nothing of, in
    /// whichever layer a stage said it.
    ///
    /// # Panics
    /// The line of `id` read, or `id` came from the table of another design.
    pub fn unread<V: SymView>(&self, id: V) -> &Reported {
        let id = id.symbol();
        match self.broken(id) {
            Some(why) => why,
            None => &self.0.holding(id.id).broken[&id],
        }
    }

    /// The enum `variant` is declared in: none for a variant of an op's result.
    #[must_use]
    pub fn enum_of(&self, variant: VariantId) -> Option<EnumId> {
        match self.owner(variant) {
            VariantOwner::Enum(of) => Some(of),
            VariantOwner::Op(_) => None,
        }
    }

    /// The component the declaration `id` is declared in, where it stands
    /// directly in one: none for a folder's declaration, a definition, a rule
    /// under a routine or a machine, and any other.
    #[must_use]
    pub fn component_of(&self, id: impl Into<Sym>) -> Option<ComponentId> {
        ComponentId::of(id.into().above(self)?)
    }

    /// The folder or module `id` is declared in, or is.
    #[must_use]
    pub fn module_of(&self, id: impl Into<Sym>) -> Sym {
        let mut at = id.into();
        loop {
            match at.above(self).filter(|_| ModuleId::of(at).is_none()) {
                Some(owner) => at = owner,
                None => return at,
            }
        }
    }

    /// Whether the node `node` is seen from the folder or module `from`:
    /// it is marked `pub`, or declared in `from` itself. The one rule of a
    /// node's visibility, which name resolution and std's `sees` read.
    #[must_use]
    pub(crate) fn exported_to(&self, node: Sym, from: Sym) -> bool {
        self.get(node).exported() || self.module_of(node) == from
    }

    /// Whether a name written in the folder `from` may name `node`: a
    /// folder, which a name path passes through, or a node exported to it.
    pub(crate) fn named_from(&self, node: Sym, from: Sym) -> bool {
        ModuleId::of(node).is_some() || self.exported_to(node, from)
    }

    /// Whether the folder `from` sees `node`, as std's `sees` asks: a
    /// folder it is, or one that exports some node to it, or a node
    /// exported to it.
    #[must_use]
    pub fn seen_from(&self, node: Sym, from: Sym) -> bool {
        let Some(module) = ModuleId::of(node) else {
            return self.exported_to(node, from);
        };
        node == from || self.0.layers().any(|layer| layer.exports.contains(&module))
    }

    /// The symbol's name for a message: from the design's top folder,
    /// `jobs.job.key`, or from std, `std.time.limit`.
    #[must_use]
    pub fn show(&self, id: impl Into<Sym>) -> String {
        let path = self.path(id);
        let names: Vec<&str> = path.steps().iter().map(Name::as_str).collect();
        names.join(".")
    }

    /// The symbol's path as a message cites it: from the design's top
    /// folder, or from std.
    #[must_use]
    pub fn path(&self, id: impl Into<Sym>) -> NodePath {
        let id = id.into();
        let mut above = self.path_names(id);
        let last = above.pop().unwrap_or_else(|| self.get(id).name.clone());
        NodePath::under(above, last)
    }

    /// The name of `id` and of each named holder above it, the top one
    /// first, as [`Symbols::show`] writes them.
    pub(crate) fn path_names(&self, id: impl Into<Sym>) -> Vec<Name> {
        let named =
            |owner: &Sym| owner.above(self).is_some() || self.get(*owner).realm != Realm::Design;
        let mut out = Vec::new();
        let mut at = Some(id.into());
        while let Some(id) = at {
            out.push(self.get(id).name.clone());
            at = id.above(self).filter(named);
        }
        out.reverse();
        out
    }

    /// Declares a symbol of the kind `V` under `owner` at `at`, which
    /// another folder may name as `vis` says. One declared under an owner
    /// that has its name already is a symbol too, and the first of the
    /// name is given with it. Every symbol of std is exported.
    pub(crate) fn declare<V: Column>(
        &mut self,
        name: Name,
        owner: V::Owner,
        at: V::At,
        realm: Realm,
        vis: Vis,
    ) -> (V, Option<Sym>) {
        let vis = match realm {
            Realm::Std => Vis::Exported,
            Realm::Import | Realm::Design => vis,
        };
        let above = owner.above().filter(|_| V::NAMED);
        let first = above.and_then(|above| self.child(above, &name));
        let exported_in = if vis.is_exported() {
            owner
                .above()
                .and_then(|up| ModuleId::of(self.module_of(up)))
        } else {
            None
        };
        let id = StageId::mint(
            crate::NamesMint::TOKEN,
            &mut self.0.own_mut().list,
            Symbol {
                kind: V::VALUE,
                name: name.clone(),
                vis,
                realm,
            },
        );
        let own = self.0.own_mut();
        let made = V::made(id);
        V::homes_mut(&mut own.homes).insert(made, (owner, at));
        let listed = V::under_mut(&mut own.lists).entry(owner).or_default();
        listed.order.push(made);
        if above.is_some() {
            listed.named.entry(name).or_insert(made);
        }
        if ModuleId::of(made.symbol()).is_none()
            && let Some(module) = exported_in
        {
            own.exports.insert(module);
        }
        (made, first)
    }

    pub(crate) fn set_section(&mut self, id: Sym, section: SectionId) {
        self.0.own_mut().sections.insert(id, section);
    }

    /// Records `line`, which stands in `within`.
    pub(crate) fn line(&mut self, line: LineAt, within: Sym) -> Holder {
        self.0.own_mut().lines.insert(line, within);
        Holder::Line(line)
    }

    pub(crate) fn set_broken(&mut self, id: Sym, why: Reported) {
        self.0.own_mut().broken.insert(id, why);
    }

    /// Records the last name of `rule`'s `for` path.
    pub(crate) fn set_rule_for(&mut self, rule: RuleId, at: NodeRef) {
        self.0.own_mut().rule_for.insert(rule, at);
    }

    /// The last name of `rule`'s `for` path, where it wrote one.
    #[must_use]
    pub(crate) fn rule_for(&self, rule: RuleId) -> Option<NodeRef> {
        self.0.holding(rule.id()).rule_for.get(&rule).copied()
    }
}

/// What a call gives a value of: a function, or a provider's definition of
/// an op, whose value is one expression over its parameters where its op
/// writes nothing, and whose frame is its [`Doer`]'s where it writes. A
/// reader asks its facts or matches it.
/// An op of an interface or an inherent op of a record, enum, or type.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Group)]
pub enum AnyOp {
    /// An interface op.
    Op(OpId),
    /// An inherent op on a type.
    Method(MethodId),
}

/// A declaration with a value body: a function, a provider's definition, or an inherent op.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Group)]
pub enum Callable {
    /// A function.
    Fn(FnId),
    /// A provider's definition of an op.
    Answer(AnswerId),
    /// An inherent op on a record, enum, or type.
    Method(MethodId),
}

impl Callable {
    /// How a message names it: a function or inherent op by its path, a definition as the
    /// one its provider provides.
    #[must_use]
    pub fn said(self, symbols: &Symbols) -> CitedText<Cited> {
        match self {
            Callable::Fn(of) => CitedText::new().cite(symbols.path(of)),
            Callable::Method(of) => CitedText::new().cite(symbols.path(of)),
            Callable::Answer(of) => {
                let provider = symbols.owner(symbols.owner(of));
                (CitedText::new().text("the definition of "))
                    .cite(symbols.path(of))
                    .text(" that ")
                    .cite(symbols.path(provider))
                    .text(" provides")
            }
        }
    }
}

impl From<Callable> for Routine {
    fn from(of: Callable) -> Routine {
        match of {
            Callable::Fn(id) => Routine::Fn(id),
            Callable::Answer(id) => Routine::Answer(id),
            Callable::Method(id) => Routine::Method(id),
        }
    }
}

impl From<Callable> for Generic {
    fn from(of: Callable) -> Generic {
        Routine::from(of).into()
    }
}

/// What a step calls, whose body is its frame and the calls it makes: an
/// effect, a provider's definition of an op, or a framed inherent op.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Group)]
pub enum Doer {
    /// An effect.
    Effect(EffectId),
    /// A provider's definition of an op.
    Answer(AnswerId),
    /// A framed inherent op on a record, enum, or type.
    Method(MethodId),
}

impl From<Doer> for Routine {
    fn from(of: Doer) -> Routine {
        match of {
            Doer::Effect(id) => Routine::Effect(id),
            Doer::Answer(id) => Routine::Answer(id),
            Doer::Method(id) => Routine::Method(id),
        }
    }
}

/// A declaration with a body others call: a function, an effect, a
/// provider's definition of an op, or an inherent op.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Group)]
pub enum Routine {
    /// A function.
    Fn(FnId),
    /// An effect.
    Effect(EffectId),
    /// A provider's definition of an op.
    Answer(AnswerId),
    /// An inherent op on a record, enum, or type.
    Method(MethodId),
}

impl From<Routine> for Generic {
    fn from(of: Routine) -> Generic {
        match of {
            Routine::Fn(id) => Generic::Fn(id),
            Routine::Effect(id) => Generic::Effect(id),
            Routine::Answer(id) => Generic::Answer(id),
            Routine::Method(id) => Generic::Method(id),
        }
    }
}

/// A line that declares no symbol and may carry attributes, by its node.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub enum LineAt {
    /// A flow.
    Flow(NodeId<Id<FlowDecl>>),
    /// A single-target transition of a machine.
    Transition(NodeId<Id<Transition>>),
    /// One case of a branched transition of a machine, by 0-based case index.
    Case(NodeId<Id<Transition>>, u32),
}

impl LineAt {
    /// The flow line, none for another line.
    #[must_use]
    pub(crate) const fn as_flow(self) -> Option<NodeId<Id<FlowDecl>>> {
        match self {
            LineAt::Flow(at) => Some(at),
            LineAt::Transition(_) | LineAt::Case(..) => None,
        }
    }

    /// The transition, none for another line.
    #[must_use]
    pub(crate) const fn as_transition(self) -> Option<NodeId<Id<Transition>>> {
        match self {
            LineAt::Transition(at) | LineAt::Case(at, _) => Some(at),
            LineAt::Flow(_) => None,
        }
    }

    /// The node it is.
    #[must_use]
    pub fn node(self) -> NodeRef {
        match self {
            LineAt::Flow(at) => at.into(),
            LineAt::Transition(at) | LineAt::Case(at, _) => at.into(),
        }
    }

    /// The line as a sentence names its kind: `a flow`.
    #[must_use]
    pub(crate) const fn named(self) -> &'static str {
        match self {
            LineAt::Flow(_) => "a flow",
            LineAt::Transition(_) | LineAt::Case(..) => "a transition",
        }
    }
}

/// The node an attribute stands on: a declaration, or a line that
/// declares no symbol. The stage that reads attributes writes one as a
/// table's key and a node value.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub enum Holder {
    /// A declaration.
    Decl(Sym),
    /// A line.
    Line(LineAt),
}

impl Holder {
    /// The declaration it is, none for a line that declares no symbol.
    #[must_use]
    pub const fn declaration(self) -> Option<Sym> {
        match self {
            Holder::Decl(symbol) => Some(symbol),
            Holder::Line(_) => None,
        }
    }

    /// It as a message names it: a declaration as `the` its kind and its
    /// path cited, a line as its own words.
    #[must_use]
    pub fn said(self, symbols: &Symbols) -> CitedText<Cited> {
        match self {
            Holder::Decl(symbol) => CitedText::new()
                .text("the ")
                .text(symbol.kind().text())
                .text(" ")
                .cite(symbols.path(symbol)),
            Holder::Line(line) => CitedText::new().text(line.named()),
        }
    }

    /// It as a node value is shown, where `said` names it in a message: a
    /// declaration as its path cited, a line as a line of the declaration
    /// `parent` gives, where it stands in one.
    #[must_use]
    pub fn as_value(self, symbols: &Symbols) -> CitedText<Cited> {
        match self {
            Holder::Decl(symbol) => CitedText::new().cite(symbols.path(symbol)),
            Holder::Line(_) => match self.parent(symbols) {
                Some(within) => CitedText::new()
                    .text("a line of ")
                    .cite(symbols.path(within)),
                None => CitedText::new().text("a line"),
            },
        }
    }

    /// The declaration it stands in, whose attributes reach it: a
    /// declaration's section where it has one, else its owner, and a
    /// line's declaration.
    #[must_use]
    pub fn parent(self, symbols: &Symbols) -> Option<Sym> {
        match self {
            Holder::Decl(symbol) => symbols
                .section(symbol)
                .map(Group::symbol)
                .or_else(|| symbol.above(symbols)),
            Holder::Line(line) => symbols.within(line),
        }
    }
}

/// What a field is declared in: a record or a variant. A reader decides
/// by its facts, or a stage that translates it matches it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Group)]
pub enum FieldOwner {
    /// A record.
    Record(RecordId),
    /// A variant.
    Variant(VariantId),
}

/// What a variant is declared in: an enum, or an op whose result it is
/// written in. A reader asks its facts.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Group)]
pub enum VariantOwner {
    /// An enum.
    Enum(EnumId),
    /// An op, whose result it is written in.
    Op(OpId),
}

/// What a declaration of a file is declared in: its folder, or a component.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Group)]
pub enum DeclOwner {
    /// A folder.
    Module(ModuleId),
    /// A component.
    Component(ComponentId),
}

/// Where a rule stands, as its declaration and its `for` say.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum StandsIn {
    /// Under the body of a routine.
    Routine(Routine),
    /// For a machine: the one its `for` names, else the one it is declared
    /// on.
    Machine(MachineId),
    /// Under a folder or a component, or for a name its `for` writes that is
    /// no machine: for no machine.
    Design,
}

/// What a rule is declared in: a folder or a component, a routine, or a
/// machine.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Group)]
pub(crate) enum RuleOwner {
    /// A folder or a component.
    Decl(DeclOwner),
    /// A function or an effect, of whose body it is.
    Routine(Routine),
    /// A machine, of whose steps it is.
    Machine(MachineId),
}

/// A type that states the interfaces it provides: a record, an enum, or
/// an alias.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Group)]
pub enum Provider {
    /// A record.
    Record(RecordId),
    /// An enum.
    Enum(EnumId),
    /// A type alias or an opaque type.
    Alias(AliasId),
}

/// Whose a symbol is: std's, or the design's.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub(crate) enum Realm {
    /// A module of std, whose every name is exported.
    Std,
    /// A folder of an imported project, mounted beside std's modules.
    Import,
    /// A folder of the design.
    Design,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn name(text: &str) -> Name {
        match text.parse() {
            Ok(name) => name,
            Err(why) => panic!("invalid test name `{text}`: {why}"),
        }
    }

    #[test]
    fn folder_seen_from_another_only_through_its_own_exported_node() {
        let mut symbols = Symbols(Layered::default());
        let (root, _) = symbols.declare::<ModuleId>(
            name("design"),
            ModuleOwner(None),
            (),
            Realm::Design,
            Vis::Exported,
        );
        let (from, _) = symbols.declare::<ModuleId>(
            name("caller"),
            ModuleOwner(Some(root)),
            (),
            Realm::Design,
            Vis::Exported,
        );
        let (hidden, _) = symbols.declare::<ModuleId>(
            name("hidden"),
            ModuleOwner(Some(root)),
            (),
            Realm::Design,
            Vis::Exported,
        );
        let (nested, _) = symbols.declare::<ModuleId>(
            name("nested"),
            ModuleOwner(Some(hidden)),
            (),
            Realm::Design,
            Vis::Exported,
        );
        let (shown, _) = symbols.declare::<ModuleId>(
            name("shown"),
            ModuleOwner(Some(root)),
            (),
            Realm::Design,
            Vis::Exported,
        );

        let file = FileId::of_design(0);
        let parsed = fair_syntax::Language::new().read(file, "# fair\nrecord r {}\n");
        let Some(rec) = parsed.each::<fair_syntax::RecordDecl>().next() else {
            panic!("test record did not parse");
        };
        let dummy_node = rec.place();
        let (priv_rec, _) = symbols.declare::<RecordId>(
            name("priv_rec"),
            DeclOwner::Module(hidden),
            dummy_node,
            Realm::Design,
            Vis::Private,
        );
        let (nested_pub, _) = symbols.declare::<RecordId>(
            name("nested_pub"),
            DeclOwner::Module(nested),
            dummy_node,
            Realm::Design,
            Vis::Exported,
        );
        let (pub_rec, _) = symbols.declare::<RecordId>(
            name("pub_rec"),
            DeclOwner::Module(shown),
            dummy_node,
            Realm::Design,
            Vis::Exported,
        );

        assert!(symbols.seen_from(hidden.symbol(), hidden.symbol()));
        assert!(!symbols.seen_from(hidden.symbol(), from.symbol()));
        assert!(!symbols.seen_from(priv_rec.symbol(), from.symbol()));
        assert!(symbols.seen_from(priv_rec.symbol(), hidden.symbol()));
        assert!(symbols.seen_from(nested.symbol(), from.symbol()));
        assert!(symbols.seen_from(nested_pub.symbol(), from.symbol()));
        assert!(symbols.seen_from(shown.symbol(), from.symbol()));
        assert!(symbols.seen_from(pub_rec.symbol(), from.symbol()));
    }
}
