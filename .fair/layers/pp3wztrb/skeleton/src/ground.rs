//! What a design's tables stand on.

use std::fmt;

/// What a model's table `T` is: for a design's model the table it stands on,
/// std's last layer of it, after every stage of std read it. Implemented by
/// `Modelled`. Names read it as `Ground<DeclaredFiles>`, types as
/// `Ground<SignedFiles>`, which a reader of a model's values reads the model's
/// types by; each hands back the lower crate's own finished container and does
/// no work.
pub trait Ground<T: ?Sized>: Send + Sync + fmt::Debug + 'static {
    /// The model's `T`.
    fn ground(&self) -> &T;
}
