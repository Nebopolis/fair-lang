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
    let mut out = value.clone();
    out.walk(&mut Copying { from, to });
    out
}

/// Prints `expr` from `store` through the crate's one printer.
fn print_expr(store: &Store, expr: Id<Expr>) -> String {
    let mut out = Printer::new(store, FileId::of_design(0));
    ExprRule::shape().write(&expr, &mut out);
    out.finish(&[]).unwrap_or_default()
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
        self.print() == other.print()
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
        print_expr(&self.store, self.expr) == print_expr(&other.store, other.expr)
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
        print_expr(&self.store, self.expr) == print_expr(&other.store, other.expr)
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
        MadeVia { attr, items }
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
        copy_into(&self.expr, &self.store, to)
    }

    /// A type named by `path`.
    #[must_use]
    pub fn named(path: NodePath) -> MadeType {
        let mut store = Store::default();
        let expr = Maker(&mut store).reference(&path);
        drop(path);
        MadeType { store, expr }
    }

    /// `path[args]`, or `path` alone where `args` is empty.
    #[must_use]
    pub fn applied(path: NodePath, args: Vec<MadeType>) -> MadeType {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let head = make.reference(&path);
        drop(path);
        let copied: Vec<Id<Expr>> = args
            .into_iter()
            .map(|arg| copy_into(&arg.expr, &arg.store, make.0))
            .collect();
        let expr = match Many::from_vec(copied) {
            Some(types) => make.node(Expr(ExprKind::Apply(exprs::Apply { head, types }))),
            None => head,
        };
        MadeType { store, expr }
    }

    /// `self?`.
    #[must_use]
    pub fn optional(mut self) -> MadeType {
        let expr =
            Maker(&mut self.store).node(Expr(ExprKind::Optional(exprs::Optional(self.expr))));
        self.expr = expr;
        self
    }

    /// `none`, the type of a routine with no value.
    #[must_use]
    pub fn nothing() -> MadeType {
        let mut store = Store::default();
        let expr = Maker(&mut store).node(Expr(ExprKind::None));
        MadeType { store, expr }
    }

    /// `a ∩ b ∩ ...`: every interface in `arms` at once. None where `arms` has
    /// fewer than two arms.
    #[must_use]
    pub fn meet(arms: Vec<MadeType>) -> Option<MadeType> {
        let arms = Many::from_vec(arms).filter(|many| !many.rest.is_empty())?;
        let mut store = Store::default();
        let first = copy_into(&arms.first.expr, &arms.first.store, &mut store);
        let expr = arms.rest.into_iter().fold(first, |left, arm| {
            let right = copy_into(&arm.expr, &arm.store, &mut store);
            Id::infix(left, InfixOp::INTER, right, Origin::Made, &mut store)
        });
        Some(MadeType { store, expr })
    }
}

impl MadeValue {
    /// Moves this value's expression into `to`.
    fn into_expr(self, to: &mut Store) -> Id<Expr> {
        copy_into(&self.expr, &self.store, to)
    }

    /// A whole integer value, negative after `-`.
    #[must_use]
    pub fn int(n: i128) -> MadeValue {
        let mut store = Store::default();
        let expr = Maker(&mut store).number(n, None);
        MadeValue { store, expr }
    }

    /// A non-negative rational decimal value.
    #[must_use]
    pub fn ratio(n: Decimal) -> MadeValue {
        let mut store = Store::default();
        let expr = Maker(&mut store).node(Expr(ExprKind::Number(Num::new(n, None))));
        MadeValue { store, expr }
    }

    /// A duration written in milliseconds (`ms`).
    #[must_use]
    pub fn millis(n: i128) -> MadeValue {
        let mut store = Store::default();
        let expr = Maker(&mut store).number(n, Some(fair_base::fixed!(Name, "ms")));
        MadeValue { store, expr }
    }

    /// `true` or `false`.
    #[must_use]
    pub fn truth(holds: bool) -> MadeValue {
        let mut store = Store::default();
        let expr = Maker(&mut store).node(Expr(ExprKind::Truth(Truth::of(holds))));
        MadeValue { store, expr }
    }

    /// A plain text literal.
    #[must_use]
    pub fn text(text: &str) -> MadeValue {
        let mut store = Store::default();
        let expr = Maker(&mut store).node(Expr(ExprKind::Text(TextNode::plain(text))));
        MadeValue { store, expr }
    }

    /// A list of plain text literals `[a, b]`.
    #[must_use]
    pub fn texts(texts: &[String]) -> MadeValue {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let items = texts
            .iter()
            .map(|text| make.node(Expr(ExprKind::Text(TextNode::plain(text)))))
            .collect();
        let expr = make.node(Expr(ExprKind::Collection(exprs::Collection {
            kind: CollectionKind::List,
            items,
        })));
        MadeValue { store, expr }
    }

    /// A set of bare names `{ a, b }`.
    #[must_use]
    pub fn names(names: Vec<Name>) -> MadeValue {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let items = names
            .into_iter()
            .map(|name| {
                let id = make.node(name);
                make.node(Expr(ExprKind::Name(id)))
            })
            .collect();
        let expr = make.node(Expr(ExprKind::Collection(exprs::Collection {
            kind: CollectionKind::Set,
            items,
        })));
        MadeValue { store, expr }
    }

    /// The empty set `{}`.
    #[must_use]
    pub fn empty_set() -> MadeValue {
        MadeValue::names(Vec::new())
    }

    /// A set of `items`, `{ a, b }`.
    #[must_use]
    pub fn set(items: Vec<MadeValue>) -> MadeValue {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let items = items
            .into_iter()
            .map(|item| copy_into(&item.expr, &item.store, make.0))
            .collect();
        let expr = make.node(Expr(ExprKind::Collection(exprs::Collection {
            kind: CollectionKind::Set,
            items,
        })));
        MadeValue { store, expr }
    }

    /// A bare name expression.
    #[must_use]
    pub fn name(name: Name) -> MadeValue {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let id = make.node(name);
        let expr = make.node(Expr(ExprKind::Name(id)));
        MadeValue { store, expr }
    }

    /// `self.member`.
    #[must_use]
    pub fn field(mut self, member: Name) -> MadeValue {
        let mut make = Maker(&mut self.store);
        let name = make.node(Member::new(member));
        let expr = make.node(Expr(ExprKind::Field(exprs::Field {
            of: self.expr,
            name,
        })));
        self.expr = expr;
        self
    }

    /// `callee(args...)`.
    #[must_use]
    pub fn call(callee: Name, args: Vec<MadeValue>) -> MadeValue {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let callee_id = make.node(callee);
        let callee = make.node(Expr(ExprKind::Name(callee_id)));
        let args = args
            .into_iter()
            .map(|arg| copy_into(&arg.expr, &arg.store, make.0))
            .collect();
        let expr = make.node(Expr(ExprKind::Call(exprs::Call { callee, args })));
        MadeValue { store, expr }
    }

    /// `self = right`.
    #[must_use]
    pub fn eq(mut self, right: MadeValue) -> MadeValue {
        let right = right.into_expr(&mut self.store);
        self.expr = Id::infix(self.expr, InfixOp::EQ, right, Origin::Made, &mut self.store);
        self
    }

    /// `self ≠ right`.
    #[must_use]
    pub fn ne(mut self, right: MadeValue) -> MadeValue {
        let right = right.into_expr(&mut self.store);
        self.expr = Id::infix(self.expr, InfixOp::NE, right, Origin::Made, &mut self.store);
        self
    }

    /// `self ⇒ right`.
    #[must_use]
    pub fn implies(mut self, right: MadeValue) -> MadeValue {
        let right = right.into_expr(&mut self.store);
        self.expr = Id::infix(
            self.expr,
            InfixOp::IMPLIES,
            right,
            Origin::Made,
            &mut self.store,
        );
        self
    }

    /// `∀ var ∈ set · body`.
    #[must_use]
    pub fn forall(var: Name, set: MadeValue, body: MadeValue) -> MadeValue {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let var = make.node(var);
        let set = set.into_expr(make.0);
        let body = body.into_expr(make.0);
        let expr = make.node(Expr(ExprKind::Binder(BinderExpr {
            quant: Quant::ALL,
            over: Ranged {
                vars: Many {
                    first: var,
                    rest: Vec::new(),
                },
                set,
                filter: None,
            },
            body,
        })));
        MadeValue { store, expr }
    }
}

impl MadeOp {
    /// `op NAME : INPUT → RESULT`, without input or result where none.
    #[must_use]
    pub fn new(name: Name, input: Option<MadeType>, result: Option<MadeType>) -> MadeOp {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let head = OpHead {
            name: make.node(name),
            inputs: input
                .map(|ty| OpInput {
                    name: None,
                    stream: None,
                    ty: copy_into(&ty.expr, &ty.store, make.0),
                })
                .into_iter()
                .collect(),
            result: result.map(|ty| OpResult {
                stream: None,
                gives: OpGives(Gives::Typed(OpTyped {
                    ty: copy_into(&ty.expr, &ty.store, make.0),
                    variants: Vec::new(),
                })),
            }),
            reads: None,
            writes: None,
        };
        let op = make.node(over(head));
        MadeOp { store, op }
    }
}

impl MadeCall {
    /// A call to the effect `path`.
    #[must_use]
    pub fn effect(path: NodePath) -> MadeCall {
        let mut store = Store::default();
        let of = Maker(&mut store).path(&path);
        drop(path);
        let call = DoCall(Step::Call(Invoke { of, args: None }));
        MadeCall { store, call }
    }
}

impl MadeLine {
    /// Wraps a top-level declaration built in `store` as a `MadeLine`.
    fn of_decl(store: Store, decl: Decl) -> MadeLine {
        let marked = Marked { vis: None, decl };
        MadeLine {
            store,
            line: Some(Line::read(Top(TopLine::Decl(marked)), Origin::Made)),
        }
    }

    /// `use FOLDER`. An empty top folder adds nothing.
    #[must_use]
    pub fn import(folder: FolderPath) -> MadeLine {
        let Some((head, rest)) = folder.names().split_first() else {
            return MadeLine {
                store: Store::default(),
                line: None,
            };
        };
        let mut store = Store::default();
        let path = Path::made(head, rest, &mut store);
        drop(folder);
        let id = Maker(&mut store).node(UseDecl { path, names: None });
        MadeLine {
            store,
            line: Some(Line::read(Top(TopLine::Use(id)), Origin::Made)),
        }
    }

    /// `via RECORD { NAME = VALUE, ... }`.
    #[must_use]
    pub fn attribute(record: NodePath, items: Vec<(Name, MadeValue)>) -> MadeLine {
        let mut store = Store::default();
        let part = PartLine(PartIs::Via(Maker(&mut store).attribute(&record, items)));
        drop(record);
        MadeLine {
            store,
            line: Some(Line::read(Top(TopLine::Part(part)), Origin::Made)),
        }
    }

    /// `record NAME[PARAMS] { FIELDS, ... }`, with `...` where `more` holds.
    #[must_use]
    pub fn record(
        name: Name,
        params: Vec<Name>,
        fields: Vec<(Name, MadeType)>,
        more: bool,
    ) -> MadeLine {
        let fields = fields.into_iter().map(|(field, ty)| (field, ty, None));
        MadeLine::marked_record(name, params, fields.collect(), more, None)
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
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let name = make.node(name);
        let params = make.type_params(params);
        let slots = fields
            .into_iter()
            .map(|(field, ty, via)| {
                let mut field = make.field(field, &ty);
                field
                    .attrs
                    .extend(via.map(|via| make.attribute(&via.attr, via.items)));
                Noted::bare(RecordSlot(SlotLine::Field(field)))
            })
            .collect();
        let head = RecordHead {
            opaque: None,
            name,
            params,
            slots: Slots {
                slots,
                etc: more.then_some(Etc::Etc),
            },
            invariant: None,
        };
        let under = via
            .map(|via| {
                let part = PartLine(PartIs::Via(make.attribute(&via.attr, via.items)));
                Line::read(TypeChild(TypeLine::Part(part)), Origin::Made)
            })
            .into_iter()
            .collect();
        let decl = Decl(DeclIs::Record(make.node(Over {
            head: Ok(head),
            under,
        })));
        MadeLine::of_decl(store, decl)
    }

    /// `enum NAME[PARAMS] = V1 | V2 { ... }`, none where `variants` is empty.
    #[must_use]
    pub fn enumeration(
        name: Name,
        params: Vec<Name>,
        variants: Vec<(Name, Vec<(Name, MadeType)>)>,
    ) -> Option<MadeLine> {
        let variants = (variants.into_iter())
            .map(|(variant, fields)| {
                let fields = (fields.into_iter())
                    .map(|(field, ty)| MadeSlot::Field(field, ty))
                    .collect();
                (variant, fields, None)
            })
            .collect();
        MadeLine::marked_enumeration(name, params, variants, None)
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
        let variants = Many::from_vec(variants)?;
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let head = EnumHead {
            name: make.node(name),
            params: make.type_params(params),
        };
        let mut variant = |(vname, fields, via): MarkedVariant| {
            let vname = make.node(vname);
            let slots: Vec<_> = fields
                .into_iter()
                .map(|slot| {
                    let line = match slot {
                        MadeSlot::Field(field, ty) => SlotLine::Field(make.field(field, &ty)),
                        MadeSlot::Spread(ty) => {
                            let expr = copy_into(&ty.expr, &ty.store, make.0);
                            SlotLine::Spread(lines::Spread(expr))
                        }
                    };
                    Noted::bare(RecordSlot(line))
                })
                .collect();
            let variant = VariantDecl {
                name: vname,
                fields: (!slots.is_empty()).then_some(Slots { slots, etc: None }),
                attrs: via
                    .map(|via| make.attribute(&via.attr, via.items))
                    .into_iter()
                    .collect(),
            };
            Line::read(variant, Origin::Made)
        };
        let variants = Many {
            first: variant(variants.first),
            rest: variants.rest.into_iter().map(&mut variant).collect(),
        };
        let under = via
            .map(|via| {
                let part = PartLine(PartIs::Via(make.attribute(&via.attr, via.items)));
                Line::read(EnumChild(EnumLine::Part(part)), Origin::Made)
            })
            .into_iter()
            .collect();
        let id = make.node(ListOver {
            head: Listing::Items(head, variants),
            under,
        });
        Some(MadeLine::of_decl(store, Decl(DeclIs::Enum(id))))
    }

    /// `enum WORD = V1 | V2 ...` with `given WORD`, built as a real
    /// [`EnumDecl`](crate::EnumDecl). None when `variants` is empty.
    #[must_use]
    pub fn given_enum(word: Name, variants: &[Name]) -> Option<MadeLine> {
        let (first, rest) = variants.split_first()?;
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let head = EnumHead {
            name: make.node(word.clone()),
            params: None,
        };
        let mut make_variant = |vname: &Name| {
            let variant = VariantDecl {
                name: make.node(vname.clone()),
                fields: None,
                attrs: Vec::new(),
            };
            Line::read(variant, Origin::Made)
        };
        let built_variants = Many {
            first: make_variant(first),
            rest: rest.iter().map(&mut make_variant).collect(),
        };
        let under = vec![Line::read(
            EnumChild(EnumLine::Part(PartLine(PartIs::Given(
                crate::forms::Given {
                    word: make.node(word),
                },
            )))),
            Origin::Made,
        )];
        let id = make.node(ListOver {
            head: Listing::Items(head, built_variants),
            under,
        });
        Some(MadeLine::of_decl(store, Decl(DeclIs::Enum(id))))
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
        Self::deliver_record_inner(name, spreads, fields, attr_items, false)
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
        Self::deliver_record_inner(name, spreads, fields, attr_items, true)
    }

    fn deliver_record_inner(
        name: Name,
        spreads: Name,
        fields: &[MadeField],
        attr_items: Vec<(Name, MadeValue)>,
        open: bool,
    ) -> MadeLine {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let name_id = make.node(name);
        let spread_id = make.node(spreads);
        let spread_expr = make.node(Expr(ExprKind::Name(spread_id)));
        let mut slots = vec![Noted::bare(RecordSlot(SlotLine::Spread(lines::Spread(
            spread_expr,
        ))))];
        for field in fields {
            let ty = copy_into(&field.ty.expr, &field.ty.store, make.0);
            let default_expr = copy_into(&field.default.expr, &field.default.store, make.0);
            let decl = FieldDecl {
                vis: None,
                name: make.node(Member::new(field.name.clone())),
                ty,
                default: Some(ValueExpr(Valued::Expr(default_expr))),
                attrs: Vec::new(),
                given: None,
            };
            slots.push(Noted::bare(RecordSlot(SlotLine::Field(decl))));
        }
        let head = RecordHead {
            opaque: None,
            name: name_id,
            params: None,
            slots: Slots {
                slots,
                etc: open.then_some(crate::pattern::Etc::Etc),
            },
            invariant: None,
        };
        let attr_path = NodePath::under([], fair_base::fixed!(Name, "attr"));
        let under = vec![Line::read(
            TypeChild(TypeLine::Part(PartLine(PartIs::Via(
                make.attribute(&attr_path, attr_items),
            )))),
            Origin::Made,
        )];
        let decl = Decl(DeclIs::Record(make.node(Over {
            head: Ok(head),
            under,
        })));
        MadeLine::of_decl(store, decl)
    }

    /// `rule NAME must then EXPR`.
    #[must_use]
    pub fn must_rule(name: Name, then: MadeValue) -> MadeLine {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let then_expr = then.into_expr(make.0);
        let head = RuleHead {
            name: make.node(name),
            of: None,
            grade: Grade::MUST,
            by: None,
            when: None,
            then: then_expr,
        };
        let decl = Decl(DeclIs::Rule(make.node(Over {
            head: Ok(head),
            under: Vec::new(),
        })));
        MadeLine::of_decl(store, decl)
    }

    /// `type NAME`.
    #[must_use]
    pub fn opaque(name: Name) -> MadeLine {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let head = AliasHead {
            name: make.node(name),
            of: None,
        };
        let decl = Decl(DeclIs::Alias(make.node(over(head))));
        MadeLine::of_decl(store, decl)
    }

    /// `type NAME[PARAMS] = TO`.
    #[must_use]
    pub fn alias(name: Name, params: Vec<Name>, to: MadeType) -> MadeLine {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let of = AliasOf {
            params: make.type_params(params),
            ty: to.into_expr(make.0),
        };
        let head = AliasHead {
            name: make.node(name),
            of: Some(of),
        };
        let decl = Decl(DeclIs::Alias(make.node(over(head))));
        MadeLine::of_decl(store, decl)
    }

    /// `const NAME: TY = VALUE`, or `const NAME: TY ∈ TY` where `value` is none.
    #[must_use]
    pub fn constant(name: Name, ty: MadeType, value: Option<MadeValue>) -> MadeLine {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let name = make.node(name);
        let is = make.bound_value(&ty, value);
        let ty = ty.into_expr(make.0);
        let decl = Decl(DeclIs::Const(make.node(over(ConstHead { name, ty, is }))));
        MadeLine::of_decl(store, decl)
    }

    /// `fn NAME[PARAMS] → TY = VALUE`, or `fn NAME[PARAMS] → TY ∈ TY` where `value` is none.
    #[must_use]
    pub fn constant_fn(
        name: Name,
        params: Vec<Name>,
        ty: MadeType,
        value: Option<MadeValue>,
    ) -> MadeLine {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let is = make.bound_value(&ty, value);
        let sig = make.sig(name, params, Vec::new(), Some(ty));
        let id = make.node(ForkOver {
            head: Forked(Forks::Line(sig, Some(is))),
            under: Vec::new(),
        });
        MadeLine::of_decl(store, Decl(DeclIs::Fn(id)))
    }

    /// `fn NAME → bool = ? interim INTERIM`.
    #[must_use]
    pub fn bool_hole_fn(name: Name, interim: bool) -> MadeLine {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let sig = make.sig(
            name,
            Vec::new(),
            Vec::new(),
            Some(MadeType::named(NodePath::under(
                [],
                fair_base::fixed!(Name, "bool"),
            ))),
        );
        let interim = make.node(Expr(ExprKind::Truth(Truth::of(interim))));
        let is = BoundTo(BoundExpr::Is(ValueExpr(Valued::Hole(ValueHole {
            bound: None,
            interim: Some(interim),
        }))));
        let id = make.node(ForkOver {
            head: Forked(Forks::Line(sig, Some(is))),
            under: Vec::new(),
        });
        MadeLine::of_decl(store, Decl(DeclIs::Fn(id)))
    }

    /// `fn NAME[PARAMS](INPUTS) → RESULT`, abstract (with no `=`).
    #[must_use]
    pub fn function(
        name: Name,
        params: Vec<Name>,
        inputs: Vec<(Name, MadeType)>,
        result: Option<MadeType>,
    ) -> MadeLine {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let sig = make.sig(name, params, inputs, result);
        let id = make.node(ForkOver {
            head: Forked(Forks::Line(sig, None)),
            under: Vec::new(),
        });
        MadeLine::of_decl(store, Decl(DeclIs::Fn(id)))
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
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let sig = make.sig(name, params, inputs, result);
        let writes = writes
            .into_iter()
            .map(|name| make.path(&NodePath::under([], name)))
            .collect();
        let head = EffectHead {
            sig,
            reads: None,
            writes: Many::from_vec(writes),
            undo: None,
            calls: None,
        };
        let id = make.node(Over {
            head: Ok(head),
            under: Vec::new(),
        });
        MadeLine::of_decl(store, Decl(DeclIs::Effect(id)))
    }

    /// `interface NAME[PARAMS]` with `includes` and `ops` under it.
    #[must_use]
    pub fn interface(
        name: Name,
        params: Vec<Name>,
        includes: Vec<MadeType>,
        ops: Vec<MadeOp>,
    ) -> MadeLine {
        let mut store = Store::default();
        let mut make = Maker(&mut store);
        let name = make.node(name);
        let params = make.type_params(params);
        let mut under: Vec<Line<InterfaceChild>> = includes
            .into_iter()
            .map(|included| {
                let ty = copy_into(&included.expr, &included.store, make.0);
                Line::read(
                    InterfaceChild(InterfaceLine::Include(lines::Include(ty))),
                    Origin::Made,
                )
            })
            .collect();
        for op in ops {
            let copied = copy_into(&op.op, &op.store, make.0);
            under.push(Line::read(
                InterfaceChild(InterfaceLine::Op(copied)),
                Origin::Made,
            ));
        }
        let id = make.node(Over {
            head: Ok(InterfaceHead { name, params }),
            under,
        });
        MadeLine::of_decl(store, Decl(DeclIs::Interface(id)))
    }

    /// Appends `calls` to an effect's `do` list. Has no effect on other forms.
    #[must_use]
    pub fn calling(mut self, calls: Vec<MadeCall>) -> MadeLine {
        if let Some(line) = &self.line
            && let Ok(Top(TopLine::Decl(marked))) = line.is()
            && let Decl(DeclIs::Effect(id)) = marked.decl
        {
            let copied: Vec<DoCall> = calls
                .into_iter()
                .map(|call| copy_into(&call.call, &call.store, &mut self.store))
                .collect();
            let effect = Grows::<crate::forms::EffectDecl>::nodes_mut(&mut self.store).get_mut(id);
            if let Ok(head) = &mut effect.head {
                let mut all: Vec<DoCall> = head
                    .calls
                    .take()
                    .map_or_default(|many| std::iter::once(many.first).chain(many.rest).collect());
                all.extend(copied);
                head.calls = Many::from_vec(all);
            }
        }
        self
    }

    /// Adds `rule RULE must then CALL ∧ ...` under an effect. Has no effect
    /// where `calls` is empty or `self` is not an effect.
    #[must_use]
    pub fn calling_always(self, rule: Name, calls: Vec<NodePath>) -> MadeLine {
        self.ruled(calls, |make, calls| make.calling_if(rule, None, calls))
    }

    /// Adds `rule RULE must by assumption then result is VARIANT ⇒ CALL ∧ ...`
    /// under an effect. Has no effect where `calls` is empty or `self` is not
    /// an effect.
    #[must_use]
    pub fn calling_when(self, rule: Name, variant: Name, calls: Vec<NodePath>) -> MadeLine {
        self.ruled(calls, move |make, calls| {
            make.calling_when(rule, &variant, calls)
        })
    }

    /// Adds `rule RULE must when GUARD then CALL ∧ ...` under an effect.
    /// Has no effect where `calls` is empty or `self` is not an effect.
    #[must_use]
    pub fn calling_if(self, rule: Name, guard: NodePath, calls: Vec<NodePath>) -> MadeLine {
        self.ruled(calls, move |make, calls| {
            make.calling_if(rule, Some(&guard), calls)
        })
    }

    /// Adds the rule that `rule` makes of `calls` under an effect.
    fn ruled(
        mut self,
        calls: Vec<NodePath>,
        rule: impl FnOnce(&mut Maker<'_>, &Many<NodePath>) -> Id<RuleDecl>,
    ) -> MadeLine {
        let Some(calls) = Many::from_vec(calls) else {
            return self;
        };
        if let Some(line) = &self.line
            && let Ok(Top(TopLine::Decl(marked))) = line.is()
            && let Decl(DeclIs::Effect(id)) = marked.decl
        {
            let rule = rule(&mut Maker(&mut self.store), &calls);
            let effect = Grows::<crate::forms::EffectDecl>::nodes_mut(&mut self.store).get_mut(id);
            effect
                .under
                .push(Line::read(BodyLine(Stated::Rule(rule)), Origin::Made));
        }
        self
    }

    /// Marks this declaration `pub`. Has no effect on a `use` or `via` line.
    #[must_use]
    pub fn exported(mut self) -> MadeLine {
        if let Some(line) = &mut self.line
            && let Ok(Top(TopLine::Decl(marked))) = &mut line.is
        {
            marked.vis = Some(Pub::Pub);
        }
        self
    }

    /// The name this line declares; none for a `use` or `via` line.
    #[must_use]
    pub fn name(&self) -> Option<&Name> {
        let Ok(Top(TopLine::Decl(marked))) = self.line.as_ref()?.is() else {
            return None;
        };
        let id = marked.decl.name(&self.store)?;
        Some(self.store.get(id))
    }

    /// The line formatted by the crate's one printer, ending with a newline
    /// when non-empty.
    #[must_use]
    pub fn print(&self) -> String {
        let Some(line) = &self.line else {
            return String::new();
        };
        let mut out = Printer::new(&self.store, FileId::of_design(0));
        out.lines(&TopRule::shape(), std::slice::from_ref(line));
        out.finish(&[]).unwrap_or_default()
    }
}

/// A node with `head` read and no line under it.
fn over<H, C>(head: H) -> Over<H, C> {
    Over {
        head: Ok(head),
        under: Vec::new(),
    }
}

/// Allocates real syntax tree nodes into `Store`.
struct Maker<'s>(&'s mut Store);

impl Maker<'_> {
    fn node<T>(&mut self, node: T) -> Id<T>
    where
        Store: Grows<T>,
    {
        Grows::<T>::nodes_mut(self.0).alloc(node, Origin::Made)
    }

    fn type_params(&mut self, names: Vec<Name>) -> Option<Many<TypeParamDecl>> {
        let params = names
            .into_iter()
            .map(|name| TypeParamDecl {
                name: self.node(name),
                default: None,
            })
            .collect();
        Many::from_vec(params)
    }

    fn path(&mut self, path: &NodePath) -> Path {
        let (head, rest) = path.steps().split_first().unwrap_or((path.last(), &[]));
        Path::made(head, rest, self.0)
    }

    fn reference(&mut self, path: &NodePath) -> Id<Expr> {
        let Path { head, rest } = self.path(path);
        let mut at = self.node(Expr(ExprKind::Name(head)));
        for name in rest {
            at = self.node(Expr(ExprKind::Field(exprs::Field { of: at, name })));
        }
        at
    }

    fn field(&mut self, name: Name, ty: &MadeType) -> FieldDecl {
        FieldDecl {
            vis: None,
            name: self.node(Member::new(name)),
            ty: copy_into(&ty.expr, &ty.store, self.0),
            default: None,
            attrs: Vec::new(),
            given: None,
        }
    }

    fn sig(
        &mut self,
        name: Name,
        params: Vec<Name>,
        inputs: Vec<(Name, MadeType)>,
        result: Option<MadeType>,
    ) -> Signature {
        let name = self.node(name);
        let types = self.type_params(params);
        let params = inputs
            .into_iter()
            .map(|(pname, ty)| TypedName {
                name: self.node(pname),
                ty: ty.into_expr(self.0),
            })
            .collect();
        Signature {
            name,
            types,
            params: Many::from_vec(params),
            result: result.map(|ty| ty.into_expr(self.0)),
        }
    }

    fn attribute(&mut self, record: &NodePath, items: Vec<(Name, MadeValue)>) -> Attr {
        let head = self.path(record);
        let items = items
            .into_iter()
            .map(|(name, value)| {
                let name = self.node(Member::new(name));
                let value = copy_into(&value.expr, &value.store, self.0);
                Noted::bare(Item(ItemIs::Field(Given { name, value })))
            })
            .collect();
        Construct { head, items }
    }

    fn number(&mut self, n: i128, unit: Option<Name>) -> Id<Expr> {
        let unit = unit.map(|unit| self.node(unit));
        let number = Num::new(Decimal::whole(n.unsigned_abs()), unit);
        let number = self.node(Expr(ExprKind::Number(number)));
        if n < 0 {
            self.node(Expr(ExprKind::Prefix(exprs::Prefix {
                op: PrefixOp::NEG,
                of: number,
            })))
        } else {
            number
        }
    }

    fn bound_value(&mut self, ty: &MadeType, value: Option<MadeValue>) -> BoundTo {
        if let Some(value) = value {
            let expr = value.into_expr(self.0);
            BoundTo(BoundExpr::Is(ValueExpr(Valued::Expr(expr))))
        } else {
            let set = copy_into(&ty.expr, &ty.store, self.0);
            BoundTo(BoundExpr::Free(FreeDecl(Free::In(FreeSet {
                set,
                refine: None,
            }))))
        }
    }

    fn conjoin_calls(&mut self, calls: &Many<NodePath>) -> Id<Expr> {
        let first = self.reference(&calls.first);
        calls.rest.iter().fold(first, |left, call| {
            let right = self.reference(call);
            Id::infix(
                left,
                InfixOp::from(LogicOp::AND),
                right,
                Origin::Made,
                self.0,
            )
        })
    }

    fn calling_when(&mut self, rule: Name, variant: &Name, calls: &Many<NodePath>) -> Id<RuleDecl> {
        let result = self.node(fair_base::fixed!(Name, "result"));
        let subject = self.node(Expr(ExprKind::Name(result)));
        let variant_path = Path::made(variant, &[], self.0);
        let pat = self.node(Pat(PatIs::Named(NamedPat {
            path: variant_path,
            fields: None,
        })));
        let tested = self.node(Expr(ExprKind::Is(exprs::IsTest { subject, pat })));
        let calls = self.conjoin_calls(calls);
        let then = Id::infix(tested, InfixOp::IMPLIES, calls, Origin::Made, self.0);
        let head = RuleHead {
            name: self.node(rule),
            of: None,
            grade: Grade::MUST,
            by: Some(self.node(fair_base::fixed!(Name, "assumption"))),
            when: None,
            then,
        };
        self.node(Over {
            head: Ok(head),
            under: Vec::new(),
        })
    }

    fn calling_if(
        &mut self,
        rule: Name,
        guard: Option<&NodePath>,
        calls: &Many<NodePath>,
    ) -> Id<RuleDecl> {
        let when = guard.map(|guard| self.reference(guard));
        let then = self.conjoin_calls(calls);
        let head = RuleHead {
            name: self.node(rule),
            of: None,
            grade: Grade::MUST,
            by: None,
            when,
            then,
        };
        self.node(Over {
            head: Ok(head),
            under: Vec::new(),
        })
    }
}
