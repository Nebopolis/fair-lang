//! Integration tests for `fair-form` codecs, lent `Raw`/`Sink` reads, `Printout` streaming,
//! `Ascii`, `UnreadJson`, and `Fault` classification.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "tests fail loudly on codec mismatches"
)]

use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::io::{ErrorKind, Write as _};
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;

use fair_form::{
    Ascii, Fault, FileOf, Format as _, Json, JsonLine, OneLine, Print, Printer, Printout, Raw,
    Spells, Spelt, Toml, UnreadJson, raw_is_empty,
};

struct RawBytes;

impl fair_form::Format for RawBytes {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<Self, Fault> {
        todo!()
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Tag(u32);

impl std::str::FromStr for Tag {
    type Err = std::num::ParseIntError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        todo!()
    }
}

impl Spells for Tag {}

struct TextPrint(&'static str);

impl Print for TextPrint {
    fn print(&self, out: &mut Printer<'_>) -> std::io::Result<()> {
        todo!()
    }
}

struct LossyCheck;

impl fair_form::Format for LossyCheck {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<Self, Fault> {
        todo!()
    }
}

#[test]
fn read_by_absent_unfed_and_present_map_file_of_variants() {
    todo!()
}

#[test]
fn raw_bytes_utf8_lossy_and_empty_check() {
    todo!()
}

#[test]
fn printout_streams_compares_bytes_and_replays_into_sink() {
    todo!()
}

#[test]
fn json_json_line_toml_and_unread_json_roundtrip() {
    todo!()
}

#[test]
fn spelt_one_line_and_ascii_validate_inputs() {
    todo!()
}

#[test]
fn fault_classifies_torn_io_kind_span_and_summary() {
    todo!()
}

#[test]
fn printer_text_spells_generic_and_one_shot_sink_contract() {
    todo!()
}

#[cfg(feature = "fixtures")]
#[test]
fn whole_fixture_reads_and_prints_utf8() {
    todo!()
}
