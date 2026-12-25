//! The lexer. It reads a file line by line and knows nothing of what a
//! parser expects, so the same text gives the same tokens wherever it
//! stands, and no token crosses a line: a line that does not read cannot
//! change how another line reads.

use std::fmt;

use fair_base::{Decimal, Digits, Is, Name, OutOfRange, Sign};
use fair_lang_base::{Diagnosed, FileId, Reported, Span, error_code};

use crate::bound::{INDENT, WIDTH};
use crate::text::TextRead;
use crate::token::{
    BRACKETS, COMMENT, DIGIT_PART, ESCAPE, ESCAPES, EXPONENT, End, NAME_QUOTE, NumLit, POINT,
    Punct, TEXT_QUOTE, Tok, TokClass, Token, hint,
};
use crate::tree::Origin;
use crate::{ParseCode, Word};

/// How many levels of two spaces a line is indented by.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, Diagnosed)]
pub(crate) struct Depth(u32);

impl Depth {
    /// The count of levels.
    #[must_use]
    pub(crate) const fn levels(self) -> u32 {
        self.0
    }
}

/// A comment: the text after its `#`, trimmed.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Comment {
    text: Box<str>,
    at: Origin,
}

impl Comment {
    /// The text after the `#`.
    #[must_use]
    pub(crate) const fn text(&self) -> &str {
        &self.text
    }

    /// Where it came from: the bytes from the `#` to the end of the line,
    /// where it was read.
    #[must_use]
    pub(crate) const fn origin(&self) -> Origin {
        self.at
    }
}

/// The comment as a design file writes it.
impl fmt::Display for Comment {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let gap = if self.text.is_empty() { "" } else { " " };
        write!(f, "{COMMENT}{gap}{}", self.text)
    }
}

/// A line with something written on it: tokens, a comment, or both. It is
/// a logical line: where a bracket on it is open at a line end, it goes on
/// over the lines after it until that closes. What is wrong with its layout
/// is a bad token where it is wrong, as a character that is no token is: an
/// indent that is not whole levels of two spaces is the line's first token,
/// and a bracket that does not close is itself one. A comment inside a
/// bracket is a token, which a grammar reads where an item may hold it.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct LogicalLine {
    depth: Depth,
    tokens: Vec<Token>,
    comment: Option<Comment>,
    at: Span,
}

impl LogicalLine {
    /// The indent of the line's first physical line. Under a bad indent it
    /// is the whole levels of spaces the line starts with.
    #[must_use]
    pub(crate) const fn depth(&self) -> Depth {
        self.depth
    }

    /// The tokens of every physical line of it, in order.
    #[must_use]
    pub(crate) fn tokens(&self) -> &[Token] {
        &self.tokens
    }

    /// The comment that ends the line.
    #[must_use]
    pub(crate) const fn comment(&self) -> Option<&Comment> {
        self.comment.as_ref()
    }

    /// The bytes of the line, from its first physical line to its last,
    /// without the last line end.
    #[must_use]
    pub(crate) const fn span(&self) -> Span {
        self.at
    }
}

/// A line that goes on, with the physical lines joined so far.
struct OpenLine {
    line: LogicalLine,
    /// The spaces its first physical line is indented by.
    spaces: usize,
    /// The brackets that are open, outermost first, each by its place
    /// among the line's tokens.
    brackets: Vec<usize>,
}

impl OpenLine {
    /// The line that starts with the physical line `first`.
    fn of(spaces: usize, first: LogicalLine) -> OpenLine {
        let line = LogicalLine {
            depth: first.depth,
            tokens: Vec::new(),
            comment: None,
            at: first.at,
        };
        let mut open = OpenLine {
            line,
            spaces,
            brackets: Vec::new(),
        };
        open.add(first);
        open
    }

    /// Whether the line is whole: nothing on it is open.
    const fn whole(&self) -> bool {
        self.brackets.is_empty()
    }

    /// Whether a physical line indented by `spaces` goes on this one: it
    /// is deeper, or it starts with a closing bracket at this one's depth.
    fn takes(&self, spaces: usize, next: &LogicalLine) -> bool {
        let first = next.tokens.first().map(|tok| tok.kind.class());
        let closes = first.and_then(Result::ok).and_then(TokClass::end);
        spaces > self.spaces || (spaces == self.spaces && closes.is_some_and(End::is_closes))
    }

    /// Joins the physical line `next` to the line. A comment that ends it
    /// inside a bracket is a token.
    fn add(&mut self, mut next: LogicalLine) {
        for tok in next.tokens.drain(..) {
            if let Some(end) = tok.kind.class().ok().and_then(TokClass::end) {
                end.nest(&mut self.brackets, self.line.tokens.len());
            }
            self.line.tokens.push(tok);
        }
        self.line.at = Span::between(self.line.at.file(), self.line.at.start(), next.at.end());
        if self.brackets.is_empty() {
            self.line.comment = next.comment;
        } else if let Some(comment) = next.comment {
            self.note(comment, Tok::Beside);
        }
    }

    /// Puts `comment`, which stands inside a bracket, among the tokens as
    /// the token `kind` makes of it. One that ends a line stands before
    /// the `,` that ends the line's tokens, so it follows the item it is
    /// written beside.
    fn note(&mut self, comment: Comment, kind: fn(Comment) -> Tok) {
        let at = comment.at.span().unwrap_or(self.line.at);
        let token = Token {
            kind: kind(comment),
            at,
        };
        let comma = TokClass::sym(Punct::Comma);
        let last = self.line.tokens.len().saturating_sub(1);
        let ended = self.line.tokens.last().map(|tok| tok.kind.class());
        let beside = token.kind.class().is_ok_and(TokClass::opens_beside);
        if beside && ended == Some(Ok(comma)) {
            self.line.tokens.insert(last, token);
        } else {
            self.line.tokens.push(token);
        }
    }

    /// The line, which meets at `at` what is no part of it while a bracket
    /// is open. Its outermost open bracket is the bad token, so what stands
    /// before the bracket still reads.
    fn unclosed(mut self, at: Span) -> LexLine {
        let open = self.brackets.first().copied();
        if let Some(tok) = open.and_then(|open| self.line.tokens.get_mut(open)) {
            let why = fair_base::CitedText::new()
                .text("a `")
                .text(&tok.kind.to_string())
                .text(
                    "` above is not closed here: a line inside a bracket is indented by more \
                     than the line that opens it, or starts with the bracket that closes it",
                );
            let why = Reported::new(error_code!(ParseCode::Place), at, why.into());
            tok.kind = Tok::Bad(why);
        }
        LexLine(Physical::Written(self.line))
    }
}

#[derive(Clone, PartialEq, Eq, Debug, Diagnosed, Is, fair_base::Visit)]
#[is(on = LexLine)]
#[visit(reading = LexLineReading, all = LexLineWalk, each = OnLexLine, vis = "pub(crate)")]
pub(crate) enum Physical {
    /// Nothing, or blanks only. It has no indent.
    Blank(Span),
    /// Tokens, a comment, or both.
    Written(LogicalLine),
}

/// One line of a file.
#[derive(Clone, Debug, Diagnosed)]
pub(crate) struct LexLine(pub(crate) Physical);

/// A file as its lines of tokens. A parser builds the tree of indents from
/// the depths before it reads any line's tokens.
#[derive(Clone, PartialEq, Eq, Debug, Diagnosed)]
pub(crate) struct Lexed {
    file: FileId,
    lines: Vec<LexLine>,
}

impl Lexed {
    /// Reads `text`, the content of `file`. Every character lands in a
    /// token, a comment or a blank, and what is no token is a bad token.
    #[must_use]
    pub(crate) fn read(file: FileId, text: &str) -> Lexed {
        let mut lines = Vec::new();
        let mut open: Option<OpenLine> = None;
        let mut start = 0_usize;
        for raw in text.split_inclusive('\n') {
            let body = raw.strip_suffix('\n').unwrap_or(raw);
            let scan = Scan {
                file,
                text,
                at: start,
                end: start.saturating_add(body.len()),
            };
            start = start.saturating_add(raw.len());
            let Some(spaces) = scan.spaces() else {
                // A blank line inside a bracket says nothing.
                if open.is_none() {
                    let at = Span::between(file, offset(scan.at), offset(scan.end));
                    lines.push(LexLine(Physical::Blank(at)));
                }
                continue;
            };
            let going = match open.take() {
                None => OpenLine::of(spaces, scan.line(false)),
                Some(mut going) => {
                    let mut next = scan.clone().line(true);
                    let alone = next.tokens.is_empty();
                    if let Some(comment) = next.comment.take_if(|_| alone) {
                        going.note(comment, Tok::Above);
                    } else if going.takes(spaces, &next) {
                        going.add(next);
                    } else {
                        lines.push(going.unclosed(Span::point(file, next.at.start())));
                        // The line is read again as one that starts a line.
                        going = OpenLine::of(spaces, scan.line(false));
                    }
                    going
                }
            };
            if going.whole() {
                lines.push(LexLine(Physical::Written(going.line)));
            } else {
                open = Some(going);
            }
        }
        if let Some(going) = open {
            lines.push(going.unclosed(Span::point(file, offset(text.len()))));
        }
        if u32::try_from(text.len()).is_err() {
            // A span cannot address the bytes past this, so the file says so.
            let at = Span::point(file, u32::MAX);
            let why = Reported::new(
                error_code!(ParseCode::Syntax),
                at,
                "a design file is at most 4 GiB".into(),
            );
            lines.push(LexLine(Physical::Written(LogicalLine {
                depth: Depth(0),
                tokens: vec![Token {
                    kind: Tok::Bad(why),
                    at,
                }],
                comment: None,
                at,
            })));
        }
        Lexed { file, lines }
    }

    /// The file that was read.
    #[must_use]
    pub(crate) const fn file(&self) -> FileId {
        self.file
    }

    /// The lines, in order.
    #[must_use]
    pub(crate) fn lines(&self) -> &[LexLine] {
        &self.lines
    }

    /// Takes the first line off where it is written and `is` holds of it,
    /// and says whether it did.
    pub(crate) fn take_first(&mut self, is: impl FnOnce(&LogicalLine) -> bool) -> bool {
        let taken = self
            .lines
            .first()
            .and_then(LexLine::written)
            .is_some_and(is);
        if taken {
            self.lines.remove(0);
        }
        taken
    }
}

impl LexLine {
    /// The line, where something is written on it.
    pub(crate) const fn written(&self) -> Option<&LogicalLine> {
        match &self.0 {
            Physical::Written(line) => Some(line),
            Physical::Blank(_) => None,
        }
    }
}

/// The rules of tokens and of layout as the reference states them, each
/// written from the marks and bounds the lexer, the reader and the printer
/// run by. A line that starts with the comment mark is said in words.
pub(crate) fn reference() -> String {
    let quote = NAME_QUOTE;
    let [small, big] = EXPONENT;
    let (plus, minus) = (Punct::Plus.into_str(), Punct::Minus.into_str());
    let escapes: Vec<String> = ESCAPES
        .iter()
        .map(|(written, _)| format!("'{ESCAPE}{written}'"))
        .collect();
    let escapes = escapes.join(" | ");
    let indent = INDENT.len();
    let (lines, rules) = (crate::bound::LINE_DEPTH, crate::bound::RULE_DEPTH);
    let ends = |end: fn(&(Punct, Punct)) -> Punct| {
        let marks: Vec<String> = BRACKETS
            .iter()
            .map(|pair| format!("'{}'", end(pair).into_str()))
            .collect();
        marks.join(" | ")
    };
    let (opens, closes) = (ends(|pair| pair.0), ends(|pair| pair.1));
    let comma = Punct::Comma.into_str();
    let bar = Punct::Bar.into_str();
    let (lparen, rparen) = (Punct::LParen.into_str(), Punct::RParen.into_str());
    format!(
        "\
{COMMENT} tokens
NAME = word | '{quote}' word '{quote}'
word = letter {{letter | digit | '{DIGIT_PART}'}}
{COMMENT} A bare word that is a keyword is that keyword and no NAME. Between '{quote}' any word is a NAME.
NUMBER = digits ['{POINT}' digits] [('{small}' | '{big}') ['{plus}' | '{minus}'] digits]
digits = digit {{['{DIGIT_PART}'] digit}}
QUANTITY = NUMBER NAME
{COMMENT} The unit of a QUANTITY stands against its number. One that would read as an exponent is written between '{quote}'.
TEXT = '{TEXT_QUOTE}' {{char | {escapes}}} '{TEXT_QUOTE}'
ABOVE = '{COMMENT}' {{char}}
BESIDE = '{COMMENT}' {{char}}
{COMMENT} Inside a bracket a comment on a line of its own is an ABOVE, and one that ends a line is a BESIDE. A BESIDE is read before the '{comma}' that ends its line's tokens, so it follows the item the '{comma}' ends.
{COMMENT} No token crosses a line end. Blanks between two tokens say nothing, and two words need one.
{COMMENT} layout
{COMMENT} NL ends a line. A comment, `{COMMENT}` to the end of its line, may stand before it. Blank lines say nothing.
{COMMENT} What follows NL in a rule are the lines under that line. Each is indented by {indent} spaces more than it.
{COMMENT} Lines stand at most {lines} deep under one another, and a line nests at most {rules} rules, operators and postfix forms deep.
{COMMENT} wrapping
{COMMENT} A line goes on over the lines after it while a bracket on it is open, {opens}. A bracket in a TEXT opens nothing.
{COMMENT} A line it goes on over is indented by more spaces than it, however many. One that stands at its indent and starts with a closing bracket goes on too: {closes}.
{COMMENT} Any other line met while a bracket is open ends the line. What is open is the line's one error, and the line met is read as a new line. So the lines under a line start after its last bracket closes.
{COMMENT} Inside an open bracket a blank line says nothing. A comment inside a bracket is an error where the grammar reads no ABOVE or BESIDE.
{COMMENT} What is written: a line breaks where its tokens and indent take more than {WIDTH} columns or a bracket on it holds a comment. A character is one column, and a comment is not counted.
{COMMENT} A row is the operands of the infix operators of one level, each after the first with its operator before it, or a MATCH with each CASE as a part.
{COMMENT} The line breaks at the first of its outermost brackets and rows that opens within column {WIDTH}, where the tokens after it up to the next place the line may break, or to the line's end, pass column {WIDTH} on its line and stay within it on the line the closing bracket starts. The next place is the opening of an outermost bracket or a row. A bracket that holds a comment breaks whatever its width.
{COMMENT} The opening bracket ends its line. Each run of tokens up to a '{comma}' of that bracket stands on a line of its own, {indent} spaces deeper, after each ABOVE on a line of its own and before its BESIDE. The closing bracket starts a line at the indent of the line it opened on.
{COMMENT} A row breaks as a bracket does, between a '{lparen}' and a '{rparen}' written around it, which read as a group and are written only there. A row that is all of an item's line in a broken bracket takes none: each part of it stands on a line at that indent, its operator first. No '{lparen}' is written after a token that ends an operand or before one that applies to an operand.
{COMMENT} Each of those lines breaks again by the same rules.
{COMMENT} A line with no bracket or row is not broken, however long.
{COMMENT} A row of items after a head, one to a line under it and each after its '{bar}', is written on the head's line where the line then takes at most {WIDTH} columns and no item's line holds a comment.
"
    )
}

#[derive(Clone, PartialEq, Eq, Debug, Is)]
#[is(on = Adjacent)]
pub(crate) enum Meeting {
    /// They read back as the two, in every spelling.
    Apart,
    /// Two words, which a blank between them keeps apart as it does any
    /// two words.
    Words,
    /// A spelling of the two that reads as something else, where one of
    /// them is no word: a blank alone would tell the two readings apart.
    Joined(Box<str>),
}

/// Whether two tokens written with nothing between them still read as the two.
#[derive(Clone, Debug)]
pub(crate) struct Adjacent(pub(crate) Meeting);

impl Adjacent {
    /// The spelling of the two that reads as something else, where they
    /// fuse and a blank alone would tell the two readings apart.
    pub(crate) fn joined(&self) -> Option<&str> {
        match &self.0 {
            Meeting::Joined(text) => Some(text),
            Meeting::Apart | Meeting::Words => None,
        }
    }
}

impl TokClass {
    /// Whether a token of this class with one of `next` written against it
    /// reads back as the two. A name or a literal is tried in the
    /// spellings whose ends differ in kind.
    #[must_use]
    pub(crate) fn then(self, next: TokClass) -> Adjacent {
        // A comment starts with its mark, which no token holds, and ends
        // its line.
        if self.comment() || next.comment() {
            return Adjacent(Meeting::Apart);
        }
        Adjacent(match self.fused(next) {
            None => Meeting::Apart,
            Some(_) if self.word() && next.word() => Meeting::Words,
            Some(text) => Meeting::Joined(text),
        })
    }

    /// A spelling of the two classes, written with nothing between them,
    /// that does not read back as the two.
    fn fused(self, next: TokClass) -> Option<Box<str>> {
        for left in self.spellings() {
            for right in next.spellings() {
                let text = format!("{left}{right}");
                // The two are read as one physical line, where an open
                // bracket is a token like any other.
                let scan = Scan {
                    file: FileId::of_design(0),
                    text: &text,
                    at: 0,
                    end: text.len(),
                };
                let line = scan.line(false);
                let apart = match line.tokens() {
                    [first, second] => {
                        first.kind.class().ok() == Some(self)
                            && second.kind.class().ok() == Some(next)
                    }
                    [] | [_] | [_, _, _, ..] => false,
                };
                if !apart {
                    return Some(text.into());
                }
            }
        }
        None
    }
}

/// A name or a literal as it read, or why its characters are no token.
type LexRead<T> = Result<T, &'static str>;

/// The ASCII spelling of an operator `text` starts with, and the error
/// that names the form the language writes for it.
fn ascii_spelling(text: &str) -> Option<(&'static str, &'static str)> {
    const SPELLED: [(&str, &str); 8] = [
        ("->", "`->` is no token: the language writes `→`"),
        ("=>", "`=>` is no token: the language writes `⇒`"),
        (">=", "`>=` is no token: the language writes `≥`"),
        ("<=", "`<=` is no token: the language writes `≤`"),
        ("!=", "`!=` is no token: the language writes `≠`"),
        ("&&", "`&&` is no token: the language writes `∧`"),
        (
            "!",
            "`!` starts no token: the language writes `¬` for not and `≠` for not equal",
        ),
        ("&", "`&` starts no token: the language writes `∧`"),
    ];
    SPELLED
        .into_iter()
        .find(|(ascii, _)| text.starts_with(ascii))
}

/// The quoted name `text` starts with and the bytes it takes: to its
/// closing mark, or all of `text` where it has none.
fn quoted_name(text: &str) -> Option<(LexRead<Name>, usize)> {
    let opened = text.strip_prefix(NAME_QUOTE)?;
    let Some((word, _)) = opened.split_once(NAME_QUOTE) else {
        return Some((Err("a quoted name closes on its line"), text.len()));
    };
    let marks = NAME_QUOTE.len_utf8().saturating_mul(2);
    let name = word
        .parse::<Name>()
        .ok()
        .ok_or("the quote marks of a name hold one word");
    Some((name, word.len().saturating_add(marks)))
}

/// The unit written against a number, where `text` is what follows the
/// number, and the bytes it takes. Word characters there are a unit or
/// make the number a bad token.
fn unit(text: &str) -> Option<(LexRead<Name>, usize)> {
    let run = Name::run(text);
    if run.is_empty() {
        return quoted_name(text);
    }
    let unit = match Word::read(run) {
        // `5e - 3` would differ from `5e-3` by its spaces alone.
        Some(_) if run.strip_prefix(EXPONENT) == Some("") => {
            Err("an exponent has digits, and the unit `e` is written quoted")
        }
        Some(word) => {
            (word.as_name().cloned()).ok_or("a unit that is a keyword's word is written quoted")
        }
        None => Err("`_` in a number stands between two digits"),
    };
    Some((unit, run.len()))
}

/// A run of digits at the start of some text, and the bytes it takes.
type Run = (Result<Digits, OutOfRange>, usize);

/// The digits `text` starts with, where `_` may part two of them.
fn digits(text: &str) -> Option<Run> {
    let mut chars = text.char_indices();
    let mut run = Ok(Digits::start(chars.next()?.1)?);
    let mut taken = 1;
    loop {
        let mut ahead = chars.clone();
        let next = ahead.next();
        let next = if next.is_some_and(|(_, c)| c == DIGIT_PART) {
            ahead.next()
        } else {
            next
        };
        let Some((at, c)) = next else {
            return Some((run, taken));
        };
        let next_run = if let Ok(digits) = run {
            digits.then(c)
        } else {
            c.is_ascii_digit().then_some(Err(OutOfRange))
        };
        let Some(next_run) = next_run else {
            return Some((run, taken));
        };
        run = next_run;
        taken = at.saturating_add(1);
        chars = ahead;
    }
}

/// The exponent `text` starts with: `e`, a sign or none, and digits.
fn exponent(text: &str) -> Option<(Sign, Run)> {
    let signed = text.strip_prefix(EXPONENT)?;
    let (sign, run) = match signed.strip_prefix(Punct::Minus.into_str()) {
        Some(run) => (Sign::Minus, run),
        None => (
            Sign::Plus,
            signed
                .strip_prefix(Punct::Plus.into_str())
                .unwrap_or(signed),
        ),
    };
    let (value, taken) = digits(run)?;
    let marks = text.len().saturating_sub(run.len());
    Some((sign, (value, marks.saturating_add(taken))))
}

pub(crate) fn offset(at: usize) -> u32 {
    u32::try_from(at).unwrap_or(u32::MAX)
}

/// The place reached in one physical line of a file.
#[derive(Clone)]
struct Scan<'a> {
    file: FileId,
    text: &'a str,
    at: usize,
    end: usize,
}

impl<'a> Scan<'a> {
    /// What is left of the line.
    fn rest(&self) -> &'a str {
        self.text.get(self.at..self.end).unwrap_or_default()
    }

    fn bump(&mut self, bytes: usize) {
        self.at = self.at.saturating_add(bytes).min(self.end);
    }

    fn span(&self, from: usize) -> Span {
        Span::between(self.file, offset(from), offset(self.at))
    }

    /// The token from `from` to here: `kind`, or a bad one that says `why`.
    fn token(&self, from: usize, kind: LexRead<Tok>) -> Token {
        let at = self.span(from);
        let kind = kind.unwrap_or_else(|why| {
            let written = self.text.get(from..self.at).unwrap_or_default();
            // The sentence of an ASCII spelling quotes it already.
            let shown = ascii_spelling(written).is_none_or(|(ascii, _)| ascii != written);
            let found = shown.then_some(written);
            let what = crate::token::syntax_message(why, &[], found, hint(written), None);
            Tok::Bad(Reported::new(error_code!(ParseCode::Syntax), at, what))
        });
        Token { kind, at }
    }

    /// The spaces the physical line is indented by, or `None` where it
    /// holds blanks only.
    fn spaces(&self) -> Option<usize> {
        let rest = self.rest();
        let written = !rest.trim_start().is_empty();
        written.then(|| rest.bytes().take_while(|b| *b == b' ').count())
    }

    /// The physical line. One `inside` a bracket is indented by any number of
    /// spaces, since its indent carries no structure.
    fn line(mut self, inside: bool) -> LogicalLine {
        let from = self.at;
        let rest = self.rest();
        let lead = rest.strip_suffix(rest.trim_start()).unwrap_or_default();
        let spaces = self.spaces().unwrap_or(0);
        let mut tokens = Vec::new();
        self.bump(lead.len());
        if spaces != lead.len() || (!inside && !spaces.is_multiple_of(INDENT.len())) {
            tokens.push(self.token(from, Err("an indent is two spaces a level")));
        }
        let mut comment = None;
        loop {
            let blanks = self
                .rest()
                .len()
                .saturating_sub(self.rest().trim_start().len());
            self.bump(blanks);
            let start = self.at;
            let Some(first) = self.rest().chars().next() else {
                break;
            };
            if first == COMMENT {
                let text = self.rest().strip_prefix(COMMENT).unwrap_or_default();
                self.at = self.end;
                comment = Some(Comment {
                    text: text.trim().into(),
                    at: Origin::Read(self.span(start)),
                });
                break;
            }
            let kind = self.read(first);
            tokens.push(self.token(start, kind));
        }
        LogicalLine {
            depth: Depth(offset(spaces / INDENT.len())),
            tokens,
            comment,
            at: self.span(from),
        }
    }

    /// Reads the token that starts with `first` and moves past it.
    fn read(&mut self, first: char) -> LexRead<Tok> {
        let rest = self.rest();
        let run = Name::run(rest);
        // A mark reads only where it is all of the word characters it starts.
        let mark = || Punct::leading(rest).filter(|sym| sym.into_str().len() >= run.len());
        if first == TEXT_QUOTE {
            self.quoted()
        } else if let Some((name, taken)) = quoted_name(rest) {
            self.bump(taken);
            name.map(Tok::Name)
        } else if let Some(whole) = digits(rest) {
            self.number(whole)
        } else if let Some(word) = Word::read(run) {
            self.bump(run.len());
            Ok(Tok::from(word))
        } else if let Some((ascii, why)) = ascii_spelling(rest) {
            self.bump(ascii.len());
            Err(why)
        } else if let Some(sym) = mark() {
            self.bump(sym.into_str().len());
            Ok(Tok::Sym(sym))
        } else if run.is_empty() {
            self.bump(first.len_utf8());
            Err("no token starts with this character")
        } else {
            self.bump(run.len());
            Err("a name starts with a letter")
        }
    }

    fn quoted(&mut self) -> LexRead<Tok> {
        let rest = self.rest();
        let mut chars = rest.char_indices().skip(1);
        while let Some((at, c)) = chars.next() {
            if c == ESCAPE {
                chars.next();
            } else if c == TEXT_QUOTE {
                let content = rest.get(TEXT_QUOTE.len_utf8()..at).unwrap_or_default();
                let (file, base) = (self.file, self.at.saturating_add(TEXT_QUOTE.len_utf8()));
                let span = |start: usize, end: usize| {
                    let place = |by: usize| offset(base.saturating_add(by));
                    Span::between(file, place(start), place(end))
                };
                let read = TextRead::read(content).map(|text| {
                    Tok::Text(
                        text.with_holes(|(name, start, end)| (name.clone(), span(*start, *end))),
                    )
                });
                self.bump(at.saturating_add(c.len_utf8()));
                return read;
            }
        }
        self.at = self.end;
        Err("a text literal closes on its line")
    }

    fn number(&mut self, (whole, mut taken): Run) -> LexRead<Tok> {
        let rest = self.rest();
        let after = |taken: usize| rest.get(taken..).unwrap_or_default();
        let fraction = after(taken).strip_prefix(POINT).and_then(digits);
        if let Some((_, bytes)) = fraction {
            taken = taken.saturating_add(POINT.len_utf8()).saturating_add(bytes);
        }
        let exponent = exponent(after(taken));
        if let Some((_, (_, bytes))) = exponent {
            taken = taken.saturating_add(bytes);
        }
        let unit = unit(after(taken));
        if let Some((_, bytes)) = unit {
            taken = taken.saturating_add(bytes);
        }
        self.bump(taken);
        let unit = unit.map(|(unit, _)| unit).transpose()?;
        let value = || {
            let fraction = fraction.map(|(digits, _)| digits).transpose()?;
            let exponent = match exponent {
                Some((sign, (digits, _))) => Some((sign, digits?)),
                None => None,
            };
            Decimal::written(whole?, fraction, exponent)
        };
        match value() {
            Ok(value) => Ok(Tok::Number(NumLit::new(value, unit))),
            Err(OutOfRange) => Err("a number has at most 38 digits"),
        }
    }
}
