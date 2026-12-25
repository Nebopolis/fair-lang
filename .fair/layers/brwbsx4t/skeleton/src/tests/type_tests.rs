//! What `x ∈ T` and a case `∈ T` decide, for each way the values of one
//! type are among those of another, what the narrowed value is, and what a
//! type says of a value and of each part of it.

use super::binders::{breaking, found};
use crate::codes::StepsCode;

/// The types the rows test for.
const TYPES: &str = "\
use std.sets { keys }
use std.observed { observed }
interface Sized
  op Size() → int
type small = int where self < 3
type secret
enum hue = red | green | blue
  subset warm = red | blue
record pot { n: int }
  provides Sized
    op Size = n
record lid { ...pot, m: int }
record pair[T] { a: T, b: int }
record dyed { hue: hue.warm, all: list[hue.warm] }
enum box[T] = full { v: T } | empty
";

/// How the values of the type a row reads are among those of the one it tests for.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Are {
    /// Some are and some are not.
    Some,
    /// Each one is.
    All,
    /// None is.
    None,
}

/// The type of `x`, the type tested for, how many of its values are of
/// that, and the same said of `x` with no test for a type.
const ROWS: &[(&str, &str, Are, &str)] = &[
    ("int?", "int", Are::Some, "x ≠ none"),
    (
        "int?",
        "small",
        Are::Some,
        "(match x | none → false | @n → n < 3)",
    ),
    (
        "int?",
        "small?",
        Are::Some,
        "(match x | none → true | @n → n < 3)",
    ),
    (
        "hue?",
        "hue.warm",
        Are::Some,
        "(x = hue.red ∨ x = hue.blue)",
    ),
    ("hue?", "hue.warm?", Are::Some, "x ≠ hue.green"),
    ("hue", "hue.warm?", Are::Some, "x ≠ hue.green"),
    ("text?", "text", Are::Some, "x ≠ none"),
    ("pot?", "pot", Are::Some, "x ≠ none"),
    ("secret?", "secret", Are::Some, "x ≠ none"),
    ("Sized?", "Sized", Are::Some, "x ≠ none"),
    ("lid?", "pot", Are::Some, "x ≠ none"),
    ("(int ∪ text)?", "int ∪ text", Are::Some, "x ≠ none"),
    (
        "list[hue]",
        "list[hue.warm]",
        Are::Some,
        "(∀ h ∈ x · h ≠ hue.green)",
    ),
    ("list[int?]", "list[int]", Are::Some, "(∀ n ∈ x · n ≠ none)"),
    (
        "list[int]?",
        "list[small]",
        Are::Some,
        "(match x | none → false | @ns → (∀ n ∈ ns · n < 3))",
    ),
    (
        "list[list[hue]]",
        "list[list[hue.warm]]",
        Are::Some,
        "(∀ hs ∈ x · ∀ h ∈ hs · h ≠ hue.green)",
    ),
    ("set[hue]", "set[hue.warm]", Are::Some, "hue.green ∉ x"),
    ("set[int?]", "set[int]", Are::Some, "none ∉ x"),
    (
        "map[int, hue]",
        "map[int, hue.warm]",
        Are::Some,
        "(∀ k ∈ keys(x) · lookup(x, k) ≠ hue.green)",
    ),
    (
        "map[hue, int]",
        "map[hue.warm, int]",
        Are::Some,
        "hue.green ∉ keys(x)",
    ),
    (
        "(hue, int)",
        "(hue.warm, int)",
        Are::Some,
        "(match x | (@h, _) → h ≠ hue.green)",
    ),
    (
        "(int?, int)",
        "(int, int)",
        Are::Some,
        "(match x | (@n, _) → n ≠ none)",
    ),
    ("pair[hue]", "pair[hue.warm]", Are::Some, "x.a ≠ hue.green"),
    ("pair[int?]", "pair[int]", Are::Some, "x.a ≠ none"),
    (
        "box[hue]",
        "box[hue.warm]",
        Are::Some,
        "(match x | full { v = @v } → v ≠ hue.green | empty → true)",
    ),
    (
        "hue ∪ int",
        "hue.warm",
        Are::Some,
        "(x = hue.red ∨ x = hue.blue)",
    ),
    ("hue ∪ int", "hue.warm ∪ int", Are::Some, "x ≠ hue.green"),
    ("lid", "pot", Are::All, "true"),
    ("pot", "lid", Are::None, "false"),
    ("pot ∪ int", "lid", Are::None, "false"),
    // A provider's value is one of its interface, and no other value is.
    ("pot", "Sized", Are::All, "true"),
    ("pot ∪ int", "Sized", Are::Some, "x ∈ pot"),
    ("pair[pot]", "pair[Sized]", Are::All, "true"),
    ("secret ∪ int", "Sized", Are::None, "false"),
];

/// The two ways to ask whether `x` is of a type.
const WAYS: [(&str, &str); 2] = [
    ("test", "x ∈ TYPE"),
    ("case", "(match x | ∈ TYPE → true | _ → false)"),
];

#[test]
fn a_test_for_a_type_holds_of_the_values_whose_every_part_is_of_it() {
    todo!()
}

#[test]
fn a_known_value_is_tested_as_any_value_is() {
    todo!()
}

#[test]
fn a_case_that_names_the_narrowed_value_binds_it_as_the_type_it_is_of() {
    todo!()
}

#[test]
fn a_type_says_which_variants_each_part_of_a_value_is_among() {
    todo!()
}

#[test]
fn a_test_no_type_decides_is_left_undecided() {
    todo!()
}

#[test]
fn a_part_of_a_generic_type_keeps_the_conditions_of_each_argument() {
    todo!()
}

#[test]
fn a_generic_type_that_holds_itself_keeps_the_conditions_of_the_values_it_holds() {
    todo!()
}

#[test]
fn a_case_for_a_generic_type_leaves_the_values_its_arguments_rule_out() {
    todo!()
}
