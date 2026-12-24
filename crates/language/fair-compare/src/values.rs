//! The sorts and the values a reading comes across, each held once.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use batsat::Lit;
use fair_core::question::{Family, Named, Sort};
use fair_lang_base::Rational;

/// A sort, by its place among those of a reading.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct SortId(usize);

/// A value, by its place among those of a reading.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct Val(usize);

/// A loop of the design read under names, by its place among them.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) struct LoopId(pub(crate) usize);

/// What the values of a sort are.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Kind {
    Truth,
    Int,
    Ratio,
    Text,
    /// Values of which only whether two are one is known.
    Opaque(Rc<str>),
    List(SortId),
    Set(SortId),
    /// Keys, then what each holds.
    Map(SortId, SortId),
    Data(Rc<str>, Rc<[SortId]>),
}

impl Kind {
    pub(crate) const fn is_collection(&self) -> bool {
        matches!(self, Kind::List(_) | Kind::Set(_) | Kind::Map(..))
    }

    pub(crate) const fn is_number(&self) -> bool {
        matches!(self, Kind::Int | Kind::Ratio)
    }
}

/// What gives a value of others that nothing computes.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub(crate) enum Giver {
    /// A function of the design with no body, or one called too deep, at
    /// these sorts.
    Function(Rc<str>, Rc<[SortId]>),
    /// An operation of the language, or what a loop comes to, of values of
    /// these sorts, the last that of what it gives.
    Op(Rc<str>, Rc<[SortId]>),
}

/// How a value is known.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub(crate) enum Form {
    Truth(Lit),
    Number(Rational),
    /// A text or an atom the design writes: two are one where they are
    /// written alike.
    Written(Rc<str>),
    /// Any value of its sort.
    Any(usize),
    /// What this gives of these.
    Given(Giver, Rc<[Val]>),
    /// Data at this arm, of these parts.
    Made(usize, Rc<[Val]>),
    /// The first where the literal holds, else the second.
    Either(Lit, Val, Val),
    /// A collection of these, a map's keys each before what it holds.
    Members(Rc<[Val]>),
    /// A collection an operation makes of others, read member by member.
    Op(Rc<str>, Rc<[Val]>),
    /// The collection a loop makes.
    Image(LoopId),
}

/// The sorts and the values of one reading.
pub(crate) struct Values<'q> {
    families: HashMap<&'q str, &'q Family>,
    kinds: Vec<Kind>,
    kind_at: HashMap<Kind, SortId>,
    each: Vec<(Form, SortId)>,
    /// How far from the question each was made, and what is made now is.
    far: Vec<u32>,
    pub(crate) now: u32,
    at: HashMap<(Form, SortId), Val>,
    /// Whether each sort asked about has a value.
    valued: HashMap<SortId, bool>,
}

/// What the names of sorts stand for.
pub(crate) type SortNames = BTreeMap<String, SortId>;

/// The family of the data a value there may be none of is.
const OPTIONAL: &str = "optional";
/// The family of two values.
const PAIR: &str = "tuple of 2";
/// The arm of an optional there is a value at.
pub(crate) const SOME: usize = 1;

/// How many sorts of data deep in one another a value of one is looked for.
const NESTED: usize = 32;

impl<'q> Values<'q> {
    pub(crate) fn over(families: &'q [Family]) -> Values<'q> {
        Values {
            families: families.iter().map(|f| (f.name.as_str(), f)).collect(),
            kinds: Vec::new(),
            kind_at: HashMap::new(),
            each: Vec::new(),
            far: Vec::new(),
            now: 0,
            at: HashMap::new(),
            valued: HashMap::new(),
        }
    }

    pub(crate) fn sort(&mut self, kind: Kind) -> SortId {
        if let Some(sort) = self.kind_at.get(&kind) {
            return *sort;
        }
        let sort = SortId(self.kinds.len());
        self.kinds.push(kind.clone());
        self.kind_at.insert(kind, sort);
        sort
    }

    /// The sort `sort` writes, where names stand for sorts as `with` says.
    pub(crate) fn read_sort(&mut self, sort: &Sort, with: &SortNames) -> SortId {
        let kind = match sort {
            Sort::Truth => Kind::Truth,
            Sort::Int => Kind::Int,
            Sort::Ratio => Kind::Ratio,
            Sort::Text => Kind::Text,
            Sort::List { of } => Kind::List(self.read_sort(of, with)),
            Sort::Set { of } => Kind::Set(self.read_sort(of, with)),
            Sort::Map { key, held } => {
                Kind::Map(self.read_sort(key, with), self.read_sort(held, with))
            }
            Sort::Data { family, args } => {
                let args = args.iter().map(|arg| self.read_sort(arg, with)).collect();
                Kind::Data(family.as_str().into(), args)
            }
            Sort::Opaque { name } => match with.get(name) {
                Some(sort) => return *sort,
                None => Kind::Opaque(name.as_str().into()),
            },
        };
        self.sort(kind)
    }

    pub(crate) fn optional(&mut self, of: SortId) -> SortId {
        self.sort(Kind::Data(OPTIONAL.into(), [of].into()))
    }

    pub(crate) fn pair(&mut self, first: SortId, second: SortId) -> SortId {
        self.sort(Kind::Data(PAIR.into(), [first, second].into()))
    }

    pub(crate) fn kind(&self, sort: SortId) -> &Kind {
        &self.kinds[sort.0]
    }

    pub(crate) fn kind_of(&self, value: Val) -> &Kind {
        self.kind(self.sort_of(value))
    }

    pub(crate) fn sort_of(&self, value: Val) -> SortId {
        self.each[value.0].1
    }

    pub(crate) fn form(&self, value: Val) -> &Form {
        &self.each[value.0].0
    }

    pub(crate) fn len(&self) -> usize {
        self.each.len()
    }

    /// The value of `form`, and whether it is new.
    pub(crate) fn value(&mut self, form: Form, sort: SortId) -> (Val, bool) {
        let key = (form, sort);
        if let Some(value) = self.at.get(&key) {
            return (*value, false);
        }
        let value = Val(self.each.len());
        self.each.push(key.clone());
        self.far.push(self.now);
        self.at.insert(key, value);
        (value, true)
    }

    /// How many facts were read one after another to come to `value`.
    pub(crate) fn far(&self, value: Val) -> u32 {
        self.far[value.0]
    }

    /// How many arms the data of `sort` has.
    pub(crate) fn arms(&self, sort: SortId) -> usize {
        self.family(sort).map_or(0, |family| family.arms.len())
    }

    /// The parts of the data of `sort` at `arm`.
    pub(crate) fn parts(&self, sort: SortId, arm: usize) -> &'q [Named] {
        self.family(sort)
            .and_then(|family| family.arms.get(arm))
            .map_or(&[], |arm| &arm.parts)
    }

    fn family(&self, sort: SortId) -> Option<&'q Family> {
        let Kind::Data(family, _) = self.kind(sort) else {
            return None;
        };
        self.families.get(&**family).copied()
    }

    /// The sorts of those parts.
    pub(crate) fn part_sorts(&mut self, sort: SortId, arm: usize) -> Vec<SortId> {
        let Kind::Data(family, args) = self.kind(sort).clone() else {
            return Vec::new();
        };
        let with: SortNames = (args.iter().enumerate())
            .flat_map(|(nth, arg)| {
                [
                    (format!("parameter {nth}"), *arg),
                    (format!("parameter {nth} of {family}"), *arg),
                ]
            })
            .collect();
        (self.parts(sort, arm).iter())
            .map(|part| self.read_sort(&part.sort, &with))
            .collect()
    }

    /// The sort each value of `a` and of `b` is of, where one is: a whole
    /// number is a ratio too.
    pub(crate) fn wider(&mut self, a: SortId, b: SortId) -> Option<SortId> {
        if a == b {
            return Some(a);
        }
        let kind = match (self.kind(a), self.kind(b)) {
            (Kind::Int, Kind::Ratio) | (Kind::Ratio, Kind::Int) => Kind::Ratio,
            (&Kind::Set(a), &Kind::Set(b)) => Kind::Set(self.wider(a, b)?),
            (&Kind::List(a), &Kind::List(b)) => Kind::List(self.wider(a, b)?),
            _ => return None,
        };
        Some(self.sort(kind))
    }

    /// Whether there is a value of `sort`: data that always holds more of its
    /// own sort has none, and what a family the design does not record has is
    /// not known.
    pub(crate) fn has_value(&mut self, sort: SortId) -> bool {
        if let Some(has) = self.valued.get(&sort) {
            return *has;
        }
        let has = self.has_value_past(sort, &mut Vec::new());
        self.valued.insert(sort, has);
        has
    }

    fn has_value_past(&mut self, sort: SortId, around: &mut Vec<SortId>) -> bool {
        if !matches!(self.kind(sort), Kind::Data(..)) {
            return true;
        }
        if self.valued.get(&sort) == Some(&true) {
            return true;
        }
        if around.contains(&sort) || around.len() > NESTED {
            return false;
        }
        around.push(sort);
        let has = (0..self.arms(sort)).any(|arm| {
            let parts = self.part_sorts(sort, arm);
            (parts.into_iter()).all(|part| self.has_value_past(part, around))
        });
        around.pop();
        // That there is one does not rest on what is around it.
        if has {
            self.valued.insert(sort, true);
        }
        has
    }

    /// Whether a value of `sort` is a collection or has one in its parts.
    pub(crate) fn has_collection(&self, sort: SortId) -> bool {
        let kind = self.kind(sort);
        let Kind::Data(family, args) = kind else {
            return kind.is_collection();
        };
        if args.iter().any(|arg| self.has_collection(*arg)) {
            return true;
        }
        // The parts of a family, and of each family in those.
        let mut found: Vec<&str> = vec![family];
        let mut next = 0;
        while let Some(family) = found.get(next).and_then(|family| self.families.get(family)) {
            next += 1;
            let mut sorts: Vec<&Sort> = (family.arms.iter())
                .flat_map(|arm| arm.parts.iter().map(|part| &part.sort))
                .collect();
            while let Some(sort) = sorts.pop() {
                match sort {
                    Sort::List { .. } | Sort::Set { .. } | Sort::Map { .. } => return true,
                    Sort::Data { family, args } => {
                        sorts.extend(args);
                        if !found.contains(&family.as_str()) {
                            found.push(family);
                        }
                    }
                    Sort::Truth | Sort::Int | Sort::Ratio | Sort::Text | Sort::Opaque { .. } => {}
                }
            }
        }
        false
    }
}
