//! `shuyi-crew watch`: merges every pair of live branches, and each with
//! the base, in memory (`git merge-tree --write-tree`), and journals a
//! conflict when a pair starts to conflict, or conflicts on other paths,
//! and `cleared` when it merges cleanly again. What the journal last said
//! of a pair is its state, so a pair that keeps conflicting is one event,
//! across passes and across watchers.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::claim::{runs, sweep};
use crate::git;
use crate::store::{Event, Kind, Locked, Store, Writer, parent_holder};

/// The kinds the conduct skill's journal-event table acts on (ticket
/// 3708): `watch --until-event` ends on one of them.
pub const ACTS_ON: [&str; 10] = [
    "conflict",
    "cleared",
    "finish",
    "outcome-unknown",
    "problem",
    "resolved",
    "report",
    "rework",
    "land-step",
    "refused",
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
/// 0059), then, under the lock, clears the pairs of a branch that is no
/// longer a live run, and merges each pair of the live branches, and each
/// with `base` when it exists. Returns the events it wrote and its notes.
///
/// Only the store's errors end it (ticket 0017): a pair git can't merge
/// is a note naming it and git's reason, and the other pairs are still
/// merged, so a long-running watcher never stops on one bad pair.
pub fn pass(
    store: &Store,
    root: &Path,
    writer: &Writer,
    base: &str,
) -> Result<(Vec<Event>, Vec<String>), String> {
    let mut notes = sweep(store, root, writer)?;
    let held = store.lock()?;
    let lock = &held;
    let branches: Vec<String> = runs(lock)?.into_keys().collect();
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

    // A run that ended by `finish` or `release`, not by the sweep, leaves
    // its pairs too: nothing merges them again.
    let ran = ran(&events);
    let live: BTreeSet<&str> = branches.iter().map(String::as_str).chain([base]).collect();
    let mut written = clear(lock, writer, |side| {
        (ran.contains(side) && !live.contains(side))
            .then(|| format!("`{side}` is no longer a live run"))
    })?;
    let (merged, merge_notes) = merge(lock, root, writer, pairs)?;
    written.extend(merged);
    notes.extend(merge_notes);
    Ok((written, notes))
}

/// Merges each of `pairs`, and journals what changed: a conflict that
/// starts or moves to other paths, or a pair that merges cleanly again. A
/// pair git can't merge (a branch deleted since the runs were read, a ref
/// git can't read) is a note, its state kept. Only the store's errors end
/// it.
fn merge(
    lock: &Locked<'_>,
    root: &Path,
    writer: &Writer,
    pairs: Vec<(String, String)>,
) -> Result<(Vec<Event>, Vec<String>), String> {
    let mut last = last_states(&lock.events()?);
    let (mut written, mut notes) = (Vec::new(), Vec::new());
    for (a, b) in pairs {
        let now = match conflicts(root, &a, &b) {
            Ok(now) => now,
            Err(e) => {
                notes.push(format!(
                    "warning: the pair `{a}` / `{b}` isn't merged this pass, its state is \
                     kept: {e}"
                ));
                continue;
            }
        };
        let was = last.remove(&(a.clone(), b.clone())).flatten();
        let kind = match (now, was) {
            (Some(paths), was) if was.as_ref() != Some(&paths) => Kind::Conflict { a, b, paths },
            (None, Some(_)) => Kind::Cleared { a, b, why: None },
            _ => continue,
        };
        written.push(lock.append(kind, writer)?);
    }
    Ok((written, notes))
}

/// Writes `cleared` for each pair whose last state is a conflict and one
/// of whose sides `gone` says is gone, with that why (ticket 0017): a
/// branch that is no longer a live run is never merged again, so nothing
/// else would ever clear it, and a conductor that pauses on conflicts
/// would keep the other side paused with nothing saying why.
pub fn clear(
    lock: &Locked<'_>,
    writer: &Writer,
    gone: impl Fn(&str) -> Option<String>,
) -> Result<Vec<Event>, String> {
    let mut written = Vec::new();
    for ((a, b), last) in last_states(&lock.events()?) {
        if last.is_none() {
            continue;
        }
        if let Some(why) = gone(&a).or_else(|| gone(&b)) {
            let why = Some(why);
            written.push(lock.append(Kind::Cleared { a, b, why }, writer)?);
        }
    }
    Ok(written)
}

/// The branches a run has held: each with a start or a claim.
fn ran(events: &[Event]) -> BTreeSet<&str> {
    events
        .iter()
        .filter(|e| matches!(e.kind, Kind::Start { .. } | Kind::Claim { .. }))
        .filter_map(|e| e.branch.as_deref())
        .collect()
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
            Kind::Cleared { a, b, .. } => {
                last.insert((a.clone(), b.clone()), None);
            }
            _ => {}
        }
    }
    last
}

/// The paths on which `a` and `b` conflict, `None` when they merge
/// cleanly. A branch is `refs/heads/<name>`; the base is as given.
///
/// Each side is resolved to a commit first: `git merge-tree` exits 1, its
/// "they conflict", for a side it can't read too, so a deleted branch
/// would read as a conflict on no path (ticket 0017). An exit of 1 whose
/// output doesn't start with a tree is an error for the same reason.
fn conflicts(root: &Path, a: &str, b: &str) -> Result<Option<Vec<String>>, String> {
    let side = |s: &str| -> Result<String, String> {
        let name = if git::has_branch(root, s)? {
            format!("refs/heads/{s}")
        } else {
            s.to_owned()
        };
        let args = [
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{name}^{{commit}}"),
        ];
        let out = git::run(root, &args)?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
        } else {
            Err(format!(
                "`{s}` is no commit here (a branch deleted since the runs were read?): \
                 `git {}` exited {}",
                args.join(" "),
                out.status
                    .code()
                    .map_or_else(|| "on a signal".to_owned(), |c| c.to_string())
            ))
        }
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
    let stdout = String::from_utf8_lossy(&out.stdout);
    let mut lines = stdout.lines();
    let tree = lines
        .next()
        .is_some_and(|l| !l.is_empty() && l.bytes().all(|c| c.is_ascii_hexdigit()));
    match out.status.code() {
        Some(0) => Ok(None),
        // The tree, then each conflicting path, up to a blank line.
        Some(1) if tree => Ok(Some(
            lines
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
            why: None,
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
        assert!(ACTS_ON.contains(&"refused"));
    }

    /// The writer of these tests, on `main`.
    fn writer() -> Writer {
        Writer {
            branch: Some("main".to_owned()),
            head: None,
            unreadable: None,
        }
    }

    /// A fresh folder for `name`, holding a repository on `main` whose
    /// branches `a` and `b` each edit the one line of `f.txt` (so they
    /// conflict), and a store.
    fn repo(name: &str) -> (std::path::PathBuf, crate::store::Store) {
        let dir =
            std::env::temp_dir().join(format!("shuyi-crew-watch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        let git = |args: &[&str]| {
            let out = git::run(&dir, args).unwrap_or_else(|e| panic!("{e}"));
            assert!(out.status.success(), "git {args:?}: {out:?}");
        };
        let commit = |line: &str| {
            std::fs::write(dir.join("f.txt"), format!("{line}\n"))
                .unwrap_or_else(|e| panic!("{e}"));
            git(&["add", "f.txt"]);
            git(&[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--quiet",
                "-m",
                line,
            ]);
        };
        git(&["init", "--quiet", "--initial-branch=main"]);
        commit("main");
        for side in ["a", "b"] {
            git(&["switch", "--quiet", "-c", side, "main"]);
            commit(side);
        }
        git(&["switch", "--quiet", "main"]);
        let store = crate::store::Store::at(dir.join("store")).unwrap_or_else(|e| panic!("{e}"));
        (dir, store)
    }

    fn pair(a: &str, b: &str) -> (String, String) {
        (a.to_owned(), b.to_owned())
    }

    // Guard of ticket 0017, a branch deleted after the runs were read: its
    // pair is a note naming it and git's reason, and the other pairs are
    // still merged and journaled.
    #[test]
    fn a_pair_whose_branch_is_gone_is_a_note_and_the_others_are_still_merged() {
        let (dir, store) = repo("gone");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let pairs = vec![pair("a", "deleted"), pair("a", "b"), pair("b", "main")];
        let (written, notes) =
            merge(&lock, &dir, &writer(), pairs).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("`a` / `deleted`"), "{notes:?}");
        assert!(
            notes[0].contains("`deleted` is no commit here"),
            "{notes:?}"
        );
        let kinds: Vec<&Kind> = written.iter().map(|e| &e.kind).collect();
        assert!(
            matches!(kinds[..], [Kind::Conflict { a, b, .. }] if a == "a" && b == "b"),
            "{kinds:?}"
        );
        drop(lock);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Guard of ticket 0017, a branch whose ref git can't read (a loose ref
    // holding garbage): its pair is a note, the other pairs still merged.
    #[test]
    fn a_pair_on_a_ref_git_cant_read_is_a_note_and_the_others_are_still_merged() {
        let (dir, store) = repo("broken");
        std::fs::write(dir.join(".git/refs/heads/broken"), "garbage\n")
            .unwrap_or_else(|e| panic!("{e}"));
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let pairs = vec![pair("broken", "a"), pair("a", "b")];
        let (written, notes) =
            merge(&lock, &dir, &writer(), pairs).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("`broken` / `a`"), "{notes:?}");
        assert_eq!(written.len(), 1, "{written:?}");
        drop(lock);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Ticket 0017: a pair the sweep clears is out of conflict for
    // `last_states`, its why kept; a pair cleared once isn't cleared again.
    #[test]
    fn a_conflict_of_a_gone_side_is_cleared_once_with_its_why() {
        let (dir, store) = repo("clear");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let conflict = |a: &str, b: &str| Kind::Conflict {
            a: a.to_owned(),
            b: b.to_owned(),
            paths: vec!["f.txt".to_owned()],
        };
        for kind in [conflict("a", "b"), conflict("c", "d")] {
            lock.append(kind, &writer())
                .unwrap_or_else(|e| panic!("{e}"));
        }
        let gone = |side: &str| (side == "b").then(|| "branch `b` is gone".to_owned());
        let cleared = clear(&lock, &writer(), gone).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(cleared.len(), 1, "{cleared:?}");
        assert_eq!(
            cleared[0].kind,
            Kind::Cleared {
                a: "a".to_owned(),
                b: "b".to_owned(),
                why: Some("branch `b` is gone".to_owned()),
            }
        );
        let last = last_states(&lock.events().unwrap_or_else(|e| panic!("{e}")));
        assert_eq!(last.get(&pair("a", "b")), Some(&None));
        assert!(matches!(last.get(&pair("c", "d")), Some(Some(_))));
        assert_eq!(clear(&lock, &writer(), gone).map(|c| c.len()), Ok(0));
        drop(lock);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
