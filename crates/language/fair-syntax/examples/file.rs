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
    let path = at.display();
    let text = match Disk::read::<Whole>(at) {
        Ok(read) => match read.present() {
            Ok(Some(Whole(text))) => text,
            Ok(None) => {
                println!("{path}: no such file");
                return false;
            }
            Err(why) => {
                println!("{path}: {why}");
                return false;
            }
        },
        Err(why) => {
            println!("{path}: {why}");
            return false;
        }
    };
    let file = language.read(FileId::of_design(index), &text);
    let found = Diags::of(&file).into_iter().count();
    for diag in Diags::of(&file) {
        let before = text.get(..diag.at().start() as usize).unwrap_or_default();
        let line = before.matches('\n').count().saturating_add(1);
        println!("{path}:{line}: {}", diag.what());
    }
    let lines = file.line_count();
    let Ok(written) = language.write(&file) else {
        println!("{path}: {lines} lines, {found} errors, not written");
        return false;
    };
    let again = language.write(&language.read(FileId::of_design(index), &written));
    let (first, second) = (written == text, again.as_deref() == Ok(&*written));
    for (read, wrote) in text.lines().zip(written.lines()) {
        if read != wrote {
            println!("{path}: read  {read}\n{path}: wrote {wrote}");
        }
    }
    println!(
        "{path}: {lines} lines, {found} errors, written as read: {first}, written the same again: {second}"
    );
    if let (Some(dir), Some(name)) = (save, at.file_name())
        && let Err(why) = dir.join(name).write_whole(&Whole(written))
    {
        println!("{path}: {why}");
        return false;
    }
    found == 0 && second
}

fn main() -> ExitCode {
    let args: Vec<OsString> = fair_os::Env::args();
    let language = Language::new();
    let (save, files) = match args.as_slice() {
        [flag] if flag == "--grammar" => {
            print!("{}", language.reference());
            return ExitCode::SUCCESS;
        }
        [flag, out] if flag == "--grammar" => {
            return match Path::new(out).write_whole(&Whole(language.reference())) {
                Ok(()) => ExitCode::SUCCESS,
                Err(why) => {
                    println!("{}: {why}", Path::new(out).display());
                    ExitCode::FAILURE
                }
            };
        }
        [flag, dir, files @ ..] if flag == "--write" => (Some(Path::new(dir)), files),
        files => (None, files),
    };
    let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
    let mut clean = !files.is_empty();
    for (index, path) in (0..).zip(&files) {
        clean &= round(&language, index, path, save);
    }
    if clean {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
