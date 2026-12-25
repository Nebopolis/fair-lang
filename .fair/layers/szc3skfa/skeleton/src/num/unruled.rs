//! Why an operator gives nothing for its operands, sealed.

use fair_base::{Cited, CitedText};
use fair_lang_base::Diagnosed;

/// Why an operator gives nothing for its operands.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub struct NoRule(pub(crate) NoRuleKind);

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Diagnosed)]
pub(crate) enum NoRuleKind {
    /// Two quantities of different units.
    Units,
    /// A moment where the operator takes none: two moments added, a
    /// moment scaled, negated or taken from a span.
    Moment,
    /// A product or quotient that would be of a unit no design names.
    Dimension,
    /// The kinds are not ones the operator joins: a quantity or a span
    /// with a bare number, or a quantity with a span or a moment.
    Kinds,
}

impl NoRule {
    /// Why, as a message ends.
    #[must_use]
    pub fn said(self) -> CitedText<Cited> {
        todo!()
    }
}
