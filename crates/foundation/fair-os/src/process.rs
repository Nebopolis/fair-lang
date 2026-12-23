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
        pid.id()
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
        self.live().is_some()
    }

    /// Whether it runs: it lives, and is no zombie.
    #[cfg(not(target_os = "linux"))]
    #[must_use]
    pub fn runs(self) -> bool {
        if matches!(
            rustix::process::test_kill_process(self.0),
            Err(rustix::io::Errno::SRCH)
        ) {
            return false;
        }
        let Some(output) = run_ps(&["-o", "state=", "-p", &self.to_string()]) else {
            return true;
        };
        ps_state_is_live(&output)
    }

    /// This process.
    #[must_use]
    pub fn this() -> Pid {
        Pid(rustix::process::getpid())
    }

    /// The process whose id is `id`, as a record saves it, or `None` for 0 or an id no process can have.
    fn new(id: u32) -> Option<Pid> {
        i32::try_from(id).ok().and_then(Pid::raw)
    }

    /// Its id.
    #[must_use]
    pub(crate) fn id(self) -> u32 {
        self.0.as_raw_nonzero().get().unsigned_abs()
    }

    /// The process whose id the operating system gives as `raw`, where it names one.
    fn raw(raw: i32) -> Option<Pid> {
        (raw > 0)
            .then(|| rustix::process::Pid::from_raw(raw))
            .flatten()
            .map(Pid)
    }

    /// What its stat file shows, while it runs.
    #[cfg(target_os = "linux")]
    fn live(self) -> Option<Member> {
        let process = procfs::process::Process::new(self.0.as_raw_nonzero().get()).ok()?;
        Member::of(&process.stat().ok()?)
    }
}

impl PartialOrd for Pid {
    fn partial_cmp(&self, other: &Pid) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Pid {
    fn cmp(&self, other: &Pid) -> Ordering {
        self.id().cmp(&other.id())
    }
}

impl fmt::Display for Pid {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.id())
    }
}

/// The process a saved id names, refused for 0 or an id no process can have.
impl TryFrom<u32> for Pid {
    type Error = fair_base::Unparsed;

    fn try_from(id: u32) -> Result<Pid, fair_base::Unparsed> {
        Pid::new(id).ok_or_else(|| fair_base::Unparsed::new("process id", &id.to_string()))
    }
}

impl fmt::Display for Process {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.command.is_empty() {
            write!(f, "{} [{}]", self.pid, self.name)
        } else {
            write!(f, "{} {}", self.pid, self.command.join(" "))
        }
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
        if groups.is_empty() {
            return Vec::new();
        }
        let Ok(all) = procfs::process::all_processes() else {
            return Vec::new();
        };
        // A handle holds its process's folder open, so only a member's outlives its stat.
        let members: Vec<(Member, procfs::process::Process)> = all
            .flatten()
            .filter_map(|process| {
                let member = Member::of(&process.stat().ok()?)?;
                groups.contains(&member.group).then_some((member, process))
            })
            .collect();
        let mut running: Vec<Process> = (groups.iter())
            .flat_map(|group| group.leaves(&members))
            .map(|(member, process)| member.process(process.cmdline().unwrap_or_default()))
            .collect();
        running.sort_unstable_by_key(|process| process.pid);
        running
    }

    /// What `groups` run: each one's live members with no live child in it, by pid, read from one pass over the machine's processes.
    #[cfg(not(target_os = "linux"))]
    pub(crate) fn running(groups: &[Group]) -> Vec<Process> {
        if groups.is_empty() {
            return Vec::new();
        }
        let Some(output) = run_ps(&["-axww", "-o", "pid=,ppid=,pgid=,state=,command="]) else {
            return Vec::new();
        };
        let members: Vec<(Member, Vec<String>)> = output
            .lines()
            .filter_map(parse_ps_member)
            .filter(|(member, _)| groups.contains(&member.group))
            .collect();
        let mut running: Vec<Process> = groups
            .iter()
            .flat_map(|group| group.leaves(&members))
            .map(|(member, command)| member.process(command.clone()))
            .collect();
        running.sort_unstable_by_key(|process| process.pid);
        running
    }

    /// The group a child started with `process_group(0)` leads.
    pub(crate) fn led_by(child: &Child) -> Group {
        Group(Pid(rustix::process::Pid::from_child(child)))
    }

    /// Kills every process in it. Its id names no other group while its leader is unreaped or any member lives.
    pub(crate) fn kill(self) {
        // A group whose members have all exited has nothing left to kill.
        let _ = rustix::process::kill_process_group((self.0).0, Signal::KILL);
    }

    /// Kills the process that leads it, which is no other process while it is unreaped.
    pub(crate) fn kill_leader(self) {
        // A leader that has exited has nothing left to kill.
        let _ = rustix::process::kill_process((self.0).0, Signal::KILL);
    }

    /// Its members among `live` with no child among them, by pid.
    fn leaves<T: AsRef<Member>>(self, live: &[T]) -> Vec<&T> {
        let members: Vec<&T> = live.iter().filter(|m| m.as_ref().group == self).collect();
        let mut leaves: Vec<&T> = (members.iter().copied())
            .filter(|m| {
                !members
                    .iter()
                    .any(|o| o.as_ref().parent == Some(m.as_ref().pid))
            })
            .collect();
        leaves.sort_unstable_by_key(|member| member.as_ref().pid);
        leaves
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
        if matches!(stat.state().ok()?, ProcState::Zombie | ProcState::Dead) {
            return None;
        }
        Some(Member {
            pid: Pid::raw(stat.pid)?,
            parent: Pid::raw(stat.ppid),
            group: Group(Pid::raw(stat.pgrp)?),
            name: stat.comm.clone(),
        })
    }

    /// It, running `command`.
    fn process(&self, command: Vec<String>) -> Process {
        Process {
            pid: self.pid,
            command,
            name: self.name.clone(),
        }
    }
}

impl AsRef<Member> for Member {
    fn as_ref(&self) -> &Member {
        self
    }
}

#[cfg(target_os = "linux")]
impl AsRef<Member> for (Member, procfs::process::Process) {
    fn as_ref(&self) -> &Member {
        &self.0
    }
}

#[cfg(any(test, not(target_os = "linux")))]
impl AsRef<Member> for (Member, Vec<String>) {
    fn as_ref(&self) -> &Member {
        &self.0
    }
}

/// Runs `ps` with bounded stdout capture so `Group::running` never recurses into [`crate::Processes`].
#[cfg(not(target_os = "linux"))]
fn run_ps(args: &[&str]) -> Option<String> {
    const PS_CAP: u64 = 4 << 20;

    let mut child = Command::new("ps")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut bytes = Vec::new();
    if let Some(stdout) = child.stdout.take() {
        let _ = stdout.take(PS_CAP).read_to_end(&mut bytes);
    }
    let _ = child.wait();
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Whether a `ps -o state=` field names a live (non-zombie, non-dead) process.
#[cfg(any(test, not(target_os = "linux")))]
fn ps_state_is_live(state: &str) -> bool {
    let state = state.trim();
    !state.is_empty() && !state.starts_with(['Z', 'X'])
}

/// Splits one whitespace-delimited field from the front of `input`.
#[cfg(any(test, not(target_os = "linux")))]
fn split_ws_field(input: &str) -> Option<(&str, &str)> {
    let trimmed = input.trim_start();
    if trimmed.is_empty() {
        return None;
    }
    match trimmed.find(char::is_whitespace) {
        Some(at) => Some((&trimmed[..at], trimmed[at..].trim_start())),
        None => Some((trimmed, "")),
    }
}

/// Parses one line of `ps -axww -o pid=,ppid=,pgid=,state=,command=`, skipping zombies and dead processes.
#[cfg(any(test, not(target_os = "linux")))]
fn parse_ps_member(line: &str) -> Option<(Member, Vec<String>)> {
    let (pid_text, rest) = split_ws_field(line)?;
    let (parent_text, rest) = split_ws_field(rest)?;
    let (group_text, rest) = split_ws_field(rest)?;
    let (state, rest) = split_ws_field(rest)?;
    if !ps_state_is_live(state) {
        return None;
    }
    let pid = Pid::raw(pid_text.parse::<i32>().ok()?)?;
    let parent = Pid::raw(parent_text.parse::<i32>().ok()?);
    let group = Group(Pid::raw(group_text.parse::<i32>().ok()?)?);
    let command: Vec<String> = rest.split_whitespace().map(str::to_owned).collect();
    let name = command.first().map_or_default(|arg| {
        let trimmed = arg.trim_end_matches('/');
        trimmed.rsplit('/').next().unwrap_or(trimmed).to_owned()
    });
    Some((
        Member {
            pid,
            parent,
            group,
            name,
        },
        command,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A stat line as `/proc` gave it for `cat`, with its first five fields replaced.
    #[cfg(target_os = "linux")]
    fn stat(pid: u32, name: &str, state: char, parent: u32, group: u32) -> Stat {
        use procfs::FromRead as _;

        let line = format!(
            "{pid} ({name}) {state} {parent} {group} 2231657 0 -1 4194304 94 0 0 0 0 0 0 0 16 -4 1 0 \
             96766785 6672384 970 18446744073709551615 94520286334976 94520286375345 140728520003120 \
             0 0 0 0 0 0 0 0 0 17 24 0 0 0 0 0 94520286390768 94520286392612 94521180770304 \
             140728520012053 140728520012073 140728520012073 140728520019947 0\n"
        );
        Stat::from_read(line.as_bytes()).unwrap()
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_group_runs_its_live_members_with_no_live_child_in_it() {
        let live: Vec<Member> = [
            stat(5000, "cargo", 'S', 4000, 5000),
            stat(5001, "fair_os-1a2b3c", 'R', 5000, 5000),
            stat(5003, "tmux: (odd) name", 'S', 5000, 5000),
            stat(5004, "bash", 'S', 5000, 5000),
            stat(5005, "sh", 'Z', 5004, 5000),
            stat(5006, "make", 'S', 5000, 6000),
            stat(5007, "cc", 'S', 5006, 6000),
        ]
        .iter()
        .filter_map(Member::of)
        .collect();
        let group = Group(Pid::new(5000).unwrap());
        let leaves = group.leaves(&live);
        let pids: Vec<u32> = leaves.iter().map(|member| member.pid.id()).collect();
        // The zombie is no child of bash's, and make's group is another.
        assert_eq!(pids, [5001, 5003, 5004]);
        let test = vec![
            "target/debug/deps/fair_os-1a2b3c".to_owned(),
            "--exact".to_owned(),
        ];
        assert_eq!(
            leaves[0].process(test).to_string(),
            "5001 target/debug/deps/fair_os-1a2b3c --exact"
        );
        assert_eq!(
            leaves[1].process(Vec::new()).to_string(),
            "5003 [tmux: (odd) name]"
        );
    }

    #[test]
    fn ps_output_parses_live_group_leaves_and_skips_zombies() {
        assert!(ps_state_is_live("S+"));
        assert!(ps_state_is_live("  Rs\n"));
        assert!(!ps_state_is_live("Z"));
        assert!(!ps_state_is_live("Z+"));
        assert!(!ps_state_is_live("X"));
        assert!(!ps_state_is_live("   \n"));

        let ps_output = "\
  5000  4000  5000 S+   /usr/local/bin/cargo test
  5001  5000  5000 R+   target/debug/deps/fair_os-1a2b3c --exact
  5004  5000  5000 S    /bin/sh -c sleep 10
  5005  5004  5000 Z+   (sh)
  5006  5000  6000 S    make all
     1     0     1 Ss   /sbin/launchd
";
        let members: Vec<(Member, Vec<String>)> =
            ps_output.lines().filter_map(parse_ps_member).collect();
        let group = Group(Pid::new(5000).unwrap());
        let leaves = group.leaves(&members);
        let pids: Vec<u32> = leaves.iter().map(|(member, _)| member.pid.id()).collect();
        assert_eq!(pids, [5001, 5004]);
        assert_eq!(leaves[0].0.name, "fair_os-1a2b3c");
        assert_eq!(
            leaves[0].0.process(leaves[0].1.clone()).to_string(),
            "5001 target/debug/deps/fair_os-1a2b3c --exact"
        );
        assert_eq!(leaves[1].0.name, "sh");
        assert!(
            members
                .iter()
                .any(|(member, _)| member.pid.id() == 1 && member.parent.is_none())
        );
    }
}
