//! An edit of a design file as a tree. A draft is made from a file, or
//! from nothing, and is only written: its edits keep every line one the
//! writer writes, and every id one of its own store. A text an edit puts
//! in is read by the rule of the form that stands there, and a line or a
//! node an edit makes is made as nodes.

use fair_base::{FolderPath, Name};
use fair_lang_base::{Diag, Diags, Id, Reported};

use crate::expression::{Expr, ExprKind, ExprRule, ValueExpr, ValueRule, Valued, exprs};
use crate::file::{Language, Pragma, sections};
use crate::forms::{
    AliasDecl, BoundExpr, ComponentChild, ComponentDecl, ComponentLine, ConstDecl, Decl, DeclIs,
    EnumChild, EnumDecl, EnumLine, FieldRule, Marked, Pub, RecordDecl, RecordSlot, SectionDecl,
    SectionHead, SlotLine, Top, TopLine, TypeChild, TypeLine, UseDecl, VariantRule,
};
use crate::made::{MadeLine, copy_into};
use crate::member::{Member, Path};
use crate::outline::values_mut;
use crate::refusal::{Edit, EditRefused, Error};
use crate::shape::Entry;
use crate::store::{NodeRef, Slot, Store};
use crate::tree::{FileTree, Grows, Holds, Line, Listing, Many, Noted, Origin, Over, Trivia};
use crate::walk::{Copying, Paths, Walk};

/// An edit of one design file, written when it is done.
pub struct Draft<'l> {
    language: &'l Language,
    pragma: Result<Pragma, Reported>,
    tree: FileTree<Store, Top>,
}

/// Lines of a file that stand under no other: a run a draft gives.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TopRun {
    /// The line of a node.
    Node(NodeRef),
    /// A section's line and the lines it owns.
    Section(Id<SectionDecl>),
    /// The lines a section owns, after its own.
    Members(Id<SectionDecl>),
    /// Every line but the imports.
    Body,
    /// The imports.
    Imports,
}

/// Where a draft puts lines among those that stand under no other.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PutAt {
    /// After the imports.
    Start,
    /// After the last line.
    End,
    /// After the last line a section owns.
    EndOf(Id<SectionDecl>),
}

/// Where a draft puts a line it makes itself: where a caller may put
/// lines, or before the line of a node, where a section starts.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum DraftPlace {
    /// Where a caller puts lines.
    Put(PutAt),
    /// Before the line of a node.
    Before(NodeRef),
}

/// Lines taken out of one draft to put into another, with the comments
/// before each, and those after the file's last line when they reach it.
/// They hold their nodes in a store of their own, which a put copies into
/// the draft's, so a line moves as it was read, whether it read or not.
#[derive(Clone, Debug)]
pub struct Lines {
    run: Vec<Line<Top>>,
    nodes: Store,
    tail: Vec<Trivia>,
}

impl<'l> Draft<'l> {
    pub(crate) const fn new(
        language: &'l Language,
        pragma: Result<Pragma, Reported>,
        tree: FileTree<Store, Top>,
    ) -> Draft<'l> {
        todo!()
    }

    /// The one text of the file as edited.
    ///
    /// # Errors
    /// The file has no first line that names it, or a line of it does not
    /// read.
    pub fn write(self) -> Result<String, Error> {
        todo!()
    }

    /// Marks the node `node` `pub`, or takes its mark away.
    ///
    /// # Errors
    /// No line of the file or of a component holds the node, or it is
    /// marked so already.
    pub fn mark(&mut self, node: NodeRef, exported: bool) -> Result<(), EditRefused> {
        todo!()
    }

    fn marking(&mut self, node: NodeRef, exported: bool) -> Result<(), Error> {
        todo!()
    }

    /// Adds `member` to the node `node`: a field to a record, before its
    /// `etc`, or a variant to an enum, after its last.
    ///
    /// # Errors
    /// The node is no record or enum, its head did not read, or `member`
    /// does not read as one field or variant.
    pub fn add(&mut self, node: NodeRef, member: &str) -> Result<(), EditRefused> {
        todo!()
    }

    fn adding(&mut self, node: NodeRef, member: &str) -> Result<(), Error> {
        todo!()
    }

    /// Puts `value` in place of the first hole the node `node` binds.
    ///
    /// # Errors
    /// The node binds no hole, or `value` does not read as one value.
    pub fn resolve(&mut self, node: NodeRef, value: &str) -> Result<(), EditRefused> {
        todo!()
    }

    fn resolving(&mut self, node: NodeRef, value: &str) -> Result<(), Error> {
        todo!()
    }

    /// Puts `value` in place of the value the const `node` binds.
    ///
    /// # Errors
    /// The node is no const that binds a value with `=`, its head did not
    /// read, its value is a hole, or `value` does not read as one value.
    pub fn set(&mut self, node: NodeRef, value: &str) -> Result<(), EditRefused> {
        todo!()
    }

    fn setting(&mut self, node: NodeRef, value: &str) -> Result<(), Error> {
        todo!()
    }

    /// Names the name or member written at `name` `to`.
    ///
    /// # Errors
    /// `name` is no name or member written.
    pub fn rename(&mut self, name: NodeRef, to: &Name) -> Result<(), Error> {
        todo!()
    }

    /// Writes the qualified name whose last name is written at `name` as
    /// that name alone, as where a `use` line brings it or its own folder
    /// declares it. A bare name stays as it is.
    ///
    /// # Errors
    /// `name` is the last name of no qualified name the file writes.
    pub fn unqualify(&mut self, name: NodeRef) -> Result<(), Error> {
        todo!()
    }

    /// Puts `value` in place of the expression that is the name written at
    /// `name`, as a resolve of the const it names.
    ///
    /// # Errors
    /// `name` is no name that stands as an expression, or `value` does not
    /// read as one expression.
    pub fn inline(&mut self, name: NodeRef, value: &str) -> Result<(), EditRefused> {
        todo!()
    }

    fn inlining(&mut self, name: NodeRef, value: &str) -> Result<(), Error> {
        todo!()
    }

    /// The lines of `run`, which stay in the file.
    ///
    /// # Errors
    /// The file holds no line `run` names.
    pub fn lines(&self, run: TopRun) -> Result<Lines, Error> {
        todo!()
    }

    /// Takes the lines of `run` out of the file. A run that reaches the
    /// file's last line takes the comments after it too.
    ///
    /// # Errors
    /// The file holds no line `run` names.
    pub fn take(&mut self, run: TopRun) -> Result<Lines, Error> {
        todo!()
    }

    /// Puts `lines` at `place`. An import the file has already is not put
    /// twice. At the end, the comments after their last line follow the
    /// file's own.
    ///
    /// # Errors
    /// The file holds no line `place` names.
    pub fn put(&mut self, place: PutAt, lines: &Lines) -> Result<(), Error> {
        todo!()
    }

    /// Imports `name` from the folder `folder`, or the whole folder where
    /// `name` is none, into a `use` of it the file has, or else a new one,
    /// made as nodes. A name of the top folder is seen from every file, so
    /// it needs none.
    pub fn import(&mut self, folder: &FolderPath, name: Option<&Name>) {
        todo!()
    }

    /// Adds the made line `made` after the file's last line, copying its nodes
    /// into the file's store. A `use` line is added as [`Draft::import`] adds
    /// one.
    pub fn append(&mut self, made: &MadeLine) {
        todo!()
    }

    /// Starts the section `name` at the line of the node `node`.
    ///
    /// # Errors
    /// No line of the file is the node's.
    pub fn section(&mut self, node: NodeRef, name: &Name) -> Result<(), Error> {
        todo!()
    }

    /// The imports of the file, in order.
    fn imports(&self) -> Vec<Id<UseDecl>> {
        todo!()
    }

    /// The slot of `node`, a node of this draft's file.
    fn own(&self, node: NodeRef) -> Result<Slot, Error> {
        todo!()
    }

    /// Takes `name` out of each import that brings it by name, and an
    /// import left with no name.
    pub fn unuse(&mut self, name: &Name) {
        todo!()
    }

    /// The export mark of the node `node`: on its own line, under a component,
    /// or as an inherent op under a record, enum, or type alias.
    fn vis(&mut self, node: Slot) -> Option<&mut Option<Pub>> {
        todo!()
    }

    /// The export mark of an inherent op `node` declared under a top-level
    /// `record`, `enum`, or `type`.
    fn method_vis(&mut self, node: Slot) -> Option<&mut Option<Pub>> {
        todo!()
    }

    /// Where each line of `run` stands among the lines under no other.
    fn run(&self, run: TopRun) -> Result<Vec<usize>, Error> {
        todo!()
    }

    /// Where the line of the section `id` stands, and where the lines it
    /// owns end.
    fn section_lines(&self, id: Id<SectionDecl>) -> Option<(usize, usize)> {
        todo!()
    }

    /// Where `place` stands among the lines under no other.
    fn place(&self, place: DraftPlace) -> Result<usize, Error> {
        todo!()
    }

    /// Reads `text` as lines of the rule `F` into a store of its own, so a
    /// text that does not read leaves the file's store as it was, and
    /// copies them into the file's.
    fn read<F: Entry<Store = Store>>(&mut self, text: &str) -> Result<Vec<Line<F::Out>>, Error>
    where
        F::Out: fair_lang_base::Diagnosed + Walk + Clone,
    {
        todo!()
    }

    /// Reads `text` as one line of the rule `F`.
    fn one_line<F: Entry<Store = Store>>(&mut self, text: &str) -> Result<Line<F::Out>, Error>
    where
        F::Out: fair_lang_base::Diagnosed + Walk + Clone,
    {
        todo!()
    }

    /// Reads `text` as one line of the rule `F`, with no comment.
    fn one<F: Entry<Store = Store>>(&mut self, text: &str) -> Result<F::Out, Error>
    where
        F::Out: fair_lang_base::Diagnosed + Walk + Clone,
    {
        todo!()
    }
}

/// `line`, whose nodes are in `from`, with each copied into `to`.
fn copied<T: Walk + Clone>(line: &Line<T>, from: &Store, to: &mut Store) -> Line<T> {
    todo!()
}

/// Whether the import `old`, in `store`, brings all that `new`, in `at`,
/// does: the same folder or module, and each name `new` brings.
fn brings(store: &Store, old: Id<UseDecl>, at: &Store, new: &UseDecl) -> bool {
    todo!()
}

/// The node `line` is the line of.
fn slot(line: &Line<Top>) -> Option<Slot> {
    todo!()
}

fn is_import(line: &Line<Top>) -> bool {
    todo!()
}

/// Whether `line` under a component is the line of the node `node`.
fn owns(line: &Line<ComponentChild>, node: Slot) -> bool {
    todo!()
}

/// Whether `line` under a record or type alias is the inherent op `node`.
fn owns_type_method(line: &Line<TypeChild>, node: Slot) -> bool {
    todo!()
}

/// Whether `line` under an enum is the inherent op `node`.
fn owns_enum_method(line: &Line<EnumChild>, node: Slot) -> bool {
    todo!()
}
