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
    let mut cmd = Command::new("sh");
    cmd.args(["-c", script]);
    cmd
}

struct FailingReader {
    sent: bool,
}

impl io::Read for FailingReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.sent {
            Err(io::Error::other("simulated mid-stream read error"))
        } else {
            self.sent = true;
            let data = b"partial staging bytes";
            let n = data.len().min(buf.len());
            buf[..n].copy_from_slice(&data[..n]);
            Ok(n)
        }
    }
}

struct TextBytes(&'static str);

impl Print for TextBytes {
    fn print(&self, out: &mut Printer<'_>) -> io::Result<()> {
        out.write_all(self.0.as_bytes())
    }
}

#[derive(Debug)]
struct LineText(String);

impl Format for LineText {
    type Fault = fair_form::Fault;

    fn read(raw: Raw<'_>) -> Result<Self, Self::Fault> {
        Ok(LineText(raw.text()?.to_owned()))
    }
}

#[test]
fn process_run_verdicts_stop_stdin_and_stream_panic_cleanup() {
    assert_eq!(By::Stop.verdict(), CheckEnd::NoVerdict(NoVerdict::Stopped));
    assert_eq!(
        By::Bound {
            running: Vec::new()
        }
        .verdict(),
        CheckEnd::NoVerdict(NoVerdict::TimedOut)
    );
    assert_eq!(By::Exit(Exit::Code(0)).verdict(), CheckEnd::Passed);
    assert_eq!(By::Exit(Exit::Code(1)).verdict(), CheckEnd::Failed);
    assert_eq!(By::Exit(Exit::Signal(9)).verdict(), CheckEnd::Failed);
    assert_eq!(By::Exit(Exit::Unread).verdict(), CheckEnd::Failed);

    let run = Run::new(sh("cat"), Duration::from_secs(5))
        .stdin(&TextBytes("stdin-ok\n"))
        .unwrap();
    let end = Processes.wait(run).unwrap();
    assert!(end.succeeded());
    assert_eq!(end.whole_stdout().unwrap().to_string(), "stdin-ok\n");

    let stop = Stop::default();
    let stopper = stop.clone();
    let handle = thread::spawn(move || {
        thread::sleep(Duration::from_millis(60));
        stopper.stop();
    });
    let end = Processes
        .wait(Run::new(sh("sleep 10"), Duration::from_secs(5)).stopped_by(&stop))
        .unwrap();
    handle.join().unwrap();
    assert!(matches!(end.by(), By::Stop));
    assert!(stop.stopped());
    assert_eq!(stop.running(), [] as [fair_os::Process; 0]);

    let stream_stop = Stop::default();
    let res = catch_unwind(AssertUnwindSafe(|| {
        let _ = Processes.stream(
            Run::new(sh("echo boom; sleep 10"), Duration::from_secs(5)).stopped_by(&stream_stop),
            &mut |_| panic!("callback panic"),
        );
    }));
    assert!(res.is_err());
    assert!(
        stream_stop.running().is_empty(),
        "FinishGuard drop must unregister run from Stop on panic"
    );

    let end = Processes
        .wait(
            Run::new(sh("echo READY; sleep 0.2"), Duration::from_secs(5))
                .until(fixed!(LineStart, b"READY"))
                .leaving(),
        )
        .unwrap();
    assert!(end.by().line().is_some());

    let err = Processes
        .wait(Run::new(
            Command::new("/nonexistent/fair-os-missing-binary"),
            Duration::from_secs(1),
        ))
        .unwrap_err();
    assert_eq!(err.failure(), Failure::PROCESS);
    assert_eq!(err.io_kind(), ErrorKind::NotFound);
}

#[test]
fn file_lock_reads_locked_fd_after_unlink_and_handles_large_wait() {
    let scratch = Scratch::new().unwrap();
    let lock_path = scratch.path().join("fd.lock");

    let lock = FileLock::take(&lock_path, Duration::MAX).unwrap().unwrap();
    assert!(FileLock::is_held(&lock_path));
    lock.write_record(&42_u32).unwrap();
    assert_eq!(lock.read_record::<u32>().unwrap(), Some(42));

    Disk::remove_file(&lock_path).unwrap();
    assert_eq!(lock.read_record::<u32>().unwrap(), Some(42));

    lock.clear_record().unwrap();
    assert_eq!(lock.read_record::<u32>().unwrap(), None);
    drop(lock);
}

#[test]
fn atomic_write_refuses_symlinks_and_preserves_target_on_failure() {
    let scratch = Scratch::new().unwrap();
    let dest = scratch.path().join("dest.txt");
    let link = scratch.path().join("link.txt");
    symlink(&dest, &link).unwrap();
    assert!(!Disk::exists(&dest));

    assert!(link.write_whole(&TextBytes("via-dangling\n")).is_err());
    assert!(!Disk::exists(&dest));

    dest.write_whole(&TextBytes("direct\n")).unwrap();
    assert!(link.write_whole(&TextBytes("via-existing\n")).is_err());
    let facts = Disk::facts(&link).unwrap().unwrap();
    assert_eq!(facts.target(), Some(dest.as_path()));
    let got = Disk::read::<LineText>(&dest)
        .unwrap()
        .present()
        .unwrap()
        .unwrap();
    assert_eq!(got.0, "direct\n");

    let mut failing = FailingReader { sent: false };
    assert!(dest.copy_whole(&mut failing).is_err());
    let preserved = Disk::read::<LineText>(&dest)
        .unwrap()
        .present()
        .unwrap()
        .unwrap();
    assert_eq!(preserved.0, "direct\n");

    let marker = scratch.path().join("marker");
    marker.mark().unwrap();
    assert!(Disk::is_file(&marker));
    marker.touch().unwrap();
    let rec = scratch.path().join("rec.json");
    rec.write_record(&vec![1_u32, 2, 3]).unwrap();
    assert_eq!(rec.read_record::<Vec<u32>>().unwrap(), Some(vec![1, 2, 3]));
}

#[test]
fn held_path_normalizes_trailing_slash_and_disk_does_not_follow_root_symlink() {
    let scratch = Scratch::new().unwrap();

    let raw_with_slash = scratch.path().join("item/");
    let held = HeldPath::claim(&raw_with_slash).unwrap().unwrap();
    assert_eq!(held.path(), scratch.path().join("item"));
    assert!(Disk::is_file(&scratch.path().join("item.held")));
    drop(held);
    assert!(!Disk::exists(&scratch.path().join("item.held")));

    let real_dir = scratch.path().join("real");
    Disk::make_dir(&real_dir).unwrap();
    let inner = real_dir.join("a.txt");
    inner.write_whole(&TextBytes("hi")).unwrap();
    let dir_link = scratch.path().join("dir-link");
    symlink(&real_dir, &dir_link).unwrap();

    assert_eq!(
        Disk::files_under(&dir_link, |_| false).unwrap(),
        [] as [std::path::PathBuf; 0]
    );
    assert_eq!(
        Disk::files_under(&inner, |_| false).unwrap(),
        [] as [std::path::PathBuf; 0]
    );
    assert_eq!(
        Disk::files_under(&real_dir, |_| false).unwrap(),
        vec![inner]
    );
}

#[test]
fn user_socket_round_trips_same_uid_and_line_log_and_lines_of_work() {
    let scratch = Scratch::new().unwrap();
    let wanted = scratch.path().join("svc.sock");
    let short_dir = scratch.path().join("short");
    let addr = SocketAt::of(&wanted, &short_dir, &fixed!(ShortPrefix, "test"));

    assert!(UserSocket::connect(&addr).unwrap().is_none());

    let listener = UserSocket::bind(&addr).unwrap().unwrap();
    let addr_for_client = SocketAt::of(&wanted, &short_dir, &fixed!(ShortPrefix, "test"));
    let client_thread = thread::spawn(move || {
        let mut client = UserSocket::connect(&addr_for_client).unwrap().unwrap();
        client
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        client.write_all(b"ping").unwrap();
        let mut buf = [0u8; 4];
        client.read_exact(&mut buf).unwrap();
        assert_eq!(&buf, b"pong");
    });

    let mut server_stream = listener.accept().unwrap();
    let mut req = [0u8; 4];
    server_stream.read_exact(&mut req).unwrap();
    assert_eq!(&req, b"ping");
    server_stream.write_all(b"pong").unwrap();
    client_thread.join().unwrap();
    drop(listener);
    UserSocket::sweep(&addr);

    let log = scratch.path().join("items.jsonl");
    let wrote = log.replace_lines(&[10_u32, 20_u32]).unwrap();
    assert!(wrote > 0);
    assert_eq!(log.read_lines::<u32>().unwrap(), vec![10, 20]);

    log.write_whole(&TextBytes("{\"wrong\":true}\n")).unwrap();
    let bad = log.read_lines::<u32>().unwrap_err();
    assert_eq!(bad.failure(), Failure::IO);
    assert_eq!(bad.io_kind(), ErrorKind::InvalidData);

    let text_file = scratch.path().join("stream.txt");
    text_file.write_whole(&TextBytes("one\ntwo\n")).unwrap();
    let (mut reader, reset) = LinesOf::of_file_from(&text_file, 0).unwrap().unwrap();
    assert!(!reset);
    assert_eq!(
        reader.next_as::<LineText>().unwrap().unwrap().unwrap().0,
        "one"
    );
    let offset = reader.bytes_read();
    assert_eq!(offset, 4);
    text_file.write_whole(&TextBytes("x\n")).unwrap();
    let (mut reader2, reset2) = LinesOf::of_file_from(&text_file, offset).unwrap().unwrap();
    assert!(reset2);
    assert_eq!(
        reader2.next_as::<LineText>().unwrap().unwrap().unwrap().0,
        "x"
    );

    assert!(Pid::try_from(0_u32).is_err());
    assert!(Pid::this().runs());
    assert!(Program::this().is_ok());
    assert!(Places::working().is_ok());
    assert!(!Places::temp().as_os_str().is_empty());
}

#[test]
fn foundation_cross_crate_working_tree_io_errors_and_fault_chain() {
    let scratch = Scratch::new().unwrap();
    let root = scratch.path().join("tree");
    Disk::make_dir(&root).unwrap();

    // Disk::read returns FileOf::Malformed on invalid JSON.
    let bad_json = root.join("bad.json");
    bad_json.write_whole(&TextBytes("{not valid")).unwrap();
    assert!(matches!(
        Disk::read::<Json<u32>>(&bad_json).unwrap(),
        FileOf::Malformed(_)
    ));

    // WorkingTree::open / is_file propagate non-NotFound OS errors (ENOTDIR works under root and non-root alike) as Unreadable with Failure::IO (not GIT).
    let blocker = root.join("not_a_dir");
    blocker.write_whole(&TextBytes("file")).unwrap();

    let tree = WorkingTree::mounted(
        Some(root.clone()),
        fixed!(RepoDir, "mounted"),
        scratch.path().join("absent_mount"),
    );
    let impossible_path: RepoPath = "not_a_dir/secret.txt".parse().unwrap();
    let open_err = tree.read_as::<LineText>(&impossible_path);
    let is_file_err = tree.is_file(&impossible_path);

    let unreadable = open_err.expect_err("NotADirectory must not collapse to Absent");
    assert_eq!(unreadable.failure(), Failure::IO);
    let is_file_unreadable =
        is_file_err.expect_err("NotADirectory in is_file must not collapse to false");
    assert_eq!(is_file_unreadable.failure(), Failure::IO);

    // End-to-end fair-form::Fault -> fair-os::OsError::UnreadLine -> fair-base::SaidFailure + Error::source().
    let log = scratch.path().join("chain.jsonl");
    log.write_whole(&TextBytes("{\"wrong\":true}\n")).unwrap();
    let os_err = log.read_lines::<u32>().unwrap_err();
    assert_eq!(os_err.failure(), Failure::IO);
    assert!(
        os_err.source().is_some(),
        "UnreadLine OsError must expose fair_form::Fault via Error::source()"
    );
    let said: SaidFailure = SaidFailure::of(&os_err);
    assert_eq!(said.kind(), Failure::IO);
    assert_ne!(said.to_string(), "");
}
