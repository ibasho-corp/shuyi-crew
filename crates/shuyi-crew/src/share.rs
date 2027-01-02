//! The share of the machine a command that builds takes (ticket 0229): the
//! cores divided by the runs at work, and a priority below that of the
//! person's own programs, so several workers never each take all of it.
//!
//! [`Share::here`] is the one place it is read, when a command starts; it
//! isn't changed after. The project's own building commands (`checks` and
//! `land`'s steps) get theirs in [`crate::run::ProjectCommand::new`], and
//! any other command through `shuyi-crew run -- <command>` ([`main`]).

use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, ExitStatus};
use std::sync::{PoisonError, RwLock};
use std::time::{Duration, Instant};

use shuyi_crew::cap::{jobs_per_session, with_jobs};
use shuyi_crew::{git, process};

use crate::config::{self, Config, Priority};
use crate::store::{self, Event, Store};
use crate::{effort, handoff, plan};

/// The help's line.
pub const HELP: &str = "  shuyi-crew run -- <command> [<argument>...]
                                  run a build, a lint or a test on this
                                  session's share of the machine: the cores
                                  divided by the runs at work, in `{jobs}`
                                  and in the variables `session.jobs_env`
                                  names, at `session.priority`. Its streams
                                  and its exit code are the command's own.
                                  For a shell line: `run -- sh -c '<line>'`.
                                  Needs no shuyi-crew.ron and no journal:
                                  then it has all the cores. In a clone with
                                  a journal it keeps the CPU the command took
                                  and says so in one line when that looks odd
  shuyi-crew run --report         the commands `run` kept, by the CPU they
                                  took, biggest first
";

/// The project whose runs share the machine, and how its tools hear it.
#[derive(Clone)]
struct Project {
    root: PathBuf,
    jobs_env: Vec<String>,
    priority: Priority,
}

/// Set to its cores on each command that gets a share, so that a `gates`
/// among what it starts takes no second one (ticket 0275).
const GIVEN: &str = "SHUYI_CREW_JOBS";

static PROJECT: RwLock<Option<Project>> = RwLock::new(None);

/// Sets this process's project, once its file is read; `land` sets it again
/// from the file of the main it lands on.
pub fn set(root: &Path, config: &Config) {
    let session = config.session.as_ref();
    *PROJECT.write().unwrap_or_else(PoisonError::into_inner) = Some(Project {
        root: root.to_owned(),
        jobs_env: session.map_or_else(Vec::new, |s| s.jobs_env.clone()),
        priority: session.map_or_else(Priority::default, |s| s.priority),
    });
}

/// What one command that builds may take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Share {
    /// The cores it may use.
    pub jobs: u32,
    /// The machine's cores.
    cores: u32,
    /// The other runs at work.
    others: u32,
    jobs_env: Vec<String>,
    priority: Priority,
}

impl Share {
    /// The share of a command starting now in the project [`set`], or, with
    /// none, all the cores at the default priority. A journal that can't be
    /// read is said on standard error, and the share is all the cores.
    pub fn here() -> Self {
        let cores = std::thread::available_parallelism()
            .map_or(1, |n| u32::try_from(n.get()).unwrap_or(u32::MAX));
        let project = PROJECT
            .read()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        let Some(project) = project else {
            return Self {
                jobs: cores,
                cores,
                others: 0,
                jobs_env: Vec::new(),
                priority: Priority::default(),
            };
        };
        let others = others_at_work(&project.root).unwrap_or_else(|e| {
            eprintln!("shuyi-crew: warning: the runs at work are unread, so all the cores: {e}");
            0
        });
        Self {
            jobs: jobs_per_session(cores, others.saturating_add(1)),
            cores,
            others,
            jobs_env: project.jobs_env,
            priority: project.priority,
        }
    }

    /// The share this process was given by the `shuyi-crew` it runs inside
    /// (`run`, or a step of `land` or `checks`), else [`here`](Self::here).
    /// A given one keeps the variables and the priority it came with.
    pub fn given_or_here() -> Self {
        let given = std::env::var(GIVEN).ok();
        let given = given.and_then(|jobs| jobs.parse().ok());
        let Some(jobs) = given.filter(|jobs| *jobs > 0) else {
            return Self::here();
        };
        Self {
            jobs,
            cores: jobs,
            others: 0,
            jobs_env: Vec::new(),
            priority: Priority::Normal,
        }
    }

    /// A command running `program` on this share: its variables set, but
    /// one the caller has set already, and its priority lowered, which
    /// every process it starts inherits.
    pub fn command(&self, program: impl AsRef<OsStr>) -> Command {
        let mut command = at_priority(program.as_ref(), self.priority);
        command.env(GIVEN, self.jobs.to_string());
        for name in &self.jobs_env {
            if std::env::var_os(name).is_none() {
                command.env(name, self.jobs.to_string());
            }
        }
        command
    }
}

/// `program` at `priority`. `Normal` leaves it at this process's own.
#[cfg(windows)]
pub fn at_priority(program: &OsStr, priority: Priority) -> Command {
    /// `BELOW_NORMAL_PRIORITY_CLASS`: a process started without a class of
    /// its own by one of this class gets it too.
    const BELOW_NORMAL: u32 = 0x0000_4000;
    let flags = if priority == Priority::BelowNormal {
        BELOW_NORMAL
    } else {
        0
    };
    process::command_with(program, flags)
}

/// `program` at `priority`. `Normal` leaves it at this process's own.
/// `nice` becomes the program it runs, so its process and its exit are the
/// program's.
#[cfg(not(windows))]
pub fn at_priority(program: &OsStr, priority: Priority) -> Command {
    if priority == Priority::Normal {
        return process::command(program);
    }
    let mut command = process::command("nice");
    command.args(["-n", "5"]).arg(program);
    command
}

/// How many runs of the journal are at work beside the one in the worktree
/// of `root`: those that take a slot, as `plan` counts them. None without a
/// clone or a journal.
fn others_at_work(root: &Path) -> Result<u32, String> {
    let Ok(common) = git::common_dir(root) else {
        return Ok(0);
    };
    let dir = common.join(store::DIR);
    if !dir.is_dir() {
        return Ok(0);
    }
    let store = Store::at(dir)?;
    let events = store.events()?;
    let awaiting = plan::kept_awaiting(&store, &events);
    // The worktree's root is the folder that holds `.git`: asking git would
    // cost a process for each command (ticket 0196).
    let root = std::path::absolute(root).map_err(|e| format!("{}: {e}", root.display()))?;
    let here = root
        .ancestors()
        .find(|dir| dir.join(".git").exists())
        .unwrap_or(&root);
    Ok(others(&events, &awaiting, here))
}

/// The worktrees of `events`' runs at work, less `here`.
fn others(events: &[Event], awaiting: &[String], here: &Path) -> u32 {
    let mut trees: BTreeSet<String> = plan::working(events, awaiting)
        .map(|(_, worktree)| process::key(Path::new(worktree)))
        .collect();
    trees.remove(&process::key(here));
    u32::try_from(trees.len()).unwrap_or(u32::MAX)
}

/// `run -- <command>`, `rest` what follows `run`: the command's exit code.
/// `run --report` prints what the commands before took.
pub fn main(rest: &[&str]) -> ExitCode {
    if rest == ["--report"] {
        let root = std::env::current_dir()
            .ok()
            .and_then(|dir| handoff::project_root(&dir));
        print!("{}", effort::report(root.as_deref()));
        return ExitCode::SUCCESS;
    }
    let ["--", program, args @ ..] = rest else {
        return crate::usage("`run` takes `-- <command> [<argument>...]`, or `--report`");
    };
    // The project of the folder it is called in, or of one above: a build
    // is often run from a crate's own folder.
    let root = std::env::current_dir()
        .ok()
        .and_then(|dir| handoff::project_root(&dir));
    if let Some(root) = &root {
        match config::load(root) {
            Ok(Some(config)) => {
                set(root, &config);
                // The command may rebuild the program this call runs from.
                if let Some(crew) = &config.crew {
                    handoff::keep_name(root, crew, &attempt());
                }
            }
            Ok(None) => {}
            Err(e) => return crate::error(&e),
        }
    }
    let share = Share::here();
    let start = |program: &str| {
        let mut command = share.command(program);
        command
            .args(args.iter().map(|a| with_jobs(a, share.jobs)))
            // A `shuyi-crew` the command calls hands off as any other call.
            .env_remove(handoff::GUARD);
        run(command)
    };
    let started = Instant::now();
    let mut ran = start(program);
    // Windows looks up only `.exe` by a bare name; a tool may be a script.
    for script in ["cmd", "bat"] {
        if cfg!(windows)
            && Path::new(program).extension().is_none()
            && matches!(&ran, Err(e) if e.kind() == std::io::ErrorKind::NotFound)
        {
            ran = start(&format!("{program}.{script}"));
        }
    }
    match ran {
        Ok(ran) => {
            if let Some(root) = root {
                let row = effort::Row {
                    jobs: share.jobs,
                    cores: share.cores,
                    others: share.others,
                    ..effort::Row::new(&rest[1..], ran.cpu, started.elapsed())
                };
                effort::record(&root, row);
            }
            exit_as(ran.status)
        }
        Err(e) => crate::error(&format!("`{program}` didn't start: {e}")),
    }
}

/// `<secs>-<pid>`, for [`handoff::keep_name`].
pub fn attempt() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    format!("{secs}-{}", std::process::id())
}

/// How a command ended.
struct Ran {
    status: ExitStatus,
    /// The CPU it and all it started used, ended processes too; none where
    /// the system didn't say.
    cpu: Option<Duration>,
}

/// Runs `command` to its end, this process's streams its own. The job that
/// holds it also counts its CPU.
#[cfg(windows)]
fn run(mut command: Command) -> std::io::Result<Ran> {
    let leash = Leash::new();
    let before = leash.cpu();
    let ran = command.status();
    let after = leash.cpu();
    leash.release();
    Ok(Ran {
        status: ran?,
        cpu: used(before, after),
    })
}

/// The CPU between two readings, when both were had.
fn used(before: Option<Duration>, after: Option<Duration>) -> Option<Duration> {
    after?.checked_sub(before?)
}

/// Ends all that this process started when this process is stopped, as
/// Windows alone doesn't: a build must not go on once the `run` a caller
/// stopped is gone.
#[cfg(windows)]
pub struct Leash(Option<win32job::Job>);

#[cfg(windows)]
impl Leash {
    /// Puts this process, and what it starts from now on, in a job Windows
    /// ends with it. Where that can't be done, nothing is held.
    pub fn new() -> Self {
        let mut limits = win32job::ExtendedLimitInfo::new();
        limits.limit_kill_on_job_close();
        let job = win32job::Job::create_with_limit_info(&limits).ok();
        Self(job.filter(|job| job.assign_current_process().is_ok()))
    }

    /// The CPU of all that is or was in the job.
    fn cpu(&self) -> Option<Duration> {
        let took = self.0.as_ref()?.query_basic_and_io_accounting_info().ok()?;
        Some(took.total_user_time + took.total_kernel_time)
    }

    /// Lets go once the command has ended: what it left running on purpose
    /// stays.
    pub fn release(self) {
        if let Some(job) = self.0 {
            let _ = job.set_extended_limit_info(&win32job::ExtendedLimitInfo::new());
            // Never closed here: a job that kept its limit would end us.
            let _ = job.into_handle();
        }
    }
}

/// Runs `command` to its end, this process's streams its own, passing on
/// the signals that ask this process to stop.
///
/// The handler for a termination is there before the command starts, so
/// that one always reaches it. Those for a hangup, an interrupt and a quit
/// come right after: a command inherits a signal that is ignored (`nohup`'s,
/// or a shell's for what it runs in the background), but not one that has a
/// handler. Where there can be no handler, this process becomes the command,
/// whose CPU then isn't measured, so none is ever left behind.
#[cfg(not(windows))]
fn run(mut command: Command) -> std::io::Result<Ran> {
    use signal_hook::consts::{SIGCHLD, SIGHUP, SIGINT, SIGQUIT, SIGTERM};
    let Ok(signals) = signal_hook::iterator::Signals::new([SIGCHLD, SIGTERM]) else {
        return Err(std::os::unix::process::CommandExt::exec(&mut command));
    };
    let before = children_cpu();
    let mut child = command.spawn()?;
    for signal in [SIGHUP, SIGINT, SIGQUIT] {
        let _ = signals.add_signal(signal);
    }
    let status = wait(&mut child, signals)?;
    Ok(Ran {
        status,
        cpu: used(before, children_cpu()),
    })
}

/// The CPU of the children this process waited for, and of those they
/// waited for in turn.
#[cfg(not(windows))]
fn children_cpu() -> Option<Duration> {
    use nix::sys::resource::{UsageWho, getrusage};
    use nix::sys::time::TimeValLike as _;
    let usage = getrusage(UsageWho::RUSAGE_CHILDREN).ok()?;
    let micros = usage.user_time().num_microseconds() + usage.system_time().num_microseconds();
    u64::try_from(micros).ok().map(Duration::from_micros)
}

/// Waits for `child`, passing `signals` on. One thread does both, so none
/// reaches a process that got the child's id later.
#[cfg(not(windows))]
fn wait(
    child: &mut std::process::Child,
    mut signals: signal_hook::iterator::Signals,
) -> std::io::Result<ExitStatus> {
    use nix::sys::signal::{Signal, kill};
    use signal_hook::consts::{SIGCHLD, SIGINT, SIGQUIT};
    for signal in signals.forever() {
        if signal == SIGCHLD {
            if let Some(status) = child.try_wait()? {
                return Ok(status);
            }
        } else if !(matches!(signal, SIGINT | SIGQUIT) && in_foreground())
            && let (Ok(signal), Ok(pid)) = (Signal::try_from(signal), i32::try_from(child.id()))
        {
            let _ = kill(nix::unistd::Pid::from_raw(pid), signal);
        }
    }
    child.wait()
}

/// Whether this process is in its terminal's foreground group: there a
/// Ctrl-C reaches the command by itself, and a second one would make a test
/// runner stop at once rather than clean up.
#[cfg(not(windows))]
fn in_foreground() -> bool {
    std::fs::File::open("/dev/tty")
        .ok()
        .and_then(|tty| nix::unistd::tcgetpgrp(&tty).ok())
        .is_some_and(|group| group == nix::unistd::getpgrp())
}

/// Exits as a command that ended with `status`: with its code, one past
/// 255 (Windows' `0xC0000005`) too, or by the signal that ended it.
pub fn exit_as(status: ExitStatus) -> ExitCode {
    #[cfg(not(windows))]
    if let Some(signal) = std::os::unix::process::ExitStatusExt::signal(&status) {
        use signal_hook::low_level::{emulate_default_handler, raise};
        // One it doesn't know (a real-time one) has no handler here.
        if emulate_default_handler(signal).is_err() {
            let _ = raise(signal);
        }
    }
    match status.code() {
        Some(code) => u8::try_from(code).map_or_else(|_| std::process::exit(code), ExitCode::from),
        None => ExitCode::FAILURE,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn with_no_project_the_share_is_all_the_cores_below_normal() {
        let share = Share::here();
        let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
        assert_eq!(usize::try_from(share.jobs), Ok(cores));
        assert_eq!(share.priority, Priority::BelowNormal);
    }

    #[test]
    fn a_command_gets_the_share_in_each_variable() {
        let share = Share {
            jobs: 6,
            cores: 12,
            others: 1,
            jobs_env: vec!["SHUYI_TEST_A".to_owned(), "SHUYI_TEST_B".to_owned()],
            priority: Priority::Normal,
        };
        let command = share.command("x");
        let set: Vec<_> = command
            .get_envs()
            .map(|(k, v)| (k.to_owned(), v.map(OsStr::to_owned)))
            .collect();
        assert_eq!(
            set,
            [
                (GIVEN.into(), Some("6".into())),
                ("SHUYI_TEST_A".into(), Some("6".into())),
                ("SHUYI_TEST_B".into(), Some("6".into()))
            ]
        );
    }
}
