//! The codes of a line no form reads, which the reader of a design file
//! states and every later stage that reads a line names.

use fair_base::Codes;

/// The codes of the `parse` kind: a line no form reads.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Codes)]
#[codes(word = "parse")]
pub enum ParseCode {
    /// A line of a design file no form reads.
    #[codes(code = "syntax", severity = Error)]
    Syntax,
    /// A row of `meta/ids.tsv` that does not read.
    #[codes(code = "table", severity = Error)]
    Table,
    /// A file or a part where it may not sit.
    #[codes(code = "place", severity = Error)]
    Place,
    /// A file declares a language version this build does not match, or `project.fair` omits it.
    #[codes(code = "version", severity = Error)]
    Version,
}
