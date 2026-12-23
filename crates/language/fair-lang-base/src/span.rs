//! A run of bytes in one source file.

use crate::id::FileId;
use crate::{Diagnosed, Leaf};

/// The bytes of one file from `start` up to `end`, with `start ≤ end`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed, Leaf)]
pub struct Span {
    file: FileId,
    start: u32,
    end: u32,
}

impl Span {
    /// The bytes of `file` between two offsets, given in either order.
    #[must_use]
    pub fn between(file: FileId, a: u32, b: u32) -> Span {
        Span {
            file,
            start: a.min(b),
            end: a.max(b),
        }
    }

    /// The empty span at one offset of `file`.
    #[must_use]
    pub const fn point(file: FileId, at: u32) -> Span {
        Span {
            file,
            start: at,
            end: at,
        }
    }

    /// The file the bytes are in.
    #[must_use]
    pub const fn file(self) -> FileId {
        self.file
    }

    /// The offset of the first byte.
    #[must_use]
    pub const fn start(self) -> u32 {
        self.start
    }

    /// The offset after the last byte.
    #[must_use]
    pub const fn end(self) -> u32 {
        self.end
    }
}
