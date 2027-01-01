//! Surface checks over `std.cli` and `std.http` rules.

use super::Design;

fn codes(text: &str) -> Vec<(String, String)> {
    let design = Design::load(text);
    let checked = design.checked();
    checked
        .findings()
        .map(|finding| {
            (
                finding.code().to_string(),
                fair_base::Plainly(&finding.message()).to_string(),
            )
        })
        .collect()
}

fn codes_with_lines(text: &str) -> Vec<(String, String, u32)> {
    let design = Design::load(text);
    let checked = design.checked();
    let full = format!("# fair\n{text}");
    checked
        .findings()
        .map(|finding| {
            let span = finding.span();
            let line = if span.file().is_std() {
                0
            } else {
                u32::try_from(
                    full[..span.start() as usize]
                        .bytes()
                        .filter(|&b| b == b'\n')
                        .count(),
                )
                .expect("line fits in u32")
                    + 1
            };
            (
                finding.code().to_string(),
                fair_base::Plainly(&finding.message()).to_string(),
                line,
            )
        })
        .collect()
}

#[test]
fn two_commands_of_one_program_with_the_same_word_clash() {
    let found = codes_with_lines(
        "\
use std.cli
const ls_word: text = \"ls\"
enum cmd =
  | list via cli.word { name = ls_word }
  | show via cli.word { name = \"ls\" }
  | enable_login
  | enable via cli.word { name = \"enable-login\" }
  via cli.program { name = \"tool\" }
",
    );
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().all(|(code, ..)| code == "model.breaks"));
    assert!(found.iter().any(|(_, msg, line)| {
        msg.contains("a.cmd.list") && msg.contains("a.cmd.show") && (*line == 5 || *line == 6)
    }));
    assert!(found.iter().any(|(_, msg, line)| {
        msg.contains("a.cmd.enable_login")
            && msg.contains("a.cmd.enable")
            && (*line == 7 || *line == 8)
    }));
}

#[test]
fn two_ops_of_one_cli_interface_with_the_same_word_clash() {
    let found = codes_with_lines(
        "\
use std.cli
interface git_cli
  via cli.program { name = \"git\" }
  op status_short() → int
    via cli.word { name = \"status\" }
  op status() → int
",
    );
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].0, "model.breaks");
    assert!(found[0].1.contains("a.git_cli.status_short"));
    assert!(found[0].1.contains("a.git_cli.status"));
    assert!(found[0].2 == 5 || found[0].2 == 7, "{found:?}");
}

#[test]
fn distinct_command_words_and_non_program_enums_have_no_clash() {
    let found = codes(
        "\
use std.cli
enum cmd =
  | list via cli.word { name = \"ls\" }
  | enable_login via cli.word { name = \"enable\" }
  | show
  via cli.program { name = \"tool\" }
enum other =
  | first via cli.word { name = \"x\" }
  | second via cli.word { name = \"x\" }
",
    );
    assert_eq!(found, Vec::<(String, String)>::new());
}

#[test]
fn uncomputed_surface_names_are_model_undecided() {
    let word = codes(
        "\
use std.cli
const w: text = ?
enum cmd =
  | list via cli.word { name = w }
  | show
  via cli.program { name = \"tool\" }
",
    );
    assert!(
        word.iter().any(|(c, _)| c == "model.undecided")
            && !word.iter().any(|(c, _)| c.starts_with("parse.")),
        "expected model.undecided for open cli.word: {word:?}"
    );

    let env = codes(
        "\
use std.cli
const v: text = ?
enum cmd = run {
  a: text via cli.env { name = v },
  b: text via cli.env { name = \"TOK\" }
}
  via cli.program { name = \"tool\" }
",
    );
    assert!(
        env.iter().any(|(c, _)| c == "model.undecided")
            && !env.iter().any(|(c, _)| c.starts_with("parse.")),
        "expected model.undecided for open cli.env: {env:?}"
    );

    let hdr = codes(
        "\
use std.http
const h: text = ?
record req {
  a: text via http.header { name = h },
  b: text via http.header { name = \"X-Tok\" }
}
interface Api
  via http.service { base = \"/v1\" }
  op Get(req) → text
    via http.route { method = http.method.get, path = \"/items\" }
",
    );
    assert!(
        hdr.iter().any(|(c, _)| c == "model.undecided")
            && !hdr.iter().any(|(c, _)| c.starts_with("parse.")),
        "expected model.undecided for open http.header: {hdr:?}"
    );
}

#[test]
fn view_rules_catch_repeated_member_and_unordered_page() {
    let repeated = codes(
        "\
use std.view
record item { title: text, words: int }
view.view listed {
  of = item,
  at = command { program = \"tool\", words = [\"list\"] },
  shows = [title, title]
}
",
    );
    assert_eq!(repeated.len(), 1, "{repeated:?}");
    assert_eq!(repeated[0].0, "model.breaks");
    assert!(repeated[0].1.contains("v_shows_each_once"), "{repeated:?}");

    let unordered = codes(
        "\
use std.view
record item { title: text, words: int }
view.view listed {
  of = item,
  at = command { program = \"tool\", words = [\"list\"] },
  shows = [title, words],
  page = 20
}
",
    );
    assert_eq!(unordered.len(), 1, "{unordered:?}");
    assert_eq!(unordered[0].0, "model.breaks");
    assert!(
        unordered[0].1.contains("v_paged_is_ordered"),
        "{unordered:?}"
    );
}
