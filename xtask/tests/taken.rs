//! A ticket another session has taken is held, not offered (ticket 0078):
//! `tickets ready` leaves out a ticket with a branch on origin or an open
//! PR, `tickets graph` says why, `ticket taken` answers for one, and a
//! branch checked out in a worktree of this clone is this clone's own run.
//! Each test is a scratch repository with a bare `origin` and a fake `gh`
//! (`XTASK_GH`, the program the commands run in its place).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const TAKEN: i32 = 3;

fn ticket(id: &str, title: &str) -> String {
    format!(
        "\
---
id: \"{id}\"
title: \"{title}\"
type: feature
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# {id} — {title}

## Context

A fixture ticket of the taken check's tests.
"
    )
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(
        out.status.success(),
        "git {args:?} in {}: {out:?}",
        dir.display()
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn identity(dir: &Path) {
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
}

/// What the fake `gh` does.
enum Gh {
    /// Lists these open PRs, as `gh pr list --json` does.
    Lists(&'static str),
    /// Fails, as `gh` offline or signed out does.
    Fails,
}

/// A scratch repository: a bare `origin` whose `main` has tickets 0001 to
/// 0003 open and ready, a branch `t0002-x` on origin, the clone `one`
/// fetched after it, and the fake `gh`. Returns the root and the clone.
fn setup(name: &str, gh: &Gh) -> (PathBuf, PathBuf, PathBuf) {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("taken")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let seed = root.join("seed");
    let open = seed.join("tickets/open");
    fs::create_dir_all(&open).unwrap_or_else(|e| panic!("{e}"));
    fs::create_dir_all(seed.join("tickets/done")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(seed.join("tickets/done/.keep"), "").unwrap_or_else(|e| panic!("{e}"));
    for (id, title) in [("0001", "First"), ("0002", "Second"), ("0003", "Third")] {
        fs::write(
            open.join(format!("{id}-{}.md", title.to_lowercase())),
            ticket(id, title),
        )
        .unwrap_or_else(|e| panic!("{e}"));
    }
    let origin = root.join("origin.git");
    git(
        &root,
        &[
            "init",
            "--quiet",
            "--bare",
            "--initial-branch=main",
            &origin.to_string_lossy(),
        ],
    );
    git(&seed, &["init", "--quiet", "--initial-branch=main"]);
    git(&seed, &["config", "core.autocrlf", "false"]);
    identity(&seed);
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "-m", "start"]);
    git(
        &seed,
        &["remote", "add", "origin", &origin.to_string_lossy()],
    );
    git(&seed, &["push", "--quiet", "origin", "main"]);
    // Another clone's claim of 0002.
    git(
        &seed,
        &["push", "--quiet", "origin", "main:refs/heads/t0002-x"],
    );
    git(
        &root,
        &[
            "clone",
            "--quiet",
            "-c",
            "core.autocrlf=false",
            &origin.to_string_lossy(),
            "one",
        ],
    );
    let one = root.join("one");
    identity(&one);
    (root.clone(), one, fake_gh(&root, gh))
}

/// The fake `gh`: a script that prints the PRs' JSON or fails.
fn fake_gh(root: &Path, gh: &Gh) -> PathBuf {
    let json = root.join("prs.json");
    if let Gh::Lists(prs) = gh {
        fs::write(&json, prs).unwrap_or_else(|e| panic!("{e}"));
    }
    if cfg!(windows) {
        let script = root.join("gh.cmd");
        let body = match gh {
            Gh::Lists(_) => format!("@type \"{}\"\r\n", json.display()),
            Gh::Fails => "@echo gh: offline 1>&2\r\n@exit /b 1\r\n".to_owned(),
        };
        fs::write(&script, body).unwrap_or_else(|e| panic!("{e}"));
        script
    } else {
        let script = root.join("gh");
        let body = match gh {
            Gh::Lists(_) => format!("#!/bin/sh\ncat '{}'\n", json.display()),
            Gh::Fails => "#!/bin/sh\necho 'gh: offline' >&2\nexit 1\n".to_owned(),
        };
        fs::write(&script, body).unwrap_or_else(|e| panic!("{e}"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&script, fs::Permissions::from_mode(0o755))
                .unwrap_or_else(|e| panic!("{e}"));
        }
        script
    }
}

fn xtask(dir: &Path, gh: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .current_dir(dir)
        .env("XTASK_GH", gh)
        .output()
        .unwrap_or_else(|e| panic!("xtask didn't run: {e}"))
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).trim().to_owned()
}

/// `tickets ready`'s ids, in the clone.
fn ready(one: &Path, gh: &Path) -> (Vec<String>, Output) {
    let dir = one.join("tickets");
    let out = xtask(
        one,
        gh,
        &["tickets", "ready", "--dir", &dir.to_string_lossy()],
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let ids = stdout(&out)
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .map(str::to_owned)
        .collect();
    (ids, out)
}

/// `tickets graph`'s `reason` of each item that has one, by id.
fn reasons(one: &Path, gh: &Path) -> Vec<(String, String)> {
    let dir = one.join("tickets");
    let out = xtask(
        one,
        gh,
        &["tickets", "graph", "--dir", &dir.to_string_lossy()],
    );
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let graph: serde_json::Value =
        serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    graph["items"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            Some((
                item["id"].as_str()?.to_owned(),
                item["reason"].as_str()?.to_owned(),
            ))
        })
        .collect()
}

const NO_PRS: Gh = Gh::Lists("[]");

#[test]
fn a_branch_on_origin_holds_its_ticket() {
    let (_root, one, gh) = setup("branch", &NO_PRS);
    let (ids, out) = ready(&one, &gh);
    assert_eq!(ids, ["0001", "0003"], "{out:?}");
    assert_eq!(stderr(&out), "", "{out:?}");
    assert_eq!(
        reasons(&one, &gh),
        [("0002".to_owned(), "taken: origin/t0002-x".to_owned())]
    );
    let out = xtask(&one, &gh, &["ticket", "taken", "0002"]);
    assert_eq!(out.status.code(), Some(TAKEN), "{out:?}");
    assert_eq!(stdout(&out), "taken: origin/t0002-x");
    let out = xtask(&one, &gh, &["ticket", "taken", "0001"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(stdout(&out), "free");
}

#[test]
fn an_open_pr_holds_its_ticket() {
    let (_root, one, gh) = setup(
        "review",
        &Gh::Lists(
            r#"[{"number":7,"title":"[0003] Third","headRefName":"t0003-third"},
                {"number":8,"title":"Not a ticket's","headRefName":"t0001-elsewhere"}]"#,
        ),
    );
    let (ids, out) = ready(&one, &gh);
    assert_eq!(ids, ["0001"], "{out:?}");
    assert_eq!(
        reasons(&one, &gh),
        [
            ("0002".to_owned(), "taken: origin/t0002-x".to_owned()),
            ("0003".to_owned(), "in review: #7".to_owned()),
        ]
    );
    let out = xtask(&one, &gh, &["ticket", "taken", "0003"]);
    assert_eq!(out.status.code(), Some(TAKEN), "{out:?}");
    assert_eq!(stdout(&out), "in review: #7");
}

#[test]
fn a_branch_checked_out_in_a_worktree_of_this_clone_is_its_own_run() {
    let (root, one, gh) = setup("own", &NO_PRS);
    let worker = root.join("worker");
    git(
        &one,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "t0002-x",
            &worker.to_string_lossy(),
            "origin/t0002-x",
        ],
    );
    let (ids, out) = ready(&one, &gh);
    assert_eq!(ids, ["0001", "0002", "0003"], "{out:?}");
    assert_eq!(reasons(&one, &gh), []);
    let out = xtask(&worker, &gh, &["ticket", "taken", "0002"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(stdout(&out), "free");
}

#[test]
fn without_gh_ready_answers_from_the_branches_and_warns_once() {
    let (_root, one, gh) = setup("offline", &Gh::Fails);
    let (ids, out) = ready(&one, &gh);
    assert_eq!(ids, ["0001", "0003"], "{out:?}");
    let warnings = stderr(&out);
    assert_eq!(warnings.lines().count(), 1, "{warnings}");
    assert!(
        warnings.starts_with("warning: the open PRs weren't checked: "),
        "{warnings}"
    );
    assert_eq!(
        reasons(&one, &gh),
        [("0002".to_owned(), "taken: origin/t0002-x".to_owned())]
    );
}

#[test]
fn the_conduct_skill_checks_before_it_makes_a_worktree() {
    let skill = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../studio/skills/conduct/SKILL.md"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let step = skill
        .split("3. **Start each item")
        .nth(1)
        .and_then(|rest| rest.split("\n4. ").next())
        .unwrap_or_else(|| panic!("the conduct skill has no step 3"));
    // The words as they read, whatever the line breaks. `shuyi-crew step`
    // makes the worktrees (ticket 0102): it fetches `origin` first, so the
    // project's `items` (`tickets ready`) leaves out what another clone
    // has taken, and starts only what that plan admits.
    let step = step.split_whitespace().collect::<Vec<_>>().join(" ");
    let check = step
        .find("fetched `origin` (so another clone's taken ticket isn't offered)")
        .unwrap_or_else(|| panic!("step 3 doesn't say the taken check runs: {step}"));
    let worktree = step
        .find("made the worktree")
        .unwrap_or_else(|| panic!("step 3 makes no worktree: {step}"));
    assert!(
        check < worktree,
        "step 3 checks after it makes the worktree"
    );
}
