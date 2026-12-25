//! Reads whole design files and writes them back:
//! `cargo run -p fair-syntax --example file -- FILE…`. It prints each
//! error, and says whether the text written is the text read and whether
//! it reads and writes to the same text again. With `--write DIR` before
//! the files it also saves each text written there under the file's name.
//!
//! `cargo run -p fair-syntax --example file -- --grammar` prints the
//! language's reference, and `--grammar OUT` writes it to the file `OUT`,
//! which is how `GRAMMAR.txt` is made.
#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use fair_form::Whole;
use fair_lang_base::{Diags, FileId};
use fair_os::{Disk, WholeFile as _};
use fair_syntax::Language;

/// Whether `at` reads with no error and writes back to one text.
fn round(language: &Language, index: u32, at: &Path, save: Option<&Path>) -> bool {
    todo!()
}

fn main() -> ExitCode {
    todo!()
}
