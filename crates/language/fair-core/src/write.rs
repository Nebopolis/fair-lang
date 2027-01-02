//! The domain that writes. A goal interpreted over it is the goal's
//! question: each operation of the interpretation's traits is one node, so
//! what a form of the language means is said by the interpretation alone.
//! Nodes are held once each, and a question names what it reads more than
//! once, so its size follows the design's and not the ways through it.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use fair_base::{Digest, Plainly, Word as _};
use fair_interp::interp::handles::{
    ArmAt, CallAt, Calling, DataShape, DeclaredData, Entity, Enumerated, Footing, Given,
    OpaqueSort, PartAt, ProvidedAt, ReadOpen, Token, Unmeant, UnmeantKind,
};
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::interp::theory::{CoreNatives, Readout, Sorts, Theory, World};
use fair_lang_base::Rational;
use fair_names::symbols::Callable;
use fair_terms::Op;
use fair_value::{EvalValue, ValueOf};

use crate::question::{
    Arm, ArmDecl, Choice, Fact, Family, Function, LoopKind, Named, Over, Sort, Term,
};

/// A node, by its place among the writer's. Its children come before it.
type Id = u32;

/// A name of what is written.
type Name = Rc<str>;

/// Why a value or a truth has no meaning, in a reader's words.
type Lacks = Rc<str>;

/// A value or a truth: its node, or why it has none.
pub(crate) type Written = Result<u32, Rc<str>>;

/// A name a term reads a value by, by its place among the writer's.
type VarId = u32;

/// How many nodes a value read more than once has before it is given a name.
const WORTH_NAMING: u64 = 8;

/// What a sort is.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum SortOf {
    /// Truths.
    Truth,
    /// Whole numbers.
    Int,
    /// Exact ratios.
    Ratio,
    /// Texts.
    Text,
    /// Lists.
    List(Rc<SortOf>),
    /// Sets.
    Set(Rc<SortOf>),
    /// Maps.
    Map(Rc<SortOf>, Rc<SortOf>),
    /// The family of this name at these sorts.
    Data(Rc<str>, Vec<Rc<SortOf>>),
    /// Values known only by identity.
    Opaque(Rc<str>),
    /// A type of no meaning.
    Failed(Rc<str>),
}

/// A family of data being written.
#[derive(Clone, Debug)]
pub(crate) struct FamilyAt {
    name: Name,
    of: usize,
}

/// A function at the sorts of its calls.
#[derive(PartialEq, Eq, Hash, Debug)]
pub(crate) struct FuncAt {
    name: Name,
    takes: Vec<Rc<SortOf>>,
    gives: Rc<SortOf>,
    /// Whether it is the question's own, and no other's of its name.
    own: bool,
}

/// A callable, whose functions are one at each list of sorts where `each`.
#[derive(Clone, Debug)]
pub(crate) struct CalleeOf {
    name: Name,
    each: bool,
    computed: bool,
}

/// What a loop ranges over, as a node reads it.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum OverOf {
    Members(Id),
    Values(VarId, Id),
    Range(Id, Id),
}

/// What a binder ranges over: members written out, or a loop's.
#[derive(Clone, Debug)]
pub(crate) struct Ranged(RangedOf);

#[derive(Clone, Debug)]
enum RangedOf {
    Items(Vec<Id>, Rc<SortOf>),
    Over(OverOf, Rc<SortOf>),
}

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
struct LoopOf {
    what: LoopKind,
    vars: Box<[VarId]>,
    over: OverOf,
    when: Option<Id>,
    then: Box<[Id]>,
    down: Box<[bool]>,
}

/// The most terms deep a question is written, which its readers go down by a
/// call each.
const DEEPEST: usize = 1000;

/// An arm, by its place in its family and its name.
type ArmKey = (u32, Name);

/// What a loop reads of one member: the condition it is taken under, and
/// each value of it with whether an order by it runs down.
type Looped = (Option<Written>, Vec<(Written, bool)>);

/// A function no body gives, with the names of the sorts it is of.
type Declared = (Vec<Name>, Rc<FuncAt>);

#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Node {
    Truth(bool),
    Num(Rational),
    Text(Name),
    Atom(Name, Name),
    Var(VarId),
    Op(&'static str, Box<[Id]>),
    /// A list, a set or a map of this sort, each key of one before what it holds.
    Written(Rc<SortOf>, Box<[Id]>),
    Make(ArmKey, Rc<SortOf>, Box<[Id]>),
    Part(ArmKey, usize, Name, Id),
    Is(ArmKey, Id),
    Choose(Box<[(Id, Id)]>, bool),
    Call(Rc<FuncAt>, Box<[Id]>),
    Loop(Box<LoopOf>),
}

impl Node {
    /// Hands `read` each node it reads.
    fn children(&self, read: &mut dyn FnMut(Id)) {
        match self {
            Node::Truth(_) | Node::Num(_) | Node::Text(_) | Node::Atom(..) | Node::Var(_) => {}
            Node::Op(_, args)
            | Node::Written(_, args)
            | Node::Make(_, _, args)
            | Node::Call(_, args) => {
                args.iter().for_each(|one| read(*one));
            }
            Node::Part(_, _, _, of) | Node::Is(_, of) => read(*of),
            Node::Choose(cases, _) => {
                for (when, then) in cases {
                    read(*when);
                    read(*then);
                }
            }
            Node::Loop(of) => {
                match of.over {
                    OverOf::Members(of) => read(of),
                    OverOf::Values(_, holds) => read(holds),
                    OverOf::Range(low, high) => {
                        read(low);
                        read(high);
                    }
                }
                of.when.iter().chain(&of.then).for_each(|one| read(*one));
            }
        }
    }
}

/// What a node and all it reads hold, once each is written.
struct Below {
    /// The names it reads that a binder around it binds.
    open: Rc<BTreeSet<VarId>>,
    /// How many nodes it is written out.
    size: u64,
}

/// A name, with its sort.
struct Var {
    /// The name, where the question is of it. One a binder or a function
    /// binds is named where it is written.
    name: Option<Name>,
    sort: Rc<SortOf>,
}

/// Where a fact comes from.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Origin {
    from: Name,
    footing: Footing,
    of_call: bool,
    sorts: Rc<[Name]>,
}

/// What one scope was given: the goal's, or that of a binder's body.
#[derive(Default)]
struct Scope {
    given: Vec<(Origin, Id)>,
    /// Why the first fact it was given that has no meaning has none.
    lost: Option<Lacks>,
}

/// A function's body, over the names of its arguments.
struct Body {
    sorts: Vec<Name>,
    vars: Vec<VarId>,
    func: Rc<FuncAt>,
    is: Id,
}

/// What a term reads that is not in it, each in the order it reads them.
#[derive(Default)]
struct Reads {
    /// The values of the question.
    values: Vec<VarId>,
    /// The functions with a body.
    bodied: Vec<Name>,
    /// The functions with none, at each call.
    open: Vec<Rc<FuncAt>>,
}

impl Reads {
    /// Whether any of it is the question's own.
    fn own(&self) -> bool {
        !self.values.is_empty() || self.open.iter().any(|of| of.own)
    }
}

/// What a type asks of a value, as one truth over a name.
enum Condition {
    /// The same truth of every value.
    Known(bool),
    /// What this function says of the value.
    Named(Rc<FuncAt>),
    /// This term, which reads a value of the question.
    Open(Id),
}

/// What one question's domain wrote, as data.
pub(crate) struct Wrote<'m> {
    /// The values the question is of.
    pub values: Vec<Named>,
    /// What it is given that reads a value of it, or that a call of its step
    /// states.
    pub given: Vec<Fact>,
    /// What else it is given, which is the same in every question.
    pub shared: Vec<Fact>,
    /// The claim.
    pub claim: Term,
    /// What a reader of an answer is to know.
    pub notes: Vec<String>,
    /// What it is not given that the design says.
    pub lacks: Vec<String>,
    /// The families its values are of.
    pub families: Vec<Family>,
    /// The functions it calls that are the same in every question.
    pub functions: Vec<Function>,
    /// The functions that are its own.
    pub own: Vec<Function>,
    /// What each fact it is given is of, by the name the fact comes from.
    pub sources: BTreeMap<String, Given<'m>>,
}

/// The domain one question is stated to.
pub(crate) struct Writer<'m> {
    within: &'m Interpreted,
    nodes: Vec<Node>,
    /// What is below each node.
    below: Vec<Below>,
    ids: HashMap<Node, Id>,
    vars: Vec<Var>,
    names: HashMap<String, u32>,
    sources: BTreeMap<String, Given<'m>>,
    families: BTreeMap<Name, Family>,
    functions: BTreeMap<Name, Body>,
    /// The functions called, as their lines state them, each with the sorts it
    /// is of.
    declared: BTreeMap<Name, (Vec<Name>, Rc<FuncAt>)>,
    /// The functions whose value rests on a place at the moments their names
    /// say.
    placed: BTreeSet<Name>,
    /// The functions the checker computes at known arguments, whose values no
    /// body states.
    computed: BTreeSet<Name>,
    /// What each function that is a type's condition says, which its name is
    /// a digest of.
    conditions: BTreeMap<Name, (Vec<Named>, Term)>,
    /// The goal's scope, then that of each binder open.
    scopes: Vec<Scope>,
    /// The names the binders open bind.
    bound: Vec<VarId>,
    /// The sorts the law being read is of.
    sorts: Vec<Name>,
    /// The test of each case being read, joined with those around it.
    cases: Vec<Id>,
    notes: Vec<String>,
    lacks: Vec<String>,
    /// Each function whose body is left out, as another question can give it
    /// another: the question's own, with the sorts it is of.
    bodiless: BTreeMap<Name, (Vec<Name>, Rc<FuncAt>)>,
}

fn said(why: Unmeant<'_>) -> Lacks {
    match why.into_kind() {
        UnmeantKind::Erred(_) => "it rests on an error of the design".into(),
        UnmeantKind::Uncomputed(why) => {
            format!("evaluation does not compute it: {}", Plainly(&why.said())).into()
        }
        UnmeantKind::CheckerFault(words)
        | UnmeantKind::Unlowered(words)
        | UnmeantKind::Unsaid(words)
        | UnmeantKind::LeftOut(_, words) => Plainly(&words).to_string().into(),
        UnmeantKind::Spent => "it takes more work to read than one goal may".into(),
    }
}

fn arm_key(arm: ArmAt<'_>) -> ArmKey {
    (arm.index(), arm.written().into())
}

/// The name of the function that `name` is at `sorts`: a name of its own for each list.
fn named_at<'s>(name: &str, sorts: impl IntoIterator<Item = &'s Rc<SortOf>>) -> Name {
    let sorts: Vec<String> = (sorts.into_iter()).map(|sort| said_sort(sort)).collect();
    if sorts.is_empty() {
        return name.into();
    }
    format!("{name} at {}", sorts.join(", ")).into()
}

/// A sort, written out.
fn said_sort(sort: &SortOf) -> String {
    match sort {
        SortOf::Truth => "truth".to_owned(),
        SortOf::Int => "int".to_owned(),
        SortOf::Ratio => "ratio".to_owned(),
        SortOf::Text => "text".to_owned(),
        SortOf::List(of) => format!("list[{}]", said_sort(of)),
        SortOf::Set(of) => format!("set[{}]", said_sort(of)),
        SortOf::Map(key, held) => format!("map[{}, {}]", said_sort(key), said_sort(held)),
        SortOf::Data(name, args) if args.is_empty() => name.to_string(),
        SortOf::Data(name, args) => {
            let args: Vec<String> = args.iter().map(|one| said_sort(one)).collect();
            format!("{name}[{}]", args.join(", "))
        }
        SortOf::Opaque(name) => name.to_string(),
        SortOf::Failed(_) => "nothing".to_owned(),
    }
}

/// The word a sort's values are named by.
fn word(sort: &SortOf) -> String {
    match sort {
        SortOf::Truth => "b".to_owned(),
        SortOf::Int => "n".to_owned(),
        SortOf::Ratio => "q".to_owned(),
        SortOf::Text => "text".to_owned(),
        SortOf::List(_) => "list".to_owned(),
        SortOf::Set(_) => "set".to_owned(),
        SortOf::Map(..) => "map".to_owned(),
        SortOf::Data(name, _) | SortOf::Opaque(name) => {
            let last = name.rsplit(['.', ' ']).next().unwrap_or(name);
            let word: String = last.chars().filter(char::is_ascii_alphabetic).collect();
            if word.is_empty() {
                "x".to_owned()
            } else {
                word.to_ascii_lowercase()
            }
        }
        SortOf::Failed(_) => "x".to_owned(),
    }
}

impl<'m> Writer<'m> {
    /// A domain for one question of the design `within` interprets.
    #[must_use]
    pub(crate) fn over(within: &'m Interpreted) -> Writer<'m> {
        Writer {
            within,
            nodes: Vec::new(),
            below: Vec::new(),
            ids: HashMap::new(),
            vars: Vec::new(),
            names: HashMap::new(),
            sources: BTreeMap::new(),
            families: BTreeMap::new(),
            functions: BTreeMap::new(),
            declared: BTreeMap::new(),
            placed: BTreeSet::new(),
            computed: BTreeSet::new(),
            conditions: BTreeMap::new(),
            scopes: vec![Scope::default()],
            bound: Vec::new(),
            sorts: Vec::new(),
            cases: Vec::new(),
            notes: Vec::new(),
            lacks: Vec::new(),
            bodiless: BTreeMap::new(),
        }
    }

    fn node(&mut self, node: Node) -> Id {
        if let Some(id) = self.ids.get(&node) {
            return *id;
        }
        let id = Id::try_from(self.nodes.len()).unwrap_or(Id::MAX);
        self.below.push(self.below(&node));
        self.nodes.push(node.clone());
        self.ids.insert(node, id);
        id
    }

    /// What is below `node`, from what is below those it reads.
    fn below(&self, node: &Node) -> Below {
        let mut size = 1_u64;
        let mut open: Rc<BTreeSet<VarId>> = Rc::default();
        node.children(&mut |child| {
            let Some(one) = self.below.get(index(child)) else {
                return;
            };
            size = size.saturating_add(one.size);
            if open.is_empty() {
                open = Rc::clone(&one.open);
            } else if !Rc::ptr_eq(&open, &one.open) && !one.open.is_subset(&open) {
                Rc::make_mut(&mut open).extend(one.open.iter());
            }
        });
        match node {
            Node::Var(var) if self.vars.get(index(*var)).is_some_and(|v| v.name.is_none()) => {
                Rc::make_mut(&mut open).insert(*var);
            }
            Node::Loop(of) => {
                let over = match &of.over {
                    OverOf::Values(var, _) => Some(var),
                    OverOf::Members(_) | OverOf::Range(..) => None,
                };
                for var in of.vars.iter().chain(over) {
                    if open.contains(var) {
                        Rc::make_mut(&mut open).remove(var);
                    }
                }
            }
            _ => {}
        }
        Below { open, size }
    }

    /// How many terms deep the deepest one written is.
    fn deepest(&self) -> usize {
        // A term is written after those it reads.
        let mut deep: Vec<usize> = Vec::with_capacity(self.nodes.len());
        for node in &self.nodes {
            let mut below = 0;
            node.children(&mut |id| {
                let one = usize::try_from(id).ok().and_then(|at| deep.get(at));
                below = below.max(one.copied().unwrap_or(0));
            });
            deep.push(below + 1);
        }
        deep.into_iter().max().unwrap_or(0)
    }

    fn at(&self, id: Id) -> Option<&Node> {
        self.nodes.get(usize::try_from(id).ok()?)
    }

    fn truth(&self, id: Id) -> Option<bool> {
        match self.at(id) {
            Some(Node::Truth(holds)) => Some(*holds),
            _ => None,
        }
    }

    fn op(&mut self, op: &'static str, args: impl IntoIterator<Item = Written>) -> Written {
        let args = args.into_iter().collect::<Result<Box<[Id]>, Lacks>>()?;
        Ok(self.node(Node::Op(op, args)))
    }

    /// `a` joined to `b` by `op`, of which `unit` says nothing and its
    /// opposite says all.
    fn join(&mut self, op: &'static str, unit: bool, a: Id, b: Id) -> Id {
        match (self.truth(a), self.truth(b)) {
            (Some(one), _) if one == unit => b,
            (_, Some(one)) if one == unit => a,
            (Some(_), _) => a,
            (_, Some(_)) => b,
            (None, None) if a == b => a,
            (None, None) => self.node(Node::Op(op, Box::new([a, b]))),
        }
    }

    fn implied(&mut self, a: Id, b: Id) -> Id {
        match (self.truth(a), self.truth(b)) {
            (Some(true), _) => b,
            (Some(false), _) | (_, Some(true)) => self.node(Node::Truth(true)),
            (None, _) => self.node(Node::Op("implies", Box::new([a, b]))),
        }
    }

    /// A name `word` begins that no other of the question is.
    fn named(&mut self, word: &str) -> Name {
        let nth = self.names.entry(word.to_owned()).or_insert(0);
        *nth += 1;
        if *nth == 1 {
            word.into()
        } else {
            format!("{word}#{nth}").into()
        }
    }

    fn var(&mut self, name: Option<Name>, sort: &Rc<SortOf>) -> VarId {
        let id = VarId::try_from(self.vars.len()).unwrap_or(VarId::MAX);
        self.vars.push(Var {
            name,
            sort: Rc::clone(sort),
        });
        id
    }

    /// A name a binder binds for each of `sorts`. One bound inside another
    /// comes after it.
    fn binds(&mut self, sorts: &[Rc<SortOf>]) -> Vec<VarId> {
        sorts.iter().map(|sort| self.var(None, sort)).collect()
    }

    fn read(&mut self, var: VarId) -> Id {
        self.node(Node::Var(var))
    }

    /// A value of `sort` that nothing else says of what it is: one value,
    /// or one for each tuple of what the binders open bind.
    fn own(&mut self, sort: &Rc<SortOf>) -> Written {
        if let SortOf::Failed(why) = &**sort {
            return Err(Rc::clone(why));
        }
        let name = self.named("unstated value");
        if self.bound.is_empty() {
            let var = self.var(Some(name), sort);
            return Ok(self.read(var));
        }
        let args: Vec<VarId> = self.bound.clone();
        let takes = args.iter().filter_map(|one| {
            let at = usize::try_from(*one).ok()?;
            self.vars.get(at).map(|var| Rc::clone(&var.sort))
        });
        let func = Rc::new(FuncAt {
            name,
            takes: takes.collect(),
            gives: Rc::clone(sort),
            own: true,
        });
        let args = args.into_iter().map(|one| self.node(Node::Var(one)));
        let args = args.collect();
        Ok(self.node(Node::Call(func, args)))
    }

    fn scope(&mut self) -> &mut Scope {
        if self.scopes.is_empty() {
            self.scopes.push(Scope::default());
        }
        let last = self.scopes.len() - 1;
        &mut self.scopes[last]
    }

    /// Where the fact `given`, of `sorts`, comes from.
    fn origin(&mut self, given: Given<'m>, sorts: Vec<Name>) -> Origin {
        let origin = Origin {
            from: given.profile_label().into(),
            footing: given.footing(),
            of_call: !given.is_kept(false, true),
            sorts: sorts.into(),
        };
        self.sources.insert(origin.from.to_string(), given);
        origin
    }

    /// Gives the scope `holds` for `from`, where the cases being read hold.
    fn give(&mut self, from: Origin, holds: Written) {
        let holds = match holds {
            Ok(holds) => holds,
            Err(why) => {
                self.scope().lost.get_or_insert(why);
                return;
            }
        };
        let holds = match self.cases.last().copied() {
            Some(case) => self.implied(case, holds),
            None => holds,
        };
        let itself = match self.at(holds) {
            Some(Node::Op("eq" | "iff", sides)) => sides.first() == sides.last(),
            _ => false,
        };
        if itself || self.truth(holds) == Some(true) {
            return;
        }
        let given = &mut self.scope().given;
        if !given.iter().any(|(_, one)| *one == holds) {
            given.push((from, holds));
        }
    }

    /// What `read` gives with `vars` bound over `over`. What it was given of
    /// them holds of every member, and is given around.
    fn bound<T>(
        &mut self,
        over: &OverOf,
        vars: &[VarId],
        read: impl FnOnce(&mut Self) -> Result<T, Lacks>,
    ) -> Result<T, Lacks> {
        let cases = std::mem::take(&mut self.cases);
        self.scopes.push(Scope::default());
        let around = self.bound.len();
        self.bound.extend(vars);
        let read = read(self);
        self.bound.truncate(around);
        let inner = self.scopes.pop().unwrap_or_default();
        self.cases = cases;
        let read = read?;
        if let Some(why) = inner.lost {
            return Err(why);
        }
        for (from, holds) in inner.given {
            let every = self.quantified(LoopKind::Every, over.clone(), vars, holds);
            self.give(from, Ok(every));
        }
        Ok(read)
    }

    /// The loop of the truth `holds` over the tuples of `vars`.
    fn quantified(&mut self, what: LoopKind, over: OverOf, vars: &[VarId], holds: Id) -> Id {
        let settled = match what {
            LoopKind::Every => self.truth(holds) == Some(true),
            LoopKind::Some => self.truth(holds) == Some(false),
            _ => false,
        };
        if settled {
            return holds;
        }
        self.node(Node::Loop(Box::new(LoopOf {
            what,
            vars: vars.into(),
            over,
            when: None,
            then: Box::new([holds]),
            down: Box::default(),
        })))
    }

    /// The members `items`, of `sort`, each at its place.
    fn over_written(&mut self, items: Vec<Id>, sort: &Rc<SortOf>) -> OverOf {
        let list = Rc::new(SortOf::List(Rc::clone(sort)));
        OverOf::Members(self.node(Node::Written(list, items.into())))
    }

    /// A list, a set or a map of `sort` written out.
    fn written(&mut self, sort: &Rc<SortOf>, items: impl IntoIterator<Item = Written>) -> Written {
        let items = items.into_iter().collect::<Result<Box<[Id]>, Lacks>>()?;
        Ok(self.node(Node::Written(Rc::clone(sort), items)))
    }

    /// What `body` holds of each tuple of `left` more of `items`.
    fn tuples(
        &mut self,
        (items, left): (&[Id], usize),
        bound: &mut Vec<Written>,
        body: &mut dyn FnMut(&mut Self, &[Written]) -> Written,
        out: &mut Vec<Id>,
    ) -> Result<(), Lacks> {
        if left == 0 {
            out.push(body(self, bound)?);
            return Ok(());
        }
        for item in items {
            bound.push(Ok(*item));
            let read = self.tuples((items, left - 1), bound, body, out);
            bound.pop();
            read?;
        }
        Ok(())
    }

    fn over_tuples(
        &mut self,
        what: LoopKind,
        over: Result<Ranged, Lacks>,
        count: usize,
        body: &mut dyn FnMut(&mut Self, &[Written]) -> Written,
    ) -> Written {
        let (over, sort) = match over?.0 {
            RangedOf::Over(over, sort) => (over, sort),
            RangedOf::Items(items, sort) => {
                let (join, unit) = match what {
                    LoopKind::Every => ("and", true),
                    LoopKind::Some => ("or", false),
                    _ => {
                        let over = Ranged(RangedOf::Over(self.over_written(items, &sort), sort));
                        return self.over_tuples(what, Ok(over), count, body);
                    }
                };
                let mut each = Vec::new();
                self.tuples((&items, count), &mut Vec::new(), body, &mut each)?;
                let none = self.node(Node::Truth(unit));
                let all = each.into_iter();
                return Ok(all.fold(none, |all, one| self.join(join, unit, all, one)));
            }
        };
        let vars = self.binds(&vec![sort; count]);
        let holds = self.bound(&over, &vars, |w| {
            let members: Vec<Written> = vars.iter().map(|var| Ok(w.read(*var))).collect();
            body(w, &members)
        })?;
        Ok(self.quantified(what, over, &vars, holds))
    }

    /// The loop that makes `what` of what `body` reads of one member: the
    /// condition it is taken under, and its value or its keys.
    fn over_each(
        &mut self,
        what: LoopKind,
        over: Result<Ranged, Lacks>,
        body: &mut dyn FnMut(&mut Self, &Written) -> Looped,
    ) -> Written {
        let (over, sort) = match over?.0 {
            RangedOf::Over(over, sort) => (over, sort),
            RangedOf::Items(items, sort) => (self.over_written(items, &sort), sort),
        };
        let vars = self.binds(&[sort]);
        let (when, then, down) = self.bound(&over, &vars, |w| {
            let member = vars.first().map_or_else(
                || Err("a loop that binds nothing".into()),
                |var| Ok(w.read(*var)),
            );
            let (when, each) = body(w, &member);
            let mut then = Vec::with_capacity(each.len());
            let mut down = Vec::with_capacity(each.len());
            for (value, flag) in each {
                then.push(value?);
                down.push(flag);
            }
            Ok((when.transpose()?, then, down))
        })?;
        let when = when.filter(|when| self.truth(*when) != Some(true));
        Ok(self.node(Node::Loop(Box::new(LoopOf {
            what,
            vars: vars.into(),
            over,
            when,
            then: then.into(),
            down: down.into(),
        }))))
    }

    /// The name of the value `value`, known only by identity.
    fn identity(&self, value: &EvalValue) -> Result<Name, Lacks> {
        let signed = self.within.model().signed();
        let symbols = signed.names().symbols();
        Ok(match value {
            ValueOf::None => "none".into(),
            ValueOf::Node(holder) => match holder.declaration() {
                Some(of) => symbols.show(of).into(),
                None => return Err("a line that declares no name, as a value".into()),
            },
            ValueOf::Member(path) => {
                let steps = path.steps().iter().map(|one| symbols.show(*one));
                steps.collect::<Vec<_>>().join(" ").into()
            }
            ValueOf::Type(of) => Plainly(&signed.types().said(*of, symbols))
                .to_string()
                .into(),
            ValueOf::Check(code) => code.to_string().into(),
            ValueOf::Opaque(of) => format!("{of:?}").into(),
            ValueOf::Provided(_)
            | ValueOf::Truth(_)
            | ValueOf::Num(_)
            | ValueOf::Text(_)
            | ValueOf::Record(_)
            | ValueOf::Variant(_)
            | ValueOf::List(_)
            | ValueOf::Set(_)
            | ValueOf::Map(_)
            | ValueOf::Tuple(_) => return Err("a provider's value, written out".into()),
        })
    }

    /// The function whose body `holds` says it is of `vars`, where it says so.
    fn body_of(&self, holds: Id, vars: &[VarId]) -> Option<(Rc<FuncAt>, Id)> {
        let Some(Node::Op("eq" | "iff", sides)) = self.at(holds) else {
            return None;
        };
        let [call, is] = **sides else {
            return None;
        };
        let Some(Node::Call(func, args)) = self.at(call) else {
            return None;
        };
        let of_vars = args.len() == vars.len()
            && (args.iter().zip(vars))
                .all(|(arg, var)| matches!(self.at(*arg), Some(Node::Var(one)) if one == var));
        of_vars.then(|| (Rc::clone(func), is))
    }

    /// What `id` reads of the question and of its functions.
    fn reads_of(&self, id: Id) -> Reads {
        let mut reads = Reads::default();
        let mut met: BTreeSet<Id> = BTreeSet::new();
        let mut open = vec![id];
        while let Some(at) = open.pop() {
            if !met.insert(at) {
                continue;
            }
            let Some(node) = self.at(at) else {
                continue;
            };
            if let Node::Var(var) = node
                && (self.vars.get(index(*var))).is_some_and(|of| of.name.is_some())
            {
                reads.values.push(*var);
            }
            if let Node::Call(func, _) = node {
                if !self.functions.contains_key(&func.name) {
                    reads.open.push(Rc::clone(func));
                } else if !reads.bodied.contains(&func.name) {
                    reads.bodied.push(Rc::clone(&func.name));
                }
            }
            let first = open.len();
            node.children(&mut |child| open.push(child));
            open[first..].reverse();
        }
        reads
    }

    /// The values of the question each function with a body reads, itself or
    /// through what it calls, where it reads any. They are arguments of it
    /// after its own, in the order it reads them, which is the same in every
    /// question.
    ///
    /// # Errors
    /// The function another question can give another body, and why: it rests
    /// on no place and reads one, or it reads what is the question's own.
    fn lifted(&self) -> Result<BTreeMap<Name, Vec<VarId>>, (Name, String)> {
        let read: Vec<(Name, Reads)> = (self.functions.iter())
            .map(|(name, of)| (Rc::clone(name), self.reads_of(of.is)))
            .collect();
        for (name, reads) in &read {
            if let Some(of) = reads.open.iter().find(|of| self.is_questions(of)) {
                let why = format!("the body of {name}, which reads {}", of.name);
                return Err((Rc::clone(name), why));
            }
        }
        let mut lifted: BTreeMap<Name, Vec<VarId>> = BTreeMap::new();
        let mut grew = true;
        while grew {
            grew = false;
            for (name, reads) in &read {
                let mut all = reads.values.clone();
                for var in (reads.bodied.iter().filter_map(|of| lifted.get(of))).flatten() {
                    if !all.contains(var) {
                        all.push(*var);
                    }
                }
                let held = lifted.entry(Rc::clone(name)).or_default();
                if all.len() > held.len() {
                    *held = all;
                    grew = true;
                }
            }
        }
        lifted.retain(|_, values| !values.is_empty());
        match lifted.keys().find(|name| !self.placed.contains(*name)) {
            Some(name) => {
                let why = format!("the body of {name}, which reads a value of the goal");
                Err((Rc::clone(name), why))
            }
            None => Ok(lifted),
        }
    }

    /// Whether `of`, which no body here gives, is the question's own.
    fn is_questions(&self, of: &FuncAt) -> bool {
        of.own || self.bodiless.contains_key(&of.name)
    }

    /// The values each function reads, as [`Writer::lifted`] gives them, once
    /// each body another question can give otherwise is left out. The question
    /// lacks what those bodies say, so what it shows holds with them too.
    fn lifted_or_left_out(&mut self) -> BTreeMap<Name, Vec<VarId>> {
        loop {
            let (name, why) = match self.lifted() {
                Ok(lifted) => return lifted,
                Err(left_out) => left_out,
            };
            self.lacks.push(why);
            if let Some(Body { sorts, func, .. }) = self.functions.remove(&name) {
                let own = Rc::new(FuncAt {
                    name: Rc::clone(&func.name),
                    takes: func.takes.clone(),
                    gives: Rc::clone(&func.gives),
                    own: true,
                });
                self.bodiless.insert(name, (sorts, own));
            }
        }
    }

    /// What `holds` says of any value of `sort`, as a function of its own
    /// named by what it says, so a type every fact of a question reads is
    /// written once.
    fn condition(
        &mut self,
        sort: &Rc<SortOf>,
        holds: &mut dyn FnMut(&mut Self, &Written) -> Written,
    ) -> Result<(VarId, Condition), Lacks> {
        // What a type is of rests on no name a binder around binds.
        let bound = std::mem::take(&mut self.bound);
        let var = self.var(None, sort);
        let always = self.node(Node::Truth(true));
        let over = OverOf::Values(var, always);
        let read = self.bound(&over, &[var], |w| {
            let value = Ok(w.read(var));
            holds(w, &value)
        });
        self.bound = bound;
        let holds = read?;
        if let Some(known) = self.truth(holds) {
            return Ok((var, Condition::Known(known)));
        }
        if self.reads_of(holds).own() {
            return Ok((var, Condition::Open(holds)));
        }
        let sorts: Vec<Name> = (self.sorts.iter())
            .filter(|one| mentions(sort, one))
            .cloned()
            .collect();
        let said = Showing::of(self, BTreeMap::new()).top(holds, &[var]);
        let hash = Digest::of(format!("{sorts:?} {said:?}").as_bytes());
        let func = Rc::new(FuncAt {
            name: format!("{} such that {}", word(sort), hash.word()).into(),
            takes: vec![Rc::clone(sort)],
            gives: Rc::new(SortOf::Truth),
            own: false,
        });
        match self.conditions.get(&func.name) {
            Some(held) if *held == said => {}
            Some(_) => return Err(format!("two conditions are named {}", func.name).into()),
            None => {
                self.conditions.insert(Rc::clone(&func.name), said);
                let body = Body {
                    sorts,
                    vars: vec![var],
                    func: Rc::clone(&func),
                    is: holds,
                };
                self.functions.insert(Rc::clone(&func.name), body);
            }
        }
        Ok((var, Condition::Named(func)))
    }

    /// That `holds` holds of every value of each of `vars`.
    fn closed(&mut self, vars: &[VarId], holds: Id) -> Id {
        let always = self.node(Node::Truth(true));
        vars.iter().rev().fold(holds, |holds, var| {
            let over = OverOf::Values(*var, always);
            self.quantified(LoopKind::Every, over, &[*var], holds)
        })
    }

    /// What was written, with `claim` the claim the question asks about.
    ///
    /// # Errors
    /// Why the claim has no meaning, in a reader's words.
    pub(crate) fn wrote(mut self, claim: Written) -> Result<Wrote<'m>, String> {
        let claim = claim.map_err(|why| why.to_string())?;
        if self.deepest() > DEEPEST {
            return Err(format!("it is more than {DEEPEST} terms deep"));
        }
        let lifted = self.lifted_or_left_out();
        let scope = std::mem::take(self.scope());
        let mut notes = std::mem::take(&mut self.notes);
        notes.sort();
        notes.dedup();
        let roots = std::iter::once(claim).chain(scope.given.iter().map(|(_, holds)| *holds));
        let open = self.open_called(roots.chain(self.functions.values().map(|of| of.is)))?;
        let lacks = self.lacks_of(scope.lost, &open);
        let mut show = Showing::of(&self, lifted);
        let (_, claim) = show.top(claim, &[]);
        let (mut given, mut shared) = (Vec::new(), Vec::new());
        for (from, holds) in scope.given {
            let own = from.of_call || show.is_own(holds);
            let fact = Fact {
                from: from.from.to_string(),
                footing: match from.footing {
                    Footing::Stated => "stated",
                    Footing::Defines => "defines",
                    Footing::Owed => "owed",
                }
                .to_owned(),
                of_call: from.of_call,
                sorts: from.sorts.iter().map(ToString::to_string).collect(),
                holds: show.top(holds, &[]).1,
            };
            if own {
                given.push(fact);
            } else {
                shared.push(fact);
            }
        }
        let functions = self.functions.iter().map(|(name, body)| {
            let more = show.lifted.get(name).into_iter().flatten();
            let vars: Vec<VarId> = body.vars.iter().chain(more).copied().collect();
            let (takes, is) = show.top(body.is, &vars);
            Function {
                name: name.to_string(),
                sorts: body.sorts.iter().map(ToString::to_string).collect(),
                takes,
                gives: sort_data(&body.func.gives),
                is: vec![is],
            }
        });
        let mut functions: Vec<Function> = functions.collect();
        let mut own = Vec::new();
        for (sorts, func) in open {
            let stated = Function {
                name: func.name.to_string(),
                sorts: sorts.iter().map(ToString::to_string).collect(),
                takes: (func.takes.iter().enumerate())
                    .map(|(nth, sort)| Named {
                        name: format!("{}{}", word(sort), nth + 1),
                        sort: sort_data(sort),
                    })
                    .collect(),
                gives: sort_data(&func.gives),
                is: Vec::new(),
            };
            if func.own {
                own.push(stated);
            } else {
                functions.push(stated);
            }
        }
        let values = self.vars.iter().filter_map(|var| {
            Some(Named {
                name: var.name.as_ref()?.to_string(),
                sort: sort_data(&var.sort),
            })
        });
        let values = values.collect();
        // Each value read more than once is named around what reads it, which
        // makes a term deeper than its nodes are.
        let bodies = functions.iter().chain(&own).flat_map(|one| &one.is);
        let holds = given.iter().chain(&shared).map(|fact| &fact.holds);
        let mut each = std::iter::once(&claim).chain(holds).chain(bodies);
        if each.any(|term| term.deep() > DEEPEST) {
            return Err(format!("it is more than {DEEPEST} terms deep"));
        }
        Ok(Wrote {
            values,
            given,
            shared,
            claim,
            notes,
            lacks,
            families: self.families.into_values().collect(),
            functions,
            own,
            sources: self.sources,
        })
    }

    /// What the question leaves out: its own notes, any fact that had no
    /// meaning, and each computed function with no body it calls.
    fn lacks_of(&mut self, lost: Option<Lacks>, open: &[Declared]) -> Vec<String> {
        let mut lacks = std::mem::take(&mut self.lacks);
        lacks.extend(lost.map(|why| format!("a fact that has no meaning: {why}")));
        for (_, func) in open {
            if self.computed.contains(&func.name) {
                lacks.push(format!("what {} computes", func.name));
            }
        }
        lacks.sort();
        lacks.dedup();
        lacks
    }

    /// Each function no body gives that a term of `roots` calls, as its line
    /// states it, or else as it is called, with the sorts it is of.
    ///
    /// # Errors
    /// One whose line is not read is called at two lists of sorts.
    fn open_called(&self, roots: impl Iterator<Item = Id>) -> Result<Vec<Declared>, String> {
        let mut found: BTreeMap<Name, Declared> = BTreeMap::new();
        for func in roots.flat_map(|root| self.reads_of(root).open) {
            let stated = self.bodiless.get(&func.name);
            if let Some(stated) = stated.or_else(|| self.declared.get(&func.name)) {
                found.insert(Rc::clone(&func.name), stated.clone());
                continue;
            }
            match found.get(&func.name) {
                None => {
                    found.insert(Rc::clone(&func.name), (Vec::new(), func));
                }
                Some((_, held)) if *held == func => {}
                Some(_) => return Err(format!("{} is called at two lists of sorts", func.name)),
            }
        }
        Ok(found.into_values().collect())
    }
}

/// The sort as data.
fn sort_data(sort: &SortOf) -> Sort {
    let boxed = |sort: &Rc<SortOf>| Box::new(sort_data(sort));
    match sort {
        SortOf::Truth => Sort::Truth,
        SortOf::Int => Sort::Int,
        SortOf::Ratio => Sort::Ratio,
        SortOf::Text => Sort::Text,
        SortOf::List(of) => Sort::List { of: boxed(of) },
        SortOf::Set(of) => Sort::Set { of: boxed(of) },
        SortOf::Map(key, held) => Sort::Map {
            key: boxed(key),
            held: boxed(held),
        },
        SortOf::Data(family, args) => Sort::Data {
            family: family.to_string(),
            args: args.iter().map(|one| sort_data(one)).collect(),
        },
        SortOf::Opaque(name) => Sort::Opaque {
            name: name.to_string(),
        },
        SortOf::Failed(_) => Sort::Opaque {
            name: "nothing".to_owned(),
        },
    }
}

/// The names of `sorts`, each a sort known only by its name.
fn opaque_names(sorts: &[Rc<SortOf>]) -> Vec<Name> {
    let name = |sort: &Rc<SortOf>| match &**sort {
        SortOf::Opaque(name) => Some(Rc::clone(name)),
        _ => None,
    };
    sorts.iter().filter_map(name).collect()
}

/// Whether `sort` reads the sort known only as `param`.
fn mentions(sort: &SortOf, param: &Name) -> bool {
    match sort {
        SortOf::Truth | SortOf::Int | SortOf::Ratio | SortOf::Text | SortOf::Failed(_) => false,
        SortOf::Opaque(name) => name == param,
        SortOf::List(of) | SortOf::Set(of) => mentions(of, param),
        SortOf::Map(key, held) => mentions(key, param) || mentions(held, param),
        SortOf::Data(_, args) => args.iter().any(|one| mentions(one, param)),
    }
}

/// Puts in `found` the sort each of `params` stands for where the sort `of`
/// is `at`.
fn matched(
    of: &Rc<SortOf>,
    at: &Rc<SortOf>,
    params: &[Name],
    found: &mut BTreeMap<Name, Rc<SortOf>>,
) {
    match (&**of, &**at) {
        (SortOf::Opaque(name), _) if params.contains(name) => {
            found
                .entry(Rc::clone(name))
                .or_insert_with(|| Rc::clone(at));
        }
        (SortOf::List(of), SortOf::List(at)) | (SortOf::Set(of), SortOf::Set(at)) => {
            matched(of, at, params, found);
        }
        (SortOf::Map(of_key, of_held), SortOf::Map(at_key, at_held)) => {
            matched(of_key, at_key, params, found);
            matched(of_held, at_held, params, found);
        }
        (SortOf::Data(_, of), SortOf::Data(_, at)) => {
            for (of, at) in of.iter().zip(at) {
                matched(of, at, params, found);
            }
        }
        _ => {}
    }
}

/// What turns nodes into terms, naming what one term reads more than once.
struct Showing<'w, 'm> {
    w: &'w Writer<'m>,
    /// The values of the question each function that reads any is given
    /// after its own arguments.
    lifted: BTreeMap<Name, Vec<VarId>>,
    /// The nodes named where a term is now being written.
    named: HashMap<Id, String>,
    /// The names the term now being written binds, in the order it meets
    /// them, so what one function is reads the same in every question.
    binds: HashMap<VarId, String>,
    /// How many names that term has given.
    next: usize,
}

fn index(id: u32) -> usize {
    usize::try_from(id).unwrap_or(usize::MAX)
}

impl<'w, 'm> Showing<'w, 'm> {
    fn of(w: &'w Writer<'m>, lifted: BTreeMap<Name, Vec<VarId>>) -> Showing<'w, 'm> {
        Showing {
            w,
            lifted,
            named: HashMap::new(),
            binds: HashMap::new(),
            next: 0,
        }
    }

    /// Whether `id` reads what is the question's own, itself or through a
    /// function it calls.
    fn is_own(&self, id: Id) -> bool {
        let reads = self.w.reads_of(id);
        reads.own()
            || reads.open.iter().any(|of| self.w.is_questions(of))
            || (reads.bodied.iter()).any(|name| self.lifted.contains_key(name))
    }

    fn name(&mut self, var: VarId) -> Named {
        let Some(of) = self.w.vars.get(index(var)) else {
            return Named {
                name: String::new(),
                sort: Sort::Truth,
            };
        };
        let sort = sort_data(&of.sort);
        let name = match (self.binds.get(&var), &of.name) {
            (Some(bound), _) => bound.clone(),
            (None, Some(name)) => name.to_string(),
            (None, None) => self.bind(var, &of.sort),
        };
        Named { name, sort }
    }

    /// A name the term now being written binds `var`, of `sort`, by.
    fn bind(&mut self, var: VarId, sort: &SortOf) -> String {
        self.next += 1;
        let name = format!("{}{}", word(sort), self.next);
        self.binds.insert(var, name.clone());
        name
    }

    /// The name bound innermost of those `id` reads: where that is bound,
    /// all it reads is.
    fn home(&self, id: Id) -> Option<VarId> {
        self.w.below.get(index(id))?.open.last().copied()
    }

    /// The closed term of `id`, or the one over the names `vars`, with those.
    fn top(&mut self, id: Id, vars: &[VarId]) -> (Vec<Named>, Term) {
        self.binds.clear();
        self.next = 0;
        for var in vars {
            if let Some(of) = self.w.vars.get(index(*var)) {
                self.bind(*var, &of.sort);
            }
        }
        let names = vars.iter().map(|var| self.name(*var)).collect();
        let term = self.scoped(id, &|at| at.is_none_or(|at| vars.contains(&at)));
        (names, term)
    }

    /// The term of `id`, with a name for each value it reads more than once
    /// whose home `here` is.
    fn scoped(&mut self, id: Id, here: &dyn Fn(Option<VarId>) -> bool) -> Term {
        let mut uses: BTreeMap<Id, u32> = BTreeMap::new();
        let mut open = vec![id];
        while let Some(at) = open.pop() {
            if self.named.contains_key(&at) {
                continue;
            }
            if let Some(node) = self.w.at(at) {
                node.children(&mut |child| {
                    let count = uses.entry(child).or_insert(0);
                    *count += 1;
                    if *count == 1 {
                        open.push(child);
                    }
                });
            }
        }
        let shared: Vec<Id> = (uses.into_iter())
            .filter(|(at, count)| {
                *count > 1
                    && (self.w.below.get(index(*at))).is_some_and(|one| one.size >= WORTH_NAMING)
                    && !self.named.contains_key(at)
                    && here(self.home(*at))
            })
            .map(|(at, _)| at)
            .collect();
        let mut lets = Vec::with_capacity(shared.len());
        for at in &shared {
            let value = self.plain(*at);
            self.next += 1;
            let name = format!("v{}", self.next);
            self.named.insert(*at, name.clone());
            lets.push((name, value));
        }
        let then = self.plain(id);
        for at in &shared {
            self.named.remove(at);
        }
        lets.into_iter()
            .rev()
            .fold(then, |then, (name, value)| Term::Let {
                name,
                value: Box::new(value),
                then: Box::new(then),
            })
    }

    fn each(&mut self, ids: &[Id]) -> Vec<Term> {
        ids.iter().map(|one| self.plain(*one)).collect()
    }

    /// The term of `id`, reading by its name what has one.
    fn plain(&mut self, id: Id) -> Term {
        if let Some(name) = self.named.get(&id) {
            return Term::Var { name: name.clone() };
        }
        let arm = |(nth, name): &ArmKey| Arm {
            nth: *nth,
            name: name.to_string(),
        };
        let Some(node) = self.w.at(id) else {
            return Term::Truth { v: false };
        };
        match node {
            Node::Truth(v) => Term::Truth { v: *v },
            Node::Num(n) => Term::Num {
                v: match n.as_int() {
                    Some(int) => int.to_string(),
                    None => format!("{}/{}", n.numer(), n.denom()),
                },
            },
            Node::Text(v) => Term::Text { v: v.to_string() },
            Node::Atom(of, id) => Term::Atom {
                of: of.to_string(),
                id: id.to_string(),
            },
            Node::Var(var) => Term::Var {
                name: self.name(*var).name,
            },
            Node::Op(op, args) => Term::Op {
                op: (*op).to_owned(),
                args: self.each(args),
            },
            Node::Written(sort, args) => Term::Written {
                sort: sort_data(sort),
                args: self.each(args),
            },
            Node::Make(of, sort, args) => Term::Make {
                arm: arm(of),
                sort: sort_data(sort),
                args: self.each(args),
            },
            Node::Part(of, nth, name, value) => Term::Part {
                arm: arm(of),
                nth: *nth,
                name: name.to_string(),
                of: Box::new(self.plain(*value)),
            },
            Node::Is(of, value) => Term::Is {
                arm: arm(of),
                of: Box::new(self.plain(*value)),
            },
            Node::Choose(cases, covers) => Term::Choose {
                cases: (cases.iter())
                    .map(|(when, then)| Choice {
                        when: self.plain(*when),
                        then: self.plain(*then),
                    })
                    .collect(),
                covers: *covers,
            },
            Node::Call(func, args) => {
                let mut args = self.each(args);
                let more = self.lifted.get(&func.name).cloned().unwrap_or_default();
                args.extend(more.into_iter().map(|var| Term::Var {
                    name: self.name(var).name,
                }));
                Term::Call {
                    of: func.name.to_string(),
                    sorts: self.sorts_at(func),
                    args,
                }
            }
            Node::Loop(of) => {
                let over = match &of.over {
                    OverOf::Members(of) => Over::Members {
                        of: Box::new(self.plain(*of)),
                    },
                    OverOf::Values(var, holds) => Over::Values {
                        value: self.name(*var),
                        holds: Box::new(self.scoped(*holds, &|at| at == Some(*var))),
                    },
                    OverOf::Range(low, high) => Over::Range {
                        low: Box::new(self.plain(*low)),
                        high: Box::new(self.plain(*high)),
                    },
                };
                let here = |at: Option<VarId>| at.is_some_and(|at| of.vars.contains(&at));
                Term::Loop {
                    what: of.what,
                    vars: of.vars.iter().map(|var| self.name(*var)).collect(),
                    over,
                    when: of.when.iter().map(|one| self.scoped(*one, &here)).collect(),
                    then: of.then.iter().map(|one| self.scoped(*one, &here)).collect(),
                    down: of.down.to_vec(),
                }
            }
        }
    }

    /// The sorts the function `func` is called at, where it is of any.
    fn sorts_at(&self, func: &FuncAt) -> Vec<Sort> {
        let (sorts, stated) = match (
            self.w.functions.get(&func.name),
            self.w.declared.get(&func.name),
        ) {
            (Some(body), _) => (&body.sorts, &body.func),
            (None, Some((sorts, stated))) => (sorts, stated),
            (None, None) => return Vec::new(),
        };
        let mut found = BTreeMap::new();
        let takes = stated.takes.iter().chain([&stated.gives]);
        for (of, at) in takes.zip(func.takes.iter().chain([&func.gives])) {
            matched(of, at, sorts, &mut found);
        }
        let at = |name: &Name| found.get(name).map_or(Sort::Truth, |sort| sort_data(sort));
        sorts.iter().map(at).collect()
    }
}

impl<'m> Sorts<'m> for Writer<'m> {
    type Sort = Rc<SortOf>;
    type Family = FamilyAt;
    type Unlaid = ();

    fn truth_sort(&mut self) -> Rc<SortOf> {
        Rc::new(SortOf::Truth)
    }

    fn int_sort(&mut self) -> Rc<SortOf> {
        Rc::new(SortOf::Int)
    }

    fn ratio_sort(&mut self) -> Rc<SortOf> {
        Rc::new(SortOf::Ratio)
    }

    fn text_sort(&mut self) -> Rc<SortOf> {
        Rc::new(SortOf::Text)
    }

    fn list_sort(&mut self, of: &Rc<SortOf>) -> Rc<SortOf> {
        Rc::new(SortOf::List(Rc::clone(of)))
    }

    fn set_sort(&mut self, of: &Rc<SortOf>) -> Rc<SortOf> {
        Rc::new(SortOf::Set(Rc::clone(of)))
    }

    fn map_sort(&mut self, key: &Rc<SortOf>, held: &Rc<SortOf>) -> Rc<SortOf> {
        Rc::new(SortOf::Map(Rc::clone(key), Rc::clone(held)))
    }

    fn finite_sort(&mut self, of: Enumerated<'m>) -> Rc<SortOf> {
        let name: Name = of.written().into();
        let arms = of.arms().map(|arm| ArmDecl {
            name: arm.written(),
            parts: Vec::new(),
        });
        let family = Family {
            name: name.to_string(),
            of: 0,
            arms: arms.collect(),
        };
        self.families.entry(Rc::clone(&name)).or_insert(family);
        Rc::new(SortOf::Data(name, Vec::new()))
    }

    fn family(&mut self, of: DeclaredData<'m>, params: &[Rc<SortOf>]) -> FamilyAt {
        FamilyAt {
            name: of.written().into(),
            of: params.len(),
        }
    }

    fn define(
        &mut self,
        of: &FamilyAt,
        parts: DataShape<'m, Rc<SortOf>>,
    ) -> Result<(), Rc<SortOf>> {
        let arms = parts.arms().map(|(arm, parts)| ArmDecl {
            name: arm.written(),
            parts: (parts.iter())
                .map(|(part, sort)| Named {
                    name: part.written(),
                    sort: sort_data(sort),
                })
                .collect(),
        });
        let family = Family {
            name: of.name.to_string(),
            of: of.of,
            arms: arms.collect(),
        };
        self.families.insert(Rc::clone(&of.name), family);
        Ok(())
    }

    fn data_sort(&mut self, of: &FamilyAt, args: &[Rc<SortOf>]) -> (Rc<SortOf>, ()) {
        let sort = SortOf::Data(Rc::clone(&of.name), args.to_vec());
        (Rc::new(sort), ())
    }

    fn lay_out(&mut self, (): (), _: DataShape<'m, Rc<SortOf>>) {}

    fn opaque_sort(&mut self, of: OpaqueSort<'m>) -> Rc<SortOf> {
        Rc::new(SortOf::Opaque(of.written().into()))
    }

    fn failed_sort(&mut self, why: Unmeant<'m>) -> Rc<SortOf> {
        Rc::new(SortOf::Failed(said(why)))
    }
}

impl<'m> Theory<'m> for Writer<'m> {
    type Value = Written;
    type Truth = Written;

    fn answered(&self, _: &Written) -> Readout<EvalValue> {
        Readout::Own
    }

    fn answered_truth(&self, truth: &Written) -> Readout<bool> {
        let known = truth.as_ref().ok().and_then(|id| self.truth(*id));
        known.map_or(Readout::Own, Readout::Known)
    }

    fn truth_of(&mut self, holds: bool) -> Written {
        Ok(self.node(Node::Truth(holds)))
    }

    fn number(&mut self, n: Rational, _: &Rc<SortOf>) -> Written {
        Ok(self.node(Node::Num(n)))
    }

    fn text(&mut self, text: &str, _: &Rc<SortOf>) -> Written {
        Ok(self.node(Node::Text(text.into())))
    }

    fn finite(&mut self, sort: &Rc<SortOf>, arm: ArmAt<'m>) -> Written {
        Ok(self.node(Node::Make(arm_key(arm), Rc::clone(sort), Box::default())))
    }

    fn opaque(&mut self, sort: &Rc<SortOf>, token: Token<'m>) -> Written {
        let value = token.read_back();
        let of = match (&**sort, &value) {
            (SortOf::Opaque(name), _) => Rc::clone(name),
            (SortOf::Failed(why), _) => return Err(Rc::clone(why)),
            // A value of a type parameter that stands for the ints is one.
            (SortOf::Int, ValueOf::Num(n)) => return Ok(self.node(Node::Num(*n))),
            _ => return Err("a value of identity alone, of another sort".into()),
        };
        let id = self.identity(&value)?;
        Ok(self.node(Node::Atom(of, id)))
    }

    fn as_value(&mut self, t: Written) -> Written {
        t
    }

    fn as_truth(&mut self, v: Written) -> Written {
        v
    }

    fn not(&mut self, a: Written) -> Written {
        let a = a?;
        if let Some(holds) = self.truth(a) {
            return self.truth_of(!holds);
        }
        if let Some(Node::Op("not", of)) = self.at(a)
            && let [of] = **of
        {
            return Ok(of);
        }
        Ok(self.node(Node::Op("not", Box::new([a]))))
    }

    fn and(&mut self, a: Written, b: Written) -> Written {
        let (a, b) = (a?, b?);
        Ok(self.join("and", true, a, b))
    }

    fn or(&mut self, a: Written, b: Written) -> Written {
        let (a, b) = (a?, b?);
        Ok(self.join("or", false, a, b))
    }

    fn implies(&mut self, a: Written, b: Written) -> Written {
        let (a, b) = (a?, b?);
        Ok(self.implied(a, b))
    }

    fn iff(&mut self, a: Written, b: Written) -> Written {
        self.op("iff", [a, b])
    }

    fn equal(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        self.op("eq", [a, b])
    }

    fn less(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        self.op("lt", [a, b])
    }

    fn at_most(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        self.op("le", [a, b])
    }

    fn add(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        self.op("add", [a, b])
    }

    fn sub(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        self.op("sub", [a, b])
    }

    fn mul(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        self.op("mul", [a, b])
    }

    fn div(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        self.op("div", [a, b])
    }

    fn neg(&mut self, a: Written, _: &Rc<SortOf>) -> Written {
        self.op("neg", [a])
    }

    fn whole_part(&mut self, v: Written, _: &Rc<SortOf>, _: &Rc<SortOf>) -> Written {
        self.op("whole_part", [v])
    }

    fn union(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        self.op("union", [a, b])
    }

    fn inter(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        self.op("inter", [a, b])
    }

    fn without(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        self.op("without", [a, b])
    }

    fn concat(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        self.op("concat", [a, b])
    }

    fn subset(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        self.op("subset", [a, b])
    }

    fn member(&mut self, v: Written, of: Written, _: &Rc<SortOf>) -> Written {
        self.op("member", [v, of])
    }

    fn list(&mut self, sort: &Rc<SortOf>, items: Vec<Written>) -> Written {
        self.written(sort, items)
    }

    fn set(&mut self, sort: &Rc<SortOf>, items: Vec<Written>) -> Written {
        self.written(sort, items)
    }

    fn empty_map(&mut self, sort: &Rc<SortOf>) -> Written {
        self.written(sort, [])
    }

    fn map(&mut self, sort: &Rc<SortOf>, pairs: Vec<(Written, Written)>) -> Written {
        self.written(sort, pairs.into_iter().flat_map(|(key, held)| [key, held]))
    }

    fn range(&mut self, low: Written, high: Written, _: &Rc<SortOf>) -> Written {
        self.op("range", [low, high])
    }

    fn make(&mut self, sort: &Rc<SortOf>, arm: ArmAt<'m>, parts: Vec<Written>) -> Written {
        let parts = parts.into_iter().collect::<Result<_, Lacks>>()?;
        Ok(self.node(Node::Make(arm_key(arm), Rc::clone(sort), parts)))
    }

    fn part(&mut self, v: Written, part: PartAt<'m>, _: &Rc<SortOf>, _: &Rc<SortOf>) -> Written {
        let v = v?;
        let arm = arm_key(part.arm());
        if let Some(Node::Make(of, _, parts)) = self.at(v)
            && *of == arm
            && let Some(one) = parts.get(part.index())
        {
            return Ok(*one);
        }
        let name = part.written().into();
        Ok(self.node(Node::Part(arm, part.index(), name, v)))
    }

    fn is_arm(&mut self, v: Written, arm: ArmAt<'m>, _: &Rc<SortOf>) -> Written {
        let v = v?;
        let arm = arm_key(arm);
        if let Some(Node::Make(of, ..)) = self.at(v) {
            let holds = *of == arm;
            return self.truth_of(holds);
        }
        Ok(self.node(Node::Is(arm, v)))
    }

    /// An int is the ratio it is.
    fn inject(&mut self, v: Written, _: &Rc<SortOf>, _: &Rc<SortOf>) -> Written {
        v
    }

    /// The value of a function of its own, one for each way it is read.
    fn provide(
        &mut self,
        v: Written,
        from: &Rc<SortOf>,
        to: &Rc<SortOf>,
        at: ProvidedAt,
    ) -> Written {
        let v = v?;
        let model = self.within.model();
        let read_at = at.written(model);
        let read_at = read_at.unwrap_or_else(|| said_sort(from));
        let through = Vec::from_iter(at.interfaces(model)).join(", ");
        let func = Rc::new(FuncAt {
            name: format!("{read_at} through {through} as {}", said_sort(to)).into(),
            takes: vec![Rc::clone(from)],
            gives: Rc::clone(to),
            own: false,
        });
        Ok(self.node(Node::Call(func, Box::new([v]))))
    }

    fn choose(
        &mut self,
        sort: &Rc<SortOf>,
        cases: Vec<(Written, Written)>,
        covers: bool,
    ) -> Written {
        if cases.is_empty() {
            return self.own(sort);
        }
        let mut each = Vec::with_capacity(cases.len());
        let mut covers = covers;
        for (when, then) in cases {
            let when = when?;
            match self.truth(when) {
                Some(false) => {}
                Some(true) => {
                    each.push((when, then?));
                    covers = true;
                    break;
                }
                None => each.push((when, then?)),
            }
        }
        match each[..] {
            [(_, only)] if covers => Ok(only),
            _ => Ok(self.node(Node::Choose(each.into(), covers))),
        }
    }

    fn failed(&mut self, why: Unmeant<'m>, _: &Rc<SortOf>) -> Written {
        Err(said(why))
    }
}

/// Each function the language computes, as an operation of its own. What a
/// node sees, and a name no other is, are the design's to say.
macro_rules! writer_natives {
    ($(
        $(#[$doc:meta])*
        $variant:ident => $method:ident ($first:ident $(, $rest:ident)*) $($reads:ident)?;
    )*) => {
        impl<'m> CoreNatives<'m> for Writer<'m> {
            $( fn $method(
                &mut self,
                $first: Written,
                $($rest: Written,)*
                _: &Rc<SortOf>,
            ) -> Option<Written> {
                if matches!(Op::$variant, Op::Sees | Op::Fresh) {
                    return None;
                }
                Some(self.op(stringify!($method), [$first, $($rest),*]))
            } )*
        }
    };
}

fair_terms::with_computations!(writer_natives);

impl<'m> World<'m> for Writer<'m> {
    type Ranges = Result<Ranged, Rc<str>>;
    type Callee = CalleeOf;
    type Func = Rc<FuncAt>;

    fn fresh(&mut self, sort: &Rc<SortOf>, of: Entity<'m>) -> Written {
        if let SortOf::Failed(why) = &**sort {
            return Err(Rc::clone(why));
        }
        let label = of.profile_label(self.within.model());
        // A const is one value in every question, so it is no value of this
        // one, and a function's body may read it.
        if of.is_const() {
            let func = Rc::new(FuncAt {
                name: label.into(),
                takes: Vec::new(),
                gives: Rc::clone(sort),
                own: false,
            });
            return Ok(self.node(Node::Call(func, Box::default())));
        }
        let name = self.named(&label);
        let var = self.var(Some(name), sort);
        Ok(self.read(var))
    }

    fn assume(&mut self, holds: Written, from: Given<'m>) {
        let from = self.origin(from, Vec::new());
        self.give(from, holds);
    }

    fn under<T>(&mut self, test: Written, read: impl FnOnce(&mut Self) -> T) -> T {
        let Ok(test) = test else {
            return read(self);
        };
        let joined = match self.cases.last().copied() {
            Some(around) => self.join("and", true, around, test),
            None => test,
        };
        self.cases.push(joined);
        let read = read(self);
        self.cases.pop();
        read
    }

    fn whole<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        let cases = std::mem::take(&mut self.cases);
        let bound = std::mem::take(&mut self.bound);
        let inner = self.scopes.split_off(1.min(self.scopes.len()));
        let read = read(self);
        self.scopes.extend(inner);
        self.bound = bound;
        self.cases = cases;
        read
    }

    fn read_open(&mut self, why: ReadOpen<'m>, _: Option<Written>) {
        let said = Plainly(&why.words()).to_string();
        self.notes.push(said);
    }

    fn callee(&mut self, of: Calling<'m>) -> CalleeOf {
        let name: Name = of.written().into();
        if of.reads_state() {
            self.placed.insert(Rc::clone(&name));
        }
        CalleeOf {
            name,
            each: of.of_each_sort(),
            computed: false,
        }
    }

    fn computed_callee(&mut self, of: Calling<'m>) -> CalleeOf {
        let mut callee = self.callee(of);
        callee.computed = true;
        callee
    }

    fn function(&mut self, of: &CalleeOf, takes: &[Rc<SortOf>], gives: &Rc<SortOf>) -> Rc<FuncAt> {
        let name = if of.each {
            named_at(&of.name, takes.iter().chain([gives]))
        } else {
            Rc::clone(&of.name)
        };
        if of.computed {
            self.computed.insert(Rc::clone(&name));
        }
        Rc::new(FuncAt {
            name,
            takes: takes.to_vec(),
            gives: Rc::clone(gives),
            own: false,
        })
    }

    fn declared(&mut self, params: &[Rc<SortOf>], f: &Rc<FuncAt>) {
        let stated = (opaque_names(params), Rc::clone(f));
        self.declared.insert(Rc::clone(&f.name), stated);
    }

    fn apply(&mut self, f: &Rc<FuncAt>, _: CallAt<'m>, args: &[Written]) -> Written {
        let args = args.iter().cloned().collect::<Result<_, Lacks>>()?;
        Ok(self.node(Node::Call(Rc::clone(f), args)))
    }

    /// A call the language computes, or of a function with a body that does
    /// not read the design, is written as a call. What else has a value at
    /// known arguments is known by its value alone.
    fn reads_each_call(&self, of: Callable) -> bool {
        let model = self.within.model();
        let op = match of {
            Callable::Fn(of) => model.vocab().fn_op(of),
            Callable::Method(_) | Callable::Answer(_) => None,
        };
        match op {
            Some(op) => !matches!(op, Op::Sees | Op::Fresh),
            None => {
                model.bodies().sound(of).is_some()
                    && !model.callables_reached(of).any(|reached| {
                        matches!(reached, Callable::Fn(fn_id) if model.vocab().reads_design(fn_id))
                    })
            }
        }
    }

    fn reads_by_law(&self) -> bool {
        true
    }

    fn typed(
        &mut self,
        sort: &Rc<SortOf>,
        value: Written,
        holds: &mut dyn FnMut(&mut Self, &Written) -> Written,
    ) -> Written {
        let value = value?;
        match self.condition(sort, holds)?.1 {
            Condition::Known(holds) => self.truth_of(holds),
            Condition::Named(func) => Ok(self.node(Node::Call(func, Box::new([value])))),
            Condition::Open(_) => holds(self, &Ok(value)),
        }
    }

    /// A call read here is of a function that reads a place, whose value is
    /// its body's at the moment it is called.
    fn call(
        &mut self,
        f: &Rc<FuncAt>,
        at: CallAt<'m>,
        args: Vec<Written>,
        _: &Rc<SortOf>,
        body: &mut dyn FnMut(&mut Self) -> Written,
        contract: &mut dyn FnMut(&mut Self, &Written) -> Written,
    ) -> Written {
        let why = match body(self) {
            Ok(value) => return Ok(value),
            Err(why) => why,
        };
        self.lacks
            .push(format!("the body of a call, which has no meaning: {why}"));
        let applied = self.apply(f, at, &args);
        let promised = contract(self, &applied);
        let from = Origin {
            from: format!("contract({})", f.name).into(),
            footing: Footing::Stated,
            of_call: false,
            sorts: Rc::new([]),
        };
        self.give(from, promised);
        applied
    }

    fn made(&mut self, call: CallAt<'m>, args: Vec<(Written, Rc<SortOf>)>) -> Written {
        let (args, takes): (Vec<Written>, Vec<Rc<SortOf>>) = args.into_iter().unzip();
        // One read with no arguments asks of a call with any.
        let name = format!("the step calls {}", call.calling().written());
        let func = Rc::new(FuncAt {
            name: named_at(&name, &takes),
            takes,
            gives: Rc::new(SortOf::Truth),
            own: true,
        });
        self.apply(&func, call, &args)
    }

    fn gave(
        &mut self,
        call: CallAt<'m>,
        args: Vec<(Written, Rc<SortOf>)>,
        sort: &Rc<SortOf>,
    ) -> Written {
        let (args, takes): (Vec<Written>, Vec<Rc<SortOf>>) = args.into_iter().unzip();
        let name = format!("what the step's call gave: {}", call.calling().written());
        let func = Rc::new(FuncAt {
            name: named_at(&name, takes.iter().chain([sort])),
            takes,
            gives: Rc::clone(sort),
            own: true,
        });
        self.apply(&func, call, &args)
    }

    fn over_items(&mut self, items: Vec<Written>, sort: &Rc<SortOf>) -> Result<Ranged, Rc<str>> {
        let items = items.into_iter().collect::<Result<_, Lacks>>()?;
        Ok(Ranged(RangedOf::Items(items, Rc::clone(sort))))
    }

    fn over_collection(&mut self, of: Written, sort: &Rc<SortOf>) -> Result<Ranged, Rc<str>> {
        let member = match &**sort {
            SortOf::List(of) | SortOf::Set(of) => Rc::clone(of),
            SortOf::Failed(why) => return Err(Rc::clone(why)),
            _ => return Err("a loop over what is no collection".into()),
        };
        Ok(Ranged(RangedOf::Over(OverOf::Members(of?), member)))
    }

    fn over_sort(
        &mut self,
        sort: &Rc<SortOf>,
        _: Unmeant<'m>,
        holds: &mut dyn FnMut(&mut Self, &Written) -> Written,
    ) -> Result<Ranged, Rc<str>> {
        if let SortOf::Failed(why) = &**sort {
            return Err(Rc::clone(why));
        }
        let (var, condition) = self.condition(sort, holds)?;
        let holds = match condition {
            Condition::Known(holds) => self.node(Node::Truth(holds)),
            Condition::Open(holds) => holds,
            Condition::Named(func) => {
                let value = self.node(Node::Var(var));
                self.node(Node::Call(func, Box::new([value])))
            }
        };
        let over = OverOf::Values(var, holds);
        Ok(Ranged(RangedOf::Over(over, Rc::clone(sort))))
    }

    fn over_range(
        &mut self,
        (low, high): (Written, Written),
        _: Option<usize>,
        sort: &Rc<SortOf>,
    ) -> Result<Ranged, Rc<str>> {
        let over = OverOf::Range(low?, high?);
        Ok(Ranged(RangedOf::Over(over, Rc::clone(sort))))
    }

    fn every(
        &mut self,
        over: Result<Ranged, Rc<str>>,
        vars: usize,
        body: &mut dyn FnMut(&mut Self, &[Written]) -> Written,
    ) -> Written {
        self.over_tuples(LoopKind::Every, over, vars, body)
    }

    fn some(
        &mut self,
        over: Result<Ranged, Rc<str>>,
        vars: usize,
        body: &mut dyn FnMut(&mut Self, &[Written]) -> Written,
    ) -> Written {
        self.over_tuples(LoopKind::Some, over, vars, body)
    }

    fn count(
        &mut self,
        over: Result<Ranged, Rc<str>>,
        vars: usize,
        body: &mut dyn FnMut(&mut Self, &[Written]) -> Written,
        _: &Rc<SortOf>,
    ) -> Written {
        self.over_tuples(LoopKind::Count, over, vars, body)
    }

    fn sum(
        &mut self,
        over: Result<Ranged, Rc<str>>,
        body: &mut dyn FnMut(&mut Self, &Written) -> (Option<Written>, Written),
        _: &Rc<SortOf>,
    ) -> Written {
        self.over_each(LoopKind::Sum, over, &mut |w, member| {
            let (when, value) = body(w, member);
            (when, vec![(value, false)])
        })
    }

    fn image(
        &mut self,
        over: Result<Ranged, Rc<str>>,
        body: &mut dyn FnMut(&mut Self, &Written) -> (Option<Written>, Written),
        sort: &Rc<SortOf>,
    ) -> Written {
        let what = match &**sort {
            SortOf::List(_) => LoopKind::List,
            SortOf::Set(_) => LoopKind::Set,
            SortOf::Failed(why) => return Err(Rc::clone(why)),
            _ => return Err("a loop that makes no collection".into()),
        };
        self.over_each(what, over, &mut |w, member| {
            let (when, value) = body(w, member);
            (when, vec![(value, false)])
        })
    }

    fn extreme(
        &mut self,
        over: Result<Ranged, Rc<str>>,
        body: &mut dyn FnMut(&mut Self, &Written) -> (Option<Written>, Written),
        greatest: bool,
        _: &Rc<SortOf>,
    ) -> Written {
        let what = if greatest {
            LoopKind::Greatest
        } else {
            LoopKind::Least
        };
        self.over_each(what, over, &mut |w, member| {
            let (when, value) = body(w, member);
            (when, vec![(value, false)])
        })
    }

    fn first_by(
        &mut self,
        over: Result<Ranged, Rc<str>>,
        keys: &mut dyn FnMut(&mut Self, &Written) -> (Option<Written>, Vec<(Written, bool)>),
        greatest: bool,
        _: &Rc<SortOf>,
    ) -> Written {
        let what = if greatest {
            LoopKind::Last
        } else {
            LoopKind::First
        };
        self.over_each(what, over, keys)
    }

    fn law(
        &mut self,
        params: &[Rc<SortOf>],
        vars: &[Rc<SortOf>],
        body: &mut dyn FnMut(&mut Self, &[Written]) -> (Written, Vec<Vec<Written>>),
        met: bool,
        from: Given<'m>,
    ) -> bool {
        let sorts = opaque_names(params);
        // A law reads no name a binder around it binds.
        let around = std::mem::take(&mut self.bound);
        let cases = std::mem::take(&mut self.cases);
        let names = self.binds(vars);
        self.bound.clone_from(&names);
        self.sorts.clone_from(&sorts);
        self.scopes.push(Scope::default());
        let values: Vec<Written> = names.iter().map(|var| Ok(self.read(*var))).collect();
        let (holds, _) = body(self, &values);
        let inner = self.scopes.pop().unwrap_or_default();
        self.bound = around;
        self.sorts.clear();
        let holds = match (holds, inner.lost) {
            (Ok(holds), None) => holds,
            (Err(why), _) | (Ok(_), Some(why)) => {
                self.cases = cases;
                if met {
                    self.scope().lost.get_or_insert(why);
                }
                return met;
            }
        };
        for (origin, holds) in inner.given {
            let origin = Origin {
                sorts: sorts.clone().into(),
                ..origin
            };
            let holds = self.closed(&names, holds);
            self.give(origin, Ok(holds));
        }
        let defined = (from.footing() == Footing::Defines)
            .then(|| self.body_of(holds, &names))
            .flatten();
        if let Some((func, is)) = defined {
            let body = Body {
                sorts,
                vars: names,
                func: Rc::clone(&func),
                is,
            };
            self.functions.insert(Rc::clone(&func.name), body);
        } else {
            let holds = self.closed(&names, holds);
            let from = self.origin(from, sorts);
            self.give(from, Ok(holds));
        }
        self.cases = cases;
        true
    }
}
