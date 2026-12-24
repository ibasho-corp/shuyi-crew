use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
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
        left_open: BTreeSet::new(),
        unread: false,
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

// Ticket 0215: the pull request that only added the ticket's file, from the
// branch it is then worked on.
#[test]
fn a_merge_that_left_the_ticket_open_has_not_landed_it() {
    let added = LandPr {
        left_open: ["0211".to_owned()].into(),
        ..pr(171, "t0211-side", PrState::Merged, "[0211] Side by side")
    };
    let s = settle("0211", false, std::slice::from_ref(&added));
    assert_eq!((s.state, s.pr), (State::Waiting, None));
    assert!(s.why.contains("PR #171 merged with the ticket still open"));

    let unread = LandPr {
        unread: true,
        ..pr(172, "t0211-side", PrState::Merged, "[0211] Side by side")
    };
    let s = settle("0211", false, &[unread]);
    assert_eq!((s.state, s.pr), (State::Waiting, None));
    assert!(s.why.contains("isn't on the fetched main"), "{s:?}");

    let work = |state| pr(180, "t0211-side", state, "[0211] Side by side");
    let s = settle("0211", false, &[added.clone(), work(PrState::Open)]);
    assert_eq!((s.state, s.pr), (State::Waiting, Some(180)));
    let s = settle("0211", false, &[added.clone(), work(PrState::Merged)]);
    assert_eq!((s.state, s.pr), (State::Landed, Some(180)));
    let s = settle("0211", false, &[added, work(PrState::Closed)]);
    assert_eq!((s.state, s.pr), (State::Dropped, Some(180)));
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
            code: Some(0),
            stdout: stdout.to_owned(),
            stderr: String::new(),
        };
        let Some(prs) = self.prs else {
            return Ok(Ran {
                ok: false,
                code: Some(1),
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

// `git` has 0071 in `tickets/open/` at every commit, the merge's too.
#[test]
fn the_poll_reads_whether_a_merge_left_the_ticket_open() {
    let merged = r#"{"number":81,"branch":"t0071-changelog","repo":"o/r","state":"closed","merged":true,"merge_commit":"abc","title":"[0071] Changelog"}"#;
    let options = Options::parse(&["0071", "--timeout", "30"]).unwrap_or_else(|e| panic!("{e}"));
    let gh = Fixed { prs: Some(merged) };
    let out = wait_landed(&root(), &options, &gh, &FakeClock::default(), &mut |w| {
        panic!("{w}");
    });
    assert_eq!(out.code, EXIT_TIMEOUT);
    assert_eq!(out.tickets[0].state, State::Waiting);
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

// -- `watch-own` (ticket 0113), over a scripted `gh` --

/// `git` answering as [`Fixed`] does, and `gh` answering from scripts:
/// `api` takes the next of `prs` (the last one again once alone),
/// `event listen` and `pr view` the next of their queues.
struct Script {
    prs: RefCell<Vec<&'static str>>,
    events: RefCell<Vec<Ran>>,
    views: RefCell<Vec<&'static str>>,
    calls: RefCell<Vec<String>>,
}

fn ok(stdout: &str) -> Ran {
    Ran {
        ok: true,
        code: Some(0),
        stdout: stdout.to_owned(),
        stderr: String::new(),
    }
}

fn fail(stderr: &str) -> Ran {
    Ran {
        ok: false,
        code: Some(1),
        stdout: String::new(),
        stderr: stderr.to_owned(),
    }
}

fn script(prs: &[&'static str], events: Vec<Ran>, views: &[&'static str]) -> Script {
    Script {
        prs: RefCell::new(prs.to_vec()),
        events: RefCell::new(events),
        views: RefCell::new(views.to_vec()),
        calls: RefCell::new(Vec::new()),
    }
}

fn next<T: Clone>(queue: &RefCell<Vec<T>>, what: &str) -> T {
    let mut queue = queue.borrow_mut();
    match queue.len() {
        0 => panic!("no {what} scripted"),
        1 => queue[0].clone(),
        _ => queue.remove(0),
    }
}

impl Runner for Script {
    fn run(&self, _dir: &Path, program: &str, args: &[&str]) -> Result<Ran, String> {
        self.calls
            .borrow_mut()
            .push(format!("{program} {}", args.join(" ")));
        Ok(match (program, args.first().copied()) {
            ("git", Some("remote")) => ok("https://github.com/o/r.git\n"),
            // The merge moved the ticket out of `tickets/open/`.
            ("git", Some("ls-tree")) if args.iter().any(|a| ["def456", "abc123"].contains(a)) => {
                ok("")
            }
            ("git", _) => ok("tickets/open/0113-quiet.md\n"),
            ("gh", Some("api")) => {
                let prs = next(&self.prs, "PR list");
                if prs == "fail" {
                    fail("Could not resolve host: github.com")
                } else {
                    ok(prs)
                }
            }
            ("gh", Some("event")) => {
                let mut events = self.events.borrow_mut();
                assert!(!events.is_empty(), "an unscripted `gh event listen`");
                events.remove(0)
            }
            ("gh", Some("pr")) => ok(next(&self.views, "PR view")),
            other => panic!("an unscripted call {other:?}"),
        })
    }
}

impl Script {
    fn count(&self, prefix: &str) -> usize {
        self.calls
            .borrow()
            .iter()
            .filter(|c| c.starts_with(prefix))
            .count()
    }
}

const OWN_OPEN: &str = r#"{"number":120,"branch":"t0113-quiet","repo":"o/r","state":"open","merged":false,"merge_commit":null,"title":"[0113] Quiet"}"#;
const OWN_MERGED: &str = r#"{"number":120,"branch":"t0113-quiet","repo":"o/r","state":"closed","merged":true,"merge_commit":"def456","title":"[0113] Quiet"}"#;
const VIEW_MERGED: &str = r#"{"state":"MERGED","mergeCommit":{"oid":"abc123"}}"#;
const VIEW_CLOSED: &str = r#"{"state":"CLOSED","mergeCommit":null}"#;
const VIEW_OPEN: &str = r#"{"state":"OPEN","mergeCommit":null}"#;
const NO_EVENT: &str = "unknown command \"event\" for \"gh\"\n\nDid you mean this?\n\tapi";

fn watch(gh: &Script, clock: &FakeClock) -> (Watched, Vec<String>) {
    let options = WatchOptions::parse(&["0113"]).unwrap_or_else(|e| panic!("{e}"));
    let mut warnings = Vec::new();
    let out = watch_own(&root(), &options, gh, clock, &mut |w| {
        warnings.push(w.to_owned());
    });
    (out, warnings)
}

#[test]
fn watch_own_waits_on_the_event_then_prints_landed_and_the_merge_commit() {
    let gh = script(&[OWN_OPEN], vec![ok("")], &[VIEW_MERGED]);
    let clock = FakeClock::default();
    let (out, warnings) = watch(&gh, &clock);
    assert_eq!(out, Watched::Landed(Some("abc123".to_owned())));
    assert_eq!((out.line().as_str(), out.code()), ("landed abc123", 0));
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(clock.slept.borrow().is_empty(), "it never polls");
    assert!(
        gh.calls.borrow().iter().any(|c| c
            == "gh event listen --resource https://github.com/o/r/pull/120 --event \
                com.github.pull_request.state.changed.v1 --timeout 900s"),
        "{:?}",
        gh.calls.borrow()
    );
    assert_eq!(
        gh.count("gh pr view 120 --repo o/r --json state,mergeCommit"),
        1
    );
}

#[test]
fn watch_own_reads_the_state_again_when_a_listen_times_out() {
    // A merge before the stream attached sends no event: the listen times
    // out (gh's exit 8), and the state read finds the merge.
    let timed_out = Ran {
        ok: false,
        code: Some(LISTEN_TIMED_OUT),
        stdout: String::new(),
        stderr: String::new(),
    };
    let gh = script(&[OWN_OPEN], vec![timed_out], &[VIEW_MERGED]);
    let (out, warnings) = watch(&gh, &FakeClock::default());
    assert_eq!(out.line(), "landed abc123");
    assert!(warnings.is_empty(), "a timeout is no failure: {warnings:?}");
}

// Ticket 0215: the event path asks what `settle` does.
#[test]
fn watch_own_is_unknown_for_a_merge_that_left_its_ticket_open() {
    let merged = r#"{"state":"MERGED","mergeCommit":{"oid":"left"}}"#;
    let gh = script(&[OWN_OPEN], vec![ok("")], &[merged]);
    let (out, _) = watch(&gh, &FakeClock::default());
    assert_eq!(out.code(), EXIT_UNKNOWN);
    assert!(out.line().contains("ticket 0113 still open"), "{out:?}");
}

#[test]
fn watch_own_is_unknown_for_a_merge_with_no_commit() {
    let merged = r#"{"state":"MERGED","mergeCommit":null}"#;
    let gh = script(&[OWN_OPEN], vec![ok(""), ok(""), ok("")], &[merged]);
    let (out, _) = watch(&gh, &FakeClock::default());
    assert_eq!(out.code(), EXIT_UNKNOWN);
    assert!(out.line().contains("no merge commit"), "{out:?}");
}

#[test]
fn watch_own_prints_dropped_for_a_pr_closed_unmerged() {
    let gh = script(&[OWN_OPEN], vec![ok("")], &[VIEW_CLOSED]);
    let (out, _) = watch(&gh, &FakeClock::default());
    assert_eq!((out.line().as_str(), out.code()), ("dropped", 0));
}

#[test]
fn watch_own_listens_again_on_a_change_that_is_neither() {
    let gh = script(&[OWN_OPEN], vec![ok(""), ok("")], &[VIEW_OPEN, VIEW_MERGED]);
    let clock = FakeClock::default();
    let (out, warnings) = watch(&gh, &clock);
    assert_eq!(out.line(), "landed abc123");
    assert_eq!(gh.count("gh event listen"), 2, "it listened again");
    assert_eq!(
        *clock.slept.borrow(),
        [MIN_INTERVAL],
        "an event at once waits out the floor"
    );
    assert_eq!(
        warnings,
        ["open: PR #120 is OPEN, listening again"],
        "{warnings:?}"
    );
}

#[test]
fn watch_own_without_event_listen_falls_back_to_polling() {
    let gh = script(&[OWN_OPEN, OWN_OPEN, OWN_MERGED], vec![fail(NO_EVENT)], &[]);
    let clock = FakeClock::default();
    let (out, warnings) = watch(&gh, &clock);
    assert_eq!(out.line(), "landed def456");
    assert_eq!(*clock.slept.borrow(), [DEFAULT_INTERVAL], "one poll waited");
    assert!(warnings[0].contains("no `event listen`"), "{warnings:?}");
    assert_eq!(gh.count("gh pr view"), 0);

    let gh = script(
        &[
            OWN_OPEN,
            OWN_OPEN,
            r#"{"number":120,"branch":"t0113-quiet","repo":"o/r","state":"closed","merged":false,"merge_commit":null,"title":"[0113] Quiet"}"#,
        ],
        vec![fail(NO_EVENT)],
        &[],
    );
    let (out, _) = watch(&gh, &FakeClock::default());
    assert_eq!(out.line(), "dropped");
}

#[test]
fn watch_own_answers_at_once_for_a_pr_already_merged() {
    let gh = script(&[OWN_MERGED], vec![], &[]);
    let (out, _) = watch(&gh, &FakeClock::default());
    assert_eq!(out.line(), "landed def456");
    assert_eq!(gh.count("gh event"), 0);
}

#[test]
fn watch_own_is_unknown_exit_3_when_gh_fails_three_times_in_a_row() {
    let gh = script(&["fail"], vec![], &[]);
    let clock = FakeClock::default();
    let (out, warnings) = watch(&gh, &clock);
    assert_eq!(out.code(), EXIT_UNKNOWN);
    assert!(
        out.line().starts_with("unknown: 3 tries in a row failed"),
        "{out:?}"
    );
    assert!(out.line().contains("Could not resolve host"), "{out:?}");
    assert_eq!(warnings.len(), 3);

    let listen_fails = fail("HTTP 502: Bad Gateway");
    let gh = script(
        &[OWN_OPEN],
        vec![listen_fails.clone(), listen_fails.clone(), listen_fails],
        &[],
    );
    let (out, _) = watch(&gh, &FakeClock::default());
    assert_eq!(out.code(), EXIT_UNKNOWN);
    assert!(
        out.line().contains("`gh event listen` failed: HTTP 502"),
        "{out:?}"
    );
}

#[test]
fn watch_own_without_a_pr_is_unknown() {
    let gh = script(&["\n"], vec![], &[]);
    let (out, _) = watch(&gh, &FakeClock::default());
    assert_eq!(out.code(), EXIT_UNKNOWN);
    assert!(out.line().contains("open it first"), "{out:?}");
}

#[test]
fn watch_own_takes_one_id() {
    let o = WatchOptions::parse(&["0113", "--interval", "900"]).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!((o.id.as_str(), o.interval), ("0113", 900));
    assert!(WatchOptions::parse(&[]).is_err());
    assert!(WatchOptions::parse(&["0113", "0114"]).is_err());
    assert!(WatchOptions::parse(&["0113", "--interval", "5"]).is_err());
}
