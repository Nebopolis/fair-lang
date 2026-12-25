//! The event patterns a rule's `when` is written as. A rule's occasion is
//! an expression, so a pattern is written as a construction, `load { full =
//! true }`. Each construction among the disjuncts of a rule's `when` is
//! refined, when the file is read, into the pattern it is written as, and
//! the pattern is kept in a table beside the nodes, keyed by the
//! construction. A construction that is not an occasion holds no `@f`.

use std::collections::{BTreeMap, BTreeSet};

use fair_base::{CitedText, Name};
use fair_lang_base::{Diagnosed, Diags, FileId, Id, Reported, Span, error_code};

use crate::ParseCode;
use crate::expression::{
    BuildHead, Built, CollectionKind, Construct, Expr, ExprKind, Item, ItemIs, exprs,
};
use crate::forms::RuleDecl;
use crate::handle::{Node, Tree};
use crate::member::Path;
use crate::ops::Prefixing;
use crate::pattern::{
    FieldIs, FieldPat, FieldPatIs, FieldPats, ListPat, NamedPat, NumPat, Pat, PatIs, PatSign,
    Signed,
};
use crate::store::{Store, Stored};
use crate::tree::{Grows, Holds, Many, Nodes};
use crate::walk::{Visit, Walk};

/// What an occasion's fields take.
const FIELDS: &str = "an occasion's fields take `f = v`, where `v` is a name, a truth, a number, a text, `none`, a construction, a set or a list, or `@f`";

/// What a construction that is no occasion says of `@f`.
const BOUND: &str = "`@f` binds a field only in an event pattern, a construction among the disjuncts of a rule's `when`";

/// The patterns the constructions of a file's rules are written as, and
/// the errors of those that read as none.
#[derive(Clone, Debug, Default)]
pub(crate) struct Occasions {
    /// The pattern each construction among the disjuncts of a rule's
    /// `when` is written as.
    pats: BTreeMap<Id<Expr>, Id<Pat>>,
    /// Each construction among the disjuncts of a rule's `when` whose
    /// fields read as no pattern, with the first error of its fields and,
    /// where it binds no `@f`, its head: one that binds an `@f` is an
    /// occasion whatever its head, and one that binds none is where its
    /// head is an event.
    unread: BTreeMap<Id<Expr>, (Option<Id<Expr>>, Reported)>,
    /// Each `@f` an occasion took, whether or not its pattern read.
    consumed: BTreeSet<Id<Name>>,
    faults: Vec<Reported>,
}

impl Diagnosed for Occasions {
    fn diags<'a>(&'a self, into: &mut Diags<'a>) {
        todo!()
    }
}

impl Occasions {
    /// The pattern the construction `expr` is written as.
    pub(crate) fn pat(&self, expr: Id<Expr>) -> Option<Id<Pat>> {
        todo!()
    }

    /// The first error of the fields of the construction `expr`, which
    /// read as no pattern, with its head where it binds no `@f`.
    pub(crate) fn unread(&self, expr: Id<Expr>) -> Option<(Option<Id<Expr>>, &Reported)> {
        todo!()
    }
}

impl Store {
    /// Refines each construction among the disjuncts of a rule's `when`
    /// into its pattern, and reports each `@f` outside one.
    pub(crate) fn refine_occasions(&mut self, file: FileId) {
        todo!()
    }
}

/// The construction `kind` is, where it is one.
fn construction(kind: &ExprKind) -> Option<&Construct<BuildHead>> {
    todo!()
}

struct Refining<'s> {
    store: &'s mut Store,
    table: Occasions,
}

impl Refining<'_> {
    fn span<T>(&self, id: Id<T>) -> Option<Span>
    where
        Store: Holds<T>,
    {
        todo!()
    }

    fn fault(&mut self, at: Option<Span>, what: &str) {
        todo!()
    }

    /// A pattern read from where the expression `like` stands.
    fn alloc(&mut self, is: PatIs, like: Id<Expr>) -> Id<Pat> {
        todo!()
    }

    /// Refines the construction `expr` among a rule's disjuncts. One that
    /// does not read as a pattern keeps its first error for its reader: one
    /// that binds an `@f` is refused with it, and one that binds none is
    /// where its head is an event, and otherwise stays an expression, as an
    /// op written with its inputs' names is.
    fn top(&mut self, expr: Id<Expr>) {
        todo!()
    }

    /// The pattern the construction `expr` is written as, where it is a
    /// construction whose items all read.
    fn construct(&mut self, expr: Id<Expr>) -> Option<Id<Pat>> {
        todo!()
    }

    /// The pattern the value `expr` of a field is read as.
    fn value(&mut self, expr: Id<Expr>) -> Option<Id<Pat>> {
        todo!()
    }

    /// The pattern of a number written negated, `-1`; none for any other
    /// prefix.
    fn negative(&self, prefix: &exprs::Prefix) -> Option<PatIs> {
        todo!()
    }

    fn number(sign: Option<PatSign>, number: crate::token::Num) -> PatIs {
        todo!()
    }

    /// Reports each `@f` of every construction in the file that no
    /// occasion took: one scan over all the items the store holds.
    fn report_strays(&mut self) {
        todo!()
    }
}

/// A visit that finds each `@f` an occasion did not take.
struct Strays<'c> {
    consumed: &'c BTreeSet<Id<Name>>,
    found: Vec<Id<Name>>,
}

impl Visit for Strays<'_> {
    fn node<T: Stored + Walk + Clone>(&mut self, _: &mut Id<T>) {
        todo!()
    }

    fn item(&mut self, item: &mut Item) {
        todo!()
    }
}
