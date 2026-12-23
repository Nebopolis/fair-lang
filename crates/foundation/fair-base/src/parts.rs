//! What only follows a type's fields: the parts of one kind a value holds.
//! The derive `Parts` writes the walk from the fields, each field through its
//! own type's impl. `Leaf` says once, on a type, that it holds no part, and
//! its derive checks that each field holds none. Text is walked only where a
//! field says it is text with `#[parts(text)]`, so an id that text can spell
//! cannot hide in it. The containers and leaves fields are built of take every
//! walk in `walk`, from one list.

/// A value that holds parts of the kind `P`, directly or through its fields.
///
/// `#[derive(Parts)]` walks every field, including bare generic type
/// parameters:
///
/// ```
/// use fair_base::Parts;
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// struct Id(u32);
///
/// impl Parts<Id> for Id {
///     fn parts(&self, each: &mut dyn FnMut(Id)) {
///         each(*self);
///     }
/// }
///
/// #[derive(Parts)]
/// struct Pair<A, B> {
///     first: A,
///     second: B,
/// }
///
/// let pair = Pair { first: Id(1), second: Id(2) };
/// assert_eq!(pair.all_parts(), vec![Id(1), Id(2)]);
/// ```
///
/// A versioned type opts into skipping bare fields of its version parameter
/// with `#[parts(version = V)]`:
///
/// ```
/// use fair_base::Parts;
///
/// #[derive(Clone, Copy, Debug, PartialEq, Eq)]
/// struct Id(u32);
///
/// impl Parts<Id> for Id {
///     fn parts(&self, each: &mut dyn FnMut(Id)) {
///         each(*self);
///     }
/// }
///
/// struct NoParts;
///
/// #[derive(Parts)]
/// #[parts(version = V)]
/// struct Versioned<T, V> {
///     item: T,
///     version: V,
/// }
///
/// let value = Versioned { item: Id(7), version: NoParts };
/// assert_eq!(value.all_parts(), vec![Id(7)]);
/// ```
///
/// Naming a parameter `#[parts(version = ...)]` that the type does not declare
/// fails to compile:
///
/// ```compile_fail
/// use fair_base::Parts;
///
/// #[derive(Parts)]
/// #[parts(version = Missing)]
/// struct Bad<T>(T);
/// ```
pub trait Parts<P> {
    /// Gives each part to `each`, in the order of the fields.
    fn parts(&self, each: &mut dyn FnMut(P));

    /// Every part, in the order of the fields.
    fn all_parts(&self) -> Vec<P> {
        let mut all = Vec::new();
        self.parts(&mut |part| all.push(part));
        all
    }
}

/// A value that holds no part of any kind, though it may be text that
/// spells an id. A field of a derive is of such a type when it is marked
/// `#[parts(text)]`, and the walk gives nothing of it.
pub trait Text {}

/// A value that holds no part of any kind and no text that is not marked
/// as text. `#[derive(Leaf)]` implements it where each field is a leaf, or
/// text marked `#[parts(text)]`.
///
/// Container-level `#[parts(...)]` attributes are rejected on `Leaf`:
///
/// ```compile_fail
/// use fair_base::Leaf;
///
/// #[derive(Leaf)]
/// #[parts(version = T)]
/// struct Bad<T>(T);
/// ```
pub trait Leaf: Text {}
