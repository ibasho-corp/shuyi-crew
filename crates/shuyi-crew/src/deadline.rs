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
//! A push that runs the project's pre-push hook has a deadline of its own
//! ([`hooked_push`], ticket 0198): the hook may build and test, and what it
//! started is stopped with it, even a process whose parent has ended.
//!
//! The deadlines are a project's (`shuyi-crew.ron`'s `deadlines`), set
//! once for the process by [`set`]; until then, and without a file,
//! [`Deadlines::DEFAULT`]'s. Each default is sized from measured durations
//! (`docs/shuyi-crew-ron.md`, *Deadlines*).

use std::io::Read as _;
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The deadlines, in whole seconds, each at least 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Deadlines {
    /// A network git call: `push`, `fetch`, `ls-remote`.
    pub network_git: u64,
    /// A push that runs the project's pre-push hook ([`hooked_push`]).
    pub push: u64,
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
        push: 1200,
        command: 600,
        checks: 3600,
        lock_wait: 120,
    };
}

static NETWORK_GIT: AtomicU64 = AtomicU64::new(Deadlines::DEFAULT.network_git);
static PUSH: AtomicU64 = AtomicU64::new(Deadlines::DEFAULT.push);
static COMMAND: AtomicU64 = AtomicU64::new(Deadlines::DEFAULT.command);
static CHECKS: AtomicU64 = AtomicU64::new(Deadlines::DEFAULT.checks);
static LOCK_WAIT: AtomicU64 = AtomicU64::new(Deadlines::DEFAULT.lock_wait);

/// Sets this process's deadlines: the project's, once its file is read.
pub fn set(deadlines: Deadlines) {
    NETWORK_GIT.store(deadlines.network_git, Ordering::SeqCst);
    PUSH.store(deadlines.push, Ordering::SeqCst);
    COMMAND.store(deadlines.command, Ordering::SeqCst);
    CHECKS.store(deadlines.checks, Ordering::SeqCst);
    LOCK_WAIT.store(deadlines.lock_wait, Ordering::SeqCst);
}

/// This process's deadlines.
pub fn get() -> Deadlines {
    Deadlines {
        network_git: NETWORK_GIT.load(Ordering::SeqCst),
        push: PUSH.load(Ordering::SeqCst),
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
    gather(&mut child, end, name, &mut || ()).map_err(|short| match short {
        Short::Failed(why) => why,
        Short::Late => {
            // One that has ended is reaped, and its id may be another's.
            if running(&mut child) {
                stop(&mut child);
            }
            timed_out(secs, name)
        }
    })
}

/// Why a bounded call gave no output.
enum Short {
    /// Its deadline passed; nothing is stopped yet.
    Late,
    /// It can't be waited for: the reason.
    Failed(String),
}

/// Whether `child` still runs.
fn running(child: &mut Child) -> bool {
    !matches!(child.try_wait(), Ok(Some(_)))
}

/// Waits for `child` and reads its pipes until `end`, calling `tick` all
/// the while; it stops nothing.
fn gather(
    child: &mut Child,
    end: Instant,
    name: &str,
    tick: &mut dyn FnMut(),
) -> Result<Output, Short> {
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
    let status = ended(child, end, name, tick)?;
    let mut streams = [Vec::new(), Vec::new()];
    for _ in 0..readers {
        loop {
            tick();
            let left = end.saturating_duration_since(Instant::now());
            match read.recv_timeout(left.min(Duration::from_millis(250))) {
                Ok((i, bytes)) => {
                    streams[i] = bytes;
                    break;
                }
                Err(_) if Instant::now() < end => {}
                Err(_) => return Err(Short::Late),
            }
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
    let end = Instant::now() + Duration::from_secs(secs);
    ended(child, end, name, &mut || ()).map_err(|short| match short {
        Short::Failed(why) => why,
        Short::Late => {
            stop(child);
            timed_out(secs, name)
        }
    })
}

/// Waits for `child` until `end`, calling `tick` all the while; it stops
/// nothing.
fn ended(
    child: &mut Child,
    end: Instant,
    name: &str,
    tick: &mut dyn FnMut(),
) -> Result<ExitStatus, Short> {
    let mut pause = Duration::from_millis(1);
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| Short::Failed(format!("{name} can't be waited for: {e}")))?
        {
            return Ok(status);
        }
        tick();
        let now = Instant::now();
        if now >= end {
            return Err(Short::Late);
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

/// Set on a push that runs the project's hook, so everything the hook
/// starts inherits it: a mark that is still there once a process's parent
/// has ended. It holds the marks of the pushes it runs inside, `:` between.
const PUSH_MARK: &str = "SHUYI_CREW_PUSH";

/// How long a stopped push's processes are stopped again and again before
/// those still there are told as left.
const STOPPING: Duration = Duration::from_secs(30);

/// A Ctrl-C the push that runs hasn't been told of yet ([`interrupt`]).
static INTERRUPTED: AtomicBool = AtomicBool::new(false);

/// Passes a Ctrl-C on to the push that runs: for a program that handles
/// Ctrl-C itself. It matters where the push has a process group of its own
/// (macOS), which the terminal's Ctrl-C doesn't reach.
pub fn interrupt() {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

/// Runs `push`, a git push that runs the project's pre-push hook, named
/// `name`, for at most `deadlines.push_secs` (ticket 0198). Once it has run
/// for `deadlines.network_git_secs` it says once, on standard error, what
/// it may be waiting for and until when. Past its deadline git and every
/// process the hook started are stopped, and the error is [`timed_out`]'s,
/// naming the field and the hook, and each process it couldn't stop.
pub fn hooked_push(push: &mut Command, name: &str) -> Result<Output, String> {
    let limits = get();
    let mark = format!("{:x}-{:016x}", std::process::id(), nonce());
    let marks = match std::env::var(PUSH_MARK) {
        Ok(outer) => format!("{outer}:{mark}"),
        Err(_) => mark.clone(),
    };
    push.env(PUSH_MARK, marks)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    group::lead(push);
    let start = Instant::now();
    let end = start + Duration::from_secs(limits.push);
    let mut child = push
        .spawn()
        .map_err(|e| format!("{name} didn't start: {e}"))?;
    let pid = child.id();
    let mut notice =
        (limits.network_git < limits.push).then(|| start + Duration::from_secs(limits.network_git));
    let mut tick = || {
        if INTERRUPTED.swap(false, Ordering::SeqCst) {
            group::interrupt(pid);
        }
        if notice.is_some_and(|at| Instant::now() >= at) {
            notice = None;
            eprintln!(
                "shuyi-crew: the push has run for {}s: the project's pre-push hook may still be \
                 running; waiting for it until {} (`deadlines.push_secs`, {}s in all)",
                limits.network_git,
                clock(end.saturating_duration_since(Instant::now())),
                limits.push
            );
        }
    };
    gather(&mut child, end, name, &mut tick).map_err(|short| match short {
        Short::Failed(why) => why,
        Short::Late => format!(
            "{} (its limit is `deadlines.push_secs`: the project's pre-push hook runs inside \
             it){}",
            timed_out(limits.push, name),
            stop_marked(&mut child, &mark)
        ),
    })
}

/// The time of day `left` from now, in UTC.
fn clock(left: Duration) -> String {
    let at = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |t| (t + left).as_secs())
        % 86_400;
    format!("{:02}:{:02}:{:02} UTC", at / 3600, at / 60 % 60, at % 60)
}

/// A random number: `RandomState`'s keys come from the system's randomness.
fn nonce() -> u64 {
    use std::hash::{BuildHasher as _, Hasher as _};
    std::collections::hash_map::RandomState::new()
        .build_hasher()
        .finish()
}

/// Whether the environment entry `entry` holds `mark` among its marks.
fn marked(entry: &std::ffi::OsStr, mark: &str) -> bool {
    entry
        .to_str()
        .and_then(|e| e.split_once('='))
        .is_some_and(|(name, marks)| name == PUSH_MARK && marks.split(':').any(|m| m == mark))
}

/// The processes known to come of a push, each with its start: an ended
/// one's id still names it as a parent on Windows.
#[derive(Default)]
struct Known(Vec<(u32, u64)>);

impl Known {
    fn has(&self, p: &Proc) -> bool {
        self.0.contains(&(p.pid, p.started))
    }

    fn add(&mut self, p: &Proc) {
        if !self.has(p) {
            self.0.push((p.pid, p.started));
        }
    }

    /// Adds what the known ones started, and what those did.
    fn grow(&mut self, me: u32, procs: &[Proc]) {
        let mut i = 0;
        while i < self.0.len() {
            let (pid, started) = self.0[i];
            i += 1;
            // An id another process has now says nothing of its children.
            if procs.iter().any(|p| p.pid == pid && p.started != started) {
                continue;
            }
            for p in procs {
                if p.parent == Some(pid) && p.started >= started && p.pid != me {
                    self.add(p);
                }
            }
        }
    }
}

/// Stops `child`, a push started with `mark`, and every process that came
/// of it: those its parent chain leads to, those that carry the mark (one
/// whose parent has ended has no chain left) and its process group where it
/// leads one. It looks again until two looks find none, so one started
/// meanwhile is stopped too. Git goes first: a hook whose command was
/// stopped could go on and succeed, and git would push. What it couldn't
/// stop, for the push's error; empty when nothing is left.
fn stop_marked(child: &mut Child, mark: &str) -> String {
    let (root, me) = (child.id(), std::process::id());
    let end = Instant::now() + STOPPING;
    let mut known = Known::default();
    let mut root_runs = running(child);
    let mut quiet = 0;
    loop {
        let table = marked_table(mark);
        let procs: Vec<Proc> = table.iter().map(|(p, _)| *p).collect();
        if root_runs {
            root_runs = false;
            if let Some(p) = procs.iter().find(|p| p.pid == root) {
                known.add(p);
            }
            let _ = child.kill();
        }
        let _ = child.wait();
        for (p, _) in table.iter().filter(|(_, has_mark)| *has_mark) {
            known.add(p);
        }
        known.grow(me, &procs);
        let left: Vec<u32> = procs
            .iter()
            .filter(|p| p.pid != root && known.has(p))
            .map(|p| p.pid)
            .collect();
        if table.is_empty() {
            group::kill(root);
            return "; the processes it started couldn't be looked for, and may still run"
                .to_owned();
        }
        if left.is_empty() && !group::alive(root) {
            quiet += 1;
            if quiet == 2 {
                return String::new();
            }
        } else {
            quiet = 0;
            if Instant::now() >= end {
                let ids: Vec<String> = left.iter().map(u32::to_string).collect();
                return if ids.is_empty() {
                    format!("; processes it started, of group {root}, couldn't be stopped")
                } else {
                    format!(
                        "; processes it started couldn't be stopped: {}",
                        ids.join(", ")
                    )
                };
            }
            group::kill(root);
            kill_each(&left);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The processes that run now, each with whether it carries `mark`; none
/// when the table can't be read. One that has ended and waits for its
/// parent to read its status (a zombie) doesn't run.
fn marked_table(mark: &str) -> Vec<(Proc, bool)> {
    use sysinfo::{ProcessRefreshKind, ProcessStatus, ProcessesToUpdate, UpdateKind};
    let Ok(mut system) = sysinfo::System::new() else {
        return Vec::new();
    };
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_environ(UpdateKind::Always),
    );
    system
        .processes()
        .iter()
        .filter(|(_, p)| !matches!(p.status(), ProcessStatus::Zombie | ProcessStatus::Dead))
        .map(|(pid, p)| {
            (
                Proc {
                    pid: pid.as_u32(),
                    parent: p.parent().map(sysinfo::Pid::as_u32),
                    started: p.start_time(),
                },
                p.environ().iter().any(|e| marked(e, mark)),
            )
        })
        .collect()
}

/// Kills each process of `pids`. On Windows one `taskkill` takes them all:
/// sysinfo starts one for each, slow on a loaded machine.
#[cfg(windows)]
fn kill_each(pids: &[u32]) {
    for some in pids.chunks(100) {
        let mut kill = Command::new("taskkill.exe");
        kill.arg("/F").stdin(Stdio::null());
        for pid in some {
            kill.args(["/PID", &pid.to_string()]);
        }
        let _ = output(&mut kill, STOPPING.as_secs(), "`taskkill`");
    }
}

/// Kills each process of `pids`.
#[cfg(not(windows))]
fn kill_each(pids: &[u32]) {
    if let Ok(mut system) = sysinfo::System::new() {
        let pids: Vec<sysinfo::Pid> = pids.iter().map(|p| sysinfo::Pid::from_u32(*p)).collect();
        system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&pids), true);
        for pid in &pids {
            if let Some(p) = system.process(*pid) {
                p.kill();
            }
        }
    }
}

/// A push's own process group, where the mark alone doesn't find what it
/// started: macOS hides the environment of its own programs (`/bin/sh`,
/// `/bin/sleep`), and a process keeps its group when its parent ends.
#[cfg(all(unix, not(target_os = "linux")))]
mod group {
    use std::process::{Command, Output, Stdio};

    /// Makes `push` the leader of a new group once started.
    pub fn lead(push: &mut Command) {
        use std::os::unix::process::CommandExt as _;
        push.process_group(0);
    }

    fn shell(line: &str) -> Option<Output> {
        let mut sh = Command::new("sh");
        sh.args(["-c", line]).stdin(Stdio::null());
        super::output(&mut sh, 30, "`sh`").ok()
    }

    pub fn kill(leader: u32) {
        shell(&format!("kill -KILL -- -{leader}"));
    }

    /// The Ctrl-C the terminal would have sent it.
    pub fn interrupt(leader: u32) {
        shell(&format!("kill -INT -- -{leader}"));
    }

    /// Whether a process of the group runs, a zombie not being one.
    pub fn alive(leader: u32) -> bool {
        match shell("ps -A -o pgid=,stat=") {
            Some(out) if out.status.success() => {
                let leader = leader.to_string();
                String::from_utf8_lossy(&out.stdout).lines().any(|l| {
                    let mut words = l.split_whitespace();
                    words.next() == Some(leader.as_str())
                        && words.next().is_some_and(|s| !s.starts_with('Z'))
                })
            }
            _ => shell(&format!("kill -0 -- -{leader}")).is_some_and(|o| o.status.success()),
        }
    }
}

/// Linux and Windows show a process's environment, so the mark finds what
/// a push started, and the push stays in the terminal's group.
#[cfg(not(all(unix, not(target_os = "linux"))))]
mod group {
    pub const fn lead(_push: &mut std::process::Command) {}
    pub const fn kill(_leader: u32) {}
    pub const fn interrupt(_leader: u32) {}
    pub const fn alive(_leader: u32) -> bool {
        false
    }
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
        for secs in [d.network_git, d.push, d.command, d.checks, d.lock_wait] {
            assert!(secs >= 1);
        }
        assert!(d.command <= d.checks, "a question answers before a build");
        assert!(d.network_git < d.push, "a push also runs the hook");
    }

    // Ticket 0198: a push run inside another push's hook (a hook that runs
    // this crate's tests, say) carries both marks, and each finds it.
    #[test]
    fn a_mark_is_found_among_the_marks_of_the_pushes_around_it() {
        let entry = std::ffi::OsString::from(format!("{PUSH_MARK}=1-aa:2-bb"));
        assert!(marked(&entry, "1-aa") && marked(&entry, "2-bb"));
        assert!(!marked(&entry, "2-b"));
        assert!(!marked(std::ffi::OsStr::new("OTHER=1-aa"), "1-aa"));
    }

    // Ticket 0198: the walk from the processes known of a push goes on past
    // an ended one, and never through an id another process has now.
    #[test]
    fn what_a_known_process_started_is_known_once_it_has_ended() {
        let mut known = Known(vec![(10, 100), (20, 100)]);
        // 10 has ended, leaving 11, which started 12; 20's id is reused by
        // a later process, whose child 21 isn't the push's.
        let table = [
            proc(11, 10, 101),
            proc(12, 11, 102),
            proc(20, 1, 150),
            proc(21, 20, 151),
        ];
        known.grow(1, &table);
        assert_eq!(known.0, [(10, 100), (20, 100), (11, 101), (12, 102)]);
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
