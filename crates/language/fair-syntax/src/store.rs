//! The nodes a design file's lines name by id: every name and member
//! written, every expression, every pattern and every form that is a node,
//! each kind in an arena of its own. One list gives the arenas, the closed
//! enum of their ids, by which a node is named across files, and which of
//! them the outline of a file holds.

use fair_base::{Is, Name};
use fair_lang_base::{Diagnosed, Fixed, Id, Leaf, Table};

use crate::expression::Expr;
use crate::forms::{
    AliasDecl, AnswerDecl, ComponentDecl, ConstDecl, EffectDecl, EnumDecl, FlowDecl, FnDecl,
    InterfaceDecl, MachineDecl, MethodDecl, OpDecl, ProvidesDecl, RecordDecl, RuleDecl,
    SectionDecl, SubsetDecl, Transition, UnitDecl, UseDecl, ValueDecl, VarDecl,
};
use crate::member::Member;
use crate::occasion::Occasions;
use crate::outline::Outlines;
use crate::pattern::Pat;
use crate::tree::{Grows, Holds, NodeId, Nodes, Origin};
use crate::walk::{Copying, Visit, Walk};

/// The name a node of one arena spells, from its row: a name written, or
/// none for a node of any other kind.
macro_rules! spelled {
    ($nodes:expr, $id:expr, written) => {
        Some(Written::written($nodes.get($id)))
    };
    ($nodes:expr, $id:expr,) => {{
        let _: Id<_> = $id;
        None
    }};
}

/// The enum of the slots of the arenas the outline holds, from the arenas
/// marked `[outlined]`, and its conversion into a slot.
macro_rules! outlined_slots {
    (@kept [$( $(#[$doc:meta])* $slot:ident($node:ty), )*] [$($other:ident,)*]) => {
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
        pub(crate) enum OutlinedArena {
            $( $(#[$doc])* $slot(Id<$node>), )*
        }

        /// A node the outline holds: its arena, one of those the outline
        /// keys, and its id there. Another crate asks its kind of its spot.
        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
        pub(crate) struct Outlined(pub(crate) OutlinedArena);

        impl From<Outlined> for Slot {
            fn from(at: Outlined) -> Slot {
                match at.0 {
                    $( OutlinedArena::$slot(id) => Slot(Arena::$slot(id)), )*
                }
            }
        }

        impl Outlined {
            /// The node `slot` names, where the outline holds nodes of its
            /// arena.
            #[must_use]
            pub(crate) const fn of(slot: Slot) -> Option<Outlined> {
                match slot.0 {
                    $( Arena::$slot(id) => Some(Outlined(OutlinedArena::$slot(id))), )*
                    $( Arena::$other(_) => None, )*
                }
            }
        }

        impl Store {
            /// The node `at` names as the outline reads it.
            ///
            /// # Panics
            /// `at` came from the nodes of another file that held more
            /// than this one.
            pub(crate) fn outlined(&self, at: Outlined) -> &dyn Outlines {
                match at.0 {
                    $( OutlinedArena::$slot(id) => self.get(id), )*
                }
            }
        }

        $(
            impl From<Id<$node>> for Outlined {
                fn from(id: Id<$node>) -> Outlined {
                    Outlined(OutlinedArena::$slot(id))
                }
            }
        )*
    };
    (@kept [$($kept:tt)*] [$($other:ident,)*] $(#[$doc:meta])* $slot:ident($node:ty) [outlined], $($rest:tt)*) => {
        outlined_slots! { @kept [$($kept)* $(#[$doc])* $slot($node),] [$($other,)*] $($rest)* }
    };
    (@kept [$($kept:tt)*] [$($other:ident,)*] $(#[$doc:meta])* $slot:ident($node:ty), $($rest:tt)*) => {
        outlined_slots! { @kept [$($kept)*] [$($other,)* $slot,] $($rest)* }
    };
    ($($all:tt)*) => {
        outlined_slots! { @kept [] [] $($all)* }
    };
}

/// A node's id is the same in every version of a value that names it. A
/// name written states it beside its type, since `Name` is fair-base's.
macro_rules! fixed {
    ($node:ty, written) => {};
    ($node:ty,) => {
        impl Table for $node {
            type Ids = Fixed;
        }
    };
}

/// A node that is a name written.
trait Written {
    fn written(&self) -> &Name;
}

impl Written for Name {
    fn written(&self) -> &Name {
        self
    }
}

impl Written for Member {
    fn written(&self) -> &Name {
        self.name()
    }
}

macro_rules! arenas {
    ($(
        $(#[$doc:meta])* $field:ident: $node:ty => $slot:ident
        $(($written:ident))? $([$outlined:ident])?,
    )*) => {
        /// The nodes of one file. A name written is a node of its own, so
        /// a later stage says of each one what it names.
        #[derive(Clone, Debug, Default, Diagnosed)]
        pub struct Store {
            $( $field: Nodes<$node>, )*
            /// The patterns the events a rule's `when` names are written as.
            pub(crate) occasions: Occasions,
        }

        #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf, Is)]
        #[is(on = Slot)]
        pub(crate) enum Arena {
            $( $(#[$doc])* $slot(Id<$node>), )*
        }

        /// One node of a file: its arena and its id there, made `From` the
        /// id and read back by [`Slot::of`].
        #[derive(Clone, Copy, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
        pub struct Slot(pub(crate) Arena);

        outlined_slots! { $( $(#[$doc])* $slot($node) $([$outlined])?, )* }

        impl Store {
            /// Where the node `slot` names came from.
            ///
            /// # Panics
            /// `slot` came from the nodes of another file that held more
            /// than this one.
            #[must_use]
            pub(crate) fn origin(&self, slot: Slot) -> Origin {
                match slot.0 {
                    $( Arena::$slot(id) => self.$field.origin(id), )*
                }
            }

            /// The name the node `slot` is, where it is a name or a member
            /// written.
            ///
            /// # Panics
            /// `slot` came from the nodes of another file that held more
            /// than this one.
            #[must_use]
            pub(crate) fn name(&self, slot: Slot) -> Option<&Name> {
                match slot.0 {
                    $( Arena::$slot(id) => spelled!(self.$field, id, $($written)?), )*
                }
            }

            /// Walks each node of every arena once, by its own fields, and
            /// into no id: every path the store's nodes write reaches
            /// `visit`.
            pub(crate) fn walk_all<V: Visit>(&mut self, visit: &mut V) {
                $(
                    for id in self.$field.ids() {
                        Walk::walk(self.$field.get_mut(id), visit);
                    }
                )*
            }
        }

        $(
            fixed!($node, $($written)?);

            impl Holds<$node> for Store {
                fn nodes(&self) -> &Nodes<$node> {
                    &self.$field
                }
            }

            impl Grows<$node> for Store {
                fn nodes_mut(&mut self) -> &mut Nodes<$node> {
                    &mut self.$field
                }
            }

            impl arena::NodeArena for $node {
                fn nodes(store: &Store) -> &Nodes<$node> {
                    &store.$field
                }

                fn nodes_mut(store: &mut Store) -> &mut Nodes<$node> {
                    &mut store.$field
                }

                fn slot(id: Id<$node>) -> Slot {
                    Slot(Arena::$slot(id))
                }

                fn of(slot: Slot) -> Option<Id<$node>> {
                    if let Arena::$slot(id) = slot.0 { Some(id) } else { None }
                }
            }

            impl Stored for $node {}
        )*
    };
}

#[expect(
    unnameable_types,
    reason = "the seal of the kinds of node a store holds"
)]
mod arena {
    use fair_lang_base::Id;

    use super::{Nodes, Slot, Store};

    /// The arena of a kind of node in a file's store, which only
    /// [`Store::get`](super::Store::get) reads outside this crate.
    pub trait NodeArena: Sized {
        fn nodes(store: &Store) -> &Nodes<Self>;
        fn nodes_mut(store: &mut Store) -> &mut Nodes<Self>;
        fn slot(id: Id<Self>) -> Slot;
        fn of(slot: Slot) -> Option<Id<Self>>;
    }
}

impl<T: Stored> From<Id<T>> for Slot {
    fn from(id: Id<T>) -> Slot {
        <T as arena::NodeArena>::slot(id)
    }
}

impl Slot {
    /// The id it names, where it names a node of `T`'s arena: the one
    /// projection for every arena.
    #[must_use]
    pub fn of<T: Stored>(self) -> Option<Id<T>> {
        <T as arena::NodeArena>::of(self)
    }
}

/// A kind of node with an arena of its own in a file's store. Its node of
/// an id is read with [`Store::get`], and its slot with `Slot::from`.
pub trait Stored: arena::NodeArena {}

impl Store {
    /// The node `id` names, kept for this file's store from `from`: the
    /// node is copied, the nodes it names copied the same way, and it is
    /// given a new id here, with where it came from.
    pub(crate) fn copy<T: Stored + Walk + Clone>(&mut self, from: &Store, id: Id<T>) -> Id<T> {
        let arena = <T as arena::NodeArena>::nodes(from);
        let mut node = arena.get(id).clone();
        node.walk(&mut Copying { from, to: self });
        <T as arena::NodeArena>::nodes_mut(self).alloc(node, arena.origin(id))
    }
}

impl Store {
    /// The node `id` names.
    ///
    /// # Panics
    /// `id` came from the nodes of another file that held more than this one.
    #[must_use]
    pub(crate) fn get<T: Stored>(&self, id: Id<T>) -> &T {
        <T as arena::NodeArena>::nodes(self).get(id)
    }

    /// Each node of type `T`, with its id, in the order they were read. A
    /// file as read holds only nodes its lines reach.
    pub(crate) fn each<T: Stored + 'static>(&self) -> impl Iterator<Item = (Id<T>, &T)> {
        <T as arena::NodeArena>::nodes(self).iter()
    }
}

arenas! {
    /// A name a scope resolves.
    names: Name => Name (written),
    /// A name read of a holder.
    members: Member => Member (written),
    /// An expression or a type.
    exprs: Expr => Expr,
    /// A pattern.
    pats: Pat => Pat,
    /// An import.
    uses: UseDecl => Use,
    /// A section's own line.
    sections: SectionDecl => Section [outlined],
    /// A record.
    records: RecordDecl => Record [outlined],
    /// An enum.
    enums: EnumDecl => Enum [outlined],
    /// A subset of an enum.
    subsets: SubsetDecl => Subset,
    /// A type alias.
    aliases: AliasDecl => Alias [outlined],
    /// A unit.
    units: UnitDecl => Unit [outlined],
    /// A const.
    consts: ConstDecl => Const [outlined],
    /// A var.
    vars: VarDecl => Var [outlined],
    /// A function.
    fns: FnDecl => Fn [outlined],
    /// An effect.
    effects: EffectDecl => Effect [outlined],
    /// A machine.
    machines: MachineDecl => Machine [outlined],
    /// A transition of a machine.
    transitions: Transition => Transition [outlined],
    /// A rule.
    rules: RuleDecl => Rule [outlined],
    /// An interface.
    interfaces: InterfaceDecl => Interface [outlined],
    /// An op of an interface.
    ops: OpDecl => Op [outlined],
    /// An inherent op of a record, enum, or type.
    methods: MethodDecl => Method [outlined],
    /// An interface a type provides.
    provisions: ProvidesDecl => Provides [outlined],
    /// A provider's definition of an op.
    answers: AnswerDecl => Answer [outlined],
    /// A component.
    components: ComponentDecl => Component [outlined],
    /// A flow.
    flows: FlowDecl => Flow [outlined],
    /// A declared value of a record.
    values: ValueDecl => Value [outlined],
}

/// A node of a design by the file it is in and its place there.
pub type NodeRef = NodeId<Slot>;

impl<D: Stored> From<NodeId<Id<D>>> for NodeRef {
    fn from(at: NodeId<Id<D>>) -> NodeRef {
        NodeId {
            file: at.file,
            slot: Slot::from(at.slot),
        }
    }
}
