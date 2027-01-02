//! LANGUAGE.md lists std's names as std declares them, cites no std
//! module or name std lacks, and shows only what the grammar reads, and
//! every `.fair` snippet in the plugin's skills parses under the current
//! grammar.

#![forbid(clippy::disallowed_methods, clippy::disallowed_types)]
#![allow(clippy::unwrap_used, reason = "test helpers fail loudly")]

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use fair_base::{DesignFile, DesignPath, Name};
use fair_form::Whole;
use fair_lang::{Design, Std, StdModuleNames, TopicWord};
use fair_os::Disk;

const START: &str = "<!-- std's names, as `fair reference std` prints them -->\n";
const END: &str = "<!-- end of std's names -->";

/// The text of the reference or the skill at `path`, which the test compares with std.
fn text(path: &Path) -> String {
    let Some(Whole(text)) = Disk::read::<Whole>(path).unwrap().present().unwrap() else {
        panic!("{} reads", path.display());
    };
    text
}

/// Std loaded over the language's test kinds.
fn loaded() -> fair_lang::Std {
    let kinds = fair_lang::fixture::kinds().unwrap();
    let declarations = fair_lang::Declarations::new(kinds, Vec::new()).unwrap();
    fair_lang::Std::load(&declarations).unwrap()
}

/// Whether `module` declares `name` at its top.
fn declares(module: &StdModuleNames, name: &Name) -> bool {
    module.declares(name)
}

#[test]
fn the_language_lists_std_as_std_declares_it_and_cites_only_what_std_has() {
    let spec = text(&Path::new(env!("CARGO_MANIFEST_DIR")).join("LANGUAGE.md"));
    let std = loaded();
    let (_, after) = spec.split_once(START).unwrap();
    let (listed, _) = after.split_once(END).unwrap();
    let std_topic: TopicWord = "std".parse().unwrap();
    assert_eq!(
        listed,
        std.reference(&std.topic(Some(&std_topic)).unwrap())
            .to_string(),
        "regenerate the list with `fair reference std`"
    );
    let names = std.names();
    let cited = spec.split('`').skip(1).step_by(2);
    for cite in cited.filter(|one| one.starts_with("std.")) {
        let mut steps = cite.split('.').skip(1);
        let Some(module) = steps.next().and_then(|step| step.parse::<Name>().ok()) else {
            continue;
        };
        let Some(listed) = names.iter().find(|one| one.module == module) else {
            // The module std is read with beside the library's lists no names, and its source is the reference's.
            let word: TopicWord = format!("std.{module}").parse().unwrap();
            let topic = std.topic(Some(&word));
            assert!(topic.is_ok(), "`{cite}` cites no std module");
            continue;
        };
        if let Some(name) = steps.next().and_then(|step| step.parse::<Name>().ok()) {
            assert!(
                declares(listed, &name),
                "`{cite}` cites no name of std.{module}"
            );
        }
    }
}

#[test]
fn the_writing_skill_cites_only_modules_and_names_std_has() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugin/skills/fair-compact");
    let skill = text(&root.join("SKILL.md"));
    let std = loaded();
    let names = std.names();
    let kinds_topic: TopicWord = "kinds".parse().unwrap();
    let kinds_ref = std
        .reference(&std.topic(Some(&kinds_topic)).unwrap())
        .to_string();
    let word = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_';
    for cite in inline_code_spans(&skill) {
        let pieces: Vec<&str> = cite.split(|c: char| !word(c) && c != '.').collect();
        for piece in pieces {
            let mut steps = piece.trim_start_matches("std.").split('.');
            let (Some(module), Some(name)) = (steps.next(), steps.next()) else {
                continue;
            };
            let module = module.parse::<Name>().ok();
            let listed = names.iter().any(|one| Some(&one.module) == module.as_ref());
            assert!(
                !piece.starts_with("std.") || listed,
                "`{cite}` cites no std module `{piece}`"
            );
            let (Some(module), Some(name)) = (module.filter(|_| listed), name.parse::<Name>().ok())
            else {
                continue;
            };
            if !piece.starts_with("std.") && kinds_ref.contains(&format!("{module}.{name}")) {
                continue;
            }
            let topic: TopicWord = format!("std.{module}").parse().unwrap();
            let source = (std.reference(&std.topic(Some(&topic)).unwrap())).to_string();
            let words = source.split(|c: char| !word(c));
            assert!(
                words.into_iter().any(|one| one == name.as_str()),
                "`{cite}` cites no name `{name}` of std.{module}"
            );
        }
    }
}

#[test]
fn every_skill_fair_snippet_parses_and_primed_call_is_rejected() {
    let std = loaded();
    let skills_root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../plugin/skills");
    let mut skill_files: Vec<_> = Disk::files_under(&skills_root, |_| false)
        .unwrap()
        .into_iter()
        .filter(|rel| rel.file_name().is_some_and(|n| n == "SKILL.md"))
        .collect();
    skill_files.sort();
    assert!(
        !skill_files.is_empty(),
        "found skill files under plugin/skills"
    );

    let mut total_checked = 0usize;
    let mut fair_compact_text = None;
    for rel in &skill_files {
        let content = text(&skills_root.join(rel));
        if rel.ends_with("fair-compact/SKILL.md") {
            fair_compact_text = Some(content.clone());
        }
        let (checked, failures) = check_skill_snippets(&std, &content);
        assert!(
            failures.is_empty(),
            "{} has {} snippet(s) that fail to parse:\n{}",
            rel.display(),
            failures.len(),
            failures.join("\n")
        );
        total_checked += checked;
    }
    assert!(
        total_checked >= 40,
        "expected to check at least 40 .fair snippets across skills, checked {total_checked}"
    );

    // Regression check: restoring the invalid primed call `store.content(f)'` must fail.
    let fair_compact = fair_compact_text.unwrap();
    assert!(
        fair_compact.contains("store.content(f') := x"),
        "fair-compact/SKILL.md should use `store.content(f') := x`"
    );
    let broken_prime = fair_compact.replace("store.content(f') := x", "store.content(f)' := x");
    let (_, failures) = check_skill_snippets(&std, &broken_prime);
    assert!(
        failures
            .iter()
            .any(|msg| msg.contains("store.content(f)' := x")),
        "putting `store.content(f)' := x` back must fail parsing, got: {failures:?}"
    );

    // Regression check: restoring removed empty-map symbol `∅` must fail.
    let broken_empty = fair_compact.replace("An empty map is `{}`.", "An empty map is `∅`.");
    let (_, failures) = check_skill_snippets(&std, &broken_empty);
    assert!(
        failures.iter().any(|msg| msg.contains('∅')),
        "putting `∅` back must fail parsing, got: {failures:?}"
    );
}

/// Lines around each place where the grammar reads a part of one, with `SPAN` where the part stands.
const PLACES: &[&str] = &[
    "SPAN",
    "SPAN { a: int }",
    "SPAN must then p",
    "SPAN b { c }",
    "flow SPAN",
    "rule r must then SPAN",
    "rule r must then SPAN · p",
    "rule r must then x SPAN",
    "rule r must then xSPAN",
    "rule r SPAN",
    "rule r SPAN must then p",
    "rule r must SPAN",
    "rule r must SPAN then p",
    "const c: int = SPAN",
    "const c: int = 1 SPAN",
    "const c: int = min x ∈ s SPAN",
    "const c: int = SPAN | _ → 1",
    "const c: int = match x SPAN",
    "const c: int = match x SPAN → 1",
    "const c: int = match x | SPAN → 1",
    "const c: int = match x | [SPAN] → 1",
    "type t = SPAN",
    "enum e = SPAN",
    "enum e = a SPAN",
    "record r { SPAN }",
    "record r { a: int SPAN }",
    "record r { a: int } SPAN",
    "record r { a: int }\n  SPAN",
    "record r { a: int }\n  provides i\n    SPAN",
    "via a.b SPAN",
    "via a.b { SPAN }",
    "fn SPAN",
    "fn f SPAN",
    "fn f(SPAN) → int",
    "fn f → int SPAN",
    "fn f → int = 1\n  SPAN",
    "effect e SPAN",
    "interface i\n  SPAN",
    "interface i\n  op o SPAN",
    "interface i\n  op o() SPAN",
    "component c\n  SPAN",
    "machine m SPAN",
    "machine m SPAN initial a",
    "SPAN over s initial a",
    "machine m over s initial a SPAN",
    "machine m over s initial a\n  SPAN",
    "machine m over s initial a\n  SPAN → b",
    "machine m over s initial a\n  a SPAN",
    "machine m over s initial a\n  a SPAN → b",
    "machine m over s initial a\n  a on b SPAN",
    "machine m over s initial a\n  a on b → c SPAN",
    "machine m over s initial a\n  a on b\n    SPAN",
    "machine m over s initial a\n  a on b\n    SPAN → c",
];

/// The spans of `spans` that no place of a line reads, with `dots` for what an ellipsis leaves out.
fn read_nowhere(std: &Std, spans: Vec<String>, dots: &str) -> Vec<String> {
    PLACES.iter().fold(spans, |left, place| {
        let files: BTreeMap<DesignFile, fair_lang::DesignText> = (left.iter().enumerate())
            .map(|(at, span)| {
                let path: DesignPath = format!("s{at}.fair").parse().unwrap();
                let line = place.replace("SPAN", &replace_doc_ellipses(span, dots));
                let source = format!("# fair\n{line}\n");
                let text =
                    <fair_lang::DesignText as fair_form::Format>::read_bytes(source.as_bytes());
                (DesignFile::fair(path), text.unwrap())
            })
            .collect();
        let design = Design::load(std, files.into_iter().collect());
        let unread: BTreeSet<String> = design.unread().iter().map(ToString::to_string).collect();
        (left.into_iter().enumerate())
            .filter(|(at, _)| unread.contains(&format!("s{at}.fair")))
            .map(|(_, span)| span)
            .collect()
    })
}

/// Whether `span` is a command, a path or a name of Rust.
fn is_outside_fair(span: &str) -> bool {
    let is_path = span.contains('/') && !span.contains(' ');
    span.starts_with("fair ") || is_path || span.contains("::") || span.ends_with('!')
}

/// The grammar as the reference prints it, without where a comment may stand.
fn grammar(std: &Std) -> String {
    let topic: TopicWord = "grammar".parse().unwrap();
    let printed = std.reference(&std.topic(Some(&topic)).unwrap()).to_string();
    printed.replace("{ABOVE} ", "").replace(" [BESIDE]", "")
}

#[test]
fn the_language_shows_only_what_the_grammar_reads() {
    let spec = text(&Path::new(env!("CARGO_MANIFEST_DIR")).join("LANGUAGE.md"));
    let std = loaded();
    let grammar = grammar(&std);
    let mut wrong = Vec::new();

    for (label, block) in fenced_blocks(&spec) {
        match label.as_str() {
            "ebnf" => wrong.extend(
                (block.lines())
                    .filter(|line| !grammar.lines().any(|of| of == *line))
                    .map(|line| format!("no line of the grammar: {line}")),
            ),
            "fair" => {
                let source = format!("# fair\n{}", block.trim_start_matches("# fair\n"));
                wrong.extend(parse_error(&std, &source).map(|why| format!("{why}:\n{block}")));
            }
            "text" => {}
            _ => wrong.push(format!(
                "a block that is no `fair`, `ebnf` or `text`:\n{block}"
            )),
        }
    }

    let is_token = |word: &str| {
        grammar.contains(&format!("\"{word}\"")) || grammar.contains(&format!("'{word}'"))
    };
    let spans: BTreeSet<String> = (inline_code_spans(&spec).into_iter())
        .filter(|span| !is_outside_fair(span) && !span.split(' ').all(is_token))
        .collect();
    let left = read_nowhere(&std, spans.into_iter().collect(), "placeholder");
    let left = read_nowhere(&std, left, "etc");
    wrong.extend(left.iter().map(|span| format!("reads nowhere: {span}")));
    assert!(
        wrong.is_empty(),
        "LANGUAGE.md: {}\n{}",
        wrong.len(),
        wrong.join("\n")
    );
}

/// Extracts Markdown inline code spans outside fenced code blocks, preserving
/// single backticks inside double-backtick spans.
fn inline_code_spans(markdown: &str) -> Vec<String> {
    let mut spans = Vec::new();
    let mut in_fence = false;
    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("```") {
            in_fence = !in_fence;
            continue;
        }
        if in_fence {
            continue;
        }
        let bytes = line.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] != b'`' {
                i += 1;
                continue;
            }
            let open_start = i;
            while i < bytes.len() && bytes[i] == b'`' {
                i += 1;
            }
            let ticks = i - open_start;
            let content_start = i;
            let mut found_end = None;
            while i < bytes.len() {
                if bytes[i] != b'`' {
                    i += 1;
                    continue;
                }
                let close_start = i;
                while i < bytes.len() && bytes[i] == b'`' {
                    i += 1;
                }
                if i - close_start == ticks {
                    found_end = Some(close_start);
                    break;
                }
            }
            if let Some(close_start) = found_end {
                let raw = &line[content_start..close_start];
                let inner = if raw.len() >= 2
                    && raw.starts_with(' ')
                    && raw.ends_with(' ')
                    && raw.bytes().any(|b| b != b' ')
                {
                    &raw[1..raw.len() - 1]
                } else {
                    raw
                };
                spans.push(inner.to_owned());
            } else {
                // Unmatched backtick run: continue after the opening run.
                i = content_start;
            }
        }
    }
    spans
}

/// Extracts fenced `.fair` code blocks (either labeled `fair` or starting with `# fair`).
fn fenced_fair_blocks(markdown: &str) -> Vec<String> {
    (fenced_blocks(markdown).into_iter())
        .filter(|(label, body)| label == "fair" || body.trim_start().starts_with("# fair"))
        .map(|(_, body)| body)
        .collect()
}

/// Each fenced code block with its label.
fn fenced_blocks(markdown: &str) -> Vec<(String, String)> {
    let mut blocks = Vec::new();
    let mut current: Option<(String, String)> = None;
    for line in markdown.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("```") {
            if let Some(block) = current.take() {
                blocks.push(block);
            } else {
                current = Some((rest.trim().to_owned(), String::new()));
            }
        } else if let Some((_, body)) = &mut current {
            body.push_str(line);
            body.push('\n');
        }
    }
    blocks
}

/// Checks every `.fair` snippet in `markdown` with `fair_lang::Design::load`,
/// returning `(checked_count, failure_messages)`.
fn check_skill_snippets(std: &Std, markdown: &str) -> (usize, Vec<String>) {
    let mut checked = 0usize;
    let mut failures = Vec::new();

    for block in fenced_fair_blocks(markdown) {
        checked += 1;
        let source = if block.trim_start().starts_with("# fair") {
            block.clone()
        } else {
            format!("# fair\n{block}\n")
        };
        if let Some(err) = parse_error(std, &source) {
            failures.push(format!("fenced block failed to parse ({err}):\n{block}"));
        }
    }

    for span in inline_code_spans(markdown) {
        let Some(source) = wrap_fair_snippet(&span) else {
            continue;
        };
        checked += 1;
        if let Some(err) = parse_error(std, &source) {
            failures.push(format!(
                "`{span}` failed to parse as `{}` ({err})",
                source.trim()
            ));
        }
    }

    (checked, failures)
}

/// Parses `source` as a single `.fair` design file and returns the first syntax
/// or form diagnostic (`parse.*` or `types.form`) if any line failed.
fn parse_error(std: &Std, source: &str) -> Option<String> {
    let path: DesignPath = "snippet.fair".parse().unwrap();
    let text = <fair_lang::DesignText as fair_form::Format>::read_bytes(source.as_bytes()).unwrap();
    let files: BTreeMap<DesignFile, fair_lang::DesignText> =
        [(DesignFile::fair(path), text)].into();
    let design = Design::load(std, files.into_iter().collect());
    let checked = design.check(Vec::new());
    if !design.unread().is_empty() {
        let diag = checked
            .findings()
            .iter()
            .find(|f| {
                f.key()
                    .code
                    .is_word(&fair_base::fixed!(fair_base::Name, "parse"))
            })
            .map_or_else(
                || "unread line".to_owned(),
                |f| fair_base::Plainly(f.text()).to_string(),
            );
        return Some(diag);
    }
    checked
        .findings()
        .iter()
        .find(|f| f.key().code.to_string() == "types.form")
        .map(|f| fair_base::Plainly(f.text()).to_string())
}

/// Writes `dots` for each ellipsis (`...` or `…`) outside a text literal, so
/// the real grammar reads the rest of the snippet. An ellipsis right before a
/// name is a spread of the language and stays.
fn replace_doc_ellipses(snippet: &str, dots: &str) -> String {
    let is_spread =
        |after: &str| after.starts_with(|c: char| c.is_alphanumeric() || c == '_' || c == '@');
    let mut out = String::with_capacity(snippet.len());
    let (mut rest, mut in_text) = (snippet, false);
    while let Some(ch) = rest.chars().next() {
        let after = rest.strip_prefix("...").or_else(|| rest.strip_prefix('…'));
        if let Some(after) = after.filter(|after| !in_text && !is_spread(after)) {
            out.push_str(dots);
            rest = after;
            continue;
        }
        in_text ^= ch == '"' && !out.ends_with('\\');
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    out
}

/// Whether `s` is CLI, shell, MCP tool, TOML, or diagnostic inline code rather
/// than a `.fair` snippet.
fn is_non_fair_code(s: &str) -> bool {
    const PREFIXES: &[&str] = &[
        "fair ",
        "fairbanks ",
        "design ",
        "check ",
        "reference ",
        "git ",
        "claude ",
        "cargo ",
        "cat ",
        "cp ",
        "--",
        "severity[",
        "review(",
        "decide(",
        "answer(",
        "run(",
        "show(",
        "start(",
        "undo(",
        "commit(",
        "override(",
        "finish(",
        "check(",
    ];
    PREFIXES.iter().any(|p| s.starts_with(p))
        || matches!(
            s,
            "# fair"
                | "mode = \"tooled\""
                | "mode: \"in_session\""
                | "++"
                | "?"
                | "∈"
                | "∖"
                | "∩"
                | "∪"
                | "⊆"
                | ":="
                | ":∈"
                | "◇≤"
                | "◇≤d"
        )
}

/// Returns a complete `# fair` file wrapping `span` when `span` is a `.fair`
/// rule, expression, declaration, attribute, or clause snippet; returns `None`
/// for non-`.fair` inline code (CLI commands, file paths, tool names, etc.).
fn wrap_fair_snippet(span: &str) -> Option<String> {
    let s = span.trim();
    if s.is_empty() || is_non_fair_code(s) {
        return None;
    }

    let norm = replace_doc_ellipses(s, "placeholder");

    let top_prefixes = [
        "use ",
        "via ",
        "pub const ",
        "const ",
        "var ",
        "type ",
        "fn ",
        "effect ",
        "flow ",
        "deliver.check ",
        "deliver.page ",
        "store.file ",
    ];
    if top_prefixes.iter().any(|p| norm.starts_with(p)) {
        return Some(format!("# fair\n{norm}\n"));
    }

    if norm.starts_with("rule ") {
        return Some(if norm.contains(" then ") {
            format!("# fair\n{norm}\n")
        } else {
            format!("# fair\n{norm} must then true\n")
        });
    }
    if norm.starts_with("when ") {
        let preamble = "# fair\nconst d: duration = 1s\n";
        return Some(if norm.contains(" then ") {
            format!("{preamble}rule r must {norm}\n")
        } else {
            format!("{preamble}rule r must {norm} then true\n")
        });
    }
    if norm.starts_with("then ") {
        return Some(format!("# fair\nrule r must {norm}\n"));
    }
    if norm == "by check" {
        return Some(format!("# fair\nrule r must {norm} then true\n"));
    }

    if let Some(wrapped) = wrap_fragment(&norm) {
        return Some(wrapped);
    }

    let has_fair_expr_marker = norm.contains([
        '∧', '∨', '¬', '⇒', '⇔', '∀', '∃', '∈', '∉', '⊆', '≠', '≤', '≥', '◇', '□', '·', '∅',
    ]) || has_fair_prime(&norm)
        || norm == "{}"
        || norm.contains(" < ")
        || norm.contains(" > ")
        || norm.contains(":=")
        || norm.contains(":∈")
        || norm.starts_with("attr_of(")
        || (norm.contains(" { ") && norm.contains(" = ") && !norm.starts_with('{'));
    has_fair_expr_marker.then(|| {
        format!(
            "# fair\nuse std.store\nuse std.process\nuse std.observed\nstore.file f {{ path = \"a\", holds = text }}\nvar x: text\neffect step writes f, x\n  rule r must then {norm}\n"
        )
    })
}

/// Whether `s` contains a `.fair` prime `'` (after an identifier or `)`, not an
/// English contraction or possessive like `job's`).
fn has_fair_prime(s: &str) -> bool {
    let bytes = s.as_bytes();
    bytes.iter().enumerate().any(|(i, &b)| {
        b == b'\''
            && i > 0
            && (bytes[i - 1].is_ascii_alphanumeric()
                || bytes[i - 1] == b'_'
                || bytes[i - 1] == b')')
            && !bytes.get(i + 1).is_some_and(u8::is_ascii_alphabetic)
    })
}

/// Wraps machine header/transition, contract, type, and field fragments.
fn wrap_fragment(norm: &str) -> Option<String> {
    const MACHINE_PREAMBLE: &str = "# fair\nuse std.lock\nenum st = a\nvar s: st\nenum ev = e\n";
    if norm.starts_with("machine ") {
        Some(format!("{MACHINE_PREAMBLE}{norm} over s on ev initial a\n"))
    } else if norm.starts_with("over ") {
        Some(format!(
            "{MACHINE_PREAMBLE}machine m {norm} on ev initial a\n"
        ))
    } else if (norm.starts_with("for ") && norm.contains('∈')) || norm.starts_with("otherwise ") {
        Some(format!(
            "{MACHINE_PREAMBLE}machine m over s on ev initial a {norm}\n"
        ))
    } else if norm == "→ stay" {
        Some(format!(
            "{MACHINE_PREAMBLE}machine m over s on ev initial a\n  a on e {norm}\n"
        ))
    } else if norm.starts_with("∈ ") {
        Some(format!("# fair\nfn f → int {norm}\n"))
    } else if norm.starts_with("template[") {
        Some(format!("# fair\nconst c: {norm} = \"x\"\n"))
    } else if norm == "write: known_write" {
        Some(format!("# fair\nrecord r {{ {norm} }}\n"))
    } else {
        None
    }
}
