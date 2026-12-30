//! A quantifier over every value of a type that reads a type parameter, and a
//! test for one: of what the parameter stands for at a call, and a quantifier in
//! what a function of any type promises of every value.

use super::binders::{breaking, found};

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
        "{FULL}\
        rule r_one must then ∀ xs ∈ set[Cool] · ∀ ys ∈ set[Colour] · xs = ys ⇒ (full(xs) ⇔ full(ys))\n\
        rule r_two must then ∀ xs ∈ set[Cool] · ∀ ys ∈ set[Colour] · xs = ys ⇒ (left(xs) ⇔ left(ys))\n",
    );
    assert_eq!(found(&text), breaking(&["r_one", "r_two"]));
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
rule r_order must then ∀ xs ∈ list[either] · counts[int, text](xs) = counts[text, int](xs)
rule r_narrower must then ∀ xs ∈ list[int] · counts[small, int](xs) = counts[int, small](xs)
rule r_number must then ∀ n ∈ int · counts[int, text]([n]) = 1 ∧ counts[text, int]([n]) = 0
fn same(x: either) → bool = tells[int, text](x) = tells[text, int](x)
  rule r_promised must then result
fn both(x: either) → bool = tells[int, text](x) ∧ tells[text, int](x)
  rule r_not_both must then ¬ result
";
    let breaks = ["r_order", "r_narrower", "r_promised"];
    assert_eq!(found(text), breaking(&breaks));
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
