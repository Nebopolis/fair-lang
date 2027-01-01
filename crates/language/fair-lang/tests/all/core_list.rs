//! Holds crates outside `fair-std` to the core list: only `std.core`,
//! `std.model` and `std.observed` may be read by the checker, plus the
//! shrinking list of remaining non-core std reads in `tests/known_std_reads.tsv`.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use fair_form::Whole;
use fair_names::marks::Words;
use fair_os::Disk;
use fair_sema::std_items::CORE_WORDS;

/// The three std modules that belong to the core.
const CORE_MODULES: &[&str] = &["core", "model", "observed"];

fn repo_root() -> std::path::PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..")
}

/// Non-core std modules and the top-level names each declares (including `deliver`).
fn non_core_std_decls() -> BTreeMap<String, BTreeSet<String>> {
    let mut map: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let model = fair_deliver::fixture::std().interpreted().model();
    let symbols = model.signed().names().symbols();
    for sym in symbols.ids() {
        let path = symbols.path(sym).to_string();
        let (module, rest) = if let Some(rest) = path.strip_prefix("std.") {
            let Some((m, rest)) = rest.split_once('.') else {
                continue;
            };
            (m, rest)
        } else if let Some(rest) = path.strip_prefix("deliver.") {
            ("deliver", rest)
        } else {
            continue;
        };
        if CORE_MODULES.contains(&module) {
            continue;
        }
        let top = rest.split('.').next().unwrap_or(rest);
        map.entry(module.to_owned())
            .or_default()
            .insert(top.to_owned());
    }
    map
}

/// Collects every non-core std declaration carrying a `given` word read outside `fair-std`.
fn collect_given_reads(found: &mut BTreeSet<String>) {
    let non_std_words: Vec<Words> = CORE_WORDS
        .iter()
        .chain(fair_deliver::words())
        .copied()
        .collect();
    let model = fair_deliver::fixture::std().interpreted().model();
    let names = model.signed().names();
    let symbols = names.symbols();
    for (sym, word) in names.all_marked() {
        if !non_std_words.iter().any(|vocab| vocab.contains(word)) {
            continue;
        }
        let path = symbols.path(sym).to_string();
        let (module, item) = if let Some(rest) = path.strip_prefix("std.") {
            let Some((m, rest)) = rest.split_once('.') else {
                continue;
            };
            (m, rest)
        } else if let Some(rest) = path.strip_prefix("deliver.") {
            ("deliver", rest)
        } else {
            continue;
        };
        if CORE_MODULES.contains(&module) {
            continue;
        }
        found.insert(format!("{module}\t{item}\tgiven"));
    }
}

/// Extracts double-quoted string literals from a single Rust code line (outside comments).
fn string_literals(line: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = line.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/') {
            break;
        }
        if bytes[i] == b'"' {
            let start = i + 1;
            i += 1;
            while i < bytes.len() {
                if bytes[i] == b'\\' {
                    i += 2;
                    continue;
                }
                if bytes[i] == b'"' {
                    out.push(line[start..i].to_owned());
                    i += 1;
                    break;
                }
                i += 1;
            }
            continue;
        }
        i += 1;
    }
    out
}

/// Strips comments and string contents from a line so brace counting reflects code structure.
fn code_braces(line: &str) -> i32 {
    let mut delta = 0i32;
    let bytes = line.as_bytes();
    let mut i = 0;
    let mut in_str = false;
    while i < bytes.len() {
        if in_str {
            if bytes[i] == b'\\' {
                i += 2;
                continue;
            }
            if bytes[i] == b'"' {
                in_str = false;
            }
            i += 1;
            continue;
        }
        if bytes[i] == b'/' && bytes.get(i + 1) == Some(&b'/') {
            break;
        }
        if bytes[i] == b'"' {
            in_str = true;
            i += 1;
            continue;
        }
        if bytes[i] == b'{' {
            delta += 1;
        } else if bytes[i] == b'}' {
            delta -= 1;
        }
        i += 1;
    }
    delta
}

/// Whether `rel` is a production Rust source file outside `fair-std`.
fn is_non_std_prod_rs(rel: &str) -> bool {
    if !Path::new(rel)
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("rs"))
    {
        return false;
    }
    if rel.starts_with("crates/language/fair-std/") {
        return false;
    }
    if rel.contains("/tests/") || rel.ends_with("_tests.rs") || rel.ends_with("/tests.rs") {
        return false;
    }
    true
}

/// Scans production Rust files outside `fair-std` for text lookups of non-core std modules/items.
fn collect_text_reads(
    root: &Path,
    std_decls: &BTreeMap<String, BTreeSet<String>>,
    found: &mut BTreeSet<String>,
) {
    let crates_dir = root.join("crates");
    let mut files: Vec<_> = Disk::files_under(&crates_dir, |_| false).unwrap();
    files.sort();
    for path in files {
        let rel = format!("{}", path.strip_prefix(root).unwrap().display()).replace('\\', "/");
        if !is_non_std_prod_rs(&rel) {
            continue;
        }
        let Some(Whole(src)) = Disk::read::<Whole>(&path).unwrap().present().unwrap() else {
            continue;
        };
        scan_file_text_reads(&rel, &src, std_decls, found);
    }
}

fn scan_file_text_reads(
    rel: &str,
    src: &str,
    std_decls: &BTreeMap<String, BTreeSet<String>>,
    found: &mut BTreeSet<String>,
) {
    let mut brace_depth = 0i32;
    let mut in_cfg_test_attr = false;
    let mut cfg_test_end_depth: Option<i32> = None;
    // Active `strip_prefix("<mod>.")` / `starts_with("<mod>.")` block: (module, exit_depth, matched_any_item)
    let mut active_prefix: Option<(String, i32, bool)> = None;
    let mut bare_mod_refs: BTreeSet<String> = BTreeSet::new();
    let mut in_const_str_slice = false;
    let mut const_slice_items: Vec<String> = Vec::new();
    let mut all_const_slices: Vec<Vec<String>> = Vec::new();

    for raw_line in src.lines() {
        let trimmed = raw_line.trim();
        if let Some(end_depth) = cfg_test_end_depth {
            brace_depth += code_braces(raw_line);
            if brace_depth <= end_depth {
                cfg_test_end_depth = None;
            }
            continue;
        }
        if trimmed == "#[cfg(test)]" {
            in_cfg_test_attr = true;
            continue;
        }
        if in_cfg_test_attr {
            let before = brace_depth;
            brace_depth += code_braces(raw_line);
            if brace_depth > before {
                cfg_test_end_depth = Some(before);
            }
            in_cfg_test_attr = false;
            continue;
        }

        let before_depth = brace_depth;
        let lits = string_literals(raw_line);

        // Track `const FOO: &[&str] = &[ ... ];` arrays for bare module companions (e.g. DELIVER_BUILTINS).
        if trimmed.starts_with("const ") && trimmed.contains("&[&str]") {
            in_const_str_slice = true;
            const_slice_items.clear();
        }
        if in_const_str_slice {
            const_slice_items.extend(lits.iter().cloned());
            if trimmed.ends_with("];") {
                all_const_slices.push(std::mem::take(&mut const_slice_items));
                in_const_str_slice = false;
            }
        }

        // Form A: qualified `"std.<mod>.<item>"` or `"<mod>.<item>"` literals.
        for lit in &lits {
            let norm = lit.strip_prefix("std.").unwrap_or(lit);
            if let Some((m, rest)) = norm.split_once('.') {
                if rest.is_empty() {
                    // Form B: `"<mod>."` or `"std.<mod>."` prefix check.
                    if std_decls.contains_key(m)
                        && (raw_line.contains("strip_prefix") || raw_line.contains("starts_with"))
                    {
                        active_prefix = Some((m.to_owned(), before_depth, false));
                    }
                } else if let Some(decls) = std_decls.get(m) {
                    let top = rest.split('.').next().unwrap_or(rest);
                    if decls.contains(top) {
                        found.insert(format!("{m}\t{rest}\ttext:{rel}"));
                    }
                }
            } else if let Some((ref m, _, ref mut matched)) = active_prefix
                && let Some(decls) = std_decls.get(m)
                && decls.contains(lit)
            {
                found.insert(format!("{m}\t{lit}\ttext:{rel}"));
                *matched = true;
            }

            // Form C: bare module comparison (`== "<mod>"` or `!= "<mod>"`).
            if std_decls.contains_key(lit)
                && (raw_line.contains(&format!("== \"{lit}\""))
                    || raw_line.contains(&format!("!= \"{lit}\"")))
            {
                bare_mod_refs.insert(lit.clone());
                found.insert(format!("{lit}\t*\ttext:{rel}"));
            }
        }

        brace_depth += code_braces(raw_line);
        if let Some((m, exit_depth, matched)) = &active_prefix
            && brace_depth <= *exit_depth
        {
            if !matched {
                found.insert(format!("{m}\t*\ttext:{rel}"));
            }
            active_prefix = None;
        }
    }

    // For files comparing a bare module name (like `design.rs` checking `"deliver"`),
    // also record any const `&[&str]` slice whose entries are all declared items of that module.
    for m in &bare_mod_refs {
        let Some(decls) = std_decls.get(m) else {
            continue;
        };
        for slice in &all_const_slices {
            if !slice.is_empty() && slice.iter().all(|item| decls.contains(item)) {
                for item in slice {
                    found.insert(format!("{m}\t{item}\ttext:{rel}"));
                }
            }
        }
    }
}

#[test]
fn crates_outside_fair_std_only_read_core_and_known_std_list() {
    let root = repo_root();
    let std_decls = non_core_std_decls();

    let mut found = BTreeSet::new();
    collect_given_reads(&mut found);
    collect_text_reads(&root, &std_decls, &mut found);

    let list_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/known_std_reads.tsv");
    let Some(Whole(text)) = Disk::read::<Whole>(&list_path).unwrap().present().unwrap() else {
        panic!("{} is missing", list_path.display());
    };
    let known: BTreeSet<String> = text
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(str::to_owned)
        .collect();

    let added: Vec<_> = found.difference(&known).collect();
    let gone: Vec<_> = known.difference(&found).collect();
    assert!(
        added.is_empty() && gone.is_empty(),
        "known_std_reads.tsv holds the std reads outside std.core, std.model and std.observed.\n\
         Added (not on list): {added:#?}\n\
         No longer looked up (remove from list): {gone:#?}"
    );
}
