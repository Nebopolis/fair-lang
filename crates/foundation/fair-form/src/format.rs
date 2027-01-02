use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt as _;
use std::path::PathBuf;
use std::str::FromStr;
use std::{fmt, io};

/// The bytes of one input of a known form, lent to that form's reader inside the read that found them. Only this crate makes one of bytes read; a test makes one of a literal.
#[derive(Clone, Copy, Debug)]
pub struct Raw<'b>(&'b [u8]);

impl<'b> Raw<'b> {
    /// Its bytes, for a form that is no text.
    #[must_use]
    pub const fn bytes(&self) -> &'b [u8] {
        self.0
    }

    /// Its text: the one read of an input as text.
    ///
    /// # Errors
    /// A fault when its bytes are not UTF-8.
    pub fn text(&self) -> Result<&'b str, Fault> {
        std::str::from_utf8(self.0).map_err(Fault::not_text)
    }

    /// Its text with each byte that is no UTF-8 shown as U+FFFD: the read of words a person or a program wrote, such as a commit's message, which shows them however they are spelled.
    #[must_use]
    pub fn lossy(&self) -> std::borrow::Cow<'b, str> {
        String::from_utf8_lossy(self.0)
    }
}

/// Whether the lent input holds zero bytes.
#[must_use]
pub const fn raw_is_empty(r: Raw<'_>) -> bool {
    r.bytes().is_empty()
}

mod fault;
mod file_of;

pub use fault::Fault;
pub use file_of::FileOf;

/// A form of input: a type its owner reads an input straight into.
pub trait Format: Sized {
    /// Why an input does not read as the form: the input's own fault.
    type Fault: From<Fault>;

    /// The value the input `raw` holds.
    ///
    /// # Errors
    /// The input is not of the form.
    fn read(raw: Raw<'_>) -> Result<Self, Self::Fault>;

    /// The value a string the system gives, such as a path, an environment value or an argument, holds: the one read of such a string as a form.
    ///
    /// # Errors
    /// The string is not of the form.
    fn read_os(given: &OsStr) -> Result<Self, Self::Fault> {
        Self::read(Raw(given.as_bytes()))
    }

    /// The value the input `bytes` holds, which the operating system's reader read.
    ///
    /// # Errors
    /// The input is not of the form.
    fn read_bytes(bytes: &[u8]) -> Result<Self, Self::Fault> {
        Self::read(Raw(bytes))
    }

    /// The input `open` finds, read as the form: `open` hands the input's bytes to the [`Sink`] it is given and says whether an input was there. The one read of an input from its holder, which a revision's files, git access and the operating system's reads go through.
    ///
    /// # Errors
    /// When `open` fails.
    fn read_by<E>(open: impl FnOnce(&mut Sink<'_>) -> Result<bool, E>) -> Result<FileOf<Self>, E> {
        let mut read: Option<Result<Self, Self::Fault>> = None;
        let mut take = |bytes: &[u8]| {
            if read.is_none() {
                read = Some(Self::read(Raw(bytes)));
            }
        };
        let there = open(&mut Sink { take: &mut take })?;
        Ok(match (there, read) {
            (true, Some(read)) => FileOf::from(read),
            (_, None) | (false, Some(_)) => FileOf::Absent,
        })
    }
}

/// A form the tool stores: a value printed whole as its stored bytes.
pub trait Print {
    /// Writes its stored bytes into `out`.
    ///
    /// # Errors
    /// When the value cannot be printed, as a record with no JSON form.
    fn print(&self, out: &mut Printer<'_>) -> io::Result<()>;
}

/// Where a form prints, which only [`Printout::of`] makes.
pub struct Printer<'w>(&'w mut Vec<u8>);

impl Printer<'_> {
    /// Writes `text`.
    pub fn text(&mut self, text: &str) {
        self.0.extend_from_slice(text.as_bytes());
    }
}

/// A form's printer takes what `write!` writes.
impl io::Write for Printer<'_> {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.0.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// A value printed, which a store streams into a blob or a file: its bytes are read only through `io::Read`, which every crate but `fair-os` is forbidden to call, or into an owner's form.
#[derive(Clone)]
pub struct Printout {
    bytes: Vec<u8>,
    at: usize,
}

/// Two printouts are equal where they print the same bytes.
impl PartialEq for Printout {
    fn eq(&self, other: &Printout) -> bool {
        self.bytes == other.bytes
    }
}

impl Eq for Printout {}

/// A printout prints its bytes again, whole.
impl Print for Printout {
    fn print(&self, out: &mut Printer<'_>) -> io::Result<()> {
        out.0.extend_from_slice(&self.bytes);
        Ok(())
    }
}

impl Printout {
    /// An empty printout.
    #[must_use]
    pub const fn empty() -> Printout {
        Printout {
            bytes: Vec::new(),
            at: 0,
        }
    }

    /// `value` printed.
    ///
    /// # Errors
    /// When the value cannot be printed.
    pub fn of(value: &(impl Print + ?Sized)) -> io::Result<Printout> {
        let mut bytes = Vec::new();
        value.print(&mut Printer(&mut bytes))?;
        Ok(Printout { bytes, at: 0 })
    }

    /// Hands its printed bytes to `into`, as an in-memory store reads back what a write printed.
    pub fn open(&self, into: &mut Sink<'_>) {
        into.take(&self.bytes);
    }

    /// Writes its printed bytes whole to `out` and flushes `out`.
    ///
    /// # Errors
    /// When `out` cannot be written or flushed.
    pub fn write_to(&self, out: &mut (impl io::Write + ?Sized)) -> io::Result<()> {
        out.write_all(&self.bytes)?;
        out.flush()
    }
}

/// A file a store holds, kept as printed bytes, so a store compares what it would write with what it holds by equality and never reads either back as another form.
impl Format for Printout {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<Printout, Fault> {
        Ok(Printout {
            bytes: raw.bytes().to_vec(),
            at: 0,
        })
    }
}

impl fmt::Debug for Printout {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Printout({} bytes)", self.bytes.len())
    }
}

/// A store reads a printed value as a stream.
impl io::Read for Printout {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let rest = self.bytes.get(self.at..).unwrap_or_default();
        let n = rest.len().min(into.len());
        into[..n].copy_from_slice(&rest[..n]);
        self.at += n;
        Ok(n)
    }
}

/// What takes an input's bytes inside one read. Its field is private, so only [`Format::read_by`] makes one, and a holder of one can only hand it bytes.
pub struct Sink<'s> {
    take: &'s mut dyn FnMut(&[u8]),
}

impl Sink<'_> {
    /// Hands it the whole input's bytes once inside `Format::read_by`, which it reads as the form its read asks for.
    pub fn take(&mut self, bytes: &[u8]) {
        (self.take)(bytes);
    }
}

/// A record in its JSON form, read straight into its type and printed from it: the one place JSON is decoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Json<T>(pub T);

impl<T: serde::de::DeserializeOwned> Format for Json<T> {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<Json<T>, Fault> {
        (serde_json::from_slice(raw.bytes()))
            .map(Json)
            .map_err(Fault::json)
    }
}

impl<T: serde::Serialize> Print for Json<T> {
    fn print(&self, out: &mut Printer<'_>) -> io::Result<()> {
        serde_json::to_writer(out, &self.0).map_err(io::Error::from)
    }
}

impl<T: serde::Serialize> Json<T> {
    /// Writes its JSON text as one line with a trailing newline to `out`.
    ///
    /// # Errors
    /// When the value has no JSON form, or `out` cannot be written.
    pub fn write_line(&self, out: &mut (impl io::Write + ?Sized)) -> io::Result<()> {
        serde_json::to_writer(&mut *out, &self.0).map_err(io::Error::from)?;
        out.write_all(b"\n")
    }

    /// Its JSON text indented, for words a person or a session reads.
    ///
    /// # Errors
    /// When the value has no JSON form.
    pub fn pretty(&self) -> io::Result<String> {
        serde_json::to_string_pretty(&self.0).map_err(io::Error::from)
    }
}

/// A record printed as one JSON line with a trailing newline.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct JsonLine<T>(pub T);

impl<T: serde::Serialize> Print for JsonLine<T> {
    fn print(&self, out: &mut Printer<'_>) -> io::Result<()> {
        serde_json::to_writer(&mut *out, &self.0).map_err(io::Error::from)?;
        out.0.push(b'\n');
        Ok(())
    }
}

/// A table in its TOML form, read straight into its type and printed from it: the one place TOML is decoded.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toml<T>(pub T);

impl<T: serde::de::DeserializeOwned> Format for Toml<T> {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<Toml<T>, Fault> {
        toml::from_str(raw.text()?).map(Toml).map_err(Fault::toml)
    }
}

impl<T: serde::Serialize> Print for Toml<T> {
    fn print(&self, out: &mut Printer<'_>) -> io::Result<()> {
        let text = toml::to_string(&self.0).map_err(io::Error::other)?;
        out.text(&text);
        Ok(())
    }
}

/// A TOML file read into `T`, with where each of its lines starts, so a refusal at one of its values names the value's 1-based line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinedToml<T> {
    value: T,
    starts: Vec<usize>,
}

/// Why a TOML file does not read as its type, with the 1-based line when the decoder names one.
#[derive(Debug)]
pub struct LinedFault {
    line: Option<usize>,
    fault: Fault,
}

impl LinedFault {
    /// The 1-based line where the fault occurred, when known.
    #[must_use]
    pub const fn line(&self) -> Option<usize> {
        self.line
    }

    /// A short, single-line description of the fault without surrounding source snippets.
    #[must_use]
    pub fn summary(&self) -> impl fmt::Display + '_ {
        self.fault.summary()
    }
}

impl From<Fault> for LinedFault {
    fn from(fault: Fault) -> LinedFault {
        LinedFault { line: None, fault }
    }
}

impl fmt::Display for LinedFault {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(&self.summary(), f)
    }
}

impl std::error::Error for LinedFault {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.fault)
    }
}

impl<T: serde::de::DeserializeOwned> Format for LinedToml<T> {
    type Fault = LinedFault;

    fn read(raw: Raw<'_>) -> Result<LinedToml<T>, LinedFault> {
        let text = raw.text()?;
        let starts: Vec<usize> = std::iter::once(0)
            .chain(text.match_indices('\n').map(|(at, _)| at + 1))
            .collect();
        match Toml::<T>::read(raw) {
            Ok(Toml(value)) => Ok(LinedToml { value, starts }),
            Err(fault) => Err(LinedFault {
                line: line_of(&starts, fault.span()),
                fault,
            }),
        }
    }
}

impl<T: Default> LinedToml<T> {
    /// The value of no file, as an empty file reads.
    #[must_use]
    pub fn absent() -> LinedToml<T> {
        LinedToml {
            value: T::default(),
            starts: vec![0],
        }
    }
}

impl<T> LinedToml<T> {
    /// The decoded value.
    #[must_use]
    pub const fn value(&self) -> &T {
        &self.value
    }

    /// The 1-based line that `span` starts on, or `None` when `span` is absent.
    #[must_use]
    pub fn line_of(&self, span: Option<std::ops::Range<usize>>) -> Option<usize> {
        line_of(&self.starts, span)
    }

    /// The decoded value, and a closure mapping a byte span in the file to its 1-based line.
    pub fn parts(self) -> (T, impl Fn(Option<std::ops::Range<usize>>) -> Option<usize>) {
        let LinedToml { value, starts } = self;
        (value, move |at| line_of(&starts, at))
    }
}

/// The 1-based line that `at` starts on in a file whose lines start at `starts`.
fn line_of(starts: &[usize], at: Option<std::ops::Range<usize>>) -> Option<usize> {
    at.map(|span| starts.partition_point(|start| *start <= span.start))
}

/// The part of another program's JSON record an owner keeps and does not read, such as the keys of a config file this tool writes back with its own change: read by `#[serde(flatten)]` beside the fields the owner reads, and written back only through `Serialize`, as that program wrote it. Its bytes are private and it has no accessor.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UnreadJson(Vec<u8>);

/// Reads whatever the record holds there into its JSON bytes, through serde's data model and no tree.
impl<'de> serde::Deserialize<'de> for UnreadJson {
    fn deserialize<D: serde::Deserializer<'de>>(from: D) -> Result<UnreadJson, D::Error> {
        let mut bytes = Vec::new();
        serde_transcode::transcode(from, &mut serde_json::Serializer::new(&mut bytes))
            .map_err(serde::de::Error::custom)?;
        Ok(UnreadJson(bytes))
    }
}

/// Writes the kept part back as the record held it; the default keeps nothing, an empty map.
impl serde::Serialize for UnreadJson {
    fn serialize<S: serde::Serializer>(&self, into: S) -> Result<S::Ok, S::Error> {
        if self.0.is_empty() {
            return serde::ser::SerializeMap::end(into.serialize_map(Some(0))?);
        }
        let mut kept = serde_json::Deserializer::from_slice(&self.0);
        serde_transcode::transcode(&mut kept, into)
    }
}

/// A value whose text spells it: a type a format's owner reads from a string another program gives. Only a crate that names this one implements it, so no crate reads a whole input as `Spelt<String>`.
pub trait Spells: FromStr<Err: std::error::Error + Send + Sync + 'static> {}

/// A value another program spells as bytes, such as a path or a ref's name git gives, an environment value or an argument: its text read by `T`'s `FromStr`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Spelt<T>(T);

impl<T> Spelt<T> {
    /// The value.
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T: Spells> Spelt<T> {
    /// The value the system string `given` spells.
    ///
    /// # Errors
    /// The string is not text, or spells no `T`.
    pub fn of_os(given: &OsStr) -> Result<T, Fault> {
        Spelt::read_os(given).map(Spelt::into_inner)
    }
}

impl<T: Spells> Format for Spelt<T> {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<Spelt<T>, Fault> {
        (raw.text()?.parse()).map(Spelt).map_err(Fault::misspelled)
    }
}

/// A value another program answers on its one line, such as the commit git names for a revision: the line's text with its ends trimmed, read by `T`'s `FromStr`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OneLine<T>(T);

impl<T> OneLine<T> {
    /// The value.
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T: Spells> Format for OneLine<T> {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<OneLine<T>, Fault> {
        (raw.text()?.trim().parse())
            .map(OneLine)
            .map_err(Fault::misspelled)
    }
}

/// A path the system gives, kept as its bytes with no decode; every input reads as one.
impl Format for PathBuf {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<PathBuf, Fault> {
        Ok(PathBuf::from(OsStr::from_bytes(raw.bytes())))
    }

    fn read_os(given: &OsStr) -> Result<PathBuf, Fault> {
        Ok(PathBuf::from(given))
    }
}

/// The whole text of a test's own fixture, such as a document it compares or a table it checks against. Only a test names it, since `fixtures` is a dev-dependency feature alone.
#[cfg(feature = "fixtures")]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Whole(pub String);

#[cfg(feature = "fixtures")]
impl Whole {
    /// The text `value` prints, which a test compares.
    ///
    /// # Panics
    /// When the value does not print, or prints no UTF-8.
    #[must_use]
    pub fn printed(value: &(impl Print + ?Sized)) -> Whole {
        let mut bytes = Vec::new();
        #[expect(clippy::expect_used, reason = "a test's own value prints")]
        value
            .print(&mut Printer(&mut bytes))
            .expect("the value prints");
        #[expect(clippy::expect_used, reason = "a test's own value prints text")]
        Whole(String::from_utf8(bytes).expect("the value prints text"))
    }
}

#[cfg(feature = "fixtures")]
impl Format for Whole {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<Whole, Fault> {
        Ok(Whole(raw.text()?.to_owned()))
    }
}

#[cfg(feature = "fixtures")]
impl Print for Whole {
    fn print(&self, out: &mut Printer<'_>) -> io::Result<()> {
        out.text(&self.0);
        Ok(())
    }
}

/// `N` ASCII characters held as bytes, which show as text with no decode outside this crate. Its default is `N` NUL characters.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Ascii<const N: usize>([u8; N]);

impl<const N: usize> Default for Ascii<N> {
    fn default() -> Ascii<N> {
        Ascii([0; N])
    }
}

impl<const N: usize> Ascii<N> {
    /// `bytes`, when each is ASCII.
    #[must_use]
    pub const fn new(bytes: [u8; N]) -> Option<Ascii<N>> {
        if bytes.is_ascii() {
            Some(Ascii(bytes))
        } else {
            None
        }
    }

    /// Its characters.
    #[must_use]
    pub fn as_str(&self) -> &str {
        std::str::from_utf8(&self.0).unwrap_or_default()
    }
}
