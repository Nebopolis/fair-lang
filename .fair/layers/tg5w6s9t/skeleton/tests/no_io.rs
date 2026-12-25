//! fair-lang starts no thread, writes to no standard stream and reads no
//! environment at build time. The root clippy.toml bans the rest of I/O, but
//! not these, which other crates may use.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use std::path::Path;

use fair_form::Whole;
use fair_os::Disk;

const FORBIDDEN: [&str; 1] = ["thread"];

#[test]
fn the_source_starts_no_thread_and_writes_no_stream() {
    todo!()
}

fn scan(dir: &Path, found: &mut Vec<String>) {
    todo!()
}
