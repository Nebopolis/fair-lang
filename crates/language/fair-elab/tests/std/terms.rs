//! What reading a design gives: names resolved once, each fault one
//! error, and each body a term with every coercion a node.

use crate::common::{Design, design, std};
use fair_lang_base::Diag;
use fair_types::SignedFiles;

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

fn terms(text: &str, of: &str) -> String {
    let read = design(std(), &[("a/x.fair", text)]);
    let signed = read.signed();
    let symbols = signed.names().symbols();
    let body = read
        .modelled()
        .written_bodies()
        .find(|body| symbols.show(body.owner()) == of);
    body.map_or_else(String::new, |body| body.shown(signed))
}

#[test]
fn a_body_is_a_term_with_every_name_resolved_and_every_coercion_a_node() {
    let text = "# fair\nrecord pool { held: int, most: ratio }\nfn spare(p: pool, extra: int?) → ratio? = p.most - p.held\nfn many(l: list[text]) = length(l) = 2\n";
    assert_eq!(design_errors(text), [] as [&str; 0]);
    assert_eq!(
        terms(text, "a.spare"),
        "coerce lift to optional (as it is) : ratio?\n  - by the rule ratio - int → ratio : ratio\n    field a.pool.most : ratio\n      local p : pool\n    field a.pool.held : int\n      local p : pool\n"
    );
    assert_eq!(
        terms(text, "a.many"),
        "= at int : bool\n  computed length[text] : int\n    coerce into arm list[text] (as it is) : text ∪ list[text] ∪ set[text]\n      local l : list[text]\n  lit 2 : int\n"
    );
}

#[test]
fn a_variant_written_alone_is_read_against_the_enum_its_place_asks() {
    let text = "# fair\nenum st = up | down\nenum other = up | sideways\nfn f(s: st) = s = up\nfn g(o: other) = up = o\nfn h(s: st) = s = sideways\nconst c: bool = up = up\n";
    assert_eq!(
        design_errors(text),
        [
            "`sideways` names nothing: the enum `a.st` has no member of that name",
            "`up` is a variant of each of `a.other`, `a.st`; write it after its enum",
            "`up` is a variant of each of `a.other`, `a.st`; write it after its enum",
        ]
    );
    let shown = terms(text, "a.g");
    assert!(shown.contains("variant a.other.up"), "{shown}");
}

#[test]
fn what_stands_after_in_is_a_type_or_a_collection_by_what_it_names() {
    let text = "# fair\nenum st = up | down\nrecord job { state: st }\nfn f(x: int ∪ text, l: list[int]) = x ∈ int ∧ x ∈ l ∧ x ∈ 1 .. 3 + 1\nfn g(x: text) = x ∈ st\n";
    // After `x ∈ int` holds, `x` is an int, so the range test reads.
    let never = "a text and a `a.st` share no value, so the one is never of the other";
    assert_eq!(design_errors(text), [never]);
    let shown = terms(
        "# fair\nfn f(x: int ∪ text, l: list[int]) = x ∈ int ∧ x ∉ l\n",
        "a.f",
    );
    // Each test says the type it compares at, a sum in the order std first names its arms.
    let of_type = ["text ∪ int", "int ∪ text"].map(|at| format!("∈ the type int, at {at} : bool"));
    assert!(of_type.iter().any(|at| shown.contains(at)), "{shown}");
    assert!(
        shown.contains("¬ : bool\n    ∈ the members of, at int : bool"),
        "{shown}"
    );
}

#[test]
fn a_type_parameter_is_no_name_outside_its_declaration_and_one_fault_is_one_error() {
    let std = std();
    let text = "# fair\nrecord wrap[T] { v: T }\nvar leak: T\nenum e[U] = p | q\n  subset s = U\nvar by_path: e.U\nrecord broken { ...nothing }\nrecord more { ...broken }\nfn f(m: more) = m.x\n";
    let read = design(std, &[("a/x.fair", text)]);
    let found: Vec<_> = errors(&read).into_iter().map(|(_, text)| text).collect();
    assert_eq!(
        found,
        [
            "`T` names nothing in scope",
            "`U` names nothing: the enum `a.e` has no member of that name",
            "`U` names nothing: the enum `a.e` has no member of that name",
            "`nothing` names nothing in scope",
        ]
    );
    // A design's symbols go on from std's: no id is of both.
    let std_signed: &SignedFiles = std.interpreted().model().signed();
    let (own, base) = (
        read.signed().names().symbols(),
        std_signed.names().symbols(),
    );
    let shared = own.ids().filter(|id| base.ids().any(|std| std == *id));
    assert_eq!(shared.count(), 0);
    assert!(own.ids().next().is_some());
}

#[test]
fn a_unit_is_looked_up_among_units_only_and_a_span_of_time_needs_no_import() {
    let text = "# fair\nunit usd\nfn m(x: int) → int = x\neffect s(x: int)\nconst wait: duration = 5m + 30s\nconst cost: usd = 3usd\nconst far: duration = 2parsecs\nconst paid: duration = 2usd\n";
    assert_eq!(
        design_errors(text),
        [
            "`parsecs` names no unit in scope",
            "a duration is asked here, and this is a `a.usd`",
        ]
    );
    assert_eq!(
        terms(text, "a.wait"),
        "+ by the rule duration + duration → duration : duration\n  lit 5 of std.core.m : duration\n  lit 30 of std.core.s : duration\n"
    );
}

#[test]
fn a_member_of_a_node_is_a_field_of_the_record_std_gives_its_kind() {
    let text = "# fair\nfn taken(o: KIND[`op`]) → TYPE? = o.input\nfn lacking(o: KIND[`op`]) = o.to\nfn bare(m: KIND[`machine`]) = m.input\n";
    assert_eq!(
        terms(text, "a.taken"),
        "field std.core.op_node.input : TYPE?\n  local o : KIND[op]\n"
    );
    assert_eq!(
        design_errors(text),
        [
            "`to` names nothing: the record `std.core.op_node` has no member of that name",
            "`input` names nothing: the variant `std.language.node_kind.machine` has no members"
        ]
    );
}

#[test]
fn a_word_of_the_language_names_a_member_after_what_holds_it_and_no_import() {
    let jobs = "# fair\npub enum returns = result | read\npub record page { input: int, n: int }\n";
    let folder = "# fair\npub fn one(n: int) → int = n + 1\n";
    let user = "# fair\nuse jobs { returns, page }\nuse jobs.input { one }\nfn f(p: page) → returns = match one(p.input) | 1 → returns.result | _ → returns.read\n  rule r must then result = returns.result ⇔ p.input = 0\nfn g(n: int) → page = page { input = n, n = one(n) }\n";
    let clean = design(
        std(),
        &[
            ("jobs/defs.fair", jobs),
            ("jobs/input/input.fair", folder),
            ("use.fair", user),
        ],
    );
    assert_eq!(errors(&clean), []);
    let brings = format!("{user}use jobs.input\n");
    let read = design(
        std(),
        &[
            ("jobs/defs.fair", jobs),
            ("jobs/input/input.fair", folder),
            ("use.fair", &brings),
        ],
    );
    let found: Vec<_> = errors(&read).into_iter().map(|(_, text)| text).collect();
    assert_eq!(
        found,
        [
            "`input` is the word for the op's input, so no `use` brings in the folder `jobs.input`: \
             write it after what holds it"
        ]
    );
}

#[test]
fn a_name_resolves_once_to_the_symbol_its_folder_may_see() {
    let jobs = "# fair\npub record ident { id: int }\npub record pool { held: int, etc }\npub record job { ...pool, key: ident }\nenum state = queued | done\n  subset ended = done\nrecord hidden {}\n";
    let user = "# fair\nuse jobs { job }\nuse jobs\nvar fleet: job\nvar bad: jobs.hidden\nvar worse: jobs.nothing\nfn f(j: job) → int = j.held\n";
    let read = design(std(), &[("jobs/defs.fair", jobs), ("use.fair", user)]);
    let found: Vec<_> = errors(&read).into_iter().map(|(_, text)| text).collect();
    assert_eq!(
        found,
        [
            "`hidden` is not exported: it is the record `jobs.hidden`, which is not marked `pub`",
            "`nothing` names nothing: the folder `jobs` has no member of that name",
        ]
    );
    // A field a spread lays in is the field of the record that writes it.
    let declared = read.modelled();
    let held: Vec<String> = (declared.names_written())
        .filter_map(|(named, written)| {
            if written.declares {
                return None;
            }
            let in_use = read
                .path(written.node.file)
                .is_some_and(|path| path == "use.fair");
            let name = named.name().as_str() == "held";
            (in_use && name).then(|| named.path().to_string())
        })
        .collect();
    assert_eq!(held, ["jobs.pool.held"]);
}
