//! The text a command wrote, as a caller reads it to compare with a view's layout.

use fair_form::{Fault, Format, Raw};

/// The text a command wrote, the one read of it as the input of
/// [`Design::view_output`](crate::Design::view_output).
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct CommandOutput(pub(crate) String);

impl Format for CommandOutput {
    type Fault = Fault;

    fn read(raw: Raw<'_>) -> Result<CommandOutput, Fault> {
        Ok(CommandOutput(raw.text()?.to_owned()))
    }
}
