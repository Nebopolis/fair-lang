//! The ids tables of two branches, merged row by row.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(
    clippy::expect_used,
    clippy::panic,
    reason = "test helpers fail loudly"
)]

use fair_edit::{IdsMeeting, IdsMerged, IdsMet, IdsTable, IdsUnread};
use fair_form::{Format as _, Whole};

const NODE: &str = "aaaaaaa1\tfn\tjobs\t\tnext\t00000001";

fn table(rows: &[&str]) -> IdsTable {
    IdsTable::read_bytes(text(rows).as_bytes()).expect("an ids table")
}

fn text(rows: &[&str]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    format!("# fair-ids 1\n{}\n", rows.join("\n"))
}

/// The merged rows and how many of them fmt restates, alike in both orders but for the fingerprint of a restated row.
fn settled(base: &[&str], ours: &[&str], theirs: &[&str]) -> (String, usize) {
    let one =
        |ours: &[&str], theirs: &[&str]| match table(ours).merged(&table(base), &table(theirs)) {
            IdsMerged::Settled { table, restated } => (Whole::printed(&table).0, restated.len()),
            IdsMerged::Met(meeting) => panic!("they meet: {:?}", meeting.met()),
        };
    let (merged, swapped) = (one(ours, theirs), one(theirs, ours));
    assert_eq!(merged.1, swapped.1);
    if merged.1 == 0 {
        assert_eq!(merged.0, swapped.0);
    }
    merged
}

/// The text of the merge and how many meetings it holds, which is no ids table in either order.
fn met(base: &[&str], ours: &[&str], theirs: &[&str]) -> (String, Vec<IdsMet>) {
    let said = |meeting: &IdsMeeting| (Whole::printed(meeting).0, meeting.met().to_vec());
    let one =
        |ours: &[&str], theirs: &[&str]| match table(ours).merged(&table(base), &table(theirs)) {
            IdsMerged::Met(meeting) => said(&meeting),
            IdsMerged::Settled { .. } => panic!("they settle"),
        };
    let (merged, swapped) = (one(ours, theirs), one(theirs, ours));
    assert_eq!(merged.1, swapped.1);
    for text in [&merged.0, &swapped.0] {
        assert!(IdsTable::read_bytes(text.as_bytes()).is_err(), "{text}");
    }
    merged
}

#[test]
fn each_side_s_rows_reach_the_merge_in_the_table_s_order() {
    let (gone, kept) = ("aaaaaaa0\tfn\tjobs\t\told\t00000000", NODE);
    let (mine, yours) = (
        "aaaaaaa2\tfn\tjobs\t\tmine\t00000002",
        "aaaaaaa3\tfn\tjobs\t\tyours\t00000003",
    );
    let merged = settled(&[gone, kept], &[gone, kept, yours], &[kept, mine]);
    assert_eq!(merged, (text(&[kept, mine, yours]), 0));
}

#[test]
fn a_move_and_a_rename_and_an_edit_of_one_node_all_stay() {
    let moved = "aaaaaaa1\tfn\twork\t\tnext\t00000001";
    let renamed = "aaaaaaa1\tfn\tjobs\t\tfollowing\t00000009";
    let merged = settled(&[NODE], &[moved], &[renamed]);
    assert_eq!(
        merged,
        (text(&["aaaaaaa1\tfn\twork\t\tfollowing\t00000009"]), 0)
    );
}

#[test]
fn two_edits_of_one_node_leave_its_fingerprint_to_fmt() {
    let (one, other) = (
        "aaaaaaa1\tfn\tjobs\t\tnext\t0000000a",
        "aaaaaaa1\tfn\tjobs\t\tnext\t0000000b",
    );
    assert_eq!(settled(&[NODE], &[one], &[other]), (text(&[one]), 1));
    // Both branches hold the commit that minted the node, and each edited it since.
    assert_eq!(settled(&[], &[one], &[other]), (text(&[one]), 1));
}

#[test]
fn a_row_the_sides_changed_apart_is_a_conflict_that_names_it() {
    let (one, other) = (
        "aaaaaaa1\tfn\tjobs\t\tfirst\t00000001",
        "aaaaaaa1\tfn\tjobs\t\tsecond\t00000001",
    );
    let kept = "aaaaaaa2\tfn\tjobs\t\tkept\t00000002";
    let (marked, meetings) = met(&[NODE, kept], &[one, kept], &[other, kept]);
    assert_eq!(
        marked,
        format!("# fair-ids 1\n<<<<<<< ours\n{one}\n=======\n{other}\n>>>>>>> theirs\n{kept}\n")
    );
    assert_eq!(meetings.len(), 1);
    // One key that the branches gave two nodes, and a node one side edited and the other removed.
    met(&[], &[one], &[other]);
    met(&[NODE], &["aaaaaaa1\tfn\tjobs\t\tnext\t0000000a"], &[]);
}

#[test]
fn a_node_each_branch_keyed_itself_is_one_conflict_of_both_rows() {
    let (one, other) = (NODE, "aaaaaaa3\tfn\tjobs\t\tnext\t00000001");
    let between = "aaaaaaa2\tfn\tjobs\t\tkept\t00000002";
    let (marked, meetings) = met(&[between], &[one, between], &[between, other]);
    assert_eq!(
        marked,
        format!("# fair-ids 1\n<<<<<<< ours\n{one}\n=======\n{other}\n>>>>>>> theirs\n{between}\n")
    );
    assert_eq!(meetings.len(), 1);
    // An unnamed node is told by its text.
    let (one, other) = (
        "bbbbbbb1\tcase\tjobs\taaaaaaa1\t\t00000001",
        "bbbbbbb2\tcase\tjobs\taaaaaaa1\t\t00000001",
    );
    met(&[NODE], &[NODE, one], &[NODE, other]);
    settled(
        &[NODE],
        &[NODE, one],
        &[NODE, "bbbbbbb2\tcase\tjobs\taaaaaaa1\t\t00000002"],
    );
}

#[test]
fn a_table_with_a_line_that_does_not_read_or_a_key_twice_is_none() {
    let refused = |text: &str| {
        let why: IdsUnread = IdsTable::read_bytes(text.as_bytes()).expect_err("no ids table");
        why.to_string()
    };
    assert!(refused(&text(&[NODE, "<<<<<<< ours"])).contains("line 3"));
    assert!(refused(&text(&[NODE, NODE])).contains("aaaaaaa1"));
    assert!(refused("# fair-ids 2\n").contains("line 1"));
    assert_eq!(Whole::printed(&table(&[])).0, "");
}
