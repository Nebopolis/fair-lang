//! What the checks say where a value they read does not compute.

use super::Design;

/// The code of each finding of `text`.
fn found(text: &str) -> Vec<String> {
    let design = Design::load(text);
    let checked = design.checked();
    checked
        .findings()
        .map(|finding| finding.code().to_string())
        .collect()
}

/// The code of each finding of a design whose `token` stays in `server`, as
/// `stays` says, and is given to `to`, with the log `entry` and `more` beside.
/// `len(l)` stops at the depth of calls, and is 100.
fn codes(stays: &str, to: &str, entry: &str, more: &str) -> Vec<String> {
    let members = vec!["1"; 100].join(", ");
    found(&format!(
        "use std.secret {{ secret }}\nuse std.store\nuse std.observed\n\
        const l: list[int] = [{members}]\n\
        fn len(xs: list[int]) → int\n  | [] → 0\n  | [_, ...@r] → 1 + len(r)\n\
        {more}\
        record token {{ value: text }}\n  via secret {{ stays = {stays}, to = {to} }}\n\
        record start {{ token: token, n: int }}\n\
        interface Node\n  op Start(start) → int\n\
        component server\n\
        component node\n  via observed.outside\n\
        component issuer\n  via observed.outside\n\
        flow server → node {{ Node.Start }}\n\
        flow server → issuer {{ Node.Start }}\n\
        enum logged = started {{ with: start }} | stopped\n\
        store.log server_log {{ entry = {entry}, most = 100 }}\n"
    ))
}

#[test]
fn a_secret_whose_component_does_not_compute_is_said_not_to_be_checked() {
    let home = "fn home(n: int) → KIND[`component`]\n  \
        | _ when len(l) < 100 → node\n  | _ → server\n";
    let found = codes("home(0)", "{ issuer }", "logged", home);
    assert_eq!(found, ["secrets.undecided"]);
}

#[test]
fn a_log_whose_entry_does_not_compute_is_said_not_to_be_checked() {
    let what = "fn what(n: int) → KIND[`record` ∪ `enum`]\n  \
        | _ when len(l) < 100 → start\n  | _ → logged\n";
    let found = codes("server", "{ node, issuer }", "what(0)", what);
    assert_eq!(found, ["secrets.undecided"]);
}

#[test]
fn a_secret_given_to_a_set_that_does_not_compute_is_no_leak() {
    // The set is { node, issuer }, so no flow carries the secret where it may not go.
    let who = "fn who(n: int) → set[KIND[`component`]]\n  \
        | _ when len(l) < 100 → {}\n  | _ → { node, issuer }\n";
    let found = codes("server", "who(0)", "logged", who);
    assert!(
        !found.iter().any(|code| code == "secrets.leak"),
        "no flow leaks: {found:?}"
    );
    assert!(
        found.iter().any(|code| code == "secrets.undecided"),
        "{found:?}"
    );
}

#[test]
fn a_level_a_part_and_a_journey_that_do_not_compute_are_said_not_to_be_checked() {
    let found = found(
        "use std.world\nconst how: world.design_level = ?\nvia world.level { kind = how }\n\
        interface Api\n  op Get(int) → int\ncomponent whole\n\
        const which: KIND[`component`] = ?\ncomponent part\n  \
        via world.part_of { of = which }\nconst goal: KIND[`op`] = ?\n\
        world.journey trip { from = Api.Get, to = goal }\n",
    );
    for code in [
        "levels.undecided",
        "refinement.undecided",
        "journeys.undecided",
    ] {
        assert!(found.iter().any(|one| one == code), "{code}: {found:?}");
    }
}

#[test]
fn a_fact_whose_outside_is_a_hole_is_said_not_to_be_checked() {
    let found = found(
        "use std.observed\ncomponent node\n  via observed.outside\n\
        const who: KIND[`component`] = ?\n\
        fn v(n: int) → int\n  via observed.fact { of = who, source = \"x\" }\n",
    );
    assert!(
        found.iter().any(|code| code == "world.undecided"),
        "{found:?}"
    );
}
