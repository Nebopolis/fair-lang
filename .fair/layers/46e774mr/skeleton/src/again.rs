//! The call a person makes again once they act on what a checkout refused,
//! which the repository names and the protocol tells.

/// The call a person makes again once they act on a checkout's refusal.
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallAgain {
    /// The job's start.
    Start,
    /// The job's finish.
    Finish,
    /// The job's finish, where dropping the job's design edits ends the job in spite of the refusal.
    FinishOrDrop,
}
