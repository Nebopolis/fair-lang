//! The checks a design declares, each with the deliverable it belongs to.

use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::value::{ModelPartial, ModelValue};

use crate::DeliverReads;
use crate::scope::UnreadDeliverable;
use fair_base::{FolderPath, Located, NodeKey, NodePath};
use fair_syntax::NodeRef;

/// A check's name: its path from the design folder, its folders and name, as a higher level names it, `code.gate`. It is saved as its text.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, fair_base::Leaf, fair_base::SavedWord,
)]
pub struct CheckName(NodePath);

impl CheckName {
    /// The check whose node's path is `path`; none for `design`, the design check's name, which no declared check takes.
    #[must_use]
    pub(crate) fn of(path: NodePath) -> Option<CheckName> {
        if path.steps().len() == 1 && path.last().as_str() == fair_base::DESIGN_CHECK {
            return None;
        }
        Some(CheckName(path))
    }
}

/// The check a text names, its path of names: the edge where a person's words name a check. It refuses `design`, the design check's name.
impl std::str::FromStr for CheckName {
    type Err = fair_base::Unparsed;

    fn from_str(text: &str) -> Result<CheckName, fair_base::Unparsed> {
        (text.parse::<NodePath>().ok())
            .and_then(CheckName::of)
            .ok_or_else(|| fair_base::Unparsed::new("check's name", text))
    }
}

/// Its path, its names parted by `.`.
impl fair_base::Word for CheckName {
    fn word(&self) -> impl std::fmt::Display + '_ {
        self.0.word()
    }
}

/// A check a text names opens as its node.
impl fair_base::Citation for CheckName {
    fn kind(&self) -> fair_base::CiteKind {
        CHECK
    }

    fn link(&self) -> Option<fair_base::Cited> {
        Some(fair_base::Cited::from(self.0.clone()))
    }
}

/// The kind of a check a text names.
const CHECK: fair_base::CiteKind = fair_base::fixed!(fair_base::CiteKind, "check");

/// A mark `⟦check code.gate⟧` reads back as the check's name.
impl fair_base::CitationMark for CheckName {
    fn unmark(kind: &str, word: &str) -> Result<CheckName, fair_base::Unparsed> {
        if CHECK.to_string() == kind {
            word.parse()
        } else {
            Err(fair_base::Unparsed::new("check's mark", kind))
        }
    }
}

/// A check a design declares: its name, the deliverable it belongs to, the program and its arguments, and where it is written. A check of a deliverable whose kind has a layer that runs checks runs before that layer accepts a result. The project's checks, and those of a kind with no such layer, as a workspace's, run when the job settles.
#[derive(Clone, Debug, PartialEq, Eq, fair_base::Leaf)]
pub struct DeclaredCheck {
    /// Its name.
    pub name: CheckName,
    /// The key of the deliverable it belongs to, the nearest whose scope holds its folder; none where it is the project's.
    pub of: Option<NodeKey>,
    /// The program.
    #[parts(text)]
    pub program: String,
    /// Its arguments, each one word as the program reads it.
    #[parts(text)]
    pub args: Vec<String>,
    /// Where it is written.
    pub at: Located,
}

/// A check as a design writes it: its node's path, the node, its folder, the program and its arguments, and where it is written. [`resolve`](crate::resolve) names it, or refuses the design check's name as a [`ReservedCheck`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenCheck {
    /// Its node's path, which names it.
    pub(crate) path: NodePath,
    /// Its node's key, where it has one.
    pub(crate) key: Option<NodeKey>,
    /// The node of the model that declares it.
    pub(crate) node: NodeRef,
    /// The folder it is written in.
    pub(crate) folder: FolderPath,
    /// The program.
    pub(crate) program: String,
    /// Its arguments.
    pub(crate) args: Vec<String>,
    /// Where it is written.
    pub(crate) at: Located,
}

/// A check a design declares under `design`, the design check's name, which no declared check takes, so no caller can run it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ReservedCheck {
    /// The node of the model that declares it.
    pub node: NodeRef,
}

fair_base::words!(ReservedCheck: crate::FindingCites {
    _ => [
        "this check takes `",
        text(fair_base::DESIGN_CHECK),
        "`, the design check's name, so no caller can run it; rename it",
    ],
});

impl WrittenCheck {
    /// The check its node's path `path` names, the node `node` keyed `key`,
    /// written in `folder` at `at`, whose value of the record of a check
    /// holds `fields`, each read by the field `roles` gives for it.
    ///
    /// # Errors
    /// A field holds no value of its type, which only a record the language
    /// left untyped holds.
    pub fn read<'m>(
        (path, key, node): (NodePath, Option<NodeKey>, NodeRef),
        folder: FolderPath,
        at: Located,
        fields: &ModelPartial<'m>,
        roles: &DeliverReads<'m>,
    ) -> Result<WrittenCheck, UnreadDeliverable> {
        let text = |value: &ModelValue<'_>| {
            value
                .raw()
                .optional_text()
                .flatten()
                .map(str::to_owned)
                .ok_or(UnreadDeliverable::Field)
        };
        let field =
            |field: Declared<'m, kind::Field>| fields.field(field).ok_or(UnreadDeliverable::Field);
        let program = text(&field(roles.fields.check_program)?)?;
        let args = field(roles.fields.check_args)?
            .members()
            .ok_or(UnreadDeliverable::Field)?;
        let args = args.iter().map(text).collect::<Result<Vec<String>, _>>()?;
        Ok(WrittenCheck {
            path,
            key,
            node,
            folder,
            program,
            args,
            at,
        })
    }
}
