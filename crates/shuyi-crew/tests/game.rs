//! A game's work items and decisions against real git (ticket 3709):
//! `shuyi-crew new`, `list`, `ready` and `check` in a temporary
//! repository with no remote, whose ids are reserved as local refs.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A game's `shuyi-crew.ron`: its items are its own `work/` folder, read
/// by this build's `shuyi-crew ready`.
fn ron() -> String {
    let exe = env!("CARGO_BIN_EXE_shuyi-crew").replace('\\', "/");
    format!(
        r#"(
    version: 1,
    commands: (
        items: "\"{exe}\" ready",
        items_none: Some("No work item is ready."),
        footprint: "echo {{id}}",
        conflicts: "echo {{ids}}",
        checks: [],
    ),
)
"#
    )
}

/// A test's scratch folder, removed when the test ends.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> Scratch {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("game-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    Scratch(dir)
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn crew(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

/// A game on `main`, its `shuyi-crew.ron` committed, no remote.
fn game(name: &str) -> Scratch {
    let dir = scratch(name);
    git(&dir.0, &["init", "--quiet", "--initial-branch=main"]);
    git(&dir.0, &["config", "user.name", "Test"]);
    git(&dir.0, &["config", "user.email", "test@example.com"]);
    git(&dir.0, &["config", "core.autocrlf", "false"]);
    fs::write(dir.0.join("shuyi-crew.ron"), ron()).unwrap_or_else(|e| panic!("{e}"));
    git(&dir.0, &["add", "--all"]);
    git(&dir.0, &["commit", "--quiet", "-m", "start"]);
    dir
}

fn new_entry(dir: &Path, args: &[&str]) -> String {
    let out = crew(dir, args);
    assert!(out.status.success(), "{args:?}: {out:?}");
    stdout(&out).trim().to_owned()
}

/// Sets `blocked_by` of the item at `path`.
fn block(dir: &Path, path: &str, on: &str) {
    let file = dir.join(path);
    let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}"));
    let text = text.replacen("blocked_by: []", &format!("blocked_by: [\"{on}\"]"), 1);
    fs::write(&file, text).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn new_entries_are_reserved_and_pass_the_check_and_a_cycle_fails_it_naming_both() {
    let dir = game("cycle");
    let dir = &dir.0;
    assert_eq!(
        new_entry(dir, &["new", "work", "The player jumps"]),
        "work/W-0001.md"
    );
    assert_eq!(
        new_entry(dir, &["new", "work", "The player falls"]),
        "work/W-0002.md"
    );
    assert_eq!(
        new_entry(
            dir,
            &[
                "new",
                "decision",
                "Jumps hang 0.25 s",
                "--by",
                "Nick",
                "--words",
                "floatier"
            ]
        ),
        "decisions/D-0001.ron"
    );
    // Each id is reserved, as a local ref: the game has no remote.
    let refs = git(
        dir,
        &[
            "for-each-ref",
            "--format=%(refname)",
            "refs/shuyi-crew/ids/",
        ],
    );
    let refs: Vec<&str> = refs.lines().collect();
    assert_eq!(
        refs,
        [
            "refs/shuyi-crew/ids/decision/0001",
            "refs/shuyi-crew/ids/work/0001",
            "refs/shuyi-crew/ids/work/0002",
        ]
    );

    let check = crew(dir, &["check"]);
    assert!(check.status.success(), "{check:?}");
    assert!(stdout(&check).contains("check: passes"), "{check:?}");
    assert_eq!(
        stdout(&crew(dir, &["ready"])),
        "W-0001  The player jumps\nW-0002  The player falls\n"
    );
    let list = stdout(&crew(dir, &["list"]));
    assert!(list.contains("W-0001  open"), "{list}");
    assert!(
        list.contains("D-0001  standing         Jumps hang 0.25 s"),
        "{list}"
    );

    // The game's `items` command is `ready`.
    let items = crew(dir, &["items"]);
    assert!(items.status.success(), "{items:?}");
    assert!(stdout(&items).starts_with("W-0001"), "{items:?}");

    block(dir, "work/W-0001.md", "W-0002");
    block(dir, "work/W-0002.md", "W-0001");
    let check = crew(dir, &["check"]);
    assert_eq!(check.status.code(), Some(1), "{check:?}");
    let said = stdout(&check);
    assert!(said.contains("cycle  in a cycle: W-0001 W-0002"), "{said}");
    assert_eq!(stdout(&crew(dir, &["ready"])), "No work item is ready.\n");
}

#[test]
fn a_committed_entry_is_never_given_again_and_its_reservation_is_pruned() {
    let dir = game("taken");
    let dir = &dir.0;
    assert_eq!(new_entry(dir, &["new", "work", "A"]), "work/W-0001.md");
    git(dir, &["add", "--all"]);
    git(dir, &["commit", "--quiet", "-m", "W-0001"]);
    // On main, its reservation is let go by the next reserving run.
    assert_eq!(new_entry(dir, &["new", "work", "B"]), "work/W-0002.md");
    let refs = || {
        git(
            dir,
            &[
                "for-each-ref",
                "--format=%(refname)",
                "refs/shuyi-crew/ids/work/",
            ],
        )
    };
    assert_eq!(refs(), "refs/shuyi-crew/ids/work/0002");
    // Gone from main, it is still in main's history: never given again.
    git(dir, &["rm", "--quiet", "work/W-0001.md"]);
    git(dir, &["commit", "--quiet", "-m", "drop W-0001"]);
    fs::remove_file(dir.join("work/W-0002.md")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(new_entry(dir, &["new", "work", "C"]), "work/W-0003.md");
    assert_eq!(
        refs(),
        "refs/shuyi-crew/ids/work/0002\nrefs/shuyi-crew/ids/work/0003"
    );
}

#[test]
fn a_superseded_decision_still_standing_fails_the_check() {
    let dir = game("superseded");
    let dir = &dir.0;
    for rule in ["old", "new"] {
        new_entry(
            dir,
            &["new", "decision", rule, "--by", "Nick", "--words", rule],
        );
    }
    let file = dir.join("decisions/D-0002.ron");
    let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}"));
    let text = text.replacen("supersedes: []", "supersedes: [\"D-0001\"]", 1);
    assert!(text.contains("\"D-0001\""), "{text}");
    fs::write(&file, text).unwrap_or_else(|e| panic!("{e}"));
    let check = crew(dir, &["check"]);
    assert_eq!(check.status.code(), Some(1), "{check:?}");
    assert!(
        stdout(&check).contains("superseded-standing  D-0001 is superseded by D-0002"),
        "{check:?}"
    );
}
