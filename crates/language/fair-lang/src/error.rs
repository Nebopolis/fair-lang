//! Every error fair-lang returns, each reason typed. Every variant is built
//! here only, so no other crate words one.

use fair_base::{DeclaredCode, FolderPath, NodeKey, PartKey};
use fair_edit::{Error as EditError, Labelled};
use fair_names::standard::StdError;

use super::{NodeAt, TopicWord};

#[derive(Clone, PartialEq, Eq, Debug, fair_base::Is)]
#[is(on = Error)]
pub(crate) enum Failed {
    /// std does not read and declare clean, or lacks a declaration a reader
    /// knows by role.
    Std(StdError),
    /// A kind of finding above the language spells one code twice.
    TwoCodes(&'static DeclaredCode),
    /// A code above the language is spelled under a word one of the
    /// language's own kinds declares, where an `accept` of the word reads
    /// the language's kind.
    LanguageWord(&'static DeclaredCode),
    /// A code above the language is spelled under a word another kind
    /// above it declares, or a list given as one kind holds two words, so
    /// an `accept` of the word would cover two kinds.
    TwoWords(&'static DeclaredCode),
    /// The folder is no folder of the design.
    NoFolder(FolderPath),
    /// The words of a region, as given, name no node, section or folder of
    /// the design.
    NoRegion(String),
    /// A covering deliverable covers a part the design does not hold, as a
    /// deliverable of another design does.
    NoPart(PartKey),
    /// The node is no component.
    NotComponent(NodeAt),
    /// The node is no view laid out at a command.
    NotLaidOut(NodeAt),
    /// The view's value holds a form its layout's reader does not read.
    UnreadLayout(NodeAt, fair_sema::model::view::UnreadLayout),
    /// The check's ledger holds no row of the rule.
    NoRows(Labelled),
    /// The design before a change holds a node its ids table has no row of.
    BaseNotKeyed,
    /// A design of the two compared holds a node that could own any of several
    /// rows, so it has no key to be compared by.
    RowsInDoubt(Compares),
    /// The profile's filter matches no goal of the check.
    NoGoals(String),
    /// A read of nodes or folders names none.
    NoneNamed,
    /// The ledger ends before the row of a goal recorded.
    NoRow { decided: usize, recorded: usize },
    /// No node of the design has any of the keys.
    NoKeys(Vec<NodeKey>),
    /// The word names no part of the reference.
    NoTopic(TopicWord),
    /// The word names no count a read lists.
    NoListed(String),
    /// The design refuses an edit, or fmt writes nothing.
    Edit(EditError),
}

/// Which of two designs compared.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(crate) enum Compares {
    /// The one before the change.
    Before,
    /// The one after it.
    After,
}

impl Compares {
    /// The word for it beside the change.
    const fn words(self) -> &'static str {
        match self {
            Compares::Before => "before",
            Compares::After => "after",
        }
    }
}

/// Every error fair-lang returns: why the language does not load, or why a
/// read, a view or an edit of a design refuses.
#[derive(Clone, Debug, fair_base::SaidPhrase)]
pub struct Error(pub(crate) Failed);

impl Error {
    /// An edit refusal from `fair-edit`.
    pub(crate) fn edit(why: EditError) -> Error {
        Error(Failed::Edit(why))
    }
}

impl fair_base::Fails for Error {
    fn failure(&self) -> fair_base::Failure {
        fair_base::Failure::BROKEN
    }
}

// The words of each case, and the folder, node, key and rule they cite.
fair_base::error!(Error(Failed): crate::FindingCites {
    Failed::Std(why) => [source(why)],
    Failed::TwoCodes(code) => ["two declared codes are spelled ", text(code)],
    Failed::LanguageWord(code) => [
        "the declared code ",
        text(code),
        " is spelled under a word of the language's own kinds",
    ],
    Failed::TwoWords(code) => [
        "the declared code ",
        text(code),
        " is spelled under a word another kind declares",
    ],
    Failed::NoFolder(folder) => [cite(&fair_base::RepoDir::from(folder)), " is no folder of the design"],
    Failed::NoRegion(words) => ["`", text(words), "` names no node or folder of the design"],
    Failed::NoPart(part) => ["the design holds no ", text(part)],
    Failed::NotComponent(node) => [cite(&node.key), " is no component"],
    Failed::NotLaidOut(node) => [cite(&node.key), " is no view laid out at a command"],
    Failed::UnreadLayout(node, why) => ["the layout of ", cite(&node.key), " does not read: ", text(why)],
    Failed::BaseNotKeyed => ["the design before the change holds a node with no row in its ids table: run fmt on it first"],
    Failed::RowsInDoubt(of) => [
        "the design ", text(of.words()),
        " the change holds a node whose row in the ids table is in doubt: say which row it takes with settle first",
    ],
    Failed::NoRows(rule) => ["the check's ledger holds no row of ", then(rule)],
    Failed::NoGoals(filter) => ["`", text(filter), "` matches the file, line or node of no goal the check asks"],
    Failed::NoneNamed => ["no node or folder is named, so there is nothing to show"],
    Failed::NoRow { decided, recorded } => ["the checks decided ", text(decided), " goals, and none at place ", text(recorded)],
    Failed::NoKeys(keys) => ["no node of the design has the key ", each(keys, ", ", |key| [cite(key)])],
    Failed::NoTopic(topic) => ["`", text(topic), "` is no part of the reference"],
    Failed::NoListed(word) => ["`", text(word), "` is no count a read lists"],
    Failed::Edit(why) => [source(why)],
});
