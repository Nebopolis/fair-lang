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
    todo!()
}

fn main() -> ExitCode {
    todo!()
}
