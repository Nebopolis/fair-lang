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
        Tree { store, file }
    }

    /// The node `id` of this file.
    pub(crate) const fn node<T: Stored>(self, id: Id<T>) -> Node<'p, T> {
        Node { tree: self, id }
    }

    /// The part `value` of this file.
    pub(crate) const fn part<T>(self, value: &'p T) -> InStore<'p, T> {
        InStore { tree: self, value }
    }

    /// The nodes `ids` of this file, in order.
    pub(crate) fn each<T: Stored>(self, ids: &'p [Id<T>]) -> Each<'p, T> {
        Each {
            tree: self,
            first: None,
            rest: ids.iter(),
        }
    }

    /// The nodes of `ids` (none when absent), in order.
    pub(crate) fn each_many<T: Stored>(self, ids: Option<&'p Many<Id<T>>>) -> Each<'p, T> {
        match ids {
            Some(ids) => Each {
                tree: self,
                first: Some(ids.first),
                rest: ids.rest.iter(),
            },
            None => self.each(&[]),
        }
    }

    /// The parts `values` of this file, in order.
    pub(crate) fn parts<T>(self, values: &'p [T]) -> InlineParts<'p, T> {
        InlineParts {
            tree: self,
            values: PartsOf::Slice {
                first: None,
                rest: values.iter(),
            },
        }
    }

    /// The parts of `values` (none when absent), in order.
    pub(crate) fn many_parts<T>(self, values: Option<&'p Many<T>>) -> InlineParts<'p, T> {
        match values {
            Some(values) => InlineParts {
                tree: self,
                values: PartsOf::Slice {
                    first: Some(&values.first),
                    rest: values.rest.iter(),
                },
            },
            None => self.parts(&[]),
        }
    }

    /// The unnoted parts of `values` in this file, in order.
    pub(crate) fn noted_parts<T>(self, values: &'p [Noted<T>]) -> InlineParts<'p, T> {
        InlineParts {
            tree: self,
            values: PartsOf::Noted {
                first: None,
                rest: values.iter(),
            },
        }
    }

    /// The lines `lines` of this file, each as what it read or why it did
    /// not, in order.
    pub(crate) fn lines<T>(
        self,
        (first, rest): (Option<&'p Line<T>>, &'p [Line<T>]),
    ) -> ReadLines<'p, T> {
        ReadLines {
            tree: self,
            first,
            rest: rest.iter(),
        }
    }

    /// Where the node `slot` was read, none for a node made without text.
    pub(crate) fn span(self, slot: Slot) -> Option<Span> {
        self.store.origin(slot).span()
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
        *self
    }
}

impl<T: Stored> Copy for Node<'_, T> {}

impl<T: Stored> fmt::Debug for Node<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("Node").field(&self.at()).finish()
    }
}

impl<'p, T: Stored> Node<'p, T> {
    /// The node, by its file and its slot there.
    #[must_use]
    pub fn at(self) -> NodeRef {
        NodeId {
            file: self.tree.file,
            slot: Slot::from(self.id),
        }
    }

    /// The node, by its file and its id in its arena: the position a later
    /// stage keeps.
    #[must_use]
    pub const fn place(self) -> NodeId<Id<T>> {
        NodeId {
            file: self.tree.file,
            slot: self.id,
        }
    }

    /// The bytes it was read from, none where it was made without text.
    #[must_use]
    pub fn span(self) -> Option<Span> {
        self.tree.span(Slot::from(self.id))
    }

    /// The node itself.
    pub(crate) fn get(self) -> &'p T {
        self.tree.store.get(self.id)
    }

    /// The file it reads.
    pub(crate) const fn tree(self) -> Tree<'p> {
        self.tree
    }
}

impl<'p> Node<'p, Name> {
    /// The name written.
    #[must_use]
    pub fn name(self) -> &'p Name {
        self.get()
    }
}

impl<'p> Node<'p, Member> {
    /// The member's name.
    #[must_use]
    pub fn name(self) -> &'p Name {
        self.get().name()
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
        *self
    }
}

impl<T> Copy for InStore<'_, T> {}

impl<T> fmt::Debug for InStore<'_, T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("InStore").field(&self.tree.file).finish()
    }
}

impl<'p, T> InStore<'p, T> {
    /// The part itself.
    pub(crate) const fn value(self) -> &'p T {
        self.value
    }

    /// The file it reads.
    pub(crate) const fn tree(self) -> Tree<'p> {
        self.tree
    }

    /// The store its ids are in.
    pub(crate) const fn store(self) -> &'p Store {
        self.tree.store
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
        Each {
            tree: self.tree,
            first: self.first,
            rest: self.rest.clone(),
        }
    }
}

impl<'p, T: Stored> Iterator for Each<'p, T> {
    type Item = Node<'p, T>;

    fn next(&mut self) -> Option<Node<'p, T>> {
        let id = self.first.take().or_else(|| self.rest.next().copied())?;
        Some(self.tree.node(id))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = usize::from(self.first.is_some()) + self.rest.len();
        (len, Some(len))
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
        match self {
            PartsOf::Slice { first, rest } => PartsOf::Slice {
                first: *first,
                rest: rest.clone(),
            },
            PartsOf::Noted { first, rest } => PartsOf::Noted {
                first: *first,
                rest: rest.clone(),
            },
        }
    }
}

/// The parts of a form held inline, in order.
pub struct InlineParts<'p, T> {
    tree: Tree<'p>,
    values: PartsOf<'p, T>,
}

impl<T> Clone for InlineParts<'_, T> {
    fn clone(&self) -> Self {
        InlineParts {
            tree: self.tree,
            values: self.values.clone(),
        }
    }
}

impl<'p, T> Iterator for InlineParts<'p, T> {
    type Item = InStore<'p, T>;

    fn next(&mut self) -> Option<InStore<'p, T>> {
        let value = match &mut self.values {
            PartsOf::Slice { first, rest } => first.take().or_else(|| rest.next())?,
            PartsOf::Noted { first, rest } => &first.take().or_else(|| rest.next())?.is,
        };
        Some(self.tree.part(value))
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = match &self.values {
            PartsOf::Slice { first, rest } => usize::from(first.is_some()) + rest.len(),
            PartsOf::Noted { first, rest } => usize::from(first.is_some()) + rest.len(),
        };
        (len, Some(len))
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
        ReadLines {
            tree: self.tree,
            first: self.first,
            rest: self.rest.clone(),
        }
    }
}

impl<'p, T> Iterator for ReadLines<'p, T> {
    type Item = Result<InStore<'p, T>, &'p Reported>;

    fn next(&mut self) -> Option<Self::Item> {
        let line = self.first.take().or_else(|| self.rest.next())?;
        Some(match line.is() {
            Ok(value) => Ok(self.tree.part(value)),
            Err(unread) => Err(unread.why()),
        })
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = usize::from(self.first.is_some()) + self.rest.len();
        (len, Some(len))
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
        Steps {
            file: tree.file,
            head,
            tail,
            next: 0,
        }
    }

    /// The file the path is written in.
    #[must_use]
    pub const fn file(&self) -> FileId {
        self.file
    }

    /// The file, head, and tail of this path.
    #[must_use]
    pub fn into_parts(self) -> (FileId, (NodeRef, &'p Name), Vec<(NodeRef, &'p Name)>) {
        (self.file, self.head, self.tail)
    }
}

impl<'p> Iterator for Steps<'p> {
    type Item = (NodeRef, &'p Name);

    fn next(&mut self) -> Option<(NodeRef, &'p Name)> {
        let out = if self.next == 0 {
            self.head
        } else {
            *self.tail.get(self.next - 1)?
        };
        self.next += 1;
        Some(out)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let len = (1 + self.tail.len()).saturating_sub(self.next);
        (len, Some(len))
    }
}

impl ExactSizeIterator for Steps<'_> {}
