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
        self.faults.diags(into);
    }
}

impl Occasions {
    /// The pattern the construction `expr` is written as.
    pub(crate) fn pat(&self, expr: Id<Expr>) -> Option<Id<Pat>> {
        self.pats.get(&expr).copied()
    }

    /// The first error of the fields of the construction `expr`, which
    /// read as no pattern, with its head where it binds no `@f`.
    pub(crate) fn unread(&self, expr: Id<Expr>) -> Option<(Option<Id<Expr>>, &Reported)> {
        let (head, why) = self.unread.get(&expr)?;
        Some((*head, why))
    }
}

impl Store {
    /// Refines each construction among the disjuncts of a rule's `when`
    /// into its pattern, and reports each `@f` outside one.
    pub(crate) fn refine_occasions(&mut self, file: FileId) {
        let whens: Vec<Id<Expr>> = self
            .each::<RuleDecl>()
            .filter_map(|(_, rule)| rule.head.as_ref().ok()?.when)
            .collect();
        let tree = Tree::new(self, file);
        let tops: Vec<Id<Expr>> = whens
            .into_iter()
            .flat_map(|when| tree.node(when).conjuncts())
            .flat_map(Node::disjuncts)
            .map(|disjunct| disjunct.place().slot)
            .collect();
        let mut refining = Refining {
            store: self,
            table: Occasions::default(),
        };
        for top in tops {
            refining.top(top);
        }
        refining.report_strays();
        let table = refining.table;
        self.occasions = table;
    }
}

/// The construction `kind` is, where it is one.
fn construction(kind: &ExprKind) -> Option<&Construct<BuildHead>> {
    match kind {
        ExprKind::Build(built) => Some(built),
        ExprKind::Name(_)
        | ExprKind::None
        | ExprKind::Truth(_)
        | ExprKind::Number(_)
        | ExprKind::Text(_)
        | ExprKind::Collection(_)
        | ExprKind::Map(_)
        | ExprKind::Tuple(_)
        | ExprKind::Refine(_)
        | ExprKind::Field(_)
        | ExprKind::TupleIndex(_)
        | ExprKind::Prime(_)
        | ExprKind::Optional(_)
        | ExprKind::Apply(_)
        | ExprKind::Call(_)
        | ExprKind::Prefix(_)
        | ExprKind::Within(_)
        | ExprKind::Infix(_)
        | ExprKind::Is(_)
        | ExprKind::Binder(_)
        | ExprKind::Keyed(_)
        | ExprKind::Ordered(_)
        | ExprKind::The(_)
        | ExprKind::Match(_) => None,
    }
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
        let nodes: &Nodes<T> = self.store.nodes();
        nodes.origin(id).span()
    }

    fn fault(&mut self, at: Option<Span>, what: &str) {
        if let Some(at) = at {
            self.table.faults.push(Reported::new(
                error_code!(ParseCode::Syntax),
                at,
                CitedText::new().text(what).into(),
            ));
        }
    }

    /// A pattern read from where the expression `like` stands.
    fn alloc(&mut self, is: PatIs, like: Id<Expr>) -> Id<Pat> {
        let origin = {
            let nodes: &Nodes<Expr> = self.store.nodes();
            nodes.origin(like)
        };
        let pats: &mut Nodes<Pat> = self.store.nodes_mut();
        pats.alloc(Pat(is), origin)
    }

    /// Refines the construction `expr` among a rule's disjuncts. One that
    /// does not read as a pattern keeps its first error for its reader: one
    /// that binds an `@f` is refused with it, and one that binds none is
    /// where its head is an event, and otherwise stays an expression, as an
    /// op written with its inputs' names is.
    fn top(&mut self, expr: Id<Expr>) {
        let (faults, consumed) = (self.table.faults.len(), self.table.consumed.clone());
        if let Some(pat) = self.construct(expr) {
            self.table.pats.insert(expr, pat);
            return;
        }
        let Some(built) = construction(&self.store.get(expr).0) else {
            return;
        };
        let binds = (built.items.iter()).any(|noted| matches!(noted.is.0, ItemIs::Bound(_)));
        let head = match (binds, built.head.0) {
            (false, Built::Named(head)) => Some(head),
            (true, _) | (false, Built::Asked) => None,
        };
        if faults >= self.table.faults.len() {
            return;
        }
        let why = self.table.faults.remove(faults);
        if !binds {
            self.table.faults.truncate(faults);
            self.table.consumed = consumed;
        }
        if binds || head.is_some() {
            self.table.unread.insert(expr, (head, why));
        }
    }

    /// The pattern the construction `expr` is written as, where it is a
    /// construction whose items all read.
    fn construct(&mut self, expr: Id<Expr>) -> Option<Id<Pat>> {
        let built = construction(&self.store.get(expr).0)?.clone();
        let mut fields = Vec::new();
        let mut read = true;
        for noted in &built.items {
            match &noted.is.0 {
                ItemIs::Field(given) => match self.value(given.value) {
                    Some(pat) => fields.push(FieldPat(FieldPatIs::Is(FieldIs {
                        name: given.name,
                        pat,
                    }))),
                    None => read = false,
                },
                ItemIs::Bound(name) => {
                    self.table.consumed.insert(*name);
                    fields.push(FieldPat(FieldPatIs::Bind(*name)));
                }
                ItemIs::Pun(name) => {
                    let at = self.span(*name);
                    self.fault(at, FIELDS);
                    read = false;
                }
                ItemIs::Spread(of) => {
                    let at = self.span(*of);
                    self.fault(at, FIELDS);
                    read = false;
                }
            }
        }
        let path = match built.head.0 {
            Built::Named(head) => Path::of_expr(self.store, head),
            Built::Asked => None,
        };
        let Some(path) = path else {
            let at = self.span(expr);
            self.fault(at, "an occasion's event is written as a name or a path");
            return None;
        };
        read.then(|| {
            let named = NamedPat {
                path,
                fields: Some(FieldPats { fields, etc: None }),
            };
            self.alloc(PatIs::Named(named), expr)
        })
    }

    /// The pattern the value `expr` of a field is read as.
    fn value(&mut self, expr: Id<Expr>) -> Option<Id<Pat>> {
        let kind = self.store.get(expr).0.clone();
        let is = match kind {
            ExprKind::Name(_) | ExprKind::Field(_) => Path::of_expr(self.store, expr)
                .map(|path| PatIs::Named(NamedPat { path, fields: None })),
            ExprKind::Truth(truth) => Some(PatIs::Truth(truth)),
            ExprKind::None => Some(PatIs::None),
            ExprKind::Number(number) => Some(Self::number(None, number)),
            ExprKind::Prefix(prefix) => self.negative(&prefix),
            ExprKind::Text(text) => text.whole().map(PatIs::Text),
            ExprKind::Build(_) => return self.construct(expr),
            ExprKind::Collection(collection) => {
                let pats: Vec<Option<Id<Pat>>> = collection
                    .items
                    .iter()
                    .map(|item| self.value(*item))
                    .collect();
                let pats: Option<Vec<Id<Pat>>> = pats.into_iter().collect();
                match collection.kind {
                    CollectionKind::Set => pats.and_then(Many::from_vec).map(PatIs::Set),
                    CollectionKind::List => {
                        pats.map(|items| PatIs::List(ListPat { items, rest: None }))
                    }
                }
            }
            ExprKind::Tuple(tuple) => {
                let pats: Option<Vec<Id<Pat>>> =
                    tuple.items.iter().map(|item| self.value(*item)).collect();
                pats.map(|items| PatIs::Tuple(crate::pattern::TuplePat { items }))
            }
            ExprKind::Map(_)
            | ExprKind::TupleIndex(_)
            | ExprKind::Refine(_)
            | ExprKind::Prime(_)
            | ExprKind::Optional(_)
            | ExprKind::Apply(_)
            | ExprKind::Call(_)
            | ExprKind::Within(_)
            | ExprKind::Infix(_)
            | ExprKind::Is(_)
            | ExprKind::Binder(_)
            | ExprKind::Keyed(_)
            | ExprKind::Ordered(_)
            | ExprKind::The(_)
            | ExprKind::Match(_) => None,
        };
        if let Some(is) = is {
            return Some(self.alloc(is, expr));
        }
        let at = self.span(expr);
        self.fault(at, FIELDS);
        None
    }

    /// The pattern of a number written negated, `-1`; none for any other
    /// prefix.
    fn negative(&self, prefix: &exprs::Prefix) -> Option<PatIs> {
        if !matches!(prefix.op.0, Prefixing::Neg) {
            return None;
        }
        match &self.store.get(prefix.of).0 {
            ExprKind::Number(number) => Some(Self::number(Some(PatSign::Minus), *number)),
            ExprKind::Name(_)
            | ExprKind::None
            | ExprKind::Truth(_)
            | ExprKind::Text(_)
            | ExprKind::Collection(_)
            | ExprKind::Map(_)
            | ExprKind::Tuple(_)
            | ExprKind::Refine(_)
            | ExprKind::Field(_)
            | ExprKind::TupleIndex(_)
            | ExprKind::Prime(_)
            | ExprKind::Optional(_)
            | ExprKind::Apply(_)
            | ExprKind::Call(_)
            | ExprKind::Build(_)
            | ExprKind::Prefix(_)
            | ExprKind::Within(_)
            | ExprKind::Infix(_)
            | ExprKind::Is(_)
            | ExprKind::Binder(_)
            | ExprKind::Keyed(_)
            | ExprKind::Ordered(_)
            | ExprKind::The(_)
            | ExprKind::Match(_) => None,
        }
    }

    fn number(sign: Option<PatSign>, number: crate::token::Num) -> PatIs {
        PatIs::Number(NumPat {
            low: Signed { sign, number },
            high: None,
        })
    }

    /// Reports each `@f` of every construction in the file that no
    /// occasion took: one scan over all the items the store holds.
    fn report_strays(&mut self) {
        let mut strays = Strays {
            consumed: &self.table.consumed,
            found: Vec::new(),
        };
        self.store.walk_all(&mut strays);
        let found = strays.found;
        for name in found {
            let at = self.span(name);
            self.fault(at, BOUND);
        }
    }
}

/// A visit that finds each `@f` an occasion did not take.
struct Strays<'c> {
    consumed: &'c BTreeSet<Id<Name>>,
    found: Vec<Id<Name>>,
}

impl Visit for Strays<'_> {
    fn node<T: Stored + Walk + Clone>(&mut self, _: &mut Id<T>) {}

    fn item(&mut self, item: &mut Item) {
        if let ItemIs::Bound(name) = &item.0
            && !self.consumed.contains(name)
        {
            self.found.push(*name);
        }
    }
}
