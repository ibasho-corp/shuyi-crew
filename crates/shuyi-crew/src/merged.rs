//! A run of this clone whose pull request merged holds no slot (ticket
//! 0183). Before `course`, `step`, `status` and `plan` count what runs,
//! [`close`] reads which of this clone's open starts' branches has a pull
//! request merged at the branch's local tip, and journals a `finish
//! landed` for each, whoever started it: a run another session started,
//! before or off the course, never given its own `finish`, would else take
//! a slot of the cap, show in `status`'s runs and pair with every new run
//! for `conflict` and `overlap` for good.
//!
//! The read is the project's `land.pr_state` for each branch where its
//! `shuyi-crew.ron` names one, else one `gh pr list --state closed` (the
//! read [`crate::others`] makes, ticket 0121) where `origin` is on GitHub,
//! within the network deadline; none runs under the store's lock, which is
//! held only to write the `finish` lines. A read that fails is one note,
//! and the count is what it was. A branch with commits past its merged tip
//! is still work, and stays a run.

use std::path::Path;

use shuyi_crew::fix::{PrState, pr_word};
use shuyi_crew_plan::Target;

use crate::config::Config;
use crate::course::target_main;
use crate::fix_cmd::plain_branch;
use crate::run::ProjectCommand;
use crate::store::{FinishBy, Kind, Outcome, Store, Writer, open_starts, start_item};
use crate::{git, others, refs};

/// An open start of this clone, with its branch's local tip.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Run {
    start: String,
    item: String,
    branch: String,
    tip: String,
}

/// A merged pull request as `gh` lists it: its head's branch, its URL and
/// its head's commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergedPr {
    /// The head's branch.
    pub branch: String,
    /// Its URL, or `#<number>`.
    pub url: String,
    /// The head's commit when it merged.
    pub oid: String,
}

/// Closes each open start of this clone whose pull request merged at its
/// branch's local tip with a `finish landed`, and returns the notes to
/// say: one per run closed, and one for a read that failed. A project
/// that doesn't land by pull request has none to read.
pub fn close(root: &Path, config: &Config) -> Vec<String> {
    if config.land.to != Target::PullRequest {
        return Vec::new();
    }
    let store = match Store::open(root) {
        Ok(store) => store,
        Err(e) => return vec![unread(&e)],
    };
    let runs = match store.events() {
        Ok(events) => runs(root, &events),
        Err(e) => return vec![unread(&e)],
    };
    if runs.is_empty() {
        return Vec::new();
    }
    let (found, mut notes) = match &config.land.pr_state {
        Some(line) => by_pr_state(root, config, line, &runs),
        None => match by_gh(root) {
            Some(Ok(prs)) => (merged_at_tip(&runs, &prs), Vec::new()),
            Some(Err(e)) => (Vec::new(), vec![unread(&e)]),
            None => (Vec::new(), Vec::new()),
        },
    };
    if found.is_empty() {
        return notes;
    }
    match finish(&store, &found) {
        Ok(closed) => notes.extend(closed),
        Err(e) => notes.push(format!(
            "the runs whose pull request merged weren't closed ({e}): they count as running"
        )),
    }
    notes
}

/// [`close`], its notes said on stderr: for a command whose answer has no
/// notes of its own.
pub fn say(root: &Path, config: &Config) {
    for note in close(root, config) {
        eprintln!("shuyi-crew: {note}");
    }
}

/// The note for a read that failed.
fn unread(e: &str) -> String {
    format!("which runs' pull requests merged wasn't read ({e}): they count as running")
}

/// This clone's open starts that are runs of their own (a sub-agent's is
/// its parent's), each with its branch's local tip; one whose branch is
/// gone here is the sweep's.
fn runs(root: &Path, events: &[crate::store::Event]) -> Vec<Run> {
    open_starts(events)
        .into_iter()
        .filter_map(|s| {
            let (Kind::Start { parent: None, .. }, Some(branch), Some(item)) =
                (&s.kind, &s.branch, start_item(s))
            else {
                return None;
            };
            let tip = commit(root, &format!("refs/heads/{branch}"))?;
            Some(Run {
                start: s.id.clone(),
                item: item.clone(),
                branch: branch.clone(),
                tip,
            })
        })
        .collect()
}

/// The commit `rev` names, when this clone has it.
fn commit(root: &Path, rev: &str) -> Option<String> {
    git::text(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{rev}^{{commit}}"),
        ],
    )
    .ok()
    .filter(|s| !s.is_empty())
}

/// The runs whose pull request merged at their tip, each with the `why`
/// of its `finish`: by `gh`'s list, the merged head's commit is the
/// branch's local tip.
fn merged_at_tip(runs: &[Run], prs: &[MergedPr]) -> Vec<(Run, String)> {
    runs.iter()
        .filter_map(|run| {
            let pr = prs
                .iter()
                .find(|pr| pr.branch == run.branch && pr.oid == run.tip)?;
            Some((run.clone(), why(&pr.url, &run.tip)))
        })
        .collect()
}

/// A `finish`'s `why`: the pull request, and where its merge was seen.
fn why(pr: &str, tip: &str) -> String {
    let short = tip.get(..12).unwrap_or(tip);
    format!("pull request {pr} merged, seen at the branch's tip {short}; closed by `shuyi-crew`")
}

/// The merged pull requests `gh` lists, where `origin` is on GitHub;
/// `None` where there is no such `origin`, so nothing to read.
fn by_gh(root: &Path) -> Option<Result<Vec<MergedPr>, String>> {
    let url = git::text(root, &["remote", "get-url", refs::REMOTE]).ok()?;
    url.contains("github.com").then(|| others::merged(root))
}

/// The runs `land.pr_state` says merged at their tip: it answers
/// `merged`, and the branch's local tip is the one pushed to `origin`, or
/// is on the main it lands on. A branch with commits past those is still
/// work. Each failed read is counted into one note.
fn by_pr_state(
    root: &Path,
    config: &Config,
    line: &str,
    runs: &[Run],
) -> (Vec<(Run, String)>, Vec<String>) {
    let main = target_main(config);
    let mut found = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    for run in runs {
        if !plain_branch(&run.branch) {
            continue;
        }
        let command = ProjectCommand::new("land.pr_state", line, &[("{branch}", &run.branch)]);
        let state = match command.output(root) {
            Ok(out) => pr_word(&out).unwrap_or_else(|| {
                PrState::Unknown(format!(
                    "{} printed `{}`, not `open`, `merged`, `closed` or `none`",
                    command.name(),
                    out.trim()
                ))
            }),
            Err(e) => PrState::Unknown(e),
        };
        match state {
            PrState::Merged => {}
            PrState::Unknown(e) => {
                failed.push(e);
                continue;
            }
            _ => continue,
        }
        let pushed = commit(
            root,
            &format!("refs/remotes/{}/{}", refs::REMOTE, run.branch),
        );
        let on_main = git::run(root, &["merge-base", "--is-ancestor", &run.tip, &main])
            .is_ok_and(|out| out.status.success());
        if pushed.as_deref() == Some(run.tip.as_str()) || on_main {
            let pr = format!("of `{}` (`land.pr_state`: merged)", run.branch);
            found.push((run.clone(), why(&pr, &run.tip)));
        }
    }
    let notes = match failed.as_slice() {
        [] => Vec::new(),
        [first, rest @ ..] => vec![unread(&if rest.is_empty() {
            first.clone()
        } else {
            format!("{first}; and {} more", rest.len())
        })],
    };
    (found, notes)
}

/// Journals `finish <item> landed --start <start>` for each of `found`
/// still open, under the store's lock held only to write: a second
/// caller finds the `finish` and writes nothing. The notes say each run
/// closed.
fn finish(store: &Store, found: &[(Run, String)]) -> Result<Vec<String>, String> {
    let lock = store.lock()?;
    let events = lock.events()?;
    let open: Vec<&str> = open_starts(&events)
        .into_iter()
        .map(|s| s.id.as_str())
        .collect();
    let mut notes = Vec::new();
    for (run, why) in found {
        if !open.contains(&run.start.as_str()) {
            continue;
        }
        let writer = Writer {
            branch: Some(run.branch.clone()),
            head: Some(run.tip.clone()),
            unreadable: None,
        };
        let event = lock.finish(
            &run.item,
            &Outcome::Landed,
            Some(why),
            &FinishBy::Start(run.start.clone()),
            &writer,
        )?;
        notes.push(format!(
            "{}: {}'s run {} on `{}` is closed as landed: its {why}",
            event.id, run.item, run.start, run.branch
        ));
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(start: &str, branch: &str, tip: &str) -> Run {
        Run {
            start: start.to_owned(),
            item: format!("i{start}"),
            branch: branch.to_owned(),
            tip: tip.to_owned(),
        }
    }

    fn pr(branch: &str, oid: &str) -> MergedPr {
        MergedPr {
            branch: branch.to_owned(),
            url: format!("https://github.com/o/r/pull/{branch}"),
            oid: oid.to_owned(),
        }
    }

    // Ticket 0183: a run whose pull request merged at its local tip is
    // closed; one with a commit past the merged tip, or whose merged pull
    // request is another branch's, stays a run.
    #[test]
    fn only_a_run_whose_pull_request_merged_at_its_tip_is_closed() {
        let runs = [
            run("E1", "t2337", "a1"),
            run("E2", "t2340", "c2"),
            run("E3", "t4062", "d1"),
        ];
        let prs = [pr("t2337", "a1"), pr("t2340", "c1"), pr("t9999", "d1")];
        let found = merged_at_tip(&runs, &prs);
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0.start, "E1");
        assert!(found[0].1.contains("pull/t2337"), "{}", found[0].1);
        assert!(found[0].1.contains("tip a1"), "{}", found[0].1);
    }
}
