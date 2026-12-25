//! Every error fair-deliver returns.

use fair_base::Name;

use crate::{KindName, LayerName};

/// Every error fair-deliver returns: why a kind, or a set of kinds, does
/// not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error(pub(crate) Failed);

/// Why a kind, or a set of kinds, does not read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Failed {
    /// A kind declares a field twice.
    FieldTwice {
        /// The kind.
        kind: KindName,
        /// The field.
        field: Name,
    },
    /// A grouping kind groups a kind the set does not hold.
    Groups {
        /// The grouping kind.
        kind: KindName,
        /// The name of the kind it groups.
        of: KindName,
    },
    /// Two kinds take one name.
    TwoKinds(KindName),
    /// Two layers of the kinds take one name.
    TwoLayers(LayerName),
}

// The words of each case, and the layer and check names they cite.
fair_base::error!(Error(Failed): crate::FindingCites {
    Failed::FieldTwice { kind, field } => ["the kind ", text(kind), " declares the field `", text(field.as_str()), "` twice"],
    Failed::Groups { kind, of } => ["the kind ", text(kind), " groups the kind `", text(of), "`, which is not in use"],
    Failed::TwoKinds(kind) => ["two kinds take the name ", text(kind)],
    Failed::TwoLayers(layer) => ["two layers take the name ", cite(layer)],
});
