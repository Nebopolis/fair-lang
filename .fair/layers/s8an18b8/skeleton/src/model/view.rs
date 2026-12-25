//! The layout std.view states for a view at a command: the members it shows,
//! the one output it writes of each element's values, and where a command's
//! output departs from it.

use std::collections::BTreeSet;
use std::fmt;
use std::num::NonZeroU32;

use fair_base::Name;
use fair_lang_derive::OwnEnum;
use fair_names::language::LibraryEnum;
use fair_names::symbols::{FieldId, FnId, Group as _, RecordId, Sym, VariantId};
use fair_syntax::NodeRef;
use fair_terms::{CallRef, TermRef};
use fair_types::kind::TyId;
use fair_value::{EvalValue, MemberPath, ValueOf};

use super::Modelled;
use super::declared::{Any, Declared, kind};
use super::value::ModelPartial;
use crate::std_items::GivenFn;
use crate::std_items::role::ModelFn;

/// The spaces between the widest cell of a table's column and the next column.
const GAP: usize = 2;

/// A view at a command that states a layout: each member it shows, in the
/// order its lines write them, how they are written, and what it is of.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct ViewLayout {
    lines: Lines,
    members: Vec<MemberPath>,
    of: Option<Sym>,
}

/// The lines of a layout: the name of each member, in order, and how they
/// are written.
#[derive(Clone, PartialEq, Eq, Debug)]
struct Lines {
    names: Vec<Name>,
    layout: LineLayout,
}

/// How each element of the answer is written (`std.view.line_layout`).
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, OwnEnum)]
pub(crate) enum LineLayout {
    /// A block of a `name: value` line for each member, an empty line between
    /// elements (`fields`).
    Fields,
    /// A line of the names, then a line for each element, each value at its
    /// name's column (`table`).
    Table,
}

impl LibraryEnum for LineLayout {}

/// The cells of one element, one for each shown member in the view's order:
/// the text of its value, empty where it has none.
type Row = Vec<String>;

impl ViewLayout {
    /// The record of a view, whose values are the views a design declares.
    #[must_use]
    pub fn record(model: &Modelled) -> Declared<'_, kind::Record> {
        todo!()
    }

    /// The layout a value of std.view's `view` states, none where it is at
    /// no command or its command states no layout.
    ///
    /// # Errors
    /// A field of the view holds no value or a value of another form than
    /// its type gives, std declares no `line_layout`, or two members it
    /// shows are written under one name.
    pub fn read(view: &ModelPartial<'_>) -> Result<Option<ViewLayout>, UnreadLayout> {
        todo!()
    }

    /// Each line where `output`, the text a command wrote, departs from the
    /// layout, in line order; none where it fits. Output that reads as cells
    /// fits where it is the lines the layout writes of those cells.
    #[must_use]
    pub fn misfits(&self, output: &str) -> Vec<OutputMisfit> {
        todo!()
    }

    /// The lines the layout writes of `elements`, in their order, each
    /// shown member's cell as `cell` gives it of the element; none where
    /// `cell` gives no text.
    ///
    /// # Errors
    /// What `cell` fails with.
    pub fn lines<'e, E>(
        &self,
        elements: impl IntoIterator<Item = &'e EvalValue>,
        mut cell: impl FnMut(&MemberPath, &'e EvalValue) -> Result<Option<String>, E>,
    ) -> Result<Option<Vec<String>>, E> {
        todo!()
    }

    /// The text of `value` in a line: a text as it is, an int in decimal, a
    /// bool as `true` or `false`, `none` as no text, and a variant as `word`
    /// gives the `cli.word` it carries, else as its name with `-` for `_`.
    /// None where it has no text in a line, as a text that holds a line
    /// break or a value of any other form.
    ///
    /// # Errors
    /// What `word` fails with.
    pub fn spelled<E>(
        model: &Modelled,
        value: &EvalValue,
        word: impl FnOnce(VariantId, RecordId, FieldId) -> Result<Option<String>, E>,
    ) -> Result<Option<String>, E> {
        todo!()
    }

    /// Each call of std.view's `lines` the design's bodies write, with its
    /// node and the declaration its view argument names, where it names one.
    #[must_use]
    pub fn calls(model: &Modelled) -> Vec<(NodeRef, Declared<'_, Any>)> {
        todo!()
    }

    /// Each member it shows whose value its lines do not write: a path
    /// whose fields are not each laid out by the one record or enum the
    /// step before reaches, what the view is of first, or a member whose
    /// type is no text, int, bool or enum.
    #[must_use]
    pub fn unwritten(&self, model: &Modelled) -> Vec<&MemberPath> {
        todo!()
    }
}

impl Lines {
    /// Each line where `output` departs from the layout, in line order.
    fn misfits(&self, output: &str) -> Vec<OutputMisfit> {
        todo!()
    }

    /// The lines the layout writes of `rows`, each element's cells in the
    /// order the view shows its members.
    fn write(&self, rows: &[Row]) -> Vec<String> {
        todo!()
    }

    /// The place among the shown members of `name`, written in an element
    /// or the header; a misfit where it is no shown member or is written
    /// twice.
    fn written(
        &self,
        name: &str,
        seen: &mut BTreeSet<usize>,
        at: usize,
        found: &mut Found,
    ) -> Option<usize> {
        todo!()
    }

    /// Records each shown member not in `seen` as missing at the line with
    /// the zero-based index `at`.
    fn missing(&self, seen: &BTreeSet<usize>, at: usize, found: &mut Found) {
        todo!()
    }

    fn read_fields(&self, lines: &[&str], found: &mut Found) -> Vec<Row> {
        todo!()
    }

    fn read_table(&self, lines: &[&str], found: &mut Found) -> Vec<Row> {
        todo!()
    }
}

/// The misfits of one output, in the order found.
#[derive(Default)]
struct Found(Vec<OutputMisfit>);

impl Found {
    /// Records `how` at the line with the zero-based index `at`.
    fn push(&mut self, at: usize, how: Misfit) {
        todo!()
    }
}

/// A line of a command's output that departs from its view's layout.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct OutputMisfit {
    line: NonZeroU32,
    how: Misfit,
}

/// How a line departs from the layout.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Misfit {
    /// The line names no shown member where the layout writes a member's
    /// name: a fields line with no name and colon, or a word of the table's
    /// first line.
    Unknown,
    /// The member is named twice in one element or in the table's first
    /// line.
    Twice {
        /// The member named again.
        member: Name,
    },
    /// A table row's value of the member does not start at its column: the
    /// value before it runs into the column, or it starts after it.
    Misaligned {
        /// The member whose value is out of its column.
        member: Name,
    },
    /// An element's lines, or the table's first line, do not name the
    /// member, as an empty output where a table writes its line of names.
    Missing {
        /// The member that is not named.
        member: Name,
    },
    /// A line the layout does not write: a second empty line between
    /// elements, or one past the lines it writes.
    Extra,
    /// The line holds the cells the layout reads, and the layout writes
    /// them otherwise: in another order, or with other spaces between.
    Written {
        /// The line as the layout writes it.
        line: String,
    },
}

impl fmt::Display for OutputMisfit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// Why a value of std.view's `view` gives no layout: a form its reader
/// cannot read where its type gives another, or members it shows that its
/// lines cannot tell apart.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum UnreadLayout {
    /// `of`, `at` or `shows` holds no value.
    Unwritten,
    /// `at` holds no variant of the surface.
    NotSurface,
    /// std declares no `line_layout` the model reads.
    NoLayouts,
    /// A command's `layout` holds no variant of `line_layout`.
    NotLayout,
    /// `shows` holds no list of members.
    NotMembers,
    /// `of` holds no type.
    NotType,
    /// Two members it shows are written under one name, so its lines do
    /// not read back by name: each as its path is written, in the order
    /// it shows them.
    OneName(Box<[Box<str>; 2]>),
}

impl fmt::Display for UnreadLayout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(layout: LineLayout, names: &[&str]) -> Lines {
        todo!()
    }

    fn said(layout: &Lines, output: &str) -> Vec<String> {
        todo!()
    }

    fn rows(rows: &[&[&str]]) -> Vec<Row> {
        todo!()
    }

    #[test]
    fn a_table_puts_each_column_two_spaces_past_the_widest_cell_before_it() {
        todo!()
    }

    #[test]
    fn a_table_row_with_no_value_in_any_column_is_an_empty_line_that_reads_back() {
        todo!()
    }

    #[test]
    fn a_table_whose_columns_come_in_another_order_is_refused() {
        todo!()
    }

    #[test]
    fn a_table_value_that_runs_into_the_next_column_is_misaligned() {
        todo!()
    }

    #[test]
    fn a_table_header_with_an_unknown_a_repeated_and_a_missing_name_is_a_misfit() {
        todo!()
    }

    #[test]
    fn a_fields_answer_writes_each_member_in_order_and_one_with_no_value_bare() {
        todo!()
    }

    #[test]
    fn fields_lines_with_an_unknown_name_a_repeat_and_a_missing_member_are_misfits() {
        todo!()
    }

    #[test]
    fn output_with_windows_line_ends_reads_as_its_lines() {
        todo!()
    }
}
