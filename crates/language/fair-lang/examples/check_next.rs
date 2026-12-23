//! Loads folders of design files in the new syntax and checks each
//! through the facade: `cargo run -p fair-lang --example check_next --
//! DIR…`. For each folder it prints what the ledger says of each goal,
//! each finding with its key, marked `UNREAD` where the key's text does
//! not read back to it, each open item, then the findings by kind and by
//! code and the ledger's rows by what became of them.
#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::Instant;

use fair_base::{DesignFile, Spelt};
use fair_lang::{Declarations, Design, DesignFiles, DesignText, Std};
use fair_os::{Disk, Env};

/// Reads every design file under `root` into `files`, by its path from `root`.
fn read(root: &Path, files: &mut DesignFiles) -> Result<(), String> {
    if !Disk::is_folder(root) {
        return Err(format!("{}: no such folder", root.display()));
    }
    for at in Disk::files_under(root, |_| false).map_err(|why| why.to_string())? {
        let at = at.as_path();
        let from_root = at.strip_prefix(root).unwrap_or(at);
        let Some(file) = Spelt::<DesignFile>::of_os(from_root.as_os_str())
            .ok()
            .and_then(DesignFile::into_text)
        else {
            continue;
        };
        if let Some(text) = Disk::read::<DesignText>(at)
            .map_err(|why| format!("{}: {why}", at.display()))?
            .present()
            .map_err(|why| format!("{}: {why}", at.display()))?
        {
            files.put(&file, text);
        }
    }
    Ok(())
}

/// Counts as one line.
fn line(counts: &BTreeMap<String, usize>) -> String {
    let each = counts.iter().map(|(name, count)| format!("{name} {count}"));
    each.collect::<Vec<_>>().join(", ")
}

/// Checks `design`, and prints what the ledger says of each goal, each
/// finding with its key, each open item, and the counts. Whether it
/// found no error.
fn check(design: &Design) -> bool {
    let started = Instant::now();
    let checked = design.check(None, Vec::new());
    let ledger = design.ledger();
    println!("checked in {} ms", started.elapsed().as_millis());
    let mut rows: BTreeMap<String, usize> = BTreeMap::new();
    for row in ledger.rows() {
        let place = &row.at;
        println!("goal {row}");
        *rows.entry(row.became().to_string()).or_default() += 1;
        if !row.laws.is_empty() {
            let laws: Vec<String> = row.laws.iter().map(ToString::to_string).collect();
            println!("proved {place} with laws {}", laws.join(", "));
        }
    }
    let (mut kinds, mut codes) = (BTreeMap::new(), BTreeMap::new());
    for found in checked.findings() {
        let code = found.key().code;
        *kinds.entry(code.kind().to_string()).or_default() += 1;
        *codes.entry(code.to_string()).or_default() += 1;
        let severity = found.severity();
        let place = found.at();
        println!(
            "found {severity}[{code}] {place} {}",
            fair_base::Plainly(found.text())
        );
        println!("key {}", fair_base::Word::word(found.key()));
    }
    for item in checked.open() {
        let kind = &item.kind;
        println!(
            "open [{kind}] {} {}",
            item.at,
            fair_base::Plainly(item.text())
        );
    }
    println!(
        "findings {}, by kind: {}; by code: {}; open items {}, ledger rows {}",
        kinds.values().sum::<usize>(),
        line(&kinds),
        line(&codes),
        checked.open().len(),
        ledger.rows().len()
    );
    println!("ledger: {}", line(&rows));
    (checked.findings().iter()).all(|found| !found.severity().is_error())
}

/// Std loaded over the language's test kinds, as the cases are written.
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
    let mut clean = true;
    for dir in Env::args()
        .into_iter()
        .map(PathBuf::from)
        .filter(|arg| !arg.display().to_string().starts_with("--"))
    {
        let mut files = DesignFiles::default();
        if let Err(why) = read(&dir, &mut files) {
            println!("{why}");
            return ExitCode::FAILURE;
        }
        println!("== {}", dir.display());
        let started = Instant::now();
        let design = Design::load(&std, files);
        println!("loaded in {} µs", started.elapsed().as_micros());
        clean &= check(&design);
    }
    if clean {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
