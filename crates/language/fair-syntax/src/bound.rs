//! The bounds of a design file, each stated here once: how deep lines
//! stand under one another and how deep one line nests. The reader and the
//! printer count by the same room, so a tree the printer writes is one the
//! reader takes, and neither goes deeper on the stack than the bound.

/// How many spaces indent a line one level.
pub(crate) const INDENT: &str = "  ";

/// How deep lines stand under one another.
pub(crate) const LINE_DEPTH: u32 = 32;

/// How deep one logical line nests: each rule entered counts one, and so
/// does each operator of a row and each postfix form of a chain, since
/// each makes the tree one node deeper. A full row of an expression's
/// levels is about a dozen rules, so this is some forty groups in one
/// another.
pub(crate) const RULE_DEPTH: u32 = 512;

/// The most rules a group around an operand makes it deeper by: the rules
/// from an expression down to an operand, which are about a dozen. The
/// printer adds a group around a row only where a reader has this much
/// room left at the row's deepest place, so the text it writes reads.
pub(crate) const GROUP_DEPTH: u32 = 16;

/// What a line nested past [`RULE_DEPTH`] is told.
pub(crate) const TOO_DEEP: &str = "this is nested more deeply than a line is read";

/// What a line under more than [`LINE_DEPTH`] lines is told.
pub(crate) const TOO_FAR_UNDER: &str = "a line stands under more lines than a file is read";

/// How many columns a physical line is written within, its indent counted.
/// The printer breaks a longer one inside its brackets.
pub(crate) const WIDTH: usize = 100;

/// The columns `text` takes on a line. Every character counts one, a wide
/// one and a combining one too, so the count needs no table of widths.
pub(crate) fn columns(text: &str) -> usize {
    text.chars().count()
}

/// How much deeper a line may nest from where it is.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Room(u32);

impl Room {
    /// The room of a whole line.
    pub(crate) const LINE: Room = Room(RULE_DEPTH);

    /// How many levels deeper there is room for.
    pub(crate) const fn left(self) -> u32 {
        self.0
    }

    /// The lesser of this room and `other`.
    pub(crate) const fn least(self, other: Room) -> Room {
        if other.0 < self.0 { other } else { self }
    }

    /// The room one level deeper, or `None` where there is none.
    pub(crate) const fn deeper(self) -> Option<Room> {
        match self.0.checked_sub(1) {
            Some(left) => Some(Room(left)),
            None => None,
        }
    }
}
