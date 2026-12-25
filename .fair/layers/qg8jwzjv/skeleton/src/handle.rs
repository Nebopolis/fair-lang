//! The handles another crate reads a file's forms through: a node of an
//! arena, a part held inline, and the lists of each. A handle is borrowed
//! from the file it reads, its fields are private, and its only
//! operations are its owner's folds and facts and its position.

use std::fmt;

use fair_base::Name;
use fair_lang_base::{FileId, Id, Reported, Span};

use crate::member::Member;
use crate::store::{NodeRef, Slot, Store, Stored};
use crate::tree::{Line, Many, NodeId, Noted};

/// The file a handle reads: its store and its id.
#[derive(Clone, Copy)]
pub(crate) struct Tree<'p> {
    pub(crate) store: &'p Store,
    pub(crate) file: FileId,
}

impl<'p> Tree<'p> {
    pub(crate) const fn new(store: &'p Store, file: FileId) -> Tree<'p> {
        todo!()
    }

    /// The node `id` of this file.
    pub(crate) const fn node<T: Stored>(self, id: Id<T>) -> Node<'p, T> {
        todo!()
    }

    /// The part `value` of this file.
    pub(crate) const fn part<T>(self, value: &'p T) -> InStore<'p, T> {
        todo!()
    }

    /// The nodes `ids` of this file, in order.
    pub(crate) fn each<T: Stored>(self, ids: &'p [Id<T>]) -> Each<'p, T> {
        todo!()
    }

    /// The nodes of `ids` (none when absent), in order.
    pub(crate) fn each_many<T: Stored>(self, ids: Option<&'p Many<Id<T>>>) -> Each<'p, T> {
        todo!()
    }

    /// The parts `values` of this file, in order.
    pub(crate) fn parts<T>(self, values: &'p [T]) -> InlineParts<'p, T> {
        todo!()
    }

    /// The parts of `values` (none when absent), in order.
    pub(crate) fn many_parts<T>(self, values: Option<&'p Many<T>>) -> InlineParts<'p, T> {
        todo!()
    }

    /// The unnoted parts of `values` in this file, in order.
    pub(crate) fn noted_parts<T>(self, values: &'p [Noted<T>]) -> InlineParts<'p, T> {
        todo!()
    }

    /// The lines `lines` of this file, each as what it read or why it did
    /// not, in order.
    pub(crate) fn lines<T>(
        self,
        (first, rest): (Option<&'p Line<T>>, &'p [Line<T>]),
    ) -> ReadLines<'p, T> {
        todo!()
    }

    /// Where the node `slot` was read, none for a node made without text.
    pub(crate) fn span(self, slot: Slot) -> Option<Span> {
        todo!()
    }
}

/// A node of a file's arena of `T`: an expression, a pattern, a name or a
/// member written, or a declaration. It reads only through its owner's
/// folds and facts, and gives its position.
pub struct Node<'p, T: Stored> {
    tree: Tree<'p>,
    id: Id<T>,
}

impl<T: Stored> Clone for Node<'_, T> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<T: Stored> Copy for Node<'_, T> {}

impl<T: Stored> fmt::Debug for Node<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl<'p, T: Stored> Node<'p, T> {
    /// The node, by its file and its slot there.
    #[must_use]
    pub fn at(self) -> NodeRef {
        todo!()
    }

    /// The node, by its file and its id in its arena: the position a later
    /// stage keeps.
    #[must_use]
    pub const fn place(self) -> NodeId<Id<T>> {
        todo!()
    }

    /// The bytes it was read from, none where it was made without text.
    #[must_use]
    pub fn span(self) -> Option<Span> {
        todo!()
    }

    /// The node itself.
    pub(crate) fn get(self) -> &'p T {
        todo!()
    }

    /// The file it reads.
    pub(crate) const fn tree(self) -> Tree<'p> {
        todo!()
    }
}

impl<'p> Node<'p, Name> {
    /// The name written.
    #[must_use]
    pub fn name(self) -> &'p Name {
        todo!()
    }
}

impl<'p> Node<'p, Member> {
    /// The member's name.
    #[must_use]
    pub fn name(self) -> &'p Name {
        todo!()
    }
}

/// A part of a form held inline, with the file whose nodes its ids name:
/// a head, a path, a prose, a case, and the other parts no arena holds.
pub struct InStore<'p, T> {
    tree: Tree<'p>,
    value: &'p T,
}

impl<T> Clone for InStore<'_, T> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<T> Copy for InStore<'_, T> {}

impl<T> fmt::Debug for InStore<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl<'p, T> InStore<'p, T> {
    /// The part itself.
    pub(crate) const fn value(self) -> &'p T {
        todo!()
    }

    /// The file it reads.
    pub(crate) const fn tree(self) -> Tree<'p> {
        todo!()
    }

    /// The store its ids are in.
    pub(crate) const fn store(self) -> &'p Store {
        todo!()
    }
}

/// Nodes of one arena, in order.
pub struct Each<'p, T: Stored> {
    tree: Tree<'p>,
    first: Option<Id<T>>,
    rest: std::slice::Iter<'p, Id<T>>,
}

impl<T: Stored> Clone for Each<'_, T> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<'p, T: Stored> Iterator for Each<'p, T> {
    type Item = Node<'p, T>;

    fn next(&mut self) -> Option<Node<'p, T>> {
        todo!()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        todo!()
    }
}

impl<T: Stored> ExactSizeIterator for Each<'_, T> {}

enum PartsOf<'p, T> {
    Slice {
        first: Option<&'p T>,
        rest: std::slice::Iter<'p, T>,
    },
    Noted {
        first: Option<&'p Noted<T>>,
        rest: std::slice::Iter<'p, Noted<T>>,
    },
}

impl<T> Clone for PartsOf<'_, T> {
    fn clone(&self) -> Self {
        todo!()
    }
}

/// The parts of a form held inline, in order.
pub struct InlineParts<'p, T> {
    tree: Tree<'p>,
    values: PartsOf<'p, T>,
}

impl<T> Clone for InlineParts<'_, T> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<'p, T> Iterator for InlineParts<'p, T> {
    type Item = InStore<'p, T>;

    fn next(&mut self) -> Option<InStore<'p, T>> {
        todo!()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        todo!()
    }
}

impl<T> ExactSizeIterator for InlineParts<'_, T> {}

/// Lines of one form, in order: each the part it read as, or the error of
/// a line no form read.
pub struct ReadLines<'p, T> {
    tree: Tree<'p>,
    first: Option<&'p Line<T>>,
    rest: std::slice::Iter<'p, Line<T>>,
}

impl<T> Clone for ReadLines<'_, T> {
    fn clone(&self) -> Self {
        todo!()
    }
}

impl<'p, T> Iterator for ReadLines<'p, T> {
    type Item = Result<InStore<'p, T>, &'p Reported>;

    fn next(&mut self) -> Option<Self::Item> {
        todo!()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        todo!()
    }
}

impl<T> ExactSizeIterator for ReadLines<'_, T> {}

/// The names of a path in turn, each with its node: a path written, or an
/// expression that is a name with members read of it. It is never empty.
#[derive(Clone)]
pub struct Steps<'p> {
    file: FileId,
    head: (NodeRef, &'p Name),
    tail: Vec<(NodeRef, &'p Name)>,
    next: usize,
}

impl<'p> Steps<'p> {
    pub(crate) const fn of(
        tree: Tree<'p>,
        head: (NodeRef, &'p Name),
        tail: Vec<(NodeRef, &'p Name)>,
    ) -> Steps<'p> {
        todo!()
    }

    /// The file the path is written in.
    #[must_use]
    pub const fn file(&self) -> FileId {
        todo!()
    }

    /// The file, head, and tail of this path.
    #[must_use]
    pub fn into_parts(self) -> (FileId, (NodeRef, &'p Name), Vec<(NodeRef, &'p Name)>) {
        todo!()
    }
}

impl<'p> Iterator for Steps<'p> {
    type Item = (NodeRef, &'p Name);

    fn next(&mut self) -> Option<(NodeRef, &'p Name)> {
        todo!()
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        todo!()
    }
}

impl ExactSizeIterator for Steps<'_> {}
