//! What declarations say of types, and the one answer to "what does this
//! type ask of a value". A refinement is stored once, where it is
//! written, as a condition over the value it is asked of. What a record
//! or a variant holds is what the relation and that answer read of it.

use std::collections::BTreeMap;

use fair_lang_base::{Arena, Diagnosed, Fixed, Id, Rational, Reported, Table};
use fair_lang_derive::Layers;
use fair_syntax::NodeRef;

use crate::Signatures;
use crate::kind::{
    Holes, Leaf, NameTarget, RefTy, TyForm, TyId, TyLeaf, TyVar, TypeOf, Types, kinds,
};
use crate::provide::ProvisionTable;
use crate::provide::heads::ProviderHead;
use crate::role::TypeRoles;
use fair_core_ids::{LayerEntries, Layered, Owns};
use fair_names::layout::{LaidOut, Layout, Layouts};
use fair_names::scope::ScopeId;
use fair_names::symbols::{
    FieldId, InterfaceId, ProvisionId, RecordId, Sym, TypeParamId, UnitId, VariantId,
};

/// The id of a refinement.
pub type RefineId = Id<Refine>;

/// One `where`: a condition over `self`, the value it is asked of. Where
/// the value is a record's, a name the condition writes bare is a field
/// of it before it is any other name.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub struct Refine {
    /// The condition, an expression the stage that types expressions reads.
    pub(crate) pred: NodeRef,
    /// The scope its names read in.
    pub(crate) scope: ScopeId,
    /// The declaration whose line writes it.
    pub(crate) stated_by: Sym,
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

/// What a type says of each value of it that the value's form does not.
#[derive(Clone, PartialEq, Eq, Default, Debug)]
pub struct Said {
    /// Each part that is one of some variants alone, once.
    pub among: Vec<Among>,
    /// Each refinement asked, once.
    pub refines: Vec<Ask>,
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

impl<V: TyVar> TyLeaf<V> for TypeFrame<'_, V> {
    fn leaf(&self, types: &mut Types<V>, leaf: Leaf<V>) -> Option<TyId<V>> {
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
}

/// The walk of [`SignedFiles::said_of`](crate::SignedFiles::said_of).
pub(crate) struct Asking<'a> {
    records: Records<'a>,
    types: &'a Types,
    path: Vec<PartStep>,
    /// The record and enum instantiations being read, so a recursive type ends.
    within: Vec<(Sym, Vec<TyId>)>,
    found: Said,
}

impl<'a> Asking<'a> {
    /// What `ty` says of a value of it.
    pub(crate) fn said(records: Records<'a>, types: &'a Types, ty: TyId) -> Said {
        let mut walk = Asking {
            records,
            types,
            path: Vec::new(),
            within: Vec::new(),
            found: Said::default(),
        };
        walk.ty(ty, None);
        let Said {
            mut among,
            mut refines,
        } = walk.found;
        among.sort();
        among.dedup();
        refines.sort();
        refines.dedup();
        Said { among, refines }
    }
}

impl Asking<'_> {
    fn part(&mut self, step: PartStep, ty: TyId, env: Option<&TypeFrame<'_, crate::kind::NoVar>>) {
        self.path.push(step);
        self.ty(ty, env);
        self.path.pop();
    }

    fn ty(&mut self, ty: TyId, env: Option<&TypeFrame<'_, crate::kind::NoVar>>) {
        match self.types.kind(ty) {
            TyForm::Refined(kinds::Refined { of, by: refine }) => {
                self.found.refines.push(Ask {
                    refine: *refine,
                    path: self.path.clone(),
                });
                self.ty(*of, env);
            }
            TyForm::Param(kinds::Param(param)) => {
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
            TyForm::Sum(kinds::Sum(arms)) => {
                for arm in arms {
                    self.part(PartStep::Arm(*arm), *arm, env);
                }
            }
            TyForm::Record(kinds::RecordOf { of, args }) => self.record(*of, args, env),
            TyForm::Enum(kinds::Enum { of, args, held: only }) => {
                use fair_names::symbols::Group;
                self.found
                    .among
                    .extend(only.only().map(|variants| Among {
                        variants: variants.into(),
                        path: self.path.clone(),
                    }));
                let key = (of.symbol(), args.to_vec());
                if self.within.contains(&key) {
                    return;
                }
                self.within.push(key);
                let symbols = self.records.sigs.symbols;
                let frame = TypeFrame {
                    params: symbols.under::<TypeParamId>(*of),
                    args,
                    outer: env,
                };
                // A variant whose line did not read asks nothing: that line's error stands.
                for variant in only.variants(*of, symbols) {
                    if let Ok(fields) = self.records.sigs.payload(*variant) {
                        self.path.push(PartStep::Variant(*variant));
                        self.fields(&fields, &frame);
                        self.path.pop();
                    }
                }
                self.within.pop();
            }
            TyForm::Arm(kinds::ArmOf(variant)) => {
                for (field, ty) in self.records.sigs.payload(*variant).into_iter().flatten() {
                    self.part(PartStep::Field(field), ty, env);
                }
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
            | TyForm::Var(kinds::Var(_))
            | TyForm::Error(kinds::Error(_))
            // What an interface's value holds is its provider's, which no
            // type of the interface states.
            | TyForm::Met(_) => {}
        }
    }

    fn fields(&mut self, fields: &[(FieldId, TyId)], frame: &TypeFrame<'_, crate::kind::NoVar>) {
        for (field, ty) in fields {
            self.part(PartStep::Field(*field), *ty, Some(frame));
        }
    }

    /// A record asks its invariant and its fields', and what each record
    /// it takes from asks, of the same value.
    fn record(
        &mut self,
        of: RecordId,
        args: &[TyId],
        env: Option<&TypeFrame<'_, crate::kind::NoVar>>,
    ) {
        use fair_names::symbols::Group;
        let records = self.records;
        let Some(laid) = records.laid(of) else {
            return;
        };
        let key = (of.symbol(), args.to_vec());
        self.found
            .refines
            .extend(records.shapes.invariant(of).map(|refine| Ask {
                refine,
                path: self.path.clone(),
            }));
        if self.within.contains(&key) {
            return;
        }
        self.within.push(key);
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
                self.ty(ty, Some(&frame));
            }
        }
        self.within.pop();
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
