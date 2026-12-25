//! What a read of one input found, as a verdict.

use std::fmt;

use super::Format;

/// What a read of one input as the form `F` found.
pub enum FileOf<F: Format> {
    /// No input is there.
    Absent,
    /// The input, read.
    Read(F),
    /// An input is there and is not of the form.
    Malformed(F::Fault),
}

impl<F: Format> FileOf<F> {
    /// The value, or `None` when no input is there.
    ///
    /// # Errors
    /// The input is there and is not of the form.
    pub fn present(self) -> Result<Option<F>, F::Fault> {
        todo!()
    }
}

/// An input that is there, as what its read found.
impl<F: Format> From<Result<F, F::Fault>> for FileOf<F> {
    fn from(read: Result<F, F::Fault>) -> FileOf<F> {
        todo!()
    }
}

impl<F: Format + fmt::Debug> fmt::Debug for FileOf<F>
where
    F::Fault: fmt::Debug,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}
