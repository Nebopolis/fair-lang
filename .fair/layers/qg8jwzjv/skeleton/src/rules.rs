//! A grammar as its rules, described by the shapes that read it. The first
//! tokens of each rule are computed once, from the shapes, and the reader
//! decides by the same table. The conflict walk and the grammar text are
//! read from the description, and only a grammar the walk finds no fault
//! in reads a file, so what is checked and what is shown is what runs.

use std::any::TypeId;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::marker::PhantomData;

use fair_lang_base::Reported;

use crate::cursor;
use crate::lex::Lexed;
use crate::print::Printer;
use crate::shape::{Entry, Hole, Shape};
use crate::token::{TokClass, TokenSet};
use crate::tree::{FileTree, Line};

/// How a piece of grammar starts: the tokens it may start with, and
/// whether it may read no token.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub(crate) struct Start {
    /// The classes of token the piece may start with. A reader takes the
    /// piece when the next token is one of them.
    pub first: TokenSet,
    /// Whether the piece may read no token.
    pub nullable: bool,
}

impl Start {
    /// The start of a piece that is one token of `class`.
    #[must_use]
    pub(crate) const fn token(class: TokClass) -> Start {
        todo!()
    }

    /// The start of this piece or `other`, whichever the next token picks.
    #[must_use]
    pub(crate) const fn or(self, other: Start) -> Start {
        todo!()
    }

    /// The start of this piece and then the piece `next` describes, which
    /// is asked only where this one may read nothing.
    #[must_use]
    pub(crate) fn then(self, next: impl FnOnce() -> Start) -> Start {
        todo!()
    }

    /// The start of this piece or nothing.
    #[must_use]
    pub(crate) const fn optional(self) -> Start {
        todo!()
    }
}

/// Where a shape asks how a rule starts: the rules as they are described,
/// or the table of a described grammar.
pub(crate) trait Starts {
    /// How the rule of the entry `E` starts.
    fn rule<E: Entry>(&mut self) -> Start;
}

/// How each rule of a described grammar starts.
#[derive(Clone, Copy)]
pub(crate) struct Known<'g>(pub(crate) &'g BTreeMap<TypeId, Start>);

impl Starts for Known<'_> {
    fn rule<E: Entry>(&mut self) -> Start {
        todo!()
    }
}

/// One rule of a grammar, by its place among the rules.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) struct GrammarRule(usize);

/// What a shape reads, as a grammar writes it.
#[derive(Clone, Debug)]
pub(crate) enum Gram {
    /// One token of a class.
    Tok(TokClass),
    /// One part and then another.
    Seq(Box<Part>, Box<Part>),
    /// One of several parts, chosen by the next token.
    Choice(Vec<Part>),
    /// A part or nothing.
    Opt(Box<Part>),
    /// A part any number of times.
    Rep(Box<Part>),
    /// Items with a mark between each two. Where it has an end part, that
    /// part may stand in the place of the last item.
    List {
        /// One item.
        item: Box<Part>,
        /// The mark between two items.
        sep: TokClass,
        /// What may stand in the last item's place.
        end: Option<Box<Part>>,
    },
    /// Another rule.
    Rule(GrammarRule),
    /// A line, and the lines under it.
    Block {
        /// The line.
        head: Box<Part>,
        /// One line under it.
        under: Box<Part>,
    },
    /// A line that ends with a tail, or has one or more case lines under
    /// it in the tail's place, and then the lines under it that follow.
    Fork {
        /// The line up to its tail.
        head: Box<Part>,
        /// What ends a line with no case line under it.
        tail: Box<Part>,
        /// One case line.
        case: Box<Part>,
        /// One line under it after the case lines.
        rest: Box<Part>,
    },
}

/// One shape's description: how it starts and what it reads.
#[derive(Clone, Debug)]
pub(crate) struct Part {
    start: Start,
    gram: Gram,
}

impl Part {
    pub(crate) const fn new(start: Start, gram: Gram) -> Part {
        todo!()
    }

    /// The description of `shape`, with the start it reads by.
    pub(crate) fn of<A: Shape>(shape: &A, rules: &mut Rules) -> Part {
        todo!()
    }
}

/// How far the start of a rule is known.
#[derive(Clone, Copy)]
enum Started {
    Unknown,
    /// Its shape is being asked. A rule met again in this state is its own
    /// first part.
    Computing,
    Known(Start),
}

/// How far a rule is described.
enum Body {
    Unseen,
    /// Its shape is being described, so a body that names the rule finds it.
    Describing,
    Described(Part),
}

struct Rule {
    name: &'static str,
    start: Started,
    body: Body,
}

/// The rules found so far while a grammar is described.
#[derive(Default)]
pub(crate) struct Rules {
    index: BTreeMap<TypeId, usize>,
    found: Vec<Rule>,
    conflicts: BTreeSet<Conflict>,
}

impl Rules {
    /// The place of the entry `E` among the rules.
    fn slot<E: Entry>(&mut self) -> usize {
        todo!()
    }

    fn set(&mut self, at: usize, with: impl FnOnce(&mut Rule)) {
        todo!()
    }

    /// The rule of the entry `E`, which is described the first time the
    /// entry is met.
    pub(crate) fn described<E: Entry>(&mut self) -> Gram {
        todo!()
    }
}

impl Starts for Rules {
    fn rule<E: Entry>(&mut self) -> Start {
        todo!()
    }
}

/// Why a grammar does not read in one way with one token of lookahead.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub(crate) enum Conflict {
    /// Two alternatives of a choice start with the same token.
    Start {
        /// The rule the choice is in.
        rule: &'static str,
        /// One alternative.
        left: String,
        /// The other.
        right: String,
        /// The tokens both start with.
        shared: Vec<TokClass>,
    },
    /// A part that may be left out or repeated starts with a token that
    /// may also follow it.
    Follow {
        /// The rule the part is in.
        rule: &'static str,
        /// The part.
        part: String,
        /// The tokens that start it and may follow it.
        shared: Vec<TokClass>,
    },
    /// A part that may read nothing where the choice of it is made by its
    /// first token.
    Empty {
        /// The rule the part is in.
        rule: &'static str,
        /// The part.
        part: String,
    },
    /// Two tokens side by side that read as something else when written
    /// with nothing between them.
    Fuses {
        /// A rule that puts them side by side.
        rule: &'static str,
        /// The first token.
        left: TokClass,
        /// The token after it.
        right: TokClass,
        /// A spelling of the two that reads as something else.
        joined: Box<str>,
    },
    /// A rule that is its own first part, so it has no first token.
    LeftRecursive {
        /// The rule.
        rule: &'static str,
    },
    /// A token after a line that has lines under it. Such a line ends
    /// where its lines start, so the token could not be read.
    AfterBlock {
        /// The rule the block is in.
        rule: &'static str,
        /// The tokens that follow the block.
        after: Vec<TokClass>,
    },
    /// A bracket whose other end is not in the same rule, or not on every
    /// way through it. A line goes on while a bracket is open, so each
    /// rule closes the brackets it opens.
    Unbalanced {
        /// The rule the bracket is in.
        rule: &'static str,
        /// The part that leaves a bracket open or closes one it did not
        /// open.
        part: String,
    },
    /// A comment read where no bracket of its rule is open. Outside a
    /// bracket a comment ends its line and is no token.
    Unheld {
        /// The rule that reads the comment.
        rule: &'static str,
    },
}

impl fmt::Display for Conflict {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// The rules of the grammar that starts at the entry `E`, with every fault
/// the conflict walk finds in them.
pub(crate) struct Grammar<E> {
    rules: Vec<(&'static str, Part)>,
    starts: BTreeMap<TypeId, Start>,
    conflicts: Vec<Conflict>,
    entry: PhantomData<fn() -> E>,
}

impl<E: Entry> Grammar<E> {
    /// Describes the rule of `E` and every rule that one reaches, and
    /// walks them for conflicts.
    #[must_use]
    pub(crate) fn of() -> Grammar<E> {
        todo!()
    }

    /// Describes the rule of `E` and every rule that one reaches, with the
    /// conflicts the description meets and no walk for the rest.
    fn described() -> (Grammar<E>, BTreeSet<Conflict>) {
        todo!()
    }

    /// Every place where one token of lookahead does not choose one
    /// reading, every two tokens side by side that would read as something
    /// else, every rule that is its own first part, and every token after
    /// a block. A grammar that reads in one way has none.
    #[cfg(test)]
    pub(crate) fn conflicts(&self) -> &[Conflict] {
        todo!()
    }

    /// The grammar as one that reads and writes files.
    ///
    /// # Errors
    /// The grammar has conflicts. They are the error.
    pub(crate) fn checked(self) -> Result<Firsts<E>, Vec<Conflict>> {
        todo!()
    }

    fn walk(&self, mut conflicts: BTreeSet<Conflict>) -> Vec<Conflict> {
        todo!()
    }

    fn name(&self, rule: usize) -> &'static str {
        todo!()
    }

    fn show(&self, part: &Part) -> String {
        todo!()
    }
}

/// The grammar as text, a rule to a line.
impl<E: Entry> fmt::Display for Grammar<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// A grammar with its table of the tokens each rule starts with, which a
/// reader chooses a rule by. Only this reads a file and writes a tree.
pub(crate) struct Firsts<E>(Grammar<E>);

impl<E: Entry> Firsts<E> {
    /// The grammar of `E`, which is fixed when the crate is built and which
    /// a test of the crate walks for conflicts, so it is not walked again.
    pub(crate) fn fixed() -> Firsts<E> {
        todo!()
    }

    /// The grammar that was checked.
    #[must_use]
    pub(crate) const fn grammar(&self) -> &Grammar<E> {
        todo!()
    }

    /// Reads each line of `lexed` that is under no other as the rule of
    /// `E`. A line the rule does not read stays in the tree as an unread
    /// line that holds its error.
    #[must_use]
    pub(crate) fn read(&self, lexed: &Lexed) -> FileTree<E::Store, E::Out>
    where
        E::Store: Default,
    {
        todo!()
    }

    /// Reads each line of `lexed` that is under no other as the rule of
    /// `F` into `store`, the nodes of a tree that is already read: a
    /// fragment a tree edit puts in. It gives `None` where this grammar
    /// does not reach the rule, so it has no start to read it by.
    #[must_use]
    pub(crate) fn read_into<F: Entry<Store = E::Store>>(
        &self,
        lexed: &Lexed,
        store: &mut E::Store,
    ) -> Option<Vec<Line<F::Out>>> {
        todo!()
    }

    /// The one text of `lines`, whose nodes are in `store`, as lines of
    /// the rule of `F`.
    ///
    /// # Errors
    /// A line did not read, or is deeper than a file is read.
    #[cfg(test)]
    #[expect(clippy::unused_self, reason = "only a checked grammar writes")]
    pub(crate) fn write_from<F: Entry<Store = E::Store>>(
        &self,
        lines: &[Line<F::Out>],
        store: &E::Store,
        file: fair_lang_base::FileId,
    ) -> Result<String, Reported> {
        todo!()
    }

    /// The one text of `tree`, after a first line that is the comment
    /// `first`.
    #[expect(clippy::unused_self, reason = "only a checked grammar writes")]
    pub(crate) fn write_after(
        &self,
        first: &str,
        tree: &FileTree<E::Store, E::Out>,
    ) -> Result<String, Reported> {
        todo!()
    }
}

/// What a pass of the walk finds.
#[derive(Default)]
struct PassFound {
    conflicts: BTreeSet<Conflict>,
    /// Each two tokens that stand side by side, with a rule that puts them so.
    beside: BTreeMap<(TokClass, TokClass), usize>,
}

/// One walk over the rules. It passes to each part the tokens that may
/// follow it. It goes from rule to rule by the list of rules and never
/// through a rule's name, so its depth is that of one rule's body.
struct RuleWalk<'g, E> {
    grammar: &'g Grammar<E>,
    /// The tokens that may follow each rule.
    follow: Vec<TokenSet>,
    found: PassFound,
}

impl<E: Entry> RuleWalk<'_, E> {
    fn rules(&mut self) {
        todo!()
    }

    /// Reports `part` where it does not leave open exactly the brackets
    /// of `open`, which are open before it.
    fn closed(&mut self, rule: usize, part: &Part, open: &[TokClass]) {
        todo!()
    }

    /// Follows the brackets of `part` in the order it reads them, from
    /// those of `open`: the brackets of the rule that are open before it,
    /// outermost first, each by the class of its opening mark. A part that
    /// may be left out or repeated leaves open what was open before it,
    /// the ways of a choice leave the same open, and a line ends with none
    /// open.
    fn brackets(&mut self, rule: usize, part: &Part, open: &mut Vec<TokClass>) {
        todo!()
    }

    /// Reports the line `part` where a bracket of `open` is open around
    /// it, and each of `pieces`, the parts of it and of the lines under
    /// it, that does not close its own brackets.
    fn lines(&mut self, rule: usize, part: &Part, open: &[TokClass], pieces: &[&Part]) {
        todo!()
    }

    fn beside(&mut self, rule: usize, left: TokClass, right: TokenSet) {
        todo!()
    }

    /// Reports a part that is chosen by its first token and may read nothing.
    fn chosen(&mut self, rule: usize, part: &Part) {
        todo!()
    }

    /// Reports a part that is taken when the next token starts it, where
    /// `follow` may stand next without it.
    fn taken(&mut self, rule: usize, part: &Part, first: TokenSet, follow: TokenSet) {
        todo!()
    }

    /// Reports two alternatives that start with the same token.
    fn apart(&mut self, rule: usize, left: &Part, right: &Part) {
        todo!()
    }

    /// Reports a token after a line that has lines under it.
    fn ends(&mut self, rule: usize, follow: TokenSet) {
        todo!()
    }

    fn part(&mut self, rule: usize, part: &Part, follow: TokenSet) {
        todo!()
    }
}

/// A part as grammar text. An inner one stands in a row of parts, where a
/// choice is written between parentheses.
struct GrammarText<'g, E> {
    grammar: &'g Grammar<E>,
    part: &'g Part,
    inner: bool,
}

impl<'g, E> GrammarText<'g, E> {
    fn part(&self, part: &'g Part, inner: bool) -> GrammarText<'g, E> {
        todo!()
    }
}

impl<E: Entry> fmt::Display for GrammarText<'_, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}
