use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::*;
use crate::tickets::sessions::Ran;

fn pr(number: u32, branch: &str, state: PrState, title: &str) -> LandPr {
    LandPr {
        number,
        branch: branch.to_owned(),
        state,
        merge_commit: (state == PrState::Merged).then(|| format!("sha{number}")),
        title: title.to_owned(),
    }
}

// -- The rule, one case a state --

#[test]
fn a_ticket_in_done_on_main_has_landed_with_its_merged_pr() {
    let prs = [pr(75, "t0045-pane", PrState::Merged, "[0045] The pane")];
    let s = settle("0045", true, &prs);
    assert_eq!(s.state, State::Landed);
    assert_eq!(s.pr, Some(75));
    assert_eq!(s.merge_commit.as_deref(), Some("sha75"));
    assert_eq!(
        s.line(),
        "0045 landed: in tickets/done/ on origin/main, PR #75 merged sha75"
    );
}

#[test]
fn a_ticket_in_done_on_main_with_no_pr_read_has_landed() {
    let s = settle("0045", true, &[]);
    assert_eq!(s.state, State::Landed);
    assert_eq!(s.pr, None);
    assert_eq!(s.why, "in tickets/done/ on origin/main");
}

#[test]
fn a_merged_pr_has_landed_before_its_done_file_is_fetched() {
    let prs = [pr(80, "t0067-search", PrState::Merged, "[0067] Search")];
    let s = settle("0067", false, &prs);
    assert_eq!(s.state, State::Landed);
    assert_eq!(s.merge_commit.as_deref(), Some("sha80"));
    assert!(
        s.why.contains("not on the fetched origin/main yet"),
        "{s:?}"
    );
}

#[test]
fn an_open_pr_keeps_it_waiting() {
    let prs = [pr(81, "t0071-changelog", PrState::Open, "[0071] Changelog")];
    let s = settle("0071", false, &prs);
    assert_eq!((s.state, s.pr), (State::Waiting, Some(81)));
    assert_eq!(s.why, "PR #81 open");
}

#[test]
fn no_pr_yet_keeps_it_waiting() {
    let s = settle("0071", false, &[]);
    assert_eq!((s.state, s.pr), (State::Waiting, None));
}

#[test]
fn a_pr_closed_unmerged_drops_it() {
    let prs = [pr(
        82,
        "t0071-changelog",
        PrState::Closed,
        "[0071] Changelog",
    )];
    let s = settle("0071", false, &prs);
    assert_eq!((s.state, s.pr), (State::Dropped, Some(82)));
    assert_eq!(s.merge_commit, None);
}

#[test]
fn a_closed_pr_with_another_open_on_its_branch_keeps_it_waiting() {
    let prs = [
        pr(82, "t0071-changelog", PrState::Closed, "[0071] Changelog"),
        pr(83, "t0071-changelog", PrState::Open, "Changelog, again"),
    ];
    let s = settle("0071", false, &prs);
    assert_eq!((s.state, s.pr), (State::Waiting, Some(83)));
}

#[test]
fn the_pr_that_wrote_the_ticket_is_not_its_work() {
    // PR #70 wrote ticket 0076, and merged: 0076 hasn't landed.
    let prs = [pr(
        70,
        "claude/overlapping-start-wait",
        PrState::Merged,
        "Ticket 0076: An overlapping start waits",
    )];
    let s = settle("0076", false, &prs);
    assert_eq!((s.state, s.pr), (State::Waiting, None));
}

#[test]
fn a_harness_prefixed_branch_is_the_tickets() {
    let prs = [pr(9, "claude/t0076-wait", PrState::Merged, "Wait")];
    assert_eq!(settle("0076", false, &prs).state, State::Landed);
}

#[test]
fn a_merge_commit_counts_only_for_a_merged_pr() {
    let lines = concat!(
        r#"{"number":1,"branch":"t0001-a","repo":"o/r","state":"open","merged":false,"merge_commit":"test","title":"[0001] A"}"#,
        "\n",
        r#"{"number":2,"branch":"t0002-b","repo":"fork/r","state":"closed","merged":true,"merge_commit":"abc","title":"[0002] B"}"#,
        "\n",
    );
    let prs = parse_prs(lines, "o/r").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(prs[0].merge_commit, None);
    assert_eq!(prs[1].merge_commit.as_deref(), Some("abc"));
    assert_eq!(
        prs[1].branch, "",
        "a fork's branch is not this repository's"
    );
}

// -- The arguments --

#[test]
fn the_interval_floor_refuses_less_than_thirty_seconds() {
    let err = Options::parse(&["0045", "--interval", "29"]).err();
    assert_eq!(
        err.as_deref(),
        Some("--interval 29 is below 30 s: one poll every 30 s at most")
    );
    let ok = Options::parse(&["0045", "--interval", "30"]).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(ok.interval, 30);
}

#[test]
fn the_arguments_default_and_dedupe() {
    let o = Options::parse(&["0045", "0067", "0045", "--json", "--timeout", "600"])
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(o.ids, ["0045", "0067"]);
    assert_eq!(o.interval, DEFAULT_INTERVAL);
    assert_eq!(o.timeout, Some(600));
    assert!(o.json);
    assert!(Options::parse(&[]).is_err());
    assert!(Options::parse(&["45"]).is_err());
    assert!(Options::parse(&["0045", "--timeout"]).is_err());
}

// -- The loop, over a fake clock --

/// A clock that moves only when slept.
#[derive(Default)]
struct FakeClock {
    now: Cell<Duration>,
    slept: RefCell<Vec<u64>>,
}

impl Clock for FakeClock {
    fn now(&self) -> Duration {
        self.now.get()
    }

    fn sleep(&self, span: Duration) {
        self.slept.borrow_mut().push(span.as_secs());
        self.now.set(self.now.get() + span);
    }
}

/// `git` and `gh` answering `prs` on every poll, or failing every one.
struct Fixed {
    prs: Option<&'static str>,
}

impl Runner for Fixed {
    fn run(&self, _dir: &Path, program: &str, args: &[&str]) -> Result<Ran, String> {
        let ok = |stdout: &str| Ran {
            ok: true,
            stdout: stdout.to_owned(),
            stderr: String::new(),
        };
        let Some(prs) = self.prs else {
            return Ok(Ran {
                ok: false,
                stdout: String::new(),
                stderr: "Could not resolve host: github.com".to_owned(),
            });
        };
        Ok(match (program, args.first().copied()) {
            ("git", Some("remote")) => ok("https://github.com/o/r.git\n"),
            ("gh", _) => ok(prs),
            _ => ok("tickets/open/0071-changelog.md\n"),
        })
    }
}

const OPEN: &str = r#"{"number":81,"branch":"t0071-changelog","repo":"o/r","state":"open","merged":false,"merge_commit":null,"title":"[0071] Changelog"}"#;

fn root() -> PathBuf {
    PathBuf::from("D:/crew")
}

#[test]
fn the_timeout_exits_4_on_the_fake_clock_and_never_overshoots() {
    let clock = FakeClock::default();
    let options = Options::parse(&["0071", "--interval", "120", "--timeout", "300"])
        .unwrap_or_else(|e| panic!("{e}"));
    let out = wait_landed(
        &root(),
        &options,
        &Fixed { prs: Some(OPEN) },
        &clock,
        &mut |w| panic!("{w}"),
    );
    assert_eq!(out.code, EXIT_TIMEOUT);
    assert_eq!(out.polls, 4, "at 0, 120, 240 and 300 s");
    assert_eq!(*clock.slept.borrow(), [120, 120, 60]);
    assert_eq!(out.tickets[0].state, State::Waiting);
    assert_eq!(out.render(false), "0071 waiting: PR #81 open\n");
}

#[test]
fn three_failed_polls_in_a_row_are_unknown_exit_3() {
    let clock = FakeClock::default();
    let options = Options::parse(&["0071"]).unwrap_or_else(|e| panic!("{e}"));
    let mut warnings = Vec::new();
    let out = wait_landed(&root(), &options, &Fixed { prs: None }, &clock, &mut |w| {
        warnings.push(w.to_owned());
    });
    assert_eq!(out.code, EXIT_UNKNOWN);
    assert_eq!(out.polls, 3);
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    assert_eq!(out.tickets[0].state, State::Unknown);
    assert!(
        out.tickets[0]
            .why
            .contains("Could not resolve host: github.com"),
        "{:?}",
        out.tickets[0]
    );
}
