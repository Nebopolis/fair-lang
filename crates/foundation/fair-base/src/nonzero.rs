//! Rust's named nonzero integers, shared by the code reader and the language.

/// A Rust integer alias in `std::num` or `core::num`, by its exact name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, crate::Variants)]
#[variants(spelled(what = "nonzero integer alias"))]
pub enum NonZeroInt {
    /// A nonzero `u8`.
    #[variants(name = "NonZeroU8")]
    U8,
    /// A nonzero `u16`.
    #[variants(name = "NonZeroU16")]
    U16,
    /// A nonzero `u32`.
    #[variants(name = "NonZeroU32")]
    U32,
    /// A nonzero `u64`.
    #[variants(name = "NonZeroU64")]
    U64,
    /// A nonzero `u128`.
    #[variants(name = "NonZeroU128")]
    U128,
    /// A nonzero `usize`.
    #[variants(name = "NonZeroUsize")]
    Usize,
    /// A nonzero `i8`.
    #[variants(name = "NonZeroI8")]
    I8,
    /// A nonzero `i16`.
    #[variants(name = "NonZeroI16")]
    I16,
    /// A nonzero `i32`.
    #[variants(name = "NonZeroI32")]
    I32,
    /// A nonzero `i64`.
    #[variants(name = "NonZeroI64")]
    I64,
    /// A nonzero `i128`.
    #[variants(name = "NonZeroI128")]
    I128,
    /// A nonzero `isize`.
    #[variants(name = "NonZeroIsize")]
    Isize,
}
