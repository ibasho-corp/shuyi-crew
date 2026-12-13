//! `next-id` and the guard against a local bare repository as `origin`,
//! as `shuyi-crew`'s claim tests do (ticket 0032): a reservation is
//! created, read back with its owner, re-checked, judged by the guard and
//! pruned once its id is on `main`. `gh` is a program that doesn't exist,
//! so the open PRs are a warning, never the network.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::ids::{self, GitOrigin, Origin, ref_name, reserve};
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
    let repo = GitOrigin {
        root: one,
        gh: "no-such-gh-program-0032".to_owned(),
    };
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
    let held = repo.reserved().unwrap_or_else(|e| panic!("{e}"));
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
        .reserved()
        .unwrap_or_else(|e| panic!("{e}"))
        .into_iter()
        .map(|h| h.name)
        .collect();
    assert_eq!(names, vec![ref_name(3)]);
}

#[test]
fn a_ref_another_run_holds_is_lost_and_deleted_only_with_its_own_commit() {
    let (_seed, repo) = setup("race");
    let first = repo
        .create(&ref_name(5), "o/r:one")
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(
        repo.create(&ref_name(5), "o/r:two"),
        Err(ids::NotCreated::Lost)
    );
    assert!(
        repo.delete(&ref_name(5), "0000000000000000000000000000000000000000")
            .is_err()
    );
    assert_eq!(repo.delete(&ref_name(5), &first), Ok(()));
    assert_eq!(repo.reserved(), Ok(Vec::new()));
}

#[test]
fn a_push_refused_prints_not_reserved_and_exits_clean() {
    let (_seed, repo) = setup("refused");
    git(
        &repo.root,
        &["remote", "set-url", "origin", "no-such-origin-0032.git"],
    );
    let out = ids::next(&repo, 1, false, Ok("o/r:b".to_owned()));
    assert_eq!(out.lines, vec!["0002"], "{out:?}");
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(
        out.warnings.iter().any(|w| w.starts_with("not reserved: ")),
        "{out:?}"
    );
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
fn history_counts_merges_odd_names_and_a_shallow_clones_past() {
    let (seed, _repo) = setup("history");
    // 0002 is added by a merge commit alone, 0003 has a non-ASCII name;
    // both are then removed from main.
    git(&seed, &["switch", "--quiet", "-c", "side"]);
    ticket(&seed, "side.txt");
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "-m", "side"]);
    git(&seed, &["switch", "--quiet", "main"]);
    git(
        &seed,
        &["merge", "--quiet", "--no-ff", "--no-commit", "side"],
    );
    ticket(&seed, "tickets/open/0002-in-the-merge.md");
    ticket(&seed, "tickets/open/0003-café.md");
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "-m", "merge"]);
    git(
        &seed,
        &["rm", "--quiet", "tickets/open/0002-in-the-merge.md"],
    );
    git(&seed, &["rm", "--quiet", "tickets/open/0003-café.md"]);
    git(&seed, &["commit", "--quiet", "-m", "revert"]);
    git(&seed, &["push", "--quiet", "origin", "main"]);

    // A shallow clone sees only the last commit until its history is fetched.
    let root = seed.parent().unwrap_or(&seed).to_path_buf();
    let url = format!(
        "file:///{}",
        root.join("origin.git")
            .to_string_lossy()
            .replace('\\', "/")
            .trim_start_matches('/')
    );
    git(
        &root,
        &["clone", "--quiet", "--depth", "1", &url, "shallow"],
    );
    let shallow = root.join("shallow");
    identity(&shallow);
    git(&shallow, &["switch", "--quiet", "-c", "t-x"]);
    let repo = GitOrigin {
        root: shallow,
        gh: "no-such-gh-program-0032".to_owned(),
    };
    let found = ids::ids(&repo.history(ids::MAIN).unwrap_or_else(|e| panic!("{e}")));
    assert_eq!(found.keys().copied().collect::<Vec<_>>(), vec![1, 2, 3]);
    let out = ids::next(&repo, 1, true, Ok("o/r:t-x".to_owned()));
    assert_eq!(out.lines, vec!["0004"], "{out:?}");
    let out = reserve(&repo, 2, "o/r:t-x");
    assert!(
        out.errors.iter().any(|e| e.contains("given before")),
        "{out:?}"
    );
}

#[test]
fn a_clone_still_shallow_because_origin_is_shallow_is_an_error() {
    let (seed, _repo) = setup("shallow-origin");
    for i in 2..=4 {
        ticket(&seed, &format!("notes/{i}.txt"));
        git(&seed, &["add", "."]);
        git(&seed, &["commit", "--quiet", "-m", &format!("commit {i}")]);
    }
    let root = seed.parent().unwrap_or(&seed).to_path_buf();
    let url = |dir: &Path| {
        format!(
            "file:///{}",
            dir.to_string_lossy()
                .replace('\\', "/")
                .trim_start_matches('/')
        )
    };
    // `origin` itself holds only the last two commits.
    git(
        &root,
        &[
            "clone",
            "--quiet",
            "--bare",
            "--depth",
            "2",
            &url(&seed),
            "cut.git",
        ],
    );
    git(
        &root,
        &[
            "clone",
            "--quiet",
            "--depth",
            "1",
            &url(&root.join("cut.git")),
            "client",
        ],
    );
    let repo = GitOrigin {
        root: root.join("client"),
        gh: "no-such-gh-program-0032".to_owned(),
    };
    let Err(err) = repo.history(ids::MAIN) else {
        panic!("a history cut short is an error, never a shorter list");
    };
    assert!(err.contains("still shallow"), "{err}");
    let out = ids::next(&repo, 1, true, Ok("o/r:b".to_owned()));
    assert!(out.lines.is_empty(), "{out:?}");
    assert!(
        out.errors.iter().any(|e| e.contains("still shallow")),
        "{out:?}"
    );
}

#[test]
fn history_walks_every_parent_and_takes_merges_whatever_log_diff_merges_says() {
    let (seed, repo) = setup("full-history");
    // `side` leaves before 0002 is added on main; a merge of `side` then
    // drops 0002, so main's tickets match `side`'s and a simplified walk
    // would follow `side` alone.
    git(&seed, &["switch", "--quiet", "-c", "side"]);
    ticket(&seed, "side.txt");
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "-m", "side"]);
    git(&seed, &["switch", "--quiet", "main"]);
    ticket(&seed, "tickets/open/0002-dropped-by-a-merge.md");
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "-m", "0002"]);
    git(
        &seed,
        &["merge", "--quiet", "--no-ff", "--no-commit", "side"],
    );
    git(
        &seed,
        &["rm", "--quiet", "tickets/open/0002-dropped-by-a-merge.md"],
    );
    git(
        &seed,
        &["commit", "--quiet", "-m", "merge side, dropping 0002"],
    );
    // 0003 is added by a merge alone.
    git(&seed, &["switch", "--quiet", "-c", "side2"]);
    ticket(&seed, "side2.txt");
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "-m", "side2"]);
    git(&seed, &["switch", "--quiet", "main"]);
    git(
        &seed,
        &["merge", "--quiet", "--no-ff", "--no-commit", "side2"],
    );
    ticket(&seed, "tickets/open/0003-in-a-merge.md");
    git(&seed, &["add", "."]);
    git(&seed, &["commit", "--quiet", "-m", "merge side2"]);
    git(&seed, &["rm", "--quiet", "tickets/open/0003-in-a-merge.md"]);
    git(&seed, &["commit", "--quiet", "-m", "drop 0003"]);
    git(&seed, &["push", "--quiet", "origin", "main"]);

    git(&repo.root, &["config", "log.diffMerges", "off"]);
    repo.fetch_main().unwrap_or_else(|e| panic!("{e}"));
    let found = ids::ids(&repo.history(ids::MAIN).unwrap_or_else(|e| panic!("{e}")));
    assert_eq!(found.keys().copied().collect::<Vec<_>>(), vec![1, 2, 3]);
    let out = ids::next(&repo, 1, true, Ok("o/r:b".to_owned()));
    assert_eq!(out.lines, vec!["0004"], "{out:?}");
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
