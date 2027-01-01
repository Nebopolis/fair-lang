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
    Arms, Bound, Choice, Guard, Magnitude, Measure, Most, Product, Reckoner, Reckoning, Target,
    Unit,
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
        match self {
            Breach::Blowup => CostCode::Blowup,
            Breach::OverBudget => CostCode::OverBudget,
            Breach::Rate => CostCode::Rate,
            Breach::Unfinished => CostCode::Unfinished,
            Breach::Regime => CostCode::Regime,
            Breach::Outlives => CostCode::Outlives,
        }
    }

    /// How much its finding weighs where no tolerance accepts it.
    const fn severity(self) -> Severity {
        match self {
            Breach::Blowup | Breach::OverBudget | Breach::Rate | Breach::Unfinished => {
                Severity::Error
            }
            Breach::Regime | Breach::Outlives => Severity::Warning,
        }
    }

    /// The field of `cost.tolerate` that names the fields whose factors it accepts in this.
    const fn role<'m>(self, roles: &CheckRoles<'m>) -> Declared<'m, kind::Field> {
        match self {
            Breach::Blowup => roles.tolerate_blowup,
            Breach::OverBudget => roles.tolerate_over_budget,
            Breach::Rate => roles.tolerate_rate,
            Breach::Unfinished => roles.tolerate_unfinished,
            Breach::Regime => roles.tolerate_regime,
            Breach::Outlives => roles.tolerate_outlives,
        }
    }
}

/// Its word, its finding's code and its field of `cost.tolerate`:
/// `blowup`, `over_budget`, `rate`, `unfinished`, `regime` or `outlives`.
impl std::fmt::Display for Breach {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Breach::Blowup => "blowup",
            Breach::OverBudget => "over_budget",
            Breach::Rate => "rate",
            Breach::Unfinished => "unfinished",
            Breach::Regime => "regime",
            Breach::Outlives => "outlives",
        })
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
        match self {
            CostGrade::Breach(breach) => breach.fmt(f),
            CostGrade::Tolerated => f.write_str("tolerated"),
            CostGrade::InBudget => f.write_str("in_budget"),
        }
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
    /// It has no body and no `cost.uses` or `cost.runs` that reads, where
    /// `callee` is none, or it calls a function or op whose reads are not known.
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
        match self {
            Cost::Breach(breached) => breached.breach.code(),
            Cost::Unknown { .. } => CostCode::Unknown,
            Cost::Undecided { .. } | Cost::Stale { .. } | Cost::Union { .. } => CostCode::Undecided,
        }
        .declared()
    }

    fn grade(&self) -> Option<Severity> {
        let Cost::Breach(Breached {
            breach, tolerated, ..
        }) = self
        else {
            return None;
        };
        Some(if tolerated.is_empty() {
            breach.severity()
        } else {
            Severity::Expected
        })
    }
}

/// What a command does with `unit`, in a finding's words.
const fn spends(unit: Unit) -> &'static str {
    match unit {
        Unit::Rows => "reads",
        Unit::Calls => "makes calls that grow with",
    }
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
        cite(command),
        " has no body and no cost.uses or cost.runs that reads, so the rows it reads are not known",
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
    let signed = cx.model().signed();
    let ty = match choice {
        Choice::Field(field) => signed.sigs().of(field),
        Choice::Input(input) => match ParamId::of(input) {
            Some(param) => signed.sigs().of(param),
            None => signed.sigs().of(ConstId::of(input)?),
        },
    };
    let ways = signed.records().ways(signed.types(), *ty.ok()?).ok()?;
    Some(ways.enumerated()?.1)
}

/// A state as a reader reads it: each enum value `under` names, with the
/// arms it holds in `state`.
fn said_state(cx: &Cx<'_>, state: &Guard, under: &Guard) -> CitedText<Cited> {
    let mut said = CitedText::new();
    let named: BTreeSet<Choice> = under.arms().map(|(choice, _)| choice).collect();
    let shown = state.arms().filter(|(choice, _)| named.contains(choice));
    for (at, (choice, arms_held)) in shown.enumerate() {
        let paths = arms(cx, choice).unwrap_or_default();
        let symbol = match choice {
            Choice::Field(field) => field.symbol(),
            Choice::Input(input) => input,
        };
        said = if at == 0 { said } else { said.text(", ") }
            .cite(cx.model().declaration(symbol).path());
        let (Arms::In(held) | Arms::Out(held)) = arms_held;
        said = said.text(match (arms_held, held.len()) {
            (Arms::In(_), 1) => " = ",
            (Arms::In(_), _) => " ∈ ",
            (Arms::Out(_), _) => " ∉ ",
        });
        for (nth, arm) in held.iter().enumerate() {
            said = if nth == 0 { said } else { said.text(" | ") };
            said = match usize::try_from(*arm).ok().and_then(|arm| paths.get(arm)) {
                Some(variant) => said.cite(cx.model().declaration(variant.symbol()).path()),
                None => said.text("another arm"),
            };
        }
    }
    said
}

/// A sum of monomials: each product a size may stand for.
type Sum = BTreeSet<Monomial>;

/// `a` times `b`: each product of one of `a`'s and one of `b`'s.
fn times(a: &Sum, b: &Sum) -> Sum {
    (a.iter())
        .flat_map(|one| b.iter().map(|other| one.times(other)))
        .collect()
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
        let own = Sum::from([Monomial::of(factor)]);
        let admitted = (self.ceiling).is_some_and(|ceiling| self.growth.admits(ceiling, factor));
        if admitted || open.contains(&factor) {
            return own;
        }
        open.push(factor);
        let limits = (self.held.iter()).filter(|bound| bound.size.alone() == Some(factor));
        let limits: Vec<Sum> = limits.map(|bound| self.most(&bound.most, open)).collect();
        open.pop();
        let least = limits.into_iter().min_by_key(|one| self.order(one));
        let stands = |least: &Sum| least.iter().all(|one| self.growth.stands_for(factor, one));
        least.filter(stands).unwrap_or(own)
    }

    /// What a limit stands for: one row for a number, and for a sum what
    /// each of its products does.
    fn most(&self, most: &Most, open: &mut Vec<Factor>) -> Sum {
        let Most::Count(most) = most else {
            return Sum::from([Monomial::one()]);
        };
        (most.products())
            .flat_map(|product| self.product(product.size(), open))
            .collect()
    }

    /// What `size` stands for: each factor of it, less what a number bounds, resolved.
    fn product(&self, size: &Monomial, open: &mut Vec<Factor>) -> Sum {
        let size = self.uncapped(size);
        let each = size.factors().flat_map(|(factor, power)| {
            let one = self.resolved(factor, open);
            std::iter::repeat_n(one, usize::try_from(power).unwrap_or(1))
        });
        each.fold(Sum::from([Monomial::one()]), |size, one| times(&size, &one))
    }

    /// `size` with each product of several factors a number bounds taken out.
    fn uncapped(&self, size: &Monomial) -> Monomial {
        let capped = (self.held.iter()).filter(|bound| {
            matches!(bound.most, Most::Constant(_)) && bound.size.alone().is_none()
        });
        let mut size = size.clone();
        for bound in capped {
            while bound.size.divides(&size) {
                size = size.over(&bound.size);
            }
        }
        size
    }

    /// How small a sum reads, least first: how widely its widest product
    /// reads, then how many factors that multiplies.
    fn order(&self, sum: &Sum) -> (Width, u32) {
        let each = sum.iter().map(|one| (self.growth.width(one), one.degree()));
        each.fold((self.growth.width(&Monomial::one()), 0), Ord::max)
    }

    /// The class of `factor` in this state.
    fn class_of(&self, factor: Factor) -> Class {
        let resolved = self.resolved(factor, &mut Vec::new());
        self.order(&resolved).0.class()
    }

    /// The class of a limit of `factor`.
    fn most_class(&self, factor: Factor, most: &Most) -> Class {
        let most = self.most(most, &mut vec![factor]);
        self.order(&most).0.class()
    }

    /// Whether `bound`, a dropped limit of `factor`, is tighter than what
    /// is left of it: of a lower class, or of its class where the limit
    /// left is not shown to be at most it.
    fn tightens(&self, factor: Factor, bound: &Bound) -> bool {
        let assumed = self.most_class(factor, &bound.most);
        let left = self.class_of(factor);
        let no_looser = |one: &Bound| at_most(self, &one.most, &bound.most);
        assumed < left || (assumed == left && !self.limit(factor).is_some_and(no_looser))
    }

    /// The tightest limit that bounds `factor`, where one does.
    fn limit(&self, factor: Factor) -> Option<&Bound> {
        (self.held.iter().copied())
            .filter(|bound| bound.size.alone() == Some(factor))
            .min_by_key(|bound| self.most_class(factor, &bound.most))
    }
}

/// A command `via cost.budget`: the declaration it is, what the reckoner
/// reads of it, and its budget.
struct Command<'m> {
    declared: Declared<'m, Any>,
    target: Target<'m>,
    budget: AttrRef<'m>,
}

impl<'m> Command<'m> {
    /// What it reads, as `weighed` weighs it, ranked later.
    fn cost(&self, weighed: Option<Weighed>) -> CommandCost {
        CommandCost {
            node: self.declared.at().unwrap_or(self.budget.at()),
            command: self.declared.path(),
            rank: 0,
            weighed,
        }
    }

    /// Its finding where its body has no meaning the check reads, as `why` says.
    fn unread(&self, why: &ModelNoValue<'_>, out: &mut Report<'_, '_>) {
        let place = (self.budget.at(), Subject::declared(self.declared));
        let command = self.declared.path();
        let why = CitedText::new()
            .text("its body has no meaning the check reads: ")
            .then(&why.said());
        out.say(place, &Cost::Undecided { command, why });
    }

    /// Whether the command itself has a body that says what it gives.
    fn has_body(&self, reckoner: &Reckoner<'m>) -> bool {
        match self.target {
            Target::Callable(callable) => reckoner.has_body(callable.id()),
            Target::Op(_) => false,
        }
    }

    /// The functions and ops whose tolerances cover all it reads: itself, and the function whose body it runs.
    fn covers(&self, reckoner: &Reckoner<'m>) -> impl Iterator<Item = Sym> {
        let runs = match self.target {
            Target::Op(op) => reckoner.runs(op).map(|body| body.id().symbol()),
            Target::Callable(_) => None,
        };
        std::iter::once(self.declared.sym()).chain(runs)
    }
}

/// Each function and op `via cost.budget`. A function or inherent op with no
/// body is one only where it carries a budget of its own, as one around it
/// budgets the bodies it holds.
fn commands<'m>(cx: &'m Cx<'m>, reckoner: &Reckoner<'m>) -> Vec<Command<'m>> {
    let budget = cx.roles().budget;
    let model = cx.model();
    let mut commands = Vec::new();
    for function in cx.declared::<kind::Fn>() {
        let own = |at: &AttrRef<'m>| at.on_declared() == Some(function.any());
        let budgeted = function.at().and_then(|at| model.nearest(at, budget));
        let bodied = || reckoner.has_body(Callable::Fn(function.id()));
        if let Some(at) = budgeted.filter(|at| own(at) || bodied()) {
            commands.push(Command {
                declared: function.any(),
                target: Target::Callable(Declared::<kind::CallableDecl>::from(function)),
                budget: at,
            });
        }
    }
    for method in cx.declared::<kind::Method>() {
        let own = |at: &AttrRef<'m>| at.on_declared() == Some(method.any());
        let budgeted = method.at().and_then(|at| model.nearest(at, budget));
        let bodied = || reckoner.has_body(Callable::Method(method.id()));
        if let Some(at) = budgeted.filter(|at| own(at) || bodied()) {
            commands.push(Command {
                declared: method.any(),
                target: Target::Callable(Declared::<kind::CallableDecl>::from(method)),
                budget: at,
            });
        }
    }
    for op in cx.declared::<kind::Op>() {
        if let Some(at) = op.at().and_then(|at| model.nearest(at, budget)) {
            commands.push(Command {
                declared: op.any(),
                target: Target::Op(op),
                budget: at,
            });
        }
    }
    commands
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
    let roles = cx.roles();
    let (within_role, all_role) = match unit {
        Unit::Rows => (roles.budget_within, roles.budget_all),
        Unit::Calls => (roles.budget_calls_within, roles.budget_calls_all),
    };
    let node = command.declared.at().unwrap_or(command.budget.at());
    let effects = cx.model().effects_at(node);
    let chain = effects.filter(|(record, _)| *record == roles.budget);
    for attr in chain.flat_map(|(_, chain)| chain) {
        let all = eval.given(attr, all_role).ok()?.raw().as_bool()?;
        let within = eval.given(attr, within_role).ok()?.declared();
        if all || within.is_some() {
            return growth.ceiling(within, all, unit);
        }
    }
    growth.ceiling(None, false, unit)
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
        let roles = cx.roles();
        let quota_of = reckoner.quotas().collect();
        let mut quotas = BTreeMap::new();
        for (declared, value) in cx.within().declared_values(roles.quota) {
            let Ok(value) = value else {
                continue;
            };
            let text = |field| {
                let value = value.field(field)?;
                Some(value.raw().optional_text()??.to_owned())
            };
            let of = value.field(roles.quota_of).and_then(|of| of.declared());
            let (Some(of), Some(scope), Some(shared)) =
                (of, text(roles.quota_scope), text(roles.quota_shared))
            else {
                continue;
            };
            let num = |field| value.field(field)?.raw().as_num();
            let most = num(roles.quota_most).zip(num(roles.quota_per));
            let quota = Quota {
                at: declared.sym(),
                name: declared.path(),
                of: of.path(),
                scope,
                shared,
                most: most.map(|(most, per)| (most.to_string(), millis(per))),
            };
            quotas.insert(declared.sym(), quota);
        }
        Calls { quota_of, quotas }
    }

    /// The quota the calls `measure` counts draw on, where they draw on one.
    fn quota(&self, measure: Measure) -> Option<&Quota> {
        let Measure::Calls(site) = measure else {
            return None;
        };
        self.quotas.get(self.quota_of.get(&site)?)
    }
}

/// A span of `ms` milliseconds in words: in seconds where it is whole seconds.
fn millis(ms: Rational) -> String {
    let seconds = ms.checked_div(Rational::from(1000)).ok();
    match seconds.and_then(Rational::as_int) {
        Some(whole) => format!("{whole}s"),
        None => format!("{ms}ms"),
    }
}

/// What `command`'s calls run under: its time limit, where a `clock.limit`
/// is in effect on it, in words, and whether a `clock.cancel` in effect on
/// it states that they go on after its caller stops waiting.
fn waits<'m>(
    cx: &'m Cx<'m>,
    eval: &mut Eval<'m>,
    command: &Command<'m>,
) -> (Option<CitedText<Cited>>, bool) {
    let roles = cx.roles();
    let node = command.declared.at().unwrap_or(command.budget.at());
    let limit = cx.model().nearest(node, roles.limit).map(|attr| {
        let most = eval.given(attr, roles.limit_most).ok();
        match most.as_ref().and_then(|most| most.raw().as_num()) {
            Some(ms) => CitedText::new().text(&millis(ms)),
            None => CitedText::new().text("a span the check does not compute"),
        }
    });
    let cancel = cx.model().nearest(node, roles.cancel);
    let stops = cancel.and_then(|attr| eval.given(attr, roles.cancel_stops).ok()?.raw().as_bool());
    (limit, stops == Some(false))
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
        let unmet: Vec<_> = (self.names.iter().enumerate())
            .filter(|(nth, _)| !met.contains(&(self.on.sym(), *nth)))
            .map(|(_, named)| named)
            .collect();
        if unmet.is_empty() && !self.names.is_empty() {
            return None;
        }
        let mut said = CitedText::new();
        if self.names.is_empty() {
            said = said.text("it names no field whose finding it accepts");
        }
        for (at, (breach, field)) in unmet.into_iter().enumerate() {
            said = if at == 0 { said } else { said.text("; ") }
                .text(&format!("its {breach} names "))
                .cite(field.path())
                .text(&format!(", which makes no {breach} it covers"));
        }
        Some(Cost::Stale {
            command: self.on.path(),
            unmet: said,
        })
    }
}

/// Each function's and op's `cost.tolerate`, by the function or op; none
/// where its why has no value the check reads.
fn tolerances<'m>(cx: &'m Cx<'m>, eval: &mut Eval<'m>) -> BTreeMap<Sym, Tolerance<'m>> {
    let roles = cx.roles();
    let fns = cx.declared::<kind::Fn>().map(Declared::any);
    let methods = cx.declared::<kind::Method>().map(Declared::any);
    let mut each = BTreeMap::new();
    for on in fns
        .chain(methods)
        .chain(cx.declared::<kind::Op>().map(Declared::any))
    {
        let at = on
            .at()
            .and_then(|at| cx.model().nearest(at, roles.tolerate));
        let Some(at) = at else {
            continue;
        };
        let Some(why) = (eval.given(at, roles.tolerate_why).ok())
            .and_then(|why| Some(why.raw().optional_text()??.to_owned()))
        else {
            continue;
        };
        let mut names = Vec::new();
        for breach in Breach::ALL {
            let fields = eval
                .given(at, breach.role(roles))
                .ok()
                .and_then(|set| set.members());
            let fields = fields.unwrap_or_default().into_iter();
            let fields = fields.filter_map(|field| field.declared()?.as_kind::<kind::Field>());
            names.extend(fields.map(|field| (breach, field)));
        }
        each.insert(on.sym(), Tolerance { on, at, why, names });
    }
    each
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
        let ran = cx.declared::<kind::Op>().filter_map(|op| {
            let body = reckoner.runs(op)?.id().symbol();
            let handler = weighed.get(&op.sym()).or_else(|| weighed.get(&body))?;
            Some((op.sym(), handler.clone()))
        });
        Handlers(ran.collect())
    }

    /// The calls a call of `op` makes, where its `cost.runs` function is weighed.
    pub(crate) fn of(&self, op: Sym) -> Option<&Handler> {
        self.0.get(&op)
    }
}

/// Each function and op `via cost.budget` that reads a product with a
/// factor twice or past its budget's ceiling in some state the design
/// allows, whose cost rests on a limit a step breaks, or that calls a
/// function whose reads are not known. What each command reads, ranked,
/// and the calls each op's weighed `cost.runs` function makes.
pub(crate) fn check<'m>(cx: &'m Cx<'m>, out: &mut Report<'_, '_>) -> (Vec<CommandCost>, Handlers) {
    let mut eval = Eval::over(cx.within());
    let tolerances = tolerances(cx, &mut eval);
    // The load checks std declares each role the reckoner reads.
    let Ok(mut reckoner) = Reckoner::over(cx.within(), tolerances.keys().copied().collect()) else {
        return (Vec::new(), Handlers::default());
    };
    for (field, at) in reckoner.growth().misread() {
        let union = Cost::Union {
            field: field.path(),
        };
        out.say((at, Subject::declared(field)), &union);
    }
    let commands = commands(cx, &reckoner);
    if commands.is_empty() {
        return (Vec::new(), Handlers::default());
    }
    let limits = Limit::proposed(cx.model());
    let targets: Vec<_> = commands.iter().map(|command| command.target).collect();
    let (stated, each_read) = reckoner.reckon(&limits, &targets);
    let proposed: Vec<(Limit<'m>, Vec<Bound>)> = limits.into_iter().zip(stated).collect();
    let mut weighed = Vec::with_capacity(commands.len());
    let mut read = Vec::new();
    // A tolerance on a command the check does not weigh is not known to be stale.
    let mut unweighed = BTreeSet::new();
    for (command, reckoning) in commands.into_iter().zip(each_read) {
        match reckoning {
            Ok(reckoning) => read.push((command, reckoning)),
            Err(why) => {
                command.unread(&why, out);
                unweighed.extend(command.covers(&reckoner));
                weighed.push((command.cost(None), None));
            }
        }
    }
    let factors: BTreeSet<Factor> = (read.iter())
        .flat_map(|(_, reckoning)| reckoning.work.measures())
        .flat_map(|(_, measure)| measure.products())
        .flat_map(|product| product.size().factors().map(|(factor, _)| factor))
        .collect();
    let limits = Limits::inferred(cx, proposed, &factors);
    let growth = reckoner.growth();
    let calls = Calls::of(cx, &reckoner);
    let mut met = BTreeSet::new();
    let mut handlers = BTreeMap::new();
    for (command, reckoning) in read {
        let place = (command.budget.at(), Subject::declared(command.declared));
        let budgets = (Unit::ALL.into_iter())
            .map(|unit| Some((unit, ceiling(cx, &mut eval, growth, (&command, unit))?)))
            .collect();
        let (limit, outlives) = waits(cx, &mut eval, &command);
        let copies = limit.clone().filter(|_| outlives);
        let mut found = Vec::new();
        let judged = Judged {
            cx,
            reckoner: &reckoner,
            growth,
            command: &command,
            limits: &limits,
            tolerances: &tolerances,
            calls: &calls,
        };
        let ceilings = Ceilings {
            budgets,
            limit,
            outlives,
        };
        let (cost, ranked) = judged.weigh(&reckoning, &ceilings, (&mut found, &mut met));
        if ranked.is_none() {
            let products = (reckoning.work.measures()).flat_map(|(_, measure)| measure.products());
            let inside = products.flat_map(Product::inside);
            unweighed.extend(command.covers(&reckoner).chain(inside.copied()));
        } else {
            let sites = judged.sites(&reckoning, &reckoner);
            let handler = Handler {
                sites,
                outlives: copies,
            };
            handlers.insert(command.declared.sym(), handler);
        }
        weighed.push((cost, ranked));
        for (one, about) in found {
            let subject = about.map(|sym| Subject::declared(cx.model().declaration(sym)));
            out.say((place.0, subject.unwrap_or_else(|| place.1.clone())), &one);
        }
    }
    for (sym, tolerance) in &tolerances {
        if unweighed.contains(sym) {
            continue;
        }
        if let Some(stale) = tolerance.stale(&met) {
            out.say((tolerance.at.at(), Subject::declared(tolerance.on)), &stale);
        }
    }
    (rank(weighed), Handlers::ran(cx, &reckoner, &handlers))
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
    weighed.sort_by(|(_, a), (_, b)| (a.is_none(), a).cmp(&(b.is_none(), b)));
    let mut ranked: Vec<CommandCost> = Vec::with_capacity(weighed.len());
    let mut last = None;
    for (mut cost, place) in weighed {
        let prior = ranked.last().map_or(0, |prior| prior.rank);
        cost.rank = if last.as_ref() == Some(&place) {
            prior
        } else {
            prior + 1
        };
        last = Some(place);
        ranked.push(cost);
    }
    ranked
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
        let reads = |bound: &Bound| {
            bound
                .size
                .factors()
                .any(|(factor, _)| read.contains(&factor))
        };
        let mut live: Vec<(Limit<'m>, Vec<Bound>)> = (proposed.into_iter())
            .filter(|(_, bounds)| bounds.iter().any(reads))
            .collect();
        let prover = Prover::over(cx.within());
        let machines = cx.model().declared::<kind::Machine>();
        let steps: Vec<StepRef<'m>> = (machines.filter_map(|machine| machine.model()?.ok()))
            .flat_map(|machine| machine.steps())
            .collect();
        let mut dropped = Vec::new();
        loop {
            let assumed: Vec<Limit<'m>> = live.iter().map(|(limit, _)| limit.clone()).collect();
            let before = live.len();
            let mut kept = Vec::new();
            for (at, (limit, bounds)) in live.into_iter().enumerate() {
                let mut others = assumed.clone();
                others.remove(at);
                let broken = steps.iter().copied().find_map(|step| {
                    let asked = KeepsLimit {
                        limit: limit.clone(),
                        step,
                        assumed: others.clone(),
                    };
                    let decided = prover
                        .decide(asked.into())
                        .map(|decided| decided.decision());
                    match decided {
                        Ok(Decision::Holds) => None,
                        Ok(Decision::Breaks) => Some((step, true)),
                        Ok(Decision::Undecided | Decision::Faulted) | Err(_) => Some((step, false)),
                    }
                });
                match broken {
                    Some((broken, settled)) => dropped.push(Dropped {
                        bounds,
                        stated: limit.step(),
                        broken,
                        settled,
                        own: limit.stated(),
                    }),
                    None => kept.push((limit, bounds)),
                }
            }
            live = kept;
            if live.len() == before {
                break;
            }
        }
        let kept = live.into_iter().flat_map(|(_, bounds)| bounds).collect();
        Limits { kept, dropped }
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
        let mut regimes: Vec<Regime> = Vec::new();
        let mut each: Vec<(&Dropped<'_>, Factor, &Bound, Class)> = Vec::new();
        for dropped in self.dropped.iter().filter(|dropped| dropped.own) {
            let applies = (dropped.bounds.iter()).filter(|bound| guard.within(&bound.when));
            let of = applies.filter_map(|bound| Some((bound.size.alone()?, bound)));
            for (factor, bound) in of.filter(|(factor, _)| factors.contains(factor)) {
                each.push((
                    dropped,
                    factor,
                    bound,
                    state.most_class(factor, &bound.most),
                ));
            }
        }
        // The state's own limit of a factor is the tightest its cases state.
        let least = |factor: Factor| {
            let rivals = each.iter().filter(|(_, one, ..)| *one == factor);
            rivals.map(|(.., class)| *class).min()
        };
        for (dropped, factor, bound, assumed) in each.iter().copied() {
            if !state.tightens(factor, bound) || least(factor) != Some(assumed) {
                continue;
            }
            let left = state.limit(factor);
            let multiple = match left {
                _ if assumed < state.class_of(factor) => Multiple::Unbounded,
                Some(left) if at_most(state, &bound.most, &left.most) => Multiple::Bounded,
                Some(_) | None => Multiple::Unordered,
            };
            let regime = Regime {
                of: factor,
                factor: growth.cite(factor),
                assumed: cite(&bound.most),
                left: left.map_or_else(
                    || CitedText::new().text("no limit"),
                    |left| CitedText::new().text("at most ").then(&cite(&left.most)),
                ),
                stated: dropped.stated.said_of_machine(),
                broken: dropped.broken.said_of_machine(),
                settled: dropped.settled,
                multiple,
            };
            if !regimes.contains(&regime) {
                regimes.push(regime);
            }
        }
        regimes
    }

    /// Whether a limit the step check left unsettled bounds a factor of
    /// `factors` in `state`, tighter than what is left of it.
    fn unsettled(&self, state: &State<'_, '_>, guard: &Guard, factors: &[Factor]) -> bool {
        let dropped = self.dropped.iter().filter(|dropped| !dropped.settled);
        let bounds = dropped.flat_map(|dropped| &dropped.bounds);
        let applies = bounds.filter(|bound| guard.within(&bound.when));
        let mut of = applies.filter_map(|bound| Some((bound.size.alone()?, bound)));
        of.any(|(factor, bound)| factors.contains(&factor) && state.tightens(factor, bound))
    }
}

/// Whether `small` is at most `big` by the limits in force: both numbers
/// in order, the same limit, or a limit that bounds the one by the other.
fn at_most(state: &State<'_, '_>, small: &Most, big: &Most) -> bool {
    match (small, big) {
        (Most::Constant(a), Most::Constant(b)) => a <= b,
        (Most::Count(a), Most::Count(_)) => {
            small == big
                || (state.held.iter()).any(|bound| {
                    a.products().map(Product::size).eq([&bound.size]) && bound.most == *big
                })
        }
        (Most::Constant(_), Most::Count(_)) | (Most::Count(_), Most::Constant(_)) => false,
    }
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
        Reading {
            size: Monomial::one(),
            measure: Measure::Rows,
            against,
            state: Guard::default(),
            under: Guard::default(),
            past: Vec::new(),
            over: Vec::new(),
            regimes: Vec::new(),
            unsettled: false,
        }
    }

    /// How costly it is, the costliest greatest: its highest power, then
    /// whether it reads past its budget, then its unbounded multiples,
    /// then how widely it reads and how many factors it multiplies.
    fn order(&self, growth: &Growth<'_>) -> (u32, bool, usize, Width, u32) {
        (
            self.size.highest(),
            !self.past.is_empty(),
            self.unbounded().count(),
            growth.width(&self.size),
            self.size.degree(),
        )
    }

    /// The regimes it rests on with an unbounded multiple.
    fn unbounded(&self) -> impl Iterator<Item = &Regime> {
        (self.regimes.iter()).filter(|one| one.multiple == Multiple::Unbounded)
    }

    /// Each breach it has with the factor that makes it, the costliest
    /// first: each factor it multiplies twice, each the budget does not
    /// admit once, and each of its regimes with an unbounded multiple; or,
    /// where it is judged against a constant for a reason of its own, each
    /// factor past the constant.
    fn breaches(&self) -> Vec<(Breach, Factor)> {
        if let Some(breach) = self.against.constant() {
            return self.over.iter().map(|factor| (breach, *factor)).collect();
        }
        let repeated = self.size.factors().filter(|(_, power)| *power > 1);
        let blowups = repeated.map(|(factor, _)| (Breach::Blowup, factor));
        let past = self.over.iter().map(|factor| (Breach::OverBudget, *factor));
        let regimes = self.unbounded().map(|regime| (Breach::Regime, regime.of));
        blowups.chain(past).chain(regimes).collect()
    }

    /// What makes it a finding, where it is one: its costliest breach, and
    /// the factors that make that one.
    fn breach(&self) -> Option<(Breach, Vec<Factor>)> {
        let breaches = self.breaches();
        let (costliest, _) = *breaches.first()?;
        let makers = breaches.into_iter().filter(|(one, _)| *one == costliest);
        Some((costliest, makers.map(|(_, factor)| factor).collect()))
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
        let breaches = self.breaches();
        let mut accepted = BTreeSet::new();
        let mut whys = Vec::new();
        for tolerance in covering {
            let mut accepts = false;
            for (nth, (named, field)) in tolerance.names.iter().enumerate() {
                let had = growth.factors_of(*field).map(|factor| (*named, factor));
                let had: Vec<(Breach, Factor)> = had.filter(|one| breaches.contains(one)).collect();
                if had.is_empty() {
                    continue;
                }
                met.insert((tolerance.on.sym(), nth));
                accepted.extend(had);
                accepts = true;
            }
            if accepts {
                whys.push(tolerance.why.clone());
            }
        }
        let all = breaches.iter().all(|one| accepted.contains(one));
        (!breaches.is_empty() && all && self.size.highest() <= 2).then_some(whys)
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
        match self {
            Against::Budget(..) => None,
            Against::Quota(_) | Against::Fan => Some(Breach::Rate),
            Against::Limit(_) => Some(Breach::Unfinished),
            Against::Leaving => Some(Breach::Outlives),
        }
    }

    /// It in a finding's words: the ceiling, the quota or the time limit,
    /// and nothing for the caller's leaving or a fan-out.
    fn said(self) -> CitedText<FindingCites> {
        let said = CitedText::new();
        match self {
            Against::Budget(_, ceiling) => said.then(ceiling.said()),
            Against::Quota(quota) => said.then(quota),
            Against::Limit(limit) => said.then(limit),
            Against::Leaving | Against::Fan => said,
        }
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
        let size = &self.reading.size;
        (
            self.grade,
            Reverse(size.highest()),
            Reverse(growth.width(size)),
            Reverse(size.degree()),
            Reverse(growth.magnitude(size)),
        )
    }
}

/// A command judged against its budget.
struct Judged<'j, 'm> {
    cx: &'m Cx<'m>,
    reckoner: &'j Reckoner<'m>,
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
        let own = self.command.covers(self.reckoner);
        let syms: BTreeSet<Sym> = own.chain(product.inside().iter().copied()).collect();
        (syms.iter())
            .filter_map(|sym| self.tolerances.get(sym))
            .collect()
    }

    /// `factors` as a reader reads them, joined by commas.
    fn cite_all(&self, factors: &[Factor]) -> CitedText<Cited> {
        let mut cited = CitedText::new();
        for (at, factor) in factors.iter().enumerate() {
            cited = if at == 0 { cited } else { cited.text(", ") };
            cited = cited.then(&self.growth.cite(*factor));
        }
        cited
    }

    /// Each function `via cost.call` whose calls `reckoning` makes, with
    /// the service it calls, its quota and the factors its calls grow with
    /// against a constant number of calls, as a fan-out.
    fn sites(&self, reckoning: &Reckoning, reckoner: &Reckoner<'m>) -> Vec<Site> {
        let bounds: Vec<&Bound> = reckoning.bounds.iter().chain(&self.limits.kept).collect();
        let constant = Growth::constant(Unit::Calls);
        let against = Against::Fan;
        // A tolerance these readings meet is met by no finding, so it stays out of the check's.
        let mut met = BTreeSet::new();
        let each = reckoning.work.measures().filter_map(|(measure, calls)| {
            let Measure::Calls(site) = measure else {
                return None;
            };
            let to = reckoner.calls_to(site)?;
            let judged = (&bounds[..], &constant, against);
            let (reading, _) = self.worst(&[(measure, calls)], judged, &mut met).0?;
            Some(Site {
                to,
                calls: self.said(&reading),
                grows: !reading.over.is_empty(),
                quota: self.calls.quota(measure).cloned(),
            })
        });
        each.collect()
    }

    /// A limit as a reader reads it.
    fn cite(&self, most: &Most) -> CitedText<Cited> {
        match most {
            Most::Constant(n) => CitedText::new().text(&n.to_string()),
            Most::Count(most) => {
                let mut said = CitedText::new();
                for (at, product) in most.products().enumerate() {
                    said = if at == 0 { said } else { said.text(" + ") }
                        .then(&self.growth.said(product.size()));
                }
                said
            }
        }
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
        let arms = |choice| arms(self.cx, choice).map(|arms| arms.len());
        let mut crowded = false;
        let (mut open, mut tolerated): (Option<Reading>, Option<(Reading, Vec<String>)>) =
            (None, None);
        let costlier =
            |one: &Reading, than: &Reading| one.order(self.growth) > than.order(self.growth);
        let products = (measures.iter()).flat_map(|(measure, magnitude)| {
            magnitude.products().map(move |product| (*measure, product))
        });
        for (measure, product) in products {
            let covering = self.covering(product);
            let factors: Vec<Factor> = product.size().factors().map(|(factor, _)| factor).collect();
            let under = product.when();
            // The states that matter are those the limits of its own factors tell apart.
            let dropped = self
                .limits
                .dropped
                .iter()
                .flat_map(|dropped| &dropped.bounds);
            let guards: Vec<&Guard> = (bounds.iter().copied().chain(dropped))
                .filter(|bound| bound.size.factors().any(|(one, _)| factors.contains(&one)))
                .map(|bound| &bound.when)
                .collect();
            let states = under.split(&guards, arms).unwrap_or_else(|| {
                crowded = true;
                vec![under.clone()]
            });
            for guard in states {
                let held: Vec<&Bound> = (bounds.iter().copied())
                    .filter(|bound| guard.within(&bound.when))
                    .collect();
                let state = State {
                    growth: self.growth,
                    held: held.clone(),
                    ceiling: None,
                };
                let cite = |most: &Most| self.cite(most);
                let regimes = (self.limits).regimes(&state, &guard, &factors, self.growth, cite);
                let unsettled = self.limits.unsettled(&state, &guard, &factors);
                // A product fits where what it stands for does, in full or up to the factors the ceiling admits.
                let named = State {
                    growth: self.growth,
                    held,
                    ceiling: Some(ceiling),
                };
                for within in named.product(product.size(), &mut Vec::new()) {
                    let past = self.growth.past(ceiling, &within);
                    for size in state.product(&within, &mut Vec::new()) {
                        let fits = self.growth.past(ceiling, &size) == Monomial::one();
                        let past: Vec<Factor> = (past.factors().filter(|_| !fits))
                            .map(|(factor, _)| factor)
                            .collect();
                        let over = past.iter().copied();
                        let over = over.filter(|factor| !self.growth.admits(ceiling, *factor));
                        let reading = Reading {
                            size,
                            measure,
                            against,
                            state: guard.clone(),
                            under: under.clone(),
                            over: over.collect(),
                            past,
                            regimes: regimes.clone(),
                            unsettled,
                        };
                        match reading.tolerated(&covering, self.growth, met) {
                            Some(whys) => {
                                if tolerated
                                    .as_ref()
                                    .is_none_or(|(one, _)| costlier(&reading, one))
                                {
                                    tolerated = Some((reading, whys));
                                }
                            }
                            None => {
                                if open.as_ref().is_none_or(|one| costlier(&reading, one)) {
                                    open = Some(reading);
                                }
                            }
                        }
                    }
                }
            }
        }
        let worst = match (open, tolerated) {
            (Some(open), _) if open.breach().is_some() => Some((open, Vec::new())),
            (_, Some(tolerated)) => Some(tolerated),
            (open, None) => open.map(|open| (open, Vec::new())),
        };
        (worst, crowded)
    }

    /// A reading as a reader reads it: its factors with their powers, the
    /// function whose calls it counts where it counts calls, and its state.
    fn said(&self, reading: &Reading<'_>) -> CitedText<Cited> {
        let mut said = self.growth.said(&reading.size);
        if let Measure::Calls(site) = reading.measure {
            let calls = if reading.size == Monomial::one() {
                " call of "
            } else {
                " calls of "
            };
            said = (said.text(calls)).cite(self.cx.model().declaration(site).path());
        }
        if reading.under.arms().next().is_some() {
            said = said
                .text(" where ")
                .then(&said_state(self.cx, &reading.state, &reading.under));
        }
        said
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
        let path = self.command.declared.path();
        let own_without_body = !self.command.has_body(self.reckoner);
        found.extend(reckoning.unknown.iter().map(|callee| {
            let callee = (*callee != self.command.declared.sym() || !own_without_body)
                .then(|| self.cx.model().declaration(*callee).path());
            let command = path.clone();
            (Cost::Unknown { command, callee }, None)
        }));
        let undecided = |why: &str| {
            let why = CitedText::new().text(why);
            (
                Cost::Undecided {
                    command: path.clone(),
                    why,
                },
                None,
            )
        };
        let (Some(budgets), false) = (&ceilings.budgets, reckoning.unmeant) else {
            found.push(undecided(if reckoning.unmeant {
                "a part of what it reads has no meaning the check reads"
            } else {
                "its cost.budget states no one ceiling of rows or of calls: its within, all, \
                 calls_within or calls_all has no value the check reads, a within names neither \
                 a field nor a record, or it states both of one measure"
            }));
            return (self.command.cost(None), None);
        };
        if !reckoning.unknown.is_empty() {
            return (self.command.cost(None), None);
        }
        let bounds: Vec<&Bound> = reckoning.bounds.iter().chain(&self.limits.kept).collect();
        let constant = Growth::constant(Unit::Calls);
        let (mut crowded, mut unsettled) = (false, false);
        let mut judgments = Vec::new();
        for (measures, against) in self.judgings(reckoning, ceilings, budgets) {
            let ceiling = match against {
                Against::Budget(_, ceiling) => ceiling,
                Against::Quota(_) | Against::Limit(_) | Against::Leaving | Against::Fan => {
                    &constant
                }
            };
            let (worst, crowds) = self.worst(&measures, (&bounds, ceiling, against), met);
            crowded |= crowds;
            // A body that reads no product reads one row, so its rows are always weighed.
            let read = matches!(against, Against::Budget(Unit::Rows, _));
            let Some((reading, tolerated)) =
                worst.or_else(|| read.then(|| (Reading::none(against), Vec::new())))
            else {
                continue;
            };
            unsettled |= reading.unsettled;
            let said = self.said(&reading);
            let grade = self.judge(&reading, &said, &tolerated, found);
            judgments.push(Judgment {
                reading,
                said,
                grade,
                tolerated,
            });
        }
        if crowded {
            found.push(undecided(
                "the guards of its factors' limits tell apart more states than the check reads, \
                 so it reads each product in its own guard's states as one",
            ));
        }
        if unsettled {
            found.push(undecided(
                "its cost rests on a limit the step check did not settle a step keeps",
            ));
        }
        // The costliest judgment sets the grade and the rank, the first of those that tie.
        let setting = (judgments.iter()).min_by_key(|judgment| judgment.place(self.growth));
        let weighed = setting.map(|setting| self.weighed(setting, &judgments));
        let place = setting.map(|setting| setting.place(self.growth));
        (self.command.cost(weighed), place)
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
        let of = |unit: Unit| -> Vec<(Measure, &'a Magnitude)> {
            let each = reckoning.work.measures();
            each.filter(|(measure, _)| measure.unit() == unit).collect()
        };
        let mut against: Vec<_> = (budgets.iter())
            .map(|(unit, ceiling)| (of(*unit), Against::Budget(*unit, ceiling)))
            .collect();
        let made = of(Unit::Calls);
        for quota in self.calls.quotas.values() {
            let drawn = made.iter().copied();
            let drawn = drawn.filter(|(measure, _)| {
                self.calls
                    .quota(*measure)
                    .is_some_and(|one| one.at == quota.at)
            });
            against.push((drawn.collect(), Against::Quota(quota)));
        }
        if let Some(limit) = &ceilings.limit {
            against.push((made.clone(), Against::Limit(limit)));
        }
        if ceilings.outlives {
            against.push((made, Against::Leaving));
        }
        against
    }

    /// What the listing shows of a command whose judgment `setting`, among
    /// `judgments`, sets its grade and rank: that judgment's grade, worst
    /// product, regimes and tolerances, and the worst product against its
    /// budget of each other unit.
    fn weighed(&self, setting: &Judgment<'_>, judgments: &[Judgment<'_>]) -> Weighed {
        let unit = setting.reading.measure.unit();
        let others = (judgments.iter()).filter_map(|judgment| match judgment.reading.against {
            Against::Budget(other, _) if other != unit => Some((other, judgment.said.clone())),
            Against::Budget(..)
            | Against::Quota(_)
            | Against::Limit(_)
            | Against::Leaving
            | Against::Fan => None,
        });
        let size = &setting.reading.size;
        Weighed {
            grade: setting.grade,
            unit,
            worst: setting.said.clone(),
            factors: size.degree(),
            magnitude: self.growth.magnitude(size),
            others: others.collect(),
            regimes: setting.reading.regimes.clone(),
            tolerated: setting.tolerated.clone(),
        }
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
        let Some((breach, makers)) = worst.breach() else {
            return CostGrade::InBudget;
        };
        let regimes = match breach {
            Breach::Regime => worst.unbounded().cloned().collect(),
            Breach::Blowup
            | Breach::OverBudget
            | Breach::Rate
            | Breach::Unfinished
            | Breach::Outlives => worst.regimes.clone(),
        };
        let finding = Cost::Breach(Breached {
            breach,
            command: self.command.declared.path(),
            unit: worst.measure.unit(),
            makers: self.cite_all(&makers),
            against: worst.against.said(),
            worst: said.clone(),
            regimes,
            tolerated: tolerated.to_vec(),
        });
        // Each finding of a command is its own where it names another call site or quota.
        let about = match (worst.against, worst.measure) {
            (Against::Budget(..), Measure::Calls(site)) => Some(site),
            (Against::Quota(quota), _) => Some(quota.at),
            (Against::Budget(..), Measure::Rows)
            | (Against::Limit(_) | Against::Leaving | Against::Fan, _) => None,
        };
        found.push((finding, about));
        if tolerated.is_empty() {
            CostGrade::Breach(breach)
        } else {
            CostGrade::Tolerated
        }
    }
}
