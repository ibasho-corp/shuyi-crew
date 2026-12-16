//! `shuyi-crew watch`: merges every pair of live branches, and each with
//! the base, in memory (`git merge-tree --write-tree`), and journals a
//! conflict when a pair starts to conflict, or conflicts on other paths,
//! and `cleared` when it merges cleanly again. What the journal last said
//! of a pair is its state, so a pair that keeps conflicting is one event,
//! across passes and across watchers.

use std::collections::BTreeMap;
use std::path::Path;

use crate::claim::{runs, sweep};
use crate::git;
use crate::store::{Event, Kind, Store, Writer, parent_holder};

/// The kinds the conduct skill's journal-event table acts on (ticket
/// 3708): `watch --until-event` ends on one of them.
pub const ACTS_ON: [&str; 9] = [
    "conflict",
    "cleared",
    "finish",
    "outcome-unknown",
    "problem",
    "resolved",
    "report",
    "rework",
    "land-step",
];

/// The events after `E<after>` of a kind in [`ACTS_ON`], whoever wrote
/// them: this watcher, a `watch --once` of the user's or another
/// session's, or a run. The state is read from the journal, never waited
/// for as an edge.
pub fn after(events: &[Event], after: u64) -> Vec<&Event> {
    events
        .iter()
        .filter(|e| {
            e.id.trim_start_matches('E')
                .parse::<u64>()
                .is_ok_and(|n| n > after)
        })
        .filter(|e| {
            serde_json::to_value(&e.kind)
                .ok()
                .and_then(|v| v["kind"].as_str().map(|k| ACTS_ON.contains(&k)))
                .unwrap_or(false)
        })
        .collect()
}

/// One pass: lets go of runs that are gone (the sweep takes the store's
/// lock itself, and deletes their refs on `origin` without it, ticket
/// 0059), then, under the lock, merges each pair of the live branches,
/// and each with `base` when it exists. Returns the events it wrote and
/// its notes.
pub fn pass(
    store: &Store,
    root: &Path,
    writer: &Writer,
    base: &str,
) -> Result<(Vec<Event>, Vec<String>), String> {
    let mut notes = sweep(store, root, writer)?;
    let lock = store.lock()?;
    let branches: Vec<String> = runs(&lock)?.into_keys().collect();
    // A sub-agent's branch and its parent are one run (ticket 3708): their
    // pair isn't watched.
    let events = lock.events()?;
    let holder = |b: &str| parent_holder(&events, b).map_or_else(|| b.to_owned(), |(p, _)| p);
    let mut pairs = Vec::new();
    for (i, a) in branches.iter().enumerate() {
        pairs.extend(
            branches[i + 1..]
                .iter()
                .filter(|b| holder(a) != holder(b))
                .map(|b| (a.clone(), b.clone())),
        );
    }
    if git::run(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{base}^{{commit}}"),
        ],
    )
    .is_ok_and(|o| o.status.success())
    {
        pairs.extend(branches.iter().map(|a| (a.clone(), base.to_owned())));
    } else {
        notes.push(format!(
            "no `{base}` here: the branches are merged with each other only"
        ));
    }

    let mut last = last_states(&lock.events()?);
    let mut written = Vec::new();
    for (a, b) in pairs {
        let now = conflicts(root, &a, &b)?;
        let was = last.remove(&(a.clone(), b.clone())).flatten();
        let kind = match (now, was) {
            (Some(paths), was) if was.as_ref() != Some(&paths) => Kind::Conflict { a, b, paths },
            (None, Some(_)) => Kind::Cleared { a, b },
            _ => continue,
        };
        written.push(lock.append(kind, writer)?);
    }
    Ok((written, notes))
}

/// What the journal last said of each pair: its conflicting paths, or
/// `None` once cleared.
fn last_states(events: &[Event]) -> BTreeMap<(String, String), Option<Vec<String>>> {
    let mut last = BTreeMap::new();
    for e in events {
        match &e.kind {
            Kind::Conflict { a, b, paths } => {
                last.insert((a.clone(), b.clone()), Some(paths.clone()));
            }
            Kind::Cleared { a, b } => {
                last.insert((a.clone(), b.clone()), None);
            }
            _ => {}
        }
    }
    last
}

/// The paths on which `a` and `b` conflict, `None` when they merge
/// cleanly. A branch is `refs/heads/<name>`; the base is as given.
fn conflicts(root: &Path, a: &str, b: &str) -> Result<Option<Vec<String>>, String> {
    let side = |s: &str| -> Result<String, String> {
        Ok(if git::has_branch(root, s)? {
            format!("refs/heads/{s}")
        } else {
            s.to_owned()
        })
    };
    let (a, b) = (side(a)?, side(b)?);
    let args = [
        "merge-tree",
        "--write-tree",
        "--name-only",
        "--no-messages",
        &a,
        &b,
    ];
    let out = git::run(root, &args)?;
    match out.status.code() {
        Some(0) => Ok(None),
        // The tree, then each conflicting path, up to a blank line.
        Some(1) => Ok(Some(
            String::from_utf8_lossy(&out.stdout)
                .lines()
                .skip(1)
                .take_while(|l| !l.is_empty())
                .map(str::to_owned)
                .collect(),
        )),
        _ => Err(format!(
            "`git {}` failed: {}",
            args.join(" "),
            git::reason(&out)
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(n: u64, kind: Kind) -> Event {
        Event {
            v: crate::store::VERSION,
            id: format!("E{n}"),
            at: 0,
            branch: None,
            head: None,
            kind,
        }
    }

    #[test]
    fn only_an_acted_on_event_after_the_cursor_ends_the_wait() {
        let pair = || Kind::Cleared {
            a: "a".to_owned(),
            b: "b".to_owned(),
        };
        let events = [
            event(1, pair()),
            event(2, Kind::Claim { resources: vec![] }),
            event(
                3,
                Kind::Compacted {
                    worker: "w".to_owned(),
                },
            ),
            event(4, pair()),
        ];
        let ids = |n| -> Vec<&str> { after(&events, n).iter().map(|e| e.id.as_str()).collect() };
        assert_eq!(ids(0), ["E1", "E4"]);
        assert_eq!(ids(1), ["E4"]);
        assert_eq!(ids(4), Vec::<&str>::new());
        assert!(ACTS_ON.contains(&"problem") && ACTS_ON.contains(&"conflict"));
    }
}
