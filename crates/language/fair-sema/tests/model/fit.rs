//! The one relation between two types, read over a design: what fits, joins and is apart.

use std::collections::BTreeSet;

use fair_base::Name;
use fair_names::language::NodeKind;
use fair_names::layer::Files;
use fair_names::symbols::{AliasId, EnumId, Group as _, RecordId, TypeParamId, UnitId, VariantId};
use fair_types::SignedFiles;
use fair_types::asks::RefineId;
use fair_types::fit::{Answer, Fit};
use fair_types::kind::{Base, Chars, Holes, Infer, NameTarget, OpenTypes, RefTy, TyId, TypeOf};
use fair_types::num::NumBase;

use crate::common::design;

/// The types of the world, in one open arena over the kept types of its design.
struct World {
    types: OpenTypes,
    signed: SignedFiles,
    files: Files,
    pool: Vec<TyId<Infer>>,
    /// The lists and the sets the pool holds.
    lists: BTreeSet<TyId<Infer>>,
    sets: BTreeSet<TyId<Infer>>,
    int: TyId<Infer>,
    g: RecordId,
    w: RecordId,
}

fn name(name: &str) -> Name {
    name.parse::<Name>()
        .ok()
        .unwrap_or_else(|| panic!("{name}"))
}

/// The declarations of the world, each at the top folder: records `a`,
/// `b` that takes from `a`, `c` that takes from `b`, `g[T]`, `h` that
/// takes from `g[int]`, `w[T]` that takes from `g[list[T]]` and `p[Q]`,
/// two enums, two units and two opaque types.
const WORLD: &str = "\
# fair
record a {} where 1 > 0
record b { ...a } where 1 > 0
record c { ...b }
record g[T] {}
record h { ...g[int] }
record w[T] { ...g[list[T]] }
record p[Q] {}
enum e = v1 | v2 | v3
enum f = f1
unit u1
unit u2
type o1
type o2
";

/// Records `a`, `b` that takes from `a`, `c` that takes from `b`,
/// `g[T]`, `h` that takes from `g[int]` and `w[T]` that takes from
/// `g[list[T]]`, two enums, two units, two refinements, a type
/// parameter and the reference types, with every type built of them
/// two forms deep.
#[expect(
    clippy::many_single_char_names,
    reason = "each record, enum and unit is bound by the name the world gives it, in one list"
)]
fn world() -> World {
    let built = design(&[("world.fair", WORLD)]);
    let model = built.modelled();
    let signed = built.signed().clone();
    let files = Files::std(model.parsed().clone());
    let names = signed.names();
    let top = |named: &str| names.reach(&[name(named)]).expect("the world declares it");
    let mut types = signed.open();
    let [a, b, c, g, h, w, p]: [RecordId; 7] = ["a", "b", "c", "g", "h", "w", "p"]
        .map(|named| RecordId::of(top(named)).expect("the world declares a record"));
    let [e, f]: [EnumId; 2] =
        ["e", "f"].map(|named| EnumId::of(top(named)).expect("the world declares an enum"));
    let variants: [VariantId; 3] = names
        .symbols()
        .variants(e)
        .try_into()
        .expect("the first enum has three variants");
    let [u1, u2]: [UnitId; 2] =
        ["u1", "u2"].map(|named| UnitId::of(top(named)).expect("the world declares a unit"));
    // The type parameter of a record no type of the world names.
    let param = |of: RecordId| -> TypeParamId { names.symbols().under::<TypeParamId>(of)[0] };
    let q = param(p);
    let int = types.base(Base::Num(NumBase::Int));
    let (ta, tb) = (types.record(a, Vec::new()), types.record(b, Vec::new()));
    let g_int = types.record(g, vec![int]);
    // The two refinements the records `a` and `b` state.
    let refines: Vec<RefineId> = signed.refined_types().into_keys().collect();
    assert!(refines.len() >= 2, "the world states two refinements");
    let ratio = types.base(Base::Num(NumBase::Ratio));
    let param = types.param(q);
    let mut pool = vec![int, ratio, ta, tb, g_int, param];
    for base in [
        Base::Bool,
        Base::Chars(Chars::Text),
        Base::Chars(Chars::Path),
        Base::Num(NumBase::Time),
        Base::Num(NumBase::Duration),
    ] {
        pool.push(types.base(base));
    }
    pool.extend([c, h].map(|of| types.record(of, Vec::new())));
    pool.extend([ratio, param].map(|arg| types.record(g, vec![arg])));
    pool.push(types.record(w, vec![int]));
    pool.extend([u1, u2].map(|unit| types.quantity(unit)));
    let opaque: [AliasId; 2] =
        ["o1", "o2"].map(|named| AliasId::of(top(named)).expect("the world declares an alias"));
    pool.extend(opaque.map(|of| types.opaque(of)));
    pool.push(types.enumerated(e, Vec::new()));
    pool.push(types.enumerated(f, Vec::new()));
    for only in [&variants[..1], &variants[..2], &variants[2..]] {
        pool.push(types.variants(e, Vec::new(), only.to_vec(), &variants));
    }
    pool.push(types.none());
    pool.push(types.arm(variants[0]));
    let positive = types.refined(int, refines[0]);
    let values_of = |of: RecordId| RefTy::Name(NameTarget::Values([of].into()));
    let references = [
        RefTy::Name(NameTarget::Any),
        values_of(a),
        values_of(b),
        RefTy::Kind([NodeKind::Const].into()),
        RefTy::Kind([NodeKind::Const, NodeKind::Fn].into()),
        RefTy::Condition,
        RefTy::Type(TypeOf::Any),
        RefTy::Type(TypeOf::Is(int)),
        RefTy::Type(TypeOf::Is(positive)),
        RefTy::Template(Holes::Stated),
        RefTy::Template(Holes::Of(ta)),
        RefTy::Template(Holes::Of(tb)),
    ];
    pool.extend(references.map(|of| types.reference(of)));
    let (mut lists, mut sets) = (BTreeSet::new(), BTreeSet::new());
    for depth in 0..2 {
        let from: Vec<TyId<Infer>> = pool.iter().copied().step_by(1 + depth * 9).collect();
        for (place, of) in from.iter().copied().enumerate() {
            let next = from[(place + 1) % from.len()];
            pool.push(types.optional(of));
            let (list, set) = (types.list(of), types.set(of));
            lists.insert(list);
            sets.insert(set);
            pool.push(list);
            pool.push(set);
            pool.push(types.map(int, of));
            pool.push(types.sum([of, next]));
            pool.push(types.refined(of, refines[place % 2]));
        }
    }
    pool.sort_unstable();
    pool.dedup();
    World {
        types,
        signed,
        files,
        pool,
        lists,
        sets,
        int,
        g,
        w,
    }
}

#[test]
fn the_relation_keeps_its_laws_over_every_pair_of_generated_types() {
    let World {
        mut types,
        mut signed,
        files,
        pool,
        lists,
        sets,
        ..
    } = world();
    let reader = signed.reader(&files);
    let (mut fits, mut owed) = (Vec::new(), Vec::new());
    let mut joins = 0_usize;
    for (a, b) in pool.iter().flat_map(|a| pool.iter().map(move |b| (*a, *b))) {
        let relation = reader.relation(&types);
        let fit = relation.fit(a, b);
        let shown = (types.kind(a), types.kind(b));
        assert!(
            a != b || matches!(&fit, Fit::Fits(coercion) if coercion.is_same()),
            "{shown:?}: a type fits itself as it is"
        );
        let apart = relation.apart(a, b);
        assert_eq!(apart, relation.apart(b, a), "apart is the same both ways");
        let stands = match &fit {
            Fit::Fits(_) => Some(&mut fits),
            Fit::Owed(_) => Some(&mut owed),
            // A type that does not fit, or not yet, is no law's subject.
            Fit::No(_) | Fit::Open(_) | Fit::Error(_) => None,
        };
        if let Some(stands) = stands {
            assert_eq!(apart.disjoint(), Ok(false), "{shown:?} fit and are apart");
            assert!(
                !(lists.contains(&a) && sets.contains(&b)),
                "a list fits no set"
            );
            stands.push((a, b));
        }
        let joined = reader.layer().records().join(&mut types, a, b);
        let back = reader.layer().records().join(&mut types, b, a);
        let shown = (types.kind(a), types.kind(b));
        assert_eq!(
            joined.holds(),
            back.holds(),
            "{shown:?}: a join is the same both ways"
        );
        if let Answer::Yes(joined) = joined {
            joins += 1;
            assert_eq!(
                Answer::Yes(joined),
                back,
                "{shown:?}: a join is the same both ways"
            );
            assert!(a != b || joined == a, "{shown:?}: a type joins itself");
            let relation = reader.relation(&types);
            let owed = (relation.fit(a, joined), relation.fit(b, joined));
            assert!(
                owed.0.fits() && owed.1.fits(),
                "{shown:?}: both fit what joins them, with nothing owed: {:?}: {owed:?}",
                types.kind(joined)
            );
        }
    }
    let relation = reader.relation(&types);
    let stand: Vec<(TyId<Infer>, TyId<Infer>)> = fits.iter().chain(&owed).copied().collect();
    let (mut fit_triples, mut owed_triples) = (0_usize, 0_usize);
    for (a, b) in &stand {
        for (_, c) in stand.iter().filter(|(from, _)| from == b) {
            let shown = (types.kind(*a), types.kind(*b), types.kind(*c));
            let carried = match relation.fit(*a, *c) {
                Fit::Fits(_) => &mut fit_triples,
                Fit::Owed(_) => &mut owed_triples,
                Fit::No(_) | Fit::Open(_) | Fit::Error(_) => {
                    panic!("{shown:?}: fit carries through");
                }
            };
            *carried += 1;
        }
    }
    let triples = fit_triples + owed_triples;
    println!(
        "{} types, {} pairs, {} that fit and {} owed, {joins} that join, {triples} triples",
        pool.len(),
        pool.len() * pool.len(),
        fits.len(),
        owed.len()
    );
    assert!(stand.len() > pool.len() && triples > stand.len() && joins > stand.len());
}

#[test]
fn a_variable_leaves_the_answer_open_and_names_what_would_settle_it() {
    let World {
        mut types,
        mut signed,
        files,
        int,
        g,
        w,
        ..
    } = world();
    let mut reader = signed.reader(&files);
    let var = reader.unifier(&mut types).fresh_one();
    let first = types.var_of(var).expect("a variable made is a variable");
    let settles = |open: &mut OpenTypes, have, want| match reader.relation(open).fit(have, want) {
        Fit::Open(waits) => Some((waits.var, waits.against(open))),
        Fit::Fits(_) | Fit::Owed(_) | Fit::No(_) | Fit::Error(_) => None,
    };
    let (have, want) = (types.list(var), types.list(int));
    assert_eq!(settles(&mut types, have, want), Some((first, int)));
    // Under a reference type a variable waits as anywhere.
    let ty = |open: &mut OpenTypes, of| open.reference(RefTy::Type(TypeOf::Is(of)));
    let (have, want) = (ty(&mut types, int), ty(&mut types, var));
    assert_eq!(settles(&mut types, have, want), Some((first, int)));
    // Through a spread with type arguments it waits for the type
    // the record gives, and for no type parameter of the record.
    let (have, want) = (types.record(w, vec![int]), types.record(g, vec![var]));
    let list = types.list(int);
    assert_eq!(settles(&mut types, have, want), Some((first, list)));
}

/// The code and the words of each error of `text`, read after a record
/// `held` and an interface `inc` of one type parameter each.
fn errors(text: &str) -> Vec<(String, String)> {
    let text = format!(
        "# fair\nrecord held[T] {{ size: int }}\ninterface inc[T]\n  op size(n: int) → int\n{text}"
    );
    let built = design(&[("a/x.fair", &text)]);
    (built.diags().into_iter())
        .map(|diag| (diag.code().to_string(), diag.what().to_string()))
        .collect()
}

#[test]
fn what_stands_in_the_type_it_takes_from_is_refused_and_its_comparison_ends() {
    let circles = [
        (
            "record round { ...held[template[held[template[round]]]] }\n\
             fn taken(one: round) → held[template[round]] = one\n",
            "a.round → a.round",
        ),
        (
            "record small { n: int }\n\
             record grown[T] { ...held[template[held[template[grown[grown[T]]]]]] }\n\
             fn taken(one: grown[small]) → held[template[grown[small]]] = one\n",
            "a.grown → a.grown",
        ),
        (
            "type back = held[template[round]]\n\
             record round { ...held[template[back]] }\n\
             fn taken(one: round) → held[template[round]] = one\n",
            "a.round → a.round",
        ),
        (
            "record deep[T = template[held[template[round]]]] { ...held[T] }\n\
             record round { ...deep }\n\
             fn taken(one: round) → held[template[round]] = one\n",
            "a.round → a.round",
        ),
        (
            "record round { ...held[template[held[template[other]]]] }\n\
             record other { ...round }\n\
             fn taken(one: other) → held[template[other]] = one\n",
            "a.round → a.other → a.round",
        ),
        (
            "interface own\n  ...inc[TYPE[inc[TYPE[own]]]]\n\
             fn taken(one: own) → inc[TYPE[own]] = one\n",
            "a.own → a.own",
        ),
        (
            "record round { ...held[TYPE[inc[TYPE[held[TYPE[own]]]]]] }\n\
             interface own\n  ...inc[TYPE[round]]\n\
             fn taken(one: round) → held[TYPE[own]] = one\n",
            "a.round → a.own → a.round",
        ),
    ];
    for (text, circle) in circles {
        let said = errors(text);
        let said: Vec<&str> = (said.iter())
            .filter(|(code, _)| code == "names.cycle")
            .map(|(_, what)| what.as_str())
            .collect();
        assert!(
            matches!(said[..], [one] if one.replace('`', "").ends_with(&format!(": {circle}"))),
            "{text}: {said:?}"
        );
    }
}

#[test]
fn a_type_argument_that_does_not_lead_back_to_the_record_is_taken() {
    let text = "record tree { below: list[tree] }\n\
        record w[T] { ...held[list[T]] }\n\
        record leaf { up: node? }\n\
        record node { ...held[leaf] }\n\
        record deep[T = filled] { ...held[T] }\n\
        record filled { ...deep[int] }\n\
        type early = loose\n\
        record loose[T = late] { v: T }\n\
        type late = list[loose[int]]\n\
        fn counted(one: early) → int = length(one.v)\n\
        fn grown(one: w[w[int]]) → held[list[w[int]]] = one\n\
        fn above(one: node) → held[leaf] = one\n\
        fn written(one: filled) → held[int] = one\n";
    assert_eq!(errors(text), Vec::new());
}

#[test]
fn a_default_that_leads_back_to_its_type_parameter_is_one_error() {
    let circles = [
        (
            "record round[T = list[round]] { n: int }\n",
            "a.round.T → a.round.T",
        ),
        (
            "record round[T = other] { n: int }\nrecord other[T = round] { n: int }\n",
            "a.round.T → a.other.T → a.round.T",
        ),
        (
            "record round[T = back] { n: int }\ntype back = list[round]\n",
            "a.round.T → a.back → a.round.T",
        ),
    ];
    for (text, circle) in circles {
        let said = errors(&format!("{text}fn read(one: round) → int = one.n\n"));
        assert!(
            matches!(&said[..], [(code, what)] if code == "names.cycle"
                && what.replace('`', "").ends_with(&format!(": {circle}"))),
            "{text}: {said:?}"
        );
    }
}

/// The type that states a provision may stand in the arguments it gives the interface.
#[test]
fn a_provision_that_names_its_own_type_is_compared_and_ends() {
    for (stated, asked, codes) in [
        ("TYPE[small]", "TYPE[small]", &[][..]),
        ("TYPE[inc[TYPE[small]]]", "TYPE[small]", &["types.mismatch"]),
        (
            "TYPE[held[inc[TYPE[held[small]]]]]",
            "TYPE[held[small]]",
            &["types.mismatch"],
        ),
        (
            "template[held[inc[template[held[small]]]]]",
            "template[held[small]]",
            &["types.mismatch"],
        ),
    ] {
        let said = errors(&format!(
            "record small {{ n: int }}\n  provides inc[{stated}]\n    op size = 0\n\
             fn taken(one: small) → inc[{asked}] = one\n"
        ));
        let said: Vec<&str> = said.iter().map(|(code, _)| code.as_str()).collect();
        assert_eq!(said, codes, "{stated}");
    }
}

#[test]
fn asks_collects_nested_generic_instantiation_refinements() {
    let text = "\
# fair
record Box[T] { inner: T }
const c: Box[Box[(int where self > 0)]] = Box { inner = Box { inner = 1 } }
";
    let built = design(&[("a/x.fair", text)]);
    let signed = built.signed();
    let names = signed.names();
    let Some(sym) = names.reach(&[name("a"), name("c")]) else {
        panic!("const c should be declared");
    };
    let Some(cid) = fair_names::symbols::ConstId::of(sym) else {
        panic!("c should be a const");
    };
    let Ok(ty) = signed.sigs().of(cid) else {
        panic!("c should have a type");
    };
    let asks = signed.asks(*ty);
    assert_eq!(
        asks.len(),
        1,
        "nested Box[Box[int where self > 0]] must collect the inner refinement ask"
    );
    assert_eq!(
        asks[0].path.len(),
        2,
        "refinement path must traverse both nested Box.inner fields"
    );
}
