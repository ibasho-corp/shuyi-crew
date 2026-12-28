//! `pr-state` and `pr-wait` with a fake `gh`, and `landed` on a real
//! repository in a temporary folder.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

use super::super::sessions::{Ran, Runner, System};
use super::*;

/// A `git` whose `origin` is `o/r`, and a `gh` that lists `prs` and ends a
/// listen with `listen`.
struct Fake {
    prs: &'static str,
    listen: Ran,
    calls: RefCell<Vec<String>>,
}

fn ran(code: i32, stdout: &str, stderr: &str) -> Ran {
    Ran {
        ok: code == 0,
        code: Some(code),
        stdout: stdout.to_owned(),
        stderr: stderr.to_owned(),
    }
}

impl Fake {
    fn new(prs: &'static str, listen: Ran) -> Self {
        Self {
            prs,
            listen,
            calls: RefCell::default(),
        }
    }
}

impl Runner for Fake {
    fn run(&self, _: &Path, program: &str, args: &[&str]) -> Result<Ran, String> {
        self.calls
            .borrow_mut()
            .push(format!("{program} {}", args.join(" ")));
        Ok(match (program, args[0]) {
            ("git", _) => ran(0, "https://github.com/o/r.git\n", ""),
            ("gh", "pr") => ran(0, self.prs, ""),
            _ => self.listen.clone(),
        })
    }
}

const OPEN_AFTER_CLOSED: &str = r#"[{"url":"https://github.com/o/r/pull/9","state":"CLOSED","isCrossRepository":false},{"url":"https://github.com/o/r/pull/7","state":"OPEN","isCrossRepository":false}]"#;

#[test]
fn pr_state_is_the_open_ones_else_the_newest_and_never_a_forks() {
    let state = |prs| pr_state(Path::new("."), "t0134-x", &Fake::new(prs, ran(0, "", "")));
    let says = |word: &str| Ok(word.to_owned());
    assert_eq!(state(OPEN_AFTER_CLOSED), says("open"));
    assert_eq!(state("[]"), says("none"));
    // `land` merges no draft (ticket 0132).
    assert_eq!(
        state(r#"[{"url":"u","state":"OPEN","isDraft":true,"isCrossRepository":false}]"#),
        says("draft")
    );
    assert_eq!(
        state(
            r#"[{"url":"u","state":"OPEN","isCrossRepository":true},{"url":"v","state":"MERGED","isCrossRepository":false},{"url":"w","state":"CLOSED","isCrossRepository":false}]"#
        ),
        says("merged")
    );
    // The commit that merged, on `main` only (ticket 0252).
    assert_eq!(
        state(
            r#"[{"url":"v","state":"MERGED","isCrossRepository":false,"baseRefName":"main","headRefOid":"c0"}]"#
        ),
        says("merged\nhead c0")
    );
    assert_eq!(
        state(
            r#"[{"url":"v","state":"MERGED","isCrossRepository":false,"baseRefName":"t1-x","headRefOid":"c0"}]"#
        ),
        says("merged")
    );
    assert_eq!(
        state(r#"[{"url":"w","state":"CLOSED","isCrossRepository":false}]"#),
        says("closed")
    );
    assert!(state("no json").is_err());
}

#[test]
fn pr_wait_listens_for_the_six_events_and_a_timeout_is_no_failure() {
    for listen in [ran(0, "{}", ""), ran(LISTEN_TIMED_OUT, "", "")] {
        let gh = Fake::new(OPEN_AFTER_CLOSED, listen);
        assert_eq!(pr_wait(Path::new("."), "t0134-x", &gh), Ok(()));
        let calls = gh.calls.borrow();
        let last = calls.last().map_or("", String::as_str);
        assert!(
            last.starts_with("gh event listen --resource https://github.com/o/r/pull/7 --event "),
            "{last}"
        );
        assert!(last.ends_with(" --timeout 900s"), "{last}");
        for event in [
            "state.changed",
            "head.changed",
            "merge_conflict",
            "check_suite.status.changed",
            "review.submitted",
            "comment.created",
        ] {
            let name = format!("com.github.pull_request.{event}.v1");
            assert_eq!(last.matches(&name).count(), 1, "{name}: {last}");
        }
    }
}

#[test]
fn pr_wait_fails_where_it_cant_listen_or_nothing_is_open() {
    let old = Fake::new(
        OPEN_AFTER_CLOSED,
        ran(1, "", "unknown command \"event\" for \"gh\""),
    );
    let why = pr_wait(Path::new("."), "t0134-x", &old);
    assert!(
        why.as_ref().is_err_and(|e| e.contains("unknown command")),
        "{why:?}"
    );
    let none = Fake::new("[]", ran(0, "", ""));
    assert!(pr_wait(Path::new("."), "t0134-x", &none).is_err());
    assert!(!none.calls.borrow().iter().any(|c| c.contains("event")));
}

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
