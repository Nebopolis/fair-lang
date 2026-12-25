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
    OpaqueSort, PartAt, ReadOpen, Token, Unmeant, UnmeantKind,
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
        todo!()
    }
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
        todo!()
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
    ids: HashMap<Node, Id>,
    vars: Vec<Var>,
    names: HashMap<String, u32>,
    sources: BTreeMap<String, Given<'m>>,
    families: BTreeMap<Name, Family>,
    functions: BTreeMap<Name, Body>,
    /// The functions no body gives, as their lines state them, each with the
    /// sorts it is of.
    declared: BTreeMap<Name, (Vec<Name>, Rc<FuncAt>)>,
    /// The functions whose value rests on a place at the moments their names
    /// say.
    placed: BTreeSet<Name>,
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
}

fn said(why: Unmeant<'_>) -> Lacks {
    todo!()
}

fn arm_key(arm: ArmAt<'_>) -> ArmKey {
    todo!()
}

/// A sort, written out.
fn said_sort(sort: &SortOf) -> String {
    todo!()
}

/// The word a sort's values are named by.
fn word(sort: &SortOf) -> String {
    todo!()
}

impl<'m> Writer<'m> {
    /// A domain for one question of the design `within` interprets.
    #[must_use]
    pub(crate) fn over(within: &'m Interpreted) -> Writer<'m> {
        todo!()
    }

    fn node(&mut self, node: Node) -> Id {
        todo!()
    }

    /// How many terms deep the deepest one written is.
    fn deepest(&self) -> usize {
        todo!()
    }

    fn at(&self, id: Id) -> Option<&Node> {
        todo!()
    }

    fn truth(&self, id: Id) -> Option<bool> {
        todo!()
    }

    fn op(&mut self, op: &'static str, args: impl IntoIterator<Item = Written>) -> Written {
        todo!()
    }

    /// `a` joined to `b` by `op`, of which `unit` says nothing and its
    /// opposite says all.
    fn join(&mut self, op: &'static str, unit: bool, a: Id, b: Id) -> Id {
        todo!()
    }

    fn implied(&mut self, a: Id, b: Id) -> Id {
        todo!()
    }

    /// A name `word` begins that no other of the question is.
    fn named(&mut self, word: &str) -> Name {
        todo!()
    }

    fn var(&mut self, name: Option<Name>, sort: &Rc<SortOf>) -> VarId {
        todo!()
    }

    /// A name a binder binds for each of `sorts`. One bound inside another
    /// comes after it.
    fn binds(&mut self, sorts: &[Rc<SortOf>]) -> Vec<VarId> {
        todo!()
    }

    fn read(&mut self, var: VarId) -> Id {
        todo!()
    }

    /// A value of `sort` that nothing else says of what it is: one value,
    /// or one for each tuple of what the binders open bind.
    fn own(&mut self, sort: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn scope(&mut self) -> &mut Scope {
        todo!()
    }

    /// Where the fact `given`, of `sorts`, comes from.
    fn origin(&mut self, given: Given<'m>, sorts: Vec<Name>) -> Origin {
        todo!()
    }

    /// Gives the scope `holds` for `from`, where the cases being read hold.
    fn give(&mut self, from: Origin, holds: Written) {
        todo!()
    }

    /// What `read` gives with `vars` bound over `over`. What it was given of
    /// them holds of every member, and is given around.
    fn bound<T>(
        &mut self,
        over: &OverOf,
        vars: &[VarId],
        read: impl FnOnce(&mut Self) -> Result<T, Lacks>,
    ) -> Result<T, Lacks> {
        todo!()
    }

    /// The loop of the truth `holds` over the tuples of `vars`.
    fn quantified(&mut self, what: LoopKind, over: OverOf, vars: &[VarId], holds: Id) -> Id {
        todo!()
    }

    /// The members `items`, of `sort`, each at its place.
    fn over_written(&mut self, items: Vec<Id>, sort: &Rc<SortOf>) -> OverOf {
        todo!()
    }

    /// A list, a set or a map of `sort` written out.
    fn written(&mut self, sort: &Rc<SortOf>, items: impl IntoIterator<Item = Written>) -> Written {
        todo!()
    }

    /// What `body` holds of each tuple of `left` more of `items`.
    fn tuples(
        &mut self,
        (items, left): (&[Id], usize),
        bound: &mut Vec<Written>,
        body: &mut dyn FnMut(&mut Self, &[Written]) -> Written,
        out: &mut Vec<Id>,
    ) -> Result<(), Lacks> {
        todo!()
    }

    fn over_tuples(
        &mut self,
        what: LoopKind,
        over: Result<Ranged, Lacks>,
        count: usize,
        body: &mut dyn FnMut(&mut Self, &[Written]) -> Written,
    ) -> Written {
        todo!()
    }

    /// The loop that makes `what` of what `body` reads of one member: the
    /// condition it is taken under, and its value or its keys.
    fn over_each(
        &mut self,
        what: LoopKind,
        over: Result<Ranged, Lacks>,
        body: &mut dyn FnMut(&mut Self, &Written) -> Looped,
    ) -> Written {
        todo!()
    }

    /// The name of the value `value`, known only by identity.
    fn identity(&self, value: &EvalValue) -> Result<Name, Lacks> {
        todo!()
    }

    /// The function whose body `holds` says it is of `vars`, where it says so.
    fn body_of(&self, holds: Id, vars: &[VarId]) -> Option<(Rc<FuncAt>, Id)> {
        todo!()
    }

    /// What `id` reads of the question and of its functions.
    fn reads_of(&self, id: Id) -> Reads {
        todo!()
    }

    /// The values of the question each function with a body reads, itself or
    /// through what it calls, where it reads any. They are arguments of it
    /// after its own, in the order it reads them, which is the same in every
    /// question.
    ///
    /// # Errors
    /// A function that rests on no place reads one, or a function reads what
    /// the question's step calls, so another question can give it another
    /// body.
    fn lifted(&self) -> Result<BTreeMap<Name, Vec<VarId>>, String> {
        todo!()
    }

    /// What `holds` says of any value of `sort`, as a function of its own
    /// named by what it says, so a type every fact of a question reads is
    /// written once.
    fn condition(
        &mut self,
        sort: &Rc<SortOf>,
        holds: &mut dyn FnMut(&mut Self, &Written) -> Written,
    ) -> Result<(VarId, Condition), Lacks> {
        todo!()
    }

    /// That `holds` holds of every value of each of `vars`.
    fn closed(&mut self, vars: &[VarId], holds: Id) -> Id {
        todo!()
    }

    /// What was written, with `claim` the claim the question asks about.
    ///
    /// # Errors
    /// Why the claim has no meaning, in a reader's words.
    pub(crate) fn wrote(mut self, claim: Written) -> Result<Wrote<'m>, String> {
        todo!()
    }

    /// Each function no body gives that a term of `roots` calls, as its line
    /// states it, or else as it is called, with the sorts it is of.
    ///
    /// # Errors
    /// One whose line is not read is called at two lists of sorts.
    fn open_called(&self, roots: impl Iterator<Item = Id>) -> Result<Vec<Declared>, String> {
        todo!()
    }
}

/// The sort as data.
fn sort_data(sort: &SortOf) -> Sort {
    todo!()
}

/// The names of `sorts`, each a sort known only by its name.
fn opaque_names(sorts: &[Rc<SortOf>]) -> Vec<Name> {
    todo!()
}

/// Whether `sort` reads the sort known only as `param`.
fn mentions(sort: &SortOf, param: &Name) -> bool {
    todo!()
}

/// Puts in `found` the sort each of `params` stands for where the sort `of`
/// is `at`.
fn matched(
    of: &Rc<SortOf>,
    at: &Rc<SortOf>,
    params: &[Name],
    found: &mut BTreeMap<Name, Rc<SortOf>>,
) {
    todo!()
}

/// What turns nodes into terms, naming what one term reads more than once.
struct Showing<'w, 'm> {
    w: &'w Writer<'m>,
    /// The values of the question each function that reads any is given
    /// after its own arguments.
    lifted: BTreeMap<Name, Vec<VarId>>,
    /// For each node, the names it reads that a binder around it binds.
    open: Vec<Rc<BTreeSet<VarId>>>,
    /// For each node, how many nodes it is written out.
    size: Vec<u64>,
    /// The nodes named where a term is now being written.
    named: HashMap<Id, String>,
    /// The names the term now being written binds, in the order it meets
    /// them, so what one function is reads the same in every question.
    binds: HashMap<VarId, String>,
    /// How many names that term has given.
    next: usize,
}

fn index(id: u32) -> usize {
    todo!()
}

impl<'w, 'm> Showing<'w, 'm> {
    fn of(w: &'w Writer<'m>, lifted: BTreeMap<Name, Vec<VarId>>) -> Showing<'w, 'm> {
        todo!()
    }

    /// Whether `id` reads what is the question's own, itself or through a
    /// function it calls.
    fn is_own(&self, id: Id) -> bool {
        todo!()
    }

    fn name(&mut self, var: VarId) -> Named {
        todo!()
    }

    /// A name the term now being written binds `var`, of `sort`, by.
    fn bind(&mut self, var: VarId, sort: &SortOf) -> String {
        todo!()
    }

    /// The name bound innermost of those `id` reads: where that is bound,
    /// all it reads is.
    fn home(&self, id: Id) -> Option<VarId> {
        todo!()
    }

    /// The closed term of `id`, or the one over the names `vars`, with those.
    fn top(&mut self, id: Id, vars: &[VarId]) -> (Vec<Named>, Term) {
        todo!()
    }

    /// The term of `id`, with a name for each value it reads more than once
    /// whose home `here` is.
    fn scoped(&mut self, id: Id, here: &dyn Fn(Option<VarId>) -> bool) -> Term {
        todo!()
    }

    fn each(&mut self, ids: &[Id]) -> Vec<Term> {
        todo!()
    }

    /// The term of `id`, reading by its name what has one.
    fn plain(&mut self, id: Id) -> Term {
        todo!()
    }

    /// The sorts the function `func` is called at, where it is of any.
    fn sorts_at(&self, func: &FuncAt) -> Vec<Sort> {
        todo!()
    }
}

impl<'m> Sorts<'m> for Writer<'m> {
    type Sort = Rc<SortOf>;
    type Family = FamilyAt;
    type Unlaid = ();

    fn truth_sort(&mut self) -> Rc<SortOf> {
        todo!()
    }

    fn int_sort(&mut self) -> Rc<SortOf> {
        todo!()
    }

    fn ratio_sort(&mut self) -> Rc<SortOf> {
        todo!()
    }

    fn text_sort(&mut self) -> Rc<SortOf> {
        todo!()
    }

    fn list_sort(&mut self, of: &Rc<SortOf>) -> Rc<SortOf> {
        todo!()
    }

    fn set_sort(&mut self, of: &Rc<SortOf>) -> Rc<SortOf> {
        todo!()
    }

    fn map_sort(&mut self, key: &Rc<SortOf>, held: &Rc<SortOf>) -> Rc<SortOf> {
        todo!()
    }

    fn finite_sort(&mut self, of: Enumerated<'m>) -> Rc<SortOf> {
        todo!()
    }

    fn family(&mut self, of: DeclaredData<'m>, params: &[Rc<SortOf>]) -> FamilyAt {
        todo!()
    }

    fn define(
        &mut self,
        of: &FamilyAt,
        parts: DataShape<'m, Rc<SortOf>>,
    ) -> Result<(), Rc<SortOf>> {
        todo!()
    }

    fn data_sort(&mut self, of: &FamilyAt, args: &[Rc<SortOf>]) -> (Rc<SortOf>, ()) {
        todo!()
    }

    fn lay_out(&mut self, (): (), _: DataShape<'m, Rc<SortOf>>) {
        todo!()
    }

    fn opaque_sort(&mut self, of: OpaqueSort<'m>) -> Rc<SortOf> {
        todo!()
    }

    fn failed_sort(&mut self, why: Unmeant<'m>) -> Rc<SortOf> {
        todo!()
    }
}

impl<'m> Theory<'m> for Writer<'m> {
    type Value = Written;
    type Truth = Written;

    fn answered(&self, _: &Written) -> Readout<EvalValue> {
        todo!()
    }

    fn answered_truth(&self, truth: &Written) -> Readout<bool> {
        todo!()
    }

    fn truth_of(&mut self, holds: bool) -> Written {
        todo!()
    }

    fn number(&mut self, n: Rational, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn text(&mut self, text: &str, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn finite(&mut self, sort: &Rc<SortOf>, arm: ArmAt<'m>) -> Written {
        todo!()
    }

    fn opaque(&mut self, sort: &Rc<SortOf>, token: Token<'m>) -> Written {
        todo!()
    }

    fn as_value(&mut self, t: Written) -> Written {
        todo!()
    }

    fn as_truth(&mut self, v: Written) -> Written {
        todo!()
    }

    fn not(&mut self, a: Written) -> Written {
        todo!()
    }

    fn and(&mut self, a: Written, b: Written) -> Written {
        todo!()
    }

    fn or(&mut self, a: Written, b: Written) -> Written {
        todo!()
    }

    fn implies(&mut self, a: Written, b: Written) -> Written {
        todo!()
    }

    fn iff(&mut self, a: Written, b: Written) -> Written {
        todo!()
    }

    fn equal(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn less(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn at_most(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn add(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn sub(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn mul(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn div(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn neg(&mut self, a: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn whole_part(&mut self, v: Written, _: &Rc<SortOf>, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn union(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn inter(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn without(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn concat(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn subset(&mut self, a: Written, b: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn member(&mut self, v: Written, of: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn list(&mut self, sort: &Rc<SortOf>, items: Vec<Written>) -> Written {
        todo!()
    }

    fn set(&mut self, sort: &Rc<SortOf>, items: Vec<Written>) -> Written {
        todo!()
    }

    fn empty_map(&mut self, sort: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn map(&mut self, sort: &Rc<SortOf>, pairs: Vec<(Written, Written)>) -> Written {
        todo!()
    }

    fn range(&mut self, low: Written, high: Written, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn make(&mut self, sort: &Rc<SortOf>, arm: ArmAt<'m>, parts: Vec<Written>) -> Written {
        todo!()
    }

    fn part(&mut self, v: Written, part: PartAt<'m>, _: &Rc<SortOf>, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn is_arm(&mut self, v: Written, arm: ArmAt<'m>, _: &Rc<SortOf>) -> Written {
        todo!()
    }

    /// An int is the ratio it is. A provider's value read as its interface's
    /// is the value of a function of its own.
    fn inject(&mut self, v: Written, from: &Rc<SortOf>, to: &Rc<SortOf>) -> Written {
        todo!()
    }

    fn choose(
        &mut self,
        sort: &Rc<SortOf>,
        cases: Vec<(Written, Written)>,
        covers: bool,
    ) -> Written {
        todo!()
    }

    fn failed(&mut self, why: Unmeant<'m>, _: &Rc<SortOf>) -> Written {
        todo!()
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
        todo!()
    }

    fn assume(&mut self, holds: Written, from: Given<'m>) {
        todo!()
    }

    fn under<T>(&mut self, test: Written, read: impl FnOnce(&mut Self) -> T) -> T {
        todo!()
    }

    fn whole<T>(&mut self, read: impl FnOnce(&mut Self) -> T) -> T {
        todo!()
    }

    fn read_open(&mut self, why: ReadOpen<'m>, _: Option<Written>) {
        todo!()
    }

    fn read_unstated(&mut self, why: ReadOpen<'m>) {
        todo!()
    }

    fn callee(&mut self, of: Calling<'m>) -> CalleeOf {
        todo!()
    }

    fn computed_callee(&mut self, of: Calling<'m>) -> CalleeOf {
        todo!()
    }

    fn function(&mut self, of: &CalleeOf, takes: &[Rc<SortOf>], gives: &Rc<SortOf>) -> Rc<FuncAt> {
        todo!()
    }

    fn declared(&mut self, params: &[Rc<SortOf>], f: &Rc<FuncAt>) {
        todo!()
    }

    fn apply(&mut self, f: &Rc<FuncAt>, _: CallAt<'m>, args: &[Written]) -> Written {
        todo!()
    }

    /// A call the language computes, or of a function with a body, is
    /// written as a call. What else has a value at known arguments is known
    /// by its value alone.
    fn reads_each_call(&self, of: Callable) -> bool {
        todo!()
    }

    fn reads_by_law(&self) -> bool {
        todo!()
    }

    fn typed(
        &mut self,
        sort: &Rc<SortOf>,
        value: Written,
        holds: &mut dyn FnMut(&mut Self, &Written) -> Written,
    ) -> Written {
        todo!()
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
        todo!()
    }

    fn made(&mut self, call: CallAt<'m>, args: Vec<(Written, Rc<SortOf>)>) -> Written {
        todo!()
    }

    fn gave(
        &mut self,
        call: CallAt<'m>,
        args: Vec<(Written, Rc<SortOf>)>,
        sort: &Rc<SortOf>,
    ) -> Written {
        todo!()
    }

    fn over_items(&mut self, items: Vec<Written>, sort: &Rc<SortOf>) -> Result<Ranged, Rc<str>> {
        todo!()
    }

    fn over_collection(&mut self, of: Written, sort: &Rc<SortOf>) -> Result<Ranged, Rc<str>> {
        todo!()
    }

    fn over_sort(
        &mut self,
        sort: &Rc<SortOf>,
        _: Unmeant<'m>,
        holds: &mut dyn FnMut(&mut Self, &Written) -> Written,
    ) -> Result<Ranged, Rc<str>> {
        todo!()
    }

    fn over_range(
        &mut self,
        (low, high): (Written, Written),
        _: Option<usize>,
        sort: &Rc<SortOf>,
    ) -> Result<Ranged, Rc<str>> {
        todo!()
    }

    fn every(
        &mut self,
        over: Result<Ranged, Rc<str>>,
        vars: usize,
        body: &mut dyn FnMut(&mut Self, &[Written]) -> Written,
    ) -> Written {
        todo!()
    }

    fn some(
        &mut self,
        over: Result<Ranged, Rc<str>>,
        vars: usize,
        body: &mut dyn FnMut(&mut Self, &[Written]) -> Written,
    ) -> Written {
        todo!()
    }

    fn count(
        &mut self,
        over: Result<Ranged, Rc<str>>,
        vars: usize,
        body: &mut dyn FnMut(&mut Self, &[Written]) -> Written,
        _: &Rc<SortOf>,
    ) -> Written {
        todo!()
    }

    fn sum(
        &mut self,
        over: Result<Ranged, Rc<str>>,
        body: &mut dyn FnMut(&mut Self, &Written) -> (Option<Written>, Written),
        _: &Rc<SortOf>,
    ) -> Written {
        todo!()
    }

    fn image(
        &mut self,
        over: Result<Ranged, Rc<str>>,
        body: &mut dyn FnMut(&mut Self, &Written) -> (Option<Written>, Written),
        sort: &Rc<SortOf>,
    ) -> Written {
        todo!()
    }

    fn extreme(
        &mut self,
        over: Result<Ranged, Rc<str>>,
        body: &mut dyn FnMut(&mut Self, &Written) -> (Option<Written>, Written),
        greatest: bool,
        _: &Rc<SortOf>,
    ) -> Written {
        todo!()
    }

    fn first_by(
        &mut self,
        over: Result<Ranged, Rc<str>>,
        keys: &mut dyn FnMut(&mut Self, &Written) -> (Option<Written>, Vec<(Written, bool)>),
        greatest: bool,
        _: &Rc<SortOf>,
    ) -> Written {
        todo!()
    }

    fn law(
        &mut self,
        params: &[Rc<SortOf>],
        vars: &[Rc<SortOf>],
        body: &mut dyn FnMut(&mut Self, &[Written]) -> (Written, Vec<Vec<Written>>),
        met: bool,
        from: Given<'m>,
    ) -> bool {
        todo!()
    }
}
