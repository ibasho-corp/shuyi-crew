//! `cargo xtask tickets wait-landed` (ticket 0076) over a fake `git` and
//! `gh`: `fixtures/wait/` holds `origin/main`'s tickets and the pull
//! requests before and after 0045 merged and 0067 was closed unmerged,
//! which the fake answers from the third poll on. The clock is fake too,
//! so nothing sleeps.

use std::cell::{Cell, RefCell};
use std::path::{Path, PathBuf};
use std::time::Duration;

use xtask::tickets::sessions::{Ran, Runner};
use xtask::tickets::wait::{self, Clock, Options, SCHEMA, State};

const ROOT: &str = "D:/crew";

fn fixture(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/wait")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Answers as this repository would, the PRs turning on poll `turns_on`.
struct Fake {
    turns_on: u32,
    fetches: Cell<u32>,
    ran: RefCell<Vec<String>>,
}

impl Fake {
    fn turning_on(poll: u32) -> Self {
        Self {
            turns_on: poll,
            fetches: Cell::new(0),
            ran: RefCell::new(Vec::new()),
        }
    }

    fn after(&self) -> bool {
        self.fetches.get() >= self.turns_on
    }
}

impl Runner for Fake {
    fn run(&self, dir: &Path, program: &str, args: &[&str]) -> Result<Ran, String> {
        assert_eq!(dir, Path::new(ROOT));
        let command = format!("{program} {}", args.join(" "));
        self.ran.borrow_mut().push(command.clone());
        let ok = |stdout: String| Ran {
            ok: true,
            code: Some(0),
            stdout,
            stderr: String::new(),
        };
        let pick = |before: &str, after: &str| fixture(if self.after() { after } else { before });
        Ok(if command == "git fetch --quiet origin main" {
            self.fetches.set(self.fetches.get() + 1);
            ok(String::new())
        } else if command.starts_with("git ls-tree -r --name-only origin/main") {
            ok(pick("main-before.txt", "main-after.txt"))
        } else if command == "git remote get-url origin" {
            ok("https://github.com/ibasho-corp/shuyi-crew.git\n".to_owned())
        } else if command.starts_with("gh api --paginate repos/ibasho-corp/shuyi-crew/pulls") {
            ok(pick("prs-before.jsonl", "prs-after.jsonl"))
        } else {
            Ran {
                ok: false,
                code: Some(1),
                stdout: String::new(),
                stderr: format!("not faked: {command}"),
            }
        })
    }
}

#[derive(Default)]
struct FakeClock {
    now: Cell<Duration>,
}

impl Clock for FakeClock {
    fn now(&self) -> Duration {
        self.now.get()
    }

    fn sleep(&self, span: Duration) {
        self.now.set(self.now.get() + span);
    }
}

fn run(args: &[&str], fake: &Fake, clock: &FakeClock) -> wait::Outcome {
    let options = Options::parse(args).unwrap_or_else(|e| panic!("{e}"));
    wait::wait_landed(&PathBuf::from(ROOT), &options, fake, clock, &mut |w| {
        panic!("no poll fails here: {w}")
    })
}

#[test]
fn a_pr_that_merges_on_the_third_poll_exits_0_after_three_polls() {
    let fake = Fake::turning_on(3);
    let clock = FakeClock::default();
    let out = run(&["0045", "0067"], &fake, &clock);
    assert_eq!(out.code, 0);
    assert_eq!(out.polls, 3);
    assert_eq!(fake.fetches.get(), 3, "each poll fetches: {:?}", fake.ran);
    assert_eq!(clock.now(), Duration::from_secs(240), "two default pauses");
    assert_eq!(
        out.render(false),
        "0045 landed: in tickets/done/ on origin/main, PR #75 merged \
         a497e113229a19b9f64aa959aa0db12a2ea49b14\n\
         0067 dropped: PR #80 closed unmerged, and no open PR on its branch\n"
    );
}

#[test]
fn an_open_pr_keeps_it_waiting_until_the_timeout() {
    let fake = Fake::turning_on(u32::MAX);
    let clock = FakeClock::default();
    let out = run(&["0045", "--timeout", "600"], &fake, &clock);
    assert_eq!(out.code, wait::EXIT_TIMEOUT);
    assert_eq!(out.polls, 6, "at 0, 120, 240, 360, 480 and 600 s");
    assert_eq!(out.tickets[0].state, State::Waiting);
    assert_eq!(out.render(false), "0045 waiting: PR #75 open\n");
}

#[test]
fn a_ticket_already_landed_returns_on_the_first_poll() {
    let fake = Fake::turning_on(u32::MAX);
    let out = run(&["0044"], &fake, &FakeClock::default());
    assert_eq!((out.code, out.polls), (0, 1));
    assert_eq!(out.tickets[0].state, State::Landed);
}

#[test]
fn the_pr_that_wrote_a_ticket_is_not_its_landing() {
    // #70 (`Ticket 0076: …`) merged; 0076 itself has no PR yet.
    let fake = Fake::turning_on(u32::MAX);
    let out = run(&["0076", "--timeout", "0"], &fake, &FakeClock::default());
    assert_eq!(out.code, wait::EXIT_TIMEOUT);
    assert_eq!(out.render(false), "0076 waiting: no PR yet\n");
}

#[test]
fn json_names_each_ticket_its_state_its_pr_and_merge_commit() {
    let fake = Fake::turning_on(1);
    let out = run(&["0045", "0067", "--json"], &fake, &FakeClock::default());
    let value: serde_json::Value =
        serde_json::from_str(&out.render(true)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        value,
        serde_json::json!({
            "schema": SCHEMA,
            "tickets": [
                {
                    "id": "0045", "state": "landed", "pr": 75,
                    "merge_commit": "a497e113229a19b9f64aa959aa0db12a2ea49b14",
                    "why": "in tickets/done/ on origin/main, PR #75 merged a497e113229a19b9f64aa959aa0db12a2ea49b14"
                },
                {
                    "id": "0067", "state": "dropped", "pr": 80, "merge_commit": null,
                    "why": "PR #80 closed unmerged, and no open PR on its branch"
                }
            ]
        })
    );
}

#[test]
fn an_interval_below_thirty_seconds_is_refused() {
    let err = Options::parse(&["0045", "--interval", "10"]).err();
    assert!(err.is_some_and(|e| e.contains("below 30 s")));
}
