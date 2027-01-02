//! The forms of input: a type its owner reads an input straight into
//! ([`Format`]) and prints a stored file from ([`Print`]), with the JSON,
//! TOML, spelled and ASCII forms and the one [`Fault`] of a read. It does no
//! I/O. An input's bytes reach a form only as a [`Raw`], lent inside one
//! read: the input's holder hands them to a [`Sink`], which only
//! [`Format::read_by`] makes. A printed value leaves only as [`Printout`],
//! which a store streams, so no crate holds its bytes.
//!
//! Only a format's owner depends on this crate. Its own `clippy.toml` leaves
//! out the decodes it alone calls, and keeps the std readers.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![deny(dead_code, unreachable_pub, unnameable_types)]

/// A form: the one read of an input into a value and the one print of a value into stored bytes.
mod format;

#[cfg(feature = "fixtures")]
pub use format::Whole;
pub use format::{
    Ascii, Fault, FileOf, Format, Json, JsonLine, LinedFault, LinedToml, OneLine, Print, Printer,
    Printout, Raw, Sink, Spells, Spelt, Toml, UnreadJson, raw_is_empty,
};
