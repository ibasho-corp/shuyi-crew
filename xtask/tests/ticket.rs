//! `cargo xtask ticket start|claim|done` (ticket 0027) against a local bare
//! repository as `origin`, two clones of it and a second worktree. `gh` is
//! a program that doesn't exist, so the open-PR check is a warning, never
//! the network.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

const TAKEN: i32 = 3;
const BRANCH: &str = "t0001-first-ticket";

const TICKET: &str = "\
---
id: \"0001\"
title: \"First ticket\"
type: feature
milestone: First release
model: sonnet-5 / gpt-6.1-terra
effort: medium
status: todo
blocked_by: []
nick_input: none
completed:
---

# 0001 — First ticket

## Context

A fixture ticket of `cargo xtask ticket`'s tests.

## Completion notes

What was done.

Follow-ups: none
";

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

fn xtask(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(args)
        .current_dir(dir)
        .env("XTASK_GH", "no-such-gh-program-0027")
        .output()
        .unwrap_or_else(|e| panic!("xtask didn't run: {e}"))
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn identity(dir: &Path) {
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
}

/// A bare `origin` whose `main` has ticket 0001 open, and the clones
/// `one` and `two` of it.
fn setup(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("ticket")
        // A folder of this run's own: one an earlier run left half removed
        // (a file Windows still holds) never fails this one.
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let seed = root.join("seed");
    fs::create_dir_all(seed.join("tickets/open")).unwrap_or_else(|e| panic!("{e}"));
    fs::create_dir_all(seed.join("tickets/done")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(seed.join("tickets/open/0001-first-ticket.md"), TICKET)
        .unwrap_or_else(|e| panic!("{e}"));
    fs::write(seed.join("tickets/done/.keep"), "").unwrap_or_else(|e| panic!("{e}"));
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
    let mut clones = ["one", "two"].map(|name| {
        git(
            &root,
            &[
                "clone",
                "--quiet",
                "-c",
                "core.autocrlf=false",
                &origin.to_string_lossy(),
                name,
            ],
        );
        let dir = root.join(name);
        identity(&dir);
        dir
    });
    let two = std::mem::take(&mut clones[1]);
    let one = std::mem::take(&mut clones[0]);
    (root, one, two)
}

fn commits(dir: &Path) -> String {
    git(dir, &["rev-list", "--count", "HEAD"])
}

#[test]
fn two_clones_start_one_ticket_and_one_claims_it() {
    let (_root, one, two) = setup("race");
    for dir in [&one, &two] {
        let out = xtask(dir, &["ticket", "start", "0001"]);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        assert_eq!(stdout(&out), format!("started {BRANCH}"));
        assert!(String::from_utf8_lossy(&out.stderr).contains("open PRs weren't checked"));
        let message = git(dir, &["log", "-1", "--format=%s"]);
        assert!(message.starts_with("[0001] Start (claim "), "{message}");
        let ticket = fs::read_to_string(dir.join("tickets/open/0001-first-ticket.md"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(ticket.contains("\nstatus: in-progress\n"), "{ticket}");
    }
    // The two claim tokens differ, so the two commits do.
    assert_ne!(
        git(&one, &["rev-parse", "HEAD"]),
        git(&two, &["rev-parse", "HEAD"])
    );

    let out = xtask(&one, &["ticket", "claim", "0001"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(stdout(&out), format!("claimed {BRANCH}"));
    // Claiming again is still this clone's claim.
    let again = xtask(&one, &["ticket", "claim", "0001"]);
    assert_eq!(again.status.code(), Some(0), "{again:?}");

    let out = xtask(&two, &["ticket", "claim", "0001"]);
    assert_eq!(out.status.code(), Some(TAKEN), "{out:?}");
    assert!(
        stdout(&out).starts_with(&format!("taken by origin/{BRANCH} at ")),
        "{out:?}"
    );
}

#[test]
fn a_second_start_resumes_with_no_commit() {
    let (_root, one, _two) = setup("resume");
    let first = xtask(&one, &["ticket", "start", "0001"]);
    assert_eq!(stdout(&first), format!("started {BRANCH}"), "{first:?}");
    let count = commits(&one);
    let second = xtask(&one, &["ticket", "start", "0001"]);
    assert_eq!(second.status.code(), Some(0), "{second:?}");
    assert_eq!(stdout(&second), format!("resumed {BRANCH}"));
    assert_eq!(commits(&one), count);

    // A local branch checked out nowhere is resumed by switching to it.
    git(&one, &["switch", "--quiet", "--detach", "origin/main"]);
    let third = xtask(&one, &["ticket", "start", "0001"]);
    assert_eq!(stdout(&third), format!("resumed {BRANCH}"), "{third:?}");
    assert_eq!(git(&one, &["branch", "--show-current"]), BRANCH);
    assert_eq!(commits(&one), count);
}

/// Ticket 0129: a conductor's `step` makes the worktree and the branch
/// `t<id>-<slug>` from `main`, the ticket still `todo` on it. `start`
/// writes the start there, once, named or not.
#[test]
fn a_branch_made_for_a_todo_ticket_gets_its_start_commit() {
    for (name, args) in [
        ("step-named", &["ticket", "start", "0001", "--named"][..]),
        ("step", &["ticket", "start", "0001"][..]),
    ] {
        let (root, one, _two) = setup(name);
        let made = root.join("made");
        git(
            &one,
            &[
                "worktree",
                "add",
                "--quiet",
                "-b",
                "t0001-x",
                &made.to_string_lossy(),
                "origin/main",
            ],
        );
        let count = commits(&made);
        // Another file's uncommitted change stays out of the start commit.
        fs::write(made.join("tickets/done/.keep"), "kept\n").unwrap_or_else(|e| panic!("{e}"));

        let out = xtask(&made, args);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        assert_eq!(stdout(&out), "started t0001-x");
        assert_eq!(git(&made, &["branch", "--show-current"]), "t0001-x");
        let message = git(&made, &["log", "-1", "--format=%s"]);
        assert!(message.starts_with("[0001] Start (claim "), "{message}");
        assert_eq!(
            git(&made, &["show", "--name-only", "--format=", "HEAD"]),
            "tickets/open/0001-first-ticket.md"
        );
        let ticket = git(&made, &["show", "HEAD:tickets/open/0001-first-ticket.md"]);
        assert!(ticket.contains("\nstatus: in-progress\n"), "{ticket}");
        let started: u32 = commits(&made).parse().unwrap_or_else(|e| panic!("{e}"));
        let before: u32 = count.parse().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(started, before + 1);

        let again = xtask(&made, args);
        assert_eq!(again.status.code(), Some(0), "{again:?}");
        assert_eq!(stdout(&again), "resumed t0001-x");
        assert_eq!(commits(&made), started.to_string());

        // The start it wrote is one `claim` pushes.
        let out = xtask(&made, &["ticket", "claim", "0001"]);
        assert_eq!(stdout(&out), "claimed t0001-x", "{out:?}");
    }
}

const GIVEN: &str = "tickets/open/0002-second-ticket.md";

/// A worktree of `one` on the pushed branch `review-7`, which carries
/// ticket 0002; `main` has no such ticket.
fn given(root: &Path, one: &Path) -> PathBuf {
    let made = root.join("given");
    let path = made.to_string_lossy();
    git(
        one,
        &["worktree", "add", "--quiet", "-b", "review-7", &path],
    );
    let ticket = TICKET
        .replace("0001", "0002")
        .replace("First ticket", "Second ticket");
    fs::write(made.join(GIVEN), ticket).unwrap_or_else(|e| panic!("{e}"));
    git(&made, &["add", "."]);
    git(&made, &["commit", "--quiet", "-m", "[0002] Write it"]);
    git(&made, &["push", "--quiet", "origin", "review-7"]);
    made
}

/// Ticket 0149: a course is given the branch that carries the ticket. It
/// is started and claimed there, and every other worktree and clone reads
/// it as taken.
#[test]
fn a_ticket_only_a_given_branch_carries_is_worked_there() {
    let (root, one, two) = setup("given");
    let made = given(&root, &one);
    let pushed = git(&made, &["rev-parse", "HEAD"]);

    // Before its start there is nothing to claim.
    let out = xtask(&made, &["ticket", "claim", "0002"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");

    let out = xtask(&made, &["ticket", "start", "0002", "--named"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(stdout(&out), "started review-7");
    assert_eq!(git(&made, &["rev-parse", "HEAD^"]), pushed);
    let message = git(&made, &["log", "-1", "--format=%s"]);
    assert!(message.starts_with("[0002] Start (claim "), "{message}");
    let ticket = git(&made, &["show", &format!("HEAD:{GIVEN}")]);
    assert!(ticket.contains("\nstatus: in-progress\n"), "{ticket}");
    let head = git(&made, &["rev-parse", "HEAD"]);
    for args in [
        &["ticket", "start", "0002"][..],
        &["ticket", "start", "0002", "--named"][..],
    ] {
        assert_eq!(stdout(&xtask(&made, args)), "resumed review-7");
        assert_eq!(git(&made, &["rev-parse", "HEAD"]), head);
        // The clone's other worktree, before the claim is pushed.
        let out = xtask(&one, args);
        assert_eq!(out.status.code(), Some(TAKEN), "{out:?}");
        let line = stdout(&out);
        assert!(line.starts_with("taken by the worktree "), "{line}");
        assert!(line.ends_with("given (branch review-7)"), "{line}");
    }

    let out = xtask(&made, &["ticket", "claim", "0002"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(stdout(&out), "claimed review-7");
    assert_eq!(
        git(&one, &["ls-remote", "origin", "refs/heads/review-7"])
            .split_whitespace()
            .next(),
        Some(head.as_str())
    );

    for args in [
        &["ticket", "start", "0002"][..],
        &["ticket", "start", "0002", "--named"][..],
    ] {
        let out = xtask(&two, args);
        assert_eq!(out.status.code(), Some(TAKEN), "{out:?}");
        assert_eq!(stdout(&out), "taken by origin/review-7");
    }
    let out = xtask(&two, &["ticket", "taken", "0002"]);
    assert_eq!(stdout(&out), "taken: origin/review-7", "{out:?}");
}

/// `claim` never forces: a given branch origin moved on is left as it is.
#[test]
fn a_given_branch_that_moved_on_origin_is_not_overwritten() {
    let (root, one, two) = setup("given-moved");
    let made = given(&root, &one);
    let out = xtask(&made, &["ticket", "start", "0002", "--named"]);
    assert_eq!(stdout(&out), "started review-7", "{out:?}");
    git(&two, &["fetch", "--quiet", "origin"]);
    git(&two, &["switch", "--quiet", "review-7"]);
    git(
        &two,
        &["commit", "--quiet", "--allow-empty", "-m", "another's"],
    );
    git(&two, &["push", "--quiet", "origin", "review-7"]);
    let theirs = git(&two, &["rev-parse", "HEAD"]);

    let out = xtask(&made, &["ticket", "claim", "0002"]);
    assert_eq!(out.status.code(), Some(TAKEN), "{out:?}");
    assert!(
        stdout(&out).starts_with("taken by origin/review-7 at "),
        "{out:?}"
    );
    let listed = git(&two, &["ls-remote", "origin", "refs/heads/review-7"]);
    assert!(listed.starts_with(&theirs), "{listed}");
}

/// Where `main` has the ticket too: a given branch with commits of its own
/// is started on; a new session's branch at `main`'s commit, or another
/// ticket's branch, gets the ticket's own branch.
#[test]
fn a_ticket_main_has_is_started_on_a_branch_with_its_own_commits() {
    for (name, branch, own_commit, started) in [
        ("given-main", "review-7", true, "review-7"),
        ("new-session", "claude/new", false, BRANCH),
        ("anothers", "t0002-second-ticket", true, BRANCH),
    ] {
        let (_root, one, _two) = setup(name);
        git(&one, &["switch", "--quiet", "-c", branch]);
        if own_commit {
            git(&one, &["commit", "--quiet", "--allow-empty", "-m", "work"]);
        }
        let out = xtask(&one, &["ticket", "start", "0001", "--named"]);
        assert_eq!(stdout(&out), format!("started {started}"), "{out:?}");
        assert_eq!(git(&one, &["branch", "--show-current"]), started);
    }
}

/// The start commit never carries an edit of the ticket nobody committed.
#[test]
fn a_todo_ticket_with_uncommitted_changes_is_not_started() {
    let (_root, one, _two) = setup("step-dirty");
    git(&one, &["switch", "--quiet", "-c", "t0001-x"]);
    let path = one.join("tickets/open/0001-first-ticket.md");
    fs::write(&path, format!("{TICKET}\nA note.\n")).unwrap_or_else(|e| panic!("{e}"));
    let count = commits(&one);
    let out = xtask(&one, &["ticket", "start", "0001", "--named"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("uncommitted changes"),
        "{out:?}"
    );
    assert_eq!(commits(&one), count);
}

#[test]
fn a_branch_checked_out_in_another_worktree_is_taken() {
    let (root, one, _two) = setup("worktree");
    let out = xtask(&one, &["ticket", "start", "0001"]);
    assert_eq!(stdout(&out), format!("started {BRANCH}"), "{out:?}");
    let other = root.join("one-other");
    git(
        &one,
        &[
            "worktree",
            "add",
            "--quiet",
            "--detach",
            &other.to_string_lossy(),
            "origin/main",
        ],
    );
    for args in [
        &["ticket", "start", "0001"][..],
        &["ticket", "start", "0001", "--named"][..],
    ] {
        let out = xtask(&other, args);
        assert_eq!(out.status.code(), Some(TAKEN), "{out:?}");
        let line = stdout(&out);
        assert!(line.starts_with("taken by the worktree "), "{line}");
        assert!(line.ends_with(&format!("one (branch {BRANCH})")), "{line}");
    }
}

#[test]
fn a_pushed_branch_is_taken_unless_the_ticket_is_named() {
    let (_root, one, two) = setup("pushed");
    assert_eq!(
        stdout(&xtask(&one, &["ticket", "start", "0001"])),
        format!("started {BRANCH}")
    );
    assert_eq!(
        stdout(&xtask(&one, &["ticket", "claim", "0001"])),
        format!("claimed {BRANCH}")
    );
    let pushed = git(&one, &["rev-parse", "HEAD"]);

    let out = xtask(&two, &["ticket", "start", "0001"]);
    assert_eq!(out.status.code(), Some(TAKEN), "{out:?}");
    assert_eq!(stdout(&out), format!("taken by origin/{BRANCH}"));
    assert_eq!(git(&two, &["branch", "--show-current"]), "main");

    let out = xtask(&two, &["ticket", "start", "0001", "--named"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(stdout(&out), format!("resumed {BRANCH}"));
    assert_eq!(git(&two, &["rev-parse", "HEAD"]), pushed);
    assert_eq!(
        git(&two, &["rev-parse", "--abbrev-ref", "@{upstream}"]),
        format!("origin/{BRANCH}")
    );
}

#[test]
fn done_archives_the_ticket_and_the_lint_passes() {
    let (_root, one, _two) = setup("done");
    let out = xtask(&one, &["ticket", "done", "0001", "--date", "2026-12-17"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(stdout(&out).starts_with("done tickets/done/0001-first-ticket.md"));
    assert!(!one.join("tickets/open/0001-first-ticket.md").exists());
    let ticket = fs::read_to_string(one.join("tickets/done/0001-first-ticket.md"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(ticket.contains("\nstatus: done\n"), "{ticket}");
    assert!(ticket.contains("\ncompleted: 2026-12-17\n"), "{ticket}");
    let staged = git(&one, &["diff", "--cached", "--name-status"]);
    assert!(staged.starts_with('R'), "{staged}");
    assert!(
        staged.contains("tickets/done/0001-first-ticket.md"),
        "{staged}"
    );
}

#[test]
fn bad_usage_is_exit_2() {
    let (_root, one, _two) = setup("usage");
    for args in [
        &["ticket", "start"][..],
        &["ticket", "start", "0001", "--force"][..],
        &["ticket", "done", "0001", "--date"][..],
        &["ticket", "nope", "0001"][..],
    ] {
        assert_eq!(xtask(&one, args).status.code(), Some(2), "{args:?}");
    }
}
