//! `shuyi-crew watch`: merges every pair of live branches, and each with
//! the base, in memory (`git merge-tree --write-tree`), and journals a
//! conflict when a pair starts to conflict, or conflicts on other paths,
//! and `cleared` when it merges cleanly again. What the journal last said
//! of a pair (its paths, and which are mechanical, ticket 0019) is its
//! state, so a pair that keeps conflicting is one event, across passes
//! and across watchers. With `--fetch`, each live branch is merged with
//! other clones' runs too ([`crate::others`], ticket 0020). Each pass
//! also reads each run's worktree, and journals an `overlap` when two
//! runs change one resource before either commits (`overlap`, ticket
//! 0126).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::claim::{runs, sweep};
use crate::git;
use crate::others::{self, Remote};
use crate::run::ProjectCommand;
use crate::store::{Event, Kind, Locked, Store, Writer, parent_holder};

mod overlap;

/// The kinds the conduct skill's journal-event table acts on (ticket
/// 3708): `watch --until-event` ends on one of them.
pub const ACTS_ON: [&str; 11] = [
    "conflict",
    "cleared",
    // Two runs on one resource before a commit (ticket 0126); its
    // clearing needs nothing of the conductor, so it wakes none.
    "overlap",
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
/// with `base` when it exists. A conflicting path is marked mechanical
/// when [`mechanical`] says so, the project's `resources` command
/// (`resources`, its line) read for it. Returns the events it wrote and
/// its notes.
///
/// `remote` is what `--fetch` found of other clones' runs (ticket 0020):
/// each live branch is merged with each, named `origin/<branch>`, but a
/// branch that is, or was, a run of this clone, which is this clone's own
/// work pushed. A pair with one that `remote` knows is gone is cleared,
/// with why [`others::GONE`]; without `remote` (no `--fetch`, or a fetch
/// that failed) no pair with one is merged or cleared.
///
/// Only the store's errors end it (ticket 0017): a pair git can't merge
/// is a note naming it and git's reason, and the other pairs are still
/// merged, so a long-running watcher never stops on one bad pair.
pub fn pass(
    store: &Store,
    root: &Path,
    writer: &Writer,
    base: &str,
    resources: Option<&str>,
    remote: Option<&Remote>,
) -> Result<(Vec<Event>, Vec<String>), String> {
    let mut notes = sweep(store, root, writer)?;
    let has_base = git::run(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{base}^{{commit}}"),
        ],
    )
    .is_ok_and(|o| o.status.success());
    // Each run's own changes, read from its worktree outside the lock
    // (ticket 0126): the lock is held only to read the runs.
    let (snapshot, seen) = {
        let lock = store.lock()?;
        let seen = lock.events()?.last().map_or(0, overlap::number);
        (runs(&lock)?, seen)
    };
    let changes = overlap::read_all(
        root,
        &snapshot,
        has_base.then_some(base),
        resources,
        &mut notes,
    );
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
    if has_base {
        pairs.extend(branches.iter().map(|a| (a.clone(), base.to_owned())));
    } else {
        notes.push(format!(
            "no `{base}` here: the branches are merged with each other only"
        ));
    }

    let ran = ran(&events);
    // Other clones' runs: each live branch with each, but this clone's own
    // branches, whose claim refs and pull requests are on `origin` too.
    let own = |b: &str| ran.contains(b) || branches.iter().any(|l| l == b);
    let mut prs = BTreeMap::new();
    for (branch, pr) in remote.map(|r| &r.runs).into_iter().flatten() {
        let side = format!("{}{branch}", others::SIDE);
        if own(branch) || side == base {
            continue;
        }
        pairs.extend(branches.iter().map(|a| (a.clone(), side.clone())));
        if let Some(pr) = pr {
            prs.insert(side, pr.clone());
        }
    }

    // A run that ended by `finish` or `release`, not by the sweep, leaves
    // its pairs too: nothing merges them again. So does another clone's
    // run that is gone (ticket 0020).
    let live: BTreeSet<&str> = branches.iter().map(String::as_str).chain([base]).collect();
    let mut written = clear(lock, writer, |side| {
        if ran.contains(side) && !live.contains(side) {
            return Some(format!("`{side}` is no longer a live run"));
        }
        let branch = side.strip_prefix(others::SIDE)?;
        let remote = remote?;
        (side != base && (own(branch) || remote.gone(branch))).then(|| others::GONE.to_owned())
    })?;
    let marking = Marking {
        base: has_base.then_some(base),
        resources,
        prs: &prs,
    };
    let (merged, merge_notes) = merge(lock, root, writer, pairs, &marking)?;
    written.extend(merged);
    notes.extend(merge_notes);
    let live: BTreeSet<String> = branches.iter().cloned().collect();
    written.extend(overlap::journal(
        lock,
        writer,
        &changes,
        &live,
        seen,
        |a, b| holder(a) == holder(b),
    )?);
    Ok((written, notes))
}

/// What marks a conflicting path mechanical: the base, when it exists
/// (a pair with it is a branch and the base; each run's range starts at
/// its fork with it), and the project's `resources` command's line; and
/// what names another clone's run's pull request in its `conflict`.
#[derive(Debug, Clone, Copy)]
struct Marking<'a> {
    base: Option<&'a str>,
    resources: Option<&'a str>,
    /// Each other clone's run (`origin/<branch>`) with an open pull
    /// request, and its URL.
    prs: &'a BTreeMap<String, String>,
}

/// Merges each of `pairs`, and journals what changed: a conflict that
/// starts, moves to other paths or changes its marks, or a pair that
/// merges cleanly again. A pair git can't merge (a branch deleted since
/// the runs were read, a ref git can't read) is a note, its state kept.
/// Only the store's errors end it.
fn merge(
    lock: &Locked<'_>,
    root: &Path,
    writer: &Writer,
    pairs: Vec<(String, String)>,
    marking: &Marking<'_>,
) -> Result<(Vec<Event>, Vec<String>), String> {
    let mut last = last_states(&lock.events()?);
    let (mut written, mut notes) = (Vec::new(), Vec::new());
    for (a, b) in pairs {
        let state = |notes: &mut Vec<String>| -> Result<Option<State>, String> {
            let Some(merged) = conflicts(root, &a, &b)? else {
                return Ok(None);
            };
            // The runs whose commits a landing replays: the branch alone
            // against the base, or both.
            let runs: Vec<&str> = if marking.base == Some(b.as_str()) {
                vec![a.as_str()]
            } else {
                vec![a.as_str(), b.as_str()]
            };
            let mechanical = marks(root, &merged, &runs, marking, notes)?;
            Ok(Some(State {
                paths: merged.paths,
                mechanical,
            }))
        };
        let now = match state(&mut notes) {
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
            (Some(now), was) if was.as_ref() != Some(&now) => Kind::Conflict {
                pr: marking.prs.get(&b).cloned(),
                a,
                b,
                paths: now.paths,
                mechanical: now.mechanical,
            },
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

/// What the journal says of a conflicting pair: its paths, and which of
/// them are mechanical. A change of either is a new `conflict` event.
#[derive(Debug, Clone, PartialEq, Eq)]
struct State {
    paths: Vec<String>,
    mechanical: Vec<String>,
}

/// What the journal last said of each pair: its state, or `None` once
/// cleared.
fn last_states(events: &[Event]) -> BTreeMap<(String, String), Option<State>> {
    let mut last = BTreeMap::new();
    for e in events {
        match &e.kind {
            Kind::Conflict {
                a,
                b,
                paths,
                mechanical,
                ..
            } => {
                last.insert(
                    (a.clone(), b.clone()),
                    Some(State {
                        paths: paths.clone(),
                        mechanical: mechanical.clone(),
                    }),
                );
            }
            Kind::Cleared { a, b, .. } => {
                last.insert((a.clone(), b.clone()), None);
            }
            _ => {}
        }
    }
    last
}

/// A merge that conflicts: its paths, in git's order, and those of them
/// both sides have (a stage 2 and a stage 3 entry), so neither deleted.
#[derive(Debug, Default, PartialEq, Eq)]
struct Merged {
    paths: Vec<String>,
    both: BTreeSet<String>,
}

/// The commit `s` names: the branch `refs/heads/<s>` when there is one,
/// else `s` as given (the base). One git can't read is an error naming it.
fn commit_of(root: &Path, s: &str) -> Result<String, String> {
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
}

/// How `a` and `b` merge: `None` when cleanly, else its conflicting paths
/// and their stages.
///
/// Each side is resolved to a commit first: `git merge-tree` exits 1, its
/// "they conflict", for a side it can't read too, so a deleted branch
/// would read as a conflict on no path (ticket 0017). An exit of 1 whose
/// output doesn't start with a tree is an error for the same reason.
fn conflicts(root: &Path, a: &str, b: &str) -> Result<Option<Merged>, String> {
    let (a, b) = (commit_of(root, a)?, commit_of(root, b)?);
    let args = ["merge-tree", "--write-tree", "-z", "--no-messages", &a, &b];
    let out = git::run(root, &args)?;
    let tree = out
        .stdout
        .split(|&c| c == 0)
        .next()
        .is_some_and(|t| !t.is_empty() && t.iter().all(u8::is_ascii_hexdigit));
    match out.status.code() {
        Some(0) => Ok(None),
        Some(1) if tree => Ok(Some(stages(&out.stdout))),
        _ => Err(format!(
            "`git {}` failed: {}",
            args.join(" "),
            git::reason(&out)
        )),
    }
}

/// `merge-tree --write-tree -z`'s output read: the tree, then each stage
/// of each conflicting path (`<mode> <oid> <stage>\t<path>`), up to an
/// empty entry.
fn stages(stdout: &[u8]) -> Merged {
    let mut merged = Merged::default();
    let mut seen: BTreeMap<String, (bool, bool)> = BTreeMap::new();
    let text = String::from_utf8_lossy(stdout);
    for entry in text.split('\0').skip(1).take_while(|e| !e.is_empty()) {
        let Some((info, path)) = entry.split_once('\t') else {
            continue;
        };
        let stage = info.rsplit(' ').next().unwrap_or_default();
        let has = seen.entry(path.to_owned()).or_insert_with(|| {
            merged.paths.push(path.to_owned());
            (false, false)
        });
        match stage {
            "2" => has.0 = true,
            "3" => has.1 = true,
            _ => {}
        }
    }
    merged.both = seen
        .into_iter()
        .filter(|(_, (ours, theirs))| *ours && *theirs)
        .map(|(p, _)| p)
        .collect();
    merged
}

/// Which of `merged`'s paths are mechanical, read from the repository:
/// the project's `resources` command is asked about the paths both sides
/// have, and the paths a commit of a run's range deletes are read with
/// `git log` (each of `runs`, from its fork with `base`, or with the
/// other side when there is no base). A `resources` command that fails
/// is a note, and no path is mechanical: a conflict is never hidden.
fn marks(
    root: &Path,
    merged: &Merged,
    runs: &[&str],
    marking: &Marking<'_>,
    notes: &mut Vec<String>,
) -> Result<Vec<String>, String> {
    let Some(line) = marking.resources else {
        return Ok(Vec::new());
    };
    let asked: Vec<String> = merged
        .paths
        .iter()
        .filter(|p| merged.both.contains(*p))
        .cloned()
        .collect();
    if asked.is_empty() {
        return Ok(Vec::new());
    }
    let command = ProjectCommand::new("commands.resources", line, &[]);
    let input = asked.join("\n") + "\n";
    let listed = match command.json_with(root, Some(&input)) {
        Ok(listed) => listed,
        Err(e) => {
            notes.push(format!("{e}: no conflicting path is marked mechanical"));
            return Ok(Vec::new());
        }
    };
    let mut deleted = BTreeSet::new();
    for run in runs {
        let tip = commit_of(root, run)?;
        let other = match marking.base {
            Some(base) => commit_of(root, base)?,
            None => runs
                .iter()
                .find(|r| *r != run)
                .map(|r| commit_of(root, r))
                .transpose()?
                .unwrap_or_else(|| tip.clone()),
        };
        deleted.extend(deleted_in_range(root, &other, &tip)?);
    }
    match mechanical(merged, listed, &deleted) {
        Ok(marked) => Ok(marked),
        Err(e) => {
            notes.push(format!(
                "{} printed {e}: no conflicting path is marked mechanical",
                command.name()
            ));
            Ok(Vec::new())
        }
    }
}

/// The paths a commit from the fork of `tip` with `other` to `tip`
/// deletes: a landing's rebase replays that commit and stops on the
/// deletion, though a later commit adds the path back.
fn deleted_in_range(root: &Path, other: &str, tip: &str) -> Result<Vec<String>, String> {
    let args = ["merge-base", other, tip];
    let out = git::run(root, &args)?;
    let range = match out.status.code() {
        Some(0) => format!("{}..{tip}", String::from_utf8_lossy(&out.stdout).trim()),
        // No common commit: the whole of `tip` is replayed.
        Some(1) => tip.to_owned(),
        _ => {
            return Err(format!(
                "`git {}` failed: {}",
                args.join(" "),
                git::reason(&out)
            ));
        }
    };
    let log = [
        "log",
        "-z",
        "--no-renames",
        "--diff-filter=D",
        "--name-only",
        "--format=",
        &range,
    ];
    let out = git::run(root, &log)?;
    if !out.status.success() {
        return Err(format!(
            "`git {}` failed: {}",
            log.join(" "),
            git::reason(&out)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .map(|p| p.trim_start_matches('\n'))
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect())
}

/// Of `merged`'s paths, the mechanical ones, in its order: in a resource
/// the `resources` answer `listed` marks `regenerated` (`land` rewrites
/// it, its `land.mechanical` taking `main`'s side), with a stage on both
/// sides (a path either side deleted is no regenerated file's conflict:
/// `regenerate` need not write it back), and in no commit's deletions of
/// a run's range (`deleted`), on which the rebase would stop. A resource
/// that isn't `regenerated`, an `Append` one among them, makes no path
/// mechanical: two appends at a file's end conflict in content, and no
/// step of `land` resolves them.
fn mechanical(
    merged: &Merged,
    listed: serde_json::Value,
    deleted: &BTreeSet<String>,
) -> Result<Vec<String>, String> {
    let candidates: Vec<String> = merged
        .paths
        .iter()
        .filter(|p| merged.both.contains(*p) && !deleted.contains(*p))
        .cloned()
        .collect();
    crate::claim::regenerated(&candidates, listed)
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
        assert!(ACTS_ON.contains(&"overlap") && !ACTS_ON.contains(&"overlap-cleared"));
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

    /// No base, no `resources` command, no pull request.
    fn unmarked() -> Marking<'static> {
        static NONE: BTreeMap<String, String> = BTreeMap::new();
        Marking {
            base: None,
            resources: None,
            prs: &NONE,
        }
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
            merge(&lock, &dir, &writer(), pairs, &unmarked()).unwrap_or_else(|e| panic!("{e}"));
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
            merge(&lock, &dir, &writer(), pairs, &unmarked()).unwrap_or_else(|e| panic!("{e}"));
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
            mechanical: vec![],
            pr: None,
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

    /// `merge-tree -z`'s output: the tree, then `(stage, path)` entries.
    fn tree_output(entries: &[(u8, &str)]) -> Vec<u8> {
        let mut out = b"e82821f8ea57d8b9079ebf847f1596e166f69795\0".to_vec();
        for (stage, path) in entries {
            out.extend(
                format!("100644 587be6b4c3f93f93c489c0111bba5596147a26cb {stage}\t{path}\0")
                    .as_bytes(),
            );
        }
        out.push(0);
        out
    }

    fn strings(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| (*s).to_owned()).collect()
    }

    /// A fixture `resources` answer: `lock.txt` regenerated, `log.txt`
    /// an `Append` resource not marked, `rules.txt` exclusive.
    fn listed() -> serde_json::Value {
        serde_json::json!({"resources": [
            {"id": "lock", "regenerated": true, "paths": ["lock.txt", "gone.txt", "readded.txt"]},
            {"id": "log", "paths": ["log.txt"]},
            {"id": "rules", "exclusive": true, "paths": ["rules.txt"]},
        ]})
    }

    #[test]
    fn a_regenerated_path_both_sides_have_and_no_commit_deleted_is_mechanical() {
        let merged = stages(&tree_output(&[
            (1, "lock.txt"),
            (2, "lock.txt"),
            (3, "lock.txt"),
            // Both appended at the end of the log: a content conflict.
            (1, "log.txt"),
            (2, "log.txt"),
            (3, "log.txt"),
            (1, "rules.txt"),
            (2, "rules.txt"),
            (3, "rules.txt"),
            // Modify/delete: stages 1 and 2 only.
            (1, "gone.txt"),
            (2, "gone.txt"),
            // All three stages, but a commit of a run's range deleted it.
            (1, "readded.txt"),
            (2, "readded.txt"),
            (3, "readded.txt"),
        ]));
        assert_eq!(
            merged.paths,
            strings(&[
                "lock.txt",
                "log.txt",
                "rules.txt",
                "gone.txt",
                "readded.txt"
            ])
        );
        assert!(!merged.both.contains("gone.txt"));
        let deleted: BTreeSet<String> = ["readded.txt".to_owned()].into();
        assert_eq!(
            mechanical(&merged, listed(), &deleted),
            Ok(strings(&["lock.txt"]))
        );
        // Without `regenerated` anywhere, an older answer: none is.
        let older = serde_json::json!({"resources": [{"id": "lock", "paths": ["lock.txt"]}]});
        assert_eq!(mechanical(&merged, older, &BTreeSet::new()), Ok(Vec::new()));
        assert!(mechanical(&merged, serde_json::json!("x"), &BTreeSet::new()).is_err());
    }

    #[test]
    fn a_change_of_mark_alone_is_a_new_state() {
        let conflict = |n, mechanical: &[&str]| {
            event(
                n,
                Kind::Conflict {
                    a: "a".to_owned(),
                    b: "b".to_owned(),
                    paths: strings(&["lock.txt"]),
                    mechanical: strings(mechanical),
                    pr: None,
                },
            )
        };
        let was = last_states(&[conflict(1, &["lock.txt"])]);
        let now = State {
            paths: strings(&["lock.txt"]),
            mechanical: Vec::new(),
        };
        let key = ("a".to_owned(), "b".to_owned());
        assert_ne!(was[&key].as_ref(), Some(&now));
        let was = last_states(&[conflict(1, &["lock.txt"]), conflict(2, &[])]);
        assert_eq!(was[&key].as_ref(), Some(&now));
    }
}
