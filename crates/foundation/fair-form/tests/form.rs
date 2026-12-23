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
        assert_eq!(raw.bytes().is_empty(), raw_is_empty(raw));
        Ok(RawBytes)
    }
}

#[derive(Debug, PartialEq, Eq)]
struct Tag(u32);

impl std::str::FromStr for Tag {
    type Err = std::num::ParseIntError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        s.parse::<u32>().map(Tag)
    }
}

impl Spells for Tag {}

struct TextPrint(&'static str);

impl Print for TextPrint {
    fn print(&self, out: &mut Printer<'_>) -> std::io::Result<()> {
        write!(out, "{}", self.0)
    }
}

struct LossyCheck;

impl fair_form::Format for LossyCheck {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<Self, Fault> {
        assert!(raw.text().is_err());
        assert_eq!(raw.lossy(), "a\u{FFFD}b");
        Ok(LossyCheck)
    }
}

#[test]
fn read_by_absent_unfed_and_present_map_file_of_variants() {
    let absent: FileOf<Json<u32>> =
        Json::<u32>::read_by::<std::io::Error>(|_sink| Ok(false)).unwrap();
    assert!(matches!(absent, FileOf::Absent));
    assert!(absent.present().unwrap().is_none());

    let unfed: FileOf<Json<u32>> =
        Json::<u32>::read_by::<std::io::Error>(|_sink| Ok(true)).unwrap();
    assert!(matches!(unfed, FileOf::Absent));
    assert!(unfed.present().unwrap().is_none());

    let fed_but_false: FileOf<Json<u32>> = Json::<u32>::read_by::<std::io::Error>(|sink| {
        sink.take(b"7");
        Ok(false)
    })
    .unwrap();
    assert!(matches!(fed_but_false, FileOf::Absent));

    let present: FileOf<Json<u32>> = Json::<u32>::read_by::<std::io::Error>(|sink| {
        sink.take(b"42");
        Ok(true)
    })
    .unwrap();
    assert_eq!(present.present().unwrap(), Some(Json(42)));

    let malformed: FileOf<Json<u32>> = Json::<u32>::read_by::<std::io::Error>(|sink| {
        sink.take(b"nope");
        Ok(true)
    })
    .unwrap();
    assert!(matches!(malformed, FileOf::Malformed(_)));
    assert!(malformed.present().is_err());

    let from_ok: FileOf<Json<u32>> = FileOf::from(Ok(Json(5)));
    assert_eq!(from_ok.present().unwrap(), Some(Json(5)));
    let from_err: FileOf<Json<u32>> = FileOf::from(Err(Fault::misspelled("bad")));
    assert!(format!("{from_err:?}").contains("Malformed"));
}

#[test]
fn raw_bytes_utf8_lossy_and_empty_check() {
    RawBytes::read_bytes(b"").unwrap();
    RawBytes::read_bytes(b"abc").unwrap();

    let non_utf8 = OsStr::from_bytes(b"dir/\xff/file");
    let err = Spelt::<Tag>::of_os(non_utf8).unwrap_err();
    assert!(!err.torn());
    assert_eq!(err.io_kind(), ErrorKind::InvalidData);
    assert!(!err.is_io());
    assert!(err.span().is_none());
    assert_ne!(err.summary().to_string(), "");

    let path = PathBuf::read_bytes(b"dir/\xff/file").unwrap();
    assert_eq!(path.as_os_str().as_bytes(), b"dir/\xff/file");
    let os_path = PathBuf::read_os(non_utf8).unwrap();
    assert_eq!(os_path, path);

    LossyCheck::read_bytes(b"a\xffb").unwrap();
}

#[test]
fn printout_streams_compares_bytes_and_replays_into_sink() {
    let empty = Printout::empty();
    let mut buf = Vec::new();
    empty.write_to(&mut buf).unwrap();
    assert_eq!(buf, Vec::<u8>::new());

    let printed = Printout::of(&TextPrint("hello world")).unwrap();
    let clone = printed.clone();
    assert_eq!(printed, clone);
    assert!(format!("{printed:?}").contains("11 bytes"));

    // Printout replays itself into a Sink and prints whole into another Printer.
    let replayed = Printout::of(&clone).unwrap();
    assert_eq!(replayed, clone);
    let read_back: FileOf<Printout> = Printout::read_by::<std::io::Error>(|sink| {
        clone.open(sink);
        Ok(true)
    })
    .unwrap();
    assert_eq!(read_back.present().unwrap(), Some(clone));

    let mut out = Vec::new();
    replayed.write_to(&mut out).unwrap();
    assert_eq!(out, b"hello world");
}

#[test]
fn json_json_line_toml_and_unread_json_roundtrip() {
    let mut map = BTreeMap::new();
    map.insert("a".to_owned(), 1u32);
    let j = Json(map.clone());
    let pretty = j.pretty().unwrap();
    assert!(pretty.contains("\"a\": 1"));

    let mut line_buf = Vec::new();
    let writer: &mut Vec<u8> = &mut line_buf;
    j.write_line(writer).unwrap();
    std::io::Write::flush(writer).unwrap();
    assert!(line_buf.ends_with(b"\n"));
    assert_eq!(
        Json::<BTreeMap<String, u32>>::read_bytes(&line_buf).unwrap(),
        j
    );

    let jl_out = Printout::of(&JsonLine(map.clone())).unwrap();
    let mut jl_bytes = Vec::new();
    jl_out.write_to(&mut jl_bytes).unwrap();
    assert_eq!(jl_bytes, line_buf);

    let toml_out = Printout::of(&Toml(map.clone())).unwrap();
    let mut toml_bytes = Vec::new();
    toml_out.write_to(&mut toml_bytes).unwrap();
    assert_eq!(
        Toml::<BTreeMap<String, u32>>::read_bytes(&toml_bytes).unwrap(),
        Toml(map)
    );

    // UnreadJson defaults to empty JSON object `{}` and preserves arbitrary JSON bytes.
    let empty_unread = UnreadJson::default();
    let empty_out = Printout::of(&Json(empty_unread)).unwrap();
    let mut empty_bytes = Vec::new();
    empty_out.write_to(&mut empty_bytes).unwrap();
    assert_eq!(empty_bytes, b"{}");

    let kept: Json<UnreadJson> = Json::read_bytes(br#"{"x":[1,true],"y":"ok"}"#).unwrap();
    let kept_out = Printout::of(&kept).unwrap();
    let mut kept_bytes = Vec::new();
    kept_out.write_to(&mut kept_bytes).unwrap();
    assert_eq!(kept_bytes, br#"{"x":[1,true],"y":"ok"}"#);
}

#[test]
fn spelt_one_line_and_ascii_validate_inputs() {
    assert_eq!(Spelt::<Tag>::of_os(OsStr::new("123")).unwrap(), Tag(123));
    assert!(Spelt::<Tag>::read_bytes(b" 123\n").is_err());

    let trimmed = OneLine::<Tag>::read_bytes(b"  456 \n").unwrap();
    assert_eq!(trimmed.into_inner(), Tag(456));
    assert!(OneLine::<Tag>::read_bytes(b"abc\n").is_err());

    let valid = Ascii::new(*b"fair").unwrap();
    assert_eq!(valid.as_str(), "fair");
    assert!(Ascii::new([b'a', 0x80]).is_none());
    assert_eq!(Ascii::<2>::default().as_str(), "\0\0");
}

#[test]
fn fault_classifies_torn_io_kind_span_and_summary() {
    let eof = Json::<BTreeMap<String, u32>>::read_bytes(b"{\"a\":").unwrap_err();
    assert!(eof.torn());
    assert_eq!(eof.io_kind(), ErrorKind::UnexpectedEof);
    assert!(!eof.is_io());
    assert!(eof.span().is_none());
    assert!(eof.summary().to_string().contains("it ends early"));
    assert!(std::error::Error::source(&eof).is_some());

    let syntax = Json::<u32>::read_bytes(b"@bad").unwrap_err();
    assert!(!syntax.torn());
    assert_eq!(syntax.io_kind(), ErrorKind::InvalidData);
    assert!(syntax.summary().to_string().contains("it is no JSON"));

    let data = Json::<u32>::read_bytes(b"\"wrong\"").unwrap_err();
    assert!(!data.torn());
    assert!(
        data.summary()
            .to_string()
            .contains("its JSON holds no value of the form asked")
    );

    let toml_err = Toml::<BTreeMap<String, u32>>::read_bytes(b"a = [").unwrap_err();
    assert!(!toml_err.torn());
    assert_eq!(toml_err.io_kind(), ErrorKind::InvalidData);
    assert!(toml_err.span().is_some());
    assert_ne!(toml_err.summary().to_string(), "");
    assert!(std::error::Error::source(&toml_err).is_some());

    let misspelled = Fault::misspelled("bad tag");
    assert!(!misspelled.torn());
    assert_eq!(misspelled.io_kind(), ErrorKind::InvalidData);
    assert_eq!(misspelled.summary().to_string(), "bad tag");
    assert_eq!(misspelled.to_string(), "bad tag");
    assert!(std::error::Error::source(&misspelled).is_some());
}

#[test]
fn printer_text_spells_generic_and_one_shot_sink_contract() {
    struct DirectText(&'static str);
    impl Print for DirectText {
        fn print(&self, out: &mut Printer<'_>) -> std::io::Result<()> {
            out.text(self.0);
            Ok(())
        }
    }
    fn parse_generic<T: fair_form::Spells>(raw: &[u8]) -> Result<T, fair_form::Fault> {
        Ok(Spelt::<T>::read_bytes(raw)?.into_inner())
    }

    let out = Printout::of(&DirectText("hello")).unwrap();
    let mut bytes = Vec::new();
    out.write_to(&mut bytes).unwrap();
    assert_eq!(bytes, b"hello");

    assert_eq!(parse_generic::<Tag>(b"77").unwrap(), Tag(77));

    let first = Spelt::<Tag>::read_by(|sink: &mut fair_form::Sink<'_>| -> std::io::Result<bool> {
        sink.take(b"11");
        sink.take(b"99");
        Ok(true)
    })
    .unwrap()
    .present()
    .unwrap()
    .unwrap();
    assert_eq!(first.into_inner(), Tag(11));
}

#[cfg(feature = "fixtures")]
#[test]
fn whole_fixture_reads_and_prints_utf8() {
    use fair_form::Whole;

    let printed = Whole::printed(&TextPrint("fixture text"));
    assert_eq!(printed, Whole("fixture text".to_owned()));

    let out = Printout::of(&printed).unwrap();
    let mut bytes = Vec::new();
    out.write_to(&mut bytes).unwrap();
    assert_eq!(bytes, b"fixture text");
    assert_eq!(Whole::read_bytes(&bytes).unwrap(), printed);
}
