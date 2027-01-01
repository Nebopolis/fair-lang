//! Surface checks over `cli.program` command words.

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

#[test]
fn two_commands_of_one_program_with_the_same_word_clash() {
    let found = codes(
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
    assert!(found.iter().all(|(code, _)| code == "surface.clash"));
    assert!(
        found
            .iter()
            .any(|(_, msg)| msg.contains("a.cmd.list") && msg.contains("a.cmd.show"))
    );
    assert!(
        found
            .iter()
            .any(|(_, msg)| msg.contains("a.cmd.enable_login") && msg.contains("a.cmd.enable"))
    );
}

#[test]
fn two_ops_of_one_cli_interface_with_the_same_word_clash() {
    let found = codes(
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
    assert_eq!(found[0].0, "surface.clash");
    assert!(found[0].1.contains("a.git_cli.status_short"));
    assert!(found[0].1.contains("a.git_cli.status"));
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
