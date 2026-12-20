//! Overlaps before a commit (ticket 0126): each watcher pass reads, for
//! each live run with a worktree in this clone, the paths it changes
//! (committed since its fork with the base, staged, unstaged and
//! untracked), maps them to resources as a claim does, and journals an
//! `overlap` when two runs change one resource, and `overlap-cleared`
//! once they no longer do. What the journal last said of a pair is its
//! state, as for `conflict`. Nothing is claimed: an edit never claims
//! (3731), so this only tells.
//!
//! The worktrees are read before the store's lock is taken; only the
//! journaling holds it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::claim;
use crate::git;
use crate::run::ProjectCommand;
use crate::store::{Event, Kind, Locked, Writer};

/// The worker's report, which its brief has it write uncommitted at its
/// worktree's root: every run writes one, so it is no overlap.
pub const WORK_REPORT: &str = "work-report.json";

/// One path a run changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Path1 {
    /// Changed by a commit since the run's fork with the base.
    committed: bool,
    /// Absent at the fork, present now.
    added: bool,
}

/// What a run changes, read from its worktree.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Changes {
    /// Each path it changes.
    paths: BTreeMap<String, Path1>,
    /// Each resource those paths write, with the run's paths in it.
    resources: BTreeMap<String, Vec<String>>,
    /// Of `resources`, those only `regenerated` (`land` rewrites them).
    regenerated: BTreeSet<String>,
}

/// Reads what each of `runs` (branch, worktree) changes, outside the
/// store's lock. A run whose worktree isn't here, or that git can't read,
/// is a note and left out: its pairs keep their state.
pub fn read_all(
    root: &Path,
    runs: &BTreeMap<String, String>,
    base: Option<&str>,
    resources: Option<&str>,
    notes: &mut Vec<String>,
) -> BTreeMap<String, Changes> {
    let mut read = BTreeMap::new();
    for (branch, worktree) in runs {
        match changes(root, branch, Path::new(worktree), base, resources, notes) {
            Ok(Some(c)) => {
                read.insert(branch.clone(), c);
            }
            Ok(None) => {}
            Err(e) => notes.push(format!(
                "warning: `{branch}`'s uncommitted changes aren't read this pass, its \
                 overlaps are kept: {e}"
            )),
        }
    }
    read
}

/// What the run on `branch` changes in `worktree`: `None` when the
/// worktree isn't a folder here (another clone's, or one being removed).
fn changes(
    root: &Path,
    branch: &str,
    worktree: &Path,
    base: Option<&str>,
    resources: Option<&str>,
    notes: &mut Vec<String>,
) -> Result<Option<Changes>, String> {
    if !worktree.is_dir() {
        return Ok(None);
    }
    match git::current_branch(worktree)? {
        Some(b) if b == branch => {}
        other => {
            return Err(format!(
                "its worktree `{}` is on {}, not on it",
                worktree.display(),
                other.map_or_else(|| "a detached HEAD".to_owned(), |b| format!("`{b}`"))
            ));
        }
    }
    let paths = changed(worktree, base)?;
    let mut c = Changes {
        paths,
        ..Changes::default()
    };
    let list: Vec<String> = c.paths.keys().cloned().collect();
    if list.is_empty() {
        return Ok(Some(c));
    }
    let listed = resources.and_then(|line| {
        let command = ProjectCommand::new("commands.resources", line, &[]);
        let input = list.join("\n") + "\n";
        command
            .json_with(root, Some(&input))
            .map_err(|e| notes.push(format!("{e}: `{branch}`'s files are their own resources")))
            .ok()
    });
    let (resources, regenerated) = resources_of(&list, listed).unwrap_or_else(|e| {
        notes.push(format!(
            "commands.resources printed {e}: `{branch}`'s files are their own resources"
        ));
        resources_of(&list, None).unwrap_or_default()
    });
    c.resources = resources;
    c.regenerated = regenerated;
    Ok(Some(c))
}

/// The resources writing `paths` needs, each with the paths of `paths` in
/// it, and those only `regenerated`. A listed resource counts only when
/// one of its `paths` is one of `paths`: a `resources` command that lists
/// a resource whatever it is given names none of them. Each path is its
/// own resource `path:<path>`, `regenerated` when a `regenerated`
/// resource holds it.
type Mapped = (BTreeMap<String, Vec<String>>, BTreeSet<String>);

fn resources_of(paths: &[String], listed: Option<serde_json::Value>) -> Result<Mapped, String> {
    let marked: BTreeSet<String> = listed
        .as_ref()
        .and_then(|l| l["resources"].as_array())
        .into_iter()
        .flatten()
        .filter(|r| r["regenerated"] == true)
        .filter_map(|r| r["id"].as_str().map(str::to_owned))
        .collect();
    let regenerated_paths: BTreeSet<String> = match &listed {
        Some(l) => claim::regenerated(paths, l.clone())?.into_iter().collect(),
        None => BTreeSet::new(),
    };
    let ours: BTreeSet<&str> = paths.iter().map(String::as_str).collect();
    let mut resources = BTreeMap::new();
    let mut regenerated = BTreeSet::new();
    for w in claim::wanted(paths, listed)? {
        let mine: Vec<String> = w
            .paths
            .iter()
            .filter(|p| ours.contains(p.as_str()))
            .cloned()
            .collect();
        if mine.is_empty() {
            continue;
        }
        let only_regenerated = if w.resource.starts_with("path:") {
            mine.iter().all(|p| regenerated_paths.contains(p))
        } else {
            marked.contains(&w.resource)
        };
        if only_regenerated {
            regenerated.insert(w.resource.clone());
        }
        resources
            .entry(w.resource)
            .or_insert_with(Vec::new)
            .extend(mine);
    }
    Ok((resources, regenerated))
}

/// The paths changed in `worktree`: by a commit since its fork with
/// `base` (none without a base, or with no common commit), and staged,
/// unstaged or untracked, not ignored. A nested repository (an untracked
/// folder git doesn't enter) and the worker's report are left out.
fn changed(worktree: &Path, base: Option<&str>) -> Result<BTreeMap<String, Path1>, String> {
    let fork = match base {
        Some(base) => {
            let out = git::run(worktree, &["merge-base", base, "HEAD"])?;
            out.status
                .success()
                .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
        }
        None => None,
    };
    // Committed: each path with its status letter against the fork.
    let mut committed: BTreeMap<String, char> = BTreeMap::new();
    if let Some(fork) = &fork {
        let args = [
            "diff",
            "--name-status",
            "--no-renames",
            "-z",
            fork.as_str(),
            "HEAD",
        ];
        let out = raw(worktree, &args)?;
        let mut fields = out.split('\0').filter(|f| !f.is_empty());
        while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
            let letter = status.chars().next().unwrap_or('M');
            committed.insert(path.to_owned(), letter);
        }
    }
    // Uncommitted: `XY path`, X the index's, Y the worktree's.
    let args = [
        "status",
        "--porcelain=v1",
        "-z",
        "--no-renames",
        "--untracked-files=all",
    ];
    let out = raw(worktree, &args)?;
    let mut status: BTreeMap<String, (char, char)> = BTreeMap::new();
    for entry in out.split('\0').filter(|e| e.len() > 3) {
        let mut chars = entry.chars();
        let (x, y) = (chars.next().unwrap_or(' '), chars.next().unwrap_or(' '));
        status.insert(entry[3..].to_owned(), (x, y));
    }
    let mut paths = BTreeMap::new();
    for path in committed.keys().chain(status.keys()) {
        if path.ends_with('/') || path == WORK_REPORT || paths.contains_key(path) {
            continue;
        }
        let commit = committed.get(path).copied();
        let now = status.get(path).copied();
        let deleted_now = match now {
            Some((x, y)) => x == 'D' || y == 'D',
            None => commit == Some('D'),
        };
        let absent_at_fork = match commit {
            Some(letter) => letter == 'A',
            None => matches!(now, Some(('?' | 'A', _))),
        };
        paths.insert(
            path.clone(),
            Path1 {
                committed: commit.is_some(),
                added: absent_at_fork && !deleted_now,
            },
        );
    }
    Ok(paths)
}

/// `git args`'s standard output in `dir`, untrimmed (its `-z` fields
/// keep their spaces); an exit other than 0 is an error.
fn raw(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = git::run(dir, args)?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    } else {
        Err(format!(
            "`git {}` failed: {}",
            args.join(" "),
            git::reason(&out)
        ))
    }
}

/// What the journal says of an overlapping pair. A change of any part is
/// a new `overlap` event.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct State {
    resources: Vec<String>,
    uncommitted: Vec<String>,
    add_add: Vec<String>,
    mechanical: Vec<String>,
}

/// What two runs share: each resource both change; of those, the ones
/// one side changes only uncommitted (no commit of its range touches its
/// paths in it), the ones holding a path both added, and the ones only
/// `regenerated` on both sides. `None` when they share none.
fn shared(a: &Changes, b: &Changes) -> Option<State> {
    let mut state = State::default();
    for (resource, a_paths) in &a.resources {
        let Some(b_paths) = b.resources.get(resource) else {
            continue;
        };
        state.resources.push(resource.clone());
        let uncommitted = |c: &Changes, ps: &[String]| {
            ps.iter()
                .all(|p| c.paths.get(p).is_some_and(|p| !p.committed))
        };
        if uncommitted(a, a_paths) || uncommitted(b, b_paths) {
            state.uncommitted.push(resource.clone());
        }
        let added = |c: &Changes, p: &str| c.paths.get(p).is_some_and(|p| p.added);
        if a_paths
            .iter()
            .any(|p| b_paths.contains(p) && added(a, p) && added(b, p))
        {
            state.add_add.push(resource.clone());
        }
        if a.regenerated.contains(resource) && b.regenerated.contains(resource) {
            state.mechanical.push(resource.clone());
        }
    }
    (!state.resources.is_empty()).then_some(state)
}

/// What the journal last said of each pair: its state, or `None` once
/// cleared.
fn last_states(events: &[Event]) -> BTreeMap<(String, String), Option<State>> {
    let mut last = BTreeMap::new();
    for e in events {
        match &e.kind {
            Kind::Overlap {
                a,
                b,
                resources,
                uncommitted,
                add_add,
                mechanical,
            } => {
                last.insert(
                    (a.clone(), b.clone()),
                    Some(State {
                        resources: resources.clone(),
                        uncommitted: uncommitted.clone(),
                        add_add: add_add.clone(),
                        mechanical: mechanical.clone(),
                    }),
                );
            }
            Kind::OverlapCleared { a, b, .. } => {
                last.insert((a.clone(), b.clone()), None);
            }
            _ => {}
        }
    }
    last
}

/// Journals, under the store's lock, what changed of each pair of the
/// runs `read`: an `overlap` that starts or changes, and an
/// `overlap-cleared` once the pair shares nothing, or once a side is no
/// longer among `live` (the runs as the lock reads them now). A pair
/// `same` says is one run (a sub-agent's branch and its parent) is never
/// one. A pair with a side not read this pass keeps its state.
pub fn journal(
    lock: &Locked<'_>,
    writer: &Writer,
    read: &BTreeMap<String, Changes>,
    live: &BTreeSet<String>,
    same: impl Fn(&str, &str) -> bool,
) -> Result<Vec<Event>, String> {
    let mut last = last_states(&lock.events()?);
    let mut written = Vec::new();
    let runs: Vec<(&String, &Changes)> = read.iter().filter(|(b, _)| live.contains(*b)).collect();
    for (i, (a, ca)) in runs.iter().enumerate() {
        for (b, cb) in &runs[i + 1..] {
            if same(a, b) {
                continue;
            }
            let was = last.remove(&((*a).clone(), (*b).clone())).flatten();
            let kind = match (shared(ca, cb), was) {
                (Some(now), was) if was.as_ref() != Some(&now) => Kind::Overlap {
                    a: (*a).clone(),
                    b: (*b).clone(),
                    resources: now.resources,
                    uncommitted: now.uncommitted,
                    add_add: now.add_add,
                    mechanical: now.mechanical,
                },
                (None, Some(_)) => Kind::OverlapCleared {
                    a: (*a).clone(),
                    b: (*b).clone(),
                    why: None,
                },
                _ => continue,
            };
            written.push(lock.append(kind, writer)?);
        }
    }
    // The pairs left: one side not read this pass, or gone.
    for ((a, b), was) in last {
        if was.is_none() {
            continue;
        }
        let gone = [&a, &b].into_iter().find(|s| !live.contains(*s)).cloned();
        if let Some(side) = gone {
            let why = Some(format!("`{side}` is no longer a live run"));
            written.push(lock.append(Kind::OverlapCleared { a, b, why }, writer)?);
        }
    }
    Ok(written)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| (*s).to_owned()).collect()
    }

    fn changes(paths: &[(&str, bool, bool)], listed: Option<serde_json::Value>) -> Changes {
        let list = strings(&paths.iter().map(|p| p.0).collect::<Vec<_>>());
        let (resources, regenerated) =
            resources_of(&list, listed).unwrap_or_else(|e| panic!("{e}"));
        Changes {
            paths: paths
                .iter()
                .map(|(p, committed, added)| {
                    (
                        (*p).to_owned(),
                        Path1 {
                            committed: *committed,
                            added: *added,
                        },
                    )
                })
                .collect(),
            resources,
            regenerated,
        }
    }

    /// A `resources` answer that lists every resource whatever it is
    /// given, as the watch tests' fixture does.
    fn listing() -> serde_json::Value {
        serde_json::json!({"resources": [
            {"id": "lock", "regenerated": true, "paths": ["lock.txt"]},
            {"id": "rules", "exclusive": true, "paths": ["rules.txt"]},
        ]})
    }

    #[test]
    fn a_listed_resource_counts_only_for_a_path_of_the_run() {
        let a = changes(&[("x.txt", false, false)], Some(listing()));
        assert_eq!(a.resources.keys().collect::<Vec<_>>(), ["path:x.txt"]);
        let b = changes(&[("y.txt", false, false)], Some(listing()));
        assert_eq!(shared(&a, &b), None);
    }

    #[test]
    fn a_shared_file_is_marked_uncommitted_added_and_mechanical_as_it_is() {
        let a = changes(
            &[("lock.txt", true, false), ("new.txt", false, true)],
            Some(listing()),
        );
        let b = changes(
            &[("lock.txt", true, false), ("new.txt", false, true)],
            Some(listing()),
        );
        let state = shared(&a, &b).unwrap_or_else(|| panic!("no overlap"));
        assert_eq!(
            state.resources,
            strings(&["lock", "path:lock.txt", "path:new.txt"])
        );
        assert_eq!(state.uncommitted, strings(&["path:new.txt"]));
        assert_eq!(state.add_add, strings(&["path:new.txt"]));
        assert_eq!(state.mechanical, strings(&["lock", "path:lock.txt"]));
        // One side edits a file the other added: no add/add.
        let c = changes(&[("new.txt", true, false)], None);
        let state = shared(&a, &c).unwrap_or_else(|| panic!("no overlap"));
        assert_eq!(state.add_add, Vec::<String>::new());
        assert_eq!(state.uncommitted, strings(&["path:new.txt"]));
    }
}
