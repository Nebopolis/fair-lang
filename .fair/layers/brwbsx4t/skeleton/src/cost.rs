//! The check of what a command reads, which std.cost declares: `cost`.
//! For each function or op `via cost.budget`, what its body reads is a sum
//! of products of factors, which fair-interp's reckoner gives. In each
//! state the design allows, a factor a limit in force bounds stands for
//! that limit, and for nothing where a constant bounds it. A product that
//! multiplies a factor twice is a blowup, and one with a factor past the
//! budget's ceiling reads past its budget. A limit a guard keeps until
//! some step breaks it is dropped, and where a factor falls back from it
//! to a weaker limit, the state's cost rests on that step: a regime. The
//! calls a body makes to other services are a second measure of the same
//! reading, judged against the budget's call ceiling the same way, and
//! against a constant number of calls where they draw on a quota, run
//! under a time limit, or go on after the caller stops waiting.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Cited, CitedText, DeclaredCode, NodePath, Severity};
use fair_deliver::FindingCites;
use fair_interp::cost::{
    Arms, Bound, Choice, Guard, Magnitude, Measure, Most, Product, Reckoner, Reckoning, Unit,
};
use fair_interp::eval::Eval;
use fair_interp::growth::{Ceiling, Class, Factor, Growth, Monomial, Width};
use fair_interp::limit::Limit;
use fair_lang_base::Rational;
use fair_names::symbols::{Callable, ConstId, Group as _, ParamId, Sym, VariantId};
use fair_prove::{Decision, KeepsLimit, Prover};
use fair_sema::model::declared::{Any, Declared, kind};
use fair_sema::model::handles::StepRef;
use fair_sema::model::lines::AttrRef;
use fair_sema::model::value::ModelNoValue;
use fair_syntax::NodeRef;

use crate::check::Report;
use crate::codes::CostCode;
use crate::finding::Found;
use crate::items::CheckRoles;
use crate::layer::Cx;
use crate::within::Subject;

/// How much more a factor may hold after a step breaks the limit a
/// state's guard implies.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Multiple {
    /// The limit left is of a larger class: many times what the guard implies.
    Unbounded,
    /// Both limits are of one class, the one left known to be the larger.
    Bounded,
    /// Both limits are of one class, in no order the design states.
    Unordered,
}

fair_base::words!(Multiple: fair_deliver::FindingCites {
    Multiple::Unbounded => ["an unbounded multiple"],
    Multiple::Bounded => ["a bounded multiple, the limit left the larger"],
    Multiple::Unordered => ["a multiple of two limits in no known order"],
});

/// A factor of a product whose limit in a state some step breaks, and the
/// limit it falls back to.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Regime {
    of: Factor,
    factor: CitedText<Cited>,
    assumed: CitedText<Cited>,
    left: CitedText<Cited>,
    stated: CitedText<Cited>,
    broken: CitedText<Cited>,
    /// Whether the step check found that the step breaks the limit,
    /// rather than leaving it unsettled.
    settled: bool,
    multiple: Multiple,
}

fair_base::words!(Regime: fair_deliver::FindingCites {
    Regime { factor, assumed, left, stated, broken, settled: true, multiple, .. } => [
        then(factor), " at most ", then(assumed), " as ", then(stated), " limits it, then ", then(left),
        " after ", then(broken), " breaks that limit: ", then(multiple),
    ],
    Regime { factor, assumed, left, stated, broken, settled: false, multiple, .. } => [
        then(factor), " at most ", then(assumed), " as ", then(stated), " limits it, then ", then(left),
        " where ", then(broken), " may break that limit, which the step check did not settle: ",
        then(multiple),
    ],
});

/// What makes a reading a finding, the costliest first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Breach {
    /// It multiplies a factor twice.
    Blowup,
    /// It reads, or makes calls that grow with, a factor past its budget's ceiling.
    OverBudget,
    /// Its calls on a quota grow with a factor.
    Rate,
    /// Its calls under a time limit grow with a factor, so it cannot finish for a large input.
    Unfinished,
    /// Within its budget, it rests on a limit a step breaks, with an unbounded multiple.
    Regime,
    /// Its calls grow with a factor and go on after its caller stops waiting.
    Outlives,
}

impl Breach {
    /// Each breach, in the order std.cost's `tolerate` declares their fields.
    const ALL: [Breach; 6] = match Breach::Blowup {
        // A breach added fails to compile here until the list holds it.
        Breach::Blowup
        | Breach::OverBudget
        | Breach::Regime
        | Breach::Rate
        | Breach::Unfinished
        | Breach::Outlives => [
            Breach::Blowup,
            Breach::OverBudget,
            Breach::Regime,
            Breach::Rate,
            Breach::Unfinished,
            Breach::Outlives,
        ],
    };

    /// The code of its finding.
    const fn code(self) -> CostCode {
        todo!()
    }

    /// How much its finding weighs where no tolerance accepts it.
    const fn severity(self) -> Severity {
        todo!()
    }

    /// The field of `cost.tolerate` that names the fields whose factors it accepts in this.
    const fn role<'m>(self, roles: &CheckRoles<'m>) -> Declared<'m, kind::Field> {
        todo!()
    }
}

/// Its word, its finding's code and its field of `cost.tolerate`:
/// `blowup`, `over_budget`, `rate`, `unfinished`, `regime` or `outlives`.
impl std::fmt::Display for Breach {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

/// How much a command's reads matter, as the cost check weighs them, the
/// costliest first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum CostGrade {
    /// A finding past any tolerance.
    Breach(Breach),
    /// A finding that tolerances accept.
    Tolerated,
    /// Within its budget.
    InBudget,
}

/// Its word: its breach's, `tolerated` or `in_budget`.
impl std::fmt::Display for CostGrade {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        todo!()
    }
}

/// What the cost check reads of one command `via cost.budget`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CommandCost {
    /// The command's node.
    pub node: NodeRef,
    /// The command.
    pub command: NodePath,
    /// Its place among every command, 1 the costliest: by its grade, the
    /// highest power of a factor its worst product multiplies, how widely
    /// that product reads, its factors and the order of magnitude its hints
    /// state. Commands no order tells apart share one.
    pub rank: usize,
    /// What the check weighs of it, none where it calls what reads rows not
    /// known or has no meaning the check reads.
    pub weighed: Option<Weighed>,
}

/// A command's grade, the worst product of the judgment that sets it, and
/// the worst product against its budget of each other unit.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Weighed {
    /// Its grade, the costliest of its findings'.
    pub grade: CostGrade,
    /// What the worst product of the judgment that sets its grade and rank counts.
    pub unit: Unit,
    /// That product's factors, each with its power, the function whose
    /// calls it counts where it counts calls, and the state it is read in.
    pub worst: CitedText<Cited>,
    /// How many factors that product multiplies, each as often as its power.
    pub factors: u32,
    /// The order of magnitude of that product the hints state, where they state one.
    pub magnitude: Option<i64>,
    /// The worst product against its budget of each other unit it spends,
    /// rows first, in the same words.
    pub others: Vec<(Unit, CitedText<Cited>)>,
    /// The regimes that product rests on.
    pub regimes: Vec<Regime>,
    /// Why each tolerance that accepts that product's finding does.
    pub tolerated: Vec<String>,
}

/// A rate limit a `cost.quota` states, as a finding names it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Quota {
    /// Its declaration.
    at: Sym,
    name: NodePath,
    of: NodePath,
    scope: String,
    shared: String,
    /// The most calls it allows in each span, a hint, where it states one:
    /// the number and the span, in words.
    most: Option<(String, String)>,
}

fair_base::words!(Quota: fair_deliver::FindingCites {
    Quota { name, of, scope, shared, most: None, .. } => [
        cite(name), ", a rate limit of ", cite(of), " counted per ", text(scope), " and shared by ",
        text(shared),
    ],
    Quota { name, of, scope, shared, most: Some((most, per)), .. } => [
        cite(name), ", a rate limit of ", cite(of), " counted per ", text(scope), " and shared by ",
        text(shared), ", about ", text(most), " calls each ", text(per),
    ],
});

/// A breach of a command's worst reading, with why each tolerance that accepts it does.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Breached {
    breach: Breach,
    command: NodePath,
    /// What the reading counts.
    unit: Unit,
    /// The factors that make the breach.
    makers: CitedText<Cited>,
    /// What the reading is judged against: its budget's ceiling, its quota
    /// or its time limit, and nothing where its calls go on after its
    /// caller stops waiting.
    against: CitedText<FindingCites>,
    /// The reading.
    worst: CitedText<Cited>,
    /// The regimes it rests on: for a regime, those with an unbounded multiple.
    regimes: Vec<Regime>,
    tolerated: Vec<String>,
}

/// What the cost check finds of a command `via cost.budget`.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Cost {
    /// In some state its worst reading makes a breach.
    Breach(Breached),
    /// A function's or an op's `cost.tolerate` names a field whose factor
    /// makes no breach of its kind in any product it covers, or names none.
    Stale {
        command: NodePath,
        unmet: CitedText<Cited>,
    },
    /// It calls a function or op whose reads are not known, or it is an
    /// op with no `cost.runs`, where `callee` is none.
    Unknown {
        command: NodePath,
        callee: Option<NodePath>,
    },
    /// Its body or budget has no meaning the check reads.
    Undecided {
        command: NodePath,
        why: CitedText<Cited>,
    },
    /// A field's `cost.union` joins no fields as a union does, so the
    /// field is a factor of its own.
    Union { field: NodePath },
}

impl Found for Cost {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }

    fn grade(&self) -> Option<Severity> {
        todo!()
    }
}

/// What a command does with `unit`, in a finding's words.
const fn spends(unit: Unit) -> &'static str {
    todo!()
}

fair_base::words!(Cost: fair_deliver::FindingCites {
    Cost::Breach(Breached { breach: Breach::Blowup, command, unit, makers, worst, regimes, tolerated, .. }) => [
        cite(command), " ", text(spends(*unit)), " ", then(makers), " more than once in one product: ",
        then(worst),
        each(regimes, "", |regime| ["; ", then(regime)]),
        each(tolerated, "", |why| ["; tolerated: ", text(why)]),
    ],
    Cost::Breach(Breached { breach: Breach::OverBudget, command, unit, makers, against, worst, regimes, tolerated }) => [
        cite(command), " ", text(spends(*unit)), " ", then(makers), ", past its budget of ", then(against),
        ": ", then(worst),
        each(regimes, "", |regime| ["; ", then(regime)]),
        each(tolerated, "", |why| ["; tolerated: ", text(why)]),
    ],
    Cost::Breach(Breached { breach: Breach::Regime, command, unit: Unit::Rows, regimes, tolerated, .. }) => [
        cite(command), "'s cost rests on a limit a step breaks: ",
        each(regimes, "; ", |regime| [then(regime)]),
        each(tolerated, "", |why| ["; tolerated: ", text(why)]),
    ],
    Cost::Breach(Breached { breach: Breach::Regime, command, unit: Unit::Calls, regimes, tolerated, .. }) => [
        cite(command), "'s calls rest on a limit a step breaks: ",
        each(regimes, "; ", |regime| [then(regime)]),
        each(tolerated, "", |why| ["; tolerated: ", text(why)]),
    ],
    Cost::Breach(Breached { breach: Breach::Rate, command, makers, against, worst, tolerated, .. }) => [
        cite(command), " makes calls that grow with ", then(makers), " on ", then(against),
        ", so a large input can exhaust it: ", then(worst),
        each(tolerated, "", |why| ["; tolerated: ", text(why)]),
    ],
    Cost::Breach(Breached { breach: Breach::Unfinished, command, makers, against, worst, tolerated, .. }) => [
        cite(command), " makes calls that grow with ", then(makers), " under its clock.limit of ",
        then(against), ", so it cannot finish for a large input: ", then(worst),
        each(tolerated, "", |why| ["; tolerated: ", text(why)]),
    ],
    Cost::Breach(Breached { breach: Breach::Outlives, command, makers, worst, tolerated, .. }) => [
        cite(command), " makes calls that grow with ", then(makers),
        " and go on after its caller stops waiting, so each retry or reload adds a whole copy: ",
        then(worst),
        each(tolerated, "", |why| ["; tolerated: ", text(why)]),
    ],
    Cost::Stale { command, unmet } => [
        "the cost.tolerate of ", cite(command), " is stale: ", then(unmet),
    ],
    Cost::Unknown { command, callee: Some(callee) } => [
        cite(command), " calls ", cite(callee),
        ", whose reads are not known: it has no body and no cost.uses or cost.runs that reads, or it calls itself",
    ],
    Cost::Unknown { command, callee: None } => [
        cite(command), " has no cost.runs, so the rows it reads are not known",
    ],
    Cost::Undecided { command, why } => [
        "what ", cite(command), " reads is not settled: ", then(why),
    ],
    Cost::Union { field } => [
        "the size of ", cite(field), " is not settled: its cost.union's over is no collection ",
        "field of its own record, or its of no field of the records over holds, so it is a factor ",
        "of its own",
    ],
});

/// The arms of the type of an enum field, parameter or const, in order.
fn arms(cx: &Cx<'_>, choice: Choice) -> Option<Box<[VariantId]>> {
    todo!()
}

/// A state as a reader reads it: each enum value `under` names, with the
/// arms it holds in `state`.
fn said_state(cx: &Cx<'_>, state: &Guard, under: &Guard) -> CitedText<Cited> {
    todo!()
}

/// A sum of monomials: each product a size may stand for.
type Sum = BTreeSet<Monomial>;

/// `a` times `b`: each product of one of `a`'s and one of `b`'s.
fn times(a: &Sum, b: &Sum) -> Sum {
    todo!()
}

/// The limits that hold in one state, and what each factor stands for there.
struct State<'s, 'm> {
    growth: &'s Growth<'m>,
    held: Vec<&'s Bound>,
    /// The ceiling whose factors stand for themselves, where resolving stops at them.
    ceiling: Option<&'s Ceiling>,
}

impl State<'_, '_> {
    /// What `factor` stands for: the least of the limits that bound it,
    /// through no factor in `open` again, where it stands for that one,
    /// else itself, as it does where the ceiling admits it.
    fn resolved(&self, factor: Factor, open: &mut Vec<Factor>) -> Sum {
        todo!()
    }

    /// What a limit stands for: one row for a number, and for a sum what
    /// each of its products does.
    fn most(&self, most: &Most, open: &mut Vec<Factor>) -> Sum {
        todo!()
    }

    /// What `size` stands for: each factor of it, less what a number bounds, resolved.
    fn product(&self, size: &Monomial, open: &mut Vec<Factor>) -> Sum {
        todo!()
    }

    /// `size` with each product of several factors a number bounds taken out.
    fn uncapped(&self, size: &Monomial) -> Monomial {
        todo!()
    }

    /// How small a sum reads, least first: how widely its widest product
    /// reads, then how many factors that multiplies.
    fn order(&self, sum: &Sum) -> (Width, u32) {
        todo!()
    }

    /// The class of `factor` in this state.
    fn class_of(&self, factor: Factor) -> Class {
        todo!()
    }

    /// The class of a limit of `factor`.
    fn most_class(&self, factor: Factor, most: &Most) -> Class {
        todo!()
    }

    /// Whether `bound`, a dropped limit of `factor`, is tighter than what
    /// is left of it: of a lower class, or of its class where the limit
    /// left is not shown to be at most it.
    fn tightens(&self, factor: Factor, bound: &Bound) -> bool {
        todo!()
    }

    /// The tightest limit that bounds `factor`, where one does.
    fn limit(&self, factor: Factor) -> Option<&Bound> {
        todo!()
    }
}

/// A command `via cost.budget`: the declaration it is, the function whose
/// body it runs, and its budget.
struct Command<'m> {
    declared: Declared<'m, Any>,
    body: Option<Declared<'m, kind::CallableDecl>>,
    budget: AttrRef<'m>,
}

impl Command<'_> {
    /// What it reads, as `weighed` weighs it, ranked later.
    fn cost(&self, weighed: Option<Weighed>) -> CommandCost {
        todo!()
    }

    /// Its finding where the check reads no reckoning of it: it is an op
    /// with no `cost.runs`, or its body has no meaning the check reads, as
    /// `unmeant` says.
    fn unread(&self, unmeant: Option<ModelNoValue<'_>>, out: &mut Report<'_, '_>) {
        todo!()
    }

    /// The functions and ops whose tolerances cover all it reads: itself, and the function whose body it runs.
    fn covers(&self) -> impl Iterator<Item = Sym> {
        todo!()
    }
}

/// Each function and op `via cost.budget`, an op by the function its
/// `cost.runs` names. A function with no body is one only where it carries
/// a budget of its own, as one around it budgets the bodies it holds.
fn commands<'m>(cx: &'m Cx<'m>, reckoner: &Reckoner<'m>) -> Vec<Command<'m>> {
    todo!()
}

/// The ceiling of `command`'s budget of `unit`: that of the nearest
/// budget in effect on it that states its `within` or `all` of the unit,
/// else a constant's. None where one of them has no value the check reads,
/// its `within` names neither a field nor a record, or a budget states both.
fn ceiling<'m>(
    cx: &'m Cx<'m>,
    eval: &mut Eval<'m>,
    growth: &Growth<'m>,
    (command, unit): (&Command<'m>, Unit),
) -> Option<Ceiling> {
    todo!()
}

/// What the check reads of each function `via cost.call` and each `cost.quota`.
struct Calls {
    /// Each function `via cost.call` that names a quota, with the quota.
    quota_of: BTreeMap<Sym, Sym>,
    /// Each quota the design declares whose fields the check reads.
    quotas: BTreeMap<Sym, Quota>,
}

impl Calls {
    /// What `cx`'s model states of its quotas, and of the calls that draw
    /// on each as `reckoner` reads them.
    fn of<'m>(cx: &'m Cx<'m>, reckoner: &Reckoner<'m>) -> Calls {
        todo!()
    }

    /// The quota the calls `measure` counts draw on, where they draw on one.
    fn quota(&self, measure: Measure) -> Option<&Quota> {
        todo!()
    }
}

/// A span of `ms` milliseconds in words: in seconds where it is whole seconds.
fn millis(ms: Rational) -> String {
    todo!()
}

/// What `command`'s calls run under: its time limit, where a `clock.limit`
/// is in effect on it, in words, and whether a `clock.cancel` in effect on
/// it states that they go on after its caller stops waiting.
fn waits<'m>(
    cx: &'m Cx<'m>,
    eval: &mut Eval<'m>,
    command: &Command<'m>,
) -> (Option<CitedText<Cited>>, bool) {
    todo!()
}

/// A function's or an op's `cost.tolerate`: why its cost is fine, and the
/// fields whose factors it accepts in each finding.
struct Tolerance<'m> {
    on: Declared<'m, Any>,
    at: AttrRef<'m>,
    why: String,
    names: Vec<(Breach, Declared<'m, kind::Field>)>,
}

impl Tolerance<'_> {
    /// Its finding where it names no field, or a field whose place among
    /// its names is not in `met`: none where each it names is.
    fn stale(&self, met: &BTreeSet<(Sym, usize)>) -> Option<Cost> {
        todo!()
    }
}

/// Each function's and op's `cost.tolerate`, by the function or op; none
/// where its why has no value the check reads.
fn tolerances<'m>(cx: &'m Cx<'m>, eval: &mut Eval<'m>) -> BTreeMap<Sym, Tolerance<'m>> {
    todo!()
}

/// The calls of one function `via cost.call` that a handler makes, as the
/// load check reads a flow's fan-out.
#[derive(Clone, Debug)]
pub(crate) struct Site {
    /// The service or op they are calls to.
    pub(crate) to: Sym,
    /// Their worst product, in words.
    pub(crate) calls: CitedText<Cited>,
    /// Whether they grow with a factor, rather than a constant bounding them.
    pub(crate) grows: bool,
    /// The quota they draw on, where they draw on one.
    pub(crate) quota: Option<Quota>,
}

/// The calls the function an op runs makes, where the cost check weighs it.
#[derive(Clone, Debug)]
pub(crate) struct Handler {
    /// Each function `via cost.call` it calls.
    pub(crate) sites: Vec<Site>,
    /// Its time limit in words, where its calls go on after its caller stops waiting.
    pub(crate) outlives: Option<CitedText<Cited>>,
}

/// Each op with a `cost.runs` whose function the cost check weighs, with
/// the calls that function makes.
#[derive(Default)]
pub(crate) struct Handlers(BTreeMap<Sym, Handler>);

impl Handlers {
    /// Each op with a `cost.runs` that is among `weighed`, each command
    /// weighed by its symbol, or whose function is: the op's own where it
    /// is a command, so its own time limit and cancellation apply.
    fn ran<'m>(
        cx: &'m Cx<'m>,
        reckoner: &Reckoner<'m>,
        weighed: &BTreeMap<Sym, Handler>,
    ) -> Handlers {
        todo!()
    }

    /// The calls a call of `op` makes, where its `cost.runs` function is weighed.
    pub(crate) fn of(&self, op: Sym) -> Option<&Handler> {
        todo!()
    }
}

/// Each function and op `via cost.budget` that reads a product with a
/// factor twice or past its budget's ceiling in some state the design
/// allows, whose cost rests on a limit a step breaks, or that calls a
/// function whose reads are not known. What each command reads, ranked,
/// and the calls each op's weighed `cost.runs` function makes.
pub(crate) fn check<'m>(cx: &'m Cx<'m>, out: &mut Report<'_, '_>) -> (Vec<CommandCost>, Handlers) {
    todo!()
}

/// What a command's work is judged against: its budget's ceiling of each
/// unit, rows first, none where one states none the check reads, its time
/// limit in words where it has one, and whether its calls go on after its
/// caller stops waiting.
struct Ceilings {
    budgets: Option<Vec<(Unit, Ceiling)>>,
    limit: Option<CitedText<Cited>>,
    outlives: bool,
}

/// What a command's place among every command rests on, the costliest
/// least: its grade, the highest power of a factor its worst product
/// multiplies, how widely that reads, its factors and its order of magnitude.
type Place = (
    CostGrade,
    Reverse<u32>,
    Reverse<Width>,
    Reverse<u32>,
    Reverse<Option<i64>>,
);

/// Each command's cost with its rank, the unweighed last.
fn rank(mut weighed: Vec<(CommandCost, Option<Place>)>) -> Vec<CommandCost> {
    todo!()
}

/// A limit some machine's step does not keep, as the check reads it.
struct Dropped<'m> {
    /// The bounds it states.
    bounds: Vec<Bound>,
    /// The case whose guard states it.
    stated: StepRef<'m>,
    /// The step that does not keep it.
    broken: StepRef<'m>,
    /// Whether the step check found that the step breaks it, rather than
    /// leaving it unsettled.
    settled: bool,
    /// Whether it is the limit its case states for the states it applies
    /// in, and so a state's own limit.
    own: bool,
}

/// The limits guards keep: the bounds of those each step of every machine
/// keeps, and each the check drops.
struct Limits<'m> {
    kept: Vec<Bound>,
    dropped: Vec<Dropped<'m>>,
}

impl<'m> Limits<'m> {
    /// The limits of `proposed` that bound a factor in `read`, each asked
    /// across each step of each machine with the others assumed, and
    /// dropped where a step does not keep it, until each one left is kept.
    fn inferred(
        cx: &'m Cx<'m>,
        proposed: Vec<(Limit<'m>, Vec<Bound>)>,
        read: &BTreeSet<Factor>,
    ) -> Limits<'m> {
        todo!()
    }

    /// The regimes of a product of `factors` in `state`: for each factor,
    /// the tightest limit a dropped guard states of it there, one held
    /// under conditions where there is one, where the factor falls back to
    /// a limit no tighter, with how much more it may hold.
    fn regimes(
        &self,
        state: &State<'_, '_>,
        guard: &Guard,
        factors: &[Factor],
        growth: &Growth<'_>,
        cite: impl Fn(&Most) -> CitedText<Cited>,
    ) -> Vec<Regime> {
        todo!()
    }

    /// Whether a limit the step check left unsettled bounds a factor of
    /// `factors` in `state`, tighter than what is left of it.
    fn unsettled(&self, state: &State<'_, '_>, guard: &Guard, factors: &[Factor]) -> bool {
        todo!()
    }
}

/// Whether `small` is at most `big` by the limits in force: both numbers
/// in order, the same limit, or a limit that bounds the one by the other.
fn at_most(state: &State<'_, '_>, small: &Most, big: &Most) -> bool {
    todo!()
}

/// A product read in one state, with what it stands for and what it rests on.
struct Reading<'a> {
    size: Monomial,
    /// What it counts.
    measure: Measure,
    /// What it is judged against, which says what its breaches are.
    against: Against<'a>,
    state: Guard,
    /// The guard the product is read under, whose fields its state shows.
    under: Guard,
    /// Its factors past the budget's ceiling.
    past: Vec<Factor>,
    /// Those the ceiling does not admit once, past it however often read.
    over: Vec<Factor>,
    regimes: Vec<Regime>,
    /// Whether it rests on a limit the step check left unsettled.
    unsettled: bool,
}

impl<'a> Reading<'a> {
    /// The reading of a body that reads no rows, judged `against`.
    fn none(against: Against<'a>) -> Reading<'a> {
        todo!()
    }

    /// How costly it is, the costliest greatest: its highest power, then
    /// whether it reads past its budget, then its unbounded multiples,
    /// then how widely it reads and how many factors it multiplies.
    fn order(&self, growth: &Growth<'_>) -> (u32, bool, usize, Width, u32) {
        todo!()
    }

    /// The regimes it rests on with an unbounded multiple.
    fn unbounded(&self) -> impl Iterator<Item = &Regime> {
        todo!()
    }

    /// Each breach it has with the factor that makes it, the costliest
    /// first: each factor it multiplies twice, each the budget does not
    /// admit once, and each of its regimes with an unbounded multiple; or,
    /// where it is judged against a constant for a reason of its own, each
    /// factor past the constant.
    fn breaches(&self) -> Vec<(Breach, Factor)> {
        todo!()
    }

    /// What makes it a finding, where it is one: its costliest breach, and
    /// the factors that make that one.
    fn breach(&self) -> Option<(Breach, Vec<Factor>)> {
        todo!()
    }

    /// Why each of `covering` that accepts a breach of it does, where
    /// together they accept each of its breaches, a blowup's at most twice;
    /// none where it is no finding or they do not. Each field of theirs
    /// whose factor makes a breach of the kind it names goes into `met`.
    fn tolerated(
        &self,
        covering: &[&Tolerance<'_>],
        growth: &Growth<'_>,
        met: &mut BTreeSet<(Sym, usize)>,
    ) -> Option<Vec<String>> {
        todo!()
    }
}

/// What measures of a command are judged against, which says what their
/// breaches are.
#[derive(Clone, Copy)]
enum Against<'a> {
    /// Its budget's ceiling of the unit: a blowup, a factor past it, or a regime.
    Budget(Unit, &'a Ceiling),
    /// A constant number of calls, since they draw on the quota.
    Quota(&'a Quota),
    /// A constant number of calls, since they run under the time limit, in words.
    Limit(&'a CitedText<Cited>),
    /// A constant number of calls, since they go on after the caller stops waiting.
    Leaving,
    /// A constant number of calls over a flow, which the load check reads
    /// as its fan-out, judged as calls on a quota are.
    Fan,
}

impl Against<'_> {
    /// The breach each factor past a constant makes, where it is a constant
    /// for a reason of its own.
    const fn constant(self) -> Option<Breach> {
        todo!()
    }

    /// It in a finding's words: the ceiling, the quota or the time limit,
    /// and nothing for the caller's leaving or a fan-out.
    fn said(self) -> CitedText<FindingCites> {
        todo!()
    }
}

/// Each finding of a command, with the call site or quota it is about
/// where it names one, so findings of one code at one command stay apart.
type Told = Vec<(Cost, Option<Sym>)>;

/// A measure's worst reading as a command's listing and rank read it.
struct Judgment<'a> {
    reading: Reading<'a>,
    said: CitedText<Cited>,
    grade: CostGrade,
    tolerated: Vec<String>,
}

impl Judgment<'_> {
    /// Its place among every command's, the costliest least.
    fn place(&self, growth: &Growth<'_>) -> Place {
        todo!()
    }
}

/// A command judged against its budget.
struct Judged<'j, 'm> {
    cx: &'m Cx<'m>,
    growth: &'j Growth<'m>,
    command: &'j Command<'m>,
    limits: &'j Limits<'m>,
    tolerances: &'j BTreeMap<Sym, Tolerance<'m>>,
    calls: &'j Calls,
}

impl<'m> Judged<'_, 'm> {
    /// The tolerances that cover what `product` reads: the command's own
    /// and its body's, and each of a function or op whose call reads it.
    fn covering(&self, product: &Product) -> Vec<&Tolerance<'m>> {
        todo!()
    }

    /// `factors` as a reader reads them, joined by commas.
    fn cite_all(&self, factors: &[Factor]) -> CitedText<Cited> {
        todo!()
    }

    /// Each function `via cost.call` whose calls `reckoning` makes, with
    /// the service it calls, its quota and the factors its calls grow with
    /// against a constant number of calls, as a fan-out.
    fn sites(&self, reckoning: &Reckoning, reckoner: &Reckoner<'m>) -> Vec<Site> {
        todo!()
    }

    /// A limit as a reader reads it.
    fn cite(&self, most: &Most) -> CitedText<Cited> {
        todo!()
    }

    /// The worst reading of `measures`, each the rows a body reads or its
    /// calls of one function: of each product one of their products stands
    /// for, in each state its products' guards and their factors' limits
    /// tell apart, where `bounds` hold, judged against `ceiling` as
    /// `against` says, the worst that no tolerance accepts where one is a
    /// finding, else the worst, with why each tolerance that accepts it
    /// does; and whether a product's guards tell apart more states than the
    /// check reads, so it read the product in its guard's states as one.
    /// Each field of a tolerance that makes a reading a finding goes into `met`.
    fn worst<'a>(
        &self,
        measures: &[(Measure, &Magnitude)],
        (bounds, ceiling, against): (&[&Bound], &Ceiling, Against<'a>),
        met: &mut BTreeSet<(Sym, usize)>,
    ) -> (Option<(Reading<'a>, Vec<String>)>, bool) {
        todo!()
    }

    /// A reading as a reader reads it: its factors with their powers, the
    /// function whose calls it counts where it counts calls, and its state.
    fn said(&self, reading: &Reading<'_>) -> CitedText<Cited> {
        todo!()
    }

    /// What the check finds of the command, which does the work of
    /// `reckoning` under `ceilings`, into `found`, and each field of a
    /// tolerance that makes a reading of it a finding into `met`; what it
    /// reads and calls, and its place among every command.
    fn weigh(
        &self,
        reckoning: &Reckoning,
        ceilings: &Ceilings,
        (found, met): (&mut Told, &mut BTreeSet<(Sym, usize)>),
    ) -> (CommandCost, Option<Place>) {
        todo!()
    }

    /// Each measure of `reckoning`, with what it is judged against: those
    /// of each unit against its ceiling of `budgets`, the calls that draw
    /// on each quota against that quota, and its calls against its time
    /// limit and against its caller's leaving where `ceilings` states them.
    fn judgings<'a>(
        &'a self,
        reckoning: &'a Reckoning,
        ceilings: &'a Ceilings,
        budgets: &'a [(Unit, Ceiling)],
    ) -> Vec<(Vec<(Measure, &'a Magnitude)>, Against<'a>)> {
        todo!()
    }

    /// What the listing shows of a command whose judgment `setting`, among
    /// `judgments`, sets its grade and rank: that judgment's grade, worst
    /// product, regimes and tolerances, and the worst product against its
    /// budget of each other unit.
    fn weighed(&self, setting: &Judgment<'_>, judgments: &[Judgment<'_>]) -> Weighed {
        todo!()
    }

    /// The grade of the reading `worst`, said as `said`: its finding into
    /// `found`, tolerated where `tolerated` gives why.
    fn judge(
        &self,
        worst: &Reading<'_>,
        said: &CitedText<Cited>,
        tolerated: &[String],
        found: &mut Told,
    ) -> CostGrade {
        todo!()
    }
}
