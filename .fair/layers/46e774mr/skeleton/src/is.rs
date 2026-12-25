//! A type that stands for one variant of an enum, so that each variant's
//! facts live in one place: the variant's own type.

/// A type that stands for one variant of the enum `E`.
///
/// `#[derive(Is)]` with `#[is(facts = Facts)]` implements it for each
/// variant's type and writes the one dispatch from a value to its type, and
/// `#[facts(of = E)]` on `Facts` gives `E` an accessor for each fact, which
/// reaches as far as `E` does, so the trait itself may stay private to the
/// crate:
///
/// ```
/// use fair_base::{Is, facts};
///
/// #[derive(Clone, Copy, Is)]
/// #[is(facts = LayerFacts)]
/// pub enum Layer {
///     Bodies,
///     Reader,
/// }
///
/// /// What each layer states.
/// #[facts(of = Layer)]
/// pub(crate) trait LayerFacts: Is<Layer> {
///     /// Whether it writes code.
///     const CODE: bool;
///     /// The tile it runs under.
///     fn tile(prefix: &str) -> String;
/// }
///
/// impl LayerFacts for layer::Bodies {
///     const CODE: bool = true;
///     fn tile(prefix: &str) -> String {
///         format!("{prefix}bodies")
///     }
/// }
///
/// impl LayerFacts for layer::Reader {
///     const CODE: bool = false;
///     fn tile(prefix: &str) -> String {
///         format!("{prefix}reader")
///     }
/// }
///
/// fn main() {
///     assert!(Layer::Bodies.code() && !Layer::Reader.code());
///     assert_eq!(Layer::Reader.tile("t-"), "t-reader");
///     assert!(matches!(<layer::Reader as fair_base::IsUnit<Layer>>::VALUE, Layer::Reader));
/// }
/// ```
///
/// A variant whose type states no facts does not compile:
///
/// ```compile_fail,E0277
/// use fair_base::{Is, facts};
///
/// #[derive(Clone, Copy, Is)]
/// #[is(facts = LayerFacts)]
/// pub enum Layer {
///     Bodies,
///     Reader,
/// }
///
/// /// What each layer states.
/// #[facts(of = Layer)]
/// pub(crate) trait LayerFacts: Is<Layer> {
///     /// Whether it writes code.
///     const CODE: bool;
/// }
///
/// impl LayerFacts for layer::Bodies {
///     const CODE: bool = true;
/// }
///
/// fn main() {}
/// ```
///
/// With `#[is(on = N)]` the enum is the crate's, the one field of the public
/// newtype `N`, both at `pub(crate)`, and every item the derive writes is
/// `N`'s. The crate matches it. Another crate reads it only through what the
/// owner states: the facts, a row of its own through [`Has`], or the newtype's
/// visitor, whose unit variants' payloads are their markers.
/// It builds only the variants marked `#[is(built)]`, each through the
/// constant the derive writes with the variant's doc, and through [`IsUnit`]
/// and [`All`] only where it may build them all.
/// `forward(Word, Display, FromStr(err = E), JsonSchema)` passes each trait
/// through to the enum's own.
///
/// ```
/// mod layers {
///     use fair_base::{Is, Unparsed, Variants, Visit, facts};
///
///     #[derive(Clone, Copy, PartialEq, Eq, Is, Visit, Variants)]
///     #[variants(spelled(what = "layer"))]
///     #[is(on = Layer, facts = LayerFacts, has, forward(Word, FromStr(err = Unparsed)))]
///     #[visit(reading = LayerReading, all = LayerWalk, each = OnLayer)]
///     pub(crate) enum Kind {
///         /// The bodies.
///         #[is(built)]
///         Bodies,
///         /// The reader.
///         Reader,
///     }
///
///     /// A layer.
///     #[derive(Clone, Copy)]
///     pub struct Layer(pub(crate) Kind);
///
///     /// What each layer states.
///     #[facts(of = Layer)]
///     pub(crate) trait LayerFacts: Is<Layer> {
///         /// Whether it writes code.
///         const CODE: bool;
///     }
///
///     impl LayerFacts for layer::Bodies {
///         const CODE: bool = true;
///     }
///
///     impl LayerFacts for layer::Reader {
///         const CODE: bool = false;
///     }
/// }
///
/// use fair_base::{Has, Word as _};
/// use layers::{Layer, LayerReading, OnLayer, layer};
///
/// // Another crate's row of each layer.
/// struct Tile(&'static str);
/// impl Has<Tile> for layer::Bodies {
///     const FACTS: Tile = Tile("bodies");
/// }
/// impl Has<Tile> for layer::Reader {
///     const FACTS: Tile = Tile("reader");
/// }
///
/// // Another crate's move per layer.
/// struct Named;
/// impl LayerReading for Named {
///     type Out = &'static str;
/// }
/// impl OnLayer<layer::Bodies> for Named {
///     fn on_layer(&mut self, _: &layer::Bodies) -> &'static str {
///         "writes"
///     }
/// }
/// impl OnLayer<layer::Reader> for Named {
///     fn on_layer(&mut self, _: &layer::Reader) -> &'static str {
///         "reads"
///     }
/// }
///
/// fn main() {
///     assert!(Layer::BODIES.code());
///     assert_eq!(Layer::BODIES.facts::<Tile>().0, "bodies");
///     assert_eq!(Layer::BODIES.visit(&mut Named), "writes");
///     assert!(Layer::BODIES == Layer::BODIES);
///     let reader: Layer = "reader".parse().unwrap();
///     assert_eq!((reader.word().to_string(), reader.visit(&mut Named)), ("reader".into(), "reads"));
/// }
/// ```
///
/// The derive takes an enum with parameters, which the newtype takes in
/// order. A variant with fields is built through a `const fn` named for it,
/// or `#[is(built(from))]` writes `From` its one field.
///
/// ```
/// mod holding {
///     use fair_base::{Is, Visit};
///
///     #[derive(Clone, Debug, PartialEq, Eq, Is, Visit)]
///     #[is(on = Held, has)]
///     #[visit(reading = HeldReading, all = HeldWalk, each = OnHeld)]
///     pub(crate) enum Holding<T> {
///         /// Nothing yet.
///         #[is(built)]
///         Empty,
///         /// One value.
///         #[is(built)]
///         One(T),
///         /// Two values.
///         #[is(built(from))]
///         Two((T, T)),
///     }
///
///     /// What a slot holds.
///     #[derive(Clone, Debug)]
///     pub struct Held<T>(pub(crate) Holding<T>);
/// }
///
/// use fair_base::Has;
/// use holding::{Held, HeldReading, OnHeld, held};
///
/// struct Count(usize);
/// impl Has<Count> for held::Empty {
///     const FACTS: Count = Count(0);
/// }
/// impl Has<Count> for held::One {
///     const FACTS: Count = Count(1);
/// }
/// impl Has<Count> for held::Two {
///     const FACTS: Count = Count(2);
/// }
///
/// struct Summed;
/// impl HeldReading for Summed {
///     type Out = u8;
/// }
/// impl OnHeld<held::Empty> for Summed {
///     fn on_held(&mut self, _: &held::Empty) -> u8 {
///         0
///     }
/// }
/// impl OnHeld<u8> for Summed {
///     fn on_held(&mut self, value: &u8) -> u8 {
///         *value
///     }
/// }
/// impl OnHeld<(u8, u8)> for Summed {
///     fn on_held(&mut self, (one, two): &(u8, u8)) -> u8 {
///         one + two
///     }
/// }
///
/// fn main() {
///     assert_eq!(Held::one(3u8).facts::<Count>().0, 1);
///     assert_eq!(Held::<u8>::EMPTY.visit(&mut Summed), 0);
///     assert_eq!(Held::from((2u8, 3)).visit(&mut Summed), 5);
///     assert!(Held::one(3u8) == Held::one(3));
/// }
/// ```
///
/// A variant not marked `built` has no constant:
///
/// ```compile_fail,E0599
/// mod layers {
///     #[derive(Clone, Copy, PartialEq, Eq, fair_base::Is)]
///     #[is(on = Layer)]
///     pub(crate) enum Kind {
///         /// The bodies.
///         #[is(built)]
///         Bodies,
///         /// The reader.
///         Reader,
///     }
///
///     /// A layer.
///     #[derive(Clone, Copy)]
///     pub struct Layer(pub(crate) Kind);
/// }
///
/// fn main() {
///     let _ = layers::Layer::READER;
/// }
/// ```
///
/// Nor is it built through `IsUnit` from another crate:
///
/// ```compile_fail,E0277
/// mod layers {
///     #[derive(Clone, Copy, PartialEq, Eq, fair_base::Is)]
///     #[is(on = Layer, markers)]
///     pub(crate) enum Kind {
///         /// The bodies.
///         #[is(built)]
///         Bodies,
///         /// The reader.
///         Reader,
///     }
///
///     /// A layer.
///     #[derive(Clone, Copy)]
///     pub struct Layer(pub(crate) Kind);
/// }
///
/// use fair_base::IsUnit;
///
/// fn main() {
///     let _ = <layers::layer::Reader as IsUnit<layers::Layer>>::VALUE;
/// }
/// ```
///
/// Nor through the list of every value:
///
/// ```compile_fail,E0277
/// mod layers {
///     #[derive(Clone, Copy, PartialEq, Eq, fair_base::Is)]
///     #[is(on = Layer)]
///     pub(crate) enum Kind {
///         /// The bodies.
///         #[is(built)]
///         Bodies,
///         /// The reader.
///         Reader,
///     }
///
///     /// A layer.
///     #[derive(Clone, Copy)]
///     pub struct Layer(pub(crate) Kind);
/// }
///
/// use fair_base::All;
///
/// fn main() {
///     let _ = <layers::Layer as All>::ALL;
/// }
/// ```
///
/// The derive writes the newtype's `PartialEq` and `Eq` by hand, so no
/// constant of it is a pattern, and a match on constants outside the crate
/// does not compile either. rustc gives this error no code.
///
/// ```compile_fail
/// mod layers {
///     #[derive(Clone, Copy, PartialEq, Eq, fair_base::Is)]
///     #[is(on = Layer)]
///     pub(crate) enum Kind {
///         /// The bodies.
///         #[is(built)]
///         Bodies,
///         /// The reader.
///         #[is(built)]
///         Reader,
///     }
///
///     /// A layer.
///     #[derive(Clone, Copy)]
///     pub struct Layer(pub(crate) Kind);
/// }
///
/// use layers::Layer;
///
/// fn code(layer: Layer) -> bool {
///     match layer {
///         Layer::BODIES => true,
///         Layer::READER => false,
///     }
/// }
///
/// fn main() {}
/// ```
///
/// `#[is(on = N, no_eq)]` writes no equality and asks none of the enum, for
/// one that holds a value with none. A newtype with no `PartialEq` has no
/// constant that is a pattern either.
///
/// ```
/// mod failing {
///     #[derive(Debug, fair_base::Is)]
///     #[is(on = Failed, no_eq)]
///     pub(crate) enum Why {
///         /// A program failed.
///         #[is(built)]
///         Ran(Box<dyn std::error::Error>),
///     }
///
///     /// Why a step failed.
///     #[derive(Debug)]
///     pub struct Failed(pub(crate) Why);
/// }
///
/// fn main() {
///     let _ = failing::Failed::ran("no such program".into());
/// }
/// ```
///
/// A row that misses a variant does not compile:
///
/// ```compile_fail,E0277
/// mod layers {
///     #[derive(Clone, Copy, PartialEq, Eq, fair_base::Is)]
///     #[is(on = Layer, has)]
///     pub(crate) enum Kind {
///         /// The bodies.
///         #[is(built)]
///         Bodies,
///         Reader,
///     }
///
///     /// A layer.
///     #[derive(Clone, Copy)]
///     pub struct Layer(pub(crate) Kind);
/// }
///
/// use fair_base::Has;
///
/// struct Tile(&'static str);
/// impl Has<Tile> for layers::layer::Bodies {
///     const FACTS: Tile = Tile("bodies");
/// }
///
/// fn main() {
///     let _ = layers::Layer::BODIES.facts::<Tile>();
/// }
/// ```
///
/// Nor does a walk that misses a variant:
///
/// ```compile_fail,E0277
/// mod layers {
///     use fair_base::{Is, Visit};
///
///     #[derive(Clone, Copy, PartialEq, Eq, Is, Visit)]
///     #[is(on = Layer, markers)]
///     #[visit(reading = LayerReading, all = LayerWalk, each = OnLayer)]
///     pub(crate) enum Kind {
///         /// The bodies.
///         #[is(built)]
///         Bodies,
///         Reader,
///     }
///
///     /// A layer.
///     #[derive(Clone, Copy)]
///     pub struct Layer(pub(crate) Kind);
/// }
///
/// use layers::{LayerReading, OnLayer, layer};
///
/// struct Named;
/// impl LayerReading for Named {
///     type Out = &'static str;
/// }
/// impl OnLayer<layer::Bodies> for Named {
///     fn on_layer(&mut self, _: &layer::Bodies) -> &'static str {
///         "writes"
///     }
/// }
///
/// fn main() {
///     let _ = layers::Layer::BODIES.visit(&mut Named);
/// }
/// ```
///
/// Nor does a walk of two variants it could not tell apart, whatever names
/// their one payload type:
///
/// ```compile_fail,E0119
/// use fair_base::{Is, Visit};
///
/// type Byte = u8;
///
/// #[derive(Is, Visit)]
/// #[visit(reading = SideReading, all = SideWalk, each = OnSide)]
/// pub enum Side {
///     Left(u8),
///     Right(Byte),
/// }
/// ```
///
/// Forwarding `JsonSchema` preserves the inner enum's `inline_schema()` and
/// `schema_id()`:
///
/// ```
/// mod forwarded {
///     use fair_base::Is;
///     use schemars::JsonSchema;
///
///     #[derive(Clone, Copy, PartialEq, Eq, Debug, Is)]
///     #[is(on = Outer, forward(JsonSchema))]
///     pub(crate) enum Inner {
///         #[is(built)]
///         One,
///     }
///
///     #[derive(Clone, Copy, Debug)]
///     pub struct Outer(pub(crate) Inner);
///
///     impl JsonSchema for Inner {
///         fn inline_schema() -> bool {
///             false
///         }
///
///         fn schema_name() -> std::borrow::Cow<'static, str> {
///             std::borrow::Cow::Borrowed("Inner")
///         }
///
///         fn schema_id() -> std::borrow::Cow<'static, str> {
///             std::borrow::Cow::Borrowed("custom::InnerId")
///         }
///
///         fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
///             <String as JsonSchema>::json_schema(generator)
///         }
///     }
/// }
///
/// use schemars::JsonSchema as _;
///
/// assert!(!forwarded::Outer::inline_schema());
/// assert_eq!(forwarded::Outer::schema_name(), "Outer");
/// assert_eq!(forwarded::Outer::schema_id(), "custom::InnerId");
/// ```
///
/// Invalid or contradictory derive options are rejected at compile time:
///
/// ```compile_fail
/// use fair_base::{Is, Variants};
///
/// #[derive(Clone, Copy, PartialEq, Eq, Is, Variants)]
/// #[variants(spelled(what = "item"))]
/// #[is(on = Item, forward(Word, Display))]
/// pub(crate) enum Inner {
///     One,
/// }
///
/// pub struct Item(pub(crate) Inner);
/// ```
///
/// ```compile_fail
/// use fair_base::Is;
///
/// #[derive(Clone, Copy, PartialEq, Eq, Is)]
/// #[is(on = Item, vis = "pub(crate)")]
/// pub(crate) enum Inner {
///     One,
/// }
///
/// pub struct Item(pub(crate) Inner);
/// ```
///
/// ```compile_fail
/// use fair_base::Variants;
///
/// #[derive(Variants)]
/// #[variants(from)]
/// pub enum Item {
///     One(u32),
/// }
/// ```
///
/// ```compile_fail
/// use fair_base::Variants;
///
/// #[derive(Variants)]
/// pub enum Item {
///     #[variants(project)]
///     Pair { a: u32, b: u32 },
/// }
/// ```
///
/// ```compile_fail
/// use fair_base::{Is, Visit};
///
/// #[derive(Is, Visit)]
/// #[visit(reading = ItemReading, all = ItemWalk, each = OnItem, owned)]
/// pub enum Item {
///     One(u32),
/// }
/// ```
///
/// ```compile_fail
/// use fair_base::{Is, Visit};
///
/// #[derive(Is, Visit)]
/// #[visit(all = ItemWalk, each = OnItem)]
/// pub enum Item {
///     One(u32),
/// }
/// ```
pub trait Is<E>: crate::__derived::Sealed<E> {}

/// A unit variant's own type, which gives the variant as a value. A
/// variant that holds a payload has no `IsUnit`, nor does one a newtype
/// keeps another crate from building.
pub trait IsUnit<E>: Is<E> {
    /// The variant.
    const VALUE: E;
}

/// The facts of type `T` a variant's own type states. `Is` with
/// `#[is(facts = Facts, has)]` gives the enum `fn facts<T>(&self) -> T`,
/// which asks it of each variant's type, so a crate other than the enum's
/// states its own facts of the enum as a row type of its own.
///
/// ```
/// use fair_base::{Has, Is, facts};
///
/// #[derive(Clone, Copy, Is)]
/// #[is(facts = LayerFacts, named, has)]
/// pub enum Layer {
///     Bodies,
///     Reader,
/// }
///
/// /// What the language states of each layer.
/// #[facts(of = Layer)]
/// pub(crate) trait LayerFacts: Is<Layer> {
///     /// Its name.
///     const NAME: &'static str;
/// }
///
/// impl LayerFacts for layer::Bodies {
///     const NAME: &'static str = "bodies";
/// }
///
/// impl LayerFacts for layer::Reader {
///     const NAME: &'static str = "reader";
/// }
///
/// // A crate that reads layers states its own row of each.
/// #[derive(Clone, Copy, PartialEq, Eq, Debug)]
/// struct Carried {
///     code: bool,
/// }
///
/// impl Has<Carried> for layer::Bodies {
///     const FACTS: Carried = Carried { code: true };
/// }
///
/// impl Has<Carried> for layer::Reader {
///     const FACTS: Carried = Carried { code: false };
/// }
///
/// fn main() {
///     assert!(Layer::Bodies.facts::<Carried>().code);
///     assert_eq!(Layer::Reader.name(), "reader");
/// }
/// ```
pub trait Has<T> {
    /// The facts.
    const FACTS: T;
}

/// Every value of an enum of unit variants that every crate may build, in
/// the order declared. `#[derive(Is)]` implements it where every variant
/// is a unit built at the type's reach.
pub trait All: Sized + 'static {
    /// Every value, in the order declared.
    const ALL: &'static [Self];
}
