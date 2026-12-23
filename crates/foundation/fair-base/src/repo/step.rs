//! What one step of a written path is, sealed: the one rule of a path's
//! step.

use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Step<'t> {
    /// A plain step: not empty, `.` or `..`, and holding no `/`, tab, line
    /// break or NUL, so a path is a cell of a table of tab-parted rows. It
    /// may hold a `\`, as a file in a git tree may.
    Plain(&'t str),
    /// `.` or an empty step, which stays where it is.
    Here,
    /// `..`, which climbs one step.
    Up,
    /// A step no path holds.
    Refused,
}

/// Whether `text` is a plain path step: not empty, `.` or `..`, and holding no
/// `/`, tab, line break or NUL. A constant can ask it.
#[must_use]
pub const fn is_plain_step(text: &str) -> bool {
    RepoStep::of(text).is_plain()
}

/// A validated single directory name: a plain path step (non-empty, not `.` or `..`, and holding no `/`, tab, line break, or NUL).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DirName(&'static str);

impl DirName {
    /// A fixed directory name built at compile time through [`crate::fixed!`].
    ///
    /// # Panics
    /// When `name` is not a plain path step.
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(name: &'static str) -> DirName {
        assert!(is_plain_step(name), "a directory name is a plain path step");
        DirName(name)
    }
}

impl PartialEq<str> for DirName {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for DirName {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<std::ffi::OsStr> for DirName {
    fn eq(&self, other: &std::ffi::OsStr) -> bool {
        other == self.0
    }
}

impl fmt::Display for DirName {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// What one step of a written path is: the one rule of a path's step, and
/// of a name that must stand as one. A plain step is not empty, `.` or
/// `..`, and holds no `/`, tab, line break or NUL, so a path is a cell of a
/// table of tab-parted rows. It may hold a `\`, as a file in a git tree may.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct RepoStep<'t>(Step<'t>);

impl<'t> RepoStep<'t> {
    /// What the step `text` is. A constant can ask it.
    #[must_use]
    pub(crate) const fn of(text: &'t str) -> RepoStep<'t> {
        RepoStep(match text.as_bytes() {
            [] | [b'.'] => Step::Here,
            [b'.', b'.'] => Step::Up,
            bytes => {
                let mut at = 0;
                while at < bytes.len() {
                    if matches!(bytes[at], b'/' | b'\t' | b'\n' | b'\r' | 0) {
                        return RepoStep(Step::Refused);
                    }
                    at += 1;
                }
                Step::Plain(text)
            }
        })
    }

    /// Whether it is a plain step, which a name that must stand as one is.
    /// A constant can ask it.
    #[must_use]
    pub(crate) const fn is_plain(&self) -> bool {
        matches!(self.0, Step::Plain(_))
    }

    /// Walks the steps `steps` by it: a plain step goes below, `..` climbs
    /// one, and `.` stays.
    ///
    /// # Errors
    /// It climbs above the top, or is no step a path holds.
    pub(super) fn walk(self, steps: &mut Vec<&'t str>) -> Result<(), Misstep> {
        match self.0 {
            Step::Here => {}
            Step::Up => {
                steps.pop().ok_or(Misstep::Above)?;
            }
            Step::Plain(step) => steps.push(step),
            Step::Refused => return Err(Misstep::Refused),
        }
        Ok(())
    }
}

/// Why a step leaves the repository's paths: it climbs above the top, or is
/// no step a path holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Misstep {
    Above,
    Refused,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dir_name_accepts_plain_steps_and_rejects_empty_traversal_and_multi_segment() {
        assert_eq!(crate::fixed!(DirName, "target"), "target");
        assert_eq!(crate::fixed!(DirName, ".git").to_string(), ".git");
        assert!(is_plain_step("target"));
        assert!(is_plain_step(".git"));
        assert!(!is_plain_step(""));
        assert!(!is_plain_step("."));
        assert!(!is_plain_step(".."));
        assert!(!is_plain_step("a/b"));
    }
}
