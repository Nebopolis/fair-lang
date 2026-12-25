//! How a wire spells a design name's words, written into std's text with
//! its mark and computed by std's natives.

use fair_base::{Name, NodePath};
use fair_lang_derive::OwnEnum;
use fair_names::language::{LibraryEnum, OwnEnum as _};
use fair_syntax::{MadeValue, MadeVia};

/// The marks of how an outside format spells the members of a record or an enum, each member
/// given by its design name and the text the format writes, none where it writes none: `via wire`
/// for the holder with the case that spells the most of them, none where the design's own words
/// spell as many, and `via wire_name` for each member that case does not spell, in the members'
/// order.
#[must_use]
pub fn wire_marks(spelt: &[(Name, Option<String>)]) -> (Option<MadeVia>, Vec<Option<MadeVia>>) {
    todo!()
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
        todo!()
    }
}

#[cfg(test)]
mod tests {
    use fair_base::{Name, NodePath};
    use fair_syntax::{MadeLine, MadeType};

    use super::{WireCase, wire_marks};

    #[test]
    fn a_record_takes_the_case_that_spells_most_and_a_name_for_the_rest() {
        todo!()
    }

    #[test]
    fn snake_and_kebab_normalize_mixed_case_segments() {
        todo!()
    }
}
