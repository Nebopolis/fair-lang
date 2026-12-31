//! A design's questions, gathered goal by goal, with the families, the
//! functions and the machines they read held once each.

use std::collections::BTreeMap;

use fair_base::{Digest, Plainly, Word as _};
use fair_interp::interp::handles::Given;
use fair_interp::interp::interpreted::Interpreted;
use fair_interp::interp::session::{Bodies, Interpreting, OverDesign, Trusted};
use fair_interp::interp::theory::Theory as _;
use fair_names::symbols::{Callable, Group as _};
use fair_prove::{Asks, Followed, ForInputs, Part, Posed, Reach, Stated};
use fair_sema::model::declared::kind;
use fair_sema::model::handles::MachineRef;
use fair_value::EvalValue;

use crate::question::{
    Asked, AtState, Case, Fact, Family, Function, Goal, Machine, Question, Questions, Shared,
};
use crate::write::{Writer, Written};

/// What `lean/` proves of std: of each function with no body, that some answer meets all
/// that is stated of it, and each rule under a function.
const SHOWN_IN_LEAN: &[&str] = &[
    "std.formats.read_stored",
    "std.formats.stored",
    "std.graph.reach",
    "std.num.denominator",
    "std.num.floor",
    "std.sets.dedupe",
    "std.sets.entries",
    "std.sets.ordered_union",
    "std.sets.rank",
    "std.sets.values",
    "std.strings.chars",
    "std.strings.decimal",
    "std.strings.decimal.is_written_in_digits",
    "std.strings.folder_of.is_plain_too",
    "std.strings.hex_of",
    "std.strings.in_folder.lies_right_in_it",
    "std.strings.lengthened.lies_in_the_same_folder",
    "std.strings.listing.reads_as_its_parts_line_by_line",
    "std.strings.made_of.is_one_word_where_the_letters_are",
    "std.strings.made_of.needs_no_trimming_where_the_letters_are_one_word",
    "std.strings.opens_with.is_so_where_it_starts_with_it",
    "std.strings.path_of.is_plain_where_it_is_one_step",
    "std.strings.split",
    "std.tables.line_over.adds_its_line",
];

/// Where a goal stands in its design, in a reader's words.
#[derive(Clone, PartialEq, Eq, Debug, Default)]
pub struct Place {
    /// What it is about.
    pub about: String,
    /// The file and the line it is about.
    pub at: String,
    /// The word of its form.
    pub form: String,
    /// The step it is asked across, where it is one's.
    pub step: Option<String>,
}

/// The questions of one design, as its goals are written.
pub struct Recorder<'m> {
    within: &'m Interpreted,
    tables: Tables<'m>,
    machines: BTreeMap<String, Machine>,
    goals: Vec<Goal>,
}

/// What questions share: each family, function and fact, by its name.
#[derive(Default)]
struct Tables<'m> {
    families: BTreeMap<String, Family>,
    functions: BTreeMap<String, Function>,
    facts: BTreeMap<String, Fact>,
    /// The names two questions gave two functions or two facts, of which the
    /// first keeps its.
    clashes: Vec<String>,
    /// What each fact is of, by the name it comes from.
    sources: BTreeMap<String, Given<'m>>,
}

/// Holds `one` in `table` by `name`, or notes in `clashes` that the table
/// holds another.
fn hold<T: PartialEq>(
    table: &mut BTreeMap<String, T>,
    clashes: &mut Vec<String>,
    name: &str,
    one: T,
) {
    match table.get(name) {
        None => {
            table.insert(name.to_owned(), one);
        }
        Some(held) if *held == one => {}
        Some(_) => clashes.push(name.to_owned()),
    }
}

/// A question stated to a writer.
type Told<'m> = fair_prove::Question<Writer<'m>, Written>;

impl<'m> Tables<'m> {
    /// The question `told`, or why it is not written.
    fn question(&mut self, told: Told<'m>) -> Result<Question, String> {
        let wrote = told.domain.wrote(told.claim)?;
        self.sources.extend(wrote.sources);
        for family in wrote.families {
            self.families.entry(family.name.clone()).or_insert(family);
        }
        for function in wrote.functions {
            let name = function.name.clone();
            hold(&mut self.functions, &mut self.clashes, &name, function);
        }
        let mut shares = Vec::with_capacity(wrote.shared.len());
        for fact in wrote.shared {
            let said = format!("{:?} {:?}", fact.sorts, fact.holds);
            let name = format!("{} {}", fact.from, Digest::of(said.as_bytes()).word());
            hold(&mut self.facts, &mut self.clashes, &name, fact);
            shares.push(name);
        }
        Ok(Question {
            part: match told.part {
                Part::Goal => "goal".to_owned(),
                Part::Event(nth) => format!("event {nth}"),
                Part::Call(nth) => format!("call {nth}"),
                Part::Order => "order".to_owned(),
                Part::Start(nth) => format!("start {nth}"),
                Part::Guard => "guard".to_owned(),
                Part::Choice => "choice".to_owned(),
            },
            asks: match told.asks {
                Asks::Always => "always",
                Asks::Sometimes => "sometimes",
                Asks::Kept => "kept",
                Asks::Takes => "takes",
                Asks::Stated => "stated",
                Asks::Condition => "condition",
            }
            .to_owned(),
            values: wrote.values,
            functions: wrote.own,
            given: wrote.given,
            shares,
            claim: wrote.claim,
            notes: wrote.notes,
            lacks: wrote.lacks,
        })
    }

    /// None or the one question `told`, or why it is not written.
    fn maybe(&mut self, told: Option<Told<'m>>) -> Result<Vec<Question>, String> {
        told.map(|told| self.question(told)).into_iter().collect()
    }

    fn at_states(
        &mut self,
        states: Vec<fair_prove::AtState<'m, Writer<'m>, Written>>,
    ) -> Result<Vec<AtState>, String> {
        let each = states.into_iter().map(|at| {
            Ok(AtState {
                state: at.state.path().to_string(),
                chosen: self.maybe(at.chosen)?,
            })
        });
        each.collect()
    }

    /// The states `followed` starts in and its cases, or why one of its
    /// questions is not written.
    fn followed(
        &mut self,
        followed: Followed<'m, Writer<'m>, Written>,
    ) -> Result<(Vec<AtState>, Vec<Case>), String> {
        let initial = self.at_states(followed.initial)?;
        let cases = followed.cases.into_iter().map(|case| {
            Ok(Case {
                from: self.at_states(case.from)?,
                to: self.at_states(case.to)?,
                exits: case.exits,
                guard: self.maybe(case.guard)?,
            })
        });
        Ok((initial, cases.collect::<Result<_, String>>()?))
    }
}

impl<'m> Recorder<'m> {
    /// A recorder of the goals asked of the design `within` interprets.
    #[must_use]
    pub fn over(within: &'m Interpreted) -> Recorder<'m> {
        Recorder {
            within,
            tables: Tables::default(),
            machines: BTreeMap::new(),
            goals: Vec::new(),
        }
    }

    /// Writes the goal `goal`, which stands at `place`.
    pub fn goal(&mut self, goal: &fair_prove::Goal<'m>, place: Place) {
        self.goal_by(goal.into(), None, place);
    }

    /// Writes the goal or the part of one `posed`, which stands at `place`, its
    /// calls read by `bodies` alone where it is some.
    pub fn goal_by(&mut self, posed: Posed<'_, 'm>, bodies: Option<&Bodies<'m>>, place: Place) {
        let within = self.within;
        let asked = match posed.state(within, bodies, &mut || Writer::over(within)) {
            Stated::Asked(told) => {
                let each = told.into_iter().map(|one| self.tables.question(one));
                match each.collect() {
                    Ok(each) => Asked::Questions { each },
                    Err(why) => Asked::Gap { why },
                }
            }
            Stated::Unmeant(why) => Asked::Gap {
                why: Plainly(&why).to_string(),
            },
            Stated::Computed => Asked::Computed,
            Stated::Runs => Asked::Runs,
            Stated::Reach(Reach::Reached(state)) => Asked::Reached {
                machine: self.machine(state.machine()),
                state: state.path().to_string(),
            },
            Stated::Reach(Reach::Left(state)) => Asked::Left {
                machine: self.machine(state.machine()),
                state: state.path().to_string(),
            },
        };
        self.goals.push(Goal {
            about: place.about,
            at: place.at,
            form: place.form,
            step: place.step.into_iter().collect(),
            verdict: Vec::new(),
            asked,
        });
    }

    /// Writes a goal whose answer is known: that each of `calls` of `of`, at
    /// its arguments, gives the value that evaluation computed.
    pub fn calls(&mut self, of: Callable, calls: &[(Vec<EvalValue>, EvalValue)]) {
        let within = self.within;
        let mut domain = Writer::over(within);
        let mut s: Interpreting<'m, Writer<'m>, OverDesign> =
            Interpreting::over(within, Trusted::All);
        let mut claim = domain.truth_of(true);
        for (args, gives) in calls {
            let one = s.call_gives(of, args, gives, &mut domain);
            claim = domain.and(claim, one);
        }
        s.give_laws(&mut domain);
        let symbols = within.model().signed().names().symbols();
        self.known(symbols.show(of.symbol()), "calls", domain, claim);
    }

    /// Writes the laws of std a goal may be given, and what std states of each
    /// function of [`SHOWN_IN_LEAN`], each as a fact that a claim which is true is given.
    /// Then writes each rule of that list as the goal the check asks.
    pub fn std_laws(&mut self) {
        let model = self.within.model();
        let is_shown = |path: &str| SHOWN_IN_LEAN.contains(&path);
        let functions = (model.every::<kind::Fn>()).filter(|of| is_shown(&of.path().to_string()));
        let functions: Vec<Callable> = functions.map(|of| Callable::Fn(of.id())).collect();
        self.given("std", "laws", |s, w| s.give_std_laws(w));
        self.given("std.promises", "promises", |s, w| {
            for of in functions {
                s.give_promise(of, w);
            }
        });
        for rule in model.every::<kind::Rule>() {
            let about = rule.path().to_string();
            if is_shown(&about)
                && let Some(under) = rule.for_inputs()
            {
                let place = Place {
                    about,
                    form: "rule".to_owned(),
                    ..Place::default()
                };
                self.goal(&ForInputs::from(under).into(), place);
            }
        }
    }

    /// Writes the goal `about` of a claim which is true, given what `give` gives.
    fn given(
        &mut self,
        about: &str,
        form: &str,
        give: impl FnOnce(&mut Interpreting<'m, Writer<'m>, OverDesign>, &mut Writer<'m>),
    ) {
        let mut domain = Writer::over(self.within);
        let mut s = Interpreting::over(self.within, Trusted::All);
        give(&mut s, &mut domain);
        let claim = domain.truth_of(true);
        self.known(about.to_owned(), form, domain, claim);
    }

    /// Writes the goal `about` whose claim is known to hold, as the one
    /// question `form`.
    fn known(&mut self, about: String, form: &str, domain: Writer<'m>, claim: Written) {
        let told = fair_prove::Question {
            part: Part::Goal,
            domain,
            asks: Asks::Always,
            claim,
        };
        self.goals.push(Goal {
            about,
            at: String::new(),
            form: form.to_owned(),
            step: Vec::new(),
            verdict: Vec::new(),
            asked: match self.tables.question(told) {
                Ok(one) => Asked::Questions {
                    each: vec![Question {
                        part: form.to_owned(),
                        ..one
                    }],
                },
                Err(why) => Asked::Gap { why },
            },
        });
    }

    /// The name of `machine`, which is written once.
    fn machine(&mut self, machine: MachineRef<'m>) -> String {
        let name = machine.declared().path().to_string();
        if self.machines.contains_key(&name) {
            return name;
        }
        let within = self.within;
        let written = fair_prove::follow(machine, within, &mut || Writer::over(within))
            .map_err(|why| Plainly(&why).to_string())
            .and_then(|followed| self.tables.followed(followed));
        let (states, gap) = match written {
            Ok(states) => (states, Vec::new()),
            Err(why) => ((Vec::new(), Vec::new()), vec![why]),
        };
        let (initial, cases) = states;
        let made = Machine {
            name: name.clone(),
            initial,
            cases,
            gap,
        };
        self.machines.insert(name.clone(), made);
        name
    }

    /// What each fact of the questions is of, by the name it comes from.
    #[must_use]
    pub const fn sources(&self) -> &BTreeMap<String, Given<'m>> {
        &self.tables.sources
    }

    /// The design's questions, with what they read.
    #[must_use]
    pub fn recorded(self) -> Questions {
        Questions {
            families: self.tables.families.into_values().collect(),
            functions: self.tables.functions.into_values().collect(),
            facts: (self.tables.facts.into_iter())
                .map(|(name, fact)| Shared { name, fact })
                .collect(),
            clashes: self.tables.clashes,
            machines: self.machines.into_values().collect(),
            goals: self.goals,
        }
    }
}
