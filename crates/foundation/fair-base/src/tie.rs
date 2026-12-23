//! The words a tie row is written in, which a worker states and the ties
//! table reads: a cell's text. A row's role is fair-ties'.

use std::fmt;
use std::str::FromStr;

use crate::{SavedWord, Unparsed};
use fair_derive::Leaf;

/// The text of one table cell: not empty, no tab or line break, and no
/// space at either end.
#[derive(
    Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf, SavedWord, crate::TextSchema,
)]
pub struct Cell(#[parts(text)] Box<str>);

impl Cell {
    /// The cell's text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The cell a text is: not empty, no tab or line break, no space at either end.
impl FromStr for Cell {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<Cell, Unparsed> {
        let fits = !text.is_empty() && text.trim() == text && !text.contains(['\t', '\n', '\r']);
        if fits {
            Ok(Cell(text.into()))
        } else {
            Err(Unparsed::new("cell", text))
        }
    }
}

impl crate::Word for Cell {
    fn word(&self) -> impl fmt::Display + '_ {
        &*self.0
    }
}
