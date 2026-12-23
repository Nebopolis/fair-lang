//! The stage after modelling: a design's interpretation bound to its resolved
//! deliverables as one coherent owner.

use std::sync::Arc;

use fair_interp::interp::interpreted::Interpreted;
use fair_interp::library::Delivered;

use crate::Deliverables;

/// A design after its deliverables are resolved: the one owner of the
/// post-modelling stage. Its interpretation is always constructed over the
/// exact deliverables it holds, so checks read the interpretation and
/// deliverables through one value rather than a second path.
#[derive(Debug)]
pub struct DeliveredDesign {
    interpreted: Interpreted,
    deliverables: Arc<Deliverables>,
}

impl DeliveredDesign {
    /// Binds a design's bare interpretation `bare` to its resolved
    /// `deliverables`, building the delivered interpretation once over
    /// `deliverables`.
    #[must_use]
    pub fn new(bare: &Interpreted, deliverables: Arc<Deliverables>) -> DeliveredDesign {
        let delivered: Arc<dyn Delivered> = Arc::clone(&deliverables) as Arc<dyn Delivered>;
        let interpreted = Interpreted::design(bare, delivered);
        DeliveredDesign {
            interpreted,
            deliverables,
        }
    }

    /// The interpretation bound to [`DeliveredDesign::deliverables`].
    #[must_use]
    pub fn interpreted(&self) -> &Interpreted {
        &self.interpreted
    }

    /// The resolved deliverables of the design.
    #[must_use]
    pub fn deliverables(&self) -> &Deliverables {
        &self.deliverables
    }
}
