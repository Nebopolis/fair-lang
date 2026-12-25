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
    todo!()
}

fn output(text: &str) -> CommandOutput {
    todo!()
}

fn named(name: &str) -> NodeName {
    todo!()
}

#[test]
fn a_view_with_a_layout_compares_the_output_and_a_view_with_none_is_an_error() {
    todo!()
}

#[test]
fn a_path_member_is_read_and_written_under_its_last_fields_name() {
    todo!()
}

#[test]
fn a_table_with_a_wider_gap_or_its_columns_in_another_order_is_refused() {
    todo!()
}
