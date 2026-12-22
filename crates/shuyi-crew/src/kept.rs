//! What `status` adds beside its answer for a conductor (ticket 0142), in
//! its unhashed clock block: the worktrees kept, each with its disk use;
//! the detached steps still open; and each worker's backstop, used and
//! limit, when its harness sets one.
//!
//! None of it is in the digest: a folder's size and a process's life are
//! read from the machine, not from the journal.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde::Serialize;
use shuyi_crew::harness::Harnesses;

use crate::store::{Event, Kind, Outcome, idle, open_starts, start_item};

/// The most kept worktrees listed: the rest are counted.
const MOST: usize = 6;

/// The most entries a folder's size is summed over: past it, the size is
/// a lower bound, and says so. A status never walks a disk for minutes.
const ENTRIES: usize = 200_000;

/// A worktree `step` made that no session works now: a failed, capped,
/// held or problem-holding item's, kept until the user asks, or a landed
/// one git wouldn't remove.
#[derive(Debug, Clone, Serialize)]
pub struct KeptRow {
    /// The item.
    pub item: String,
    /// The worktree, from the checkout's root when it is under it.
    pub worktree: String,
    /// Why it is kept: how its run ended, or what holds it.
    pub why: String,
    /// Its files' bytes.
    pub bytes: u64,
    /// The same, for a reader: `118 MiB`.
    pub size: String,
    /// `bytes` is a lower bound: the folder has more entries than a
    /// status sums.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub at_least: bool,
}

/// A detached step with no finish.
#[derive(Debug, Clone, Serialize)]
pub struct DetachedRow {
    /// The item.
    pub item: String,
    /// The call: `land`.
    pub call: String,
    /// Its `detached-start`, `journal:E<n>`.
    pub since: String,
    /// The seconds since it.
    pub seconds: u64,
    /// `starting` (no process recorded yet, within its bound), `running`,
    /// or `gone`: its process ended, or none came up within the bound, and
    /// it journaled no finish (`crate::detach::State`, ticket 0175).
    pub state: &'static str,
    /// Where its output goes.
    pub log: String,
}

/// A worker's backstop: what its run used of each limit its harness sets.
#[derive(Debug, Clone, Serialize)]
pub struct BackstopRow {
    /// The item.
    pub item: String,
    /// Tool calls, when the harness counts them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Used>,
    /// Bytes of context, when the harness counts them.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub bytes: Option<Used>,
}

/// What was used of a limit.
#[derive(Debug, Clone, Copy, Serialize)]
pub struct Used {
    /// Used, as the run's `usage` events report it; `None` when none has.
    pub used: Option<u64>,
    /// The limit.
    pub limit: u64,
}

/// What `status` adds for a conductor.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Extra {
    /// The kept worktrees, [`MOST`] at most.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kept: Vec<KeptRow>,
    /// How many more are kept than `kept` lists.
    #[serde(skip_serializing_if = "is_zero")]
    pub kept_more: usize,
    /// The open detached steps.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub detached: Vec<DetachedRow>,
    /// Each open run's backstop, where its harness sets one.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub backstops: Vec<BackstopRow>,
}

#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Why `start`'s worktree is kept, `None` when a session works it now.
fn why_kept(events: &[Event], start: &Event, open: &[&Event]) -> Option<String> {
    let item = start_item(start)?;
    let end = events.iter().rev().find_map(|e| match &e.kind {
        Kind::Finish {
            outcome,
            start: Some(s),
            ..
        } if *s == start.id => Some((e.id.as_str(), outcome.as_str())),
        _ => None,
    });
    if !open.iter().any(|s| s.id == start.id) {
        return Some(match end {
            Some((id, outcome)) if Outcome::read(outcome) == Outcome::Landed => {
                format!("{id} landed, and git didn't remove it: `step`'s `kept` says why")
            }
            Some((id, outcome)) => format!("{id} {outcome}"),
            None => "its run is closed".to_owned(),
        });
    }
    if let Some((problem, _)) = crate::problem::holds(events)
        .into_iter()
        .find(|(_, i)| i == item)
    {
        return Some(format!("held by the blocking problem {problem}"));
    }
    if idle(events, start) {
        return Some(match end {
            Some((id, outcome)) => format!("{id} {outcome}, its run open"),
            None => "its session ended, its run open".to_owned(),
        });
    }
    None
}

/// The bytes of the files under `dir`, and whether the count stopped at
/// [`ENTRIES`]. A link is counted as itself, never followed; what can't
/// be read counts nothing.
pub fn disk_use(dir: &Path) -> (u64, bool) {
    let (mut bytes, mut seen) = (0u64, 0usize);
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            seen += 1;
            if seen > ENTRIES {
                return (bytes, true);
            }
            let Ok(meta) = entry.path().symlink_metadata() else {
                continue;
            };
            if meta.is_dir() {
                folders.push(entry.path());
            } else {
                bytes = bytes.saturating_add(meta.len());
            }
        }
    }
    (bytes, false)
}

/// `bytes` for a reader, in whole units, rounded up: `0 B`, `12 KiB`,
/// `118 MiB`, `3 GiB`.
pub fn size(bytes: u64) -> String {
    const UNITS: [(&str, u64); 3] = [("GiB", 1 << 30), ("MiB", 1 << 20), ("KiB", 1 << 10)];
    for (name, unit) in UNITS {
        if bytes >= unit {
            return format!("{} {name}", bytes.div_ceil(unit));
        }
    }
    format!("{bytes} B")
}

impl Extra {
    /// Read from the journal's `events`, the disk under `root` and the
    /// matrix, at `now` seconds since the epoch.
    pub fn read(root: &Path, events: &[Event], matrix: &Harnesses, now: u64) -> Self {
        let open = open_starts(events);
        // The last start on each worktree `step` made says whose it is.
        let mut seen = BTreeSet::new();
        let mut kept = Vec::new();
        for start in events.iter().rev() {
            let Kind::Start {
                item,
                worktree,
                harness,
                ..
            } = &start.kind
            else {
                continue;
            };
            // Every start counts toward the worktree's last owner, a
            // session the user started (no harness) included: only a
            // conductor's, still the last, is listed.
            if !seen.insert(worktree.as_str()) || harness.is_none() || !Path::new(worktree).is_dir()
            {
                continue;
            }
            if let Some(why) = why_kept(events, start, &open) {
                kept.push((item.clone(), worktree.clone(), why));
            }
        }
        kept.reverse();
        let kept_more = kept.len().saturating_sub(MOST);
        let top = shuyi_crew::git::toplevel(root)
            .unwrap_or_else(|_| root.to_string_lossy().into_owned())
            .replace('\\', "/");
        let kept = kept
            .into_iter()
            .take(MOST)
            .map(|(item, worktree, why)| {
                let (bytes, at_least) = disk_use(Path::new(&worktree));
                let shown = worktree.replace('\\', "/");
                KeptRow {
                    item,
                    worktree: shown
                        .strip_prefix(&format!("{}/", top.trim_end_matches('/')))
                        .map_or(shown.clone(), str::to_owned),
                    why,
                    bytes,
                    size: size(bytes),
                    at_least,
                }
            })
            .collect();
        let detached = crate::detach::open(events)
            .into_iter()
            .map(|s| DetachedRow {
                state: s.state(now).word(),
                since: format!("journal:{}", s.start),
                seconds: now.saturating_sub(s.at),
                item: s.item,
                call: s.call,
                log: s.log,
            })
            .collect();
        let backstops = open
            .iter()
            .filter_map(|start| {
                let Kind::Start {
                    item,
                    harness: Some(name),
                    ..
                } = &start.kind
                else {
                    return None;
                };
                let budget = matrix.harness(name).ok()?.budget.as_ref()?;
                let (mut calls, mut any) = (0u64, false);
                for e in events {
                    if let Kind::Usage {
                        start: s, reported, ..
                    } = &e.kind
                        && *s == start.id
                        && let Some(n) = reported.tool_calls
                    {
                        calls = calls.saturating_add(n);
                        any = true;
                    }
                }
                Some(BackstopRow {
                    item: item.clone(),
                    tool_calls: budget.tool_calls.map(|limit| Used {
                        used: any.then_some(calls),
                        limit: u64::from(limit),
                    }),
                    // No harness reports its context's bytes yet.
                    bytes: budget.bytes.map(|limit| Used { used: None, limit }),
                })
            })
            .collect();
        Self {
            kept,
            kept_more,
            detached,
            backstops,
        }
    }

    /// The same with every time at `widest` and every disk use at its
    /// widest, for the budget's reserve: the reserve, and so the digested
    /// over-budget note, changes neither as time passes nor as a kept
    /// worktree grows.
    #[must_use]
    pub fn widened(mut self, widest: u64) -> Self {
        for d in &mut self.detached {
            d.seconds = widest;
        }
        for k in &mut self.kept {
            k.bytes = u64::MAX;
            k.size = size(u64::MAX);
            k.at_least = true;
        }
        self
    }

    /// Its lines in the clock block; `span` writes a time for a reader.
    pub fn text(&self, span: impl Fn(u64) -> String) -> String {
        let mut out = String::new();
        for k in &self.kept {
            let _ = writeln!(
                out,
                "clock        kept {}: {} ({}{}), {}",
                k.item,
                k.worktree,
                if k.at_least { "at least " } else { "" },
                k.size,
                k.why
            );
        }
        if self.kept_more > 0 {
            let _ = writeln!(
                out,
                "clock        kept: {} more worktrees (`git worktree list`)",
                self.kept_more
            );
        }
        for d in &self.detached {
            let _ = writeln!(
                out,
                "clock        detached {} {}: {} for {} ({}), log {}",
                d.call,
                d.item,
                d.state,
                span(d.seconds),
                d.since,
                d.log
            );
        }
        for b in &self.backstops {
            let used = |name: &str, u: &Used| match u.used {
                Some(n) => format!("{n} of {} {name}", u.limit),
                None => format!("none reported of {} {name}", u.limit),
            };
            let parts: Vec<String> = [
                b.tool_calls.as_ref().map(|u| used("tool calls", u)),
                b.bytes.as_ref().map(|u| used("bytes", u)),
            ]
            .into_iter()
            .flatten()
            .collect();
            let _ = writeln!(
                out,
                "clock        backstop {}: {}",
                b.item,
                parts.join(", ")
            );
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_size_reads_in_whole_units_rounded_up() {
        assert_eq!(size(0), "0 B");
        assert_eq!(size(1_023), "1023 B");
        assert_eq!(size(1_024), "1 KiB");
        assert_eq!(size(1_025), "2 KiB");
        assert_eq!(size(118 << 20), "118 MiB");
        assert_eq!(size((3 << 30) - 1), "3 GiB");
    }

    #[test]
    fn a_folders_use_is_its_files_bytes() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-kept-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("a/b")).unwrap_or_else(|e| panic!("{e}"));
        fs::write(dir.join("x"), [0u8; 10]).unwrap_or_else(|e| panic!("{e}"));
        fs::write(dir.join("a/b/y"), [0u8; 32]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(disk_use(&dir), (42, false));
        assert_eq!(disk_use(&dir.join("none")), (0, false));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_lines_name_each_row_and_nothing_when_there_is_none() {
        assert_eq!(Extra::default().text(|s| s.to_string()), "");
        assert_eq!(
            serde_json::to_string(&Extra::default()).unwrap_or_default(),
            "{}"
        );
        let extra = Extra {
            kept: vec![KeptRow {
                item: "0001".to_owned(),
                worktree: ".worktrees/0001".to_owned(),
                why: "E9 capped:context, its run open".to_owned(),
                bytes: 2_048,
                size: size(2_048),
                at_least: false,
            }],
            kept_more: 2,
            detached: vec![DetachedRow {
                item: "0002".to_owned(),
                call: "land".to_owned(),
                since: "journal:E12".to_owned(),
                seconds: 65,
                state: "running",
                log: "x.log".to_owned(),
            }],
            backstops: vec![BackstopRow {
                item: "0003".to_owned(),
                tool_calls: Some(Used {
                    used: Some(40),
                    limit: 400,
                }),
                bytes: Some(Used {
                    used: None,
                    limit: 9,
                }),
            }],
        };
        let text = extra.text(|s| format!("{s}s"));
        for want in [
            "kept 0001: .worktrees/0001 (2 KiB), E9 capped:context, its run open",
            "kept: 2 more worktrees",
            "detached land 0002: running for 65s (journal:E12), log x.log",
            "backstop 0003: 40 of 400 tool calls, none reported of 9 bytes",
        ] {
            assert!(text.contains(want), "no `{want}` in:\n{text}");
        }
        let wide = extra.clone().widened(99);
        assert_eq!(wide.detached[0].seconds, 99);
        // A kept worktree's disk use is at its widest too, so the reserve
        // doesn't move as the folder grows.
        let grown = |bytes: u64| {
            let mut e = extra.clone();
            e.kept[0].bytes = bytes;
            e.kept[0].size = size(bytes);
            e.widened(99).text(|s| format!("{s}s"))
        };
        assert_eq!(grown(1), grown(5 << 30));
    }
}
