//! What `Design::sameness` says of each kind of rewrite: a rewrite that keeps
//! what a node says is shown to, and one that does not never is.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![expect(clippy::expect_used, reason = "test helpers fail loudly")]

use std::collections::BTreeMap;

use fair_base::{DesignFile, DesignPath};
use fair_edit::DesignTexts as _;
use fair_form::Format as _;
use fair_lang::{Declarations, Design, DesignText, Sameness, Std, fixture};

const PARTS: &str = "\
# fair
pub enum Kind = item | file | page | none_
pub record Row {
  node: int,
  kind: Kind,
  line: int?
}
  op moved(self, down: int) → Row = Row { node = self.node, kind = self.kind, line = match self.line | none → none | @at → at + down }
  op near(self, at: int) → bool
    rule near_is_close must then result ⇒ self.node ≤ at
";

const MAIN: &str = "\
# fair
use std.sets
use parts { Kind, Row }
section rows
const most: int = 20
fn is_code(kind: Kind) → bool = (
  match kind | Kind.item → true | Kind.file → true | _ → false
)
fn placed(row: Row, seen: set[int]) → bool = row.node ∈ seen ∧ is_code(row.kind)
fn told(row: Row, seen: set[int]) → bool = (
  match row.line | none → placed(row, seen) | @line → line > 0 ∧ placed(row, seen)
)
fn side[T](left: T, right: T, is_left: bool) → T = match is_left | true → left | false → right
fn guess(from: int, to: int) → int ∈ int where from ≤ self ∧ self ≤ to
fn less(left: int, right: int) → bool ∈ bool where (left = right ⇒ ¬ self) ∧ (self ⇒ ¬ less(right, left))
fn above(at: int) → bool = most < at
fn past(at: int) → bool = at > 3 ∧ most < at
const mark: text = \"- \"
rule r_code_has_a_name_that_is_long must then ∀ row ∈ Row · is_code(row.kind) ⇒ row.kind ≠ Kind.none_
pub fn answer(row: Row) → bool = told(row, { most })
rule r_code_is_no_page must then ∀ row ∈ Row · is_code(row.kind) ⇒ row.kind ≠ Kind.page
";

/// One rewrite: the places it changes, each from one text to another.
type Change = &'static [(&'static str, &'static str)];

fn std_loaded() -> Std {
    let kinds = fixture::kinds().expect("fixture kinds");
    let declarations = Declarations::new(kinds, Vec::new()).expect("declarations");
    Std::load(&declarations).expect("std loads")
}

fn unkeyed(std: &Std, texts: [&str; 2], since: Option<&Design>) -> Design {
    let texts = [("parts/parts.fair", texts[0]), ("rows/rows.fair", texts[1])];
    unkeyed_at(std, &texts, since)
}

/// The design of `texts`, each at its path, over the ids table of `since`.
fn unkeyed_at(std: &Std, texts: &[(&str, &str)], since: Option<&Design>) -> Design {
    let file = |(path, text): &(&str, &str)| {
        let path = path.parse::<DesignPath>().expect("design path");
        let text = DesignText::read_bytes(text.as_bytes()).expect("design text");
        (DesignFile::fair(path), text)
    };
    let mut files: BTreeMap<DesignFile, DesignText> = texts.iter().map(file).collect();
    if let Some(ids) = since.and_then(|design| design.files().ids()) {
        files.insert(DesignFile::IDS, ids.clone());
    }
    let read = Design::load(std, files.into_iter().collect());
    assert_eq!(
        read.unread(),
        [] as [DesignPath; 0],
        "each file reads: {texts:#?}"
    );
    read
}

fn design(std: &Std, texts: [&str; 2], since: Option<&Design>) -> Design {
    let read = unkeyed(std, texts, since);
    read.keyed_whole(since).expect("keyed").unwrap_or(read)
}

/// What a change of `from` to `to`, each one place of the design, leaves of
/// each node it reached, by the node's own name.
fn after(std: &Std, before: &Design, changes: &[(&str, &str)]) -> BTreeMap<String, Sameness> {
    let mut texts = [PARTS.to_owned(), MAIN.to_owned()];
    for (from, to) in changes {
        let held: Vec<bool> = texts.iter().map(|text| text.contains(from)).collect();
        assert!(held.contains(&true), "the design holds {from}");
        for text in &mut texts {
            *text = text.replace(from, to);
        }
    }
    let after = design(std, [&texts[0], &texts[1]], Some(before));
    let nodes = after
        .sameness(before)
        .expect("std holds what the checks read");
    (nodes.into_iter())
        .map(|node| {
            let name = node.name.to_string();
            let own = name.rsplit('.').next().unwrap_or(&name).to_owned();
            (own, node.is)
        })
        .collect()
}

/// What each rewrite is, its changes, and the nodes that say what they said.
const SAME: &[(&str, Change, &[&str])] = &[
    (
        "a helper's own name, and the nodes that name it",
        &[("is_code", "x_1")],
        &["x_1", "placed", "r_code_is_no_page"],
    ),
    (
        "a member's name, in a node that reads it",
        &[
            ("row.node", "row.key"),
            ("node:", "key:"),
            ("node = self.node", "key = self.key"),
            ("self.node", "self.key"),
        ],
        &["placed", "moved", "near_is_close"],
    ),
    (
        "a rule's own name, whose line then breaks elsewhere",
        &[(
            "r_code_has_a_name_that_is_long must then ∀ row ∈ Row · is_code(row.kind) ⇒ row.kind ≠ Kind.none_",
            "r_a_rule_whose_name_is_so_long_that_its_line_breaks must then (\n  ∀ row ∈ Row · is_code(row.kind) ⇒ row.kind ≠ Kind.none_\n)",
        )],
        &["r_a_rule_whose_name_is_so_long_that_its_line_breaks"],
    ),
    (
        "the order of a truth",
        &[(
            "row.node ∈ seen ∧ is_code(row.kind)",
            "is_code(row.kind) ∧ row.node ∈ seen",
        )],
        &["placed"],
    ),
    (
        "a part cut out",
        &[(
            "| @line → line > 0 ∧ placed(row, seen)\n)",
            "| @line → below(line) ∧ placed(row, seen)\n)\nfn below(line: int) → bool = ¬ (line ≤ 0)",
        )],
        &["told"],
    ),
    (
        "a part put back",
        &[
            (
                "fn placed(row: Row, seen: set[int]) → bool = row.node ∈ seen ∧ is_code(row.kind)\n",
                "",
            ),
            (
                "none → placed(row, seen)",
                "none → row.node ∈ seen ∧ is_code(row.kind)",
            ),
            (
                "line > 0 ∧ placed(row, seen)",
                "(row.node ∈ seen ∧ line > 0) ∧ is_code(row.kind)",
            ),
        ],
        &["told"],
    ),
    (
        "another form of the same table, and other parameter names",
        &[(
            "fn is_code(kind: Kind) → bool = (\n  match kind | Kind.item → true | Kind.file → true | _ → false\n)",
            "fn is_code(which: Kind) → bool = which ∈ { Kind.item, Kind.file }",
        )],
        &["is_code"],
    ),
    (
        "a function over any type",
        &[(
            "match is_left | true → left | false → right",
            "match ¬ is_left | true → right | false → left",
        )],
        &["side"],
    ),
    (
        "a contract",
        &[("from ≤ self ∧ self ≤ to", "¬ (self < from ∨ self > to)")],
        &["guess"],
    ),
    (
        "a contract that reads what it is of",
        &[("self ⇒ ¬ less(right, left)", "less(right, left) ⇒ ¬ self")],
        &["less"],
    ),
    (
        "an op's body",
        &[("| @at → at + down", "| @at → down + at")],
        &["moved"],
    ),
    (
        "a rule of an op",
        &[("result ⇒ self.node ≤ at", "at < self.node ⇒ ¬ result")],
        &["near_is_close"],
    ),
    ("a const", &[("int = 20", "int = 19 + 1")], &["most"]),
];

#[test]
fn a_rewrite_that_says_the_same_is_the_same() {
    let std = std_loaded();
    let before = design(&std, [PARTS, MAIN], None);
    for (what, changes, same) in SAME {
        let nodes = after(&std, &before, changes);
        for node in *same {
            let is = nodes.get(*node);
            assert!(
                is.is_some_and(Sameness::is_same),
                "{what}: {node} is {is:?}"
            );
        }
    }
}

/// What each rewrite is, its changes, and a node that says something else.
const OTHER: &[(&str, Change, &str)] = &[
    (
        "a value lost from a table",
        &[("| Kind.file → true ", "")],
        "is_code",
    ),
    ("an edge moved by one", &[("line > 0", "line ≥ 0")], "told"),
    (
        "a part cut out wrong",
        &[(
            "| @line → line > 0 ∧ placed(row, seen)\n)",
            "| @line → below(line) ∧ placed(row, seen)\n)\nfn below(line: int) → bool = line < 0",
        )],
        "told",
    ),
    (
        "a weaker contract",
        &[("from ≤ self ∧ self ≤ to", "from ≤ self ∨ self ≤ to")],
        "guess",
    ),
    (
        "a contract nothing meets",
        &[("left = right ⇒ ¬ self", "left = right ⇒ self")],
        "less",
    ),
    (
        "a contract that says more of what it is of",
        &[(
            "self ⇒ ¬ less(right, left)",
            "(self ⇒ ¬ less(right, left)) ∧ ¬ less(left, left)",
        )],
        "less",
    ),
    (
        "a stronger rule of an op with no body",
        &[("result ⇒ self.node ≤ at", "result ⇒ self.node < at")],
        "near_is_close",
    ),
    (
        "a stronger rule that holds as well",
        &[(
            "⇒ row.kind ≠ Kind.page",
            "⇒ row.kind ∈ { Kind.item, Kind.file }",
        )],
        "r_code_is_no_page",
    ),
    ("a const", &[("int = 20", "int = 21")], "most"),
    ("a blank in a quoted text", &[("\"- \"", "\"-\"")], "mark"),
    (
        "a type it takes",
        &[(
            "fn told(row: Row, seen: set[int])",
            "fn told(row: Row, seen: set[int]?)",
        )],
        "told",
    ),
    (
        "a name that is now what it calls something else",
        &[("most", "at")],
        "above",
    ),
    (
        "such a name, in a node whose form changed too",
        &[("most", "at"), ("at > 3 ∧ at < at", "at < at ∧ at > 3")],
        "past",
    ),
    (
        "two members that change places",
        &[(
            "node: int,\n  kind: Kind,\n  line: int?",
            "to: int,\n  kind: Kind,\n  at: int?",
        )],
        "Row",
    ),
    (
        "a name another folder reads",
        &[("answer", "reply")],
        "reply",
    ),
    ("a member's name", &[("page", "leaf")], "Kind"),
    ("a mark", &[("fn told(", "pub fn told(")], "told"),
];

#[test]
fn a_rewrite_that_says_something_else_is_to_look_at() {
    let std = std_loaded();
    let before = design(&std, [PARTS, MAIN], None);
    for (what, changes, node) in OTHER {
        let nodes = after(&std, &before, changes);
        let is = nodes.get(*node);
        assert!(
            matches!(is, Some(Sameness::Look(_))),
            "{what}: {node} is {is:?}"
        );
    }
}

#[test]
fn a_node_only_one_design_holds_is_new_or_gone() {
    let std = std_loaded();
    let before = design(&std, [PARTS, MAIN], None);
    let made = after(
        &std,
        &before,
        &[("section rows\n", "section rows\nconst least: int = 1\n")],
    );
    assert_eq!(made.get("least"), Some(&Sameness::New));
    let gone = after(
        &std,
        &before,
        &[(
            "fn side[T](left: T, right: T, is_left: bool) → T = match is_left | true → left | false → right\n",
            "",
        )],
    );
    assert_eq!(gone.get("side"), Some(&Sameness::Gone));
    assert_eq!(after(&std, &before, &[]), BTreeMap::new());
}

const TWO_LIMITS: [(&str, &str); 2] = [
    ("a/x.fair", "# fair\npub const most: int = 1\n"),
    ("b/x.fair", "# fair\npub const most: int = 2\n"),
];

#[test]
fn a_node_whose_names_come_from_another_folder_now_is_changed() {
    let std = std_loaded();
    let at = |from: &str| {
        let main = format!(
            "# fair\nuse {from} {{ most }}\nfn above(at: int) → bool = most < at\nfn same(at: int) → int = at\nfn past(at: int) → bool = above(at)\n"
        );
        let mut files = TWO_LIMITS.to_vec();
        files.push(("c/x.fair", &main));
        files
            .iter()
            .map(|(at, text)| ((*at).to_owned(), (*text).to_owned()))
            .collect::<Vec<_>>()
    };
    let read = |files: &[(String, String)], since: Option<&Design>| {
        let files: Vec<(&str, &str)> = files.iter().map(|(at, text)| (&**at, &**text)).collect();
        let read = unkeyed_at(&std, &files, since);
        read.keyed_whole(since).expect("keyed").unwrap_or(read)
    };
    let before = read(&at("a"), None);
    let after = read(&at("b"), Some(&before));

    let nodes = after
        .sameness(&before)
        .expect("std holds what the checks read");
    let told: Vec<(String, bool)> = (nodes.iter())
        .map(|node| (node.name.to_string(), node.is.is_same()))
        .collect();
    assert_eq!(told, [("c.above".to_owned(), false)], "{nodes:?}");

    let named = |keys: &mut dyn Iterator<Item = fair_base::NodeKey>| -> Vec<String> {
        let mut names: Vec<String> = keys.map(|key| after.shown(key).to_string()).collect();
        names.sort();
        names
    };
    assert_eq!(
        named(&mut after.changed_nodes(&before).into_iter()),
        ["c.above"]
    );
    let reached = after.reach(&before).nodes;
    let reached: Vec<String> = reached.iter().map(ToString::to_string).collect();
    for name in ["c.above", "c.past"] {
        assert!(
            reached.iter().any(|node| node.contains(name)),
            "{reached:?}"
        );
    }
    assert!(
        !reached.iter().any(|node| node.contains("c.same")),
        "{reached:?}"
    );
}

#[test]
fn a_node_with_no_row_of_its_own_is_never_passed_over() {
    let std = std_loaded();
    let before = design(&std, [PARTS, MAIN], None);
    let refused = before.sameness(&unkeyed(&std, [PARTS, MAIN], None)).err();
    let refused = refused.map(|why| why.to_string());
    assert!(refused.is_some_and(|why| why.contains("run fmt on it first")));
    let more = format!("{MAIN}const least: int = 1\n");
    let after = unkeyed(&std, [PARTS, &more], Some(&before));
    let nodes = after
        .sameness(&before)
        .expect("std holds what the checks read");
    let is: Vec<&Sameness> = nodes.iter().map(|node| &node.is).collect();
    assert_eq!(is, [&Sameness::New]);
}

#[test]
fn a_design_with_a_row_in_doubt_is_compared_with_none() {
    let std = std_loaded();
    let twins = MAIN.replace(
        "const mark",
        "const one: int = 1\nconst two: int = 1\nconst mark",
    );
    let before = design(&std, [PARTS, &twins], None);
    // One const stands where two did, so it could be either.
    let uno = twins.replace(
        "const one: int = 1\nconst two: int = 1\n",
        "const uno: int = 1\n",
    );
    let doubted = design(&std, [PARTS, &uno], Some(&before));
    let edited = uno.replace("int = 20", "int = 21");
    let after = unkeyed(&std, [PARTS, &edited], Some(&doubted));
    for (now, was) in [(&after, &doubted), (&doubted, &before)] {
        let refused = now.sameness(was).err().map(|why| why.to_string());
        assert!(
            refused.as_ref().is_some_and(|why| why.contains("in doubt")),
            "{refused:?}"
        );
    }
}

/// Lines that each add a node of their own, with whether it is a helper.
const MORE: &[(&str, bool)] = &[
    ("const least: int = 1", true),
    ("fn low(at: int) → bool = at < most", true),
    (
        "fn lined(kind: Kind) → bool\n  | Kind.item → true\n  | _ → false",
        true,
    ),
    ("pub fn high(at: int) → bool = most < at", false),
    ("fn rough(at: int) → int ∈ int where at ≤ self", false),
    ("fn kept(at: int) → int = at\n  via must_use", false),
    ("fn ruled(at: int) → int", false),
    ("enum Side = left | right", false),
    ("rule r_most_is_more_than_one must then most > 1", false),
];

#[test]
fn a_new_or_gone_helper_says_nothing_of_its_own() {
    let std = std_loaded();
    let main = |lines: &str| MAIN.replace("section rows\n", &format!("section rows\n{lines}\n"));
    let plain = design(&std, [PARTS, MAIN], None);
    for (lines, is_helper) in MORE {
        let more = design(&std, [PARTS, &main(lines)], Some(&plain));
        for (before, after, is) in [
            (&plain, &more, Sameness::New),
            (&more, &plain, Sameness::Gone),
        ] {
            let nodes = after
                .sameness(before)
                .expect("std holds what the checks read");
            assert_ne!(nodes, [], "{lines}");
            for node in nodes {
                assert_eq!((&node.is, node.is_helper), (&is, *is_helper), "{node}");
            }
        }
    }
}

#[test]
fn a_case_line_added_to_a_function_is_no_helper() {
    let std = std_loaded();
    let main = |cases: &str| {
        let lined = format!("section rows\nfn lined(kind: Kind) → bool\n{cases}  | _ → false\n");
        MAIN.replace("section rows\n", &lined)
    };
    let before = design(&std, [PARTS, &main("  | Kind.item → true\n")], None);
    let cases = "  | Kind.item → true\n  | Kind.file → true\n";
    let after = design(&std, [PARTS, &main(cases)], Some(&before));
    let nodes = after
        .sameness(&before)
        .expect("std holds what the checks read");
    assert_ne!(nodes, []);
    for node in nodes {
        assert!(!node.is.is_same() && !node.is_helper, "{node}");
    }
}
