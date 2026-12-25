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
        self.meta
            .parent
            .map_or_else(|| Parent::Folder(self.meta.folder.clone()), Parent::Node)
    }
}

/// The exact-match first-line version header of the design's `meta/ids.tsv`.
pub(crate) const HEADER: &str = "# fair-ids 1";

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
    let mut rows = Vec::new();
    let mut unread = Vec::new();
    let mut version_bad = false;
    for (line, read) in lines(text) {
        match read {
            Ok(row) => rows.push(row),
            Err(why) => {
                version_bad |= why == RowFault::Version;
                unread.push(Followed::unread(UnreadRow { line, why }));
            }
        }
    }
    (rows, unread, version_bad)
}

/// Each line below the table's header, as the row it spells or why it does not read; the first line alone where it is no such header.
pub(crate) fn lines(
    text: &str,
) -> impl Iterator<Item = (NonZeroU32, Result<IdsRow, RowFault>)> + '_ {
    let text = if text.trim().is_empty() { "" } else { text };
    let headed = text.lines().next() == Some(HEADER);
    (1..)
        .filter_map(NonZeroU32::new)
        .zip(text.lines())
        .skip(usize::from(headed))
        .take(if headed { usize::MAX } else { 1 })
        .filter(move |(_, line)| !headed || !line.trim().is_empty())
        .map(move |(at, line)| {
            (
                at,
                if headed {
                    row(line)
                } else {
                    Err(RowFault::Version)
                },
            )
        })
}

/// The row a line of the table spells.
fn row(line: &str) -> Result<IdsRow, RowFault> {
    let cells: Vec<&str> = line.split('\t').collect();
    let [id, kind, folder, parent, name, fingerprint] = cells[..] else {
        return Err(RowFault::Cells);
    };
    Ok(IdsRow {
        id: id.parse::<NodeKey>().ok().ok_or(RowFault::Key)?,
        meta: RowMeta {
            kind: kind.parse().map_err(|_| RowFault::Kind)?,
            folder: folder.parse::<FolderPath>().map_err(|_| RowFault::Folder)?,
            parent: match parent {
                "" => None,
                key => Some(key.parse::<NodeKey>().ok().ok_or(RowFault::Parent)?),
            },
            name: match name {
                "" => None,
                name => Some(name.parse::<Name>().ok().ok_or(RowFault::Name)?),
            },
            fingerprint: fingerprint
                .parse::<ShortHash>()
                .ok()
                .ok_or(RowFault::Fingerprint)?,
        },
    })
}

/// The table's text, rows in id order.
pub(crate) fn write(rows: &[IdsRow]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let mut sorted: Vec<&IdsRow> = rows.iter().collect();
    sorted.sort_by_key(|row| row.id);
    let mut out = SavedText::new();
    out.fixed(HEADER).fixed("\n");
    for row in sorted {
        add_row(&mut out, row.id, &row.meta);
    }
    fair_base::Word::word(&out).to_string()
}

/// Adds the line of one row to `out`.
pub(crate) fn add_row(out: &mut SavedText, id: NodeKey, row: &RowMeta) {
    (out.add(&id).fixed("\t").add(&row.kind).fixed("\t"))
        .add(&row.folder)
        .fixed("\t");
    if let Some(parent) = &row.parent {
        out.add(parent);
    }
    out.fixed("\t");
    if let Some(name) = &row.name {
        out.add(name);
    }
    out.fixed("\t").add(&row.fingerprint).fixed("\n");
}

/// `written`, rows written over the table `over`, as they reach the table
/// `onto`: `onto`'s rows with each row `written` adds or changes since
/// `over` written over the row of its key, and each key it removes since
/// `over` taken away. The one rule a table written over one design's table
/// reaches another's by, so a key either side minted stays.
pub(crate) fn onto(over: &[IdsRow], written: &[IdsRow], onto: &[IdsRow]) -> Vec<IdsRow> {
    let was: BTreeMap<NodeKey, &IdsRow> = over.iter().map(|row| (row.id, row)).collect();
    let kept: BTreeSet<NodeKey> = written.iter().map(|row| row.id).collect();
    let put: Vec<&IdsRow> = (written.iter())
        .filter(|row| was.get(&row.id) != Some(row))
        .collect();
    let gone: BTreeSet<NodeKey> = (was.keys().copied())
        .filter(|id| !kept.contains(id))
        .chain(put.iter().map(|row| row.id))
        .collect();
    (onto.iter())
        .filter(|row| !gone.contains(&row.id))
        .chain(put)
        .cloned()
        .collect()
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
        to.text("the row does not read: ")?;
        self.why.render(to)
    }
}

impl FollowedFacts for Renamed {
    fn code(&self) -> &'static DeclaredCode {
        NamesCode::Renamed.declared()
    }

    fn about(&self) -> FollowedAbout {
        FollowedAbout::Row
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        self.words()
    }
}

impl FollowedFacts for NoRow {
    fn code(&self) -> &'static DeclaredCode {
        NamesCode::NoRow.declared()
    }

    fn about(&self) -> FollowedAbout {
        FollowedAbout::Row
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        self.words()
    }
}

impl FollowedFacts for Ambiguous {
    fn code(&self) -> &'static DeclaredCode {
        NamesCode::RowAmbiguous.declared()
    }

    fn about(&self) -> FollowedAbout {
        FollowedAbout::Whole
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        self.words()
    }
}

impl FollowedFacts for Unpaired {
    fn code(&self) -> &'static DeclaredCode {
        NamesCode::RowAmbiguous.declared()
    }

    fn about(&self) -> FollowedAbout {
        FollowedAbout::Whole
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        self.words()
    }
}

/// A node's finding is what was found about it.
impl FollowedFacts for NodeFollowed {
    fn code(&self) -> &'static DeclaredCode {
        self.event.code()
    }

    fn about(&self) -> FollowedAbout {
        self.event.about()
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        self.event.sentence()
    }
}

impl FollowedFacts for SharedId {
    fn code(&self) -> &'static DeclaredCode {
        NamesCode::SharedId.declared()
    }

    fn about(&self) -> FollowedAbout {
        FollowedAbout::Node(self.0)
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        self.words()
    }
}

impl FollowedFacts for StaleRow {
    fn code(&self) -> &'static DeclaredCode {
        NamesCode::StaleRow.declared()
    }

    fn about(&self) -> FollowedAbout {
        FollowedAbout::Node(self.0.id)
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        self.words()
    }
}

impl FollowedFacts for UnreadRow {
    fn code(&self) -> &'static DeclaredCode {
        ParseCode::Table.declared()
    }

    fn about(&self) -> FollowedAbout {
        FollowedAbout::Whole
    }

    fn sentence(&self) -> WordsOf<Cited, OwnCrate> {
        fair_base::said!(self)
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
        IdsRow {
            id,
            meta: self.meta.clone(),
        }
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
    (pieces(text).filter(|piece| !matches!(*piece, "`" | "(" | ")")))
        .map(str::to_owned)
        .collect()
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
        match self {
            Fate::Row(i) => Some(rows[*i].id),
            Fate::New(id) => *id,
            Fate::Left | Fate::Doubt => None,
        }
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
    followed(rows, run(rows, folders, seed, (None, named)))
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
    let last = run(rows, before, None, (None, None));
    let mut stood = Stood::default();
    for level in &last.levels {
        let mut counts: BTreeMap<PartKind, u32> = BTreeMap::new();
        for (n, info) in level.info.iter().enumerate() {
            let own = |j: usize| (rows[j].id, level.nodes[n].own());
            let row = match level.fate[n] {
                Fate::Row(j) => Some(own(j)),
                Fate::Left | Fate::Doubt | Fate::New(_) => None,
            };
            if let Some(name) = info.name {
                if let Some((id, own)) = row {
                    stood.named.insert(id, (name.clone(), plain(&own)));
                }
                continue;
            }
            let place = counts.entry(info.kind).or_default();
            *place += 1;
            if let Some((id, own)) = row {
                stood.unnamed.insert(id, (*place, own));
            }
        }
    }
    followed(rows, run(rows, folders, seed, (Some(&stood), named)))
}

fn run<'r, 'n>(
    rows: &'r [IdsRow],
    folders: &[(FolderPath, Vec<OutlinedNode<'n>>)],
    seed: Option<Seed>,
    (stood, named): (Option<&'r Stood>, Option<&'r BTreeSet<NodeKey>>),
) -> Ctx<'r, 'n> {
    let mut by_parent: BTreeMap<Parent, Vec<usize>> = BTreeMap::new();
    let mut unused_by_name: BTreeMap<(PartKind, &'r Name), usize> = BTreeMap::new();
    for (i, r) in rows.iter().enumerate() {
        by_parent.entry(r.under()).or_default().push(i);
        if let Some(name) = r.meta.name.as_ref() {
            *unused_by_name.entry((r.meta.kind, name)).or_default() += 1;
        }
    }
    let top = |(i, (folder, nodes)): (usize, &(FolderPath, Vec<OutlinedNode<'n>>))| {
        let under = Parent::Folder(folder.clone());
        (folder.clone(), under, vec![i], nodes.clone())
    };
    let mut ctx = Ctx {
        rows,
        by_parent,
        by_id: (rows.iter().enumerate()).map(|(i, r)| (r.id, i)).collect(),
        used: vec![false; rows.len()],
        let_go: BTreeSet::new(),
        named,
        unused_rows: rows.len(),
        unused_by_name,
        levels: Vec::new(),
        left: BTreeMap::new(),
        pending: folders.iter().enumerate().map(top).collect(),
        noted: Vec::new(),
        mint: seed.map(|seed| seed.mint(rows.iter().map(|r| r.id).collect())),
        stood,
    };
    open(&mut ctx);
    let mut check_local = true;
    loop {
        let matched = if check_local {
            renamed(&mut ctx, true)
                || respelled(&mut ctx, true)
                || respelled(&mut ctx, false)
                || read_in_place(&mut ctx)
                || moved(&mut ctx, true)
                || renamed(&mut ctx, false)
                || unnamed(&mut ctx)
                || moved(&mut ctx, false)
        } else {
            moved(&mut ctx, false)
        };
        if matched {
            open(&mut ctx);
            check_local = true;
            continue;
        }
        if contested(&mut ctx) {
            continue;
        }
        if !new(&mut ctx) {
            break;
        }
        check_local = false;
    }
    ctx
}

fn followed<'n>(rows: &[IdsRow], ctx: Ctx<'_, 'n>) -> Follow<'n> {
    let (mut out, mut nodes, mut doubted) = (Vec::new(), Vec::new(), Vec::new());
    for level in &ctx.levels {
        for (n, placed) in level.nodes.iter().enumerate() {
            let fate = &level.fate[n];
            let info = &level.info[n];
            let parent = match level.parent {
                Parent::Node(key) => Some(key),
                Parent::Folder(_) => None,
            };
            let meta = RowMeta {
                kind: info.kind,
                folder: level.folder.clone(),
                parent,
                name: info.name.cloned(),
                fingerprint: info.fingerprint,
            };
            if matches!(fate, Fate::Doubt) {
                doubted.push(Doubted {
                    at: placed.at(),
                    file: placed.sheet().path.clone(),
                    line: placed.line().unwrap_or(NonZeroU32::MIN),
                    meta,
                });
                continue;
            }
            let Some(id) = fate.id(rows) else { continue };
            nodes.push((*placed, id));
            out.push(IdsRow { id, meta });
        }
    }
    let mut per_id: BTreeMap<NodeKey, usize> = BTreeMap::new();
    for r in rows {
        *per_id.entry(r.id).or_default() += 1;
    }
    let shared = (per_id.into_iter())
        .filter(|(_, n)| *n > 1)
        .map(|(id, _)| id)
        .collect();
    let mut stale: Vec<IdsRow> = (rows.iter().zip(&ctx.used))
        .filter(|(_, u)| !**u)
        .map(|(r, _)| r.clone())
        .collect();
    // While a node's row is in doubt, no row goes that a tie may name, so no tie loses its id.
    if !doubted.is_empty() {
        out.extend(stale.iter().cloned());
    }
    stale.extend(ctx.let_go.iter().map(|&j| rows[j].clone()));
    Follow {
        rows: out,
        nodes,
        doubted,
        noted: ctx.noted,
        shared,
        stale,
    }
}

/// What a row holds of its node's own: its kind, its name and its fingerprint.
type Text<'n> = (PartKind, Option<&'n Name>, ShortHash);

/// Pairs the nodes `info` of a level with the rows `free` under its parent, each
/// by its index: a node with the row of its text, those of one text in order,
/// since nothing tells them apart, then the one node left of a name with the
/// one row left of it, since it was edited.
fn in_place(rows: &[IdsRow], free: &[usize], info: &[Info<'_>]) -> Vec<(usize, usize)> {
    let mut by_text: BTreeMap<Text<'_>, VecDeque<usize>> = BTreeMap::new();
    for &j in free {
        let meta = &rows[j].meta;
        let text = (meta.kind, meta.name.as_ref(), meta.fingerprint);
        by_text.entry(text).or_default().push_back(j);
    }
    let mut picks = Vec::new();
    let mut edited: BTreeMap<(PartKind, &Name), Vec<usize>> = BTreeMap::new();
    for (n, i) in info.iter().enumerate() {
        let own = by_text.get_mut(&(i.kind, i.name, i.fingerprint));
        if let Some(j) = own.and_then(VecDeque::pop_front) {
            picks.push((n, j));
        } else if let Some(name) = i.name {
            edited.entry((i.kind, name)).or_default().push(n);
        }
    }
    let mut left: BTreeMap<(PartKind, &Name), Vec<usize>> = BTreeMap::new();
    for ((kind, name, _), of) in by_text {
        if let Some(name) = name {
            left.entry((kind, name)).or_default().extend(of);
        }
    }
    for (called, nodes) in edited {
        if let ([n], Some([j])) = (&nodes[..], left.get(&called).map(Vec::as_slice)) {
            picks.push((*n, *j));
        }
    }
    picks
}

/// Opens each pending level, and settles each of its nodes that has its row
/// [`in_place`].
fn open(ctx: &mut Ctx<'_, '_>) {
    while !ctx.pending.is_empty() {
        for (folder, parent, key, nodes) in std::mem::take(&mut ctx.pending) {
            let info: Vec<Info<'_>> = (nodes.iter())
                .map(|p| Info {
                    kind: p.kind(),
                    name: p.name(),
                    fingerprint: p.row_fingerprint(),
                })
                .collect();
            let l = ctx.levels.len();
            let mut picks = Vec::new();
            if ctx.unused_rows > 0 && ctx.by_parent.contains_key(&parent) {
                picks = in_place(ctx.rows, &free(ctx, &parent), &info);
            }
            let mut picked = vec![false; nodes.len()];
            for (n, _) in &picks {
                picked[*n] = true;
            }
            for (n, is_picked) in picked.into_iter().enumerate() {
                if !is_picked {
                    let mut path = Vec::with_capacity(key.len() + 1);
                    path.extend_from_slice(&key);
                    path.push(n);
                    ctx.left.insert(path, (l, n));
                }
            }
            ctx.levels.push(Level {
                folder,
                parent,
                key,
                fate: vec![Fate::Left; nodes.len()],
                nodes,
                info,
            });
            for (n, j) in picks {
                settle(ctx, (l, n), Fate::Row(j));
            }
        }
    }
}

/// The rows under `parent` no node has taken.
fn free(ctx: &Ctx<'_, '_>, parent: &Parent) -> Vec<usize> {
    (ctx.by_parent.get(parent).into_iter().flatten())
        .copied()
        .filter(|&j| !ctx.used[j])
        .collect()
}

/// Takes the row at `j` out of those left.
fn spend(ctx: &mut Ctx<'_, '_>, j: usize) {
    if std::mem::replace(&mut ctx.used[j], true) {
        return;
    }
    ctx.unused_rows -= 1;
    if let Some(name) = ctx.rows[j].meta.name.as_ref()
        && let Some(count) = ctx.unused_by_name.get_mut(&(ctx.rows[j].meta.kind, name))
    {
        *count -= 1;
        if *count == 0 {
            ctx.unused_by_name.remove(&(ctx.rows[j].meta.kind, name));
        }
    }
}

/// Whether something may know the row at `j`, or one left below it, by its key.
fn is_named(ctx: &Ctx<'_, '_>, j: usize) -> bool {
    let Some(named) = ctx.named else {
        return true;
    };
    let (mut seen, mut below) = (BTreeSet::new(), vec![j]);
    while let Some(j) = below.pop() {
        let id = ctx.rows[j].id;
        if named.contains(&id) {
            return true;
        }
        if seen.insert(j) {
            below.extend(free(ctx, &Parent::Node(id)));
        }
    }
    false
}

/// Lets the rows `of` go where nothing knows any of them by its key, and says
/// whether it did.
fn let_go(ctx: &mut Ctx<'_, '_>, of: &[usize]) -> bool {
    if of.iter().any(|&j| is_named(ctx, j)) {
        return false;
    }
    for &j in of {
        spend(ctx, j);
        ctx.let_go.insert(j);
    }
    true
}

/// Gives a node its fate, and queues the level of its children once it has a key.
fn settle(ctx: &mut Ctx<'_, '_>, (l, n): At, fate: Fate) {
    let id = fate.id(ctx.rows);
    if let Fate::Row(j) = fate {
        spend(ctx, j);
    }
    let level = &mut ctx.levels[l];
    if matches!(level.fate[n], Fate::Left) {
        let mut path = Vec::with_capacity(level.key.len() + 1);
        path.extend_from_slice(&level.key);
        path.push(n);
        ctx.left.remove(&path);
    }
    level.fate[n] = fate;
    let Some(id) = id else { return };
    let children = level.nodes[n].children();
    if !children.is_empty() {
        let mut key = level.key.clone();
        key.push(n);
        let folder = level.folder.clone();
        ctx.pending.push((folder, Parent::Node(id), key, children));
    }
}

/// A named node left takes a named row under its parent: a hand rename keeps
/// the fingerprint, or failing that most of the name. A row two nodes could
/// take goes to neither.
fn renamed(ctx: &mut Ctx<'_, '_>, by_fingerprint: bool) -> bool {
    if ctx.unused_rows == 0 || ctx.left.is_empty() {
        return false;
    }
    let rows = ctx.rows;
    let row_name = |j: usize| rows[j].meta.name.as_ref().map_or("", Name::as_str);
    let mut by_level: BTreeMap<(usize, PartKind), Vec<usize>> = BTreeMap::new();
    for &(l, n) in ctx.left.values() {
        let info = &ctx.levels[l].info[n];
        if info.name.is_some() {
            by_level.entry((l, info.kind)).or_default().push(n);
        }
    }
    let mut picks = Vec::new();
    for ((l, kind), ns) in by_level {
        let cands: Vec<usize> = (free(ctx, &ctx.levels[l].parent).into_iter())
            .filter(|&j| rows[j].meta.kind == kind && rows[j].meta.name.is_some())
            .collect();
        if cands.is_empty() {
            continue;
        }
        if by_fingerprint {
            let mut by_print: BTreeMap<ShortHash, Vec<usize>> = BTreeMap::new();
            for j in cands {
                by_print
                    .entry(rows[j].meta.fingerprint)
                    .or_default()
                    .push(j);
            }
            for n in ns {
                let print = ctx.levels[l].info[n].fingerprint;
                if let Some(near) = by_print.get(&print) {
                    picks.push(((l, n), near.clone()));
                }
            }
        } else {
            for n in ns {
                let Some(name) = ctx.levels[l].info[n].name else {
                    continue;
                };
                let near = closest(name.as_str(), &cands, row_name);
                if !near.is_empty() {
                    picks.push(((l, n), near));
                }
            }
        }
    }
    take(ctx, &picks);
    !picks.is_empty()
}

/// Gives each node of `picks` the row it is beside where that is one row no
/// other node is beside, and leaves it in doubt otherwise, unless nothing knows
/// those rows by their keys: then they go, and the node is left.
fn take(ctx: &mut Ctx<'_, '_>, picks: &[(At, Vec<usize>)]) {
    let rows = ctx.rows;
    let mut claimed: BTreeMap<usize, usize> = BTreeMap::new();
    for (_, near) in picks {
        for &j in near {
            *claimed.entry(j).or_default() += 1;
        }
    }
    for (at, near) in picks {
        match near.as_slice() {
            [j] if claimed.get(j).copied() == Some(1) => {
                if let Some(from) = rows[*j].meta.name.clone()
                    && Some(&from) != ctx.levels[at.0].info[at.1].name
                {
                    note(ctx, *at, FollowEvent::Renamed(Renamed { from }));
                }
                settle(ctx, *at, Fate::Row(*j));
            }
            _ => doubt(ctx, *at, near),
        }
    }
}

/// Leaves the node at `at` in doubt over the rows `near`, unless nothing knows
/// those rows by their keys: then they go, and the node is left.
fn doubt(ctx: &mut Ctx<'_, '_>, at: At, near: &[usize]) {
    if let_go(ctx, near) {
        return;
    }
    let candidates = near.iter().map(|&j| ctx.rows[j].id).collect();
    settle(ctx, at, Fate::Doubt);
    note(ctx, at, FollowEvent::Ambiguous(Ambiguous { candidates }));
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
        let mut now: BTreeMap<&str, Option<&str>> = BTreeMap::new();
        let mut has = BTreeSet::new();
        for level in &ctx.levels {
            for (info, fate) in level.info.iter().zip(&level.fate) {
                let Some(name) = info.name else { continue };
                has.insert(name.as_str());
                if let Fate::Row(j) = fate
                    && let Some((was, _)) = stood.named.get(&ctx.rows[*j].id)
                    && was != name
                {
                    (now.entry(was.as_str()))
                        .and_modify(|to| *to = to.filter(|to| *to == name.as_str()))
                        .or_insert(Some(name.as_str()));
                }
            }
        }
        let had = stood.named.values().map(|(name, _)| name.as_str());
        Names {
            now,
            had: had.collect(),
            has,
        }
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
        let own = was.0.as_str();
        let mut pairs: BTreeMap<&str, &str> = BTreeMap::new();
        let mut taken: BTreeSet<&str> = BTreeSet::new();
        let alike = was.1.len() == new.len()
            && was.1.iter().zip(new).all(|(old, new)| {
                let (old, new) = (old.as_str(), new.as_str());
                if old == own || new == name {
                    return old == own && new == name || old == new && own != name;
                }
                if let Some(to) = pairs.get(old) {
                    return *to == new;
                }
                match self.now.get(old) {
                    Some(to) => *to == Some(new),
                    None if old == new => true,
                    None => {
                        let renames = self.had.contains(old)
                            && !self.has.contains(old)
                            && self.has.contains(new)
                            && !self.had.contains(new)
                            && taken.insert(new);
                        renames && pairs.insert(old, new).is_none()
                    }
                }
            });
        alike.then_some(pairs)
    }
}

/// A named node left takes the named row under its parent whose node, in the
/// design as it last stood, had its text but for names a rename changed: its
/// own, and those of the nodes already followed to a row of another name.
/// Without `settled`, a name no node has any more may stand for one that no
/// node had, so nodes renamed together that read each other are followed,
/// where one row alone reads so and for one node alone.
fn respelled(ctx: &mut Ctx<'_, '_>, settled: bool) -> bool {
    let Some(stood) = ctx.stood else { return false };
    if ctx.unused_rows == 0 || ctx.left.is_empty() {
        return false;
    }
    let mut picks: Vec<(At, Vec<usize>)> = Vec::new();
    let names = Names::of(ctx, stood);
    for &(l, n) in ctx.left.values() {
        let level = &ctx.levels[l];
        let info = &level.info[n];
        let Some(name) = info.name else { continue };
        let own = plain(&level.nodes[n].own());
        let near: Vec<usize> = (free(ctx, &level.parent).into_iter())
            .filter(|&j| ctx.rows[j].meta.kind == info.kind)
            .filter(|&j| {
                (stood.named.get(&ctx.rows[j].id))
                    .and_then(|was| names.read_as(was, name.as_str(), &own))
                    .is_some_and(|pairs| !settled || pairs.is_empty())
            })
            .collect();
        if !near.is_empty() {
            picks.push(((l, n), near));
        }
    }
    if !settled {
        only_sure(&mut picks);
    }
    take(ctx, &picks);
    !picks.is_empty()
}

/// Keeps of `picks` each node beside one row that no other node is beside.
fn only_sure(picks: &mut Vec<(At, Vec<usize>)>) {
    let mut claimed: BTreeMap<usize, usize> = BTreeMap::new();
    for j in picks.iter().flat_map(|(_, near)| near) {
        *claimed.entry(*j).or_default() += 1;
    }
    picks.retain(|(_, near)| near.len() == 1 && claimed.get(&near[0]) == Some(&1));
}

/// A named node left, renamed and written anew at once, takes the row under
/// its parent of the node whose name its readers had where they have its own:
/// a followed node reads as it did but for names that changed, and each that
/// names either names the one where it named the other.
fn read_in_place(ctx: &mut Ctx<'_, '_>) -> bool {
    let Some(stood) = ctx.stood else { return false };
    if ctx.unused_rows == 0 || ctx.left.is_empty() {
        return false;
    }
    let names = Names::of(ctx, stood);
    let mut places: BTreeSet<(String, String)> = BTreeSet::new();
    for level in &ctx.levels {
        for (n, fate) in level.fate.iter().enumerate() {
            if let Fate::Row(j) = fate
                && let Some(name) = level.info[n].name
                && let Some(was) = stood.named.get(&ctx.rows[*j].id)
                && let own = plain(&level.nodes[n].own())
                && let Some(pairs) = names.read_as(was, name.as_str(), &own)
            {
                places.extend((pairs.into_iter()).map(|(was, now)| (was.into(), now.into())));
            }
        }
    }
    let one =
        |of: &dyn Fn(&(String, String)) -> bool| places.iter().filter(|at| of(at)).count() == 1;
    let mut picks: Vec<(At, Vec<usize>)> = Vec::new();
    for (was, now) in &places {
        if !one(&|at| at.0 == *was) || !one(&|at| at.1 == *now) {
            continue;
        }
        for &(l, n) in ctx.left.values() {
            let level = &ctx.levels[l];
            let info = &level.info[n];
            if info.name.is_none_or(|name| name.as_str() != now) {
                continue;
            }
            let near: Vec<usize> = (free(ctx, &level.parent).into_iter())
                .filter(|&j| ctx.rows[j].meta.kind == info.kind)
                .filter(|&j| {
                    (stood.named.get(&ctx.rows[j].id)).is_some_and(|(name, _)| name.as_str() == was)
                })
                .collect();
            if !near.is_empty() {
                picks.push(((l, n), near));
            }
        }
    }
    only_sure(&mut picks);
    take(ctx, &picks);
    !picks.is_empty()
}

/// The unnamed nodes of a kind left under a parent take the rows of that
/// kind left there. With the design as it last stood, the nodes between two
/// settled neighbours take the rows that stood between those neighbours, in
/// order, when they are as many and no two pair as well swapped. Without
/// it, the one node left takes the one row left. Any other mix is in doubt,
/// unless nothing knows its rows by their keys: then they go.
fn unnamed(ctx: &mut Ctx<'_, '_>) -> bool {
    if ctx.unused_rows == 0 || ctx.left.is_empty() {
        return false;
    }
    let rows = ctx.rows;
    let mut groups: BTreeMap<(usize, PartKind), Vec<usize>> = BTreeMap::new();
    for &(l, n) in ctx.left.values() {
        let info = &ctx.levels[l].info[n];
        if info.name.is_none() {
            groups.entry((l, info.kind)).or_default().push(n);
        }
    }
    let mut pairs = Vec::new();
    let mut unpaired = Vec::new();
    for ((l, kind), ns) in groups {
        let rs: Vec<usize> = (free(ctx, &ctx.levels[l].parent).into_iter())
            .filter(|&j| rows[j].meta.kind == kind && rows[j].meta.name.is_none())
            .collect();
        if rs.is_empty() {
            continue;
        }
        let (spans, placed) = match spans(ctx, l, kind, &rs) {
            Some(spans) => (spans, true),
            None => (vec![(ns, rs)], false),
        };
        for (ns, rs) in spans {
            if ns.is_empty() || rs.is_empty() {
                continue;
            }
            if ns.len() == rs.len() && (ns.len() == 1 || placed && sure(ctx, l, &ns, &rs)) {
                pairs.extend(ns.into_iter().zip(rs).map(|(n, j)| ((l, n), j)));
            } else {
                unpaired.push((l, kind, ns, rs));
            }
        }
    }
    let changed = !pairs.is_empty() || !unpaired.is_empty();
    for (at, j) in pairs {
        settle(ctx, at, Fate::Row(j));
    }
    for (l, kind, ns, rs) in unpaired {
        if let_go(ctx, &rs) {
            continue;
        }
        for &n in &ns {
            settle(ctx, (l, n), Fate::Doubt);
        }
        let event = FollowEvent::Unpaired(Unpaired {
            kind,
            nodes: ns.len(),
            rows: rs.iter().map(|&j| rows[j].id).collect(),
        });
        note(ctx, (l, ns[0]), event);
    }
    changed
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
    let stood = ctx.stood?;
    let place = |j: usize| stood.unnamed.get(&ctx.rows[j].id).map(|s| s.0);
    let mut placed: Vec<(u32, usize)> = (rs.iter())
        .map(|&j| place(j).map(|p| (p, j)))
        .collect::<Option<_>>()?;
    placed.sort_unstable();
    let level = &ctx.levels[l];
    let mut bounds = Vec::new();
    let (mut lo, mut ns) = (0, Vec::new());
    for (n, info) in level.info.iter().enumerate() {
        if info.kind != kind || info.name.is_some() {
            continue;
        }
        match level.fate[n] {
            Fate::Left => ns.push(n),
            Fate::Row(j) => {
                let p = place(j)?;
                if p <= lo {
                    return None;
                }
                bounds.push((std::mem::take(&mut ns), lo, Some(p)));
                lo = p;
            }
            Fate::Doubt | Fate::New(_) => {}
        }
    }
    bounds.push((ns, lo, None));
    let between = |lo: u32, hi: Option<u32>| {
        (placed.iter())
            .filter(|(p, _)| *p > lo && hi.is_none_or(|h| *p < h))
            .map(|&(_, j)| j)
            .collect()
    };
    Some(
        (bounds.into_iter())
            .map(|(ns, lo, hi)| (ns, between(lo, hi)))
            .collect(),
    )
}

/// Whether no two of `ns` are as near the other's row of `rs` as their own,
/// by words changed, so pairing them in order is no guess.
fn sure(ctx: &Ctx<'_, '_>, l: usize, ns: &[usize], rs: &[usize]) -> bool {
    let Some(stood) = ctx.stood else { return false };
    let words = |t: &str| t.split_whitespace().map(str::to_owned).collect::<Vec<_>>();
    let new: Vec<Vec<String>> = (ns.iter())
        .map(|&n| words(&ctx.levels[l].nodes[n].own()))
        .collect();
    let Some(old) = (rs.iter())
        .map(|&j| stood.unnamed.get(&ctx.rows[j].id).map(|s| words(&s.1)))
        .collect::<Option<Vec<_>>>()
    else {
        return false;
    };
    let d = |a: usize, b: usize| distance(&new[a], &old[b]);
    (0..ns.len()).all(|a| (a + 1..ns.len()).all(|b| d(a, a) + d(b, b) < d(a, b) + d(b, a)))
}

/// The free rows by the text each holds, but unnamed ones under a node, whose
/// text, such as `| else → stay`, many nodes share.
fn free_texts<'r>(ctx: &Ctx<'r, '_>) -> BTreeMap<Text<'r>, Vec<usize>> {
    let mut texts: BTreeMap<Text<'r>, Vec<usize>> = BTreeMap::new();
    for (j, r) in ctx.rows.iter().enumerate() {
        let name = r.meta.name.as_ref();
        if !ctx.used[j] && (name.is_some() || r.meta.parent.is_none()) {
            let text = (r.meta.kind, name, r.meta.fingerprint);
            texts.entry(text).or_default().push(j);
        }
    }
    texts
}

/// The text of the node at `at`, but of an unnamed one under a node, as
/// [`free_texts`] leaves those out.
fn text_of<'n>(ctx: &Ctx<'_, 'n>, (l, n): At) -> Option<Text<'n>> {
    let level = &ctx.levels[l];
    let info = &level.info[n];
    (info.name.is_some() || matches!(level.parent, Parent::Folder(_))).then_some((
        info.kind,
        info.name,
        info.fingerprint,
    ))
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
        let mut out = Takers::default();
        let mut below: Vec<OutlinedNode<'n>> = Vec::new();
        for (l, level) in ctx.levels.iter().enumerate() {
            for (n, fate) in level.fate.iter().enumerate() {
                if matches!(fate, Fate::Row(_)) {
                    continue;
                }
                if let Some(text) = text_of(ctx, (l, n)) {
                    out.count(text);
                }
                if fate.id(ctx.rows).is_none() {
                    below.extend(level.nodes[n].children());
                }
            }
        }
        while let Some(node) = below.pop() {
            if let Some(name) = node.name()
                && ctx.unused_by_name.contains_key(&(node.kind(), name))
            {
                out.count((node.kind(), Some(name), node.row_fingerprint()));
            }
            below.extend(node.children());
        }
        out
    }

    fn count(&mut self, text: Text<'n>) {
        *self.texts.entry(text).or_default() += 1;
        if let (kind, Some(name), _) = text {
            *self.names.entry((kind, name)).or_default() += 1;
        }
    }
}

/// A node left takes a row that stood under another parent, where the design
/// holds one such row and one such node without a row: the row of its text, or,
/// moved within its folder and edited, the row of its name and kind there. A row
/// waits while one above it can be taken, since the node that takes that one may
/// hold the row's own node. With `settled`, a node takes only the row of its
/// text whose parent's row is taken.
fn moved(ctx: &mut Ctx<'_, '_>, settled: bool) -> bool {
    if ctx.unused_rows == 0 || ctx.left.is_empty() {
        return false;
    }
    let (texts, takers) = (free_texts(ctx), Takers::of(ctx));
    let mut names: BTreeMap<(PartKind, &Name), usize> = BTreeMap::new();
    for (j, r) in ctx.rows.iter().enumerate() {
        if let Some(name) = r.meta.name.as_ref().filter(|_| !ctx.used[j]) {
            names.insert((r.meta.kind, name), j);
        }
    }
    let row = |at: At| {
        if let Some(text) = text_of(ctx, at)
            && let Some([j]) = texts.get(&text).map(Vec::as_slice)
            && takers.texts.get(&text) == Some(&1)
        {
            return Some(*j);
        }
        let level = &ctx.levels[at.0];
        let info = &level.info[at.1];
        let called = (info.kind, info.name.filter(|_| !settled)?);
        let j = *names.get(&called)?;
        let one =
            ctx.unused_by_name.get(&called) == Some(&1) && takers.names.get(&called) == Some(&1);
        (one && ctx.rows[j].meta.folder == level.folder).then_some(j)
    };
    let above = |j: usize| {
        let key = ctx.rows[j].meta.parent?;
        ctx.by_id.get(&key).copied().filter(|&k| !ctx.used[k])
    };
    let found: BTreeMap<usize, At> = (ctx.left.values())
        .filter_map(|&at| Some((row(at)?, at)))
        .collect();
    let waits = |j: usize| {
        let mut free = std::iter::successors(above(j), |&k| above(k)).take(ctx.rows.len());
        free.any(|k| settled || found.contains_key(&k))
    };
    let picks: Vec<(usize, At)> = (found.iter())
        .filter(|(j, _)| !waits(**j))
        .map(|(j, at)| (*j, *at))
        .collect();
    for &(j, at) in &picks {
        settle(ctx, at, Fate::Row(j));
    }
    !picks.is_empty()
}

/// Leaves in doubt each node left that has the text of a free row, since
/// another node could take that row, or it another such row, unless nothing
/// knows those rows by their keys: then they go. It comes before [`new`], which
/// would leave one taker alone.
fn contested(ctx: &mut Ctx<'_, '_>) -> bool {
    if ctx.unused_rows == 0 || ctx.left.is_empty() {
        return false;
    }
    let texts = free_texts(ctx);
    let picks: Vec<(At, Vec<usize>)> = (ctx.left.values())
        .filter_map(|&at| Some((at, texts.get(&text_of(ctx, at)?)?.clone())))
        .collect();
    for (at, near) in &picks {
        doubt(ctx, *at, near);
    }
    !picks.is_empty()
}

/// Mints new rows in tree order until no left node remains or a newly minted
/// node or its children have the name of an unused row.
fn new(ctx: &mut Ctx<'_, '_>) -> bool {
    let mut minted = false;
    while let Some(&at) = ctx.left.values().next() {
        let has_unused_name = |ctx: &Ctx<'_, '_>, (l, n): At| {
            let info = &ctx.levels[l].info[n];
            info.name
                .is_some_and(|name| ctx.unused_by_name.contains_key(&(info.kind, name)))
        };
        let at_had_unused = ctx.unused_rows > 0 && has_unused_name(ctx, at);
        note(ctx, at, FollowEvent::New(NoRow));
        let id = ctx.mint.as_mut().map(KeyMint::mint);
        settle(ctx, at, Fate::New(id));
        minted = true;
        let opened_from = ctx.levels.len();
        open(ctx);
        if ctx.unused_rows > 0 {
            let child_matches_unused = (opened_from..ctx.levels.len())
                .any(|l| (0..ctx.levels[l].nodes.len()).any(|n| has_unused_name(ctx, (l, n))));
            if at_had_unused || child_matches_unused {
                break;
            }
        }
    }
    minted
}

fn note(ctx: &mut Ctx<'_, '_>, (l, n): At, event: FollowEvent) {
    let node = ctx.levels[l].nodes[n];
    ctx.noted.push((node, event));
}

#[cfg(test)]
mod tests {
    use super::read;

    #[test]
    fn leading_blank_line_before_header_fails_version_check_on_line_one() {
        let (rows, unread, mismatch) = read("\n# fair-ids 1\n");
        assert_eq!(rows.len(), 0);
        assert!(mismatch);
        assert_eq!(unread.len(), 1);
    }
}
