//! The runs that only wait (ticket 0195): a worker finished its part and
//! ended, and there is nothing for another to do until its pull request
//! merges, or until the land lock is its to take. Such a run takes no
//! worker slot and isn't offered again; its claims are held as before.
//! Whose turn at the lock it is comes from the queue the journal holds and
//! a look at the lock ([`crate::land::look`]) that changes nothing. Where
//! items land side by side (ticket 0211) nobody waits for it: each such run
//! has work again, its `land` ([`left_to_land`]).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::Serialize;

use crate::config::Config;
use crate::land::{self, Look};
use crate::store::{
    Event, Kind, Store, Waits, idle, open_starts, paused, queued_at, start_item, waits,
};

/// A run that only waits, as the step's answer says it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Waiting {
    /// Its item.
    pub item: String,
    /// Its `start` event.
    pub start: String,
    /// Its branch.
    pub branch: String,
    /// What it waits for.
    pub waits_for: Waits,
    /// For the lock: what a look at it saw.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub lock: Option<Lock>,
    /// Who holds the lock, when it is held.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub held_by: Option<String>,
}

/// What a look at the land lock saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Lock {
    /// A landing or an open pull request holds it.
    Held,
    /// The next `land` can take it.
    Free,
    /// It wasn't looked at, or the look failed.
    Unread,
}

impl Waiting {
    /// What it waits for, in words.
    pub fn text(&self) -> String {
        match (self.waits_for, self.lock, &self.held_by) {
            (Waits::Merge, _, _) => "its pull request's merge".to_owned(),
            (Waits::Lock, _, Some(who)) => format!("the land lock, held by {who}"),
            (Waits::Lock, Some(Lock::Free), None) => {
                "its turn at the land lock, free now: a run ahead of it lands first, or no slot \
                 is free"
                    .to_owned()
            }
            (Waits::Lock, _, None) => "the land lock, which wasn't read".to_owned(),
        }
    }
}

/// The open runs of `events` that only wait, in the order they started,
/// the lock not looked at yet. Those whose start is in `over` have waited
/// for a pull request that ended unmerged: they have work again. So have
/// those that say they wait for the lock where items land `side_by_side`
/// ([`left_to_land`]).
pub fn of(events: &[Event], over: &BTreeSet<String>, side_by_side: bool) -> Vec<Waiting> {
    open_starts(events)
        .into_iter()
        .filter(|s| !over.contains(&s.id) && paused(events, s).is_none())
        .filter_map(|s| {
            let (Kind::Start { parent: None, .. }, Some(branch), Some(item)) =
                (&s.kind, &s.branch, start_item(s))
            else {
                return None;
            };
            let waits_for = waits(events, s)?;
            if side_by_side && waits_for == Waits::Lock {
                return None;
            }
            Some(Waiting {
                item: item.clone(),
                start: s.id.clone(),
                branch: branch.clone(),
                waits_for,
                lock: (waits_for == Waits::Lock).then_some(Lock::Unread),
                held_by: None,
            })
        })
        .collect()
}

/// Looks at the land lock when a run of `waiting` waits for it, and says
/// on each what it saw. Returns the look, `None` without one, and the
/// notes to say: a look that fails leaves every run waiting.
pub fn look(root: &Path, config: &Config, waiting: &mut [Waiting]) -> (Option<Look>, Vec<String>) {
    if !waiting.iter().any(|w| w.waits_for == Waits::Lock) {
        return (None, Vec::new());
    }
    let mut notes = Vec::new();
    let seen = Store::open(root).and_then(|store| land::look(root, config, &store, &mut notes));
    let look = match seen {
        Ok(look) => look,
        Err(e) => {
            notes.push(format!(
                "the land lock wasn't read ({e}): the runs that wait for it wait on"
            ));
            return (None, notes);
        }
    };
    for w in waiting.iter_mut().filter(|w| w.waits_for == Waits::Lock) {
        w.held_by = look.holder();
        w.lock = Some(if w.held_by.is_some() {
            Lock::Held
        } else {
            Lock::Free
        });
    }
    (Some(look), notes)
}

/// A run whose turn at the lock it may be: that run, as its item may have
/// another on another branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Turn {
    /// Its item.
    pub item: String,
    /// Its `start` event.
    pub start: String,
    /// Its branch.
    pub branch: String,
}

/// The runs whose turn at the lock it may be now, the first in the queue
/// first: one is offered, the next only when the one before can't be. The
/// queue is each run's place by its `land-queued`; past a run at work in it
/// there is nobody, as that run lands first. An item of `held` (a blocking
/// problem's, a refused claim's) is passed over, at work or not. While the
/// lock is held, only the run it is held for can go on: one whose own push
/// has it, and whose session ended with its merge no longer to come.
///
/// [`left_to_land`] is the queue where items land side by side.
pub fn turns(
    events: &[Event],
    waiting: &[Waiting],
    held: &BTreeSet<String>,
    look: &Look,
) -> Vec<Turn> {
    let waits_for = |start: &str| {
        waiting
            .iter()
            .find(|w| w.start == start)
            .map(|w| w.waits_for)
    };
    let runs = open_starts(events).into_iter().filter_map(|s| {
        let (Kind::Start { parent: None, .. }, Some(branch), Some(item)) =
            (&s.kind, &s.branch, start_item(s))
        else {
            return None;
        };
        let turn = Turn {
            item: item.clone(),
            start: s.id.clone(),
            branch: branch.clone(),
        };
        // A paused run lands nothing until it is resumed, and keeps nobody
        // behind it in the queue (ticket 0130).
        (!held.contains(item) && paused(events, s).is_none()).then_some((s, turn))
    });
    if look.holder().is_some() {
        return runs
            .filter(|(s, _)| idle(events, s) && waits_for(&s.id) != Some(Waits::Merge))
            .map(|(_, turn)| turn)
            .filter(|turn| look.lets(&turn.item, &turn.branch))
            .collect();
    }
    let mut queue: Vec<(usize, bool, Turn)> = runs
        .filter_map(|(s, turn)| {
            let queued = queued_at(events, s);
            if !idle(events, s) {
                return queued.map(|at| (at, true, turn));
            }
            if waits_for(&s.id) != Some(Waits::Lock) {
                return None;
            }
            queued
                .or_else(|| finished_at(events, s))
                .map(|at| (at, false, turn))
        })
        .collect();
    queue.sort_by_key(|(at, at_work, _)| (*at, *at_work));
    queue
        .into_iter()
        .take_while(|(_, at_work, _)| !at_work)
        .map(|(_, _, turn)| turn)
        .collect()
}

/// Where in `events` `start`'s run last ended: one that says it waits for
/// the lock and never queued stands there in the queue.
fn finished_at(events: &[Event], start: &Event) -> Option<usize> {
    events
        .iter()
        .rposition(|e| matches!(&e.kind, Kind::Finish { start: Some(f), .. } if *f == start.id))
}

/// The runs with their `land` left to run, on a project whose items land
/// side by side: those that ended waiting for the lock (ticket 0211), where
/// nobody waits for it, and those whose start is in `again`, whose pull
/// request needs the base taken in (ticket 0212). Each is offered again,
/// all at once, the first queued first, less an item of `held`.
pub fn left_to_land(
    events: &[Event],
    held: &BTreeSet<String>,
    again: &BTreeMap<String, String>,
) -> Vec<Turn> {
    let mut queue: Vec<(usize, Turn)> = open_starts(events)
        .into_iter()
        .filter(|s| match waits(events, s) {
            Some(Waits::Lock) => true,
            Some(Waits::Merge) => again.contains_key(&s.id),
            None => false,
        })
        .filter(|s| paused(events, s).is_none())
        .filter_map(|s| {
            let (Kind::Start { parent: None, .. }, Some(branch), Some(item)) =
                (&s.kind, &s.branch, start_item(s))
            else {
                return None;
            };
            let at = queued_at(events, s).or_else(|| finished_at(events, s))?;
            let turn = Turn {
                item: item.clone(),
                start: s.id.clone(),
                branch: branch.clone(),
            };
            (!held.contains(item)).then_some((at, turn))
        })
        .collect();
    queue.sort_by_key(|(at, _)| *at);
    queue.into_iter().map(|(_, turn)| turn).collect()
}
