//! How a wire spells a design name's words, written into std's text with
//! its mark and computed by std's natives.

use fair_base::{Name, NodePath};
use fair_lang_derive::OwnEnum;
use fair_names::language::{LibraryEnum, OwnEnum as _};
use fair_syntax::{MadeValue, MadeVia};

/// The marks of how an outside format spells the members of a record or an enum, each member
/// given by its design name and the text the format writes, none where it writes none:
/// `via wire.wire` for the holder with the case that spells the most of them, none where the
/// design's own words spell as many, and `via wire.wire_name` for each member that case does not
/// spell, in the members' order. A file reads the marks with `use std.wire`.
#[must_use]
pub fn wire_marks(spelt: &[(Name, Option<String>)]) -> (Option<MadeVia>, Vec<Option<MadeVia>>) {
    let spells = |case: WireCase| {
        (spelt.iter())
            .filter(|(name, text)| text.as_deref() == Some(&case.spell(name.as_str())))
            .count()
    };
    // The first of the most, so a tie goes to the case that comes first.
    let case = WireCase::VARIANTS
        .iter()
        .copied()
        .fold(WireCase::Snake, |best, case| {
            if spells(case) > spells(best) {
                case
            } else {
                best
            }
        });
    let mark = |name| NodePath::under([fair_base::fixed!(Name, "wire")], name);
    let holder = (case != WireCase::Snake).then(|| {
        MadeVia::new(
            mark(fair_base::fixed!(Name, "wire")),
            vec![(
                fair_base::fixed!(Name, "case"),
                MadeValue::name(case.name()),
            )],
        )
    });
    let members = (spelt.iter())
        .map(|(name, text)| {
            let text = text
                .as_deref()
                .filter(|text| *text != case.spell(name.as_str()))?;
            Some(MadeVia::new(
                mark(fair_base::fixed!(Name, "wire_name")),
                vec![(fair_base::fixed!(Name, "name"), MadeValue::text(text))],
            ))
        })
        .collect();
    (holder, members)
}

/// How a wire spells a design name's words, which `_` parts.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug, OwnEnum)]
pub(crate) enum WireCase {
    /// `in_progress`.
    Snake,
    /// `in-progress`.
    Kebab,
    /// `inProgress`.
    Camel,
    /// `InProgress`.
    Pascal,
    /// `IN_PROGRESS`.
    Screaming,
    /// `IN-PROGRESS`.
    ScreamingKebab,
    /// `inprogress`.
    Lower,
    /// `INPROGRESS`.
    Upper,
}

impl LibraryEnum for WireCase {}

impl WireCase {
    /// The name `written`, whose words `_` parts, as this case spells it.
    #[must_use]
    pub(crate) fn spell(self, written: &str) -> String {
        let words = written.split('_').filter(|word| !word.is_empty());
        let capital = |word: &str| {
            let mut chars = word.chars();
            chars.next().map_or_else(String::new, |first| {
                first
                    .to_uppercase()
                    .chain(chars.flat_map(char::to_lowercase))
                    .collect()
            })
        };
        match self {
            WireCase::Snake => words.collect::<Vec<_>>().join("_").to_lowercase(),
            WireCase::Kebab => words.collect::<Vec<_>>().join("-").to_lowercase(),
            WireCase::Camel => {
                let mut each = words;
                let first = each.next().map_or_else(String::new, str::to_lowercase);
                first + &each.map(capital).collect::<String>()
            }
            WireCase::Pascal => words.map(capital).collect(),
            WireCase::Screaming => words.collect::<Vec<_>>().join("_").to_uppercase(),
            WireCase::ScreamingKebab => words.collect::<Vec<_>>().join("-").to_uppercase(),
            WireCase::Lower => words.collect::<String>().to_lowercase(),
            WireCase::Upper => words.collect::<String>().to_uppercase(),
        }
    }
}

#[cfg(test)]
mod tests {
    use fair_base::{Name, NodePath};
    use fair_syntax::{MadeLine, MadeType};

    use super::{WireCase, wire_marks};

    #[test]
    fn a_record_takes_the_case_that_spells_most_and_a_name_for_the_rest() {
        let name = |text: &str| text.parse::<Name>().unwrap();
        let int = || MadeType::named(NodePath::under([], name("int")));
        let fields = ["trust_accepted", "max_size", "timeout"]
            .map(|field| (name(field), int()))
            .to_vec();
        let spelt = [
            (name("trust_accepted"), Some("trust-accepted".to_owned())),
            (name("max_size"), Some("max-size".to_owned())),
            (name("timeout"), Some("timeout_secs".to_owned())),
        ];
        let (holder, marks) = wire_marks(&spelt);
        let fields = (fields.into_iter().zip(marks))
            .map(|((field, ty), via)| (field, ty, via))
            .collect();
        let printed =
            MadeLine::marked_record(name("entry"), Vec::new(), fields, false, holder).print();
        assert!(
            printed.contains("via wire.wire { case = kebab }"),
            "{printed}"
        );
        assert!(
            printed.contains("timeout: int via wire.wire_name { name = \"timeout_secs\" }"),
            "{printed}"
        );
    }

    #[test]
    fn snake_and_kebab_normalize_mixed_case_segments() {
        assert_eq!(WireCase::Snake.spell("Foo_Bar"), "foo_bar");
        assert_eq!(WireCase::Kebab.spell("Foo_Bar"), "foo-bar");
        assert_eq!(WireCase::Snake.spell("_A__B_"), "a_b");
        assert_eq!(WireCase::Kebab.spell("_A__B_"), "a-b");
    }
}
