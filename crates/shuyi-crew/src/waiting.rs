//! The runs that only wait (ticket 0195): a worker finished its part and
//! ended, and there is nothing for another to do until its pull request
//! merges, or until the land lock is its to take. Such a run takes no
//! worker slot and isn't offered again; its claims are held as before.
//! Whose turn at the lock it is comes from the queue the journal holds and
//! a look at the lock ([`crate::land::look`]) that changes nothing.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Serialize;

use crate::config::Config;
use crate::land::{self, Look};
use crate::store::{Event, Kind, Store, Waits, idle, open_starts, queued_at, start_item, waits};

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
/// for a pull request that ended unmerged: they have work again.
pub fn of(events: &[Event], over: &BTreeSet<String>) -> Vec<Waiting> {
    open_starts(events)
        .into_iter()
        .filter(|s| !over.contains(&s.id))
        .filter_map(|s| {
            let (Kind::Start { parent: None, .. }, Some(branch), Some(item)) =
                (&s.kind, &s.branch, start_item(s))
            else {
                return None;
            };
            let waits_for = waits(events, s)?;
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

/// The items of `waiting` whose turn at the lock it may be now, the first
/// in the queue first: one is offered, the next only when the one before
/// can't be. The queue is each run's place by its `land-queued`; past a
/// run at work in it there is nobody, as that run lands first. An item of
/// `held` (a blocking problem's, a refused claim's) is passed over, at
/// work or not. While the lock is held, only the run it is held for, its
/// own push there from before, can go on.
pub fn turns(
    events: &[Event],
    waiting: &[Waiting],
    held: &BTreeSet<String>,
    look: &Look,
) -> Vec<String> {
    let of_start = |start: &str| {
        waiting
            .iter()
            .find(|w| w.start == start && w.waits_for == Waits::Lock)
    };
    let mut queue: Vec<(usize, bool, &String)> = open_starts(events)
        .into_iter()
        .filter(|s| matches!(&s.kind, Kind::Start { parent: None, .. }))
        .filter_map(|s| {
            let item = start_item(s).filter(|i| !held.contains(*i))?;
            let queued = queued_at(events, s);
            if !idle(events, s) {
                return queued.map(|at| (at, true, item));
            }
            of_start(&s.id)?;
            // One that says it waits and never queued stands where it said.
            let said = || {
                events.iter().rposition(
                    |e| matches!(&e.kind, Kind::Finish { start: Some(f), .. } if *f == s.id),
                )
            };
            queued.or_else(said).map(|at| (at, false, item))
        })
        .collect();
    queue.sort_unstable();
    if look.holder().is_some() {
        return waiting
            .iter()
            .filter(|w| w.waits_for == Waits::Lock && !held.contains(&w.item))
            .filter(|w| look.lets(&w.item, &w.branch))
            .map(|w| w.item.clone())
            .collect();
    }
    queue
        .into_iter()
        .take_while(|(_, at_work, _)| !at_work)
        .map(|(_, _, item)| item.clone())
        .collect()
}
