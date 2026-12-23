//! The means to declare finding codes. A crate whose checks state findings
//! declares each kind of them it states with `#[derive(Codes)]`, as one
//! fieldless enum, and every crate that states a finding of the kind names
//! that enum. Each code is a [`DeclaredCode`], spelled `word.code`, whose
//! declaration says how much a finding of it weighs; [`DeclaredCode::new`]
//! is the one way to one, and it refuses a spelling that is no `word.code`
//! at compile time.
//!
//! ```
//! use fair_base::{Codes, DeclaredCode, KindCode, Severity};
//!
//! /// The codes of the `ties` kind.
//! #[derive(Clone, Copy, Debug, PartialEq, Eq, Codes)]
//! #[codes(word = "ties")]
//! pub enum TiesCode {
//!     /// A tie to a node that is gone.
//!     #[codes(code = "gone", severity = Error)]
//!     Gone,
//!     /// A rule the design grades, whose finding weighs as its grade says.
//!     #[codes(code = "breaks", graded)]
//!     Breaks,
//! }
//!
//! fn main() {
//!     // A variant gives its declaration, and the kind lists its codes in order.
//!     let gone: &'static DeclaredCode = TiesCode::Gone.declared();
//!     assert_eq!(gone.to_string(), "ties.gone");
//!     assert_eq!(gone.kind().to_string(), "ties");
//!     assert_eq!(gone.says(), "A tie to a node that is gone.");
//!     assert_eq!(gone.weigh(Some(Severity::Note)), Severity::Error);
//!     let kind: &'static [&'static DeclaredCode] = TiesCode::DECLARED;
//!     assert_eq!(kind.len(), 2);
//!     let breaks = TiesCode::Breaks.declared();
//!     assert_eq!(breaks.weigh(None), Severity::Error);
//!     assert_eq!(breaks.weigh(Some(Severity::Warning)), Severity::Warning);
//!     assert_eq!(KindCode::declared(TiesCode::Breaks), kind[1]);
//!     assert_eq!(DeclaredCode::twice(&[kind]), None);
//! }
//! ```
//!
//! A spelling that is no `word.code` of two names does not compile:
//!
//! ```compile_fail
//! use fair_base::{DeclaredCode, Severity, Weight};
//!
//! const BAD: DeclaredCode = DeclaredCode::new("ties", Weight::Fixed(Severity::Error), "");
//! ```
//!
//! Nor does a kind that spells a code twice:
//!
//! ```compile_fail
//! use fair_base::Codes;
//!
//! #[derive(Clone, Copy, Codes)]
//! #[codes(word = "ties")]
//! enum TiesCode {
//!     /// A tie to a node that is gone.
//!     #[codes(code = "gone", severity = Error)]
//!     Gone,
//!     /// A tie to a node that is gone again.
//!     #[codes(code = "gone", severity = Note)]
//!     Again,
//! }
//! ```
//!
//! Nor a word two kinds declare, asked as a constant:
//!
//! ```compile_fail
//! use fair_base::{Codes, DeclaredCode};
//!
//! #[derive(Clone, Copy, Codes)]
//! #[codes(word = "ties")]
//! enum TiesCode {
//!     /// A tie to a node that is gone.
//!     #[codes(code = "gone", severity = Error)]
//!     Gone,
//! }
//!
//! #[derive(Clone, Copy, Codes)]
//! #[codes(word = "ties")]
//! enum MoreTiesCode {
//!     /// A tie whose node moved.
//!     #[codes(code = "moved", severity = Note)]
//!     Moved,
//! }
//!
//! const _: () = assert!(DeclaredCode::twice(&[TiesCode::DECLARED, MoreTiesCode::DECLARED]).is_none());
//! ```

use std::fmt;

use fair_derive::Leaf;

use crate::name::is_word;
use crate::{Name, Severity};

/// The kind word a finding code is spelled under, before its `.`, such as
/// `ties` for `ties.gone`: owned by [`DeclaredCode`], so callers compare and
/// store code kinds without raw strings.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf)]
pub struct CodeKind(#[parts(text)] &'static str);

impl crate::Word for CodeKind {
    fn word(&self) -> impl fmt::Display + '_ {
        self.0
    }
}

impl fmt::Display for CodeKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

/// How much a finding of a code weighs, as its declaration states it.
/// [`DeclaredCode::weigh`] is the one reading of it.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Leaf)]
pub enum Weight {
    /// Every finding of the code weighs this.
    Fixed(Severity),
    /// Each finding weighs as the grade of the rule it breaks, which only
    /// the language's syntax gives, and as an error where no rule grades it.
    Graded,
}

/// A finding code: how it is spelled, `word.code`, how much a finding of it
/// weighs, and what a finding of it is. Its fields are private, and
/// [`DeclaredCode::new`] holds the spelling's rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Leaf)]
pub struct DeclaredCode {
    #[parts(text)]
    spelled: &'static str,
    /// Where the word ends in `spelled`, at its `.`.
    dot: usize,
    weight: Weight,
    #[parts(text)]
    says: &'static str,
}

impl DeclaredCode {
    /// The code spelled `spelled`, `word.code`. Evaluated as a constant, as
    /// a declaration is, it fails to compile where the word or the code is
    /// no name.
    ///
    /// # Panics
    /// Called outside a constant, where `spelled` is no `word.code`.
    #[doc(hidden)]
    #[must_use]
    pub const fn new(spelled: &'static str, weight: Weight, says: &'static str) -> DeclaredCode {
        let bytes = spelled.as_bytes();
        let mut dot = 0;
        while dot < bytes.len() && bytes[dot] != b'.' {
            dot += 1;
        }
        assert!(dot < bytes.len(), "a declared code is spelled `word.code`");
        let (word, code) = spelled.split_at(dot);
        let code = code.split_at(1).1;
        assert!(
            is_word(word) && is_word(code),
            "a declared code's word and code are names"
        );
        DeclaredCode {
            spelled,
            dot,
            weight,
            says,
        }
    }

    /// The word it is spelled under, before its `.`.
    const fn word_str(&self) -> &'static str {
        self.spelled.split_at(self.dot).0
    }

    /// The code it is spelled as under its word, after its `.`.
    const fn code_str(&self) -> &'static str {
        self.spelled.split_at(self.dot + 1).1
    }

    /// The kind word it is spelled under, before its `.`, which an `accept`
    /// of the word covers.
    #[must_use]
    pub const fn kind(&self) -> CodeKind {
        CodeKind(self.word_str())
    }

    /// Whether it is spelled under `word`.
    #[must_use]
    pub fn is_word(&self, word: &Name) -> bool {
        self.word_str() == word.as_str()
    }

    /// Whether it is spelled `word.code`.
    #[must_use]
    pub fn matches(&self, word: &Name, code: &Name) -> bool {
        self.word_str() == word.as_str() && self.code_str() == code.as_str()
    }

    /// Whether its declaration weighs every finding of it an error.
    #[must_use]
    pub const fn is_always_error(&self) -> bool {
        matches!(self.weight, Weight::Fixed(severity) if severity.is_error())
    }

    /// How much a finding of it weighs, `grade` the grade of the rule it
    /// breaks where a rule grades it: the one statement of a finding's
    /// weight. A fixed code weighs its severity whatever the grade, and a
    /// graded one its grade, or an error where it has none.
    #[must_use]
    pub const fn weigh(&self, grade: Option<Severity>) -> Severity {
        match (self.weight, grade) {
            (Weight::Fixed(severity), _) | (Weight::Graded, Some(severity)) => severity,
            (Weight::Graded, None) => Severity::Error,
        }
    }

    /// What a finding of it is.
    #[must_use]
    pub const fn says(&self) -> &'static str {
        self.says
    }

    /// The first code of `lists`, in order, declared twice: under a word
    /// an earlier list declares, spelled as an earlier code of its own
    /// list, or under another word than its own list's first code. Each
    /// list is one kind, so asked over every kind a run is loaded with, a
    /// word two kinds declare, a code spelled twice, or two kinds merged
    /// into one list is found; asked as a constant, it fails to compile.
    #[must_use]
    pub const fn twice(lists: &[&[&'static DeclaredCode]]) -> Option<Twice> {
        let mut list = 0;
        while list < lists.len() {
            let codes = lists[list];
            let mut at = 0;
            while at < codes.len() {
                let code = codes[at];
                if !same(codes[0].word_str(), code.word_str()) {
                    return Some(Twice::Mixed(code));
                }
                let mut earlier = 0;
                while earlier < list {
                    let mut each = 0;
                    while each < lists[earlier].len() {
                        if same(lists[earlier][each].word_str(), code.word_str()) {
                            return Some(Twice::Word(code));
                        }
                        each += 1;
                    }
                    earlier += 1;
                }
                let mut before = 0;
                while before < at {
                    if same(codes[before].spelled, code.spelled) {
                        return Some(Twice::Spelled(code));
                    }
                    before += 1;
                }
                at += 1;
            }
            list += 1;
        }
        None
    }
}

/// Its spelling, `word.code`.
impl crate::Word for DeclaredCode {
    fn word(&self) -> impl fmt::Display + '_ {
        self.spelled
    }
}

/// Its spelling, `word.code`.
impl fmt::Display for DeclaredCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.spelled)
    }
}

/// Whether `a` and `b` are the same text, as a constant can ask.
const fn same(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut at = 0;
    while at < a.len() {
        if a[at] != b[at] {
            return false;
        }
        at += 1;
    }
    true
}

/// A code [`DeclaredCode::twice`] finds declared twice.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Twice {
    /// A code under a word an earlier list declares.
    Word(&'static DeclaredCode),
    /// A code spelled as an earlier code of its own list.
    Spelled(&'static DeclaredCode),
    /// A code under another word than the first code of its list, so the
    /// list holds two kinds.
    Mixed(&'static DeclaredCode),
}

/// The codes of one kind of finding, each of which gives its declaration.
/// `#[derive(Codes)]` implements it.
pub trait KindCode: Copy {
    /// The code's declaration.
    fn declared(self) -> &'static DeclaredCode;
}

/// A declaration is its own code.
impl KindCode for &'static DeclaredCode {
    fn declared(self) -> &'static DeclaredCode {
        self
    }
}
