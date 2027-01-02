//! `shuyi-crew land`, `floor` and `push-main`: the local merge queue
//! (ticket 3704, `docs/land.md`).
//!
//! The planner's [`land_steps`] says what a landing does; this module does
//! each step in a worktree: it takes the land lock, rebases, runs the
//! project's `land` commands and its checks (each one's exit code read and
//! its output kept in the store), commits what they rewrite, then pushes
//! for the pull request or merges into the local `main`. Every step is a
//! journal event.
//!
//! Ticket 0031: a lock another landing holds queues the landing, which
//! returns at once (exit 3) saying what frees it, never blocking on it;
//! what a landing runs comes from the `shuyi-crew.ron` of the commit it
//! lands onto, never the item's own; and `push-main` holds until an
//! answer it accepts exists, which none does yet.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write as _};
use std::path::{Path, PathBuf};
use std::process::{ExitCode, ExitStatus, Output, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use shuyi_crew::cap::with_jobs;
use shuyi_crew_plan::{
    Command, Freed, Lock, LockHeld, LockVerdict, PrState, Step, Target, busy, land_steps,
    releases_on_failure, verdict,
};

use crate::claim;
use crate::config::{self, Config};
use crate::course;
use crate::git;
use crate::need_cmd::Watched;
use crate::note::{Note, Said};
use crate::patch;
use crate::process;
use crate::pull::Reader;
use crate::ready::{self, Ready};
use crate::refs::{self, NotCreated};
use crate::refusal;
use crate::report::WORK_REPORT;
use crate::run::{ProjectCommand, check_id};
use crate::share::Share;
use crate::store::{Kind, LandHeld, LandHolder, LandLock, Store, Writer, open_starts, start_item};

mod merge;

/// The help lines of these subcommands.
pub const HELP: &str = "\
\x20 shuyi-crew land <item> [--every <seconds>] [--wait <seconds>] [--detach]
                                  land <item>, this branch: take the land
                                  lock, rebase, run the land steps and
                                  checks of the shuyi-crew.ron of the main
                                  it lands on (never the branch's), then
                                  push for its pull request or merge into
                                  main; where the project names `land.merge`
                                  it then merges the pull request once it is
                                  ready, exit 3 while its checks run. While another landing holds the
                                  lock, it returns at once, exit 3, queued,
                                  saying what frees it; --wait waits at most
                                  that long, looking every <seconds> (10).
                                  With `land.host_checks`, `land.local_at_once`
                                  landings of a clone run project commands at
                                  once: the next waits, 480 s by default, a
                                  detached one until its turn
                                  --detach, on a harness that ends a long
                                  call and doesn't say when a background
                                  one exits: return once the landing's
                                  detached-start is journaled; it runs on
                                  and journals its own detached-finish
  shuyi-crew land --detached <item>
                                  read <item>'s last detached landing: exit
                                  3 while it runs, else its own exit code
                                  and its output's last lines
  shuyi-crew land --break         free the land ref of a lander gone before
                                  its push (one on another machine)
  shuyi-crew floor push-main <yes|no>
                                  record the user's answer; it unlocks no
                                  push yet (ticket 3712)
  shuyi-crew push-main            push the local main to origin once the
                                  user's answer counts; none does yet, so it
                                  holds, exit 3: the user pushes by hand
";

/// The land lock of a project that lands by pull request, on `origin`.
pub const LAND_REF: &str = "refs/shuyi-crew/land";

/// The one floor question so far.
const PUSH_MAIN: &str = "push-main";

/// How many of a failed step's last lines its error repeats.
const TAIL: usize = 40;

/// How long a landing waits for a slot for its local work with no `--wait`
/// (ticket 0212): less than the longest foreground call of a harness.
const SLOT_WAIT: Duration = Duration::from_secs(480);

/// Set by Ctrl-C: the landing stops at its next step and lets go of the
/// lock, as a failure does.
static STOPPED: AtomicBool = AtomicBool::new(false);

/// The tests' hook (ticket 0031), read only under `cfg(debug_assertions)`:
/// the point at which the lander exits, as a crash would ([`crash_point`]).
const KILL: &str = "SHUYI_CREW_LAND_KILL";

/// The tests' hook, read only under `cfg(debug_assertions)`: the name of
/// this attempt's log folder, so a test gives two attempts the same one.
const ATTEMPT_FOLDER: &str = "SHUYI_CREW_LAND_ATTEMPT";

/// Ends this process at `point` when [`KILL`] names it, as a crash would:
/// nothing after it runs, no destructor, no journal event. Only in a
/// debug build: a release build never reads [`KILL`].
fn crash_point(point: &str) {
    #[cfg(debug_assertions)]
    if std::env::var(KILL).as_deref() == Ok(point) {
        eprintln!("shuyi-crew: killed at `{point}`, as {KILL} asks");
        std::process::exit(86);
    }
    #[cfg(not(debug_assertions))]
    let _ = point;
}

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
        /// Return once the landing's start is journaled (ticket 0142):
        /// `main` starts it detached, and this module never sees it set.
        detach: bool,
    },
    /// Read an item's last detached landing.
    Detached(String),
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
        ["land", "--detached", item] => check_id(item).map(|()| Args::Detached((*item).to_owned())),
        ["land", "--detached", ..] => Err("`land --detached` takes an item".to_owned()),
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
    let (mut every, mut wait, mut detach) = (10, None, false);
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
                    detach,
                });
            }
            ["--detach", rest @ ..] => {
                detach = true;
                rest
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
        Args::Land {
            item, every, wait, ..
        } => land(
            root,
            config,
            &store,
            &item,
            Duration::from_secs(every),
            wait.map(Duration::from_secs),
        ),
        Args::Detached(item) => crate::detach::read(root, &item),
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
            // Any session can run this command: its answer is recorded,
            // and unlocks nothing (ticket 0031) until ticket 3712 names the
            // user's surfaces an answer must come through.
            eprintln!(
                "shuyi-crew: recorded; it doesn't unlock a push yet: `push-main` accepts no recorded answer until the user's own surfaces are named (ticket 3712), so the user pushes `{}` by hand",
                config.land.main
            );
            Ok(ExitCode::SUCCESS)
        }
        Args::PushMain => push_main(root, config, &store),
    }
}

/// Lands `item`, the branch checked out in `root`, `config` that
/// worktree's `shuyi-crew.ron`: it says only where the item lands
/// (`land.to`, `land.main`). Everything the landing runs comes from the
/// `shuyi-crew.ron` of the commit it lands onto (ticket 0031).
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
    let (branch, left) = worktree_branch(root)?;
    let logs = LogFolder(attempt_folder(&store.dir().join("land").join(item))?);
    let attempt = format!("{}-{}", store.clone_id()?, folder_name(&logs));
    let me = LandHolder {
        item: item.to_owned(),
        branch: branch.clone(),
        attempt: Some(attempt.clone()),
    };
    // A lander of this item already runs in this clone: this one is queued
    // behind it before it looks at the worktree that lander works in, so
    // it never aborts that lander's rebase nor reads its half-made state.
    let Some(lander_lock) = store.try_lander(&me)? else {
        return Err(refusal::text(&queued_behind_itself(root, store, item)));
    };
    if branch == land.main {
        return Err(format!(
            "this is `{}`: land runs on the item's branch",
            land.main
        ));
    }
    cut_off_bound(root, store, item, config.retry.bound)?;
    // A rebase an earlier landing left in progress (it was killed) is the
    // dead attempt's: it is aborted once the lock is held (`rebase`).
    if left.is_none() {
        let changes = changes(root)?;
        if !changes.is_empty() {
            return Err(format!(
                "the worktree has changes: commit them, or set them aside, before landing: {}",
                named(&changes, &store.report_file(&branch))
            ));
        }
    }
    let before = git::text(
        root,
        &[
            "rev-parse",
            "--verify",
            &format!("refs/heads/{branch}^{{commit}}"),
        ],
    )
    .map_err(|_| "this branch has no commit yet".to_owned())?;
    let target = TargetMain::read(root, config)?;
    shuyi_crew::deadline::set(target.config.deadlines.get());
    crate::share::set(root, &target.config);
    crate::pull::check_merge(root, &target.config)?;
    if left.is_none() && merge::settled(root, &target.config, store, item, &branch, &before)? {
        return Ok(ExitCode::SUCCESS);
    }
    if let Some(done) = judged(root, store, item, &branch, left.is_some(), &before, &target) {
        return done;
    }
    claims_clear(root, store, &target, &branch, &before)?;
    eprintln!(
        "shuyi-crew: land runs the steps and checks of {}'s `{}` (at {}), not this branch's",
        target.name,
        config::FILE,
        short(&target.commit)
    );
    // A Ctrl-C reaches the step's command too, which ends, failing the
    // step: the landing then lets go of the lock as for any failure.
    let _ = ctrlc::set_handler(|| {
        STOPPED.store(true, Ordering::SeqCst);
        shuyi_crew::deadline::interrupt();
    });

    let steps = land_steps(item, &land.main, &target.config.land.plan());
    let lander = Lander {
        root,
        crew: config.crew.as_ref(),
        config: target.config,
        target: target.name,
        store,
        item,
        branch,
        attempt,
        left,
        _item_lock: lander_lock,
        before,
        onto: String::new(),
        fork: String::new(),
        remote_branch: None,
        held: None,
        adopted: None,
        logs,
        mutated: false,
        published: false,
        said: Said::default(),
        already: false,
        mark: std::cell::Cell::new(std::time::Instant::now()),
        guarded: None,
        at: None,
        known: target.known,
        every,
        // A detached landing waits until its turn.
        slot_wait: std::env::var_os(crate::detach::START)
            .is_none()
            .then(|| wait.unwrap_or(SLOT_WAIT)),
    };
    let mut lander = lander.run(&steps, every, wait)?;
    println!("{}", lander.done());
    lander.merge_pull_request(every, wait)
}

/// The item's landings cut off before their finish (ticket 0142): a
/// foreground or background call its harness ended at a time limit, which
/// leaves a `take` in the journal and nothing after it. They are counted
/// apart from the failures 3732's bound counts.
#[derive(Debug, Default, PartialEq, Eq)]
struct CutOff {
    /// How many in a row, up to now.
    count: u32,
    /// The steps the last of them finished, each with its time.
    steps: Vec<String>,
}

/// One landing of the scan below, from its `take`.
#[derive(Default)]
struct Attempt {
    /// Started with `--detach`: never a capped call.
    detached: bool,
    steps: Vec<String>,
}

/// The landings of `item` cut off in a row, the one whose `take` is the
/// journal's last word on it included: the caller holds the item's lander
/// lock, so no landing of it runs. A landing side by side (ticket 0211)
/// takes no lock: it is counted from its rebase. A landing that ended (it landed, a step
/// failed, its lock was let go of for another reason than its lander
/// being gone, or kept after a failure) starts the count again, as does a
/// `resolved` of the item. One stopped from outside (a Ctrl-C) is cut off.
/// A detached landing is never counted: its outcome is its own finish.
fn cut_off(events: &[crate::store::Event], item: &str) -> CutOff {
    let mut out = CutOff::default();
    let mut open: Option<Attempt> = None;
    let mut detaching = false;
    let cut = |attempt: Option<Attempt>, out: &mut CutOff| {
        if let Some(attempt) = attempt
            && !attempt.detached
        {
            out.count += 1;
            out.steps = attempt.steps;
        }
    };
    for event in events {
        match &event.kind {
            Kind::DetachedStart { item: i, call, .. } if i == item && call == "land" => {
                detaching = true;
            }
            // A detached landing that ended before its `take` (a refusal
            // at its first check) leaves no flag for the next foreground
            // `take` to be mistaken by.
            Kind::DetachedFinish { item: i, call, .. } if i == item && call == "land" => {
                detaching = false;
            }
            Kind::LandLock {
                item: i, action, ..
            } if i == item && action == "take" => {
                cut(open.take(), &mut out);
                open = Some(Attempt {
                    detached: std::mem::take(&mut detaching),
                    steps: Vec::new(),
                });
            }
            Kind::LandLock {
                item: i,
                action,
                why,
                ..
            } if i == item && (action == "release" || action == "keep") => {
                if why.starts_with("stopped at") {
                    // Stopped from outside before its finish: cut off too.
                    cut(open.take(), &mut out);
                } else {
                    open = None;
                    out = CutOff::default();
                }
            }
            Kind::LandStep {
                item: i,
                step,
                ok,
                ms,
                ..
            } if i == item => {
                if !ok || step == "push" || step == "merge" {
                    open = None;
                    out = CutOff::default();
                } else {
                    // Each landing rebases once, right after its `take` if
                    // it takes the lock: any other rebase begins one that
                    // takes none.
                    if step == "rebase" && open.as_ref().is_none_or(|a| !a.steps.is_empty()) {
                        cut(open.take(), &mut out);
                        open = Some(Attempt {
                            detached: std::mem::take(&mut detaching),
                            steps: Vec::new(),
                        });
                    }
                    let Some(attempt) = &mut open else { continue };
                    attempt.steps.push(match ms {
                        Some(ms) => format!("{step} {ms} ms"),
                        None => step.clone(),
                    });
                }
            }
            Kind::LandReleased { item: i, why, .. } if i == item => {
                if why.starts_with("stopped at") {
                    // Stopped from outside before its finish: cut off too.
                    cut(open.take(), &mut out);
                } else if why != "holder-gone" && why != "broken" {
                    open = None;
                    out = CutOff::default();
                }
            }
            Kind::Resolved { item: i, .. } if i == item => {
                open = None;
                out = CutOff::default();
            }
            _ => {}
        }
    }
    cut(open, &mut out);
    out
}

/// What the capped-call bound's problem starts with: one is written once.
const CUT_OFF_WHAT: &str = "`land` was cut off before its finish";

/// Holds `item` once its landings were cut off past `bound` (ticket
/// 0142): a blocking `tool` problem naming the steps and their times,
/// written once, and a refusal, so the call isn't tried again. A detached
/// landing (its supervisor sets [`crate::detach::START`]) is never held
/// by it: detaching is the way out.
fn cut_off_bound(root: &Path, store: &Store, item: &str, bound: u32) -> Result<(), String> {
    if std::env::var_os(crate::detach::START).is_some() {
        return Ok(());
    }
    let lock = store.lock()?;
    let events = lock.events()?;
    let cut = cut_off(&events, item);
    if cut.count <= bound {
        return Ok(());
    }
    let open = crate::problem::open_problems(&events)
        .into_iter()
        .find(|p| {
            matches!(&p.kind, Kind::Problem { item: i, what, .. }
                if i == item && what.starts_with(CUT_OFF_WHAT))
        })
        .map(|p| p.id.clone());
    let problem = if let Some(id) = open {
        id
    } else {
        let steps = if cut.steps.is_empty() {
            "it finished no step".to_owned()
        } else {
            format!("it finished {}", cut.steps.join(", "))
        };
        lock.append(
            Kind::Problem {
                item: item.to_owned(),
                class: "tool".to_owned(),
                what: format!(
                    "{CUT_OFF_WHAT} {} times in a row, past the bound of {bound}: the \
                     harness ends the call before the landing ends. The last time, {steps}, \
                     and was cut off in the step after.",
                    cut.count
                ),
                reference: None,
                blocking: true,
            },
            &Writer::here(root),
        )?
        .id
    };
    Err(refusal::text(&format!(
        "landing {item} was cut off {} times in a row, past the bound of {bound}: it is held \
         by the blocking problem {problem}, and isn't tried again.\n\
         Land it detached, `shuyi-crew land {item} --detach --ack R<n>`, which no call's time \
         limit ends; `shuyi-crew problem {item} --resolve {problem} --ack R<n>` lifts the hold.",
        cut.count
    )))
}

/// What an item lands onto, for its preview (ticket 0166).
pub fn onto(root: &Path, config: &Config) -> Result<crate::preview::Onto, String> {
    TargetMain::read(root, config).map(|t| t.preview())
}

/// Whether the land lock on `origin` is held by the pushed landing of
/// `item` on `branch` (ticket 0166).
pub fn holds(root: &Path, config: &Config, item: &str, branch: &str) -> Result<bool, String> {
    let Some(commit) = refs::listed(root, LAND_REF)? else {
        return Ok(false);
    };
    Ok(refs::message(root, LAND_REF, &commit)
        .as_deref()
        .and_then(Record::parse)
        .is_some_and(|r| {
            r.pushed.is_some() && r.item == item && r.branch == branch && r.main == config.land.main
        }))
}

/// What the target says of the item before the lock: `None` to go on to
/// the lock; else how `land` ends. The item on the target already ends
/// it; one that changes `shuyi-crew.ron` is said, and held on a local
/// `main`, which has no pull request's review to see the change, unless the
/// user signed it off at its patch now (ticket 3732). A sign-off item (the
/// target's `graph` command says `sign-off`) is held until the user signs
/// it off at its patch now, whatever it lands on; where a green pull request
/// can be told, it is pushed until it is green, and shown to them then
/// ([`crate::preview`], ticket 0166).
fn judged(
    root: &Path,
    store: &Store,
    item: &str,
    branch: &str,
    rebasing: bool,
    before: &str,
    target: &TargetMain,
) -> Option<Result<ExitCode, String>> {
    if !rebasing && is_ancestor(root, before, &target.commit) {
        return Some(on_main_already(root, store, item, target, before));
    }
    match unreported(store, item, branch) {
        Err(e) => return Some(Err(e)),
        Ok(Some(why)) => return Some(Err(refusal::text(&why))),
        Ok(None) => {}
    }
    let changes = target
        .known
        .merge_base(root, before, &target.commit)
        .and_then(|fork| changes_config(root, &fork, before));
    let changes = match changes {
        Err(e) => return Some(Err(e)),
        Ok(changes) => changes,
    };
    let file = config::FILE;
    if changes {
        eprintln!(
            "shuyi-crew: {item} changes `{file}`: this landing runs {}'s, not the item's",
            target.name
        );
    }
    let local = target.config.land.to == Target::LocalMain;
    let needs_sign_off = match course::signs_off(root, &target.config, item) {
        Err(e) => return Some(Err(e)),
        Ok(needs) => needs,
    };
    let config_hold = changes && local;
    if !needs_sign_off && !config_hold {
        return None;
    }
    let patch = match patch::identity(root, &target.commit, before) {
        Err(e) => return Some(Err(e)),
        Ok(patch) => patch,
    };
    let signed = match store.events() {
        Err(e) => return Some(Err(e)),
        Ok(events) => course::signed_off(&events, item),
    };
    if signed.as_deref() == Some(patch.as_str()) {
        eprintln!(
            "shuyi-crew: {item} is signed off by the user at its patch now ({patch}): it lands"
        );
        // Taken down already by `sign-off`, but where that was cut off.
        return crate::preview::signed(root, store, item).err().map(Err);
    }
    if !config_hold && !local && target.config.land.pr_ready.is_some() {
        if rebasing {
            // An earlier landing's, ended first.
            return None;
        }
        return match crate::preview::ask(root, store, &target.preview(), item, branch, before) {
            Err(e) => Some(Err(e)),
            Ok(crate::preview::Asked::Push) => {
                eprintln!(
                    "shuyi-crew: {item} waits for the user's sign-off: it is pushed for its pull request, and `land` run again once that is green shows it to them"
                );
                None
            }
            Ok(crate::preview::Asked::Held(why)) => Some(Err(refusal::text(&why))),
        };
    }
    let stale = if signed.is_some() {
        " Its sign-off was for another patch: the result changed since the user saw it."
    } else {
        ""
    };
    let main = &target.config.land.main;
    let why = if config_hold {
        format!(
            "{item} is held: it changes `{file}`, which says what every landing runs, and a landing on the local `{main}` has no pull request's review to see it. The user's sign-off at its patch now ({patch}) unlocks it; the queue goes on without it.{stale}\nthe user looks at `{branch}`, then `shuyi-crew sign-off {item} --ack R<n>`, or merges it into `{main}` by hand; land it again then"
        )
    } else {
        format!(
            "{item} is held: the user signs off its result before it lands, and the journal holds no sign-off of its patch now ({patch}).{stale}\nthe user looks at `{branch}`, then `shuyi-crew sign-off {item} --ack R<n>`; land it again then"
        )
    };
    Some(Err(refusal::text(&why)))
}

/// Why `item` is held for its report (ticket 0107), or `None`: an open
/// start of `item` on `branch` whose run journaled no `report` holds it,
/// since the end report and the course's counts read that event. An item
/// with no open start on `branch` (a session the user runs by hand) lands
/// as it did. A hold is a refusal, checked before any lock and any
/// journaled step, so it counts no retry.
fn unreported(store: &Store, item: &str, branch: &str) -> Result<Option<String>, String> {
    let events = store.events()?;
    let Some(start) = open_starts(&events).into_iter().find(|s| {
        start_item(s).map(String::as_str) == Some(item) && s.branch.as_deref() == Some(branch)
    }) else {
        return Ok(None);
    };
    let reported = events
        .iter()
        .any(|e| matches!(&e.kind, Kind::Report { start: s, .. } if *s == start.id));
    Ok((!reported).then(|| {
        format!(
            "{item} is held: its run ({}) journaled no report, which the end report and the course's counts read; it lands after its report.\nrun `shuyi-crew report {item} --file <json>` first; land it again then",
            start.id
        )
    }))
}

/// The claim check of what `branch` changed since it forked from the
/// target (ticket 0044), the rail that holds with every hook off: the
/// claim refs are fetched from `origin` first, and a path whose resource
/// another live run holds in a way a claim would be refused refuses the
/// landing, in the claim's agent text; a fetch that fails is an error, so
/// nothing lands on stale refs. Nothing is claimed.
fn claims_clear(
    root: &Path,
    store: &Store,
    target: &TargetMain,
    branch: &str,
    before: &str,
) -> Result<(), String> {
    let fork = target.known.merge_base(root, before, &target.commit)?;
    let args = ["diff", "--name-only", "--no-renames", "-z", &fork, before];
    let out = git::run(root, &args)?;
    if !out.status.success() {
        return Err(format!(
            "`git {}` failed: {}",
            args.join(" "),
            git::reason(&out)
        ));
    }
    let changed: Vec<String> = String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect();
    if changed.is_empty() {
        return Ok(());
    }
    let wanted = crate::live::wanted_for(root, &target.config.commands, &changed)?;
    let checked = claim::check(store, root, Some(branch), &wanted)?;
    match checked.verdict {
        claim::Verdict::Granted => Ok(()),
        claim::Verdict::Refused(held) => Err(claim::land_refusal(&held)),
        claim::Verdict::Unknown(why) => Err(format!(
            "{why}: so whether another run holds what this branch changed is unknown (the \
             claim refs were last fetched {}), and `land` never lands on stale ones: \
             nothing landed.\nTry again once {} answers.",
            claim::ago(checked.last_fetch_secs),
            refs::REMOTE
        )),
    }
}

/// What git answered about full commit ids during one landing (ticket
/// 0196): a commit's id names its content and its history, so nothing the
/// landing or another writer does changes the answer. Only a success is
/// kept, and nothing about a branch, `HEAD` or any other ref ever is: those
/// are asked again each time.
#[derive(Default)]
struct Known {
    /// The merge base of two commits.
    merge_bases: RefCell<BTreeMap<(String, String), String>>,
    /// The text of a commit's `shuyi-crew.ron`.
    configs: RefCell<BTreeMap<String, String>>,
}

impl Known {
    /// `git merge-base a b`.
    fn merge_base(&self, root: &Path, a: &str, b: &str) -> Result<String, String> {
        let key = (a.to_owned(), b.to_owned());
        if let Some(base) = self.merge_bases.borrow().get(&key) {
            return Ok(base.clone());
        }
        let base = git::text(root, &["merge-base", a, b])?;
        if git::is_commit_id(a) && git::is_commit_id(b) {
            self.merge_bases.borrow_mut().insert(key, base.clone());
        }
        Ok(base)
    }

    /// The `shuyi-crew.ron` of `commit` as it is written, `None` when it
    /// has none.
    fn config(&self, root: &Path, commit: &str) -> Result<Option<String>, String> {
        if let Some(text) = self.configs.borrow().get(commit) {
            return Ok(Some(text.clone()));
        }
        let spec = format!("{commit}:{}", config::FILE);
        if !git::run(root, &["cat-file", "-e", &spec])?.status.success() {
            return Ok(None);
        }
        let text = git::text(root, &["cat-file", "blob", &spec])?;
        if git::is_commit_id(commit) {
            self.configs
                .borrow_mut()
                .insert(commit.to_owned(), text.clone());
        }
        Ok(Some(text))
    }
}

/// The commit an item lands onto, and its `shuyi-crew.ron`, which judges
/// the item (ticket 0031).
struct TargetMain {
    /// `origin/<main>`, fetched, or the local `<main>`.
    name: String,
    /// Its commit.
    commit: String,
    /// Its `shuyi-crew.ron`.
    config: Config,
    /// What git said of full commit ids since it was read.
    known: Known,
}

impl TargetMain {
    fn preview(&self) -> crate::preview::Onto {
        crate::preview::Onto {
            config: self.config.clone(),
            commit: self.commit.clone(),
        }
    }

    /// The target of the worktree `root`, whose `shuyi-crew.ron` is
    /// `worktree`: `origin/<main>`, fetched first, for a project landing by
    /// pull request; the local `<main>` otherwise.
    fn read(root: &Path, worktree: &Config) -> Result<Self, String> {
        let main = &worktree.land.main;
        let name = match worktree.land.to {
            Target::PullRequest => {
                fetch_main(root, main).map_err(|e| {
                    format!(
                        "{}'s `{main}` can't be fetched, so its `{}`, which judges the item, can't be read: {e}",
                        refs::REMOTE,
                        config::FILE
                    )
                })?;
                format!("{}/{main}", refs::REMOTE)
            }
            Target::LocalMain => main.clone(),
        };
        let commit = git::text(
            root,
            &["rev-parse", "--verify", &format!("{name}^{{commit}}")],
        )?;
        let known = Known::default();
        let config = config_at(root, &known, &commit, &name, &worktree.land)?;
        Ok(Self {
            name,
            commit,
            config,
            known,
        })
    }
}

/// The `shuyi-crew.ron` of `commit` (`name` in messages), which must land
/// where `worktree` (the worktree's `land`) says: a target with none, or
/// one that names another target, is refused, and the item that adds or
/// moves it is landed by hand.
fn config_at(
    root: &Path,
    known: &Known,
    commit: &str,
    name: &str,
    worktree: &config::Land,
) -> Result<Config, String> {
    let file = config::FILE;
    let Some(text) = known.config(root, commit)? else {
        return Err(format!(
            "{name} has no `{file}`: land runs what the main it lands on names, so the item that adds it is landed by hand"
        ));
    };
    let target = config::parse(&text).map_err(|e| format!("{name}'s {e}"))?;
    if target.land.to != worktree.to || target.land.main != worktree.main {
        return Err(format!(
            "{name}'s `{file}` lands on {:?} `{}`, and this worktree's on {:?} `{}`: land runs what the main it lands on names, so an item that moves where items land is landed by hand",
            target.land.to, target.land.main, worktree.to, worktree.main
        ));
    }
    Ok(target)
}

/// Whether the diff from `fork` to `before` changes `shuyi-crew.ron`.
fn changes_config(root: &Path, fork: &str, before: &str) -> Result<bool, String> {
    let out = git::run(root, &["diff", "--quiet", fork, before, "--", config::FILE])?;
    match out.status.code() {
        Some(0) => Ok(false),
        Some(1) => Ok(true),
        _ => Err(format!(
            "`git diff {fork} {before} -- {}` failed: {}",
            config::FILE,
            git::reason(&out)
        )),
    }
}

/// The first 12 characters of `commit`.
fn short(commit: &str) -> &str {
    commit.get(..12).unwrap_or(commit)
}

/// A rebase or a merge a landing left in progress, as it was seen.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Left {
    /// Which of the two.
    bring: Bring,
    /// The file git writes once as it begins: what it says, and when it
    /// was written, so another one begun since is never taken for it.
    mark: (String, Option<std::time::SystemTime>),
}

impl Left {
    /// The one `file` marks, if it is there.
    fn at(bring: Bring, file: &Path) -> Option<Self> {
        let says = fs::read_to_string(file).ok()?;
        let written = fs::metadata(file).and_then(|m| m.modified()).ok();
        Some(Self {
            bring,
            mark: (says, written),
        })
    }
}

/// The branch of the worktree `root`, and a landing's rebase or merge left
/// in progress there: a rebase detaches `HEAD`, and the branch it works on
/// is in `rebase-merge/head-name` (or `rebase-apply`'s); a landing's merge
/// of `main` (ticket 0181) keeps the branch, and its `MERGE_MSG` is the
/// landing's own (a merge of the user's is not).
fn worktree_branch(root: &Path) -> Result<(String, Option<Left>), String> {
    let path = |name: &str| {
        git::text(
            root,
            &["rev-parse", "--path-format=absolute", "--git-path", name],
        )
        .map(PathBuf::from)
    };
    if let Some(branch) = git::current_branch(root)? {
        let own = fs::read_to_string(path("MERGE_MSG")?)
            .is_ok_and(|m| m.starts_with("shuyi-crew land ") && m.contains(": merge "));
        let left = if own {
            Left::at(Bring::Merge, &path("MERGE_HEAD")?)
        } else {
            None
        };
        return Ok((branch, left));
    }
    for dir in ["rebase-merge", "rebase-apply"] {
        let dir = path(dir)?;
        if let Ok(name) = fs::read_to_string(dir.join("head-name"))
            && let Some(branch) = name.trim().strip_prefix("refs/heads/")
        {
            let left = Left::at(Bring::Rebase, &dir.join("onto"));
            return Ok((branch.to_owned(), left));
        }
    }
    Err(git::DETACHED.to_owned())
}

/// The item's `before` is on `target` already: a landing of it that
/// merged, its event lost (it was killed), or a branch with nothing of its
/// own. A merge a landing of it began (its `take` is in the journal) and
/// whose `merge` event is missing is journaled now; then it ends, exit 0.
fn on_main_already(
    root: &Path,
    store: &Store,
    item: &str,
    target: &TargetMain,
    before: &str,
) -> Result<ExitCode, String> {
    let events = store.events()?;
    let began = events.iter().any(|e| {
        matches!(&e.kind, Kind::LandLock { item: i, action, .. } if i == item && action == "take")
    });
    let merged = events.iter().any(|e| {
        matches!(&e.kind, Kind::LandStep { item: i, step, ok: true, commit: Some(c), .. }
            if i == item && (step == "merge" || step == "push") && c == before)
    });
    let local = target.config.land.to == Target::LocalMain;
    if local && began && !merged {
        store.lock()?.append(
            Kind::LandStep {
                item: item.to_owned(),
                step: Journaled::Merge.name().to_owned(),
                ok: true,
                code: None,
                log: None,
                commit: Some(before.to_owned()),
                paths: Vec::new(),
                ms: None,
            },
            &Writer::here(root),
        )?;
        println!(
            "{item} is on {} already, at {before}: its landing merged it, and its `merge` event, which never reached the journal, is written now",
            target.name
        );
    } else {
        println!(
            "{item} is on {} already, at {before}: nothing to land",
            target.name
        );
    }
    Ok(ExitCode::SUCCESS)
}

/// The refusal of a `land` of `item` while a lander of it runs in this
/// clone: queued behind it, its `land-queued` written.
fn queued_behind_itself(root: &Path, store: &Store, item: &str) -> String {
    let holder = read_holder(|| store.lander_holder(item));
    let (branch, attempt) = holder.as_ref().map_or((None, None), |h| {
        (Some(h.branch.clone()), h.attempt.clone())
    });
    let written = store.lock().and_then(|lock| {
        lock.append(
            Kind::LandQueued {
                item: item.to_owned(),
                behind: Some(item.to_owned()),
                behind_branch: branch.clone(),
                attempt: attempt.clone(),
            },
            &Writer::here(root),
        )
    });
    let mut text = format!(
        "{item} is queued: a lander of {item} runs in this clone already{}, and works in its worktree",
        branch
            .as_deref()
            .map_or_else(String::new, |b| format!(" (on `{b}`)"))
    );
    if let Err(e) = written {
        let _ = write!(text, " (its `land-queued` wasn't journaled: {e})");
    }
    let _ = write!(
        text,
        "\nwhat frees it: that lander ends, pushed or merged, failed or stopped\nno notification reaches this run: run `shuyi-crew land {item}` again once that lander has ended"
    );
    text
}

/// A holder record that its holder writes right after it takes its lock:
/// read again for a moment while it is still empty.
fn read_holder(read: impl Fn() -> Option<LandHolder>) -> Option<LandHolder> {
    for _ in 0..20 {
        if let Some(holder) = read() {
            return Some(holder);
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    None
}

/// What a step that failed says: why, and the output of its command.
struct Failure {
    why: String,
    output: Option<String>,
    /// A push whose outcome isn't known: the branch is kept as pushed.
    uncertain: bool,
    /// Nothing failed: every slot for local work was taken for too long.
    queued: bool,
}

impl Failure {
    fn new(why: impl Into<String>) -> Self {
        Self {
            why: why.into(),
            output: None,
            uncertain: false,
            queued: false,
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
    /// The worktree's own build of `shuyi-crew`, if its `shuyi-crew.ron`
    /// names one: as the hand-off read it, before the landing changes it.
    crew: Option<&'a crate::handoff::Crew>,
    /// The `shuyi-crew.ron` of the commit it lands onto: what it runs.
    config: Config,
    /// That commit's name: `origin/<main>` or `<main>`.
    target: String,
    store: &'a Store,
    item: &'a str,
    branch: String,
    /// This attempt, `<clone>-<folder>`: in the lock it takes and its
    /// events (ticket 0031).
    attempt: String,
    /// The rebase or merge an earlier landing left in progress here, if
    /// any: aborted once the lock is held, if it is still there.
    left: Option<Left>,
    /// This item's lander lock in this clone, held for the landing's life.
    _item_lock: LandLock,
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
    logs: LogFolder,
    /// Whether this landing has begun to change the worktree (it holds the
    /// lock): only then does a failure put it back.
    mutated: bool,
    /// Whether the item is out (pushed, or merged into `main`): nothing
    /// after that puts the branch back.
    published: bool,
    /// What it said already while it waited for the lock, each said once.
    said: Said,
    /// Whether `origin` had the branch as it is, so nothing was pushed.
    already: bool,
    /// When the step now running began: the last step's event, or the
    /// lock's take (ticket 3708 journals each step's duration).
    mark: std::cell::Cell<std::time::Instant>,
    /// The commit the guard of reserved ids checked, and what it passed
    /// on: re-checked right before the push or merge (ticket 0036).
    guarded: Option<(String, crate::id::Guarded)>,
    /// The commit published, once pushed or merged.
    at: Option<String>,
    /// What git said of full commit ids in this landing.
    known: Known,
    /// Between two looks at a lock or a slot another landing has.
    every: Duration,
    /// How much longer it may wait for a slot, all its waits together;
    /// `None` for as long as it takes ([`Self::slot`]).
    slot_wait: Option<Duration>,
}

impl Lander<'_> {
    /// Runs `steps`, the lock taken by the first: a queued landing is a
    /// refusal (exit 3); a failed step, the failure's message.
    fn run(
        mut self,
        steps: &[Step],
        every: Duration,
        wait: Option<Duration>,
    ) -> Result<Self, String> {
        for (i, step) in steps.iter().enumerate() {
            let done = if STOPPED.load(Ordering::SeqCst) {
                Err(Failure::new("stopped"))
            } else if let Step::Take { lock, .. } = step {
                match self.take(*lock, every, wait) {
                    Ok(Took::Taken) => {
                        crash_point("taken");
                        Ok(())
                    }
                    Ok(Took::Queued(text)) => return Err(refusal::text(&text)),
                    Err(failure) => Err(failure),
                }
            } else {
                self.step(step)
            };
            if let Err(failure) = done {
                let releases = releases_on_failure(steps, i, self.adopted.is_some());
                let said = self.fail(step, &failure, releases);
                return Err(if failure.queued {
                    refusal::text(&said)
                } else {
                    said
                });
            }
        }
        Ok(self)
    }

    fn note(&self, kind: Kind) -> Result<(), String> {
        self.store
            .lock()?
            .append(kind, &Writer::here(self.root))
            .map(|_| ())
    }

    /// A `land-lock` event: a `take`'s carries this attempt.
    fn lock_event(&self, item: &str, lock: Lock, action: &str, why: &str) -> Result<(), String> {
        // The first step's time starts once the lock is the lander's.
        self.mark.set(std::time::Instant::now());
        self.note(Kind::LandLock {
            item: item.to_owned(),
            lock: lock_name(lock).to_owned(),
            action: action.to_owned(),
            why: why.to_owned(),
            attempt: (action == "take").then(|| self.attempt.clone()),
        })
    }

    /// A `land-released` event: the lock of `item`, on `branch`, let go
    /// of with the item not on `main` (ticket 0031).
    fn released(
        &self,
        item: &str,
        branch: &str,
        attempt: Option<&str>,
        why: &str,
    ) -> Result<(), String> {
        self.note(Kind::LandReleased {
            item: item.to_owned(),
            item_branch: branch.to_owned(),
            attempt: attempt.map(str::to_owned),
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

    fn step(&mut self, step: &Step) -> Result<(), Failure> {
        match step {
            Step::Take { .. } => Err(Failure::new("the lock is taken apart from the steps")),
            Step::Rebase { onto, fetch } => self.rebase(onto, *fetch),
            Step::Run(command) => self.command(*command),
            Step::Ids => self.ids_guard(),
            Step::Push => self.push(),
            Step::PushBranch => self.push_branch(),
            Step::Merge { into } => self.merge(into),
            Step::Release(_) => {
                self.held = None;
                self.recorded(self.lock_event(self.item, Lock::File, "release", "landed"));
                Ok(())
            }
        }
    }

    /// Takes the lock. While another landing holds it, the landing is
    /// queued ([`busy`]): it returns at once, its `land-queued` written, or,
    /// given `--wait`, waits until then, looking every `every`, and is
    /// queued past it. Never a failure: nothing was changed.
    fn take(
        &mut self,
        lock: Lock,
        every: Duration,
        wait: Option<Duration>,
    ) -> Result<Took, Failure> {
        let deadline = match wait {
            None => None,
            Some(w) => Some(Instant::now().checked_add(w).ok_or_else(|| {
                Failure::new(format!(
                    "`--wait` of {}s is past what the clock can count",
                    w.as_secs()
                ))
            })?),
        };
        let mut queued = false;
        loop {
            let holding = match lock {
                Lock::File => {
                    let me = LandHolder {
                        item: self.item.to_owned(),
                        branch: self.branch.clone(),
                        attempt: Some(self.attempt.clone()),
                    };
                    if let Some(held) = self.store.try_land(&me)? {
                        self.held = Some(Held::File(held));
                        self.lock_event(self.item, lock, "take", "taken")?;
                        return Ok(Took::Taken);
                    }
                    Holding::file(read_holder(|| self.store.land_holder()))
                }
                Lock::Ref => match self.try_ref(deadline)? {
                    Tried::Taken => return Ok(Took::Taken),
                    Tried::Again => continue,
                    Tried::Busy(holding) => holding,
                },
            };
            let wait_left = deadline.is_some_and(|d| Instant::now() < d);
            let text = self.held_text(&holding, wait);
            if !queued {
                queued = true;
                self.note(Kind::LandQueued {
                    item: self.item.to_owned(),
                    behind: holding.item.clone(),
                    behind_branch: holding.branch.clone(),
                    attempt: holding.attempt.clone(),
                })?;
                if wait_left {
                    eprintln!(
                        "shuyi-crew: waiting for the land lock, for at most {}s: {}",
                        wait.map_or(0, |w| w.as_secs()),
                        text.lines().next().unwrap_or_default()
                    );
                }
            }
            if busy(LockVerdict::Wait, wait_left) == LockVerdict::Queued {
                return Ok(Took::Queued(text));
            }
            let pause = deadline.map_or(every, |d| {
                d.saturating_duration_since(Instant::now()).min(every)
            });
            sleep(pause)?;
        }
    }

    /// What a run queued behind `holding` is told (ticket 0031): who holds
    /// the lock, what frees it, and, on its last line, when to run `land`
    /// again. It names no way to take the lock but the stale-lock rule.
    fn held_text(&self, holding: &Holding, wait: Option<Duration>) -> String {
        let item = self.item;
        let main = &self.config.land.main;
        let origin = refs::REMOTE;
        let mut text = format!(
            "{item} is queued: the land lock is held by {}",
            holding.who()
        );
        if let Some(w) = wait {
            let _ = write!(text, " (waited {}s, its `--wait`)", w.as_secs());
        }
        if let Some(attempt) = &holding.attempt {
            let whose = if self.holder_here(attempt) {
                "this clone's"
            } else {
                "another clone's"
            };
            let _ = write!(text, ", attempt {attempt}, {whose}");
        }
        text.push_str("\nwhat frees it:");
        let mut line = |l: String| {
            let _ = write!(text, "\n- {l}");
        };
        let again = match &holding.state {
            HoldState::Merging => {
                line(format!(
                    "that landing ends: merged into `{main}`, or failed or stopped, which lets go of the lock at once"
                ));
                format!(
                    "once {} is on `{main}` or its landing has ended",
                    holding.named()
                )
            }
            HoldState::Landing { host } => {
                line(
                    if self.config.land.side_by_side() {
                        "that landing has merged its pull request, or left it: it holds the lock for that alone"
                    } else {
                        "that landing fails or is stopped, which lets go of it at once; once pushed, it is held until its pull request merges or closes"
                    }
                    .to_owned(),
                );
                line(format!(
                    "if that lander is gone, the next `land` on its machine ({host}) lets go of it (the stale-lock rule); if that machine is gone too, the user frees it (`shuyi-crew --help`, `land`)"
                ));
                format!(
                    "once that landing fails, or its pull request merges or closes ({})",
                    holding.named()
                )
            }
            HoldState::Pushed => {
                line("its pull request merges or closes; nothing else".to_owned());
                format!("once {}'s pull request merges or closes", holding.named())
            }
            HoldState::Unknown => "later".to_owned(),
        };
        if self.config.land.to == Target::PullRequest && !self.config.land.host_checks {
            line("if the host runs the project's checks on each pull request, `land.host_checks: true` in `shuyi-crew.ron` lets finished items run their CI side by side, none queued behind another".to_owned());
        }
        if self.config.land.to == Target::PullRequest && holding.state != HoldState::Unknown {
            line(format!(
                "its merge is seen here only after a fetch shows it on {origin}'s `{main}`: the next `land` fetches before it looks"
            ));
            line(format!(
                "a closed pull request frees the lock at the next `land` that looks ({}), and nothing before one: the course's watcher frees it at a merge alone",
                match Reader::of(self.root, &self.config) {
                    Reader::Command(_) => "`land.pr_state` answers `closed`",
                    Reader::GitHub(_) => "GitHub says it is closed",
                    Reader::Nobody => "its branch gone from origin",
                }
            ));
            match &holding.attempt {
                Some(attempt) if self.holder_here(attempt) => line(
                    "a `land-released` this clone writes for it is in this clone's journal; a release another clone's `land` makes (it saw the pull request closed) is not".to_owned(),
                ),
                Some(_) => line(
                    "its holder is another clone's: a release it makes is in that clone's journal, never this one's".to_owned(),
                ),
                None => {}
            }
        }
        let _ = write!(
            text,
            "\nno notification reaches this run (ticket 3752 isn't done): run `shuyi-crew land {item}` again {again}"
        );
        text
    }

    /// Whether the attempt `attempt` is this clone's: this clone's journal
    /// has its `take`. An earlier attempt here at the same item doesn't
    /// make another clone's lock this clone's.
    fn holder_here(&self, attempt: &str) -> bool {
        self.store.events().is_ok_and(|events| {
            events.iter().any(|e| {
                matches!(&e.kind, Kind::LandLock { action, attempt: Some(a), .. }
                    if action == "take" && a == attempt)
            })
        })
    }

    /// One look at the land ref: taken, freed (look again), or busy. Past
    /// `deadline`, a pushed lock is never taken over.
    fn try_ref(&mut self, deadline: Option<Instant>) -> Result<Tried, String> {
        let me = me();
        let Some(commit) = refs::listed(self.root, LAND_REF)? else {
            // A new push of a branch `land.pr_state` can't be given would
            // be read by `origin` alone: refused before the lock. Its own
            // lock pushed before, taken over below, isn't.
            if matches!(Reader::of(self.root, &self.config), Reader::Command(_))
                && !branch_name(&self.branch)
            {
                return Err(format!(
                    "`{}` can't be given to `land.pr_state`: a branch that lands by pull request is letters, digits, `.`, `_`, `-` and `/`, not all digits, and doesn't start with `-`",
                    self.branch
                ));
            }
            let record = Record::taken(
                self.item,
                &self.branch,
                &self.config.land.main,
                &me,
                &self.attempt,
            );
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
            return Ok(Tried::Busy(Holding::unknown(format!(
                "{LAND_REF} at {commit}, which isn't a land lock this program reads"
            ))));
        };
        // Its own item, on its own branch, landing on the same main: a
        // profile naming another main can't take over a push made for this
        // one.
        let mine = self.owns(&record);
        let busy = |note: Option<String>| Ok(Tried::Busy(Holding::of(&record, note)));
        match verdict(self.see(&record, &me, deadline), mine) {
            LockVerdict::Wait | LockVerdict::Queued => busy(None),
            // Stopped (Ctrl-C) since the look: nothing is let go of.
            LockVerdict::Free(_) if STOPPED.load(Ordering::SeqCst) => busy(None),
            LockVerdict::Free(freed) => {
                // Refused (offline), or moved since it was read: looked at
                // again only after a pause, so a refusal never spins.
                if let Err(why) = refs::delete(self.root, LAND_REF, &commit) {
                    return busy(Some(format!("{} but not let go of: {why}", freed.word())));
                }
                eprintln!(
                    "shuyi-crew: let go of the land lock of {}: {}",
                    record.item,
                    freed.word()
                );
                // A merge lets go with the item on `main`; any other freeing
                // without it (ticket 0031).
                match freed {
                    Freed::Merged => {
                        self.lock_event(&record.item, Lock::Ref, "release", freed.word())?;
                    }
                    Freed::Closed | Freed::HolderGone => self.released(
                        &record.item,
                        &record.branch,
                        record.attempt.as_deref(),
                        freed.word(),
                    )?,
                }
                Ok(Tried::Again)
            }
            // The look (the project's `land.pr_state`) may have taken
            // the rest of `--wait`: no landing starts past it.
            LockVerdict::Adopt if deadline.is_some_and(|d| Instant::now() >= d) => busy(None),
            LockVerdict::Adopt => {
                // Say who takes it over before any work, by compare-and-swap,
                // so two landings of the item never both do; the record it
                // replaces is put back if this landing fails. The lock names
                // this attempt while it does.
                let adopting = Record {
                    adopter: Some(me),
                    attempt: Some(self.attempt.clone()),
                    ..record.clone()
                };
                let new = record_after(self.root, &commit, &adopting)?;
                if let Err(why) = refs::replace(self.root, LAND_REF, &commit, &new) {
                    // The update may have reached `origin` all the same: the
                    // ref says whether it is this landing's now.
                    match refs::listed(self.root, LAND_REF) {
                        Ok(Some(now)) if now == new => {}
                        Ok(_) => {
                            return busy(Some(format!("not taken over: {why}")));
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

    /// The last line of a landing that ended well: where the item is.
    fn done(&self) -> String {
        let (item, branch) = (self.item, &self.branch);
        let head = self.at.as_deref().unwrap_or_default();
        let land = &self.config.land;
        if land.side_by_side() {
            let already = if self.already {
                ", as it is already: nothing new to push"
            } else {
                ""
            };
            return format!(
                "pushed {item} ({branch}) at {head} for its pull request{already}; its checks run on the host, beside the other items'"
            );
        }
        match land.to {
            Target::LocalMain => format!("landed {item} on {} at {head}", land.main),
            Target::PullRequest => format!(
                "pushed {item} ({branch}) at {head} for its pull request; the land lock is held until it merges or closes"
            ),
        }
    }

    /// Whether the land ref's `record` is of this item, on this branch,
    /// landing on the same `main`.
    fn owns(&self, record: &Record) -> bool {
        record.item == self.item
            && record.branch == self.branch
            && record.main == self.config.land.main
    }

    /// When this landing looks again at what it saw as it began: the end
    /// of a sentence.
    fn since(&self) -> &'static str {
        if self.config.land.side_by_side() {
            "since the landing began"
        } else {
            "while the landing waited for the lock"
        }
    }

    /// What this lander sees of the land ref `record` ([`see`]), what the
    /// look has to say said once.
    fn see(&mut self, record: &Record, me: &Me, deadline: Option<Instant>) -> LockHeld {
        let said = &mut self.said;
        see(self.root, &self.config, record, me, deadline, &mut |note| {
            said.say(note);
        })
    }

    /// Aborts the rebase or merge an earlier landing left in progress here,
    /// if it is still the one seen before the lock.
    fn abort_left(&mut self) -> Result<(), Failure> {
        // A rebase an earlier landing of the item left in progress: that
        // landing is dead (no lander of the item runs in this clone but
        // this one, and this one holds the lock), so it is aborted, which
        // puts the branch back where it was (ticket 0031).
        // Its merge of `main` into a pushed branch, the same (ticket 0181).
        // Looked at again now the lock is held: one ended, or begun, while
        // it waited is the user's, and is never aborted.
        if let Some(left) = self.left.take() {
            let what = left.bring.command();
            let now = worktree_branch(self.root).ok();
            if now.as_ref() != Some(&(self.branch.clone(), Some(left))) {
                return Err(Failure::new(format!(
                    "the {what} an earlier landing left in progress here changed {}: it is left as it is; end or finish what is in progress, then land again",
                    self.since()
                )));
            }
            eprintln!(
                "shuyi-crew: an earlier landing of {} left a {what} in progress: aborting it",
                self.item
            );
            let out = git::run(self.root, &[what, "--abort"])?;
            if !out.status.success() {
                return Err(Failure::new(format!(
                    "an earlier landing left a {what} in progress here, and `git {what} --abort` failed: {}; end it by hand, then land again",
                    git::reason(&out)
                )));
            }
        }
        Ok(())
    }

    /// Rebases the branch on `onto`, a conflict the project calls
    /// mechanical taken from `onto`.
    fn rebase(&mut self, onto: &str, fetch: bool) -> Result<(), Failure> {
        // Before anything changes the worktree: the checks may rebuild the
        // program this landing runs (ticket 0209).
        if let Some(crew) = self.crew {
            crate::handoff::keep_name(self.root, crew, &folder_name(&self.logs));
        }
        self.abort_left()?;
        // Looked at again now the lock is held: a change made while it
        // waited is the user's, and a failure's cleanup would take it.
        let changes = changes(self.root)?;
        if !changes.is_empty() {
            return Err(Failure::new(format!(
                "the worktree changed {}: commit the change, or set it aside, then land again: {}",
                self.since(),
                named(&changes, &self.store.report_file(&self.branch))
            )));
        }
        // A commit made while it waited would be lost by a failure's reset
        // to where the branch was before: the landing starts again instead.
        let (branch, head) = git::branch_and_head(self.root)?;
        let head = head.unwrap_or_default();
        if branch != self.branch || head != self.before {
            return Err(Failure::new(format!(
                "the branch moved {} (now `{branch}` at {head}): land again",
                self.since()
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
        // What runs is `onto`'s `shuyi-crew.ron`: the one read before the
        // lock, unless `main` moved since and changed it.
        let at_onto = config_at(
            self.root,
            &self.known,
            &self.onto,
            &self.target,
            &self.config.land,
        )?;
        if at_onto != self.config {
            return Err(Failure::new(format!(
                "{}'s `{}` changed {}: land again, to run what it names now",
                self.target,
                config::FILE,
                self.since()
            )));
        }
        self.fork = self.known.merge_base(self.root, &self.before, &self.onto)?;
        let stays = self.fork != self.onto && fetch && self.stays_as_pushed();
        let mut taken = if self.fork == self.onto {
            Vec::new()
        } else if stays {
            eprintln!(
                "shuyi-crew: {onto} moved, and nothing the checks of {} depend on changed: it stays as pushed, and its checks count",
                self.branch
            );
            Vec::new()
        } else if let Some(tip) = self.pushed_tip(fetch) {
            // A pushed branch is never rewritten: `main` comes in by a
            // merge, so the push is a fast-forward (ticket 0181).
            eprintln!(
                "shuyi-crew: merging {onto} into {}, which {} has at {tip}: a rebase would rewrite it",
                self.branch,
                refs::REMOTE
            );
            let message = format!("shuyi-crew land {}: merge {onto}", self.item);
            let out = merge_in(self.root, &self.branch, &message, &self.onto)?;
            if !out.status.success() {
                crash_point("rebase");
            }
            self.resolve(out, onto, Bring::Merge)?
        } else {
            eprintln!("shuyi-crew: rebasing {} on {onto}", self.branch);
            let out = rebase(self.root, &["rebase", "--no-autosquash", &self.onto])?;
            if !out.status.success() {
                crash_point("rebase");
            }
            self.resolve(out, onto, Bring::Rebase)?
        };
        taken.sort();
        taken.dedup();
        // What is published has `onto` (but for a branch left as pushed)
        // and the branch's pushed tip: read from the commit, never assumed
        // from a git command's exit.
        let head = git::head(self.root)?;
        let has = |commit: &str| {
            head.as_deref()
                .is_some_and(|head| is_ancestor(self.root, commit, head))
        };
        if !(stays || has(&self.onto)) || !self.remote_branch.as_deref().is_none_or(has) {
            return Err(Failure::new(format!(
                "git said {} took {onto} in, but its commit ({}) lacks {onto} or the branch's pushed commit: nothing is published",
                self.branch,
                head.as_deref().unwrap_or("none")
            )));
        }
        self.step_event(Journaled::Rebase, true, None, None, head, taken)?;
        Ok(())
    }

    /// Whether the branch is left as `origin` has it though `main` moved
    /// (ticket 0212): side by side, when its pull request is ready as it
    /// is, its checks green and depending on nothing that merged since. A
    /// push would only run them all again. In any doubt `main` comes in: a
    /// commit not pushed yet, a check that failed or still runs, a
    /// conflict, a draft, or an answer that can't be read.
    fn stays_as_pushed(&self) -> bool {
        self.config.land.side_by_side()
            && self.remote_branch.as_deref() == Some(self.before.as_str())
            && matches!(
                ready::now(self.root, &self.config, &self.branch),
                Ready::Yes
            )
    }

    /// A slot for work the landing does on this machine, side by side: the
    /// project's commands, and a push that runs its hook (ticket 0212).
    /// `None` where the land lock already lets one landing at a time work.
    /// While others have every slot it waits, saying whose they are, and
    /// past its time it is queued.
    fn slot(&mut self) -> Result<Option<LandLock>, Failure> {
        if !self.config.land.side_by_side() {
            return Ok(None);
        }
        let me = LandHolder {
            item: self.item.to_owned(),
            branch: self.branch.clone(),
            attempt: Some(self.attempt.clone()),
        };
        let slots = self.config.land.local_at_once;
        let began = Instant::now();
        let mut said = false;
        loop {
            let holders = match self.store.try_slot(slots, &me)? {
                Ok(slot) => {
                    if said {
                        // The step's time is its own, not the wait's.
                        self.mark.set(Instant::now());
                        self.slot_wait = self
                            .slot_wait
                            .map(|left| left.saturating_sub(began.elapsed()));
                    }
                    return Ok(Some(slot));
                }
                Err(holders) => holders,
            };
            let whose = if holders.is_empty() {
                "another landing".to_owned()
            } else {
                let each: Vec<String> = holders
                    .iter()
                    .map(|h| format!("{} (`{}`)", h.item, h.branch))
                    .collect();
                each.join(", ")
            };
            let left = self
                .slot_wait
                .map(|wait| wait.saturating_sub(began.elapsed()));
            if left.is_some_and(|left| left.is_zero()) {
                return Err(Failure {
                    queued: true,
                    ..Failure::new(format!(
                        "this clone runs the project's commands for {slots} landing(s) at once \
                         (`land.local_at_once`), and {whose} did for as long as it waited"
                    ))
                });
            }
            if !said {
                said = true;
                eprintln!(
                    "shuyi-crew: waiting to run the project's commands, which {whose} does now{}",
                    left.map_or_else(String::new, |left| format!(
                        ", for at most {}s",
                        left.as_secs()
                    ))
                );
            }
            sleep(left.map_or(self.every, |left| left.min(self.every)))?;
        }
    }

    /// The item's branch's commit on `origin` that a rebase on `onto`
    /// would leave out, if any (ticket 0181): `onto` is merged in then.
    /// By pull request (`fetch`), `origin`'s branch as read at this step;
    /// on a local `main`, this clone's `origin/<branch>`, read without the
    /// network. Only a commit the branch has counts: a branch that went
    /// its own way since is rebased as before.
    fn pushed_tip(&self, fetch: bool) -> Option<String> {
        let tip = if fetch {
            self.remote_branch.clone()
        } else {
            let name = format!("refs/remotes/{}/{}^{{commit}}", refs::REMOTE, self.branch);
            git::run(self.root, &["rev-parse", "--verify", "--quiet", &name])
                .ok()
                .filter(|out| out.status.success())
                .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        };
        tip.filter(|tip| {
            is_ancestor(self.root, tip, &self.before) && !is_ancestor(self.root, tip, &self.onto)
        })
    }

    /// Goes on with a rebase on `onto`, or a merge of it (`bring`), whose
    /// last command gave `out`, each conflict `land.mechanical` names
    /// taken from `main`, until it ends: the paths taken. Any other
    /// conflict, or one in a path the item deleted and `main` changed,
    /// aborts it and fails.
    fn resolve(
        &mut self,
        mut out: Output,
        onto: &str,
        bring: Bring,
    ) -> Result<Vec<String>, Failure> {
        let main = self.config.land.main.clone();
        let mut taken = Vec::new();
        while !out.status.success() {
            let conflicted = conflicted(self.root)?;
            let what = bring.what();
            if conflicted.is_empty() {
                bring.abort(self.root);
                return Err(Failure::new(format!(
                    "the {what} {onto} failed: {}",
                    git::reason(&out)
                )));
            }
            let mechanical = self.mechanical(&conflicted, bring)?;
            let left: Vec<&String> = conflicted
                .iter()
                .filter(|p| !mechanical.contains(p))
                .collect();
            if !left.is_empty() {
                bring.abort(self.root);
                let list = left
                    .iter()
                    .map(|p| p.as_str())
                    .collect::<Vec<_>>()
                    .join(", ");
                let _ = self.step_event(Journaled::Rebase, false, None, None, None, Vec::new());
                return Err(Failure::new(match self.config.land.mechanical {
                    Some(_) => format!(
                        "the {what} {onto} conflicts in {list}, which `land.mechanical` doesn't take from {main}"
                    ),
                    None => format!(
                        "the {what} {onto} conflicts in {list} (no `land.mechanical` takes a conflict from {main})"
                    ),
                }));
            }
            // A path the item's commit deleted and `main` changed: taking
            // `main`'s side would bring it back on the item, and nothing
            // after the rebase need remove it again (ticket 0031).
            let (main_stage, item_stage) = bring.stages();
            let mut deleted = Vec::new();
            for path in &conflicted {
                let stages = stages(self.root, path)?;
                if stages.contains(&main_stage) && !stages.contains(&item_stage) {
                    deleted.push(path.as_str());
                }
            }
            if !deleted.is_empty() {
                bring.abort(self.root);
                let _ = self.step_event(Journaled::Rebase, false, None, None, None, Vec::new());
                return Err(Failure::new(format!(
                    "the {what} {onto} conflicts in {}, which the item deleted and {main} changed: taking {main}'s side would bring it back on the item, so it isn't taken, even though `land.mechanical` names it; bring the item up to date with {main} by hand",
                    deleted.join(", ")
                )));
            }
            for path in &conflicted {
                let ours = git::run(self.root, &["checkout", bring.main_side(), "--", path])?;
                if ours.status.success() {
                    git::text(self.root, &["add", "--", path])?;
                } else {
                    // `main` deleted it: the deletion is staged.
                    git::text(self.root, &["rm", "--quiet", "--force", "--", path])?;
                }
            }
            taken.extend(conflicted);
            let nothing = git::run(self.root, &["diff", "--cached", "--quiet"])?;
            out = if bring == Bring::Merge {
                // A merge commits once, even with nothing of `main`'s left.
                rebase(self.root, &["commit", "--quiet", "--no-edit"])?
            } else if nothing.status.success() {
                rebase(self.root, &["rebase", "--skip"])?
            } else {
                rebase(self.root, &["rebase", "--continue"])?
            };
        }
        Ok(taken)
    }

    /// Which of `conflicted` the project's `land.mechanical` takes from
    /// `main`; none without it.
    fn mechanical(&self, conflicted: &[String], bring: Bring) -> Result<Vec<String>, Failure> {
        let Some(line) = &self.config.land.mechanical else {
            return Ok(Vec::new());
        };
        let command = ProjectCommand::new(
            "land.mechanical",
            &with_jobs(line, Share::here().jobs),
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
                bring.abort(self.root);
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
        match crate::id::guard(self.root, &self.config, &self.onto) {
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
                    queued: false,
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
                queued: false,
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
        if let Err(errors) = crate::id::still_reserved(self.root, &self.config, guarded) {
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
        let lines: Vec<(String, String)> = match self.config.land.line(command) {
            Some(line) => vec![(format!("land.{name}"), line.to_owned())],
            None => self
                .config
                .commands
                .checks
                .iter()
                .enumerate()
                .map(|(i, line)| (format!("commands.checks[{i}]"), line.clone()))
                .collect(),
        };
        let log = self.logs.join(format!("{name}.log"));
        fs::write(&log, "").map_err(|e| format!("{}: {e}", log.display()))?;
        let slot = self.slot()?;
        // What the project's checks hold is learned from (ticket 0189);
        // `land.checks` where the host runs the real ones says too little.
        let all = match command {
            Command::ProjectChecks => true,
            Command::Checks => !self.config.land.host_checks,
            _ => false,
        };
        let watched = (all && !lines.is_empty())
            .then(|| Watched::start(self.root, self.store, &self.branch, Some(self.item)))
            .flatten();
        let mut code = None;
        for (field, line) in &lines {
            // Made as it starts: its share is read then (ticket 0229).
            let command = ProjectCommand::new(field, line, &self.placeholders());
            let command = command.judged_by(&self.onto);
            eprintln!("shuyi-crew: {name}: {}", command.line);
            let ran = capture(self.root, &command, None, Some(&log), None)?;
            code = ran.status.code();
            if !ran.status.success() {
                self.step_event(step, false, code, Some(&log), None, Vec::new())?;
                return Err(Failure {
                    why: format!("{} {}", command.name(), exited(ran.status)),
                    output: Some(String::from_utf8_lossy(&ran.all).into_owned()),
                    uncertain: false,
                    queued: false,
                });
            }
        }
        if let Some(watched) = watched {
            watched.passed();
        }
        drop(slot);
        let commit = if command.commits() {
            self.commit(name)?
        } else {
            None
        };
        if command == Command::Renumber && commit.is_some() {
            crash_point("renumber");
        }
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
            ..Record::taken(
                self.item,
                &self.branch,
                &self.config.land.main,
                &me(),
                &self.attempt,
            )
        };
        // The branch is a descendant of its own pushed tip (`rebase`), and
        // the record of the one it replaces: the push fast-forwards both.
        let new = record_after(self.root, &old, &record)?;
        eprintln!("shuyi-crew: pushing {}", self.branch);
        let branch = format!("refs/heads/{}", self.branch);
        let args = push_args(&old, &new, &branch, self.remote_branch.as_deref(), &head);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let (success, code, reason) = self.pushes(&args)?;
        // A push that reports a failure may have reached `origin` all the
        // same. Only the land ref still at `old` proves it didn't: at `new`,
        // it did; gone or another's (freed after a merge, say), the branch on
        // `origin` says whether it did; and anything else is unknown, the
        // branch kept as pushed. The release leases on `old`, so it never
        // deletes a lock the push did write.
        if !success {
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
            let compare = format!("`{}` and {LAND_REF}", self.branch);
            self.push_ended(reached, code, &reason, &compare, &head)?;
        }
        crash_point("push");
        self.published = true;
        self.at = Some(head.clone());
        self.held = Some(Held::Ref(new));
        self.adopted = None;
        self.recorded(self.step_event(Journaled::Push, true, None, None, Some(head), Vec::new()));
        Ok(())
    }

    /// Runs `git args`, a push: whether it succeeded, its exit code, and
    /// git's reason. One that was stopped reports a failure: it may have
    /// reached `origin` (ticket 0024).
    fn pushes(&self, args: &[&str]) -> Result<(bool, Option<i32>, String), Failure> {
        match git::run(self.root, args) {
            Ok(out) => Ok((out.status.success(), out.status.code(), git::reason(&out))),
            Err(e) if shuyi_crew::deadline::is_stopped(&e) => Ok((false, None, e)),
            Err(e) => Err(e.into()),
        }
    }

    /// What a push of `head` that reported a failure (`code`, `reason`)
    /// comes to, `reached` what `origin` says of it: said when it arrived
    /// all the same, else journaled and failed. `compare` names what on
    /// `origin` to look at when it can't say.
    fn push_ended(
        &self,
        reached: Option<bool>,
        code: Option<i32>,
        reason: &str,
        compare: &str,
        head: &str,
    ) -> Result<(), Failure> {
        if reached == Some(true) {
            eprintln!(
                "shuyi-crew: the push of {} reached {}, though it ended with: {reason}",
                self.branch,
                refs::REMOTE
            );
            return Ok(());
        }
        let _ = self.step_event(Journaled::Push, false, code, None, None, Vec::new());
        if reached == Some(false) {
            return Err(Failure::new(format!(
                "the push of {} failed: {reason}",
                self.branch
            )));
        }
        Err(Failure {
            why: format!(
                "the push of {} may or may not have reached {}: {reason}. \
                 Compare {}'s {compare} with {head} before landing again",
                self.branch,
                refs::REMOTE,
                refs::REMOTE,
            ),
            output: None,
            uncertain: true,
            queued: false,
        })
    }

    /// Pushes the branch alone for its pull request, leased on what this
    /// landing last saw of it, with no lock held (ticket 0211): it changes
    /// nothing another landing reads. A branch `origin` has as it is isn't
    /// pushed; its `push` is journaled all the same, since the landing that
    /// pushed it may have been killed before it could.
    fn push_branch(&mut self) -> Result<(), Failure> {
        let head = self.ids_publish()?;
        self.already = self.remote_branch.as_deref() == Some(head.as_str());
        if !self.already {
            // A hook builds and tests as the project's commands do.
            let _slot = if git::pre_push_hook(self.root) {
                self.slot()?
            } else {
                None
            };
            eprintln!("shuyi-crew: pushing {}", self.branch);
            let branch = format!("refs/heads/{}", self.branch);
            let old = self.remote_branch.as_deref();
            // The branch is a descendant of its own pushed tip (`rebase`):
            // the push fast-forwards it, through the project's hooks.
            let lease = format!("--force-with-lease={branch}:{}", old.unwrap_or(""));
            let refspec = format!("{head}:{branch}");
            let args = ["push", "--quiet", &lease, refs::REMOTE, &refspec];
            let (success, code, reason) = self.pushes(&args)?;
            if !success {
                let reached = match refs::listed(self.root, &branch) {
                    Ok(Some(now)) if now == head => Some(true),
                    Ok(now) if now.as_deref() == old => Some(false),
                    _ => None,
                };
                let compare = format!("`{}`", self.branch);
                self.push_ended(reached, code, &reason, &compare, &head)?;
            }
        }
        crash_point("push");
        self.published = true;
        self.at = Some(head.clone());
        self.recorded(self.step_event(Journaled::Push, true, None, None, Some(head), Vec::new()));
        self.drop_own_record();
        Ok(())
    }

    /// Lets go of a land ref this item left on `origin` before its project
    /// landed side by side: a landing that holds it no more. One that still
    /// may (another machine's, or alive here) keeps it. A failure is said
    /// and changes nothing: no landing here reads that lock.
    fn drop_own_record(&self) {
        let dropped = || -> Result<(), String> {
            let Some(commit) = refs::listed(self.root, LAND_REF)? else {
                return Ok(());
            };
            let Some(record) = refs::message(self.root, LAND_REF, &commit)
                .as_deref()
                .and_then(Record::parse)
                .filter(|record| self.owns(record))
            else {
                return Ok(());
            };
            let here = me().host;
            let runs = |host: &str, pid, started| host != here || process::alive(pid, started);
            let held = match (&record.pushed, &record.adopter) {
                (None, _) => runs(&record.host, record.pid, record.started),
                (Some(_), adopter) => adopter
                    .as_ref()
                    .is_some_and(|a| runs(&a.host, a.pid, a.started)),
            };
            if held {
                return Ok(());
            }
            refs::delete(self.root, LAND_REF, &commit)?;
            let attempt = record.attempt.as_deref();
            self.released(self.item, &self.branch, attempt, "side by side")
        };
        if let Err(why) = dropped() {
            eprintln!(
                "shuyi-crew: warning: a land lock {} may have left wasn't let go of: {why}",
                self.item
            );
        }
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
        crash_point("merge");
        self.published = true;
        self.at = Some(head.clone());
        let merge = Some(head.clone());
        self.recorded(self.step_event(Journaled::Merge, true, None, None, merge, Vec::new()));
        // The runs that wait on it hear it now (ticket 3752).
        let writer = Writer {
            branch: Some(self.branch.clone()),
            head: Some(head.clone()),
            unreadable: None,
        };
        let (root, config) = (self.root, &self.config);
        crate::landed::merged_here(root, config, &writer, self.item, &head, &self.onto);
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
            Step::Ids => Journaled::Ids.name(),
            Step::Push | Step::PushBranch => "push",
            Step::Merge { .. } => "merge",
            Step::Release(_) => "release",
        };
        let mut out = if failure.queued {
            format!("{} is queued at {name}: {}", self.item, failure.why)
        } else {
            format!("landing {} failed at {name}: {}", self.item, failure.why)
        };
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
        let why = if STOPPED.load(Ordering::SeqCst) {
            format!("stopped at {name}")
        } else if failure.queued {
            format!("queued at {name}")
        } else {
            format!("failed at {name}")
        };
        let let_go = self.let_go(releases, &why);
        if failure.queued {
            let _ = write!(
                out,
                "\nrun `shuyi-crew land {} --detach`, which waits until its turn",
                self.item
            );
        } else {
            out.push_str(&let_go);
        }
        out
    }

    /// A `land-lock` `keep`: this landing ended (`why`) with the land ref
    /// still held, so the journal says it ended, and a later landing never
    /// reads it as cut off (ticket 0142).
    fn kept(&self, why: &str) {
        let _ = self.note(Kind::LandLock {
            item: self.item.to_owned(),
            lock: lock_name(Lock::Ref).to_owned(),
            action: "keep".to_owned(),
            why: why.to_owned(),
            attempt: None,
        });
    }

    /// After a failure (`why`): the lock let go of when `releases` (its
    /// `land-released` written), or kept, a pushed one, or the earlier
    /// push's record put back on it. What the failure's message adds.
    fn let_go(&mut self, releases: bool, why: &str) -> String {
        let mut out = String::new();
        let again = format!(
            "\nrun `shuyi-crew land {}` again once what failed is fixed",
            self.item
        );
        match self.held.take() {
            // No lock to let go of, but the journal says the landing ended,
            // so a later one never reads it as cut off (ticket 0142).
            None if self.config.land.side_by_side() => {
                let _ = self.released(self.item, &self.branch, Some(&self.attempt), why);
                out.push_str(&again);
            }
            None => {}
            Some(Held::File(lock)) => {
                drop(lock);
                let _ = self.released(self.item, &self.branch, Some(&self.attempt), why);
                let _ = write!(out, "; the land lock is let go of{again}");
            }
            Some(Held::Ref(commit)) if releases => {
                match refs::delete(self.root, LAND_REF, &commit) {
                    Ok(()) => {
                        let _ = self.released(self.item, &self.branch, Some(&self.attempt), why);
                        let _ = write!(out, "; the land lock is let go of{again}");
                    }
                    Err(e) => {
                        self.kept(why);
                        let _ = write!(out, "; the land lock couldn't be let go of: {e}");
                    }
                }
            }
            Some(Held::Ref(commit)) => {
                self.kept(why);
                // Taken over from an earlier push of this item: that push's
                // record is put back, and holds the lock.
                if let Some(earlier) = &self.adopted {
                    out.push_str(&restore(self.root, &commit, earlier));
                } else {
                    let _ = write!(
                        out,
                        "; the land lock is kept until its pull request merges or closes"
                    );
                }
            }
        }
        out
    }
}

/// The commit of `record`, a child of `old`, the land ref's record it
/// replaces while the lock is held (ticket 0181): its push, `land`'s
/// own through the project's hooks or a swap, is a fast-forward. Only a
/// new lock (a new ref) starts from a commit with no parent.
fn record_after(root: &Path, old: &str, record: &Record) -> Result<String, String> {
    refs::commit_on(root, &record.message(), Some(old))
}

/// `land`'s push: the land ref from `old` to `new` and the branch, the
/// full ref `branch`, from `remote` (none: a new branch) to `head`, in one
/// atomic update, each leased on what the landing last saw. It goes
/// through the project's hooks, since it carries code, and forces
/// nothing: `new` is a child of `old`, and `head` a descendant of
/// `remote` (ticket 0181).
fn push_args(old: &str, new: &str, branch: &str, remote: Option<&str>, head: &str) -> Vec<String> {
    vec![
        "push".to_owned(),
        "--quiet".to_owned(),
        "--atomic".to_owned(),
        format!("--force-with-lease={LAND_REF}:{old}"),
        format!("--force-with-lease={branch}:{}", remote.unwrap_or("")),
        refs::REMOTE.to_owned(),
        format!("{new}:{LAND_REF}"),
        format!("{head}:{branch}"),
    ]
}

/// `push-main`'s push of `commit` as `main`, the full ref: through the
/// project's hooks, as a fast-forward or not at all.
fn push_main_args(main: &str, commit: &str) -> Vec<String> {
    vec![
        "push".to_owned(),
        "--quiet".to_owned(),
        refs::REMOTE.to_owned(),
        format!("{commit}:{main}"),
    ]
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

/// What a lander (`me`) of the project's `config` sees of the land ref
/// `record`, changing nothing: a landing and [`look`] read it alike. `say`
/// is given what a person should hear of it.
fn see(
    root: &Path,
    config: &Config,
    record: &Record,
    me: &Me,
    deadline: Option<Instant>,
    say: &mut dyn FnMut(Note),
) -> LockHeld {
    match &record.pushed {
        None => {
            let here = record.host == me.host;
            LockHeld::Taken {
                here,
                alive: !here || process::alive(record.pid, record.started),
            }
        }
        Some(pushed) => {
            // Its own main, whatever this lander's profile names.
            let main = &record.main;
            let on_origin = format!("{}/{main}", refs::REMOTE);
            let fetched = fetch_main(root, main).is_ok();
            let on_main = fetched && merged(root, &on_origin, pushed);
            let (pr, head) = pr_state(root, config, record, deadline, say);
            // One closed before this push was never the push's own.
            let earlier = pr == PrState::Closed
                && head
                    .as_deref()
                    .is_some_and(|head| brought(root, &pushed.head, head) != Brought::In);
            let pr = if earlier { PrState::Unnamed } else { pr };
            // The project's command names a merge into its own main.
            let head = head.filter(|_| *main == config.land.main);
            // A later push of the branch merged brought the recorded one in,
            // squashed too, which leaves neither its commit nor its tree on
            // `main` (ticket 0252): the host's word for what merged, else
            // what `origin` shows.
            let later = || fetched && later_push_on(root, &on_origin, &record.branch, pushed);
            let (merged, kept) = match (pr, head) {
                _ if on_main => (true, None),
                (PrState::Merged, Some(head)) => {
                    let brought = brought(root, &pushed.head, &head);
                    (brought == Brought::In, brought.kept(&head, &pushed.head))
                }
                (PrState::Merged, None) if !later() => (
                    false,
                    Some(format!(
                        "{}'s `{main}` doesn't have its recorded push ({}), and {} names no merged commit",
                        refs::REMOTE,
                        pushed.head,
                        Reader::of(root, config).name()
                    ).into()),
                ),
                (PrState::Merged, None) => (true, None),
                (PrState::Unnamed, _) => (later(), None),
                _ => (false, None),
            };
            // The branch gone is read only when the project's command
            // doesn't say: an open pull request's branch may be gone.
            let closed = !merged
                && pr == PrState::Unnamed
                && matches!(
                    refs::listed(root, &format!("refs/heads/{}", record.branch)),
                    Ok(None)
                );
            if let Some(why) = kept {
                let (item, branch) = (&record.item, &record.branch);
                say(why.within(|why| format!(
                    "{item}'s pull request is merged, but {why}: the land lock is kept. What frees it: `shuyi-crew land {item}` from `{branch}`, which takes it over and lands what is left, or a new pull request of `{branch}`, merged or closed"
                )));
            }
            let adopting = record
                .adopter
                .as_ref()
                .is_some_and(|a| a.host != me.host || process::alive(a.pid, a.started));
            LockHeld::Pushed {
                merged,
                closed,
                pr,
                adopting,
            }
        }
    }
}

/// What the merge of a commit says of a push of the same branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Brought {
    /// It has the push.
    In,
    /// It is of an earlier push.
    Earlier,
    /// It neither has the push nor came before it: the branch was rewritten,
    /// or this clone is shallow.
    Apart,
    /// git can't compare the two: why.
    Unread(String),
}

impl Brought {
    /// Why the merge of `head` doesn't show the push `push` merged.
    fn kept(&self, head: &str, push: &str) -> Option<Note> {
        match self {
            Self::In => None,
            Self::Earlier => {
                Some(format!("at {head}, an earlier push than the recorded one ({push})").into())
            }
            Self::Apart => Some(
                format!("at {head}, which doesn't have the recorded push ({push}) in its history")
                    .into(),
            ),
            Self::Unread(why) => Some(Note::because(why, |why| {
                format!(
                    "whether what merged ({head}) has the recorded push ({push}) can't be read: {why}"
                )
            })),
        }
    }
}

/// Whether the merge of `head` brought `push` in: `head` is it, or descends
/// from it. Either that this clone doesn't have (pushed from another, its
/// branch deleted since) is fetched by its id, no ref written. A run's
/// landing asks the same of its branch's tip ([`crate::merged`]).
pub fn brought(root: &Path, push: &str, head: &str) -> Brought {
    if head == push {
        return Brought::In;
    }
    let mut unread = String::new();
    for commit in [head, push] {
        if !has_commit(root, commit)
            && let Err(why) = refs::fetch_commits(root, &[commit.to_owned()])
        {
            unread = why;
        }
    }
    match (
        refs::is_ancestor(root, push, head),
        refs::is_ancestor(root, head, push),
    ) {
        (Ok(Some(true)), _) => Brought::In,
        (_, Ok(Some(true))) => Brought::Earlier,
        (Ok(Some(false)), _) => Brought::Apart,
        (Err(why), _) => Brought::Unread(why),
        (Ok(None), _) => Brought::Unread(unread),
    }
}

/// Whether this clone has the commit `commit`.
fn has_commit(root: &Path, commit: &str) -> bool {
    git::run(root, &["cat-file", "-e", &format!("{commit}^{{commit}}")])
        .is_ok_and(|o| o.status.success())
}

/// Whether `main` (a remote branch) has, squashed or rebased, a push of
/// `branch` later than `pushed`: a commit since its base with the tree of a
/// commit that descends from the push, on `origin`'s `branch`. One already
/// in that commit's own history is no merge of it, and a tree the branch had
/// before the push too may be an earlier push's. Any doubt is a no.
fn later_push_on(root: &Path, main: &str, branch: &str, pushed: &Pushed) -> bool {
    let name = format!("refs/heads/{branch}");
    let Ok(Some(tip)) = refs::listed(root, &name) else {
        return false;
    };
    if tip == pushed.head
        || (!has_commit(root, &tip) && refs::fetch_commits(root, &[name]).is_err())
        || !is_ancestor(root, &pushed.head, &tip)
    {
        return false;
    }
    let range = format!("{}..{tip}", pushed.head);
    let Ok(later) = git::text(root, &["log", "--ancestry-path", "--format=%T %H", &range]) else {
        return false;
    };
    let range = format!("{}..{}", pushed.base, pushed.head);
    let Ok(before) = git::text(root, &["log", "--format=%T", &range]) else {
        return false;
    };
    let later: Vec<_> = later
        .lines()
        .filter_map(|l| l.split_once(' '))
        .filter(|(tree, _)| !before.lines().any(|b| b == *tree))
        .collect();
    since(root, main, &pushed.base, "%T %H").is_ok_and(|on_main| {
        on_main
            .lines()
            .filter_map(|l| l.split_once(' '))
            .any(|(tree, commit)| {
                later
                    .iter()
                    .any(|(t, c)| *t == tree && !is_ancestor(root, commit, c))
            })
    })
}

/// What the project's [`Reader`] says of `record`'s pull request, and
/// the commit that ended when it names one ([`pr_answer`]):
/// [`PrState::Unnamed`] without one, or when it finds no pull request, and
/// [`PrState::Unread`], said once,
/// when it fails, prints another word, or isn't done by `deadline` or
/// within [`PR_STATE_TIME`] (it is stopped then).
fn pr_state(
    root: &Path,
    config: &Config,
    record: &Record,
    deadline: Option<Instant>,
    say: &mut dyn FnMut(Note),
) -> (PrState, Option<String>) {
    let reader = Reader::of(root, config);
    if !reader.reads() {
        return (PrState::Unnamed, None);
    }
    // The branch comes from `origin`: one the shell would read as more
    // than a name never reaches it. Such a push (made before the
    // project named `pr_state`) is read as without it, by `origin`
    // alone, so it never holds the queue for good.
    if matches!(reader, Reader::Command(_)) && !branch_name(&record.branch) {
        say(format!(
            "`land.pr_state` isn't run for the branch `{}`, which isn't a plain branch name: its lock is read by {} alone",
            record.branch,
            refs::REMOTE
        ).into());
        return (PrState::Unnamed, None);
    }
    let limit = Instant::now() + PR_STATE_TIME;
    let limit = deadline.map_or(limit, |d| d.min(limit));
    let answer = pr_said(root, config, &record.branch, limit).and_then(|out| {
        let (word, head) = pr_answer(&out);
        let pr = pr_word(&word).ok_or_else(|| {
            format!(
                "{} printed `{}`, not `open`, `draft`, `merged`, `closed` or `none`",
                reader.name(),
                out.trim()
            )
        })?;
        Ok((pr, head))
    });
    match answer {
        Ok((PrState::Unnamed, _)) => {
            say(format!(
                "{}'s branch `{}` has no pull request: its land lock is held until one merges or closes, or the branch is gone from {}",
                record.item,
                record.branch,
                refs::REMOTE
            ).into());
            (PrState::Unnamed, None)
        }
        Ok(said) => said,
        Err(why) => {
            say(format!("{why}: the land lock is kept").into());
            (PrState::Unread, None)
        }
    }
}

/// What the project's [`Reader`] says of `branch` by `limit`: whole, or an
/// error.
fn pr_said(root: &Path, config: &Config, branch: &str, limit: Instant) -> Result<String, String> {
    let ask = |line: &str, branch: &str| pr_printed(root, line, branch, limit);
    let reader = Reader::of(root, config);
    let said = reader.said_of(root, &config.land.main, branch, limit, &ask);
    if STOPPED.load(Ordering::SeqCst) {
        return Err(format!("{}: stopped", reader.name()));
    }
    said
}

/// What `line`, the project's `land.pr_state`, prints for `branch` by
/// `limit`: whole, or an error.
fn pr_printed(root: &Path, line: &str, branch: &str, limit: Instant) -> Result<String, String> {
    let command = ProjectCommand::new("land.pr_state", line, &[("{branch}", branch)]);
    capture(root, &command, None, None, Some(limit)).and_then(|ran| {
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
        Ok(String::from_utf8_lossy(&ran.stdout).into_owned())
    })
}

/// What a look at the land lock saw (ticket 0195).
pub struct Look {
    seen: Seen,
    /// The branch this checkout's project lands on.
    main: String,
}

/// The lock as looked at.
enum Seen {
    /// Nobody holds it.
    Free,
    /// Held, by whom: the local `main`'s, or a record this program can't
    /// read.
    Held(String),
    /// The land ref's record, and what a lander sees of it.
    Ref(Box<Record>, LockHeld),
}

impl Look {
    /// Who holds the lock; `None` when it is free, or the next `land`
    /// would let go of it.
    pub fn holder(&self) -> Option<String> {
        match &self.seen {
            Seen::Free => None,
            Seen::Held(who) => Some(who.clone()),
            Seen::Ref(record, held) => {
                (!matches!(verdict(*held, false), LockVerdict::Free(_))).then(|| record.holder())
            }
        }
    }

    /// Whether a `land` of `item` on `branch` would go on now: the lock is
    /// free, or it is held by that landing's own push, taken over.
    pub fn lets(&self, item: &str, branch: &str) -> bool {
        match &self.seen {
            Seen::Free => true,
            Seen::Held(_) => false,
            Seen::Ref(record, held) => {
                let mine =
                    record.item == item && record.branch == branch && record.main == self.main;
                matches!(
                    verdict(*held, mine),
                    LockVerdict::Free(_) | LockVerdict::Adopt
                )
            }
        }
    }
}

/// Looks at the land lock as a `land` in `root` would ([`see`]), and
/// changes nothing: no lock taken or let go of, no event. What the look has
/// to say goes to `notes`.
pub fn look(
    root: &Path,
    config: &Config,
    store: &Store,
    notes: &mut Vec<String>,
) -> Result<Look, String> {
    let main = config.land.main.clone();
    let seen = if config.land.to == Target::PullRequest {
        match refs::listed(root, LAND_REF)? {
            None => Seen::Free,
            Some(commit) => match refs::message(root, LAND_REF, &commit)
                .as_deref()
                .and_then(Record::parse)
            {
                None => Seen::Held(format!(
                    "{LAND_REF} at {commit}, which isn't a land lock this program reads"
                )),
                Some(record) => {
                    let held = see(root, config, &record, &me(), None, &mut |note| {
                        notes.push(note.to_string());
                    });
                    Seen::Ref(Box::new(record), held)
                }
            },
        }
    } else {
        match store.land_held()? {
            LandHeld::Free => Seen::Free,
            LandHeld::By(holder) => Seen::Held(Holding::file(holder).who()),
        }
    };
    Ok(Look { seen, main })
}

/// Lets go of the land lock when the push that holds it is one of a run of
/// `branches`, which landed, and is on `main` (ticket 0134): what the next
/// `land` would do on seeing it, by the same rule ([`verdict`]), so no queue
/// waits for that call. What there is to say, if anything.
pub fn free_landed(
    root: &Path,
    config: &Config,
    store: &Store,
    branches: &std::collections::BTreeSet<String>,
) -> Result<Option<Note>, String> {
    // Side by side too: a push made before the project had its host run the
    // checks still holds the lock (ticket 0252). A landing's own lock there
    // names no push, and is left to it.
    if config.land.to != Target::PullRequest || branches.is_empty() {
        return Ok(None);
    }
    let Some(commit) = refs::listed(root, LAND_REF)? else {
        return Ok(None);
    };
    let Some(record) = refs::message(root, LAND_REF, &commit)
        .as_deref()
        .and_then(Record::parse)
    else {
        return Ok(None);
    };
    if record.pushed.is_none() || !branches.contains(&record.branch) {
        return Ok(None);
    }
    let mut said = Vec::new();
    let held = see(root, config, &record, &me(), None, &mut |note| {
        said.push(note);
    });
    if verdict(held, false) != LockVerdict::Free(Freed::Merged) {
        return Ok(said.pop());
    }
    refs::delete(root, LAND_REF, &commit)?;
    store.lock()?.append(
        Kind::LandLock {
            item: record.item.clone(),
            lock: lock_name(Lock::Ref).to_owned(),
            action: "release".to_owned(),
            why: Freed::Merged.word().to_owned(),
            attempt: None,
        },
        &Writer::here(root),
    )?;
    let freed = format!(
        "let go of the land lock of {}: {}",
        record.item,
        Freed::Merged.word()
    );
    Ok(Some(freed.into()))
}

/// What `out`, a `land.pr_state`'s output, says: its word, in lower case,
/// and the commit of the pull request when a second line `head <commit>`
/// names it (tickets 0252 and 0254). Any other output is a word none of its readers
/// know.
fn pr_answer(out: &str) -> (String, Option<String>) {
    let said = out.trim().to_ascii_lowercase();
    let head = said.split_once('\n').and_then(|(word, rest)| {
        let head = rest.trim().strip_prefix("head ")?.trim();
        is_id(head).then(|| (word.trim().to_owned(), Some(head.to_owned())))
    });
    head.unwrap_or((said, None))
}

/// Whether `text` is an object's whole id: nothing git reads as an option or
/// a refspec, whoever wrote it.
fn is_id(text: &str) -> bool {
    matches!(text.len(), 40 | 64) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

/// The state `word`, a `land.pr_state`'s ([`pr_answer`]), says.
/// A draft is open: only a merge tells them apart (ticket 0131). With no
/// pull request, `origin` alone is read, as with no `land.pr_state`.
fn pr_word(word: &str) -> Option<PrState> {
    match word {
        "open" | "draft" => Some(PrState::Open),
        "merged" => Some(PrState::Merged),
        "closed" => Some(PrState::Closed),
        "none" => Some(PrState::Unnamed),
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

/// The worktree's changed and untracked paths, whatever the user's
/// `status.showUntrackedFiles` says: a failure's cleanup removes the
/// untracked files, so none may be there when the landing starts.
fn changes(root: &Path) -> Result<Vec<String>, String> {
    // `-z` prints each path as it is, and without renames each entry is
    // one path after its two letters and a space.
    let args = [
        "status",
        "--porcelain",
        "-z",
        "--untracked-files=all",
        "--no-renames",
    ];
    let out = git::run(root, &args)?;
    if !out.status.success() {
        return Err(format!("`git status` failed: {}", git::reason(&out)));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|entry| !entry.is_empty())
        .map(|entry| entry.get(3..).unwrap_or(entry).to_owned())
        .collect())
}

/// The most paths a refusal of a worktree with changes names.
const NAMED: usize = 10;

/// `changes` for a refusal (ticket 0137): at most [`NAMED`] of them, then
/// how many more; and, when one is a worker's report, `report`, the file
/// it belongs in.
fn named(changes: &[String], report: &Path) -> String {
    let first: Vec<String> = changes
        .iter()
        .take(NAMED)
        .map(|p| format!("`{p}`"))
        .collect();
    let mut text = first.join(", ");
    if changes.len() > NAMED {
        let _ = write!(text, " and {} more", changes.len() - NAMED);
    }
    if changes
        .iter()
        .any(|p| p.rsplit('/').next() == Some(WORK_REPORT))
    {
        let _ = write!(
            text,
            ". A worker's `{WORK_REPORT}` belongs outside the worktree, in `{}`, where `shuyi-crew report` reads it",
            report.to_string_lossy().replace('\\', "/")
        );
    }
    text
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
/// ever writes into another's. Its name is unique only under `under`: the
/// attempt is `<clone>-<folder>` (ticket 0031).
fn attempt_folder(under: &Path) -> Result<PathBuf, String> {
    fs::create_dir_all(under).map_err(|e| format!("{}: {e}", under.display()))?;
    let mut stem = format!(
        "{}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
        std::process::id()
    );
    // The tests' hook: two attempts given one folder name.
    #[cfg(debug_assertions)]
    if let Ok(forced) = std::env::var(ATTEMPT_FOLDER) {
        stem = forced;
    }
    #[cfg(not(debug_assertions))]
    let _ = (&mut stem, ATTEMPT_FOLDER);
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

/// An attempt's log folder: removed when dropped if nothing was written
/// in it (the attempt was queued, held or refused before any step ran).
struct LogFolder(PathBuf);

impl std::ops::Deref for LogFolder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for LogFolder {
    fn drop(&mut self) {
        // Only an empty folder is removed.
        let _ = fs::remove_dir(&self.0);
    }
}

/// The name of the folder `path`.
fn folder_name(path: &Path) -> String {
    path.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

/// The journal's name of `lock`.
const fn lock_name(lock: Lock) -> &'static str {
    match lock {
        Lock::Ref => "ref",
        Lock::File => "file",
    }
}

/// The stages a conflicted `path` has in the index: 1 its base, 2 `main`'s
/// side (a rebase's "ours"), 3 the item's commit's ("theirs"). A side
/// missing deleted it.
fn stages(root: &Path, path: &str) -> Result<Vec<u8>, String> {
    let out = git::text(root, &["ls-files", "--unmerged", "-z", "--", path])?;
    Ok(out
        .split('\0')
        .filter_map(|entry| {
            let (meta, _) = entry.split_once('\t')?;
            meta.split_whitespace().nth(2)?.parse().ok()
        })
        .collect())
}

/// What one look at the land ref found.
enum Tried {
    Taken,
    Again,
    Busy(Holding),
}

/// What taking the lock came to.
enum Took {
    Taken,
    /// Queued: the refusal's text, what frees the lock.
    Queued(String),
}

/// Who holds a land lock this landing found held.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Holding {
    item: Option<String>,
    branch: Option<String>,
    attempt: Option<String>,
    state: HoldState,
    /// What else was seen: a record it can't read, a freeing that failed.
    note: Option<String>,
}

/// What the holder of a land lock is doing.
#[derive(Debug, Clone, PartialEq, Eq)]
enum HoldState {
    /// Landing on the local `main` (`land.lock`), in this clone.
    Merging,
    /// Landing by pull request, its push not begun: its lander's machine.
    Landing { host: String },
    /// Pushed: held until its pull request merges or closes.
    Pushed,
    /// Its record can't be read.
    Unknown,
}

impl Holding {
    /// The holder of `land.lock`, as `land.holder` says.
    fn file(holder: Option<LandHolder>) -> Self {
        match holder {
            Some(h) => Self {
                item: Some(h.item),
                branch: Some(h.branch),
                attempt: h.attempt,
                state: HoldState::Merging,
                note: None,
            },
            None => Self {
                state: HoldState::Merging,
                ..Self::unknown(format!("another landing ({LAND_HOLDER_NAME} is empty)"))
            },
        }
    }

    /// The holder of the land ref `record`, and what else was seen.
    fn of(record: &Record, note: Option<String>) -> Self {
        Self {
            item: Some(record.item.clone()),
            branch: Some(record.branch.clone()),
            attempt: record.attempt.clone(),
            state: match (&record.pushed, &record.adopter) {
                (Some(_), None) => HoldState::Pushed,
                (Some(_), Some(a)) => HoldState::Landing {
                    host: a.host.clone(),
                },
                (None, _) => HoldState::Landing {
                    host: record.host.clone(),
                },
            },
            // Who holds it, as the record says it.
            note: Some(match note {
                Some(n) => format!("{}; {n}", record.holder()),
                None => record.holder(),
            }),
        }
    }

    /// A lock whose holder can't be read: `what` says what was seen.
    fn unknown(what: String) -> Self {
        Self {
            item: None,
            branch: None,
            attempt: None,
            state: HoldState::Unknown,
            note: Some(what),
        }
    }

    /// Who holds it, as said in a message.
    fn who(&self) -> String {
        match (&self.note, &self.item, &self.branch) {
            (Some(note), _, _) => note.clone(),
            (None, Some(item), Some(branch)) => format!("{item} on `{branch}` (landing)"),
            _ => "another landing".to_owned(),
        }
    }

    /// Its item, or a word for it.
    fn named(&self) -> String {
        self.item.clone().unwrap_or_else(|| "the holder".to_owned())
    }
}

/// `land.holder`'s name in messages.
const LAND_HOLDER_NAME: &str = "land.holder";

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

/// How the branch takes `main` in: a rebase, or a merge when `origin`
/// has the branch at a commit a rebase would leave out (ticket 0181).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Bring {
    Rebase,
    Merge,
}

impl Bring {
    /// What its failures call it, before `onto`.
    const fn what(self) -> &'static str {
        match self {
            Self::Rebase => "rebase on",
            Self::Merge => "merge of",
        }
    }

    /// Its git command.
    const fn command(self) -> &'static str {
        match self {
            Self::Rebase => "rebase",
            Self::Merge => "merge",
        }
    }

    /// The side of a conflict that is `main`'s: a rebase replays the
    /// item's commits on `main` (ours), a merge takes `main` into the
    /// item (theirs).
    const fn main_side(self) -> &'static str {
        match self {
            Self::Rebase => "--ours",
            Self::Merge => "--theirs",
        }
    }

    /// The index stages of a conflict that are `main`'s and the item's.
    const fn stages(self) -> (u8, u8) {
        match self {
            Self::Rebase => (2, 3),
            Self::Merge => (3, 2),
        }
    }

    /// Ends it, if in progress, the branch as it was.
    fn abort(self, root: &Path) {
        match self {
            Self::Rebase => abort_rebase(root),
            Self::Merge => {
                let _ = git::run(root, &["merge", "--abort"]);
            }
        }
    }
}

/// Runs a git rebase command, or the commit ending a merge, no editor
/// opened.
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

/// Merges `onto` into `branch`, checked out in `root`, as one commit of
/// `message`, whatever the user's config says of a merge: options of the
/// branch's own (`branch.<name>.mergeOptions`: `--no-commit`, `-Xours`)
/// or another strategy (`pull.twohead`) would leave it uncommitted, or
/// settle by themselves a conflict `land.mechanical` judges.
fn merge_in(root: &Path, branch: &str, message: &str, onto: &str) -> Result<Output, String> {
    // The last value wins. Through the environment: a branch's name may
    // hold the `=` that `-c` ends a key at.
    const OPTIONS: &str = "SHUYI_CREW_MERGE_OPTIONS";
    let options = format!("--config-env=branch.{branch}.mergeOptions={OPTIONS}");
    let args = [
        "merge",
        "--strategy=ort",
        "--no-ff",
        "--commit",
        "--no-edit",
        "-m",
        message,
        onto,
    ];
    git::finish(
        git::command(root)
            .arg(options)
            .args(args)
            .env(OPTIONS, "--no-ff")
            .env("GIT_EDITOR", "true"),
        &args,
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

/// Fetches `origin`'s `main` into `origin/<main>` ([`git::fetch_main`]).
///
/// Landings side by side fetch it at once, and git fails the one that finds
/// the ref moved, or locked, by the other: fetched again then.
fn fetch_main(root: &Path, main: &str) -> Result<(), String> {
    let fetch = || git::fetch_main(root, refs::REMOTE, main);
    let mut done = fetch();
    for _ in 0..4 {
        match &done {
            Err(why) if why.contains("cannot lock ref") => {
                std::thread::sleep(Duration::from_millis(200));
                done = fetch();
            }
            _ => break,
        }
    }
    done
}

/// Whether `main` has what `pushed` pushed: its commit, or a commit with
/// its tree since its base (a squash or a rebase merge; the lock kept
/// `main` at the base meanwhile, so the merge's tree is the pushed one).
fn merged(root: &Path, main: &str, pushed: &Pushed) -> bool {
    if is_ancestor(root, &pushed.head, main) {
        return true;
    }
    since(root, main, &pushed.base, "%T").is_ok_and(|t| t.lines().any(|l| l.trim() == pushed.tree))
}

/// `main`'s own commits since `base`, each as `format` prints it; its last
/// 1000 where this clone doesn't have `base`.
fn since(root: &Path, main: &str, base: &str, format: &str) -> Result<String, String> {
    let format = format!("--format={format}");
    let range = format!("{base}..{main}");
    git::text(root, &["log", "--first-parent", &format, &range]).or_else(|_| {
        git::text(
            root,
            &["log", "--first-parent", &format, "-n", "1000", main],
        )
    })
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
    let mut child = command
        .shell()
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
        started: process::started(pid).unwrap_or(0),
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
    /// The attempt holding it, `<clone>-<folder>` (ticket 0031); none in a
    /// record written before.
    attempt: Option<String>,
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
    fn taken(item: &str, branch: &str, main: &str, me: &Me, attempt: &str) -> Self {
        Self {
            item: item.to_owned(),
            branch: branch.to_owned(),
            main: main.to_owned(),
            host: me.host.clone(),
            pid: me.pid,
            started: me.started,
            attempt: Some(attempt.to_owned()),
            pushed: None,
            adopter: None,
        }
    }

    fn message(&self) -> String {
        let mut m = format!(
            "Land {LAND_REF}\n\nItem: {}\nBranch: {}\nMain: {}\nHost: {}\nPid: {}\nStarted: {}\n",
            self.item, self.branch, self.main, self.host, self.pid, self.started
        );
        if let Some(attempt) = &self.attempt {
            let _ = writeln!(m, "Attempt: {attempt}");
        }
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
        let id = |key: &str| field(key).filter(|v| is_id(v));
        let pushed = match field("State")?.as_str() {
            "taken" => None,
            "pushed" => Some(Pushed {
                base: id("Base")?,
                head: id("Head")?,
                tree: id("Tree")?,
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
            attempt: field("Attempt"),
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
    let journal = |kind: Kind| store.lock()?.append(kind, &Writer::here(root));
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
        let new = record_after(root, &commit, &cleared)?;
        refs::replace(root, LAND_REF, &commit, &new)?;
        journal(Kind::LandLock {
            item: record.item.clone(),
            lock: "ref".to_owned(),
            action: "release".to_owned(),
            why: "adopter broken".to_owned(),
            attempt: None,
        })?;
        println!(
            "cleared the landing that took over {}'s lock; its push still holds it",
            record.item
        );
        return Ok(ExitCode::SUCCESS);
    }
    refs::delete(root, LAND_REF, &commit)?;
    // Let go of with its item not on `main` (ticket 0031).
    journal(Kind::LandReleased {
        item: record.item.clone(),
        item_branch: record.branch.clone(),
        attempt: record.attempt.clone(),
        why: "broken".to_owned(),
    })?;
    println!(
        "freed the land lock of {}; it lands again with `shuyi-crew land {}`",
        record.item, record.item
    );
    Ok(ExitCode::SUCCESS)
}

/// Whether a recorded floor answer unlocks a push (ticket 0031): only one
/// given through a user's own surface, its `via` one of those ticket 3712
/// names. No `floor` event has a `via` yet, and the `floor` command, which
/// any session can run, writes none: so none does, and `push-main` holds.
const fn unlocks(answer: &Kind) -> bool {
    let _ = answer;
    false
}

/// `push-main`: the local `main` to `origin`, once the user's answer
/// counts ([`unlocks`]); until then it holds, exit 3, and the user pushes
/// by hand (ticket 0031). It reads the target's `shuyi-crew.ron`, the
/// local `main`'s, as `land` does.
///
/// Under the journal's lock, the answer is reserved first: a `push-main`
/// event `started`, naming the commit, which any later push counts as
/// having used it. Only then does git push that very commit, and its
/// outcome is a second event. So one answer is one push, even for two at
/// once, or one whose outcome never reached the journal.
fn push_main(root: &Path, worktree: &Config, store: &Store) -> Result<ExitCode, String> {
    if worktree.land.to == Target::PullRequest {
        return Err(
            "this project lands by pull request: its main moves only by a pull request's merge, never by push-main"
                .to_owned(),
        );
    }
    if !git::has_remote(root, refs::REMOTE)? {
        return Err(format!("this clone has no `{}` remote", refs::REMOTE));
    }
    let target = TargetMain::read(root, worktree)?;
    let config = &target.config;
    let main = &config.land.main;
    let name = format!("refs/heads/{main}");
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
            } if question == PUSH_MAIN && target == main && unlocks(&e.kind) => {
                Some(answer.as_str())
            }
            _ => None,
        });
        let commit = git::text(
            root,
            &["rev-parse", "--verify", &format!("{name}^{{commit}}")],
        )?;
        match answer {
            Some("yes") => {}
            Some(_) => {
                return Err("the user's answer to push-main is no: nothing is pushed".to_owned());
            }
            None => return Err(refusal::text(&held_push(main, &commit))),
        }
        lock.append(
            Kind::PushMain {
                commit: commit.clone(),
                target: main.clone(),
                state: "started".to_owned(),
                why: None,
            },
            &Writer::here(root),
        )?;
        commit
    };
    // The target's deadlines, not those of the worktree it runs in.
    shuyi_crew::deadline::set(config.deadlines.get());
    let _ = ctrlc::set_handler(shuyi_crew::deadline::interrupt);
    push_commit(root, store, main, &commit)
}

/// How [`push_commit`]'s push ended.
enum Sent {
    Arrived,
    Failed(String),
    /// It reported a failure, and `origin` couldn't be read: why.
    Unknown(String),
}

/// Pushes `commit` as `main` and journals how it ended. A push that
/// reports a failure, or was stopped at its deadline, may have reached
/// `origin` all the same: `origin`, read after it, says (ticket 0198).
fn push_commit(root: &Path, store: &Store, main: &str, commit: &str) -> Result<ExitCode, String> {
    // The commit itself, not the branch, which a landing may move meanwhile.
    // A git that doesn't start is a failed push too, journaled as one.
    let name = format!("refs/heads/{main}");
    let args = push_main_args(&name, commit);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let why = match git::run(root, &args) {
        Ok(out) => (!out.status.success()).then(|| git::reason(&out)),
        Err(e) => Some(e),
    };
    let sent = match why {
        None => Sent::Arrived,
        Some(why) => match refs::holds(root, &name, commit) {
            Ok(true) => {
                eprintln!(
                    "shuyi-crew: the push of {main} reached {}, though it ended with: {why}",
                    refs::REMOTE
                );
                Sent::Arrived
            }
            Ok(false) => Sent::Failed(why),
            Err(unread) => {
                Sent::Unknown(format!("{why}; {} can't be read: {unread}", refs::REMOTE))
            }
        },
    };
    let (state, why) = match &sent {
        Sent::Arrived => ("pushed", None),
        Sent::Failed(why) => ("failed", Some(why.clone())),
        Sent::Unknown(why) => ("unknown", Some(why.clone())),
    };
    let recorded = store.lock().and_then(|lock| {
        lock.append(
            Kind::PushMain {
                commit: commit.to_owned(),
                target: main.to_owned(),
                state: state.to_owned(),
                why,
            },
            &Writer::here(root),
        )
    });
    if let Err(e) = recorded {
        eprintln!("shuyi-crew: warning: the journal didn't record how the push ended: {e}");
    }
    match sent {
        Sent::Arrived => {
            println!("pushed {main} at {commit} to {}", refs::REMOTE);
            Ok(ExitCode::SUCCESS)
        }
        Sent::Failed(why) => Err(format!(
            "the push of {main} failed: {why}; the local {main} is as it was, and landings go on from it"
        )),
        Sent::Unknown(why) => Err(format!(
            "the push of {main} may or may not have reached {}: {why}. Compare its `{main}` with {commit} before pushing again; the local {main} is as it was, and landings go on from it",
            refs::REMOTE
        )),
    }
}

/// What a held `push-main` says (ticket 0031). It names no command that
/// records an answer: any session could run one.
fn held_push(main: &str, commit: &str) -> String {
    format!(
        "pushing `{main}` leaves the machine, so it needs the user, and no recorded answer can count yet: an answer counts only once it comes through a user's own surface (ticket 3712)\n\
         what landed is on the local `{main}`, at {commit}: carry on with the next item\n\
         the user pushes it by hand: `git push {} {commit}:{main}`",
        refs::REMOTE
    )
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

    /// The deadlines are the process's: one test sets them at a time.
    static LIMITS: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// `push-main`'s push once the user's answer counts, which none does
    /// yet: of a new repository's `main` to `url`, or to a new bare `origin`
    /// beside it whose post-receive hook is `after`, through the pre-push
    /// hook `hook`, under `network_git` and `push` seconds (ticket 0198).
    /// The folder, what it answered, and how the journal says it ended.
    fn pushed_main(
        name: &str,
        (hook, after): (Option<&str>, Option<&str>),
        url: Option<&str>,
        (network_git, push): (u64, u64),
    ) -> (PathBuf, Result<ExitCode, String>, String) {
        let root =
            std::env::temp_dir().join(format!("shuyi-crew-push-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        let (repo, origin, hooks) = (root.join("repo"), root.join("origin"), root.join("hooks"));
        for dir in [&repo, &origin, &hooks] {
            fs::create_dir_all(dir).unwrap_or_else(|e| panic!("{e}"));
        }
        let run = |dir: &Path, args: &[&str]| {
            git::text(dir, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"))
        };
        let script = |file: &Path, body: &str| {
            fs::write(file, format!("#!/bin/sh\n{body}\n")).unwrap_or_else(|e| panic!("{e}"));
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt as _;
                fs::set_permissions(file, fs::Permissions::from_mode(0o755))
                    .unwrap_or_else(|e| panic!("{e}"));
            }
        };
        run(&origin, &["init", "--quiet", "--bare"]);
        let theirs = origin.join("hooks");
        fs::create_dir_all(&theirs).unwrap_or_else(|e| panic!("{e}"));
        run(
            &origin,
            &["config", "core.hooksPath", &theirs.to_string_lossy()],
        );
        if let Some(after) = after {
            script(&theirs.join("post-receive"), after);
        }
        run(&repo, &["init", "--quiet", "--initial-branch=main"]);
        run(
            &repo,
            &["config", "core.hooksPath", &hooks.to_string_lossy()],
        );
        if let Some(hook) = hook {
            script(&hooks.join("pre-push"), hook);
        }
        let origin = origin.to_string_lossy();
        run(&repo, &["remote", "add", "origin", url.unwrap_or(&origin)]);
        let commit = refs::commit_with(&repo, "start").unwrap_or_else(|e| panic!("{e}"));
        let store = Store::at(root.join("store")).unwrap_or_else(|e| panic!("{e}"));

        let _one = LIMITS
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let before = shuyi_crew::deadline::get();
        shuyi_crew::deadline::set(shuyi_crew::deadline::Deadlines {
            network_git,
            push,
            ..before
        });
        let answer = push_commit(&repo, &store, "main", &commit);
        shuyi_crew::deadline::set(before);

        let events = store
            .lock()
            .and_then(|l| l.events())
            .unwrap_or_else(|e| panic!("{e}"));
        let state = events.iter().rev().find_map(|e| match &e.kind {
            Kind::PushMain { state, .. } => Some(state.clone()),
            _ => None,
        });
        (root, answer, state.unwrap_or_default())
    }

    /// Whether `main` is on the `origin` of [`pushed_main`]'s folder.
    fn on_origin(root: &Path) -> bool {
        git::has_branch(&root.join("origin"), "main").unwrap_or_else(|e| panic!("{e}"))
    }

    #[test]
    fn push_main_waits_for_a_hook_slower_than_a_network_call() {
        let (root, answer, state) = pushed_main("slow", (Some("sleep 3"), None), None, (1, 600));
        assert!(answer.is_ok(), "{answer:?}");
        assert_eq!(state, "pushed");
        assert!(on_origin(&root));
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn push_main_stopped_in_the_hook_failed_and_names_its_deadline() {
        let (root, answer, state) =
            pushed_main("stopped", (Some("sleep 120"), None), None, (60, 5));
        let why = answer.err().unwrap_or_default();
        assert!(
            why.contains("the push of main failed: timed out after 5s"),
            "{why}"
        );
        assert!(why.contains("`deadlines.push_secs`"), "{why}");
        assert!(why.contains("pre-push hook"), "{why}");
        assert_eq!(state, "failed");
        assert!(!on_origin(&root));
        let _ = fs::remove_dir_all(&root);
    }

    // `origin` has the push, and its own post-receive hook keeps git
    // waiting past the deadline.
    #[test]
    fn push_main_stopped_after_its_push_arrived_is_pushed() {
        let (root, answer, state) =
            pushed_main("arrived", (None, Some("sleep 120")), None, (15, 1200));
        assert!(answer.is_ok(), "{answer:?}");
        assert_eq!(state, "pushed");
        assert!(on_origin(&root));
        let _ = fs::remove_dir_all(&root);
    }

    // An `origin` that never answers: neither the push, which has no hook
    // and so the network's deadline, nor the read after it.
    #[test]
    fn push_main_whose_origin_cant_be_read_is_unknown_never_failed() {
        let silent = std::net::TcpListener::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("{e}"));
        let port = silent.local_addr().unwrap_or_else(|e| panic!("{e}")).port();
        let url = format!("git://127.0.0.1:{port}/silent.git");
        let (root, answer, state) = pushed_main("unread", (None, None), Some(&url), (2, 1200));
        let why = answer.err().unwrap_or_default();
        assert!(why.contains("may or may not have reached origin"), "{why}");
        assert!(why.contains("timed out after 2s: `git push"), "{why}");
        assert!(why.contains("`deadlines.network_git_secs`"), "{why}");
        assert!(!why.contains("pre-push hook"), "{why}");
        assert_eq!(state, "unknown");
        let _ = fs::remove_dir_all(&root);
    }

    fn parsed(words: &[&str]) -> Result<Args, String> {
        parse(words).unwrap_or_else(|| panic!("not ours: {words:?}"))
    }

    #[test]
    fn the_arguments_are_read_and_bad_ones_refused() {
        assert!(matches!(
            parsed(&["land", "0001"]),
            Ok(Args::Land { ref item, every: 10, wait: None, detach: false }) if item == "0001"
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

    /// No push that carries code, the branch's or `main`'s, skips the
    /// project's hooks or forces (ticket 0181): a hook that refuses a
    /// forced update is the project's rule, and `land` keeps it.
    #[test]
    fn a_push_of_code_never_skips_the_hooks_nor_forces() {
        let land = push_args("old", "new", "refs/heads/t1-x", Some("tip"), "head");
        let main = push_main_args("refs/heads/main", "head");
        for args in [&land, &main] {
            assert_eq!(args[0], "push", "{args:?}");
            for arg in args {
                assert_ne!(arg, "--no-verify", "{args:?}");
                assert_ne!(arg, "--force", "{args:?}");
                assert_ne!(arg, "-f", "{args:?}");
                assert!(!arg.starts_with('+'), "a forced refspec: {args:?}");
            }
        }
        // The leases stay: compare-and-swap on what the landing last saw.
        assert!(land.contains(&format!("--force-with-lease={LAND_REF}:old")));
        assert!(land.contains(&"--force-with-lease=refs/heads/t1-x:tip".to_owned()));
        assert!(land.contains(&"--atomic".to_owned()));
        assert!(land.contains(&format!("new:{LAND_REF}")));
        assert!(land.contains(&"head:refs/heads/t1-x".to_owned()));
        // A branch not yet on `origin` is leased on its absence.
        let first = push_args("old", "new", "refs/heads/t1-x", None, "head");
        assert!(first.contains(&"--force-with-lease=refs/heads/t1-x:".to_owned()));
    }

    /// Each record the lock's holder writes is a child of the one it
    /// replaces, so its push is a fast-forward (ticket 0181).
    #[test]
    fn the_land_refs_new_record_is_a_child_of_the_old_one() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-record-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        git::text(&dir, &["init", "--quiet"]).unwrap_or_else(|e| panic!("{e}"));
        let me = Me {
            host: "box".to_owned(),
            pid: 42,
            started: 1_765_500_000,
        };
        let taken = Record::taken("0001", "t0001-x", "main", &me, "c0ffee-1765500000-42");
        let old = refs::commit_with(&dir, &taken.message()).unwrap_or_else(|e| panic!("{e}"));
        let pushed = Record {
            pushed: Some(Pushed {
                base: "b".repeat(40),
                head: "c".repeat(40),
                tree: "d".repeat(40),
            }),
            ..taken
        };
        let new = record_after(&dir, &old, &pushed).unwrap_or_else(|e| panic!("{e}"));
        let parents = git::text(&dir, &["rev-list", "--parents", "-n", "1", &new])
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(parents, format!("{new} {old}"));
        let message =
            git::text(&dir, &["log", "-1", "--format=%B", &new]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(Record::parse(&message), Some(pushed));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_record_reads_back_what_it_wrote() {
        let me = Me {
            host: "box".to_owned(),
            pid: 42,
            started: 1_765_500_000,
        };
        let taken = Record::taken("0001", "t0001-x", "main", &me, "c0ffee-1765500000-42");
        assert_eq!(Record::parse(&taken.message()), Some(taken.clone()));
        assert_eq!(taken.attempt.as_deref(), Some("c0ffee-1765500000-42"));
        // A record written before ticket 0031 names no attempt, and reads.
        let old = Record {
            attempt: None,
            ..taken.clone()
        };
        assert!(!old.message().contains("Attempt"));
        assert_eq!(Record::parse(&old.message()), Some(old));
        let pushed = Record {
            pushed: Some(Pushed {
                base: "b".repeat(40),
                head: "c".repeat(40),
                tree: "d".repeat(40),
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
            Record::parse(&pushed.message().replace("Tree: d", "Three: d")),
            None
        );
        // What git would read as more than a commit is no push of `land`'s.
        for bad in ["+refs/heads/main:refs/heads/keep", "--output=x", "ccc"] {
            let record = pushed.message().replace(&"c".repeat(40), bad);
            assert_eq!(Record::parse(&record), None, "{bad}");
        }
    }

    #[test]
    fn a_pr_state_is_one_word_any_case_and_the_commit_that_merged() {
        let state = |out: &str| pr_word(&pr_answer(out).0);
        assert_eq!(state("open\n"), Some(PrState::Open));
        assert_eq!(state("  MERGED\r\n"), Some(PrState::Merged));
        assert_eq!(state("Closed"), Some(PrState::Closed));
        // A draft is an open one, so its lock is held (ticket 0131).
        assert_eq!(state("DRAFT"), Some(PrState::Open));
        // No pull request: `origin` alone is read (ticket 0252).
        assert_eq!(state("none"), Some(PrState::Unnamed));
        let head = "c378ccb01c0206d9487672f56b30fa1dd48d696e";
        assert_eq!(
            pr_answer(&format!("MERGED\r\nhead {head}\r\n")),
            ("merged".to_owned(), Some(head.to_owned()))
        );
        for bad in [
            "",
            "drafts",
            "open merged",
            "\"OPEN\"",
            "opened",
            "merged\nclosed",
            "merged\nhead c378ccb0",
            "merged\nhead --upload-pack=x",
        ] {
            assert_eq!(state(bad), None, "{bad}");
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

    fn lock_event(item: &str, action: &str, why: &str) -> Kind {
        Kind::LandLock {
            item: item.to_owned(),
            lock: "ref".to_owned(),
            action: action.to_owned(),
            why: why.to_owned(),
            attempt: None,
        }
    }

    fn take() -> Kind {
        lock_event("0001", "take", "taken")
    }

    fn step_event(step: &str, ok: bool) -> Kind {
        Kind::LandStep {
            item: "0001".to_owned(),
            step: step.to_owned(),
            ok,
            code: None,
            log: None,
            commit: None,
            paths: vec![],
            ms: Some(1_500),
        }
    }

    fn released_event(why: &str) -> Kind {
        Kind::LandReleased {
            item: "0001".to_owned(),
            item_branch: "a".to_owned(),
            attempt: None,
            why: why.to_owned(),
        }
    }

    fn detached_event() -> Kind {
        Kind::DetachedStart {
            item: "0001".to_owned(),
            call: "land".to_owned(),
            log: "x.log".to_owned(),
        }
    }

    /// 0001's landings cut off in a journal of `kinds`, in their order.
    fn cut_off_in(kinds: Vec<Kind>) -> CutOff {
        let events: Vec<_> = kinds
            .into_iter()
            .zip(1u64..)
            .map(|(kind, n)| crate::store::Event {
                v: crate::store::VERSION,
                id: format!("E{n}"),
                at: n,
                branch: None,
                head: None,
                kind,
            })
            .collect();
        cut_off(&events, "0001")
    }

    /// Ticket 0142: a landing whose `take` has nothing after it was cut
    /// off, and the last one's steps are what the problem names.
    #[test]
    fn a_take_with_nothing_after_it_is_a_landing_cut_off() {
        assert_eq!(cut_off_in(vec![]), CutOff::default());
        // One cut off after its checks, the next after nothing: two, and
        // the last one's steps (none) are what the problem names.
        let two = cut_off_in(vec![
            take(),
            step_event("rebase", true),
            step_event("checks", true),
            released_event("holder-gone"),
            take(),
        ]);
        assert_eq!(two.count, 2);
        assert_eq!(two.steps, Vec::<String>::new());
        let one = cut_off_in(vec![take(), step_event("checks", true)]);
        assert_eq!(
            (one.count, one.steps.as_slice()),
            (1, &["checks 1500 ms".to_owned()][..])
        );
        // Another item's events count nothing.
        assert_eq!(
            cut_off_in(vec![lock_event("0002", "take", "taken")]).count,
            0
        );
        // Stopped from outside before its finish: cut off, as a harness
        // ending the call does it where the lander hears the signal.
        for stop in [
            released_event("stopped at checks"),
            lock_event("0001", "keep", "stopped at push"),
        ] {
            let stopped = cut_off_in(vec![take(), stop.clone()]);
            assert_eq!(stopped.count, 1, "{stop:?}");
        }
    }

    /// Ticket 0211: with no `take`, a landing is counted from its rebase.
    #[test]
    fn a_landing_with_no_lock_is_cut_off_too() {
        let rebase = || step_event("rebase", true);
        assert_eq!(cut_off_in(vec![take(), rebase()]).count, 1);
        let cut = cut_off_in(vec![rebase(), step_event("checks", true), rebase()]);
        assert_eq!(cut.count, 2);
        assert_eq!(
            cut_off_in(vec![rebase(), step_event("push", true)]).count,
            0
        );
        let failed = vec![rebase(), released_event("failed at checks")];
        assert_eq!(cut_off_in(failed).count, 0);
    }

    /// Ticket 0142: a landing that ended, in any way the journal says,
    /// starts the count again, and a detached one is never counted.
    #[test]
    fn a_landing_that_ended_or_ran_detached_is_never_one_cut_off() {
        for end in [
            step_event("checks", false),
            step_event("push", true),
            step_event("merge", true),
            lock_event("0001", "release", "landed"),
            lock_event("0001", "keep", "failed at checks"),
            released_event("failed at checks"),
            released_event("closed"),
            Kind::Resolved {
                item: "0001".to_owned(),
                problem: "E1".to_owned(),
                why: None,
            },
        ] {
            let ended = cut_off_in(vec![take(), take(), end.clone()]);
            assert_eq!(ended.count, 0, "{end:?}");
        }
        // A detached landing is never one, open or not; the foreground
        // one before it still is.
        let mixed = cut_off_in(vec![
            take(),
            detached_event(),
            take(),
            released_event("holder-gone"),
            detached_event(),
            take(),
        ]);
        assert_eq!(mixed.count, 1);
        // One that finished before its `take` leaves nothing behind: the
        // foreground landing after it, cut off, counts.
        let refused = cut_off_in(vec![
            detached_event(),
            Kind::DetachedFinish {
                item: "0001".to_owned(),
                call: "land".to_owned(),
                start: "E1".to_owned(),
                code: Some(1),
            },
            take(),
        ]);
        assert_eq!(refused.count, 1);
    }

    #[test]
    fn this_process_is_alive_and_another_start_time_is_not() {
        let me = me();
        assert!(process::alive(me.pid, me.started), "{}", me.started);
        assert!(!process::alive(me.pid, me.started + 1));
    }
}
