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
    let mut found = Vec::new();
    scan(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("src"),
        &mut found,
    );
    assert!(found.is_empty(), "fair-lang reaches outside: {found:#?}");
}

fn scan(dir: &Path, found: &mut Vec<String>) {
    for path in Disk::files_under(dir, |_| false).unwrap() {
        let path = path.as_path();
        let Some(Whole(src)) = Disk::read::<Whole>(path).unwrap().present().unwrap() else {
            panic!("{} reads", path.display());
        };
        let src: String = src.split_whitespace().collect();
        for (at, _) in src.match_indices("std::") {
            let rest = &src[at + "std::".len()..];
            // `std::{fs, path}` names each module in its braces.
            let names = match rest.strip_prefix('{') {
                Some(group) => &group[..group.find('}').unwrap_or(group.len())],
                None => rest.split(',').next().unwrap_or(""),
            };
            for name in names.split(',') {
                let module: String = name
                    .chars()
                    .take_while(|c| c.is_alphanumeric() || *c == '_')
                    .collect();
                if FORBIDDEN.contains(&module.as_str()) {
                    found.push(format!("{}: std::{module}", path.display()));
                }
            }
        }
        for stream in ["stdout(", "stderr("] {
            if src.contains(stream) {
                found.push(format!("{}: {stream}", path.display()));
            }
        }
        // Also `option_env!(`.
        if src.contains("env!(") {
            found.push(format!("{}: env!", path.display()));
        }
    }
}
