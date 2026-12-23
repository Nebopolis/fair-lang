//! A command's output compared with the layout of the view at that command.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::expect_used, reason = "test helpers fail loudly")]

use fair_base::{DesignFile, DesignPath, TextFile};
use fair_edit::DesignTexts as _;
use fair_form::Format as _;
use fair_lang::{CommandOutput, Declarations, Design, DesignText, NodeName, Std, fixture};

const VIEWS: &str = "# fair
use std.view
record keeper { called: text }
record note { title: text, words: int, keeper: keeper? }
view.view listed { of = note, at = command { program = \"tool\", words = [\"list\"], layout = LAYOUT }, shows = [title, words] }
view.view kept { of = note, at = command { program = \"tool\", words = [\"kept\"], layout = LAYOUT }, shows = [title, keeper.called] }
view.view bare { of = note, at = command { program = \"tool\", words = [\"show\"] }, shows = [title] }
";

fn design() -> Design {
    let kinds = fixture::kinds().expect("the fixture kinds read");
    let declarations = Declarations::new(kinds, Vec::new()).expect("no two codes share a spelling");
    let std = Std::load(&declarations).expect("std loads");
    let path = "a/x.fair".parse::<DesignPath>().expect("a design path");
    let text = DesignText::read_bytes(VIEWS.replace("LAYOUT", "view.line_layout.table").as_bytes())
        .expect("design text");
    let unkeyed = Design::load(&std, [(DesignFile::fair(path), text)].into_iter().collect());
    // A node is named by its key, which the ids table fmt mints gives it.
    let minted = unkeyed.minted(None).expect("it formats");
    let fair = (unkeyed.files().texts().iter())
        .filter(|(file, _)| file.as_fair().is_some())
        .map(|(file, text)| (DesignFile::from(file.clone()), text.clone()));
    let ids =
        (minted.files().get(&TextFile::Ids).cloned().flatten()).map(|ids| (DesignFile::IDS, ids));
    Design::load(&std, fair.chain(ids).collect())
}

fn output(text: &str) -> CommandOutput {
    CommandOutput::read_bytes(text.as_bytes()).expect("text")
}

fn named(name: &str) -> NodeName {
    name.parse().expect("a node name")
}

#[test]
fn a_view_with_a_layout_compares_the_output_and_a_view_with_none_is_an_error() {
    let design = design();
    let fits = design
        .view_output(
            &named("listed"),
            &output("title      words\nsome note  12\n"),
        )
        .expect("the view is laid out");
    assert_eq!(fits, Vec::new());

    let departs = design
        .view_output(
            &named("listed"),
            &output("title      words\nsome note long12\n"),
        )
        .expect("the view is laid out");
    assert_eq!(
        departs.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["line 2: the value of `words` does not start at its column"]
    );

    let unlaid = design
        .view_output(&named("bare"), &output(""))
        .expect_err("a view with no layout is not laid out");
    assert!(
        unlaid
            .to_string()
            .contains("is no view laid out at a command")
    );
}

#[test]
fn a_path_member_is_read_and_written_under_its_last_fields_name() {
    let design = design();
    let said = |text: &str| {
        (design.view_output(&named("kept"), &output(text)))
            .expect("the view is laid out")
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        said("title   called\nfirst   ada\nsecond\n"),
        Vec::<String>::new()
    );
    assert_eq!(
        said("title   keeper.called\nfirst   ada\n"),
        [
            "line 1: names no member the view shows",
            "line 1: does not name `called`"
        ]
    );
}

#[test]
fn a_table_with_a_wider_gap_or_its_columns_in_another_order_is_refused() {
    let design = design();
    let said = |text: &str| {
        (design.view_output(&named("listed"), &output(text)))
            .expect("the view is laid out")
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        said("title      words\nsome note  12\n"),
        Vec::<String>::new()
    );
    assert_eq!(
        said("title       words\nsome note   12\n"),
        [
            "line 1: the layout writes the line as `title      words`",
            "line 2: the layout writes the line as `some note  12`"
        ]
    );
    assert_eq!(
        said("words  title\n12     some note\n"),
        [
            "line 1: the layout writes the line as `title      words`",
            "line 2: the layout writes the line as `some note  12`"
        ]
    );
}
