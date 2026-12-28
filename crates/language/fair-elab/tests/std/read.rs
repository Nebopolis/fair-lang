//! What reading a design gives, as the diagnostics say: each fault one
//! error.

use std::sync::Arc;

use crate::common::{Design, NO_CLAIMS, core, core_files, design, design_over, language, std};
use fair_lang_base::Diag;

fn errors(design: &Design) -> Vec<(String, String)> {
    let shown = |diag: &Diag| {
        let path = design.path(diag.at().file()).map(ToString::to_string);
        (path.unwrap_or_default(), diag.what().to_string())
    };
    design.diags().into_iter().map(shown).collect()
}

fn design_errors(text: &str) -> Vec<String> {
    let read = design(std(), &[("a/x.fair", text)]);
    errors(&read).into_iter().map(|(_, text)| text).collect()
}

#[test]
fn a_type_that_does_not_fit_is_one_error_and_what_is_built_of_it_reports_nothing() {
    let text = "# fair\nunit usd\nfn f(a: usd, t: text) → int = (a + 1) × 2 + length(nope)\nfn g(s: set[int]) = first(s) = 1\nfn h(l: list[int]) → int = first[text, int](l)\nfn e = first([]) = first([])\nfn later = first([]) = 1\n";
    assert_eq!(
        design_errors(text),
        [
            "`+` has no rule for a `a.usd` and a int: a number of a unit, a span and a moment go only with their own kind",
            "`nope` names nothing in scope",
            "a list[_] is asked here, and this is a set[int]: a set is no list",
            "`std.core.first` takes 1 type arguments, and 2 are given",
            "nothing says the type argument `std.core.first.T` of this call, write it: `std.core.first`[…](…)",
        ]
    );
}

#[test]
fn a_builder_gives_a_map_where_one_is_asked_and_its_key_is_the_name_bound() {
    let text = "# fair\nuse std.sets\nrecord board { lit: map[text, int] }\nfn whole(s: set[text]) → map[text, int] = each k ∈ s · (k, 1)\nfn field(s: set[text]) → board = board { lit = each k ∈ s · (k, 1) }\nfn passed(s: set[text]) → int? = lookup(each k ∈ s · (k, 1), \"a\")\nfn inner(s: set[text], b: bool) → map[text, int]? = (match b | true → none | false → (each k ∈ s · (k, 1)))\nfn pairs(s: set[text]) → set[(text, int)] = each k ∈ s · (k, 1)\nfn no_pair(s: set[text]) → map[text, int] = each k ∈ s · k\nfn other_key(s: set[text]) → map[int, text] = each k ∈ s · (length(k), k)\nfn no_int(s: set[text]) → map[text, int] = each k ∈ s · (k, k)\n";
    let no_entry = "a map is asked here: give each key, which is the name bound, with its value, as `each k ∈ S · (k, V)` does";
    assert_eq!(
        design_errors(text),
        [
            no_entry,
            no_entry,
            "a (text, int?) is asked here, and this is a (text, text) (text where int is asked)",
        ]
    );
}

#[test]
fn a_builder_with_keys_lists_a_set_and_takes_no_list() {
    let text = "# fair\nuse std.sets\nfn up(s: set[int]) → list[int] = each n ∈ s by n · n\nfn words(s: set[int]) → list[text] = each n ∈ s where n > 1 by n desc by (n > 5) · \"a\"\nfn again(l: list[int]) → list[int] = each n ∈ sets.set_of(l) by n · n\nfn listed(l: list[int]) → list[int] = each n ∈ l by n · n\nfn asked(s: set[int]) → list[text] = each n ∈ s by n · n\nfn two(s: set[int]) → list[int] = each n, m ∈ s by n · m\n";
    assert_eq!(
        design_errors(text),
        [
            "keys order the members of a set, and this is a list: `sets.set_of` gives its members",
            "a list[text] is asked here, and this is a list[int] (int where text is asked)",
            "the members listed by their keys are of one set: one name ranges over it",
        ]
    );
}

#[test]
fn the_one_member_is_optional() {
    let text = "# fair\nfn at(s: set[int]) → int? = the n ∈ s where n > 1\nfn asked(s: set[int]) → int = the n ∈ s where n > 1\n";
    assert_eq!(
        design_errors(text),
        ["a int is asked here, and this is a int?: it may be none"]
    );
}

#[test]
fn a_name_in_type_arguments_resolves_and_a_pub_line_names_only_pub_types() {
    let std = std();
    let text = "# fair\nrecord hidden {}\npub record open { h: list[hidden] }\nrecord shut { h: hidden }\nvar v: set[nothing]\n";
    let read = design(std, &[("a/x.fair", text)]);
    let found: Vec<_> = errors(&read).into_iter().map(|(_, text)| text).collect();
    assert_eq!(
        found,
        [
            "`a.open` is marked `pub`, and it names the record `a.hidden`, which is not marked `pub`",
            "`nothing` names nothing in scope",
        ]
    );
}

#[test]
fn a_state_is_read_of_the_enum_its_machine_runs_over_and_no_enum_is_one_error() {
    let std = std();
    let text = "# fair\nenum st = up | down\nenum other = up | sideways\nenum ev = go\nrecord job { state: st, late: st? }\ncomponent c\n  var j: job\n  machine m over j.state on ev initial up\n    up on go → sideways\n  machine n over j.late on ev initial up\n    up on go → down\n";
    let read = design(std, &[("a/x.fair", text)]);
    let found: Vec<_> = errors(&read).into_iter().map(|(_, text)| text).collect();
    assert_eq!(
        found,
        [
            "`sideways` names nothing: the enum `a.st` has no member of that name",
            "the machine `a.c.n` runs over a state that is of no enum",
        ]
    );
}

#[test]
fn a_record_std_reads_by_its_role_takes_a_parameters_default_as_any_record_does() {
    // The core with a default on the value parameter of `map`.
    let map_default = core().replacen("record map[K, V] {}", "record map[K, V = K] {}", 1);
    let files = core_files(&map_default, &[]);
    let std = fair_elab::std(language(), &files, NO_CLAIMS);
    let std = Arc::new(std.expect("std reads with a default on map's value"));
    let design_text = "# fair\nfn same(m: map[text]) → map[text, text] = m\nfn other(m: map[text]) → map[text, int] = m\n";
    let read = design_over(&std, &[("a/x.fair", design_text)]);
    let found: Vec<_> = errors(&read).into_iter().map(|(_, text)| text).collect();
    assert_eq!(
        found,
        ["a map[text, int] is asked here, and this is a map[text, text] (text where int is asked)"]
    );
}
