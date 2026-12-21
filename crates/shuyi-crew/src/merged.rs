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
//! the looks of `land.pr_state` sharing one network deadline and `gh`'s
//! read having its own; none runs under the store's
//! lock, which is held only to write the `finish` lines. A read that fails
//! is one note, and the count is what it was.
//!
//! A run is closed only on proof that its tip is what merged: a branch
//! with commits past its merged tip, pushed or not, is still work, and
//! stays a run. `land.pr_state` answers one word, no commit, so its
//! `merged` counts only where the tip is on the main it lands on, or
//! `gh`'s list has that very commit as the merged head (a squash).

use std::path::Path;
use std::time::{Duration, Instant};

use shuyi_crew::deadline;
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
    notes.extend(finish(root, &store, &found));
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

/// The runs `land.pr_state` says merged, where the branch's local tip is
/// proven to be what merged: it is on the main it lands on, or `gh`'s list
/// has it as the merged head. A tip only pushed proves nothing: a branch
/// pushed to again after its merge still answers `merged`. Every look
/// shares one network deadline, and the failed ones are one note.
fn by_pr_state(
    root: &Path,
    config: &Config,
    line: &str,
    runs: &[Run],
) -> (Vec<(Run, String)>, Vec<String>) {
    let main = target_main(config);
    let end = Instant::now() + Duration::from_secs(deadline::get().network_git);
    let mut found = Vec::new();
    let mut unproven: Vec<Run> = Vec::new();
    let mut failed: Vec<String> = Vec::new();
    for run in runs {
        if !plain_branch(&run.branch) {
            continue;
        }
        let command = ProjectCommand::new("land.pr_state", line, &[("{branch}", &run.branch)]);
        match state(root, &command, end) {
            PrState::Merged => {}
            PrState::Unknown(e) => {
                failed.push(e);
                continue;
            }
            _ => continue,
        }
        let on_main = git::run(root, &["merge-base", "--is-ancestor", &run.tip, &main])
            .is_ok_and(|out| out.status.success());
        if on_main {
            // A `finish`'s why is bounded; a branch's name isn't.
            let name = run.branch.get(..200).unwrap_or(&run.branch);
            let pr = format!("of `{name}` (`land.pr_state`: merged)");
            found.push((run.clone(), why(&pr, &run.tip)));
        } else {
            unproven.push(run.clone());
        }
    }
    if !unproven.is_empty() {
        match by_gh(root) {
            Some(Ok(prs)) => found.extend(merged_at_tip(&unproven, &prs)),
            Some(Err(e)) => failed.push(e),
            None => {}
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

/// What `command`, a `land.pr_state`, answers by `end`.
fn state(root: &Path, command: &ProjectCommand, end: Instant) -> PrState {
    let left = end.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return PrState::Unknown(format!("no time was left to run {}", command.name()));
    }
    match command.output_in(root, None, left.as_secs().max(1)) {
        Ok(out) => pr_word(&out).unwrap_or_else(|| {
            PrState::Unknown(format!(
                "{} printed `{}`, not `open`, `merged`, `closed` or `none`",
                command.name(),
                out.trim()
            ))
        }),
        Err(e) => PrState::Unknown(e),
    }
}

/// Journals `finish <item> landed --start <start>` for each of `found`
/// still open with its branch still at the tip that merged, under the
/// store's lock held only to write: a second caller finds the `finish` and
/// writes nothing, and a run that committed during the look stays a run.
/// The notes say each run closed, and each that couldn't be: one that
/// fails stops no other.
fn finish(root: &Path, store: &Store, found: &[(Run, String)]) -> Vec<String> {
    let failed = |what: &str, e: &str| {
        format!("{what} pull request merged, but wasn't closed ({e}): it counts as running")
    };
    let lock = match store.lock() {
        Ok(lock) => lock,
        Err(e) => return vec![failed("each run whose", &e)],
    };
    let mut notes = Vec::new();
    for (run, why) in found {
        let name = format!("{}'s run {}, whose", run.item, run.start);
        // Read again each time: a finish closes every open start of its
        // run, which an old journal may hold several of.
        let events = match lock.events() {
            Ok(events) => events,
            Err(e) => {
                notes.push(failed(&name, &e));
                continue;
            }
        };
        let open = open_starts(&events).iter().any(|s| s.id == run.start);
        let tip = commit(root, &format!("refs/heads/{}", run.branch));
        if !open || tip.as_deref() != Some(run.tip.as_str()) {
            continue;
        }
        let writer = Writer {
            branch: Some(run.branch.clone()),
            head: Some(run.tip.clone()),
            unreadable: None,
        };
        let by = FinishBy::Start(run.start.clone());
        notes.push(
            match lock.finish(&run.item, &Outcome::Landed, Some(why), &by, &writer) {
                Ok(event) => format!(
                    "{}: {}'s run {} on `{}` is closed as landed: its {why}",
                    event.id, run.item, run.start, run.branch
                ),
                Err(e) => failed(&name, &e),
            },
        );
    }
    notes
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

    // One run whose finish is refused (its why is past the bound) stops no
    // other, and the notes say which was closed.
    #[test]
    fn a_finish_that_fails_stops_no_other_and_hides_none() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-merged-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        let git = |args: &[&str]| git::text(&dir, args).unwrap_or_else(|e| panic!("{e}"));
        git(&["init", "--quiet", "--initial-branch=main"]);
        git(&[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "start",
        ]);
        let tip = git(&["rev-parse", "HEAD"]);
        let mut journal = Vec::new();
        for (id, branch) in [("E1", "a"), ("E2", "b"), ("E3", "c")] {
            git(&["branch", branch]);
            journal.push(format!(
                "{{\"v\":1,\"id\":\"{id}\",\"at\":1,\"branch\":\"{branch}\",\"head\":\"h\",\
                 \"kind\":\"start\",\"item\":\"i{id}\",\"worktree\":\"{branch}\"}}\n"
            ));
        }
        let store = Store::at(dir.join("store")).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(dir.join("store/journal.jsonl"), journal.concat())
            .unwrap_or_else(|e| panic!("{e}"));
        let found = [
            (run("E1", "a", &tip), "merged".to_owned()),
            (run("E2", "b", &tip), "x".repeat(5000)),
            (run("E3", "c", &tip), "merged".to_owned()),
        ];
        let notes = finish(&dir, &store, &found);
        assert_eq!(notes.len(), 3, "{notes:?}");
        assert!(notes[0].contains("E1 on `a` is closed"), "{notes:?}");
        assert!(
            notes[1].contains("E2") && notes[1].contains("wasn't closed"),
            "{notes:?}"
        );
        assert!(notes[2].contains("E3 on `c` is closed"), "{notes:?}");
        let events = store.events().unwrap_or_else(|e| panic!("{e}"));
        let open: Vec<&str> = open_starts(&events).iter().map(|s| s.id.as_str()).collect();
        assert_eq!(open, ["E2"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // The looks share the network deadline, not the commands' longer one:
    // `course`, `step` and `status` wait on them.
    #[test]
    fn a_look_past_its_deadline_is_a_failed_read() {
        let slow = if cfg!(windows) {
            "ping -n 60 127.0.0.1"
        } else {
            "sleep 60"
        };
        let command = ProjectCommand::new("land.pr_state", slow, &[]);
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let why = |end| match state(root, &command, end) {
            PrState::Unknown(why) => why,
            other => format!("{other:?}"),
        };
        let soon = why(Instant::now() + Duration::from_secs(1));
        assert!(soon.contains("timed out after 1s"), "{soon}");
        let past = why(Instant::now());
        assert!(past.contains("no time was left"), "{past}");
    }
}
