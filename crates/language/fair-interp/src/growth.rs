//! What each growth factor of a design is. A factor is a collection whose
//! size grows on its own, such as one account's cards, or a named number a
//! read rests on. A size is a monomial over factors: an account's
//! transactions, the union of its cards' transactions, are its cards times
//! each card's transactions. The design states the structure with std.cost:
//! a collection field of a record is one owner's fan-out, `cost.union` makes
//! a field the union of its members' fields, `cost.key` and `cost.table`
//! say what a lookup picks, and `cost.order` hints at a fan-out's size.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{Cited, CitedText};
use fair_lang_base::Rational;
use fair_names::marks::{Role as _, Words};
use fair_names::standard::StdError;
use fair_names::symbols::{ConstId, FieldId, Group as _, ParamId, RecordId, Sym};
use fair_sema::model::Modelled;
use fair_sema::model::declared::{Any, Declared, kind};
use fair_syntax::NodeRef;
use fair_types::kind::TyId;
use fair_types::signs::Signs;

use crate::cost::{Choice, Unit};
use crate::eval::Eval;
use crate::interp::interpreted::Interpreted;
use roles::{CostRole, CostRoles};

/// The declarations of std.cost the cost domain reads.
mod roles {
    use fair_lang_derive::Role;

    /// The declarations of std.cost the cost domain reads.
    #[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
    #[role(field, find)]
    pub(crate) enum CostRole {
        /// The mark of a record a store holds as a table.
        #[role(record)]
        Table,
        /// The fields of the record a filter on reads through an index.
        TableKeys,
        /// The mark of a field an index picks values of its record by.
        #[role(record)]
        Key,
        /// Whether the index picks one value for each value of the field.
        KeyUnique,
        /// The mark of a field whose collection is the union of its members' fields.
        #[role(record)]
        Union,
        /// The collection field of the same record whose members' fields it joins.
        UnionOver,
        /// The field of each member it joins.
        UnionOf,
        /// The mark of a field whose collection's size a hint states.
        #[role(record)]
        Order,
        /// The power of 10 the collection holds about.
        OrderLog10,
        /// The mark of a function whose calls read other rows than its body.
        #[role(record)]
        Uses,
        /// The collection a call of the function reads.
        UsesRows,
        /// The number of rows more a call of the function reads.
        UsesN,
        /// The mark of an op a function's body says what it reads.
        #[role(record)]
        Runs,
        /// The function whose body says what a call of the op reads.
        RunsBody,
        /// The mark of a function each call of which is one call to another service.
        #[role(record)]
        Call,
        /// The service a call goes to.
        CallTo,
        /// The quota a call draws on.
        CallQuota,
    }
}

/// The words of std.cost's marks the cost domain reads, for the load's mark check.
pub const WORDS: Words = CostRole::WORDS;

/// Checks that `model` declares every std.cost role the cost domain reads.
///
/// # Errors
/// Std lacks a role the cost domain reads.
pub fn declared(model: &Modelled) -> Result<(), StdError> {
    CostRoles::find(model).map(|_| ())
}

/// A factor a size is a product of.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Factor(Of);

/// What a factor is.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
enum Of {
    /// A field of one value of a record: one owner's collection, or a number.
    Field(FieldId),
    /// What one value of a key field picks of the collection of a field,
    /// where the filter reads one field's.
    Key(FieldId, Option<FieldId>),
    /// An input of the body, or a const.
    Input(Sym),
    /// What one call of a function the domain reads by its contract gives,
    /// each call by its number, since each call's arguments bound its own.
    Gives(Sym, u32),
    /// A collection the design names nowhere.
    Unnamed,
}

impl Factor {
    /// The field `field` of one value of its record.
    pub(crate) const fn field(field: FieldId) -> Factor {
        Factor(Of::Field(field))
    }

    /// The input or const `input`.
    pub(crate) const fn input(input: Sym) -> Factor {
        Factor(Of::Input(input))
    }

    /// What the call numbered `call` of `function` gives.
    pub(crate) const fn gives(function: Sym, call: u32) -> Factor {
        Factor(Of::Gives(function, call))
    }

    /// A collection the design names nowhere.
    pub(crate) const UNNAMED: Factor = Factor(Of::Unnamed);

    /// The field or the input it is the value of, where it is one's.
    pub(crate) const fn read(self) -> Option<Choice> {
        match self.0 {
            Of::Field(field) => Some(Choice::Field(field)),
            Of::Input(input) => Some(Choice::Input(input)),
            Of::Key(..) | Of::Gives(..) | Of::Unnamed => None,
        }
    }

    /// Whether it is an input or what a call gives, read whole: a value a
    /// bound on one value bounds, unlike a field's, which is every value's.
    pub(crate) const fn whole(self) -> bool {
        matches!(self.0, Of::Input(_) | Of::Gives(..))
    }

    /// Whether it is a collection the design names nowhere.
    pub(crate) fn unnamed(self) -> bool {
        self.0 == Of::Unnamed
    }

    /// It with the call it is of renumbered by `place`, where it is one's.
    pub(crate) fn renumbered(self, place: &BTreeMap<u32, u32>) -> Factor {
        match self.0 {
            Of::Gives(function, call) => Factor(Of::Gives(
                function,
                place.get(&call).copied().unwrap_or(call),
            )),
            Of::Field(_) | Of::Key(..) | Of::Input(_) | Of::Unnamed => self,
        }
    }

    /// The number of the call it is of, where it is one's.
    pub(crate) const fn call(self) -> Option<u32> {
        match self.0 {
            Of::Gives(_, call) => Some(call),
            Of::Field(_) | Of::Key(..) | Of::Input(_) | Of::Unnamed => None,
        }
    }
}

/// A product of factors, each to a power: the size of a collection, or the
/// rows a loop over each in turn reads.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Default)]
pub struct Monomial(BTreeMap<Factor, u32>);

impl Monomial {
    /// One row: the product of no factor.
    #[must_use]
    pub fn one() -> Monomial {
        Monomial::default()
    }

    /// `factor` alone.
    #[must_use]
    pub fn of(factor: Factor) -> Monomial {
        Monomial(BTreeMap::from([(factor, 1)]))
    }

    /// It times `other`.
    #[must_use]
    pub fn times(&self, other: &Monomial) -> Monomial {
        let mut both = self.0.clone();
        for (factor, power) in &other.0 {
            *both.entry(*factor).or_default() += power;
        }
        Monomial(both)
    }

    /// Each factor, with its power.
    pub fn factors(&self) -> impl Iterator<Item = (Factor, u32)> + '_ {
        self.0.iter().map(|(factor, power)| (*factor, *power))
    }

    /// The highest power of a factor in it, 0 in one row.
    #[must_use]
    pub fn highest(&self) -> u32 {
        self.0.values().copied().max().unwrap_or(0)
    }

    /// How many factors it multiplies, each as often as its power.
    #[must_use]
    pub fn degree(&self) -> u32 {
        self.0.values().sum()
    }

    /// Whether `other` multiplies each factor it does at least as often.
    #[must_use]
    pub fn divides(&self, other: &Monomial) -> bool {
        (self.0.iter()).all(|(factor, power)| other.0.get(factor).is_some_and(|held| held >= power))
    }

    /// It less each factor of `part`, to its power, where `part` divides it.
    #[must_use]
    pub fn over(&self, part: &Monomial) -> Monomial {
        let mut rest = self.0.clone();
        for (factor, power) in &part.0 {
            if let Some(held) = rest.get_mut(factor) {
                *held = held.saturating_sub(*power);
            }
        }
        rest.retain(|_, power| *power > 0);
        Monomial(rest)
    }

    /// It with `each` of each factor in its place.
    pub(crate) fn mapped(&self, each: impl Fn(Factor) -> Factor) -> Monomial {
        let mut mapped = BTreeMap::new();
        for (factor, power) in &self.0 {
            *mapped.entry(each(*factor)).or_default() += power;
        }
        Monomial(mapped)
    }

    /// It less `factor`, and the power it had.
    pub(crate) fn without(&self, factor: Factor) -> (Monomial, u32) {
        let mut rest = self.0.clone();
        let power = rest.remove(&factor).unwrap_or(0);
        (Monomial(rest), power)
    }

    /// The one factor it is, where it is one to the power 1.
    #[must_use]
    pub fn alone(&self) -> Option<Factor> {
        match self.factors().collect::<Vec<_>>()[..] {
            [(factor, 1)] => Some(factor),
            _ => None,
        }
    }
}

/// Where a factor stands in the design's ownership tree.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Place {
    /// A collection of one value of the record.
    Owned(RecordId),
    /// A named number, such as a plan's limit, that is no collection.
    Limit,
    /// A collection whose owner the design does not state: a table with
    /// no union, what a call gives, a parameter's or an unnamed one.
    Unstructured,
}

/// How large a monomial may grow, least first.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Class {
    /// It is one row: a constant bounds it.
    Fixed,
    /// Only named numbers with no constant limit make it.
    Limited,
    /// It grows with a collection.
    Growing,
}

/// How widely a monomial reads, ordered narrowest first: its class, then
/// for a collection one owner's data by its depth in the ownership tree,
/// and last a collection no owner states.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Width(Class, bool, std::cmp::Reverse<usize>);

impl Width {
    /// How large the monomial may grow.
    #[must_use]
    pub const fn class(self) -> Class {
        self.0
    }
}

/// The most a budget allows a command to read.
#[derive(Clone, Debug)]
pub struct Ceiling {
    allows: Allows,
    said: CitedText<Cited>,
}

/// What a ceiling allows.
#[derive(Clone, Debug)]
enum Allows {
    /// A number a constant bounds.
    Constant,
    /// Each factor of a field's monomial, to its power.
    Of(Monomial),
    /// Each collection of one value of the record or of a record below it.
    Below(RecordId),
    /// Each factor once.
    All,
}

impl Ceiling {
    /// The ceiling as a reader reads it.
    #[must_use]
    pub const fn said(&self) -> &CitedText<Cited> {
        &self.said
    }
}

/// What a filter on a key reads, and the fields of the key's record it may compare.
#[derive(Clone, Debug)]
pub(crate) struct Lookup {
    picks: Picks,
    /// The fields of the record the key holds, each of which a filter may compare.
    pub(crate) fields: BTreeSet<FieldId>,
}

/// What one value of a key picks.
#[derive(Clone, Copy, Debug)]
enum Picks {
    /// One value: a unique index.
    One,
    /// A set of its own: an index that is not unique.
    Set,
    /// The collection of the key's record that holds the filtered record.
    Held(FieldId),
}

/// The factor table: what each factor of a design is, where it stands in
/// the ownership tree, and what each union and key reads.
pub struct Growth<'m> {
    model: &'m Modelled,
    pub(crate) roles: CostRoles<'m>,
    /// Each union field's field over and field of.
    unions: BTreeMap<FieldId, (FieldId, FieldId)>,
    /// Each key field's lookup.
    keys: BTreeMap<FieldId, Lookup>,
    /// Each field's order of magnitude, where a hint states it.
    orders: BTreeMap<FieldId, i64>,
    /// Each field whose `cost.union` joins no fields as a union does, with
    /// where the union is written.
    misread: Vec<(Declared<'m, kind::Field>, NodeRef)>,
    /// The fields of records a singleton `var` holds whose members are of a
    /// `cost.table` record and which no union structures: whole tables.
    tables: BTreeSet<FieldId>,
    /// Each record's records below it: those its collection fields hold.
    owns: BTreeMap<RecordId, BTreeSet<RecordId>>,
    /// Each record's depth: the longest chain of owners above it.
    depth: BTreeMap<RecordId, usize>,
}

impl<'m> Growth<'m> {
    /// The factor table of the model `within` interprets, with what std.cost's marks state.
    ///
    /// # Errors
    /// Std lacks a role the cost domain reads.
    pub(crate) fn of(within: &'m Interpreted) -> Result<Growth<'m>, StdError> {
        let model = within.model();
        let roles = CostRoles::find(model)?;
        let mut growth = Growth {
            model,
            roles,
            unions: BTreeMap::new(),
            keys: BTreeMap::new(),
            orders: BTreeMap::new(),
            misread: Vec::new(),
            tables: BTreeSet::new(),
            owns: BTreeMap::new(),
            depth: BTreeMap::new(),
        };
        let mut eval = Eval::over(within);
        growth.read_fields(&mut eval);
        growth.read_tables(&mut eval);
        growth.depth = growth.depths();
        Ok(growth)
    }

    /// Reads each field's union, key and hint, and each record's owned records.
    fn read_fields(&mut self, eval: &mut Eval<'m>) {
        let roles = self.roles.clone();
        for field in self.model.declared::<kind::Field>() {
            if let Some(holder) = field.above().and_then(Declared::as_kind::<kind::Record>)
                && self.collects(field.id())
            {
                let owned = self.records(field).into_iter().map(|record| record.id());
                self.owns.entry(holder.id()).or_default().extend(owned);
            }
            for attr in field.attrs() {
                let named = |eval: &mut Eval<'m>, of| {
                    let value = eval.given(attr, of).ok()?;
                    value.declared()?.as_kind::<kind::Field>()
                };
                if attr.record() == roles.key {
                    // A key unique by no value that reads picks a set of its own.
                    let unique = eval.given(attr, roles.key_unique).ok();
                    let one = unique.is_some_and(|unique| unique.raw().as_bool() == Some(true));
                    let picks = if one { Picks::One } else { Picks::Set };
                    let fields = self
                        .fields_of(field)
                        .into_iter()
                        .map(|one| one.id())
                        .collect();
                    self.keys.insert(field.id(), Lookup { picks, fields });
                } else if attr.record() == roles.union {
                    let over = named(eval, roles.union_over);
                    let of = named(eval, roles.union_of);
                    match over.zip(of) {
                        Some((over, of)) if self.joins(field, over, of) => {
                            self.unions.insert(field.id(), (over.id(), of.id()));
                        }
                        Some(_) | None => self.misread.push((field, attr.at())),
                    }
                } else if attr.record() == roles.order
                    && let Ok(log10) = eval.given(attr, roles.order_log10)
                    && let Some(log10) = log10.raw().as_num().and_then(Rational::as_int)
                    && let Ok(log10) = i64::try_from(log10)
                {
                    self.orders.insert(field.id(), log10);
                }
            }
        }
    }

    /// Whether `over` is a collection field of `field`'s own record and `of`
    /// a field of the records `over` holds, as a union joins them.
    fn joins(
        &self,
        field: Declared<'m, kind::Field>,
        over: Declared<'m, kind::Field>,
        of: Declared<'m, kind::Field>,
    ) -> bool {
        let holder = |one: Declared<'m, kind::Field>| one.above().map(|above| above.id());
        let of_members = (of.above().and_then(Declared::as_kind::<kind::Record>))
            .is_some_and(|members| self.records(over).contains(&members));
        holder(over) == holder(field) && self.collects(over.id()) && of_members
    }

    /// Each field whose `cost.union` joins no fields as a union does, which
    /// is a factor of its own, with where the union is written.
    pub fn misread(&self) -> impl Iterator<Item = (Declared<'m, kind::Field>, NodeRef)> + '_ {
        self.misread.iter().copied()
    }

    /// Reads each `cost.table`'s keys, after any `cost.key`, and the whole tables.
    fn read_tables(&mut self, eval: &mut Eval<'m>) {
        let model = self.model;
        let roles = self.roles.clone();
        let rows = |record: &Declared<'m, kind::Record>| record.carries(roles.table);
        for record in model.declared::<kind::Record>() {
            let Some(table) = record.attrs().find(|attr| attr.record() == roles.table) else {
                continue;
            };
            let Ok(keys) = eval.given(table, roles.table_keys) else {
                continue;
            };
            let keys = keys.members().unwrap_or_default().into_iter();
            for key in keys.filter_map(|key| key.declared()?.as_kind::<kind::Field>()) {
                let fields = self.fields_of(key);
                let mut held = (fields.iter()).filter(|pick| {
                    self.collects(pick.id()) && self.records(**pick).contains(&record)
                });
                if let Some(held) = held.next() {
                    let picks = Picks::Held(held.id());
                    let fields = fields.iter().map(Declared::id).collect();
                    self.keys
                        .entry(key.id())
                        .or_insert(Lookup { picks, fields });
                }
            }
        }
        let signed = model.signed();
        let held: BTreeSet<RecordId> = (model.declared::<kind::Var>())
            .filter_map(|var| signed.sigs().of(var.id()).ok())
            .flat_map(|ty| signed.types().records_reached(*ty))
            .collect();
        let tables = (model.declared::<kind::Field>()).filter(|field| {
            let holder = field.above().and_then(Declared::as_kind::<kind::Record>);
            let store = holder.is_some_and(|holder| held.contains(&holder.id()) && !rows(&holder));
            store
                && self.collects(field.id())
                && !self.unions.contains_key(&field.id())
                && self.records(*field).iter().any(rows)
        });
        self.tables = tables.map(|field| field.id()).collect();
    }

    /// Each record's depth: the longest chain of owners above it, a record
    /// no other owns at 0, and at most the number of owners where owners
    /// own each other in a cycle.
    fn depths(&self) -> BTreeMap<RecordId, usize> {
        let mut depth: BTreeMap<RecordId, usize> = BTreeMap::new();
        let most = self.owns.len();
        for _ in 0..most {
            let mut changed = false;
            for (owner, owned) in &self.owns {
                let next = depth.get(owner).copied().unwrap_or(0) + 1;
                for one in owned.iter().filter(|one| *one != owner) {
                    let held = depth.entry(*one).or_default();
                    if next > *held && next <= most {
                        *held = next;
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        depth
    }

    /// The type of a field, a parameter or a const.
    fn ty<V: Signs<Sig = TyId>>(&self, of: V) -> Option<TyId> {
        self.model.signed().sigs().of(of).ok().copied()
    }

    /// Whether the type of `of`, a field, a parameter or a const, is a list or a set.
    fn collects<V: Signs<Sig = TyId>>(&self, of: V) -> bool {
        let types = self.model.signed().types();
        self.ty(of)
            .is_some_and(|ty| types.ty(ty).unrefined().element().is_some())
    }

    /// The records a field's type names, through its collection.
    fn records(&self, field: Declared<'m, kind::Field>) -> Vec<Declared<'m, kind::Record>> {
        let Some(ty) = self.ty(field.id()) else {
            return Vec::new();
        };
        let reached = self.model.signed().types().records_reached(ty).into_iter();
        (reached.filter_map(|record| self.model.declaration(record.symbol()).as_kind())).collect()
    }

    /// The fields of the records a field's type names.
    fn fields_of(&self, field: Declared<'m, kind::Field>) -> Vec<Declared<'m, kind::Field>> {
        let holders = self.records(field).into_iter();
        let fields = holders.flat_map(|holder| holder.members());
        fields.filter_map(Declared::as_kind).collect()
    }

    /// The size of `factor`: a field's as [`Growth::field`] gives it, else itself.
    pub(crate) fn size(&self, factor: Factor) -> Monomial {
        match factor.0 {
            Of::Field(field) => self.field(field),
            Of::Key(..) | Of::Input(_) | Of::Gives(..) | Of::Unnamed => Monomial::of(factor),
        }
    }

    /// The size of the field `field` of one value of its record: the
    /// product of its union's factors, where it has one, else itself.
    pub(crate) fn field(&self, field: FieldId) -> Monomial {
        self.expanded(field, &mut Vec::new())
    }

    /// The factors `field` of one value of its record multiplies, as [`Growth::field`] gives them.
    pub fn factors_of(&self, field: Declared<'m, kind::Field>) -> impl Iterator<Item = Factor> {
        let size = self.field(field.id());
        size.0.into_keys()
    }

    /// The size of `field`, through no union in `open` again.
    fn expanded(&self, field: FieldId, open: &mut Vec<FieldId>) -> Monomial {
        match self.unions.get(&field) {
            Some((over, of)) if !open.contains(&field) => {
                open.push(field);
                let size = self.expanded(*over, open).times(&self.expanded(*of, open));
                open.pop();
                size
            }
            Some(_) | None => Monomial::of(Factor::field(field)),
        }
    }

    /// The lookup a filter on the key `key` reads, where it is a key.
    pub(crate) fn lookup(&self, key: FieldId) -> Option<&Lookup> {
        self.keys.get(&key)
    }

    /// What one value of the key of `lookup`, `key`, picks of the
    /// collection of the field `of`, where the filter reads one field's;
    /// and, where it picks a set of its own, that set, which is among the
    /// members of that collection.
    pub(crate) fn picks(
        &self,
        key: FieldId,
        lookup: &Lookup,
        of: Option<FieldId>,
    ) -> (Monomial, Option<Factor>) {
        match lookup.picks {
            Picks::One => (Monomial::one(), None),
            Picks::Held(field) => (self.field(field), None),
            Picks::Set => {
                let set = Factor(Of::Key(key, of));
                (Monomial::of(set), Some(set))
            }
        }
    }

    /// Where `factor` stands in the ownership tree.
    fn place(&self, factor: Factor) -> Place {
        match factor.0 {
            Of::Field(field) if !self.collects(field) => Place::Limit,
            Of::Field(field) if self.tables.contains(&field) => Place::Unstructured,
            Of::Field(field) => {
                let holder = self.model.declaration(field.symbol()).above();
                match holder.and_then(Declared::as_kind::<kind::Record>) {
                    Some(holder) => Place::Owned(holder.id()),
                    None => Place::Unstructured,
                }
            }
            // A key picks some of a field's collection, so it stands where that collection does.
            Of::Key(_, Some(of)) => match self.place(Factor::field(of)) {
                Place::Limit => Place::Unstructured,
                place @ (Place::Owned(_) | Place::Unstructured) => place,
            },
            Of::Input(input) => {
                let collects = match ParamId::of(input) {
                    Some(param) => self.collects(param),
                    None => ConstId::of(input).is_some_and(|of| self.collects(of)),
                };
                if collects {
                    Place::Unstructured
                } else {
                    Place::Limit
                }
            }
            Of::Key(_, None) | Of::Gives(..) | Of::Unnamed => Place::Unstructured,
        }
    }

    /// How widely `size` reads.
    #[must_use]
    pub fn width(&self, size: &Monomial) -> Width {
        let mut width = Width(Class::Fixed, false, std::cmp::Reverse(0));
        for (factor, _) in size.factors() {
            let one = match self.place(factor) {
                Place::Limit => Width(Class::Limited, false, std::cmp::Reverse(0)),
                Place::Owned(owner) => {
                    let depth = self.depth.get(&owner).copied().unwrap_or(0);
                    Width(Class::Growing, false, std::cmp::Reverse(depth))
                }
                Place::Unstructured => Width(Class::Growing, true, std::cmp::Reverse(0)),
            };
            width = width.max(one);
        }
        width
    }

    /// Whether `factor` stands for its limit `most` rather than for itself:
    /// where `most` reads no more widely, or, for what a key picks, which
    /// reads less than the collection it is among, less widely.
    #[must_use]
    pub fn stands_for(&self, factor: Factor, most: &Monomial) -> bool {
        let (most, own) = (self.width(most), self.width(&Monomial::of(factor)));
        match factor.0 {
            Of::Key(..) => most < own,
            Of::Field(_) | Of::Input(_) | Of::Gives(..) | Of::Unnamed => most <= own,
        }
    }

    /// The order of magnitude of `size` the hints state, the sum of each
    /// hinted factor's power of 10 times its power: none where no factor has one.
    #[must_use]
    pub fn magnitude(&self, size: &Monomial) -> Option<i64> {
        let each = size.factors().filter_map(|(factor, power)| {
            let log10 = self.hint(factor)?;
            Some(log10.saturating_mul(i64::from(power)))
        });
        each.reduce(i64::saturating_add)
    }

    /// The order of magnitude a hint states of `factor`.
    fn hint(&self, factor: Factor) -> Option<i64> {
        match factor.0 {
            Of::Field(field) => self.orders.get(&field).copied(),
            Of::Key(..) | Of::Input(_) | Of::Gives(..) | Of::Unnamed => None,
        }
    }

    /// The ceiling of a plain budget of `unit`: a number a constant bounds.
    #[must_use]
    pub fn constant(unit: Unit) -> Ceiling {
        Ceiling {
            allows: Allows::Constant,
            said: CitedText::new().text(&format!("a number of {unit} a constant bounds")),
        }
    }

    /// The ceiling of a budget of `unit`, `within` a field or a record,
    /// every factor once where `all`, or a constant's where neither: none
    /// where `within` names neither a field nor a record, or the budget
    /// states both.
    #[must_use]
    pub fn ceiling(
        &self,
        within: Option<Declared<'m, Any>>,
        all: bool,
        unit: Unit,
    ) -> Option<Ceiling> {
        let said = CitedText::new();
        if all && within.is_some() {
            return None;
        }
        if all {
            let said = said.text("any collection once");
            return Some(Ceiling {
                allows: Allows::All,
                said,
            });
        }
        let Some(within) = within else {
            return Some(Growth::constant(unit));
        };
        if let Some(field) = within.as_kind::<kind::Field>() {
            let size = self.field(field.id());
            let mut said = said.text("the size of ").cite(within.path());
            if size != Monomial::of(Factor::field(field.id())) {
                said = said.text(", ").then(&self.said(&size));
            }
            return Some(Ceiling {
                allows: Allows::Of(size),
                said,
            });
        }
        let record = within.as_kind::<kind::Record>()?;
        let said = said.text("the data of one ").cite(within.path());
        Some(Ceiling {
            allows: Allows::Below(record.id()),
            said,
        })
    }

    /// The part of `size` past `ceiling`: each factor it does not admit, to its power.
    #[must_use]
    pub fn past(&self, ceiling: &Ceiling, size: &Monomial) -> Monomial {
        let admits = |factor: Factor, power: u32| match &ceiling.allows {
            Allows::Constant => false,
            Allows::All => power <= 1,
            // What a key picks of a collection within the ceiling is within it.
            Allows::Of(most) => match factor.0 {
                Of::Key(_, Some(of)) => power <= 1 && self.field(of).divides(most),
                _ => {
                    self.place(factor) == Place::Limit
                        || most.0.get(&factor).is_some_and(|held| *held >= power)
                }
            },
            Allows::Below(record) => match self.place(factor) {
                Place::Limit => true,
                Place::Owned(owner) => self.below(*record, owner),
                Place::Unstructured => false,
            },
        };
        let past = (size.0.iter()).filter(|(factor, power)| !admits(**factor, **power));
        Monomial(past.map(|(factor, power)| (*factor, *power)).collect())
    }

    /// Whether `ceiling` admits `factor` once.
    #[must_use]
    pub fn admits(&self, ceiling: &Ceiling, factor: Factor) -> bool {
        self.past(ceiling, &Monomial::of(factor)) == Monomial::one()
    }

    /// Whether `owner` is `record` or a record below it.
    fn below(&self, record: RecordId, owner: RecordId) -> bool {
        let mut seen = BTreeSet::from([record]);
        let mut next = vec![record];
        while let Some(one) = next.pop() {
            if one == owner {
                return true;
            }
            for down in self.owns.get(&one).into_iter().flatten() {
                if seen.insert(*down) {
                    next.push(*down);
                }
            }
        }
        false
    }

    /// A factor as a reader reads it, with its hint where it has one.
    #[must_use]
    pub fn cite(&self, factor: Factor) -> CitedText<Cited> {
        let path = |sym: Sym| self.model.declaration(sym).path();
        let said = CitedText::new();
        let said = match factor.0 {
            Of::Field(field) if self.tables.contains(&field) => said
                .cite(path(field.symbol()))
                .text(" (a table with no union)"),
            Of::Field(field) => said.cite(path(field.symbol())),
            Of::Input(input) => said.cite(path(input)),
            Of::Key(key, of) => {
                let said = said.text("what one value of ").cite(path(key.symbol()));
                match of {
                    Some(of) => said.text(" picks of ").cite(path(of.symbol())),
                    None => said.text(" picks"),
                }
            }
            Of::Gives(function, _) => said.text("what ").cite(path(function)).text(" gives"),
            Of::Unnamed => said.text("a collection the design names nowhere"),
        };
        match self.hint(factor) {
            Some(log10) => said.text(&format!(" ~10^{log10}")),
            None => said,
        }
    }

    /// The factors of `size`, each with its power, joined by `×`; `1` for one row.
    #[must_use]
    pub fn said(&self, size: &Monomial) -> CitedText<Cited> {
        let mut said = CitedText::new();
        for (at, (factor, power)) in size.factors().enumerate() {
            said = if at == 0 { said } else { said.text(" × ") }.then(&self.cite(factor));
            if power > 1 {
                said = said.text(&format!("^{power}"));
            }
        }
        if size.0.is_empty() {
            said.text("1")
        } else {
            said
        }
    }
}
