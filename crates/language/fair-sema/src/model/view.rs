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
        Declared::of(model, Sym::from(model.vocab().view.record))
    }

    /// The layout a value of std.view's `view` states, none where it is at
    /// no command or its command states no layout.
    ///
    /// # Errors
    /// A field of the view holds no value or a value of another form than
    /// its type gives, std declares no `line_layout`, or two members it
    /// shows are written under one name.
    pub fn read(view: &ModelPartial<'_>) -> Result<Option<ViewLayout>, UnreadLayout> {
        let model = view.model;
        let roles = model.vocab().view;
        let field = |id| {
            view.field(Declared::of(model, Sym::from(id)))
                .ok_or(UnreadLayout::Unwritten)
        };
        let at = field(roles.at)?;
        let ValueOf::Variant(_) = at.raw() else {
            return Err(UnreadLayout::NotSurface);
        };
        // Only a command's variant holds the layout field.
        let Some(layout) = at.field(Declared::of(model, Sym::from(roles.layout))) else {
            return Ok(None);
        };
        if let ValueOf::None = layout.raw() {
            return Ok(None);
        }
        let cases = model
            .cases::<LineLayout>()
            .map_err(|_| UnreadLayout::NoLayouts)?;
        let layout = cases
            .case(layout.raw())
            .map_err(|_| UnreadLayout::NotLayout)?;
        let symbols = model.signed().names().symbols();
        let (mut names, mut members): (Vec<Name>, Vec<MemberPath>) = (Vec::new(), Vec::new());
        for member in field(roles.shows)?
            .members()
            .ok_or(UnreadLayout::NotMembers)?
        {
            let ValueOf::Member(path) = member.raw() else {
                return Err(UnreadLayout::NotMembers);
            };
            // A member listed again is std.view's finding at the view.
            if members.contains(path) {
                continue;
            }
            let name = symbols.get(path.last()).name();
            if let Some(first) = names.iter().position(|one| one == name) {
                return Err(UnreadLayout::OneName(Box::new([
                    members[first].written(symbols).into(),
                    path.written(symbols).into(),
                ])));
            }
            names.push(name.clone());
            members.push(path.clone());
        }
        let of = field(roles.of)?;
        let ValueOf::Type(of) = of.raw() else {
            return Err(UnreadLayout::NotType);
        };
        let of = model.signed().types().ty(*of).holder();
        Ok(Some(ViewLayout {
            lines: Lines { names, layout },
            members,
            of,
        }))
    }

    /// Each line where `output`, the text a command wrote, departs from the
    /// layout, in line order; none where it fits. Output that reads as cells
    /// fits where it is the lines the layout writes of those cells.
    #[must_use]
    pub fn misfits(&self, output: &str) -> Vec<OutputMisfit> {
        self.lines.misfits(output)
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
        let mut rows = Vec::new();
        for element in elements {
            let mut row = Vec::with_capacity(self.members.len());
            for member in &self.members {
                let Some(text) = cell(member, element)? else {
                    return Ok(None);
                };
                row.push(text);
            }
            rows.push(row);
        }
        Ok(Some(self.lines.write(&rows)))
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
        if let Some(text) = value.optional_text() {
            let text = text.unwrap_or_default();
            return Ok((!text.contains('\n')).then(|| text.to_owned()));
        }
        if let Some(n) = value.as_num() {
            return Ok(n.as_int().map(|whole| whole.to_string()));
        }
        if let Some(holds) = value.as_bool() {
            return Ok(Some(holds.to_string()));
        }
        let Some(variant) = value.named().and_then(VariantId::of) else {
            return Ok(None);
        };
        if let Some((mark, name)) = model.vocab().view.word
            && let Some(word) = word(variant, mark, name)?
        {
            return Ok(Some(word));
        }
        let name = model
            .signed()
            .names()
            .symbols()
            .get(variant.symbol())
            .name();
        Ok(Some(name.as_str().replace('_', "-")))
    }

    /// Each call of std.view's `lines` the design's bodies write, with its
    /// node and the declaration its view argument names, where it names one.
    #[must_use]
    pub fn calls(model: &Modelled) -> Vec<(NodeRef, Declared<'_, Any>)> {
        let vocab = model.vocab();
        let lines = |call: &CallRef<'_>| {
            let given = call
                .callee
                .fn_id()
                .and_then(|function| vocab.given_fn(function));
            matches!(given, Some(GivenFn::Model(ModelFn::ViewLines)))
        };
        let mut found = Vec::new();
        for body in model.written_bodies() {
            for call in body.roots().flat_map(TermRef::calls).filter(lines) {
                if let Some(view) = call.args().next().and_then(TermRef::refers) {
                    found.push((call.term.at(), Declared::of(model, view)));
                }
            }
        }
        found
    }

    /// Each member it shows whose value its lines do not write: a path
    /// whose fields are not each laid out by the one record or enum the
    /// step before reaches, what the view is of first, or a member whose
    /// type is no text, int, bool or enum.
    #[must_use]
    pub fn unwritten(&self, model: &Modelled) -> Vec<&MemberPath> {
        let names = model.signed().names();
        let sigs = model.signed().sigs();
        let types = model.signed().types();
        let plain = |ty: Option<TyId>| ty.is_some_and(|ty| types.ty(ty).plain_text());
        let writes = |member: &MemberPath| {
            if let [step] = member.steps()
                && let Some(function) = FnId::of(*step)
            {
                return plain(sigs.of(function).ok().and_then(|sig| sig.result));
            }
            let mut holder = self.of;
            let mut ty = None;
            for step in member.steps() {
                let Some(field) = FieldId::of(*step) else {
                    return false;
                };
                let laid =
                    holder.is_some_and(|of| names.layouts().lays_out(names.symbols(), of, field));
                if !laid {
                    return false;
                }
                ty = sigs.of(field).ok().copied();
                // A path steps into one record or enum, through an optional
                // and never through a collection, as an element's value does.
                holder = ty.and_then(|ty| {
                    let one = types.ty(ty).without_none();
                    one.element().is_none().then(|| one.holder()).flatten()
                });
            }
            plain(ty)
        };
        (self.members.iter())
            .filter(|member| !writes(member))
            .collect()
    }
}

impl Lines {
    /// Each line where `output` departs from the layout, in line order.
    fn misfits(&self, output: &str) -> Vec<OutputMisfit> {
        let lines: Vec<&str> = if output.is_empty() {
            Vec::new()
        } else {
            output
                .strip_suffix('\n')
                .unwrap_or(output)
                .split('\n')
                .map(|line| line.strip_suffix('\r').unwrap_or(line))
                .collect()
        };
        let mut found = Found::default();
        let rows = match self.layout {
            LineLayout::Fields => self.read_fields(&lines, &mut found),
            LineLayout::Table => self.read_table(&lines, &mut found),
        };
        if found.0.is_empty() {
            let written = self.write(&rows);
            for at in 0..lines.len().max(written.len()) {
                match (lines.get(at), written.get(at)) {
                    (Some(line), Some(writes)) if line == writes => {}
                    (_, Some(writes)) => found.push(
                        at,
                        Misfit::Written {
                            line: writes.clone(),
                        },
                    ),
                    (Some(_), None) => found.push(at, Misfit::Extra),
                    (None, None) => {}
                }
            }
        }
        found.0.sort_by_key(|misfit| misfit.line);
        found.0
    }

    /// The lines the layout writes of `rows`, each element's cells in the
    /// order the view shows its members.
    fn write(&self, rows: &[Row]) -> Vec<String> {
        match self.layout {
            LineLayout::Fields => {
                let mut lines = Vec::new();
                for (nth, row) in rows.iter().enumerate() {
                    if nth > 0 {
                        lines.push(String::new());
                    }
                    for (name, cell) in self.names.iter().zip(row) {
                        lines.push(if cell.is_empty() {
                            format!("{}:", name.as_str())
                        } else {
                            format!("{}: {cell}", name.as_str())
                        });
                    }
                }
                lines
            }
            LineLayout::Table => {
                let names: Row = self.names.iter().map(|n| n.as_str().to_owned()).collect();
                let every = || std::iter::once(&names).chain(rows);
                let mut starts = Vec::with_capacity(names.len());
                let mut start = 0;
                for column in 0..names.len() {
                    starts.push(start);
                    let widest = every()
                        .filter_map(|row| row.get(column))
                        .map(|cell| cell.chars().count())
                        .max()
                        .unwrap_or(0);
                    start += widest + GAP;
                }
                every()
                    .map(|row| {
                        let mut line = String::new();
                        let mut width = 0;
                        for (cell, &start) in row.iter().zip(&starts) {
                            if cell.is_empty() {
                                continue;
                            }
                            line.extend(std::iter::repeat_n(' ', start.saturating_sub(width)));
                            line.push_str(cell);
                            width = start + cell.chars().count();
                        }
                        line
                    })
                    .collect()
            }
        }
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
        let Some(member) = self.names.iter().position(|shown| shown.as_str() == name) else {
            found.push(at, Misfit::Unknown);
            return None;
        };
        if seen.insert(member) {
            Some(member)
        } else {
            found.push(
                at,
                Misfit::Twice {
                    member: self.names[member].clone(),
                },
            );
            None
        }
    }

    /// Records each shown member not in `seen` as missing at the line with
    /// the zero-based index `at`.
    fn missing(&self, seen: &BTreeSet<usize>, at: usize, found: &mut Found) {
        for (_, member) in (self.names.iter().enumerate()).filter(|(nth, _)| !seen.contains(nth)) {
            found.push(
                at,
                Misfit::Missing {
                    member: member.clone(),
                },
            );
        }
    }

    fn read_fields(&self, lines: &[&str], found: &mut Found) -> Vec<Row> {
        let mut rows = Vec::new();
        let mut at = 0;
        loop {
            while lines.get(at).is_some_and(|line| line.is_empty()) {
                found.push(at, Misfit::Extra);
                at += 1;
            }
            if at == lines.len() {
                return rows;
            }
            let mut seen = BTreeSet::new();
            let mut row = vec![String::new(); self.names.len()];
            while let Some(line) = lines.get(at).filter(|line| !line.is_empty()) {
                let named = line
                    .split_once(':')
                    .filter(|(_, value)| value.is_empty() || value.starts_with(' '));
                match named {
                    Some((name, value)) => {
                        if let Some(member) = self.written(name, &mut seen, at, found) {
                            value
                                .strip_prefix(' ')
                                .unwrap_or(value)
                                .clone_into(&mut row[member]);
                        }
                    }
                    None => found.push(at, Misfit::Unknown),
                }
                at += 1;
            }
            // The element's last line, where its lines end without the member's.
            self.missing(&seen, at.saturating_sub(1), found);
            rows.push(row);
            if at == lines.len() {
                return rows;
            }
            let separator = at;
            at += 1;
            if at == lines.len() {
                found.push(separator, Misfit::Extra);
                return rows;
            }
        }
    }

    fn read_table(&self, lines: &[&str], found: &mut Found) -> Vec<Row> {
        let Some(header) = lines.first() else {
            self.missing(&BTreeSet::new(), 0, found);
            return Vec::new();
        };
        let mut seen = BTreeSet::new();
        let mut columns: Vec<(usize, Option<usize>)> = Vec::new();
        let cells: Vec<char> = header.chars().collect();
        let mut at = 0;
        while at < cells.len() {
            if cells[at] == ' ' {
                at += 1;
                continue;
            }
            let start = at;
            while at < cells.len() && cells[at] != ' ' {
                at += 1;
            }
            let word: String = cells[start..at].iter().collect();
            columns.push((start, self.written(&word, &mut seen, 0, found)));
        }
        self.missing(&seen, 0, found);
        let mut rows = Vec::new();
        // An empty line is an element with no value in any column.
        for (at, line) in lines.iter().enumerate().skip(1) {
            let cells: Vec<char> = line.chars().collect();
            let mut row = vec![String::new(); self.names.len()];
            for (nth, &(column, member)) in columns.iter().enumerate() {
                let Some(member) = member else {
                    continue;
                };
                if cells.len() <= column {
                    break;
                }
                let end = columns
                    .get(nth + 1)
                    .map_or(cells.len(), |(next, _)| (*next).min(cells.len()));
                let runs_in = column > 0 && cells[column - 1] != ' ';
                let starts_late =
                    cells[column] == ' ' && cells[column..end].iter().any(|c| *c != ' ');
                if runs_in || starts_late {
                    found.push(
                        at,
                        Misfit::Misaligned {
                            member: self.names[member].clone(),
                        },
                    );
                }
                let cell: String = cells[column..end].iter().collect();
                cell.trim_end_matches(' ').clone_into(&mut row[member]);
            }
            rows.push(row);
        }
        rows
    }
}

/// The misfits of one output, in the order found.
#[derive(Default)]
struct Found(Vec<OutputMisfit>);

impl Found {
    /// Records `how` at the line with the zero-based index `at`.
    fn push(&mut self, at: usize, how: Misfit) {
        let line = u32::try_from(at + 1)
            .ok()
            .and_then(NonZeroU32::new)
            .unwrap_or(NonZeroU32::MAX);
        self.0.push(OutputMisfit { line, how });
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
        write!(f, "line {}: ", self.line)?;
        match &self.how {
            Misfit::Unknown => write!(f, "names no member the view shows"),
            Misfit::Twice { member } => write!(f, "names `{}` again", member.as_str()),
            Misfit::Misaligned { member } => {
                write!(
                    f,
                    "the value of `{}` does not start at its column",
                    member.as_str()
                )
            }
            Misfit::Missing { member } => write!(f, "does not name `{}`", member.as_str()),
            Misfit::Extra => write!(f, "a line the layout does not write"),
            Misfit::Written { line } => write!(f, "the layout writes the line as `{line}`"),
        }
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
        match self {
            UnreadLayout::NotType => f.write_str("its `of` holds no type"),
            UnreadLayout::Unwritten => f.write_str("its `of`, `at` or `shows` holds no value"),
            UnreadLayout::NotSurface => f.write_str("its `at` holds no surface"),
            UnreadLayout::NoLayouts => f.write_str("std declares no `line_layout`"),
            UnreadLayout::NotLayout => f.write_str("its command's `layout` holds no `line_layout`"),
            UnreadLayout::NotMembers => f.write_str("its `shows` holds no list of members"),
            UnreadLayout::OneName(both) => {
                let [first, second] = &**both;
                write!(
                    f,
                    "it shows `{first}` and `{second}` under one name, so its lines do not read back by name: show a function in place of one"
                )
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(layout: LineLayout, names: &[&str]) -> Lines {
        Lines {
            names: names
                .iter()
                .map(|name| name.parse().expect("a name"))
                .collect(),
            layout,
        }
    }

    fn said(layout: &Lines, output: &str) -> Vec<String> {
        layout
            .misfits(output)
            .iter()
            .map(ToString::to_string)
            .collect()
    }

    fn rows(rows: &[&[&str]]) -> Vec<Row> {
        (rows.iter())
            .map(|row| row.iter().map(|cell| (*cell).to_owned()).collect())
            .collect()
    }

    #[test]
    fn a_table_puts_each_column_two_spaces_past_the_widest_cell_before_it() {
        let table = layout(LineLayout::Table, &["title", "pinned", "words"]);
        let written = table.write(&rows(&[
            &["my note", "true", "12"],
            &["second one", "false", ""],
        ]));
        assert_eq!(
            written,
            [
                "title       pinned  words",
                "my note     true    12",
                "second one  false"
            ]
        );
        assert_eq!(said(&table, &written.join("\n")), Vec::<String>::new());
        assert_eq!(table.write(&[]), ["title  pinned  words"]);
    }

    #[test]
    fn a_table_row_with_no_value_in_any_column_is_an_empty_line_that_reads_back() {
        let table = layout(LineLayout::Table, &["title", "words"]);
        let written = table.write(&rows(&[&["", ""], &["a", "1"]]));
        assert_eq!(written, ["title  words", "", "a      1"]);
        assert_eq!(said(&table, &written.join("\n")), Vec::<String>::new());
    }

    #[test]
    fn a_table_whose_columns_come_in_another_order_is_refused() {
        let table = layout(LineLayout::Table, &["title", "pinned", "words"]);
        let output = "words  pinned  title\n12     true    my note\n";
        assert_eq!(
            said(&table, output),
            [
                "line 1: the layout writes the line as `title    pinned  words`",
                "line 2: the layout writes the line as `my note  true    12`"
            ]
        );
    }

    #[test]
    fn a_table_value_that_runs_into_the_next_column_is_misaligned() {
        let table = layout(LineLayout::Table, &["title", "pinned"]);
        let output = "title  pinned\nlong titletrue\n";
        assert_eq!(
            said(&table, output),
            ["line 2: the value of `pinned` does not start at its column"]
        );
    }

    #[test]
    fn a_table_header_with_an_unknown_a_repeated_and_a_missing_name_is_a_misfit() {
        let table = layout(LineLayout::Table, &["title", "pinned", "words"]);
        assert_eq!(
            said(&table, "title other title\n"),
            [
                "line 1: names no member the view shows",
                "line 1: names `title` again",
                "line 1: does not name `pinned`",
                "line 1: does not name `words`"
            ]
        );
    }

    #[test]
    fn a_fields_answer_writes_each_member_in_order_and_one_with_no_value_bare() {
        let fields = layout(LineLayout::Fields, &["title", "words"]);
        let written = fields.write(&rows(&[&["a", "1"], &["b", ""]]));
        assert_eq!(written, ["title: a", "words: 1", "", "title: b", "words:"]);
        assert_eq!(said(&fields, &written.join("\n")), Vec::<String>::new());
        assert_eq!(said(&fields, ""), Vec::<String>::new());
        assert_eq!(
            said(&fields, "title: a\nwords: 1\n\nwords:\ntitle: b\n"),
            [
                "line 4: the layout writes the line as `title: b`",
                "line 5: the layout writes the line as `words:`"
            ]
        );
    }

    #[test]
    fn fields_lines_with_an_unknown_name_a_repeat_and_a_missing_member_are_misfits() {
        let fields = layout(LineLayout::Fields, &["title", "words"]);
        assert_eq!(
            said(&fields, "title: a\nwords1: 1\ntitle: b\n\ntitle: c\n"),
            [
                "line 2: names no member the view shows",
                "line 3: names `title` again",
                "line 3: does not name `words`",
                "line 5: does not name `words`"
            ]
        );
    }

    #[test]
    fn output_with_windows_line_ends_reads_as_its_lines() {
        let fields = layout(LineLayout::Fields, &["title", "words"]);
        assert_eq!(
            said(&fields, "title: a\r\nwords: 1\r\n"),
            Vec::<String>::new()
        );
    }
}
