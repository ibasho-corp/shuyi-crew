//! `next-id` and the guard against a local bare repository as `origin`,
//! as `shuyi-crew`'s claim tests do (ticket 0032): a reservation is
//! created, read back with its owner, re-checked, judged by the guard and
//! pruned once its id is on `main`. `gh` is a program that doesn't exist,
//! so the open PRs are a warning, never the network. The git origin's own
//! cases (races, a refused push, merges, shallow clones) are the crate's
//! (`crates/shuyi-crew/tests/ids_git.rs`, ticket 0034).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::ids::{self, GitOrigin, Origin, ref_name, reserve};

const TICKETS: &str = "refs/shuyi-crew/ids/ticket/";
use xtask::ticket_lint::{Pr, reservations};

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

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("reserve-git")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    dir
}

fn identity(dir: &Path) {
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
}

fn ticket(dir: &Path, path: &str) {
    let path = dir.join(path);
    fs::create_dir_all(path.parent().unwrap_or(dir)).unwrap_or_else(|e| panic!("{e}"));
    fs::write(&path, "---\n---\n").unwrap_or_else(|e| panic!("{e}"));
}

/// A bare `origin` whose `main` has ticket 0001, and a clone of it on the
/// branch `t0002-x`.
fn setup(name: &str) -> (PathBuf, GitOrigin) {
    let root = folder(name);
    let origin = root.join("origin.git");
    let seed = root.join("seed");
    fs::create_dir_all(&seed).unwrap_or_else(|e| panic!("{e}"));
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
    identity(&seed);
    ticket(&seed, "tickets/open/0001-a.md");
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "-m", "start"]);
    git(
        &seed,
        &["remote", "add", "origin", &origin.to_string_lossy()],
    );
    git(&seed, &["push", "--quiet", "origin", "main"]);
    git(
        &root,
        &["clone", "--quiet", &origin.to_string_lossy(), "one"],
    );
    let one = root.join("one");
    identity(&one);
    git(&one, &["switch", "--quiet", "-c", "t0002-x"]);
    let repo = ids::origin_with(&one, "no-such-gh-program-0032").unwrap_or_else(|e| panic!("{e}"));
    (seed, repo)
}

#[test]
fn a_reservation_is_created_read_back_judged_and_pruned() {
    let (seed, repo) = setup("lifecycle");
    let owner = repo.checkout_owner().unwrap_or_else(|e| panic!("{e}"));
    assert!(owner.ends_with("/origin:t0002-x"), "{owner}");

    let out = ids::next(&repo, 1, false, Ok(owner.clone()));
    assert_eq!(out.lines, vec!["0002"], "{out:?}");
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(
        out.warnings
            .iter()
            .any(|w| w.contains("--state open --limit 1000")),
        "{out:?}"
    );
    let held = repo.reserved(TICKETS).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!(held[0].name, ref_name(2));
    assert_eq!(repo.owner(&held[0]), Ok(Some(owner.clone())));
    // Every ref on origin is `main` or under refs/shuyi-crew/.
    for line in git(&repo.root, &["ls-remote", "origin"]).lines() {
        let name = line.split('\t').nth(1).unwrap_or_default();
        assert!(
            name == "HEAD" || name == "refs/heads/main" || name.starts_with("refs/shuyi-crew/"),
            "{name}"
        );
    }

    // A ticket on disk is one, even one git ignores.
    ticket(&repo.root, "tickets/open/0009-hidden.md");
    fs::write(repo.root.join(".git/info/exclude"), "0009-hidden.md\n")
        .unwrap_or_else(|e| panic!("{e}"));
    let local = repo.local().unwrap_or_else(|e| panic!("{e}"));
    assert!(
        local.contains(&"tickets/open/0009-hidden.md".to_owned()),
        "{local:?}"
    );
    fs::remove_file(repo.root.join("tickets/open/0009-hidden.md"))
        .unwrap_or_else(|e| panic!("{e}"));

    // A second run takes the next id: 0002 is reserved.
    let dry = ids::next(&repo, 1, true, Ok(owner.clone()));
    assert_eq!(dry.lines, vec!["0003"], "{dry:?}");

    // The guard: this branch adds 0002, reserved for it.
    ticket(&repo.root, "tickets/open/0002-x.md");
    let pr = |owner: &str| Pr {
        base: Some("refs/remotes/origin/main".to_owned()),
        owner: Ok(owner.to_owned()),
    };
    let report = reservations(&repo, &pr(&owner));
    assert!(report.passes(), "{report:?}");
    let report = reservations(&repo, &pr("someone/origin:t0002-x"));
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains(&format!("reserved for {owner}"))),
        "{report:?}"
    );

    // Another branch can't reserve it; this one may again.
    let out = reserve(&repo, 2, "someone/origin:other");
    assert!(
        out.errors.iter().any(|e| e.contains("reserved for")),
        "{out:?}"
    );
    let out = reserve(&repo, 2, &owner);
    assert!(out.errors.is_empty(), "{out:?}");

    // 0002 merges: `reserve` names main, and a reserving run prunes its ref.
    ticket(&seed, "tickets/open/0002-x.md");
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "-m", "0002"]);
    git(&seed, &["push", "--quiet", "origin", "main"]);
    let out = reserve(&repo, 2, "someone/origin:other");
    assert!(
        out.errors.iter().any(|e| e.contains("on origin/main")),
        "{out:?}"
    );
    let out = ids::next(&repo, 1, false, Ok(owner.clone()));
    assert_eq!(out.lines, vec!["0003"], "{out:?}");
    let names: Vec<String> = repo
        .reserved(TICKETS)
        .unwrap_or_else(|e| panic!("{e}"))
        .into_iter()
        .map(|h| h.name)
        .collect();
    assert_eq!(names, vec![ref_name(3)]);
}

#[test]
fn ticket_lint_takes_a_relative_tickets_folder_with_base() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap_or_else(|| panic!("no workspace root"))
        .to_path_buf();
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args([
            "ticket-lint",
            "tickets",
            "--base",
            "HEAD",
            "--pr-branch",
            "x",
            "--pr-head-repo",
            "o/r",
        ])
        .current_dir(&root)
        .output()
        .unwrap_or_else(|e| panic!("xtask didn't run: {e}"));
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(!stderr.contains("the base can't be read"), "{stderr}");
    assert!(!stderr.contains("reserved ids"), "{stderr}");
}

#[test]
fn ticket_lint_refuses_base_with_a_folder_the_guard_cant_judge() {
    let dir = folder("not-tickets");
    let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
        .args(["ticket-lint", &dir.to_string_lossy(), "--base", "HEAD"])
        .output()
        .unwrap_or_else(|e| panic!("xtask didn't run: {e}"));
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(String::from_utf8_lossy(&out.stderr).contains("isn't one"));
}

/// Ticket 0079 through `ticket-lint --base`: the shape of #67 in a
/// repository, a branch that moves 3732 to `done/` and adds 0074 blocked
/// only by it, fails naming 0074; with 0074's placeholder blocker, that
/// error is gone.
#[test]
fn ticket_lint_with_base_fails_a_split_leftover() {
    let root = folder("split-leftover");
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/landing-split");
    let copy = |from: &str, to: &str| {
        let to = root.join(to);
        fs::create_dir_all(to.parent().unwrap_or(&root)).unwrap_or_else(|e| panic!("{e}"));
        fs::copy(fixture.join(from), to).unwrap_or_else(|e| panic!("{e}"));
    };
    git(&root, &["init", "--quiet", "--initial-branch=main"]);
    identity(&root);
    // 3732 open on the base: the fixture's, before its PR.
    let done =
        fs::read_to_string(fixture.join("done/3732-split.md")).unwrap_or_else(|e| panic!("{e}"));
    fs::create_dir_all(root.join("tickets/open")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(
        root.join("tickets/open/3732-split.md"),
        done.replace("status: done", "status: todo")
            .replace("completed: 2026-12-17", "completed:"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    git(&root, &["add", "."]);
    git(&root, &["commit", "--quiet", "-m", "base"]);
    git(&root, &["switch", "--quiet", "-c", "t3732-split"]);
    git(&root, &["rm", "--quiet", "tickets/open/3732-split.md"]);
    copy("done/3732-split.md", "tickets/done/3732-split.md");
    copy("open/0074-leftover.md", "tickets/open/0074-leftover.md");
    git(&root, &["add", "."]);
    git(&root, &["commit", "--quiet", "-m", "split"]);
    let lint = || {
        let out = Command::new(env!("CARGO_BIN_EXE_xtask"))
            .args([
                "ticket-lint",
                "tickets",
                "--base",
                "main",
                "--pr-branch",
                "t3732-split",
                "--pr-head-repo",
                "o/r",
            ])
            .current_dir(&root)
            .output()
            .unwrap_or_else(|e| panic!("xtask didn't run: {e}"));
        String::from_utf8_lossy(&out.stderr).into_owned()
    };
    let stderr = lint();
    assert!(
        stderr.contains("open/0074-leftover.md: this pull request adds it"),
        "{stderr}"
    );
    let leftover = root.join("tickets/open/0074-leftover.md");
    let text = fs::read_to_string(&leftover).unwrap_or_else(|e| panic!("{e}"));
    fs::write(
        &leftover,
        text.replace(r#"["3732"]"#, r#"["3732", "engine#?graph-command"]"#),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let stderr = lint();
    assert!(!stderr.contains("this pull request adds it"), "{stderr}");
}
