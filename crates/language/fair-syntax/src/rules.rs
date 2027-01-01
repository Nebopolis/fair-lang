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

#[cfg(feature = "fixture")]
pub(crate) mod parts;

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
        Start {
            first: TokenSet::of(class),
            nullable: false,
        }
    }

    /// The start of this piece or `other`, whichever the next token picks.
    #[must_use]
    pub(crate) const fn or(self, other: Start) -> Start {
        Start {
            first: self.first.union(other.first),
            nullable: self.nullable || other.nullable,
        }
    }

    /// The start of this piece and then the piece `next` describes, which
    /// is asked only where this one may read nothing.
    #[must_use]
    pub(crate) fn then(self, next: impl FnOnce() -> Start) -> Start {
        if self.nullable {
            let next = next();
            Start {
                first: self.first.union(next.first),
                nullable: next.nullable,
            }
        } else {
            self
        }
    }

    /// The start of this piece or nothing.
    #[must_use]
    pub(crate) const fn optional(self) -> Start {
        Start {
            first: self.first,
            nullable: true,
        }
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
        // A rule the grammar does not reach starts with no token.
        self.0.get(&TypeId::of::<E>()).copied().unwrap_or_default()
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
        Part { start, gram }
    }

    /// The description of `shape`, with the start it reads by.
    pub(crate) fn of<A: Shape>(shape: &A, rules: &mut Rules) -> Part {
        Part {
            start: shape.start(rules),
            gram: shape.gram(rules),
        }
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
        let next = self.found.len();
        let at = *self.index.entry(TypeId::of::<E>()).or_insert(next);
        if at == next {
            self.found.push(Rule {
                name: E::NAME,
                start: Started::Unknown,
                body: Body::Unseen,
            });
        }
        at
    }

    fn set(&mut self, at: usize, with: impl FnOnce(&mut Rule)) {
        if let Some(rule) = self.found.get_mut(at) {
            with(rule);
        }
    }

    /// The rule of the entry `E`, which is described the first time the
    /// entry is met.
    pub(crate) fn described<E: Entry>(&mut self) -> Gram {
        let at = self.slot::<E>();
        if let Some(Body::Unseen) = self.found.get(at).map(|rule| &rule.body) {
            self.set(at, |rule| rule.body = Body::Describing);
            let body = Part::of(&E::shape(), self);
            self.set(at, |rule| rule.body = Body::Described(body));
        }
        Gram::Rule(GrammarRule(at))
    }
}

impl Starts for Rules {
    fn rule<E: Entry>(&mut self) -> Start {
        let at = self.slot::<E>();
        let state = self.found.get(at).map_or(Started::Unknown, |r| r.start);
        match state {
            Started::Known(start) => start,
            Started::Computing => {
                self.conflicts
                    .insert(Conflict::LeftRecursive { rule: E::NAME });
                Start::default()
            }
            Started::Unknown => {
                self.set(at, |rule| rule.start = Started::Computing);
                let start = E::shape().start(self);
                self.set(at, |rule| rule.start = Started::Known(start));
                start
            }
        }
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
        let list = |shared: &[TokClass]| {
            let shared: Vec<String> = shared.iter().map(ToString::to_string).collect();
            shared.join(" ")
        };
        match self {
            Conflict::Start {
                rule,
                left,
                right,
                shared,
            } => write!(
                f,
                "{rule}: the alternatives `{left}` and `{right}` both start with {}",
                list(shared)
            ),
            Conflict::Follow { rule, part, shared } => write!(
                f,
                "{rule}: `{part}` starts with {}, which may also follow it",
                list(shared)
            ),
            Conflict::Empty { rule, part } => {
                write!(
                    f,
                    "{rule}: `{part}` may read nothing where it is chosen by its first token"
                )
            }
            Conflict::Fuses {
                rule,
                left,
                right,
                joined,
            } => write!(
                f,
                "{rule}: {left} and then {right} read as something else when written `{joined}`"
            ),
            Conflict::LeftRecursive { rule } => {
                write!(f, "{rule}: the rule is its own first part")
            }
            Conflict::AfterBlock { rule, after } => write!(
                f,
                "{rule}: {} follows a line that has lines under it",
                list(after)
            ),
            Conflict::Unbalanced { rule, part } => write!(
                f,
                "{rule}: `{part}` opens a bracket it does not close, or closes one it did not open"
            ),
            Conflict::Unheld { rule } => {
                write!(
                    f,
                    "{rule}: a comment is read where no bracket of the rule is open"
                )
            }
        }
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
        let (mut grammar, conflicts) = Grammar::described();
        grammar.conflicts = grammar.walk(conflicts);
        grammar
    }

    /// Describes the rule of `E` and every rule that one reaches, with the
    /// conflicts the description meets and no walk for the rest.
    fn described() -> (Grammar<E>, BTreeSet<Conflict>) {
        let mut described = Rules::default();
        Part::of(&Hole::<E>::new(), &mut described);
        let Rules {
            index,
            found: rules,
            conflicts,
        } = described;
        let start = |at: &usize| match rules.get(*at).map(|rule| rule.start) {
            Some(Started::Known(start)) => start,
            Some(Started::Unknown | Started::Computing) | None => Start::default(),
        };
        let starts = index
            .iter()
            .map(|(entry, at)| (*entry, start(at)))
            .collect();
        let body = |rule: Rule| match rule.body {
            Body::Described(part) => part,
            // Every rule met is described before the description ends.
            Body::Unseen | Body::Describing => Part {
                start: Start::default(),
                gram: Gram::Choice(Vec::new()),
            },
        };
        let rules = rules
            .into_iter()
            .map(|rule| (rule.name, body(rule)))
            .collect();
        let grammar = Grammar {
            rules,
            starts,
            conflicts: Vec::new(),
            entry: PhantomData,
        };
        (grammar, conflicts)
    }

    /// Every place where one token of lookahead does not choose one
    /// reading, every two tokens side by side that would read as something
    /// else, every rule that is its own first part, and every token after
    /// a block. A grammar that reads in one way has none.
    #[cfg(test)]
    pub(crate) fn conflicts(&self) -> &[Conflict] {
        &self.conflicts
    }

    /// The grammar as one that reads and writes files.
    ///
    /// # Errors
    /// The grammar has conflicts. They are the error.
    pub(crate) fn checked(self) -> Result<Firsts<E>, Vec<Conflict>> {
        if self.conflicts.is_empty() {
            Ok(Firsts(self))
        } else {
            Err(self.conflicts)
        }
    }

    fn walk(&self, mut conflicts: BTreeSet<Conflict>) -> Vec<Conflict> {
        let mut walk = RuleWalk {
            grammar: self,
            follow: vec![TokenSet::EMPTY; self.rules.len()],
            found: PassFound::default(),
        };
        // What may follow a rule grows until a pass adds nothing. The last
        // pass ran with what follows each rule in full, so what it found
        // is what stands.
        loop {
            walk.found = PassFound::default();
            let before = walk.follow.clone();
            walk.rules();
            if walk.follow == before {
                break;
            }
        }
        conflicts.append(&mut walk.found.conflicts);
        for ((left, right), rule) in walk.found.beside {
            if let Some(joined) = left.then(right).joined() {
                conflicts.insert(Conflict::Fuses {
                    rule: self.name(rule),
                    left,
                    right,
                    joined: joined.into(),
                });
            }
        }
        conflicts.into_iter().collect()
    }

    fn name(&self, rule: usize) -> &'static str {
        self.rules.get(rule).map_or("", |(name, _)| name)
    }

    fn show(&self, part: &Part) -> String {
        GrammarText {
            grammar: self,
            part,
            inner: false,
        }
        .to_string()
    }
}

/// The grammar as text, a rule to a line.
impl<E: Entry> fmt::Display for Grammar<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (name, part) in &self.rules {
            let body = GrammarText {
                grammar: self,
                part,
                inner: false,
            };
            writeln!(f, "{name} = {body}")?;
        }
        Ok(())
    }
}

/// A grammar with its table of the tokens each rule starts with, which a
/// reader chooses a rule by. Only this reads a file and writes a tree.
pub(crate) struct Firsts<E>(Grammar<E>);

impl<E: Entry> Firsts<E> {
    /// The grammar of `E`, which is fixed when the crate is built and which
    /// a test of the crate walks for conflicts, so it is not walked again.
    pub(crate) fn fixed() -> Firsts<E> {
        Firsts(Grammar::described().0)
    }

    /// The grammar that was checked.
    #[must_use]
    pub(crate) const fn grammar(&self) -> &Grammar<E> {
        &self.0
    }

    /// Reads each line of `lexed` that is under no other as the rule of
    /// `E`. A line the rule does not read stays in the tree as an unread
    /// line that holds its error.
    #[must_use]
    pub(crate) fn read(&self, lexed: &Lexed) -> FileTree<E::Store, E::Out>
    where
        E::Store: Default,
    {
        cursor::tree(&E::shape(), lexed, Known(&self.0.starts))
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
        let known = self.0.starts.contains_key(&TypeId::of::<F>());
        known.then(|| cursor::read(&F::shape(), lexed, store, Known(&self.0.starts)).0)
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
        let mut out = Printer::new(store, file);
        out.lines(&F::shape(), lines);
        out.finish(&[])
    }

    /// The one text of `tree`, after a first line that is the comment
    /// `first`.
    #[expect(clippy::unused_self, reason = "only a checked grammar writes")]
    pub(crate) fn write_after(
        &self,
        first: &str,
        tree: &FileTree<E::Store, E::Out>,
    ) -> Result<String, Reported> {
        let mut out = Printer::new(tree.store(), tree.file());
        out.heading(first);
        out.lines(&E::shape(), tree.lines());
        out.finish(tree.tail())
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
        let grammar = self.grammar;
        for (rule, (_, part)) in grammar.rules.iter().enumerate() {
            let follow = self.follow.get(rule).copied().unwrap_or_default();
            self.part(rule, part, follow);
            self.closed(rule, part, &[]);
        }
    }

    /// Reports `part` where it does not leave open exactly the brackets
    /// of `open`, which are open before it.
    fn closed(&mut self, rule: usize, part: &Part, open: &[TokClass]) {
        let mut after = open.to_vec();
        self.brackets(rule, part, &mut after);
        if after != open {
            self.found.conflicts.insert(Conflict::Unbalanced {
                rule: self.grammar.name(rule),
                part: self.grammar.show(part),
            });
        }
    }

    /// Follows the brackets of `part` in the order it reads them, from
    /// those of `open`: the brackets of the rule that are open before it,
    /// outermost first, each by the class of its opening mark. A part that
    /// may be left out or repeated leaves open what was open before it,
    /// the ways of a choice leave the same open, and a line ends with none
    /// open.
    fn brackets(&mut self, rule: usize, part: &Part, open: &mut Vec<TokClass>) {
        match &part.gram {
            Gram::Tok(class) => {
                if let Some(end) = class.end() {
                    // A closing end balances only where it closes a bracket of its own pair.
                    let opened = end.nest(open, *class);
                    if end.is_closes() && !opened.is_some_and(|opened| opened.pairs_with(*class)) {
                        self.found.conflicts.insert(Conflict::Unbalanced {
                            rule: self.grammar.name(rule),
                            part: self.grammar.show(part),
                        });
                    }
                } else if class.comment() && open.is_empty() {
                    self.found.conflicts.insert(Conflict::Unheld {
                        rule: self.grammar.name(rule),
                    });
                }
            }
            Gram::Seq(a, b) => {
                self.brackets(rule, a, open);
                self.brackets(rule, b, open);
            }
            Gram::Choice(arms) => {
                let before = open.clone();
                for (at, arm) in arms.iter().enumerate() {
                    if at == 0 {
                        self.brackets(rule, arm, open);
                    } else {
                        let mut after = before.clone();
                        self.brackets(rule, arm, &mut after);
                        if after != *open {
                            self.found.conflicts.insert(Conflict::Unbalanced {
                                rule: self.grammar.name(rule),
                                part: self.grammar.show(arm),
                            });
                        }
                    }
                }
            }
            Gram::Opt(inner) | Gram::Rep(inner) => self.closed(rule, inner, open),
            Gram::List { item, sep: _, end } => {
                self.closed(rule, item, open);
                if let Some(end) = end {
                    self.closed(rule, end, open);
                }
            }
            Gram::Rule(_) => {}
            Gram::Block { head, under } => self.lines(rule, part, open, &[head, under]),
            Gram::Fork {
                head,
                tail,
                case,
                rest,
            } => self.lines(rule, part, open, &[head, tail, case, rest]),
        }
    }

    /// Reports the line `part` where a bracket of `open` is open around
    /// it, and each of `pieces`, the parts of it and of the lines under
    /// it, that does not close its own brackets.
    fn lines(&mut self, rule: usize, part: &Part, open: &[TokClass], pieces: &[&Part]) {
        if !open.is_empty() {
            self.found.conflicts.insert(Conflict::Unbalanced {
                rule: self.grammar.name(rule),
                part: self.grammar.show(part),
            });
        }
        for piece in pieces {
            self.closed(rule, piece, &[]);
        }
    }

    fn beside(&mut self, rule: usize, left: TokClass, right: TokenSet) {
        for right in right.classes() {
            self.found.beside.entry((left, right)).or_insert(rule);
        }
    }

    /// Reports a part that is chosen by its first token and may read nothing.
    fn chosen(&mut self, rule: usize, part: &Part) {
        if part.start.nullable {
            self.found.conflicts.insert(Conflict::Empty {
                rule: self.grammar.name(rule),
                part: self.grammar.show(part),
            });
        }
    }

    /// Reports a part that is taken when the next token starts it, where
    /// `follow` may stand next without it.
    fn taken(&mut self, rule: usize, part: &Part, first: TokenSet, follow: TokenSet) {
        let shared = first.meet(follow);
        if !shared.is_empty() {
            self.found.conflicts.insert(Conflict::Follow {
                rule: self.grammar.name(rule),
                part: self.grammar.show(part),
                shared: shared.classes().collect(),
            });
        }
    }

    /// Reports two alternatives that start with the same token.
    fn apart(&mut self, rule: usize, left: &Part, right: &Part) {
        let shared = left.start.first.meet(right.start.first);
        if !shared.is_empty() {
            self.found.conflicts.insert(Conflict::Start {
                rule: self.grammar.name(rule),
                left: self.grammar.show(left),
                right: self.grammar.show(right),
                shared: shared.classes().collect(),
            });
        }
    }

    /// Reports a token after a line that has lines under it.
    fn ends(&mut self, rule: usize, follow: TokenSet) {
        if !follow.is_empty() {
            self.found.conflicts.insert(Conflict::AfterBlock {
                rule: self.grammar.name(rule),
                after: follow.classes().collect(),
            });
        }
    }

    fn part(&mut self, rule: usize, part: &Part, follow: TokenSet) {
        match &part.gram {
            Gram::Tok(class) => self.beside(rule, *class, follow),
            Gram::Seq(a, b) => {
                let after = if b.start.nullable {
                    follow
                } else {
                    TokenSet::EMPTY
                };
                self.part(rule, a, b.start.first.union(after));
                self.part(rule, b, follow);
            }
            Gram::Choice(arms) => {
                for (at, arm) in arms.iter().enumerate() {
                    self.part(rule, arm, follow);
                    self.chosen(rule, arm);
                    for other in arms.iter().skip(at.saturating_add(1)) {
                        self.apart(rule, arm, other);
                    }
                }
            }
            Gram::Opt(inner) => {
                self.part(rule, inner, follow);
                self.chosen(rule, inner);
                self.taken(rule, part, inner.start.first, follow);
            }
            Gram::Rep(inner) => {
                self.part(rule, inner, follow.union(inner.start.first));
                self.chosen(rule, inner);
                self.taken(rule, part, inner.start.first, follow);
            }
            Gram::List { item, sep, end } => {
                let sep = TokenSet::of(*sep);
                self.part(rule, item, follow.union(sep));
                self.chosen(rule, item);
                self.taken(rule, part, sep, follow);
                let mut after = item.start.first;
                if let Some(end) = end {
                    self.part(rule, end, follow);
                    self.chosen(rule, end);
                    after = after.union(end.start.first);
                    self.apart(rule, item, end);
                }
                for sep in sep.classes() {
                    self.beside(rule, sep, after);
                }
            }
            Gram::Rule(GrammarRule(named)) => {
                if let Some(known) = self.follow.get_mut(*named) {
                    *known = known.union(follow);
                }
            }
            Gram::Block { head, under } => {
                self.ends(rule, follow);
                self.part(rule, head, TokenSet::EMPTY);
                self.part(rule, under, TokenSet::EMPTY);
            }
            Gram::Fork {
                head,
                tail,
                case,
                rest,
            } => {
                self.ends(rule, follow);
                self.part(rule, head, tail.start.first);
                self.part(rule, tail, TokenSet::EMPTY);
                self.part(rule, case, TokenSet::EMPTY);
                self.part(rule, rest, TokenSet::EMPTY);
                // The case lines end at the first line of the rest.
                self.apart(rule, case, rest);
            }
        }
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
        GrammarText {
            grammar: self.grammar,
            part,
            inner,
        }
    }
}

impl<E: Entry> fmt::Display for GrammarText<'_, E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.part.gram {
            Gram::Tok(class) => write!(f, "{class}"),
            Gram::Seq(a, b) => write!(f, "{} {}", self.part(a, true), self.part(b, true)),
            Gram::Choice(arms) => {
                let many = self.inner && arms.len() > 1;
                let (open, close) = if many { ("(", ")") } else { ("", "") };
                f.write_str(open)?;
                for (at, arm) in arms.iter().enumerate() {
                    let bar = if at == 0 { "" } else { " | " };
                    write!(f, "{bar}{}", self.part(arm, arms.len() == 1 && self.inner))?;
                }
                f.write_str(close)
            }
            Gram::Opt(part) => write!(f, "[{}]", self.part(part, false)),
            Gram::Rep(part) => write!(f, "{{{}}}", self.part(part, false)),
            Gram::List { item, sep, end } => {
                let item = self.part(item, true);
                match end {
                    Some(end) => {
                        let end = self.part(end, false);
                        write!(f, "{{{item} {sep}}} ({item} | {end})")
                    }
                    None => write!(f, "{item} {{{sep} {item}}}"),
                }
            }
            Gram::Rule(GrammarRule(named)) => f.write_str(self.grammar.name(*named)),
            // `NL` ends the line, and what follows it stands under the line.
            Gram::Block { head, under } => write!(
                f,
                "{} NL {{{}}}",
                self.part(head, true),
                self.part(under, false)
            ),
            Gram::Fork {
                head,
                tail,
                case,
                rest,
            } => {
                let case = self.part(case, true);
                write!(
                    f,
                    "{} ({} | NL {case} {{{case}}}) NL {{{}}}",
                    self.part(head, true),
                    self.part(tail, false),
                    self.part(rest, false)
                )
            }
        }
    }
}
