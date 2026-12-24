//! The values the cases of one size give, made where evaluation first reads
//! them. Each choice a value takes is a step of one path, and the next case
//! takes the next step.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::rc::Rc;

use fair_lang_base::Rational;
use fair_names::symbols::{FieldId, VariantId};
use fair_sema::model::Modelled;
use fair_syntax::{CollectionKind, NodeRef};
use fair_types::kind::{Base, EnumHeld, TyForm, TyId, kinds};
use fair_types::num::NumBase;
use fair_value::{EvalValue, Opaque, ValueOf};

use super::{Cut, Input, Reads};
use crate::eval::Eval;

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
    /// The texts its functions look for.
    sought: BTreeSet<&'static str>,
}

impl Learned {
    /// How much it holds, which only grows.
    fn count(&self) -> usize {
        self.fields.len() + self.inside.len() + self.written.len() + self.sought.len()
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

/// The small texts or numbers of a type, with the place of each.
struct Small {
    each: Vec<EvalValue>,
    at: BTreeMap<EvalValue, usize>,
}

/// What one case holds.
#[derive(Default)]
pub(super) struct Now {
    /// Each input the case read, with its value, or none where it has none.
    pub(super) inputs: Vec<(Input, Option<EvalValue>)>,
    /// The texts, numbers and opaque values it holds, by their type with no
    /// refinement.
    met: Vec<(TyId, EvalValue)>,
    /// The type each was made of.
    made_of: Vec<(EvalValue, TyId)>,
    /// Each way the fields a type's values are only compared by were filled.
    rests: Vec<((TyId, Option<VariantId>), usize)>,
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
    /// Each call it gave a value at which all that is stated of it was given.
    pub(super) stated: Vec<Input>,
    /// Whether it gave an input a value its type refuses.
    pub(super) refused: bool,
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
    started: bool,
    learned: Learned,
    /// How much was learned when the cases last started.
    counted: usize,
    /// Whether a type asks something of its values whole.
    asking: HashMap<TyId, bool>,
    /// Whether a text, a number or an opaque value is of a type.
    allowed: HashMap<(TyId, EvalValue), bool>,
    /// The values found of each type the question only compares.
    pools: HashMap<TyId, Ways<EvalValue>>,
    /// Values that differ of each type the question does not read.
    ways: HashMap<TyId, Ways<EvalValue>>,
    /// The ways to fill the fields the question does not read.
    rests: HashMap<(TyId, Option<VariantId>), Ways<Filled>>,
    /// The small values of each type read inside.
    smalls: HashMap<TyId, Rc<Small>>,
    pub(super) cut: BTreeSet<Cut>,
    /// The first type of which too few values were found.
    pub(super) unmade: Option<TyId>,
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
            started: false,
            learned: Learned::default(),
            counted: 0,
            asking: HashMap::new(),
            allowed: HashMap::new(),
            pools: HashMap::new(),
            ways: HashMap::new(),
            rests: HashMap::new(),
            smalls: HashMap::new(),
            cut: BTreeSet::new(),
            unmade: None,
            now: Now::default(),
        }
    }

    /// Moves to the next case, false after the last of this size. What the
    /// last case was found to read, `reads`, starts them again where some of
    /// it is new.
    pub(super) fn next(&mut self, reads: Reads) -> bool {
        self.learn(reads);
        if self.learned.count() > self.counted {
            self.counted = self.learned.count();
            self.path = Path::default();
            self.smalls.clear();
            self.rests.clear();
            self.cut.clear();
        } else if self.started && !self.path.again(0) {
            return false;
        }
        self.started = true;
        self.now = Now::default();
        true
    }

    /// Takes in what evaluation was found to read.
    fn learn(&mut self, reads: Reads) {
        self.learned.fields.extend(reads.fields);
        self.learned.written.extend(reads.written);
        self.learned.sought.extend(reads.sought);
        for value in reads.inside {
            let made_of = self.now.made_of.iter().filter(|(one, _)| *one == value);
            self.learned.inside.extend(made_of.map(|(_, ty)| *ty));
        }
    }

    pub(super) fn bare(&self, ty: TyId) -> TyId {
        self.model.signed().types().unrefined(ty)
    }

    /// The value of `input`, of the type `ty`, the same at each read.
    pub(super) fn input(&mut self, input: Input, ty: TyId) -> Option<EvalValue> {
        if let Some((_, known)) = self.now.inputs.iter().find(|(one, _)| *one == input) {
            return known.clone();
        }
        // Nothing after a refused value is worth a choice.
        let value = (!self.now.refused).then(|| self.value(ty, 0)).flatten();
        let bare = self.bare(ty);
        if let Some(whole) = &value
            && !self.is_leaf(bare)
        {
            self.now.wholes.push((bare, whole.clone()));
        }
        self.now.inputs.push((input, value.clone()));
        value
    }

    /// The values a binder over every value of `ty` is read at.
    pub(super) fn members(&mut self, ty: TyId) -> Vec<EvalValue> {
        let bare = self.bare(ty);
        if !self.is_leaf(bare) {
            let had = self.now.wholes.iter().filter(|(of, _)| *of == bare);
            let mut each: Vec<_> = had.map(|(_, value)| value.clone()).collect();
            each.retain(|one| self.allows(ty, one));
            return each;
        }
        let mut each = self.known(ty, bare);
        let new = self.unmet(ty, bare, &each);
        each.extend(new);
        each
    }

    /// Whether `ty` asks something of its values whole.
    fn asks_whole(&mut self, ty: TyId) -> bool {
        let typed = &self.typed;
        *(self.asking.entry(ty)).or_insert_with(|| typed.asks_whole(ty))
    }

    /// Whether `value`, each part of which is of its type, meets all `ty`
    /// asks of its values.
    fn allows(&mut self, ty: TyId, value: &EvalValue) -> bool {
        if !self.asks_whole(ty) {
            return true;
        }
        let Some(at) = self.at else {
            return false;
        };
        let kept = self.is_leaf(self.bare(ty)).then(|| (ty, value.clone()));
        if let Some(known) = kept.as_ref().and_then(|key| self.allowed.get(key)) {
            return *known;
        }
        let of = self.typed.is_of(value.clone(), at, ty);
        if of.is_err() {
            // One that may be of it is left out.
            self.unmade.get_or_insert(ty);
        }
        let allows = of == Ok(true);
        if let Some(key) = kept {
            self.allowed.insert(key, allows);
        } else {
            // What a type reads of a value's parts is varied as what the question reads is.
            let reads = std::mem::take(&mut *self.type_reads.borrow_mut());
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
        for (of, one) in &self.now.met {
            if *of == bare && !each.contains(one) {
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
            TyForm::Quantity(_) | TyForm::Param(_) | TyForm::Opaque(_) => true,
            _ => false,
        }
    }

    /// Whether the text or number `value` has the form of a value of `bare`.
    pub(super) fn is_leaf_of(&self, bare: TyId, value: &EvalValue) -> bool {
        match (self.model.signed().types().kind(bare), value) {
            (TyForm::Base(kinds::BaseOf(Base::Num(NumBase::Int))), ValueOf::Num(n)) => {
                n.as_int().is_some()
            }
            (TyForm::Base(kinds::BaseOf(Base::Chars(_))), ValueOf::Text(_))
            | (TyForm::Base(kinds::BaseOf(Base::Num(_))) | TyForm::Quantity(_), ValueOf::Num(_)) => {
                true
            }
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
        *self.type_reads.borrow_mut() = Reads::default();
        let kind = self.model.signed().types().kind(bare);
        let text = |text: String| ValueOf::Text(text.into_boxed_str());
        let mut each: Vec<EvalValue> = match kind {
            TyForm::Base(kinds::BaseOf(Base::Chars(_))) => plain_texts().map(text).collect(),
            TyForm::Opaque(of) => (0..OPAQUE)
                .map(|nth| ValueOf::Opaque(Opaque::new(of.0, nth)))
                .collect(),
            _ => (NUMBERS.iter())
                .map(|number| ValueOf::Num(Rational::from(*number)))
                .collect(),
        };
        let written = {
            each.retain(|one| self.allows(ty, one));
            std::mem::take(&mut *self.type_reads.borrow_mut()).written
        };
        for one in written {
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
        let whole = matches!(kind, TyForm::Base(kinds::BaseOf(Base::Num(NumBase::Int))))
            && self.reached(ty, &mut each);
        if !matches!(kind, TyForm::Base(kinds::BaseOf(Base::Num(NumBase::Int)))) {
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
    /// up to a few: whether it then holds each one beside another.
    fn reached(&mut self, ty: TyId, each: &mut Vec<EvalValue>) -> bool {
        let mut at = 0;
        while let Some(one) = each.get(at) {
            if at >= WAYS {
                return false;
            }
            let next = one.as_num().map_or([None, None], |n| beside(n).map(Some));
            for one in next.into_iter().flatten().map(ValueOf::Num) {
                if !each.contains(&one) && self.allows(ty, &one) {
                    each.push(one);
                }
            }
            at += 1;
        }
        true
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

    /// Each small text or number of `ty`, a value of `bare`.
    fn small_of(&mut self, ty: TyId, bare: TyId) -> Rc<Small> {
        if let Some(known) = self.smalls.get(&ty) {
            return Rc::clone(known);
        }
        let mut each = self.small(bare);
        each.retain(|one| self.allows(ty, one));
        let mut at = BTreeMap::new();
        for (place, one) in each.iter().enumerate() {
            at.entry(one.clone()).or_insert(place);
        }
        let small = Rc::new(Small { each, at });
        self.smalls.insert(ty, Rc::clone(&small));
        small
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
        if small.is_some() {
            self.cut.insert(Cut::Inside);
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

    /// Each text or number of `bare` this size holds.
    fn small(&self, bare: TyId) -> Vec<EvalValue> {
        let number = match self.model.signed().types().kind(bare) {
            TyForm::Base(kinds::BaseOf(Base::Chars(_))) => return self.small_texts(),
            TyForm::Base(kinds::BaseOf(Base::Num(of))) => Some(*of),
            TyForm::Quantity(_) | TyForm::Param(_) => None,
            _ => return Vec::new(),
        };
        let most = i128::try_from(self.size).unwrap_or(i128::MAX);
        let mut each: BTreeSet<Rational> = (-most..=most).map(Rational::from).collect();
        if number.is_some() {
            let one = Rational::from(1);
            for written in &self.learned.written {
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

    /// Each text of at most this many pieces: the texts the question writes
    /// or its functions look for, the shortest first, and a plain letter.
    ///
    /// None, and no step left, where they are more than the steps left.
    fn small_texts(&self) -> Vec<EvalValue> {
        let mut pieces: Vec<&str> = (self.learned.written.iter())
            .filter_map(|one| match one {
                ValueOf::Text(text) if !text.is_empty() => Some(&**text),
                _ => None,
            })
            .collect();
        pieces.sort_by_key(|text| text.len());
        pieces.truncate(PIECES);
        for text in self.learned.sought.iter().copied().chain(["a"]) {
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

    /// The parts `fields` of a value of `holder`: each one the question or a
    /// type reads on its own, and the others together, as filled before or in
    /// a new way.
    fn fields(
        &mut self,
        holder: (TyId, Option<VariantId>),
        fields: Vec<FieldId>,
        depth: usize,
    ) -> Option<Vec<(FieldId, EvalValue)>> {
        let (read, rest): (Vec<_>, Vec<_>) =
            (fields.into_iter()).partition(|field| self.learned.fields.contains(field));
        let mut made = Vec::with_capacity(read.len() + rest.len());
        for field in read {
            let ty = self.model.signed().field_ty(holder.0, field)?;
            made.push((field, self.value(ty, depth + 1)?));
        }
        if !rest.is_empty() {
            made.extend(self.rest_of(holder, &rest)?);
        }
        Some(made)
    }

    /// The fields `fields` of a value of `holder`, which the question does not
    /// read, filled as in a value the case had or in a new way.
    fn rest_of(&mut self, holder: (TyId, Option<VariantId>), fields: &[FieldId]) -> Option<Filled> {
        self.cut.insert(Cut::Compared);
        let ways = if let Some(known) = self.rests.get(&holder) {
            known.clone()
        } else {
            let ways = self.field_ways(holder.0, fields)?;
            self.rests.insert(holder, ways.clone());
            ways
        };
        let had = self.now.rests.iter().filter(|(of, _)| *of == holder);
        let had = had.map(|(_, nth)| nth + 1).max().unwrap_or(0);
        let new = had < ways.each.len();
        if !new && !ways.whole {
            self.unmade.get_or_insert(holder.0);
        }
        if !new && had == 0 {
            self.now.refused = true;
            return None;
        }
        let nth = self.path.of(had + usize::from(new));
        self.now.new += usize::from(nth == had);
        self.now.rests.push((holder, nth));
        ways.each.get(nth).cloned()
    }

    /// Ways to fill `fields` of a value of `holder`.
    fn field_ways(&mut self, holder: TyId, fields: &[FieldId]) -> Option<Ways<Filled>> {
        let mut parts = Vec::with_capacity(fields.len());
        for field in fields {
            let ty = self.model.signed().field_ty(holder, *field)?;
            parts.push(self.ways(ty));
        }
        let ways = products(&parts);
        let named = |way: &Vec<EvalValue>| fields.iter().copied().zip(way.clone()).collect();
        Some(Ways {
            each: ways.each.iter().map(named).collect(),
            whole: ways.whole,
        })
    }

    /// The members of a collection: at most this size of them.
    fn many(&mut self, ty: TyId, depth: usize) -> Option<Vec<EvalValue>> {
        self.cut.insert(Cut::Members);
        let most = if depth >= DEEP { 0 } else { self.size };
        let count = self.path.of(most + 1);
        (0..count).map(|_| self.value(ty, depth + 1)).collect()
    }

    /// The members of a set, each once. Where none holds what is new, any
    /// other order of them is another case, and one of them does.
    fn many_apart(&mut self, ty: TyId, depth: usize) -> Option<Vec<EvalValue>> {
        let new = self.now.new;
        let each = self.many(ty, depth)?;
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
        self.cut.insert(Cut::Depth);
        held.into_iter().filter(plain).collect()
    }

    /// A value of the form of `bare`, whatever `ty` asks of it whole.
    fn form_of(&mut self, ty: TyId, bare: TyId, depth: usize) -> Option<EvalValue> {
        let signed = self.model.signed();
        let layouts = signed.names().layouts();
        if depth > DEEP {
            self.cut.insert(Cut::Depth);
            return None;
        }
        Some(match signed.types().kind(bare) {
            TyForm::Base(kinds::BaseOf(Base::Bool)) => EvalValue::Truth(self.path.of(2) == 1),
            TyForm::Base(_) | TyForm::Quantity(_) | TyForm::Param(_) | TyForm::Opaque(_) => {
                self.leaf(ty, bare)?
            }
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
                let from = self.variants(form, depth);
                let of = *from.get(self.path.of(from.len()))?;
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
                CollectionKind::List => EvalValue::List(self.many(form.of, depth)?.into()),
                CollectionKind::Set => {
                    EvalValue::Set(self.many_apart(form.of, depth)?.into_iter().collect())
                }
            },
            TyForm::Map(form) => {
                let keys = self.many_apart(form.key, depth)?;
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
            TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Met(_)
            | TyForm::Var(_)
            | TyForm::Error(_) => {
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
        let mut found = Ways {
            each: Rc::default(),
            whole: false,
        };
        for _ in 0..2 {
            self.ways.insert(ty, found.clone());
            let (mut each, whole) = self.ways_of(ty).unwrap_or_default();
            let whole = whole && each.len() <= WAYS;
            each.truncate(WAYS);
            each.retain(|one| self.allows(ty, one));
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
            TyForm::Base(_) | TyForm::Quantity(_) | TyForm::Param(_) | TyForm::Opaque(_) => {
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
            TyForm::Refined(_)
            | TyForm::Ref(_)
            | TyForm::Met(_)
            | TyForm::Var(_)
            | TyForm::Error(_) => return None,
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
