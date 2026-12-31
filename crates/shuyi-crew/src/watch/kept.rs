//! What a watcher's pass read of commits, kept in the store for the next
//! pass and the next watcher (ticket 0264): how each pair of commits
//! merges, and what a run's range holds. A commit never changes, so an
//! answer stands while the commits it names do; a branch that moves names
//! others. A pass keeps only what it used, so the file never grows past
//! one pass's answers.
//!
//! It is a cache: a file that can't be read, of another version, or
//! written under other merge attributes counts as none, and one that
//! can't be written only costs the next pass its time.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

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
    /// What git's merge attributes were ([`attributes`]).
    attributes: String,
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
        let attributes = attributes(root);
        let was = store
            .merges()
            .and_then(|text| serde_json::from_str::<Answers>(&text).ok())
            .filter(|a| a.v == VERSION && a.attributes == attributes)
            .unwrap_or_default();
        let now = Answers {
            v: VERSION,
            attributes,
            ..Answers::default()
        };
        Self { was, now }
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

    /// Writes this pass's answers to `store`, unless it holds them.
    pub fn save(&self, store: &Store) -> Result<(), String> {
        if self.now == self.was {
            return Ok(());
        }
        let text = serde_json::to_string(&self.now).map_err(|e| e.to_string())?;
        store.keep_merges(&text)
    }
}

/// The files outside the commits that say how git merges a path in `root`:
/// its `.gitattributes` and the clone's `info/attributes`, as one hash.
fn attributes(root: &Path) -> String {
    use sha2::{Digest as _, Sha256};
    let mut hash = Sha256::new();
    let info = git::common_dir(root).map(|dir| dir.join("info/attributes"));
    for file in [Some(root.join(".gitattributes")), info.ok()] {
        let text = file.and_then(|f| std::fs::read(f).ok()).unwrap_or_default();
        hash.update((text.len() as u64).to_le_bytes());
        hash.update(&text);
    }
    crate::charter::digest_hex(&hash.finalize())
}
