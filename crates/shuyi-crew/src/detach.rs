//! `land <item> --detach` (ticket 0142, `docs/land.md`): a long call on a
//! harness that ends a tool call at a time limit and doesn't say when a
//! background command exits.
//!
//! The call returns once its `detached-start` is in the journal. The
//! landing runs on under a supervisor, a second `shuyi-crew` that holds
//! none of the caller's streams: it runs the same `land`, its output kept
//! in a log, and journals the `detached-finish` with its exit code. The
//! caller reads that finish at its next step (`land --detached <item>`,
//! `step`, `status`), never by polling. A supervisor that dies with no
//! finish leaves the step open, for the user to see in `status`; the next
//! `land` of the item takes its place once it reads as gone.
//!
//! One owner state (ticket 0175), [`Step::state`], is read the same way by
//! admission, `step` and `status`: `starting` (journaled, its supervisor's
//! holder not written yet, younger than [`bound`]), `running` (its holder
//! alive), `gone` (its holder dead, or none past the bound) and
//! `finished`. Only a gone step may be replaced, and admission reads it
//! under the same store lock as the `detached-start` it appends, so two
//! callers never both start one.
//!
//! A detached call's return is never a `capped` finish: its outcome is its
//! own `detached-finish` (`journal finish` refuses the one while the other
//! is open).
//!
//! One detached landing charges its read id once (ticket 0176): the call
//! that accepts `--detach` charges it and leaves a [`Token`] beside the
//! step's log. The supervisor runs the landing as [`ACCEPTED`], which
//! takes the token ([`accept`]) in place of a second charge.

use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use shuyi_crew_plan::read_number;

use crate::config::Priority;
use crate::process;
use crate::refusal;
use crate::share::at_priority;
use crate::store::{Event, Kind, Store, Writer, finish_closes, open_starts, start_item};

/// The supervisor's own argument: `shuyi-crew detached-supervise`. Never
/// typed: `land --detach` starts it.
pub const SUPERVISE: &str = "detached-supervise";

/// What leads the supervised call's arguments: `shuyi-crew detached-land
/// <detached-start> land <item> --ack R<n>`. Never typed. An argument and
/// not a variable, so no `shuyi-crew` the landing's own checks run
/// inherits it.
pub const ACCEPTED: &str = "detached-land";

/// The `detached-start` event the supervisor answers for; set on the
/// landing it runs too, which says so that it is no foreground call.
pub const START: &str = "SHUYI_CREW_DETACHED";
/// The supervised call's arguments, a JSON array.
const ARGS: &str = "SHUYI_CREW_DETACHED_ARGS";
/// The supervised call's item.
const ITEM: &str = "SHUYI_CREW_DETACHED_ITEM";
/// The file its output goes to.
const LOG: &str = "SHUYI_CREW_DETACHED_LOG";
/// This program, for the launcher that starts the supervisor on Windows.
#[cfg(windows)]
const SELF: &str = "SHUYI_CREW_DETACHED_SELF";

/// The one call that detaches.
pub const LAND: &str = "land";

/// How many of a log's last lines `land --detached` prints.
const TAIL: usize = 40;

/// A detached step, as the journal has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// Its `detached-start` event.
    pub start: String,
    /// When it started, seconds since the Unix epoch.
    pub at: u64,
    /// The item.
    pub item: String,
    /// The call.
    pub call: String,
    /// Its log.
    pub log: String,
    /// Its `detached-finish`: the event and the exit code. `None` while it
    /// is open.
    pub finish: Option<(String, Option<i32>)>,
}

/// Who owns a detached step's result now (ticket 0175).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Journaled, and its supervisor has written no holder yet, within
    /// [`bound`] of its start: it may still come up. Never replaced.
    Starting,
    /// Its supervisor's holder names a live process. Never replaced.
    Running,
    /// Its holder names a process that ended, or none was written within
    /// the bound: nobody will journal its finish. The only state a new
    /// `--detach` of its item may replace.
    Gone,
    /// It journaled its finish, with this exit code (`None`: none, a
    /// signal or a launch that failed).
    Finished(Option<i32>),
}

impl State {
    /// Its word in `step`'s and `status`'s rows.
    pub fn word(self) -> &'static str {
        match self {
            Self::Starting => "starting",
            Self::Running => "running",
            Self::Gone => "gone",
            Self::Finished(_) => "finished",
        }
    }

    /// The state of a step with `finish` (its `detached-finish` and exit
    /// code, as [`Step::finish`]), a holder that says `alive` (`None`: no
    /// holder), `age` seconds old: a start with no holder is `starting` up
    /// to `bound` seconds and `gone` past it.
    pub fn of(
        finish: Option<&(String, Option<i32>)>,
        alive: Option<bool>,
        age: u64,
        bound: u64,
    ) -> Self {
        match (finish, alive) {
            (Some((_, code)), _) => Self::Finished(*code),
            (None, Some(true)) => Self::Running,
            (None, None) if age <= bound => Self::Starting,
            (None, _) => Self::Gone,
        }
    }
}

/// How long a `detached-start` may go without its supervisor's holder
/// before it reads as gone: the command deadline, which bounds the launch
/// that starts the supervisor, and so the time before it writes its
/// holder.
pub fn bound() -> u64 {
    shuyi_crew::deadline::get().command
}

/// The time now, in seconds since the Unix epoch, as the journal's `at`.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Step {
    /// Whether its supervisor still runs, as the record beside its log
    /// says; `None` when there is no record (not started yet, or gone
    /// before it wrote one).
    pub fn alive(&self) -> Option<bool> {
        let text = fs::read_to_string(holder_path(Path::new(&self.log))).ok()?;
        let mut parts = text.split_whitespace();
        let pid = parts.next()?.parse().ok()?;
        let started = parts.next()?.parse().ok()?;
        Some(process::alive(pid, started))
    }

    /// Who owns its result at `now` ([`State`]): admission, `step` and
    /// `status` all read this.
    pub fn state(&self, now: u64) -> State {
        let alive = if self.finish.is_some() {
            None
        } else {
            self.alive()
        };
        State::of(
            self.finish.as_ref(),
            alive,
            now.saturating_sub(self.at),
            bound(),
        )
    }
}

/// The last detached step of each item and call, in the journal's order:
/// a later `detached-start` of the same item and call takes an earlier
/// one's place, finished or not.
pub fn steps(events: &[Event]) -> Vec<Step> {
    let mut steps: Vec<Step> = Vec::new();
    for e in events {
        match &e.kind {
            Kind::DetachedStart { item, call, log } => {
                steps.retain(|s| !(s.item == *item && s.call == *call));
                steps.push(Step {
                    start: e.id.clone(),
                    at: e.at,
                    item: item.clone(),
                    call: call.clone(),
                    log: log.clone(),
                    finish: None,
                });
            }
            Kind::DetachedFinish { start, code, .. } => {
                if let Some(step) = steps.iter_mut().find(|s| s.start == *start) {
                    step.finish = Some((e.id.clone(), *code));
                }
            }
            _ => {}
        }
    }
    steps
}

/// The detached steps with no finish.
pub fn open(events: &[Event]) -> Vec<Step> {
    steps(events)
        .into_iter()
        .filter(|s| s.finish.is_none())
        .collect()
}

/// `item`'s current run, as a detached step's reader takes it (ticket
/// 0175): its open start, if one is open; and the position in `events`
/// after which a step is that run's.
///
/// The run is the item's last one that isn't a sub-agent's: a sub-agent's
/// start (it names a parent) is part of its parent's run, also when it
/// outlives it. While a start of the item is open, the position is the
/// run's first start (a branch started again while open is one run). With
/// none open it is where that run first ended: a later correction of its
/// outcome, or an older run's, moves nothing, so a landing made since
/// stays readable. With no start at all there is none: every step of the
/// item is read, a landing no run started.
pub fn run_of<'e>(events: &'e [Event], item: &str) -> (Option<&'e Event>, Option<usize>) {
    let of_item = |s: &Event| start_item(s).is_some_and(|i| i == item);
    let starts: Vec<(usize, &Event)> = events
        .iter()
        .enumerate()
        .filter(|(_, e)| of_item(e))
        .collect();
    let own = |s: &&(usize, &Event)| matches!(&s.1.kind, Kind::Start { parent: None, .. });
    let Some(&(at, run)) = starts.iter().rev().find(own).or(starts.last()) else {
        return (None, None);
    };
    let open: Vec<&Event> = open_starts(events)
        .into_iter()
        .filter(|s| of_item(s))
        .collect();
    let is_open = |id: &str| open.iter().any(|s| s.id == id);
    if let Some(last) = open.last().copied() {
        let first = starts
            .iter()
            .find(|(_, s)| s.branch == run.branch && is_open(&s.id))
            .map_or(at, |(first, _)| *first);
        let shown = if is_open(&run.id) { run } else { last };
        return (Some(shown), Some(first));
    }
    let its_start = |id: &str| {
        starts
            .iter()
            .any(|(_, s)| s.id == id && s.branch == run.branch)
    };
    let ended = events
        .iter()
        .enumerate()
        .skip(at)
        .find(|(_, e)| match &e.kind {
            Kind::Finish {
                item: i,
                outcome,
                start,
                ..
            } => {
                i == item
                    && finish_closes(outcome, start.as_ref())
                    && start.as_ref().is_none_or(|s| its_start(s))
            }
            Kind::OutcomeUnknown { start, .. } => its_start(start),
            _ => false,
        })
        .map_or(at, |(ended, _)| ended);
    (None, Some(ended))
}

/// The detached steps of `item`'s current run ([`run_of`]), in the
/// journal's order: never an earlier run's.
pub fn of_run(events: &[Event], item: &str) -> Vec<Step> {
    let (_, after) = run_of(events, item);
    let at = |id: &str| events.iter().position(|e| e.id == id);
    steps(events)
        .into_iter()
        .filter(|s| s.item == item && after.is_none_or(|after| at(&s.start) > Some(after)))
        .collect()
}

/// The record of a supervisor, beside its log: its process id and start
/// time.
fn holder_path(log: &Path) -> PathBuf {
    log.with_extension("holder")
}

/// The accepted call's one-time record, beside its log: the supervised
/// landing takes it in place of a second charge of the read id.
#[derive(Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Token {
    /// The `detached-start` it was written for.
    start: String,
    /// The read id the accepting call charged, `R<n>`.
    read: String,
}

/// Where a step's [`Token`] is.
fn token_path(log: &Path) -> PathBuf {
    log.with_extension("token")
}

/// `--ack`'s value as the journal writes a read id.
fn read_id(ack: Option<&str>) -> Option<String> {
    ack.and_then(read_number).map(|n| format!("R{n}"))
}

/// Takes the token of the detached step `start` for the landing of `item`
/// quoting `ack` (ticket 0176). The step is open, the token names it and
/// that read id, and the journal has the use the accepting call charged
/// before the step; the token is then removed, under the store lock, so
/// it passes one landing. Anything else is refused as an error (exit 1),
/// never as a refusal: a `detached-finish` with exit 3 reads as queued.
pub fn accept(root: &Path, start: &str, item: &str, ack: Option<&str>) -> Result<(), String> {
    let refused = |why: &str| {
        format!("the token of the detached landing {start} is refused: {why}: nothing was run")
    };
    let store = Store::open(root)?;
    let locked = store.lock()?;
    let events = locked.events()?;
    let step = open(&events)
        .into_iter()
        .find(|s| s.start == start && s.item == item && s.call == LAND)
        .ok_or_else(|| refused(&format!("no open detached landing of {item} is {start}")))?;
    let path = token_path(Path::new(&step.log));
    let text = match fs::read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Err(refused("it was used, or never written"));
        }
        Err(e) => return Err(refused(&format!("{}: {e}", path.display()))),
    };
    let token: Token =
        serde_json::from_str(&text).map_err(|e| refused(&format!("{}: {e}", path.display())))?;
    if token.start != start || read_id(ack).as_ref() != Some(&token.read) {
        return Err(refused("it names another start or read id"));
    }
    let call = format!("{LAND} {item}");
    let charged = events.iter().take_while(|e| e.id != start).any(
        |e| matches!(&e.kind, Kind::Ack { read, call: c, .. } if *read == token.read && *c == call),
    );
    if !charged {
        return Err(refused("the journal has no use of its read id before it"));
    }
    fs::remove_file(&path).map_err(|e| refused(&format!("{}: {e}", path.display())))
}

/// Starts `words` (a `land <item> ...` call, its `--detach` taken out, its
/// `--ack` kept) detached, in the worktree `root`: journals its
/// `detached-start`, leaves the token of its charged read id `ack`, starts
/// its supervisor and returns.
pub fn start(
    root: &Path,
    item: &str,
    words: &[String],
    ack: Option<&str>,
) -> Result<ExitCode, String> {
    let read = read_id(ack).ok_or("a detached landing quotes a read id: `--ack R<n>`")?;
    let store = Store::open(root)?;
    let folder = store.dir().join("detached");
    fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let writer = Writer::here(root);
    // Admission and the append are one step under the store lock (ticket
    // 0175): a second caller reads the first's start, starting or running,
    // and starts nothing, so the first's finish stays the one read.
    let (event, log_text) = {
        let locked = store.lock()?;
        let events = locked.events()?;
        if let Some(step) = open(&events)
            .into_iter()
            .find(|s| s.item == item && s.call == LAND)
        {
            let state = step.state(now());
            if state != State::Gone {
                return Err(refusal::text(&format!(
                    "the detached landing of {item} is {} ({}): nothing started.\n\
                     Its output is in {}; read its finish with `shuyi-crew land --detached \
                     {item}`.",
                    state.word(),
                    step.start,
                    step.log
                )));
            }
        }
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let log = folder.join(format!("{item}-{LAND}-{nanos}.log"));
        fs::write(&log, "").map_err(|e| format!("{}: {e}", log.display()))?;
        let log_text = log.to_string_lossy().replace('\\', "/");
        let event = locked.append(
            Kind::DetachedStart {
                item: item.to_owned(),
                call: LAND.to_owned(),
                log: log_text.clone(),
            },
            &writer,
        )?;
        (event, log_text)
    };
    let args = serde_json::to_string(words).map_err(|e| e.to_string())?;
    let env = [
        (START, event.id.as_str()),
        (ARGS, args.as_str()),
        (ITEM, item),
        (LOG, log_text.as_str()),
    ];
    let token = token_path(Path::new(&log_text));
    let written = serde_json::to_string(&Token {
        start: event.id.clone(),
        read,
    })
    .map_err(|e| e.to_string())
    .and_then(|text| fs::write(&token, text).map_err(|e| format!("{}: {e}", token.display())));
    if let Err(why) = written.and_then(|()| launch(&env)) {
        let _ = fs::remove_file(&token);
        // Nothing runs: the step is closed at once, with no exit code.
        let closed = store.lock()?.append(
            Kind::DetachedFinish {
                item: item.to_owned(),
                call: LAND.to_owned(),
                start: event.id.clone(),
                code: None,
            },
            &writer,
        );
        return Err(match closed {
            Ok(_) => format!("the landing couldn't be detached: {why}"),
            Err(e) => format!(
                "the landing couldn't be detached: {why}; and {} stays open: {e}",
                event.id
            ),
        });
    }
    println!(
        "detached {}: `land {item}` runs on, its output in {log_text}; it journals its own \
         finish, which `shuyi-crew land --detached {item}` reads",
        event.id
    );
    Ok(ExitCode::SUCCESS)
}

/// [`launch_at`] this process's own priority.
pub(crate) fn launch(env: &[(&str, &str)]) -> Result<(), String> {
    launch_at(env, Priority::Normal)
}

/// Starts the supervisor, holding none of this process's streams, so the
/// caller's tool call ends when this process does.
#[cfg(not(windows))]
pub(crate) fn launch_at(env: &[(&str, &str)], priority: Priority) -> Result<(), String> {
    use std::os::unix::process::CommandExt as _;
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let mut command = at_priority(me.as_os_str(), priority);
    command
        .arg(SUPERVISE)
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        // Its own process group: a Ctrl-C at the caller doesn't reach it.
        .process_group(0);
    // Never waited for: it outlives this process, which is the point
    // (the one such spawn `deadline`'s guard lets through).
    command.spawn().map(drop).map_err(|e| e.to_string())
}

/// Starts the supervisor, holding none of this process's streams, so the
/// caller's tool call ends when this process does.
///
/// A child the standard library starts on Windows inherits every
/// inheritable handle of its parent, the caller's pipes among them, and a
/// harness waits on those pipes. `Start-Process` starts one that inherits
/// none (measured, ticket 0142), so the supervisor starts through it, at
/// the priority it was started at itself.
#[cfg(windows)]
pub(crate) fn launch_at(env: &[(&str, &str)], priority: Priority) -> Result<(), String> {
    let me = std::env::current_exe().map_err(|e| e.to_string())?;
    let script = format!(
        "Start-Process -WindowStyle Hidden -FilePath $env:{SELF} -ArgumentList '{SUPERVISE}'"
    );
    let mut command = at_priority("powershell.exe".as_ref(), priority);
    command
        .args(["-NoProfile", "-NonInteractive", "-Command", &script])
        .envs(env.iter().copied())
        .env(SELF, me)
        .stdin(Stdio::null());
    // It only starts the supervisor, and returns: a command's deadline.
    let out = shuyi_crew::deadline::output(
        &mut command,
        shuyi_crew::deadline::get().command,
        "`powershell.exe`",
    )?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "`Start-Process` failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ))
    }
}

/// Takes the step `start` of `item` for this process, before it runs
/// anything (ticket 0175): writes its holder, then reads, under the store
/// lock admission takes, that the step is still open. Admission after that
/// reads the holder (running); one before it has already replaced the
/// step, whose late supervisor then runs nothing, so one landing runs. A
/// holder that can't be written would read as gone while the landing ran,
/// so it runs nothing either, and the step is closed with no exit code.
fn take(store: &Store, root: &Path, item: &str, start: &str, holder: &Path) -> Result<(), String> {
    let pid = std::process::id();
    let written = process::started(pid)
        .ok_or_else(|| "this process's start time can't be read".to_owned())
        .and_then(|at| {
            fs::write(holder, format!("{pid} {at}\n"))
                .map_err(|e| format!("{}: {e}", holder.display()))
        });
    let locked = store.lock()?;
    if !open(&locked.events()?).iter().any(|s| s.start == start) {
        let _ = fs::remove_file(holder);
        return Err(format!(
            "{start} is closed, or a later detached landing of {item} took its place: \
             nothing was run"
        ));
    }
    if let Err(why) = written {
        locked.append(
            Kind::DetachedFinish {
                item: item.to_owned(),
                call: LAND.to_owned(),
                start: start.to_owned(),
                code: None,
            },
            &Writer::here(root),
        )?;
        let _ = fs::remove_file(holder);
        return Err(format!(
            "its holder couldn't be written: {why}: nothing was run"
        ));
    }
    Ok(())
}

/// Whether this process was started to run a detached call.
pub fn supervises() -> bool {
    std::env::var(START).is_ok_and(|start| !start.is_empty())
}

/// The supervisor (`shuyi-crew detached-supervise`): runs the call its
/// environment names, its output in the log, and journals its finish.
pub fn supervise() -> ExitCode {
    let read = |name: &str| std::env::var(name).map_err(|_| format!("`{name}` isn't set"));
    let run = || -> Result<Option<i32>, String> {
        let (start, item, log) = (read(START)?, read(ITEM)?, PathBuf::from(read(LOG)?));
        let words: Vec<String> =
            serde_json::from_str(&read(ARGS)?).map_err(|e| format!("`{ARGS}`: {e}"))?;
        let root = Path::new(".");
        let store = Store::open(root)?;
        let holder = holder_path(&log);
        take(&store, root, &item, &start, &holder)?;
        let out = OpenOptions::new()
            .append(true)
            .create(true)
            .open(&log)
            .map_err(|e| format!("{}: {e}", log.display()))?;
        let err = out.try_clone().map_err(|e| e.to_string())?;
        let me = std::env::current_exe().map_err(|e| e.to_string())?;
        // Waited for whole (the one such wait `deadline`'s guard lets
        // through here): it is the same `land` a caller would run, which
        // keeps every deadline itself, and nobody waits on this process.
        let status = process::command(me)
            .args([ACCEPTED, start.as_str()])
            .args(&words)
            .stdin(Stdio::null())
            .stdout(out)
            .stderr(err)
            .status();
        let code = match &status {
            Ok(status) => status.code(),
            Err(_) => None,
        };
        let journaled = store.lock().and_then(|locked| {
            locked.append(
                Kind::DetachedFinish {
                    item,
                    call: LAND.to_owned(),
                    start,
                    code,
                },
                &Writer::here(root),
            )
        });
        // The holder goes only once the finish is written: without either,
        // the step would read as still running when nobody runs it.
        journaled?;
        let _ = fs::remove_file(&holder);
        status.map_err(|e| format!("the call couldn't start: {e}"))?;
        Ok(code)
    };
    let ran = run();
    // A token its landing didn't take passes no later call.
    if let Ok(log) = std::env::var(LOG) {
        let _ = fs::remove_file(token_path(Path::new(&log)));
    }
    match ran {
        Ok(Some(code)) => ExitCode::from(u8::try_from(code).unwrap_or(1)),
        Ok(None) => ExitCode::FAILURE,
        Err(why) => {
            // Its streams go nowhere: the log is where a reader looks.
            if let Ok(log) = std::env::var(LOG) {
                let _ = OpenOptions::new().append(true).open(log).and_then(|mut f| {
                    use std::io::Write as _;
                    writeln!(
                        f,
                        "shuyi-crew: the detached call's supervisor failed: {why}"
                    )
                });
            }
            ExitCode::FAILURE
        }
    }
}

/// `land --detached <item>`: the last detached landing of the item's
/// current run ([`run_of`], ticket 0175), as its caller would have seen it
/// in the foreground; never an earlier run's. Exit 3 while it is open;
/// else its own exit code, with its output's last lines.
pub fn read(root: &Path, item: &str) -> Result<ExitCode, String> {
    let store = Store::open(root)?;
    let events = store.events()?;
    let Some(step) = of_run(&events, item)
        .into_iter()
        .rev()
        .find(|s| s.call == LAND)
    else {
        let whose = match run_of(&events, item).0 {
            Some(start) => format!("{item}'s open run ({}) has started", start.id),
            None => format!("{item} has no open run, and since its last run ended it has started"),
        };
        return Err(format!(
            "{whose} no detached landing: `shuyi-crew land {item} --detach` starts one"
        ));
    };
    let tail = || -> String {
        let text = fs::read_to_string(&step.log).unwrap_or_default();
        let lines: Vec<&str> = text.lines().collect();
        lines[lines.len().saturating_sub(TAIL)..].join("\n")
    };
    match &step.finish {
        None => {
            let state = match step.state(now()) {
                State::Running => "still runs",
                State::Starting => "is starting: its process has recorded nothing yet",
                _ => {
                    "is open, and its process is gone: it wrote no finish; run `land` again, \
                     detached"
                }
            };
            Err(refusal::text(&format!(
                "the detached landing of {item} ({}) {state}.\nIts output so far is in {}.",
                step.start, step.log
            )))
        }
        Some((finish, code)) => {
            println!(
                "detached {}: `land {item}` finished ({finish}), {}; its output's last lines, \
                 from {}:",
                step.start,
                code.map_or_else(|| "with no exit code".to_owned(), |c| format!("exit {c}")),
                step.log
            );
            println!("{}", tail());
            Ok(match code {
                Some(code) => ExitCode::from(u8::try_from(*code).unwrap_or(1)),
                None => ExitCode::FAILURE,
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(id: u64, kind: Kind) -> Event {
        Event {
            v: crate::store::VERSION,
            id: format!("E{id}"),
            at: id,
            branch: None,
            head: None,
            kind,
        }
    }

    fn began(id: u64, item: &str) -> Event {
        event(
            id,
            Kind::DetachedStart {
                item: item.to_owned(),
                call: LAND.to_owned(),
                log: format!("{item}.log"),
            },
        )
    }

    fn ended(id: u64, item: &str, start: u64, code: Option<i32>) -> Event {
        event(
            id,
            Kind::DetachedFinish {
                item: item.to_owned(),
                call: LAND.to_owned(),
                start: format!("E{start}"),
                code,
            },
        )
    }

    /// `E<n>` with `kind`'s fields, on `branch`, as the journal has it.
    fn on(id: u64, branch: &str, kind: serde_json::Value) -> Event {
        let mut line = serde_json::json!({"v": crate::store::VERSION, "id": format!("E{id}"),
            "at": id, "branch": branch, "head": "h"});
        if let (Some(line), serde_json::Value::Object(kind)) = (line.as_object_mut(), kind) {
            line.extend(kind);
        }
        serde_json::from_value(line).unwrap_or_else(|e| panic!("{e}"))
    }

    /// The `detached-start`s read for item `a` in `events`.
    fn read_of(events: &[Event]) -> Vec<String> {
        of_run(events, "a").into_iter().map(|s| s.start).collect()
    }

    /// A step is its run's by where that run began, and first ended: not by
    /// a sub-agent's start, a second start of the run, nor a correction of
    /// an outcome written after the step (ticket 0175).
    #[test]
    fn a_step_stays_its_runs_past_a_childs_start_and_a_late_correction() {
        use serde_json::json;
        let start = |id, branch: &str| {
            on(
                id,
                branch,
                json!({"kind": "start", "item": "a", "worktree": branch}),
            )
        };
        let child = |id| {
            on(
                id,
                "c",
                json!({"kind": "start", "item": "a", "worktree": "c", "parent": "p"}),
            )
        };
        let landed = |id, start: &str| {
            on(
                id,
                "p",
                json!({"kind": "finish", "item": "a", "outcome": "landed", "start": start}),
            )
        };
        let lost = |id, start: &str| {
            on(
                id,
                "p",
                json!({"kind": "outcome-unknown", "item": "a", "start": start, "why": "gone"}),
            )
        };

        // A sub-agent's start, and one that outlives its parent's.
        let mut events = vec![start(1, "p"), began(2, "a"), child(3)];
        assert_eq!(read_of(&events), ["E2"]);
        events.push(landed(4, "E1"));
        assert_eq!(open_starts(&events).len(), 1, "the child's stays open");
        assert_eq!(read_of(&events), ["E2"]);

        // The run's branch started again while it is open.
        assert_eq!(
            read_of(&[start(1, "p"), began(2, "a"), start(3, "p")]),
            ["E2"]
        );

        // A landing no run started, after the run was lost: its real
        // outcome, written later, hides nothing.
        let mut events = vec![start(1, "p"), lost(2, "E1"), began(3, "a")];
        assert_eq!(read_of(&events), ["E3"]);
        events.push(landed(4, "E1"));
        assert_eq!(read_of(&events), ["E3"]);
        // The run's own landing is not read once it ended.
        assert_eq!(
            read_of(&[start(1, "p"), began(2, "a"), landed(3, "E1")]),
            Vec::<String>::new()
        );
        // An older run's correction hides nothing of the open one's.
        let events = [
            start(1, "p"),
            lost(2, "E1"),
            start(3, "q"),
            began(4, "a"),
            landed(5, "E1"),
        ];
        assert_eq!(read_of(&events), ["E4"]);
    }

    /// The owner state's four cases (ticket 0175): a finish is finished
    /// whatever its holder says; a live holder runs, a dead one is gone; no
    /// holder is starting up to the bound and gone past it.
    #[test]
    fn the_owner_state_reads_starting_running_gone_and_finished() {
        let ok = ("E3".to_owned(), Some(0));
        let signal = ("E4".to_owned(), None);
        assert_eq!(
            State::of(Some(&ok), Some(true), 9, 5),
            State::Finished(Some(0))
        );
        assert_eq!(State::of(Some(&signal), None, 0, 5), State::Finished(None));
        assert_eq!(State::of(None, Some(true), 99, 5), State::Running);
        assert_eq!(State::of(None, Some(false), 0, 5), State::Gone);
        assert_eq!(State::of(None, None, 0, 5), State::Starting);
        assert_eq!(State::of(None, None, 5, 5), State::Starting);
        assert_eq!(State::of(None, None, 6, 5), State::Gone);
        let words: Vec<&str> = [
            State::Starting,
            State::Running,
            State::Gone,
            State::Finished(None),
        ]
        .into_iter()
        .map(State::word)
        .collect();
        assert_eq!(words, ["starting", "running", "gone", "finished"]);
    }

    /// A step is open until its own finish, and a later start of the same
    /// item and call takes its place.
    #[test]
    fn a_step_is_open_until_its_finish_or_a_later_start_of_its_item() {
        let events = [began(1, "a"), began(2, "b"), ended(3, "a", 1, Some(0))];
        let open_now: Vec<String> = open(&events).into_iter().map(|s| s.start).collect();
        assert_eq!(open_now, ["E2"]);
        let all = steps(&events);
        assert_eq!(all[0].finish, Some(("E3".to_owned(), Some(0))));

        // `b`'s supervisor died with no finish: its next start replaces it.
        let events = [began(2, "b"), began(4, "b")];
        let open_now: Vec<String> = open(&events).into_iter().map(|s| s.start).collect();
        assert_eq!(open_now, ["E4"]);
        // A finish naming the replaced start closes nothing.
        let events = [began(2, "b"), began(4, "b"), ended(5, "b", 2, None)];
        assert_eq!(open(&events).len(), 1);
    }
}
