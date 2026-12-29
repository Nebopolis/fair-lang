//! The solver as a domain of fair-interp's one interpretation. The interpreter states what
//! each term, type and step means through `fair_interp::interp`'s traits;
//! [`Solving`] answers each operation with the solver's terms, and keeps
//! what it was given, why a model may break nothing, and the values the interpreter
//! asked it to make. A value of each sort is one term of the solver's sort
//! its [`Encoding`] holds. What a model the solver finds gives is read back
//! by the interpreter, through [`SolverModel`].

use std::cell::Cell;
use std::collections::HashMap;

use indexmap::IndexMap;

use fair_interp::interp::handles::{AskedOfText, DataShape, Entity};
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::interp::theory::World as _;
use fair_sema::model::declared::{Declared, kind};
use fair_solve::{AnySort, Asks, BoolS, Builds, Engine, FnSym, ReadsOf, SeqS, SetS, Sx, Term};

pub(crate) mod across;
mod encoding;
mod family;
mod keeping;
mod lowered;
mod natives;
mod quant;
mod readout;
mod scope;
mod solving;
mod sorts;
mod steps;
mod termless;
mod unlowering;

pub(crate) use encoding::Encoding;
pub(crate) use family::DataFamily;
use family::Families;
pub(crate) use keeping::KeepsCalls;
pub(crate) use lowered::Lowered;
pub(crate) use natives::Native;
pub(crate) use readout::{ModelRead, SolverModel};
pub(crate) use scope::{Guessed, Satisfied, Scope, Source};
pub(crate) use solving::Reflected;
pub(crate) use steps::{Guards, Machine, Taken, WaysOn, ways_on};
pub(crate) use termless::NoTerm;
pub(crate) use unlowering::{Fault, Unlowered};

use crate::verdict::Concluded;

/// What a tactic gives: a verdict that holds or breaks, or why there is none.
pub(crate) type Concluding<'m> = Result<Concluded<'m>, NoTerm<'m>>;

/// A sort of the solver's domain: the encoding of one type.
pub(crate) type Sort<'m, 's> = std::rc::Rc<Encoding<'m, 's>>;

/// The laid-out parts of each data sort, set once by `Sorts::lay_out`.
pub(crate) type DataLayouts<'m, 's> = HashMap<AnySort<'s>, DataShape<'m, Sort<'m, 's>>>;

/// A value of the solver's domain: a term with the sort it is of, or why
/// it has none.
pub(crate) type Value<'m, 's> = Result<Lowered<'m, 's>, NoTerm<'m>>;

/// A truth of the solver's domain, or why it has none.
pub(crate) type Truth<'m, 's> = Result<Sx<'s, BoolS>, NoTerm<'m>>;

/// The key of a variable of the solver: the nth entity the interpreter asked a fresh
/// value of, or the nth value the domain made of its own, which stands
/// for nothing of the design.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum SolverKey {
    /// The entity at this place of [`Solving::entities`].
    Entity(u32),
    /// A value, sort or family the domain made of its own.
    Own(u32),
}

/// The solver as the domain of one goal's interpretation: the engine,
/// what each scope was given, and what the domain keeps of its own. It
/// holds no right to ask the solver, so a binder's body, which the interpreter runs
/// with the domain alone, asks no question.
pub(crate) struct Solving<'m, 'e, 's> {
    engine: &'e mut Engine<'s, SolverKey>,
    /// The interpretation the goal is asked in, whose natives compute the
    /// functions the checker computes.
    within: &'m Interpreted,
    /// What the goal's own scope was given.
    goal: Scope<'m, 's>,
    /// The body of each binder and law the interpreter is interpreting now,
    /// innermost last.
    bodies: Vec<Scope<'m, 's>>,
    /// The body of each call the interpreter is reading now whose givens
    /// the engine holds back, innermost last; outside every binder.
    held: Vec<Scope<'m, 's>>,
    /// Which pass at the goal this is.
    pass: Pass,
    /// What this pass did with the bodies it may hold.
    holding: Holding,
    /// The path to each case the interpreter reads the value of now, innermost last.
    cases: Vec<Case<'s>>,
    /// What reads the value that is looked for, while what is asked of it is read.
    sought: Option<ReadsOf<'s>>,
    /// The path of cases around each call whose body the interpreter reads under none,
    /// outermost first.
    around: Vec<Sx<'s, BoolS>>,
    /// The members each binder open now binds, outermost first: a value
    /// the domain makes inside is a function of them.
    members: Vec<(Term<'s>, fair_solve::Sort<'s>)>,
    /// Each entity the interpreter asked a fresh value of, with its variable, which
    /// [`SolverKey::Entity`] names by its place.
    entities: Vec<(Entity<'m>, Term<'s>)>,
    /// Each function the checker computes, and each function a call of
    /// which has its body held back, as the solver holds it.
    natives: IndexMap<FnSym<'s>, Native<'m, 's>>,
    /// Each value of an opaque sort the interpreter wrote, distinct from the others
    /// of its sort.
    reflected: Vec<Reflected<'m, 's>>,
    /// The function families of the domain's own operations.
    families: Families<'s>,
    /// The laid-out parts of each data sort.
    layouts: DataLayouts<'m, 's>,
    /// Whether the domain is currently lowering the body of a top-level law.
    in_law: bool,
    /// Whether `holds_inside` omitted a pure non-bool function body inside a binder
    /// in this pass; when true, only UNSAT (`Proved`) may settle in `Pass::Held`.
    inside_held: bool,
    /// The next key of the domain's own.
    next: u32,
    /// Start instant of this solver pass when profiling is active.
    profile_started: Option<std::time::Instant>,
    /// Whether lowering stats have already been recorded for this pass.
    profile_lowered: bool,
    /// Shared remaining work budget for this goal across passes and checks.
    work_budget: u64,
    /// What this solver pass started with.
    share: Share,
    /// What the most recent solver query asked: the goal, or one of the
    /// auxiliary questions of its model.
    stage: &'static str,
    /// What stands for each condition asked of texts whose letters are unread.
    unread: HashMap<AskedOfText, FnSym<'s, BoolS>>,
    /// Known finite candidate supersets for ground sets built by comprehensions
    /// or set operations, keyed with the enclosing case guard (if any) under
    /// which the upper-bound axiom holds.
    set_superset: HashMap<Sx<'s, SetS>, SetSuperset<'s>>,
    /// Filtered-set terms whose `within`/`exact` defining axioms have already
    /// been emitted unconditionally at top level (`self.cases.is_empty()`).
    set_filters_given: std::collections::HashSet<Sx<'s, SetS>>,
    /// The images of lists whose laws are given at top level.
    lists_given: std::collections::HashSet<Sx<'s, SeqS>>,
    /// Each range too long to write out, or of an end not known, with how
    /// many members it holds where both are known.
    long_ranges: HashMap<Sx<'s, SetS>, Option<usize>>,
    /// The sort of the tuples of each member sort and count of variables.
    tuple_sorts: HashMap<(fair_solve::Sort<'s>, usize), quant::TupleSort<'s>>,
    /// Nesting depth of deferrable nested refinement asks currently being lowered.
    nested_depth: u32,
    /// Callback querying whether a pure callable's body obligations have all been verified.
    verify_return: &'e dyn Fn(Declared<'m, kind::CallableDecl>) -> bool,
}

type SetSuperset<'s> = (Option<Sx<'s, BoolS>>, Vec<Term<'s>>);

/// The domain of one goal's interpretation with the right to ask its
/// solver: the one place a question is asked.
pub(crate) struct Asking<'m, 'e, 's> {
    asks: Asks<'s>,
    domain: Solving<'m, 'e, 's>,
}

impl<'m, 'e, 's> Asking<'m, 'e, 's> {
    /// The domain the interpreter interprets the goal over.
    pub(crate) fn domain(&mut self) -> &mut Solving<'m, 'e, 's> {
        &mut self.domain
    }

    /// Whether each body is read in place.
    pub(crate) fn is_whole(&self) -> bool {
        self.domain.pass == Pass::Whole
    }

    /// Whether the goal is asked the first way, with the least said of it.
    pub(crate) fn is_first(&self) -> bool {
        self.domain.share.texts == Texts::Opaque
    }
}

/// A pass at one goal.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Pass {
    /// The body of each call the engine may hold back held until a model
    /// needs it.
    Held,
    /// Every body read in place, as each goal was asked before bodies
    /// were held.
    Whole,
}

impl Pass {
    /// Short label for profiling and tracing.
    pub(crate) const fn label(self) -> &'static str {
        match self {
            Pass::Held => "held",
            Pass::Whole => "whole",
        }
    }
}

/// What a pass did with the bodies it may hold, the least first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Holding {
    /// It read no call whose body it may hold: it read every body in place.
    Untried,
    /// It read one, and held none: each was read again in place.
    Tried,
    /// It held one.
    Held,
}

/// What a goal is asked for.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Seeks {
    /// Whether it holds, or what breaks it.
    Verdict,
    /// What shows it alone: a part of the design is left unread, so values
    /// that break it may be ones the design rules out.
    Proof,
    /// Whether answers meet a contract. The first time tells less of what they rest
    /// on, so the last says more.
    Answers,
}

/// What an answer of the solver's domain comes to.
pub(crate) trait Settles {
    /// Whether it is final as a pass with bodies held gives it: a verdict,
    /// or an error of the design it rests on.
    fn settles(&self) -> bool;

    /// Whether it is values that break the goal.
    fn breaks(&self) -> bool {
        false
    }
}

impl Settles for Concluding<'_> {
    fn settles(&self) -> bool {
        self.as_ref().err().is_none_or(NoTerm::settles)
    }

    fn breaks(&self) -> bool {
        matches!(self, Ok(Concluded::Breaks(_)))
    }
}

impl<T> Settles for Result<Option<T>, NoTerm<'_>> {
    fn settles(&self) -> bool {
        self.as_ref().err().is_none_or(NoTerm::settles)
    }
}

impl Settles for Result<Satisfied<'_>, NoTerm<'_>> {
    fn settles(&self) -> bool {
        self.as_ref().err().is_none_or(NoTerm::settles)
    }
}

impl Settles for Taken<'_> {
    fn settles(&self) -> bool {
        match self {
            Taken::Maybe(why) => why.settles(),
            Taken::Always | Taken::Can | Taken::Never => true,
        }
    }
}

/// What `ask` says of one goal in the interpretation `within`, drawing from
/// and deducting spent work against the goal's shared `work_budget`. It is
/// asked with the body of each call the engine may hold held back. Where that
/// held one and is not final, or tried to hold one and held none, it is asked
/// again with every body read in place. Both passes are asked in a first part
/// of the budget with the letters of each text whose type asks something of it
/// unread, as most rules hold whatever they are. Where the goal reads such a
/// text, values that break it are sought next among a few texts of its type.
/// Both are asked in the rest with the letters read, where the goal reads such
/// a text, or the first part, or the share of it one way of asking had, ran out.
/// With `seeks` a proof, values that break the goal say nothing, so they do not
/// keep it from being asked again. Where it seeks answers, most of the work is the
/// first part, and no few texts stand for all.
pub(crate) fn solving<'m, T: Settles>(
    within: &'m Interpreted,
    work_budget: &Cell<u64>,
    (seeks, tells): (Seeks, Tells),
    verify_return: &dyn Fn(Declared<'m, kind::CallableDecl>) -> bool,
    ask: impl for<'e, 's> Fn(&mut Asking<'m, 'e, 's>) -> T,
) -> T {
    let total = work_budget.get();
    let first = match seeks {
        Seeks::Verdict | Seeks::Proof => total.div_ceil(FIRST_PART),
        Seeks::Answers => total - total / ANSWERS_REST,
    };
    let share = Share::new(first, Texts::Opaque, tells);
    let (early, spent) = in_passes(within, (share, seeks), verify_return, &ask);
    let mut remaining = total - first + spent.left;
    work_budget.set(remaining);
    let is_final = |said: &T| said.settles() && !(seeks == Seeks::Proof && said.breaks());
    let says_more = seeks == Seeks::Answers || spent.has_text;
    let is_short = spent.left == 0 || spent.fell_short || says_more;
    if is_final(&early) || !is_short || remaining == 0 {
        return early;
    }
    if spent.has_text && seeks == Seeks::Verdict {
        let part = remaining.div_ceil(FIRST_PART);
        let share = Share::new(part, Texts::Sampled, tells);
        let (sampled, spent) = in_passes(within, (share, seeks), verify_return, &ask);
        remaining = remaining - part + spent.left;
        work_budget.set(remaining);
        if is_final(&sampled) || remaining == 0 {
            return sampled;
        }
    }
    let share = Share::new(remaining, Texts::Read, tells);
    let (late, spent) = in_passes(within, (share, seeks), verify_return, &ask);
    work_budget.set(spent.left);
    late
}

/// The part of a goal's work both passes are asked in before the last time:
/// one in this many. A pass that would spend all the work so leaves the other
/// its turn.
const FIRST_PART: u64 = 4;

/// The part of the work left for the last time where answers are sought, most of
/// which the first time finds: one in this many.
const ANSWERS_REST: u64 = 3;

/// The part of the work where answers are sought that the pass with bodies held has:
/// one in this many.
const HELD_PART: u64 = 3;

/// The part of its work that a pass where answers are sought may build terms with while
/// it reads what is asked: one in this many. What takes more leaves too little work to
/// find one.
const BUILDING_PART: u64 = 4;

/// What a search states of a model that is none. Each says more than the one
/// before it, and what one settles soon another may not settle at all.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tells {
    /// The value of a call at the arguments the model has, and the elements of
    /// a list.
    Values,
    /// What a list is by what the lists it is joined of or cut from are known to
    /// be, too.
    Lists,
    /// A hypothesis, a law or a definition that fails of the value of a call,
    /// too, where one does.
    Statements,
    /// What is said of each value of a type, too, of the values that its calls have in
    /// the question before any other.
    Fitting,
}

/// How a pass reads what a type asks of a text.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Texts {
    /// As one truth that tells nothing of the letters: what holds so holds of
    /// the letters too, and a value found so may be none of its type.
    Opaque,
    /// As that the text is one of a few of its type: a value found so is one,
    /// and what holds so may not hold of others.
    Sampled,
    /// As the type says it.
    Read,
}

/// The work one pass is given.
struct Share {
    work: u64,
    /// How many terms it may build while it reads what is asked.
    building: u64,
    /// Whether a way of asking the goal ran out of its share of it, so more
    /// could tell more, whatever the ways after it say.
    fell_short: bool,
    /// How it reads each text whose type asks something of it.
    texts: Texts,
    /// Whether the goal reads such a text.
    has_text: bool,
    /// How its searches tell a call with a wrong value.
    tells: Tells,
}

impl Share {
    const fn new(work: u64, texts: Texts, tells: Tells) -> Self {
        Self {
            work,
            building: work,
            fell_short: false,
            texts,
            has_text: false,
            tells,
        }
    }

    /// That what holds with the texts read so holds of every text.
    fn shows(&self) -> Result<(), NoTerm<'static>> {
        match self.texts {
            Texts::Sampled if self.has_text => Err(NoTerm::LESS_STATED),
            Texts::Sampled | Texts::Read | Texts::Opaque => Ok(()),
        }
    }

    /// Whether the texts a model gives are of their types.
    fn is_met(&self) -> bool {
        self.texts != Texts::Opaque || !self.has_text
    }
}

/// What asking came to of its budget.
struct Spent {
    /// How much work is left.
    left: u64,
    /// Whether a way of asking ran out of its share of it.
    fell_short: bool,
    /// Whether the goal reads a text whose type asks something of it.
    has_text: bool,
}

/// What `ask` says in the pass with bodies held, or, where that is not final,
/// in the one with each read in place, and what came of the work of `share`. Where
/// answers are sought the first has a part of the work alone, since an answer is read
/// off only where each body is read in place.
fn in_passes<'m, T: Settles>(
    within: &'m Interpreted,
    (share, seeks): (Share, Seeks),
    verify_return: &dyn Fn(Declared<'m, kind::CallableDecl>) -> bool,
    ask: &impl for<'e, 's> Fn(&mut Asking<'m, 'e, 's>) -> T,
) -> (T, Spent) {
    let (texts, tells) = (share.texts, share.tells);
    if seeks == Seeks::Answers {
        let of = |work: u64| Share {
            building: work / BUILDING_PART,
            ..Share::new(work, texts, tells)
        };
        let first = share.work / HELD_PART;
        let rest = share.work - first;
        let (held, _, spent) = asked(within, Pass::Held, of(first), verify_return, ask);
        let left = spent.left + rest;
        if held.settles() {
            return (held, Spent { left, ..spent });
        }
        let (whole, _, spent) = asked(within, Pass::Whole, of(left), verify_return, ask);
        return (whole, spent);
    }
    let (held, holding, spent) = asked(within, Pass::Held, share, verify_return, ask);
    match holding {
        Holding::Untried => return (held, spent),
        Holding::Held if held.settles() => return (held, spent),
        Holding::Held | Holding::Tried if spent.left == 0 => return (held, spent),
        Holding::Held | Holding::Tried => {}
    }
    let share = Share::new(spent.left, texts, tells);
    let (whole, _, after) = asked(within, Pass::Whole, share, verify_return, ask);
    let spent = Spent {
        left: after.left,
        fell_short: spent.fell_short || after.fell_short,
        has_text: spent.has_text || after.has_text,
    };
    (whole, spent)
}

/// What `ask` says in the pass `pass`, what it did with the bodies it may hold,
/// and what came of the work of `share`.
fn asked<'m, T>(
    within: &'m Interpreted,
    pass: Pass,
    share: Share,
    verify_return: &dyn Fn(Declared<'m, kind::CallableDecl>) -> bool,
    ask: &impl for<'e, 's> Fn(&mut Asking<'m, 'e, 's>) -> T,
) -> (T, Holding, Spent) {
    let profiling = crate::profile::is_active();
    let (answer, holding, spent) = Engine::with(|engine, asks| {
        if profiling {
            engine.enable_profiling();
        }
        if share.tells != Tells::Values {
            engine.read_lists_as_known();
        }
        if matches!(share.tells, Tells::Statements | Tells::Fitting) {
            engine.tell_by_statements();
        }
        if share.tells == Tells::Fitting {
            engine.fit_statements();
        }
        let domain = Solving {
            engine,
            within,
            goal: Scope::default(),
            bodies: Vec::new(),
            held: Vec::new(),
            pass,
            holding: Holding::Untried,
            cases: Vec::new(),
            sought: None,
            around: Vec::new(),
            members: Vec::new(),
            entities: Vec::new(),
            natives: IndexMap::new(),
            reflected: Vec::new(),
            families: Families::default(),
            layouts: HashMap::new(),
            in_law: false,
            inside_held: false,
            next: 0,
            profile_started: profiling.then(std::time::Instant::now),
            profile_lowered: false,
            work_budget: share.work,
            share,
            stage: scope::GOAL,
            unread: HashMap::new(),
            set_superset: HashMap::new(),
            set_filters_given: std::collections::HashSet::new(),
            lists_given: std::collections::HashSet::new(),
            long_ranges: HashMap::new(),
            tuple_sorts: HashMap::new(),
            nested_depth: 0,
            verify_return,
        };
        let mut asking = Asking { asks, domain };
        let answer = ask(&mut asking);
        let spent = Spent {
            left: asking.domain.work_budget,
            fell_short: asking.domain.share.fell_short || asking.domain.is_spent(),
            has_text: asking.domain.share.has_text,
        };
        (answer, asking.domain.holding, spent)
    });
    #[cfg(test)]
    tests::PASSES.with(|passes| passes.borrow_mut().push((pass, holding)));
    (answer, holding, spent)
}

/// A binder's body gets the whole domain back, so the interpreter's body closures
/// run inside it.
impl<'s> Builds<'s, SolverKey> for Solving<'_, '_, 's> {
    fn engine(&mut self) -> &mut Engine<'s, SolverKey> {
        self.engine
    }
}

/// The path of cases that something is read under.
#[derive(Clone, Copy)]
struct Case<'s> {
    /// All of it, under which what the interpreter gives there holds.
    whole: Sx<'s, BoolS>,
    /// What of it the domain's own definitions there hold under, and all that reads
    /// nothing of a value that is looked for: all but what is asked of that value. None
    /// where that is nothing.
    own: Option<Sx<'s, BoolS>>,
}

impl<'m, 's> Solving<'m, '_, 's> {
    /// A key of the domain's own, unlike every other.
    fn own_key(&mut self) -> SolverKey {
        let key = SolverKey::Own(self.next);
        self.next += 1;
        key
    }

    /// The scope the interpreter is interpreting in now.
    fn scope(&mut self) -> &mut Scope<'m, 's> {
        match self.bodies.last_mut() {
            Some(body) => body,
            None => self.held.last_mut().unwrap_or(&mut self.goal),
        }
    }

    /// Gives the current scope `holds` for `from` under the innermost path
    /// of `cases`, so the solver enters it only once that path holds.
    fn give(&mut self, from: Source<'m>, holds: Truth<'m, 's>) {
        let from = if self.nested_depth > 0
            && matches!(
                from,
                Source::Built | Source::ImageFilter | Source::ImageInto
            ) {
            Source::NestedBuilt
        } else if self.nested_depth > 0 && matches!(from, Source::Within { .. }) {
            Source::Within { is_nested: true }
        } else {
            from
        };
        let holds = holds.map(|holds| {
            if !from.is_own() && self.reads_sought(holds.into()) != Some(false) {
                return self.cased(holds);
            }
            match self.cases.last().and_then(|case| case.own) {
                Some(under) => self.engine.implies(under, holds),
                None => holds,
            }
        });
        self.scope().give(from, holds);
    }

    /// Whether `term` reads the value that is looked for. None where none is, or where
    /// what stands for it is no variable.
    fn reads_sought(&mut self, term: Term<'s>) -> Option<bool> {
        let sought = self.sought.as_mut()?;
        Some(sought.reads(self.engine, term))
    }

    /// Notes that this pass reads a call whose body it tries to hold.
    fn tried_holding(&mut self) {
        self.holding = self.holding.max(Holding::Tried);
    }

    /// `holds` under the innermost path of `cases`.
    fn cased(&mut self, holds: Sx<'s, BoolS>) -> Sx<'s, BoolS> {
        match self.cases.last().copied() {
            Some(under) => self.engine.implies(under.whole, holds),
            None => holds,
        }
    }

    /// Whether the path to one of the cases now read is `test`.
    fn is_under(&self, test: Sx<'s, BoolS>) -> bool {
        self.cases.iter().any(|case| case.whole == test)
    }

    /// Holds back what the body of a call gave in `held` under no case,
    /// with `same`, that the call's application `applied` is the body's
    /// value: the engine enters it only where a model needs it. The scope
    /// around takes the body's pins and doubts, the givens a verdict cites,
    /// and all of it where the engine cannot hold it, each under the path of
    /// cases the call is read under. Whether it was held.
    fn hold_back(&mut self, held: Scope<'m, 's>, applied: Term<'s>, same: Truth<'m, 's>) -> bool {
        let given = held.release(self.scope());
        let (kept, cited): (Vec<_>, Vec<_>) =
            given.into_iter().partition(|(from, _)| from.holds_back());
        for (from, holds) in cited {
            self.give(from, Ok(holds));
        }
        if let Ok(same) = same {
            let parts: Vec<Sx<'s, BoolS>> = (kept.iter().map(|(_, holds)| *holds))
                .chain([same])
                .collect();
            let defines = self.engine.and(&parts);
            let held = (self.engine.closed(defines))
                .and_then(|defines| self.engine.held(applied, defines));
            if held.is_ok() {
                self.holding = Holding::Held;
                return true;
            }
        }
        for (from, holds) in kept {
            self.give(from, Ok(holds));
        }
        self.give(Source::Built, same);
        false
    }

    /// Gives the scope around, under the path of cases the call is read
    /// under, all that a body read under no case gave in `held`.
    fn release(&mut self, held: Option<Scope<'m, 's>>) {
        if let Some(held) = held {
            for (from, holds) in held.release(self.scope()) {
                self.give(from, Ok(holds));
            }
        }
    }

    /// Whether the interpreter is interpreting the body of a binder or a law.
    fn inside(&self) -> bool {
        !self.bodies.is_empty()
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::cell::{Cell, RefCell};

    use super::{Holding, Pass};

    thread_local! {
        /// Each pass this thread made at a goal, in order, with what it did
        /// with the bodies it may hold.
        pub(crate) static PASSES: RefCell<Vec<(Pass, Holding)>> =
            const { RefCell::new(Vec::new()) };
        /// The asks this thread made of the questions its goals asked again
        /// and again, each counted once.
        pub(crate) static ASKS: Cell<usize> = const { Cell::new(0) };
    }

    /// Runs `f` with test pass/ask counters temporarily saved and restored on exit or unwind.
    pub(crate) fn pause_counters<R>(f: impl FnOnce() -> R) -> R {
        struct Restore(Vec<(Pass, Holding)>, usize);
        impl Drop for Restore {
            fn drop(&mut self) {
                PASSES.with(|p| *p.borrow_mut() = std::mem::take(&mut self.0));
                ASKS.with(|a| a.set(self.1));
            }
        }
        let _guard = Restore(
            PASSES.with(|p| std::mem::take(&mut *p.borrow_mut())),
            ASKS.with(|a| a.replace(0)),
        );
        f()
    }
}
