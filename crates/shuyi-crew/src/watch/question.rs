//! The one question `watch --until-event`, `watch --now` and the `Stop`
//! hook ask (ticket 0263): do these events, with the step's answer, hold
//! something for the conductor to do or tell? Each end of the watcher
//! starts a turn, so what holds nothing is passed over: it stays in the
//! journal, and the next end counts it and says it with the rest.
//!
//! An answer that can't be known is a yes.

use std::collections::BTreeMap;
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
    /// Each pull request's last line printed.
    lines: BTreeMap<String, PrLine>,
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

    /// Notes that `new`, the events after `E<n>`, and the step's `prs` were
    /// printed.
    pub fn printed(
        mut self,
        store: &Store,
        n: u64,
        new: &[&Event],
        prs: &[PrLine],
    ) -> Result<(), String> {
        if self.through > n {
            self.lines.clear();
        }
        self.through = new.last().map_or(n, |e| overlap::number(e));
        for pr in lines(new).chain(prs) {
            self.lines.insert(pr.key().to_owned(), pr.clone());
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
            Kind::Conflict { a, b, .. } | Kind::Overlap { a, b, .. } => {
                runs.at_work(a) || runs.at_work(b)
            }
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
    ours: std::collections::BTreeSet<&'e str>,
}

impl Runs<'_> {
    /// Whether a session may be at work on `side`, a run of the course: one
    /// whose last session ended, or that is over, has nobody to tell. A
    /// branch that claims with no start can't be told of.
    fn at_work(&self, side: &str) -> bool {
        let on = |e: &Event| e.branch.as_deref() == Some(side) && start_item(e).is_some();
        self.ours.contains(side)
            && (self.open.iter().any(|s| on(s) && !idle(self.events, s))
                || !self.events.iter().any(on))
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

/// Each pull request's last line, told and since.
struct Verdicts<'e> {
    /// The last line told of each.
    told: BTreeMap<String, PrLine>,
    /// The last one since, where it differs.
    new: BTreeMap<&'e str, &'e PrLine>,
}

impl<'e> Verdicts<'e> {
    fn of(events: &'e [Event], asking: &Asking, new: &[&'e Event]) -> Self {
        let before: Vec<&Event> = events
            .iter()
            .filter(|e| overlap::number(e) <= asking.after)
            .collect();
        let mut told: BTreeMap<String, PrLine> = lines(&before)
            .map(|pr| (pr.key().to_owned(), pr.clone()))
            .collect();
        if asking.told.through <= asking.after {
            told.extend(asking.told.lines.clone());
        }
        let mut last: BTreeMap<&str, &PrLine> = lines(new).map(|pr| (pr.key(), pr)).collect();
        last.retain(|key, pr| differs(told.get(*key), pr));
        Self { told, new: last }
    }

    /// Whether the conductor knows already that `item`'s pull request is
    /// ready.
    fn is_known_ready(&self, item: &str) -> bool {
        self.told
            .values()
            .any(|pr| pr.item == item && pr.verdict == READY)
    }
}

/// Whether `now` says something of a pull request that `told`, the last
/// line the conductor read of it, doesn't.
fn differs(told: Option<&PrLine>, now: &PrLine) -> bool {
    let Some(told) = told else {
        return now.verdict != WAITING || ready::is_unread_long(now);
    };
    told.verdict != now.verdict
        || (now.verdict == FIX && told.line != now.line)
        || (ready::is_unread_long(now) && !ready::is_unread_long(told))
}

#[cfg(test)]
mod tests;
