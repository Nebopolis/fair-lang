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
    todo!()
}

/// How many steps `text` has when it is a literal: steps of lower-case
/// letters, digits, `-` and `_`, parted by single `/`s. Git takes every such
/// step, and a constant can ask it.
#[must_use]
pub const fn literal_steps(text: &str) -> Option<usize> {
    todo!()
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
    todo!()
}

impl NameWord {
    /// A word the program writes as a literal, built at compile time through [`crate::fixed!`].
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(word: &'static str) -> NameWord {
        todo!()
    }

    /// The word a numbered value spells, `reader1`: its prefix of
    /// lower-case letters, then its digits.
    #[must_use]
    pub fn numbered<T: crate::Numbered>(value: &T) -> NameWord {
        todo!()
    }

    /// It, a `-`, then `next`, which is a word too.
    #[must_use]
    pub fn dashed(&self, next: &NameWord) -> NameWord {
        todo!()
    }

    /// It as a branch's name, which git takes.
    #[must_use]
    pub fn as_branch(&self) -> BranchName {
        todo!()
    }
}

/// A job's key is eight lower-case hex digits, which make a word.
impl From<crate::JobHash> for NameWord {
    fn from(job: crate::JobHash) -> NameWord {
        todo!()
    }
}

impl BranchName {
    /// A branch the program writes as a literal, built at compile time through [`crate::fixed!`].
    #[doc(hidden)]
    #[must_use]
    pub const fn __fixed(name: &'static str) -> BranchName {
        todo!()
    }

    /// The branch that is it, a `-`, then `name`, as `worktree-` names a
    /// session's branch. Git takes it, as it takes both: no rule of git's
    /// breaks across a `-` between two names it takes.
    #[must_use]
    pub fn dashed(&self, name: &BranchName) -> BranchName {
        todo!()
    }

    /// The branch whose ref's full name is `full`, `refs/heads/<name>`, or
    /// `None`.
    #[must_use]
    pub fn of_ref(full: &str) -> Option<BranchName> {
        todo!()
    }

    /// Its ref's full name, `refs/heads/<name>`.
    #[must_use]
    pub fn full_ref(&self) -> String {
        todo!()
    }

    /// Its text.
    #[must_use]
    pub fn as_str(&self) -> &str {
        todo!()
    }
}

/// The branch `text` names, where git would take it as a new branch's name.
impl FromStr for BranchName {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<BranchName, Unparsed> {
        todo!()
    }
}

impl crate::Word for BranchName {
    fn word(&self) -> impl fmt::Display + '_ {
        todo!()
    }
}
