//! The watcher beside a course of chats (ticket 0258): the one of
//! `watch --until-event` (ticket 0255), its lock, record, listeners, limits
//! and fallbacks, in a process of its own that Shuyi Crew starts itself.
//!
//! In the Claude desktop app a background command's exit opens a turn in
//! which the conductor can start no chat ([`crate::now`]), so its chat runs
//! none. This process holds none of the caller's streams, as `land
//! --detach`'s supervisor ([`crate::detach`]), so its end is no turn. It
//! never ends on news: it journals each, a merge with the whole landing's
//! bookkeeping, and goes on. The step stays the conductor's next `watch
//! --now`, as only a turn there can start chats.
//!
//! [`start`] is called by `course` and by each `watch --now`; [`ends`] says
//! when it is over.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant};

use shuyi_crew_plan::Target;

use crate::config::{self, Config};
use crate::course;
use crate::detach;
use crate::hosted::{self, Hosted, Woke};
use crate::listen::TIDIES;
use crate::pull::Reader;
use crate::ready::Watching;
use crate::store::{Event, Store};
use crate::unwatched::{self, Watcher};
use crate::watch::aside::Aside;
use crate::watch::question::now;

/// The course its process watches, and the worktree it does so from.
const COURSE: &str = "SHUYI_CREW_WATCH_COURSE";
const ROOT: &str = "SHUYI_CREW_WATCH_ROOT";

/// How long one just started has to take its lock.
const STARTS: Duration = Duration::from_secs(5);

/// Between two timed passes, as `watch`'s.
const EVERY: Duration = Duration::from_secs(60);

/// [`EVERY`], or the seconds a test puts in its place.
fn every() -> Duration {
    std::env::var("SHUYI_CREW_WATCH_EVERY")
        .ok()
        .and_then(|secs| secs.parse().ok())
        .map_or(EVERY, Duration::from_secs)
}

/// How often its ends are looked at with nothing new in the journal.
const LOOKS: Duration = Duration::from_secs(5);

/// How long with no call of the conductor's it goes on, in seconds.
const ALONE: u64 = 12 * 3600;

/// How long after such a call it goes on with nothing to watch, in seconds:
/// the call may be about to start a run.
const SETTLES: u64 = 10;

/// Notes the conductor's call, and starts the watcher where the course needs
/// one and none is alive. What fails is said, and stops no call: the course
/// goes on without it, and `status` says so.
pub fn start(root: &Path, config: &Config, store: &Store) {
    if let Err(e) = started(root, config, store) {
        eprintln!("shuyi-crew: warning: nothing watches this course: {e}");
    }
}

fn started(root: &Path, config: &Config, store: &Store) -> Result<(), String> {
    let events = store.events()?;
    let Some(course) = course::now(&events) else {
        return Ok(());
    };
    if config.land.to != Target::PullRequest || !unwatched::of_chats(&course, &events) {
        return Ok(());
    }
    // First, so one about to end for want of a call sees this one.
    store.conductor_called(now())?;
    let alive = || matches!(unwatched::watcher(store, &events), Watcher::Runs(_));
    if alive() || !anything(store, &course, &events) || !Reader::of(root, config).reads() {
        return Ok(());
    }
    let root = std::path::absolute(root).map_err(|e| e.to_string())?;
    detach::launch(&[
        (COURSE, &course.id),
        (ROOT, &root.to_string_lossy()),
        // One a detached landing left behind is none of this process's.
        (detach::START, ""),
    ])?;
    let end = Instant::now() + STARTS;
    while !alive() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

/// Whether a pull request of `course` may be open: one is, as last known, or
/// a run is that may open one.
fn anything(store: &Store, course: &course::Now, events: &[Event]) -> bool {
    crate::now::open_runs(events).is_some_and(|open| !open.is_empty())
        || !unwatched::last_open(course, events, store.watcher_record().as_ref()).is_empty()
}

/// Whether this process was started to be that watcher.
pub fn runs() -> bool {
    std::env::var_os(COURSE).is_some()
}

/// The watcher's process: watches until [`ends`] says it is over, or another
/// watcher takes its place. Why it ended is kept in the store.
pub fn run() -> ExitCode {
    let read = |name: &str| std::env::var(name).map_err(|_| format!("`{name}` isn't set"));
    let run = || -> Result<(), String> {
        let (course, root) = (read(COURSE)?, PathBuf::from(read(ROOT)?));
        let store = Store::open(&root)?;
        let ended = watch(&root, &course, &store).unwrap_or_else(|e| format!("it failed: {e}"));
        store.watcher_ended(&ended)
    };
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// Watches the course `course` from the worktree `root`; why it ended.
fn watch(root: &Path, course: &str, store: &Store) -> Result<String, String> {
    let Some(config) = config::load(root)? else {
        return Ok(format!("no `{}` is there", config::FILE));
    };
    shuyi_crew::deadline::set(config.deadlines.get());
    crate::share::set(root, &config);
    // Two calls at once each start one: the second leaves it to the first.
    if matches!(
        unwatched::watcher(store, &store.events()?),
        Watcher::Runs(_)
    ) {
        return Ok("another watches this course".to_owned());
    }
    let Some(_one) = store.watcher()? else {
        return Ok(REPLACED.to_owned());
    };
    if let Some(crew) = &config.crew {
        // It runs for hours: its checkout can be built meanwhile.
        crate::handoff::keep_name(root, crew, &format!("{}-{}", now(), std::process::id()));
    }
    hosted::begin(store, Some(course));
    let _calls = hosted::say_calls(store);
    // The app removes a chat's folder, which Windows refuses for the folder a
    // process is in.
    std::env::set_current_dir(store.dir()).map_err(|e| e.to_string())?;

    let mut hosted = Hosted::beside(course);
    let ended = watch_on(root, course, &config, store, &mut hosted);
    if ended.is_err() {
        // It looks no more: a call that comes now starts another.
        let _ = store.watcher_stops();
    }
    ended.map(str::to_owned)
}

/// [`watch`]'s loop: why it is over.
fn watch_on(
    root: &Path,
    course: &str,
    config: &Config,
    store: &Store,
    hosted: &mut Hosted,
) -> Result<&'static str, String> {
    let ending = Ending::new(root, course, store);
    let mut watching = Watching::live();
    let mut verdicts: Option<Instant> = None;
    let mut aside = Aside::new(root, config, store, None, true);
    let mut due = Instant::now();
    let mut timed = true;
    // Whether the host is looked at, and not only the pass's end seen.
    let mut looks = true;
    loop {
        for note in aside.take()? {
            hosted.say(note);
        }
        crate::stderr::print_summary();
        let news = looks && hosted.pass(root, config, store, timed)?;
        if timed {
            // After the look: what merged is heard whatever the pass takes.
            due = Instant::now() + every();
            aside.start(hosted.waker())?;
        }
        let asked = timed || news || verdicts.is_some_and(|at| at <= Instant::now());
        if hosted.verdicts_due(store, asked, news)? {
            watching.pass(root, config, store)?;
            verdicts = watching.again().map(|span| Instant::now() + span);
        } else if asked {
            verdicts = None;
        }
        hosted.tidy(root, TIDIES);
        let until = verdicts.into_iter().fold(due, Instant::min);
        let word = || {
            if store.watcher_is_replaced() || ending.is_over() {
                return Some(Woke::Replaced);
            }
            aside.is_over().then_some(Woke::Passed)
        };
        let woke = hosted.wait(root, config, Some(store), until, &word);
        match woke {
            Woke::Due | Woke::Look | Woke::Passed => {}
            Woke::Replaced if store.watcher_is_replaced() => return Ok(REPLACED),
            Woke::Replaced => {
                // From here on it counts as none, so a call that comes now
                // starts another; one that came before is seen here.
                store.watcher_stops()?;
                if let Some(why) = ending.look()? {
                    return Ok(why);
                }
            }
        }
        timed = due <= Instant::now();
        looks = timed || woke != Woke::Passed;
    }
}

const REPLACED: &str = "another watcher took over";

/// Looks at whether the watcher is over, as often as it is asked, and
/// reading little while nothing changes.
struct Ending<'a> {
    root: &'a Path,
    course: &'a str,
    store: &'a Store,
    /// When this watcher began, in seconds since the epoch.
    began: u64,
    /// The journal's length as it was last read, its events, and when it was
    /// last looked at.
    journal: RefCell<Option<(u64, Vec<Event>, Instant)>>,
}

impl<'a> Ending<'a> {
    fn new(root: &'a Path, course: &'a str, store: &'a Store) -> Self {
        Self {
            root,
            course,
            store,
            began: now(),
            journal: RefCell::new(None),
        }
    }

    fn is_over(&self) -> bool {
        let mut journal = self.journal.borrow_mut();
        let len = self.store.journal_len();
        match &mut *journal {
            Some((was, _, at)) if *was == len && at.elapsed() < LOOKS => return false,
            Some((was, _, at)) if *was == len => *at = Instant::now(),
            // A journal that can't be read now is read again soon.
            journal => match self.store.events() {
                Ok(events) => *journal = Some((len, events, Instant::now())),
                Err(_) => return false,
            },
        }
        journal
            .as_ref()
            .is_some_and(|(_, events, _)| self.why(events).is_some())
    }

    /// Whether it is over, by the journal as it is now.
    fn look(&self) -> Result<Option<&'static str>, String> {
        Ok(self.why(&self.store.events()?))
    }

    fn why(&self, events: &[Event]) -> Option<&'static str> {
        let now_in_force = course::now(events);
        let state = State {
            there: self.root.join(config::FILE).exists(),
            of_chats: now_in_force
                .as_ref()
                .is_some_and(|c| c.id == self.course && unwatched::of_chats(c, events)),
            anything: now_in_force
                .as_ref()
                .is_some_and(|c| anything(self.store, c, events)),
            called: self.store.last_called().unwrap_or(0).max(self.began),
        };
        ends(&state, now())
    }
}

/// What a watcher's end hangs on.
#[derive(Debug, Clone, Copy)]
struct State {
    /// Its worktree is there, with its `shuyi-crew.ron`.
    there: bool,
    /// Its course is in force, its workers chats.
    of_chats: bool,
    /// A pull request of it is open, or a run.
    anything: bool,
    /// The conductor's last call, in seconds since the epoch.
    called: u64,
}

/// Why the watcher ends at `now`, if it does.
fn ends(state: &State, now: u64) -> Option<&'static str> {
    let since = now.saturating_sub(state.called);
    if !state.there {
        Some("its worktree is gone")
    } else if !state.of_chats {
        Some("its course is over")
    } else if !state.anything && since >= SETTLES {
        Some("nothing is open")
    } else if since >= ALONE {
        Some("the main chat made no call for 12 hours")
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_ends_with_its_course_with_nothing_open_and_when_nobody_calls() {
        let state = State {
            there: true,
            of_chats: true,
            anything: true,
            called: 1_000,
        };
        assert_eq!(ends(&state, 1_000 + ALONE - 1), None);
        assert!(ends(&state, 1_000 + ALONE).is_some());
        // A call since starts the 12 hours anew.
        let called = State {
            called: 2_000,
            ..state
        };
        assert_eq!(ends(&called, 1_000 + ALONE), None);
        let nothing = State {
            anything: false,
            ..state
        };
        assert_eq!(ends(&nothing, 1_000 + SETTLES - 1), None);
        assert_eq!(ends(&nothing, 1_000 + SETTLES), Some("nothing is open"));
        let over = State {
            of_chats: false,
            ..state
        };
        assert_eq!(ends(&over, 1_000), Some("its course is over"));
        let gone = State {
            there: false,
            ..state
        };
        assert_eq!(ends(&gone, 1_000), Some("its worktree is gone"));
    }
}
