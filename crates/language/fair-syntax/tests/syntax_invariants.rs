//! Integration tests for `fair-syntax` pragma parsing, draft edits, and file lifecycle.

use fair_lang_base::{Diags, FileId};
use fair_syntax::{Language, LanguageVersion};

#[test]
fn pragma_rejects_indented_header_and_leading_zeros() {
    let lang = Language::new();
    let f = FileId::of_design(0);

    // Valid plain and exact-version pragmas.
    let plain = lang.read(f, "# fair\nconst x: int = 1\n");
    assert!(Diags::of(&plain).clean());
    assert!(lang.write(&plain).is_ok());

    let proj = lang.read_project(f, "# fair 1.0\nconst x: int = 1\n");
    assert!(Diags::of(&proj).clean());
    assert_eq!(proj.version(), Some(LanguageVersion::CURRENT));
    assert!(lang.write(&proj).is_ok());

    // Indented `# fair` on line 1 must NOT be accepted as a valid pragma.
    let indented = lang.read(f, "  # fair\nconst x: int = 1\n");
    assert!(!Diags::of(&indented).clean());
    assert!(lang.write(&indented).is_err());

    let indented_proj = lang.read_project(f, "  # fair 1.0\nconst x: int = 1\n");
    assert!(!Diags::of(&indented_proj).clean());
    assert!(lang.write(&indented_proj).is_err());

    // Leading zeros like `# fair 01.00` must be rejected.
    let leading_zero = lang.read_project(f, "# fair 01.00\nconst x: int = 1\n");
    assert!(!Diags::of(&leading_zero).clean());
    assert!(lang.write(&leading_zero).is_err());

    // Project file requires explicit version.
    let missing_ver = lang.read_project(f, "# fair\nconst x: int = 1\n");
    assert!(!Diags::of(&missing_ver).clean());
    assert!(lang.write(&missing_ver).is_err());
}

#[test]
fn draft_validates_before_mutating_and_prints_canonical_form() {
    let lang = Language::new();
    let f = FileId::of_design(0);
    let file = lang.read(f, "# fair\nconst x: int = 1\nrecord R { a: int }\n");
    assert!(Diags::of(&file).clean());

    let nodes: Vec<_> = file
        .tops()
        .into_iter()
        .filter_map(|(spot, _)| {
            fair_syntax::NodeId {
                file: f,
                slot: spot,
            }
            .node()
        })
        .collect();
    let const_node = nodes[0];
    let record_node = nodes[1];

    let mut draft = lang.edit(&file);
    // Resolving a const without a hole fails cleanly without corrupting the draft.
    assert!(draft.resolve(const_node, "2").is_err());
    // Setting a non-const node fails cleanly.
    assert!(draft.set(record_node, "2").is_err());
    // Valid set and add still succeed and write canonically.
    assert!(draft.set(const_node, "42").is_ok());
    assert!(draft.add(record_node, "b: bool").is_ok());
    let Ok(printed) = draft.write() else {
        panic!("clean draft should print");
    };
    assert!(printed.contains("const x: int = 42"), "{printed}");
    assert!(printed.contains("b: bool"), "{printed}");
}

#[test]
fn inherent_op_all_five_forms_parse_and_fmt_round_trip_idempotently() {
    let lang = Language::new();
    let f = FileId::of_design(0);
    let src = "\
# fair 1.0
pub record Box { x: int, y: int }
  pub op total(self) → int = self.x + self.y
  op offset(self, dx: int) → int = self.x + dx
  pub op origin() → Box = Box { x = 0, y = 0 }
  op tag(self, flag: bool) → int
    | true → self.x
    | false → self.y
  pub op bounded(self, hi: int) → int ∈ int where self ≥ 0 ∧ self ≤ hi
  pub op reset(self) reads self.x writes self.x, self.y
  op step_all(self) reads self.x writes self.y undo self.x do self.reset()
  pub op shifted(self, d: int) → Box = Box { x = self.x + d, y = self.y }
    via must_use
    via restrict { callers = { \"api\" } }
    via cost.budget { all = true }
    rule keeps_y must then result.y = self.y
pub enum Choice = a { n: int } | b
  pub op score(self) → int
    | a { @n } → n
    | b → 0
  op is_a(self) → bool = self is a
  pub op default_choice() → Choice = b
  op bounded_score(self) → int ∈ int where self ≥ 0
  op clear(self) reads self writes self
  pub op labelled(self) → int = self.score()
    via must_use
    rule non_neg must then result ≥ 0
";
    let parsed = lang.read_project(f, src);
    assert!(
        Diags::of(&parsed).clean(),
        "expected clean parse: {:?}",
        Diags::of(&parsed)
    );
    let fmt1 = lang.write(&parsed).expect("first format succeeds");
    let reparsed = lang.read_project(f, &fmt1);
    assert!(
        Diags::of(&reparsed).clean(),
        "expected clean reparse:\n{fmt1}\n{:?}",
        Diags::of(&reparsed)
    );
    let fmt2 = lang.write(&reparsed).expect("second format succeeds");
    assert_eq!(fmt1, fmt2, "formatting must be idempotent");

    // Verify outline children are PartKind::Op with expected pub visibility flags.
    let tops = reparsed.tops();
    assert_eq!(tops.len(), 2, "expected Box and Choice as top-level nodes");
    for (spot, _) in tops {
        let outline = reparsed.outline(spot);
        let ops: Vec<(String, bool)> = outline
            .under()
            .iter()
            .filter(|(child, _)| child.kind() == fair_syntax::PartKind::Op)
            .map(|(child, line)| {
                let name = reparsed
                    .declares(*child)
                    .expect("op declares a name")
                    .name()
                    .to_string();
                (name, line.exported())
            })
            .collect();
        if reparsed.declares(spot).unwrap().name().as_str() == "Box" {
            assert_eq!(
                ops,
                vec![
                    ("total".to_owned(), true),
                    ("offset".to_owned(), false),
                    ("origin".to_owned(), true),
                    ("tag".to_owned(), false),
                    ("bounded".to_owned(), true),
                    ("reset".to_owned(), true),
                    ("step_all".to_owned(), false),
                    ("shifted".to_owned(), true),
                ]
            );
        } else {
            assert_eq!(
                ops,
                vec![
                    ("score".to_owned(), true),
                    ("is_a".to_owned(), false),
                    ("default_choice".to_owned(), true),
                    ("bounded_score".to_owned(), false),
                    ("clear".to_owned(), false),
                    ("labelled".to_owned(), true),
                ]
            );
        }
    }
}
