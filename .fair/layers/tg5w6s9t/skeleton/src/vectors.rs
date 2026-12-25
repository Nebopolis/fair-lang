//! Deterministic concrete vector synthesis facade on [`Design`], backed by `fair-interp`.

use fair_base::NodeKey;
use fair_interp::vectors::{VectorHooks, synthesize_vectors};
use fair_syntax::NodeRef;

pub use fair_interp::vectors::{
    CandidateCall, DesignRatio, FixedValue, SynthesizedVector, ValueForm,
};

use crate::Design;

struct DesignVectorHooks<'a>(&'a Design);

impl VectorHooks for DesignVectorHooks<'_> {
    fn keyed(&self, at: NodeRef) -> Option<NodeKey> {
        todo!()
    }

    fn is_trivial_const_fn(&self, key: NodeKey) -> bool {
        todo!()
    }

    fn whole_source(&self, key: NodeKey) -> Option<&str> {
        todo!()
    }

    fn reads_under(&self, key: NodeKey) -> Vec<NodeKey> {
        todo!()
    }

    fn expression(&self, at: NodeRef) -> Option<String> {
        todo!()
    }
}

impl Design {
    /// Deterministically synthesizes concrete verification vectors for every pure `pub const`,
    /// parameterized pure `pub fn`, and pure `pub` inherent `op` on a `pub record` or `pub enum`
    /// declared in this design.
    #[must_use]
    pub fn synthesize_vectors(&self) -> Vec<SynthesizedVector> {
        todo!()
    }
}
