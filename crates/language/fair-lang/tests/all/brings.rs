//! Nodes that go into another file, by a move within their design and by a
//! bring from a design that imports it: each name keeps its meaning, and the
//! file gets the `use` lines they need.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use fair_base::{DesignFile, DesignPath, Name, TextFile};
use fair_edit::{DesignTexts, TextOfDesign};
use fair_form::Format as _;
use fair_lang::{
    Bringing, Brought, Declarations, Design, DesignText, Edit, EditRequest, Error, NodeName, Std,
    Unbrought, fixture,
};

fn path(text: &str) -> DesignPath {
    text.parse().expect("a design path")
}

fn name(text: &str) -> Name {
    text.parse().expect("a name")
}

fn std() -> Std {
    let kinds = fixture::kinds().expect("fixture kinds");
    let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
    Std::load(&declarations).expect("std loads")
}

fn read(std: &Std, files: &[(&str, &str)]) -> Design {
    let text = |text: &str| DesignText::read_bytes(text.as_bytes()).expect("design text");
    let files = (files.iter()).map(|(at, of)| (DesignFile::fair(path(at)), text(of)));
    Design::load(std, files.collect())
}

/// The design of `files`, which reads without an error, with a key for each node.
fn design(std: &Std, files: &[(&str, &str)]) -> Design {
    let keyed = read(std, files).keyed_whole(None).expect("it formats");
    let keyed = keyed.expect("a key for each node");
    assert_eq!(keyed.errors(), Vec::new(), "{files:?}");
    keyed
}

/// std with the library `people`, and each design of `libraries` by its name.
fn with_libraries(libraries: &[(&str, &Design)]) -> Std {
    let people = design(
        &std(),
        &[("people.fair", "# fair\npub enum role = lead | guest\n")],
    );
    let named: Vec<(Name, &Design)> = (libraries.iter())
        .map(|(as_name, library)| (name(as_name), *library))
        .chain([(name("people"), &people)])
        .collect();
    std()
        .with_imports(named.iter().map(|(name, library)| (name, library.files())))
        .expect("the libraries read")
}

fn moved(design: &Design, node: &str, to: &str) -> Result<Edit, Error> {
    design.edit(&EditRequest::Move {
        node: node.parse().expect("a name"),
        to: path(to),
    })
}

/// Brings `nodes` of `from`, which imports `into` as `home`, into its file `to`.
fn brought(from: &Design, into: &Design, nodes: &[&str], to: &str) -> Result<Brought, Unbrought> {
    let nodes: Vec<NodeName> = (nodes.iter())
        .map(|node| node.parse().expect("a name"))
        .collect();
    into.bring(&Bringing {
        from,
        nodes: &nodes,
        own: Some(&name("home")),
        to: &path(to),
    })
}

/// The text that `edit`, which its check lets be written, gives the file `at`.
fn text(edit: &Edit, at: &str) -> String {
    assert!(
        edit.checked(),
        "{}\n{:#?}",
        edit.diff(),
        edit.compared().refused
    );
    let written = (edit.change().files().get(&TextFile::Fair(path(at))))
        .and_then(|text| text.as_ref().map(TextOfDesign::text));
    written.expect("the file is written").to_owned()
}

fn holds(text: &str, lines: &[&str]) {
    for line in lines {
        assert!(
            text.lines().any(|written| written == *line),
            "{line}\n{text}"
        );
    }
}

const PARTS: [(&str, &str); 2] = [
    ("b/b.fair", "# fair\npub record widget { size: int }\n"),
    (
        "b/deep/deep.fair",
        "# fair\npub record gear { teeth: int }\n",
    ),
];

/// Names of std and of a library, by their module and alone, and of two folders.
const LABEL: &str =
    "fn label(w: widget, g: deep.gear, p: path, held: set[text], r: role) → bool = (
  path_text(p) ∈ sets.with_one(held, \"a\") ∧ w.size > 1 ∧ g.teeth > 0 ∧ r = role.lead
)
";
const LIBRARIES: &str =
    "use std.sets\nuse std.paths { path, path_text, parent }\nuse extra.people { role }\n";

const NEEDED: [&str; 5] = [
    "use std.sets",
    "use std.paths { path, path_text }",
    "use extra.people { role }",
    "use b { widget }",
    "use b.deep { gear }",
];

#[test]
fn a_move_takes_the_use_lines_that_the_node_needs() {
    let home = format!("# fair\n{LIBRARIES}use b {{ widget }}\nuse b.deep\n{LABEL}");
    let files = [PARTS[0], PARTS[1], ("a/a.fair", home.as_str())];
    let design = design(&with_libraries(&[]), &files);

    for to in ["c/c.fair", "a/other.fair"] {
        let edit = moved(&design, "a.label", to).expect("it moves");
        let file = text(&edit, to);
        holds(&file, &NEEDED);
        assert!(file.contains("g: gear, p: path"), "{file}");
        assert_eq!(file.matches("use ").count(), NEEDED.len(), "{file}");
    }
}

#[test]
fn a_bring_takes_the_use_lines_that_the_node_needs() {
    let home = design(&with_libraries(&[]), &PARTS);
    let idea =
        format!("# fair\n{LIBRARIES}use extra.home.b {{ widget }}\nuse extra.home.b.deep\n{LABEL}");
    let from = design(
        &with_libraries(&[("home", &home)]),
        &[("ideas/i.fair", &idea)],
    );

    let went = brought(&from, &home, &["ideas.label"], "c/c.fair").expect("it goes");

    let file = text(&went.edit, "c/c.fair");
    holds(&file, &NEEDED);
    assert!(file.contains("g: gear, p: path"), "{file}");
    assert_eq!(file.matches("use ").count(), NEEDED.len(), "{file}");
    let after = went.edit.after();
    let key = |design: &Design, node: &str| {
        design
            .resolve(&node.parse::<NodeName>().expect("a name"))
            .expect("a node")
    };
    assert_eq!(
        went.nodes,
        [(key(&from, "ideas.label"), key(after, "c.label"))]
    );

    // The folder it goes to declares one of the names, and the top folder holds the other.
    let went = brought(&from, &home, &["ideas.label"], "b/more.fair").expect("it goes");
    let file = text(&went.edit, "b/more.fair");
    assert!(!file.contains("use b {"), "{file}");
    holds(&file, &["use b.deep { gear }"]);
}

#[test]
fn a_move_writes_a_path_of_several_steps_for_where_its_node_stands() {
    let states = "# fair\npub enum state = queued | done\n  subset ended = done\n";
    let reader = "# fair\nfn ends(s: a.state) → bool = s = a.state.done ∨ s is a.state.ended\n";
    let own = "# fair\nenum state = up | down\nfn both(s: a.state, o: state) → bool = s = a.state.done ∧ o = state.up\n";
    let design = design(
        &std(),
        &[
            ("a/a.fair", states),
            ("r/r.fair", reader),
            ("own/own.fair", own),
        ],
    );

    let edit = moved(&design, "a.state", "c/c.fair").expect("it moves");

    holds(
        &text(&edit, "r/r.fair"),
        &[
            "use c { state }",
            "fn ends(s: state) → bool = s = state.done ∨ s is state.ended",
        ],
    );
    // The bare name is the folder's own there.
    let own = text(&edit, "own/own.fair");
    assert!(!own.contains("use c"), "{own}");
    holds(
        &own,
        &["fn both(s: c.state, o: state) → bool = s = c.state.done ∧ o = state.up"],
    );
}

#[test]
fn a_move_keeps_a_name_that_is_written_with_its_folder() {
    let files = [
        ("a/a.fair", "# fair\npub const least: int = 1\n"),
        ("b/b.fair", "# fair\nfn more(n: int) → bool = n > a.least\n"),
    ];
    let edit = moved(&design(&std(), &files), "b.more", "c/c.fair").expect("it moves");
    assert_eq!(
        text(&edit, "c/c.fair"),
        "# fair\nfn more(n: int) → bool = n > a.least\n"
    );
}

#[test]
fn a_name_that_two_folders_give_is_written_with_its_folder() {
    let limits = ("limits/limits.fair", "# fair\npub const least: int = 1\n");
    let held = ("c/c.fair", "# fair\nconst least: int = 5\n");
    let node = "fn more(n: int) → bool = n > least\n";
    let line = ["fn more(n: int) → bool = n > limits.least"];
    let own = format!("# fair\nuse limits {{ least }}\n{node}");
    let whole = design(&std(), &[limits, held, ("a/a.fair", &own)]);
    holds(
        &text(
            &moved(&whole, "a.more", "c/c.fair").expect("it moves"),
            "c/c.fair",
        ),
        &line,
    );

    let home = design(&std(), &[limits, held]);
    let idea = format!("# fair\nuse extra.home.limits {{ least }}\n{node}");
    let from = design(&with_libraries(&[("home", &home)]), &[("i.fair", &idea)]);
    let went = brought(&from, &home, &["more"], "c/c.fair").expect("it goes");
    holds(&text(&went.edit, "c/c.fair"), &line);
}

#[test]
fn nodes_that_name_what_stays_behind_or_take_a_name_in_use_do_not_go() {
    let home = design(&std(), &[("c/c.fair", "# fair\nconst taken: int = 1\n")]);
    let idea = "# fair
enum mood = calm | loud
fn pick(m: mood) → mood = m
  rule keeps must then result = m
const taken: int = 2
section rest
const odd: int = 3
";
    let library = "# fair\nuse extra.people { role }\nfn lead(r: role) → role = r\n";
    let from = design(
        &with_libraries(&[("home", &home)]),
        &[("i/i.fair", idea), ("i/l.fair", library)],
    );
    let refused = |nodes: &[&str]| {
        let went = brought(&from, &home, nodes, "c/c.fair");
        went.err().expect("it is refused").to_string()
    };
    assert_eq!(
        refused(&["i.pick"]),
        "they name nodes that stay behind: `i.mood`"
    );
    assert!(brought(&from, &home, &["i.pick", "i.mood"], "c/c.fair").is_ok());
    assert_eq!(refused(&["i.taken"]), "the folder holds `c.taken` already");
    assert_eq!(
        refused(&["i.lead"]),
        "they name libraries that the design does not import: `people`"
    );
    assert_eq!(
        refused(&["i.pick.keeps"]),
        "`i.pick.keeps` is no node at the top of a file"
    );
    assert_eq!(
        refused(&["i.rest"]),
        "`i.rest` is no node at the top of a file"
    );
    assert!(refused(&["i.none"]).contains("names no node"));
}

#[test]
fn no_name_means_something_else_after_nodes_went() {
    let top = (
        "top.fair",
        "# fair\npub const least: int = 1\npub const most: int = 9\n",
    );
    let own = (
        "c/c.fair",
        "# fair\nconst least: int = 5\nfn under(n: int) → bool = n < most\n",
    );
    let node = "fn more(n: int) → bool = n > least\n";
    // A binder of the node has the name that its folder would declare.
    let bound = "fn raised(xs: list[int]) → list[int] = each cap ∈ xs · cap + limits.cap\n";
    let limits = ("limits/limits.fair", "# fair\npub const cap: int = 3\n");

    let text = format!("# fair\n{node}{bound}const most: int = 4\n");
    let whole = design(&std(), &[top, own, limits, ("a/a.fair", &text)]);
    let refused = |node: &str, to: &str| {
        let edit = moved(&whole, node, to);
        edit.err().expect("it is refused").to_string()
    };
    assert_eq!(
        refused("a.more", "c/c.fair"),
        "names would mean something else: `c.more` (`c.least` for `least`)"
    );
    assert_eq!(
        refused("a.most", "c/c.fair"),
        "names would mean something else: `c.under` (`c.most` for `most`)"
    );
    assert!(refused("a.raised", "limits/more.fair").contains("`limits.raised` ("));

    let home = design(&std(), &[top, own, limits]);
    let text = format!("# fair\nuse extra.home {{ least }}\nuse extra.home.limits\n{node}{bound}");
    let idea = [
        ("i.fair", text.as_str()),
        ("o/o.fair", "# fair\nconst most: int = 4\n"),
    ];
    let from = design(&with_libraries(&[("home", &home)]), &idea);
    let refused = |node: &str, to: &str| {
        let went = brought(&from, &home, &[node], to);
        went.err().expect("it is refused").to_string()
    };
    assert_eq!(
        refused("more", "c/c.fair"),
        "names would mean something else: `c.more` (`c.least` for `least`)"
    );
    assert_eq!(
        refused("o.most", "c/c.fair"),
        "names would mean something else: `c.under` (`c.most` for `most`)"
    );
    assert!(refused("raised", "limits/more.fair").contains("`limits.raised` ("));
}

#[test]
fn nodes_do_not_go_into_a_file_that_does_not_read() {
    let broken = ("c/c.fair", "# fair\nfn ( = =\n");
    let node = "# fair\nconst one: int = 1\n";
    let whole = design(&std(), &[("a/a.fair", node)]);
    let ids = (
        DesignFile::IDS,
        whole.files().ids().expect("an ids table").clone(),
    );
    let text = |text: &str| DesignText::read_bytes(text.as_bytes()).expect("design text");
    let files = [("a/a.fair", node), broken].map(|(at, of)| (DesignFile::fair(path(at)), text(of)));
    let whole = Design::load(whole.std(), files.into_iter().chain([ids]).collect());
    assert!(moved(&whole, "a.one", "c/c.fair").is_err());

    // The library was read before its file broke.
    let home = design(&std(), &[("c/c.fair", "# fair\nconst two: int = 2\n")]);
    let from = design(&with_libraries(&[("home", &home)]), &[("i.fair", node)]);
    let went = brought(&from, &read(&std(), &[broken]), &["one"], "c/c.fair");
    assert!(matches!(went, Err(Unbrought::Edit(_))));
}
