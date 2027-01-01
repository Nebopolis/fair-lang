//! The line forms of the language: every declaration, the lines each may
//! hold under it, and the parts that say more of a node. Each form is a
//! tree type and the one grammar value that reads and writes it. Which
//! lines a form takes under it is its tree type: a line of another kind
//! there does not read, and the error is that line's.
//!
//! A form that is a node is kept in an arena of its own type, so an id
//! names it and says what it is.

use fair_base::{Is, Name, Severity, facts};
use fair_lang_base::{Diagnosed, Id, Leaf};
use fair_lang_derive::NamedForm;

use crate::climb::Tokens;
use crate::expression::{
    Construct, Expr, Extreme, ExtremeBy, ImplRule, Item, NonNameTypePrim, NonNameTypePrimShape,
    TypeArmRule, TypePrim, TypeRule, TypeTailRule, TypeTailSome, TypeWhereRule, ValueExpr,
    ValueRule, comma, expr, finish_type, items, key, mark, peel_type, range, ranged, word,
};
use crate::member::{Member, Path, member, path};
use crate::pattern::{Case, CaseRule, Etc, Pat, PatRule};
use crate::shape::{Compose, Declares, Hole, Ident, QuantityLex, ShapeRead, Terminal, Write};
use crate::store::{Outlined, Slot, Store};
use crate::token::{Punct, Quantity};
use crate::tree::{
    FailedHead, ForkOver, Holds, Line, ListOver, Many, Noted, Origin, Over, Unnoted,
};
use crate::{Build, Choice, Kw, Walk, rule, tokens};

tokens! {
    /// `pub`: the node is one its folder exports.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub(crate) enum Pub {
        /// `pub`.
        Pub = Kw(Pub),
    }
}

tokens! {
    /// `opaque`: the record hides its fields outside its folder unless marked `pub`.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Walk)]
    pub(crate) enum Opaque {
        /// `opaque`.
        Opaque = Kw(Opaque),
    }
}

tokens! {
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed, Leaf, Is)]
    #[is(on = Grade, facts = GradeFacts)]
    pub(crate) enum Binding {
        /// `must`: it holds, and is checked where a check exists.
        #[is(built = "pub(crate)")]
        Must = Kw(Must),
        /// `should`: a preference.
        Should = Kw(Should),
        /// `may`: allowed and not required.
        May = Kw(May),
    } on Grade
}

/// How strongly a rule binds.
#[derive(Clone, Copy, Hash, Debug, Diagnosed, Leaf)]
pub struct Grade(pub(crate) Binding);

impl Grade {
    /// Whether it is `must`.
    #[must_use]
    pub(crate) fn is_must(self) -> bool {
        matches!(self.0, Binding::Must)
    }
}

/// What each grade states.
#[facts(of = Grade)]
pub(crate) trait GradeFacts: Is<Grade> {
    /// How much a break of what it grades matters, or none where it
    /// allows and requires nothing.
    const BREAKS: Option<GradeWeight>;
}

impl GradeFacts for grade::Must {
    const BREAKS: Option<GradeWeight> = Some(GradeWeight(Severity::ERROR));
}

impl GradeFacts for grade::Should {
    const BREAKS: Option<GradeWeight> = Some(GradeWeight(Severity::WARNING));
}

impl GradeFacts for grade::May {
    const BREAKS: Option<GradeWeight> = None;
}

/// How much a break of what a rule grades matters, as its grade says. A
/// grade alone gives one, so no other value can weigh a finding of a code
/// declared graded; [`DeclaredCode::weigh`](fair_base::DeclaredCode::weigh)
/// reads it.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct GradeWeight(Severity);

/// The severity a grade weighs a break.
impl From<GradeWeight> for Severity {
    fn from(grade: GradeWeight) -> Severity {
        grade.0
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub(crate) enum Answering {
    /// `refuse`: the event is refused.
    Refuse,
    /// `stay`: the machine stays in its state.
    Stay,
    /// `refuse, stay`: both answers stand.
    Both,
}

/// What a machine does with an event no transition takes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub struct Otherwise(pub(crate) Answering);

impl Otherwise {
    /// Whether it refuses an op no transition takes.
    #[must_use]
    pub const fn refuses(self) -> bool {
        match self.0 {
            Answering::Refuse | Answering::Both => true,
            Answering::Stay => false,
        }
    }

    /// Whether the machine stays where no transition takes a variant of
    /// its event enum.
    #[must_use]
    pub const fn stays(self) -> bool {
        match self.0 {
            Answering::Stay | Answering::Both => true,
            Answering::Refuse => false,
        }
    }
}

/// `otherwise` as it is written: each answer once, `refuse` first.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = OtherwiseShape)]
pub(crate) enum OtherwiseForm {
    #[arm(word(Kw::Refuse).before(comma().before(word(Kw::Stay)).opt()))]
    Refuse(Option<()>),
    #[arm(word(Kw::Stay))]
    Stay(()),
}

impl Build<Store, OtherwiseForm> for Otherwise {
    fn build(form: OtherwiseForm, _: Origin, _: &mut Store) -> Otherwise {
        Otherwise(match form {
            OtherwiseForm::Refuse(None) => Answering::Refuse,
            OtherwiseForm::Refuse(Some(())) => Answering::Both,
            OtherwiseForm::Stay(()) => Answering::Stay,
        })
    }

    fn pieces(&self, _: &Store) -> OtherwiseForm {
        match self.0 {
            Answering::Refuse => OtherwiseForm::Refuse(None),
            Answering::Both => OtherwiseForm::Refuse(Some(())),
            Answering::Stay => OtherwiseForm::Stay(()),
        }
    }
}

tokens! {
    /// `stream`: many of the type, one after another.
    #[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
    pub(crate) enum Stream {
        /// `stream`.
        Stream = Kw(Stream),
    }
}

/// A node with its export mark: `pub record job {}`.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub(crate) struct Marked<D> {
    /// `pub`, where the node is exported.
    pub(crate) vis: Option<Pub>,
    /// The node.
    #[declares]
    pub(crate) decl: D,
}

impl<D> Marked<D> {
    /// Whether the node is one its folder exports.
    #[must_use]
    pub(crate) fn exported(&self) -> bool {
        self.vis.is_some()
    }
}

// The parts: lines that say more of the node they stand under.

/// `via r { f = v }`: an attribute, a value of the record named.
pub type Attr = Construct<Path>;

/// `given word`: the checker gives the value or the meaning of the node, which fills the
/// role `word` names.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub(crate) struct Given {
    /// The role's word.
    pub(crate) word: Id<Name>,
}

pub(crate) mod lines {
    //! The line forms that hold one part each and need a type of their own.

    use fair_lang_base::{Diagnosed, Id};

    use crate::expression::Expr;
    use crate::store::Store;
    use crate::{Build, Walk};

    /// `...other[A]`: every op of another interface, at its type arguments.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
    #[build(store = Store)]
    pub(crate) struct Include(pub(crate) Id<Expr>);

    /// `...pool[T]`: every field of the record the type names.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
    #[build(store = Store)]
    pub(crate) struct Spread(pub(crate) Id<Expr>);
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = PartShape, on = PartLine)]
pub(crate) enum PartIs {
    /// `via`: an attribute.
    #[arm(attr())]
    Via(Attr),
    /// `given`: the checker gives the node's value or meaning.
    #[arm(given())]
    Given(Given),
}

/// A line that says more of the node it stands under.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct PartLine(pub(crate) PartIs);

// Types and values.

/// A field of a record or of a variant: `[pub] key: job_key = k via unique`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct FieldDecl {
    /// `pub`: the field is exported even on an `opaque` record.
    pub(crate) vis: Option<Pub>,
    /// The field's name.
    pub(crate) name: Id<Member>,
    /// Its type.
    pub(crate) ty: Id<Expr>,
    /// The value of a field a constructed value leaves out.
    pub(crate) default: Option<ValueExpr>,
    /// Its attributes.
    pub(crate) attrs: Vec<Attr>,
    /// The role it fills, where the checker gives its type.
    pub(crate) given: Option<Given>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = SlotShape, on = RecordSlot)]
pub(crate) enum SlotLine {
    /// A field.
    #[arm(field())]
    Field(FieldDecl),
    /// `...pool[T]`: every field of the record the type names, where
    /// it stands.
    #[arm(mark(Punct::Spread).before(ty()).is::<lines::Spread>())]
    Spread(lines::Spread),
}

/// One item between a record's braces.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct RecordSlot(pub(crate) SlotLine);

/// What stands between a record's braces.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct Slots {
    /// The fields and spreads, in order, each with its comments.
    pub(crate) slots: Vec<Noted<RecordSlot>>,
    /// `etc`: the record has more than the design states.
    pub(crate) etc: Option<Etc>,
}

impl Slots {
    /// The fields, in order, without the spreads.
    pub(crate) fn fields(&self) -> impl Iterator<Item = &FieldDecl> {
        self.slots.unnoted().filter_map(|slot| match &slot.0 {
            SlotLine::Field(field) => Some(field),
            SlotLine::Spread(_) => None,
        })
    }
}

/// `[opaque] record job[T] { … } where P`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct RecordHead {
    /// `opaque`: fields are private to the folder unless marked `pub`.
    pub(crate) opaque: Option<Opaque>,
    /// The record's name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// Its type parameters.
    pub(crate) params: Option<Many<TypeParamDecl>>,
    /// Its fields.
    pub(crate) slots: Slots,
    /// What holds of every value of it.
    pub(crate) invariant: Option<Id<Expr>>,
}

/// A record, the interfaces it provides and its parts.
pub type RecordDecl = Over<RecordHead, TypeChild>;

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = TypeChildShape, on = TypeChild)]
pub(crate) enum TypeLine {
    /// An interface the type provides.
    #[arm(Hole::<ProvidesRule>::new())]
    Provides(Id<ProvidesDecl>),
    /// An inherent op declared directly on the type.
    #[arm(Pub::any().opt().then(Hole::<MethodRule>::new()).is::<Marked<Id<MethodDecl>>>())]
    Method(Marked<Id<MethodDecl>>),
    /// A part.
    #[arm(part())]
    Part(PartLine),
}

/// A line under a record or a type.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct TypeChild(pub(crate) TypeLine);

/// `provides Store[K, text]`: an interface a type provides for its values.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct ProvidesHead {
    /// The interface, with its type arguments.
    pub(crate) of: Id<Expr>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = ProvidesChildShape, on = ProvidesChild)]
pub(crate) enum ProvidesLine {
    /// The definition of one op.
    #[arm(Hole::<AnswerRule>::new())]
    Answer(Id<AnswerDecl>),
    /// A part.
    #[arm(part())]
    Part(PartLine),
}

/// A line under a provision.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct ProvidesChild(pub(crate) ProvidesLine);

/// A provision, its definitions and its parts.
pub type ProvidesDecl = Over<ProvidesHead, ProvidesChild>;

/// `op Read`: the op a definition defines, named as its interface declares it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct AnswerHead {
    /// The op's name.
    pub(crate) op: Id<Name>,
}

/// What a definition of an op a step makes reads and writes:
/// `reads this do this.Paths(input)`, `writes items undo clear do log(input)`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct AnswerFrame {
    /// The places it reads and writes.
    pub(crate) places: Framed,
    /// The effect that undoes it.
    pub(crate) undo: Option<Path>,
    /// The calls it makes, in order.
    pub(crate) calls: Option<Many<DoCall>>,
}

/// What a frame names: what it reads and then what it writes where it
/// writes, or what it writes alone, so a frame names one at least.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = FramedShape)]
pub(crate) enum Framed {
    /// `reads PLACE, ...`, then `writes PLACE, ...` where it writes.
    #[arm(word(Kw::Reads)
        .before(path().sep(comma()))
        .then(word(Kw::Writes).before(path().sep(comma())).opt()))]
    Reads((Many<Path>, Option<Many<Path>>)),
    /// `writes PLACE, ...`.
    #[arm(word(Kw::Writes).before(path().sep(comma())))]
    Writes(Many<Path>),
}

impl AnswerFrame {
    /// The places it reads, where it names any.
    #[must_use]
    pub(crate) fn reads(&self) -> Option<&Many<Path>> {
        match &self.places {
            Framed::Reads((reads, _)) => Some(reads),
            Framed::Writes(_) => None,
        }
    }

    /// The places it writes, where it names any.
    #[must_use]
    pub(crate) fn writes(&self) -> Option<&Many<Path>> {
        match &self.places {
            Framed::Reads((_, writes)) => writes.as_ref(),
            Framed::Writes(writes) => Some(writes),
        }
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = AnswerBoundShape, on = AnswerBound)]
pub(crate) enum Answered {
    /// `=`: its value, an expression or a hole.
    #[arm(mark(Punct::Eq).before(Hole::<ValueRule>::new()))]
    Is(ValueExpr),
    /// The frame of a definition of an op a step makes.
    #[arm(Hole::<FrameRule>::new())]
    Frame(AnswerFrame),
}

/// What a definition is given on its line.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct AnswerBound(pub(crate) Answered);

/// A provider's definition of an op: its line with what it is given, or
/// with its case lines over `input`, and then its rules and parts.
pub type AnswerDecl = ForkOver<AnswerHead, Option<AnswerBound>, Case, BodyLine>;

/// One parameter of an inherent op: `self` (untyped receiver) or `name: TYPE`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct MethodParam {
    /// The parameter's name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// Its type (`None` only for the implicit `self` receiver parameter).
    pub(crate) ty: Option<Id<Expr>>,
}

/// What an inherent op takes and gives: `op merged(self, other: Ties) → Ties`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct MethodHead {
    /// The op's name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// Its own type parameters, where written.
    pub(crate) types: Option<Many<TypeParamDecl>>,
    /// Its parameters, inside `(...)`. Empty: it takes nothing.
    pub(crate) params: Vec<MethodParam>,
    /// What it gives, where written.
    pub(crate) result: Option<Id<Expr>>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = MethodBoundShape, on = MethodBound)]
pub(crate) enum MethodBoundIs {
    /// `=`: its value, an expression or a hole.
    #[arm(mark(Punct::Eq).before(Hole::<ValueRule>::new()))]
    Is(ValueExpr),
    /// `∈`: some member the code chooses (`∈ TYPE where PRED`).
    #[arm(mark(Punct::In).before(free()))]
    Free(FreeDecl),
    /// A stateful frame (`reads ... writes ... [undo ...] [do ...]`).
    #[arm(Hole::<FrameRule>::new())]
    Frame(AnswerFrame),
}

/// What an inherent op is bound to on its line.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct MethodBound(pub(crate) MethodBoundIs);

/// An inherent op declared directly inside a record, enum, or type: its
/// signature with what it is bound to on its line, or with its case lines,
/// and then its rules and parts.
pub type MethodDecl = ForkOver<MethodHead, Option<MethodBound>, Case, BodyLine>;

/// One variant of an enum, or one an op's result writes.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct VariantDecl {
    /// The variant's name.
    pub(crate) name: Id<Name>,
    /// What stands between its braces: fields and spreads, each with its comments.
    pub(crate) fields: Option<Slots>,
    /// Its attributes.
    pub(crate) attrs: Vec<Attr>,
}

/// `enum state[T] =`, before its variants.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct EnumHead {
    /// The enum's name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// Its type parameters.
    pub(crate) params: Option<Many<TypeParamDecl>>,
}

/// `subset ended = done | failed`: a named set of an enum's variants.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct SubsetHead {
    /// The subset's name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// The variants and subsets it holds.
    pub(crate) of: Many<Id<Name>>,
}

/// A subset and its parts.
pub type SubsetDecl = Over<SubsetHead, PartLine>;

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = EnumChildShape, on = EnumChild)]
pub(crate) enum EnumLine {
    /// A subset of its variants.
    #[arm(Hole::<SubsetRule>::new())]
    Subset(Id<SubsetDecl>),
    /// An interface the enum provides.
    #[arm(Hole::<ProvidesRule>::new())]
    Provides(Id<ProvidesDecl>),
    /// An inherent op declared directly on the enum.
    #[arm(Pub::any().opt().then(Hole::<MethodRule>::new()).is::<Marked<Id<MethodDecl>>>())]
    Method(Marked<Id<MethodDecl>>),
    /// A part.
    #[arm(part())]
    Part(PartLine),
}

/// A line under an enum.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct EnumChild(pub(crate) EnumLine);

/// An enum, its variants, its subsets and its parts. The variants are one
/// list, each with the comments of its line. A file writes them on the
/// enum's line, `enum state = a | b { f: T }`, or each on a line under it
/// after its `|`, and which of the two is the printer's to choose.
pub type EnumDecl = ListOver<EnumHead, VariantDecl, EnumChild>;

impl EnumDecl {
    /// The variants in order. A variant's line that did not read is not
    /// one of them.
    pub(crate) fn variants(&self) -> impl Iterator<Item = &VariantDecl> + '_ {
        self.head.lines().filter_map(|line| line.is().ok())
    }
}

/// `[T] = list[T]`: what an alias names, over its type parameters.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct AliasOf {
    /// Its type parameters.
    pub(crate) params: Option<Many<TypeParamDecl>>,
    /// The type it names.
    pub(crate) ty: Id<Expr>,
}

/// `type percent = int where self ∈ 0 .. 100`, an alias, or `type
/// uuid`, an opaque type: a type of its own whose values only
/// functions make.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct AliasHead {
    /// The type's name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// What it names, none where it is opaque.
    pub(crate) of: Option<AliasOf>,
}

/// A type alias or an opaque type, the interfaces it provides, and its parts.
pub type AliasDecl = Over<AliasHead, TypeChild>;

/// `unit usd = 100minor_usd`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct UnitHead {
    /// The unit's name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// How many of another unit one of it is.
    pub(crate) of: Option<Quantity>,
}

/// A unit and its parts.
pub type UnitDecl = Over<UnitHead, PartLine>;

/// A set the code chooses a member of, refined: `usd where self > 0`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub(crate) struct FreeSet {
    /// The set or the type.
    pub(crate) set: Id<Expr>,
    /// What holds of the member chosen.
    pub(crate) refine: Option<Id<Expr>>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = FreeShape, on = FreeDecl)]
pub(crate) enum Free {
    /// The least or the greatest by keys, whose ties are free.
    #[arm(Extreme::any().then(ranged()).then(key().some()).is::<ExtremeBy>())]
    Keyed(ExtremeBy),
    /// Any member of a set or value of a type.
    #[arm(range()
        .then(word(Kw::Where).before(expr()).opt())
        .is::<FreeSet>())]
    In(FreeSet),
}

/// What stands after `∈` in a declaration: the values the code may
/// choose among.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub(crate) struct FreeDecl(pub(crate) Free);

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = BoundShape, on = BoundTo)]
pub(crate) enum BoundExpr {
    /// `=`: its value, an expression or a hole.
    #[arm(mark(Punct::Eq).before(Hole::<ValueRule>::new()))]
    Is(ValueExpr),
    /// `∈`: some member the code chooses.
    #[arm(mark(Punct::In).before(free()))]
    Free(FreeDecl),
}

/// What a const or a function is bound to on its line.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct BoundTo(pub(crate) BoundExpr);

/// `const most: int = 3`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct ConstHead {
    /// The const's name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// Its type.
    pub(crate) ty: Id<Expr>,
    /// Its value.
    pub(crate) is: BoundTo,
}

/// A const and its parts.
pub type ConstDecl = Over<ConstHead, PartLine>;

/// A name with its type: a var, `fleet: server_state`, or a
/// parameter, `j: job`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct TypedName {
    /// The name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// Its type.
    pub(crate) ty: Id<Expr>,
}

/// A type parameter, with the type it stands for where nothing gives
/// one: `K = T`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct TypeParamDecl {
    /// The name.
    pub(crate) name: Id<Name>,
    /// The type it takes where no argument gives it one.
    pub(crate) default: Option<Id<Expr>>,
}

/// `var fleet: server_state`.
pub(crate) type VarHead = TypedName;

/// A var and its parts.
pub type VarDecl = Over<VarHead, PartLine>;

// Functions and effects.

/// A parameter: `j: job`.
pub(crate) type Param = TypedName;

/// What a function or an effect takes and gives: `first[T](l: list[T]) → T?`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct Signature {
    /// The name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// The type parameters.
    pub(crate) types: Option<Many<TypeParamDecl>>,
    /// The parameters. One with none is written with no parentheses.
    pub(crate) params: Option<Many<Param>>,
    /// The type of what it gives.
    pub(crate) result: Option<Id<Expr>>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = StatedShape, on = BodyLine)]
pub(crate) enum Stated {
    /// A rule over its parameters and what it gives.
    #[arm(Hole::<RuleRule>::new())]
    Rule(Id<RuleDecl>),
    /// A part.
    #[arm(part())]
    Part(PartLine),
}

/// A line under a function or an effect.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct BodyLine(pub(crate) Stated);

/// A function: its signature with what it is bound to on its line, or with
/// its case lines, and then its rules and parts.
pub type FnDecl = ForkOver<Signature, Option<BoundTo>, Case, BodyLine>;

/// A node named with the arguments it is given: `start_session(j)`,
/// `Node.Start`, `package(lite)`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct Invoke {
    /// The effect, the op or the selector.
    pub(crate) of: Path,
    /// The arguments, none where the line writes no parentheses, and empty
    /// where it writes them with nothing between, as `package()` does.
    pub(crate) args: Option<Vec<Id<Expr>>>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = CallShape, on = DoCall)]
pub(crate) enum Step {
    /// `unwind`: the undo of each effect taken since the initial
    /// state, newest first.
    #[arm(word(Kw::Unwind))]
    Unwind,
    /// An effect or an op, with its arguments.
    #[arm(invoke())]
    Call(Invoke),
}

/// One step of a `do` list.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct DoCall(pub(crate) Step);

/// `effect start(j: job) reads a writes b undo end do c, d`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct EffectHead {
    /// What it takes and gives.
    #[declares]
    pub(crate) sig: Signature,
    /// The places it reads.
    pub(crate) reads: Option<Many<Path>>,
    /// The places it writes.
    pub(crate) writes: Option<Many<Path>>,
    /// The effect that undoes it.
    pub(crate) undo: Option<Path>,
    /// The calls it makes, in order.
    pub(crate) calls: Option<Many<DoCall>>,
}

/// An effect, its rules and its parts.
pub type EffectDecl = Over<EffectHead, BodyLine>;

// Machines.

/// `for j ∈ fleet.jobs`: one instance runs for each member.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct ForEach {
    /// The name of the instance's member.
    pub(crate) name: Id<Name>,
    /// The collection.
    pub(crate) of: Path,
}

/// A machine's own line.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct MachineHead {
    /// The machine's name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// The component it belongs to, where it does not stand under one.
    pub(crate) owner: Option<Path>,
    /// The state field it runs over.
    pub(crate) over: Path,
    /// The type of its events, where it takes any.
    pub(crate) on: Option<Id<Expr>>,
    /// The first state.
    pub(crate) initial: Id<Name>,
    /// The states no transition leaves.
    pub(crate) terminal: Option<Many<Id<Name>>>,
    /// What it does with an event no transition takes.
    pub(crate) otherwise: Option<Otherwise>,
    /// The collection it runs an instance for each member of.
    pub(crate) each: Option<ForEach>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = GoalShape, on = GoesTo)]
pub(crate) enum Goal {
    /// A state, a subset or a const of the state enum.
    #[arm(path())]
    State(Path),
    /// `exit`: the instance stops existing.
    #[arm(word(Kw::Exit))]
    Exit,
    /// `stay`: the state it is in.
    #[arm(word(Kw::Stay))]
    Stay,
    /// `refuse`: the event is refused.
    #[arm(word(Kw::Refuse))]
    Refuse,
}

/// Where a transition goes.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct GoesTo(pub(crate) Goal);

/// `→ running do start(j) gives ok`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct Target {
    /// Where it goes.
    pub(crate) to: GoesTo,
    /// The calls it makes, in order.
    pub(crate) calls: Option<Many<DoCall>>,
    /// What it answers when serving an op.
    pub(crate) gives: Option<Id<Expr>>,
}

/// A transition's own line up to its target: `queued on tick when ready`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct TransitionHead {
    /// The states it leaves.
    pub(crate) from: Many<Path>,
    /// The events that take it.
    pub(crate) on: Many<Id<Pat>>,
    /// The condition it is taken under.
    pub(crate) when: Option<Id<Expr>>,
}

/// The condition of one case of a transition.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = GuardShape)]
pub(crate) enum CaseGuard {
    /// `else`: no case before this one took the event.
    #[arm(word(Kw::Else))]
    Else(()),
    /// `or`: an independent nondeterministic outcome of the transition.
    #[arm(word(Kw::Or))]
    Or(()),
    /// A condition.
    #[arm(Hole::<ImplRule>::new())]
    When(Id<Expr>),
}

impl CaseGuard {
    /// The condition, where the case states one.
    pub(crate) const fn when(&self) -> Option<Id<Expr>> {
        match self {
            CaseGuard::When(when) => Some(*when),
            CaseGuard::Else(()) | CaseGuard::Or(()) => None,
        }
    }

    /// Whether the case is a nondeterministic `| or` branch.
    pub(crate) const fn is_or(&self) -> bool {
        matches!(self, CaseGuard::Or(()))
    }
}

/// One case of a transition: `| can_start → running`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct Branch {
    /// Its condition.
    pub(crate) guard: CaseGuard,
    /// Where it goes.
    pub(crate) target: Target,
}

/// A transition: its line with its target, or with its case lines, each
/// with its parts, and then its own parts.
pub type Transition = ForkOver<TransitionHead, Target, Over<Branch, PartLine>, PartLine>;

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = MachineChildShape, on = MachineChild)]
pub(crate) enum MachineLine {
    /// A transition.
    #[arm(Hole::<TransitionRule>::new())]
    Transition(Id<Transition>),
    /// A rule read in the machine's scope.
    #[arm(Hole::<RuleRule>::new())]
    Rule(Id<RuleDecl>),
    /// A part.
    #[arm(part())]
    Part(PartLine),
}

/// A line under a machine.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct MachineChild(pub(crate) MachineLine);

/// A machine, its transitions, its rules and its parts.
pub type MachineDecl = Over<MachineHead, MachineChild>;

// Rules.

/// `rule r for m must by check when O then P`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct RuleHead {
    /// The rule's name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// The machine whose scope it reads in, where it stands under none.
    pub(crate) of: Option<Path>,
    /// How strongly it binds.
    pub(crate) grade: Grade,
    /// How it is shown to hold.
    pub(crate) by: Option<Id<Name>>,
    /// Its occasion.
    pub(crate) when: Option<Id<Expr>>,
    /// What it states.
    pub(crate) then: Id<Expr>,
}

/// A rule and its parts.
pub type RuleDecl = Over<RuleHead, PartLine>;

// Interfaces, components and flows.

/// What follows a leading name inside an op's parameter list: either
/// `: [stream] TYPE` for a named parameter, or the non-empty rest of a type
/// expression for an unnamed single parameter.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = OpAfterNameShape)]
pub(crate) enum OpAfterName {
    #[arm(mark(Punct::Colon).before(Stream::any().opt().then(ty())))]
    Named((Option<Stream>, Id<Expr>)),
    #[arm(Hole::<TypeTailRule>::new())]
    Type(TypeTailSome),
}

/// One parameter of an op as it is written: `stream TYPE`, `name: [stream] TYPE`,
/// or an unnamed `TYPE`.
#[derive(Clone, Choice, Walk)]
#[choice(store = Store, shape = OpInputShape)]
pub(crate) enum OpInputParts {
    #[arm(Stream::any().then(ty()))]
    Stream((Stream, Id<Expr>)),
    #[arm(Ident.then(OpAfterNameShape.opt()))]
    NamedOrType((Id<Name>, Option<OpAfterName>)),
    #[arm(NonNameTypePrimShape.then(Hole::<TypeTailRule>::new().opt()))]
    OtherType((NonNameTypePrim, Option<TypeTailSome>)),
}

/// What an op takes: `claim: Claim`, `claim: stream Claim`, `Claim`, or `stream Claim`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct OpInput {
    /// The parameter's name, where written.
    pub(crate) name: Option<Id<Name>>,
    /// `stream`: it takes many, one after another.
    pub(crate) stream: Option<Stream>,
    /// The type it takes.
    pub(crate) ty: Id<Expr>,
}

impl Build<Store, OpInputParts> for OpInput {
    fn build(parts: OpInputParts, at: Origin, store: &mut Store) -> OpInput {
        match parts {
            OpInputParts::Stream((stream, ty)) => OpInput {
                name: None,
                stream: Some(stream),
                ty,
            },
            OpInputParts::NamedOrType((name, Some(OpAfterName::Named((stream, ty))))) => OpInput {
                name: Some(name),
                stream,
                ty,
            },
            OpInputParts::NamedOrType((name, tail)) => {
                let tail = match tail {
                    Some(OpAfterName::Type(some)) => some.into_tail(),
                    Some(OpAfterName::Named(_)) | None => ((Vec::new(), Vec::new()), Vec::new()),
                };
                OpInput {
                    name: None,
                    stream: None,
                    ty: finish_type(TypePrim::Name(name), tail, at, store),
                }
            }
            OpInputParts::OtherType((head, tail)) => {
                let tail = tail.map_or_else(
                    || ((Vec::new(), Vec::new()), Vec::new()),
                    TypeTailSome::into_tail,
                );
                OpInput {
                    name: None,
                    stream: None,
                    ty: finish_type(head.into_prim(), tail, at, store),
                }
            }
        }
    }

    fn pieces(&self, store: &Store) -> OpInputParts {
        if let Some(name) = self.name {
            return OpInputParts::NamedOrType((
                name,
                Some(OpAfterName::Named((self.stream, self.ty))),
            ));
        }
        if let Some(stream) = self.stream {
            return OpInputParts::Stream((stream, self.ty));
        }
        let (head, tail) = peel_type(self.ty, store);
        let tail = TypeTailSome::from_tail(tail);
        match head {
            TypePrim::Name(name) => OpInputParts::NamedOrType((name, tail.map(OpAfterName::Type))),
            TypePrim::None(()) => OpInputParts::OtherType((NonNameTypePrim::None(()), tail)),
            TypePrim::Paren(paren) => {
                OpInputParts::OtherType((NonNameTypePrim::Paren(paren), tail))
            }
        }
    }
}

/// A type an op gives, with the variants its result writes beside it:
/// `page | refused { code: fault }`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub(crate) struct OpTyped {
    /// The type.
    pub(crate) ty: Id<Expr>,
    /// The variants the result writes beside it.
    pub(crate) variants: Vec<VariantDecl>,
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = OpGivesShape, on = OpGives)]
pub(crate) enum Gives {
    /// A type, and the variants written beside it.
    #[arm(ty().then(mark(Punct::Bar).before(variant()).rep()).is::<OpTyped>())]
    Typed(OpTyped),
    /// Variants alone, each after its bar: `| stopped | refused`.
    #[arm(mark(Punct::Bar).before(variant()).some())]
    Variants(Many<VariantDecl>),
}

/// What an op gives. There is always something: an op that gives
/// nothing has no result.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct OpGives(pub(crate) Gives);

/// What an op gives: `→ stream page | refused { code: fault }`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct OpResult {
    /// `stream`: it gives many, one after another.
    pub(crate) stream: Option<Stream>,
    /// The type or the variants it gives.
    pub(crate) gives: OpGives,
}

/// `op Submit(request) → response | refused { code: fault }`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct OpHead {
    /// The op's name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// What it takes. Empty: it takes nothing.
    pub(crate) inputs: Vec<OpInput>,
    /// What it gives. With none, it gives nothing and has no arrow.
    pub(crate) result: Option<OpResult>,
    /// `reads this`: the value that answers, which a step reads.
    pub(crate) reads: Option<Path>,
    /// What of the value that answers, or of its inputs, it changes.
    pub(crate) writes: Option<Many<Path>>,
}

/// An op and its parts.
pub type OpDecl = Over<OpHead, PartLine>;

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = InterfaceChildShape, on = InterfaceChild)]
pub(crate) enum InterfaceLine {
    /// An op.
    #[arm(Hole::<OpRule>::new())]
    Op(Id<OpDecl>),
    /// `...other[A]`: every op of another interface, at its type arguments.
    #[arm(mark(Punct::Spread).before(Hole::<TypeArmRule>::new()).is::<lines::Include>())]
    Include(lines::Include),
    /// A part.
    #[arm(part())]
    Part(PartLine),
}

/// A line under an interface.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct InterfaceChild(pub(crate) InterfaceLine);

/// An interface, its ops and its parts.
pub type InterfaceDecl = Over<InterfaceHead, InterfaceChild>;

/// `interface Jobs`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct InterfaceHead {
    /// The interface's name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// Its type parameters.
    pub(crate) params: Option<Many<TypeParamDecl>>,
}

/// A node a component owns.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct Owned(pub(crate) Owns);

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = OwnedShape, on = Owned)]
pub(crate) enum Owns {
    /// A var.
    #[arm(Hole::<VarRule>::new())]
    Var(Id<VarDecl>),
    /// A machine.
    #[arm(Hole::<MachineRule>::new())]
    Machine(Id<MachineDecl>),
    /// A rule read in the component's scope.
    #[arm(Hole::<RuleRule>::new())]
    Rule(Id<RuleDecl>),
    /// A function read in the component's scope.
    #[arm(Hole::<FnRule>::new())]
    Fn(Id<FnDecl>),
    /// An effect read in the component's scope.
    #[arm(Hole::<EffectRule>::new())]
    Effect(Id<EffectDecl>),
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = ComponentChildShape, on = ComponentChild)]
pub(crate) enum ComponentLine {
    /// A node it owns.
    #[arm(Pub::any().opt().then(OwnedShape).is::<Marked<Owned>>())]
    Owned(Marked<Owned>),
    /// A part.
    #[arm(part())]
    Part(PartLine),
}

/// A line under a component.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct ComponentChild(pub(crate) ComponentLine);

/// `component server`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct ComponentHead {
    /// The component's name.
    #[declares]
    pub(crate) name: Id<Name>,
}

/// A component, the nodes it owns and its parts.
pub type ComponentDecl = Over<ComponentHead, ComponentChild>;

/// What a flow carries: `{ Jobs.Submit, tick, etc }`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub(crate) struct FlowCarries {
    /// The ops and events.
    pub(crate) items: Vec<Path>,
    /// `etc`: it carries more than the design states.
    pub(crate) etc: Option<Etc>,
}

/// `flow conductor → server { Jobs.Submit }`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct FlowHead {
    /// The component that calls or sends.
    pub(crate) from: Path,
    /// The component that serves or receives.
    pub(crate) to: Path,
    /// What it carries.
    pub(crate) carries: FlowCarries,
}

/// A flow and its parts.
pub type FlowDecl = Over<FlowHead, PartLine>;

// Sections, imports and values.

/// `section lifecycle`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, NamedForm, Walk)]
#[build(store = Store)]
pub struct SectionHead {
    /// The section's name.
    #[declares]
    pub(crate) name: Id<Name>,
}

/// A section's own line and its parts. Its members are the lines after it
/// up to the next section, which [`File::sections`](crate::File::sections)
/// gives.
pub type SectionDecl = Over<SectionHead, PartLine>;

/// `use jobs { job, job_state }`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Build, Walk)]
#[build(store = Store)]
pub struct UseDecl {
    /// The folder or module.
    pub(crate) path: Path,
    /// The names of it the file writes bare. With none, the file
    /// writes its names after the path's last part.
    pub(crate) names: Option<Many<Id<Name>>>,
}

impl UseDecl {
    /// Whether the file writes `name` bare by this import, its names read
    /// in `store`: the one answer the draft's import, unuse and put read.
    pub(crate) fn brings(&self, store: &Store, name: &Name) -> bool {
        (self.names.iter().flat_map(Many::iter)).any(|id| store.get(*id) == name)
    }
}

/// A declared value of a record, written as the record, the value's
/// name and its fields: `file state { path = "state.json" }`.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, NamedForm, Walk)]
pub struct ValueHead {
    /// The value's name.
    #[declares]
    pub(crate) name: Id<Name>,
    /// The record and the fields given.
    pub(crate) value: Construct<Path>,
}

/// The name stands between the record and its items.
impl Build<Store, ((Path, Id<Name>), Vec<Noted<Item>>)> for ValueHead {
    fn build(
        ((head, name), items): ((Path, Id<Name>), Vec<Noted<Item>>),
        _: Origin,
        _: &mut Store,
    ) -> Self {
        ValueHead {
            name,
            value: Construct { head, items },
        }
    }

    fn pieces(&self, _: &Store) -> ((Path, Id<Name>), Vec<Noted<Item>>) {
        (
            (self.value.head.clone(), self.name),
            self.value.items.clone(),
        )
    }
}

/// A declared value and its parts.
pub type ValueDecl = Over<ValueHead, PartLine>;

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = DeclShape, on = Decl)]
pub(crate) enum DeclIs {
    /// A section.
    #[arm(Hole::<SectionRule>::new())]
    Section(Id<SectionDecl>),
    /// A record.
    #[arm(Hole::<RecordRule>::new())]
    Record(Id<RecordDecl>),
    /// An enum.
    #[arm(Hole::<EnumRule>::new())]
    Enum(Id<EnumDecl>),
    /// A type alias.
    #[arm(Hole::<AliasRule>::new())]
    Alias(Id<AliasDecl>),
    /// A unit.
    #[arm(Hole::<UnitRule>::new())]
    Unit(Id<UnitDecl>),
    /// A const.
    #[arm(Hole::<ConstRule>::new())]
    Const(Id<ConstDecl>),
    /// A var.
    #[arm(Hole::<VarRule>::new())]
    Var(Id<VarDecl>),
    /// A function.
    #[arm(Hole::<FnRule>::new())]
    Fn(Id<FnDecl>),
    /// An effect.
    #[arm(Hole::<EffectRule>::new())]
    Effect(Id<EffectDecl>),
    /// A machine.
    #[arm(Hole::<MachineRule>::new())]
    Machine(Id<MachineDecl>),
    /// A rule.
    #[arm(Hole::<RuleRule>::new())]
    Rule(Id<RuleDecl>),
    /// An interface.
    #[arm(Hole::<InterfaceRule>::new())]
    Interface(Id<InterfaceDecl>),
    /// A component.
    #[arm(Hole::<ComponentRule>::new())]
    Component(Id<ComponentDecl>),
    /// A declared value of a record.
    #[arm(Hole::<ValueLineRule>::new())]
    Value(Id<ValueDecl>),
}

/// A node a file or a section holds, which a folder may export.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct Decl(pub(crate) DeclIs);

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Choice, Walk)]
#[choice(store = Store, shape = TopShape, on = Top)]
pub(crate) enum TopLine {
    /// An import.
    #[arm(Hole::<UseRule>::new())]
    Use(Id<UseDecl>),
    /// A part of the file's folder.
    #[arm(part())]
    Part(PartLine),
    /// A flow.
    #[arm(Hole::<FlowRule>::new())]
    Flow(Id<FlowDecl>),
    /// A node, with its export mark.
    #[arm(Pub::any().opt().then(DeclShape).is::<Marked<Decl>>())]
    Decl(Marked<Decl>),
}

/// A line of a file that stands under no other.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Walk)]
pub struct Top(pub(crate) TopLine);

// The pieces the forms share.

fn ty() -> Hole<TypeRule> {
    Hole::new()
}

fn invoke() -> Hole<InvokeRule> {
    Hole::new()
}

/// A name and its type, where `name` reads the name: the one spelling of
/// `NAME ":" TYPE`.
fn typed<N: ShapeRead<Store, Out = Id<Name>> + Write<Store>>(
    name: N,
) -> impl ShapeRead<Store, Out = (Id<Name>, Id<Expr>)> + Write<Store> {
    name.skip(mark(Punct::Colon)).then(ty())
}

pub(crate) fn part() -> Hole<PartRule> {
    Hole::new()
}

fn attr() -> Hole<AttrRule> {
    Hole::new()
}

fn given() -> Hole<GivenRule> {
    Hole::new()
}

fn field() -> Hole<FieldRule> {
    Hole::new()
}

fn free() -> Hole<FreeRule> {
    Hole::new()
}

fn variant() -> Hole<VariantRule> {
    Hole::new()
}

fn calls() -> Hole<DoRule> {
    Hole::new()
}

fn type_params() -> Hole<TypeParamsRule> {
    Hole::new()
}

rule! {
    /// A line that says more of the node it stands under.
    pub(crate) PartRule in Store = "part": PartLine => PartShape
}

rule! {
    /// An attribute.
    pub(crate) AttrRule in Store = "attr": Attr => word(Kw::Via)
        .before(path())
        .then(items().opt().is::<Vec<Noted<Item>>>())
        .is::<Attr>()
}

rule! {
    /// What the checker gives of a node, by the word of the role it fills.
    pub(crate) GivenRule in Store = "given": Given => word(Kw::Given)
        .before(Ident)
        .is::<Given>()
}

rule! {
    /// A field of a record or a variant.
    pub(crate) FieldRule in Store = "FIELD": FieldDecl => Pub::any()
        .opt()
        .then(member())
        .skip(mark(Punct::Colon))
        .then(ty())
        .then(mark(Punct::Eq).before(Hole::<ValueRule>::new()).opt())
        .then(attr().rep())
        .then(given().opt())
        .is::<FieldDecl>()
}

rule! {
    /// One item between a record's braces.
    pub(crate) SlotRule in Store = "SLOT": RecordSlot => SlotShape
}

rule! {
    /// A parameter of a function or an effect.
    pub(crate) ParamRule in Store = "PARAM": Param => typed(Ident).is::<Param>()
}

rule! {
    /// The type parameters of a declaration.
    pub(crate) TypeParamsRule in Store = "TPARAMS": Many<TypeParamDecl> => Ident
        .then(mark(Punct::Eq).before(ty()).opt())
        .is::<TypeParamDecl>()
        .sep(comma())
        .bracketed()
}

rule! {
    /// A variant of an enum or of an op's result.
    pub(crate) VariantRule in Store = "VARIANT": VariantDecl => Ident
        .then(
            Hole::<SlotRule>::new()
                .noted()
                .sep_end(comma(), Etc::any())
                .is::<Slots>()
                .braced()
                .opt(),
        )
        .then(attr().rep())
        .is::<VariantDecl>()
}

rule! {
    /// What stands after `∈` in a declaration.
    pub(crate) FreeRule in Store = "FREE": FreeDecl => FreeShape
}

rule! {
    /// What a function or an effect takes and gives.
    pub(crate) SignatureRule in Store = "SIG": Signature => Declares
        .then(type_params().opt())
        .then(Hole::<ParamRule>::new().sep(comma()).parened().opt())
        .then(mark(Punct::Arrow).before(ty()).opt())
        .is::<Signature>()
}

rule! {
    /// A node named with the arguments it is given.
    pub(crate) InvokeRule in Store = "CALL": Invoke => path()
        .then(expr().sep0(comma()).parened().opt())
        .is::<Invoke>()
}

rule! {
    /// The calls a step makes, in order.
    pub(crate) DoRule in Store = "DO": Many<DoCall> => word(Kw::Do).before(CallShape.sep(comma()))
}

rule! {
    /// Where a transition goes, the calls it makes, and what it answers.
    pub(crate) TargetRule in Store = "TARGET": Target => mark(Punct::Arrow)
        .before(GoalShape)
        .then(calls().opt())
        .then(word(Kw::Gives).before(Hole::<ImplRule>::new()).opt())
        .is::<Target>()
}

pub(crate) fn record_head_shape() -> impl ShapeRead<Store, Out = RecordHead> + Write<Store> {
    Opaque::any()
        .opt()
        .then(word(Kw::Record).before(Declares))
        .then(type_params().opt())
        .then(
            Hole::<SlotRule>::new()
                .noted()
                .sep_end(comma(), Etc::any())
                .is::<Slots>()
                .braced(),
        )
        .then(word(Kw::Where).before(expr()).opt())
        .is::<RecordHead>()
}

pub(crate) fn enum_decl_shape() -> impl ShapeRead<Store, Out = EnumDecl> + Write<Store> {
    word(Kw::Enum)
        .before(Declares)
        .then(type_params().opt())
        .skip(mark(Punct::Eq))
        .is::<EnumHead>()
        .listed(variant(), mark(Punct::Bar), EnumChildShape)
}

pub(crate) fn alias_head_shape() -> impl ShapeRead<Store, Out = AliasHead> + Write<Store> {
    word(Kw::Type)
        .before(Declares)
        .then(
            type_params()
                .opt()
                .skip(mark(Punct::Eq))
                .then(Hole::<TypeWhereRule>::new())
                .is::<AliasOf>()
                .opt(),
        )
        .is::<AliasHead>()
}

pub(crate) fn fn_head_shape() -> impl ShapeRead<Store, Out = Signature> + Write<Store> {
    word(Kw::Fn).before(Hole::<SignatureRule>::new())
}

pub(crate) fn effect_head_shape() -> impl ShapeRead<Store, Out = EffectHead> + Write<Store> {
    word(Kw::Effect)
        .before(Hole::<SignatureRule>::new())
        .then(word(Kw::Reads).before(path().sep(comma())).opt())
        .then(word(Kw::Writes).before(path().sep(comma())).opt())
        .then(word(Kw::Undo).before(path()).opt())
        .then(calls().opt())
        .is::<EffectHead>()
}

pub(crate) fn provides_head_shape() -> impl ShapeRead<Store, Out = ProvidesHead> + Write<Store> {
    word(Kw::Provides)
        .before(Hole::<TypeArmRule>::new())
        .is::<ProvidesHead>()
}

pub(crate) fn method_head_shape() -> impl ShapeRead<Store, Out = MethodHead> + Write<Store> {
    word(Kw::Op)
        .before(Declares)
        .then(type_params().opt())
        .then(Hole::<MethodParamRule>::new().sep0(comma()).parened())
        .then(mark(Punct::Arrow).before(ty()).opt())
        .is::<MethodHead>()
}

rule! {
    /// A record.
    pub(crate) RecordRule in Store = "record": Id<RecordDecl> => record_head_shape()
        .over(TypeChildShape)
        .kept()
}

rule! {
    /// An enum.
    pub(crate) EnumRule in Store = "enum": Id<EnumDecl> => enum_decl_shape().kept()
}

rule! {
    /// A subset of an enum's variants.
    pub(crate) SubsetRule in Store = "subset": Id<SubsetDecl> => word(Kw::Subset)
        .before(Declares)
        .skip(mark(Punct::Eq))
        .then(Ident.sep(mark(Punct::Bar)))
        .is::<SubsetHead>()
        .over(part())
        .kept()
}

rule! {
    /// A type alias or an opaque type.
    pub(crate) AliasRule in Store = "type": Id<AliasDecl> => alias_head_shape()
        .over(TypeChildShape)
        .kept()
}

rule! {
    /// A unit.
    pub(crate) UnitRule in Store = "unit": Id<UnitDecl> => word(Kw::Unit)
        .before(Declares)
        .then(mark(Punct::Eq).before(Terminal(QuantityLex)).opt())
        .is::<UnitHead>()
        .over(part())
        .kept()
}

rule! {
    /// A const.
    pub(crate) ConstRule in Store = "const": Id<ConstDecl> => word(Kw::Const)
        .before(typed(Declares))
        .then(BoundShape)
        .is::<ConstHead>()
        .over(part())
        .kept()
}

rule! {
    /// A var.
    pub(crate) VarRule in Store = "var": Id<VarDecl> => word(Kw::Var)
        .before(typed(Declares))
        .is::<VarHead>()
        .over(part())
        .kept()
}

rule! {
    /// A function.
    pub(crate) FnRule in Store = "fn": Id<FnDecl> => fn_head_shape()
        .fork(BoundShape.opt(), Hole::<CaseRule>::new(), StatedShape)
        .kept()
}

rule! {
    /// An effect.
    pub(crate) EffectRule in Store = "effect": Id<EffectDecl> => effect_head_shape()
        .over(StatedShape)
        .kept()
}

rule! {
    /// A machine.
    pub(crate) MachineRule in Store = "machine": Id<MachineDecl> => word(Kw::Machine)
        .before(Declares)
        .then(word(Kw::Of).before(path()).opt())
        .then(word(Kw::Over).before(path()))
        .then(word(Kw::On).before(ty()).opt())
        .then(word(Kw::Initial).before(Ident))
        .then(word(Kw::Terminal).before(Ident.sep(comma())).opt())
        .then(word(Kw::Otherwise).before(OtherwiseShape.is::<Otherwise>()).opt())
        .then(
            word(Kw::For)
                .before(Ident.skip(mark(Punct::In)).then(path()).is::<ForEach>())
                .opt(),
        )
        .is::<MachineHead>()
        .over(MachineChildShape)
        .kept()
}

rule! {
    /// A transition of a machine.
    pub(crate) TransitionRule in Store = "trans": Id<Transition> => path()
        .sep(comma())
        .then(word(Kw::On).before(Hole::<PatRule>::new().sep(comma())))
        .then(word(Kw::When).before(Hole::<ImplRule>::new()).opt())
        .is::<TransitionHead>()
        .fork(Hole::<TargetRule>::new(), Hole::<BranchRule>::new(), part())
        .kept()
}

rule! {
    /// One case of a transition.
    pub(crate) BranchRule in Store = "tcase": Over<Branch, PartLine> => mark(Punct::Bar)
        .before(GuardShape)
        .then(Hole::<TargetRule>::new())
        .is::<Branch>()
        .over(part())
}

impl crate::handle::Node<'_, Transition> {
    /// The transition (or its `case`th branch) printed as a single line without
    /// child parts or comments.
    #[must_use]
    pub fn line_text(self, case: Option<u32>) -> Option<String> {
        let head_shape = path()
            .sep(comma())
            .then(word(Kw::On).before(Hole::<PatRule>::new().sep(comma())))
            .then(word(Kw::When).before(Hole::<ImplRule>::new()).opt())
            .is::<TransitionHead>();
        let branch_shape = mark(Punct::Bar)
            .before(GuardShape)
            .then(Hole::<TargetRule>::new())
            .is::<Branch>();
        let tree = self.tree();
        let mut out = crate::print::Printer::without_comments(tree.store, tree.file);
        match (&self.get().head.0, case) {
            (crate::tree::Forks::Line(head, target), _) => {
                out.one(&head_shape, head);
                out.one(&Hole::<TargetRule>::new(), target);
            }
            (crate::tree::Forks::Under(head, cases), Some(nth)) => {
                let branch = cases
                    .iter()
                    .filter_map(|line| line.is().ok()?.head.as_ref().ok())
                    .nth(nth as usize)?;
                out.one(&head_shape, head);
                out.one(&branch_shape, branch);
            }
            (crate::tree::Forks::Under(head, _), None) => {
                out.one(&head_shape, head);
            }
            (crate::tree::Forks::Failed(..), _) => return None,
        }
        let text = out.finish(&[]).ok()?;
        let line: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
        (!line.is_empty()).then_some(line)
    }
}

impl crate::handle::Node<'_, FlowDecl> {
    /// The flow printed as a single line without child parts or comments.
    #[must_use]
    pub fn line_text(self) -> Option<String> {
        let head = self.get().head.as_ref().ok()?;
        let head_shape = word(Kw::Flow)
            .before(path())
            .skip(mark(Punct::Arrow))
            .then(path())
            .then(path().sep_end(comma(), Etc::any()).is::<FlowCarries>().braced())
            .is::<FlowHead>();
        let tree = self.tree();
        let mut out = crate::print::Printer::without_comments(tree.store, tree.file);
        out.one(&head_shape, head);
        let text = out.finish(&[]).ok()?;
        let line: String = text.split_whitespace().collect::<Vec<_>>().join(" ");
        (!line.is_empty()).then_some(line)
    }
}

rule! {
    /// A rule.
    pub(crate) RuleRule in Store = "rule": Id<RuleDecl> => word(Kw::Rule)
        .before(Declares)
        .then(word(Kw::For).before(path()).opt())
        .then(Grade::any())
        .then(word(Kw::By).before(Ident).opt())
        .then(word(Kw::When).before(Hole::<ImplRule>::new()).opt())
        .then(word(Kw::Then).before(expr()))
        .is::<RuleHead>()
        .over(part())
        .kept()
}

rule! {
    /// An interface.
    pub(crate) InterfaceRule in Store = "interface": Id<InterfaceDecl> => word(Kw::Interface)
        .before(Declares)
        .then(type_params().opt())
        .is::<InterfaceHead>()
        .over(InterfaceChildShape)
        .kept()
}

rule! {
    /// One input parameter of an op.
    pub(crate) OpInputRule in Store = "OP_INPUT": OpInput => OpInputShape.is::<OpInput>()
}

rule! {
    /// An op of an interface. Its parentheses hold the parameters it takes.
    pub(crate) OpRule in Store = "op": Id<OpDecl> => word(Kw::Op)
        .before(Declares)
        .then(Hole::<OpInputRule>::new().sep0(comma()).parened())
        .then(
            mark(Punct::Arrow)
                .before(Stream::any().opt().then(OpGivesShape).is::<OpResult>())
                .opt(),
        )
        .then(word(Kw::Reads).before(path()).opt())
        .then(word(Kw::Writes).before(path().sep(comma())).opt())
        .is::<OpHead>()
        .over(part())
        .kept()
}

rule! {
    /// An interface a type provides, and its definitions of the ops.
    pub(crate) ProvidesRule in Store = "provides": Id<ProvidesDecl> => provides_head_shape()
        .over(ProvidesChildShape)
        .kept()
}

rule! {
    /// One parameter of an inherent op: `self` or `name: TYPE`.
    pub(crate) MethodParamRule in Store = "MPARAM": MethodParam => Ident
        .then(mark(Punct::Colon).before(ty()).opt())
        .is::<MethodParam>()
}

rule! {
    /// An inherent op on a record, enum, or type.
    pub(crate) MethodRule in Store = "method": Id<MethodDecl> => method_head_shape()
        .fork(MethodBoundShape.opt(), Hole::<CaseRule>::new(), StatedShape)
        .kept()
}

rule! {
    /// A provider's definition of an op. It states no signature, which is
    /// its interface's.
    pub(crate) AnswerRule in Store = "answer": Id<AnswerDecl> => word(Kw::Op)
        .before(Ident)
        .is::<AnswerHead>()
        .fork(AnswerBoundShape.opt(), Hole::<CaseRule>::new(), StatedShape)
        .kept()
}

rule! {
    /// What a definition of an op a step makes reads and writes.
    pub(crate) FrameRule in Store = "FRAME": AnswerFrame => FramedShape
        .then(word(Kw::Undo).before(path()).opt())
        .then(calls().opt())
        .is::<AnswerFrame>()
}

rule! {
    /// A component.
    pub(crate) ComponentRule in Store = "component": Id<ComponentDecl> => word(Kw::Component)
        .before(Declares)
        .is::<ComponentHead>()
        .over(ComponentChildShape)
        .kept()
}

rule! {
    /// A flow between two components.
    pub(crate) FlowRule in Store = "flow": Id<FlowDecl> => word(Kw::Flow)
        .before(path())
        .skip(mark(Punct::Arrow))
        .then(path())
        .then(path().sep_end(comma(), Etc::any()).is::<FlowCarries>().braced())
        .is::<FlowHead>()
        .over(part())
        .kept()
}

rule! {
    /// A section's own line.
    pub(crate) SectionRule in Store = "section": Id<SectionDecl> => word(Kw::Section)
        .before(Declares)
        .is::<SectionHead>()
        .over(part())
        .kept()
}

rule! {
    /// An import.
    pub(crate) UseRule in Store = "use": Id<UseDecl> => word(Kw::Use)
        .before(path())
        .then(Ident.sep(comma()).braced().opt())
        .is::<UseDecl>()
        .kept()
}

rule! {
    /// A declared value of a record.
    pub(crate) ValueLineRule in Store = "value": Id<ValueDecl> => path()
        .then(Declares)
        .then(items())
        .is::<ValueHead>()
        .over(part())
        .kept()
}

rule! {
    /// A line of a file that stands under no other.
    pub(crate) TopRule in Store = "top": Top => TopShape
}

#[expect(
    unnameable_types,
    reason = "the seal of the forms that declare a name or have a head"
)]
pub(crate) mod seal {
    //! The methods of [`NamedForm`](super::NamedForm) and
    //! [`Headed`](super::Headed), which only this crate calls.

    use fair_base::Name;
    use fair_lang_base::Id;

    use crate::store::Store;
    use crate::tree::{FailedHead, Line};

    /// The name a form declares.
    pub trait Named {
        /// The name declared. A head that did not read gives the name
        /// where the name was read before the error, and `None` where it
        /// was not.
        fn name(&self, store: &Store) -> Option<Id<Name>>;
    }

    /// A flow, a hold, an accept or a declaration.
    pub trait Topped {}

    /// The head of a line form and the lines under it.
    pub trait HeadOf {
        /// What the head reads as.
        type Head;
        /// What a line under it is, after any case lines.
        type Under;

        /// The head, or what is left of one that did not read.
        ///
        /// # Errors
        /// The head did not read.
        fn head(&self) -> Result<&Self::Head, &FailedHead>;

        /// The lines under it, after any case lines.
        fn under(&self) -> &[Line<Self::Under>];
    }
}

/// A declaration with a name, which a use of the name finds. Every form
/// that declares a name marks the field that holds it `#[declares]`, and
/// a reader asks the name of the form's handle.
pub trait NamedForm: seal::Named {}

impl<T: seal::Named + ?Sized> NamedForm for T {}

impl seal::Named for Id<Name> {
    fn name(&self, _: &Store) -> Option<Id<Name>> {
        Some(*self)
    }
}

/// A line form with a head that reads as its value or fails: one with
/// lines under it, one that forks into case lines, and one with a row of
/// items. A reader asks the head of the form's handle.
pub trait Headed: seal::HeadOf {}

impl<T: seal::HeadOf + ?Sized> Headed for T {}

/// A flow, a hold, an accept or a declaration: a form a line of the file
/// holds, which a reader asks the file for by its type.
pub trait TopForm: seal::Topped + crate::store::Stored {}

impl<T: seal::Topped + crate::store::Stored> TopForm for T {}

impl seal::Topped for UseDecl {}
impl seal::Topped for FlowDecl {}
impl seal::Topped for SectionDecl {}
impl seal::Topped for RecordDecl {}
impl seal::Topped for EnumDecl {}
impl seal::Topped for AliasDecl {}
impl seal::Topped for UnitDecl {}
impl seal::Topped for ConstDecl {}
impl seal::Topped for VarDecl {}
impl seal::Topped for FnDecl {}
impl seal::Topped for EffectDecl {}
impl seal::Topped for MachineDecl {}
impl seal::Topped for RuleDecl {}
impl seal::Topped for InterfaceDecl {}
impl seal::Topped for ComponentDecl {}
impl seal::Topped for ValueDecl {}

impl<H, C> seal::HeadOf for Over<H, C> {
    type Head = H;
    type Under = C;

    fn head(&self) -> Result<&H, &FailedHead> {
        self.head.as_ref()
    }

    fn under(&self) -> &[Line<C>] {
        &self.under
    }
}

impl<H, A, C, R> seal::HeadOf for ForkOver<H, A, C, R> {
    type Head = H;
    type Under = R;

    fn head(&self) -> Result<&H, &FailedHead> {
        self.head.head()
    }

    fn under(&self) -> &[Line<R>] {
        &self.under
    }
}

impl<H, I, R> seal::HeadOf for ListOver<H, I, R> {
    type Head = H;
    type Under = R;

    fn head(&self) -> Result<&H, &FailedHead> {
        self.head.head()
    }

    fn under(&self) -> &[Line<R>] {
        &self.under
    }
}

/// The name of a form with a head is its head's, or what the head read of
/// it before its error.
macro_rules! named_by_head {
    ($($form:ident < $($param:ident),* >,)*) => {$(
        impl<$($param),*> seal::Named for $form<$($param),*>
        where
            $form<$($param),*>: seal::HeadOf<Head: seal::Named>,
        {
            fn name(&self, store: &Store) -> Option<Id<Name>> {
                match seal::HeadOf::head(self) {
                    Ok(head) => seal::Named::name(head, store),
                    Err(failed) => failed.name,
                }
            }
        }
    )*};
}

named_by_head! {
    Over<H, C>,
    ForkOver<H, A, C, R>,
    ListOver<H, I, R>,
}

impl<D: seal::Named> seal::Named for Id<D>
where
    Store: Holds<D>,
{
    fn name(&self, store: &Store) -> Option<Id<Name>> {
        seal::Named::name(store.nodes().get(*self), store)
    }
}

impl seal::Named for Decl {
    fn name(&self, store: &Store) -> Option<Id<Name>> {
        let named: &dyn seal::Named = match &self.0 {
            DeclIs::Section(id) => id,
            DeclIs::Record(id) => id,
            DeclIs::Enum(id) => id,
            DeclIs::Alias(id) => id,
            DeclIs::Unit(id) => id,
            DeclIs::Const(id) => id,
            DeclIs::Var(id) => id,
            DeclIs::Fn(id) => id,
            DeclIs::Effect(id) => id,
            DeclIs::Machine(id) => id,
            DeclIs::Rule(id) => id,
            DeclIs::Interface(id) => id,
            DeclIs::Component(id) => id,
            DeclIs::Value(id) => id,
        };
        named.name(store)
    }
}

impl seal::Named for Owned {
    fn name(&self, store: &Store) -> Option<Id<Name>> {
        let named: &dyn seal::Named = match &self.0 {
            Owns::Var(id) => id,
            Owns::Machine(id) => id,
            Owns::Rule(id) => id,
            Owns::Fn(id) => id,
            Owns::Effect(id) => id,
        };
        named.name(store)
    }
}

impl FnDecl {
    /// Whether it binds nothing on its line and has no case lines: it is
    /// stated in prose.
    #[must_use]
    pub(crate) fn in_prose(&self) -> bool {
        !self.head.0.is_defined()
    }
}

impl MethodDecl {
    /// Whether it binds nothing on its line and has no case lines.
    #[must_use]
    pub(crate) fn in_prose(&self) -> bool {
        !self.head.0.is_defined()
    }
}

impl Decl {
    /// The node it is.
    #[must_use]
    pub(crate) fn node(&self) -> Outlined {
        match &self.0 {
            DeclIs::Section(id) => Outlined::from(*id),
            DeclIs::Record(id) => Outlined::from(*id),
            DeclIs::Enum(id) => Outlined::from(*id),
            DeclIs::Alias(id) => Outlined::from(*id),
            DeclIs::Unit(id) => Outlined::from(*id),
            DeclIs::Const(id) => Outlined::from(*id),
            DeclIs::Var(id) => Outlined::from(*id),
            DeclIs::Fn(id) => Outlined::from(*id),
            DeclIs::Effect(id) => Outlined::from(*id),
            DeclIs::Machine(id) => Outlined::from(*id),
            DeclIs::Rule(id) => Outlined::from(*id),
            DeclIs::Interface(id) => Outlined::from(*id),
            DeclIs::Component(id) => Outlined::from(*id),
            DeclIs::Value(id) => Outlined::from(*id),
        }
    }

    /// The slot of the node it is.
    #[must_use]
    pub(crate) fn slot(&self) -> Slot {
        self.node().into()
    }
}

impl Owned {
    /// The node it is.
    #[must_use]
    pub(crate) fn node(&self) -> Outlined {
        match &self.0 {
            Owns::Var(id) => Outlined::from(*id),
            Owns::Machine(id) => Outlined::from(*id),
            Owns::Rule(id) => Outlined::from(*id),
            Owns::Fn(id) => Outlined::from(*id),
            Owns::Effect(id) => Outlined::from(*id),
        }
    }

    /// The slot of the node it is.
    #[must_use]
    pub(crate) fn slot(&self) -> Slot {
        self.node().into()
    }
}

impl Top {
    /// The node the line is, where it is one: an import's, a flow's, a
    /// hold's, an accept's or a declaration's. A part of the folder is none.
    #[must_use]
    pub(crate) fn slot(&self) -> Option<Slot> {
        match &self.0 {
            TopLine::Decl(marked) => Some(marked.decl.slot()),
            TopLine::Use(id) => Some(Slot::from(*id)),
            TopLine::Flow(id) => Some(Slot::from(*id)),
            TopLine::Part(_) => None,
        }
    }
}

/// Heads that declare no name: a transition's and a flow's.
#[fair_base::alike(H in TransitionHead, FlowHead, ProvidesHead, AnswerHead)]
impl seal::Named for H {
    fn name(&self, _: &Store) -> Option<Id<Name>> {
        None
    }
}
