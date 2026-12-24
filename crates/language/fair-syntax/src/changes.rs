//! The small changes of a file: each makes a line of it say something else in
//! the same words.

use std::collections::BTreeSet;
use std::ops::Range;

use fair_base::Name;
use fair_lang_base::{Id, Span};

use crate::expression::{Expr, ExprKind, Item, ItemIs, Quant};
use crate::file::File;
use crate::forms::{AnswerDecl, FnDecl, MethodDecl, RuleDecl};
use crate::lex::{LexLine, Lexed, offset};
use crate::ops::Prefixing;
use crate::pattern::{Case, FieldPatIs, NamedPat, Pat, PatIs, Truth};
use crate::store::{Slot, Stored};
use crate::token::{ESCAPE, Tok, Token};
use crate::tree::Line;
use crate::{Kw, Punct, Spelling as _, Visit, Walk};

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
        let tokens = Tokens::of(self, text);
        let mut out = BTreeSet::new();
        let store = self.tree().store();
        for (id, expr) in store.each::<Expr>() {
            if let Some(at) = self.bytes(id) {
                tokens.of_expr(self, at, expr, &mut out);
            }
        }
        let cases = (store
            .each::<FnDecl>()
            .map(|(_, decl)| arms(decl.head.cases())))
        .chain((store.each::<MethodDecl>()).map(|(_, decl)| arms(decl.head.cases())))
        .chain((store.each::<AnswerDecl>()).map(|(_, decl)| arms(decl.head.cases())));
        for arms in cases {
            tokens.answers(self, &arms, &mut out);
        }
        tokens.drops(&mut out);
        let states: Vec<Span> = (store.each::<RuleDecl>())
            .filter_map(|(id, _)| self.span_of(Slot::from(id)))
            .chain(tokens.attributes())
            .collect();
        (out.into_iter())
            .filter(|change| !states.iter().any(|states| holds(*states, change.at)))
            .collect()
    }

    /// Each field of `text`, the text this file was read from, that its name
    /// alone gives or binds, as the same field with its value or its pattern
    /// written out.
    #[must_use]
    pub fn shorthands(&self, text: &str) -> Vec<Change> {
        let mut out = Vec::new();
        let mut write_out = |name: Id<Name>, mark: &str| {
            let Some(at) = self.span_of(Slot::from(name)) else {
                return;
            };
            let start = (at.start() as usize).saturating_sub(mark.len());
            let (Some(whole), Some(name)) = (
                text.get(start..at.end() as usize),
                text.get(at.start() as usize..at.end() as usize),
            ) else {
                return;
            };
            out.push(Change {
                at: Span::between(at.file(), offset(start), at.end()),
                becomes: format!("{name} = {whole}"),
            });
        };
        let mut puns = Puns(Vec::new());
        self.tree().store().clone().walk_all(&mut puns);
        for name in puns.0 {
            write_out(name, "");
        }
        for (_, pat) in self.tree().store().each::<Pat>() {
            if let PatIs::Named(NamedPat {
                fields: Some(fields),
                ..
            }) = &pat.0
            {
                for field in &fields.fields {
                    if let FieldPatIs::Bind(name) = field.0 {
                        write_out(name, Punct::At.into_str());
                    }
                }
            }
        }
        out.sort();
        out
    }

    /// The bytes of each run of letters in the texts of `text`, the text this
    /// file was read from: none in an escape, and none in a hole.
    #[must_use]
    pub fn lettering(&self, text: &str) -> Vec<Span> {
        let tokens = Tokens::of(self, text);
        let mut out = Vec::new();
        for token in tokens.lines().flatten() {
            let Tok::Text(literal) = token.kind() else {
                continue;
            };
            let at = token.span();
            let holes: Vec<Span> = literal.holes().map(|(_, hole)| *hole).collect();
            let mut run: Option<u32> = None;
            let mut escaped = false;
            for (nth, letter) in tokens.text(at).char_indices() {
                let here = at.start().saturating_add(offset(nth));
                let in_hole = (holes.iter()).any(|hole| hole.start() <= here && here < hole.end());
                let is_run = letter.is_alphabetic() && !escaped && !in_hole;
                escaped = letter == ESCAPE && !escaped;
                match (run, is_run) {
                    (None, true) => run = Some(here),
                    (Some(from), false) => {
                        out.push(Span::between(at.file(), from, here));
                        run = None;
                    }
                    (None, false) | (Some(_), true) => {}
                }
            }
        }
        out
    }

    fn bytes(&self, expr: Id<Expr>) -> Option<Span> {
        self.span_of(Slot::from(expr))
    }

    fn span_of(&self, slot: Slot) -> Option<Span> {
        self.tree().store().origin(slot).span()
    }
}

/// The names that give a field of a construction by themselves.
struct Puns(Vec<Id<Name>>);

impl Visit for Puns {
    fn node<T: Stored + Walk + Clone>(&mut self, _: &mut Id<T>) {}

    fn item(&mut self, item: &mut Item) {
        if let ItemIs::Pun(name) = item.0 {
            self.0.push(name);
        }
    }
}

/// Whether `inner` starts inside `outer`.
const fn holds(outer: Span, inner: Span) -> bool {
    outer.start() <= inner.start() && inner.start() < outer.end()
}

/// The answer of each case line that read.
fn arms<'f>(cases: impl Iterator<Item = &'f Line<Case>>) -> Vec<Id<Expr>> {
    cases
        .filter_map(|line| Some(line.is().ok()?.then))
        .collect()
}

/// The tokens of a file, by its logical lines.
struct Tokens<'t> {
    text: &'t str,
    lexed: Lexed,
}

impl<'t> Tokens<'t> {
    fn of(file: &File, text: &'t str) -> Tokens<'t> {
        Tokens {
            text,
            lexed: Lexed::read(file.tree().file(), text),
        }
    }

    fn lines(&self) -> impl Iterator<Item = &[Token]> {
        (self.lexed.lines().iter())
            .filter_map(LexLine::written)
            .map(crate::lex::LogicalLine::tokens)
    }

    fn text(&self, at: Span) -> &'t str {
        self.text
            .get(at.start() as usize..at.end() as usize)
            .unwrap_or_default()
    }

    /// The first token spelled `spelling` that starts in `within`.
    fn spelled(&self, spelling: &str, within: Range<u32>) -> Option<Span> {
        let mut line = self
            .lines()
            .filter(|line| (line.last()).is_some_and(|last| last.span().end() > within.start));
        line.next()?
            .iter()
            .map(Token::span)
            .find(|at| within.contains(&at.start()) && self.text(*at) == spelling)
    }

    /// The changes of the expression `expr`, written at `at`, but not of those
    /// in it.
    fn of_expr(&self, file: &File, at: Span, expr: &Expr, out: &mut BTreeSet<Change>) {
        let mut swap = |was: &str, within: Range<u32>, becomes: &str| {
            if let Some(at) = self.spelled(was, within) {
                out.insert(Change {
                    at,
                    becomes: becomes.to_owned(),
                });
            }
        };
        let whole = at.start()..at.end();
        match &expr.0 {
            ExprKind::Infix(infix) => {
                let (Some(left), Some(right)) = (file.bytes(infix.left), file.bytes(infix.right))
                else {
                    return;
                };
                if let Some(gone) = infix.op.neutral() {
                    // An operand that is a row of the same operator is taken
                    // apart itself, so each condition goes alone.
                    for (of, at) in [(infix.left, left), (infix.right, right)] {
                        let of = file.tree().store().get(of);
                        if !matches!(&of.0, ExprKind::Infix(row) if row.op == infix.op) {
                            out.insert(Change {
                                at,
                                becomes: gone.spelling().to_owned(),
                            });
                        }
                    }
                } else if let Some(other) = infix.op.other() {
                    let between = left.end()..right.start();
                    swap(infix.op.spelling(), between, other.spelling());
                }
            }
            ExprKind::Prefix(prefix) => {
                if let Prefixing::Not = prefix.op.0 {
                    swap(prefix.op.spelling(), whole, "");
                }
            }
            ExprKind::Truth(truth) => {
                swap(
                    truth.spelling(),
                    whole,
                    Truth::of(!truth.value()).spelling(),
                );
            }
            ExprKind::Number(_) => {
                if let Some(next) =
                    (self.text(at).parse::<u64>().ok()).and_then(|number| number.checked_add(1))
                {
                    swap(self.text(at), whole, &next.to_string());
                }
            }
            ExprKind::Binder(binder) => {
                if let Some(other) = binder.quant.other() {
                    swap(binder.quant.spelling(), whole, other.spelling());
                }
            }
            ExprKind::Keyed(keyed) => {
                let which = Quant::extreme(keyed.which);
                if let Some(other) = which.other() {
                    swap(which.spelling(), whole, other.spelling());
                }
            }
            ExprKind::Match(matched) => {
                let arms: Vec<Id<Expr>> = matched.arms.iter().map(|arm| arm.then).collect();
                self.answers(file, &arms, out);
            }
            ExprKind::Name(_)
            | ExprKind::None
            | ExprKind::Text(_)
            | ExprKind::Collection(_)
            | ExprKind::Map(_)
            | ExprKind::Tuple(_)
            | ExprKind::Refine(_)
            | ExprKind::Field(_)
            | ExprKind::TupleIndex(_)
            | ExprKind::Prime(_)
            | ExprKind::Optional(_)
            | ExprKind::Apply(_)
            | ExprKind::Call(_)
            | ExprKind::Build(_)
            | ExprKind::Within(_)
            | ExprKind::Is(_) => {}
        }
    }

    /// Each answer of `arms`, one case's each, as the next one that is written
    /// another way.
    fn answers(&self, file: &File, arms: &[Id<Expr>], out: &mut BTreeSet<Change>) {
        let said: Vec<Span> = arms.iter().filter_map(|arm| file.bytes(*arm)).collect();
        for (nth, at) in said.iter().enumerate() {
            let was = self.text(*at);
            let next = (said.iter().cycle().skip(nth).take(said.len()))
                .map(|other| self.text(*other))
                .find(|other| *other != was);
            if let Some(next) = next {
                out.insert(Change {
                    at: *at,
                    becomes: next.to_owned(),
                });
            }
        }
    }

    /// Each guard and each list of calls, gone from its line.
    fn drops(&self, out: &mut BTreeSet<Change>) {
        for line in self.lines() {
            for (nth, token) in line.iter().enumerate() {
                let ends: &[Tok] = match token.kind() {
                    Tok::Kw(Kw::When) => &[Tok::Sym(Punct::Arrow)],
                    Tok::Kw(Kw::Do) => &[Tok::Kw(Kw::Gives), Tok::Kw(Kw::Via), Tok::Kw(Kw::Undo)],
                    Tok::Name(_)
                    | Tok::Kw(_)
                    | Tok::Sym(_)
                    | Tok::Number(_)
                    | Tok::Text(_)
                    | Tok::Above(_)
                    | Tok::Beside(_)
                    | Tok::Bad(_) => continue,
                };
                let after = line.get(nth..).unwrap_or_default();
                let end = until(after, |token| ends.contains(token.kind()));
                let to = match (after.get(end), after.last()) {
                    (Some(next), _) => next.span().start(),
                    (None, Some(last)) => last.span().end(),
                    (None, None) => continue,
                };
                let at = token.span();
                out.insert(Change {
                    at: Span::between(at.file(), at.start(), to),
                    becomes: String::new(),
                });
            }
        }
    }

    /// The bytes of each attribute.
    fn attributes(&self) -> impl Iterator<Item = Span> {
        self.lines().flat_map(|line| {
            let vias = (line.iter().enumerate())
                .filter(|(_, token)| matches!(token.kind(), Tok::Kw(Kw::Via)));
            vias.filter_map(move |(nth, via)| {
                let after = line.get(nth..)?;
                let end = until(after, |token| {
                    matches!(token.kind(), Tok::Kw(Kw::Via) | Tok::Sym(Punct::Comma))
                });
                let last = after.get(..end)?.last()?;
                let at = via.span();
                Some(Span::between(at.file(), at.start(), last.span().end()))
            })
        })
    }
}

/// How many of `tokens` the part they start with is of. It goes on until a token
/// `ends` holds of, or a bracket that closes one opened before it, and holds
/// whatever its own brackets do.
fn until(tokens: &[Token], ends: impl Fn(&Token) -> bool) -> usize {
    let mut depth = 0usize;
    for (nth, token) in tokens.iter().enumerate().skip(1) {
        match token.kind() {
            Tok::Sym(Punct::LParen | Punct::LBrace | Punct::LBracket) => depth += 1,
            Tok::Sym(Punct::RParen | Punct::RBrace | Punct::RBracket) => match depth.checked_sub(1)
            {
                Some(outer) => depth = outer,
                None => return nth,
            },
            _ if depth == 0 && ends(token) => return nth,
            _ => {}
        }
    }
    tokens.len()
}
