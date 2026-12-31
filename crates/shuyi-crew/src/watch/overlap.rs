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

use super::kept::{Kept, Range};
use crate::claim;
use crate::git;
use crate::report::WORK_REPORT;
use crate::run::ProjectCommand;
use crate::store::{Event, Kind, Locked, Writer, open_starts};

/// One path a run changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Path1 {
    /// Touched by a commit since the run's fork with the base, though a
    /// later change put it back.
    committed: bool,
    /// Absent at the fork, present now.
    added: bool,
    /// Present at the fork, absent now: no `regenerated` file's overlap,
    /// as `regenerate` need not write it back.
    deleted: bool,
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
/// is a note and left out: its pairs keep their state. `base` is the base's
/// commit: a run whose range since it `kept` knows costs one `git status`
/// (ticket 0264).
pub fn read_all(
    root: &Path,
    runs: &BTreeMap<String, String>,
    base: Option<&str>,
    resources: Option<&str>,
    kept: &mut Kept,
    notes: &mut Vec<String>,
) -> BTreeMap<String, Changes> {
    let mut read = BTreeMap::new();
    for (branch, worktree) in runs {
        match changes(root, branch, Path::new(worktree), base, resources, kept) {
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
    kept: &mut Kept,
) -> Result<Option<Changes>, String> {
    if !worktree.is_dir() {
        return Ok(None);
    }
    let status = Status::read(worktree)?;
    match &status.branch {
        Some(b) if b == branch => {}
        other => {
            return Err(format!(
                "its worktree `{}` is on {}, not on it",
                worktree.display(),
                other
                    .as_ref()
                    .map_or_else(|| "a detached HEAD".to_owned(), |b| format!("`{b}`"))
            ));
        }
    }
    let paths = changed(worktree, base, status, kept)?;
    let mut c = Changes {
        paths,
        ..Changes::default()
    };
    let list: Vec<String> = c.paths.keys().cloned().collect();
    if list.is_empty() {
        return Ok(Some(c));
    }
    // A `resources` command that fails is no mapping at all, never one of
    // the files alone: an overlap on a listed resource would read as gone.
    let listed = match resources {
        Some(line) => {
            let command = ProjectCommand::new("commands.resources", line, &[]);
            let input = list.join("\n") + "\n";
            Some(command.json_with(root, Some(&input))?)
        }
        None => None,
    };
    let (resources, regenerated) =
        resources_of(&list, listed).map_err(|e| format!("commands.resources printed {e}"))?;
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

/// A worktree's status, read by one git.
#[derive(Debug, Default, PartialEq, Eq)]
struct Status {
    /// Its `HEAD`'s commit; `None` before the first.
    head: Option<String>,
    /// The branch it is on; `None` for a detached `HEAD`.
    branch: Option<String>,
    /// Each path's `XY`, X the index's, Y the worktree's, a space for no
    /// change. A path can have two (`D ` and `??` for a tracked file
    /// deleted from the index and written again).
    paths: BTreeMap<String, Vec<(char, char)>>,
}

impl Status {
    fn read(worktree: &Path) -> Result<Self, String> {
        let args = [
            "status",
            "--porcelain=v2",
            "--branch",
            "--no-ahead-behind",
            "-z",
            "--no-renames",
            "--untracked-files=all",
        ];
        Self::parse(&raw(worktree, &args)?)
    }

    /// Porcelain v2's entries: `# <header> <value>`, `? <path>`, and `1` or
    /// `u`, then `XY`, more fields and the path.
    fn parse(out: &str) -> Result<Self, String> {
        let mut status = Self::default();
        for entry in out.split('\0').filter(|e| !e.is_empty()) {
            let unread = || format!("`git status` printed `{entry}`");
            let (kind, rest) = entry.split_once(' ').ok_or_else(unread)?;
            // How many fields come before the path.
            let fields = match kind {
                "#" => {
                    let value = |name| rest.strip_prefix(name).map(str::to_owned);
                    if let Some(oid) = value("branch.oid ") {
                        status.head = Some(oid).filter(|o| o != "(initial)");
                    } else if let Some(name) = value("branch.head ") {
                        status.branch = Some(name).filter(|n| n != "(detached)");
                    }
                    continue;
                }
                "?" => 0,
                "1" => 7,
                "u" => 9,
                _ => return Err(unread()),
            };
            let path = rest.splitn(fields + 1, ' ').nth(fields);
            let path = path.ok_or_else(unread)?;
            let xy = if fields == 0 {
                ('?', '?')
            } else {
                let mut xy = rest.chars().map(|c| if c == '.' { ' ' } else { c });
                (xy.next().unwrap_or(' '), xy.next().unwrap_or(' '))
            };
            status.paths.entry(path.to_owned()).or_default().push(xy);
        }
        Ok(status)
    }
}

/// The fork of the commit `head` with `base`: `None` when they share no
/// commit (git's documented exit 1); any other failure of git is an error,
/// so the run's pairs keep their state.
fn fork_of(worktree: &Path, base: &str, head: &str) -> Result<Option<String>, String> {
    let args = ["merge-base", base, head];
    let out = git::run(worktree, &args)?;
    match out.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())),
        Some(1) if out.stdout.is_empty() => Ok(None),
        _ => Err(format!(
            "`git {}` failed: {}",
            args.join(" "),
            git::reason(&out)
        )),
    }
}

/// What the commits from the fork of `head` with `base` to `head` change;
/// nothing when they share no commit.
fn range_of(worktree: &Path, base: &str, head: &str) -> Result<Range, String> {
    let Some(fork) = fork_of(worktree, base, head)? else {
        return Ok(Range::default());
    };
    let commits = format!("{fork}..{head}");
    let log = [
        "log",
        "-z",
        "--no-renames",
        "--name-only",
        "--format=",
        commits.as_str(),
    ];
    let touched = raw(worktree, &log)?
        .split('\0')
        .map(|p| p.trim_start_matches('\n'))
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect();
    let diff = [
        "diff",
        "--name-status",
        "--no-renames",
        "-z",
        fork.as_str(),
        head,
    ];
    let out = raw(worktree, &diff)?;
    let mut fields = out.split('\0').filter(|f| !f.is_empty());
    let mut net = BTreeMap::new();
    while let (Some(status), Some(path)) = (fields.next(), fields.next()) {
        net.insert(path.to_owned(), status.chars().next().unwrap_or('M'));
    }
    Ok(Range { touched, net })
}

/// The paths changed in `worktree`: by a commit since its fork with
/// `base` (none without a base, or with no common commit), and staged,
/// unstaged or untracked, not ignored (`status`). A nested repository (an
/// untracked folder git doesn't enter) and the worker's report are left
/// out, and so is, during a merge, each path staged as the merged branch
/// has it and not changed since ([`git::Merging`], ticket 0201).
fn changed(
    worktree: &Path,
    base: Option<&str>,
    status: Status,
    kept: &mut Kept,
) -> Result<BTreeMap<String, Path1>, String> {
    // Committed: each path a commit of the range touches, and each path's
    // net status letter against the fork.
    let Range { touched, net } = match (base, &status.head) {
        (Some(base), Some(head)) => kept.range(base, head, || range_of(worktree, base, head))?,
        _ => Range::default(),
    };
    let status = status.paths;
    let merging = git::Merging::of(worktree)?;
    // Staged, with nothing in the worktree on top of it, as the merged
    // branch has it.
    let brought = |path: &str, entries: &[(char, char)]| {
        !entries.is_empty()
            && entries.iter().all(|(x, y)| !" ?".contains(*x) && *y == ' ')
            && merging.as_ref().is_some_and(|m| m.brings(path))
    };
    let mut paths = BTreeMap::new();
    // The paths changed now: the net diff and the status. A commit the
    // range put back changes nothing; the history only says `committed`.
    for path in net.keys().chain(status.keys()) {
        if path.ends_with('/') || path == WORK_REPORT || paths.contains_key(path) {
            continue;
        }
        let letter = net.get(path).copied();
        let entries = status.get(path).map_or(&[][..], Vec::as_slice);
        if brought(path, entries) {
            continue;
        }
        let untracked = entries.contains(&('?', '?'));
        let present_now = if untracked {
            true
        } else if entries.is_empty() {
            letter != Some('D')
        } else {
            !entries.iter().any(|(x, y)| *x == 'D' || *y == 'D')
        };
        // Absent at the fork: the net diff says added; with no net change,
        // absent at `HEAD`, which the index says (an added or untracked
        // path the index doesn't hold deleted).
        let absent_at_fork = match letter {
            Some(l) => l == 'A',
            None if touched.contains(path) => false,
            None => {
                (untracked || entries.iter().any(|(x, _)| *x == 'A'))
                    && !entries.iter().any(|(x, _)| *x == 'D')
            }
        };
        paths.insert(
            path.clone(),
            Path1 {
                committed: touched.contains(path),
                added: absent_at_fork && present_now,
                deleted: !absent_at_fork && !present_now,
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
        let deleted = |c: &Changes, ps: &[String]| {
            ps.iter().any(|p| c.paths.get(p).is_some_and(|p| p.deleted))
        };
        if a.regenerated.contains(resource)
            && b.regenerated.contains(resource)
            && !deleted(a, a_paths)
            && !deleted(b, b_paths)
        {
            state.mechanical.push(resource.clone());
        }
    }
    (!state.resources.is_empty()).then_some(state)
}

/// An event's number: `E12` is 12; one that isn't, 0.
pub fn number(e: &Event) -> u64 {
    e.id.trim_start_matches('E').parse().unwrap_or(0)
}

/// What the journal last said of each pair, with that event's number: its
/// state, or `None` once cleared.
type Last = BTreeMap<(String, String), (u64, Option<State>)>;

fn last_states(events: &[Event]) -> Last {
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
                let state = State {
                    resources: resources.clone(),
                    uncommitted: uncommitted.clone(),
                    add_add: add_add.clone(),
                    mechanical: mechanical.clone(),
                };
                last.insert((a.clone(), b.clone()), (number(e), Some(state)));
            }
            Kind::OverlapCleared { a, b, .. } => {
                last.insert((a.clone(), b.clone()), (number(e), None));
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
///
/// `seen` is the journal's last event number when the worktrees were
/// read: a pair another pass journaled since is left to that pass, whose
/// reading is as new as this one's, so two passes at once never write two
/// states of one pair from readings out of order; the next pass reads
/// again. A state journaled before a side's open start (a run that
/// finished, and a new one on its branch) is no state of these runs: the
/// pair is journaled anew.
pub fn journal(
    lock: &Locked<'_>,
    writer: &Writer,
    read: &BTreeMap<String, Changes>,
    live: &BTreeSet<String>,
    seen: u64,
    same: impl Fn(&str, &str) -> bool,
) -> Result<Vec<Event>, String> {
    let events = lock.events()?;
    let mut last = last_states(&events);
    let mut started: BTreeMap<&str, u64> = BTreeMap::new();
    for s in open_starts(&events) {
        if let Some(branch) = s.branch.as_deref() {
            let n = started.entry(branch).or_default();
            *n = (*n).max(number(s));
        }
    }
    let since = |b: &str| started.get(b).copied().unwrap_or(0);
    let mut written = Vec::new();
    let runs: Vec<(&String, &Changes)> = read.iter().filter(|(b, _)| live.contains(*b)).collect();
    for (i, (a, ca)) in runs.iter().enumerate() {
        for (b, cb) in &runs[i + 1..] {
            if same(a, b) {
                continue;
            }
            let (at, was) = last
                .remove(&((*a).clone(), (*b).clone()))
                .unwrap_or((0, None));
            if at > seen {
                continue;
            }
            let theirs = at > since(a) && at > since(b);
            let kind = match (shared(ca, cb), was) {
                (Some(now), was) if !theirs || was.as_ref() != Some(&now) => Kind::Overlap {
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
    for ((a, b), (at, was)) in last {
        if was.is_none() || at > seen {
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
                            deleted: false,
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

    fn writer() -> Writer {
        Writer {
            branch: Some("main".to_owned()),
            head: None,
            unreadable: None,
        }
    }

    fn store(name: &str) -> (std::path::PathBuf, crate::store::Store) {
        let dir =
            std::env::temp_dir().join(format!("shuyi-crew-overlap-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        let store = crate::store::Store::at(dir.join("store")).unwrap_or_else(|e| panic!("{e}"));
        (dir, store)
    }

    // Two passes at once: a pair another pass journaled after this one
    // read the worktrees is left to it, never overwritten by an older
    // reading.
    #[test]
    fn a_pair_journaled_since_the_reading_is_left_alone() {
        let (dir, store) = store("seen");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let a = changes(&[("x.txt", false, false)], None);
        let read: BTreeMap<String, Changes> =
            [("a".to_owned(), a.clone()), ("b".to_owned(), a)].into();
        let live: BTreeSet<String> = ["a".to_owned(), "b".to_owned()].into();
        let other = Kind::Overlap {
            a: "a".to_owned(),
            b: "b".to_owned(),
            resources: strings(&["path:y.txt"]),
            uncommitted: vec![],
            add_add: vec![],
            mechanical: vec![],
        };
        lock.append(other, &writer())
            .unwrap_or_else(|e| panic!("{e}"));
        let none = journal(&lock, &writer(), &read, &live, 0, |_, _| false);
        assert_eq!(none.map(|w| w.len()), Ok(0));
        // Read after it: this reading is newer, and journaled.
        let one = journal(&lock, &writer(), &read, &live, 1, |_, _| false)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(one.len(), 1, "{one:?}");
        drop(lock);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Ticket 0264: one `git status` says the head, the branch and the paths.
    #[test]
    fn a_status_is_read_with_its_head_its_branch_and_paths_with_spaces() {
        let hash = "78981922613b2afb6025042ff6bd878ac1994e85";
        let out = format!(
            "# branch.oid {hash}\0# branch.head a b\0# branch.upstream origin/a\0\
             1 .M N... 100644 100644 100644 {hash} {hash} a file.txt\0\
             1 D. N... 100644 000000 000000 {hash} {hash} gone\0\
             u UU N... 100644 100644 100644 100644 {hash} {hash} {hash} both of us\0\
             ? gone\0? new  one\0"
        );
        let status = Status::parse(&out).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(status.head.as_deref(), Some(hash));
        assert_eq!(status.branch.as_deref(), Some("a b"));
        let paths = [
            ("a file.txt", vec![(' ', 'M')]),
            ("both of us", vec![('U', 'U')]),
            ("gone", vec![('D', ' '), ('?', '?')]),
            ("new  one", vec![('?', '?')]),
        ];
        assert_eq!(status.paths, paths.map(|(p, xy)| (p.to_owned(), xy)).into());
        let none = Status::parse("# branch.oid (initial)\0# branch.head (detached)\0");
        assert_eq!(none, Ok(Status::default()));
        assert!(Status::parse("2 R. what\0").is_err());
    }

    // A `resources` command that fails is no mapping: the run isn't read,
    // so its pairs keep their state, never cleared by its files alone.
    #[test]
    fn a_failing_resources_command_leaves_the_run_unread() {
        let (dir, _store) = store("resources");
        let git = |args: &[&str]| {
            let out = git::run(&dir, args).unwrap_or_else(|e| panic!("{e}"));
            assert!(out.status.success(), "git {args:?}: {out:?}");
        };
        git(&["init", "--quiet", "--initial-branch=a"]);
        git(&[
            "-c",
            "user.name=t",
            "-c",
            "user.email=t@example.invalid",
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "start",
        ]);
        std::fs::write(dir.join("x.txt"), "x\n").unwrap_or_else(|e| panic!("{e}"));
        let runs: BTreeMap<String, String> =
            [("a".to_owned(), dir.to_string_lossy().into_owned())].into();
        let mut notes = Vec::new();
        let read = read_all(
            &dir,
            &runs,
            None,
            Some("exit 1"),
            &mut Kept::default(),
            &mut notes,
        );
        assert!(read.is_empty(), "{read:?}");
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("overlaps are kept"), "{notes:?}");
        let read = read_all(&dir, &runs, None, None, &mut Kept::default(), &mut notes);
        assert!(read["a"].resources.contains_key("path:x.txt"), "{read:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // `merge-base`'s exit 1, no common commit, is no fork; any other
    // failure is an error, which leaves the run unread and its pairs as
    // they were (`read_all`).
    #[test]
    fn unrelated_histories_have_no_fork_and_a_git_failure_is_an_error() {
        let (dir, store) = store("fork");
        let git = |args: &[&str]| {
            let out = git::run(&dir, args).unwrap_or_else(|e| panic!("{e}"));
            assert!(out.status.success(), "git {args:?}: {out:?}");
        };
        let commit = |m: &str| {
            git(&[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.invalid",
                "commit",
                "--quiet",
                "--allow-empty",
                "-m",
                m,
            ]);
        };
        git(&["init", "--quiet", "--initial-branch=a"]);
        commit("a");
        git(&["switch", "--quiet", "--orphan", "other"]);
        commit("other");
        git(&["switch", "--quiet", "a"]);
        assert_eq!(fork_of(&dir, "other", "a"), Ok(None));
        assert!(fork_of(&dir, "a", "a").is_ok_and(|f| f.is_some()));
        let err = fork_of(&dir, "no-such-ref", "a").map_err(|e| e.contains("merge-base"));
        assert_eq!(err, Err(true));
        let runs: BTreeMap<String, String> =
            [("a".to_owned(), dir.to_string_lossy().into_owned())].into();
        let mut notes = Vec::new();
        assert!(
            read_all(
                &dir,
                &runs,
                Some("no-such-ref"),
                None,
                &mut Kept::default(),
                &mut notes
            )
            .is_empty()
        );
        assert!(notes[0].contains("overlaps are kept"), "{notes:?}");
        // And the journal keeps the pair's overlap: no `overlap-cleared`
        // for a run left unread, though it is live.
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let open = Kind::Overlap {
            a: "a".to_owned(),
            b: "b".to_owned(),
            resources: strings(&["path:x.txt"]),
            uncommitted: vec![],
            add_add: vec![],
            mechanical: vec![],
        };
        lock.append(open, &writer())
            .unwrap_or_else(|e| panic!("{e}"));
        let mut read = read_all(
            &dir,
            &runs,
            Some("no-such-ref"),
            None,
            &mut Kept::default(),
            &mut notes,
        );
        read.insert("b".to_owned(), changes(&[("x.txt", false, false)], None));
        let live: BTreeSet<String> = ["a".to_owned(), "b".to_owned()].into();
        let written = journal(&lock, &writer(), &read, &live, 1, |_, _| false);
        assert_eq!(written.map(|w| w.len()), Ok(0));
        drop(lock);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
