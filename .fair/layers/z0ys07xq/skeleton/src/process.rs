//! The processes of this machine as the operating system shows them, and the
//! kill of a process group or of its leader.

use std::cmp::Ordering;
use std::fmt;
#[cfg(not(target_os = "linux"))]
use std::io::Read as _;
#[cfg(target_os = "linux")]
use std::process::Child;
#[cfg(not(target_os = "linux"))]
use std::process::{Child, Command, Stdio};

#[cfg(target_os = "linux")]
use procfs::process::{ProcState, Stat};
use rustix::process::Signal;
use serde::{Deserialize, Serialize};

/// A process of this machine, by its id, which is never 0. It is saved as the number.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "u32", into = "u32")]
pub struct Pid(rustix::process::Pid);

impl From<Pid> for u32 {
    fn from(pid: Pid) -> u32 {
        todo!()
    }
}

/// A process a group ran, as the operating system showed it. It shows as its pid and its command line, or its executable's name in brackets when it showed none.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Process {
    pid: Pid,
    command: Vec<String>,
    name: String,
}

impl Pid {
    /// Whether it runs: it lives, and is no zombie.
    #[cfg(target_os = "linux")]
    #[must_use]
    pub fn runs(self) -> bool {
        todo!()
    }

    /// Whether it runs: it lives, and is no zombie.
    #[cfg(not(target_os = "linux"))]
    #[must_use]
    pub fn runs(self) -> bool {
        todo!()
    }

    /// This process.
    #[must_use]
    pub fn this() -> Pid {
        todo!()
    }

    /// The process whose id is `id`, as a record saves it, or `None` for 0 or an id no process can have.
    fn new(id: u32) -> Option<Pid> {
        todo!()
    }

    /// Its id.
    #[must_use]
    pub(crate) fn id(self) -> u32 {
        todo!()
    }

    /// The process whose id the operating system gives as `raw`, where it names one.
    fn raw(raw: i32) -> Option<Pid> {
        todo!()
    }

    /// What its stat file shows, while it runs.
    #[cfg(target_os = "linux")]
    fn live(self) -> Option<Member> {
        todo!()
    }
}

impl PartialOrd for Pid {
    fn partial_cmp(&self, other: &Pid) -> Option<Ordering> {
        todo!()
    }
}

impl Ord for Pid {
    fn cmp(&self, other: &Pid) -> Ordering {
        todo!()
    }
}

impl fmt::Display for Pid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

/// The process a saved id names, refused for 0 or an id no process can have.
impl TryFrom<u32> for Pid {
    type Error = fair_base::Unparsed;

    fn try_from(id: u32) -> Result<Pid, fair_base::Unparsed> {
        todo!()
    }
}

impl fmt::Display for Process {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        todo!()
    }
}

// A process as the operating system shows it.
fair_base::typed_text!(Process);

/// A process group of this machine, by the process that leads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub(crate) struct Group(Pid);

impl Group {
    /// What `groups` run: each one's live members with no live child in it, by pid, read from one pass over the machine's processes.
    #[cfg(target_os = "linux")]
    pub(crate) fn running(groups: &[Group]) -> Vec<Process> {
        todo!()
    }

    /// What `groups` run: each one's live members with no live child in it, by pid, read from one pass over the machine's processes.
    #[cfg(not(target_os = "linux"))]
    pub(crate) fn running(groups: &[Group]) -> Vec<Process> {
        todo!()
    }

    /// The group a child started with `process_group(0)` leads.
    pub(crate) fn led_by(child: &Child) -> Group {
        todo!()
    }

    /// Kills every process in it. Its id names no other group while its leader is unreaped or any member lives.
    pub(crate) fn kill(self) {
        todo!()
    }

    /// Kills the process that leads it, which is no other process while it is unreaped.
    pub(crate) fn kill_leader(self) {
        todo!()
    }

    /// Its members among `live` with no child among them, by pid.
    fn leaves<T: AsRef<Member>>(self, live: &[T]) -> Vec<&T> {
        todo!()
    }
}

/// A live process as the operating system shows it.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Member {
    pid: Pid,
    parent: Option<Pid>,
    group: Group,
    /// Its executable's name.
    name: String,
}

impl Member {
    /// The process `stat` shows, unless it is a zombie or dead.
    #[cfg(target_os = "linux")]
    fn of(stat: &Stat) -> Option<Member> {
        todo!()
    }

    /// It, running `command`.
    fn process(&self, command: Vec<String>) -> Process {
        todo!()
    }
}

impl AsRef<Member> for Member {
    fn as_ref(&self) -> &Member {
        todo!()
    }
}

#[cfg(target_os = "linux")]
impl AsRef<Member> for (Member, procfs::process::Process) {
    fn as_ref(&self) -> &Member {
        todo!()
    }
}

#[cfg(any(test, not(target_os = "linux")))]
impl AsRef<Member> for (Member, Vec<String>) {
    fn as_ref(&self) -> &Member {
        todo!()
    }
}

/// Runs `ps` with bounded stdout capture so `Group::running` never recurses into [`crate::Processes`].
#[cfg(not(target_os = "linux"))]
fn run_ps(args: &[&str]) -> Option<String> {
    todo!()
}

/// Whether a `ps -o state=` field names a live (non-zombie, non-dead) process.
#[cfg(any(test, not(target_os = "linux")))]
fn ps_state_is_live(state: &str) -> bool {
    todo!()
}

/// Splits one whitespace-delimited field from the front of `input`.
#[cfg(any(test, not(target_os = "linux")))]
fn split_ws_field(input: &str) -> Option<(&str, &str)> {
    todo!()
}

/// Parses one line of `ps -axww -o pid=,ppid=,pgid=,state=,command=`, skipping zombies and dead processes.
#[cfg(any(test, not(target_os = "linux")))]
fn parse_ps_member(line: &str) -> Option<(Member, Vec<String>)> {
    todo!()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stat line as `/proc` gave it for `cat`, with its first five fields replaced.
    #[cfg(target_os = "linux")]
    fn stat(pid: u32, name: &str, state: char, parent: u32, group: u32) -> Stat {
        todo!()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_group_runs_its_live_members_with_no_live_child_in_it() {
        todo!()
    }

    #[test]
    fn ps_output_parses_live_group_leaves_and_skips_zombies() {
        todo!()
    }
}
