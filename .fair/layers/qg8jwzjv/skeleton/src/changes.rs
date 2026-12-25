//! The small changes of a file: each makes a line of it say something else in
//! the same words.

use std::collections::BTreeSet;
use std::ops::Range;

use fair_base::Name;
use fair_lang_base::{Id, Span};

use crate::expression::{Expr, ExprKind, Quant};
use crate::file::File;
use crate::forms::{AnswerDecl, FnDecl, MethodDecl, RuleDecl};
use crate::lex::{LexLine, Lexed, offset};
use crate::ops::Prefixing;
use crate::pattern::{Case, Truth};
use crate::store::Slot;
use crate::token::{ESCAPE, NAME_QUOTE, Tok, Token};
use crate::tree::Line;
use crate::{Kw, Punct, Spelling as _};

/// What to write over some bytes of a file, for the file to say something else.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Change {
    /// The bytes.
    pub at: Span,
    /// What to write there.
    pub becomes: String,
}

impl File {
    /// Each small change of `text`, the text this file was read from, in the
    /// order of their places. A condition of a row of `∧` or `∨`, a negation, a
    /// guard or a list of calls goes. An operator that has an opposite or a
    /// near one, `∀`, `∃`, `min`, `max`, a truth, a whole number or a case's
    /// answer becomes another. Rules and attributes have none: they say what
    /// the changed lines are held to.
    #[must_use]
    pub fn changes(&self, text: &str) -> Vec<Change> {
        todo!()
    }

    /// Each name that `text`, the text this file was read from, writes: a name
    /// by itself, the unit of a number, and the field a hole of a text names.
    #[must_use]
    pub fn names_spelled(&self, text: &str) -> Vec<(Span, Name)> {
        todo!()
    }

    /// The bytes of each run of letters in the texts of `text`, the text this
    /// file was read from: none in an escape, and none in a hole.
    #[must_use]
    pub fn lettering(&self, text: &str) -> Vec<Span> {
        todo!()
    }

    fn bytes(&self, expr: Id<Expr>) -> Option<Span> {
        todo!()
    }

    fn span_of(&self, slot: Slot) -> Option<Span> {
        todo!()
    }
}

/// Whether `inner` starts inside `outer`.
const fn holds(outer: Span, inner: Span) -> bool {
    todo!()
}

/// The answer of each case line that read.
fn arms<'f>(cases: impl Iterator<Item = &'f Line<Case>>) -> Vec<Id<Expr>> {
    todo!()
}

/// The tokens of a file, by its logical lines.
struct Tokens<'t> {
    text: &'t str,
    lexed: Lexed,
}

impl<'t> Tokens<'t> {
    fn of(file: &File, text: &'t str) -> Tokens<'t> {
        todo!()
    }

    fn lines(&self) -> impl Iterator<Item = &[Token]> {
        todo!()
    }

    fn text(&self, at: Span) -> &'t str {
        todo!()
    }

    /// The first token spelled `spelling` that starts in `within`.
    fn spelled(&self, spelling: &str, within: Range<u32>) -> Option<Span> {
        todo!()
    }

    /// The changes of the expression `expr`, written at `at`, but not of those
    /// in it.
    fn of_expr(&self, file: &File, at: Span, expr: &Expr, out: &mut BTreeSet<Change>) {
        todo!()
    }

    /// Each answer of `arms`, one case's each, as the next one that is written
    /// another way.
    fn answers(&self, file: &File, arms: &[Id<Expr>], out: &mut BTreeSet<Change>) {
        todo!()
    }

    /// Each guard and each list of calls, gone from its line.
    fn drops(&self, out: &mut BTreeSet<Change>) {
        todo!()
    }

    /// The bytes of each attribute.
    fn attributes(&self) -> impl Iterator<Item = Span> {
        todo!()
    }
}

/// How many of `tokens` the part they start with is of. It goes on until a token
/// `ends` holds of, or a bracket that closes one opened before it, and holds
/// whatever its own brackets do.
fn until(tokens: &[Token], ends: impl Fn(&Token) -> bool) -> usize {
    todo!()
}
