//! `shuyi-crew watch`: merges every pair of live branches, and each with
//! the base, in memory (`git merge-tree --write-tree`), and journals a
//! conflict when a pair starts to conflict, or conflicts on other paths,
//! and `cleared` when it merges cleanly again. What the journal last said
//! of a pair (its paths, and which are mechanical, ticket 0019) is its
//! state, so a pair that keeps conflicting is one event, across passes
//! and across watchers.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::claim::{runs, sweep};
use crate::git;
use crate::run::ProjectCommand;
use crate::store::{Event, Kind, Locked, Writer, parent_holder};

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

/// One pass: lets go of runs that are gone, then merges each pair of the
/// live branches, and each with `base` when it exists. A conflicting path
/// is marked mechanical when [`mechanical`] says so, the project's
/// `resources` command (`resources`, its line) read for it. Returns the
/// events it wrote and its notes.
pub fn pass(
    lock: &Locked<'_>,
    root: &Path,
    writer: &Writer,
    base: &str,
    resources: Option<&str>,
) -> Result<(Vec<Event>, Vec<String>), String> {
    let mut notes = sweep(lock, root, writer)?;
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
                .map(|b| (a.clone(), b.clone(), false)),
        );
    }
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
    if has_base {
        pairs.extend(branches.iter().map(|a| (a.clone(), base.to_owned(), true)));
    } else {
        notes.push(format!(
            "no `{base}` here: the branches are merged with each other only"
        ));
    }

    let mut last = last_states(&lock.events()?);
    let mut written = Vec::new();
    for (a, b, with_base) in pairs {
        let now = match merge(root, &a, &b)? {
            Some(merged) => {
                // The runs whose commits a landing replays: both, or the
                // branch alone against the base.
                let runs: &[&str] = if with_base { &[&a] } else { &[&a, &b] };
                let fork_with = has_base.then_some(base);
                let marked = marks(root, &merged, runs, fork_with, resources, &mut notes)?;
                Some(State {
                    paths: merged.paths,
                    mechanical: marked,
                })
            }
            None => None,
        };
        let was = last.remove(&(a.clone(), b.clone())).flatten();
        let kind = match (now, was) {
            (Some(now), was) if was.as_ref() != Some(&now) => Kind::Conflict {
                a,
                b,
                paths: now.paths,
                mechanical: now.mechanical,
            },
            (None, Some(_)) => Kind::Cleared { a, b },
            _ => continue,
        };
        written.push(lock.append(kind, writer)?);
    }
    Ok((written, notes))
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
            } => {
                last.insert(
                    (a.clone(), b.clone()),
                    Some(State {
                        paths: paths.clone(),
                        mechanical: mechanical.clone(),
                    }),
                );
            }
            Kind::Cleared { a, b } => {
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

/// `refs/heads/<s>` when `s` is a branch, else `s` as given (the base).
fn side(root: &Path, s: &str) -> Result<String, String> {
    Ok(if git::has_branch(root, s)? {
        format!("refs/heads/{s}")
    } else {
        s.to_owned()
    })
}

/// How `a` and `b` merge: `None` when cleanly. A branch is
/// `refs/heads/<name>`; the base is as given.
fn merge(root: &Path, a: &str, b: &str) -> Result<Option<Merged>, String> {
    let (a, b) = (side(root, a)?, side(root, b)?);
    let args = ["merge-tree", "--write-tree", "-z", "--no-messages", &a, &b];
    let out = git::run(root, &args)?;
    match out.status.code() {
        Some(0) => Ok(None),
        Some(1) => Ok(Some(stages(&out.stdout))),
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
    base: Option<&str>,
    resources: Option<&str>,
    notes: &mut Vec<String>,
) -> Result<Vec<String>, String> {
    let Some(line) = resources else {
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
        let tip = side(root, run)?;
        let other = match base {
            Some(base) => side(root, base)?,
            None => runs
                .iter()
                .find(|r| *r != run)
                .map(|r| side(root, r))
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
