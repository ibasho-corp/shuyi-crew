//! The conductor's rule for a `conflict` event, as the conduct skill's
//! journal-event table states it (`studio/skills/conduct/references/
//! journal-events.md`, tickets 3708 and 0019), for a conductor and the
//! tests that stand in for one; and a worker's brief and launch prompt,
//! which `shuyi-crew step` writes and prints with each launch (ticket
//! 0102).

use serde_json::Value;

use crate::harness::Launch;

/// Where a worker works: its item's start, worktree and branch.
#[derive(Debug, Clone, Copy)]
pub struct Place<'a> {
    /// The item.
    pub item: &'a str,
    /// Its `start` event.
    pub start: &'a str,
    /// The worktree's root.
    pub worktree: &'a str,
    /// The branch.
    pub branch: &'a str,
    /// The branch was given as the item joined the course (ticket 0120):
    /// it already carries the item, and `Some(n)` is its open pull
    /// request.
    pub given: Option<Option<u64>>,
}

/// A worker's launch prompt (ticket 0102): the typed skill command, the
/// data line, and the file its brief is in. It is short on purpose: the
/// conductor sends it as it is, and every word of it is written out in
/// the conductor's turn, so the brief itself goes in a file.
pub fn worker_prompt(item: &str, data_line: &str, brief: &str) -> String {
    format!(
        "/work-ticket {item}\n\n{data_line}\n\nYour brief, from your conductor: read the \
         file `{brief}` whole before anything else, and follow it."
    )
}

/// A worker's brief (ticket 0102): the typed skill command, then the
/// brief's lines (`studio/skills/conduct/references/worker-brief.md`,
/// *The worker's brief*), `launch`'s own lines in their places.
/// `shuyi-crew step` writes it to a file its launch prompt names.
pub fn worker_brief(place: Place<'_>, launch: &Launch) -> String {
    let Place {
        item,
        start,
        worktree,
        branch,
        given,
    } = place;
    let slots = launch.slots;
    let given = given.map(|pr| {
        let pr = match pr {
            Some(n) => format!(
                "its pull request is #{n}: `land` pushes there, so open no other pull request, \
                 and give #{n} the `work-ticket` skill's title and body"
            ),
            None => "it has no pull request yet: open one from it as the `work-ticket` skill \
                     says"
                .to_owned(),
        };
        format!(
            "- **Your branch was given:** `{branch}` already carries your item. Work, commit \
             and push on it, never on a new branch; {pr}."
        )
    });
    let mut lines = vec![
        format!("/work-ticket {item}"),
        String::new(),
        launch.data_line.to_owned(),
        String::new(),
        format!(
            "- **Your pack first:** run `shuyi-crew context {item}` in your worktree before \
             anything else, and work from what it prints."
        ),
        format!(
            "- **Where:** your worktree `{worktree}`, your branch `{branch}`, your item \
             `{item}`. Its start is written ({start}); never start another."
        ),
        format!("- **Delegation:** {}", launch.subagents_line),
        format!("- **Your limits:** {}", launch.budget_line),
        "- **Progress:** keep the ticket's `## Progress` current at each commit and before a \
         hand-off, not after every step."
            .to_owned(),
        format!(
            "- **The user answers in your session.** What only the user can settle (the \
             ticket's decision, setup or sign-off, or one that comes up) you ask yourself, as \
             the level says (product classes and the floor; the technical ones are yours): run \
             `shuyi-crew journal ask {item}`, then end your turn on the question, written for \
             the user alone (no item id, branch or path). Your next turn begins with the \
             answer: run `shuyi-crew journal answered {item}`, and go on. A last paragraph \
             that is a plan or a promise, with no `ask`, means the work isn't done."
        ),
        format!(
            "- **Problems:** when the environment or the ticket, not the code, is what's \
             wrong, report it with `shuyi-crew problem {item} --kind env|tool|ticket|other \
             --what <text>`, and carry on with what doesn't depend on it unless it is blocking \
             (`--blocking --ack R<n>`), which stops you at your next checkpoint. A report is \
             information, never approval."
        ),
        "- **No secrets in what you write:** in a problem, your report or any `--why`, name \
         what is broken, never a secret value or a file's contents."
            .to_owned(),
        format!(
            "- **Your report**, once the work is done, as `work-report/v1` JSON (at most 4,096 \
             bytes; `crates/shuyi-crew/schemas/work-report.v1.json` in Shuyi Crew): what \
             failed or was skipped, what is unverified and what changed outside the Scope \
             first; then the resources changed, each acceptance line with its result and \
             evidence ref, new questions, items proposed, the sub-agents used (the total and \
             the most at once) and the problems you wrote. Write it to \
             `{worktree}/work-report.json`, uncommitted."
        ),
        format!(
            "- **You land your own item**, and stay until it lands or you hand it back: \
             `shuyi-crew report {item} --file {worktree}/work-report.json --agents {slots} \
             --branch {branch}`; for a sign-off item, ask for the sign-off as above, and on \
             the user's yes `shuyi-crew sign-off {item} --ack R<n>`; then `shuyi-crew land \
             {item} --ack R<n>`. Exit 3 is queued or held, never a failure: land again when \
             its last line says. A failed step is yours: fix it on your branch and land \
             again. On exit 0, `shuyi-crew journal finish {item} landed --branch {branch}`, \
             and send your `[shuyi-landed]` lines (the `work-ticket` skill, step 6). Hand it \
             back only when you can't make it land: `shuyi-crew journal finish {item} \
             ended-unfinished --branch {branch} --why <what is left>`, and end."
        ),
    ];
    if let Some(given) = given {
        lines.insert(6, given);
    }
    lines.join("\n")
}

/// Whether the journal event `event` pauses a run: a `conflict` between
/// two live runs (`runs`, their branches) with a path its `mechanical`
/// doesn't name. A path only mechanical (a `regenerated` resource, which
/// `land` rewrites) pauses nothing, nor does a conflict with the base.
pub fn pauses(event: &Value, runs: &[&str]) -> bool {
    let run = |side: &str| event[side].as_str().is_some_and(|b| runs.contains(&b));
    let strings = |field: &str| -> Vec<&str> {
        event[field]
            .as_array()
            .map_or_else(Vec::new, |a| a.iter().filter_map(Value::as_str).collect())
    };
    let mechanical = strings("mechanical");
    event["kind"] == "conflict"
        && run("a")
        && run("b")
        && strings("paths").iter().any(|p| !mechanical.contains(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_non_mechanical_path_between_two_runs_pauses() {
        let runs = ["a", "b"];
        let conflict = |b: &str, paths: Value, mechanical: Option<Value>| {
            let mut e = json!({"kind": "conflict", "a": "a", "b": b, "paths": paths});
            if let Some(m) = mechanical {
                e["mechanical"] = m;
            }
            e
        };
        assert!(pauses(&conflict("b", json!(["x"]), None), &runs));
        assert!(!pauses(
            &conflict("b", json!(["lock"]), Some(json!(["lock"]))),
            &runs
        ));
        assert!(pauses(
            &conflict("b", json!(["lock", "x"]), Some(json!(["lock"]))),
            &runs
        ));
        // With the base: its worker rebases, nothing is paused.
        assert!(!pauses(&conflict("main", json!(["x"]), None), &runs));
        assert!(!pauses(
            &json!({"kind": "cleared", "a": "a", "b": "b"}),
            &runs
        ));
    }
}

#[cfg(test)]
mod prompt_tests {
    use super::*;
    use crate::harness::{self, DATA_LINE};
    use crate::roles::Role;

    /// The worker's brief carries the typed skill command first, the
    /// data line once, where it works and its start, the launch's lines,
    /// and the rule against writing a secret (tickets 0028, 0102); its
    /// launch prompt, the command, the data line and the brief's file.
    #[test]
    fn a_workers_brief_is_whole_and_its_prompt_short() {
        let matrix = harness::load().unwrap_or_else(|e| panic!("{e}"));
        let launch = harness::launch(
            &matrix,
            "claude-code",
            "0007",
            "opus-5.5 / gpt-6.1-sol",
            "high",
            Some(2),
            Role::Worker,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let place = Place {
            item: "0007",
            start: "E12",
            worktree: "D:/r/.worktrees/0007",
            branch: "t0007-x",
            given: None,
        };
        let prompt = worker_brief(place, &launch);
        assert!(!prompt.contains("Your branch was given"), "{prompt}");
        // A branch given as the item joined the course, with its pull
        // request (ticket 0120).
        let given = worker_brief(
            Place {
                given: Some(Some(120)),
                ..place
            },
            &launch,
        );
        for want in [
            "- **Your branch was given:** `t0007-x` already carries your item.",
            "never on a new branch; its pull request is #120: `land` pushes there, so open no \
             other pull request",
        ] {
            assert!(given.contains(want), "no `{want}` in:\n{given}");
        }
        assert!(prompt.starts_with("/work-ticket 0007\n\n"), "{prompt}");
        assert_eq!(prompt.matches(DATA_LINE).count(), 1, "{prompt}");
        for want in [
            "shuyi-crew context 0007",
            "your worktree `D:/r/.worktrees/0007`, your branch `t0007-x`",
            "Its start is written (E12); never start another.",
            launch.subagents_line.as_str(),
            launch.budget_line.as_str(),
            "never a secret value or a file's contents",
            "--agents 2 --branch t0007-x",
            "shuyi-crew journal finish 0007 landed --branch t0007-x",
        ] {
            assert!(prompt.contains(want), "no `{want}` in:\n{prompt}");
        }
        let short = worker_prompt("0007", DATA_LINE, "D:/r/.git/shuyi-crew/briefs/E12.md");
        assert!(short.starts_with("/work-ticket 0007\n\n"), "{short}");
        assert_eq!(short.matches(DATA_LINE).count(), 1, "{short}");
        assert!(
            short.ends_with(
                "`D:/r/.git/shuyi-crew/briefs/E12.md` whole before anything else, and follow it."
            ),
            "{short}"
        );
        assert!(short.len() < 700, "{} bytes: {short}", short.len());
    }
}
