//! `cargo xtask tickets sessions` (ticket 0066) over this repository's
//! shape, through both halves of the rule 0065 copied: the harness's
//! session list `fixtures/sessions/sessions.json` placed by Shuyi Crew's
//! `announce` among this repository's worktrees, this command's answer
//! read with `git` and `gh` faked over the ticket folder
//! `fixtures/sessions/tickets` as `origin/main`'s, and Shuyi Crew's
//! verdict. One session a reason, one told on its own branch, one on its
//! worktree's, one by its title. Then the `work-ticket` skill: it
//! announces through the step Shuyi Crew vends, and 0065's copy is gone.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use shuyi_crew::announce::{self, Reason, Repository, Session, SessionsV1, Verdicts};
use xtask::tickets::sessions::{self, Ran, Runner};

/// This repository's main worktree in the fake.
const ROOT: &str = "D:/crew";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/sessions")
}

/// `git ls-tree -r --name-only origin/main -- tickets/open tickets/done`,
/// read from the fixture's folder.
fn tree() -> String {
    let mut lines = Vec::new();
    for folder in ["open", "done"] {
        let dir = fixture().join("tickets").join(folder);
        let entries = std::fs::read_dir(&dir).unwrap_or_else(|e| panic!("{e}"));
        for entry in entries {
            let entry = entry.unwrap_or_else(|e| panic!("{e}"));
            let name = entry.file_name().to_string_lossy().into_owned();
            lines.push(format!("tickets/{folder}/{name}"));
        }
    }
    lines.sort();
    lines.join("\n") + "\n"
}

/// The worktrees: the main one, and one per session that has its own, each
/// on its branch. `renamed` is on `t0002-peers` though the harness still
/// calls it by its first name.
const WORKTREES: &[(&str, &str)] = &[
    ("D:/crew", "main"),
    ("D:/crew/.claude/worktrees/me-6fe8e9", "t0065-announce"),
    ("D:/crew/.claude/worktrees/open-1a2b3c", "t0001-announce"),
    ("D:/crew/.claude/worktrees/renamed-4d5e6f", "t0002-peers"),
    (
        "D:/crew/.claude/worktrees/none-0d0e0f",
        "claude/none-0d0e0f",
    ),
    ("D:/crew/.claude/worktrees/done-111111", "t0003-done"),
    ("D:/crew/.claude/worktrees/merged-222222", "t0004-merged"),
];

/// This repository as Shuyi Crew reads it, from `git worktree list
/// --porcelain`.
fn repository() -> Repository {
    let mut porcelain = String::new();
    for (w, b) in WORKTREES {
        let _ = write!(
            porcelain,
            "worktree {w}\nHEAD 0123\nbranch refs/heads/{b}\n\n"
        );
    }
    let (worktrees, branches) = announce::parse_worktrees(&porcelain);
    Repository {
        name: "ibasho-corp/shuyi-crew".to_owned(),
        worktrees,
        branches,
        ..Repository::default()
    }
}

/// `gh api`'s lines: 0002's PR open, 0004's merged.
const PRS: &str = r#"{"number":12,"branch":"t0002-peers","repo":"ibasho-corp/shuyi-crew","state":"open","merged":false,"title":"[0002] Port the peers rule"}
{"number":10,"branch":"t0004-merged","repo":"ibasho-corp/shuyi-crew","state":"closed","merged":true,"title":"[0004] A ticket whose PR merged"}
"#;

/// Answers `git` and `gh` as this repository would; `gh` fails when
/// `gh_fails`.
struct Fake {
    gh_fails: bool,
}

impl Runner for Fake {
    fn run(&self, dir: &Path, program: &str, args: &[&str]) -> Result<Ran, String> {
        let command = format!("{program} {}", args.join(" "));
        let ok = |stdout: String| Ran {
            ok: true,
            code: Some(0),
            stdout,
            stderr: String::new(),
        };
        let failed = |stderr: &str| Ran {
            ok: false,
            code: Some(1),
            stdout: String::new(),
            stderr: stderr.to_owned(),
        };
        assert_eq!(dir, Path::new(ROOT), "{command} ran in {}", dir.display());
        Ok(
            if command.starts_with("git ls-tree -r --name-only origin/main") {
                ok(tree())
            } else if command == "git remote get-url origin" {
                ok("https://github.com/ibasho-corp/shuyi-crew.git\n".to_owned())
            } else if command.starts_with("gh api --paginate repos/ibasho-corp/shuyi-crew/pulls") {
                if self.gh_fails {
                    failed("HTTP 401: Bad credentials")
                } else {
                    ok(PRS.to_owned())
                }
            } else {
                failed(&format!("not faked: {command}"))
            },
        )
    }
}

fn sessions_list() -> Vec<Session> {
    let text =
        std::fs::read_to_string(fixture().join("sessions.json")).unwrap_or_else(|e| panic!("{e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"))
}

/// The verdicts on the fixture's list, `--me local_me`, and the command's
/// warnings.
fn verdicts(fake: &Fake) -> (Verdicts, Vec<String>) {
    let list = sessions_list();
    let repositories = [repository()];
    let asked = announce::queries(&list, &repositories, Some("local_me"));
    let input = serde_json::to_string(&SessionsV1 {
        schema: announce::SESSIONS_SCHEMA.to_owned(),
        sessions: asked[0].clone(),
    })
    .unwrap_or_else(|e| panic!("{e}"));
    let (out, warnings) =
        sessions::run(Path::new(ROOT), &input, fake).unwrap_or_else(|e| panic!("{e}"));
    let value: serde_json::Value =
        serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}\n{out}"));
    let rows: BTreeMap<_, _> = announce::read_answer(&value).unwrap_or_else(|e| panic!("{e}"));
    let v = announce::eligible(&list, &repositories, Some("local_me"), &[Ok(rows)]);
    (v, warnings)
}

/// Each `address: why` told, or left out for `reason`.
fn lines(v: &Verdicts, reason: Option<Reason>) -> Vec<String> {
    match reason {
        None => v
            .tell
            .iter()
            .map(|l| format!("{}: {}", l.address, l.why))
            .collect(),
        Some(reason) => v
            .left_out
            .iter()
            .filter(|l| l.reason == reason)
            .map(|l| format!("{}: {}", l.line.address, l.line.why))
            .collect(),
    }
}

#[test]
fn the_fixture_tells_the_open_tickets_and_says_why_each_other_is_left_out() {
    let (v, warnings) = verdicts(&Fake { gh_fails: false });
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        lines(&v, None),
        [
            "local_open: ticket 0001 is open, no PR yet",
            "local_titled: ticket 0005 is open, no PR yet",
            "local_renamed: ticket 0002 is open, PR #12 open",
        ],
        "{v:#?}"
    );
    assert_eq!(
        lines(&v, Some(Reason::AnotherRepository)),
        [
            r"local_engine: D:\shuyi-engine\.claude\worktrees\journal-0a0b0c is in no worktree of this repository or a listed one"
        ]
    );
    assert_eq!(
        lines(&v, Some(Reason::NoItem)),
        [
            "local_none: its branch, its pull requests and its title name no ticket of this repository"
        ]
    );
    assert_eq!(
        lines(&v, Some(Reason::Done)),
        [
            "local_done: ticket 0003 is in tickets/done/ on origin/main",
            "local_merged: its PR #10 is merged",
        ]
    );
    assert_eq!(
        lines(&v, Some(Reason::Itself)),
        ["local_me: this session (--me)"]
    );
    let unknown: Vec<String> = v
        .unknown
        .iter()
        .map(|l| format!("{}: {}", l.address, l.why))
        .collect();
    assert_eq!(unknown, ["local_nowhere: no cwd"]);
}

#[test]
fn gh_failing_tells_no_open_ticket_and_says_so() {
    let (v, warnings) = verdicts(&Fake { gh_fails: true });
    assert!(lines(&v, None).is_empty(), "{v:#?}");
    // A done ticket needs no PR to be left out; an open one does.
    assert_eq!(
        lines(&v, Some(Reason::Done)),
        ["local_done: ticket 0003 is in tickets/done/ on origin/main"]
    );
    assert!(
        v.unknown.iter().any(|l| l.address == "local_open"
            && l.why == "ticket 0001 is open, and the pull requests were not read"),
        "{v:#?}"
    );
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("Bad credentials"), "{warnings:?}");
}

/// This repository's `shuyi-crew.ron` names the command, so `announce`
/// asks it.
#[test]
fn this_repositorys_shuyi_crew_ron_names_tickets_sessions() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../shuyi-crew.ron");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        text.contains(r#"sessions: Some("cargo xtask tickets sessions"),"#),
        "{text}"
    );
}

/// The `work-ticket` skill announces through the step Shuyi Crew vends
/// (`shuyi-crew announce --step`), before the first edit and through the
/// ticket, and 0065's copy of the engine's step is gone: no
/// `tickets peers`, no interim text.
#[test]
fn work_ticket_announces_through_the_vended_step_and_holds_no_copy() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.claude/skills/work-ticket/SKILL.md");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    for want in [
        "**Tell the other sessions**",
        "shuyi-crew announce --step",
        "before the first edit",
        "**Keep the other sessions told**",
        "`Coordinated:`",
    ] {
        assert!(flat.contains(want), "{} lacks `{want}`", path.display());
    }
    for gone in [
        "tickets peers",
        "interim copy",
        "[shuyi-intent] 0065",
        // The announce step's replies. 0076's wait has replies of its own
        // (`waits for yours to land`, `ack waits`), which are no copy.
        "me too:",
        "tell me <what>",
        "concern <what>",
        "list_sessions",
        "codex queue",
    ] {
        assert!(
            !flat.contains(gone),
            "{} still holds `{gone}`: the step is Shuyi Crew's",
            path.display()
        );
    }
}
