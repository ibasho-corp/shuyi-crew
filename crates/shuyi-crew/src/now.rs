//! `shuyi-crew watch --now` (ticket 0097): one look at everything since the
//! last event handled, for a course whose workers are chats of their own.
//!
//! The Claude desktop app lets a chat start others only on the user's own
//! turn, or on its notice that chats it started ended a turn, one after
//! the other. A background command's exit is neither, so a conductor of
//! chats runs no watcher: that notice opens its next turn, and this is the
//! turn's one call. It starts the watcher beside the course, a process of
//! Shuyi Crew's own ([`crate::beside`], ticket 0258), where none is alive. It reads what the watcher reads (the branches, the
//! host, the course's pull requests), says it the same way, and waits for
//! no event. Every turn a waiting worker ends opens one, so with nothing
//! new it is one line, and a step runs only when it may have something to
//! do ([`step_due`]).

use std::collections::BTreeSet;
use std::path::Path;

use shuyi_crew_plan::Target;

use crate::config::Config;
use crate::course;
use crate::live::{self, Stepping};
use crate::pull::Reader;
use crate::step::StepV1;
use crate::store::{
    Event, Store, idle, live as at_work, open_starts, owns_its_handle, paused, session_of,
    start_item, unlaunched, waits,
};
use crate::watch;
use crate::watch::question::{self, Asking, Told};

/// `watch --now`'s arguments.
pub struct Now {
    /// The event to look from; the last one handled when left out.
    pub after: Option<u64>,
    /// What each branch is merged with too, as `watch`'s.
    pub base: Option<String>,
    /// Fetch `origin`'s `main` and other clones' runs first.
    pub fetch: bool,
    /// The harness `step` launches in, and the user's agent count; the
    /// course's own when left out.
    pub step: Option<(String, Option<u32>)>,
    /// The conductor's prose in place of JSON lines.
    pub prose: bool,
}

/// What a worker's handle starts with when the worker is a chat of the
/// desktop app, a session of its own.
const CHAT: &str = "local_";

/// Whether the run of `start` is worked in a chat its conductor started. A
/// chat the user started, which records its own handle (ticket 0087), is
/// none of the course's.
pub fn in_a_chat(events: &[Event], start: &Event) -> bool {
    session_of(events, start).is_some_and(|h| h.starts_with(CHAT))
        && !owns_its_handle(events, start)
}

/// Whether the run of `start` is a conductor's, worked in a chat: one
/// [`in_a_chat`], or one a chat took whose handle isn't recorded yet.
pub fn conducted_chat(events: &[Event], start: &Event) -> bool {
    in_a_chat(events, start)
        || (session_of(events, start).is_none() && crate::adopt::is_the_apps(events, &start.id))
}

/// The open starts of the items of the course in force; `None` without one.
pub fn open_runs(events: &[Event]) -> Option<Vec<&Event>> {
    let course = course::now(events)?;
    let open = open_starts(events).into_iter();
    Some(
        open.filter(|s| start_item(s).is_some_and(|i| course.items.contains(i)))
            .collect(),
    )
}

/// Refuses `watch --until-event` while a worker of the course is a chat of
/// its own: its exit would open a turn in which the app starts no chat,
/// and end the chain of those in which it does.
pub fn not_beside_chats(events: &[Event]) -> Result<(), String> {
    let open = open_runs(events).unwrap_or_default();
    if !open.iter().any(|s| in_a_chat(events, s)) {
        return Ok(());
    }
    Err(crate::refusal::text(
        "this course's workers are chats of their own, and a background command's end would keep \
         the app from starting the next ones: nothing is started.\nEnd the turn. Shuyi Crew \
         watches this course by itself. The app opens the next turn when a chat ends its own, and \
         `shuyi-crew watch --now --prose` is the one call to make then.",
    ))
}

/// Runs `watch --now` in `root`.
pub fn run(root: &Path, config: &Config, store: &Store, args: &Now) -> Result<(), String> {
    let events = store.events()?;
    // A course just set has handled what came before it.
    let set = course::now(&events).map_or(0, |c| number(&c.id));
    let n = args
        .after
        .unwrap_or_else(|| store.last_handled().unwrap_or(0).max(set));
    // What this pass finds is among the events read below.
    let (_, notes) = live::watch_pass(store, root, config, args.base.as_deref(), args.fetch)?;
    for note in notes {
        eprintln!("shuyi-crew: {note}");
    }
    crate::hosted::Hosted::default().look_until_proven(root, config, store)?;
    crate::ready::Watching::once().pass(root, config, store)?;
    // Before the step, which says what isn't watched, and after it, as its
    // launches may be the first to watch for (ticket 0258).
    crate::beside::start(root, config, store);
    crate::stderr::print_summary();
    let events = store.events()?;
    let stuck = crate::next::stuck(store, &events);
    for line in &stuck {
        if args.prose {
            println!("{line}");
        } else {
            eprintln!("shuyi-crew: {line}");
        }
    }
    let new = watch::after(&events, n);
    let asking = Asking::of(root, config, store, n);
    let mut holds = question::ask(&events, &asking, None);
    let due = holds.any() || !asking.told.stepped_for(&new) || step_due(root, config, &events);
    // Nothing for the conductor (ticket 0263): what is passed over stays
    // unhandled, so the next look that has something says it too.
    let idle = |holds: &question::Holds<'_>| -> Result<(), String> {
        if args.after.is_some() && store.last_handled() != Some(n) {
            store.handled(n)?;
        }
        match holds.passed_over(n) {
            Some(count) if args.prose => println!("Nothing to do. {count}."),
            None if args.prose && stuck.is_empty() => {
                println!("Nothing new since E{n}: nothing to do.");
            }
            _ => {}
        }
        Ok(())
    };
    if !due {
        return idle(&holds);
    }
    let next = |failed: bool| match new.last() {
        None => format!("Nothing new since E{n}."),
        Some(_) if failed => {
            "The step failed, so the next `shuyi-crew watch --now --prose` says these again and \
             tries it again."
                .to_owned()
        }
        Some(last) => format!(
            "Handled through {}. To see these again: `shuyi-crew watch --now --after E{n} \
             --prose`.",
            last.id
        ),
    };
    let stepping = Stepping {
        given: args.step.as_ref(),
        kept: true,
        prose: args.prose,
    };
    let answer = stepping.step(root, config, &events, &new, n);
    if answer.as_ref().is_some_and(StepV1::did_any) {
        crate::beside::start(root, config, store);
    }
    holds = question::ask(&events, &asking, answer.as_ref());
    if !holds.any() && !new.is_empty() {
        idle(&holds)?;
        if let Some(answer) = answer.filter(StepV1::did_any) {
            println!("{}", crate::step::said(root, &answer, args.prose));
        }
        return Told::read(store).stepped(store, &new);
    }
    let (mut told, failed) = live::say(root, store, answer, &holds, &events, args.prose, n, &next)?;
    // Handled now, they would call for no step at the next look, and what
    // this one couldn't start would wait for some other event.
    if failed {
        return Ok(());
    }
    told.extend(new.iter().map(|e| e.id.clone()));
    let handled = through(&store.events()?, n, &told);
    if store.last_handled() != Some(handled) {
        store.handled(handled)?;
    }
    Ok(())
}

/// The last event handled once those of `told` were said, from `E<n>`: up
/// to the first nobody was told of, which another process wrote meanwhile.
fn through(events: &[Event], n: u64, told: &BTreeSet<String>) -> u64 {
    watch::after(events, n)
        .iter()
        .take_while(|e| told.contains(&e.id))
        .last()
        .map_or(n, |e| number(&e.id))
}

/// Whether a step may have something to do though nothing new was
/// journaled: a start whose launch was refused or never made, a run to
/// offer again, a merge only a step sees (nobody reads the host), or a course
/// nobody is at work on, which must never stop unsaid. Otherwise the look
/// stays short: a step runs the project's own commands.
fn step_due(root: &Path, config: &Config, events: &[Event]) -> bool {
    let Some(open) = open_runs(events) else {
        return false;
    };
    (config.land.to == Target::PullRequest && !Reader::of(root, config).reads())
        || !open
            .iter()
            .any(|s| at_work(events, s) || paused(events, s).is_some())
        || open
            .iter()
            .filter(|s| paused(events, s).is_none())
            .any(|s| unlaunched(events, s) || (idle(events, s) && waits(events, s).is_none()))
}

/// `E<n>`'s number.
fn number(id: &str) -> u64 {
    id.trim_start_matches('E').parse().unwrap_or(0)
}
