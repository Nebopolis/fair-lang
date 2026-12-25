//! The design's `meta/ids.tsv`: one row per node, its key, kind, folder, parent,
//! name and a fingerprint, each cell read as its column says. fmt mints a
//! row for a node with none, and follows a move, a hand rename and an edit
//! to the old row as [`follow`] says. A node whose old row is not certain
//! gets a new row or a finding, never a guess. The old tree and the new one
//! follow one table the same way.

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::fmt;
use std::num::NonZeroU32;

use fair_base::{
    Cited, DeclaredCode, DesignPath, FolderPath, KeyMint, Name, NodeKey, NodePath, OwnCrate,
    OwnWords as _, Render, SavedText, ShortHash, TypedText, Visit, WordsOf, closest, distance,
    facts,
};
use fair_names::codes::NamesCode;
use fair_syntax::{ParseCode, PartKind, pieces};

use crate::files::Seed;
use crate::follow::{Followed, FollowedAbout};
use crate::keys::{KeyedRef, OutlinedNode};

/// The metadata of one row of the ids table: its kind, folder, parent, name,
/// and fingerprint. Shared by [`IdsRow`] and [`Doubted`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RowMeta {
    /// Its kind.
    pub(crate) kind: PartKind,
    /// The folder of the file it is written in.
    pub(crate) folder: FolderPath,
    /// The key of the node it stands under, none for a top-level node.
    pub(crate) parent: Option<NodeKey>,
    /// Its own name, none for an unnamed node.
    pub(crate) name: Option<Name>,
    /// The short hash of its own lines.
    pub(crate) fingerprint: ShortHash,
}

/// One row of the table, read typed at its edge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IdsRow {
    /// The node's key.
    pub(crate) id: NodeKey,
    /// Its kind, folder, parent, name and fingerprint.
    pub(crate) meta: RowMeta,
}

/// What a node stands under as the follow pairs nodes with rows: the node
/// above it, or for a top-level node its folder.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Parent {
    /// The node of this key.
    Node(NodeKey),
    /// This folder.
    Folder(FolderPath),
}

impl IdsRow {
    /// What its node stands under.
    fn under(&self) -> Parent {
        todo!()
    }
}

/// The exact-match first-line version header of the design's `meta/ids.tsv`.
const HEADER: &str = "# fair-ids 1";

/// Why a line of the table does not read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum RowFault {
    /// Line 1 does not declare the exact required version header (`# fair-ids 1`).
    Version,
    /// It has not the table's number of cells.
    Cells,
    /// Its key cell is no key.
    Key,
    /// Its kind cell is no kind.
    Kind,
    /// Its folder cell is no design folder.
    Folder,
    /// Its parent cell is neither empty nor a key.
    Parent,
    /// Its name cell is neither empty nor a name.
    Name,
    /// Its fingerprint cell is no short hash.
    Fingerprint,
}

// Why a line of the table does not read.
fair_base::error!(RowFault: fair_base::Cited {
    RowFault::Version => ["line 1 must be `# fair-ids 1` (exact version match required)"],
    RowFault::Cells => ["a row has six cells: id, kind, folder, parent, name and fingerprint"],
    RowFault::Key => ["its id is no eight characters of lower-case Crockford base32"],
    RowFault::Kind => ["its kind is no node kind"],
    RowFault::Folder => ["its folder is no design folder: names parted by `/`, empty for the top"],
    RowFault::Parent => ["its parent is neither empty nor an id"],
    RowFault::Name => ["its name is neither empty nor a name"],
    RowFault::Fingerprint => ["its fingerprint is no eight lower-case hex digits"],
});

/// Reads the table: its rows, each line that does not read, and whether line 1 failed the exact version header check.
pub(crate) fn read(text: &str) -> (Vec<IdsRow>, Vec<Followed>, bool) {
    todo!()
}

/// The row a line of the table spells.
fn row(line: &str) -> Result<IdsRow, RowFault> {
    todo!()
}

/// The table's text, rows in id order.
pub(crate) fn write(rows: &[IdsRow]) -> String {
    todo!()
}

/// `written`, rows written over the table `over`, as they reach the table
/// `onto`: `onto`'s rows with each row `written` adds or changes since
/// `over` written over the row of its key, and each key it removes since
/// `over` taken away. The one rule a table written over one design's table
/// reaches another's by, so a key either side minted stays.
pub(crate) fn onto(over: &[IdsRow], written: &[IdsRow], onto: &[IdsRow]) -> Vec<IdsRow> {
    todo!()
}

/// What following the ids table finds states of itself, each case once:
/// its code, whose severity the table of codes states, what within its
/// place it is about, and its sentence.
#[facts(payload_of = FollowEvent)]
#[facts(payload_of = crate::follow::Followed)]
pub trait FollowedFacts {
    /// Its code: one of the `names` kind, or `parse.table` for a line that
    /// does not read.
    fn code(&self) -> &'static DeclaredCode;

    /// What within its place it is about.
    fn about(&self) -> FollowedAbout;

    /// Its sentence, for people, with typed citations.
    fn sentence(&self) -> WordsOf<Cited, OwnCrate>;
}

/// What following found about one node.
#[derive(Debug, Clone, PartialEq, Eq, Visit)]
#[visit(facts = FollowedFacts)]
pub(crate) enum FollowEvent {
    /// A hand rename, followed to the row of its old name.
    Renamed(Renamed),
    /// No row, so fmt mints one.
    New(NoRow),
    /// Several rows could be its own.
    Ambiguous(Ambiguous),
    /// Unnamed nodes no pairing with rows is certain for.
    Unpaired(Unpaired),
}

/// A hand rename, followed to the row of its old name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Renamed {
    /// The old name.
    pub(crate) from: Name,
}

/// A node with no row, so fmt mints one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NoRow;

/// A node that several rows could be the row of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ambiguous {
    /// The keys of those rows.
    pub(crate) candidates: Vec<NodeKey>,
}

/// Unnamed nodes of one kind under one parent with no row, beside rows of
/// that kind that name none of them, so no pairing is certain.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Unpaired {
    /// Their kind.
    pub(crate) kind: PartKind,
    /// How many nodes.
    pub(crate) nodes: usize,
    /// The keys of the rows.
    pub(crate) rows: Vec<NodeKey>,
}

/// What following found about the node `at`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NodeFollowed {
    /// The node.
    pub(crate) at: KeyedRef,
    /// What was found.
    pub(crate) event: FollowEvent,
}

/// An id on more than one row of the table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct SharedId(pub(crate) NodeKey);

/// A row whose node is gone, which fmt drops.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StaleRow(pub(crate) IdsRow);

/// A line of the table that does not read, by its number, with why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct UnreadRow {
    /// The line.
    pub(crate) line: NonZeroU32,
    /// Why it does not read.
    pub(crate) why: RowFault,
}

fair_base::words!(Renamed: Cited {
    Renamed { from } => [
        "renamed from ", cite(&NodePath::under([], from.clone())), " by hand, and fmt moves its row",
    ],
});

fair_base::words!(NoRow: Cited {
    NoRow => ["the node has no row in the ids table: run fmt on the design to mint it one"],
});

fair_base::words!(Ambiguous: Cited {
    Ambiguous { candidates } => [
        "the node could own any of the rows ",
        each(candidates, ", ", |key| [cite(key)]),
        ", so it keeps none until fmt follows it",
    ],
});

fair_base::words!(Unpaired: Cited {
    Unpaired { kind, nodes, rows } => [
        text(nodes), " unnamed ", text(kind.name()), " nodes have no row beside the rows ",
        each(rows, ", ", |key| [cite(key)]),
        ", so no pairing is certain",
    ],
});

fair_base::words!(SharedId: Cited {
    SharedId(key) => ["the key ", cite(key), " is on more than one row of the ids table"],
});

fair_base::words!(StaleRow: Cited {
    StaleRow(IdsRow { id, meta: RowMeta { kind, name: Some(name), .. } }) => [
        "the row ", cite(id), " of the ", text(kind.name()), " ",
        cite(&NodePath::under([], name.clone())), " names no node, and fmt drops it",
    ],
    StaleRow(IdsRow { id, meta: RowMeta { kind, name: None, .. } }) => [
        "the row ", cite(id), " of the ", text(kind.name()), " names no node, and fmt drops it",
    ],
});

impl TypedText for UnreadRow {
    type Ref = Cited;

    fn render<T: Render<Cited> + ?Sized>(&self, to: &mut T) -> fmt::Result {
        todo!()
    }
}

impl FollowedFacts for Renamed {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }

    fn about(&self) -> FollowedAbout {
        todo!()
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        todo!()
    }
}

impl FollowedFacts for NoRow {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }

    fn about(&self) -> FollowedAbout {
        todo!()
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        todo!()
    }
}

impl FollowedFacts for Ambiguous {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }

    fn about(&self) -> FollowedAbout {
        todo!()
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        todo!()
    }
}

impl FollowedFacts for Unpaired {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }

    fn about(&self) -> FollowedAbout {
        todo!()
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        todo!()
    }
}

/// A node's finding is what was found about it.
impl FollowedFacts for NodeFollowed {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }

    fn about(&self) -> FollowedAbout {
        todo!()
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        todo!()
    }
}

impl FollowedFacts for SharedId {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }

    fn about(&self) -> FollowedAbout {
        todo!()
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        todo!()
    }
}

impl FollowedFacts for StaleRow {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }

    fn about(&self) -> FollowedAbout {
        todo!()
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        todo!()
    }
}

impl FollowedFacts for UnreadRow {
    fn code(&self) -> &'static DeclaredCode {
        todo!()
    }

    fn about(&self) -> FollowedAbout {
        todo!()
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        todo!()
    }
}

/// A node whose `ids.tsv` row is in doubt after following, with the
/// fields needed to write a row for it once settled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Doubted {
    /// The node.
    pub(crate) at: KeyedRef,
    /// Its file.
    pub(crate) file: DesignPath,
    /// Its first line, from 1.
    pub(crate) line: NonZeroU32,
    /// Its row metadata.
    pub(crate) meta: RowMeta,
}

impl Doubted {
    /// Builds an [`IdsRow`] for this doubted node with key `id`.
    pub(crate) fn to_row(&self, id: NodeKey) -> IdsRow {
        todo!()
    }
}

/// The table after following, and what it found.
pub(crate) struct Follow<'n> {
    pub rows: Vec<IdsRow>,
    /// Each node that has a row, with its key.
    pub nodes: Vec<(OutlinedNode<'n>, NodeKey)>,
    /// Each node whose row is in doubt.
    pub doubted: Vec<Doubted>,
    /// What was found of each node.
    pub noted: Vec<(OutlinedNode<'n>, FollowEvent)>,
    /// Each key on more than one row.
    pub shared: Vec<NodeKey>,
    /// Rows that name no node.
    pub stale: Vec<IdsRow>,
}

/// The design as it last stood, each node by the key of its row.
#[derive(Default)]
struct Stood {
    /// Each unnamed node: its place among its parent's unnamed nodes of its
    /// kind, from 1, and its own text.
    unnamed: BTreeMap<NodeKey, (u32, String)>,
    /// Each named node: its name, and its own text as [`plain`] reads it.
    named: BTreeMap<NodeKey, (Name, Vec<String>)>,
}

/// The pieces of `text`, a node's own lines, without what a rename alone
/// changes in how fmt writes them: the quotes of a name, and the parentheses,
/// which stand around a row only where it breaks.
fn plain(text: &str) -> Vec<String> {
    todo!()
}

/// Where one node stands in following.
#[derive(Debug, Clone)]
enum Fate {
    /// No row yet.
    Left,
    /// Several rows could be its own.
    Doubt,
    /// It takes the row at this index.
    Row(usize),
    /// It gets a new row, with no key when nothing mints.
    New(Option<NodeKey>),
}

impl Fate {
    /// The node's key: its row's, its new one, or none while it has none.
    fn id(&self, rows: &[IdsRow]) -> Option<NodeKey> {
        todo!()
    }
}

/// A node's kind, name and fingerprint.
struct Info<'n> {
    kind: PartKind,
    name: Option<&'n Name>,
    fingerprint: ShortHash,
}

/// One parent's nodes.
struct Level<'n> {
    /// The folder its nodes are written in.
    folder: FolderPath,
    parent: Parent,
    /// The folder's index and each node's index down to this level, so the
    /// order of keys is the order of the tree.
    key: Vec<usize>,
    nodes: Vec<OutlinedNode<'n>>,
    info: Vec<Info<'n>>,
    fate: Vec<Fate>,
}

/// A level to open: its folder, its parent, its key and its nodes.
type Pending<'n> = (FolderPath, Parent, Vec<usize>, Vec<OutlinedNode<'n>>);

/// A node, by its level and its index in it.
type At = (usize, usize);

struct Ctx<'r, 'n> {
    rows: &'r [IdsRow],
    by_parent: BTreeMap<Parent, Vec<usize>>,
    by_id: BTreeMap<NodeKey, usize>,
    used: Vec<bool>,
    /// The rows no node takes, since they were in doubt and nothing names their keys.
    let_go: BTreeSet<usize>,
    /// The keys something outside the design names, where they are known.
    named: Option<&'r BTreeSet<NodeKey>>,
    unused_rows: usize,
    unused_by_name: BTreeMap<(PartKind, &'r Name), usize>,
    levels: Vec<Level<'n>>,
    /// Every node currently at [`Fate::Left`], keyed by its tree path so the first entry is the first left node in tree order.
    left: BTreeMap<Vec<usize>, At>,
    pending: Vec<Pending<'n>>,
    noted: Vec<(OutlinedNode<'n>, FollowEvent)>,
    mint: Option<KeyMint>,
    stood: Option<&'r Stood>,
}

/// Follows every node of every folder to its row, and mints rows for the
/// rest when `seed` is given. `folders` holds each folder and its top-level
/// nodes.
///
/// A node takes, in this order: the row under its parent with its name and its
/// fingerprint, or of its name alone where no other node there has that; under
/// its parent, a row of its fingerprint, so a hand rename keeps it; a row of
/// its name, kind and fingerprint under another parent, so a move keeps it;
/// under its parent, a row of most of its name; unnamed, a row left under its
/// parent as [`unnamed`] pairs them; the one row of its name and kind in its
/// folder when no other node without a row has them. A row two nodes could take
/// goes to neither, wherever in the design they stand: each is in doubt.
///
/// Where `named` gives the keys that something outside the design names, rows
/// that several nodes could take and that it names none of go, and each of
/// those nodes is new: no one knows it by its old key.
pub(crate) fn follow<'n>(
    rows: &[IdsRow],
    folders: &[(FolderPath, Vec<OutlinedNode<'n>>)],
    seed: Option<Seed>,
    named: Option<&BTreeSet<NodeKey>>,
) -> Follow<'n> {
    todo!()
}

/// [`follow`], with `before`, the folders of the design as it last stood, to
/// pair edited unnamed nodes with their rows by position, and named ones by
/// their text with each renamed node's name set aside, as [`respelled`] does.
pub(crate) fn follow_since<'n>(
    rows: &[IdsRow],
    folders: &[(FolderPath, Vec<OutlinedNode<'n>>)],
    before: &[(FolderPath, Vec<OutlinedNode<'_>>)],
    seed: Option<Seed>,
    named: Option<&BTreeSet<NodeKey>>,
) -> Follow<'n> {
    todo!()
}

fn run<'r, 'n>(
    rows: &'r [IdsRow],
    folders: &[(FolderPath, Vec<OutlinedNode<'n>>)],
    seed: Option<Seed>,
    (stood, named): (Option<&'r Stood>, Option<&'r BTreeSet<NodeKey>>),
) -> Ctx<'r, 'n> {
    todo!()
}

fn followed<'n>(rows: &[IdsRow], ctx: Ctx<'_, 'n>) -> Follow<'n> {
    todo!()
}

/// What a row holds of its node's own: its kind, its name and its fingerprint.
type Text<'n> = (PartKind, Option<&'n Name>, ShortHash);

/// Pairs the nodes `info` of a level with the rows `free` under its parent, each
/// by its index: a node with the row of its text, those of one text in order,
/// since nothing tells them apart, then the one node left of a name with the
/// one row left of it, since it was edited.
fn in_place(rows: &[IdsRow], free: &[usize], info: &[Info<'_>]) -> Vec<(usize, usize)> {
    todo!()
}

/// Opens each pending level, and settles each of its nodes that has its row
/// [`in_place`].
fn open(ctx: &mut Ctx<'_, '_>) {
    todo!()
}

/// The rows under `parent` no node has taken.
fn free(ctx: &Ctx<'_, '_>, parent: &Parent) -> Vec<usize> {
    todo!()
}

/// Takes the row at `j` out of those left.
fn spend(ctx: &mut Ctx<'_, '_>, j: usize) {
    todo!()
}

/// Whether something may know the row at `j`, or one left below it, by its key.
fn is_named(ctx: &Ctx<'_, '_>, j: usize) -> bool {
    todo!()
}

/// Lets the rows `of` go where nothing knows any of them by its key, and says
/// whether it did.
fn let_go(ctx: &mut Ctx<'_, '_>, of: &[usize]) -> bool {
    todo!()
}

/// Gives a node its fate, and queues the level of its children once it has a key.
fn settle(ctx: &mut Ctx<'_, '_>, (l, n): At, fate: Fate) {
    todo!()
}

/// A named node left takes a named row under its parent: a hand rename keeps
/// the fingerprint, or failing that most of the name. A row two nodes could
/// take goes to neither.
fn renamed(ctx: &mut Ctx<'_, '_>, by_fingerprint: bool) -> bool {
    todo!()
}

/// Gives each node of `picks` the row it is beside where that is one row no
/// other node is beside, and leaves it in doubt otherwise, unless nothing knows
/// those rows by their keys: then they go, and the node is left.
fn take(ctx: &mut Ctx<'_, '_>, picks: &[(At, Vec<usize>)]) {
    todo!()
}

/// Leaves the node at `at` in doubt over the rows `near`, unless nothing knows
/// those rows by their keys: then they go, and the node is left.
fn doubt(ctx: &mut Ctx<'_, '_>, at: At, near: &[usize]) {
    todo!()
}

/// The names of the design as it last stood beside its names now, as far as the
/// nodes are followed.
struct Names<'c> {
    /// What each node followed to another name was called, with its name now;
    /// none where two nodes of one name were.
    now: BTreeMap<&'c str, Option<&'c str>>,
    /// Each name a node had, and each a node has.
    had: BTreeSet<&'c str>,
    has: BTreeSet<&'c str>,
}

impl<'c> Names<'c> {
    fn of(ctx: &'c Ctx<'_, '_>, stood: &'c Stood) -> Names<'c> {
        todo!()
    }

    /// Where `new`, the text of the node now called `name`, is `was`, a node's
    /// name and text, but for names that changed: each name no node has any
    /// more beside the one, which no node had, that stands in its place
    /// throughout.
    fn read_as<'t>(
        &self,
        was: &'t (Name, Vec<String>),
        name: &str,
        new: &'t [String],
    ) -> Option<BTreeMap<&'t str, &'t str>> {
        todo!()
    }
}

/// A named node left takes the named row under its parent whose node, in the
/// design as it last stood, had its text but for names a rename changed: its
/// own, and those of the nodes already followed to a row of another name.
/// Without `settled`, a name no node has any more may stand for one that no
/// node had, so nodes renamed together that read each other are followed,
/// where one row alone reads so and for one node alone.
fn respelled(ctx: &mut Ctx<'_, '_>, settled: bool) -> bool {
    todo!()
}

/// Keeps of `picks` each node beside one row that no other node is beside.
fn only_sure(picks: &mut Vec<(At, Vec<usize>)>) {
    todo!()
}

/// A named node left, renamed and written anew at once, takes the row under
/// its parent of the node whose name its readers had where they have its own:
/// a followed node reads as it did but for names that changed, and each that
/// names either names the one where it named the other.
fn read_in_place(ctx: &mut Ctx<'_, '_>) -> bool {
    todo!()
}

/// The unnamed nodes of a kind left under a parent take the rows of that
/// kind left there. With the design as it last stood, the nodes between two
/// settled neighbours take the rows that stood between those neighbours, in
/// order, when they are as many and no two pair as well swapped. Without
/// it, the one node left takes the one row left. Any other mix is in doubt,
/// unless nothing knows its rows by their keys: then they go.
fn unnamed(ctx: &mut Ctx<'_, '_>) -> bool {
    todo!()
}

/// The unnamed nodes of `kind` left under level `l` between each two settled
/// neighbours, with those of `rs` that stood between the neighbours' rows,
/// in order. None without the design as it last stood, when a row is not in
/// it, or when the neighbours stand in another order.
fn spans(
    ctx: &Ctx<'_, '_>,
    l: usize,
    kind: PartKind,
    rs: &[usize],
) -> Option<Vec<(Vec<usize>, Vec<usize>)>> {
    todo!()
}

/// Whether no two of `ns` are as near the other's row of `rs` as their own,
/// by words changed, so pairing them in order is no guess.
fn sure(ctx: &Ctx<'_, '_>, l: usize, ns: &[usize], rs: &[usize]) -> bool {
    todo!()
}

/// The free rows by the text each holds, but unnamed ones under a node, whose
/// text, such as `| else → stay`, many nodes share.
fn free_texts<'r>(ctx: &Ctx<'r, '_>) -> BTreeMap<Text<'r>, Vec<usize>> {
    todo!()
}

/// The text of the node at `at`, but of an unnamed one under a node, as
/// [`free_texts`] leaves those out.
fn text_of<'n>(ctx: &Ctx<'_, 'n>, (l, n): At) -> Option<Text<'n>> {
    todo!()
}

/// The nodes of the whole design that have no row, a new one or one in doubt
/// among them, and those under a node with no key, whose level is not open:
/// how many could take a free row, by its text and by its name.
#[derive(Default)]
struct Takers<'n> {
    texts: BTreeMap<Text<'n>, usize>,
    names: BTreeMap<(PartKind, &'n Name), usize>,
}

impl<'n> Takers<'n> {
    fn of(ctx: &Ctx<'_, 'n>) -> Takers<'n> {
        todo!()
    }

    fn count(&mut self, text: Text<'n>) {
        todo!()
    }
}

/// A node left takes a row that stood under another parent, where the design
/// holds one such row and one such node without a row: the row of its text, or,
/// moved within its folder and edited, the row of its name and kind there. A row
/// waits while one above it can be taken, since the node that takes that one may
/// hold the row's own node. With `settled`, a node takes only the row of its
/// text whose parent's row is taken.
fn moved(ctx: &mut Ctx<'_, '_>, settled: bool) -> bool {
    todo!()
}

/// Leaves in doubt each node left that has the text of a free row, since
/// another node could take that row, or it another such row, unless nothing
/// knows those rows by their keys: then they go. It comes before [`new`], which
/// would leave one taker alone.
fn contested(ctx: &mut Ctx<'_, '_>) -> bool {
    todo!()
}

/// Mints new rows in tree order until no left node remains or a newly minted
/// node or its children have the name of an unused row.
fn new(ctx: &mut Ctx<'_, '_>) -> bool {
    todo!()
}

fn note(ctx: &mut Ctx<'_, '_>, (l, n): At, event: FollowEvent) {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn leading_blank_line_before_header_fails_version_check_on_line_one() {
        todo!()
    }
}
