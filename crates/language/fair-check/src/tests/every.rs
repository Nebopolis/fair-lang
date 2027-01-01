//! A quantifier over every value of a type, and a test for a type. Of a type
//! parameter, they read what the parameter stands for at a call, and a
//! quantifier in what a function of any type promises ranges over every value.
//! Of a record of std, it ranges over every value, and over the design's own
//! where it asks for the declared ones.

use super::binders::{breaking, found};
use crate::codes::ModelCode;

/// A type whose values are some of another's, a function that asks of every
/// value of its type parameter, and rules on it at both types.
const FULL: &str = "\
enum Colour = red | green | blue
type Cool = Colour where self ≠ red
record Coat { of: Cool }
fn full[T](xs: set[T]) → bool = ∀ x ∈ T · x ∈ xs
fn left[T](xs: set[T]) → bool = ¬ full(xs)
";

#[test]
fn a_type_parameter_ranges_over_the_values_of_what_it_stands_for() {
    let text = format!(
        "{FULL}\
        rule r_two_cool must then ∀ xs ∈ set[Cool] · green ∈ xs ∧ blue ∈ xs ⇒ full(xs)\n\
        rule r_two_coats must then full({{ Coat {{ of = green }}, Coat {{ of = blue }} }})\n\
        rule r_not_two_colours must then ∀ xs ∈ set[Colour] · red ∉ xs ⇒ left(xs)\n\
        rule r_two_cool_break must then ∀ xs ∈ set[Cool] · green ∈ xs ∧ blue ∈ xs ⇒ left(xs)\n\
        rule r_two_colours_break must then ∀ xs ∈ set[Colour] · red ∉ xs ⇒ full(xs)\n",
    );
    let breaks = ["r_two_cool_break", "r_two_colours_break"];
    assert_eq!(found(&text), breaking(&breaks));
}

#[test]
fn a_function_that_reads_its_types_is_another_function_at_each() {
    let text = format!(
        "use std.model\n{FULL}\
        type Green = Coat where self.of = green\n\
        Coat worn {{ of = blue }}\n\
        fn none_yet[T](xs: set[T]) → bool = xs = {{}} ∧ model.declared(T) = {{}}\n\
        rule r_one must then ∀ xs ∈ set[Cool] · ∀ ys ∈ set[Colour] · xs = ys ⇒ (full(xs) ⇔ full(ys))\n\
        rule r_two must then ∀ xs ∈ set[Cool] · ∀ ys ∈ set[Colour] · xs = ys ⇒ (left(xs) ⇔ left(ys))\n\
        rule r_three must then ∀ xs ∈ set[Green] · ∀ ys ∈ set[Coat] · xs = ys ⇒ (none_yet(xs) ⇔ none_yet(ys))\n",
    );
    assert_eq!(found(&text), breaking(&["r_one", "r_two", "r_three"]));
}

/// `counts` gives its value by a body that calls it again, and `tells` by what it promises.
/// `int` and `small` have values of one form, and `int ∪ text` is one type in either order.
#[test]
fn a_function_that_tests_for_its_types_is_another_function_at_each() {
    let text = "\
type small = int where self ≤ 10
type either = int ∪ text
fn counts[T, U](xs: list[(T ∪ U)]) → int
  | [] → 0
  | [@x, ...@rest] → (match x | ∈ T → 1 | _ → 0) + counts[T, U](rest)
fn tells[T, U](x: (T ∪ U)) → bool ∈ bool where self ⇒ x ∈ T
  via met_by { answer = false }
rule r_order must then ∀ xs ∈ list[either] · counts[int, text](xs) = counts[text, int](xs)
rule r_narrower must then ∀ xs ∈ list[int] · counts[small, int](xs) = counts[int, small](xs)
rule r_number must then ∀ n ∈ int · counts[int, text]([n]) = 1 ∧ counts[text, int]([n]) = 0
fn same(x: either) → bool = tells[int, text](x) = tells[text, int](x)
  rule r_promised must then result
fn both(x: either) → bool = tells[int, text](x) ∧ tells[text, int](x)
  rule r_not_both must then ¬ result
fn has_all[T](xs: set[T]) → bool ∈ bool where self ⇔ (∀ x ∈ T · x ∈ xs)
fn alike(xs: set[(bool where self)]) → bool = has_all[(bool where self)](xs) ⇔ has_all[bool](xs)
  rule r_ranged must then result
";
    let breaks = ["r_order", "r_narrower", "r_promised", "r_ranged"];
    assert_eq!(found(text), breaking(&breaks));
}

/// Of nothing, `make` and `least` promise no more than a value of `T`, and `count_of` never
/// says what its count rests on. `first` is computed.
#[test]
fn a_function_that_no_body_gives_may_give_another_value_at_each_type() {
    let text = "\
type low = int where self ≤ 10
type high = int where self ≥ 20
fn make[T](xs: list[T]) → T ∈ T where xs = [] ∨ self ∈ xs
fn made(n: int) → bool = make[low]([]) < make[high]([]) ∧ n > 0
  rule r_lower must when n > 0 then result
  rule r_not_lower must then ¬ result
fn least[T](xs: set[T]) → T
  rule is_one must when xs ≠ {} then result ∈ xs
fn wraps[T](xs: set[T]) → T = least(xs)
fn alike(xs: set[low]) → bool = wraps[low](xs) = wraps[int](xs)
  rule r_one_member must when length(xs) = 1 then result
  rule r_no_member must when xs = {} then result
fn count_of[T](xs: set[T]) → int ∈ int where self ≥ 0
fn counts(xs: set[low]) → bool = count_of[low](xs) = count_of[int](xs)
  rule r_one_count must then result
fn counted(xs: set[low]) → int = count_of[low](xs) + count_of[int](xs)
  rule r_counted must then result ≥ 0
fn firsts(xs: list[low]) → bool = first[low](xs) = first[int](xs)
  rule r_computed must then result
fn of_any[T](xs: list[T], ys: list[T]) → bool = make(xs) = make(ys)
  rule r_same_list must when xs = ys then result
  rule r_any_list must then result
";
    let breaks = ["r_not_lower", "r_no_member", "r_one_count", "r_any_list"];
    assert_eq!(found(text), breaking(&breaks));
}

/// `own` tests for a type of its record. That of `pair` and `wide` calls it on what they
/// hold, and that of `deep` and `whole` comes back to itself at another type.
#[test]
fn a_value_read_as_an_interface_gives_what_its_definitions_say_at_its_types() {
    let text = "\
type low = int where self ≤ 10
type high = int where self ≥ 20
interface known
  op own() → bool
record box[T, U] { v: (T ∪ U) }
  provides known
    op own = this.v ∈ T
type three = box[low, int] where self.v = 3
record pair[A, B] { a: box[A, int], b: box[B, int] }
  provides known
    op own = asks(this.a) ∧ asks(this.b)
fn asks(k: known) → bool = k.own()
fn alike(a: box[low, int], b: box[high, int]) → bool = asks(a) ⇔ asks(b)
  rule r_alike must when a.v = b.v then result
  rule r_at_five must when a.v = b.v ∧ a.v = 5 then ¬ result
fn alike_in(a: pair[low, high], b: pair[high, low]) → bool = asks(a) ⇔ asks(b)
  rule r_alike_in must when a.a.v = b.a.v ∧ a.b.v = b.b.v then result
fn as_known[T, U](b: box[T, U]) → known = b
fn at_low(v: int) → box[low, int] = box { v = v }
fn at_high(v: int) → box[high, int] = box { v = v }
fn written(n: int) → bool = asks(as_known(at_low(5))) ∧ ¬ asks(as_known(at_high(5)))
  rule r_written must then result
fn of_three(b: three) → bool = asks(b)
  rule r_three must then result
record held { k: known }
fn hold[T, U](b: box[T, U]) → held = held { k = b }
fn held_alike(n: int) → bool = hold(at_low(5)) = hold(at_high(5))
  rule r_apart must then ¬ result
record deep[T] { v: (T ∪ int), more: list[deep[int]] }
  provides known
    op own = this.v ∈ T ∨ (∃ n ∈ this.more · n.own())
fn open_not(d: deep[low]) → bool = asks(d)
  rule r_open_false must when d.v = 50 then ¬ result
  rule r_open_true must when d.v = 50 ∧ d.more = [] then ¬ result
record whole[T] { v: (T ∪ int), more: list[whole[int]] }
  provides known
    op own = this.v ∈ T ∧ (∀ n ∈ this.more · asks(n))
fn whole_not(d: whole[low]) → bool = asks(d)
  rule r_whole_false must when d.v = 5 then ¬ result
  rule r_whole_true must when d.v = 50 then ¬ result
record wide { of: deep[low] }
  provides known
    op own = asks(this.of)
fn wide_not(w: wide) → bool = asks(w)
  rule r_wide_false must when w.of.v = 50 then ¬ result
  rule r_wide_true must when w.of.v = 5 then result
";
    let breaks = [
        "r_alike",
        "r_alike_in",
        "r_open_false",
        "r_whole_false",
        "r_wide_false",
    ];
    assert_eq!(found(text), breaking(&breaks));
}

/// `fresh` is computed at `int`. At `high` and at `bool`, what it states says what it gives.
#[test]
fn a_value_that_a_set_lacks_is_of_the_type_it_is_asked_at() {
    let text = "\
use std.sets
type high = int where self ≥ 20
fn whole(n: int) → int = sets.fresh[int]({ 0, 1 })
  rule r_first must then result = 2
fn narrowed(n: int) → int = sets.fresh[high]({})
  rule r_high must then result ≥ 20
  rule r_zero must then result = 0
fn other(b: bool) → bool = sets.fresh[bool]({ b })
  rule r_other must then result ≠ b
  rule r_same must then result = b
";
    assert_eq!(found(text), breaking(&["r_zero", "r_same"]));
}

/// A list shows no type for `U`, and a text none for `T` either.
#[test]
fn a_type_that_no_call_shows_is_the_same_at_each() {
    let text = "\
fn size_of[T, U](x: text ∪ list[T] ∪ set[U]) → int ∈ int where self ≥ 0
fn is_empty[T, U](x: text ∪ list[T] ∪ set[U]) → bool ∈ bool where self ⇔ size_of(x) = 0
fn of_list(xs: list[int]) → bool = is_empty(xs) ∧ size_of(xs) > 0
  rule r_list must then ¬ result
fn of_text(x: text) → bool = is_empty(x) ∧ size_of(x) > 0
  rule r_text must then ¬ result
fn text_size(x: text) → int = size_of(x)
  rule r_no_size must then result = 0
";
    assert_eq!(found(text), breaking(&["r_no_size"]));
}

/// `reach` promises that it is within every set that holds what it starts from
/// and follows each edge, whatever type its nodes are of.
#[test]
fn what_a_function_promises_of_every_set_is_used_at_a_set_of_any_type() {
    let text = "\
use std.graph { edge, reach }
fn after[T](es: set[edge[T]], x: T) → set[T] = reach(es, { x })
  rule goes_no_further must then ∀ y ∈ result · after(es, y) ⊆ result
  rule goes_back must then ∀ y ∈ result · x ∈ after(es, y)
fn with_edge[T](es: set[edge[T]], one: edge[T]) → set[edge[T]] = es ∪ { one }
  rule adds_what_its_end_reaches must then ∀ x ∈ T · after(result, x) ⊆ after(es, x) ∪ after(es, one.to)
  rule adds_nothing must then ∀ x ∈ T · after(result, x) ⊆ after(es, x)
";
    assert_eq!(found(text), breaking(&["goes_back", "adds_nothing"]));
}

#[test]
fn the_name_of_a_record_of_std_means_all_its_values() {
    let text = "\
use std.git
use std.graph
fn steps → set[graph.edge[int]] = each one ∈ graph.edge[int] where one.to = one.from + 1 · one
fn leads_on(n: int) → bool = graph.edge { from = n, to = n + 1 } ∈ steps()
  rule is_so must then result
rule r_same must then ∀ one ∈ git.trailer · one.key = one.value
";
    assert_eq!(found(text), breaking(&["r_same"]));
}

#[test]
fn a_rule_over_declared_values_breaks_once_for_each_that_breaks_it() {
    let text = "\
use std.model
use std.store
record layout { width: int }
store.file saved { path = \"a.json\", holds = layout }
store.file notes { path = \"a.txt\", holds = text, format = store.format.text }
layout narrow { width = 3 }
layout wide { width = 9 }
rule r_files must then ∀ f ∈ model.declared(store.file) · f.owner_only
rule r_layouts must then ∀ f ∈ model.declared(store.file[layout]) · f.owner_only
rule r_wide must then ∀ one ∈ model.declared(layout) · one.width > 5
";
    let breaks = |at: &str| (ModelCode::Breaks.declared(), at.to_owned());
    let expected = ["saved", "saved", "notes", "narrow"].map(breaks);
    assert_eq!(found(text), expected);
}

/// A rule over the declared values that names a call is asked of each step.
#[test]
fn a_step_that_removes_a_declared_dir_breaks_the_rule_that_keeps_each() {
    let text = "\
use std.model
use std.observed
use std.process
use std.store
store.dir cache { path = \"cache\", removed = swept }
enum state = idle | busy
enum event = go | wipe
record task { state: state }
component user
  via observed.outside
component sweeper
  via process.runs
  var t: task
  machine m over t.state on event initial idle otherwise stay
    idle on go → busy
    busy on wipe → idle do store.remove(cache)
flow user → sweeper { go, wipe }
rule r_kept must then ∀ d ∈ model.declared(store.dir) where d.removed = store.removal.swept · ¬ store.remove(d)
";
    // Both the transition step and the process crash after `store.remove(cache)` break `r_kept`.
    assert_eq!(found(text), breaking(&["r_kept", "r_kept"]));
}

#[test]
fn two_declared_store_things_with_one_path_break_s_unique_path() {
    let dup_files = "\
use std.store
store.dir root { path = \"/tmp\" }
store.file a { path = \"/tmp/sheet\", holds = text }
store.file b { path = \"sheet\", under = root, holds = text }
";
    let design = crate::tests::Design::load(dup_files);
    let checked = design.checked();
    let findings = checked
        .findings()
        .map(|f| fair_base::Plainly(&f.message()).to_string())
        .collect::<Vec<_>>();
    assert_eq!(findings.len(), 1, "expected 1 finding, got: {findings:?}");
    assert!(
        findings[0].contains("std.store.s_unique_path")
            && findings[0].contains("`a.a`")
            && findings[0].contains("`a.b`")
            && findings[0].contains("declare the thing once and share it with `pub`"),
        "unexpected finding: {:?}",
        findings[0]
    );

    let file_and_dir = "\
use std.store
store.dir d { path = \"/tmp/same\" }
store.file f { path = \"/tmp/same\", holds = text }
";
    assert_eq!(
        found(file_and_dir),
        vec![(ModelCode::Breaks.declared(), "f".to_owned())]
    );

    let holed = "\
use std.store
record file_key { id: text }
store.dir home { path = \"/tmp\" }
store.file fixed { path = \"/tmp/fixed\", holds = text }
store.file templated { path = \"{id}.json\", keys = file_key, under = home, holds = text }
";
    assert_eq!(found(holed), Vec::new());
}
