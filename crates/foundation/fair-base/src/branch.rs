//! A git branch's name and its ref, which git access and the agent
//! runtimes that make branches both hold.

use std::borrow::Cow;
use std::fmt;
use std::str::FromStr;

use crate::{SavedWord, Unparsed};

/// The prefix of a local branch's ref, written here alone.
const HEADS: &str = "refs/heads/";

/// A branch name, as `refs/heads/<name>` holds it, which git takes as a new
/// branch's name. Every way to one asks git's rule, so its ref is a ref git
/// takes. It names no object, so a value that holds one holds no part of it.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, crate::Leaf, SavedWord)]
pub struct BranchName(#[parts(text)] Cow<'static, str>);

/// Whether git would take `name` as a new branch's name.
fn is_branch(name: &str) -> bool {
    let full = format!("{HEADS}{name}");
    // A leading dash would read as an option where git takes a branch.
    !name.starts_with('-') && gix_validate::reference::branch_name(full.as_str().into()).is_ok()
}

/// How many steps `text` has when it is a literal: steps of lower-case
/// letters, digits, `-` and `_`, parted by single `/`s. Git takes every such
/// step, and a constant can ask it.
#[must_use]
pub const fn literal_steps(text: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let (mut at, mut steps, mut step) = (0, 0, 0);
    while at < bytes.len() {
        let byte = bytes[at];
        if byte == b'/' {
            if step == 0 {
                return None;
            }
            steps += 1;
            step = 0;
        } else if byte.is_ascii_lowercase() || byte.is_ascii_digit() || matches!(byte, b'-' | b'_')
        {
            step += 1;
        } else {
            return None;
        }
        at += 1;
    }
    if step == 0 { None } else { Some(steps + 1) }
}

/// One word of a name a program builds from its parts, as a session's name
/// is: lower-case ASCII letters and digits, with single `-`s inside. Every
/// word is one plain path step and a branch git takes, and so is every word
/// joined of words, so such a name needs no parse.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NameWord(Cow<'static, str>);

/// Whether `word` is a word: not empty, lower-case letters, digits and
/// `-`, with no `-` first, last or beside another. A constant can ask it.
const fn is_word(word: &str) -> bool {
    let bytes = word.as_bytes();
    let (Some(first), Some(last)) = (bytes.first(), bytes.last()) else {
        return false;
    };
    if *first == b'-' || *last == b'-' {
        return false;
    }
    let mut at = 0;
    while at < bytes.len() {
        let byte = bytes[at];
        let letter = byte.is_ascii_lowercase() || byte.is_ascii_digit();
        if !(letter || (byte == b'-' && bytes[at - 1] != b'-')) {
            return false;
        }
        at += 1;
    }
    true
}

impl NameWord {
    /// A word the program writes as a literal, built at compile time through [`crate::fixed!`].
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(word: &'static str) -> NameWord {
        assert!(
            is_word(word),
            "a fixed word is lower-case letters and digits, with single `-`s inside"
        );
        NameWord(Cow::Borrowed(word))
    }

    /// The word a numbered value spells, `reader1`: its prefix of
    /// lower-case letters, then its digits.
    #[must_use]
    pub fn numbered<T: crate::Numbered>(value: &T) -> NameWord {
        NameWord(Cow::Owned(format!("{}{}", T::PREFIX, value.number())))
    }

    /// It, a `-`, then `next`, which is a word too.
    #[must_use]
    pub fn dashed(&self, next: &NameWord) -> NameWord {
        NameWord(Cow::Owned(format!("{}-{}", self.0, next.0)))
    }

    /// It as a branch's name, which git takes.
    #[must_use]
    pub fn as_branch(&self) -> BranchName {
        BranchName(self.0.clone())
    }
}

/// A job's key is eight lower-case hex digits, which make a word.
impl From<crate::JobHash> for NameWord {
    fn from(job: crate::JobHash) -> NameWord {
        NameWord(Cow::Owned(job.to_string()))
    }
}

impl BranchName {
    /// A branch the program writes as a literal, built at compile time through [`crate::fixed!`].
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(name: &'static str) -> BranchName {
        assert!(
            !matches!(name.as_bytes().first(), Some(b'-')) && literal_steps(name).is_some(),
            "a fixed branch is lower-case letters, digits, `-` and `_` in steps parted by `/`"
        );
        BranchName(Cow::Borrowed(name))
    }

    /// The branch that is it, a `-`, then `name`, as `worktree-` names a
    /// session's branch. Git takes it, as it takes both: no rule of git's
    /// breaks across a `-` between two names it takes.
    #[must_use]
    pub fn dashed(&self, name: &BranchName) -> BranchName {
        BranchName(Cow::Owned(format!("{self}-{name}")))
    }

    /// The branch whose ref's full name is `full`, `refs/heads/<name>`, or
    /// `None`.
    #[must_use]
    pub fn of_ref(full: &str) -> Option<BranchName> {
        full.strip_prefix(HEADS)?.parse().ok()
    }

    /// Its ref's full name, `refs/heads/<name>`.
    #[must_use]
    pub fn full_ref(&self) -> String {
        format!("{HEADS}{}", self.0)
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// The branch `text` names, where git would take it as a new branch's name.
impl FromStr for BranchName {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<BranchName, Unparsed> {
        if is_branch(text) {
            Ok(BranchName(Cow::Owned(text.to_owned())))
        } else {
            Err(Unparsed::new("branch name", text))
        }
    }
}

impl crate::Word for BranchName {
    fn word(&self) -> impl fmt::Display + '_ {
        &*self.0
    }
}
