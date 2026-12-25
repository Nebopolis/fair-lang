//! Integration tests for `fair-os` invariants, formal design rules, and regression fixes.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "tests fail loudly on invariant violations"
)]

use std::error::Error as _;
use std::io::{self, ErrorKind, Read as _, Write as _};
use std::os::unix::fs::symlink;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::process::Command;
use std::thread;
use std::time::Duration;

use fair_base::{
    CheckEnd, Fails as _, Failure, Files as _, FilesAs as _, NoVerdict, RepoDir, RepoPath,
    SaidFailure, fixed,
};
use fair_form::{FileOf, Format, Json, Print, Printer, Raw};
use fair_os::{
    By, Disk, Exit, FileLock, HeldPath, LineLog as _, LineStart, LinesOf, Pid, Places, Processes,
    Program, Run, Runner as _, Scratch, ShortPrefix, SocketAt, Stop, UserSocket, WholeFile as _,
    WorkingTree,
};

fn sh(script: &str) -> Command {
    todo!()
}

struct FailingReader {
    sent: bool,
}

impl io::Read for FailingReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        todo!()
    }
}

struct TextBytes(&'static str);

impl Print for TextBytes {
    fn print(&self, out: &mut Printer<'_>) -> io::Result<()> {
        todo!()
    }
}

#[derive(Debug)]
struct LineText(String);

impl Format for LineText {
    type Fault = fair_form::Fault;

    fn read(raw: Raw<'_>) -> Result<Self, Self::Fault> {
        todo!()
    }
}

#[test]
fn process_run_verdicts_stop_stdin_and_stream_panic_cleanup() {
    todo!()
}

#[test]
fn file_lock_reads_locked_fd_after_unlink_and_handles_large_wait() {
    todo!()
}

#[test]
fn atomic_write_refuses_symlinks_and_preserves_target_on_failure() {
    todo!()
}

#[test]
fn held_path_normalizes_trailing_slash_and_disk_does_not_follow_root_symlink() {
    todo!()
}

#[test]
fn user_socket_round_trips_same_uid_and_line_log_and_lines_of_work() {
    todo!()
}

#[test]
fn foundation_cross_crate_working_tree_io_errors_and_fault_chain() {
    todo!()
}
