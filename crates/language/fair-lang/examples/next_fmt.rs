//! Loads design files in the new syntax as one design and formats it:
//! `cargo run -p fair-lang --example next_fmt -- FILE…`. It prints each
//! file that cannot be formatted with its reason, and whether the design
//! formats and formats again to the same bytes. It reads each file under
//! its own name, so it says nothing of names.
#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::process::ExitCode;

use fair_base::{DesignFile, DesignPath, Spelt, TextFile};
use fair_lang::{Declarations, Design, DesignFiles, DesignText, Finding, Std};
use fair_os::Disk;

/// Std loaded over the language's test kinds.
fn loaded() -> Result<Std, String> {
    let kinds = fair_lang::fixture::kinds().map_err(|why| why.to_string())?;
    let declarations = Declarations::new(kinds, Vec::new()).map_err(|why| why.to_string())?;
    Std::load(&declarations).map_err(|why| why.to_string())
}

fn main() -> ExitCode {
    let std = match loaded() {
        Ok(std) => std,
        Err(why) => {
            println!("{why}");
            return ExitCode::FAILURE;
        }
    };
    let mut files = BTreeMap::new();
    for arg in fair_os::Env::args().into_iter().map(PathBuf::from) {
        let name = arg.file_name().unwrap_or_default();
        let read = |path: DesignPath| {
            let text = Disk::read::<DesignText>(&arg).ok()?.present().ok()??;
            Some((path, text))
        };
        let Some((path, text)) = Spelt::<DesignPath>::of_os(name).ok().and_then(read) else {
            println!("{}: not a design file that can be read", arg.display());
            return ExitCode::FAILURE;
        };
        files.insert(path, text);
    }
    let load = |fair: BTreeMap<DesignPath, DesignText>| {
        let files: DesignFiles = (fair.into_iter())
            .map(|(path, text)| (DesignFile::fair(path), text))
            .collect();
        Design::load(&std, files)
    };
    let design = load(files.clone());
    let formatted = match design.fmt(None) {
        Ok(formatted) => formatted,
        Err(why) => {
            println!("{why}");
            let checked = design.check(None, Vec::new());
            let parse = |found: &&Finding| {
                found
                    .key()
                    .code
                    .is_word(&fair_base::fixed!(fair_base::Name, "parse"))
            };
            for found in checked.findings().iter().filter(parse) {
                println!("{}: {}", found.at(), fair_base::Plainly(found.text()));
            }
            return ExitCode::FAILURE;
        }
    };
    let fair_only = |file: &TextFile| file.as_fair().is_some();
    let as_read = !formatted.files().keys().any(fair_only);
    let mut texts = files;
    texts.extend(
        (formatted.files().iter())
            .filter_map(|(file, text)| Some((file.as_fair()?.clone(), text.clone()?))),
    );
    let again = load(texts).fmt(None);
    let stable = again.is_ok_and(|again| !again.files().keys().any(fair_only));
    println!("formatted as read: {as_read}, formatted the same again: {stable}");
    if stable {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
