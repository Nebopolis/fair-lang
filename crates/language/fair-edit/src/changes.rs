//! What changed from one design to another, part by part.

use std::fmt;

use fair_base::{DesignPath, Name, NodeKey, PartKey};

use crate::label::NodeLabel;
use crate::node::{NodePart, Part};
use crate::presence::Presence;

/// How one part changed: the part as it stands after, or before when it is
/// gone, and in which designs it is.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct Change {
    /// The part, after, or before when it is gone.
    pub(crate) part: Part,
    /// In which designs it is.
    pub(crate) presence: Presence,
    /// Whether its own content changed: it is new, gone, or its digest differs.
    pub(crate) content_changed: bool,
}

/// One part that changed, and each way its meaning changed.
#[derive(Clone, PartialEq, Eq, Debug, serde::Serialize)]
#[serde(into = "Vec<String>")]
#[non_exhaustive]
pub struct Described {
    /// The part.
    pub(crate) change: Change,
    /// Each way its meaning changed, in order. Empty where only its text
    /// did, such as a node that reads a name that was renamed, or a folder.
    pub(crate) hows: Vec<Changed>,
}

/// Written as its lines.
impl From<Described> for Vec<String> {
    fn from(described: Described) -> Vec<String> {
        described.lines().map(|line| line.to_string()).collect()
    }
}

impl Described {
    /// The key of the changed part when it is a keyed node.
    #[must_use]
    pub fn node_key(&self) -> Option<NodeKey> {
        self.change.part.as_node().map(|node| node.key)
    }

    /// The changed keyed node when its own content changed.
    #[must_use]
    pub fn changed_node(&self) -> Option<&NodePart> {
        self.change
            .content_changed
            .then(|| self.change.part.as_node())
            .flatten()
    }

    /// The part's key and presence when its own content changed.
    #[must_use]
    pub fn changed_presence(&self) -> Option<(PartKey, Presence)> {
        self.change
            .content_changed
            .then(|| (self.change.part.key(), self.change.presence))
    }

    /// Each way it changed, one line each: `renamed jobs.a → jobs.b`. A
    /// part that is new or gone says so first.
    pub fn lines(&self) -> impl Iterator<Item = ChangeLine<'_>> + '_ {
        let change = &self.change;
        let presence = [
            (change.presence.is_added(), ChangeSaid::Added),
            (change.presence.is_removed(), ChangeSaid::Removed),
        ];
        (presence
            .into_iter()
            .filter_map(|(yes, said)| yes.then_some(said)))
        .chain(self.hows.iter().map(ChangeSaid::How))
        .map(move |said| ChangeLine { change, said })
    }
}

/// What one line says of a change.
enum ChangeSaid<'c> {
    Added,
    Removed,
    How(&'c Changed),
}

/// One way a part changed, with the part it is of, as one line.
pub struct ChangeLine<'c> {
    change: &'c Change,
    said: ChangeSaid<'c>,
}

impl fmt::Display for ChangeLine<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let part = &self.change.part;
        let (at, line) = (&part.is, part.is.line());
        let flat = |text: &str| text.replace('\n', " / ");
        let how = match &self.said {
            ChangeSaid::Added => {
                return match line {
                    Some(line) => write!(f, "added {at} {}:{line}", part.file),
                    None => write!(f, "added {at} {}", part.file),
                };
            }
            ChangeSaid::Removed => return write!(f, "removed {at}"),
            ChangeSaid::How(how) => how,
        };
        match how {
            Changed::Renamed { from } => match part.as_node() {
                Some(node) => write!(f, "renamed {from} → {}", node.label),
                None => write!(f, "renamed {from} → {at}"),
            },
            Changed::Moved(Moved::File { from, to }) => {
                write!(f, "moved {at} from {from} to {to}")
            }
            Changed::Moved(Moved::Under { from, to }) => {
                write!(f, "moved {at} from {from} to {to}")
            }
            Changed::Edited { before, after } => {
                write!(f, "edited {at}: {} ⇒ {}", flat(before), flat(after))
            }
            Changed::Member(MemberChange::Rewritten { before, after }) => {
                write!(f, "member of {at}: {} ⇒ {}", before.text, after.text)
            }
            Changed::Member(MemberChange::Added(member)) => {
                write!(f, "member added to {at}: {}", member.text)
            }
            Changed::Member(MemberChange::Removed(member)) => {
                write!(f, "member removed from {at}: {}", member.text)
            }
        }
    }
}

/// One way a node's meaning changed, beyond whether it is new or gone,
/// which its [`Presence`] says.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Changed {
    /// Its name changed, and its key stayed.
    Renamed {
        /// How it was shown.
        from: NodeLabel,
    },
    /// It moved.
    Moved(Moved),
    /// Its own line or prose changed, beyond the renames and moves of what
    /// it names.
    Edited {
        /// Its line and prose before, as written.
        before: String,
        /// Its line and prose after, as written.
        after: String,
    },
    /// A field or variant was added, removed or written otherwise.
    Member(MemberChange),
}

impl Changed {
    /// Each member added, removed or written otherwise from `was` to `now`.
    pub(crate) fn members(was: &[ChangedMember], now: &[ChangedMember]) -> Vec<Changed> {
        let find =
            |list: &[ChangedMember], name: &Name| list.iter().find(|m| m.name == *name).cloned();
        let mut out = Vec::new();
        for member in was {
            match find(now, &member.name) {
                Some(after) if after.text == member.text => {}
                Some(after) => out.push(Changed::Member(MemberChange::Rewritten {
                    before: member.clone(),
                    after,
                })),
                None => out.push(Changed::Member(MemberChange::Removed(member.clone()))),
            }
        }
        for member in now.iter().filter(|m| find(was, &m.name).is_none()) {
            out.push(Changed::Member(MemberChange::Added(member.clone())));
        }
        out
    }
}

/// Where a node moved.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum Moved {
    /// To another file.
    File {
        /// The file it was in.
        from: DesignPath,
        /// The file it is in.
        to: DesignPath,
    },
    /// In its file, under another node or out from under one.
    Under {
        /// How it was shown.
        from: NodeLabel,
        /// How it is shown.
        to: NodeLabel,
    },
}

/// How a record's field or an enum's variant changed.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) enum MemberChange {
    /// It is new.
    Added(ChangedMember),
    /// It is gone.
    Removed(ChangedMember),
    /// It is written otherwise.
    Rewritten {
        /// As it was.
        before: ChangedMember,
        /// As it is.
        after: ChangedMember,
    },
}

/// A record's field or an enum's variant, as the printer writes it.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct ChangedMember {
    /// Its name.
    pub(crate) name: Name,
    /// The member as the printer writes it, its name first.
    pub(crate) text: String,
}

impl ChangedMember {
    pub(crate) fn new(name: Name, text: String) -> ChangedMember {
        ChangedMember { name, text }
    }
}
