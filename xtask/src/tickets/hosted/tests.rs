//! `landed` on a real repository in a temporary folder.

use std::path::{Path, PathBuf};

use super::super::sessions::System;
use super::*;

fn git_in(dir: &Path, args: &[&str]) {
    let ran = System
        .run(dir, "git", args)
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(ran.ok, "git {args:?}: {}", ran.stderr);
}

/// A checkout whose `origin/main` has 0001 done and 0002 open.
fn checkout(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("xtask-landed-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for folder in ["tickets/open", "tickets/done"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap_or_else(|e| panic!("{e}"));
    }
    write(&dir, "tickets/done/0001-a.md", "done");
    write(&dir, "tickets/open/0002-b.md", "open");
    git_in(&dir, &["init", "--quiet", "--initial-branch=main"]);
    git_in(&dir, &["config", "user.name", "test"]);
    git_in(&dir, &["config", "user.email", "test@example.invalid"]);
    git_in(&dir, &["config", "commit.gpgsign", "false"]);
    git_in(&dir, &["add", "."]);
    git_in(&dir, &["commit", "--quiet", "-m", "start"]);
    git_in(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    dir
}

fn write(dir: &Path, path: &str, text: &str) {
    std::fs::write(dir.join(path), text).unwrap_or_else(|e| panic!("{path}: {e}"));
}

/// `landed <id>`'s one line on `dir`, and whether `path` is still there.
fn after(dir: &Path, id: &str, path: &str) -> (String, bool) {
    let mut lines = landed(dir, id, &System).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(lines.len(), 1, "{lines:?}");
    (lines.remove(0), dir.join(path).exists())
}

#[test]
fn an_untracked_copy_of_a_done_ticket_goes() {
    let dir = checkout("untracked");
    assert_eq!(landed(&dir, "0001", &System), Ok(Vec::new()));
    write(&dir, "tickets/open/0001-a.md", "planned from");
    let (line, there) = after(&dir, "0001", "tickets/open/0001-a.md");
    assert!(line.starts_with("removed tickets/open/0001-a.md"), "{line}");
    assert!(!there);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn an_untracked_ticket_not_done_yet_is_left_and_named() {
    let dir = checkout("not-done");
    write(&dir, "tickets/open/0003-c.md", "new");
    let (line, there) = after(&dir, "0003", "tickets/open/0003-c.md");
    assert!(
        line.contains("0003-c.md") && line.contains("isn't in tickets/done/"),
        "{line}"
    );
    assert!(there);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_tracked_ticket_and_a_modified_one_are_left_and_named() {
    let dir = checkout("tracked");
    // Done on origin's main since this checkout's commit.
    write(&dir, "tickets/done/0002-b.md", "done");
    git_in(&dir, &["add", "tickets/done"]);
    git_in(&dir, &["commit", "--quiet", "-m", "done"]);
    git_in(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git_in(&dir, &["reset", "--quiet", "--hard", "HEAD~1"]);
    let (line, there) = after(&dir, "0002", "tickets/open/0002-b.md");
    assert!(line.contains("0002-b.md: tracked here: a merge"), "{line}");
    assert!(there);
    write(&dir, "tickets/open/0002-b.md", "changed");
    let (line, there) = after(&dir, "0002", "tickets/open/0002-b.md");
    assert!(line.contains("tracked here, with changes"), "{line}");
    assert!(there);
    let _ = std::fs::remove_dir_all(&dir);
}
