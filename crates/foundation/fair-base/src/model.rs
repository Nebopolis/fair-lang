//! A model's name, as the settings, a person or a runtime spell it, and
//! the tier a task asks of a model, which a runtime names a model of.

use std::fmt;
use std::str::FromStr;

use crate::{SavedWord, Unparsed};

mod level;

pub use level::{Tier, tier};

/// A model's name, an alias or a full id, as the settings, a person or an agent runtime spell it: not empty. It names no part of a design, so a value that holds one holds no part of it.
#[derive(
    Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, crate::Leaf, SavedWord, crate::TextSchema,
)]
pub struct ModelName(#[parts(text)] Box<str>);

/// The model `text` names, where it is not empty.
impl FromStr for ModelName {
    type Err = Unparsed;

    fn from_str(text: &str) -> Result<ModelName, Unparsed> {
        if text.is_empty() {
            Err(Unparsed::new("model's name", text))
        } else {
            Ok(ModelName(text.into()))
        }
    }
}

impl crate::Word for ModelName {
    fn word(&self) -> impl fmt::Display + '_ {
        &*self.0
    }
}
