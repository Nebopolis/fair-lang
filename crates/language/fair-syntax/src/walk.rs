//! The walk of a tree value over the nodes and paths it holds, by their
//! types. The `Build` and `Choice` derives write it for each node type; the
//! tree's containers and the leaves are written here. A draft copies lines
//! from one store into another through it, and finds every path a store's
//! nodes write.

use fair_base::Name;
use fair_lang_base::{Id, Reported};

use crate::expression::Item;
use crate::lex::Comment;
use crate::member::{Member, Path};
use crate::store::{Store, Stored};
use crate::tree::{
    FailedHead, ForkOver, Forked, Forks, Line, ListOver, Listing, Many, Noted, Origin, Over,
    Trivia, Unread,
};

/// A tree value whose nodes and paths a walk visits, in field order.
pub(crate) trait Walk {
    /// Hands `visit` each node id and each path the value holds.
    fn walk<V: Visit>(&mut self, visit: &mut V);
}

/// What a walk does where it meets a node's id or a path.
pub(crate) trait Visit {
    /// At the id of a node of an arena, in place of the walk going on into it.
    fn node<T: Stored + Walk + Clone>(&mut self, id: &mut Id<T>);

    /// At a path, before the walk goes on to its names.
    fn path(&mut self, path: &mut Path) {
        let _ = path;
    }

    /// At an item of a construction, before the walk goes on to its parts.
    fn item(&mut self, item: &mut Item) {
        let _ = item;
    }
}

/// A visit that copies each node it meets out of `from` into `to`, so the
/// value it walks names the copies.
pub(crate) struct Copying<'s> {
    pub(crate) from: &'s Store,
    pub(crate) to: &'s mut Store,
}

impl Visit for Copying<'_> {
    fn node<T: Stored + Walk + Clone>(&mut self, id: &mut Id<T>) {
        *id = self.to.copy(self.from, *id);
    }
}

/// A visit that hands each path to `each`, as `Draft::qualify` rewrites
/// them. It goes into no node: a walk of every arena reaches each once.
pub(crate) struct Paths<'f>(pub(crate) &'f mut dyn FnMut(&mut Path));

impl Visit for Paths<'_> {
    fn node<T: Stored + Walk + Clone>(&mut self, _: &mut Id<T>) {}

    fn path(&mut self, path: &mut Path) {
        (self.0)(path);
    }
}

/// A visit that hands each item of a construction to `each`.
pub(crate) struct Items<'f>(pub(crate) &'f mut dyn FnMut(&mut Item));

impl Visit for Items<'_> {
    fn node<T: Stored + Walk + Clone>(&mut self, _: &mut Id<T>) {}

    fn item(&mut self, item: &mut Item) {
        (self.0)(item);
    }
}

impl Walk for Item {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        visit.item(self);
        self.0.walk(visit);
    }
}

impl<T: Stored + Walk + Clone> Walk for Id<T> {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        visit.node(self);
    }
}

impl Walk for Path {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        visit.path(self);
        self.head.walk(visit);
        self.rest.walk(visit);
    }
}

impl<T: Walk> Walk for Option<T> {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        if let Some(value) = self {
            value.walk(visit);
        }
    }
}

impl<T: Walk> Walk for Vec<T> {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        for value in self {
            value.walk(visit);
        }
    }
}

impl<T: Walk> Walk for Box<T> {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        T::walk(self, visit);
    }
}

impl<T: Walk> Walk for Many<T> {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        self.iter_mut().for_each(|value| value.walk(visit));
    }
}

impl<T: Walk> Walk for Noted<T> {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        self.is.walk(visit);
    }
}

impl<T: Walk> Walk for Line<T> {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        if let Ok(value) = &mut self.is {
            value.walk(visit);
        }
    }
}

impl<T: Walk, E: Walk> Walk for Result<T, E> {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        match self {
            Ok(value) => value.walk(visit),
            Err(error) => error.walk(visit),
        }
    }
}

impl<A: Walk, B: Walk> Walk for (A, B) {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        self.0.walk(visit);
        self.1.walk(visit);
    }
}

impl Walk for FailedHead {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        self.name.walk(visit);
    }
}

impl<H: Walk, C: Walk> Walk for Over<H, C> {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        self.head.walk(visit);
        self.under.walk(visit);
    }
}

impl<H: Walk, A: Walk, C: Walk> Walk for Forked<H, A, C> {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        match &mut self.0 {
            Forks::Line(head, end) => {
                head.walk(visit);
                end.walk(visit);
            }
            Forks::Under(head, cases) => {
                head.walk(visit);
                cases.walk(visit);
            }
            Forks::Failed(failed, lines) => {
                failed.walk(visit);
                lines.walk(visit);
            }
        }
    }
}

impl<H: Walk, A: Walk, C: Walk, R: Walk> Walk for ForkOver<H, A, C, R> {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        self.head.walk(visit);
        self.under.walk(visit);
    }
}

impl<H: Walk, I: Walk> Walk for Listing<H, I> {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        match self {
            Listing::Items(head, items) => {
                head.walk(visit);
                items.walk(visit);
            }
            Listing::Failed(failed, lines) => {
                failed.walk(visit);
                lines.walk(visit);
            }
        }
    }
}

impl<H: Walk, I: Walk, R: Walk> Walk for ListOver<H, I, R> {
    fn walk<V: Visit>(&mut self, visit: &mut V) {
        self.head.walk(visit);
        self.under.walk(visit);
    }
}

/// Values that hold no node and no path.
macro_rules! leaves {
    ($($leaf:ty),* $(,)?) => {$(
        impl Walk for $leaf {
            fn walk<V: Visit>(&mut self, _: &mut V) {}
        }
    )*};
}

leaves!(
    (),
    Box<str>,
    Name,
    Member,
    Comment,
    Reported,
    Origin,
    Trivia,
    Unread,
    bool,
    u32,
    usize,
    fair_base::Decimal,
    crate::expression::CollectionKind,
    crate::expression::Desc,
    crate::expression::Extreme,
    crate::expression::Quant,
    crate::expression::SimpleQuant,
    crate::forms::Grade,
    crate::forms::Otherwise,
    crate::forms::Pub,
    crate::forms::Stream,
    crate::ops::InfixOp,
    crate::ops::PrefixOp,
    crate::pattern::Etc,
    crate::pattern::PatSign,
    crate::pattern::Truth,
);
