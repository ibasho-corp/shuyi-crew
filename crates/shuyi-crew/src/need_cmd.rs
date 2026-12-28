//! Where the memory a worker needs is learned and read back (ticket 0189):
//! `land` and `checks` sample what a run's checks hold
//! ([`Watched`]), a pass of the watcher what each run holds ([`observe`]),
//! and the cap asks for the need in use ([`here`]).

use std::fs;
use std::path::{Path, PathBuf};

use shuyi_crew::git;
use shuyi_crew::machine::Machine;
use shuyi_crew::need::{self, Need, Sampler};
use shuyi_crew::process::key;

use crate::config::Config;
use crate::plan::{self, AtWork};
use crate::store::{self, Event, Kind, Store, open_starts};

/// Whether `root` is a whole worktree, and not a folder of one: a project
/// in a folder of another's worktree neither teaches its need nor reads it.
fn is_worktree(root: &Path) -> bool {
    root.join(".git").exists()
}

/// The need in use in `root`, of the project of `config` when it has a
/// file. A clone with no store has learned nothing, and none is made; nor
/// has a project in a folder of a worktree, whose checks teach nothing.
pub fn here(root: &Path, config: Option<&Config>) -> Need {
    let dir = is_worktree(root)
        .then(|| git::common_dir(root).ok().map(|d| d.join(store::DIR)))
        .flatten();
    Need::of(
        config.and_then(Config::session_need),
        config.is_some_and(Config::sets_memory),
        &need::peaks(dir.as_deref()),
    )
}

/// How the run of `start` is named among the peaks: its event's id, and
/// when, as a clone that lost its journal counts from `E1` again.
fn name(start: &Event) -> String {
    format!("{}@{}", start.id, start.at)
}

/// The run of `start`, named, when its worktree is `here`; a sub-agent's is
/// its parent's work, and no run of its own.
fn run_in(start: &Event, here: impl Fn(&Path) -> bool) -> Option<String> {
    match &start.kind {
        Kind::Start {
            parent: None,
            worktree,
            ..
        } if here(Path::new(worktree)) => Some(name(start)),
        _ => None,
    }
}

/// The checks of a run, sampled while they run.
pub struct Watched {
    /// The store's folder.
    dir: PathBuf,
    run: String,
    sampler: Sampler,
}

impl Watched {
    /// Begins to sample the checks of the run on `branch`, in its worktree
    /// `root`. With no open start it is `item`'s; with neither, no run's,
    /// and nothing is sampled, nor for a project in a folder of the run's
    /// worktree, whose checks aren't the run's.
    pub fn start(root: &Path, store: &Store, branch: &str, item: Option<&str>) -> Option<Self> {
        if !is_worktree(root) {
            return None;
        }
        let events = store.events().ok()?;
        let whole = |path: &Path| fs::canonicalize(path).unwrap_or_else(|_| path.to_owned());
        let tree = whole(root);
        let own = key(&tree);
        let start = open_starts(&events)
            .into_iter()
            .find(|s| s.branch.as_deref() == Some(branch));
        let run = match start {
            Some(start) => run_in(start, |worktree| key(&whole(worktree)) == own)?,
            None => format!("item {}", item?),
        };
        let mut trees = vec![tree];
        // By `root` as it is given: its git folder is known, and no git
        // process is started for it.
        trees.extend(
            plan::listed_worktrees(root)
                .into_iter()
                .filter(|t| key(&whole(t)) != own),
        );
        Some(Self {
            dir: store.dir().to_owned(),
            run,
            sampler: Sampler::start(trees),
        })
    }

    /// The checks all ran and passed: the run counts, at its peak. One
    /// dropped without it counts for nothing.
    pub fn passed(self) {
        let _ = need::keep(&self.dir, &[(self.run, self.sampler.peak())], true);
    }
}

/// Keeps what each run of `root`'s clone that takes a slot holds now, read
/// on `machine`: too rare to say what a run needs, it only raises the peak
/// its checks leave.
pub fn observe(machine: &impl Machine, root: &Path, store: &Store) {
    let Ok(events) = store.events() else {
        return;
    };
    let held: Vec<(String, u64)> = AtWork::of(root, &events, &[])
        .memory(machine)
        .into_iter()
        .filter_map(|(start, mib)| {
            let start = events.iter().find(|e| e.id == start)?;
            Some((name(start), mib))
        })
        .collect();
    if !held.is_empty() {
        let _ = need::keep(store.dir(), &held, false);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_run_of_its_own_in_its_own_worktree_is_learned_from() {
        let start = |parent: Option<&str>| -> Event {
            let mut event = json!({"v": 1, "id": "E7", "at": 9, "branch": "b",
                                   "kind": "start", "item": "0001", "worktree": "/w/b"});
            if let Some(parent) = parent {
                event["parent"] = json!(parent);
            }
            serde_json::from_value(event).unwrap_or_else(|e| panic!("{e}"))
        };
        let here = |worktree: &Path| worktree == Path::new("/w/b");
        assert_eq!(run_in(&start(None), here).as_deref(), Some("E7@9"));
        assert_eq!(run_in(&start(None), |_| false), None);
        assert_eq!(run_in(&start(Some("E1")), here), None);
    }

    /// Landed with no start of its own, too.
    #[test]
    fn a_project_in_a_folder_of_a_worktree_teaches_nothing() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-inside-{}", std::process::id()));
        let inside = dir.join("inside");
        for folder in [dir.join(".git"), inside.clone()] {
            fs::create_dir_all(folder).unwrap_or_else(|e| panic!("{e}"));
        }
        let store = Store::at(dir.join("store")).unwrap_or_else(|e| panic!("{e}"));
        let watched = |root: &Path| Watched::start(root, &store, "b", Some("0001"));
        assert!(watched(&dir).is_some());
        assert!(watched(&inside).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
