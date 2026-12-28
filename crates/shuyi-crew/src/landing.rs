//! The rest of a landing (ticket 0134), done by `step` once for each item
//! that landed, so no part of it is a command the conductor remembers: the
//! local branch goes with its worktree, the project's `land.landed` runs in
//! the conductor's checkout, and one line says what landed and what the
//! step started next.
//!
//! What was done is kept in the store ([`DONE`]), one finish id a line. A
//! landing counts from the course in force on; with no course, from the
//! first step that kept the file. One done with is still looked at for a
//! worktree or a branch that couldn't go then.

use std::collections::BTreeSet;
use std::fs;
use std::io::Write as _;
use std::path::Path;

use serde::Serialize;
use shuyi_crew_plan::Target;

use crate::config::Config;
use crate::course::{self, target_main};
use crate::fix_cmd::plain_branch;
use crate::prose::short;
use crate::run::ProjectCommand;
use crate::store::{Event, Kind, Store, is_landing, landed_branches, open_starts, start_item};
use crate::{git, merged, refs};

/// The store's file of the landings done with.
const DONE: &str = "landings";

/// The most bytes of a landing's line.
const LINE_BYTES: usize = 300;

/// What a line of [`DONE`] starts with that says from which event on
/// landings count with no course.
const FROM: &str = "from ";

/// An item's landing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Landing {
    /// Its `finish`.
    pub finish: String,
    pub item: String,
    pub branch: String,
    /// The worktree its run had.
    pub worktree: String,
    /// Its `land.landed` was run, where one is named.
    pub done: bool,
    why: Option<String>,
}

/// A landing, as the step's answer says it.
#[derive(Debug, Clone, Serialize)]
pub struct LandedRow {
    pub item: String,
    /// Its `finish` event.
    pub finish: String,
    /// The one line on it, at most 300 bytes.
    pub line: String,
}

/// An event's number.
pub fn number(event: &Event) -> u64 {
    event.id.trim_start_matches('E').parse().unwrap_or(0)
}

/// The start `finish` closed.
pub fn start_of<'e>(events: &'e [Event], finish: &Event) -> Option<&'e Event> {
    let Kind::Finish { item, start, .. } = &finish.kind else {
        return None;
    };
    events.iter().rev().find(|e| match start {
        Some(id) => e.id == *id && matches!(e.kind, Kind::Start { .. }),
        None => e.branch == finish.branch && start_item(e) == Some(item),
    })
}

/// Adds `line` to the store's [`DONE`].
fn keep(store: &Store, line: &str) -> Result<(), String> {
    let path = store.dir().join(DONE);
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&path)
        .and_then(|mut file| writeln!(file, "{line}"))
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// The landings of the course in force since it was set, or, with none, of
/// every item since the first call here, made at `E<since>`.
pub fn all(store: &Store, events: &[Event], since: u64) -> Result<Vec<Landing>, String> {
    let kept = fs::read_to_string(store.dir().join(DONE)).unwrap_or_default();
    let first = kept
        .lines()
        .find_map(|l| l.strip_prefix(FROM)?.parse().ok());
    if first.is_none() {
        keep(store, &format!("{FROM}{since}"))?;
    }
    let done: BTreeSet<&str> = kept.lines().collect();
    let course = course::now(events);
    let from = match &course {
        Some(course) => course.id.trim_start_matches('E').parse().unwrap_or(0),
        None => first.unwrap_or(since),
    };
    let landings = events
        .iter()
        .filter(|e| number(e) > from && is_landing(e))
        .filter_map(|e| {
            let start = start_of(events, e)?;
            let Kind::Start {
                item,
                worktree,
                parent: None,
                ..
            } = &start.kind
            else {
                return None;
            };
            let Kind::Finish { why, .. } = &e.kind else {
                return None;
            };
            if course.as_ref().is_some_and(|c| !c.items.contains(item)) {
                return None;
            }
            Some(Landing {
                finish: e.id.clone(),
                item: item.clone(),
                branch: start.branch.clone()?,
                worktree: worktree.clone(),
                done: done.contains(e.id.as_str()),
                why: why.clone(),
            })
        });
    Ok(landings.collect())
}

/// Runs the project's `land.landed` for each item of `landings` not done
/// with, in `root`, and keeps them as done with. The notes on those that failed.
pub fn done(root: &Path, config: &Config, store: &Store, landings: &[Landing]) -> Vec<String> {
    let mut notes = Vec::new();
    for landing in landings.iter().filter(|l| !l.done) {
        // Kept first: run once, even when it fails or is cut off.
        if let Err(e) = keep(store, &landing.finish) {
            notes.push(e);
            continue;
        }
        let Some(line) = &config.land.landed else {
            continue;
        };
        if line.contains("{branch}") && !plain_branch(&landing.branch) {
            notes.push(format!(
                "`land.landed` isn't run for {}: its branch isn't a plain name",
                landing.item
            ));
            continue;
        }
        let values = [
            ("{item}", landing.item.as_str()),
            ("{branch}", landing.branch.as_str()),
        ];
        if let Err(e) = ProjectCommand::new("land.landed", line, &values).output(root) {
            notes.push(format!("after {} landed: {e}", landing.item));
        }
    }
    notes
}

/// Deletes the local branch of a landed run whose worktree is gone:
/// `Ok(true)` when it did, `Ok(false)` when there is none to delete or it
/// isn't this step's to (another run's, or checked out), an error naming why
/// one is kept. A squash leaves it unmerged in git's eyes, so the test is
/// that its tip is out: `origin`'s tip of it, the tip the pull request
/// merged at, or a commit of `main`.
pub fn drop_branch(
    root: &Path,
    config: &Config,
    events: &[Event],
    branch: &str,
) -> Result<bool, String> {
    if config.land.to != Target::PullRequest
        || branch == config.land.main
        || !landed_branches(events).contains(branch)
        || open_starts(events)
            .iter()
            .any(|s| s.branch.as_deref() == Some(branch))
    {
        return Ok(false);
    }
    let tip_of = |name: &str| git::text(root, &["rev-parse", "--verify", "--quiet", name]).ok();
    let Some(tip) = tip_of(&format!("refs/heads/{branch}")) else {
        return Ok(false);
    };
    let checked_out = git::text(root, &["worktree", "list", "--porcelain"])?
        .lines()
        .any(|l| l.strip_prefix("branch refs/heads/") == Some(branch));
    if checked_out {
        return Ok(false);
    }
    let merged_here = || {
        events.iter().any(|e| {
            is_landing(e)
                && e.branch.as_deref() == Some(branch)
                && e.head.as_deref() == Some(&tip)
                && matches!(&e.kind, Kind::Finish { why, .. } if merged::closed_here(why.as_deref()))
        })
    };
    let on_main = || {
        git::run(
            root,
            &["merge-base", "--is-ancestor", &tip, &target_main(config)],
        )
        .is_ok_and(|out| out.status.success())
    };
    let origin = tip_of(&format!("refs/remotes/{}/{branch}", refs::REMOTE));
    if origin.as_deref() != Some(&tip) && !merged_here() && !on_main() {
        return Err(format!(
            "its tip {} was never pushed, as far as this clone knows",
            tip.get(..12).unwrap_or(&tip)
        ));
    }
    // Only while it is still at the tip just judged.
    git::text(
        root,
        &["update-ref", "-d", &format!("refs/heads/{branch}"), &tip],
    )?;
    let _ = git::run(
        root,
        &["config", "--remove-section", &format!("branch.{branch}")],
    );
    Ok(true)
}

/// A line for each of `landings` after `E<since>` that Shuyi Crew saw merge
/// on the host, the last with the items the step `started`. One somebody
/// journaled is told of by its own `finish`.
pub fn rows(landings: &[Landing], since: u64, started: &[&str]) -> Vec<LandedRow> {
    let new: Vec<&Landing> = landings
        .iter()
        .filter(|l| l.finish.trim_start_matches('E').parse::<u64>().unwrap_or(0) > since)
        .filter(|l| merged::closed_here(l.why.as_deref()))
        .collect();
    let next = match started {
        [] => String::new(),
        ids => {
            let mut said = ids.join(", ");
            if said.len() > 90 {
                said = format!("{} items, {}", ids.len(), short(&said, 70));
            }
            format!("; started next: {said}")
        }
    };
    let last = new.len().saturating_sub(1);
    new.iter()
        .enumerate()
        .map(|(i, l)| {
            let why = l.why.as_deref().unwrap_or_default();
            let head = format!("{} landed: {}", l.item, merged::merge_of(why));
            let tail = if i == last { next.as_str() } else { "" };
            // `short` adds a three-byte ellipsis past its bound.
            let head = short(&head, LINE_BYTES - 3 - tail.len());
            LandedRow {
                item: l.item.clone(),
                finish: l.finish.clone(),
                line: format!("{head}{tail}"),
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_landings_line_keeps_its_bound_with_everything_at_its_longest() {
        let long = |n: usize| "\u{e9}".repeat(n);
        let landing = |n: u32, why: Option<String>| Landing {
            finish: format!("E{n}"),
            item: long(100),
            branch: long(250),
            worktree: long(250),
            done: false,
            why,
        };
        let heard = Some(format!("{}; closed by `shuyi-crew`", long(900)));
        let ids: Vec<String> = (0..40).map(|n| format!("{n}-{}", long(40))).collect();
        let ids: Vec<&str> = ids.iter().map(String::as_str).collect();
        let all = [
            landing(3, heard.clone()),
            landing(5, Some(long(900))),
            landing(7, heard.clone()),
            landing(8, heard),
        ];
        let rows = rows(&all, 3, &ids);
        assert_eq!(rows.len(), 2);
        assert!(rows.iter().all(|r| r.line.len() <= LINE_BYTES), "{rows:?}");
        assert!(rows[1].line.contains("; started next: 40 items"));
    }

    #[test]
    fn a_landings_line_names_the_pull_request_the_commit_and_what_started() {
        let landing = Landing {
            finish: "E9".to_owned(),
            item: "0134".to_owned(),
            branch: "t0134-x".to_owned(),
            worktree: String::new(),
            done: false,
            why: Some(
                "pull request #7 merged as abc, seen at the branch's tip d; closed by \
                 `shuyi-crew`"
                    .to_owned(),
            ),
        };
        let rows = rows(&[landing], 8, &["0209", "0214"]);
        assert_eq!(
            rows[0].line,
            "0134 landed: pull request #7 merged as abc; started next: 0209, 0214"
        );
    }
}
