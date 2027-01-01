//! The one question `watch --until-event`, `watch --now` and the `Stop`
//! hook ask (ticket 0263): do these events, with the step's answer, hold
//! something for the conductor to do or tell? Each end of the watcher
//! starts a turn, so what holds nothing is passed over: it stays in the
//! journal, and the next end counts it and says it with the rest.
//!
//! An answer that can't be known is a yes.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use shuyi_crew::conduct::WAITS_ON_MERGE;

use super::{after, kind_of, ours, overlap};
use crate::config::Config;
use crate::ready::{self, FIX, READY, WAITING};
use crate::step::StepV1;
use crate::store::{
    Event, Kind, Outcome, PrLine, Store, Waits, idle, open_starts, paused, start_item,
};

/// How long the end of a run that only waits for its merge is kept for its
/// pull request's verdict, in seconds: then it is told alone.
const VERDICT_SECS: u64 = 120;

/// The store's file of what the conductor was last told.
const TOLD: &str = "told.json";

/// What the conductor was last told, whichever command printed it: the
/// step's own pull request lines are in no event.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Told {
    /// The last event printed. One asked for the events before it again was
    /// never read: then the lines count for nothing.
    through: u64,
    /// The last event a step of `watch --now` ran for.
    #[serde(default)]
    stepped: u64,
    /// What was last printed of each pull request.
    lines: BTreeMap<String, Said>,
}

/// What the conductor knows of one pull request.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Said {
    /// Its last verdict; `None` where none was ever read.
    verdict: Option<PrLine>,
    /// Whether it was said since that it couldn't be read for long.
    lost: bool,
}

/// Notes `pr`, said last, in `said`: one that couldn't be read never takes
/// the place of a verdict.
fn note(said: &mut BTreeMap<String, Said>, pr: &PrLine) {
    let entry = || pr.key().to_owned();
    if ready::is_unread_long(pr) {
        said.entry(entry()).or_default().lost = true;
    } else if !pr.unread {
        let verdict = Some(pr.clone());
        said.insert(
            entry(),
            Said {
                verdict,
                lost: false,
            },
        );
    }
}

impl Told {
    /// As `store` has it; nothing where it can't be read, which only tells
    /// a verdict again.
    pub fn read(store: &Store) -> Self {
        fs::read_to_string(store.dir().join(TOLD))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    /// Whether the conductor was told that `pr`, of a pull request with no
    /// item, is ready at its commit (ticket 0295).
    pub fn knows(&self, pr: &PrLine) -> bool {
        let verdict = self.lines.get(pr.key()).and_then(|l| l.verdict.as_ref());
        verdict.is_some_and(|told| is_told(told, pr))
    }

    /// Whether a step of `watch --now` ran for every one of `new`.
    pub fn stepped_for(&self, new: &[&Event]) -> bool {
        new.last()
            .is_none_or(|e| overlap::number(e) <= self.stepped)
    }

    /// Notes that a step ran for `new` and there was nothing to tell.
    pub fn stepped(mut self, store: &Store, new: &[&Event]) -> Result<(), String> {
        self.stepped = new.last().map_or(self.stepped, |e| overlap::number(e));
        self.write(store)
    }

    /// What the conductor knows of each pull request, `E<n>` the last of
    /// `events` it handled. The `Stop` hook tells of events too, and notes
    /// nothing here: the journal's lines after what is remembered are newer.
    fn at(&self, events: &[Event], n: u64) -> BTreeMap<String, Said> {
        let kept = self.through <= n;
        let through = if kept { self.through } else { n };
        let mut said = BTreeMap::new();
        let (older, newer): (Vec<&Event>, Vec<&Event>) = events
            .iter()
            .filter(|e| overlap::number(e) <= n)
            .partition(|e| overlap::number(e) <= through);
        lines(&older).for_each(|pr| note(&mut said, pr));
        if kept {
            said.extend(self.lines.clone());
        }
        lines(&newer).for_each(|pr| note(&mut said, pr));
        said
    }

    /// Notes that those of `events` after `E<n>`, and then the step's `prs`,
    /// were printed.
    pub fn printed(
        mut self,
        store: &Store,
        n: u64,
        events: &[Event],
        prs: &[PrLine],
    ) -> Result<(), String> {
        let new = after(events, n);
        self.lines = self.at(events, n);
        self.through = new.last().map_or(n, |e| overlap::number(e));
        for pr in lines(&new).chain(prs) {
            note(&mut self.lines, pr);
        }
        self.write(store)
    }

    fn write(&self, store: &Store) -> Result<(), String> {
        let text = serde_json::to_string(self).map_err(|e| e.to_string())?;
        let path = store.dir().join(TOLD);
        let new = store.dir().join(format!("{TOLD}.new"));
        fs::write(&new, text + "\n").map_err(|e| format!("{}: {e}", new.display()))?;
        fs::rename(&new, &path).map_err(|e| format!("{}: {e}", path.display()))
    }
}

/// What the question is asked with, beside the events and the step.
#[derive(Debug, Clone, Default)]
pub struct Asking {
    /// The last event handled.
    pub after: u64,
    /// The time, in seconds since the Unix epoch.
    pub now: u64,
    /// Whether anybody says if the project's pull requests can be merged.
    pub verdicts: bool,
    /// What a run's branch lands on, as a `conflict` names it.
    pub base: String,
    /// What the conductor was last told.
    pub told: Told,
}

impl Asking {
    /// Asked now, of the project in `root`, about what came after `E<n>`.
    pub fn of(root: &Path, config: &Config, store: &Store, n: u64) -> Self {
        Self {
            after: n,
            now: now(),
            verdicts: ready::answers(root, config),
            base: crate::report::target(config),
            told: Told::read(store),
        }
    }
}

/// The time, in seconds since the Unix epoch.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The question's answer.
#[derive(Debug, Default)]
pub struct Holds<'e> {
    /// The events that hold something, oldest first.
    pub wakes: Vec<&'e Event>,
    /// The others.
    pub passed: Vec<&'e Event>,
    /// Whether the step's answer does.
    pub step: bool,
    /// When one of `passed` will hold something by itself, in seconds since
    /// the Unix epoch.
    pub due: Option<u64>,
}

impl Holds<'_> {
    /// Whether there is something for the conductor to do or tell.
    pub fn any(&self) -> bool {
        self.step || !self.wakes.is_empty()
    }

    /// The line that counts what was passed over since `E<n>`, if anything.
    pub fn passed_over(&self, n: u64) -> Option<String> {
        let mut counts: Vec<(String, usize)> = Vec::new();
        for e in &self.passed {
            let kind = kind_of(e);
            match counts.iter_mut().find(|(k, _)| *k == kind) {
                Some((_, count)) => *count += 1,
                None => counts.push((kind, 1)),
            }
        }
        let each: Vec<String> = counts
            .iter()
            .map(|(kind, n)| format!("{n} {}", noun(kind, *n)))
            .collect();
        (!each.is_empty()).then(|| format!("Passed over since E{n}: {}", each.join(", ")))
    }
}

/// `n` events of `kind`, in words.
fn noun(kind: &str, n: usize) -> String {
    let (one, many) = match kind {
        "cleared" => ("cleared", "cleared"),
        "finish" => ("session ended", "sessions ended"),
        "pull-request-changed" => ("pull request changed", "pull requests changed"),
        "pull-requests" => ("unchanged verdict", "unchanged verdicts"),
        _ => return format!("{kind}{}", if n == 1 { "" } else { "s" }),
    };
    if n == 1 { one } else { many }.to_owned()
}

/// Asks it of the events after the last one handled, and of `step`, the
/// answer of the step run for them.
pub fn ask<'e>(events: &'e [Event], asking: &Asking, step: Option<&StepV1>) -> Holds<'e> {
    let new = after(events, asking.after);
    let runs = Runs {
        events,
        open: open_starts(events),
        ours: ours(events),
    };
    let verdicts = Verdicts::of(events, asking, &new);
    let mut holds = Holds {
        step: step.is_some_and(StepV1::asks),
        ..Holds::default()
    };
    for e in new {
        let wakes = match &e.kind {
            Kind::Conflict { a, b, .. } => {
                runs.pair_is_left(a, b, &asking.base) && !runs.pair_moved_on(e, a, b)
            }
            Kind::Overlap { a, b, .. } => runs.pair_is_left(a, b, &asking.base),
            Kind::PullRequestChanged {
                item,
                start,
                commit,
                change,
                ..
            } => match change.as_str() {
                "conflict" => !runs.is_live_start(start) && !runs.is_past(e, item, commit),
                "checks-finished" => !verdicts.is_known(item),
                _ => true,
            },
            Kind::Cleared { a, b, .. } => runs.paused(a) || runs.paused(b),
            Kind::PullRequests { ended, prs, .. } => {
                !ended.is_empty() || prs.iter().any(|pr| verdicts.new.contains_key(pr.key()))
            }
            Kind::Finish { item, .. } if only_waits(&e.kind) => {
                let alone = e.at.saturating_add(VERDICT_SECS);
                let wakes = verdicts.new.values().any(|pr| pr.item == *item)
                    || !asking.verdicts
                    || (!verdicts.is_known_ready(item) && asking.now >= alone);
                if !wakes && !verdicts.is_known_ready(item) {
                    holds.due = Some(holds.due.map_or(alone, |due| due.min(alone)));
                }
                wakes
            }
            _ => true,
        };
        if wakes {
            holds.wakes.push(e);
        } else {
            holds.passed.push(e);
        }
    }
    holds
}

/// Whether the `finish` `kind` ends a session whose run only waits for its
/// pull request's merge, as [`crate::store::waits`] reads one.
fn only_waits(kind: &Kind) -> bool {
    let Kind::Finish {
        outcome,
        why,
        waits,
        ..
    } = kind
    else {
        return false;
    };
    Outcome::read(outcome) == Outcome::EndedUnfinished
        && match waits.as_deref().and_then(Waits::read) {
            Some(waits) => waits == Waits::Merge,
            None => why.as_ref().is_some_and(|w| w.contains(WAITS_ON_MERGE)),
        }
}

/// The runs as the journal leaves them.
struct Runs<'e> {
    events: &'e [Event],
    open: Vec<&'e Event>,
    ours: BTreeSet<&'e str>,
}

impl Runs<'_> {
    /// Whether the pair `a` and `b` is left to the conductor. Never where a
    /// worker is on a side: it settles it as it lands. Two runs that only
    /// wait have nobody to tell, and a run nobody is on that conflicts with
    /// `base` needs a worker. A branch that claims with no start can't be
    /// told of.
    fn pair_is_left(&self, a: &str, b: &str, base: &str) -> bool {
        let sides = [a, b];
        !sides.iter().any(|side| self.is_live(side))
            && (sides.iter().any(|side| self.only_claims(side))
                || (sides.contains(&base) && sides.iter().any(|side| self.is_open(side))))
    }

    /// Whether a session may be at work on `side`.
    fn is_live(&self, side: &str) -> bool {
        self.open
            .iter()
            .any(|s| s.branch.as_deref() == Some(side) && !idle(self.events, s))
    }

    /// Whether a session may be at work on the run of `start`.
    fn is_live_start(&self, start: &str) -> bool {
        self.open
            .iter()
            .any(|s| s.id == start && !idle(self.events, s))
    }

    /// Whether `side` is a run of the course that isn't over.
    fn is_open(&self, side: &str) -> bool {
        self.ours.contains(side) && self.open.iter().any(|s| s.branch.as_deref() == Some(side))
    }

    /// Whether `side` is a branch that claims and never had a start.
    fn only_claims(&self, side: &str) -> bool {
        self.ours.contains(side)
            && !self
                .events
                .iter()
                .any(|e| e.branch.as_deref() == Some(side) && start_item(e).is_some())
    }

    /// The events after `e`.
    fn since(&self, e: &Event) -> impl Iterator<Item = &Event> + use<'_> {
        let n = overlap::number(e);
        self.events.iter().filter(move |e| overlap::number(e) > n)
    }

    /// Whether the journal has a newer state of the pair than `e`'s: its
    /// worker settled it meanwhile, or the newer one is asked about.
    fn pair_moved_on(&self, e: &Event, a: &str, b: &str) -> bool {
        self.since(e).any(|later| match &later.kind {
            Kind::Conflict { a: one, b: two, .. } | Kind::Cleared { a: one, b: two, .. } => {
                one == a && two == b
            }
            _ => false,
        })
    }

    /// Whether `item`'s pull request was ready, or at another commit than
    /// `commit`, after `e` said that it conflicts there.
    fn is_past(&self, e: &Event, item: &str, commit: &str) -> bool {
        self.since(e).any(|e| match &e.kind {
            Kind::PullRequestChanged {
                item: i, commit: c, ..
            } => i == item && c != commit,
            Kind::PullRequests { prs, .. } => {
                prs.iter().any(|pr| pr.item == item && pr.verdict == READY)
            }
            _ => false,
        })
    }

    /// Whether `side` is a run that is paused.
    fn paused(&self, side: &str) -> bool {
        self.open
            .iter()
            .any(|s| s.branch.as_deref() == Some(side) && paused(self.events, s).is_some())
    }
}

/// The pull request lines of `events`, in their order.
fn lines<'e>(events: &[&'e Event]) -> impl Iterator<Item = &'e PrLine> {
    let prs: Vec<&PrLine> = events
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::PullRequests { prs, .. } => Some(prs),
            _ => None,
        })
        .flatten()
        .collect();
    prs.into_iter()
}

/// What is known of each pull request, and what is new.
struct Verdicts<'e> {
    /// What was told of each.
    told: BTreeMap<String, Said>,
    /// The last one since, where it differs.
    new: BTreeMap<&'e str, &'e PrLine>,
}

impl<'e> Verdicts<'e> {
    fn of(events: &'e [Event], asking: &Asking, new: &[&'e Event]) -> Self {
        let told = asking.told.at(events, asking.after);
        let mut now = told.clone();
        let mut last: BTreeMap<&str, &PrLine> = BTreeMap::new();
        // Those that were read since.
        let mut read = BTreeSet::new();
        for pr in lines(new) {
            note(&mut now, pr);
            if !pr.unread && !ready::is_unread_long(pr) {
                read.insert(pr.key());
            }
            last.insert(pr.key(), pr);
        }
        last.retain(|key, _| {
            now.get(*key)
                .is_some_and(|now| differs(told.get(*key), now, read.contains(key)))
        });
        Self { told, new: last }
    }

    /// Whether the conductor knows already that `item`'s pull request is
    /// ready.
    fn is_known_ready(&self, item: &str) -> bool {
        self.last_told(item).is_some_and(|pr| pr.verdict == READY)
    }

    /// Whether the conductor knows `item`'s verdict already, ready or not,
    /// and nothing new is to be said of it. One that waits is none yet.
    fn is_known(&self, item: &str) -> bool {
        self.last_told(item).is_some_and(|pr| pr.verdict != WAITING)
            && !self.new.values().any(|pr| pr.item == item)
    }

    /// The verdict last told of `item`, unless it was said since that it
    /// can't be read.
    fn last_told(&self, item: &str) -> Option<&PrLine> {
        self.told
            .values()
            .filter(|said| !said.lost)
            .filter_map(|said| said.verdict.as_ref())
            .find(|pr| pr.item == item)
    }
}

/// Whether `told`, said last of the pull request of `now`, which has no item,
/// said that this commit is ready, or that it was said before. A line from
/// before 0295 names no commit.
fn is_told(told: &PrLine, now: &PrLine) -> bool {
    now.head.is_some()
        && (told.head.is_none() || told.head == now.head)
        && (told.verdict == READY || told.told.is_some())
}

/// Whether `now` says something of a pull request that `told`, what the
/// conductor knows of it, doesn't; `read`, whether it was read in between.
/// Read again after it couldn't be for long, only `ready` is said anew: it
/// can be merged after all.
fn differs(told: Option<&Said>, now: &Said, read: bool) -> bool {
    let lost = told.is_some_and(|told| told.lost);
    if now.lost {
        return !lost || read;
    }
    // The host's own work, right after: what it settles on is said.
    let Some(now) = now.verdict.as_ref().filter(|pr| !(lost && pr.settling)) else {
        return false;
    };
    let Some(told) = told.and_then(|told| told.verdict.as_ref()) else {
        return now.verdict != WAITING;
    };
    if now.head.is_some() && now.verdict != FIX {
        // Each commit of one with no item is ready once, whatever it waited
        // for in between.
        let knows = is_told(told, now);
        if now.verdict == READY || knows {
            return !knows || (now.verdict == READY && lost);
        }
    }
    told.verdict != now.verdict
        || (now.verdict == FIX && told.line != now.line)
        || (now.verdict == READY && lost)
}

#[cfg(test)]
mod tests;
