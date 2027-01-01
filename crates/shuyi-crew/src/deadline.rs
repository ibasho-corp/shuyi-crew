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

use std::cell::RefCell;
use std::io::Read as _;
use std::marker::PhantomData;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock, mpsc};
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

/// What bounds the calls a thread waits for beside their own deadlines. It is
/// one thread's, so what one is in a hurry for cuts short no other's calls
/// (ticket 0291); a thread started to help has its starter's ([`same`]).
#[derive(Clone, Default)]
struct Bounds {
    /// The deadline all of them share ([`share`]).
    shared: Option<Instant>,
    /// The seconds a call with no deadline of its own has ([`each`]).
    each: Option<u64>,
    /// What stops them ([`until_stopped`]).
    stop: Option<Stop>,
    /// How long after a stop the one that runs may still end by itself
    /// ([`finishing`]).
    grace: Duration,
    /// Who is told of each ([`telling`]).
    told: Option<Told>,
}

/// Told of a call as it is waited for: its name, and its seconds.
type Told = Arc<dyn Fn(&str, u64) -> Waited + Send + Sync>;

/// A call being waited for. Dropped, it is over, and who was told of it is
/// told that.
#[derive(Default)]
#[must_use = "the call counts as over once it is dropped"]
pub struct Waited(Option<Box<dyn FnOnce()>>);

impl Waited {
    /// Once the call is over, `over` is run.
    pub fn until(over: impl FnOnce() + 'static) -> Self {
        Self(Some(Box::new(over)))
    }
}

impl Drop for Waited {
    fn drop(&mut self) {
        if let Some(over) = self.0.take() {
            over();
        }
    }
}

thread_local! {
    static BOUNDS: RefCell<Bounds> = RefCell::default();
}

fn bounds<T>(read: impl FnOnce(&Bounds) -> T) -> T {
    BOUNDS.with_borrow(read)
}

/// While it is held, what bounds this thread's calls is changed ([`share`],
/// [`alone`], [`each`], [`until_stopped`], [`finishing`], [`telling`]).
/// Dropped, what was before it holds again.
#[must_use = "it holds only until it is dropped"]
pub struct Shared {
    was: Bounds,
    /// It is this thread's alone.
    _here: PhantomData<*const ()>,
}

impl Drop for Shared {
    fn drop(&mut self) {
        let was = std::mem::take(&mut self.was);
        BOUNDS.with_borrow_mut(|now| *now = was);
    }
}

fn change(how: impl FnOnce(&mut Bounds)) -> Shared {
    BOUNDS.with_borrow_mut(|now| {
        let was = now.clone();
        how(now);
        Shared {
            was,
            _here: PhantomData,
        }
    })
}

/// `work`, for a thread this one starts to help it: its calls are bounded
/// there as this thread's are now.
pub fn same<T>(work: impl FnOnce() -> T) -> impl FnOnce() -> T {
    let own = bounds(Clone::clone);
    move || {
        let _own = change(|now| *now = own);
        work()
    }
}

/// Every call from now on ends by `end`, the sooner of it and one shared
/// already: something waits to be told meanwhile (ticket 0255). A new call
/// needs nothing for it, as each is waited for here.
pub fn share(end: Instant) -> Shared {
    change(|now| now.shared = Some(now.shared.map_or(end, |was| was.min(end))))
}

/// Each call has its own deadline again, and none is stopped: for what must
/// not be cut short.
pub fn alone() -> Shared {
    change(|now| {
        now.shared = None;
        now.stop = None;
    })
}

/// A call with no deadline of its own, as a git that reaches no remote, has
/// `secs` seconds from now on.
pub fn each(secs: u64) -> Shared {
    change(|now| now.each = Some(secs))
}

/// Stops the calls of the threads it was given to ([`until_stopped`]).
#[derive(Debug, Clone, Default)]
pub struct Stop(Arc<OnceLock<Instant>>);

impl Stop {
    /// From now on no call starts, and the one that runs is stopped with all
    /// it started.
    pub fn now(&self) {
        let _ = self.0.set(Instant::now());
    }

    /// Whether it was said.
    pub fn is_said(&self) -> bool {
        self.0.get().is_some()
    }
}

/// Calls go on only until `stop` says otherwise.
pub fn until_stopped(stop: &Stop) -> Shared {
    change(|now| now.stop = Some(stop.clone()))
}

/// A call that runs as they are stopped has `grace` to end by itself: one
/// that writes what others read, and may leave it locked.
pub fn finishing(grace: Duration) -> Shared {
    change(|now| now.grace = grace)
}

/// `told` is told of each call waited for from now on, as it is.
pub fn telling(told: impl Fn(&str, u64) -> Waited + Send + Sync + 'static) -> Shared {
    change(|now| now.told = Some(Arc::new(told)))
}

/// Says that a call `name` is waited for, `secs` seconds at most, until what
/// it returns is dropped; one with no deadline is said to have a command's.
pub fn tell(name: &str, secs: u64) -> Waited {
    let Some(told) = bounds(|b| b.told.clone()) else {
        return Waited::default();
    };
    let secs = if secs == u64::MAX {
        get().command
    } else {
        secs
    };
    told(name, secs)
}

/// Whether this thread's calls were stopped: what was read since may be
/// wrong, and nothing is to be made of it.
pub fn is_cut() -> bool {
    bounds(|b| b.stop.as_ref().is_some_and(Stop::is_said))
}

/// Whether the call that runs is to go on.
fn goes_on() -> bool {
    bounds(|b| {
        let at = b.stop.as_ref().and_then(|stop| stop.0.get());
        at.is_none_or(|at| at.elapsed() < b.grace)
    })
}

/// The error of a call, `name`, that wasn't made, or was stopped, as the
/// work it was for is over.
pub fn cut(name: &str) -> String {
    format!("{CUT_MARK}{name}")
}

const CUT_MARK: &str = "stopped, as what it was for is over: ";

/// Whether something bounds a call that has no deadline of its own.
pub fn is_bound() -> bool {
    bounds(|b| b.shared.is_some() || b.each.is_some() || b.stop.is_some())
}

/// Whether calls share a deadline now.
pub fn is_shared() -> bool {
    bounds(|b| b.shared).is_some()
}

/// Whether the shared deadline has passed, or a call may have been stopped
/// for it: what was read meanwhile may be wrong, a branch not found being
/// only one not looked for in time.
pub fn is_spent() -> bool {
    // `within` gives whole seconds, so a call it stops leaves less than one.
    bounds(|b| b.shared)
        .is_some_and(|end| end.saturating_duration_since(Instant::now()) < Duration::from_secs(1))
}

/// `secs`, or what is left of the shared deadline where that is less: for
/// a wait that is no process's.
pub fn at_most(secs: u64) -> u64 {
    within(secs, "").unwrap_or(0)
}

/// `secs`, or the seconds left of the shared deadline where that is
/// sooner; an error with none left, or once calls were stopped, `name`
/// naming the call. `u64::MAX` is no deadline of its own ([`each`]).
fn within(secs: u64, name: &str) -> Result<u64, String> {
    if is_cut() {
        return Err(cut(name));
    }
    left(secs, name)
}

/// [`within`], of a call that runs already: a stop ends it by
/// [`goes_on`], with the time it may have to end by itself.
fn left(secs: u64, name: &str) -> Result<u64, String> {
    let each = bounds(|b| b.each).filter(|_| secs == u64::MAX);
    let secs = each.unwrap_or(secs);
    let Some(end) = bounds(|b| b.shared) else {
        return Ok(secs);
    };
    let left = end.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(timed_out(0, name));
    }
    Ok(secs.min(left.as_secs().max(1)))
}

/// The error of a call stopped at its deadline of `secs` seconds:
/// `command` names the call.
pub fn timed_out(secs: u64, command: &str) -> String {
    format!("{MARK}{secs}s: {command}")
}

const MARK: &str = "timed out after ";

/// What a push stopped by a Ctrl-C says first ([`interrupt`]).
const INTERRUPTED_MARK: &str = "stopped by Ctrl-C: ";

/// Whether `error` is of a call stopped while it ran, at its deadline, by
/// a Ctrl-C or with its thread's: a push that was may have arrived all the
/// same.
pub fn is_stopped(error: &str) -> bool {
    is_timed_out(error) || error.contains(INTERRUPTED_MARK) || error.contains(CUT_MARK)
}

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
    let secs = within(secs, name)?;
    let child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("{name} didn't start: {e}"))?;
    collect(child, secs, name)
}

/// Runs `command`, its streams as the caller set them, for at most `secs`
/// seconds, as [`wait`]; `name` names it in errors.
pub fn status(command: &mut Command, secs: u64, name: &str) -> Result<ExitStatus, String> {
    let secs = within(secs, name)?;
    let mut child = command
        .spawn()
        .map_err(|e| format!("{name} didn't start: {e}"))?;
    wait(&mut child, secs, name)
}

/// Waits for `child` and reads what it pipes to us, all within `secs`
/// seconds of now; past them it is stopped ([`stop`]) and that is
/// [`timed_out`]'s error. A pipe something it started still holds once it
/// has ended is read until the same deadline, and is then an error too:
/// the answer may not be whole.
pub fn collect(mut child: Child, secs: u64, name: &str) -> Result<Output, String> {
    // It runs already, so with no time left it is stopped at once.
    let secs = left(secs, name).unwrap_or(0);
    let _told = tell(name, secs);
    let end = after(Instant::now(), secs);
    let mut pipes = Pipes::of(&mut child);
    gather(&mut child, &mut pipes, end, name, &mut goes_on).map_err(|short| {
        if let Short::Failed(why) = short {
            return why;
        }
        // One that has ended is reaped, and its id may be another's.
        if running(&mut child) {
            stop(&mut child);
        }
        given_up(&short, secs, name)
    })
}

/// The error of a call `name` of `secs` seconds that was stopped.
fn given_up(short: &Short, secs: u64, name: &str) -> String {
    match short {
        Short::Interrupted => cut(name),
        Short::Late | Short::Failed(_) if is_cut() => cut(name),
        Short::Late | Short::Failed(_) => timed_out(secs, name),
    }
}

/// `secs` seconds after `start`, at most ten years: a deadline a project
/// sets past what the clock can hold is none, never a panic.
fn after(start: Instant, secs: u64) -> Instant {
    start + Duration::from_secs(secs.min(10 * 365 * 86_400))
}

/// Why a bounded call gave no output.
enum Short {
    /// Its deadline passed; nothing is stopped yet.
    Late,
    /// Its caller's `tick` said to stop waiting; nothing is stopped yet.
    Interrupted,
    /// It can't be waited for: the reason.
    Failed(String),
}

/// Whether `child` still runs.
fn running(child: &mut Child) -> bool {
    !matches!(child.try_wait(), Ok(Some(_)))
}

/// What a child writes on its pipes, each read by its own thread, so a
/// child that fills one never waits on us; a reader left blocked past the
/// deadline is let go of.
struct Pipes {
    read: mpsc::Receiver<(usize, Vec<u8>)>,
    /// The pipes not yet read to their end: something still holds them.
    open: usize,
    streams: [Vec<u8>; 2],
}

impl Pipes {
    fn of(child: &mut Child) -> Self {
        let (sent, read) = mpsc::channel();
        let mut open = 0;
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
                open += 1;
                let sent = sent.clone();
                std::thread::spawn(move || {
                    let mut bytes = Vec::new();
                    let _ = pipe.read_to_end(&mut bytes);
                    let _ = sent.send((i, bytes));
                });
            }
        }
        Self {
            read,
            open,
            streams: [Vec::new(), Vec::new()],
        }
    }

    /// Reads the pipes to their end until `end`, calling `tick` all the
    /// while.
    fn drain(&mut self, end: Instant, tick: &mut dyn FnMut() -> bool) -> Result<(), Short> {
        while self.open > 0 {
            if !tick() {
                return Err(Short::Interrupted);
            }
            let left = end.saturating_duration_since(Instant::now());
            match self.read.recv_timeout(left.min(Duration::from_millis(250))) {
                Ok((i, bytes)) => {
                    self.streams[i] = bytes;
                    self.open -= 1;
                }
                Err(_) if Instant::now() < end => {}
                Err(_) => return Err(Short::Late),
            }
        }
        Ok(())
    }
}

/// Waits for `child` and reads its `pipes` until `end`, calling `tick` all
/// the while, until it says false; it stops nothing.
fn gather(
    child: &mut Child,
    pipes: &mut Pipes,
    end: Instant,
    name: &str,
    tick: &mut dyn FnMut() -> bool,
) -> Result<Output, Short> {
    let status = ended(child, end, name, tick)?;
    pipes.drain(end, tick)?;
    let [stdout, stderr] = std::mem::take(&mut pipes.streams);
    Ok(Output {
        status,
        stdout,
        stderr,
    })
}

/// Waits for `child` for at most `secs` seconds; past them it is stopped
/// ([`stop`]) and that is [`timed_out`]'s error.
pub fn wait(child: &mut Child, secs: u64, name: &str) -> Result<ExitStatus, String> {
    let secs = left(secs, name).unwrap_or(0);
    let _told = tell(name, secs);
    let end = after(Instant::now(), secs);
    ended(child, end, name, &mut goes_on).map_err(|short| {
        if let Short::Failed(why) = short {
            return why;
        }
        stop(child);
        given_up(&short, secs, name)
    })
}

/// Waits for `child` until `end`, calling `tick` all the while, until it
/// says false; it stops nothing.
fn ended(
    child: &mut Child,
    end: Instant,
    name: &str,
    tick: &mut dyn FnMut() -> bool,
) -> Result<ExitStatus, Short> {
    let mut pause = Duration::from_millis(1);
    loop {
        if let Some(status) = child
            .try_wait()
            .map_err(|e| Short::Failed(format!("{name} can't be waited for: {e}")))?
        {
            return Ok(status);
        }
        if !tick() {
            return Err(Short::Interrupted);
        }
        let now = Instant::now();
        if now >= end {
            return Err(Short::Late);
        }
        std::thread::sleep(pause.min(end - now));
        pause = (pause * 2).min(Duration::from_millis(50));
    }
}

/// How long a stop looks for what its child still starts.
const HOLDING: Duration = Duration::from_secs(10);

/// What a stop sends each process as it finds it. Only Linux holds one
/// first: on macOS a held process whose parent is then killed has the
/// system hang up (`SIGHUP`) its whole process group, this process with it.
const FOUND: sysinfo::Signal = if cfg!(target_os = "linux") {
    sysinfo::Signal::Stop
} else {
    sysinfo::Signal::Kill
};

/// Stops `child` and every process it started, so none holds its pipes or
/// a remote's connection after it: the processes whose parent chain leads
/// to it, then the child itself, which is then reaped.
///
/// One look at the process table misses what is started just after it, and
/// once its parent is killed nothing on Unix says whose it was (ticket
/// 0224). So on Linux each process found is first held (`SIGSTOP`), which
/// starts nothing more and is still a parent, and the table is read until
/// two looks find no other. Elsewhere each is killed as it is found
/// ([`FOUND`]). On Windows an ended process's id still names it as a
/// parent; on macOS one started just as its parent is killed is missed
/// (ticket 0237).
pub fn stop(child: &mut Child) {
    let (root, me) = (child.id(), std::process::id());
    let end = Instant::now() + HOLDING;
    let mut known = Known::default();
    let (mut held, mut quiet) = (0, 0);
    while quiet < 2 && Instant::now() < end {
        let table = process_table();
        if held == 0 {
            let Some(p) = table.iter().find(|p| p.pid == root) else {
                break;
            };
            known.add(p);
        }
        known.grow(me, &table);
        if known.0.len() == held {
            quiet += 1;
        } else {
            signal(&known.0[held..], FOUND);
            held = known.0.len();
            quiet = 0;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    signal(known.0.get(1..).unwrap_or_default(), sysinfo::Signal::Kill);
    let _ = child.kill();
    let _ = child.wait();
}

/// Stops the process `pid` that started at `at`, one another call of this
/// program left running, and every process its parent chain leads to
/// (ticket 0166): whether none is left. It looks again until two looks find
/// none.
pub fn stop_tree(pid: u32, at: u64) -> bool {
    let me = std::process::id();
    let end = Instant::now() + STOPPING;
    let mut known = Known(vec![(pid, at)]);
    let mut quiet = 0;
    while Instant::now() < end {
        // With no mark to look for, only for the table without zombies.
        let table: Vec<Proc> = marked_table("").into_iter().map(|(p, _)| p).collect();
        if table.is_empty() {
            return false;
        }
        known.grow(me, &table);
        let left: Vec<Proc> = table.into_iter().filter(|p| known.has(p)).collect();
        if left.is_empty() {
            quiet += 1;
            if quiet == 2 {
                return true;
            }
        } else {
            quiet = 0;
            kill_each(&left);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

/// The processes that run now; none when the table can't be read.
fn process_table() -> Vec<Proc> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate};
    let Ok(mut system) = sysinfo::System::new() else {
        return Vec::new();
    };
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().without_tasks(),
    );
    system
        .processes()
        .iter()
        .map(|(pid, p)| Proc {
            pid: pid.as_u32(),
            parent: p.parent().map(sysinfo::Pid::as_u32),
            started: p.start_time(),
        })
        .collect()
}

/// Sends `signal` to each process of `procs`, its id and its start; one
/// whose id another process has by now is left alone.
fn signal(procs: &[(u32, u64)], signal: sysinfo::Signal) {
    let Ok(mut system) = sysinfo::System::new() else {
        return;
    };
    let pids: Vec<sysinfo::Pid> = procs
        .iter()
        .map(|(pid, _)| sysinfo::Pid::from_u32(*pid))
        .collect();
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&pids), true);
    for (pid, started) in procs {
        if let Some(now) = system.process(sysinfo::Pid::from_u32(*pid))
            && now.start_time() == *started
        {
            now.kill_with(signal);
        }
    }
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

/// Ends the push that runs, for a program that handles Ctrl-C itself: git
/// and all the hook started are stopped, not only what the terminal's own
/// Ctrl-C reached, and nothing is waited for until the deadline.
pub fn interrupt() {
    INTERRUPTED.store(true, Ordering::SeqCst);
}

/// Runs `push`, a git push that runs the project's pre-push hook, named
/// `name`, for at most `deadlines.push_secs` (ticket 0198). Once it has run
/// for `deadlines.network_git_secs` it says once, on standard error, what
/// it may be waiting for and until when. Past its deadline git and every
/// process the hook started are stopped, and the error is [`timed_out`]'s,
/// naming the field and the hook, and what it couldn't stop. A Ctrl-C
/// ([`interrupt`]) stops them too ([`is_stopped`]).
pub fn hooked_push(push: &mut Command, name: &str) -> Result<Output, String> {
    let mut limits = get();
    limits.push = within(limits.push, name)?;
    let _told = tell(name, limits.push);
    let mark = format!("{:x}-{:016x}", std::process::id(), nonce());
    let marks = match std::env::var(PUSH_MARK) {
        Ok(outer) => format!("{outer}:{mark}"),
        Err(_) => mark.clone(),
    };
    push.env(PUSH_MARK, marks)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let group = group::Group::of(push);
    let start = Instant::now();
    let end = after(start, limits.push);
    let mut child = push
        .spawn()
        .map_err(|e| format!("{name} didn't start: {e}"))?;
    let mut pipes = Pipes::of(&mut child);
    let mut notice = (limits.network_git < limits.push).then(|| after(start, limits.network_git));
    let mut tick = || {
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
        !INTERRUPTED.swap(false, Ordering::SeqCst) && goes_on()
    };
    let gathered = gather(&mut child, &mut pipes, end, name, &mut tick);
    gathered.map_err(|short| {
        let why = match short {
            Short::Failed(why) => return why,
            Short::Interrupted if is_cut() => cut(name),
            Short::Interrupted => format!("{INTERRUPTED_MARK}{name}"),
            Short::Late => format!(
                "{} (its limit is `deadlines.push_secs`: the project's pre-push hook runs \
                 inside it)",
                timed_out(limits.push, name)
            ),
        };
        let mut left = stop_marked(&mut child, &mark, &group);
        // Whatever hides from the stop may still hold the push's output.
        let soon = after(Instant::now(), 2);
        if left.is_empty() && pipes.drain(soon, &mut || true).is_err() {
            left.push_str(
                "; something still holds the push's output, so a process of the hook may \
                    still run",
            );
        }
        format!("{why}{left}")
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

/// The processes known to come of a call, each with its start: an ended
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
/// whose parent has ended has no chain left) and its process `group` where
/// it leads one. It looks again until two looks find none, so one started
/// meanwhile is stopped too. Git goes first: a hook whose command was
/// stopped could go on and succeed, and git would push. What it couldn't
/// stop, for the push's error; empty when nothing is left.
fn stop_marked(child: &mut Child, mark: &str, group: &group::Group) -> String {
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
        let left: Vec<Proc> = procs
            .iter()
            .filter(|p| p.pid != root && known.has(p))
            .copied()
            .collect();
        if table.is_empty() {
            group.kill(root);
            return "; the processes it started couldn't be looked for, and may still run"
                .to_owned();
        }
        if left.is_empty() && !group.alive(root) {
            quiet += 1;
            if quiet == 2 {
                return group.unsure(&procs, me);
            }
        } else {
            quiet = 0;
            if Instant::now() >= end {
                let ids: Vec<String> = left.iter().map(|p| p.pid.to_string()).collect();
                return if ids.is_empty() {
                    format!("; processes it started, of group {root}, couldn't be stopped")
                } else {
                    format!(
                        "; processes it started couldn't be stopped: {}",
                        ids.join(", ")
                    )
                };
            }
            group.kill(root);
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

/// A process with what tells whose it is (ticket 0188).
#[derive(Debug, Clone)]
pub(crate) struct Resident {
    pub(crate) proc: Proc,
    /// Its working folder, when it can be read.
    pub(crate) folder: Option<PathBuf>,
    /// Its program's file, when it can be read.
    pub(crate) program: Option<PathBuf>,
    /// Its memory.
    pub(crate) memory: Bytes,
}

/// The memory of a process, or of several, in bytes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Bytes {
    /// What is resident.
    pub resident: u64,
    /// What is committed: its private bytes on Windows, whose commit limit
    /// they count against, and 0 elsewhere (ticket 0220).
    pub committed: u64,
}

impl Bytes {
    /// Both sums.
    pub(crate) fn plus(self, other: Self) -> Self {
        Self {
            resident: self.resident.saturating_add(other.resident),
            committed: self.committed.saturating_add(other.committed),
        }
    }
}

/// The processes that run now, each with its folder, its program and its
/// memory; none when the table can't be read. A thread is no process: it
/// would count its process's memory again.
pub(crate) fn resident_table() -> Vec<Resident> {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, UpdateKind};
    let Ok(mut system) = sysinfo::System::new() else {
        return Vec::new();
    };
    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing()
            .without_tasks()
            .with_memory()
            .with_cwd(UpdateKind::Always)
            .with_exe(UpdateKind::Always),
    );
    system
        .processes()
        .iter()
        .filter(|(_, p)| p.thread_kind().is_none())
        .map(|(pid, p)| Resident {
            proc: Proc {
                pid: pid.as_u32(),
                parent: p.parent().map(sysinfo::Pid::as_u32),
                started: p.start_time(),
            },
            folder: p.cwd().map(Path::to_path_buf),
            program: p.exe().map(Path::to_path_buf),
            memory: Bytes {
                resident: p.memory(),
                // Elsewhere this is the address space, which no limit counts.
                committed: if cfg!(windows) { p.virtual_memory() } else { 0 },
            },
        })
        .collect()
}

/// Kills each process of `procs`, as just read from the table. On Windows
/// one `taskkill` takes them all: sysinfo starts one for each, slow on a
/// loaded machine.
#[cfg(windows)]
fn kill_each(procs: &[Proc]) {
    for some in procs.chunks(100) {
        let mut kill = crate::process::command("taskkill.exe");
        kill.arg("/F").stdin(Stdio::null());
        for p in some {
            kill.args(["/PID", &p.pid.to_string()]);
        }
        let _ = output(&mut kill, STOPPING.as_secs(), "`taskkill`");
    }
}

/// Kills each process of `procs`; an id another process has by now is
/// left alone.
#[cfg(not(windows))]
fn kill_each(procs: &[Proc]) {
    let known: Vec<(u32, u64)> = procs.iter().map(|p| (p.pid, p.started)).collect();
    signal(&known, sysinfo::Signal::Kill);
}

/// A push's process group, which a process keeps when its parent ends: it
/// finds what the mark doesn't, a process whose environment is hidden
/// (macOS hides its own programs', `/bin/sh` and `/bin/sleep`) or cleared.
///
/// Where a terminal is there to ask on, the push stays in the terminal's
/// group, since one outside it can't read a passphrase from it (`ssh`), and
/// what may be left is told, not stopped: that group isn't the push's own.
#[cfg(unix)]
mod group {
    use std::process::{Command, Output, Stdio};

    use super::Proc;

    pub struct Group {
        /// Whether the push leads a group of its own.
        leads: bool,
        /// When the push started, in seconds since the Unix epoch.
        since: u64,
    }

    impl Group {
        /// Makes `push` the leader of a new group once started, unless this
        /// process has a terminal.
        pub fn of(push: &mut Command) -> Self {
            use std::os::unix::process::CommandExt as _;
            let leads = std::fs::File::open("/dev/tty").is_err();
            if leads {
                push.process_group(0);
            }
            let since = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |t| t.as_secs());
            Self { leads, since }
        }

        pub fn kill(&self, leader: u32) {
            if self.leads {
                // No `--`: dash's `kill` takes it for a process.
                shell(&format!("kill -KILL -{leader}"));
            }
        }

        /// Whether a process of the push's own group runs.
        pub fn alive(&self, leader: u32) -> bool {
            self.leads
                && match members() {
                    Some(all) => all.iter().any(|(_, group)| *group == leader),
                    None => {
                        shell(&format!("kill -0 -{leader}")).is_some_and(|o| o.status.success())
                    }
                }
        }

        /// Once all that is known of the push is stopped, what else may be
        /// its hook's: in the terminal's group, begun since the push, and
        /// come of no process of that group that still runs. Empty for none.
        pub fn unsure(&self, procs: &[Proc], me: u32) -> String {
            if self.leads {
                return String::new();
            }
            let Some(all) = members() else {
                return String::new();
            };
            let group_of = |pid: u32| all.iter().find(|(p, _)| *p == pid).map(|(_, g)| *g);
            let own = group_of(me);
            let ids: Vec<String> = procs
                .iter()
                .filter(|p| p.pid != me && p.started >= self.since && group_of(p.pid) == own)
                .filter(|p| p.parent.and_then(group_of) != own)
                .map(|p| p.pid.to_string())
                .collect();
            if ids.is_empty() {
                String::new()
            } else {
                format!(
                    "; these may be the hook's, and still run: {}",
                    ids.join(", ")
                )
            }
        }
    }

    fn shell(line: &str) -> Option<Output> {
        let mut sh = crate::process::command("sh");
        sh.args(["-c", line]).stdin(Stdio::null());
        super::output(&mut sh, 30, "`sh`").ok()
    }

    /// Each process that runs, no zombie, with its group; `None` when `ps`
    /// can't say.
    fn members() -> Option<Vec<(u32, u32)>> {
        let out = shell("ps -A -o pid=,pgid=,stat=").filter(|o| o.status.success())?;
        let all = String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter_map(|l| {
                let mut words = l.split_whitespace();
                let pid = words.next()?.parse().ok()?;
                let group = words.next()?.parse().ok()?;
                (!words.next()?.starts_with('Z')).then_some((pid, group))
            })
            .collect();
        Some(all)
    }
}

/// Windows has no such groups: the mark finds what a push started.
#[cfg(not(unix))]
mod group {
    pub struct Group;

    #[expect(clippy::unused_self, reason = "the shape of the one on Unix")]
    impl Group {
        pub const fn of(_push: &mut std::process::Command) -> Self {
            Self
        }
        pub const fn kill(&self, _leader: u32) {}
        pub const fn alive(&self, _leader: u32) -> bool {
            false
        }
        pub const fn unsure(&self, _procs: &[super::Proc], _me: u32) -> String {
            String::new()
        }
    }
}

/// A process of a snapshot of the process table.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Proc {
    pub(crate) pid: u32,
    /// Its parent's id, as the table records it: on Windows, the id its
    /// parent had when it started, which another process may have now.
    pub(crate) parent: Option<u32>,
    /// When it started, in seconds since the Unix epoch.
    pub(crate) started: u64,
}

/// The processes `root` started, and those they started, nearest first,
/// read from `table`: never `root`, never `me` (the process stopping it),
/// each at most once, so the walk ends whatever the table holds (ticket
/// 0082). A process is taken as a child only if it started no earlier
/// than its parent: one whose parent id was reused by a later process
/// isn't that process's, and is never stopped for it. Without the rule
/// and the once, a loop of reused ids made the walk grow until memory ran
/// out.
pub(crate) fn descendants(root: u32, me: u32, table: &[Proc]) -> Vec<u32> {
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

    /// Ticket 0255: each way this crate waits for a process, in turn, with
    /// one that hangs: the shared deadline ends it, whatever its own; past
    /// it nothing starts; and `alone` lifts it for what must be finished.
    #[test]
    fn a_shared_deadline_ends_every_call_that_hangs() {
        type Way<'a> = (&'a str, &'a dyn Fn() -> Result<(), String>);
        let hangs = || {
            let mut git = crate::process::command("git");
            git.args(["-c", "alias.hang=!sleep 60", "hang"])
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            git
        };
        let spawn = || hangs().spawn().unwrap_or_else(|e| panic!("{e}"));
        let ways: [Way<'_>; 5] = [
            ("output", &|| output(&mut hangs(), 3600, "x").map(drop)),
            ("status", &|| status(&mut hangs(), 3600, "x").map(drop)),
            ("collect", &|| collect(spawn(), 3600, "x").map(drop)),
            ("wait", &|| wait(&mut spawn(), 3600, "x").map(drop)),
            ("push", &|| hooked_push(&mut hangs(), "x").map(drop)),
        ];
        for (name, way) in ways {
            let start = Instant::now();
            let all = share(start + Duration::from_secs(1));
            let ended = way();
            assert!(
                ended.as_ref().is_err_and(|e| is_timed_out(e)),
                "{name}: {ended:?}"
            );
            // timed: the shared second, and the stop; not the call's hour.
            assert!(start.elapsed() < Duration::from_secs(45), "{name}");
            drop(all);
        }
        let past = share(Instant::now());
        assert!(within(60, "x").is_err_and(|e| is_timed_out(&e)));
        {
            // The sooner one holds.
            let _later = share(Instant::now() + Duration::from_secs(60));
            assert!(within(60, "x").is_err());
            let _own = alone();
            assert_eq!(within(60, "x"), Ok(60));
            assert!(!is_spent());
        }
        assert!(is_spent());
        assert_eq!(at_most(60), 0);
        assert!(within(60, "x").is_err(), "it holds again");
        drop(past);
        assert_eq!(within(60, "x"), Ok(60));
        assert!(!is_shared() && !is_spent());
        assert_eq!(at_most(60), 60);
    }

    /// A call that hangs.
    fn hanging() -> Command {
        let mut git = crate::process::command("git");
        git.args(["-c", "alias.hang=!sleep 600", "hang"])
            .stdin(Stdio::null());
        git
    }

    /// Ticket 0291: what one thread is in a hurry for bounds its own calls,
    /// and those of a thread started to help it, and no other's.
    #[test]
    fn what_bounds_one_threads_calls_bounds_no_other_threads() {
        let past = share(Instant::now());
        std::thread::scope(|scope| {
            let other = scope.spawn(|| within(60, "x"));
            assert_eq!(other.join().ok(), Some(Ok(60)));
            let helps = scope.spawn(same(|| within(60, "x")));
            assert!(helps.join().is_ok_and(|secs| secs.is_err()));
        });
        drop(past);
        let _each = each(7);
        assert_eq!(within(u64::MAX, "x"), Ok(7));
        assert_eq!(within(60, "x"), Ok(60), "it has a deadline of its own");
    }

    /// Ticket 0291: a thread's calls are stopped from another one, the one
    /// that runs with them, but for what must be finished.
    #[test]
    fn a_stop_ends_the_call_that_runs_and_every_one_after_it() {
        let stop = Stop::default();
        let (to, from) = mpsc::channel();
        let own = stop.clone();
        let calls = std::thread::spawn(move || {
            let _stop = until_stopped(&own);
            let _told = telling(move |name, secs| {
                let _ = to.send((name.to_owned(), secs));
                Waited::default()
            });
            let ran = output(&mut hanging(), u64::MAX, "`hang`").map(drop);
            let next = output(&mut hanging(), u64::MAX, "`next`").map(drop);
            let _own = alone();
            let whole = output(&mut shell("echo hello"), 60, "`echo`").map(drop);
            (ran, next, whole)
        });
        // It is waited for, for a command's time as it has none of its own.
        let hang = ("`hang`".to_owned(), get().command);
        assert_eq!(from.recv().ok(), Some(hang));
        stop.now();
        let (ran, next, whole) = calls.join().unwrap_or_else(|_| panic!("it panicked"));
        assert_eq!(ran, Err(cut("`hang`")));
        assert_eq!(next, Err(cut("`next`")));
        assert_eq!(whole, Ok(()));
        assert!(is_stopped(&cut("x")) && !is_timed_out(&cut("x")));
    }

    /// Ticket 0291: a fetch may end by itself once its thread's calls are
    /// stopped, so none leaves a ref locked.
    #[test]
    fn a_call_that_writes_may_end_by_itself_once_stopped() {
        let stop = Stop::default();
        let own = stop.clone();
        let _stop = until_stopped(&stop);
        let _told = telling(move |_, _| {
            own.now();
            Waited::default()
        });
        let _ends = finishing(Duration::from_secs(3600));
        let mut short = crate::process::command("git");
        short.arg("--version");
        assert!(output(&mut short, 60, "x").is_ok());
        assert!(is_cut());
        // Stopped as it was started, before it was waited for.
        let started = || {
            let mut short = crate::process::command("git");
            short.arg("--version").stdout(Stdio::piped());
            short.spawn().unwrap_or_else(|e| panic!("{e}"))
        };
        assert!(collect(started(), 60, "x").is_ok());
        assert!(wait(&mut started(), 60, "x").is_ok());
        assert!(output(&mut short, 60, "x").is_err(), "a new one");
    }

    /// Guard of ticket 0291: a thread started to read side by side has its
    /// starter's bounds ([`same`]), or what must be told soon waits for it.
    /// One that only feeds a pipe runs no call.
    #[test]
    fn every_thread_that_helps_has_its_starters_bounds() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut found = Vec::new();
        let mut helpers = 0;
        for entry in std::fs::read_dir(&src).unwrap_or_else(|e| panic!("{e}")) {
            let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
            if path.extension().is_none_or(|e| e != "rs") || path.ends_with("deadline.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
            let text = text.split("\nmod tests {").next().unwrap_or_default();
            for (at, _) in text.match_indices("scope.spawn(") {
                let rest = &text[at..];
                let call = &rest[..rest.find(['\n', ';']).unwrap_or(rest.len())];
                if call.contains("deadline::same(") {
                    helpers += 1;
                } else if !call.contains("write_all(") {
                    found.push(format!("{}: {call}", path.display()));
                }
            }
        }
        assert!(helpers >= 3, "the helpers weren't found: {helpers}");
        assert!(found.is_empty(), "{found:#?}");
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
    // spawn nobody ever waits for, which is what detached means. A
    // `land.pr_wait` (ticket 0134) blocks on purpose and is never waited
    // for: `hosted.rs` looks at it between two passes, and stops it past a
    // bound of its own. `shuyi-crew run`'s command (ticket 0229) is waited
    // for whole, on one line for Windows and, where `run` passes signals on
    // meanwhile (ticket 0230), two for the others: it is the caller's own, which the caller
    // would have waited for without `run`, and stops as it stops `run`.
    // So `share` bounds every one a watcher waits for (ticket 0255).
    #[test]
    fn no_child_is_waited_for_without_a_deadline() {
        let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let spawns_then_bounded = ["run.rs", "land.rs", "hosted.rs", "listen.rs"];
        let detached = [
            "command.spawn().map(drop).map_err(|e| e.to_string())",
            ".status();",
        ];
        let of_runs = [
            "let ran = command.status();",
            "let mut child = command.spawn()?;",
            "child.wait()",
        ];
        let mut detached_seen = Vec::new();
        let mut of_runs_seen = Vec::new();
        let mut found = Vec::new();
        let list = |dir: &Path| -> Vec<PathBuf> {
            std::fs::read_dir(dir)
                .unwrap_or_else(|e| panic!("src lists: {e}"))
                .map(|entry| entry.unwrap_or_else(|e| panic!("src entry: {e}")).path())
                .collect()
        };
        let mut paths = list(&src);
        while let Some(path) = paths.pop() {
            if path.is_dir() {
                paths.extend(list(&path));
                continue;
            }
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
                } else if name == "share.rs" && of_runs.contains(&line.trim()) {
                    of_runs_seen.push(line.trim().to_owned());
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
        assert_eq!(
            of_runs_seen, of_runs,
            "`share.rs` starts and waits whole for `run`'s command, once a system"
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

    // Ticket 0198: a Ctrl-C ends a hooked push's wait at once, though what
    // its hook left behind still holds its output. On Unix the one left has
    // no mark either (`env -i`): it is stopped, or told of.
    #[test]
    fn a_ctrl_c_ends_a_hooked_push_and_all_it_started() {
        let line = if cfg!(windows) {
            "start /B ping -n 90 127.0.0.1"
        } else {
            "env -i sleep 87.25 &"
        };
        let started = Instant::now();
        std::thread::spawn(|| {
            std::thread::sleep(Duration::from_secs(2));
            interrupt();
        });
        let e = hooked_push(&mut shell(line), "`pusher`")
            .err()
            .unwrap_or_else(|| panic!("not stopped"));
        assert!(e.starts_with("stopped by Ctrl-C: `pusher`"), "{e}");
        assert!(is_stopped(&e) && !is_timed_out(&e), "{e}");
        assert!(
            started.elapsed() < Duration::from_secs(80),
            "{:?}",
            started.elapsed()
        );
        if cfg!(unix) {
            let ps =
                output(&mut shell("ps -A -o args="), 30, "`ps`").unwrap_or_else(|e| panic!("{e}"));
            let runs = String::from_utf8_lossy(&ps.stdout)
                .lines()
                .any(|l| l.trim() == "sleep 87.25");
            assert!(!runs || e.contains("still run"), "left, and not said: {e}");
        }
    }

    // Guard of ticket 0224: what a child starts while it is being stopped
    // is stopped too. This one starts a process every few milliseconds, each
    // of which would write a line a second later.
    #[cfg(target_os = "linux")]
    #[test]
    fn what_a_child_starts_while_it_is_stopped_is_stopped_too() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-stop-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        let line = "n=0; while [ $n -lt 900 ]; do n=$((n+1)); \
                    (sleep 1; echo x >> late) & sleep 0.002; done; wait";
        for _ in 0..5 {
            let mut child = shell(line)
                .current_dir(&dir)
                .spawn()
                .unwrap_or_else(|e| panic!("{e}"));
            std::thread::sleep(Duration::from_millis(300));
            stop(&mut child);
            let lines = || {
                std::fs::read_to_string(dir.join("late"))
                    .unwrap_or_default()
                    .len()
            };
            let stopped = lines();
            std::thread::sleep(Duration::from_millis(2500));
            assert_eq!(lines(), stopped, "a process outlived the stop");
        }
    }

    #[test]
    fn a_deadline_past_the_clock_is_no_panic() {
        assert!(after(Instant::now(), u64::MAX) > Instant::now());
        assert!(output(&mut shell("echo hello"), u64::MAX, "`echo`").is_ok());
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
