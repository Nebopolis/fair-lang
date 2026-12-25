//! Lines a tool outside the language adds to a design, built directly as
//! syntax tree nodes in a [`Store`]. A [`Draft`](crate::Draft) copies each
//! line's nodes into its own store, and [`MadeLine::print`] writes them
//! through the crate's one [`Printer`], so no second syntax representation
//! exists and no caller formats `.fair` text by hand.

use fair_base::{Decimal, FolderPath, Name, NodePath};
use fair_lang_base::{FileId, Id};

use crate::climb::Applies as _;
use crate::expression::{
    BinderExpr, CollectionKind, Construct, Expr, ExprKind, ExprRule, Given, Item, ItemIs, Quant,
    Ranged, ValueExpr, ValueHole, Valued, exprs,
};
use crate::forms::seal::Named as _;
use crate::forms::{
    AliasHead, AliasOf, Attr, BodyLine, BoundExpr, BoundTo, ConstHead, Decl, DeclIs, DoCall,
    EffectHead, EnumChild, EnumHead, EnumLine, FieldDecl, Free, FreeDecl, FreeSet, Gives, Grade,
    InterfaceChild, InterfaceHead, InterfaceLine, Invoke, Marked, OpDecl, OpGives, OpHead, OpInput,
    OpResult, OpTyped, PartIs, PartLine, Pub, RecordHead, RecordSlot, RuleDecl, RuleHead,
    Signature, SlotLine, Slots, Stated, Step, Top, TopLine, TopRule, TypeChild, TypeLine,
    TypeParamDecl, TypedName, UseDecl, VariantDecl, lines,
};
use crate::member::{Member, Path};
use crate::ops::{InfixOp, LogicOp, PrefixOp};
use crate::pattern::{Etc, NamedPat, Pat, PatIs, Truth};
use crate::print::Printer;
use crate::shape::{Entry as _, Write as _};
use crate::store::Store;
use crate::text::TextNode;
use crate::token::Num;
use crate::tree::{
    ForkOver, Forked, Forks, Grows, Line, ListOver, Listing, Many, Noted, Origin, Over,
};
use crate::walk::{Copying, Walk};

/// Copies `value` from `from` into `to`, duplicating every node id it holds.
pub(crate) fn copy_into<T: Walk + Clone>(value: &T, from: &Store, to: &mut Store) -> T {
    todo!()
}

/// Prints `expr` from `store` through the crate's one printer.
fn print_expr(store: &Store, expr: Id<Expr>) -> String {
    todo!()
}

/// A line a tool adds to a design file: a real top-level syntax tree line in
/// its own [`Store`].
#[derive(Clone, Debug)]
pub struct MadeLine {
    pub(crate) store: Store,
    pub(crate) line: Option<Line<Top>>,
}

impl PartialEq for MadeLine {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for MadeLine {}

/// A type expression built as a real syntax [`Expr`] in its own [`Store`].
#[derive(Clone, Debug)]
pub struct MadeType {
    store: Store,
    expr: Id<Expr>,
}

impl PartialEq for MadeType {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for MadeType {}

/// A value or rule expression built as a real syntax [`Expr`] in its own [`Store`].
#[derive(Clone, Debug)]
pub struct MadeValue {
    store: Store,
    expr: Id<Expr>,
}

impl PartialEq for MadeValue {
    fn eq(&self, other: &Self) -> bool {
        todo!()
    }
}

impl Eq for MadeValue {}

/// A `via ATTR { ITEMS }` mark a record, an enum, a field or a variant is made with.
#[derive(Clone, Debug)]
pub struct MadeVia {
    attr: NodePath,
    items: Vec<(Name, MadeValue)>,
}

impl MadeVia {
    /// The mark that names the attribute `attr` and gives it `items`.
    #[must_use]
    pub fn new(attr: NodePath, items: Vec<(Name, MadeValue)>) -> MadeVia {
        todo!()
    }
}

/// One item between a variant's braces as it is made.
#[derive(Clone, Debug)]
pub enum MadeSlot {
    /// A field of the name and the type.
    Field(Name, MadeType),
    /// `...TYPE`: every field of the record the type names.
    Spread(MadeType),
}

/// A variant and its items, with the mark on it where it has one.
pub(crate) type MarkedVariant = (Name, Vec<MadeSlot>, Option<MadeVia>);

/// An operation of an interface, built as a real [`OpDecl`] in its own [`Store`].
#[derive(Clone, Debug)]
pub struct MadeOp {
    store: Store,
    op: Id<OpDecl>,
}

/// One call in an effect's `do` list, built as a real [`DoCall`] in its own [`Store`].
#[derive(Clone, Debug)]
pub struct MadeCall {
    store: Store,
    call: DoCall,
}

/// A field a deliverable kind's record declares of its own.
#[derive(Clone, Debug)]
pub struct MadeField {
    /// The field's name.
    pub name: Name,
    /// The field's type.
    pub ty: MadeType,
    /// The value a deliverable that leaves it out holds.
    pub default: MadeValue,
}

impl MadeType {
    /// Moves this type's expression into `to`.
    fn into_expr(self, to: &mut Store) -> Id<Expr> {
        todo!()
    }

    /// A type named by `path`.
    #[must_use]
    pub fn named(path: NodePath) -> MadeType {
        todo!()
    }

    /// `path[args]`, or `path` alone where `args` is empty.
    #[must_use]
    pub fn applied(path: NodePath, args: Vec<MadeType>) -> MadeType {
        todo!()
    }

    /// `self?`.
    #[must_use]
    pub fn optional(mut self) -> MadeType {
        todo!()
    }

    /// `none`, the type of a routine with no value.
    #[must_use]
    pub fn nothing() -> MadeType {
        todo!()
    }

    /// `a ∩ b ∩ ...`: every interface in `arms` at once. None where `arms` has
    /// fewer than two arms.
    #[must_use]
    pub fn meet(arms: Vec<MadeType>) -> Option<MadeType> {
        todo!()
    }
}

impl MadeValue {
    /// Moves this value's expression into `to`.
    fn into_expr(self, to: &mut Store) -> Id<Expr> {
        todo!()
    }

    /// A whole integer value, negative after `-`.
    #[must_use]
    pub fn int(n: i128) -> MadeValue {
        todo!()
    }

    /// A non-negative rational decimal value.
    #[must_use]
    pub fn ratio(n: Decimal) -> MadeValue {
        todo!()
    }

    /// A duration written in milliseconds (`ms`).
    #[must_use]
    pub fn millis(n: i128) -> MadeValue {
        todo!()
    }

    /// `true` or `false`.
    #[must_use]
    pub fn truth(holds: bool) -> MadeValue {
        todo!()
    }

    /// A plain text literal.
    #[must_use]
    pub fn text(text: &str) -> MadeValue {
        todo!()
    }

    /// A list of plain text literals `[a, b]`.
    #[must_use]
    pub fn texts(texts: &[String]) -> MadeValue {
        todo!()
    }

    /// A set of bare names `{ a, b }`.
    #[must_use]
    pub fn names(names: Vec<Name>) -> MadeValue {
        todo!()
    }

    /// The empty set `{}`.
    #[must_use]
    pub fn empty_set() -> MadeValue {
        todo!()
    }

    /// A set of `items`, `{ a, b }`.
    #[must_use]
    pub fn set(items: Vec<MadeValue>) -> MadeValue {
        todo!()
    }

    /// A bare name expression.
    #[must_use]
    pub fn name(name: Name) -> MadeValue {
        todo!()
    }

    /// `self.member`.
    #[must_use]
    pub fn field(mut self, member: Name) -> MadeValue {
        todo!()
    }

    /// `callee(args...)`.
    #[must_use]
    pub fn call(callee: Name, args: Vec<MadeValue>) -> MadeValue {
        todo!()
    }

    /// `self = right`.
    #[must_use]
    pub fn eq(mut self, right: MadeValue) -> MadeValue {
        todo!()
    }

    /// `self ≠ right`.
    #[must_use]
    pub fn ne(mut self, right: MadeValue) -> MadeValue {
        todo!()
    }

    /// `self ⇒ right`.
    #[must_use]
    pub fn implies(mut self, right: MadeValue) -> MadeValue {
        todo!()
    }

    /// `∀ var ∈ set · body`.
    #[must_use]
    pub fn forall(var: Name, set: MadeValue, body: MadeValue) -> MadeValue {
        todo!()
    }
}

impl MadeOp {
    /// `op NAME : INPUT → RESULT`, without input or result where none.
    #[must_use]
    pub fn new(name: Name, input: Option<MadeType>, result: Option<MadeType>) -> MadeOp {
        todo!()
    }
}

impl MadeCall {
    /// A call to the effect `path`.
    #[must_use]
    pub fn effect(path: NodePath) -> MadeCall {
        todo!()
    }
}

impl MadeLine {
    /// Wraps a top-level declaration built in `store` as a `MadeLine`.
    fn of_decl(store: Store, decl: Decl) -> MadeLine {
        todo!()
    }

    /// `use FOLDER`. An empty top folder adds nothing.
    #[must_use]
    pub fn import(folder: FolderPath) -> MadeLine {
        todo!()
    }

    /// `via RECORD { NAME = VALUE, ... }`.
    #[must_use]
    pub fn attribute(record: NodePath, items: Vec<(Name, MadeValue)>) -> MadeLine {
        todo!()
    }

    /// `record NAME[PARAMS] { FIELDS, ... }`, with `...` where `more` holds.
    #[must_use]
    pub fn record(
        name: Name,
        params: Vec<Name>,
        fields: Vec<(Name, MadeType)>,
        more: bool,
    ) -> MadeLine {
        todo!()
    }

    /// `record NAME[PARAMS] { FIELDS, ... }` as [`MadeLine::record`], with `via` on the record
    /// where `via` is given, and on each field that has one.
    #[must_use]
    pub fn marked_record(
        name: Name,
        params: Vec<Name>,
        fields: Vec<(Name, MadeType, Option<MadeVia>)>,
        more: bool,
        via: Option<MadeVia>,
    ) -> MadeLine {
        todo!()
    }

    /// `enum NAME[PARAMS] = V1 | V2 { ... }`, none where `variants` is empty.
    #[must_use]
    pub fn enumeration(
        name: Name,
        params: Vec<Name>,
        variants: Vec<(Name, Vec<(Name, MadeType)>)>,
    ) -> Option<MadeLine> {
        todo!()
    }

    /// `enum NAME[PARAMS] = V1 | V2 { ... }` as [`MadeLine::enumeration`], with `via` on the enum
    /// where `via` is given, and on each variant that has one.
    #[must_use]
    pub fn marked_enumeration(
        name: Name,
        params: Vec<Name>,
        variants: Vec<MarkedVariant>,
        via: Option<MadeVia>,
    ) -> Option<MadeLine> {
        todo!()
    }

    /// `enum WORD = V1 | V2 ...` with `given WORD`, built as a real
    /// [`EnumDecl`](crate::EnumDecl). None when `variants` is empty.
    #[must_use]
    pub fn given_enum(word: Name, variants: &[Name]) -> Option<MadeLine> {
        todo!()
    }

    /// A deliverable kind's record in `deliver`: `record NAME { ...SPREADS,
    /// FIELD: TYPE = DEFAULT, ... }` with `via attr { ... }`.
    #[must_use]
    pub fn deliver_record(
        name: Name,
        spreads: Name,
        fields: &[MadeField],
        attr_items: Vec<(Name, MadeValue)>,
    ) -> MadeLine {
        todo!()
    }

    /// An open placeholder record in `deliver` for an unregistered deliverable
    /// kind: `record NAME { ...SPREADS, FIELD: TYPE = DEFAULT, ..., etc }` with
    /// `via attr { ... }`.
    #[must_use]
    pub fn unregistered_deliver_record(
        name: Name,
        spreads: Name,
        fields: &[MadeField],
        attr_items: Vec<(Name, MadeValue)>,
    ) -> MadeLine {
        todo!()
    }

    fn deliver_record_inner(
        name: Name,
        spreads: Name,
        fields: &[MadeField],
        attr_items: Vec<(Name, MadeValue)>,
        open: bool,
    ) -> MadeLine {
        todo!()
    }

    /// `rule NAME must then EXPR`.
    #[must_use]
    pub fn must_rule(name: Name, then: MadeValue) -> MadeLine {
        todo!()
    }

    /// `type NAME`.
    #[must_use]
    pub fn opaque(name: Name) -> MadeLine {
        todo!()
    }

    /// `type NAME[PARAMS] = TO`.
    #[must_use]
    pub fn alias(name: Name, params: Vec<Name>, to: MadeType) -> MadeLine {
        todo!()
    }

    /// `const NAME: TY = VALUE`, or `const NAME: TY ∈ TY` where `value` is none.
    #[must_use]
    pub fn constant(name: Name, ty: MadeType, value: Option<MadeValue>) -> MadeLine {
        todo!()
    }

    /// `fn NAME[PARAMS] → TY = VALUE`, or `fn NAME[PARAMS] → TY ∈ TY` where `value` is none.
    #[must_use]
    pub fn constant_fn(
        name: Name,
        params: Vec<Name>,
        ty: MadeType,
        value: Option<MadeValue>,
    ) -> MadeLine {
        todo!()
    }

    /// `fn NAME → bool = ? interim INTERIM`.
    #[must_use]
    pub fn bool_hole_fn(name: Name, interim: bool) -> MadeLine {
        todo!()
    }

    /// `fn NAME[PARAMS](INPUTS) → RESULT`, abstract (with no `=`).
    #[must_use]
    pub fn function(
        name: Name,
        params: Vec<Name>,
        inputs: Vec<(Name, MadeType)>,
        result: Option<MadeType>,
    ) -> MadeLine {
        todo!()
    }

    /// `effect NAME[PARAMS](INPUTS) → RESULT writes WRITES`.
    #[must_use]
    pub fn effect(
        name: Name,
        params: Vec<Name>,
        inputs: Vec<(Name, MadeType)>,
        result: Option<MadeType>,
        writes: Vec<Name>,
    ) -> MadeLine {
        todo!()
    }

    /// `interface NAME[PARAMS]` with `includes` and `ops` under it.
    #[must_use]
    pub fn interface(
        name: Name,
        params: Vec<Name>,
        includes: Vec<MadeType>,
        ops: Vec<MadeOp>,
    ) -> MadeLine {
        todo!()
    }

    /// Appends `calls` to an effect's `do` list. Has no effect on other forms.
    #[must_use]
    pub fn calling(mut self, calls: Vec<MadeCall>) -> MadeLine {
        todo!()
    }

    /// Adds `rule RULE must by assumption then result is VARIANT ⇒ CALL ∧ ...`
    /// under an effect. Has no effect where `calls` is empty or `self` is not
    /// an effect.
    #[must_use]
    pub fn calling_when(mut self, rule: Name, variant: Name, calls: Vec<NodePath>) -> MadeLine {
        todo!()
    }

    /// Adds `rule RULE must when GUARD then CALL ∧ ...` under an effect.
    /// Has no effect where `calls` is empty or `self` is not an effect.
    #[must_use]
    pub fn calling_if(mut self, rule: Name, guard: NodePath, calls: Vec<NodePath>) -> MadeLine {
        todo!()
    }

    /// Marks this declaration `pub`. Has no effect on a `use` or `via` line.
    #[must_use]
    pub fn exported(mut self) -> MadeLine {
        todo!()
    }

    /// The name this line declares; none for a `use` or `via` line.
    #[must_use]
    pub fn name(&self) -> Option<&Name> {
        todo!()
    }

    /// The line formatted by the crate's one printer, ending with a newline
    /// when non-empty.
    #[must_use]
    pub fn print(&self) -> String {
        todo!()
    }
}

/// A node with `head` read and no line under it.
fn over<H, C>(head: H) -> Over<H, C> {
    todo!()
}

/// Allocates real syntax tree nodes into `Store`.
struct Maker<'s>(&'s mut Store);

impl Maker<'_> {
    fn node<T>(&mut self, node: T) -> Id<T>
    where
        Store: Grows<T>,
    {
        todo!()
    }

    fn type_params(&mut self, names: Vec<Name>) -> Option<Many<TypeParamDecl>> {
        todo!()
    }

    fn path(&mut self, path: &NodePath) -> Path {
        todo!()
    }

    fn reference(&mut self, path: &NodePath) -> Id<Expr> {
        todo!()
    }

    fn field(&mut self, name: Name, ty: &MadeType) -> FieldDecl {
        todo!()
    }

    fn sig(
        &mut self,
        name: Name,
        params: Vec<Name>,
        inputs: Vec<(Name, MadeType)>,
        result: Option<MadeType>,
    ) -> Signature {
        todo!()
    }

    fn attribute(&mut self, record: &NodePath, items: Vec<(Name, MadeValue)>) -> Attr {
        todo!()
    }

    fn number(&mut self, n: i128, unit: Option<Name>) -> Id<Expr> {
        todo!()
    }

    fn bound_value(&mut self, ty: &MadeType, value: Option<MadeValue>) -> BoundTo {
        todo!()
    }

    fn conjoin_calls(&mut self, calls: &Many<NodePath>) -> Id<Expr> {
        todo!()
    }

    fn calling_when(&mut self, rule: Name, variant: &Name, calls: &Many<NodePath>) -> Id<RuleDecl> {
        todo!()
    }

    fn calling_if(&mut self, rule: Name, guard: &NodePath, calls: &Many<NodePath>) -> Id<RuleDecl> {
        todo!()
    }
}
