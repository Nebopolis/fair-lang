//! The three-way merge of two ids tables that two branches wrote from one: row by row, by each row's key.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::num::NonZeroU32;

use fair_base::{Cited, FolderPath, Name, NodeKey, SavedText, ShortHash, Word as _};
use fair_form::{Fault, Format, Print, Printer, Raw};
use fair_syntax::PartKind;

use crate::ids::{HEADER, IdsRow, RowFault, RowMeta, add_row, lines};

/// An ids table whose every line reads and whose every key is on one row, as a merge takes it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct IdsTable {
    rows: BTreeMap<NodeKey, RowMeta>,
}

/// Why a text is no [`IdsTable`].
#[derive(Debug)]
pub struct IdsUnread(Unread);

#[derive(Debug)]
enum Unread {
    /// The input is no text.
    Text(Fault),
    /// A line does not read.
    Line(NonZeroU32, RowFault),
    /// A key is on a second row, on this line.
    Shared(NonZeroU32, NodeKey),
}

// Each case's words.
fair_base::error!(IdsUnread(Unread): Cited {
    Unread::Text(why) => [source(why)],
    Unread::Line(line, why) => ["line ", text(line), " of the ids table does not read: ", source(why)],
    Unread::Shared(line, key) => ["line ", text(line), " of the ids table gives the key ", cite(key), " a second row"],
});

impl From<Fault> for IdsUnread {
    fn from(why: Fault) -> IdsUnread {
        IdsUnread(Unread::Text(why))
    }
}

/// Rows of two ids tables that no merge settles.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum IdsMet {
    /// Both sides wrote the row of this key otherwise, or one removed it and the other changed it.
    Row(NodeKey),
    /// Each side keyed one node by a key of its own.
    Node(Vec<NodeKey>),
}

fair_base::words!(IdsMet: Cited {
    IdsMet::Row(key) => ["both sides changed the row ", cite(key)],
    IdsMet::Node(keys) => [
        "one node has the rows ", each(keys, " and ", |key| [cite(key)]),
        ": keep one, and write its key for the other wherever a table names it",
    ],
});

/// Two ids tables merged by [`IdsTable::merged`].
#[derive(Clone, Debug, PartialEq, Eq)]
#[must_use]
pub enum IdsMerged {
    /// Every row settled.
    Settled {
        /// The merged table.
        table: IdsTable,
        /// Each node whose text both sides changed, whose row holds the fingerprint of ours until fmt writes the one of the merged text.
        restated: Vec<NodeKey>,
    },
    /// Rows that the merge does not settle.
    Met(IdsMeeting),
}

/// A merge of two ids tables with rows that it does not settle.
///
/// It prints as the merged table with those rows between git's conflict markers, which no reader of the table takes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IdsMeeting {
    ours: IdsTable,
    theirs: IdsTable,
    settled: BTreeMap<NodeKey, RowMeta>,
    met: Vec<IdsMet>,
}

impl IdsMeeting {
    /// The rows that the merge does not settle.
    #[must_use]
    pub fn met(&self) -> &[IdsMet] {
        &self.met
    }
}

/// What a merge takes for the row of one key.
enum Pick {
    /// No row.
    Gone,
    /// This row.
    Row(RowMeta),
    /// This row, whose fingerprint is of neither the merged text nor its base.
    Restated(RowMeta),
    /// The sides differ.
    Apart,
}

/// Where a row says its node is, which no two nodes of a design share.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
struct Seat<'r> {
    folder: &'r FolderPath,
    parent: Option<NodeKey>,
    kind: PartKind,
    called: Called<'r>,
}

/// What tells a node from the others beside it.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Called<'r> {
    Named(&'r Name),
    /// The fingerprint of a node with no name.
    Reading(ShortHash),
}

impl RowMeta {
    fn seat(&self) -> Seat<'_> {
        Seat {
            folder: &self.folder,
            parent: self.parent,
            kind: self.kind,
            called: (self.name.as_ref()).map_or(Called::Reading(self.fingerprint), Called::Named),
        }
    }
}

/// The cell of a row both sides hold: the one that changed since `base`, or none where both did and differ.
fn cell<T: PartialEq + Clone>(base: Option<&T>, ours: &T, theirs: &T) -> Option<T> {
    if ours == theirs || base == Some(theirs) {
        Some(ours.clone())
    } else if base == Some(ours) {
        Some(theirs.clone())
    } else {
        None
    }
}

fn pick(base: Option<&RowMeta>, ours: Option<&RowMeta>, theirs: Option<&RowMeta>) -> Pick {
    let row = |held: Option<&RowMeta>| held.cloned().map_or(Pick::Gone, Pick::Row);
    if ours == theirs || theirs == base {
        return row(ours);
    }
    if ours == base {
        return row(theirs);
    }
    let (Some(ours), Some(theirs)) = (ours, theirs) else {
        return Pick::Apart;
    };
    let (Some(kind), Some(folder), Some(parent), Some(name)) = (
        cell(base.map(|row| &row.kind), &ours.kind, &theirs.kind),
        cell(base.map(|row| &row.folder), &ours.folder, &theirs.folder),
        cell(base.map(|row| &row.parent), &ours.parent, &theirs.parent),
        cell(base.map(|row| &row.name), &ours.name, &theirs.name),
    ) else {
        return Pick::Apart;
    };
    let fingerprint = cell(
        base.map(|row| &row.fingerprint),
        &ours.fingerprint,
        &theirs.fingerprint,
    );
    let row = RowMeta {
        kind,
        folder,
        parent,
        name,
        fingerprint: fingerprint.unwrap_or(ours.fingerprint),
    };
    if fingerprint.is_some() {
        Pick::Row(row)
    } else {
        Pick::Restated(row)
    }
}

impl IdsTable {
    /// Merges the rows `theirs` changed since `base` into this table, ours.
    ///
    /// A cell of a row that one side changed is taken from that side. Where both changed a node's text, no row can hold the fingerprint of what the two give together, so the row keeps ours and says so.
    pub fn merged(&self, base: &IdsTable, theirs: &IdsTable) -> IdsMerged {
        let keys: BTreeSet<NodeKey> = (self.rows.keys())
            .chain(theirs.rows.keys())
            .copied()
            .collect();
        let mut settled = BTreeMap::new();
        let mut restated = Vec::new();
        let mut met = Vec::new();
        for key in keys {
            let held = [base, self, theirs].map(|table| table.rows.get(&key));
            match pick(held[0], held[1], held[2]) {
                Pick::Gone => {}
                Pick::Row(row) => {
                    settled.insert(key, row);
                }
                Pick::Restated(row) => {
                    settled.insert(key, row);
                    restated.push(key);
                }
                Pick::Apart => met.push(IdsMet::Row(key)),
            }
        }
        met.extend(self.keyed_twice(theirs, &settled));
        if met.is_empty() {
            return IdsMerged::Settled {
                table: IdsTable { rows: settled },
                restated,
            };
        }
        IdsMerged::Met(IdsMeeting {
            ours: self.clone(),
            theirs: theirs.clone(),
            settled,
            met,
        })
    }

    /// Each node that has several rows in `settled` and has them in neither side alone.
    fn keyed_twice(&self, theirs: &IdsTable, settled: &BTreeMap<NodeKey, RowMeta>) -> Vec<IdsMet> {
        let mut seated: BTreeMap<Seat<'_>, Vec<NodeKey>> = BTreeMap::new();
        for (key, row) in settled {
            seated.entry(row.seat()).or_default().push(*key);
        }
        (seated.into_iter())
            .filter(|(seat, keys)| {
                let had = |side: &IdsTable| {
                    let held = |key: &&NodeKey| {
                        (side.rows.get(key)).is_some_and(|row| row.seat() == *seat)
                    };
                    keys.iter().filter(held).count() > 1
                };
                keys.len() > 1 && !had(self) && !had(theirs)
            })
            .map(|(_, keys)| IdsMet::Node(keys))
            .collect()
    }
}

impl Format for IdsTable {
    type Fault = IdsUnread;

    fn read(raw: Raw<'_>) -> Result<IdsTable, IdsUnread> {
        let mut rows = BTreeMap::new();
        for (line, row) in lines(raw.text()?) {
            let IdsRow { id, meta } = row.map_err(|why| IdsUnread(Unread::Line(line, why)))?;
            if rows.insert(id, meta).is_some() {
                return Err(IdsUnread(Unread::Shared(line, id)));
            }
        }
        Ok(IdsTable { rows })
    }
}

impl Print for IdsTable {
    fn print(&self, out: &mut Printer<'_>) -> io::Result<()> {
        if self.rows.is_empty() {
            return Ok(());
        }
        let mut text = SavedText::new();
        text.fixed(HEADER).fixed("\n");
        for (key, row) in &self.rows {
            add_row(&mut text, *key, row);
        }
        out.text(&text.word().to_string());
        Ok(())
    }
}

impl Print for IdsMeeting {
    fn print(&self, out: &mut Printer<'_>) -> io::Result<()> {
        // A block stands where its first key does, and holds every row of its keys.
        let mut blocks: BTreeMap<NodeKey, &[NodeKey]> = BTreeMap::new();
        for met in &self.met {
            let keys = match met {
                IdsMet::Row(key) => std::slice::from_ref(key),
                IdsMet::Node(keys) => keys.as_slice(),
            };
            if let Some(first) = keys.first() {
                blocks.insert(*first, keys);
            }
        }
        let in_blocks: BTreeSet<NodeKey> = blocks.values().copied().flatten().copied().collect();
        let mut text = SavedText::new();
        text.fixed(HEADER).fixed("\n");
        let keys: BTreeSet<&NodeKey> = self.settled.keys().chain(blocks.keys()).collect();
        for key in keys {
            if let Some(keys) = blocks.get(key) {
                text.fixed("<<<<<<< ours\n");
                add_rows(&mut text, &self.ours, keys);
                text.fixed("=======\n");
                add_rows(&mut text, &self.theirs, keys);
                text.fixed(">>>>>>> theirs\n");
            } else if let Some(row) = self.settled.get(key)
                && !in_blocks.contains(key)
            {
                add_row(&mut text, *key, row);
            }
        }
        out.text(&text.word().to_string());
        Ok(())
    }
}

/// Adds the rows of `keys` that `table` holds.
fn add_rows(text: &mut SavedText, table: &IdsTable, keys: &[NodeKey]) {
    for key in keys {
        if let Some(row) = table.rows.get(key) {
            add_row(text, *key, row);
        }
    }
}
