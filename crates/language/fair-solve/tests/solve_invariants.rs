//! Integration tests for `fair-solve` E-matching late laws and arithmetic invariants.

use fair_base::OutOfRange;
use fair_lang_base::Rational;
use fair_solve::{
    Answer, BoolS, DEFAULT_BUDGET, Engine, Error, IntS, NotBuilt, Sort, Stated, TimeUnit,
    Unanswered, Unfolds, Unknown,
};

#[derive(Debug)]
struct TestErr(String);

impl std::fmt::Display for TestErr {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<Error> for TestErr {
    fn from(e: Error) -> Self {
        Self(format!("{e:?}"))
    }
}

impl From<NotBuilt> for TestErr {
    fn from(e: NotBuilt) -> Self {
        Self(format!("{e:?}"))
    }
}

impl From<Unknown> for TestErr {
    fn from(e: Unknown) -> Self {
        Self(format!("{e:?}"))
    }
}

impl From<Unanswered> for TestErr {
    fn from(e: Unanswered) -> Self {
        Self(format!("{e:?}"))
    }
}

impl From<OutOfRange> for TestErr {
    fn from(e: OutOfRange) -> Self {
        Self(format!("{e:?}"))
    }
}

#[test]
fn late_watched_forall_law_matches_earlier_terms() -> Result<(), TestErr> {
    Engine::<&'static str>::with(|e, asks| {
        let family = e.family();
        let f = e.function(family, &[Sort::INT], IntS);
        let a = e.var(IntS, "a");
        let fa = e.apply(f, &[a.into()])?;
        let one = e.int(1);
        let two = e.int(2);

        // First solve with `f(a)` already entered, before watching the quantified law.
        let fa_eq_two = e.same(fa, two)?;
        let fa_ne_two = e.not(fa_eq_two);
        let first_goal = e.closed(fa_ne_two)?;
        let _ = e.prove(&asks, &[], first_goal, &mut ());

        // Watch `forall x. f(x) = 1` AFTER `f(a)` already entered `Instances::terms`.
        let (law, ()) = Engine::law(e, &[], Unfolds::Every, &[Sort::INT], |e, vars| {
            let x = vars[0];
            let fx = e.apply(f, &[x])?;
            let holds = e.same(fx, one)?;
            let triggers = vec![vec![fx.into()]];
            Ok::<_, TestErr>((Stated { holds, triggers }, ()))
        })?;
        let given = [e.closed(law)?];
        let fa_eq_one = e.same(fa, one)?;
        let goal = e.closed(fa_eq_one)?;
        let answer = e.prove(&asks, &given, goal, &mut ());
        assert!(
            matches!(answer, Answer::Proved(_)),
            "late-watched law should match earlier term f(a), got {answer:?}"
        );
        Ok(())
    })
}

#[test]
fn time_unit_and_basic_proving_and_refutation_invariants() -> Result<(), TestErr> {
    assert!(TimeUnit::fitting([Rational::from(1), Rational::from(60)]).is_ok());

    Engine::<&'static str>::with(|e, asks| {
        let x = e.var(IntS, "x");
        let y = e.var(IntS, "y");
        let zero = e.int(0);
        let two = e.int(2);
        let ten = e.int(10);

        // Proved: x > 0 && y > 0 => x + y >= 2 over ints.
        let lt_x = e.lt(zero, x)?;
        let lt_y = e.lt(zero, y)?;
        let x_pos = e.closed(lt_x)?;
        let y_pos = e.closed(lt_y)?;
        let sum = e.add(x, y)?;
        let le_sum = e.le(two, sum)?;
        let ge_two = e.closed(le_sum)?;
        let proved = e.prove(&asks, &[x_pos, y_pos], ge_two, &mut ());
        assert!(matches!(proved, Answer::Proved(_)), "{proved:?}");

        // Refuted: x > 0 => x > 10 (counterexample x = 1).
        let lt_ten = e.lt(ten, x)?;
        let gt_ten = e.closed(lt_ten)?;
        let refuted = e.prove(&asks, &[x_pos], gt_ten, &mut ());
        assert!(matches!(refuted, Answer::Refuted(_)), "{refuted:?}");
        Ok(())
    })
}

#[test]
fn incremental_question_preserves_unsat_core_and_shared_budget() -> Result<(), TestErr> {
    Engine::<&'static str>::with(|e, asks| {
        let x = e.var(IntS, "x");
        let y = e.var(IntS, "y");
        let z = e.var(IntS, "z");
        let zero = e.int(0);
        let five = e.int(5);
        let ten = e.int(10);

        let t0 = e.lt(zero, z)?;
        let t1 = e.le(five, x)?;
        let t2 = e.le(five, y)?;
        let g0 = e.closed(t0)?; // irrelevant given (idx 0)
        let g1 = e.closed(t1)?; // needed (idx 1)
        let g2 = e.closed(t2)?; // needed (idx 2)
        let sum = e.add(x, y)?;
        let t_goal = e.le(ten, sum)?;
        let goal = e.closed(t_goal)?;

        let mut q = e.question(&asks, &[g0, g1], goal, DEFAULT_BUDGET)?;
        let first = q.check(&mut *e, &mut (), Some(DEFAULT_BUDGET / 16));
        assert!(
            matches!(first, Answer::Refuted(_)),
            "expected model: {first:?}"
        );
        let after_first = q.remaining_budget();
        assert!(
            after_first < DEFAULT_BUDGET,
            "work should deduct from shared budget"
        );

        q.add_givens(&mut *e, &[g2])?;
        let second = q.check(&mut *e, &mut (), None);
        let Answer::Proved(used) = second else {
            panic!("expected proof after adding g2, got {second:?}");
        };
        assert!(
            used.contains(&1) && used.contains(&2),
            "core should name 1 and 2: {used:?}"
        );
        assert!(
            !used.contains(&0),
            "core should exclude irrelevant given 0: {used:?}"
        );
        assert!(q.remaining_budget() <= after_first);
        Ok(())
    })
}

#[test]
fn multi_pattern_semi_naive_ematching_joins_late_arriving_terms() -> Result<(), TestErr> {
    Engine::<&'static str>::with(|e, asks| {
        let fam_f = e.family();
        let fam_g = e.family();
        let fn_f = e.function(fam_f, &[Sort::INT], IntS);
        let fn_g = e.function(fam_g, &[Sort::INT], IntS);
        let arg_a = e.var(IntS, "a");
        let arg_b = e.var(IntS, "b");
        let fa = e.apply(fn_f, &[arg_a.into()])?;
        let gb = e.apply(fn_g, &[arg_b.into()])?;
        let one = e.int(1);
        let two = e.int(2);

        // forall x, y. trigger [f(x), g(y)] => f(x) + g(y) >= 3
        let (law, ()) = Engine::law(
            e,
            &[],
            Unfolds::Every,
            &[Sort::INT, Sort::INT],
            |e, vars| {
                let fx = e.apply(fn_f, &[vars[0]])?;
                let gy = e.apply(fn_g, &[vars[1]])?;
                let sum = e.add(fx, gy)?;
                let three = e.int(3);
                let holds = e.le(three, sum)?;
                let triggers = vec![vec![fx.into(), gy.into()]];
                Ok::<_, TestErr>((Stated { holds, triggers }, ()))
            },
        )?;
        let g_law = e.closed(law)?;
        let t_fa = e.le(fa, one)?;
        let t_gb = e.le(gb, one)?;
        let t_goal = e.same(one, two)?;
        let g_fa = e.closed(t_fa)?;
        let g_gb = e.closed(t_gb)?;
        let goal = e.closed(t_goal)?;

        let mut question = e.question(&asks, &[g_law, g_fa], goal, DEFAULT_BUDGET)?;
        let first = question.check(&mut *e, &mut (), None);
        assert!(
            matches!(first, Answer::Refuted(_)),
            "only f(a) present: {first:?}"
        );

        // Now add g(b) incrementally; semi-naive E-matching must join old f(a) with new g(b).
        question.add_givens(&mut *e, &[g_gb])?;
        let second = question.check(&mut *e, &mut (), None);
        assert!(
            matches!(second, Answer::Proved(_)),
            "joining old f(a) with new g(b) must contradict f(a)<=1 && g(b)<=1: {second:?}"
        );
        Ok(())
    })
}

#[test]
fn make_constructor_disjointness_and_injectivity() -> Result<(), TestErr> {
    Engine::<&'static str>::with(|e, asks| {
        let sort = e.opaque_sort();
        let tag_fam = e.family();
        let val_fam = e.family();
        let tag = e.function(tag_fam, &[Sort::from(sort)], BoolS);
        let val = e.function(val_fam, &[Sort::from(sort)], Sort::INT);
        e.data(
            sort,
            &fair_solve::Data::Either {
                tag,
                variants: [vec![], vec![val]],
            },
        )?;
        let x = e.var(IntS, "x");
        let y = e.var(IntS, "y");
        let empty = e.make(sort, 0, &[])?;
        let some_x = e.make(sort, 1, &[x.into()])?;
        let some_y = e.make(sort, 1, &[y.into()])?;

        let disjoint = e.same(empty, some_x)?;
        assert_eq!(e.const_truth(disjoint), Some(false));

        let same_box = e.same(some_x, some_y)?;
        let same_xy = e.same(x, y)?;
        let g = e.closed(same_box)?;
        let goal = e.closed(same_xy)?;
        let ans = e.prove(&asks, &[g], goal, &mut ());
        assert!(matches!(ans, Answer::Proved(_)), "{ans:?}");
        Ok(())
    })
}

#[test]
fn a_value_made_of_what_a_value_reads_as_is_that_value() -> Result<(), TestErr> {
    Engine::<&'static str>::with(|e, asks| {
        let (sort, item) = (e.opaque_sort(), e.opaque_sort());
        let (tagged, valued) = (e.family(), e.family());
        let tag = e.function(tagged, &[Sort::from(sort)], BoolS);
        let val = e.function(valued, &[Sort::from(sort)], Sort::from(item));
        e.data(
            sort,
            &fair_solve::Data::Either {
                tag,
                variants: [vec![], vec![val]],
            },
        )?;
        let held = e.var(sort, "held");
        let is_some = e.apply(tag, &[held.into()])?;
        let (is_some, never) = (e.closed(is_some)?, e.truth(false));
        let never = e.closed(never)?;
        let Answer::Refuted(model) = e.prove(&asks, &[is_some], never, &mut ()) else {
            return Err(TestErr("a value with a field is one".to_owned()));
        };
        // The model says nothing of the field.
        let read = e.apply(val, &[held.into()])?;
        let made = e.make(sort, 1, &[read])?;
        let same = e.same(made, held)?;
        assert!(e.read(&model, same)?);
        Ok(())
    })
}

#[test]
fn what_a_model_is_asked_the_value_of_counts_as_work() -> Result<(), TestErr> {
    Engine::<&'static str>::with(|e, asks| {
        let family = e.family();
        let f = e.function(family, &[Sort::INT], IntS);
        let (low, high) = (e.int(0), e.int(59));
        let range = e.range(low, high);
        let zero = e.int(0);
        // Each model is asked the sum of each three members.
        let sums = Engine::every(e, range, |e, x| {
            Engine::every(e, range, |e, y| {
                Engine::every(e, range, |e, z| {
                    let mut sum = zero;
                    for one in [x, y, z] {
                        sum = e.add(sum, one.narrow().expect("an int"))?;
                    }
                    Ok::<_, TestErr>(e.le(zero, sum)?)
                })
            })
        })?;
        let one = e.int(1);
        let above = Engine::every(e, range, |e, x| {
            let there = e.apply(f, &[x])?;
            Ok::<_, TestErr>(e.le(one, there)?)
        })?;
        let never = e.truth(false);
        let given = [e.closed(sums)?, e.closed(above)?];
        let never = e.closed(never)?;
        let (answer, _) = e.prove_budget(&asks, &given, never, &mut (), DEFAULT_BUDGET);
        assert!(matches!(answer, Answer::Refuted(_)), "{answer:?}");
        let (answer, _) = e.prove_budget(&asks, &given, never, &mut (), 20_000);
        assert!(matches!(answer, Answer::Unanswered(_)), "{answer:?}");
        Ok(())
    })
}

#[test]
fn set_algebra_and_literal_size_rewrites() -> Result<(), TestErr> {
    Engine::<&'static str>::with(|e, asks| {
        let sets = e.set_sort(Sort::INT);
        let s = e.var(sets, "s");
        let a = e.var(IntS, "a");
        let b = e.var(IntS, "b");
        let empty = e.set_of(sets, &[])?;
        let single_a = e.set_of(sets, &[a.into()])?;
        let single_b = e.set_of(sets, &[b.into()])?;

        assert_eq!(e.union(s, empty)?, s);
        assert_eq!(e.without(s, s)?, empty);
        assert_eq!(
            e.union(single_a, single_b)?,
            e.set_of(sets, &[a.into(), b.into()])?
        );
        let zero = e.int(0);
        let one = e.int(1);
        let two = e.int(2);
        assert_eq!(e.size(empty), zero);
        assert_eq!(e.size(single_a), one);

        // size({a, b}) == 2 implies a != b without triggering Nth witnesses.
        let pair = e.set_of(sets, &[a.into(), b.into()])?;
        let sz_pair = e.size(pair);
        let is_two = e.same(sz_pair, two)?;
        let eq_ab = e.same(a, b)?;
        let neq_ab = e.not(eq_ab);
        let g = e.closed(is_two)?;
        let goal = e.closed(neq_ab)?;
        let ans = e.prove(&asks, &[g], goal, &mut ());
        assert!(matches!(ans, Answer::Proved(_)), "{ans:?}");

        // Equality s == {} with a in s must prove UNSAT cleanly without OpMember loops.
        let s_empty = e.same(s, empty)?;
        let a_in_s = e.member(a.into(), s)?;
        let g1 = e.closed(s_empty)?;
        let g2 = e.closed(a_in_s)?;
        let absurd = e.truth(false);
        let g_absurd = e.closed(absurd)?;
        let ans_empty = e.prove(&asks, &[g1, g2], g_absurd, &mut ());
        assert!(matches!(ans_empty, Answer::Proved(_)), "{ans_empty:?}");
        Ok(())
    })
}

#[test]
fn sort_universe_positive_instantiation_soundness() -> Result<(), TestErr> {
    Engine::<&'static str>::with(|e, asks| {
        let sort = e.opaque_sort();
        let fam_valid = e.family();
        let fam_prop = e.family();
        let valid = e.function(fam_valid, &[Sort::from(sort)], BoolS);
        let prop = e.function(fam_prop, &[Sort::from(sort)], BoolS);
        let sets = e.set_sort(Sort::from(sort));
        let univ = e.var(sets, "univ");
        let (univ, [all_given, all_holds], ()) = Engine::sort_universe(e, univ, |e, v| {
            let t = e.truth(true);
            let ok = e.apply(valid, &[v])?;
            Ok::<_, TestErr>(([t, ok], ()))
        })?;
        let all_not_prop = Engine::every(e, univ, |e, v| {
            let p = e.apply(prop, &[v])?;
            Ok::<_, TestErr>(e.not(p))
        })?;

        let x = e.var(sort, "x");
        let valid_x = e.apply(valid, &[x.into()])?;
        let prop_x = e.apply(prop, &[x.into()])?;
        let absurd = e.truth(false);

        let g_given = e.closed(all_given)?;
        let g_holds = e.closed(all_holds)?;
        let g_univ_prop = e.closed(all_not_prop)?;
        let g_valid_x = e.closed(valid_x)?;
        let g_prop_x = e.closed(prop_x)?;
        let goal = e.closed(absurd)?;

        // When valid(x) and prop(x) hold, forall v in univ. !prop(v) must be UNSAT.
        let proved = e.prove(
            &asks,
            &[g_given, g_holds, g_univ_prop, g_valid_x, g_prop_x],
            goal,
            &mut (),
        );
        assert!(matches!(proved, Answer::Proved(_)), "{proved:?}");

        // When !valid(x) and prop(x) hold, x is outside univ so it must stay SAT.
        let not_valid_x = e.not(valid_x);
        let g_not_valid_x = e.closed(not_valid_x)?;
        let refuted = e.prove(
            &asks,
            &[g_given, g_holds, g_univ_prop, g_not_valid_x, g_prop_x],
            goal,
            &mut (),
        );
        assert!(matches!(refuted, Answer::Refuted(_)), "{refuted:?}");

        // Nested: forall d in outer_set. forall v in univ. !rel(d, v) must still
        // instantiate outer_set at d and univ at x even when univ starts empty.
        let fam_rel = e.family();
        let rel = e.function(fam_rel, &[Sort::INT, Sort::from(sort)], BoolS);
        let int_sets = e.set_sort(Sort::INT);
        let d = e.var(IntS, "d");
        let outer = e.var(int_sets, "outer");
        let d_in_outer = e.member(d.into(), outer)?;
        let nested = Engine::every(e, outer, |e, dv| {
            Engine::every(e, univ, |e, xv| {
                let r = e.apply(rel, &[dv, xv])?;
                Ok::<_, TestErr>(e.not(r))
            })
        })?;
        let rel_dx = e.apply(rel, &[d.into(), x.into()])?;
        let g_d_in_outer = e.closed(d_in_outer)?;
        let g_nested = e.closed(nested)?;
        let g_rel_dx = e.closed(rel_dx)?;
        let proved_nested = e.prove(
            &asks,
            &[
                g_given,
                g_holds,
                g_d_in_outer,
                g_nested,
                g_valid_x,
                g_rel_dx,
            ],
            goal,
            &mut (),
        );
        assert!(
            matches!(proved_nested, Answer::Proved(_)),
            "{proved_nested:?}"
        );
        Ok(())
    })
}

#[test]
fn nested_sort_universe_instantiates_outer_universe() -> Result<(), TestErr> {
    Engine::<&'static str>::with(|e, asks| {
        let int_sets = e.set_sort(Sort::INT);
        let int_u1 = e.var(int_sets, "int_u1");
        let int_u2 = e.var(int_sets, "int_u2");
        let (int_u1, [u1_g, u1_h], ()) = Engine::sort_universe(e, int_u1, |e, _| {
            let t = e.truth(true);
            Ok::<_, TestErr>(([t, t], ()))
        })?;
        let (int_u2, [u2_g, u2_h], ()) = Engine::sort_universe(e, int_u2, |e, _| {
            let t = e.truth(true);
            Ok::<_, TestErr>(([t, t], ()))
        })?;
        let all_eq = Engine::every(e, int_u1, |e, xv| {
            Engine::every(e, int_u2, |e, yv| e.same(xv, yv))
        })?;
        let a = e.var(Sort::INT, "a");
        let b = e.var(Sort::INT, "b");
        let same_ab = e.same(a, b)?;
        let distinct_ab = e.not(same_ab);
        let false_lit = e.truth(false);
        let goal = e.closed(false_lit)?;
        let ans_nested_univ = e.prove(
            &asks,
            &[
                e.closed(u1_g)?,
                e.closed(u1_h)?,
                e.closed(u2_g)?,
                e.closed(u2_h)?,
                e.closed(all_eq)?,
                e.closed(distinct_ab)?,
            ],
            goal,
            &mut (),
        );
        assert!(
            matches!(ans_nested_univ, Answer::Proved(_)),
            "nested SortUniverse must instantiate outer universe: {ans_nested_univ:?}"
        );
        Ok(())
    })
}

#[test]
fn a_law_at_any_sort_ranges_over_every_value_of_the_sort_it_is_stated_at() -> Result<(), TestErr> {
    Engine::<&'static str>::with(|e, asks| {
        let param = e.opaque_sort();
        let marking = e.family();
        let mark = e.function(marking, &[Sort::from(param)], BoolS);
        let sets = e.set_sort(Sort::from(param));
        let univ = e.var(sets, "univ");
        // One that is marked is every value of its sort.
        let (law, ()) = Engine::law(
            e,
            &[param],
            Unfolds::Reached,
            &[Sort::from(param)],
            |e, vars| {
                let x = vars[0];
                let (univ, [given, holds], ()) = Engine::sort_universe(e, univ, |e, _| {
                    let t = e.truth(true);
                    Ok::<_, TestErr>(([t, t], ()))
                })?;
                let one = Engine::every(e, univ, |e, y| e.same(y, x))?;
                let marked = e.apply(mark, &[x])?;
                let all = e.and(&[given, holds, one]);
                let holds = e.implies(marked, all);
                let triggers = vec![vec![marked.into()]];
                Ok::<_, TestErr>((Stated { holds, triggers }, ()))
            },
        )?;
        let mark_int = e.function(marking, &[Sort::INT], BoolS);
        let a = e.var(IntS, "a");
        let b = e.var(IntS, "b");
        let marked = e.apply(mark_int, &[a.into()])?;
        let same = e.same(a, b)?;
        let (law, same) = (e.closed(law)?, e.closed(same)?);
        let given = [law, e.closed(marked)?];
        let mut question = e.question(&asks, &given, same, DEFAULT_BUDGET)?;
        // A model owes only what the question reads, until none is taken.
        let mut answer = question.check(&mut *e, &mut (), None);
        if matches!(answer, Answer::Refuted(_)) && question.take_no_model() {
            answer = question.check(&mut *e, &mut (), None);
        }
        assert!(matches!(answer, Answer::Proved(_)), "{answer:?}");
        assert!(!question.take_no_model(), "it took none already");

        let alone = e.prove(&asks, &[law], same, &mut ());
        assert!(matches!(alone, Answer::Refuted(_)), "{alone:?}");
        Ok(())
    })
}

#[test]
fn data_extensionality_never_collapses_seq_fields_or_nested_data() -> Result<(), TestErr> {
    Engine::<&'static str>::with(|e, asks| {
        // Counterexample A: record R { s: Seq[Int] }, uninterpreted f: R -> Int, f(a) = 1 && f(b) = 2.
        let int_seq = e.seq_sort(Sort::INT);
        let leaf_sort = e.opaque_sort();
        let seq_fam = e.family();
        let get_s = e.function(
            seq_fam,
            &[Sort::from(leaf_sort)],
            fair_solve::Sorted::sort(int_seq),
        );
        e.data(leaf_sort, &fair_solve::Data::Record(vec![get_s]))?;
        let fam_f = e.family();
        let f_fn = e.function(fam_f, &[Sort::from(leaf_sort)], IntS);
        let ra = e.var(leaf_sort, "ra");
        let rb = e.var(leaf_sort, "rb");
        let fa = e.apply(f_fn, &[ra.into()])?;
        let fb = e.apply(f_fn, &[rb.into()])?;
        let one = e.int(1);
        let two = e.int(2);
        let fa_is_one = e.same(fa, one)?;
        let fb_is_two = e.same(fb, two)?;
        let false_lit = e.truth(false);
        let g1 = e.closed(fa_is_one)?;
        let g2 = e.closed(fb_is_two)?;
        let absurd = e.closed(false_lit)?;
        let ans_a = e.prove(&asks, &[g1, g2], absurd, &mut ());
        let Answer::Refuted(model_a) = ans_a else {
            panic!("expected SAT model for f(ra)=1 && f(rb)=2, got {ans_a:?}");
        };
        assert_ne!(
            e.value(&model_a, ra.into())?,
            e.value(&model_a, rb.into())?,
            "ra and rb with f(ra)=1 != f(rb)=2 must not collapse to identical Data values"
        );

        // Counterexample B: record Outer { xs: Seq[Leaf] }, record Leaf { s: Seq[Int] },
        // a != b && xs(a) = [r1] && xs(b) = [r2].
        let leaf_seq = e.seq_sort(Sort::from(leaf_sort));
        let outer_sort = e.opaque_sort();
        let items_fam = e.family();
        let get_xs = e.function(
            items_fam,
            &[Sort::from(outer_sort)],
            fair_solve::Sorted::sort(leaf_seq),
        );
        e.data(outer_sort, &fair_solve::Data::Record(vec![get_xs]))?;
        let outer_a = e.var(outer_sort, "outer_a");
        let outer_b = e.var(outer_sort, "outer_b");
        let leaf_a = e.var(leaf_sort, "leaf_a");
        let leaf_b = e.var(leaf_sort, "leaf_b");
        let xs_a = e.list(leaf_seq, &[leaf_a.into()])?;
        let xs_b = e.list(leaf_seq, &[leaf_b.into()])?;
        let made_a = e.make(outer_sort, 0, &[xs_a.into()])?;
        let made_b = e.make(outer_sort, 0, &[xs_b.into()])?;
        let eq_a = e.same(outer_a, made_a)?;
        let eq_b = e.same(outer_b, made_b)?;
        let eq_outer = e.same(outer_a, outer_b)?;
        let neq_ab = e.not(eq_outer);
        let ans_b = e.prove(
            &asks,
            &[e.closed(eq_a)?, e.closed(eq_b)?, e.closed(neq_ab)?],
            absurd,
            &mut (),
        );
        let Answer::Refuted(model_b) = ans_b else {
            panic!("expected SAT model for nested Seq[Data] disequality, got {ans_b:?}");
        };
        assert_ne!(
            e.value(&model_b, outer_a.into())?,
            e.value(&model_b, outer_b.into())?,
            "outer_a != outer_b with Seq[Data] field must not collapse to identical Data values"
        );
        Ok(())
    })
}

#[test]
fn lowering_respects_work_budget_instead_of_running_unbounded() -> Result<(), TestErr> {
    Engine::<usize>::with(|e, asks| {
        let family = e.family();
        let f = e.function(family, &[Sort::INT], IntS);
        let zero = e.int(0);
        let mut givens = Vec::new();
        for i in 0..64 {
            let v = e.var(IntS, i);
            let fv = e.apply(f, &[v.into()])?;
            let eq = e.same(fv, zero)?;
            givens.push(e.closed(eq)?);
        }
        let goal_var = e.var(IntS, 999);
        let goal_eq = e.same(goal_var, zero)?;
        let goal = e.closed(goal_eq)?;

        // Opening a question whose lowering exceeds the tiny budget stops with Limit::Search.
        let tiny_open = e.question(&asks, &givens, goal, 100);
        let Err(Unanswered::Withheld(why)) = tiny_open else {
            panic!("expected search limit during initial lowering");
        };
        assert!(why.is_search_limit(), "expected Limit::Search, got {why:?}");

        // `prove_budget` accounts for work spent during failed lowering instead of refunding it.
        let (answer, remaining) = e.prove_budget(&asks, &givens, goal, &mut (), 100);
        assert!(
            matches!(answer, Answer::Unanswered(Unanswered::Withheld(u)) if u.is_search_limit()),
            "expected search limit, got {answer:?}"
        );
        assert_eq!(
            remaining, 0,
            "lowering exhaustion must consume budget rather than refunding it"
        );

        // `add_givens` also charges lowering against the shared question budget.
        let mut q = e.question(&asks, &givens[..1], goal, 500)?;
        let after_open = q.remaining_budget();
        assert!(after_open < 500, "initial lowering should spend budget");
        let add_res = q.add_givens(&mut *e, &givens[1..]);
        let Err(Unanswered::Withheld(why)) = add_res else {
            panic!("expected search limit during add_givens lowering");
        };
        assert!(why.is_search_limit(), "expected Limit::Search, got {why:?}");
        assert_eq!(q.remaining_budget(), 0);
        Ok(())
    })
}

#[test]
fn congruence_cascade_deduplicates_due_work_and_proves_cleanly() -> Result<(), TestErr> {
    Engine::<usize>::with(|e, asks| {
        let family = e.family();
        let f = e.function(family, &[Sort::INT, Sort::INT], IntS);
        let xs: Vec<_> = (0..16).map(|i| e.var(IntS, i)).collect();
        let mut givens = Vec::new();
        for pair in xs.windows(2) {
            let eq = e.same(pair[0], pair[1])?;
            givens.push(e.closed(eq)?);
        }
        // Build a fan of shared applications whose arguments all collapse into one class.
        let mut apps = Vec::new();
        for i in 0..15 {
            let a = e.apply(f, &[xs[i].into(), xs[i + 1].into()])?;
            apps.push(a);
        }
        let first_eq_last = e.same(apps[0], apps[apps.len() - 1])?;
        let goal = e.closed(first_eq_last)?;
        let (answer, remaining) = e.prove_budget(&asks, &givens, goal, &mut (), 200_000);
        assert!(
            matches!(answer, Answer::Proved(_)),
            "congruence chain should prove cleanly, got {answer:?}"
        );
        assert!(
            remaining < 200_000 && remaining > 150_000,
            "remaining={remaining}"
        );
        Ok(())
    })
}

#[test]
fn mid_lowering_step_cap_abort_rebuilds_cleanly_without_unsound_refutation() -> Result<(), TestErr>
{
    Engine::<usize>::with(|e, asks| {
        // Implication `p => (q1 && q2 && ... && q32 && !q1)` with `p` true.
        // Initial lowering defers the conjunction in a single `Wait`; waking it inside
        // `search.enter` needs >128 work units, so a small `step_cap` aborts mid-lowering
        // in both `Owing::Read` (triggering promotion rebuild) and `Owing::Every` (leaving
        // `q.is_poisoned() == true`). Re-checking with full remaining budget must rebuild
        // cleanly and still prove the contradiction instead of returning an unsound `Refuted`.
        let p = e.var(BoolS, 0);
        let not_p = e.not(p);
        let mut conj_parts: Vec<_> = (1..=32).map(|i| e.var(BoolS, i)).collect();
        conj_parts.push(e.not(conj_parts[0]));
        let rhs = e.and(&conj_parts);
        let imp = e.or(&[not_p, rhs]);
        let givens = [e.closed(p)?, e.closed(imp)?];
        let absurd = e.truth(false);
        let goal = e.closed(absurd)?;

        let mut q = e.question(&asks, &givens, goal, 200_000)?;
        let first = q.check(&mut *e, &mut (), Some(80));
        assert!(
            matches!(first, Answer::Unanswered(Unanswered::Withheld(u)) if u.is_search_limit()),
            "tight step cap must hit Limit::Search during lazy lowering: {first:?}"
        );
        assert!(
            q.is_poisoned(),
            "mid-lowering step cap abort must mark the session poisoned for rebuild"
        );
        assert!(q.remaining_budget() > 100_000);
        // Subsequent check with full remaining budget rebuilds the poisoned session and proves.
        let second = q.check(&mut *e, &mut (), None);
        assert!(
            matches!(second, Answer::Proved(_)),
            "after mid-lowering abort, rebuild must prove the contradiction: {second:?}"
        );
        Ok(())
    })
}
