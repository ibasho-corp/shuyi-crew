//! Wall-clock deadlines on the calls that may never return (ticket 0024):
//! a network git call (`push`, `fetch`, `ls-remote`), a project command,
//! and the wait for the store's lock. Past its deadline a call's process,
//! and every process it started, is stopped, and the call is an error
//! [`timed_out`] wrote: "timed out after <n>s: <command>".
//!
//! That error is in ticket 0013's "git can't answer" class: never read as
//! "absent" or "gone", never a release. [`is_timed_out`] tells it from any
//! other error, wherever it was wrapped.
//!
//! The deadlines are a project's (`shuyi-crew.ron`'s `deadlines`), set
//! once for the process by [`set`]; until then, and without a file,
//! [`Deadlines::DEFAULT`]'s. Each default is sized from measured durations
//! (`docs/shuyi-crew-ron.md`, *Deadlines*).

use std::io::Read as _;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The deadlines, in whole seconds, each at least 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deadlines {
    /// A network git call: `push`, `fetch`, `ls-remote`.
    pub network_git: u64,
    /// A project command that answers a question (`items`, `footprint`,
    /// `conflicts`, `resources`, ...).
    pub command: u64,
    /// A project command that builds: `commands.checks` and `land`'s
    /// `renumber`, `regenerate`, `bless` and `checks`.
    pub checks: u64,
    /// The wait for the store's lock.
    pub lock_wait: u64,
}

impl Deadlines {
    /// The defaults, each sized from the measured calls of its kind; their
    /// provenance is `docs/shuyi-crew-ron.md`'s *Deadlines*.
    pub const DEFAULT: Self = Self {
        network_git: 60,
        command: 600,
        checks: 3600,
        lock_wait: 120,
    };
}

static NETWORK_GIT: AtomicU64 = AtomicU64::new(Deadlines::DEFAULT.network_git);
static COMMAND: AtomicU64 = AtomicU64::new(Deadlines::DEFAULT.command);
static CHECKS: AtomicU64 = AtomicU64::new(Deadlines::DEFAULT.checks);
static LOCK_WAIT: AtomicU64 = AtomicU64::new(Deadlines::DEFAULT.lock_wait);

/// Sets this process's deadlines: the project's, once its file is read.
pub fn set(deadlines: Deadlines) {
    NETWORK_GIT.store(deadlines.network_git, Ordering::SeqCst);
    COMMAND.store(deadlines.command, Ordering::SeqCst);
    CHECKS.store(deadlines.checks, Ordering::SeqCst);
    LOCK_WAIT.store(deadlines.lock_wait, Ordering::SeqCst);
}

/// This process's deadlines.
pub fn get() -> Deadlines {
    Deadlines {
        network_git: NETWORK_GIT.load(Ordering::SeqCst),
        command: COMMAND.load(Ordering::SeqCst),
        checks: CHECKS.load(Ordering::SeqCst),
        lock_wait: LOCK_WAIT.load(Ordering::SeqCst),
    }
}

/// The error of a call stopped at its deadline of `secs` seconds:
/// `command` names the call.
pub fn timed_out(secs: u64, command: &str) -> String {
    format!("{MARK}{secs}s: {command}")
}

const MARK: &str = "timed out after ";

/// Whether `error`, or an error it wraps, is [`timed_out`]'s: the mark,
/// whole seconds, then `s: `. (curl's own "timed out after 300
/// milliseconds" is not one: git answered, with a failure.)
pub fn is_timed_out(error: &str) -> bool {
    error.match_indices(MARK).any(|(at, _)| {
        let rest = &error[at + MARK.len()..];
        let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
        digits > 0 && rest[digits..].starts_with("s: ")
    })
}

/// Runs `command`, its standard output and error read, for at most
/// `secs` seconds; `name` names it in errors. Its standard input is as
/// the caller set it.
pub fn output(command: &mut Command, secs: u64, name: &str) -> Result<Output, String> {
    let child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{name} didn't start: {e}"))?;
    collect(child, secs, name)
}

/// Waits for `child` and reads what it pipes to us, all within `secs`
/// seconds of now; past them it is stopped ([`stop`]) and that is
/// [`timed_out`]'s error. A pipe something it started still holds once it
/// has ended is read until the same deadline, and is then an error too:
/// the answer may not be whole.
pub fn collect(mut child: Child, secs: u64, name: &str) -> Result<Output, String> {
    let end = Instant::now() + Duration::from_secs(secs);
    // Each pipe is read by its own thread, so a child that fills one never
    // waits on us; a reader left blocked past the deadline is let go of.
    let (sent, read) = mpsc::channel();
    let mut readers = 0;
    let pipes: [Option<Box<dyn std::io::Read + Send>>; 2] = [
        child
            .stdout
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
        child
            .stderr
            .take()
            .map(|p| Box::new(p) as Box<dyn std::io::Read + Send>),
    ];
    for (i, pipe) in pipes.into_iter().enumerate() {
        if let Some(mut pipe) = pipe {
            readers += 1;
            let sent = sent.clone();
            std::thread::spawn(move || {
                let mut bytes = Vec::new();
                let _ = pipe.read_to_end(&mut bytes);
                let _ = sent.send((i, bytes));
            });
        }
    }
    drop(sent);
    let status = wait_until(&mut child, end, secs, name)?;
    let mut streams = [Vec::new(), Vec::new()];
    for _ in 0..readers {
        match read.recv_timeout(end.saturating_duration_since(Instant::now())) {
            Ok((i, bytes)) => streams[i] = bytes,
            Err(_) => return Err(timed_out(secs, name)),
        }
    }
    let [stdout, stderr] = streams;
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

/// Waits for `child` for at most `secs` seconds; past them it is stopped
/// ([`stop`]) and that is [`timed_out`]'s error.
pub fn wait(child: &mut Child, secs: u64, name: &str) -> Result<ExitStatus, String> {
    wait_until(
        child,
        Instant::now() + Duration::from_secs(secs),
        secs,
        name,
    )
}

fn wait_until(
    child: &mut Child,
    end: Instant,
    secs: u64,
    name: &str,
) -> Result<ExitStatus, String> {
    let mut pause = Duration::from_millis(1);
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| format!("{name} can't be waited for: {e}"))?
        {
            return Ok(status);
        }
        let now = Instant::now();
        if now >= end {
            stop(child);
            return Err(timed_out(secs, name));
        }
        std::thread::sleep(pause.min(end - now));
        pause = (pause * 2).min(Duration::from_millis(50));
    }
}

/// Stops `child` and every process it started, so none holds its pipes or
/// a remote's connection after it: the processes whose parent chain leads
/// to it, then the child itself, which is then reaped.
pub fn stop(child: &mut Child) {
    if let Ok(mut system) = sysinfo::System::new() {
        system.refresh_processes(sysinfo::ProcessesToUpdate::All, true);
        let table: Vec<Proc> = system
            .processes()
            .iter()
            .map(|(pid, p)| Proc {
                pid: pid.as_u32(),
                parent: p.parent().map(sysinfo::Pid::as_u32),
                started: p.start_time(),
            })
            .collect();
        // The deepest first, so none is left to start another.
        for pid in descendants(child.id(), std::process::id(), &table)
            .iter()
            .rev()
        {
            if let Some(p) = system.process(sysinfo::Pid::from_u32(*pid)) {
                p.kill();
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// A process of a snapshot of the process table.
#[derive(Debug, Clone, Copy)]
struct Proc {
    pid: u32,
    /// Its parent's id, as the table records it: on Windows, the id its
    /// parent had when it started, which another process may have now.
    parent: Option<u32>,
    /// When it started, in seconds since the Unix epoch.
    started: u64,
}

/// The processes `root` started, and those they started, nearest first,
/// read from `table`: never `root`, never `me` (the process stopping it),
/// each at most once, so the walk ends whatever the table holds (ticket
/// 0082). A process is taken as a child only if it started no earlier
/// than its parent: one whose parent id was reused by a later process
/// isn't that process's, and is never stopped for it. Without the rule
/// and the once, a loop of reused ids made the walk grow until memory ran
/// out.
fn descendants(root: u32, me: u32, table: &[Proc]) -> Vec<u32> {
    let started = |pid: u32| table.iter().find(|p| p.pid == pid).map_or(0, |p| p.started);
    let mut taken = std::collections::HashSet::from([root, me]);
    let mut tree = vec![(root, started(root))];
    let mut i = 0;
    while i < tree.len() {
        let (parent, parent_started) = tree[i];
        for p in table {
            if p.parent == Some(parent) && p.started >= parent_started && taken.insert(p.pid) {
                tree.push((p.pid, p.started));
            }
        }
        i += 1;
    }
    tree.into_iter().skip(1).map(|(pid, _)| pid).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_timeout_is_told_from_any_other_error_wherever_it_is_wrapped() {
        let e = timed_out(60, "`git push origin x`");
        assert_eq!(e, "timed out after 60s: `git push origin x`");
        assert!(is_timed_out(&e));
        assert!(is_timed_out(&format!(
            "refs/shuyi-crew/claims/res/ab was not deleted: {e}"
        )));
        for other in [
            "",
            "`git push` failed: fatal: unable to access: Operation timed out after 300 milliseconds",
            "fatal: Connection timed out after 30s",
            "timed out after s: x",
            "timed out after 5 s: x",
            "the branch is gone",
        ] {
            assert!(!is_timed_out(other), "{other}");
        }
    }

    #[test]
    fn the_defaults_are_each_at_least_one_second() {
        let d = Deadlines::DEFAULT;
        for secs in [d.network_git, d.command, d.checks, d.lock_wait] {
            assert!(secs >= 1);
        }
        assert!(d.command <= d.checks, "a question answers before a build");
    }

    // Guard of ticket 0024: no process this crate starts is waited for
    // without a deadline. `git::finish` waits for every git (a network one
    // under its deadline), this module for every other; a `.spawn()` is
    // only where its child is then waited for here or by `land`'s
    // `wait_until`, which falls back to the command's deadline. The one
    // child waited for whole is the hand-off's (ticket 0115): it is this
    // same call, run by the checkout's own build, which keeps every
    // deadline itself. A detached landing (ticket 0142) has two lines of
    // its own, and no more: its supervisor waits whole for the same
    // `land` a caller would run, which keeps every deadline itself, with
    // nobody waiting on the supervisor; and on Unix the supervisor is a
    // spawn nobody ever waits for, which is what detached means.
    #[test]
    fn no_child_is_waited_for_without_a_deadline() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let spawns_then_bounded = ["run.rs", "land.rs"];
        let detached = [
            "command.spawn().map(drop).map_err(|e| e.to_string())",
            ".status();",
        ];
        let mut detached_seen = Vec::new();
        let mut found = Vec::new();
        for entry in std::fs::read_dir(&src).unwrap_or_else(|e| panic!("src lists: {e}")) {
            let path = entry.unwrap_or_else(|e| panic!("src entry: {e}")).path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if path.extension().is_none_or(|e| e != "rs")
                || name == "deadline.rs"
                || name == "git.rs"
                || name == "handoff.rs"
            {
                continue;
            }
            let text =
                std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("source reads: {e}"));
            for (n, line) in text.lines().enumerate() {
                let unbounded = [".output()", ".status()", "wait_with_output", ".wait()"]
                    .iter()
                    .any(|call| line.contains(call));
                let spawn = line.contains(".spawn()") && !spawns_then_bounded.contains(&name);
                if name == "detach.rs" && detached.contains(&line.trim()) {
                    detached_seen.push(line.trim().to_owned());
                } else if unbounded || spawn {
                    found.push(format!("{name}:{}: {}", n + 1, line.trim()));
                }
            }
        }
        assert!(
            found.is_empty(),
            "a child waited for without a deadline (ticket 0024): use `git::finish` or \
             `deadline::output`/`collect`/`wait`: {found:#?}"
        );
        assert_eq!(
            detached_seen, detached,
            "`detach.rs` has its supervisor's spawn and its one whole wait, once each"
        );
    }

    const fn proc(pid: u32, parent: u32, started: u64) -> Proc {
        Proc {
            pid,
            parent: Some(parent),
            started,
        }
    }

    /// `descendants` of `root` stopped by `me`, on its own thread: a walk
    /// that never ends fails the test at 10 s rather than hanging it.
    fn walked(root: u32, me: u32, table: Vec<Proc>) -> Vec<u32> {
        let (sent, got) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = sent.send(descendants(root, me, &table));
        });
        got.recv_timeout(Duration::from_secs(10))
            .unwrap_or_else(|_| panic!("the walk of {root}'s processes didn't end (ticket 0082)"))
    }

    // Guard of ticket 0082: on Windows a parent id is reused once its
    // process ends, so the table can loop; the walk ends on it, takes each
    // process once and only real children, and never the stopper.
    #[test]
    fn the_walk_ends_on_a_loop_of_reused_ids_and_takes_only_real_children() {
        // An ordinary tree: 10 started 20 and 21, 20 started 30.
        let tree = vec![
            proc(10, 1, 100),
            proc(20, 10, 100),
            proc(21, 10, 101),
            proc(30, 20, 102),
            proc(40, 1, 100),
        ];
        assert_eq!(walked(10, 1, tree), [20, 21, 30]);

        // A loop: 10's recorded parent id is 30's, which is 10's child's
        // child, all started in one second.
        let looped = vec![proc(10, 30, 100), proc(20, 10, 100), proc(30, 20, 100)];
        assert_eq!(walked(10, 1, looped), [20, 30]);

        // 50 started before 20 did: its parent was an earlier process with
        // 20's id, and it isn't stopped for 20 (nor 60, which 50 started).
        let reused = vec![
            proc(10, 1, 100),
            proc(20, 10, 200),
            proc(50, 20, 150),
            proc(60, 50, 160),
        ];
        assert_eq!(walked(10, 1, reused), [20]);

        // The stopper is never taken, even listed below the child (its own
        // parent id reused there), nor anything below it.
        let me_below = vec![proc(10, 1, 100), proc(20, 10, 100), proc(1, 20, 100)];
        assert_eq!(walked(10, 1, me_below), [20]);
    }

    // Guard of ticket 0082: the process table is read in one place, the
    // walk above, so no other loop over parent ids can grow without end.
    #[test]
    fn only_the_walk_reads_the_process_table() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        for entry in std::fs::read_dir(&src).unwrap_or_else(|e| panic!("src lists: {e}")) {
            let path = entry.unwrap_or_else(|e| panic!("src entry: {e}")).path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if path.extension().is_none_or(|e| e != "rs") || name == "deadline.rs" {
                continue;
            }
            let text =
                std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("source reads: {e}"));
            for (n, line) in text.lines().enumerate() {
                if line.contains(".processes()") || line.contains("ProcessesToUpdate::All") {
                    found.push(format!("{name}:{}: {}", n + 1, line.trim()));
                }
            }
        }
        assert!(
            found.is_empty(),
            "the process table read outside `deadline::descendants` (ticket 0082): {found:#?}"
        );
    }

    /// `line` in the platform's shell, no standard input.
    fn shell(line: &str) -> Command {
        let mut c = if cfg!(windows) {
            let mut c = Command::new("cmd");
            c.args(["/D", "/C", line]);
            c
        } else {
            let mut c = Command::new("sh");
            c.args(["-c", line]);
            c
        };
        c.stdin(Stdio::null());
        c
    }

    #[test]
    fn a_call_within_its_deadline_gives_its_output() {
        let out = output(&mut shell("echo hello"), 30, "`echo`").unwrap_or_else(|e| panic!("{e}"));
        assert!(out.status.success());
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "hello");
    }

    #[test]
    fn a_call_past_its_deadline_is_stopped_with_the_typed_error() {
        let line = if cfg!(windows) {
            "ping -n 60 127.0.0.1 >NUL"
        } else {
            "sleep 60"
        };
        let started = Instant::now();
        let e = output(&mut shell(line), 1, "`sleeper`")
            .err()
            .unwrap_or_else(|| panic!("no timeout"));
        assert_eq!(e, "timed out after 1s: `sleeper`");
        assert!(is_timed_out(&e));
        assert!(
            started.elapsed() < Duration::from_secs(20),
            "{:?}",
            started.elapsed()
        );

        let mut child = shell(line).spawn().unwrap_or_else(|e| panic!("{e}"));
        let e = wait(&mut child, 1, "`sleeper`").err().unwrap_or_default();
        assert!(is_timed_out(&e), "{e}");
        assert!(
            child.try_wait().is_ok_and(|s| s.is_some()),
            "stopped and reaped"
        );
    }
}
