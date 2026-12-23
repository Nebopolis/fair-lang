//! The conflict walk at its boundary, on the small grammar of
//! `grammar.rs`: a planted conflict of each kind is reported.

use fair_base::Name;
use fair_lang_base::Id;

use crate::{Build, Choice, Entry, Kw, Lit, Origin, Punct, rule};

use super::grammar::{EnumDecl, Expr, Store, comma, enumeration, expr, mark};
use crate::rules::Grammar;
use crate::shape::{Compose, Hole, Ident};
use crate::tree::Many;

#[derive(Choice)]
#[choice(store = Store, shape = ItemShape)]
enum Item {
    #[arm(Ident.skip(mark(Punct::Eq)).then(expr()))]
    Field((Id<Name>, Id<Expr>)),
    #[arm(Ident)]
    Pun(Id<Name>),
}

#[derive(Choice)]
#[choice(store = Store, shape = MaybeShape)]
enum Maybe {
    #[arm(comma().opt())]
    Comma(Option<()>),
    #[arm(mark(Punct::Colon))]
    Colon(()),
}

struct Nest;

impl Build<Store, (Vec<()>, Nest)> for Nest {
    fn build(_: (Vec<()>, Nest), _: Origin, _: &mut Store) -> Nest {
        Nest
    }

    fn pieces(&self, _: &Store) -> (Vec<()>, Nest) {
        (Vec::new(), Nest)
    }
}

// Two arms that both start with a name.
rule! { Items in Store = "ITEMS": Many<Item> => ItemShape.sep(comma()) }
// The `.` of a field also follows the expression, two rules up from it.
rule! { Dotted in Store = "DOTTED": Id<Expr> => expr().skip(mark(Punct::Period)) }
// An arm that may read nothing.
rule! { Nothing in Store = "NOTHING": Maybe => MaybeShape }
// `x + + y` would differ from `x ++ y` by its blank alone.
rule! {
    Doubled in Store = "DOUBLED": (Id<Name>, Id<Name>) =>
        Ident.skip(mark(Punct::Plus)).skip(mark(Punct::Plus)).then(Ident)
}
// A rule that is its own first part: at once, through another rule, and
// after a part that may read nothing.
rule! { Left in Store = "LEFT": () => Hole::<Left>::new().skip(mark(Punct::Times)) }
rule! { LeftA in Store = "LEFT_A": () => Hole::<LeftB>::new().skip(mark(Punct::Plus)) }
rule! { LeftB in Store = "LEFT_B": () => Hole::<LeftA>::new().skip(mark(Punct::Minus)) }
rule! {
    LeftNull in Store = "LEFT_NULL": Nest =>
        comma().rep().then(Hole::<LeftNull>::new()).is::<Nest>()
}
// A token after a line that has lines under it.
rule! { Trailed in Store = "TRAILED": EnumDecl => enumeration().skip(comma()) }
// A case line that starts as a line after the cases does.
rule! {
    Cased in Store = "CASED": fair_syntax::ForkOver<Id<Name>, (), Id<Name>, Id<Name>> =>
        Ident.fork(comma(), Lit::kw(Kw::Subset).before(Ident), Lit::kw(Kw::Subset).before(Ident))
}

fn conflicts<E: Entry>() -> Vec<String> {
    let grammar = Grammar::<E>::of();
    assert!(grammar.checked().is_err(), "{} is checked", E::NAME);
    let grammar = Grammar::<E>::of();
    grammar
        .conflicts()
        .iter()
        .map(ToString::to_string)
        .collect()
}

#[test]
fn a_planted_conflict_of_each_kind_is_reported_with_its_rule() {
    let found = [
        conflicts::<Items>(),
        conflicts::<Dotted>(),
        conflicts::<Nothing>(),
        conflicts::<Doubled>(),
        conflicts::<Left>(),
        conflicts::<LeftA>(),
        conflicts::<LeftNull>(),
        conflicts::<Trailed>(),
        conflicts::<Cased>(),
    ];
    for conflict in found.iter().flatten() {
        println!("{conflict}");
    }
    let expected: [&[&str]; 9] = [
        &[r#"ITEMS: the alternatives `NAME "=" EXPR` and `NAME` both start with NAME"#],
        &[r#"POST: `{"." NAME}` starts with ".", which may also follow it"#],
        &[r#"NOTHING: `[","]` may read nothing where it is chosen by its first token"#],
        &[r#"DOUBLED: "+" and then "+" read as something else when written `++`"#],
        &["LEFT: the rule is its own first part"],
        &["LEFT_A: the rule is its own first part"],
        &[
            r#"LEFT_NULL: `{","}` starts with ",", which may also follow it"#,
            "LEFT_NULL: the rule is its own first part",
        ],
        &[r#"TRAILED: "," follows a line that has lines under it"#],
        &[
            r#"CASED: the alternatives `"subset" NAME` and `"subset" NAME` both start with "subset""#,
        ],
    ];
    assert_eq!(found.each_ref().map(Vec::as_slice), expected);
}
