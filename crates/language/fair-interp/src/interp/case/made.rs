//! The values the cases of one size give, made where evaluation first reads
//! them. Each choice a value takes is a step of one path, and the next case
//! takes the next step.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap, VecDeque};
use std::rc::Rc;

use fair_lang_base::Rational;
use fair_names::symbols::{FieldId, RuleId, Sym, VarId, VariantId};
use fair_sema::model::Modelled;
use fair_sema::model::place::Root;
use fair_syntax::{CollectionKind, NodeRef};
use fair_terms::ReadBy;
use fair_types::kind::{Base, EnumHeld, TyForm, TyId, kinds};
use fair_types::num::NumBase;
use fair_value::{EvalValue, Opaque, OpaqueKind, ValueOf};

use super::super::handles::AtTypes;
use super::along::{Along, Graph};
use super::fixed::FixedParts;
use super::mail::Mail;
use super::run::{At, Far, Held, Kept, Running};
use super::{Cut, Input, Reads, Stand, for_each_leaf};
use crate::eval::Eval;
use crate::interp::ends::Ends;

/// The most ints a type holds that are each tried.
const EVERY: usize = 4096;

/// The most ints a type holds that are each tried of one input or member
/// among others.
const FEW: usize = 256;

/// The most states of runs that are kept.
const STATES: usize = 20_000;

/// How many types within one another are read for how many values one has.
const NESTED: usize = 4;

/// How deep a value nests before each part of it is its least.
const DEEP: usize = 12;

/// The texts of the forms a design's types ask for, but for those of one
/// letter alone.
const TEXTS: [&str; 8] = ["/a", "/b", "a/b", "a.rs", "b.rs", "a/b.rs", "1", ""];

/// How long the new texts of one letter alone are.
const LONG: [usize; 21] = [
    1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 20, 24, 32, 40, 64,
];

/// The new texts a value is made of, in order: a letter, then those of the
/// forms a design's types ask for, then longer ones.
fn plain_texts() -> impl Iterator<Item = String> {
    let each = |long: usize| ('a'..='h').map(move |one| one.to_string().repeat(long));
    let (first, longer) = LONG.split_at(1);
    (first.iter().flat_map(move |long| each(*long)))
        .chain(TEXTS.iter().map(|one| (*one).to_owned()))
        .chain(longer.iter().flat_map(move |long| each(*long)))
}

/// A letter of each group that `texts` tell apart, by which of them hold it,
/// and one that none holds.
fn letters_apart<'t>(texts: &[&'t str]) -> Vec<&'t str> {
    let held = (texts.iter()).flat_map(|text| {
        text.char_indices()
            .map(|(at, letter)| &text[at..at + letter.len_utf8()])
    });
    let mut apart: BTreeMap<Vec<bool>, &str> = BTreeMap::new();
    for letter in held.chain(["a", "A", "0", "~", "é", "\u{2020}"]) {
        let holds = texts.iter().map(|text| text.contains(letter)).collect();
        apart.entry(holds).or_insert(letter);
    }
    apart.into_values().collect()
}

/// The new numbers a value is made of.
const NUMBERS: [i128; 24] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 20, 50, 99, 100, 101, 1000, 1024, 10_000, 100_000, 1_000_000,
    -1, -2, -3,
];

/// How many opaque values are told apart.
const OPAQUE: u32 = 64;

/// The most texts a question writes that the texts it reads inside are made of.
const PIECES: usize = 3;

/// The choices one case takes, of which the next case takes the next.
#[derive(Default)]
struct Path {
    /// Each choice taken, with how many there were.
    taken: Vec<(usize, usize)>,
    /// How many of them this case has read.
    at: usize,
}

impl Path {
    /// The choice this case takes of `count`.
    fn of(&mut self, count: usize) -> usize {
        if count <= 1 {
            return 0;
        }
        if self.at == self.taken.len() {
            self.taken.push((0, count));
        }
        let taken = self.taken.get(self.at).map_or(0, |(one, _)| *one);
        self.at += 1;
        taken
    }

    /// Takes the next choices after the first `from` of this case, which
    /// stand: false where there are none.
    fn again(&mut self, from: usize) -> bool {
        self.taken.truncate(self.at);
        self.at = from;
        while self.taken.len() > from {
            if let Some((one, count)) = self.taken.pop()
                && one + 1 < count
            {
                self.taken.push((one + 1, count));
                return true;
            }
        }
        false
    }
}

/// What the cases so far were found to read, which each later one varies.
#[derive(Default)]
struct Learned {
    /// The fields read of a record or a variant.
    fields: BTreeSet<FieldId>,
    /// The types whose texts or numbers are read inside.
    inside: BTreeSet<TyId>,
    /// The texts and numbers written in what is read.
    written: BTreeSet<EvalValue>,
    /// The records and the variants with fields written in what is read.
    wholes: BTreeSet<EvalValue>,
    /// The texts its functions look for.
    sought: BTreeSet<&'static str>,
    /// Whether a text is read letter by letter.
    letters: bool,
    /// The machines beside its own a run takes steps of.
    machines: BTreeSet<usize>,
    /// The rules of states a run is given.
    rules: BTreeSet<RuleId>,
    /// Whether runs note when each event comes.
    timed: bool,
    /// Whether what a step sends comes once, and in turn.
    ordered: bool,
}

impl Learned {
    /// How much it holds, which only grows.
    fn count(&self) -> usize {
        let read = self.fields.len() + self.inside.len() + self.written.len() + self.sought.len();
        let told = [self.letters, self.timed, self.ordered];
        let told: usize = told.map(usize::from).iter().sum();
        read + self.wholes.len() + self.machines.len() + self.rules.len() + told
    }
}

/// How many values that differ are kept of a type.
const WAYS: usize = 64;

/// Things that differ, such as the values of a type.
#[derive(Clone)]
struct Ways<T> {
    each: Rc<[T]>,
    /// Whether there is no other.
    whole: bool,
}

impl<T> Ways<T> {
    /// None found, where there may be some.
    fn unknown() -> Ways<T> {
        Ways {
            each: Rc::default(),
            whole: false,
        }
    }
}

/// The fields of a record or a variant, each with a value.
type Filled = Vec<(FieldId, EvalValue)>;

/// Each way to take one value of each of `parts`, at most [`WAYS`], the first
/// part's changing fastest.
fn products(parts: &[Ways<EvalValue>]) -> Ways<Vec<EvalValue>> {
    let all = (parts.iter()).fold(1usize, |all, part| all.saturating_mul(part.each.len()));
    let whole = all <= WAYS && parts.iter().all(|part| part.whole);
    let way = |mut nth: usize| {
        let each = parts.iter().map(|part| {
            let at = nth % part.each.len();
            nth /= part.each.len();
            part.each[at].clone()
        });
        each.collect()
    };
    Ways {
        each: (0..all.min(WAYS)).map(way).collect(),
        whole,
    }
}

/// The whole numbers beside `n`.
fn beside(n: Rational) -> [Rational; 2] {
    let one = Rational::from(1);
    [
        n.checked_sub(one).unwrap_or(n),
        n.checked_add(one).unwrap_or(n),
    ]
}

/// What a type reads of the texts and numbers asked whether they are of it.
#[derive(Clone, Default, PartialEq, Eq)]
struct Own {
    /// The texts and numbers it writes.
    written: BTreeSet<EvalValue>,
    /// Whether it reads a text letter by letter.
    letters: bool,
}

/// The small texts or numbers of a type, with the place of each.
struct Small {
    each: Vec<EvalValue>,
    at: BTreeMap<EvalValue, usize>,
    /// Why they are not every value of it, none where they are.
    cut: Option<Cut>,
}

/// What the value a case makes is.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Makes {
    /// What a place holds before a step of a run.
    Before,
    #[default]
    Other,
}

/// An input that a case read.
#[derive(Clone)]
pub(super) struct ReadInput {
    pub(super) input: Input,
    /// Its type, which a call that was given its value does not say.
    pub(super) ty: Option<TyId>,
    /// None where the case has none.
    pub(super) value: Option<EvalValue>,
}

/// What one case holds.
#[derive(Clone, Default)]
pub(super) struct Now {
    /// Each input the case read.
    pub(super) inputs: Vec<ReadInput>,
    /// The texts, numbers and opaque values it holds, by their type with no
    /// refinement.
    met: Vec<(TyId, EvalValue)>,
    /// The type each was made of.
    made_of: Vec<(EvalValue, TyId)>,
    /// Each way the fields a type's values are only compared by were filled.
    rests: Vec<(Holder, usize)>,
    /// The value of each input that is no text, number or opaque value, by
    /// its type with no refinement.
    wholes: Vec<(TyId, EvalValue)>,
    /// How many of the values it holds, and of the ways their other fields
    /// are filled, were new where made.
    new: usize,
    /// How many calls it was asked the value of.
    pub(super) given: usize,
    /// Whether a call it gave no value yet has none.
    pub(super) closed: bool,
    /// Whether what breaks at it is asked whether functions the design allows
    /// give the results it gave.
    pub(super) fills: bool,
    /// Each call it gave a value at which all that is stated of it was given.
    pub(super) stated: Vec<Input>,
    /// Whether it gave an input a value its type refuses.
    pub(super) refused: bool,
    /// The texts, numbers and opaque values it gave inputs and calls.
    gave: BTreeSet<EvalValue>,
    /// The value each binder being read over every value of a type is read at,
    /// with one no binder in it is to take for a new one, the innermost last.
    pub(super) held: Vec<(EvalValue, Option<EvalValue>)>,
    /// How many members such binders were read at.
    pub(super) places: usize,
    /// Whether small values stand for each in such a binder.
    pub(super) stand: Stand,
    makes: Makes,
    /// Where the run it takes stands, where it takes one.
    pub(super) run: Option<Running>,
}

/// A call of what no body computes, at its arguments.
type Call = (AtTypes<ReadBy>, Box<[EvalValue]>);

/// All that what comes after a state of a run reads of what was before.
#[derive(Clone, PartialEq, Eq, Hash)]
struct State {
    /// What each place read or written so far holds there.
    held: BTreeMap<At, Option<EvalValue>>,
    /// What each call gave, the same all along the run.
    calls: BTreeMap<Call, Option<EvalValue>>,
    kept: Kept,
}

/// The places and the calls a state says something of.
type SaysOf = (Box<[At]>, Box<[Call]>);

/// The states runs reached.
#[derive(Default)]
struct Reached {
    /// Each with its place in the graph, where a rule asks for one.
    each: HashMap<State, usize>,
    /// What each says something of.
    said: BTreeSet<SaysOf>,
}

impl Reached {
    /// Whether what may come after `state` may come after one already reached:
    /// one that says the same of less, as what it does not say may be anything.
    fn covers(&self, state: &State) -> bool {
        let sure = state.kept.as_sure();
        self.said.iter().any(|(places, calls)| {
            let held = places
                .iter()
                .map(|at| Some((at.clone(), state.held.get(at)?.clone())));
            let gave = calls
                .iter()
                .map(|call| Some((call.clone(), state.calls.get(call)?.clone())));
            let (Some(held), Some(calls)) = (held.collect(), gave.collect()) else {
                return false;
            };
            let kept = state.kept.clone();
            let mut less = State { held, calls, kept };
            self.each.contains_key(&less)
                || sure.as_ref().is_some_and(|sure| {
                    less.kept.clone_from(sure);
                    self.each.contains_key(&less)
                })
        })
    }

    /// Adds `state`, with its place in the graph.
    fn adds(&mut self, state: State, at: usize) {
        let said = (
            state.held.keys().cloned().collect(),
            state.calls.keys().cloned().collect(),
        );
        self.said.insert(said);
        self.each.insert(state, at);
    }
}

/// A record or a variant, by its type with no refinement.
type Holder = (TyId, Option<VariantId>);

/// What values hold.
#[derive(Default)]
struct Had {
    /// The texts, numbers and opaque values, by their type with no refinement.
    met: Vec<(TyId, EvalValue)>,
    /// How the fields nothing reads were filled.
    rests: BTreeSet<(Holder, usize)>,
}

/// What a question looks for among its cases, which says what a call no body
/// gives may give there.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Seeks {
    /// One it breaks at. No value of what the design says nothing of breaks it.
    Break,
    /// Results of calls that meet all that is stated of them.
    Table,
    /// One it holds at, which any value the design allows may show.
    Holding,
}

/// The values of the cases of one size.
pub(super) struct Values<'m> {
    model: &'m Modelled,
    /// What holds a value to its type.
    typed: Eval<'m>,
    /// What that reads.
    type_reads: Rc<RefCell<Reads>>,
    /// A node of the model, at which a value is asked whether it is of a type.
    at: Option<NodeRef>,
    size: usize,
    /// How many more steps evaluation may take.
    left: Rc<Cell<u64>>,
    path: Path,
    learned: Learned,
    /// How much was learned when the cases last started, none before they do.
    counted: Option<usize>,
    /// Whether a type asks something of its values whole.
    asking: HashMap<TyId, bool>,
    /// Whether a text, a number or an opaque value is of a type, none when unread.
    allowed: HashMap<(TyId, EvalValue), Option<bool>>,
    /// What each type was found to read of those.
    owns: HashMap<TyId, Own>,
    /// The types that did not answer whether some value is of them.
    unread: BTreeSet<TyId>,
    /// The values found of each type the question only compares.
    pools: HashMap<TyId, Ways<EvalValue>>,
    /// Values that differ of each type the question does not read.
    ways: HashMap<TyId, Ways<EvalValue>>,
    /// The fields whose ways are being found, each inside the one before.
    filling: Vec<FieldId>,
    /// The ways to fill the fields the question does not read.
    /// The first of each are those the question writes, this many.
    rests: HashMap<Holder, (usize, Ways<Filled>)>,
    /// The small values of each type read inside.
    smalls: HashMap<TyId, Rc<Small>>,
    /// The results a call is given one of, by its type, where the case fills a
    /// table of calls.
    listed: HashMap<TyId, Rc<[EvalValue]>>,
    pub(super) seeks: Seeks,
    /// Whether a call was given one of some of the results of its type alone.
    pub(super) lists_some: bool,
    /// Whether a table was given what is stated at some of the values of its
    /// variables alone.
    pub(super) leaves_some: bool,
    pub(super) cut: BTreeSet<Cut>,
    /// The first type of which too few values were found.
    pub(super) unmade: Option<TyId>,
    reached: Reached,
    pub(super) graph: Graph,
    /// Those the cases to come go on from, the nearest to a start first.
    from: VecDeque<Now>,
    /// What each case starts with: the state it goes on from, where it is of a
    /// run that started.
    root: Now,
    /// Whether runs go on from there, the same for each step they may take:
    /// none until one is asked for.
    goes_on: Option<bool>,
    /// Fixed whole/field values and enum variants for the input being built.
    fixed: FixedParts,
    /// Current field path inside the input being built.
    field_path: Vec<FieldId>,
    pub(super) now: Now,
}

impl<'m> Values<'m> {
    /// The values of the size `size`, held to their types by `typed`, which
    /// notes in `type_reads` what it reads.
    pub(super) fn of(
        model: &'m Modelled,
        (typed, type_reads): (Eval<'m>, Rc<RefCell<Reads>>),
        at: Option<NodeRef>,
        size: usize,
        left: Rc<Cell<u64>>,
    ) -> Values<'m> {
        Values {
            model,
            typed,
            type_reads,
            at,
            size,
            left,
            path: Path::default(),
            learned: Learned::default(),
            counted: None,
            asking: HashMap::new(),
            allowed: HashMap::new(),
            owns: HashMap::new(),
            unread: BTreeSet::new(),
            pools: HashMap::new(),
            ways: HashMap::new(),
            filling: Vec::new(),
            rests: HashMap::new(),
            smalls: HashMap::new(),
            listed: HashMap::new(),
            seeks: Seeks::Break,
            lists_some: false,
            leaves_some: false,
            cut: BTreeSet::new(),
            unmade: None,
            reached: Reached::default(),
            graph: Graph::default(),
            from: VecDeque::new(),
            root: Now::default(),
            goes_on: None,
            fixed: FixedParts::default(),
            field_path: Vec::new(),
            now: Now::default(),
        }
    }

    /// Moves to the next case, false after the last of this size. What the
    /// last case was found to read, `reads`, starts them again where some of
    /// it is new.
    pub(super) fn next(&mut self, reads: Reads) -> bool {
        self.learn(reads);
        let learned = self.learned.count();
        if self.counted.is_none_or(|counted| learned > counted) {
            self.counted = Some(learned);
            self.path = Path::default();
            self.smalls.clear();
            self.rests.clear();
            self.cut.clear();
            self.reached = Reached::default();
            self.graph = Graph::default();
            self.from.clear();
            (self.root, self.goes_on) = (Now::default(), None);
        } else if !self.path.again(0) {
            // Each step from one state was taken, so runs go on from the next.
            let Some(state) = self.from.pop_front() else {
                return false;
            };
            (self.root, self.goes_on) = (state, None);
            self.path = Path::default();
        }
        self.now = self.root.clone();
        true
    }

    /// Takes the case from its first choice again.
    pub(super) fn again(&mut self) {
        self.path.at = 0;
        self.now = self.root.clone();
    }

    /// Takes in what evaluation was found to read.
    fn learn(&mut self, reads: Reads) {
        self.learned.fields.extend(reads.fields);
        self.learned.written.extend(reads.written);
        self.learned.wholes.extend(reads.wholes);
        self.learned.sought.extend(reads.sought);
        self.learned.letters |= reads.letters;
        for value in reads.inside {
            let made_of = self.now.made_of.iter().filter(|(one, _)| *one == value);
            self.learned.inside.extend(made_of.map(|(_, ty)| *ty));
        }
        // One that may be a value a term makes is not only one met or a new one.
        let had =
            |one: &EvalValue| self.learned.written.contains(one) || self.now.gave.contains(one);
        let made: Vec<EvalValue> = (reads.seen.values.into_iter())
            .filter(|one| !had(one))
            .collect();
        let mut types: Vec<TyId> = self.now.made_of.iter().map(|(_, ty)| *ty).collect();
        types.sort_unstable_by(|a, b| self.model.signed().types().in_order(*a, *b));
        types.dedup();
        for ty in types {
            let bare = self.bare(ty);
            if !self.learned.inside.contains(&ty)
                && made
                    .iter()
                    .any(|one| self.is_leaf_of(bare, one) && self.allows(ty, one))
            {
                self.learned.inside.insert(ty);
            }
        }
    }

    /// The choice this case takes of `count` things that are no value.
    pub(super) fn choose(&mut self, count: usize) -> usize {
        self.path.of(count)
    }

    /// std's `now`.
    pub(super) fn now_var(&self) -> VarId {
        self.model.vocab().now()
    }

    /// The type of what the place at `path` of `root` holds, through the
    /// fields of records.
    pub(super) fn place_ty(
        &self,
        root: Root,
        path: &[fair_sema::model::place::Part],
    ) -> Option<TyId> {
        let signed = self.model.signed();
        let whole = root.ty(signed.sigs(), None)?;
        path.iter().try_fold(whole, |ty, part| match part {
            fair_sema::model::place::Part::Field(f) => signed.field_ty(self.bare(ty), *f),
            fair_sema::model::place::Part::Read(fn_id) => {
                self.model.reads_held_result(*fn_id, self.bare(ty))
            }
        })
    }

    /// The fields of a record of `ty`, none for any other type.
    pub(super) fn fields_of(&self, ty: TyId) -> Option<Vec<FieldId>> {
        let signed = self.model.signed();
        let TyForm::Record(form) = signed.types().kind(self.bare(ty)) else {
            return None;
        };
        Some(signed.names().layouts().fields_of(form.of)?.ok()?.collect())
    }

    /// The record of `ty` whose fields hold `each`: none, which refuses the
    /// case, where `ty` has none such.
    pub(super) fn record(&mut self, ty: TyId, each: Filled) -> Option<EvalValue> {
        let signed = self.model.signed();
        let TyForm::Record(form) = signed.types().kind(self.bare(ty)) else {
            return None;
        };
        let made = ValueOf::record(form.of, signed.names().layouts(), each).ok()?;
        let allows = self.allows(ty, &made);
        self.now.refused |= !allows;
        allows.then_some(made)
    }

    /// Which machines beside its own a run takes steps of, among those of the
    /// design, and the rules of states it is given.
    pub(super) fn needed(&self) -> (BTreeSet<usize>, BTreeSet<RuleId>) {
        (self.learned.machines.clone(), self.learned.rules.clone())
    }

    /// How much runs were found to need.
    pub(super) fn needs(&self) -> usize {
        let runs = usize::from(self.learned.timed) + usize::from(self.learned.ordered);
        self.learned.machines.len() + self.learned.rules.len() + runs
    }

    /// Notes that runs take steps of `machines` too.
    pub(super) fn joins(&mut self, machines: Vec<usize>) {
        self.learned.machines.extend(machines);
    }

    /// Notes that `rule` is given of each state of a run.
    pub(super) fn gives(&mut self, rule: RuleId) {
        self.learned.rules.insert(rule);
    }

    /// Whether runs note when each event comes.
    pub(super) const fn is_timed(&self) -> bool {
        self.learned.timed
    }

    /// Notes that runs note when each event comes: whether that is new.
    pub(super) const fn times(&mut self) -> bool {
        !std::mem::replace(&mut self.learned.timed, true)
    }

    /// Whether what a step sends comes once, and in turn.
    pub(super) const fn is_ordered(&self) -> bool {
        self.learned.ordered
    }

    /// Notes that what a step sends is to come once, and in turn.
    pub(super) const fn orders(&mut self) {
        self.learned.ordered = true;
    }

    /// Whether runs may take more steps than `far` says each does: as long as
    /// they are all there is left to ask.
    pub(super) fn may_go_on(&mut self, taken: usize, far: Far) -> bool {
        let grows = || self.cut.iter().any(|cut| cut.grows());
        let goes_on = || taken < far.each || taken < far.most && !grows();
        *self.goes_on.get_or_insert_with(goes_on)
    }

    /// Has cases go on from the state the run stands in, after those from each
    /// state reached before.
    pub(super) fn goes_on_from(&mut self) {
        let mut state = self.now.clone();
        state.inputs.retain(|read| !read.input.is_of_run());
        self.from.push_back(state);
        if self.reached.each.len() > STATES {
            self.left.set(0);
        }
    }

    /// Notes that runs go on from the state the run stands in that are not
    /// followed.
    pub(super) fn leaves_off(&mut self) {
        self.cuts(Cut::Steps);
    }

    /// Notes that a larger size may have other cases, for `cut`. Where the case
    /// is a step of a run, those go on from the state it was taken from.
    pub(super) fn cuts(&mut self, cut: Cut) {
        self.cut.insert(cut);
        if let Some(at) = self.now.run.as_ref().and_then(|run| run.from) {
            self.graph.leaves_off(at);
        }
    }

    /// Whether some run reached a state.
    pub(super) fn has_reached(&self) -> bool {
        !self.reached.each.is_empty()
    }

    /// Whether a run, along which `along` is asked where some rule is, is the
    /// first to reach the state it stands in: another that does goes on as it
    /// did.
    pub(super) fn reaches(&mut self, along: Option<&Along<'_>>) -> bool {
        let Some(run) = &self.now.run else {
            return true;
        };
        let calls = self.now.inputs.iter().filter_map(|read| match &read.input {
            Input::Call(of, args) => Some(((*of, args.clone()), read.value.clone())),
            Input::Atom(_) | Input::At(..) => None,
        });
        let (held, kept) = run.stands();
        let state = State {
            held: held.clone(),
            calls: calls.collect(),
            kept: kept.clone(),
        };
        let Some(along) = along.filter(|along| along.waits()) else {
            let is_first = !self.reached.covers(&state);
            if is_first {
                self.reached.adds(state, 0);
            }
            return is_first;
        };
        // What a run comes to in the end is asked of each state alone.
        let known = self.reached.each.get(&state).copied();
        let at = known.unwrap_or_else(|| {
            let at = self.graph.adds();
            self.reached.adds(state, at);
            at
        });
        if let Some(run) = &mut self.now.run {
            let owes = run.kept.carried.owes.iter().copied();
            let waits = owes.filter(|nth| along.claims[*nth].waits()).collect();
            self.graph.stands(at, run.came(), run.started(), waits);
            run.from = Some(at);
        }
        known.is_none()
    }

    /// Forgets each value the run met that no place holds any more, nor what
    /// was sent, nor a call that has its result: what it takes from here on may
    /// be it as well as any other new one.
    pub(super) fn forget(&mut self, held: &Held, mail: &Mail) {
        let mut had = Had::default();
        let mut wholes = Vec::new();
        let places = held.iter().filter_map(|((root, path), value)| {
            Some((self.place_ty(*root, path)?, value.as_ref()?))
        });
        for (ty, value) in mail.each().chain(places) {
            self.holds(ty, value, &mut had);
            let bare = self.bare(ty);
            if !self.is_leaf(bare) {
                wholes.push((bare, value.clone()));
            }
        }
        // The types of what a call is at are not known here, so all that was
        // met of what it holds is kept.
        let mut of_calls = Vec::new();
        for read in &self.now.inputs {
            if let Input::Call(_, args) = &read.input {
                of_calls.extend(args.iter().chain(&read.value));
            }
        }
        let mut leaves = BTreeSet::new();
        for value in &of_calls {
            for_each_leaf(value, &mut |one| {
                leaves.insert(one.clone());
            });
        }
        let is_plain = |one: &&EvalValue| match one {
            ValueOf::Text(_)
            | ValueOf::Num(_)
            | ValueOf::Opaque(_)
            | ValueOf::Truth(_)
            | ValueOf::None => true,
            ValueOf::Variant(fields) => fields.iter().next().is_none(),
            _ => false,
        };
        if !of_calls.iter().all(is_plain) {
            had.rests.extend(self.now.rests.iter().copied());
        }
        wholes.extend(
            { self.now.wholes.iter() }
                .filter(|(_, one)| of_calls.contains(&one))
                .cloned(),
        );
        had.met.extend(
            { self.now.met.iter() }
                .filter(|(_, one)| leaves.contains(one))
                .cloned(),
        );
        for each in [&mut had.met, &mut wholes] {
            each.sort();
            each.dedup();
        }
        (self.now.met, self.now.wholes) = (had.met, wholes);
        self.now.rests = had.rests.into_iter().collect();
    }

    /// Adds to `had` what `value`, of `ty`, holds.
    fn holds(&self, ty: TyId, value: &EvalValue, had: &mut Had) {
        let bare = self.bare(ty);
        let signed = self.model.signed();
        if self.is_leaf(bare) {
            if self.is_leaf_of(bare, value) {
                had.met.push((bare, value.clone()));
            }
            return;
        }
        match (signed.types().kind(bare), value) {
            (_, ValueOf::Record(fields)) => {
                self.filled((bare, None), value, had);
                for (field, one) in fields.iter() {
                    if let Some(ty) = signed.field_ty(bare, field) {
                        self.holds(ty, one, had);
                    }
                }
            }
            (TyForm::Enum(_) | TyForm::Arm(_), ValueOf::Variant(fields)) => {
                self.filled((bare, Some(fields.of())), value, had);
                for (field, one) in fields.iter() {
                    if let Some(ty) = signed.field_ty(bare, field) {
                        self.holds(ty, one, had);
                    }
                }
            }
            (TyForm::Optional(kinds::Optional(of)), one) => self.holds(*of, one, had),
            (TyForm::Listed(form), ValueOf::List(_) | ValueOf::Set(_)) => {
                for one in value.members().unwrap_or_default() {
                    self.holds(form.of, one, had);
                }
            }
            (TyForm::Map(form), ValueOf::Map(pairs)) => {
                for (key, held) in pairs {
                    self.holds(form.key, key, had);
                    self.holds(form.value, held, had);
                }
            }
            (TyForm::Tuple(kinds::Tuple(types)), ValueOf::Tuple(items)) => {
                for (ty, one) in types.iter().zip(items.iter()) {
                    self.holds(*ty, one, had);
                }
            }
            (TyForm::Sum(kinds::Sum(arms)), one) => {
                arms.iter().for_each(|ty| self.holds(*ty, one, had));
            }
            _ => {}
        }
    }

    /// Adds to `had` how the fields of `value`, of `holder`, that nothing reads
    /// were filled.
    fn filled(&self, holder: Holder, value: &EvalValue, had: &mut Had) {
        let Some((_, ways)) = self.rests.get(&holder) else {
            return;
        };
        let is_way =
            |way: &Filled| (way.iter()).all(|(field, one)| value.field(*field) == Some(one));
        let nth = ways.each.iter().position(is_way);
        had.rests.extend(nth.map(|nth| (holder, nth)));
    }

    pub(super) fn bare(&self, ty: TyId) -> TyId {
        self.model.signed().types().unrefined(ty)
    }

    /// The value of `input`, of the type `ty`, the same at each read.
    pub(super) fn input(&mut self, input: Input, ty: TyId) -> Option<EvalValue> {
        if let Some(known) = self.now.inputs.iter().find(|read| read.input == input) {
            return known.value.clone();
        }
        self.now.makes = match &input {
            Input::Atom(atom) | Input::At(_, atom)
                if self.now.run.is_some()
                    && atom.held_at().is_some_and(|(_, at)| at.is_before()) =>
            {
                Makes::Before
            }
            Input::Atom(_) | Input::At(..) | Input::Call(..) => Makes::Other,
        };
        // Nothing after a refused value is worth a choice.
        let made = match &input {
            Input::Call(..) if self.fills() => Self::listed,
            _ => |values: &mut Self, ty| values.value(ty, 0),
        };
        let value = (!self.now.refused).then(|| made(self, ty)).flatten();
        let bare = self.bare(ty);
        if let Some(whole) = &value
            && !self.is_leaf(bare)
        {
            self.now.wholes.push((bare, whole.clone()));
        }
        if let Some(whole) = &value {
            let gave = &mut self.now.gave;
            for_each_leaf(whole, &mut |one| {
                gave.insert(one.clone());
            });
        }
        self.now.inputs.push(ReadInput {
            input,
            ty: Some(ty),
            value: value.clone(),
        });
        value
    }

    /// Builds `input` of type `ty` with `fixed` whole/field values and variants.
    pub(super) fn input_fixed(
        &mut self,
        input: Input,
        ty: TyId,
        fixed: FixedParts,
    ) -> Option<EvalValue> {
        let prev = std::mem::replace(&mut self.fixed, fixed);
        let prev_path = std::mem::take(&mut self.field_path);
        let value = self.input(input, ty);
        self.fixed = prev;
        self.field_path = prev_path;
        value
    }

    /// Gives the call `call` the value `value`, chosen already.
    pub(super) fn give(&mut self, call: Input, value: &EvalValue) {
        let gave = &mut self.now.gave;
        for_each_leaf(value, &mut |one| {
            gave.insert(one.clone());
        });
        self.now.inputs.push(ReadInput {
            input: call,
            ty: None,
            value: Some(value.clone()),
        });
    }

    /// Adds to `each`, values of `ty`, those of `values` that are of it.
    pub(super) fn add_of(
        &mut self,
        ty: TyId,
        values: &[(TyId, EvalValue)],
        each: &mut Vec<EvalValue>,
    ) {
        for (of, one) in values {
            if self.bare(*of) == self.bare(ty) && !each.contains(one) && self.allows(ty, one) {
                each.push(one.clone());
            }
        }
    }

    /// Whether the case gives calls results that are to meet all that is stated.
    pub(super) fn fills(&self) -> bool {
        self.seeks == Seeks::Table || self.now.fills
    }

    /// A value of `ty` out of those a table gives its calls.
    fn listed(&mut self, ty: TyId) -> Option<EvalValue> {
        self.lists_some |= !self.ways(ty).whole;
        let known = self.listed.get(&ty).cloned();
        let each = known.unwrap_or_else(|| {
            let bare = self.bare(ty);
            let mut each = Vec::new();
            if self.is_leaf(bare) {
                each = self.small(bare, &self.own(ty));
            }
            for one in self.ways(ty).each.iter() {
                if !each.contains(one) {
                    each.push(one.clone());
                }
            }
            each.retain(|one| self.allows(ty, one));
            let each: Rc<[EvalValue]> = each.into();
            self.listed.insert(ty, Rc::clone(&each));
            each
        });
        if each.is_empty() {
            self.none_of(ty);
            return None;
        }
        each.get(self.path.of(each.len())).cloned()
    }

    /// The first values of `ty`, one more of them than the size, or each it
    /// has where `every`: none where it then has more than are found.
    pub(super) fn first_of(&mut self, ty: TyId, every: bool) -> Option<Vec<EvalValue>> {
        let ways = self.ways(ty);
        if every {
            return ways.whole.then(|| ways.each.to_vec());
        }
        self.leaves_some |= !ways.whole || ways.each.len() > self.size + 1;
        Some(ways.each.iter().take(self.size + 1).cloned().collect())
    }

    /// The values of `ty` the case met, those of `seen`, which its terms had,
    /// and those the binders around hold.
    pub(super) fn members(&mut self, ty: TyId, seen: &BTreeSet<EvalValue>) -> Vec<EvalValue> {
        let bare = self.bare(ty);
        if !self.is_leaf(bare) {
            let had = self.now.wholes.iter().filter(|(of, _)| *of == bare);
            let mut each: Vec<_> = had.map(|(_, value)| value.clone()).collect();
            each.retain(|one| self.allows(ty, one));
            return each;
        }
        let mut each = self.known(ty, bare);
        let held = self.now.held.iter().map(|(held, _)| held);
        let held: BTreeSet<EvalValue> = held.chain(seen).cloned().collect();
        let known: BTreeSet<EvalValue> = each.iter().cloned().collect();
        let held = self.of_type(ty, &held).into_iter();
        each.extend(held.filter(|one| !known.contains(one)));
        each
    }

    /// Those of `values` that are of `ty`.
    pub(super) fn of_type(&mut self, ty: TyId, values: &BTreeSet<EvalValue>) -> Vec<EvalValue> {
        let bare = self.bare(ty);
        let of = values.iter().filter(|one| self.is_leaf_of(bare, one));
        let mut each: Vec<EvalValue> = of.cloned().collect();
        each.retain(|one| self.allows(ty, one));
        each
    }

    /// Each text or number of `ty` that the size holds, none of another type.
    pub(super) fn small_ones(&mut self, ty: TyId) -> Vec<EvalValue> {
        let bare = self.bare(ty);
        self.small_of(ty, bare).each.clone()
    }

    /// The variable small values stand for each value of, where they do.
    pub(super) fn stood(&self) -> Option<Sym> {
        self.cut.iter().find_map(|cut| match cut {
            Cut::Stand(var) => Some(*var),
            _ => None,
        })
    }

    /// Each value of `ty`, a type of ints that states both ends, where they
    /// are few.
    pub(super) fn every_of(&mut self, ty: TyId) -> Option<Vec<EvalValue>> {
        let between = self.between(ty)?;
        let mut each: Vec<EvalValue> = between.map(Rational::from).map(ValueOf::Num).collect();
        each.retain(|one| self.allows(ty, one));
        (!self.unread.contains(&ty)).then_some(each)
    }

    /// The ints from one end `ty` states to the other, where they are few.
    fn between(&mut self, ty: TyId) -> Option<std::ops::RangeInclusive<i128>> {
        let bare = self.bare(ty);
        let int = TyForm::Base(kinds::BaseOf(Base::Num(NumBase::Int)));
        if *self.model.signed().types().kind(bare) != int {
            return None;
        }
        let Ends { least, most } = self.typed.ends(ty);
        let (least, most) = least.zip(most)?;
        let many = most.saturating_sub(least);
        (usize::try_from(many).is_ok_and(|many| many < FEW)).then_some(least..=most)
    }

    /// Whether `ty` asks something of its values.
    pub(super) fn asks(&mut self, ty: TyId) -> bool {
        self.asks_whole(ty)
    }

    /// Two values of `ty` that are none of `had`, nor held or met: none where
    /// two are not found, or its values are not told apart by comparing them.
    pub(super) fn new_two(
        &mut self,
        ty: TyId,
        had: &BTreeSet<EvalValue>,
    ) -> Option<[EvalValue; 2]> {
        let bare = self.bare(ty);
        let pool = self.pool(ty, bare);
        let met = |one: &EvalValue| {
            had.contains(one)
                || (self.now.held.iter())
                    .any(|(held, beside)| held == one || beside.as_ref() == Some(one))
                || self.learned.written.contains(one)
                || (self.now.met.iter()).any(|(of, met)| *of == bare && met == one)
        };
        let mut new = pool.each.iter().filter(|one| !met(one)).cloned();
        let two = [new.next()?, new.next()?];
        (two.iter().all(|one| self.is_leaf_of(bare, one))).then_some(two)
    }

    /// Whether `ty` asks something of its values whole.
    fn asks_whole(&mut self, ty: TyId) -> bool {
        let typed = &self.typed;
        *(self.asking.entry(ty)).or_insert_with(|| typed.asks_whole(ty))
    }

    /// Whether `value`, each part of which is of its type, meets all `ty`
    /// asks of its values.
    pub(super) fn allows(&mut self, ty: TyId, value: &EvalValue) -> bool {
        self.allows_checked(ty, value) == Some(true)
    }

    /// Whether `value` meets what `ty` asks of its values, or `None` where the
    /// check cannot be read.
    fn allows_checked(&mut self, ty: TyId, value: &EvalValue) -> Option<bool> {
        if !self.asks_whole(ty) {
            return Some(true);
        }
        let at = self.at?;
        let kept = self.is_leaf(self.bare(ty)).then(|| (ty, value.clone()));
        if let Some(known) = kept.as_ref().and_then(|key| self.allowed.get(key)) {
            return *known;
        }
        let of = self.typed.is_of(value.clone(), at, ty);
        let allows = if let Ok(yes) = of {
            Some(yes)
        } else {
            // One that may be of it is left out.
            self.unmade.get_or_insert(ty);
            self.unread.insert(ty);
            None
        };
        let reads = std::mem::take(&mut *self.type_reads.borrow_mut());
        if let Some(key) = kept {
            let own = self.owns.entry(ty).or_default();
            own.written.extend(reads.written);
            own.letters |= reads.letters;
            self.allowed.insert(key, allows);
        } else {
            // What a type reads of a value's parts is varied as what the question reads is.
            self.learn(reads);
        }
        allows
    }

    /// The values of `bare` the case met or the question writes that `ty` allows.
    fn known(&mut self, ty: TyId, bare: TyId) -> Vec<EvalValue> {
        let mut each: Vec<EvalValue> = (self.learned.written.iter())
            .filter(|one| self.is_leaf_of(bare, one))
            .cloned()
            .collect();
        let mut had: BTreeSet<EvalValue> = each.iter().cloned().collect();
        for (of, one) in &self.now.met {
            if *of == bare && had.insert(one.clone()) {
                each.push(one.clone());
            }
        }
        each.retain(|one| self.allows(ty, one));
        each
    }

    /// Whether a value of `bare` is a text, a number or an opaque value.
    pub(super) fn is_leaf(&self, bare: TyId) -> bool {
        match self.model.signed().types().kind(bare) {
            TyForm::Base(kinds::BaseOf(of)) => *of != Base::Bool,
            TyForm::Quantity(_) | TyForm::Param(_) | TyForm::Opaque(_) | TyForm::Met(_) => true,
            _ => false,
        }
    }

    /// Whether the text or number `value` has the form of a value of `bare`.
    pub(super) fn is_leaf_of(&self, bare: TyId, value: &EvalValue) -> bool {
        match (self.model.signed().types().kind(bare), value) {
            (TyForm::Base(kinds::BaseOf(Base::Num(NumBase::Int))), ValueOf::Num(n)) => {
                n.as_int().is_some()
            }
            (TyForm::Base(kinds::BaseOf(Base::Text)), ValueOf::Text(_))
            | (TyForm::Base(kinds::BaseOf(Base::Num(_))) | TyForm::Quantity(_), ValueOf::Num(_)) => {
                true
            }
            (TyForm::Opaque(kinds::OpaqueTy(of)), ValueOf::Opaque(one)) => {
                one.of() == OpaqueKind::Type(*of)
            }
            (TyForm::Met(_), ValueOf::Opaque(one)) => one.of() == OpaqueKind::Interface,
            _ => false,
        }
    }

    /// Each value of `ty`, a text, a number or an opaque value of `bare`,
    /// that is found: of the plain ones, then of those made of the texts and
    /// numbers its type writes.
    fn pool(&mut self, ty: TyId, bare: TyId) -> Ways<EvalValue> {
        if let Some(known) = self.pools.get(&ty) {
            return known.clone();
        }
        let kind = self.model.signed().types().kind(bare);
        let text = |text: String| ValueOf::Text(text.into_boxed_str());
        let opaque = |of| {
            let each = (0..OPAQUE).map(|nth| ValueOf::Opaque(Opaque::new(of, nth)));
            each.collect()
        };
        let mut each: Vec<EvalValue> = match kind {
            TyForm::Base(kinds::BaseOf(Base::Text)) => plain_texts().map(text).collect(),
            TyForm::Opaque(of) => opaque(OpaqueKind::Type(of.0)),
            TyForm::Met(_) => opaque(OpaqueKind::Interface),
            _ => (NUMBERS.iter())
                .map(|number| ValueOf::Num(Rational::from(*number)))
                .collect(),
        };
        each.retain(|one| self.allows(ty, one));
        for one in self.own(ty).written {
            let made: Vec<_> = match one {
                ValueOf::Text(one) => ["", "1", "a", "b", "c", "d", "e", "f", "g", "h"]
                    .into_iter()
                    .flat_map(|end| [format!("{one}{end}"), format!("{end}{one}")])
                    .map(text)
                    .collect(),
                ValueOf::Num(n) => (beside(n).into_iter().chain([n]).map(ValueOf::Num)).collect(),
                _ => Vec::new(),
            };
            for one in made {
                if self.is_leaf_of(bare, &one) && !each.contains(&one) && self.allows(ty, &one) {
                    each.push(one);
                }
            }
        }
        let every = self.every_of(ty);
        let whole = every.is_some();
        if let Some(every) = every {
            each.retain(|one| every.contains(one));
            let more: Vec<_> = every
                .into_iter()
                .filter(|one| !each.contains(one))
                .collect();
            each.extend(more);
        } else if matches!(kind, TyForm::Base(kinds::BaseOf(Base::Num(NumBase::Int)))) {
            self.reached(ty, &mut each);
        } else {
            self.halved(ty, &mut each);
        }
        let pool = Ways {
            each: each.into(),
            whole,
        };
        self.pools.insert(ty, pool.clone());
        pool
    }

    /// Adds to `each`, ints of `ty`, those of it beside one of them in turn,
    /// up to a few.
    fn reached(&mut self, ty: TyId, each: &mut Vec<EvalValue>) {
        let mut at = 0;
        while let Some(one) = each.get(at).filter(|_| at < WAYS) {
            let next = one.as_num().map_or([None, None], |n| beside(n).map(Some));
            for one in next.into_iter().flatten().map(ValueOf::Num) {
                if !each.contains(&one) && self.allows(ty, &one) {
                    each.push(one);
                }
            }
            at += 1;
        }
    }

    /// Adds to `each`, where they are ratios of `ty`, those halfway between
    /// two of them in turn, up to a few.
    fn halved(&mut self, ty: TyId, each: &mut Vec<EvalValue>) {
        const MOST: usize = 24;
        while (2..MOST).contains(&each.len()) {
            let mut numbers: Vec<Rational> = each.iter().filter_map(ValueOf::as_num).collect();
            numbers.sort_unstable();
            let between = |two: &[Rational]| {
                let all = two[0].checked_add(two[1]).ok()?;
                all.checked_div(Rational::from(2)).ok()
            };
            let had = each.len();
            for one in numbers.windows(2).filter_map(between).map(ValueOf::Num) {
                if !each.contains(&one) && self.allows(ty, &one) {
                    each.push(one);
                }
            }
            if each.len() == had {
                return;
            }
        }
    }

    /// The first value found of `ty` that the case has not met and is not in
    /// `had`.
    fn unmet(&mut self, ty: TyId, bare: TyId, had: &[EvalValue]) -> Option<EvalValue> {
        let pool = self.pool(ty, bare);
        let met = |one: &EvalValue| {
            had.contains(one)
                || self.learned.written.contains(one)
                || (self.now.met.iter()).any(|(of, met)| *of == bare && met == one)
        };
        pool.each.iter().find(|one| !met(one)).cloned()
    }

    /// What `ty` was found to read of the texts and numbers asked of it so far.
    fn own(&self, ty: TyId) -> Own {
        self.owns.get(&ty).cloned().unwrap_or_default()
    }

    /// Each small text or number of `ty`, a value of `bare`.
    fn small_of(&mut self, ty: TyId, bare: TyId) -> Rc<Small> {
        if let Some(known) = self.smalls.get(&ty) {
            return Rc::clone(known);
        }
        // What the type writes is found by asking it, and makes more to ask it of.
        let (each, cut) = loop {
            let own = self.own(ty);
            let mut each = self.small(bare, &own);
            let cut = self.near_ends(ty, bare, &mut each);
            let had: BTreeSet<EvalValue> = each.iter().cloned().collect();
            let more = own.written.iter().filter(|one| !had.contains(one));
            each.extend(more.filter(|one| self.is_leaf_of(bare, one)).cloned());
            each.retain(|one| self.allows(ty, one));
            if self.own(ty) == own || self.left.get() == 0 {
                break (each, cut);
            }
        };
        let mut at = BTreeMap::new();
        for (place, one) in each.iter().enumerate() {
            at.entry(one.clone()).or_insert(place);
        }
        let small = Rc::new(Small { each, at, cut });
        self.smalls.insert(ty, Rc::clone(&small));
        small
    }

    /// Adds to `each`, small ints of `bare`, those nearest each end that `ty`
    /// states: why they are then not every value of it, none where they are.
    fn near_ends(&mut self, ty: TyId, bare: TyId, each: &mut Vec<EvalValue>) -> Option<Cut> {
        let int = TyForm::Base(kinds::BaseOf(Base::Num(NumBase::Int)));
        if *self.model.signed().types().kind(bare) != int {
            return Some(Cut::Inside);
        }
        let Ends { least, most } = self.typed.ends(ty);
        let near = i128::try_from(self.size).unwrap_or(i128::MAX);
        let up = least.map(|least| (least, least.saturating_add(near)));
        let down = most.map(|most| (most.saturating_sub(near), most));
        let between = least.zip(most).filter(|(least, most)| least <= most);
        let many = between.map_or(usize::MAX, |(least, most)| {
            usize::try_from(most.saturating_sub(least)).unwrap_or(usize::MAX)
        });
        // Those as near as this size to an end are every one from the size
        // that is half of how many there are.
        let half = many / 2;
        let all = between.filter(|_| half <= self.size);
        let mut known: BTreeSet<EvalValue> = each.drain(..).collect();
        for (from, to) in all
            .map_or([up, down], |all| [Some(all), None])
            .into_iter()
            .flatten()
        {
            known.extend((from..=to).map(|n| ValueOf::Num(Rational::from(n))));
        }
        each.extend(known);
        match all {
            Some(_) => None,
            None if many < EVERY => Some(Cut::Ends(half)),
            None => Some(Cut::Inside),
        }
    }

    /// Notes that no value of `ty` is had here, so the case says nothing.
    fn none_of(&mut self, ty: TyId) {
        self.unmade.get_or_insert(ty);
        self.now.refused = true;
    }

    /// A text, a number or an opaque value of `ty`: one the case holds or a
    /// new one where the question only compares it, and else each small one.
    fn leaf(&mut self, ty: TyId, bare: TyId) -> Option<EvalValue> {
        let mut choices = self.known(ty, bare);
        let small = (self.learned.inside.contains(&ty)).then(|| self.small_of(ty, bare));
        // The places in `small` of the values that are choices already.
        let mut had: Vec<usize> = (choices.iter())
            .filter_map(|one| small.as_ref()?.at.get(one).copied())
            .collect();
        had.sort_unstable();
        let more = (small.as_ref()).map_or(0, |small| small.each.len() - had.len());
        if let Some(cut) = small.as_ref().and_then(|small| small.cut) {
            self.cuts(cut);
        }
        if small.is_none() || choices.len() + more == 0 {
            self.cut.insert(Cut::Compared);
            let new = self.unmet(ty, bare, &[]);
            if new.is_none() && !self.pool(ty, bare).whole {
                self.unmade.get_or_insert(ty);
            }
            choices.extend(new);
        }
        if choices.len() + more == 0 {
            self.none_of(ty);
            return None;
        }
        let nth = self.path.of(choices.len() + more);
        let one = if nth < choices.len() {
            choices.swap_remove(nth)
        } else {
            let mut place = nth - choices.len();
            for had in had {
                place += usize::from(had <= place);
            }
            small?.each.get(place)?.clone()
        };
        if !(self.now.met.iter()).any(|(of, met)| *of == bare && *met == one) {
            self.now.met.push((bare, one.clone()));
            self.now.new += 1;
        }
        self.now.made_of.push((one.clone(), ty));
        Some(one)
    }

    /// Each text or number of `bare` this size holds, for a type that reads
    /// `own` of them.
    fn small(&self, bare: TyId, own: &Own) -> Vec<EvalValue> {
        let number = match self.model.signed().types().kind(bare) {
            TyForm::Base(kinds::BaseOf(Base::Text)) => return self.small_texts(own),
            TyForm::Base(kinds::BaseOf(Base::Num(of))) => Some(*of),
            TyForm::Quantity(_) | TyForm::Param(_) => None,
            _ => return Vec::new(),
        };
        let most = i128::try_from(self.size).unwrap_or(i128::MAX);
        let mut each: BTreeSet<Rational> = (-most..=most).map(Rational::from).collect();
        if number.is_some() {
            let one = Rational::from(1);
            for written in self.learned.written.union(&own.written) {
                if let ValueOf::Num(n) = written {
                    each.extend(n.checked_sub(one));
                    each.extend(n.checked_add(one));
                }
            }
        }
        if number.is_some_and(|of| of != NumBase::Int) {
            let two = Rational::from(2);
            let halves: Vec<_> = (each.iter()).flat_map(|n| n.checked_div(two)).collect();
            each.extend(halves);
        }
        each.into_iter().map(ValueOf::Num).collect()
    }

    /// Each text of at most this many pieces: the texts the question or the
    /// type writes or its functions look for, the shortest first, and a plain
    /// letter. Where a text is read letter by letter, a letter of each group
    /// the written texts tell apart is a piece too.
    ///
    /// None, and no step left, where they are more than the steps left.
    fn small_texts(&self, own: &Own) -> Vec<EvalValue> {
        let written = self.learned.written.union(&own.written);
        let mut pieces: Vec<&str> = written
            .filter_map(|one| match one {
                ValueOf::Text(text) if !text.is_empty() => Some(&**text),
                _ => None,
            })
            .collect();
        let letters = if self.learned.letters || own.letters {
            letters_apart(&pieces)
        } else {
            Vec::new()
        };
        pieces.sort_by_key(|text| text.len());
        pieces.truncate(PIECES);
        let sought = self.learned.sought.iter().copied();
        for text in letters.into_iter().chain(sought).chain(["a"]) {
            if !pieces.contains(&text) {
                pieces.push(text);
            }
        }
        if let ["a"] = pieces[..] {
            pieces.push("b");
        }
        let many = u64::try_from(pieces.len()).unwrap_or(u64::MAX);
        let long = u32::try_from(self.size).unwrap_or(u32::MAX);
        if many.saturating_pow(long) > self.left.get() {
            self.left.set(0);
            return Vec::new();
        }
        let mut each = vec![String::new()];
        let mut longest = each.clone();
        for _ in 0..self.size {
            longest = (longest.iter())
                .flat_map(|text| pieces.iter().map(move |piece| format!("{text}{piece}")))
                .collect();
            each.extend(longest.iter().cloned());
        }
        (each.into_iter())
            .map(|text| ValueOf::Text(text.into_boxed_str()))
            .collect()
    }

    /// A value `ty` allows; none where the case has none, which refuses it.
    fn value(&mut self, ty: TyId, depth: usize) -> Option<EvalValue> {
        let bare = self.bare(ty);
        if let Some(val) = self.fixed.fields.get(&self.field_path).cloned() {
            let ok = match val.is_of(self.model.signed(), bare) {
                Ok(true) => match self.allows_checked(ty, &val) {
                    Some(true) if ty == bare => Some(true),
                    Some(true) => self.allows_checked(bare, &val),
                    other => other,
                },
                Ok(false) => Some(false),
                Err(_) => None,
            };
            return match ok {
                Some(true) => {
                    if self.is_leaf(bare)
                        && !self.now.met.iter().any(|(of, m)| *of == bare && *m == val)
                    {
                        self.now.met.push((bare, val.clone()));
                    }
                    Some(val)
                }
                Some(false) => {
                    self.now.refused = true;
                    None
                }
                None => {
                    self.unmade.get_or_insert(ty);
                    self.unread.insert(ty);
                    self.cuts(Cut::Called);
                    None
                }
            };
        }
        let from = self.path.at;
        let now = &self.now;
        let (met, made_of, rests) = (now.met.len(), now.made_of.len(), now.rests.len());
        loop {
            self.left.set(self.left.get().saturating_sub(1));
            if let Some(made) = self.form_of(ty, bare, depth)
                && self.allows(ty, &made)
                && (ty == bare || self.allows(bare, &made))
            {
                return Some(made);
            }
            // The next choices of its own parts are tried before the case is left.
            self.now.refused = true;
            if self.left.get() == 0 || !self.path.again(from) {
                return None;
            }
            self.now.refused = false;
            self.now.met.truncate(met);
            self.now.made_of.truncate(made_of);
            self.now.rests.truncate(rests);
        }
    }

    /// Whether the question or a type reads `field` on its own.
    fn is_read(&self, field: FieldId) -> bool {
        self.learned.fields.contains(&field)
    }

    /// The fields the values `all` hold that nothing reads, where each holds
    /// one value wherever it stands: which one says nothing.
    pub(super) fn unread_in<'v>(
        &self,
        all: impl Iterator<Item = &'v EvalValue>,
    ) -> BTreeSet<FieldId> {
        let mut held: BTreeMap<FieldId, BTreeSet<&EvalValue>> = BTreeMap::new();
        for value in all {
            value.each_field(&mut |field, value| {
                held.entry(field).or_default().insert(value);
            });
        }
        held.retain(|field, each| each.len() == 1 && !self.is_read(*field));
        held.into_keys().collect()
    }

    /// The parts `fields` of a value of `holder`: each one the question or a
    /// type reads on its own, and the others together, as filled before or in a new way.
    fn fields(
        &mut self,
        holder: Holder,
        fields: Vec<FieldId>,
        depth: usize,
    ) -> Option<Vec<(FieldId, EvalValue)>> {
        let has_fix = |field: &FieldId| {
            let prefix = self.field_path.as_slice();
            let under =
                |p: &Vec<FieldId>| p.get(prefix.len()) == Some(field) && p.starts_with(prefix);
            self.fixed.fields.keys().any(under) || self.fixed.variants.keys().any(under)
        };
        let (read, rest): (Vec<_>, Vec<_>) =
            (fields.into_iter()).partition(|field| self.is_read(*field) || has_fix(field));
        let mut made = Vec::with_capacity(read.len() + rest.len());
        for field in read {
            let ty = self.model.signed().field_ty(holder.0, field)?;
            self.field_path.push(field);
            let value = self.value(ty, depth + 1);
            self.field_path.pop();
            made.push((field, value?));
        }
        if !rest.is_empty() {
            made.extend(self.rest_of(holder, &rest)?);
        }
        Some(made)
    }

    /// The fields `fields` of a value of `holder`, which the question does not
    /// read, filled as in a value the case had or the question writes, or in a
    /// new way.
    fn rest_of(&mut self, holder: Holder, fields: &[FieldId]) -> Option<Filled> {
        let (written, ways) = if let Some(known) = self.rests.get(&holder) {
            known.clone()
        } else {
            let Ways { each, whole } = self.field_ways(holder.0, fields)?;
            let mut all = self.written_ways(holder, fields);
            let written = all.len();
            all.extend(
                each.iter()
                    .filter(|way| !all.contains(way))
                    .cloned()
                    .collect::<Vec<_>>(),
            );
            let ways = Ways {
                each: all.into(),
                whole,
            };
            self.rests.insert(holder, (written, ways.clone()));
            (written, ways)
        };
        // Where these are all there are, any one not had is as good as another.
        if !ways.whole {
            self.cut.insert(Cut::Compared);
        }
        let had = self.now.rests.iter().filter(|(of, _)| *of == holder);
        let had: BTreeSet<usize> = had.map(|(_, nth)| *nth).chain(0..written).collect();
        let new = (0..ways.each.len()).find(|nth| !had.contains(nth));
        if new.is_none() && !ways.whole {
            self.unmade.get_or_insert(holder.0);
        }
        if new.is_none() && had.is_empty() {
            self.now.refused = true;
            return None;
        }
        let at = self.path.of(had.len() + usize::from(new.is_some()));
        self.now.new += usize::from(at == had.len());
        let nth = had.into_iter().nth(at).or(new)?;
        self.now.rests.push((holder, nth));
        ways.each.get(nth).cloned()
    }

    /// How `fields` are filled in each value of `holder` the question writes.
    fn written_ways(&self, holder: Holder, fields: &[FieldId]) -> Vec<Filled> {
        let of_holder = |one: &EvalValue| match (one, holder.1) {
            (ValueOf::Record(of), None) => {
                let form = self.model.signed().types().kind(holder.0);
                matches!(form, TyForm::Record(form) if form.of == of.of())
            }
            (ValueOf::Variant(of), Some(variant)) => of.of() == variant,
            _ => false,
        };
        let mut ways: Vec<Filled> = Vec::new();
        for one in self.learned.wholes.iter().filter(|one| of_holder(one)) {
            let filled = fields
                .iter()
                .map(|field| Some((*field, one.field(*field)?.clone())));
            ways.extend(
                filled
                    .collect::<Option<Filled>>()
                    .filter(|way| !ways.contains(way)),
            );
        }
        ways
    }

    /// Ways to fill `fields` of a value of `holder`.
    fn field_ways(&mut self, holder: TyId, fields: &[FieldId]) -> Option<Ways<Filled>> {
        let mut parts = Vec::with_capacity(fields.len());
        for field in fields {
            let ty = self.model.signed().field_ty(holder, *field)?;
            // The type of a field may grow each time the field is inside itself.
            if self.filling.iter().filter(|one| *one == field).count() > DEEP {
                parts.push(Ways::unknown());
                continue;
            }
            self.filling.push(*field);
            parts.push(self.ways(ty));
            self.filling.pop();
        }
        let ways = products(&parts);
        let named = |way: &Vec<EvalValue>| fields.iter().copied().zip(way.clone()).collect();
        Some(Ways {
            each: ways.each.iter().map(named).collect(),
            whole: ways.whole,
        })
    }

    /// The members of a collection: at most this size of them, and at most
    /// `all`, where it has no more.
    fn many(&mut self, ty: TyId, depth: usize, all: Option<usize>) -> Option<Vec<EvalValue>> {
        let most = if depth >= DEEP { 0 } else { self.size };
        let most = if let Some(all) = all.filter(|all| *all <= most) {
            all
        } else {
            self.cuts(Cut::Members);
            most
        };
        let count = self.path.of(most + 1);
        (0..count).map(|_| self.value(ty, depth + 1)).collect()
    }

    /// How many values `ty` has at most, where its form alone says few, asked
    /// `deep` types within another.
    fn count_of(&mut self, ty: TyId, deep: usize) -> Option<usize> {
        if deep > NESTED {
            return None;
        }
        let bare = self.bare(ty);
        let signed = self.model.signed();
        let layouts = signed.names().layouts();
        let held: Vec<Vec<FieldId>> = match signed.types().kind(bare) {
            TyForm::Base(kinds::BaseOf(Base::Bool)) => return Some(2),
            TyForm::Base(kinds::BaseOf(Base::Num(NumBase::Int))) => {
                return self.between(ty)?.count().into();
            }
            TyForm::None(_) => return Some(1),
            TyForm::Optional(kinds::Optional(of)) => {
                return Some(self.count_of(*of, deep + 1)? + 1);
            }
            TyForm::Record(form) => vec![layouts.fields_of(form.of)?.ok()?.collect()],
            TyForm::Enum(form) => {
                let each = match &form.held {
                    EnumHeld::All => signed.names().symbols().variants(form.of).to_vec(),
                    EnumHeld::Only(some) => some.to_vec(),
                };
                let fields = |of: VariantId| Some(layouts.payload_fields(of)?.ok()?.collect());
                each.into_iter().map(fields).collect::<Option<_>>()?
            }
            _ => return None,
        };
        let mut all = 0;
        for fields in held {
            let mut each = 1;
            for field in fields {
                let field_ty = signed.field_ty(bare, field)?;
                each *= self.count_of(field_ty, deep + 1)?;
                if each > FEW {
                    return None;
                }
            }
            all += each;
        }
        (all <= FEW).then_some(all)
    }

    /// Each field whose value no two members of a collection of the type `ty` share.
    fn unique_in(&self, ty: TyId) -> Vec<FieldId> {
        let signed = self.model.signed();
        let mut unique = Vec::new();
        let mut under = ty;
        while let TyForm::Refined(kinds::Refined { of, by }) = signed.types().kind(under) {
            unique.extend(signed.shapes().apart_by(*by));
            under = *of;
        }
        unique
    }

    /// The members, of the type `ty`, of a collection in which no two share the value of a
    /// field of `unique`: at most `all`, and at most as many as such a field has values.
    fn many_unique(
        &mut self,
        (ty, unique): (TyId, &[FieldId]),
        depth: usize,
        all: Option<usize>,
    ) -> Option<Vec<EvalValue>> {
        let mut most = all;
        for field in unique {
            let ty = self.model.signed().field_ty(self.bare(ty), *field)?;
            most = most.into_iter().chain(self.count_of(ty, 0)).min();
        }
        let each = self.many(ty, depth, most)?;
        let is_shared = |field: &FieldId| {
            let values: BTreeSet<_> = each.iter().map(|one| one.field(*field)).collect();
            values.len() < each.len()
        };
        (!unique.iter().any(is_shared)).then_some(each)
    }

    /// The members of a set, each once. Where none holds what is new, any
    /// other order of them is another case, and one of them does.
    fn many_apart(
        &mut self,
        (ty, unique): (TyId, &[FieldId]),
        depth: usize,
    ) -> Option<Vec<EvalValue>> {
        let new = self.now.new;
        let all = self.count_of(ty, 0);
        let each = self.many_unique((ty, unique), depth, all)?;
        let apart = if self.now.new == new {
            each.is_sorted_by(|a, b| a < b)
        } else {
            each.iter().collect::<BTreeSet<_>>().len() == each.len()
        };
        apart.then_some(each)
    }

    /// The variants a value of an enum of the form `form` may be of at
    /// `depth`: past this size of nesting, those that carry nothing, where it
    /// has one.
    fn variants(&mut self, form: &kinds::Enum, depth: usize) -> Vec<VariantId> {
        let names = self.model.signed().names();
        let held: Vec<_> = match &form.held {
            EnumHeld::All => names.symbols().variants(form.of).to_vec(),
            EnumHeld::Only(some) => some.to_vec(),
        };
        let plain = |one: &VariantId| !names.layouts().carries(*one);
        if depth < 2 * self.size || held.iter().all(plain) || !held.iter().any(plain) {
            return held;
        }
        self.cuts(Cut::Depth);
        held.into_iter().filter(plain).collect()
    }

    /// A value of the form of `bare`, whatever `ty` asks of it whole.
    fn form_of(&mut self, ty: TyId, bare: TyId, depth: usize) -> Option<EvalValue> {
        let signed = self.model.signed();
        let layouts = signed.names().layouts();
        if depth > DEEP {
            self.cuts(Cut::Depth);
            return None;
        }
        Some(match signed.types().kind(bare) {
            TyForm::Base(kinds::BaseOf(Base::Bool)) => EvalValue::Truth(self.path.of(2) == 1),
            TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Param(_)
            | TyForm::Opaque(_)
            | TyForm::Met(_) => self.leaf(ty, bare)?,
            TyForm::None(_) => EvalValue::None,
            TyForm::Optional(kinds::Optional(of)) => match self.path.of(2) {
                0 => EvalValue::None,
                _ => self.value(*of, depth + 1)?,
            },
            TyForm::Record(form) => {
                let fields = layouts.fields_of(form.of)?.ok()?.collect();
                let fields = self.fields((bare, None), fields, depth)?;
                ValueOf::record(form.of, layouts, fields).ok()?
            }
            TyForm::Enum(form) => {
                let of = if let Some(&fixed) = self.fixed.variants.get(&self.field_path) {
                    let valid = match &form.held {
                        EnumHeld::All => {
                            signed.names().symbols().variants(form.of).contains(&fixed)
                        }
                        EnumHeld::Only(some) => some.contains(&fixed),
                    };
                    if !valid {
                        self.now.refused = true;
                        return None;
                    }
                    fixed
                } else {
                    let from = self.variants(form, depth);
                    *from.get(self.path.of(from.len()))?
                };
                let fields = layouts.payload_fields(of)?.ok()?.collect();
                let fields = self.fields((bare, Some(of)), fields, depth)?;
                ValueOf::variant(of, layouts, fields).ok()?
            }
            TyForm::Arm(kinds::ArmOf(of)) => {
                let fields = layouts.payload_fields(*of)?.ok()?.collect();
                let fields = self.fields((bare, Some(*of)), fields, depth)?;
                ValueOf::variant(*of, layouts, fields).ok()?
            }
            TyForm::Listed(form) => match form.kind {
                CollectionKind::List => {
                    let of = (form.of, &*self.unique_in(ty));
                    EvalValue::List(self.many_unique(of, depth, None)?.into())
                }
                CollectionKind::Set => {
                    let of = (form.of, &*self.unique_in(ty));
                    EvalValue::Set(self.many_apart(of, depth)?.into_iter().collect())
                }
            },
            TyForm::Map(form) => {
                let keys = self.many_apart((form.key, &[]), depth)?;
                let mut pairs = BTreeMap::new();
                for key in keys {
                    pairs.insert(key, self.value(form.value, depth + 1)?);
                }
                EvalValue::Map(pairs)
            }
            TyForm::Tuple(kinds::Tuple(items)) => {
                let items = items.iter().map(|one| self.value(*one, depth + 1));
                EvalValue::Tuple(items.collect::<Option<_>>()?)
            }
            TyForm::Sum(kinds::Sum(arms)) => {
                let at = self.path.of(arms.len());
                self.value(*arms.get(at)?, depth + 1)?
            }
            TyForm::Refined(_) | TyForm::Ref(_) | TyForm::Var(_) | TyForm::Error(_) => {
                self.none_of(ty);
                return None;
            }
        })
    }

    /// Values of `ty` that differ.
    fn ways(&mut self, ty: TyId) -> Ways<EvalValue> {
        if let Some(known) = self.ways.get(&ty) {
            return known.clone();
        }
        // A type that holds itself is made of the values found without it,
        // and then of those.
        let mut found = Ways::unknown();
        for _ in 0..2 {
            self.ways.insert(ty, found.clone());
            let (mut each, whole) = self.ways_of(ty).unwrap_or_default();
            let whole = whole && each.len() <= WAYS;
            each.truncate(WAYS);
            each.retain(|one| self.allows(ty, one));
            let whole = whole && !self.unread.contains(&ty);
            found = Ways {
                each: each.into(),
                whole,
            };
            if whole {
                break;
            }
        }
        self.ways.insert(ty, found.clone());
        found
    }

    /// Values of the form of `ty` that differ, whatever it asks of them
    /// whole, and whether the form has no other: none where it is none.
    fn ways_of(&mut self, ty: TyId) -> Option<(Vec<EvalValue>, bool)> {
        let bare = self.bare(ty);
        let signed = self.model.signed();
        let layouts = signed.names().layouts();
        // A collection holds nothing, or one thing.
        let none = |of: &Ways<EvalValue>| of.whole && of.each.is_empty();
        Some(match signed.types().kind(bare) {
            TyForm::Base(kinds::BaseOf(Base::Bool)) => {
                (vec![EvalValue::Truth(false), EvalValue::Truth(true)], true)
            }
            TyForm::Base(_)
            | TyForm::Quantity(_)
            | TyForm::Param(_)
            | TyForm::Opaque(_)
            | TyForm::Met(_) => {
                let pool = self.pool(ty, bare);
                (pool.each.to_vec(), pool.whole)
            }
            TyForm::None(_) => (vec![EvalValue::None], true),
            TyForm::Optional(kinds::Optional(of)) => {
                let of = self.ways(*of);
                let absent = std::iter::once(EvalValue::None);
                (absent.chain(of.each.iter().cloned()).collect(), of.whole)
            }
            TyForm::Record(form) => {
                let fields: Vec<_> = layouts.fields_of(form.of)?.ok()?.collect();
                let ways = self.field_ways(bare, &fields)?;
                let made = |way: &Filled| ValueOf::record(form.of, layouts, way.clone()).ok();
                let each = ways.each.iter().map(made).collect::<Option<_>>()?;
                (each, ways.whole)
            }
            TyForm::Enum(form) => {
                let held: Vec<_> = match &form.held {
                    EnumHeld::All => signed.names().symbols().variants(form.of).to_vec(),
                    EnumHeld::Only(some) => some.to_vec(),
                };
                let (mut each, mut whole) = (Vec::new(), true);
                for of in held {
                    let (ways, all) = self.variant_ways(bare, of)?;
                    each.push(ways);
                    whole &= all;
                }
                // The first of each variant, then the second.
                let most = each.iter().map(Vec::len).max().unwrap_or(0);
                let turns = (0..most).flat_map(|nth| each.iter().filter_map(move |of| of.get(nth)));
                (turns.cloned().collect(), whole)
            }
            TyForm::Arm(kinds::ArmOf(of)) => self.variant_ways(bare, *of)?,
            TyForm::Listed(form) => {
                let of = self.ways(form.of);
                let many = |items: Option<EvalValue>| match form.kind {
                    CollectionKind::List => EvalValue::List(items.into_iter().collect()),
                    CollectionKind::Set => EvalValue::Set(items.into_iter().collect()),
                };
                let one = of.each.iter().map(|one| many(Some(one.clone())));
                (std::iter::once(many(None)).chain(one).collect(), none(&of))
            }
            TyForm::Map(form) => {
                let (key, held) = (self.ways(form.key), self.ways(form.value));
                let pairs = key.each.iter().zip(held.each.iter().cycle());
                let one = pairs.map(|(key, held)| (key.clone(), held.clone()));
                let one = one.map(|pair| EvalValue::Map(BTreeMap::from([pair])));
                let empty = std::iter::once(EvalValue::Map(BTreeMap::new()));
                (empty.chain(one).collect(), none(&key) || none(&held))
            }
            TyForm::Tuple(kinds::Tuple(items)) => {
                let parts: Vec<_> = items.iter().map(|one| self.ways(*one)).collect();
                let ways = products(&parts);
                let made = |way: &Vec<EvalValue>| EvalValue::Tuple(way.clone().into());
                (ways.each.iter().map(made).collect(), ways.whole)
            }
            TyForm::Sum(kinds::Sum(arms)) => {
                let (mut each, mut whole) = (BTreeSet::new(), true);
                for arm in arms {
                    let of = self.ways(*arm);
                    each.extend(of.each.iter().cloned());
                    whole &= of.whole;
                }
                (each.into_iter().collect(), whole)
            }
            TyForm::Refined(_) | TyForm::Ref(_) | TyForm::Var(_) | TyForm::Error(_) => {
                return None;
            }
        })
    }

    /// Values of the variant `of` of `holder` that differ, and whether it has
    /// no other.
    fn variant_ways(&mut self, holder: TyId, of: VariantId) -> Option<(Vec<EvalValue>, bool)> {
        let layouts = self.model.signed().names().layouts();
        let fields: Vec<_> = layouts.payload_fields(of)?.ok()?.collect();
        let ways = self.field_ways(holder, &fields)?;
        let made = |way: &Filled| ValueOf::variant(of, layouts, way.clone()).ok();
        let each = ways.each.iter().map(made).collect::<Option<_>>()?;
        Some((each, ways.whole))
    }
}
