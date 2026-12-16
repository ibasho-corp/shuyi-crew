//! `shuyi-crew land`, `floor` and `push-main`: the local merge queue
//! (ticket 3704, `docs/land.md`).
//!
//! The planner's [`land_steps`] says what a landing does; this module does
//! each step in a worktree: it takes the land lock, rebases, runs the
//! project's `land` commands and its checks (each one's exit code read and
//! its output kept in the store), commits what they rewrite, then pushes
//! for the pull request or merges into the local `main`. Every step is a
//! journal event.

use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write as _};
use std::path::{Path, PathBuf};
use std::process::{ExitCode, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use shuyi_crew::cap::{jobs_per_session, with_jobs};
use shuyi_crew_plan::{
    Command, Lock, LockHeld, LockVerdict, PrState, Step, Target, land_steps, releases_on_failure,
    verdict,
};

use crate::config::Config;
use crate::git;
use crate::refs::{self, NotCreated};
use crate::run::{self, ProjectCommand, check_id};
use crate::store::{Kind, LandLock, Store, Writer};

/// The help lines of these subcommands.
pub const HELP: &str = "\
\x20 shuyi-crew land <item> [--every <seconds>] [--wait <seconds>]
                                  land <item>, this branch: take the land
                                  lock (waiting, looking every <seconds>,
                                  10, for at most --wait), rebase, run the
                                  project's land steps and checks, then push
                                  for its pull request or merge into main
  shuyi-crew land --break         free the land ref of a lander gone before
                                  its push (one on another machine)
  shuyi-crew floor push-main <yes|no>
                                  record the user's answer: may the local
                                  main go to origin, once
  shuyi-crew push-main            push the local main to origin, after a yes
";

/// The land lock of a project that lands by pull request, on `origin`.
pub const LAND_REF: &str = "refs/shuyi-crew/land";

/// The one floor question so far.
const PUSH_MAIN: &str = "push-main";

/// How many of a failed step's last lines its error repeats.
const TAIL: usize = 40;

/// Set by Ctrl-C: the landing stops at its next step and lets go of the
/// lock, as a failure does.
static STOPPED: AtomicBool = AtomicBool::new(false);

/// A landing subcommand, its arguments checked.
pub enum Args {
    /// Land `item`.
    Land {
        /// The item.
        item: String,
        /// Seconds between looks at a held lock.
        every: u64,
        /// Seconds to wait at most; `None`, as long as it takes.
        wait: Option<u64>,
    },
    /// Free a land ref taken before its push.
    Break,
    /// Record the floor answer to `push-main`.
    Floor(String),
    /// Push the local `main`.
    PushMain,
}

/// `words` as a landing subcommand: `None` when they are another one, an
/// error when they are this one's, badly.
pub fn parse(words: &[&str]) -> Option<Result<Args, String>> {
    Some(match words {
        ["land", "--break"] => Ok(Args::Break),
        ["land", item, flags @ ..] if !item.starts_with("--") => land_flags(item, flags),
        ["land", ..] => Err("`land` takes an item, or `--break`".to_owned()),
        ["floor", "push-main", answer @ ("yes" | "no")] => Ok(Args::Floor((*answer).to_owned())),
        ["floor", ..] => Err("`floor` takes `push-main yes` or `push-main no`".to_owned()),
        ["push-main"] => Ok(Args::PushMain),
        ["push-main", ..] => Err("`push-main` takes nothing".to_owned()),
        _ => return None,
    })
}

fn land_flags(item: &str, mut flags: &[&str]) -> Result<Args, String> {
    check_id(item)?;
    let (mut every, mut wait) = (10, None);
    // A number of seconds no clock can add (`u64::MAX`) is refused here,
    // so no deadline below overflows.
    let seconds = |flag: &str, n: &str| {
        n.parse::<u64>()
            .ok()
            .filter(|&n| n > 0 && Instant::now().checked_add(Duration::from_secs(n)).is_some())
            .ok_or_else(|| format!("`{flag}` takes whole seconds from 1, not `{n}`"))
    };
    loop {
        flags = match flags {
            [] => {
                return Ok(Args::Land {
                    item: item.to_owned(),
                    every,
                    wait,
                });
            }
            ["--every", n, rest @ ..] => {
                every = seconds("--every", n)?;
                rest
            }
            ["--wait", n, rest @ ..] => {
                wait = Some(seconds("--wait", n)?);
                rest
            }
            [other, ..] => return Err(format!("`land` doesn't take `{other}`")),
        };
    }
}

/// Runs `args` in the worktree `root`, its project's `config` at hand.
pub fn run(root: &Path, config: &Config, args: Args) -> Result<ExitCode, String> {
    let store = Store::open(root)?;
    match args {
        Args::Land { item, every, wait } => land(
            root,
            config,
            &store,
            &item,
            Duration::from_secs(every),
            wait.map(Duration::from_secs),
        ),
        Args::Break => break_ref(root, config, &store),
        Args::Floor(answer) => {
            let event = store.lock()?.append(
                Kind::Floor {
                    question: PUSH_MAIN.to_owned(),
                    answer,
                    // The branch the answer is for: another profile's main
                    // can't use it.
                    target: config.land.main.clone(),
                },
                &Writer::here(root),
            )?;
            println!("{}", event.id);
            Ok(ExitCode::SUCCESS)
        }
        Args::PushMain => push_main(root, config, &store),
    }
}

/// Lands `item`, the branch checked out in `root`.
fn land(
    root: &Path,
    config: &Config,
    store: &Store,
    item: &str,
    every: Duration,
    wait: Option<Duration>,
) -> Result<ExitCode, String> {
    let land = &config.land;
    if land.to == Target::PullRequest && !git::has_remote(root, refs::REMOTE)? {
        return Err(format!(
            "`land.to` is `PullRequest`, which needs an `{}` remote",
            refs::REMOTE
        ));
    }
    let branch = git::branch(root)?;
    if branch == land.main {
        return Err(format!(
            "this is `{}`: land runs on the item's branch",
            land.main
        ));
    }
    if !clean(root)? {
        return Err(
            "the worktree has changes: commit them, or set them aside, before landing".to_owned(),
        );
    }
    let before = git::head(root)?.ok_or("this branch has no commit yet")?;
    // A Ctrl-C reaches the step's command too, which ends, failing the
    // step: the landing then lets go of the lock as for any failure.
    let _ = ctrlc::set_handler(|| STOPPED.store(true, Ordering::SeqCst));

    let steps = land_steps(item, &land.main, &land.plan());
    let mut lander = Lander {
        root,
        config,
        store,
        item,
        branch,
        before,
        onto: String::new(),
        fork: String::new(),
        remote_branch: None,
        held: None,
        adopted: None,
        logs: attempt_folder(&store.dir().join("land").join(item))?,
        mutated: false,
        published: false,
        said: Vec::new(),
        mark: std::cell::Cell::new(std::time::Instant::now()),
        guarded: None,
        at: None,
    };
    for (i, step) in steps.iter().enumerate() {
        let done = if STOPPED.load(Ordering::SeqCst) {
            Err(Failure::new("stopped"))
        } else {
            lander.step(step, every, wait)
        };
        if let Err(failure) = done {
            let releases = releases_on_failure(&steps, i, lander.adopted.is_some());
            return Err(lander.fail(step, &failure, releases));
        }
    }
    let head = lander.at.clone().unwrap_or_default();
    match land.to {
        Target::LocalMain => println!("landed {item} on {} at {head}", land.main),
        Target::PullRequest => println!(
            "pushed {item} ({}) at {head} for its pull request; the land lock is held until it merges or closes",
            lander.branch
        ),
    }
    Ok(ExitCode::SUCCESS)
}

/// What a step that failed says: why, and the output of its command.
struct Failure {
    why: String,
    output: Option<String>,
    /// A push whose outcome isn't known: the branch is kept as pushed.
    uncertain: bool,
}

impl Failure {
    fn new(why: impl Into<String>) -> Self {
        Self {
            why: why.into(),
            output: None,
            uncertain: false,
        }
    }
}

impl From<&str> for Failure {
    fn from(why: &str) -> Self {
        Self::new(why)
    }
}

impl From<String> for Failure {
    fn from(why: String) -> Self {
        Self::new(why)
    }
}

/// The lock a landing holds.
enum Held {
    /// `land.lock`, let go of when dropped.
    File(LandLock),
    /// [`LAND_REF`], at its commit.
    Ref(String),
}

/// A landing in progress.
struct Lander<'a> {
    root: &'a Path,
    config: &'a Config,
    store: &'a Store,
    item: &'a str,
    branch: String,
    /// The branch's commit before the landing.
    before: String,
    /// The commit rebased on, once the rebase has run.
    onto: String,
    /// Where the branch forked from what it is rebased on.
    fork: String,
    /// `origin`'s branch of the item, read at the rebase (a pull request).
    remote_branch: Option<String>,
    held: Option<Held>,
    /// The land ref's commit, when this landing took over its own pushed
    /// lock: put back if its push fails.
    adopted: Option<String>,
    /// The folder this attempt's step outputs are kept in, one an
    /// attempt, so an earlier failure's log stays its own.
    logs: PathBuf,
    /// Whether this landing has begun to change the worktree (it holds the
    /// lock): only then does a failure put it back.
    mutated: bool,
    /// Whether the item is out (pushed, or merged into `main`): nothing
    /// after that puts the branch back.
    published: bool,
    /// What it said already while it waited for the lock, each said once.
    said: Vec<String>,
    /// When the step now running began: the last step's event, or the
    /// lock's take (ticket 3708 journals each step's duration).
    mark: std::cell::Cell<std::time::Instant>,
    /// The commit the guard of reserved ids checked, and what it passed
    /// on: re-checked right before the push or merge (ticket 0036).
    guarded: Option<(String, crate::id::Guarded)>,
    /// The commit published, once pushed or merged.
    at: Option<String>,
}

impl Lander<'_> {
    /// Says `what` on standard error, unless it was said already.
    fn say_once(&mut self, what: String) {
        if !self.said.contains(&what) {
            eprintln!("shuyi-crew: {what}");
            self.said.push(what);
        }
    }

    fn note(&self, kind: Kind) -> Result<(), String> {
        self.store
            .lock()?
            .append(kind, &Writer::here(self.root))
            .map(|_| ())
    }

    fn lock_event(&self, item: &str, lock: Lock, action: &str, why: &str) -> Result<(), String> {
        // The first step's time starts once the lock is the lander's.
        self.mark.set(std::time::Instant::now());
        self.note(Kind::LandLock {
            item: item.to_owned(),
            lock: match lock {
                Lock::Ref => "ref",
                Lock::File => "file",
            }
            .to_owned(),
            action: action.to_owned(),
            why: why.to_owned(),
        })
    }

    fn step_event(
        &self,
        step: Journaled,
        ok: bool,
        code: Option<i32>,
        log: Option<&Path>,
        commit: Option<String>,
        paths: Vec<String>,
    ) -> Result<(), String> {
        let now = std::time::Instant::now();
        let ms = u64::try_from(now.duration_since(self.mark.replace(now)).as_millis())
            .unwrap_or(u64::MAX);
        self.note(Kind::LandStep {
            item: self.item.to_owned(),
            step: step.name().to_owned(),
            ok,
            code,
            log: log.map(|l| l.display().to_string()),
            commit,
            paths,
            ms: Some(ms),
        })
    }

    /// A journal write after the item is published (pushed or merged):
    /// its failure is said, and never turns the publication into a failed
    /// step, which would put back a branch that is out already.
    fn recorded(&self, written: Result<(), String>) {
        if let Err(why) = written {
            eprintln!(
                "shuyi-crew: warning: {} is published, but the journal didn't record it: {why}",
                self.item
            );
        }
    }

    fn step(
        &mut self,
        step: &Step,
        every: Duration,
        wait: Option<Duration>,
    ) -> Result<(), Failure> {
        match step {
            Step::Take { lock, .. } => self.take(*lock, every, wait),
            Step::Rebase { onto, fetch } => self.rebase(onto, *fetch),
            Step::Run(command) => self.command(*command),
            Step::Push => self.push(),
            Step::Merge { into } => self.merge(into),
            Step::Release(_) => {
                self.held = None;
                self.recorded(self.lock_event(self.item, Lock::File, "release", "landed"));
                Ok(())
            }
        }
    }

    /// Takes the lock, waiting while another landing holds it.
    fn take(&mut self, lock: Lock, every: Duration, wait: Option<Duration>) -> Result<(), Failure> {
        let deadline = match wait {
            None => None,
            Some(w) => Some(Instant::now().checked_add(w).ok_or_else(|| {
                Failure::new(format!(
                    "`--wait` of {}s is past what the clock can count",
                    w.as_secs()
                ))
            })?),
        };
        let mut waited = false;
        let mut first = true;
        let mut holder = "another landing".to_owned();
        loop {
            // The first look is at once; every later one only before the
            // deadline, so a waiter past it never starts landing.
            if !first && deadline.is_some_and(|d| Instant::now() >= d) {
                return Err(Failure::new(format!(
                    "gave up waiting for the land lock, held by {holder}"
                )));
            }
            first = false;
            holder = match lock {
                Lock::File => {
                    let me = format!("{} on {}", self.item, self.branch);
                    if let Some(held) = self.store.try_land(&me)? {
                        self.held = Some(Held::File(held));
                        self.lock_event(self.item, lock, "take", "taken")?;
                        return Ok(());
                    }
                    let found = self.store.land_holder();
                    if found.is_empty() {
                        "another landing".to_owned()
                    } else {
                        found
                    }
                }
                Lock::Ref => match self.try_ref(deadline)? {
                    Tried::Taken => return Ok(()),
                    Tried::Again => continue,
                    Tried::Busy(holder) => holder,
                },
            };
            if !waited {
                eprintln!("shuyi-crew: waiting for the land lock, held by {holder}");
                self.lock_event(self.item, lock, "wait", &holder)?;
                waited = true;
            }
            let pause = deadline.map_or(every, |d| {
                d.saturating_duration_since(Instant::now()).min(every)
            });
            sleep(pause)?;
        }
    }

    /// One look at the land ref: taken, freed (look again), or busy. Past
    /// `deadline`, a pushed lock is never taken over.
    fn try_ref(&mut self, deadline: Option<Instant>) -> Result<Tried, String> {
        let me = me();
        let Some(commit) = refs::listed(self.root, LAND_REF)? else {
            // A new push of a branch `land.pr_state` can't be given would
            // be read by `origin` alone: refused before the lock. Its own
            // lock pushed before, taken over below, isn't.
            if self.config.land.pr_state.is_some() && !branch_name(&self.branch) {
                return Err(format!(
                    "`{}` can't be given to `land.pr_state`: a branch that lands by pull request is letters, digits, `.`, `_`, `-` and `/`, not all digits, and doesn't start with `-`",
                    self.branch
                ));
            }
            let record = Record::taken(self.item, &self.branch, &self.config.land.main, &me);
            let commit = refs::commit_with(self.root, &record.message())?;
            return match refs::create(self.root, LAND_REF, &commit) {
                Ok(()) => {
                    self.held = Some(Held::Ref(commit));
                    self.lock_event(self.item, Lock::Ref, "take", "taken")?;
                    Ok(Tried::Taken)
                }
                Err(NotCreated::Lost { .. }) => Ok(Tried::Again),
                Err(NotCreated::Refused(why)) => Err(format!("can't take {LAND_REF}: {why}")),
            };
        };
        let Some(record) = refs::message(self.root, LAND_REF, &commit)
            .as_deref()
            .and_then(Record::parse)
        else {
            return Ok(Tried::Busy(format!(
                "{LAND_REF} at {commit}, which isn't a land lock this program reads"
            )));
        };
        // Its own item, on its own branch, landing on the same main: a
        // profile naming another main can't take over a push made for this
        // one.
        let mine = record.item == self.item
            && record.branch == self.branch
            && record.main == self.config.land.main;
        match verdict(self.see(&record, &me, deadline), mine) {
            LockVerdict::Wait => Ok(Tried::Busy(record.describe())),
            // Stopped (Ctrl-C) since the look: nothing is let go of.
            LockVerdict::Free(_) if STOPPED.load(Ordering::SeqCst) => {
                Ok(Tried::Busy(record.describe()))
            }
            LockVerdict::Free(freed) => {
                // Refused (offline), or moved since it was read: look again
                // after the pause, never at once, so a refusal never spins.
                if let Err(why) = refs::delete(self.root, LAND_REF, &commit) {
                    return Ok(Tried::Busy(format!(
                        "{}, {} but not let go of: {why}",
                        record.describe(),
                        freed.word()
                    )));
                }
                eprintln!(
                    "shuyi-crew: let go of the land lock of {}: {}",
                    record.item,
                    freed.word()
                );
                self.lock_event(&record.item, Lock::Ref, "release", freed.word())?;
                Ok(Tried::Again)
            }
            // The look (the project's `land.pr_state`) may have taken
            // the rest of `--wait`: no landing starts past it.
            LockVerdict::Adopt if deadline.is_some_and(|d| Instant::now() >= d) => {
                Ok(Tried::Busy(record.describe()))
            }
            LockVerdict::Adopt => {
                // Say who takes it over before any work, by compare-and-swap,
                // so two landings of the item never both do; the record it
                // replaces is put back if this landing fails.
                let adopting = Record {
                    adopter: Some(me),
                    ..record.clone()
                };
                let new = refs::commit_with(self.root, &adopting.message())?;
                if let Err(why) = refs::replace(self.root, LAND_REF, &commit, &new) {
                    // The update may have reached `origin` all the same: the
                    // ref says whether it is this landing's now.
                    match refs::listed(self.root, LAND_REF) {
                        Ok(Some(now)) if now == new => {}
                        Ok(_) => {
                            return Ok(Tried::Busy(format!(
                                "{}, not taken over: {why}",
                                record.describe()
                            )));
                        }
                        Err(read) => {
                            return Err(format!(
                                "taking over {LAND_REF} may or may not have reached {}: {why}; it can't be read: {read}",
                                refs::REMOTE
                            ));
                        }
                    }
                }
                self.held = Some(Held::Ref(new));
                self.adopted = Some(commit);
                self.lock_event(self.item, Lock::Ref, "take", "adopted")?;
                Ok(Tried::Taken)
            }
        }
    }

    /// What this lander sees of the land ref `record`.
    fn see(&mut self, record: &Record, me: &Me, deadline: Option<Instant>) -> LockHeld {
        match &record.pushed {
            None => {
                let here = record.host == me.host;
                LockHeld::Taken {
                    here,
                    alive: !here || alive(record.pid, record.started),
                }
            }
            Some(pushed) => {
                // Its own main, whatever this lander's profile names.
                let main = &record.main;
                let merged = fetch_main(self.root, main).is_ok()
                    && merged(self.root, &format!("origin/{main}"), pushed);
                let pr = self.pr_state(record, deadline);
                // The branch gone is read only when the project's command
                // doesn't say: an open pull request's branch may be gone.
                let closed = !merged
                    && pr == PrState::Unnamed
                    && matches!(
                        refs::listed(self.root, &format!("refs/heads/{}", record.branch)),
                        Ok(None)
                    );
                if pr == PrState::Merged && !merged {
                    self.say_once(format!(
                        "{}'s pull request is merged, but {}'s `{main}` doesn't have its recorded push ({}): the merge was of an earlier push, so the land lock is kept until this one lands",
                        record.item,
                        refs::REMOTE,
                        pushed.head
                    ));
                }
                let adopting = record
                    .adopter
                    .as_ref()
                    .is_some_and(|a| a.host != me.host || alive(a.pid, a.started));
                LockHeld::Pushed {
                    merged,
                    closed,
                    pr,
                    adopting,
                }
            }
        }
    }

    /// What the project's `land.pr_state` says of `record`'s pull request:
    /// [`PrState::Unnamed`] without it, and [`PrState::Unread`], said once,
    /// when it fails, prints another word, or isn't done by `deadline` or
    /// within [`PR_STATE_TIME`] (it is stopped then).
    fn pr_state(&mut self, record: &Record, deadline: Option<Instant>) -> PrState {
        let Some(line) = &self.config.land.pr_state else {
            return PrState::Unnamed;
        };
        // The branch comes from `origin`: one the shell would read as more
        // than a name never reaches it. Such a push (made before the
        // project named `pr_state`) is read as without it, by `origin`
        // alone, so it never holds the queue for good.
        if !branch_name(&record.branch) {
            self.say_once(format!(
                "`land.pr_state` isn't run for the branch `{}`, which isn't a plain branch name: its lock is read by {} alone",
                record.branch,
                refs::REMOTE
            ));
            return PrState::Unnamed;
        }
        let command = ProjectCommand::new(
            "land.pr_state",
            line,
            &[("{branch}", record.branch.as_str())],
        );
        let limit = Instant::now() + PR_STATE_TIME;
        let limit = deadline.map_or(limit, |d| d.min(limit));
        let answer = capture(self.root, &command, None, None, Some(limit)).and_then(|ran| {
            // An answer that came after its limit (its output read in the
            // grace) is never used: the look was over.
            if Instant::now() >= limit {
                return Err(format!("{} answered after its time was up", command.name()));
            }
            if STOPPED.load(Ordering::SeqCst) {
                return Err(format!("{}: stopped", command.name()));
            }
            if !ran.status.success() {
                return Err(format!("{} {}", command.name(), exited(ran.status)));
            }
            // A prefix of its answer is no answer: `closed` read before
            // more output came would free a lock it never said to.
            if !ran.complete {
                return Err(format!(
                    "{} printed more than {BOUNDED_OUTPUT} bytes, or ended while something it started still held its output",
                    command.name()
                ));
            }
            let out = String::from_utf8_lossy(&ran.stdout).into_owned();
            pr_word(&out).ok_or_else(|| {
                format!(
                    "{} printed `{}`, not `open`, `merged` or `closed`",
                    command.name(),
                    out.trim()
                )
            })
        });
        match answer {
            Ok(pr) => pr,
            Err(why) => {
                self.say_once(format!("{why}: the land lock is kept"));
                PrState::Unread
            }
        }
    }

    /// Rebases the branch on `onto`, a conflict the project calls
    /// mechanical taken from `onto`.
    fn rebase(&mut self, onto: &str, fetch: bool) -> Result<(), Failure> {
        // Looked at again now the lock is held: a change made while it
        // waited is the user's, and a failure's cleanup would take it.
        if !clean(self.root)? {
            return Err(Failure::new(
                "the worktree changed while the landing waited for the lock: commit the change, or set it aside, then land again",
            ));
        }
        // A commit made while it waited would be lost by a failure's reset
        // to where the branch was before: the landing starts again instead.
        let branch = git::branch(self.root)?;
        let head = git::head(self.root)?.unwrap_or_default();
        if branch != self.branch || head != self.before {
            return Err(Failure::new(format!(
                "the branch moved while the landing waited for the lock (now `{branch}` at {head}): land again"
            )));
        }
        self.mutated = true;
        let main = &self.config.land.main;
        if fetch {
            fetch_main(self.root, main)?;
            self.remote_branch = refs::listed(self.root, &format!("refs/heads/{}", self.branch))?;
            if let Some(remote) = &self.remote_branch
                && !is_ancestor(self.root, remote, &self.before)
            {
                return Err(Failure::new(format!(
                    "`{}` on {} is at {remote}, which this branch doesn't have: bring it in first",
                    self.branch,
                    refs::REMOTE
                )));
            }
        }
        self.onto = git::text(
            self.root,
            &["rev-parse", "--verify", &format!("{onto}^{{commit}}")],
        )?;
        self.fork = git::text(self.root, &["merge-base", &self.before, &self.onto])?;
        let mut taken = Vec::new();
        if self.fork != self.onto {
            eprintln!("shuyi-crew: rebasing {} on {onto}", self.branch);
            let mut out = rebase(self.root, &["rebase", "--no-autosquash", &self.onto])?;
            while !out.status.success() {
                let conflicted = conflicted(self.root)?;
                if conflicted.is_empty() {
                    abort_rebase(self.root);
                    return Err(Failure::new(format!(
                        "the rebase on {onto} failed: {}",
                        git::reason(&out)
                    )));
                }
                let mechanical = self.mechanical(&conflicted)?;
                let left: Vec<&String> = conflicted
                    .iter()
                    .filter(|p| !mechanical.contains(p))
                    .collect();
                if !left.is_empty() {
                    abort_rebase(self.root);
                    let list = left
                        .iter()
                        .map(|p| p.as_str())
                        .collect::<Vec<_>>()
                        .join(", ");
                    let _ = self.step_event(Journaled::Rebase, false, None, None, None, Vec::new());
                    return Err(Failure::new(match self.config.land.mechanical {
                        Some(_) => format!(
                            "the rebase on {onto} conflicts in {list}, which `land.mechanical` doesn't take from {main}"
                        ),
                        None => format!(
                            "the rebase on {onto} conflicts in {list} (no `land.mechanical` takes a conflict from {main})"
                        ),
                    }));
                }
                for path in &conflicted {
                    let ours = git::run(self.root, &["checkout", "--ours", "--", path])?;
                    if ours.status.success() {
                        git::text(self.root, &["add", "--", path])?;
                    } else {
                        // `main` deleted it: the deletion is staged.
                        git::text(self.root, &["rm", "--quiet", "--force", "--", path])?;
                    }
                }
                taken.extend(conflicted);
                let nothing = git::run(self.root, &["diff", "--cached", "--quiet"])?;
                out = if nothing.status.success() {
                    rebase(self.root, &["rebase", "--skip"])?
                } else {
                    rebase(self.root, &["rebase", "--continue"])?
                };
            }
        }
        taken.sort();
        taken.dedup();
        let head = git::head(self.root)?;
        self.step_event(Journaled::Rebase, true, None, None, head, taken)?;
        Ok(())
    }

    /// Which of `conflicted` the project's `land.mechanical` takes from
    /// `main`; none without it.
    fn mechanical(&self, conflicted: &[String]) -> Result<Vec<String>, Failure> {
        let Some(line) = &self.config.land.mechanical else {
            return Ok(Vec::new());
        };
        let command = ProjectCommand::new(
            "land.mechanical",
            &with_jobs(line, jobs()),
            &self.placeholders(),
        );
        let input = conflicted.join("\n") + "\n";
        let ran = capture(self.root, &command, Some(&input), None, None).and_then(|ran| {
            if ran.status.success() {
                String::from_utf8(ran.stdout)
                    .map_err(|e| format!("{} printed output that isn't UTF-8: {e}", command.name()))
            } else {
                Err(format!("{} {}", command.name(), exited(ran.status)))
            }
        });
        match ran {
            Ok(out) => Ok(out
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(str::to_owned)
                .collect()),
            Err(why) => {
                abort_rebase(self.root);
                Err(Failure::new(why))
            }
        }
    }

    fn placeholders(&self) -> [(&'static str, &str); 4] {
        [
            ("{item}", self.item),
            ("{onto}", &self.onto),
            ("{fork}", &self.fork),
            ("{before}", &self.before),
        ]
    }

    /// The guard of reserved ids, before the checks (ticket 0034): each
    /// id the branch adds over what it was rebased on is reserved for it.
    /// A project without `ids` lands as before. The commit it checked,
    /// and the reservations it passed on, are kept for [`Self::ids_publish`].
    fn ids_guard(&mut self) -> Result<(), Failure> {
        if self.config.ids.is_none() {
            return Ok(());
        }
        eprintln!("shuyi-crew: ids: each new id reserved for {}", self.branch);
        let head = git::head(self.root)?.ok_or("no HEAD")?;
        match crate::id::guard(self.root, self.config, &self.onto) {
            Ok(guarded) => {
                for warning in &guarded.warnings {
                    eprintln!("shuyi-crew: warning: {warning}");
                }
                self.step_event(Journaled::Ids, true, None, None, None, Vec::new())?;
                self.guarded = Some((head, guarded));
                Ok(())
            }
            Err(errors) => {
                self.step_event(Journaled::Ids, false, None, None, None, Vec::new())?;
                Err(Failure {
                    why: "a new id isn't reserved for this branch (`shuyi-crew id reserve`, \
                          docs/ids.md)"
                        .to_owned(),
                    output: Some(errors),
                    uncertain: false,
                })
            }
        }
    }

    /// Right before the push or merge, before anything is published
    /// (ticket 0036): `HEAD` is still the commit the guard checked (after
    /// it only the checks run, and they commit nothing, so any move is a
    /// check that rewrote the branch), and each reservation the guard
    /// passed on still names this branch. A project without `ids` lands as
    /// before. Gives the commit to publish: the one the guard checked,
    /// never `HEAD` read again, which another writer could move meanwhile;
    /// `HEAD` itself without `ids`.
    fn ids_publish(&self) -> Result<String, Failure> {
        if self.config.ids.is_none() {
            return Ok(git::head(self.root)?.ok_or("no HEAD")?);
        }
        let refused = |why: String, output: Option<String>| {
            self.step_event(Journaled::Ids, false, None, None, None, Vec::new())?;
            Err(Failure {
                why,
                output,
                uncertain: false,
            })
        };
        let Some((checked, guarded)) = &self.guarded else {
            return refused(
                "the guard of reserved ids didn't run before the publication".to_owned(),
                None,
            );
        };
        let head = git::head(self.root)?.ok_or("no HEAD")?;
        if head != *checked {
            return refused(
                format!(
                    "HEAD moved after the guard of reserved ids, from {checked} to {head}: a \
                     check rewrote the branch, and land publishes only the commit the guard \
                     checked"
                ),
                None,
            );
        }
        eprintln!(
            "shuyi-crew: ids: each new id still reserved for {}",
            self.branch
        );
        if let Err(errors) = crate::id::still_reserved(self.root, self.config, guarded) {
            return refused(
                "a new id's reservation is no longer this branch's (docs/ids.md)".to_owned(),
                Some(errors),
            );
        }
        self.step_event(Journaled::Ids, true, None, None, None, Vec::new())?;
        Ok(checked.clone())
    }

    /// Runs one of the project's commands, then commits what it rewrote.
    fn command(&mut self, command: Command) -> Result<(), Failure> {
        if matches!(command, Command::Checks | Command::ProjectChecks) {
            self.ids_guard()?;
        }
        let name = command.name();
        let step = Journaled::from(command);
        let jobs = jobs();
        let lines: Vec<ProjectCommand> = match self.config.land.line(command) {
            Some(line) => vec![ProjectCommand::new(
                &format!("land.{name}"),
                &with_jobs(line, jobs),
                &self.placeholders(),
            )],
            None => self
                .config
                .commands
                .checks
                .iter()
                .enumerate()
                .map(|(i, line)| {
                    ProjectCommand::new(
                        &format!("commands.checks[{i}]"),
                        &with_jobs(line, jobs),
                        &self.placeholders(),
                    )
                })
                .collect(),
        };
        let log = self.logs.join(format!("{name}.log"));
        fs::write(&log, "").map_err(|e| format!("{}: {e}", log.display()))?;
        let mut code = None;
        for command in &lines {
            eprintln!("shuyi-crew: {name}: {}", command.line);
            let ran = capture(self.root, command, None, Some(&log), None)?;
            code = ran.status.code();
            if !ran.status.success() {
                self.step_event(step, false, code, Some(&log), None, Vec::new())?;
                return Err(Failure {
                    why: format!("{} {}", command.name(), exited(ran.status)),
                    output: Some(String::from_utf8_lossy(&ran.all).into_owned()),
                    uncertain: false,
                });
            }
        }
        let commit = if command.commits() {
            self.commit(name)?
        } else {
            None
        };
        self.step_event(step, true, code, Some(&log), commit, Vec::new())?;
        Ok(())
    }

    /// Commits whatever the worktree holds now, if anything: the commit.
    fn commit(&self, step: &str) -> Result<Option<String>, String> {
        git::text(self.root, &["add", "--all"])?;
        if git::run(self.root, &["diff", "--cached", "--quiet"])?
            .status
            .success()
        {
            return Ok(None);
        }
        let message = format!("shuyi-crew land {}: {step}", self.item);
        git::text(self.root, &["commit", "--quiet", "-m", &message])?;
        git::head(self.root)
    }

    /// Pushes the branch for its pull request and the land ref's pushed
    /// record in one atomic update, each leased on what this landing last
    /// saw: both reach `origin`, or neither does, so no lander ever sees a
    /// pushed lock without its branch, or a branch out of the queue.
    fn push(&mut self) -> Result<(), Failure> {
        let head = self.ids_publish()?;
        let tree = git::text(self.root, &["rev-parse", &format!("{head}^{{tree}}")])?;
        let Some(Held::Ref(old)) = &self.held else {
            return Err(Failure::new("the land ref isn't held"));
        };
        let old = old.clone();
        let record = Record {
            pushed: Some(Pushed {
                base: self.onto.clone(),
                head: head.clone(),
                tree,
            }),
            ..Record::taken(self.item, &self.branch, &self.config.land.main, &me())
        };
        let new = refs::commit_with(self.root, &record.message())?;
        eprintln!("shuyi-crew: pushing {}", self.branch);
        let branch = format!("refs/heads/{}", self.branch);
        let pushed = git::run(
            self.root,
            &[
                "push",
                "--quiet",
                "--atomic",
                &format!("--force-with-lease={LAND_REF}:{old}"),
                &format!(
                    "--force-with-lease={branch}:{}",
                    self.remote_branch.as_deref().unwrap_or("")
                ),
                refs::REMOTE,
                &format!("{new}:{LAND_REF}"),
                &format!("{head}:{branch}"),
            ],
        );
        // A push that timed out is one that reports a failure: it may have
        // reached `origin` (ticket 0024).
        let (success, code, reason) = match &pushed {
            Ok(out) => (out.status.success(), out.status.code(), git::reason(out)),
            Err(e) if shuyi_crew::deadline::is_timed_out(e) => (false, None, e.clone()),
            Err(e) => return Err(e.clone().into()),
        };
        // A push that reports a failure may have reached `origin` all the
        // same. Only the land ref still at `old` proves it didn't: at `new`,
        // it did; gone or another's (freed after a merge, say), the branch on
        // `origin` says whether it did; and anything else is unknown, the
        // branch kept as pushed. The release leases on `old`, so it never
        // deletes a lock the push did write.
        if !success {
            let failed = |this: &Self| {
                let _ = this.step_event(Journaled::Push, false, code, None, None, Vec::new());
            };
            let reached = match refs::listed(self.root, LAND_REF) {
                Ok(Some(now)) if now == new => Some(true),
                Ok(Some(now)) if now == old => Some(false),
                // The branch at the pushed commit is evidence only when it
                // wasn't there already (a rerun that added nothing).
                _ if self.remote_branch.as_deref() == Some(head.as_str()) => None,
                _ => match refs::listed(self.root, &branch) {
                    Ok(Some(now)) if now == head => Some(true),
                    _ => None,
                },
            };
            match reached {
                Some(true) => {}
                Some(false) => {
                    failed(self);
                    return Err(Failure::new(format!(
                        "the push of {} failed: {reason}",
                        self.branch
                    )));
                }
                None => {
                    failed(self);
                    return Err(Failure {
                        why: format!(
                            "the push of {} may or may not have reached {}: {reason}. \
                             Compare {}'s `{}` and {LAND_REF} with {head} before landing again",
                            self.branch,
                            refs::REMOTE,
                            refs::REMOTE,
                            self.branch
                        ),
                        output: None,
                        uncertain: true,
                    });
                }
            }
        }
        self.published = true;
        self.at = Some(head.clone());
        self.held = Some(Held::Ref(new));
        self.adopted = None;
        self.recorded(self.step_event(Journaled::Push, true, None, None, Some(head), Vec::new()));
        Ok(())
    }

    /// Fast-forwards the local `into` to the branch, in the worktree that
    /// has it checked out, if one does.
    fn merge(&mut self, into: &str) -> Result<(), Failure> {
        let head = self.ids_publish()?;
        let name = format!("refs/heads/{into}");
        let old = git::text(self.root, &["rev-parse", "--verify", &name])?;
        if old != self.onto {
            return Err(Failure::new(format!(
                "`{into}` moved during the landing, from {} to {old}, outside the queue",
                self.onto
            )));
        }
        let worktree = checked_out(self.root, &name)?;
        {
            // The journal's lock, which `push-main` holds while it reads
            // `into`, so it never reads a move half made.
            let _journal = self.store.lock()?;
            match &worktree {
                None => {
                    // Only `into` moves, by compare-and-swap.
                    git::text(self.root, &["update-ref", &name, &head, &old])?;
                }
                Some(worktree) => move_checked_out(
                    self.root,
                    Path::new(worktree),
                    &name,
                    &old,
                    &head,
                )
                .map_err(|why| {
                    Failure::new(format!(
                        "the worktree that has `{into}` checked out ({worktree}) can't take the item: {why}; `{into}` is left as it was"
                    ))
                })?,
            }
        }
        self.published = true;
        self.at = Some(head.clone());
        self.recorded(self.step_event(Journaled::Merge, true, None, None, Some(head), Vec::new()));
        Ok(())
    }

    /// After `step` failed: the branch back where it was, and the lock let
    /// go of when `releases`. The error to print.
    fn fail(mut self, step: &Step, failure: &Failure, releases: bool) -> String {
        // A worktree switched to another branch meanwhile is the user's:
        // it is never reset.
        let switched = git::branch(self.root).ok().as_deref() != Some(self.branch.as_str());
        let rolls_back = self.mutated && !self.published && !failure.uncertain && !switched;
        let mut rolled = Ok(());
        if rolls_back {
            // Only this landing, holding the lock, changed the worktree,
            // which was clean when the lock was taken: the branch goes
            // back, and the untracked files a step left (never ignored
            // ones) go.
            abort_rebase(self.root);
            rolled = git::run(self.root, &["reset", "--quiet", "--hard", &self.before]).and_then(
                |out| {
                    if out.status.success() {
                        Ok(())
                    } else {
                        Err(git::reason(&out))
                    }
                },
            );
            if rolled.is_ok() {
                let _ = git::run(self.root, &["clean", "--quiet", "--force", "-d"]);
            }
        }
        let name = match step {
            Step::Take { .. } => "take the land lock",
            Step::Rebase { .. } => "rebase",
            Step::Run(command) => command.name(),
            Step::Push => "push",
            Step::Merge { .. } => "merge",
            Step::Release(_) => "release",
        };
        let mut out = format!("landing {} failed at {name}: {}", self.item, failure.why);
        if let Some(output) = &failure.output {
            let lines: Vec<&str> = output.lines().collect();
            let from = lines.len().saturating_sub(TAIL);
            let _ = write!(
                out,
                "\n--- its output, the last {} lines ---",
                lines.len() - from
            );
            for line in &lines[from..] {
                let _ = write!(out, "\n{line}");
            }
            let _ = write!(out, "\n---");
        }
        let head = match git::head(self.root) {
            Ok(head) => head.unwrap_or_default(),
            Err(e) => format!("a commit git can't say ({e})"),
        };
        if self.published {
            let _ = write!(
                out,
                "\nthe item is out already, at {head}: the branch is kept as it is"
            );
        } else if failure.uncertain {
            let _ = write!(out, "\nthe branch is kept at {head}, as pushed or not");
        } else if !self.mutated {
            let _ = write!(out, "\nnothing was changed");
        } else if switched {
            let _ = write!(
                out,
                "\nthe worktree is on another branch now: it is left as it is, and `{}` wasn't put back (it was at {})",
                self.branch, self.before
            );
        } else if let Err(why) = &rolled {
            let _ = write!(
                out,
                "\nthe branch could NOT be put back at {} ({why}): repair the worktree before landing again",
                self.before
            );
        } else {
            let _ = write!(out, "\nthe branch is back at {}", self.before);
        }
        let why = format!("failed at {name}");
        match self.held.take() {
            None => {}
            Some(Held::File(lock)) => {
                drop(lock);
                let _ = self.lock_event(self.item, Lock::File, "release", &why);
                let _ = write!(out, "; the land lock is let go of");
            }
            Some(Held::Ref(commit)) if releases => {
                match refs::delete(self.root, LAND_REF, &commit) {
                    Ok(()) => {
                        let _ = self.lock_event(self.item, Lock::Ref, "release", &why);
                        let _ = write!(out, "; the land lock is let go of");
                    }
                    Err(e) => {
                        let _ = write!(out, "; the land lock couldn't be let go of: {e}");
                    }
                }
            }
            Some(Held::Ref(commit)) => match &self.adopted {
                // Taken over from an earlier push of this item: that push's
                // record is put back, and holds the lock.
                Some(earlier) => out.push_str(&restore(self.root, &commit, earlier)),
                None => {
                    let _ = write!(
                        out,
                        "; the land lock is kept until its pull request merges or closes"
                    );
                }
            },
        }
        out
    }
}

/// After a failed landing that took over its own earlier push's lock:
/// that push's record, `earlier`, put back in place of this landing's
/// `adopting` one, by compare-and-swap. What the failure's message says of
/// it.
///
/// A swap that reports an error may have reached `origin` all the same:
/// the ref, read again, says where the lock is. Only a lock still at
/// `adopting` gets a command, leased on `adopting`, so it never replaces a
/// record another landing wrote meanwhile (after `land --break`, say).
fn restore(root: &Path, adopting: &str, earlier: &str) -> String {
    let back = "; the earlier push's record is back on the land lock, which it holds until its pull request merges or closes";
    let why = match refs::replace(root, LAND_REF, adopting, earlier) {
        Ok(()) => return back.to_owned(),
        Err(why) => why,
    };
    let command = format!(
        "git push --no-verify --force-with-lease={LAND_REF}:{adopting} {} {earlier}:{LAND_REF}",
        refs::REMOTE
    );
    match refs::listed(root, LAND_REF) {
        Ok(Some(now)) if now == earlier => back.to_owned(),
        Ok(Some(now)) if now == adopting => format!(
            "; the earlier push's record could NOT be put back on the land lock ({why}): \
             the lock still names this landing, which is gone, as its adopter, at {adopting}. \
             Put the earlier record back with `{command}`"
        ),
        Ok(Some(now)) => {
            let holder = refs::message(root, LAND_REF, &now)
                .as_deref()
                .and_then(Record::parse)
                .map_or_else(
                    || "a record this program doesn't read".to_owned(),
                    |r| r.holder(),
                );
            format!(
                "; the earlier push's record wasn't put back ({why}): the land lock moved meanwhile, \
                 and is held by {holder}, at {now}; that record isn't this landing's to replace"
            )
        }
        Ok(None) => format!(
            "; the earlier push's record wasn't put back ({why}): the land lock was let go of meanwhile, \
             and no landing holds it"
        ),
        Err(read) => format!(
            "; whether the earlier push's record is back on the land lock is unknown ({why}), \
             and {LAND_REF} can't be read ({read}). If it is still at {adopting}, this landing's \
             takeover, put the earlier record back with `{command}`; at any other commit, it isn't \
             this landing's to replace"
        ),
    }
}

/// The state `out`, a `land.pr_state`'s output, says: one word, any case.
fn pr_word(out: &str) -> Option<PrState> {
    match out.trim().to_ascii_lowercase().as_str() {
        "open" => Some(PrState::Open),
        "merged" => Some(PrState::Merged),
        "closed" => Some(PrState::Closed),
        _ => None,
    }
}

/// Whether `branch` is a plain branch name, which a shell reads as one
/// word, and a host's tool as a branch: not all digits, which `gh pr view`
/// would read as another pull request's number.
fn branch_name(branch: &str) -> bool {
    !branch.is_empty()
        && !branch.starts_with('-')
        && !branch.chars().all(|c| c.is_ascii_digit())
        && branch
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/'))
}

/// Whether the worktree has no change and no untracked file, whatever the
/// user's `status.showUntrackedFiles` says: a failure's cleanup removes the
/// untracked files, so none may be there when the landing starts.
fn clean(root: &Path) -> Result<bool, String> {
    git::text(root, &["status", "--porcelain", "--untracked-files=all"]).map(|s| s.is_empty())
}

/// Moves `name` (a full ref) from `old` to `new` when `worktree` has it
/// checked out, its index and files following as a fast-forward takes
/// them (its own changes kept, or the move refused, before anything
/// changes; an ignored file at a path the item adds is overwritten, as a
/// fast-forward does).
///
/// Git's own lock on the worktree's index, `index.lock`, is held from
/// before its branch is read until the index is written, so no checkout,
/// merge or reset can run there meanwhile: the files moved are always
/// `name`'s, and only `name` moves, by compare-and-swap. A worktree that is
/// on another branch by then is left alone. A failure before `name` moves
/// changes nothing; once it has, the item is on `name`, and a failure to
/// write the index is said, never undone.
fn move_checked_out(
    root: &Path,
    worktree: &Path,
    name: &str,
    old: &str,
    new: &str,
) -> Result<(), String> {
    let git_dir = PathBuf::from(git::text(
        worktree,
        &["rev-parse", "--path-format=absolute", "--git-dir"],
    )?);
    let index = git_dir.join("index");
    let lock = git_dir.join("index.lock");
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&lock)
        .map_err(|e| {
            format!(
                "{}: {e} (another git command runs there; land again once it is done)",
                lock.display()
            )
        })?;
    // Let go of git's lock however this ends, unless the new index was
    // renamed into place.
    let mut held = IndexLock(&lock, false);
    match fs::read(&index) {
        Ok(bytes) => file
            .write_all(&bytes)
            .map_err(|e| format!("{}: {e}", lock.display()))?,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", index.display())),
    }
    drop(file);
    let on = git::text(worktree, &["symbolic-ref", "--quiet", "HEAD"]).ok();
    if on.as_deref() != Some(name) {
        // On another branch now: only `name` moves.
        return git::text(root, &["update-ref", name, new, old]).map(|_| ());
    }
    with_index(worktree, &lock, &["read-tree", "-m", "-u", old, new])?;
    // `git switch` lets go of `index.lock` before it writes `HEAD`: a switch
    // that took the lock first may still be writing it. Looked at again,
    // `HEAD` elsewhere puts the files back and leaves the worktree alone.
    let still = git::text(worktree, &["symbolic-ref", "--quiet", "HEAD"]).ok();
    let moved = git::text(root, &["update-ref", name, new, old]);
    if still.as_deref() != Some(name) || moved.is_err() {
        let back = restored(with_index(
            worktree,
            &lock,
            &["read-tree", "-m", "-u", new, old],
        ));
        return match moved {
            Err(why) => Err(format!("{why}{back}")),
            Ok(_) if back.is_empty() => Ok(()),
            Ok(_) => {
                eprintln!(
                    "shuyi-crew: warning: the worktree switched branch during the move{back}"
                );
                Ok(())
            }
        };
    }
    match fs::rename(&lock, &index) {
        Ok(()) => held.1 = true,
        Err(e) => eprintln!(
            "shuyi-crew: warning: {name} moved to the item, but its worktree's index wasn't written ({e}): run `git reset` there"
        ),
    }
    // A switch git began before this landing took the lock, and that writes
    // `HEAD` only now, can't be kept out: no lock of git's covers `HEAD` and
    // the index together. Said, if it happened.
    if git::text(worktree, &["symbolic-ref", "--quiet", "HEAD"])
        .ok()
        .as_deref()
        != Some(name)
    {
        eprintln!(
            "shuyi-crew: warning: the worktree that had {name} checked out ({}) switched branch as the landing moved it: its index and files may hold the item's changes; check `git status` there",
            worktree.display()
        );
    }
    Ok(())
}

/// What an error adds about putting a worktree's files back: nothing when
/// they went back, else that they didn't and where to look.
fn restored(back: Result<(), String>) -> String {
    match back {
        Ok(()) => String::new(),
        Err(e) => format!(
            "; and its files could NOT be put back ({e}): some may be at the item, check `git status` there"
        ),
    }
}

/// Git's `index.lock` this program made, removed when dropped unless it
/// was renamed into place (`.1`).
struct IndexLock<'a>(&'a Path, bool);

impl Drop for IndexLock<'_> {
    fn drop(&mut self) {
        if !self.1 {
            let _ = fs::remove_file(self.0);
        }
    }
}

/// Runs `git args` in `worktree` on the index file `index`.
fn with_index(worktree: &Path, index: &Path, args: &[&str]) -> Result<(), String> {
    let out = git::finish(
        git::command(worktree)
            .args(args)
            .env("GIT_INDEX_FILE", index),
        args,
    )?;
    if out.status.success() {
        Ok(())
    } else {
        Err(format!(
            "`git {}` failed: {}",
            args.join(" "),
            git::reason(&out)
        ))
    }
}

/// A new folder under `under` for this attempt's logs, made exclusively
/// (`<secs>-<pid>`, then `-2`, `-3`... while one exists), so no attempt
/// ever writes into another's.
fn attempt_folder(under: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(under).map_err(|e| format!("{}: {e}", under.display()))?;
    let stem = format!(
        "{}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
        std::process::id()
    );
    for n in 1..=1000 {
        let name = if n == 1 {
            stem.clone()
        } else {
            format!("{stem}-{n}")
        };
        let path = under.join(name);
        match fs::create_dir(&path) {
            Ok(()) => return Ok(path),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Err(format!(
        "{}: no free folder for this attempt's logs",
        under.display()
    ))
}

/// What one look at the land ref found.
enum Tried {
    Taken,
    Again,
    Busy(String),
}

/// Sleeps `pause`, waking early on Ctrl-C.
fn sleep(pause: Duration) -> Result<(), Failure> {
    let start = Instant::now();
    while start.elapsed() < pause {
        if STOPPED.load(Ordering::SeqCst) {
            return Err(Failure::new("stopped while waiting for the land lock"));
        }
        std::thread::sleep(Duration::from_millis(100).min(pause.saturating_sub(start.elapsed())));
    }
    Ok(())
}

/// Runs a git rebase command, no editor opened.
fn rebase(root: &Path, args: &[&str]) -> Result<Output, String> {
    // `rebase.updateRefs` would move other branches at the item's commits,
    // which a failure doesn't put back: off, whatever the user's config.
    git::finish(
        git::command(root)
            .args(["-c", "rebase.updateRefs=false"])
            .args(args)
            .env("GIT_EDITOR", "true"),
        args,
    )
}

/// Ends a rebase in progress, if any, the branch as it was.
fn abort_rebase(root: &Path) {
    let _ = git::run(root, &["rebase", "--abort"]);
}

/// The paths a stopped rebase conflicts in.
fn conflicted(root: &Path) -> Result<Vec<String>, String> {
    let out = git::text(root, &["diff", "--name-only", "--diff-filter=U", "-z"])?;
    Ok(out
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect())
}

/// Whether `a` is an ancestor of `b` (or is `b`).
fn is_ancestor(root: &Path, a: &str, b: &str) -> bool {
    git::run(root, &["merge-base", "--is-ancestor", a, b]).is_ok_and(|o| o.status.success())
}

/// Fetches `origin`'s `main` into `origin/<main>`.
fn fetch_main(root: &Path, main: &str) -> Result<(), String> {
    let spec = format!("+refs/heads/{main}:refs/remotes/{}/{main}", refs::REMOTE);
    git::text(
        root,
        &["fetch", "--quiet", "--no-tags", refs::REMOTE, &spec],
    )
    .map(|_| ())
}

/// Whether `main` has what `pushed` pushed: its commit, or a commit with
/// its tree since its base (a squash or a rebase merge; the lock kept
/// `main` at the base meanwhile, so the merge's tree is the pushed one).
fn merged(root: &Path, main: &str, pushed: &Pushed) -> bool {
    if is_ancestor(root, &pushed.head, main) {
        return true;
    }
    let range = format!("{}..{main}", pushed.base);
    let trees = git::text(root, &["log", "--first-parent", "--format=%T", &range]).or_else(|_| {
        git::text(
            root,
            &["log", "--first-parent", "--format=%T", "-n", "1000", main],
        )
    });
    trees.is_ok_and(|t| t.lines().any(|l| l.trim() == pushed.tree))
}

/// The worktree that has `name` (a full ref) checked out, if any.
fn checked_out(root: &Path, name: &str) -> Result<Option<String>, String> {
    // NUL between fields: a path may hold a newline.
    let out = git::run(root, &["worktree", "list", "--porcelain", "-z"])?;
    if !out.status.success() {
        return Err(format!("`git worktree list` failed: {}", git::reason(&out)));
    }
    let list = String::from_utf8_lossy(&out.stdout);
    let mut worktree = None;
    for line in list.split('\0') {
        if let Some(path) = line.strip_prefix("worktree ") {
            worktree = Some(path.to_owned());
        } else if line.strip_prefix("branch ") == Some(name) {
            return Ok(worktree);
        }
    }
    Ok(None)
}

/// How long a step's output is read after its command ended: a background
/// process it left may hold the pipes open, and the landing goes on.
const OUTPUT_GRACE: Duration = Duration::from_secs(5);

/// The most standard output a bounded look keeps: past it, its output
/// isn't complete.
const BOUNDED_OUTPUT: usize = 4096;

/// How long a `land.pr_state` may run, `--wait` or not.
const PR_STATE_TIME: Duration = Duration::from_secs(60);

/// What [`capture`] read of a command.
pub(crate) struct Ran {
    pub(crate) status: ExitStatus,
    /// Whether its output was read to its end, not cut at [`OUTPUT_GRACE`]
    /// nor past [`BOUNDED_OUTPUT`].
    pub(crate) complete: bool,
    /// Its standard output.
    pub(crate) stdout: Vec<u8>,
    /// Its standard output and error, as they came (a step's, `log` given;
    /// else empty).
    all: Vec<u8>,
}

/// The cores a landing's command may use: all of them, one lander at a time.
fn jobs() -> u32 {
    let cores = std::thread::available_parallelism()
        .map_or(1, |n| u32::try_from(n.get()).unwrap_or(u32::MAX));
    jobs_per_session(cores, 1)
}

/// How a command that failed ended.
fn exited(status: ExitStatus) -> String {
    status
        .code()
        .map_or_else(|| "was stopped".to_owned(), |c| format!("exited with {c}"))
}

/// Runs `command` in `root`, `input` on its standard input, its standard
/// error shown as it comes (and its standard output too when it is a step's,
/// `log` given, which it is appended to). Once the command ends, its output
/// is read for at most [`OUTPUT_GRACE`] more, and never past `limit`
/// (incomplete then). Still running at `limit`, it is stopped, and that is
/// an error; without a `limit`, the same past its deadline (ticket 0024).
pub(crate) fn capture(
    root: &Path,
    command: &ProjectCommand,
    input: Option<&str>,
    log: Option<&Path>,
    limit: Option<Instant>,
) -> Result<Ran, String> {
    let started = |e| format!("{} didn't start: {e}", command.name());
    let mut child = run::shell(&command.line)
        .current_dir(root)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(started)?;
    if let (Some(mut stdin), Some(input)) = (child.stdin.take(), input) {
        let input = input.to_owned();
        std::thread::spawn(move || {
            let _ = stdin.write_all(input.as_bytes());
        });
    }
    // Standard output, both streams, and whether the snapshot was taken:
    // set under the same lock as a pump appends a chunk, so no chunk is
    // ever kept after the snapshot (one being shown may still finish), and
    // a pump still reading lets go of its pipe at its next read.
    // A bounded look (`land.pr_state`) keeps at most [`BOUNDED_OUTPUT`] of
    // its standard output, more being no answer (`.3`), and both streams
    // only for a step's log: a waiter's memory is never the command's.
    let kept: Shared = Arc::new(Mutex::new((Vec::new(), Vec::new(), false, false)));
    let how = Pump {
        bounded: limit.is_some(),
        keep_all: log.is_some(),
        echo_stdout: log.is_some(),
    };
    let (done, finished) = mpsc::channel();
    let streams = [
        child
            .stdout
            .take()
            .map(|r| (Box::new(r) as Box<dyn Read + Send>, true)),
        child
            .stderr
            .take()
            .map(|r| (Box::new(r) as Box<dyn Read + Send>, false)),
    ];
    let mut pumps = 0;
    for (from, is_stdout) in streams.into_iter().flatten() {
        pumps += 1;
        let kept = Arc::clone(&kept);
        let done = done.clone();
        std::thread::spawn(move || {
            how.run(from, is_stdout, &kept);
            let _ = done.send(());
        });
    }
    drop(done);
    let status = wait_until(&mut child, command, limit).inspect_err(|_| {
        // Stopped: whatever it started that still holds its pipes is read
        // no further.
        kept.lock().unwrap_or_else(PoisonError::into_inner).2 = true;
    })?;
    // The grace ends at `limit` too: a look is never longer than its time.
    let end = Instant::now() + OUTPUT_GRACE;
    let end = limit.map_or(end, |l| l.min(end));
    let mut complete = true;
    for _ in 0..pumps {
        let left = end.saturating_duration_since(Instant::now());
        if finished.recv_timeout(left).is_err() {
            complete = false;
            // A bounded look (`land.pr_state`) says it itself, once.
            if limit.is_none() {
                eprintln!(
                    "shuyi-crew: {} ended, but something it started still holds its output: not read further",
                    command.name()
                );
            }
            break;
        }
    }
    let (stdout, all) = {
        let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
        kept.2 = true;
        complete &= !kept.3;
        (std::mem::take(&mut kept.0), std::mem::take(&mut kept.1))
    };
    if let Some(log) = log {
        let mut file = OpenOptions::new()
            .append(true)
            .create(true)
            .open(log)
            .map_err(|e| format!("{}: {e}", log.display()))?;
        file.write_all(&all)
            .map_err(|e| format!("{}: {e}", log.display()))?;
    }
    Ok(Ran {
        status,
        complete,
        stdout,
        all,
    })
}

/// What [`capture`]'s pumps share: standard output, both streams, whether
/// the snapshot was taken, and whether standard output went past
/// [`BOUNDED_OUTPUT`].
type Shared = Arc<Mutex<(Vec<u8>, Vec<u8>, bool, bool)>>;

/// How a pump of [`capture`] reads.
#[derive(Clone, Copy)]
struct Pump {
    /// A bounded look: at most [`BOUNDED_OUTPUT`] of standard output kept.
    bounded: bool,
    /// Both streams kept, for a step's log.
    keep_all: bool,
    /// Standard output shown too.
    echo_stdout: bool,
}

impl Pump {
    /// Reads `from` (standard output when `is_stdout`) into `kept` until
    /// its end, or the snapshot.
    fn run(self, mut from: Box<dyn Read + Send>, is_stdout: bool, kept: &Shared) {
        let mut chunk = [0; 8192];
        while let Ok(n) = from.read(&mut chunk) {
            if n == 0 {
                break;
            }
            {
                let mut kept = kept.lock().unwrap_or_else(PoisonError::into_inner);
                if kept.2 {
                    break;
                }
                if is_stdout {
                    if self.bounded && kept.0.len() + n > BOUNDED_OUTPUT {
                        kept.3 = true;
                    } else {
                        kept.0.extend_from_slice(&chunk[..n]);
                    }
                }
                if self.keep_all {
                    kept.1.extend_from_slice(&chunk[..n]);
                }
            }
            // Shown outside the lock: a blocked standard error never holds
            // up the snapshot, nor a stop at `limit`.
            if !is_stdout || self.echo_stdout {
                let _ = std::io::stderr().write_all(&chunk[..n]);
            }
        }
    }
}

/// Waits for `child`, `command`'s process, to end: stopped, and an
/// error, when it still runs at `limit` or on Ctrl-C (with a `limit`);
/// without one, past its deadline ([`ProjectCommand::deadline`]), the
/// error [`shuyi_crew::deadline::timed_out`]'s.
fn wait_until(
    child: &mut std::process::Child,
    command: &ProjectCommand,
    limit: Option<Instant>,
) -> Result<ExitStatus, String> {
    let started = |e| format!("{} didn't start: {e}", command.name());
    // Without a limit of its own, the command's deadline (ticket 0024).
    let secs = command.deadline();
    let end = limit.unwrap_or_else(|| Instant::now() + Duration::from_secs(secs));
    loop {
        if let Some(status) = child.try_wait().map_err(started)? {
            return Ok(status);
        }
        let past = Instant::now() >= end;
        if past || (limit.is_some() && STOPPED.load(Ordering::SeqCst)) {
            shuyi_crew::deadline::stop(child);
            return Err(if past && limit.is_none() {
                shuyi_crew::deadline::timed_out(secs, &command.name())
            } else {
                format!("{} took too long, and was stopped", command.name())
            });
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// This process: its machine, its id, and when it started.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Me {
    host: String,
    pid: u32,
    started: u64,
}

/// This process.
fn me() -> Me {
    let pid = std::process::id();
    Me {
        host: sysinfo::System::host_name().unwrap_or_default(),
        pid,
        started: started(pid).unwrap_or(0),
    }
}

/// When the process `pid` started, if it runs.
fn started(pid: u32) -> Option<u64> {
    let mut system = sysinfo::System::new().ok()?;
    let pid = sysinfo::Pid::from_u32(pid);
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    system.process(pid).map(sysinfo::Process::start_time)
}

/// Whether the process `pid`, started at `at`, still runs: one that
/// started at another time is another process with its id.
fn alive(pid: u32, at: u64) -> bool {
    match sysinfo::System::new() {
        // Unable to look: taken as alive, so the lock is never freed on a
        // guess.
        Err(_) => true,
        Ok(_) => started(pid) == Some(at),
    }
}

/// What the land ref's commit says: who holds it, and its push.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Record {
    item: String,
    branch: String,
    /// The branch it lands on: its merge is looked for there.
    main: String,
    host: String,
    pid: u32,
    started: u64,
    pushed: Option<Pushed>,
    /// The landing of its item taking a pushed lock over, if one is.
    adopter: Option<Me>,
}

/// A land ref's push for its pull request.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pushed {
    /// The `main` commit the branch was rebased on.
    base: String,
    /// The commit pushed.
    head: String,
    /// Its tree.
    tree: String,
}

impl Record {
    fn taken(item: &str, branch: &str, main: &str, me: &Me) -> Self {
        Self {
            item: item.to_owned(),
            branch: branch.to_owned(),
            main: main.to_owned(),
            host: me.host.clone(),
            pid: me.pid,
            started: me.started,
            pushed: None,
            adopter: None,
        }
    }

    fn message(&self) -> String {
        let mut m = format!(
            "Land {LAND_REF}\n\nItem: {}\nBranch: {}\nMain: {}\nHost: {}\nPid: {}\nStarted: {}\n",
            self.item, self.branch, self.main, self.host, self.pid, self.started
        );
        match &self.pushed {
            None => m.push_str("State: taken\n"),
            Some(p) => {
                let _ = write!(
                    m,
                    "State: pushed\nBase: {}\nHead: {}\nTree: {}\n",
                    p.base, p.head, p.tree
                );
            }
        }
        if let Some(a) = &self.adopter {
            let _ = write!(
                m,
                "Adopter-Host: {}\nAdopter-Pid: {}\nAdopter-Started: {}\n",
                a.host, a.pid, a.started
            );
        }
        m
    }

    fn parse(message: &str) -> Option<Self> {
        let field = |key: &str| {
            message.lines().find_map(|l| {
                l.strip_prefix(key)
                    .and_then(|r| r.strip_prefix(": "))
                    .map(|v| v.trim().to_owned())
            })
        };
        let pushed = match field("State")?.as_str() {
            "taken" => None,
            "pushed" => Some(Pushed {
                base: field("Base")?,
                head: field("Head")?,
                tree: field("Tree")?,
            }),
            _ => return None,
        };
        let adopter = match field("Adopter-Host") {
            None => None,
            Some(host) => Some(Me {
                host,
                pid: field("Adopter-Pid")?.parse().ok()?,
                started: field("Adopter-Started")?.parse().ok()?,
            }),
        };
        Some(Self {
            item: field("Item")?,
            branch: field("Branch")?,
            main: field("Main")?,
            host: field("Host")?,
            pid: field("Pid")?.parse().ok()?,
            started: field("Started")?.parse().ok()?,
            pushed,
            adopter,
        })
    }

    fn describe(&self) -> String {
        match &self.pushed {
            None => format!(
                "{} on `{}` (landing, process {} on {})",
                self.item, self.branch, self.pid, self.host
            ),
            Some(_) => format!(
                "{} on `{}` (pushed: held until its pull request merges or closes)",
                self.item, self.branch
            ),
        }
    }

    /// Who holds the lock: [`Self::describe`], and the landing taking it
    /// over, if one is.
    fn holder(&self) -> String {
        match &self.adopter {
            None => self.describe(),
            Some(a) => format!(
                "{}, taken over by process {} on {}",
                self.describe(),
                a.pid,
                a.host
            ),
        }
    }
}

/// `land --break`: frees a land ref taken before its push, or clears the
/// landing that took a pushed one over (gone, a person says), the push
/// still holding it.
fn break_ref(root: &Path, config: &Config, store: &Store) -> Result<ExitCode, String> {
    if config.land.to != Target::PullRequest {
        return Err(
            "this project lands on its local main: its land lock is let go of by the system when its lander ends, so there is nothing to break"
                .to_owned(),
        );
    }
    let Some(commit) = refs::listed(root, LAND_REF)? else {
        println!("no land lock is held");
        return Ok(ExitCode::SUCCESS);
    };
    let Some(record) = refs::message(root, LAND_REF, &commit)
        .as_deref()
        .and_then(Record::parse)
    else {
        return Err(format!(
            "{LAND_REF} at {commit} can't be read as a land lock (offline?): it is left as it is"
        ));
    };
    let journal = |why: &str| {
        store.lock()?.append(
            Kind::LandLock {
                item: record.item.clone(),
                lock: "ref".to_owned(),
                action: "release".to_owned(),
                why: why.to_owned(),
            },
            &Writer::here(root),
        )
    };
    if record.pushed.is_some() {
        if record.adopter.is_none() {
            return Err(format!(
                "the land lock is {}: only that merge or close frees it",
                record.describe()
            ));
        }
        // A landing that took the push over is gone: only it is cleared,
        // and the push still holds the lock.
        let cleared = Record {
            adopter: None,
            ..record.clone()
        };
        let new = refs::commit_with(root, &cleared.message())?;
        refs::replace(root, LAND_REF, &commit, &new)?;
        journal("adopter broken")?;
        println!(
            "cleared the landing that took over {}'s lock; its push still holds it",
            record.item
        );
        return Ok(ExitCode::SUCCESS);
    }
    refs::delete(root, LAND_REF, &commit)?;
    journal("broken")?;
    println!("freed the land lock of {}", record.item);
    Ok(ExitCode::SUCCESS)
}

/// `push-main`: the local `main` to `origin`, once the user said yes.
///
/// Under the journal's lock, the yes is reserved first: a `push-main`
/// event `started`, naming the commit, which any later push counts as
/// having used the yes. Only then does git push that very commit, and its
/// outcome is a second event. So one yes is one push, even for two at
/// once, or one whose outcome never reached the journal.
fn push_main(root: &Path, config: &Config, store: &Store) -> Result<ExitCode, String> {
    if config.land.to == Target::PullRequest {
        return Err(
            "this project lands by pull request: its main moves only by a pull request's merge, never by push-main"
                .to_owned(),
        );
    }
    if !git::has_remote(root, refs::REMOTE)? {
        return Err(format!("this clone has no `{}` remote", refs::REMOTE));
    }
    let main = &config.land.main;
    let name = format!("refs/heads/{main}");
    let writer = Writer::here(root);
    let commit = {
        let lock = store.lock()?;
        let events = lock.events()?;
        // A reservation uses the answers before it; an outcome uses none,
        // so a yes given while a push runs is still there after it.
        let since = events
            .iter()
            .rposition(|e| {
                matches!(&e.kind, Kind::PushMain { state, target, .. }
                    if state == "started" && target == main)
            })
            .map_or(0, |i| i + 1);
        let answer = events[since..].iter().rev().find_map(|e| match &e.kind {
            Kind::Floor {
                question,
                answer,
                target,
            } if question == PUSH_MAIN && target == main => Some(answer.as_str()),
            _ => None,
        });
        match answer {
            Some("yes") => {}
            Some(_) => {
                return Err(
                    "the user's floor answer to push-main is no: nothing is pushed".to_owned(),
                );
            }
            None => {
                return Err(
                    "pushing main leaves the machine: it waits for the user's floor answer (`shuyi-crew floor push-main yes`), one for each push"
                        .to_owned(),
                );
            }
        }
        let commit = git::text(
            root,
            &["rev-parse", "--verify", &format!("{name}^{{commit}}")],
        )?;
        lock.append(
            Kind::PushMain {
                commit: commit.clone(),
                target: main.clone(),
                state: "started".to_owned(),
                why: None,
            },
            &writer,
        )?;
        commit
    };
    // The commit itself, not the branch, which a landing may move meanwhile.
    // A git that doesn't start is a failed push too, journaled as one.
    let why = match git::run(
        root,
        &["push", "--quiet", refs::REMOTE, &format!("{commit}:{name}")],
    ) {
        Ok(out) => (!out.status.success()).then(|| git::reason(&out)),
        Err(e) => Some(e),
    };
    let recorded = store.lock().and_then(|lock| {
        lock.append(
            Kind::PushMain {
                commit: commit.clone(),
                target: main.clone(),
                state: if why.is_none() { "pushed" } else { "failed" }.to_owned(),
                why: why.clone(),
            },
            &writer,
        )
    });
    if let Err(e) = recorded {
        eprintln!("shuyi-crew: warning: the journal didn't record how the push ended: {e}");
    }
    match why {
        None => {
            println!("pushed {main} at {commit} to {}", refs::REMOTE);
            Ok(ExitCode::SUCCESS)
        }
        Some(why) => Err(format!(
            "the push of {main} failed: {why}; the local {main} is as it was, and landings go on from it"
        )),
    }
}

/// A step whose `land-step` event a landing journals. Every name is in
/// the journal schema's `land-step` `step` enum, which a test checks
/// against [`Journaled::ALL`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Journaled {
    Rebase,
    /// The guard of the branch's reserved ids, before the checks.
    Ids,
    Renumber,
    Regenerate,
    Bless,
    Checks,
    Push,
    Merge,
}

impl Journaled {
    /// Its `step` in the journal.
    const fn name(self) -> &'static str {
        match self {
            Self::Rebase => "rebase",
            Self::Ids => "ids",
            Self::Renumber => "renumber",
            Self::Regenerate => "regenerate",
            Self::Bless => "bless",
            Self::Checks => "checks",
            Self::Push => "push",
            Self::Merge => "merge",
        }
    }
}

#[cfg(test)]
impl Journaled {
    /// Every step, in the order a landing runs them.
    const ALL: [Self; 8] = [
        Self::Rebase,
        Self::Renumber,
        Self::Regenerate,
        Self::Bless,
        Self::Ids,
        Self::Checks,
        Self::Push,
        Self::Merge,
    ];

    /// Its place in [`Self::ALL`]: a new step without one doesn't build,
    /// and the test of the schema refuses one whose place is wrong.
    const fn place(self) -> usize {
        match self {
            Self::Rebase => 0,
            Self::Renumber => 1,
            Self::Regenerate => 2,
            Self::Bless => 3,
            Self::Ids => 4,
            Self::Checks => 5,
            Self::Push => 6,
            Self::Merge => 7,
        }
    }
}

impl From<Command> for Journaled {
    fn from(command: Command) -> Self {
        match command {
            Command::Renumber => Self::Renumber,
            Command::Regenerate => Self::Regenerate,
            Command::Bless => Self::Bless,
            Command::Checks | Command::ProjectChecks => Self::Checks,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every step a landing journals is in the journal schema's
    /// `land-step` `step` enum, and the enum names no other.
    #[test]
    fn the_schema_names_every_step_land_journals() {
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../schemas/journal-event.v1.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let mut named: Vec<&str> = schema["$defs"]["land-step"]["properties"]["step"]["enum"]
            .as_array()
            .unwrap_or_else(|| panic!("no land-step step enum"))
            .iter()
            .filter_map(|v| v.as_str())
            .collect();
        named.sort_unstable();
        for (i, step) in Journaled::ALL.into_iter().enumerate() {
            assert_eq!(step.place(), i, "{step:?}'s place in Journaled::ALL");
        }
        let mut journaled: Vec<&str> = Journaled::ALL.iter().map(|s| s.name()).collect();
        journaled.sort_unstable();
        journaled.dedup();
        assert_eq!(journaled.len(), Journaled::ALL.len(), "one name per step");
        assert_eq!(named, journaled);
        for command in [
            Command::Renumber,
            Command::Regenerate,
            Command::Bless,
            Command::Checks,
            Command::ProjectChecks,
        ] {
            assert_eq!(Journaled::from(command).name(), command.name());
        }
    }

    fn parsed(words: &[&str]) -> Result<Args, String> {
        parse(words).unwrap_or_else(|| panic!("not ours: {words:?}"))
    }

    #[test]
    fn the_arguments_are_read_and_bad_ones_refused() {
        assert!(matches!(
            parsed(&["land", "0001"]),
            Ok(Args::Land { ref item, every: 10, wait: None }) if item == "0001"
        ));
        assert!(matches!(
            parsed(&["land", "0001", "--wait", "5", "--every", "1"]),
            Ok(Args::Land {
                every: 1,
                wait: Some(5),
                ..
            })
        ));
        assert!(matches!(parsed(&["land", "--break"]), Ok(Args::Break)));
        assert!(
            matches!(parsed(&["floor", "push-main", "yes"]), Ok(Args::Floor(ref a)) if a == "yes")
        );
        assert!(matches!(parsed(&["push-main"]), Ok(Args::PushMain)));
        for bad in [
            &["land"][..],
            &["land", "a b"],
            &["land", "1", "--every", "0"],
            &["land", "1", "--wait"],
            &["land", "1", "--now"],
            &["floor", "push-main", "maybe"],
            &["floor"],
            &["push-main", "now"],
        ] {
            assert!(parsed(bad).is_err(), "{bad:?}");
        }
        assert!(parse(&["journal"]).is_none());
    }

    #[test]
    fn a_record_reads_back_what_it_wrote() {
        let me = Me {
            host: "box".to_owned(),
            pid: 42,
            started: 1_765_500_000,
        };
        let taken = Record::taken("0001", "t0001-x", "main", &me);
        assert_eq!(Record::parse(&taken.message()), Some(taken.clone()));
        let pushed = Record {
            pushed: Some(Pushed {
                base: "b".to_owned(),
                head: "h".to_owned(),
                tree: "t".to_owned(),
            }),
            ..taken
        };
        assert_eq!(Record::parse(&pushed.message()), Some(pushed.clone()));
        let adopting = Record {
            adopter: Some(Me {
                host: "other".to_owned(),
                pid: 7,
                started: 9,
            }),
            ..pushed.clone()
        };
        assert_eq!(Record::parse(&adopting.message()), Some(adopting));
        assert!(pushed.describe().contains("pushed"));
        assert_eq!(Record::parse("Claim refs/x\n\nResource: r\n"), None);
        assert_eq!(
            Record::parse(&pushed.message().replace("Tree: t\n", "")),
            None
        );
    }

    #[test]
    fn a_pr_state_is_one_word_of_three_any_case() {
        assert_eq!(pr_word("open\n"), Some(PrState::Open));
        assert_eq!(pr_word("  MERGED\r\n"), Some(PrState::Merged));
        assert_eq!(pr_word("Closed"), Some(PrState::Closed));
        for bad in ["", "draft", "open merged", "\"OPEN\"", "opened"] {
            assert_eq!(pr_word(bad), None, "{bad}");
        }
        assert!(branch_name("t0011-land/pr_state.2"));
        for bad in [
            "", "-x", "a;b", "a b", "$(x)", "a`b`", "a'b", "123", "\u{e9}",
        ] {
            assert!(!branch_name(bad), "{bad}");
        }
    }

    #[test]
    fn a_restore_that_fails_is_said() {
        assert_eq!(restored(Ok(())), "");
        let said = restored(Err("`git read-tree` failed: locked".to_owned()));
        assert!(said.contains("could NOT be put back"), "{said}");
        assert!(said.contains("`git read-tree` failed: locked"), "{said}");
        assert!(said.contains("git status"), "{said}");
    }

    #[test]
    fn each_attempt_gets_a_folder_of_its_own() {
        let under =
            std::env::temp_dir().join(format!("shuyi-crew-attempts-{}", std::process::id()));
        let _ = fs::remove_dir_all(&under);
        let a = attempt_folder(&under).unwrap_or_else(|e| panic!("{e}"));
        let b = attempt_folder(&under).unwrap_or_else(|e| panic!("{e}"));
        assert_ne!(a, b);
        assert!(a.is_dir() && b.is_dir());
        let _ = fs::remove_dir_all(&under);
    }

    /// A bounded look whose command ends while something it started still
    /// holds its output ends at its limit, not after the whole grace
    /// (`land.pr_state` with a `--wait` that ends in the grace).
    ///
    /// The command ends when told to, 2 seconds before the limit, so the
    /// limit falls 2 seconds at most into the grace however slow the
    /// machine is (ticket 0057: the integration test, timed through
    /// `land`'s git calls, could not choose where its `--wait` fell). A
    /// grace not cut at the limit ends 5 seconds after the command, 3 at
    /// least after the limit; one cut at it ends at the limit. A command
    /// that didn't end by the limit never reached the grace, and is run
    /// again, five times at most.
    #[test]
    fn a_bounded_looks_grace_ends_at_its_limit() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-grace-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        let slash = |p: &Path| p.to_string_lossy().replace('\\', "/");
        let (script, go) = (dir.join("look.sh"), dir.join("go"));
        // Its output held 20 seconds, past any grace this test could see.
        fs::write(
            &script,
            format!(
                "(sleep 20; echo more) &\nwhile [ ! -e '{}' ]; do sleep 0.05; done\necho closed\n",
                slash(&go)
            ),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        // By git's own shell, as the integration tests run theirs.
        let command = ProjectCommand::new(
            "land.pr_state",
            &format!("git -c \"alias.look=!sh '{}'\" look", slash(&script)),
            &[],
        );
        for _ in 0..5 {
            let _ = fs::remove_file(&go);
            let start = Instant::now();
            let (tell, limit) = (
                start + Duration::from_secs(8),
                start + Duration::from_secs(10),
            );
            let told = {
                let go = go.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(tell.saturating_duration_since(Instant::now()));
                    fs::write(go, "").unwrap_or_else(|e| panic!("{e}"));
                })
            };
            let ran = capture(&dir, &command, None, None, Some(limit));
            let returned = Instant::now();
            told.join()
                .unwrap_or_else(|_| panic!("the go file wasn't written"));
            let Ok(ran) = ran else {
                continue;
            };
            assert!(ran.status.success(), "{:?}", ran.status);
            assert!(!ran.complete, "its output was held past the limit");
            assert!(
                String::from_utf8_lossy(&ran.stdout).contains("closed"),
                "{:?}",
                ran.stdout
            );
            assert!(
                returned >= limit,
                "{:?} before the limit",
                limit.saturating_duration_since(returned)
            );
            let past = returned.saturating_duration_since(limit);
            assert!(past < Duration::from_secs(3), "{past:?} past the limit");
            return;
        }
        panic!("in five runs, the command never ended before its limit");
    }

    #[test]
    fn this_process_is_alive_and_another_start_time_is_not() {
        let me = me();
        assert!(alive(me.pid, me.started), "{}", me.started);
        assert!(!alive(me.pid, me.started + 1));
    }
}
