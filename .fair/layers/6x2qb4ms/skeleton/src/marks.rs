//! Roles by mark: a declaration of std the checker knows by what it is for
//! carries `given <word>`, and a closed list of roles, each a word, finds
//! the declarations that carry its words. The marks are syntax, collected by
//! the declaring walk before any name settles.

use std::any::{Any, TypeId};
use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, PoisonError};

use fair_base::{Cited, CitedText, Name};
use fair_lang_base::{Diagnosed, Diags, Reported, Span, error_code};
use fair_lang_derive::Role;
use fair_syntax::NodeRef;

use crate::codes::NamesCode;
use crate::standard::StdError;
use crate::symbols::{Group, Sym, SymbolKind};

/// One word of a vocabulary: the kind of declaration that carries it, whether
/// many do, and whether none need.
#[derive(Clone, Copy, Debug)]
pub struct Word {
    spelling: &'static str,
    kind: SymbolKind,
    many: bool,
    optional: bool,
}

impl Word {
    /// The word `spelling`, carried by declarations of `kind`.
    #[must_use]
    pub const fn new(spelling: &'static str, kind: SymbolKind, many: bool, optional: bool) -> Word {
        todo!()
    }

    /// The word as a design writes it.
    #[must_use]
    pub(crate) const fn spelled(self) -> &'static str {
        todo!()
    }
}

/// The words of one vocabulary.
#[derive(Clone, Copy, Debug)]
pub struct Words(&'static [Word]);

impl Words {
    /// The words `words`.
    #[must_use]
    pub const fn new(words: &'static [Word]) -> Words {
        todo!()
    }

    /// Each word.
    pub(crate) fn each(self) -> impl Iterator<Item = Word> {
        todo!()
    }

    /// The word spelled `word`, where the vocabulary has it.
    #[must_use]
    pub(crate) fn find(self, word: &str) -> Option<Word> {
        todo!()
    }
}

/// The records of std a written name, a kind of node and a member are.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Role)]
#[role(record)]
pub enum NameRole {
    /// `NAME`: a node by its name.
    Name,
    /// `KIND`: a node of a kind.
    Kind,
    /// `member`: a member of a record or an enum.
    Member,
}

/// A closed list of roles a stage reads std's declarations by. Derived: each
/// variant's word is its name in snake case, and its attribute gives the
/// kind of declaration that fills it, whether one or many do, and whether it
/// is optional. A required role is read only while std is read.
pub trait Role: Copy + Ord + fmt::Debug + Send + Sync + 'static {
    /// Every word of the list.
    const WORDS: Words;

    /// Every role of the list, in the order of its words.
    const ALL: &'static [Self];

    /// The role's word.
    fn word(self) -> &'static str;
}

/// A [`Role`] whose every variant is required and filled by declarations of
/// one kind `Id`. Derived when every variant shares one kind and none is
/// optional or many.
pub trait UniformRole: Role {
    /// The typed symbol id of every variant of this vocabulary.
    type Id: Group;
}

/// The backing maps of a [`Given<R>`], built once per [`Marks`] and shared.
#[derive(Debug)]
struct GivenTable<R: Role> {
    found: BTreeMap<R, Vec<Sym>>,
    roles: BTreeMap<Sym, R>,
}

/// The declarations that fill each role of `R`. Cheap to clone: shares the
/// maps built once per std layer.
#[derive(Clone, Debug)]
pub struct Given<R: Role>(Arc<GivenTable<R>>);

impl<R: Role> Diagnosed for Given<R> {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {
        todo!()
    }
}

impl<R: Role> Given<R> {
    /// The role the declaration `of` fills, where it fills one.
    #[must_use]
    pub fn role(&self, of: Sym) -> Option<R> {
        todo!()
    }

    /// The first declaration that fills `role`.
    fn one(&self, role: R) -> Option<Sym> {
        todo!()
    }

    /// The first declaration that fills `role`, as the kind `V`.
    fn id<V: Group>(&self, role: R) -> Option<V> {
        todo!()
    }

    /// The first declaration that fills the required role `role`, for
    /// `#[derive(Role)]`-generated typed readers.
    #[doc(hidden)]
    #[must_use]
    pub fn read_one<V: Group>(&self, role: R) -> V {
        todo!()
    }

    /// The first declaration that fills the optional role `role`, for
    /// `#[derive(Role)]`-generated typed readers.
    #[doc(hidden)]
    #[must_use]
    pub fn read_opt<V: Group>(&self, role: R) -> Option<V> {
        todo!()
    }

    /// Each declaration that fills `role`, as `V`, for
    /// `#[derive(Role)]`-generated typed readers.
    #[doc(hidden)]
    pub fn read_each<'a, V: Group + 'a>(&'a self, role: R) -> impl Iterator<Item = V> + 'a {
        todo!()
    }
}

impl<R: UniformRole> Given<R> {
    /// The first declaration that fills the required role `role`, of the
    /// kind its vocabulary names: `Marks::given` refused a `Given` that lacks it.
    #[must_use]
    pub fn required(&self, role: R) -> R::Id {
        todo!()
    }

    /// Each declaration that fills `role`, of the kind its vocabulary names.
    pub fn each(&self, role: R) -> impl Iterator<Item = R::Id> + '_ {
        todo!()
    }
}

/// Cached [`GivenTable`] maps keyed by role `TypeId`, so each vocabulary is
/// built at most once per std layer.
#[derive(Default)]
struct GivenCache(Mutex<BTreeMap<TypeId, Arc<dyn Any + Send + Sync>>>);

impl fmt::Debug for GivenCache {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

impl GivenCache {
    fn get<R: Role>(&self) -> Option<Given<R>> {
        todo!()
    }

    fn insert<R: Role>(&self, table: GivenTable<R>) -> Given<R> {
        todo!()
    }
}

/// What a declaration carries: the word of its `given`, and where it is written.
#[derive(Clone, Debug)]
struct Mark {
    word: Box<str>,
    at: NodeRef,
}

/// The `given <word>` marks of std's files.
#[derive(Debug, Default)]
pub(crate) struct Marks {
    marked: BTreeMap<Sym, Mark>,
    /// The declarations that carry each word, in the order marked.
    by_word: BTreeMap<Box<str>, Vec<Sym>>,
    /// A mark of a declaration that already carried one.
    again: Vec<(Sym, Mark)>,
    /// Per-vocabulary `Given<R>` tables built once on demand.
    given: GivenCache,
}

impl Diagnosed for Marks {
    fn diags<'a>(&'a self, _: &mut Diags<'a>) {
        todo!()
    }
}

impl Marks {
    /// Takes `word`, written at `at`, as a mark of `sym`.
    pub(crate) fn insert(&mut self, sym: Sym, word: &Name, at: NodeRef) {
        todo!()
    }

    /// The declarations that carry `word`.
    pub(crate) fn syms(&self, word: &str) -> &[Sym] {
        todo!()
    }

    /// The declarations that carry `word` and are of `kind`, which an
    /// optional word may lack.
    ///
    /// # Errors
    /// No declaration of `kind` carries `word`, and it is not optional.
    pub(crate) fn marked(
        &self,
        word: &'static str,
        kind: SymbolKind,
        optional: bool,
    ) -> Result<Vec<Sym>, StdError> {
        todo!()
    }

    /// The declarations of its word's kind that fill each role of `R`, built
    /// once per std layer and shared across every reader and design over it.
    ///
    /// # Errors
    /// A required role no declaration of its word's kind fills.
    pub(crate) fn given<R: Role>(&self) -> Result<Given<R>, StdError> {
        todo!()
    }

    /// Every fault of the marks `own` holds against the vocabularies `all`: a
    /// word none claims or two claim, a declaration of the wrong kind, a
    /// declaration marked twice, and a role of one declaration filled by
    /// another too.
    pub(crate) fn faults(
        &self,
        all: &[Words],
        own: impl Fn(NodeRef) -> bool,
        span: impl Fn(NodeRef) -> Span,
    ) -> Vec<Reported> {
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use super::*;

    /// A vocabulary whose `Ord` runs against its words.
    #[derive(Clone, Copy, PartialEq, Eq, Debug, Role)]
    #[role(record)]
    enum Backwards {
        First,
        Second,
    }

    impl Backwards {
        const fn rank(self) -> u8 {
            todo!()
        }
    }

    impl Ord for Backwards {
        fn cmp(&self, other: &Self) -> Ordering {
            todo!()
        }
    }

    impl PartialOrd for Backwards {
        fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
            todo!()
        }
    }

    #[test]
    fn roles_come_in_the_order_of_the_words_whatever_their_ord() {
        todo!()
    }
}
