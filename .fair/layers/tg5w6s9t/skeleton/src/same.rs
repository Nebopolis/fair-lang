//! Which nodes a change of a design leaves saying what they said.
//!
//! A changed node says the same where its old text, with each name written as
//! its node is named now, is its new text. Where only its expressions differ,
//! its old text is put beside the new under a fresh name in a design of the
//! two, and the check is asked whether they are equal for every input.
//! Whatever it does not show is left to a person.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt::{self, Write as _};
use std::num::NonZeroU64;
use std::ops::Range;

use fair_base::{DesignPath, FolderPath, Name, NodeKey, TextFile};
use fair_edit::{NodePart, OutlineAt, Part};
use fair_form::Format as _;
use fair_lang_base::{FileId, Span};
use fair_syntax::{NodeRef, PartKind, Says, SaysBy, pieces};

use crate::error::Compares;
use crate::uses::Use;
use crate::{Design, DesignText, Error, NodeName, ProverLimits, RowOutcome};

/// What a change leaves of what a changed node said.
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Sameness {
    /// Its text is as it was, but for the names of the nodes it names.
    Respelled,
    /// The check shows that it says the same for every input.
    Shown,
    /// Only the new design holds it.
    New,
    /// Only the old design holds it.
    Gone,
    /// It may say something else, for this reason.
    Look(String),
}

impl Sameness {
    /// Whether the node says what it said.
    #[must_use]
    pub const fn is_same(&self) -> bool {
        todo!()
    }
}

/// A node a change reached, with what the change leaves of what it said.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct SameNode {
    /// Its key.
    pub key: NodeKey,
    /// Its name, in the design that holds it, the new one first.
    pub name: NodeName,
    /// What the change leaves of what it said.
    pub is: Sameness,
    /// Whether it is new or gone and says nothing but through the nodes that
    /// read it: a private function or const with a body and no `via` attribute,
    /// or a case line of one. The design says no more for a new one and no less
    /// for a gone one, where each node that stands says what it said.
    pub is_helper: bool,
}

impl fmt::Display for SameNode {
    /// `same NODE: how`, `new NODE`, `gone NODE`, or `look NODE: why`, with a
    /// helper that is new or gone said to be one.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl Design {
    /// What the change from `before` to this design leaves of what each node
    /// said whose own lines changed, or a name in them stands for something
    /// else, or that only one of the two holds. A node
    /// with no row in this design's ids table is followed from `before` as
    /// [`Design::fmt`] follows it.
    ///
    /// # Errors
    /// `before` holds a node its ids table has no row of, a node of either has
    /// its row in doubt, a file does not read, or std lacks a declaration the checks read.
    pub fn sameness(&self, before: &Design) -> Result<Vec<SameNode>, Error> {
        todo!()
    }

    fn sameness_of_keyed(&self, before: &Design) -> Result<Vec<SameNode>, Error> {
        todo!()
    }

    /// What the check says of each claim of `asked`, asked beside this
    /// design's own files.
    fn answers(&self, asked: Vec<Asked>) -> Result<Vec<(Vec<NodeKey>, Sameness)>, Error> {
        todo!()
    }
}

/// The most work the check spends on each goal of a claim. A rewrite that says
/// the same shows early or not at all, and an edit waits for the answer.
const WORK_A_CLAIM: NonZeroU64 = match NonZeroU64::new(ProverLimits::DEFAULT_WORK_BUDGET / 10) {
    Some(work) => work,
    None => NonZeroU64::MIN,
};

/// One claim to ask of the check, and the changed nodes it answers for.
struct Asked {
    claim: Stated,
    keys: Vec<NodeKey>,
}

/// The file that states a claim.
struct Stated {
    nth: usize,
    path: DesignPath,
    text: String,
    /// Each part of the text that is of the old design, with what its names
    /// stood for there that the new design holds too.
    old: Vec<(Range<usize>, Vec<Stands>)>,
}

impl Stated {
    /// Whether each name of the old design stands in `beside`, which holds this
    /// file, for what it stood for.
    fn reads_as_before(&self, beside: &Design, points: &Points) -> bool {
        todo!()
    }

    /// The words `why` of a break of the claim, in the names of the node.
    fn differs(&self, why: &str) -> String {
        todo!()
    }
}

enum Compared {
    Is(Sameness),
    Asks(Stated),
}

/// Names to spell otherwise in a text, by where each starts, with where it ends.
type Respelled = BTreeMap<u32, (u32, String)>;

/// What a name written in a design stands for.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
enum Stands {
    /// This node, or a member of this type.
    Node(NodeKey),
    /// This declaration of std.
    Std(NodeRef),
    /// A name a function, op or rule has for what is taken or given.
    Taken(Option<NodeKey>),
}

/// Where each name of a design ends and what it stands for, by where it starts.
struct Points(BTreeMap<(FileId, u32), (u32, Stands)>);

impl Stands {
    /// What `one`, a name `design` writes, stands for.
    fn of(design: &Design, one: &Use) -> Stands {
        todo!()
    }
}

impl Points {
    fn of(design: &Design) -> Points {
        todo!()
    }

    /// What the names over `span` stand for, in order.
    fn over(&self, span: Span) -> impl Iterator<Item = Stands> + '_ {
        todo!()
    }

    /// Each name over `span` that stands for the node `key`, as `own` spells it.
    fn respelled(&self, span: Span, own: Option<&(NodeKey, String)>) -> Respelled {
        todo!()
    }

    /// What the names over `span` stand for, but for what is taken or given, in
    /// one order wherever they are written.
    fn declared(&self, span: Span) -> Vec<Stands> {
        todo!()
    }
}

/// Why the old and the new of a node are not put to the check.
type Unasked = String;

/// The nodes both designs hold with a name in their own lines that stands for
/// something else in the one than in the other, though it may be written alike:
/// a `use` line brings it from another folder now, or another node took it. A
/// node whose names are other ones or more is among them too.
pub(crate) fn read_anew(before: &Design, after: &Design) -> BTreeSet<NodeKey> {
    todo!()
}

/// The nodes whose own lines differ between the two or are [`read_anew`], or
/// that only one holds.
pub(crate) fn changed_keys(before: &Design, after: &Design) -> BTreeSet<NodeKey> {
    todo!()
}

/// The node whose sameness answers for `key`: the function or op a case line
/// stands under, else itself.
fn owner_of(before: &Design, after: &Design, key: NodeKey) -> NodeKey {
    todo!()
}

impl Design {
    /// Whether `key` is a private function or const with a body and no `via`
    /// attribute, which says nothing but through the nodes that read it.
    fn is_helper(&self, key: NodeKey) -> bool {
        todo!()
    }

    pub(crate) fn node_part(&self, key: NodeKey) -> Option<&NodePart> {
        todo!()
    }

    fn says(&self, key: NodeKey) -> Option<Says> {
        todo!()
    }

    fn name_of(&self, key: NodeKey) -> Option<Name> {
        todo!()
    }

    /// The case lines right under `key`, in order.
    fn cases_of(&self, key: NodeKey) -> Vec<OutlineAt<'_>> {
        todo!()
    }
}

/// What a name of the old design is written as beside the new one.
#[derive(Clone, PartialEq, Eq, Debug)]
enum Now {
    /// This name.
    Named(Name),
    /// The new design holds no such node.
    Gone(NodeKey),
}

/// The old design, read with each name as its node is named now.
struct Old<'d> {
    before: &'d Design,
    after: &'d Design,
    /// Each name the old design writes of a node that is named otherwise now
    /// or is gone, by where it starts, with where it ends.
    swaps: BTreeMap<(FileId, u32), (u32, Now)>,
    /// The bare names of nodes at the top of a folder, by where each starts.
    tops: BTreeMap<(FileId, u32), NodeKey>,
    was_at: Points,
    now_at: Points,
    /// What each member a node declares under another name now is named, by
    /// the node and the name it had.
    members: RefCell<BTreeMap<NodeKey, BTreeMap<Name, Name>>>,
}

impl<'d> Old<'d> {
    fn new(before: &'d Design, after: &'d Design) -> Old<'d> {
        todo!()
    }

    /// What `member` of the node `of` is named now, where the node declares as
    /// many members as it did and this one's name alone is gone: the new one at
    /// its place.
    fn member(&self, of: NodeKey, member: &Name) -> Option<Name> {
        todo!()
    }

    /// What the old `key` states, with each name it takes something by as it is now.
    fn said(&self, key: NodeKey) -> Option<Says> {
        todo!()
    }

    /// The old text over `span` with each name as it is now, a gone node's as
    /// `gone` names it and one of the node `own` names as it spells it.
    fn text(
        &self,
        span: Span,
        own: Option<&(NodeKey, String)>,
        gone: &mut dyn FnMut(NodeKey) -> Result<String, Unasked>,
    ) -> Result<String, Unasked> {
        todo!()
    }

    /// Whether `was`, spans of the old design, read as `now`, spans of the new
    /// one: the same text, however it is spaced or a name is quoted, with each
    /// name standing for the same node. Parentheses around a gap between two
    /// spans do not count.
    fn reads_alike(&self, was: &[Span], now: &[Span]) -> bool {
        todo!()
    }

    /// Whether `old` and `new`, each the own lines of a node under no other,
    /// are one text as the language prints them, which wraps a line by its
    /// length.
    fn prints_alike(&self, old: &str, new: &str) -> bool {
        todo!()
    }

    /// Whether the old and the new own lines of `key` read alike, with what
    /// `blank` states left out.
    fn own_lines_alike(&self, key: NodeKey, blank: Option<(&Says, &Says)>) -> bool {
        todo!()
    }

    /// What the change leaves of what `key` said, or the claim that asks it.
    fn compare(&self, key: NodeKey, nth: usize) -> Compared {
        todo!()
    }

    /// Whether the change renames what code goes by the name of: a node other
    /// folders or its own code read, or a member of a type. What a function
    /// takes, a rule, a section, and a function or const its own folder alone
    /// reads may be named anew.
    fn renames_what_code_names(&self, key: NodeKey, now: &NodePart) -> bool {
        todo!()
    }

    /// Whether the case lines under `key` read as they did.
    fn cases_alike(&self, key: NodeKey) -> bool {
        todo!()
    }

    /// The file that claims that `key` says what it said.
    fn claim(&self, key: NodeKey, now: &NodePart, nth: usize) -> Result<Stated, Unasked> {
        todo!()
    }

    /// The type of the `self` that `says` takes, an op of the node `above`.
    fn receiver(&self, says: &Says, above: Option<NodeKey>) -> Result<Option<String>, Unasked> {
        todo!()
    }

    fn new_text(&self, span: Span) -> Result<String, Unasked> {
        todo!()
    }

    /// Whether the contract of `key`, in either design, reads `key` through
    /// another node.
    fn reads_itself_through_another(&self, key: NodeKey) -> bool {
        todo!()
    }
}

/// The text of `design` over `span`, with `names` spelled as they say.
fn spelled(design: &Design, span: Span, names: &Respelled) -> Result<String, Unasked> {
    todo!()
}

/// `text`, which stands over `span`, from the byte `from` of its file to `to`.
fn slice(text: &str, span: Span, from: u32, to: u32) -> &str {
    todo!()
}

/// What stands between the parts of a node's text where some of it is left out.
const LEFT_OUT: &str = "\u{0}";

/// The pieces of `text` but the quotes around a name, with the parentheses
/// around what is left out dropped.
fn bare(text: &str) -> Vec<&str> {
    todo!()
}

/// `spans` with the names of the parameters and the expressions of `says`
/// left out.
fn without(spans: &[Span], says: Option<&Says>) -> Vec<Span> {
    todo!()
}

/// What the two truths of a claim are read over.
struct Takes<'t> {
    was: &'t Says,
    now: &'t Says,
    /// The name and type of what the function gives, where they read it.
    gives: Option<(&'static str, String)>,
    /// The type of the `self` an op is asked of.
    on: Option<&'t str>,
    /// They are what a rule says, and not a contract.
    is_rule: bool,
}

/// A file that states one claim beside the new design.
struct Claim<'o, 'd> {
    old: &'o Old<'d>,
    file: DesignPath,
    nth: usize,
    imports: BTreeMap<FolderPath, BTreeSet<Name>>,
    /// The function whose contract the claim is about, and the one with no
    /// contract that stands for it where the contract reads it.
    own: Option<(NodeKey, String)>,
    /// The functions and consts the change removed that the claim still
    /// reads, each with whether it is written.
    gone: BTreeSet<NodeKey>,
    owed: VecDeque<NodeKey>,
    lines: String,
    /// What the names of the old text read since the last old part stood for.
    stood: Vec<Stands>,
    old_parts: Vec<(Range<usize>, Vec<Stands>)>,
}

impl<'o, 'd> Claim<'o, 'd> {
    fn new(old: &'o Old<'d>, file: &DesignPath, nth: usize) -> Claim<'o, 'd> {
        todo!()
    }

    /// A name of the claim's own.
    fn named(&self, what: &str) -> String {
        todo!()
    }

    /// The old text over `span`, the nodes it names brought in.
    fn old_text(&mut self, span: Span) -> Result<String, Unasked> {
        todo!()
    }

    /// The type parameters `types` as a signature writes them.
    fn types(types: &[Name]) -> String {
        todo!()
    }

    fn listed(params: &[String]) -> String {
        todo!()
    }

    /// Writes the old `key` as a function, over the types the new one takes.
    fn old_function(
        &mut self,
        key: NodeKey,
        was: &Says,
        now: &Says,
        on: Option<&str>,
    ) -> Result<(), Unasked> {
        todo!()
    }

    /// Writes the old `key` as a function named `named`, by its value or its
    /// case lines.
    fn function(
        &mut self,
        key: NodeKey,
        was: &Says,
        named: &str,
        (params, gives): (&[String], Option<String>),
    ) -> Result<(), Unasked> {
        todo!()
    }

    /// Notes that the lines from the byte `from` are of the old design.
    fn old_part(&mut self, from: usize) {
        todo!()
    }

    /// Claims that the old function gives what the new one named `name` does.
    fn equals_function(
        &mut self,
        name: &Name,
        now: &Says,
        (on, above): (Option<&str>, Option<NodeKey>),
    ) -> Result<(), Unasked> {
        todo!()
    }

    /// Writes a function of no contract that stands for `key` where its own
    /// contract reads it, since the check takes the contract of the new one to hold.
    fn stand_for(&mut self, key: NodeKey, now: &Says, gives: &str) -> Result<(), Unasked> {
        todo!()
    }

    /// Claims that `says` holds for every value of `params`. Beside it stand
    /// the claim that it never holds, which shows only where the design
    /// contradicts itself, and that `alone` holds, which tells a rule that
    /// holds whatever it says.
    fn claims(&mut self, types: &[Name], params: &[String], says: &str, alone: Option<&str>) {
        todo!()
    }

    fn either_text(&mut self, span: Span, old: bool) -> Result<String, Unasked> {
        todo!()
    }

    /// The truth that `self` is a member of `set` that meets `refine`, for a
    /// `self` of the type `gives`.
    fn member_of(
        &mut self,
        set: Span,
        refine: Option<Span>,
        gives: &str,
        old: bool,
    ) -> Result<String, Unasked> {
        todo!()
    }

    /// Claims that the truths `old` and `new` are equal over what `takes` takes.
    fn equal_truths(&mut self, takes: &Takes<'_>, old: &str, new: &str) -> Result<(), Unasked> {
        todo!()
    }

    /// The file and its text, with each gone function it reads written too.
    fn written(mut self) -> Result<Stated, Unasked> {
        todo!()
    }

    fn gone_function(&mut self, key: NodeKey) -> Result<(), Unasked> {
        todo!()
    }
}
