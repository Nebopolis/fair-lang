//! Whose failure an error is, which every crate's error states once. Not
//! named `Fault`, which a read's fault is; the module is `whose`, since the
//! variants' types take the name `failure`.

use std::fmt;

use fair_derive::{Is, Leaf, facts};

use crate::{Unparsed, Variants};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Is, Leaf, Variants)]
#[is(on = Failure, facts = FailureFacts, has, phrased, forward(Word, FromStr(err = Unparsed)))]
#[variants(spelled(what = "kind of failure"))]
pub(crate) enum Whose {
    /// What was asked names nothing.
    #[is(built)]
    NotFound,
    /// What was asked is not allowed in this state.
    #[is(built)]
    Refused,
    /// What was asked was stopped.
    #[is(built)]
    Stopped,
    /// A file or the disk failed.
    #[is(built)]
    Io,
    /// Git failed, or a revision's file did not read.
    #[is(built)]
    Git,
    /// The machine's settings.
    #[is(built)]
    Config,
    /// What a file, a person or a worker gave does not read as it must.
    #[is(built)]
    Invalid,
    /// A program or a step of the runtime failed.
    #[is(built)]
    Process,
    /// A worker did not do what its task asks.
    #[is(built)]
    Worker,
    /// A rule of the tool's own broke.
    #[is(built)]
    Broken,
}

/// Whose failure an error is and of what kind: the one table the protocol's
/// error, the host and each crate's `failure()` share. Saved and sent by its
/// word: `not_found`, `refused` and the rest. Another crate states its own
/// facts of each kind as a row on [`failure`]'s types.
#[derive(Clone, Copy, Debug, Leaf)]
pub struct Failure(pub(crate) Whose);

/// What each kind of failure states.
#[facts(of = Failure)]
pub(crate) trait FailureFacts: crate::Is<Failure> {
    /// Whether the files a check read are at fault, so the check of those files failed, rather than the machine that read them.
    const OF_THE_FILES: bool;
}

/// One row per kind: whether the files are at fault.
macro_rules! failures {
    ($($kind:ident: $files:literal;)*) => {$(
        impl FailureFacts for failure::$kind {
            const OF_THE_FILES: bool = $files;
        }
    )*};
}

failures! {
    NotFound: false;
    Refused: false;
    Stopped: false;
    Io: false;
    Git: false;
    Config: false;
    Invalid: true;
    Process: false;
    Worker: true;
    Broken: false;
}

/// A person reads a kind as plain words.
impl fmt::Display for Failure {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self.0 {
            Whose::NotFound => "not found",
            Whose::Refused => "refused",
            Whose::Stopped => "stopped",
            Whose::Io => "I/O failure",
            Whose::Git => "git failure",
            Whose::Config => "bad setting",
            Whose::Invalid => "invalid",
            Whose::Process => "process failure",
            Whose::Worker => "worker failure",
            Whose::Broken => "host fault",
        })
    }
}

/// An error that states whose failure it is and of what kind, the one answer each crate's error gives, beside its [`OwnWords`](crate::OwnWords).
pub trait Fails: crate::OwnWords {
    /// Whose failure it is and of what kind.
    fn failure(&self) -> Failure;
}

/// A failure kept as a fact that crosses a process and saves: its kind and its error's typed words. Only [`SaidFailure::of`] makes one, of an error that states its kind, so the kind is the error's own.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct SaidFailure<R = crate::Cited> {
    kind: Failure,
    words: crate::WordsOf<R, crate::OwnCrate>,
}

impl<R: crate::Citation> SaidFailure<R> {
    /// The failure `error` says, widened into `R`.
    #[must_use]
    pub fn of<E: Fails>(error: &E) -> SaidFailure<R>
    where
        R: From<E::Ref>,
    {
        SaidFailure {
            kind: error.failure(),
            words: error.words().widen(),
        }
    }

    /// Whose failure it is and of what kind.
    #[must_use]
    pub fn kind(&self) -> Failure {
        self.kind
    }

    /// The error's typed words, authored by the crate that failed.
    #[must_use]
    pub fn words(&self) -> &crate::WordsOf<R, crate::OwnCrate> {
        &self.words
    }

    /// The same failure in a wider owner's references, each made by `From`.
    #[must_use]
    pub fn widen<R2: crate::Citation + From<R>>(self) -> SaidFailure<R2> {
        SaidFailure {
            kind: self.kind,
            words: self.words.widen(),
        }
    }
}

/// Its words' pieces.
impl<R: crate::Citation> crate::TypedText for SaidFailure<R> {
    type Ref = R;

    fn render<T: crate::Render<R> + ?Sized>(&self, to: &mut T) -> fmt::Result {
        self.words.render(to)
    }
}

/// The error's words, read plainly.
impl<R: crate::Citation> fmt::Display for SaidFailure<R> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        crate::Plainly(&self.words).fmt(f)
    }
}
