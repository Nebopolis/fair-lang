//! What declarations say of types, and the one answer to "what does this
//! type ask of a value". A refinement is stored once, where it is
//! written, as a condition over the value it is asked of. What a record
//! or a variant holds is what the relation and that answer read of it.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::Parts as _;
use fair_lang_base::{Arena, Diagnosed, Fixed, Id, Rational, Reported, Table};
use fair_lang_derive::Layers;
use fair_syntax::{CollectionKind, NodeRef};

use crate::Signatures;
use crate::fit::{Fit, Relation};
use crate::kind::{
    Base, Holes, Leaf, Makes, NameTarget, RefTy, RefValue, TyForm, TyId, TyLeaf, TyVar, TypeOf,
    Types, kinds,
};
use crate::provide::ProvisionTable;
use crate::provide::heads::ProviderHead;
use crate::role::TypeRoles;
use fair_core_ids::{LayerEntries, Layered, Owns};
use fair_names::layout::{LaidOut, Layout, Layouts, Taken};
use fair_names::scope::ScopeId;
use fair_names::symbols::{
    FieldId, Generic, InterfaceId, ProvisionId, RecordId, Sym, TypeParamId, UnitId, VariantId,
};

/// The id of a refinement.
pub type RefineId = Id<Refine>;

/// One `where`: a condition over `self`, the value it is asked of. Where
/// the value is a record's, a name the condition writes bare is a field
/// of it before it is any other name.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Refine {
    /// The type the `where` follows, or the record whose invariant it is over
    /// its own type parameters.
    pub(crate) of: TyId,
    /// The condition, an expression the stage that types expressions reads, or the first
    /// attribute that states it.
    pub(crate) pred: NodeRef,
    /// The scope its names read in.
    pub(crate) scope: ScopeId,
    /// The declaration whose line writes it.
    pub(crate) stated_by: Sym,
    /// Each field that no two members of the collection share the value of, where attributes
    /// of those fields state the condition and no expression does.
    pub(crate) apart_by: Box<[FieldId]>,
}

impl Table for Refine {
    type Ids = Fixed;
}

/// A unit by the unit it counts in.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Scaled {
    /// The unit that counts in no other.
    pub(crate) root: UnitId,
    /// How many of the root one of it is.
    pub(crate) scale: Rational,
}

/// What the declarations of std and of a design say of their types. A
/// design's go on from std's, which are read and not copied.
#[derive(Clone, Debug, Default, Diagnosed, Layers)]
#[layers(on)]
pub struct Shapes(pub(crate) Layered<ShapeTable>);

/// What one layer's declarations say of their types.
#[derive(Clone, Debug, Default, Diagnosed)]
pub(crate) struct ShapeTable {
    /// What holds of every value of each record that states it.
    pub(crate) invariants: BTreeMap<RecordId, RefineId>,
    /// Each field `via unique`, with that attribute.
    pub(crate) unique: BTreeMap<FieldId, NodeRef>,
    /// Each record `via from_text`, with its one required text field or its error.
    pub(crate) from_text: BTreeMap<RecordId, Result<FieldId, Reported>>,
    /// What holds of every list and of every set of each record with such a field that a
    /// line names.
    pub(crate) apart: BTreeMap<(RecordId, CollectionKind), RefineId>,
    pub(crate) units: BTreeMap<UnitId, Result<Scaled, Reported>>,
    pub(crate) refines: Arena<Refine>,
    /// The provisions each type constructor states.
    pub(super) provisions: ProvisionTable,
}

/// One refinement a type asks, of the part of the value at `path`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Diagnosed)]
pub struct Ask {
    /// The refinement, which says where it is written.
    pub refine: RefineId,
    /// The part of the value it is asked of.
    pub path: Vec<PartStep>,
}

impl Ask {
    /// The fields the path reads, up to its first part that is no field.
    #[must_use]
    pub fn fields_read(&self) -> Vec<FieldId> {
        let field = |part: &PartStep| match part {
            PartStep::Field(field) => Some(*field),
            PartStep::Present
            | PartStep::Element
            | PartStep::Key
            | PartStep::Value
            | PartStep::Arm(_)
            | PartStep::Variant(_)
            | PartStep::TupleIndex(_) => None,
        };
        self.path.iter().map_while(field).collect()
    }
}

/// The variants a type holds of its enum, where not all, for the part of
/// the value at `path`.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Diagnosed)]
pub struct Among {
    /// The variants the part is one of, in the order of their ids.
    pub variants: Box<[VariantId]>,
    /// The part of the value that is one of them.
    pub path: Vec<PartStep>,
}

/// The arms of a sum that come before the one the part of the value at `path` is at: a value of
/// a sum is at the first arm that it is of, so the part is of none of them.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Diagnosed)]
pub struct NoneOf {
    /// The arms before it.
    pub before: Vec<TyId>,
    /// The part of the value that is of none of them, which is all of it at its arm.
    pub path: Vec<PartStep>,
}

/// What a type says of each value of it that the value's form does not.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Said {
    /// Each part that is one of some variants alone, once.
    pub among: Vec<Among>,
    /// Each part at an arm of a sum that has another before it, once.
    pub none_of: Vec<NoneOf>,
    /// Each refinement asked, once.
    pub refines: Vec<Ask>,
}

impl Said {
    /// It, in order and with nothing said twice.
    fn each_once(mut self) -> Said {
        self.among.sort();
        self.among.dedup();
        self.none_of.sort();
        self.none_of.dedup();
        self.refines.sort();
        self.refines.dedup();
        self
    }
}

/// The part of a value at `path`, which is of `ty` as a value around it is:
/// what a type says stops there, though it holds of the part too.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Diagnosed)]
pub struct Again {
    /// The type.
    pub ty: TyId,
    /// The part of the value that is of it.
    pub path: Vec<PartStep>,
}

/// A type with what its type parameters stand for where it is read.
#[derive(Debug)]
pub(crate) struct TypeFrame<'e, V> {
    pub(crate) params: &'e [TypeParamId],
    pub(crate) args: &'e [TyId<V>],
    pub(crate) outer: Option<&'e TypeFrame<'e, V>>,
}

impl<V> TypeFrame<'_, V> {
    /// What the type parameter `param` stands for where this frame is
    /// read, with the frame that type is read in.
    pub(crate) fn bound(&self, param: TypeParamId) -> Option<(TyId<V>, Option<&Self>)> {
        let mut at = Some(self);
        while let Some(frame) = at {
            let place = frame.params.iter().position(|known| *known == param);
            if let Some(bound) = place.and_then(|place| frame.args.get(place)) {
                return Some((*bound, frame.outer));
            }
            at = frame.outer;
        }
        None
    }
}

impl<V: TyVar, M: Makes<V>> TyLeaf<V, M> for TypeFrame<'_, V> {
    fn leaf(&self, types: &mut M, leaf: Leaf<V>) -> Option<TyId<V>> {
        let Leaf::Param(param) = leaf else {
            return None;
        };
        let (bound, outer) = self.bound(param)?;
        Some(outer.map_or(bound, |outer| types.rebuild_leaves(bound, outer)))
    }
}

impl LayerEntries for ShapeTable {
    fn after(below: &ShapeTable) -> ShapeTable {
        ShapeTable {
            refines: Arena::after(below.refines.next()),
            ..ShapeTable::default()
        }
    }
}

impl Owns<RefineId> for ShapeTable {
    fn holds(&self, id: RefineId) -> bool {
        self.refines.holds(id)
    }
}

impl Shapes {
    /// What holds of every value of the record `of`, where it states that.
    #[must_use]
    pub fn invariant(&self, of: RecordId) -> Option<RefineId> {
        self.0
            .layers()
            .find_map(|layer| layer.invariants.get(&of))
            .copied()
    }

    /// The unit `of` by the unit it counts in.
    #[must_use]
    pub(crate) fn unit(&self, of: UnitId) -> Option<&Result<Scaled, Reported>> {
        self.0.layers().find_map(|layer| layer.units.get(&of))
    }

    /// How many of its root unit one `of` is, or the unit's own error.
    #[must_use]
    pub fn unit_scale(&self, of: UnitId) -> Option<Result<Rational, &Reported>> {
        self.unit(of)
            .map(|entry| entry.as_ref().map(|scaled| scaled.scale))
    }

    /// Each provision a type built by `head` states, of every layer,
    /// std's first.
    #[must_use]
    pub(crate) fn provisions(&self, head: ProviderHead) -> Vec<ProvisionId> {
        let layers: Vec<&ShapeTable> = self.0.layers().collect();
        let each = layers.into_iter().rev();
        each.flat_map(|layer| layer.provisions.of_head(head))
            .copied()
            .collect()
    }

    /// Each provision of `interface`, of every layer, std's first.
    #[must_use]
    pub fn provisions_of(&self, interface: InterfaceId) -> Vec<ProvisionId> {
        let layers: Vec<&ShapeTable> = self.0.layers().collect();
        let each = layers.into_iter().rev();
        each.flat_map(|layer| layer.provisions.of_interface(interface))
            .copied()
            .collect()
    }

    /// Whether the record `of` declares a record-level `where` invariant.
    #[must_use]
    pub fn has_invariant(&self, of: RecordId) -> bool {
        self.invariant(of).is_some()
    }

    /// Declaring symbols of every `where` refinement in this design and std, without allocating.
    pub fn refine_owners(&self) -> impl Iterator<Item = Sym> + '_ {
        self.0.layers().flat_map(|layer| {
            layer
                .refines
                .ids()
                .map(|id| layer.refines.get(id).stated_by)
        })
    }

    /// The declaration whose line wrote the refinement `id`.
    ///
    /// # Panics
    /// `id` came from the shapes of another design that held more.
    #[must_use]
    pub fn refine_owner(&self, id: RefineId) -> Sym {
        self.0.holding(id).refines.get(id).stated_by
    }

    /// The type whose values the refinement `id` is of, with the type parameters of the
    /// declaration whose line wrote it.
    ///
    /// # Panics
    /// `id` came from the shapes of another design that held more.
    #[must_use]
    pub fn refine_over(&self, id: RefineId) -> TyId {
        self.0.holding(id).refines.get(id).of
    }

    /// Where the refinement `id` is written: its predicate node, scope, and
    /// declaring symbol.
    ///
    /// # Panics
    /// `id` came from the shapes of another design that held more.
    #[must_use]
    pub fn refine_site(&self, id: RefineId) -> (NodeRef, ScopeId, Sym) {
        let refine = self.0.holding(id).refines.get(id);
        (refine.pred, refine.scope, refine.stated_by)
    }

    /// Each field that the refinement `id` says no two members of a collection share the
    /// value of, where that is all it says: none where an expression states it.
    ///
    /// # Panics
    /// `id` came from the shapes of another design that held more.
    #[must_use]
    pub fn apart_by(&self, id: RefineId) -> &[FieldId] {
        &self.0.holding(id).refines.get(id).apart_by
    }

    /// The attribute by which `field` is `via unique`, where it is.
    pub(crate) fn unique_at(&self, field: FieldId) -> Option<NodeRef> {
        self.0
            .layers()
            .find_map(|layer| layer.unique.get(&field))
            .copied()
    }

    /// Whether `field` carries `via unique`.
    #[must_use]
    pub fn is_unique(&self, field: FieldId) -> bool {
        self.unique_at(field).is_some()
    }

    /// The one required `text` field of `record` when it carries a valid `via from_text`.
    #[must_use]
    pub fn from_text_field(&self, record: RecordId) -> Option<FieldId> {
        self.0
            .layers()
            .find_map(|layer| layer.from_text.get(&record))
            .and_then(|res| res.as_ref().ok().copied())
    }

    /// What holds of every collection of `kind` of the record `of`, where a line named one.
    pub(crate) fn apart(&self, of: RecordId, kind: CollectionKind) -> Option<RefineId> {
        self.0
            .layers()
            .find_map(|layer| layer.apart.get(&(of, kind)))
            .copied()
    }
}

/// The types that the lines of declarations give the type parameters of others: each parameter
/// that stands in the type given for another, and whether that type is more than it.
#[derive(Default, Debug)]
pub struct ParamsGiven(Vec<(TypeParamId, TypeParamId, bool)>);

impl ParamsGiven {
    /// Notes that a line gives `param` the type `ty`.
    pub fn give(&mut self, types: &Types, param: TypeParamId, ty: TyId) {
        let ty = types.ty(ty);
        let is_more = ty.as_param().is_none();
        let within = ty.params().into_iter();
        self.0.extend(within.map(|from| (from, param, is_more)));
    }

    /// Each type parameter whose types grow without end: it is one of a circle that stand
    /// for one another, and a type given on the way is more than the one that stands in it.
    #[must_use]
    pub fn growing(&self) -> BTreeSet<TypeParamId> {
        let mut growing = BTreeSet::new();
        for &(from, to, _) in self.0.iter().filter(|(.., is_more)| *is_more) {
            let led_to = self.led_to(to);
            growing.extend((led_to.into_iter()).filter(|one| self.led_to(*one).contains(&from)));
        }
        growing
    }

    /// `param`, and each parameter in the types of which it stands.
    fn led_to(&self, param: TypeParamId) -> Vec<TypeParamId> {
        let mut met = vec![param];
        let mut at = 0;
        while let Some(one) = met.get(at).copied() {
            at += 1;
            for &(from, to, _) in &self.0 {
                if from == one && !met.contains(&to) {
                    met.push(to);
                }
            }
        }
        met
    }
}

/// What the declarations say a record or a variant holds: the fields a
/// record lays out and the records it takes them from, the type each
/// field states, and what holds of every value of a record.
#[derive(Clone, Copy, Debug)]
pub struct Records<'a> {
    pub(crate) shapes: &'a Shapes,
    pub(crate) layouts: &'a Layouts,
    pub(crate) sigs: Signatures<'a>,
    pub(crate) roles: &'a TypeRoles,
}

impl<'a> Records<'a> {
    /// What `shapes`, `layouts` and `sigs` say of one design's records, with
    /// the records `roles` gives each kind of node.
    pub(crate) const fn new(
        shapes: &'a Shapes,
        layouts: &'a Layouts,
        sigs: Signatures<'a>,
        roles: &'a TypeRoles,
    ) -> Records<'a> {
        Records {
            shapes,
            layouts,
            sigs,
            roles,
        }
    }

    /// The layout of the holder `of`, where it laid out without error.
    pub(crate) fn laid<H: LaidOut>(self, of: H) -> Option<&'a Layout<H::Member, H>> {
        LaidOut::found(self.layouts, of)?.as_ref().ok()
    }

    /// The types the lines of the record or enum `of` give, with its own
    /// type parameters: each field's, and each record's it takes fields from.
    fn held_by(self, of: Generic) -> Vec<TyId> {
        match of {
            Generic::Record(record) => {
                let Some(laid) = self.laid(record) else {
                    return Vec::new();
                };
                let own = (laid.members().iter()).filter(|member| member.is_own());
                let fields = own.filter_map(|member| self.sigs.of(member.member).ok().copied());
                let taken = laid.takes().iter().filter_map(Taken::direct);
                fields
                    .chain(taken.filter_map(|spread| self.sigs.spread(spread)))
                    .collect()
            }
            Generic::Enum(of) => {
                let variants = self.sigs.symbols.variants(of).iter();
                variants
                    .filter_map(|variant| self.layouts.payload(*variant)?.ok())
                    .flat_map(|laid| {
                        let own = (laid.members().iter())
                            .filter(|member| member.is_own())
                            .filter_map(|member| self.sigs.of(member.member).ok().copied());
                        let taken = laid
                            .takes()
                            .iter()
                            .filter_map(Taken::direct)
                            .filter_map(|spread| self.sigs.spread(spread));
                        own.chain(taken)
                    })
                    .collect()
            }
            Generic::Alias(_)
            | Generic::Fn(_)
            | Generic::Effect(_)
            | Generic::Interface(_)
            | Generic::Answer(_)
            | Generic::Method(_) => Vec::new(),
        }
    }

    /// Whether the record or enum `of` holds itself, or another that does,
    /// at types that grow without end, as `nest[T]` with a field of type
    /// `nest[list[T]]`.
    pub(crate) fn grows(self, types: &Types, of: Generic) -> bool {
        let mut given = ParamsGiven::default();
        let mut seen = vec![of];
        let mut at = 0;
        while let Some(holder) = seen.get(at).copied() {
            at += 1;
            let mut open = self.held_by(holder);
            while let Some(ty) = open.pop() {
                let parts: Vec<TyId> = types.kind(ty).all_parts();
                open.extend(parts);
                let Some((of, args)) = types.ty(ty).declared_at() else {
                    continue;
                };
                if !seen.contains(&of) {
                    seen.push(of);
                }
                let params = self.sigs.symbols.under::<TypeParamId>(of);
                for (param, arg) in params.iter().zip(args) {
                    given.give(types, *param, *arg);
                }
            }
        }
        !given.growing().is_empty()
    }

    /// Whether `ty` is a record or an enum that says something of a value of it or of a
    /// part of one, and `of` takes it: each, or one whose values may hold others of it.
    pub(crate) fn is_tested(self, types: &Types, ty: TyId, of: Tested) -> bool {
        let holder = |ty: TyId| types.ty(ty).declared_at().map(|(of, _)| of);
        let Some(own) = holder(ty) else {
            return false;
        };
        let (mut is_held, mut says) = (false, false);
        let mut seen = Vec::new();
        // Each type to read, and whether a declaration it holds writes it.
        let mut open = vec![(ty, false)];
        while let Some((ty, is_written)) = open.pop() {
            let parts = types.kind(ty).all_parts().into_iter();
            open.extend(parts.map(|part| (part, is_written)));
            says |= match types.kind(ty) {
                TyForm::Refined(_) => true,
                TyForm::Enum(kinds::Enum { held, .. }) => held.only().is_some(),
                TyForm::Record(kinds::RecordOf { of, .. }) => self.shapes.has_invariant(*of),
                TyForm::Sum(kinds::Sum(arms)) => !self.arms_before(types, arms).is_empty(),
                _ => false,
            };
            let Some(of) = holder(ty) else {
                continue;
            };
            is_held |= of == own && is_written;
            if !seen.contains(&of) {
                seen.push(of);
                open.extend(self.held_by(of).into_iter().map(|held| (held, true)));
            }
        }
        says && (is_held || of == Tested::Named)
    }

    /// Whether some value of `a`, no sum or optional, may be one of `b`, which is none either.
    /// Two types of one form are taken to share one, as every list has `[]`.
    pub(crate) fn share_a_value(self, types: &Types, a: TyId, b: TyId) -> bool {
        let none = types.none_alone();
        if a == none || b == none {
            return a == b;
        }
        let is_one_form = types.parts_beside(a, b).is_some();
        is_one_form || Relation::new(types, self).apart(a, b).disjoint() != Ok(true)
    }

    /// Whether every value of `had` is one of `asked` as it is.
    fn reads_each_as_is(self, types: &Types, had: TyId, asked: TyId) -> bool {
        matches!(
            Relation::new(types, self).fit(had, asked),
            Fit::Fits(how) if !how.changes_value()
        )
    }

    /// Whether some value of `a` may be one of `b` as it is: a record is read
    /// as another value where it is read as one it takes its fields from, and a
    /// provider's value where it is read as one of an interface. Two interfaces
    /// may share a value as it is.
    pub(crate) fn share_as_is(self, types: &Types, a: TyId, b: TyId) -> bool {
        let (a, b) = (types.unrefined(a), types.unrefined(b));
        if a == b {
            return true;
        }
        match (types.kind(a), types.kind(b)) {
            (TyForm::Optional(_), TyForm::Optional(_)) | (TyForm::Met(_), TyForm::Met(_)) => true,
            (TyForm::Optional(kinds::Optional(inner)), _) => {
                b == types.none_alone() || self.share_as_is(types, *inner, b)
            }
            (_, TyForm::Optional(kinds::Optional(inner))) => {
                a == types.none_alone() || self.share_as_is(types, a, *inner)
            }
            (TyForm::Sum(kinds::Sum(arms)), _) => {
                arms.iter().any(|arm| self.share_as_is(types, *arm, b))
            }
            (_, TyForm::Sum(kinds::Sum(arms))) => {
                arms.iter().any(|arm| self.share_as_is(types, a, *arm))
            }
            (TyForm::Met(_), _) | (_, TyForm::Met(_)) => false,
            _ => {
                let relation = Relation::new(types, self);
                let is_another = |had, asked| match relation.fit(had, asked) {
                    Fit::Fits(how) | Fit::Owed(how) => how.changes_value(),
                    Fit::No(_) | Fit::Open(_) | Fit::Error(_) => false,
                };
                let is_one_form = || types.parts_beside(a, b).is_some();
                self.share_a_value(types, a, b)
                    && (is_one_form() || !(is_another(a, b) || is_another(b, a)))
            }
        }
    }

    /// Whether the language's type test can tell if a value of `had` is one of
    /// `asked` as it is, without asking what provides an interface value or
    /// what a reference names.
    fn tells_as_is(self, types: &Types, had: TyId, asked: TyId) -> bool {
        let (had, asked) = (types.unrefined(had), types.unrefined(asked));
        if had == asked {
            return true;
        }
        match (types.kind(had), types.kind(asked)) {
            (TyForm::Optional(kinds::Optional(held)), TyForm::Optional(kinds::Optional(of))) => {
                self.tells_as_is(types, *held, *of)
            }
            (TyForm::Optional(kinds::Optional(held)), _) => self.tells_as_is(types, *held, asked),
            (_, TyForm::Optional(kinds::Optional(of))) => self.tells_as_is(types, had, *of),
            (TyForm::Sum(kinds::Sum(arms)), _) => {
                arms.iter().all(|arm| self.tells_as_is(types, *arm, asked))
            }
            (_, TyForm::Sum(kinds::Sum(arms))) => {
                arms.iter()
                    .any(|arm| self.reads_each_as_is(types, had, *arm))
                    || arms.iter().all(|arm| self.tells_as_is(types, had, *arm))
            }
            _ if !self.share_as_is(types, had, asked) => true,
            (TyForm::Met(_), TyForm::Met(_)) | (TyForm::Ref(_), TyForm::Ref(_)) => {
                self.reads_each_as_is(types, had, asked)
                    || Relation::new(types, self).apart(had, asked).disjoint() == Ok(true)
            }
            (TyForm::Base(kinds::BaseOf(Base::Text)), TyForm::Ref(asked))
                if asked.value() == RefValue::Text =>
            {
                false
            }
            (TyForm::Enum(of), TyForm::Arm(kinds::ArmOf(variant)))
                if self.sigs.symbols.enum_of(*variant) == Some(of.of) && !of.args.is_empty() =>
            {
                false
            }
            _ => match types.parts_beside(had, asked) {
                Some(parts) => parts
                    .into_iter()
                    .all(|(one, other)| self.tells_as_is(types, one, other)),
                None => true,
            },
        }
    }

    /// The order in which the arms of a sum are tried when placing a value:
    /// an arm that takes values of another as they are, where no test tells
    /// the first from the second, stands before it, and every other pair keeps
    /// its order in `arms`.
    pub(crate) fn arm_order(self, types: &Types, arms: &[TyId]) -> Vec<usize> {
        let len = arms.len();
        let is_param = |ty: TyId| matches!(types.bare(ty), TyForm::Param(_));
        let mut after: Vec<Vec<usize>> = vec![Vec::new(); len];
        let mut before_count: Vec<usize> = vec![0; len];
        for wide in 0..len {
            if is_param(arms[wide]) {
                continue;
            }
            for narrow in 0..len {
                if wide == narrow || is_param(arms[narrow]) {
                    continue;
                }
                if self.share_as_is(types, arms[narrow], arms[wide])
                    && !self.tells_as_is(types, arms[wide], arms[narrow])
                    && self.tells_as_is(types, arms[narrow], arms[wide])
                {
                    after[wide].push(narrow);
                    before_count[narrow] += 1;
                }
            }
        }
        let mut ready: BTreeSet<usize> = (0..len).filter(|&i| before_count[i] == 0).collect();
        let mut order = Vec::with_capacity(len);
        while let Some(next) = ready.pop_first() {
            order.push(next);
            for &dep in &after[next] {
                before_count[dep] -= 1;
                if before_count[dep] == 0 {
                    ready.insert(dep);
                }
            }
        }
        if order.len() < len {
            for nth in 0..len {
                if !order.contains(&nth) {
                    order.push(nth);
                }
            }
        }
        order
    }

    /// Each arm of `arms` that has others before it in [`Self::arm_order`]
    /// which may share a value with it, by its place, with those. A type
    /// parameter is a type of its own beside other arms, no value of which
    /// another has.
    pub(crate) fn arms_before(self, types: &Types, arms: &[TyId]) -> BTreeMap<usize, Vec<TyId>> {
        let is_param = |ty: TyId| matches!(types.bare(ty), TyForm::Param(_));
        let order = self.arm_order(types, arms);
        let mut shared = BTreeMap::new();
        for (pos, &nth) in order.iter().enumerate() {
            if is_param(arms[nth]) {
                continue;
            }
            let before: Vec<TyId> = order[..pos]
                .iter()
                .map(|&idx| arms[idx])
                .filter(|one| !is_param(*one) && self.share_as_is(types, arms[nth], *one))
                .collect();
            if !before.is_empty() {
                shared.insert(nth, before);
            }
        }
        shared
    }

    /// Whether a value of `ty` may be or hold the name of a node.
    pub(crate) fn may_hold_a_name(self, types: &Types, ty: TyId) -> bool {
        let mut seen = BTreeSet::new();
        // Each type to read, and whether a declaration writes it: its type parameters then
        // stand for its arguments, which are read beside it.
        let mut open = vec![(ty, false)];
        while let Some((ty, is_written)) = open.pop() {
            if !seen.insert((ty, is_written)) {
                continue;
            }
            let form = types.kind(ty);
            let held = match form {
                TyForm::Ref(RefTy::Name(_) | RefTy::Kind(_)) | TyForm::Met(_) => return true,
                TyForm::Param(_) if !is_written => return true,
                TyForm::Record(form) => self.held_by(form.of.into()),
                TyForm::Enum(form) => self.held_by(form.of.into()),
                TyForm::Arm(kinds::ArmOf(of)) => {
                    let payload = self.sigs.payload(*of).into_iter().flatten();
                    payload.map(|(_, held)| held).collect()
                }
                _ => Vec::new(),
            };
            open.extend(held.into_iter().map(|held| (held, true)));
            let parts: Vec<TyId> = form.all_parts();
            open.extend(parts.into_iter().map(|part| (part, is_written)));
        }
        false
    }
}

/// The parts of a value where what a type says of it stops, each a value of a record or an
/// enum that says something.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Tested {
    /// Each that may hold others of its own type.
    Circular,
    /// Each.
    Named,
}

/// The walk of [`SignedFiles::said_of`](crate::SignedFiles::said_of).
pub(crate) struct Asking<'a> {
    records: Records<'a>,
    types: &'a Types,
    path: Vec<PartStep>,
    /// The record and enum instantiations being read, so a recursive type
    /// ends: each with its arguments as its line writes them, and as
    /// [`closed`] does.
    within: Vec<(Generic, Vec<TyId>, Vec<TyId>)>,
    found: Said,
    /// Each part the walk stops at, where they are asked for. The type of one
    /// may be none the design writes, so it is asked of a finished design.
    again: Option<Vec<Again>>,
    /// The parts it stops at, where it stops at more than one that stands inside another
    /// of its type.
    tested: Option<Tested>,
    /// The interfaces it has gone on from to the types that provide them, where it does.
    provided: Option<BTreeSet<InterfaceId>>,
    /// Whether the design is finished, so that a type it does not write may be made.
    is_finished: bool,
}

/// `ty`, read in `env`, with what its type parameters stand for there.
fn filled(mut types: &Types, ty: TyId, env: Option<&TypeFrame<'_, crate::kind::NoVar>>) -> TyId {
    env.map_or(ty, |env| types.rebuild_leaves(ty, env))
}

/// Writes to `out` what `ty` is where `env` reads it: the type, and what each
/// type parameter in it stands for, in order. Two types that write alike
/// are one type.
fn closed(
    types: &Types,
    ty: TyId,
    env: Option<&TypeFrame<'_, crate::kind::NoVar>>,
    out: &mut Vec<TyId>,
) {
    let read = types.ty(ty);
    let bound = |param| env.and_then(|frame| frame.bound(param));
    if let Some((bound, outer)) = read.as_param().and_then(bound) {
        closed(types, bound, outer, out);
        return;
    }
    out.push(ty);
    for param in read.params() {
        if let Some((bound, outer)) = bound(param) {
            closed(types, bound, outer, out);
        }
    }
}

impl<'a> Asking<'a> {
    fn over(records: Records<'a>, types: &'a Types) -> Asking<'a> {
        Asking {
            records,
            types,
            path: Vec::new(),
            within: Vec::new(),
            found: Said::default(),
            again: None,
            tested: None,
            provided: None,
            is_finished: false,
        }
    }

    /// The walk of a finished design.
    fn over_finished(records: Records<'a>, types: &'a Types) -> Asking<'a> {
        Asking {
            is_finished: true,
            ..Asking::over(records, types)
        }
    }

    /// Every refinement `ty` asks of a value.
    pub(crate) fn asks(records: Records<'a>, types: &'a Types, ty: TyId) -> Vec<Ask> {
        let mut walk = Asking::over(records, types);
        walk.ty(ty, None);
        walk.found.each_once().refines
    }

    /// What `ty` says of a value of it.
    pub(crate) fn said(records: Records<'a>, types: &'a Types, ty: TyId) -> Said {
        let mut walk = Asking::over_finished(records, types);
        walk.ty(ty, None);
        walk.found.each_once()
    }

    /// Every refinement `ty` asks of a value, each once and after those that its own
    /// condition rests on: what the type it refines asks, and what the parts are asked.
    pub(crate) fn in_turn(records: Records<'a>, types: &'a Types, ty: TyId) -> Vec<Ask> {
        let mut walk = Asking::over_finished(records, types);
        walk.ty(ty, None);
        // The walk comes to a refinement before what it rests on.
        let mut asks: Vec<Ask> = Vec::with_capacity(walk.found.refines.len());
        for ask in walk.found.refines.into_iter().rev() {
            if !asks.contains(&ask) {
                asks.push(ask);
            }
        }
        asks
    }

    /// Each refinement that a value is asked for `ty` to range over it: those of `ty`, and
    /// those of each type that provides an interface a value of it holds.
    pub(crate) fn of_each(records: Records<'a>, types: &'a Types, ty: TyId) -> BTreeSet<RefineId> {
        let mut walk = Asking::over(records, types);
        walk.provided = Some(BTreeSet::new());
        walk.ty(ty, None);
        (walk.found.refines.into_iter())
            .map(|ask| ask.refine)
            .collect()
    }

    /// What `ty` says of a value of it up to each part that `tested` takes, and those
    /// parts.
    pub(crate) fn said_up_to(
        records: Records<'a>,
        types: &'a Types,
        ty: TyId,
        tested: Tested,
    ) -> (Said, Vec<Again>) {
        let mut walk = Asking::over_finished(records, types);
        walk.again = Some(Vec::new());
        walk.tested = Some(tested);
        walk.ty(ty, None);
        let mut again = walk.again.unwrap_or_default();
        again.retain(|part| records.is_tested(types, part.ty, tested));
        again.sort();
        again.dedup();
        (walk.found.each_once(), again)
    }

    /// Each part of a value of `ty` where what the type says of it stops,
    /// once: none of a type that says nothing.
    pub(crate) fn again_of(records: Records<'a>, types: &'a Types, ty: TyId) -> Vec<Again> {
        let mut walk = Asking::over_finished(records, types);
        walk.again = Some(Vec::new());
        walk.ty(ty, None);
        let says = !walk.found.among.is_empty() || !walk.found.refines.is_empty();
        let mut again = walk.again.filter(|_| says).unwrap_or_default();
        again.sort();
        again.dedup();
        again
    }
}

impl Asking<'_> {
    fn part(&mut self, step: PartStep, ty: TyId, env: Option<&TypeFrame<'_, crate::kind::NoVar>>) {
        self.path.push(step);
        self.ty(ty, env);
        self.path.pop();
    }

    fn ty(&mut self, ty: TyId, env: Option<&TypeFrame<'_, crate::kind::NoVar>>) {
        let is_tested = |tested| self.records.is_tested(self.types, ty, tested);
        if !self.path.is_empty() && self.tested.is_some_and(is_tested) {
            return self.again(ty, env);
        }
        self.ty_in_place(ty, env);
    }

    /// Reads `ty` in place on the value at `self.path` without stopping at `again`,
    /// after peeling a refinement or entering a spread record.
    fn ty_in_place(&mut self, ty: TyId, env: Option<&TypeFrame<'_, crate::kind::NoVar>>) {
        match self.types.kind(ty) {
            TyForm::Refined(kinds::Refined { of, by: refine }) => {
                self.found.refines.push(Ask {
                    refine: *refine,
                    path: self.path.clone(),
                });
                self.ty_in_place(*of, env);
            }
            TyForm::Param(kinds::Param::Given(param)) => {
                if let Some((bound, outer)) = env.and_then(|frame| frame.bound(*param)) {
                    self.ty(bound, outer);
                }
            }
            TyForm::Optional(kinds::Optional(of)) => self.part(PartStep::Present, *of, env),
            TyForm::Listed(kinds::ListedOf { of, .. }) => self.part(PartStep::Element, *of, env),
            TyForm::Map(kinds::Map { key, value }) => {
                self.part(PartStep::Key, *key, env);
                self.part(PartStep::Value, *value, env);
            }
            TyForm::Tuple(kinds::Tuple(elems)) => {
                for (index, el) in elems.iter().enumerate() {
                    self.part(PartStep::TupleIndex(index), *el, env);
                }
            }
            TyForm::Sum(kinds::Sum(arms)) => self.sum(ty, arms, env),
            TyForm::Record(kinds::RecordOf { of, args }) => {
                if !self.record(*of, args, env) {
                    self.again(ty, env);
                }
            }
            TyForm::Enum(kinds::Enum {
                of,
                args,
                held: only,
            }) => {
                self.found.among.extend(only.only().map(|variants| Among {
                    variants: variants.into(),
                    path: self.path.clone(),
                }));
                if !self.enters(Generic::Enum(*of), args, env) {
                    self.again(ty, env);
                    return;
                }
                let symbols = self.records.sigs.symbols;
                let frame = TypeFrame {
                    params: symbols.under::<TypeParamId>(*of),
                    args,
                    outer: env,
                };
                // A variant whose line did not read asks nothing: that line's error stands.
                for variant in only.variants(*of, symbols) {
                    if matches!(self.records.layouts.payload(*variant), Some(Ok(_))) {
                        self.path.push(PartStep::Variant(*variant));
                        self.payload(*variant, Some(&frame));
                        self.path.pop();
                    }
                }
                self.within.pop();
            }
            TyForm::Arm(kinds::ArmOf(variant)) => {
                self.payload(*variant, env);
            }
            TyForm::Ref(
                RefTy::Name(NameTarget::Any | NameTarget::Values(_))
                | RefTy::Kind(_)
                | RefTy::Type(TypeOf::Any | TypeOf::Is(_))
                | RefTy::Member(_)
                | RefTy::Template(Holes::Stated | Holes::Of(_))
                | RefTy::Condition
                | RefTy::Check,
            )
            | TyForm::Base(kinds::BaseOf(_))
            | TyForm::Quantity(kinds::QuantityOf(_))
            | TyForm::Opaque(kinds::OpaqueTy(_))
            | TyForm::None(_)
            | TyForm::Param(kinds::Param::Own(_) | kinds::Param::Unshown)
            | TyForm::Var(kinds::Var(_))
            | TyForm::Error(kinds::Error(_)) => {}
            // What an interface's value holds is its provider's, which no
            // type of the interface states.
            TyForm::Met(kinds::Met(each)) => {
                for (interface, _) in each {
                    self.providers(*interface);
                }
            }
        }
    }

    /// A sum says of the value at each of its `arms` what that arm does, and that it is of none
    /// before it.
    fn sum(&mut self, ty: TyId, arms: &[TyId], env: Option<&TypeFrame<'_, crate::kind::NoVar>>) {
        // What its type parameters stand for may put its arms in another order.
        if self.is_finished {
            let read = filled(self.types, ty, env);
            if read != ty {
                return self.ty(read, None);
            }
        }
        let mut shared = self.records.arms_before(self.types, arms);
        for (nth, arm) in arms.iter().enumerate() {
            self.path.push(PartStep::Arm(*arm));
            if let Some(before) = shared.remove(&nth) {
                let path = self.path.clone();
                self.found.none_of.push(NoneOf { before, path });
            }
            self.ty(*arm, env);
            self.path.pop();
        }
    }

    /// Goes on to each type that provides `interface`, once, where it is to.
    fn providers(&mut self, interface: InterfaceId) {
        if (self.provided.as_mut()).is_some_and(|gone| gone.insert(interface)) {
            for provision in self.records.shapes.provisions_of(interface) {
                if let Ok(sig) = self.records.sigs.of(provision) {
                    self.ty(sig.provider, None);
                }
            }
        }
    }

    /// Opens `of` at `args` to be read, where it is not being read at them,
    /// written alike and standing for the same types. What a type that grows
    /// as it nests is given stands for another type each time, so there the
    /// writing alone decides.
    fn enters(
        &mut self,
        of: Generic,
        args: &[TyId],
        env: Option<&TypeFrame<'_, crate::kind::NoVar>>,
    ) -> bool {
        let mut stands_for = Vec::new();
        for arg in args {
            closed(self.types, *arg, env, &mut stands_for);
        }
        let open = self.within.iter();
        let alike = open.filter(|(one, written, _)| *one == of && written.as_slice() == args);
        let alike: Vec<_> = alike.map(|(.., had)| had).collect();
        if !alike.is_empty() && (alike.contains(&&stands_for) || self.records.grows(self.types, of))
        {
            return false;
        }
        self.within.push((of, args.to_vec(), stands_for));
        true
    }

    /// A variant asks its own fields' refinements and what each record it
    /// spreads asks, of the same value.
    fn payload(&mut self, variant: VariantId, env: Option<&TypeFrame<'_, crate::kind::NoVar>>) {
        let Some(Ok(laid)) = self.records.layouts.payload(variant) else {
            return;
        };
        for member in laid.members() {
            if let (Ok(ty), true) = (self.records.sigs.of(member.member), member.is_own()) {
                self.part(PartStep::Field(member.member), *ty, env);
            }
        }
        for taken in laid.takes() {
            if let Some(ty) = taken
                .direct()
                .and_then(|spread| self.records.sigs.spread(spread))
            {
                self.ty_in_place(ty, env);
            }
        }
    }

    /// Notes that the part is of `ty`, which is being read.
    fn again(&mut self, ty: TyId, env: Option<&TypeFrame<'_, crate::kind::NoVar>>) {
        let Some(found) = &mut self.again else {
            return;
        };
        let (ty, path) = (filled(self.types, ty, env), self.path.clone());
        found.push(Again { ty, path });
    }

    /// A record asks its invariant and its fields', and what each record
    /// it takes from asks, of the same value. False where it is being read.
    fn record(
        &mut self,
        of: RecordId,
        args: &[TyId],
        env: Option<&TypeFrame<'_, crate::kind::NoVar>>,
    ) -> bool {
        let records = self.records;
        let Some(laid) = records.laid(of) else {
            return true;
        };
        self.found
            .refines
            .extend(records.shapes.invariant(of).map(|refine| Ask {
                refine,
                path: self.path.clone(),
            }));
        if !self.enters(Generic::Record(of), args, env) {
            return false;
        }
        let frame = TypeFrame {
            params: records.sigs.symbols.under::<TypeParamId>(of),
            args,
            outer: env,
        };
        for member in laid.members() {
            if let (Ok(ty), true) = (records.sigs.of(member.member), member.is_own()) {
                self.part(PartStep::Field(member.member), *ty, Some(&frame));
            }
        }
        for taken in laid.takes() {
            if let Some(ty) = taken
                .direct()
                .and_then(|spread| records.sigs.spread(spread))
            {
                self.ty_in_place(ty, Some(&frame));
            }
        }
        self.within.pop();
        true
    }
}

/// One step from a value to a part of it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub enum PartStep {
    /// The value of an optional that is not `none`.
    Present,
    /// Each element of a list or a set.
    Element,
    /// Each key of a map.
    Key,
    /// Each value of a map.
    Value,
    /// The value where it is of this arm of a sum.
    Arm(TyId),
    /// The value where it is this variant.
    Variant(VariantId),
    /// The field of a record or a variant.
    Field(FieldId),
    /// A positional element of a tuple.
    TupleIndex(usize),
}
