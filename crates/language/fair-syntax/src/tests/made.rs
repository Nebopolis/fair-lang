//! A tree made without text is written as text that reads back, with the
//! groups and the bars it needs, or it is refused.

use fair_base::Name;
use fair_lang_base::{Diags, FileId, Id};

use crate::expression::{ExprKind, Valued, exprs};
use crate::forms::{BoundExpr, ConstHead, Decl, DeclIs, Marked, Top, TopLine};
use crate::ops::LogicOp;
use crate::tree::{FileTree, Grows, Line, Origin, Over};
use crate::{BoundTo, Expr, InfixOp, Language, PrefixOp, Spelling, Store, Tokens, ValueExpr};

/// The expression that is the name `name`.
fn named(name: Id<Name>) -> Expr {
    Expr(ExprKind::Name(name))
}

/// The expression that is `op` between `left` and `right`.
fn infix(left: Id<Expr>, op: InfixOp, right: Id<Expr>) -> Expr {
    Expr(ExprKind::Infix(exprs::Infix { left, op, right }))
}

/// The expression that is `op` before `of`.
fn prefix(op: PrefixOp, of: Id<Expr>) -> Expr {
    Expr(ExprKind::Prefix(exprs::Prefix { op, of }))
}

/// The infix operator of the table spelled `spelling`.
fn spelled(spelling: &str) -> InfixOp {
    *(<InfixOp as Tokens>::ALL.iter())
        .find(|op| op.spelling() == spelling)
        .unwrap_or_else(|| panic!("{spelling}"))
}

fn name(store: &mut Store, word: &str) -> Id<Name> {
    let name = word
        .parse::<Name>()
        .ok()
        .unwrap_or_else(|| panic!("{word}"));
    Grows::<Name>::nodes_mut(store).alloc(name, Origin::Made)
}

fn line(is: Top) -> Line<Top> {
    Line::read(is, Origin::Made)
}

/// The line `const c: t = VALUE`.
fn constant(store: &mut Store, value: Id<Expr>) -> Line<Top> {
    let (c, t) = (name(store, "c"), name(store, "t"));
    let ty = Grows::<Expr>::nodes_mut(store).alloc(named(t), Origin::Made);
    let is = BoundTo(BoundExpr::Is(ValueExpr(Valued::Expr(value))));
    let decl = Over {
        head: Ok(ConstHead { name: c, ty, is }),
        under: Vec::new(),
    };
    let decl = Decl(DeclIs::Const(
        Grows::nodes_mut(store).alloc(decl, Origin::Made),
    ));
    line(Top(TopLine::Decl(Marked { vis: None, decl })))
}

#[test]
fn a_tree_made_without_text_is_written_as_text_that_reads_back_or_is_refused() {
    let language = Language::new();
    let mut store = Store::default();
    let a = name(&mut store, "a");
    let mut expr = |node: Expr| Grows::<Expr>::nodes_mut(&mut store).alloc(node, Origin::Made);
    let a = expr(named(a));
    // The groups the grammar requires are written.
    let either = expr(infix(a, spelled("∨"), a));
    let same = expr(infix(a, spelled("="), a));
    let not = expr(prefix(PrefixOp::NOT, same));
    let both = expr(infix(either, InfixOp::from(LogicOp::AND), not));
    // A tree deeper than a line is read, by nesting and by one long row.
    let (mut nested, mut row) = (a, a);
    for _ in 0..20_000 {
        nested = expr(infix(a, spelled("+"), nested));
        row = expr(infix(row, spelled("+"), a));
    }
    let both = constant(&mut store, both);
    let file = FileId::of_design(0);
    let tree = |lines: Vec<Line<Top>>, store: &Store| FileTree {
        file,
        store: store.clone(),
        lines,
        tail: Vec::new(),
    };
    let made = tree(vec![both], &store);
    let written = language.write_tree(&made).unwrap_or_default();
    assert_eq!(written, "# fair\nconst c: t = (a ∨ a) ∧ ¬ (a = a)\n");
    let back = language.read(file, &written);
    assert!(Diags::of(&back).clean());
    assert_eq!(language.write(&back).as_deref(), Ok(&*written));

    for deep in [nested, row] {
        let mut store = store.clone();
        let deep = constant(&mut store, deep);
        assert!(language.write_tree(&tree(vec![deep], &store)).is_err());
    }
}
