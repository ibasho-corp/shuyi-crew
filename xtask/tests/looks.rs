//! A branch that changes how Shuyi Studio looks fails the ticket lint while
//! its ticket isn't `sign-off` (ticket 0132), on a repository of its own.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::looks::check;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap_or_else(|e| panic!("{e}"));
    }
    fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
}

fn ticket(status: &str, need: &str) -> String {
    format!("---\nid: \"0001\"\ntitle: A\nstatus: {status}\nnick_input: {need}\n---\n\nA.\n")
}

const OPEN: &str = "tickets/open/0001-a.md";
const DONE: &str = "tickets/done/0001-a.md";
const PANE: &str = "studio/hooks/register.tsx";
const MANIFEST: &str = "studio/plugin.json";

/// A folder of one run of one test, gone after it.
struct Folder(PathBuf);

impl std::ops::Deref for Folder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A repository whose `main` has a pane, a manifest and ticket 0001 to do,
/// on a branch of it.
fn branch(name: &str) -> Folder {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("looks")
        .join(format!("{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    write(&dir, PANE, "the pane\n");
    write(
        &dir,
        MANIFEST,
        "{\n  \"version\": \"1\",\n  \"description\": \"A\"\n}\n",
    );
    write(&dir, OPEN, &ticket("todo", "none"));
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "start"]);
    git(&dir, &["switch", "--quiet", "-c", "t0001-a"]);
    Folder(dir)
}

/// The branch finishes its ticket, which says it needs `need` of Nick.
fn finish(dir: &Path, need: &str) {
    git(dir, &["rm", "--quiet", "--ignore-unmatch", OPEN]);
    write(dir, DONE, &ticket("done", need));
}

fn said(dir: &Path) -> Option<String> {
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "--allow-empty", "-m", "work"]);
    let tree = git(dir, &["ls-tree", "-r", "--name-only", "main"]);
    let tree: Vec<String> = tree.lines().map(str::to_owned).collect();
    check(dir, "main", &tree).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn a_forgotten_sign_off_fails_and_a_given_one_passes() {
    let dir = branch("forgotten");
    write(&dir, PANE, "another pane\n");
    finish(&dir, "none");
    let why = said(&dir).unwrap_or_default();
    for part in [PANE, "done/0001-a.md", "nick_input: sign-off"] {
        assert!(why.contains(part), "{part}: {why}");
    }
    finish(&dir, "sign-off");
    assert_eq!(said(&dir), None);
}

#[test]
fn a_ticket_in_progress_counts_and_no_ticket_at_all_fails() {
    let dir = branch("in-progress");
    write(&dir, PANE, "another pane\n");
    let why = said(&dir).unwrap_or_default();
    assert!(why.contains("works no ticket"), "{why}");
    write(&dir, OPEN, &ticket("in-progress", "none"));
    let why = said(&dir).unwrap_or_default();
    assert!(why.contains("open/0001-a.md"), "{why}");
    write(&dir, OPEN, &ticket("in-progress", "sign-off"));
    assert_eq!(said(&dir), None);
}

#[test]
fn a_change_that_draws_nothing_needs_no_sign_off() {
    let dir = branch("draws-nothing");
    write(&dir, "studio/tests/pane.test.tsx", "a test\n");
    write(&dir, "docs/a.md", "a doc\n");
    write(
        &dir,
        MANIFEST,
        "{\n  \"version\": \"2\",\n  \"description\": \"A\"\n}\n",
    );
    finish(&dir, "none");
    assert_eq!(said(&dir), None);
    write(
        &dir,
        MANIFEST,
        "{\n  \"version\": \"2\",\n  \"description\": \"B\"\n}\n",
    );
    assert!(said(&dir).is_some());
}

/// A pane file moved out of the way, or removed, changes the look too.
#[test]
fn a_removed_pane_file_counts() {
    let dir = branch("removed");
    git(&dir, &["rm", "--quiet", PANE]);
    finish(&dir, "none");
    assert!(said(&dir).is_some_and(|why| why.contains(PANE)));
}
