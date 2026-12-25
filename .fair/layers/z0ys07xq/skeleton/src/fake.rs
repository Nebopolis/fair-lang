//! A runner that starts nothing, for a caller's tests.

use std::sync::{Mutex, PoisonError};

use crate::{End, OsError, Run, Runner, Stop};

/// What a [`Scripted`] runner's script answers for a run.
type Script = dyn Fn(&Run) -> Result<End, OsError> + Send + Sync;

/// A runner that starts nothing: it answers each run with what its script gives, and keeps every run it is given for the test to read. As with the real runner, a run whose stop has stopped ends by its stop, and the script is not asked; a detached run gives only the script's error.
pub struct Scripted {
    script: Box<Script>,
    given: Mutex<Vec<(Run, Handling)>>,
}

/// How a caller handed a [`Scripted`] runner a program to run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Handling {
    /// With [`Runner::wait`].
    Wait,
    /// With [`Runner::detach`].
    Detach,
}

impl Scripted {
    /// A runner that answers each run with what `script` gives for it.
    #[must_use]
    pub fn new(script: impl Fn(&Run) -> Result<End, OsError> + Send + Sync + 'static) -> Scripted {
        todo!()
    }

    /// What `read` gives for each run it was given and how, in the order given.
    pub fn given<T>(&self, mut read: impl FnMut(&Run, Handling) -> T) -> Vec<T> {
        todo!()
    }

    /// Answers `run`, handed as `asked`, and keeps it.
    fn answer(&self, run: Run, asked: Handling) -> Result<End, OsError> {
        todo!()
    }
}

impl Runner for Scripted {
    fn wait(&self, run: Run) -> Result<End, OsError> {
        todo!()
    }

    fn detach(&self, run: Run) -> Result<(), OsError> {
        todo!()
    }
}
