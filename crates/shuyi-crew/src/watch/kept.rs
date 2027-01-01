//! What a watcher's pass read of commits, kept in the store for the next
//! pass and the next watcher (ticket 0264): how each pair of commits
//! merges, and what a run's range holds. A commit never changes, so an
//! answer stands while the commits it names do; a branch that moves names
//! others. A pass keeps only what it used, so the file never grows past
//! one pass's answers.
//!
//! It is a cache: a file that can't be read, of another version, or
//! written under other merge settings or attributes counts as none, and one that
//! can't be written only costs the next pass its time.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use shuyi_crew::deadline;

use super::Merged;
use crate::git;
use crate::store::Store;

/// The file's version: another one's answers count as none.
const VERSION: u32 = 1;

/// The commits of a run since its fork with the base, as its overlaps read
/// them: nothing without a common commit.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Range {
    /// Each path a commit of the range touches.
    pub touched: BTreeSet<String>,
    /// Each path's net status letter against the fork.
    pub net: BTreeMap<String, char>,
}

/// The answers, each by its two commits, `<commit> <commit>`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Answers {
    v: u32,
    /// The hash of what said how git merges ([`Rules`]).
    rules: Option<String>,
    /// How a pair merges: `None` when cleanly.
    merges: BTreeMap<String, Option<Merged>>,
    /// The base and a run's head: what the run changed.
    ranges: BTreeMap<String, Range>,
    /// The other side and a run's head: the paths a commit of the run
    /// deletes.
    deleted: BTreeMap<String, Vec<String>>,
}

/// The last pass's answers, and those this pass used or made.
#[derive(Debug, Default)]
pub struct Kept {
    was: Answers,
    now: Answers,
    /// Whether a project's own merge driver may run in a merge.
    pub drivers: bool,
}

fn key(a: &str, b: &str) -> String {
    format!("{a} {b}")
}

/// The answer for `key`, moved on from `was` to `now`; `make`'s when there
/// is none. An error is never kept.
fn or_make<T: Clone>(
    was: &BTreeMap<String, T>,
    now: &mut BTreeMap<String, T>,
    key: String,
    make: impl FnOnce() -> Result<T, String>,
) -> Result<T, String> {
    if let Some(t) = now.get(&key) {
        return Ok(t.clone());
    }
    let t = match was.get(&key) {
        Some(t) => t.clone(),
        None => make()?,
    };
    now.insert(key, t.clone());
    Ok(t)
}

impl Kept {
    /// The answers `store` holds for a pass in `root`.
    pub fn read(store: &Store, root: &Path) -> Self {
        let Rules { hash, drivers } = rules(root);
        let was = store
            .merges()
            .and_then(|text| serde_json::from_str::<Answers>(&text).ok())
            .filter(|a| a.v == VERSION && a.rules.is_some() && a.rules == hash)
            .unwrap_or_default();
        let now = Answers {
            v: VERSION,
            rules: hash,
            ..Answers::default()
        };
        Self { was, now, drivers }
    }

    /// How `a` and `b` merge: `None` when cleanly, an error when that isn't
    /// known.
    pub fn merged(&mut self, a: &str, b: &str) -> Result<Option<Merged>, String> {
        let unknown = || Err("git didn't answer".to_owned());
        or_make(&self.was.merges, &mut self.now.merges, key(a, b), unknown)
    }

    /// Keeps how `a` and `b` merge.
    pub fn keep(&mut self, a: &str, b: &str, merged: Option<Merged>) {
        self.now.merges.insert(key(a, b), merged);
    }

    /// The range of `head` since its fork with `base`.
    pub fn range(
        &mut self,
        base: &str,
        head: &str,
        read: impl FnOnce() -> Result<Range, String>,
    ) -> Result<Range, String> {
        let key = key(base, head);
        or_make(&self.was.ranges, &mut self.now.ranges, key, read)
    }

    /// The paths a commit of `tip`'s range since its fork with `other`
    /// deletes.
    pub fn deleted(
        &mut self,
        other: &str,
        tip: &str,
        read: impl FnOnce() -> Result<Vec<String>, String>,
    ) -> Result<Vec<String>, String> {
        let key = key(other, tip);
        or_make(&self.was.deleted, &mut self.now.deleted, key, read)
    }

    /// Adds what the last pass's answers had and this one, cut short, didn't
    /// come to use (ticket 0291).
    fn with_the_rest(&mut self) {
        let Answers {
            merges,
            ranges,
            deleted,
            ..
        } = self.was.clone();
        for (key, merged) in merges {
            self.now.merges.entry(key).or_insert(merged);
        }
        for (key, range) in ranges {
            self.now.ranges.entry(key).or_insert(range);
        }
        for (key, paths) in deleted {
            self.now.deleted.entry(key).or_insert(paths);
        }
    }

    /// Writes this pass's answers to `store`, unless it holds them, and the
    /// last one's too where this one was cut short. Those made under rules
    /// git couldn't say are no use to another.
    pub fn save(&mut self, store: &Store) -> Result<(), String> {
        if deadline::is_cut() {
            self.with_the_rest();
        }
        if self.now == self.was || self.now.rules.is_none() {
            return Ok(());
        }
        let text = serde_json::to_string(&self.now).map_err(|e| e.to_string())?;
        store.keep_merges(&text)
    }
}

/// What outside the commits says how git merges them.
#[derive(Debug, Default, PartialEq, Eq)]
struct Rules {
    /// Git's settings and attribute files, as one hash; `None` when git
    /// can't say, so no answer is used again.
    hash: Option<String>,
    /// Whether a merge driver is configured, or may be.
    drivers: bool,
}

/// The [`Rules`] of a merge run in `root`: git's `merge.*` and `diff.*`
/// settings, the clone's `info/attributes`, and each `.gitattributes` in
/// the worktree, tracked or not, but an ignored one.
fn rules(root: &Path) -> Rules {
    use sha2::{Digest as _, Sha256};
    let settings = [
        "config",
        "-z",
        "--get-regexp",
        r"^((merge|diff)\.|core\.attributesfile$)",
    ];
    let settings = match git::run(root, &settings) {
        // Exit 1: none is set.
        Ok(out) if matches!(out.status.code(), Some(0 | 1)) => out.stdout,
        _ => {
            return Rules {
                hash: None,
                drivers: true,
            };
        }
    };
    let text = String::from_utf8_lossy(&settings);
    // `<name>\n<value>`, the name's last part in lower case.
    let mut names = text.split('\0').filter_map(|entry| entry.lines().next());
    let drivers = names.any(|name| name.starts_with("merge.") && name.ends_with(".driver"));

    let files = [
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
        "--",
        ":(glob)**/.gitattributes",
    ];
    let files = match git::run(root, &files) {
        Ok(out) if out.status.success() => out.stdout,
        _ => {
            return Rules {
                hash: None,
                drivers,
            };
        }
    };
    let files = String::from_utf8_lossy(&files);
    let mut files: BTreeSet<_> = files
        .split('\0')
        .filter(|f| !f.is_empty())
        .map(|f| root.join(f))
        .collect();
    files.extend(git::common_dir(root).map(|dir| dir.join("info/attributes")));
    let mut hash = Sha256::new();
    let mut add = |bytes: &[u8]| {
        hash.update((bytes.len() as u64).to_le_bytes());
        hash.update(bytes);
    };
    add(&settings);
    for file in files {
        add(file.to_string_lossy().as_bytes());
        add(&std::fs::read(&file).unwrap_or_default());
    }
    Rules {
        hash: Some(crate::charter::digest_hex(&hash.finalize())),
        drivers,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ticket 0291: a pass cut short costs the next one no answer, neither
    /// the last pass's nor its own.
    #[test]
    fn a_pass_cut_short_keeps_every_answer_there_was() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-cut-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::at(dir.clone()).unwrap_or_else(|e| panic!("{e}"));
        let with = |pair: &str| Answers {
            v: VERSION,
            rules: Some("r".to_owned()),
            merges: BTreeMap::from([(pair.to_owned(), None)]),
            ..Answers::default()
        };
        let save = |now: Answers| {
            let was = with("a b");
            let mut kept = Kept {
                was,
                now,
                drivers: false,
            };
            kept.save(&store).unwrap_or_else(|e| panic!("{e}"));
            let text = store.merges().unwrap_or_default();
            let kept: Answers = serde_json::from_str(&text).unwrap_or_default();
            kept.merges.into_keys().collect::<Vec<_>>()
        };
        assert_eq!(save(with("c d")), ["c d"], "a whole pass keeps its own");
        let stop = deadline::Stop::default();
        let _stop = deadline::until_stopped(&stop);
        stop.now();
        assert_eq!(save(with("c d")), ["a b", "c d"]);
        // One stopped before it knew how git merges changes nothing.
        assert_eq!(save(Answers::default()), ["a b", "c d"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Ticket 0264: a pair is merged again once what says how git merges it
    // changed, in any folder of the worktree or in git's settings.
    #[test]
    fn a_change_of_how_git_merges_is_seen_wherever_it_is_said() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-rules-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("sub/deep")).unwrap_or_else(|e| panic!("{e}"));
        let git = |args: &[&str]| {
            let out = git::run(&dir, args).unwrap_or_else(|e| panic!("{e}"));
            assert!(out.status.success(), "git {args:?}: {out:?}");
        };
        let write = |path: &str, text: &str| {
            std::fs::write(dir.join(path), text).unwrap_or_else(|e| panic!("{e}"));
        };
        git(&["init", "--quiet"]);
        let mut seen = vec![rules(&dir)];
        assert_eq!(rules(&dir), seen[0]);
        let mut changed = |what: &str| {
            let now = rules(&dir);
            assert!(now.hash.is_some() && !seen.contains(&now), "{what}");
            seen.push(now);
        };
        write("sub/deep/.gitattributes", "f merge=union\n");
        changed("a nested file, untracked");
        git(&["add", "sub"]);
        write("sub/deep/.gitattributes", "f merge=ours\n");
        changed("a nested file, tracked and edited");
        write(".gitattributes", "f merge=union\n");
        changed("the root's");
        write(".git/info/attributes", "f merge=union\n");
        changed("the clone's");
        git(&["config", "merge.renames", "false"]);
        changed("a setting");
        assert!(!rules(&dir).drivers);
        git(&["config", "merge.Mine.driver", "exit 1"]);
        changed("a driver");
        assert!(rules(&dir).drivers);
        write(".git/config", "[broken\n");
        let unread = Rules {
            hash: None,
            drivers: true,
        };
        assert_eq!(rules(&dir), unread);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
