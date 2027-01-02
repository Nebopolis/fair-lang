//! An edit of a design file as a tree. A draft is made from a file, or
//! from nothing, and is only written: its edits keep every line one the
//! writer writes, and every id one of its own store. A text an edit puts
//! in is read by the rule of the form that stands there, and a line or a
//! node an edit makes is made as nodes.

use std::collections::BTreeSet;

use fair_base::{FolderPath, Name};
use fair_lang_base::{Diag, Diags, Id, Reported, Span};

use crate::expression::{
    Bounding, Expr, ExprKind, ExprRule, Given, Item, ItemIs, ValueExpr, ValueRule, Valued,
};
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
use crate::walk::{Copying, Items, Paths, Walk};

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

/// What one `use` line brings into its file.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Brings {
    /// The folder or module it names.
    pub from: FolderPath,
    /// The names it brings of that, or none where it brings the folder or module itself by its last name.
    pub names: Option<Vec<Name>>,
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
        Draft {
            language,
            pragma,
            tree,
        }
    }

    /// The one text of the file as edited.
    ///
    /// # Errors
    /// The file has no first line that names it, or a line of it does not
    /// read.
    pub fn write(self) -> Result<String, Error> {
        self.language.write_whole(&self.pragma, &self.tree)
    }

    /// Marks the node `node` `pub`, or takes its mark away.
    ///
    /// # Errors
    /// No line of the file or of a component holds the node, or it is
    /// marked so already.
    pub fn mark(&mut self, node: NodeRef, exported: bool) -> Result<(), EditRefused> {
        (self.marking(node, exported)).map_err(|why| Edit::marked(exported).refused(why))
    }

    fn marking(&mut self, node: NodeRef, exported: bool) -> Result<(), Error> {
        let node = self.own(node)?;
        let vis = self.vis(node).ok_or(Error::MISSING)?;
        if vis.is_some() == exported {
            return Err(Error::UNCHANGED);
        }
        *vis = exported.then_some(Pub::Pub);
        Ok(())
    }

    /// Adds `member` to the node `node`: a field to a record, before its
    /// `etc`, or a variant to an enum, after its last.
    ///
    /// # Errors
    /// The node is no record or enum, its head did not read, or `member`
    /// does not read as one field or variant.
    pub fn add(&mut self, node: NodeRef, member: &str) -> Result<(), EditRefused> {
        (self.adding(node, member)).map_err(|why| Edit::add(member).refused(why))
    }

    fn adding(&mut self, node: NodeRef, member: &str) -> Result<(), Error> {
        let slot = self.own(node)?;
        if let Some(id) = slot.of::<RecordDecl>() {
            if Holds::<RecordDecl>::nodes(&self.tree.store)
                .get(id)
                .head
                .is_err()
            {
                return Err(Error::HEAD_UNREAD);
            }
            let field = self.one::<FieldRule>(member)?;
            let record = Grows::<RecordDecl>::nodes_mut(&mut self.tree.store).get_mut(id);
            let head = record.head.as_mut().map_err(|_| Error::HEAD_UNREAD)?;
            head.slots
                .slots
                .push(Noted::bare(RecordSlot(SlotLine::Field(field))));
        } else {
            let id = slot.of::<EnumDecl>().ok_or(Error::FORM)?;
            if !matches!(
                Holds::<EnumDecl>::nodes(&self.tree.store).get(id).head,
                Listing::Items(_, _)
            ) {
                return Err(Error::HEAD_UNREAD);
            }
            let variant = self.one_line::<VariantRule>(member)?;
            let variants = Grows::<EnumDecl>::nodes_mut(&mut self.tree.store).get_mut(id);
            let Listing::Items(_, items) = &mut variants.head else {
                return Err(Error::HEAD_UNREAD);
            };
            items.rest.push(variant);
        }
        Ok(())
    }

    /// Puts `value` in place of the first hole the node `node` binds.
    ///
    /// # Errors
    /// The node binds no hole, or `value` does not read as one value.
    pub fn resolve(&mut self, node: NodeRef, value: &str) -> Result<(), EditRefused> {
        (self.resolving(node, value)).map_err(|why| Edit::resolve(value).refused(why))
    }

    fn resolving(&mut self, node: NodeRef, value: &str) -> Result<(), Error> {
        let node = self.own(node)?;
        let has_hole = (values_mut(&mut self.tree.store, node).into_iter())
            .any(|bound| matches!(bound, ValueExpr(Valued::Hole(_))));
        if !has_hole {
            return Err(Error::NO_HOLE);
        }
        let value = self.one::<ValueRule>(value)?;
        let holes = values_mut(&mut self.tree.store, node);
        let hole = (holes.into_iter())
            .find(|bound| matches!(bound, ValueExpr(Valued::Hole(_))))
            .ok_or(Error::NO_HOLE)?;
        *hole = value;
        Ok(())
    }

    /// Makes `value` the `interim` of the first hole the node `node` binds and
    /// takes that of each other one, so a check says whether that hole takes it.
    /// Gives where the hole names its values and the word written before them,
    /// or none, the draft unchanged, where it names none.
    ///
    /// # Errors
    /// The node binds no hole, or `value` does not read as one value.
    pub fn try_value(
        &mut self,
        node: NodeRef,
        value: &str,
    ) -> Result<Option<(&'static str, Span)>, EditRefused> {
        (self.trying(node, value)).map_err(|why| Edit::resolve(value).refused(why))
    }

    fn trying(
        &mut self,
        node: NodeRef,
        value: &str,
    ) -> Result<Option<(&'static str, Span)>, Error> {
        let node = self.own(node)?;
        let first =
            (values_mut(&mut self.tree.store, node).into_iter()).find_map(|bound| match &bound.0 {
                Valued::Hole(hole) => Some(hole.bound.clone()),
                Valued::Expr(_) => None,
            });
        let Some(bound) = first.ok_or(Error::NO_HOLE)? else {
            return Ok(None);
        };
        let (word, id) = match bound.0 {
            Bounding::In(among) => ("", among.0),
            Bounding::Where(pred) => ("where ", pred.0),
        };
        let Some(at) = self.tree.store.origin(Slot::from(id)).span() else {
            return Ok(None);
        };
        let interim = match self.one::<ValueRule>(value)?.0 {
            Valued::Expr(interim) => Some(interim),
            Valued::Hole(_) => None,
        };
        let mut holes =
            (values_mut(&mut self.tree.store, node).into_iter()).filter_map(
                |bound| match &mut bound.0 {
                    Valued::Hole(hole) => Some(hole),
                    Valued::Expr(_) => None,
                },
            );
        if let Some(hole) = holes.next() {
            hole.interim = interim;
        }
        holes.for_each(|hole| hole.interim = None);
        Ok(Some((word, at)))
    }

    /// Puts `value` in place of the value the const `node` binds, or of the
    /// hole it binds.
    ///
    /// # Errors
    /// The node is no const that binds a value or a hole with `=`, its head did
    /// not read, or `value` does not read as one value.
    pub fn set(&mut self, node: NodeRef, value: &str) -> Result<(), EditRefused> {
        (self.setting(node, value)).map_err(|why| Edit::set(value).refused(why))
    }

    fn setting(&mut self, node: NodeRef, value: &str) -> Result<(), Error> {
        let id = self.own(node)?.of::<ConstDecl>().ok_or(Error::FORM)?;
        match &Holds::<ConstDecl>::nodes(&self.tree.store)
            .get(id)
            .head
            .as_ref()
            .map_err(|_| Error::HEAD_UNREAD)?
            .is
            .0
        {
            BoundExpr::Is(_) => {}
            BoundExpr::Free(_) => return Err(Error::FORM),
        }
        let value = self.one::<ValueRule>(value)?;
        let node = Grows::<ConstDecl>::nodes_mut(&mut self.tree.store).get_mut(id);
        let head = node.head.as_mut().map_err(|_| Error::HEAD_UNREAD)?;
        match &mut head.is.0 {
            BoundExpr::Is(bound) => {
                *bound = value;
                Ok(())
            }
            BoundExpr::Free(_) => Err(Error::FORM),
        }
    }

    /// Names the name or member written at `name` `to`.
    ///
    /// # Errors
    /// `name` is no name or member written.
    pub fn rename(&mut self, name: NodeRef, to: &Name) -> Result<(), Error> {
        let name = self.own(name)?;
        let store = &mut self.tree.store;
        if let Some(id) = name.of::<Name>() {
            Grows::<Name>::nodes_mut(store).replace(id, to.clone());
        } else {
            let id = name.of::<Member>().ok_or(Error::FORM)?;
            Grows::<Member>::nodes_mut(store).replace(id, Member::new(to.clone()));
        }
        Ok(())
    }

    /// Each path the file writes outside its `use` lines, as the nodes of its names in turn: a name
    /// with the members read of it, the longest one where one starts another. A name that is no path
    /// stands alone, and the name of a field that is given a value is left out.
    pub fn paths(&mut self) -> Vec<Vec<NodeRef>> {
        let store = &self.tree.store;
        let mut skipped: BTreeSet<Slot> = BTreeSet::new();
        for import in self.imports() {
            let decl = store.get(import);
            skipped.extend(decl.path.slots());
            let names = decl.names.iter().flat_map(Many::iter);
            skipped.extend(names.map(|name| Slot::from(*name)));
        }
        let store = &mut self.tree.store;
        store.walk_all(&mut Items(&mut |item: &mut Item| {
            if let ItemIs::Field(given) = &item.0 {
                skipped.insert(Slot::from(given.name));
            }
        }));
        let exprs = Holds::<Expr>::nodes(store).iter().map(|(at, _)| at);
        let mut paths: Vec<Path> = (exprs.collect::<Vec<_>>().into_iter())
            .filter_map(|at| Path::of_expr(store, at))
            .collect();
        store.walk_all(&mut Paths(&mut |path: &mut Path| paths.push(path.clone())));
        let names = Holds::<Name>::nodes(store)
            .iter()
            .map(|(at, _)| Slot::from(at));
        let members = (Holds::<Member>::nodes(store).iter()).map(|(at, _)| Slot::from(at));
        let slots: BTreeSet<Vec<Slot>> = (paths.iter())
            .map(|path| path.slots().collect())
            .chain(names.chain(members).map(|slot| vec![slot]))
            .collect();
        // The steps of a path that is read on, and those after its head.
        let mut inner: BTreeSet<Slot> = BTreeSet::new();
        for steps in &slots {
            inner.extend(
                steps
                    .split_last()
                    .into_iter()
                    .flat_map(|(_, before)| before),
            );
        }
        let after: BTreeSet<Slot> = (slots.iter())
            .filter_map(|steps| Some(steps.split_first()?.1))
            .flatten()
            .copied()
            .collect();
        let file = self.tree.file;
        let whole = (slots.into_iter()).filter(|steps| match steps.as_slice() {
            [lone] => !inner.contains(lone) && !after.contains(lone) && !skipped.contains(lone),
            [head, .., last] => !inner.contains(last) && !skipped.contains(head),
            [] => false,
        });
        whole
            .map(|steps| {
                (steps.into_iter())
                    .map(|slot| NodeRef { file, slot })
                    .collect()
            })
            .collect()
    }

    /// Writes the path up to the name written at `name` as the folders `by`
    /// and then that name, or as that name alone where `by` is none. What is
    /// read of the name stays.
    ///
    /// # Errors
    /// No path of the file writes `name`.
    pub fn qualify(&mut self, name: NodeRef, by: &[Name]) -> Result<(), Error> {
        let at = self.own(name)?;
        let store = &mut self.tree.store;
        let (written, is_head) = if let Some(head) = at.of::<Name>() {
            (store.get(head).clone(), true)
        } else {
            let member = at.of::<Member>().ok_or(Error::FORM)?;
            (store.get(member).name().clone(), false)
        };
        if is_head && by.is_empty() {
            return Ok(());
        }
        let mut names = by.iter().cloned().chain([written.clone()]);
        let head = names.next().ok_or(Error::MISSING)?;
        let made = Path::made(&head, &names.collect::<Vec<_>>(), store);
        let value = made.expr(store);
        let expr = (Holds::<Expr>::nodes(store).iter())
            .find(|(_, expr)| match expr {
                Expr(ExprKind::Name(head)) => Slot::from(*head) == at,
                Expr(ExprKind::Field(field)) => Slot::from(field.name) == at,
                Expr(_) => false,
            })
            .map(|(expr, _)| expr);
        if let Some(expr) = expr {
            let of = store.get(value).clone();
            Grows::<Expr>::nodes_mut(store).replace(expr, of);
        }
        let mut is_written = expr.is_some();
        store.walk_all(&mut Paths(&mut |path: &mut Path| {
            let step = path.slots().position(|slot| slot == at);
            if let Some(step) = step {
                let after = path.rest.split_off(step);
                *path = made.clone();
                path.rest.extend(after);
                is_written = true;
            }
        }));
        // A field given the value of its own name is no path.
        let field = Grows::<Member>::nodes_mut(store).alloc(Member::new(written), Origin::Made);
        store.walk_all(&mut Items(&mut |item: &mut Item| {
            if matches!(&item.0, ItemIs::Pun(name) if Slot::from(*name) == at) {
                item.0 = ItemIs::Field(Given { name: field, value });
                is_written = true;
            }
        }));
        is_written.then_some(()).ok_or(Error::MISSING)
    }

    /// Puts `value` in place of the expression that is the name written at
    /// `name`, as a resolve of the const it names.
    ///
    /// # Errors
    /// `name` is no name that stands as an expression, or `value` does not
    /// read as one expression.
    pub fn inline(&mut self, name: NodeRef, value: &str) -> Result<(), EditRefused> {
        (self.inlining(name, value)).map_err(|why| Edit::resolve(value).refused(why))
    }

    fn inlining(&mut self, name: NodeRef, value: &str) -> Result<(), Error> {
        let name = self.own(name)?.of::<Name>().ok_or(Error::FORM)?;
        let (at, _) = (Holds::<Expr>::nodes(&self.tree.store).iter())
            .find(|(_, expr)| matches!(expr, Expr(ExprKind::Name(read)) if *read == name))
            .ok_or(Error::MISSING)?;
        let value = self.one::<ExprRule>(value)?;
        let exprs = Grows::<Expr>::nodes_mut(&mut self.tree.store);
        let expr = exprs.get(value).clone();
        exprs.replace(at, expr);
        Ok(())
    }

    /// The lines of `run`, which stay in the file.
    ///
    /// # Errors
    /// The file holds no line `run` names.
    pub fn lines(&self, run: TopRun) -> Result<Lines, Error> {
        let mut nodes = Store::default();
        let lines = (self.run(run)?.iter())
            .filter_map(|at| self.tree.lines.get(*at))
            .map(|line| copied(line, &self.tree.store, &mut nodes))
            .collect();
        Ok(Lines {
            run: lines,
            nodes,
            tail: Vec::new(),
        })
    }

    /// Takes the lines of `run` out of the file. A run that reaches the
    /// file's last line takes the comments after it too.
    ///
    /// # Errors
    /// The file holds no line `run` names.
    pub fn take(&mut self, run: TopRun) -> Result<Lines, Error> {
        let mut lines = self.lines(run)?;
        let at = self.run(run)?;
        if at.last() == self.tree.lines.len().checked_sub(1).as_ref() {
            lines.tail = std::mem::take(&mut self.tree.tail);
        }
        for at in at.into_iter().rev() {
            self.tree.lines.remove(at);
        }
        Ok(lines)
    }

    /// Puts `lines` at `place`. An import the file has already is not put
    /// twice. At the end, the comments after their last line follow the
    /// file's own.
    ///
    /// # Errors
    /// The file holds no line `place` names.
    pub fn put(&mut self, place: PutAt, lines: &Lines) -> Result<(), Error> {
        let mut at = self.place(DraftPlace::Put(place))?;
        let had = self.imports();
        for line in &lines.run {
            if let Ok(Top(TopLine::Use(id))) = line.is() {
                let new = lines.nodes.get(*id);
                if had
                    .iter()
                    .any(|old| brings(&self.tree.store, *old, &lines.nodes, new))
                {
                    continue;
                }
            }
            let line = copied(line, &lines.nodes, &mut self.tree.store);
            self.tree.lines.insert(at, line);
            at = at.saturating_add(1);
        }
        if place == PutAt::End {
            self.tree.tail.extend(lines.tail.iter().cloned());
        }
        Ok(())
    }

    /// Imports `name` from the folder `folder`, or the whole folder where
    /// `name` is none, into a `use` of it the file has, or else a new one,
    /// made as nodes. A name of the top folder is seen from every file, so
    /// it needs none.
    pub fn import(&mut self, folder: &FolderPath, name: Option<&Name>) {
        let Some((head, rest)) = folder.names().split_first() else {
            return;
        };
        let imports = self.imports();
        let store = &mut self.tree.store;
        for import in imports {
            let decl = store.get(import);
            if !decl.path.names(store).eq(folder.names()) {
                continue;
            }
            match (name, decl.names.as_ref()) {
                (None, None) => return,
                (Some(name), Some(_)) => {
                    if decl.brings(store, name) {
                        return;
                    }
                    let added = Grows::<Name>::nodes_mut(store).alloc(name.clone(), Origin::Made);
                    let decl = Grows::<UseDecl>::nodes_mut(store).get_mut(import);
                    if let Some(brought) = &mut decl.names {
                        brought.rest.push(added);
                    }
                    return;
                }
                (None, Some(_)) | (Some(_), None) => {}
            }
        }
        let path = Path::made(head, rest, store);
        let brought = name.map(|name| Many {
            first: Grows::<Name>::nodes_mut(store).alloc(name.clone(), Origin::Made),
            rest: Vec::new(),
        });
        let decl = UseDecl {
            path,
            names: brought,
        };
        let id = Grows::<UseDecl>::nodes_mut(store).alloc(decl, Origin::Made);
        // The start of the file is always a place.
        if let Ok(at) = self.place(DraftPlace::Put(PutAt::Start)) {
            (self.tree.lines).insert(at, Line::read(Top(TopLine::Use(id)), Origin::Made));
        }
    }

    /// Adds the made line `made` after the file's last line, copying its nodes
    /// into the file's store. A `use` line is added as [`Draft::import`] adds
    /// one.
    pub fn append(&mut self, made: &MadeLine) {
        let Some(line) = &made.line else {
            return;
        };
        if let Ok(Top(TopLine::Use(id))) = line.is() {
            let use_decl = made.store.get(*id);
            let folder = FolderPath::of(use_decl.path.names(&made.store).cloned());
            self.import(&folder, None);
            return;
        }
        self.tree
            .lines
            .push(copy_into(line, &made.store, &mut self.tree.store));
    }

    /// Starts the section `name` at the line of the node `node`.
    ///
    /// # Errors
    /// No line of the file is the node's.
    pub fn section(&mut self, node: NodeRef, name: &Name) -> Result<(), Error> {
        let at = self.place(DraftPlace::Before(node))?;
        let store = &mut self.tree.store;
        let name = Grows::<Name>::nodes_mut(store).alloc(name.clone(), Origin::Made);
        let section = Over {
            head: Ok(SectionHead { name }),
            under: Vec::new(),
        };
        let id = Grows::<SectionDecl>::nodes_mut(store).alloc(section, Origin::Made);
        let decl = Marked {
            vis: None,
            decl: Decl(DeclIs::Section(id)),
        };
        (self.tree.lines).insert(at, Line::read(Top(TopLine::Decl(decl)), Origin::Made));
        Ok(())
    }

    /// The imports of the file, in order.
    fn imports(&self) -> Vec<Id<UseDecl>> {
        (self.tree.lines.iter())
            .filter_map(|line| match line.is() {
                Ok(Top(TopLine::Use(id))) => Some(*id),
                Ok(Top(TopLine::Part(_) | TopLine::Flow(_) | TopLine::Decl(_))) | Err(_) => None,
            })
            .collect()
    }

    /// The slot of `node`, a node of this draft's file.
    fn own(&self, node: NodeRef) -> Result<Slot, Error> {
        if node.file != self.tree.file {
            return Err(Error::MISSING);
        }
        Ok(node.slot)
    }

    /// What each `use` line of the file brings, in order.
    #[must_use]
    pub fn uses(&self) -> Vec<Brings> {
        let store = &self.tree.store;
        (self.imports().into_iter())
            .map(|import| {
                let decl = store.get(import);
                let names = decl.names.as_ref();
                Brings {
                    from: FolderPath::of(decl.path.names(store).cloned()),
                    names: names
                        .map(|names| names.iter().map(|id| store.get(*id).clone()).collect()),
                }
            })
            .collect()
    }

    /// Takes `name` out of each import that brings it by name from the
    /// folder `from`, and an import left with no name.
    pub fn unuse(&mut self, from: &FolderPath, name: &Name) {
        let mut emptied = Vec::new();
        for import in self.imports() {
            let store = &self.tree.store;
            let decl = store.get(import);
            if !decl.path.names(store).eq(from.names()) {
                continue;
            }
            let Some(brought) = (decl.names.as_ref()).filter(|_| decl.brings(store, name)) else {
                continue;
            };
            let kept: Vec<Id<Name>> = (brought.iter().copied())
                .filter(|id| store.get(*id) != name)
                .collect();
            let decl = Grows::<UseDecl>::nodes_mut(&mut self.tree.store).get_mut(import);
            decl.names = Many::from_vec(kept);
            if decl.names.is_none() {
                emptied.push(import);
            }
        }
        self.tree
            .lines
            .retain(|line| !matches!(line.is(), Ok(Top(TopLine::Use(id))) if emptied.contains(id)));
    }

    /// The export mark of the node `node`: on its own line, under a component,
    /// or as an inherent op under a record, enum, or type alias.
    fn vis(&mut self, node: Slot) -> Option<&mut Option<Pub>> {
        let top = (self.tree.lines.iter()).position(
            |line| matches!(line.is(), Ok(Top(TopLine::Decl(m))) if m.decl.slot() == node),
        );
        if let Some(at) = top {
            let line = self.tree.lines.get_mut(at)?;
            return match &mut line.is {
                Ok(Top(TopLine::Decl(marked))) => Some(&mut marked.vis),
                Ok(Top(TopLine::Use(_) | TopLine::Part(_) | TopLine::Flow(_))) | Err(_) => None,
            };
        }
        let component_owner = (self.tree.lines.iter())
            .filter_map(|line| match line.is() {
                Ok(Top(TopLine::Decl(Marked {
                    decl: Decl(DeclIs::Component(id)),
                    ..
                }))) => Some(*id),
                _ => None,
            })
            .find(|id| {
                self.tree
                    .store
                    .get(*id)
                    .under
                    .iter()
                    .any(|line| owns(line, node))
            });
        if let Some(owner) = component_owner {
            let store = Grows::<ComponentDecl>::nodes_mut(&mut self.tree.store);
            let line = (store.get_mut(owner).under.iter_mut()).find(|line| owns(line, node))?;
            return match &mut line.is {
                Ok(ComponentChild(ComponentLine::Owned(marked))) => Some(&mut marked.vis),
                Ok(ComponentChild(ComponentLine::Part(_))) | Err(_) => None,
            };
        }
        self.method_vis(node)
    }

    /// The export mark of an inherent op `node` declared under a top-level
    /// `record`, `enum`, or `type`.
    fn method_vis(&mut self, node: Slot) -> Option<&mut Option<Pub>> {
        enum Owner {
            Record(Id<RecordDecl>),
            Enum(Id<EnumDecl>),
            Alias(Id<AliasDecl>),
        }
        let owner = self.tree.lines.iter().find_map(|line| match line.is() {
            Ok(Top(TopLine::Decl(Marked {
                decl: Decl(DeclIs::Record(id)),
                ..
            }))) if self
                .tree
                .store
                .get(*id)
                .under
                .iter()
                .any(|child| owns_type_method(child, node)) =>
            {
                Some(Owner::Record(*id))
            }
            Ok(Top(TopLine::Decl(Marked {
                decl: Decl(DeclIs::Enum(id)),
                ..
            }))) if self
                .tree
                .store
                .get(*id)
                .under
                .iter()
                .any(|child| owns_enum_method(child, node)) =>
            {
                Some(Owner::Enum(*id))
            }
            Ok(Top(TopLine::Decl(Marked {
                decl: Decl(DeclIs::Alias(id)),
                ..
            }))) if self
                .tree
                .store
                .get(*id)
                .under
                .iter()
                .any(|child| owns_type_method(child, node)) =>
            {
                Some(Owner::Alias(*id))
            }
            _ => None,
        })?;
        match owner {
            Owner::Record(id) => {
                let store = Grows::<RecordDecl>::nodes_mut(&mut self.tree.store);
                let line = (store.get_mut(id).under.iter_mut())
                    .find(|child| owns_type_method(child, node))?;
                match &mut line.is {
                    Ok(TypeChild(TypeLine::Method(marked))) => Some(&mut marked.vis),
                    _ => None,
                }
            }
            Owner::Enum(id) => {
                let store = Grows::<EnumDecl>::nodes_mut(&mut self.tree.store);
                let line = (store.get_mut(id).under.iter_mut())
                    .find(|child| owns_enum_method(child, node))?;
                match &mut line.is {
                    Ok(EnumChild(EnumLine::Method(marked))) => Some(&mut marked.vis),
                    _ => None,
                }
            }
            Owner::Alias(id) => {
                let store = Grows::<AliasDecl>::nodes_mut(&mut self.tree.store);
                let line = (store.get_mut(id).under.iter_mut())
                    .find(|child| owns_type_method(child, node))?;
                match &mut line.is {
                    Ok(TypeChild(TypeLine::Method(marked))) => Some(&mut marked.vis),
                    _ => None,
                }
            }
        }
    }

    /// Where each line of `run` stands among the lines under no other.
    fn run(&self, run: TopRun) -> Result<Vec<usize>, Error> {
        let lines = &self.tree.lines;
        let at: Vec<usize> = match run {
            TopRun::Node(node) => {
                let node = self.own(node)?;
                let at = (lines.iter()).position(|line| slot(line) == Some(node));
                at.into_iter().collect()
            }
            TopRun::Section(id) | TopRun::Members(id) => {
                let (start, end) = self.section_lines(id).ok_or(Error::MISSING)?;
                let from = if matches!(run, TopRun::Members(_)) {
                    start.saturating_add(1)
                } else {
                    start
                };
                return Ok((from..end).collect());
            }
            TopRun::Body => (0..lines.len())
                .filter(|at| !is_import(&lines[*at]))
                .collect(),
            TopRun::Imports => {
                return Ok((0..lines.len())
                    .filter(|at| is_import(&lines[*at]))
                    .collect());
            }
        };
        if at.is_empty() && !matches!(run, TopRun::Body) {
            return Err(Error::MISSING);
        }
        Ok(at)
    }

    /// Where the line of the section `id` stands, and where the lines it
    /// owns end.
    fn section_lines(&self, id: Id<SectionDecl>) -> Option<(usize, usize)> {
        let lines = &self.tree.lines;
        let mut start = 0_usize;
        for section in sections(lines) {
            let end = start.saturating_add(section.members.len());
            if section.head.is_some_and(|head| head.decl == id) {
                return Some((start, end));
            }
            start = end;
        }
        None
    }

    /// Where `place` stands among the lines under no other.
    fn place(&self, place: DraftPlace) -> Result<usize, Error> {
        let lines = &self.tree.lines;
        match place {
            DraftPlace::Put(PutAt::Start) => Ok(lines
                .iter()
                .rposition(is_import)
                .map_or(0, |at| at.saturating_add(1))),
            DraftPlace::Put(PutAt::End) => Ok(lines.len()),
            DraftPlace::Put(PutAt::EndOf(id)) => self
                .section_lines(id)
                .map(|(_, end)| end)
                .ok_or(Error::MISSING),
            DraftPlace::Before(node) => {
                let node = self.own(node)?;
                (lines.iter())
                    .position(|line| slot(line) == Some(node))
                    .ok_or(Error::MISSING)
            }
        }
    }

    /// Reads `text` as lines of the rule `F` into a store of its own, so a
    /// text that does not read leaves the file's store as it was, and
    /// copies them into the file's.
    fn read<F: Entry<Store = Store>>(&mut self, text: &str) -> Result<Vec<Line<F::Out>>, Error>
    where
        F::Out: fair_lang_base::Diagnosed + Walk + Clone,
    {
        let mut scratch = Store::default();
        let tried = self
            .language
            .fragment::<F>(self.tree.file, text, &mut scratch);
        let faults: Vec<Diag> = (Diags::of(&tried).into_iter())
            .chain(Diags::of(&scratch))
            .cloned()
            .collect();
        if !faults.is_empty() {
            return Err(Error::unread(faults));
        }
        Ok((tried.iter())
            .map(|line| copied(line, &scratch, &mut self.tree.store))
            .collect())
    }

    /// Reads `text` as one line of the rule `F`.
    fn one_line<F: Entry<Store = Store>>(&mut self, text: &str) -> Result<Line<F::Out>, Error>
    where
        F::Out: fair_lang_base::Diagnosed + Walk + Clone,
    {
        let mut lines = self.read::<F>(text)?.into_iter();
        match (lines.next(), lines.next()) {
            (Some(line), None) => Ok(line),
            _ => Err(Error::NOT_ONE),
        }
    }

    /// Reads `text` as one line of the rule `F`, with no comment.
    fn one<F: Entry<Store = Store>>(&mut self, text: &str) -> Result<F::Out, Error>
    where
        F::Out: fair_lang_base::Diagnosed + Walk + Clone,
    {
        let line = self.one_line::<F>(text)?;
        line.is.map_err(|unread| Error::reported(unread.why()))
    }
}

/// `line`, whose nodes are in `from`, with each copied into `to`.
fn copied<T: Walk + Clone>(line: &Line<T>, from: &Store, to: &mut Store) -> Line<T> {
    let mut line = line.clone();
    line.walk(&mut Copying { from, to });
    line
}

/// Whether the import `old`, in `store`, brings all that `new`, in `at`,
/// does: the same folder or module, and each name `new` brings.
fn brings(store: &Store, old: Id<UseDecl>, at: &Store, new: &UseDecl) -> bool {
    let old = store.get(old);
    if !old.path.names(store).eq(new.path.names(at)) {
        return false;
    }
    match (&old.names, &new.names) {
        (None, None) => true,
        (Some(_), Some(brought)) => brought.iter().all(|n| old.brings(store, at.get(*n))),
        (None, Some(_)) | (Some(_), None) => false,
    }
}

/// The node `line` is the line of.
fn slot(line: &Line<Top>) -> Option<Slot> {
    line.is().ok()?.slot()
}

fn is_import(line: &Line<Top>) -> bool {
    matches!(line.is(), Ok(Top(TopLine::Use(_))))
}

/// Whether `line` under a component is the line of the node `node`.
fn owns(line: &Line<ComponentChild>, node: Slot) -> bool {
    matches!(line.is(), Ok(ComponentChild(ComponentLine::Owned(marked))) if marked.decl.slot() == node)
}

/// Whether `line` under a record or type alias is the inherent op `node`.
fn owns_type_method(line: &Line<TypeChild>, node: Slot) -> bool {
    matches!(line.is(), Ok(TypeChild(TypeLine::Method(marked))) if Slot::from(marked.decl) == node)
}

/// Whether `line` under an enum is the inherent op `node`.
fn owns_enum_method(line: &Line<EnumChild>, node: Slot) -> bool {
    matches!(line.is(), Ok(EnumChild(EnumLine::Method(marked))) if Slot::from(marked.decl) == node)
}
