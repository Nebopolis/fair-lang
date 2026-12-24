//! What a design declares, read through the core: the values a design
//! declares of a record, as a page's named value and a check are.

use fair_base::{Located, Name, NodeKey};
use fair_edit::Keyed;
use fair_interp::interp::interpreted::Interpreted;
use fair_sema::model::declared::{Declared, kind};
use fair_sema::model::value::{ModelNoValue, ModelPartial};

use crate::uses::Uses;

/// One value a design declares of a record, read into `R`, with its name
/// and where it is written.
#[derive(Clone, PartialEq, Eq, Debug)]
pub(crate) struct DeclaredValue<R> {
    /// Its name.
    pub name: Name,
    /// Where it is written.
    pub at: Located,
    /// Its node's key, where it has one.
    pub key: Option<NodeKey>,
    /// The node of the model it is.
    pub node: fair_syntax::NodeRef,
    /// The value, read.
    pub value: R,
}

/// A design's trees read with the key of each node and its model with
/// std's natives, which says what record a line is a value of.
pub(crate) struct Declares<'d> {
    pub keyed: &'d Keyed,
    pub within: &'d Interpreted,
    pub uses: &'d Uses,
}

impl<'d> Declares<'d> {
    /// Each value declared of `record` that `read` reads, with its name and
    /// where it is written, in file and line order.
    pub(crate) fn each<T>(
        &self,
        record: Declared<'d, kind::Record>,
        read: impl Fn(&ModelPartial<'d>) -> Option<T>,
    ) -> Vec<DeclaredValue<T>> {
        // Keep partial records so callers can read whichever fields
        // computed whole.
        self.placed(record, |value| value.ok().and_then(|fields| read(&fields)))
    }

    /// Each value declared of `record` that has no value at all, with why,
    /// as [`Declares::each`] places it.
    pub(crate) fn unread(
        &self,
        record: Declared<'d, kind::Record>,
    ) -> Vec<DeclaredValue<ModelNoValue<'d>>> {
        self.placed(record, Result::err)
    }

    fn placed<T>(
        &self,
        record: Declared<'d, kind::Record>,
        read: impl Fn(Result<ModelPartial<'d>, ModelNoValue<'d>>) -> Option<T>,
    ) -> Vec<DeclaredValue<T>> {
        let mut found: Vec<DeclaredValue<T>> = Vec::new();
        for (symbol, value) in self.within.declared_values(record) {
            let Some(node) = symbol.at() else {
                continue;
            };
            if self.keyed.sheet(node.file).is_none() {
                continue;
            }
            let Some(at) =
                (self.keyed.parsed().span(node)).and_then(|line| self.keyed.located(line))
            else {
                continue;
            };
            let Some(value) = read(value) else {
                continue;
            };
            found.push(DeclaredValue {
                name: symbol.name().clone(),
                at,
                key: self.keyed.key_of(node),
                node,
                value,
            });
        }
        found.sort_by(|a, b| a.at.cmp(&b.at));
        found
    }
}
