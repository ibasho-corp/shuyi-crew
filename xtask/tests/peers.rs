//! `cargo xtask tickets peers` (ticket 0065) over this repository's shape:
//! the session list `fixtures/peers/sessions.json` against the ticket
//! folder `fixtures/peers/tickets`, with `git` and `gh` answered by a fake
//! that lists that folder as `origin/main`'s tickets. One session a
//! reason, one told on its own branch, one told on its worktree's.

use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use serde_json::Value;
use xtask::tickets::peers::{self, Options, Ran, Runner};

/// This repository's main worktree in the fake.
const ROOT: &str = "D:/crew";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/peers")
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
            stdout,
            stderr: String::new(),
        };
        let failed = |stderr: &str| Ran {
            ok: false,
            stdout: String::new(),
            stderr: stderr.to_owned(),
        };
        assert_eq!(dir, Path::new(ROOT), "{command} ran in {}", dir.display());
        Ok(if command.starts_with("git worktree list --porcelain") {
            let mut list = String::new();
            for (w, b) in WORKTREES {
                let _ = write!(list, "worktree {w}\nHEAD 0123\nbranch refs/heads/{b}\n\n");
            }
            ok(list)
        } else if command.starts_with("git ls-tree -r --name-only origin/main") {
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
            // `git config --get-all shuyi-crew.peers.repository`: none
            // listed, as git says by exit 1.
            failed("")
        })
    }
}

fn sessions() -> String {
    std::fs::read_to_string(fixture().join("sessions.json")).unwrap_or_else(|e| panic!("{e}"))
}

fn report(fake: &Fake) -> (Value, Vec<String>) {
    let options = Options {
        me: Some("local_me".to_owned()),
        json: true,
        all_repositories: false,
    };
    let (out, warnings) =
        peers::run(Path::new(ROOT), &sessions(), &options, fake).unwrap_or_else(|e| panic!("{e}"));
    let report = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}\n{out}"));
    (report, warnings)
}

/// Each `address: why` of `list` (`tell`, `unknown`), or of `left_out`
/// under `reason`.
fn lines(report: &Value, list: &str, reason: Option<&str>) -> Vec<String> {
    report[list]
        .as_array()
        .unwrap_or_else(|| panic!("no {list} in {report}"))
        .iter()
        .filter(|l| reason.is_none_or(|r| l["reason"] == r))
        .map(|l| {
            let field = |k: &str| l[k].as_str().unwrap_or_default().to_owned();
            format!("{}: {}", field("address"), field("why"))
        })
        .collect()
}

#[test]
fn the_fixture_tells_the_open_tickets_and_says_why_each_other_is_left_out() {
    let (report, warnings) = report(&Fake { gh_fails: false });
    assert_eq!(
        lines(&report, "tell", None),
        [
            "local_open: ticket 0001 is open, no PR yet",
            "local_titled: ticket 0005 is open, no PR yet",
            "local_renamed: ticket 0002 is open, PR #12 open",
        ],
        "{report:#}"
    );
    let left = |reason| lines(&report, "left_out", Some(reason));
    assert_eq!(
        left("another-repository"),
        [
            r"local_engine: D:\shuyi-engine\.claude\worktrees\journal-0a0b0c is in no worktree of this repository or a listed one"
        ]
    );
    assert_eq!(
        left("no-ticket"),
        ["local_none: its branch, its PRs and its title name no ticket of its repository"]
    );
    assert_eq!(
        left("done"),
        [
            "local_done: ticket 0003 is in tickets/done/ on origin/main",
            "local_merged: its PR #10 is merged",
        ]
    );
    assert_eq!(left("itself"), ["local_me: this session (--me)"]);
    assert_eq!(lines(&report, "unknown", None), ["local_nowhere: no cwd"]);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("could not be placed"), "{warnings:?}");
}

#[test]
fn gh_failing_tells_no_open_ticket_and_says_so() {
    let (report, warnings) = report(&Fake { gh_fails: true });
    assert!(lines(&report, "tell", None).is_empty(), "{report:#}");
    // A done ticket needs no PR to be left out; an open one does.
    assert_eq!(
        lines(&report, "left_out", Some("done")),
        ["local_done: ticket 0003 is in tickets/done/ on origin/main"]
    );
    let unknown = lines(&report, "unknown", None);
    assert!(
        unknown.iter().any(|l| l.starts_with("local_open: ")),
        "{unknown:?}"
    );
    assert!(warnings[0].contains("Bad credentials"), "{warnings:?}");
}

#[test]
fn the_text_lists_the_told_then_each_reason() {
    let options = Options {
        me: Some("local_me".to_owned()),
        ..Options::default()
    };
    let (out, _) = peers::run(
        Path::new(ROOT),
        &sessions(),
        &options,
        &Fake { gh_fails: false },
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(
        out.starts_with(
            "other repositories: off (`git config --add shuyi-crew.peers.repository <root>`"
        ),
        "{out}"
    );
    let at = |s: &str| out.find(s).unwrap_or_else(|| panic!("{s} not in\n{out}"));
    assert!(at("tell (3):") < at("left out (5):"));
    assert!(at("another repository (1):") < at("no ticket (1):"));
    assert!(at("no ticket (1):") < at("done (2):"));
    assert!(at("done (2):") < at("itself (1):"));
    assert!(at("itself (1):") < at("unknown (1), not told:"));
}

/// The `work-ticket` skill tells the other sessions before the first edit
/// and keeps them told, with this command, and says the step is the
/// interim copy 0066 replaces: until then nothing else announces a ticket.
#[test]
fn work_ticket_has_both_steps_and_marks_them_interim() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.claude/skills/work-ticket/SKILL.md");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    let flat = text.split_whitespace().collect::<Vec<_>>().join(" ");
    for want in [
        "**Tell the other sessions**",
        "before the first edit",
        "cargo xtask tickets peers --me <sessionId> --json",
        "[shuyi-intent]",
        "**Keep the other sessions told**",
        "[shuyi-reply]",
        "Coordinated: no peers reachable",
        "interim copy",
        "ticket 0066 replaces it",
        "Every ticket",
    ] {
        assert!(flat.contains(want), "{} lacks `{want}`", path.display());
    }
}
