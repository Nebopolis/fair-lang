//! What a file reads into: its lines, each with the lines under it, and
//! the arenas of the nodes its lines name by id. Which nodes a language
//! has is its own list. This module holds them. Only the reader and a
//! [`Draft`](crate::Draft) make or change a tree.

use fair_base::Name;
use fair_lang_base::{Arena, Diagnosed, FileId, Id, Leaf, Reported, Span};

use crate::lex::Comment;

/// Where a node or a line came from.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub enum Origin {
    /// Read from these bytes of its file.
    Read(Span),
    /// Made without text, so no bytes are its own.
    Made,
}

impl Origin {
    /// The bytes it was read from, where it was read.
    #[must_use]
    pub const fn span(self) -> Option<Span> {
        match self {
            Origin::Read(at) => Some(at),
            Origin::Made => None,
        }
    }
}

/// Nodes of one type, each with where it came from. A node no line reaches
/// may stay here, so a stage finds its nodes from the lines.
#[derive(Clone, Debug, Diagnosed)]
pub struct Nodes<T> {
    items: Arena<T>,
    origins: Vec<Origin>,
}

impl<T> Nodes<T> {
    /// No node yet.
    pub(crate) const fn new() -> Nodes<T> {
        Nodes {
            items: Arena::new(),
            origins: Vec::new(),
        }
    }

    /// Takes `node`, which came from `at`, and gives the id that reads it.
    pub(crate) fn alloc(&mut self, node: T, at: Origin) -> Id<T> {
        self.origins.push(at);
        self.items.alloc(node)
    }

    /// The node `id` names, to change it in place.
    pub(crate) fn get_mut(&mut self, id: Id<T>) -> &mut T {
        self.items.get_mut(id)
    }

    /// The node `id` names.
    ///
    /// # Panics
    /// `id` came from the nodes of another tree that held more than this one.
    #[must_use]
    pub(crate) fn get(&self, id: Id<T>) -> &T {
        self.items.get(id)
    }

    /// Where the node `id` names came from.
    ///
    /// # Panics
    /// `id` came from the nodes of another tree that held more than this one.
    #[must_use]
    pub(crate) fn origin(&self, id: Id<T>) -> Origin {
        self.origins[id.index()]
    }

    /// Puts `node` in the place of the node `id` names and gives the node
    /// that was there. The id stays, and the node is one made without text.
    pub(crate) fn replace(&mut self, id: Id<T>, node: T) -> T {
        self.origins[id.index()] = Origin::Made;
        std::mem::replace(self.items.get_mut(id), node)
    }

    /// The id of each node, in the order they were taken.
    pub(crate) fn ids(&self) -> impl Iterator<Item = Id<T>> + use<T> {
        self.items.ids()
    }

    /// Each node with its id, in the order they were taken.
    pub(crate) fn iter(&self) -> impl Iterator<Item = (Id<T>, &T)> {
        self.items.ids().map(|id| (id, self.items.get(id)))
    }
}

impl<T> Default for Nodes<T> {
    fn default() -> Nodes<T> {
        Nodes::new()
    }
}

/// A store of nodes that has an arena for nodes of type `T`. The grammar
/// framework is generic over it; a caller reads a node with `Store::get`.
pub(crate) trait Holds<T> {
    /// The nodes of type `T`.
    fn nodes(&self) -> &Nodes<T>;
}

/// A store the reader adds nodes of type `T` to. A grammar that keeps a
/// `T` as a node reads only into a store that grows them.
pub(crate) trait Grows<T>: Holds<T> {
    /// The nodes of type `T`, to add or replace one.
    fn nodes_mut(&mut self) -> &mut Nodes<T>;
}

/// A node by the file it is in and its place in that file, which `K`
/// states: a slot of the store, a spot of the outline, or a typed id.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct NodeId<K> {
    /// The file the node was read from.
    pub file: FileId,
    /// The node's arena and its id there.
    pub slot: K,
}

/// One or more of a thing, in order. Every value of it is one a grammar
/// writes: there is no empty one.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Many<T> {
    /// The first.
    pub(crate) first: T,
    /// Those after it.
    pub(crate) rest: Vec<T>,
}

impl<T> Many<T> {
    /// `items` as one or more, or `None` where there is none.
    #[must_use]
    pub(crate) fn from_vec(items: Vec<T>) -> Option<Many<T>> {
        let mut items = items.into_iter();
        let first = items.next()?;
        Some(Many {
            first,
            rest: items.collect(),
        })
    }

    /// Each one, in order.
    pub(crate) fn iter(&self) -> impl Iterator<Item = &T> {
        std::iter::once(&self.first).chain(&self.rest)
    }

    /// Each one, in order, to change in place.
    pub(crate) fn iter_mut(&mut self) -> impl Iterator<Item = &mut T> {
        std::iter::once(&mut self.first).chain(&mut self.rest)
    }

    /// Each one as `with` makes of it, in order.
    #[must_use]
    pub(crate) fn map<U>(self, mut with: impl FnMut(T) -> U) -> Many<U> {
        Many {
            first: with(self.first),
            rest: self.rest.into_iter().map(with).collect(),
        }
    }

    /// All of them, in order.
    #[must_use]
    pub(crate) fn into_vec(self) -> Vec<T> {
        let mut all = self.rest;
        all.insert(0, self.first);
        all
    }
}

/// A head that did not read: its error, and the name the line declares
/// where the name was read before the error, so a use of the name still
/// finds its declaration.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct FailedHead {
    /// Why the head did not read.
    pub(crate) why: Reported,
    /// The name the head declares, where it was read.
    pub(crate) name: Option<Id<Name>>,
}

/// A head that is a whole line, with the lines under it. The head is its
/// value, or what is left of one that did not read.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Over<H, C> {
    /// The head.
    pub(crate) head: Result<H, FailedHead>,
    /// The lines under it.
    pub(crate) under: Vec<Line<C>>,
}

/// What a forked head is: one of the two, never both and never neither.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum Forks<H, A, C> {
    /// The head and its end, on one line with no case line under it.
    Line(H, A),
    /// The head and the case lines under it.
    Under(H, Many<Line<C>>),
    /// A head that did not read, and the lines that stand where its case
    /// lines would.
    Failed(FailedHead, Vec<Line<C>>),
}

impl<H, A, C> Forks<H, Option<A>, C> {
    /// Whether the head holds anything after its own words: an end on its
    /// line, or case lines.
    pub(crate) const fn is_defined(&self) -> bool {
        match self {
            Forks::Line(_, None) => false,
            Forks::Line(_, Some(_)) | Forks::Under(..) | Forks::Failed(..) => true,
        }
    }
}

/// A head that ends on its line or goes on in the lines under it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Forked<H, A, C>(pub(crate) Forks<H, A, C>);

impl<H, A, C> Forked<H, A, C> {
    /// The head, or what is left of one that did not read.
    ///
    /// # Errors
    /// The head did not read.
    pub(crate) const fn head(&self) -> Result<&H, &FailedHead> {
        match &self.0 {
            Forks::Line(head, _) | Forks::Under(head, _) => Ok(head),
            Forks::Failed(failed, _) => Err(failed),
        }
    }

    /// The case lines, or the lines that stand where they would under a
    /// head that did not read, as an optional first line and the rest.
    pub(crate) fn cases_parts(&self) -> (Option<&Line<C>>, &[Line<C>]) {
        match &self.0 {
            Forks::Line(..) => (None, &[]),
            Forks::Under(_, cases) => (Some(&cases.first), &cases.rest),
            Forks::Failed(_, lines) => (None, lines),
        }
    }

    /// The case lines, or the lines that stand where they would under a
    /// head that did not read. A head that ends on its line has none.
    pub(crate) fn cases(&self) -> impl Iterator<Item = &Line<C>> + '_ {
        let (first, rest) = self.cases_parts();
        first.into_iter().chain(rest.iter())
    }
}

/// A forked head with the lines that follow its case lines.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct ForkOver<H, A, C, R> {
    /// The head, with its end or its case lines.
    pub(crate) head: Forked<H, A, C>,
    /// The lines under it after the case lines.
    pub(crate) under: Vec<Line<R>>,
}

/// A head with its row of items, as one list whichever way the items are
/// laid out: on the head's line, or each on a line under it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum Listing<H, I> {
    /// The head and its items. An item holds the comments its line has
    /// where it stands on a line of its own.
    Items(H, Many<Line<I>>),
    /// A head that did not read, and the lines that stand where its items
    /// would.
    Failed(FailedHead, Vec<Line<I>>),
}

impl<H, I> Listing<H, I> {
    /// The head, or what is left of one that did not read.
    ///
    /// # Errors
    /// The head did not read.
    pub(crate) const fn head(&self) -> Result<&H, &FailedHead> {
        match self {
            Listing::Items(head, _) => Ok(head),
            Listing::Failed(failed, _) => Err(failed),
        }
    }

    /// The lines of the items, in order.
    pub(crate) fn lines(&self) -> impl Iterator<Item = &Line<I>> + '_ {
        let (first, rest) = match self {
            Listing::Items(_, items) => (Some(&items.first), items.rest.as_slice()),
            Listing::Failed(_, lines) => (None, lines.as_slice()),
        };
        first.into_iter().chain(rest.iter())
    }
}

/// A head and its row of items, with the lines under it that follow them.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct ListOver<H, I, R> {
    /// The head with its items.
    pub(crate) head: Listing<H, I>,
    /// The lines under it after the items.
    pub(crate) under: Vec<Line<R>>,
}

/// An item of a list between brackets, with the comments it holds: those
/// on lines of their own before it, and the one that ends its line.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Noted<T> {
    /// The comments on lines of their own before the item.
    pub(crate) before: Vec<Comment>,
    /// The item.
    pub(crate) is: T,
    /// The comment that ends the item's line.
    pub(crate) comment: Option<Comment>,
}

impl<T> Noted<T> {
    /// The item `is` with no comment.
    #[must_use]
    pub(crate) const fn bare(is: T) -> Noted<T> {
        Noted {
            before: Vec::new(),
            is,
            comment: None,
        }
    }
}

/// A list of noted items read as the items alone, for a reader that takes
/// no account of comments.
pub(crate) trait Unnoted {
    /// An item of the list.
    type Item;

    /// Each item without its comments, in order.
    fn unnoted(&self) -> impl Iterator<Item = &Self::Item>;
}

impl<T> Unnoted for [Noted<T>] {
    type Item = T;

    fn unnoted(&self) -> impl Iterator<Item = &T> {
        self.iter().map(|noted| &noted.is)
    }
}

impl<T> Unnoted for Many<Noted<T>> {
    type Item = T;

    fn unnoted(&self) -> impl Iterator<Item = &T> {
        self.iter().map(|noted| &noted.is)
    }
}

impl<L: Unnoted> Unnoted for Option<L> {
    type Item = L::Item;

    fn unnoted(&self) -> impl Iterator<Item = &L::Item> {
        self.iter().flat_map(L::unnoted)
    }
}

/// Lines read as the values of those that read, for a reader that takes
/// no account of a line no form read.
pub(crate) trait ThatRead<'a, T: 'a>: IntoIterator<Item = &'a Line<T>> + Sized {
    /// What each line that read is, in order.
    fn that_read(self) -> impl Iterator<Item = &'a T> {
        self.into_iter().filter_map(|line| line.is().ok())
    }
}

impl<'a, T: 'a, I: IntoIterator<Item = &'a Line<T>>> ThatRead<'a, T> for I {}

/// What stands on a line of its own before a line that is read.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) enum Trivia {
    /// One or more lines of nothing, which are written as one.
    Blank,
    /// A line that is a comment and no more.
    Comment(Comment),
}

/// A line no form read. It keeps its place in the tree and stands for the
/// lines under it too: what form they would be is not known, so they are
/// not read, and the one fault is one error.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Unread {
    why: Reported,
}

impl Unread {
    pub(crate) const fn new(why: Reported) -> Unread {
        Unread { why }
    }

    /// Why no form read the line.
    #[must_use]
    pub(crate) const fn why(&self) -> &Reported {
        &self.why
    }
}

/// One line of a file with what it read as, the comments and blank lines
/// before it, and the comment that ends it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Line<T> {
    pub(crate) before: Vec<Trivia>,
    pub(crate) is: Result<T, Unread>,
    pub(crate) comment: Option<Comment>,
    pub(crate) at: Origin,
}

impl<T> Line<T> {
    /// The line that is `is`, read from `at` with nothing before it and no
    /// comment after it.
    pub(crate) const fn read(is: T, at: Origin) -> Line<T> {
        Line {
            before: Vec::new(),
            is: Ok(is),
            comment: None,
            at,
        }
    }

    /// The comments and blank lines before it.
    #[must_use]
    pub(crate) fn before(&self) -> &[Trivia] {
        &self.before
    }

    /// What the line read as.
    ///
    /// # Errors
    /// No form read the line.
    pub(crate) const fn is(&self) -> Result<&T, &Unread> {
        self.is.as_ref()
    }

    /// What the line read as, where it read, nothing stands before it and
    /// no comment ends it: a line that is its value and no more.
    pub(crate) fn alone(&self) -> Option<&T> {
        let bare = self.before.is_empty() && self.comment.is_none();
        self.is.as_ref().ok().filter(|_| bare)
    }

    /// The comment that ends the line.
    #[must_use]
    pub(crate) const fn comment(&self) -> Option<&Comment> {
        self.comment.as_ref()
    }

    /// Where the line came from: its bytes without its line end, where it
    /// was read.
    #[must_use]
    pub(crate) const fn origin(&self) -> Origin {
        self.at
    }
}

/// One file as a tree: its lines of type `T`, and the store `S` of the
/// nodes they name.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct FileTree<S, T> {
    pub(crate) file: FileId,
    pub(crate) store: S,
    pub(crate) lines: Vec<Line<T>>,
    pub(crate) tail: Vec<Trivia>,
}

impl<S, T> FileTree<S, T> {
    /// The file the tree is of.
    #[must_use]
    pub(crate) const fn file(&self) -> FileId {
        self.file
    }

    /// The nodes the lines name.
    #[must_use]
    pub(crate) const fn store(&self) -> &S {
        &self.store
    }

    /// The lines that are under no other line, in order.
    #[must_use]
    pub(crate) fn lines(&self) -> &[Line<T>] {
        &self.lines
    }

    /// The comments and blank lines after the last line.
    #[must_use]
    pub(crate) fn tail(&self) -> &[Trivia] {
        &self.tail
    }
}
