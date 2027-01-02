//! Every error fair-edit returns: why the design refuses an edit or fmt,
//! each reason typed. Every variant is built in this crate only, so no
//! other crate words one.

use std::fmt;
use std::num::NonZeroU32;

use fair_base::{Cited, DesignPath, NodeKey, NodePath, Render, RepoPath, TypedText};
use fair_syntax::{Error as DraftError, PartKind};

use crate::bring::Rebound;
use crate::files::Unformattable;
use crate::label::NodeLabel;
use crate::name::NodeName;

/// A node as a refusal names it: its path, or its label beside the key the
/// language's reader reads back. Only `Keyed::labelled` makes one, so its
/// label is its key's.
#[derive(Clone, PartialEq, Eq, Debug)]
#[non_exhaustive]
pub struct Labelled {
    /// The node's key.
    pub(crate) key: NodeKey,
    /// How the node is shown, when the design names it.
    pub(crate) label: Option<NodeLabel>,
}

impl TypedText for Labelled {
    type Ref = Cited;

    fn render<T: Render<Cited> + ?Sized>(&self, to: &mut T) -> fmt::Result {
        if let Some(path) = self.label.as_ref().and_then(NodeLabel::path) {
            return to.reference(&Cited::from(path.clone()));
        }
        if let Some(label) = &self.label {
            to.text(&format!("{label} "))?;
        }
        to.reference(&Cited::from(self.key))
    }
}

/// Every error fair-edit returns: why the design refuses an edit, or why
/// fmt writes nothing.
#[derive(Clone, Debug)]
pub struct Error(pub(crate) Refusal);

impl Error {
    /// The refusal of an edit after which `names` mean something else.
    #[must_use]
    pub const fn rebound(names: Vec<Rebound>) -> Error {
        Error(Refusal::Rebound(names))
    }
}

#[derive(Clone, PartialEq, Eq, Debug, fair_base::Is)]
#[is(on = Error)]
pub(crate) enum Refusal {
    /// The name, as the request writes it, names no node of the design.
    NoNode(NodeName),
    /// Fmt writes nothing while a file does not read.
    Unformattable(Unformattable),
    /// The edit leaves a file that does not read.
    Unread(DraftError),
    /// The ids cannot follow the edit while a file of the design does not read.
    IdsUnfollowed(Unformattable),
    /// The node is a case or a `via` line, which this edit cannot address.
    Unaddressed(Labelled),
    /// The node is no section.
    NoSection(Labelled),
    /// The node has the name it is to be renamed to already.
    NamedAlready(NodePath),
    /// The node has no name of its own to rename.
    NoOwnName(Labelled),
    /// The path names no node or member of the design.
    NoMember(NodePath),
    /// The node is no top-level node, so it moves with the node it is under.
    NotTopLevel(Labelled),
    /// The node is in the file it is to move to already.
    InFileAlready {
        /// The node.
        node: Labelled,
        /// The file.
        file: DesignPath,
    },
    /// The draft refused the edit of the node: an add, an export or its
    /// undoing, a set or a resolve. The draft words the refusal.
    Refused(DraftRefusal),
    /// The node holds no hole as a const's value, a function's body or a field's default.
    NoHole(Labelled),
    /// The value is none of those the node's hole may take.
    OutsideHole {
        /// The node.
        node: Labelled,
        /// The value as written.
        value: String,
        /// What the hole takes, as it is written.
        takes: String,
    },
    /// Names would mean something else after the edit.
    Rebound(Vec<Rebound>),
    /// The file writes other names after the edit than it is to hold.
    OtherNames(DesignPath),
    /// The const has no name.
    ConstUnnamed,
    /// The file is no new file of the folder of the section's file.
    NotNewFile {
        /// The file asked for.
        to: DesignPath,
        /// The section's file.
        file: DesignPath,
    },
    /// The node is no node of the section.
    NotInSection {
        /// The node.
        node: Labelled,
        /// The section.
        section: Labelled,
    },
    /// One of the two files is no file of the design.
    NoSuchFiles {
        /// The file that goes.
        from: DesignPath,
        /// The file that takes its nodes.
        into: DesignPath,
    },
    /// The two files are not two files of one folder.
    NotOneFolder {
        /// The file that goes.
        from: DesignPath,
        /// The file that takes its nodes.
        into: DesignPath,
    },
    /// The file and line hold no node whose row is in doubt.
    NotInDoubt {
        /// The file.
        file: DesignPath,
        /// The line.
        line: NonZeroU32,
    },
    /// The name names no doubted node of the design.
    NoDoubtedNode(NodeName),
    /// The ids table holds no row with that key.
    NoSuchRow(NodeKey),
    /// The row is already owned by a settled node, or appears more than once.
    RowInUse(NodeKey),
    /// The node has the text of another beside it, so the row would go to that one.
    ReadsAsAnother {
        /// The node's file.
        file: DesignPath,
        /// Its first line.
        line: NonZeroU32,
        /// The row asked for, or the new one.
        row: NodeKey,
    },
    /// The row's kind differs from the doubted node's kind.
    RowKindMismatch {
        /// The row key.
        row: NodeKey,
        /// The kind recorded on the row.
        row_kind: PartKind,
        /// The kind of the doubted node.
        node_kind: PartKind,
    },
}

// Each case's words.
fair_base::error!(Error(Refusal): Cited {
    Refusal::NoNode(name) => [cite(name), " names no node of the design"],
    Refusal::Unformattable(why) => [source(why)],
    Refusal::Unread(why) => ["the edit leaves a file that does not read: ", source(why)],
    Refusal::IdsUnfollowed(why) => [
        "the ids cannot follow the edit while a file of the design does not read: ",
        source(why),
    ],
    Refusal::Unaddressed(node) => [then(node), " is a case or a `via` line, which this edit cannot address"],
    Refusal::NoSection(node) => [then(node), " is no section"],
    Refusal::NamedAlready(path) => ["the node is named ", cite(path), " already"],
    Refusal::NoOwnName(node) => [then(node), " has no name of its own to rename"],
    Refusal::NoMember(path) => [cite(path), " names no node or member of the design"],
    Refusal::NotTopLevel(node) => [then(node), " is no top-level node, so it goes where the node it is under goes"],
    Refusal::InFileAlready { node, file } => [then(node), " is in ", cite(&RepoPath::from(file)), " already"],
    Refusal::Refused(refusal) => [then(refusal)],
    Refusal::NoHole(node) => [then(node), " holds no hole as a const's value, a function's body or a field's default"],
    Refusal::OutsideHole { node, value, takes } => [
        "`", text(value), "` is none of the values that ", then(node), " may take: `", text(takes), "`",
    ],
    Refusal::Rebound(names) => ["names would mean something else: ", each(names, ", ", |one| [then(one)])],
    Refusal::OtherNames(file) => ["what the names of ", cite(&RepoPath::from(file)), " mean after the edit is not known"],
    Refusal::ConstUnnamed => ["the const has no name"],
    Refusal::NotNewFile { to, file } => [cite(&RepoPath::from(to)), " is no new file of the folder of ", cite(&RepoPath::from(file))],
    Refusal::NotInSection { node, section } => [then(node), " is no node of the section ", then(section)],
    Refusal::NoSuchFiles { from, into } => [cite(&RepoPath::from(from)), " or ", cite(&RepoPath::from(into)), " is no file of the design"],
    Refusal::NotOneFolder { from, into } => [cite(&RepoPath::from(from)), " and ", cite(&RepoPath::from(into)), " are no two files of one folder"],
    Refusal::NotInDoubt { file, line } => [cite(&RepoPath::from(file)), ":", text(line), " has no row in doubt"],
    Refusal::NoDoubtedNode(name) => [cite(name), " names no node whose row is in doubt"],
    Refusal::NoSuchRow(row) => ["the ids table holds no row ", cite(row)],
    Refusal::RowInUse(row) => ["the row ", cite(row), " is already paired or duplicated in the ids table"],
    Refusal::ReadsAsAnother { file, line, row } => [
        cite(&RepoPath::from(file)), ":", text(line), " reads as another node beside it, so the row ",
        cite(row), " would go to that one: settle that one, or change the text of one of them first",
    ],
    Refusal::RowKindMismatch { row, row_kind, node_kind } => [
        "the row ", cite(row), " is a ", text(row_kind.name()),
        ", not a ", text(node_kind.name()),
    ],
});

/// The draft's refusal `why` of an edit of `node`, which only fair-edit makes.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct DraftRefusal {
    /// The node.
    pub(crate) node: Labelled,
    /// Why, in the draft's words.
    pub(crate) why: fair_syntax::EditRefused,
}

impl TypedText for DraftRefusal {
    type Ref = Cited;

    fn render<T: Render<Cited> + ?Sized>(&self, to: &mut T) -> fmt::Result {
        self.why.render(&self.node, to)
    }
}
