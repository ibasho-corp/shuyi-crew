//! `shuyi-crew pr-size` (ticket 0273) in scratch repositories: each setting
//! with it and without, the limits of both projects it was made for, and
//! what it says when git can't tell.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

/// Shuyi Engine's section, as its ticket writes it, and the `tickets` one
/// that its `Size:` line needs.
const ENGINE: &str = r#"
    tickets: Some((
        pull_requests: Some((
            works: ["[{id}] "],
            writes: ["Ticket {id}: "],
            none: (titles: ["Release "]),
            branch: Some("t{id}-"),
            ticket_paths: ["tickets/**"],
        )),
    )),
    pr_size: Some((
        warn: Some(1000),
        limit: Some(1500),
        over_limit: NeedsReason,
        left_out: ["**/*.snap", "**/golden/**", "**/*.schema.json", "**/Cargo.lock", ".agents/skills/**"],
        apart: ["tickets/**"],
        exempt: ["dependabot/**", "sonar/**"],
        kinds: {"tests": ["**/tests/**"], "docs": ["docs/**", "**/*.md"]},
    )),
"#;
/// The game's.
const GAME: &str = r#"
    pr_size: Some((
        warn: Some(2000),
        limit: Some(3000),
        over_limit: Warn,
        generated: true,
        moved_once: true,
        exempt: ["engine-pin/**", "sonar/**"],
    )),
"#;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).unwrap_or_else(|e| panic!("{e}"));
    }
    fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
}

/// `n` lines, none like another's of another `word`.
fn lines(word: &str, n: usize) -> String {
    use std::fmt::Write as _;
    (0..n).fold(String::new(), |mut text, i| {
        let _ = writeln!(text, "{word} says this is its line number {i}");
        text
    })
}

/// A project whose `shuyi-crew.ron` has `sections`, on the branch `work`
/// from `origin/main`, which has `files` too. No `origin` is a repository:
/// the name of its `main` is all that is read.
fn project(name: &str, sections: &str, files: &[(&str, &str)]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("pr-size")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    for (key, value) in [
        ("user.name", "test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.autocrlf", "false"),
    ] {
        git(&dir, &["config", key, value]);
    }
    let ron = format!(
        "(version: 1, commands: (items: \"x\", footprint: \"x {{id}}\", conflicts: \"x {{ids}}\", \
         checks: []),{sections})\n"
    );
    write(&dir, "shuyi-crew.ron", &ron);
    for (path, text) in files {
        write(&dir, path, text);
    }
    commit(&dir);
    git(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(&dir, &["switch", "--quiet", "-c", "work"]);
    dir
}

/// A project with these settings of `pr_size`.
fn with(name: &str, settings: &str, files: &[(&str, &str)]) -> PathBuf {
    project(name, &format!("pr_size: Some(({settings})),"), files)
}

fn commit(dir: &Path) {
    git(dir, &["add", "--all"]);
    git(dir, &["commit", "--quiet", "-m", "work"]);
}

fn size(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .arg("pr-size")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

/// Whether it exited 0, and all it said.
fn said(out: &Output) -> (bool, String) {
    let text = [&out.stdout[..], &out.stderr[..]].concat();
    let text = String::from_utf8_lossy(&text).into_owned();
    (out.status.success(), text)
}

fn json(dir: &Path, args: &[&str]) -> Value {
    let out = size(dir, &[args, &["--json"]].concat());
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}: {out:?}"))
}

fn counted(dir: &Path) -> u64 {
    json(dir, &[])["counted"].as_u64().unwrap_or(u64::MAX)
}

/// A done ticket whose completion notes are `notes`.
fn done(notes: &str) -> String {
    format!(
        "---\nid: \"0007\"\ntitle: A title\nstatus: done\n---\n\n# 0007 — A title\n\n\
         Size: 2000 counted lines, not in the notes\n\n## Completion notes\n\n{notes}\n"
    )
}

#[test]
fn the_same_two_thousand_lines_fail_the_engine_without_a_reason_and_pass_the_game() {
    let engine = project("engine", ENGINE, &[("tickets/done/0001-old.md", "old\n")]);
    write(&engine, "src/a.rs", &lines("a", 2000));
    commit(&engine);
    let args = [
        "--strict",
        "--title",
        "[0007] A title",
        "--branch",
        "t0007-x",
    ];
    let (ok, text) = said(&size(&engine, &args));
    assert!(!ok, "{text}");
    assert!(
        text.contains("error: 2,000 counted lines are past the limit"),
        "{text}"
    );
    assert!(text.contains("0007, which isn't in done/ yet"), "{text}");
    // By hand it only warns.
    let (ok, text) = said(&size(&engine, &args[1..]));
    assert!(
        ok && text.contains("warning: 2,000 counted lines"),
        "{text}"
    );

    for (notes, passes, why) in [
        ("Size: 2000 counted lines, one table in one piece", true, ""),
        ("- **Size:** big", false, "write it as"),
        ("Nothing of it.", false, "no `Size:` line"),
        (
            "Size: 1500 counted lines, one table in one piece",
            false,
            "it says 1,500",
        ),
        ("Size: 2000 counted lines, sorry", false, "say why"),
        (
            "Size: 2000 counted lines\nFollow-ups: none, as it is whole",
            false,
            "say why",
        ),
        (
            "Size: 2000 counted lines, the Guard: line's table",
            true,
            "",
        ),
    ] {
        write(&engine, "tickets/done/0007-x.md", &done(notes));
        let (ok, text) = said(&size(&engine, &args));
        assert_eq!(ok, passes, "{notes}: {text}");
        assert_eq!(text.contains("error:"), !passes, "{notes}: {text}");
        assert!(text.contains(why), "{notes}: {text}");
    }
    // Another ticket's reason is none of this one's.
    let (ok, text) = said(&size(&engine, &["--strict", "--title", "[0008] Another"]));
    assert!(!ok, "{text}");

    let game = project("game", GAME, &[]);
    write(&game, "src/a.rs", &lines("a", 2000));
    commit(&game);
    let (ok, text) = said(&size(&game, &["--strict"]));
    assert!(ok && !text.contains("warning"), "{text}");
    write(&game, "src/b.rs", "one more\n");
    let (ok, text) = said(&size(&game, &["--strict"]));
    assert!(
        ok && text.contains("warning: 2,001 counted lines are past"),
        "{text}"
    );
    write(&game, "src/b.rs", &lines("b", 1001));
    let (ok, text) = said(&size(&game, &["--strict"]));
    assert!(
        ok && text.contains("past the limit of a pull request, 3,000"),
        "{text}"
    );
}

#[test]
fn every_kind_of_change_is_counted_and_a_binary_file_is_not() {
    let old = lines("old", 20);
    let files = [
        ("old.rs", old.as_str()),
        ("gone.rs", "a\nb\n"),
        ("edit.rs", "a\nb\n"),
    ];
    let dir = with("changes", "", &files);
    git(&dir, &["mv", "old.rs", "new name.rs"]);
    commit(&dir);
    // Staged, not staged, not tracked and ignored.
    write(&dir, "edit.rs", "a\nc\n");
    git(&dir, &["rm", "--quiet", "gone.rs"]);
    write(&dir, "new/é [1].rs", "1\n2\n3");
    write(&dir, "image.bin", "a\0b\n");
    write(&dir, ".git/info/exclude", "ignored\n");
    write(&dir, "ignored", "1\n");
    let status = git(&dir, &["status", "--porcelain"]);
    let index = fs::read(dir.join(".git/index")).unwrap_or_else(|e| panic!("{e}"));
    let answer = json(&dir, &[]);
    assert_eq!(answer["counted"], 7, "{answer}");
    let largest = answer["largest"].to_string();
    assert!(
        largest.contains("é [1].rs") && !largest.contains("image"),
        "{largest}"
    );
    assert_eq!(answer["level"], "under");
    // It changed nothing.
    assert_eq!(git(&dir, &["status", "--porcelain"]), status);
    let after = fs::read(dir.join(".git/index")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(after, index);
}

#[test]
fn main_going_on_and_a_merge_of_it_count_nothing() {
    let dir = with("merge", "", &[]);
    write(&dir, "mine.rs", "1\n2\n");
    commit(&dir);
    git(&dir, &["switch", "--quiet", "main"]);
    write(&dir, "theirs.rs", &lines("t", 50));
    commit(&dir);
    git(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(&dir, &["switch", "--quiet", "work"]);
    assert_eq!(counted(&dir), 2);
    git(
        &dir,
        &["merge", "--quiet", "--no-commit", "--no-ff", "main"],
    );
    assert_eq!(counted(&dir), 2, "a merge not committed yet");
    git(&dir, &["commit", "--quiet", "-m", "merge"]);
    assert_eq!(counted(&dir), 2);
}

#[test]
fn each_list_and_switch_changes_the_count_only_where_it_is_set() {
    let attributes = "made/a.rs linguist-generated\nmade/b.rs linguist-generated=true\n\
                      made/c.rs -linguist-generated\n";
    let change = |name: &str, settings: &str| {
        let dir = with(name, settings, &[(".gitattributes", attributes)]);
        write(&dir, "made/a.rs", &lines("a", 1));
        write(&dir, "made/b.rs", &lines("b", 2));
        write(&dir, "made/c.rs", &lines("c", 4));
        write(&dir, "x/golden/t.txt", &lines("t", 8));
        write(&dir, "tickets/1.md", &lines("m", 16));
        json(&dir, &[])
    };
    let none = change("none", "");
    assert_eq!(none["counted"], 31, "{none}");
    assert_eq!(none["kinds"], serde_json::json!({}));
    let out = change("left-out", "left_out: [\"**/golden/**\"]");
    assert_eq!((&out["counted"], &out["left_out"]), (&23.into(), &8.into()));
    let apart = change("apart", "apart: [\"tickets/**\"]");
    assert_eq!(
        (&apart["counted"], &apart["apart"]),
        (&15.into(), &16.into())
    );
    let made = change("generated", "generated: true");
    assert_eq!(
        (&made["counted"], &made["left_out"]),
        (&28.into(), &3.into())
    );
    let kinds = change("kinds", "kinds: {\"docs\": [\"**/*.md\"]}");
    assert_eq!(kinds["counted"], 31);
    assert_eq!(kinds["kinds"], serde_json::json!({"docs": 16, "other": 15}));
}

#[test]
fn a_moved_block_counts_once_only_with_moved_once() {
    let block = lines("moved", 10);
    let both = format!("{}{block}", lines("stays", 5));
    let settings = "moved_once: true, left_out: [\"golden/**\"]";
    for (name, settings, want) in [("twice", "", 20), ("once", settings, 10)] {
        let dir = with(name, settings, &[("a.rs", &both), ("b.rs", "b\n")]);
        write(&dir, "a.rs", &lines("stays", 5));
        write(
            &dir,
            "b.rs",
            &format!("b\n{}", block.replace("moved", "    moved")),
        );
        assert_eq!(counted(&dir), want, "{name}: to a file that was there");
        write(&dir, "b.rs", "b\n");
        write(&dir, "new.rs", &block);
        assert_eq!(counted(&dir), want, "{name}: to one git doesn't track");
        commit(&dir);
        assert_eq!(counted(&dir), want, "{name}: committed");
    }
    // A glob that names a folder names none of its files, and a path may hold
    // what git quotes.
    let dir = with(
        "once-folder",
        "moved_once: true, left_out: [\"foo\"]",
        &[("é.rs", &both)],
    );
    write(&dir, "é.rs", &lines("stays", 5));
    write(&dir, "foo/b.rs", &block);
    assert_eq!(counted(&dir), 10);
    // Nor where the files left out are too many to name to git.
    let dir = with(
        "once-many",
        "moved_once: true, left_out: [\"foo\", \"out/**\"]",
        &[("é.rs", &both)],
    );
    write(&dir, "é.rs", &lines("stays", 5));
    write(&dir, "foo/b.rs", &block);
    let long = "long".repeat(25);
    for n in 0..200 {
        write(&dir, &format!("out/{long}{n}"), &block);
    }
    assert_eq!(counted(&dir), 10);
    // Where it went to a file that is left out, its going counts.
    let dir = with("once-out", settings, &[("a.rs", &both)]);
    write(&dir, "a.rs", &lines("stays", 5));
    write(&dir, "golden/a.rs", &block);
    assert_eq!(counted(&dir), 10);
}

#[test]
fn an_exempt_branch_and_a_pull_request_without_a_ticket_have_no_limit() {
    let engine = project("exempt", ENGINE, &[]);
    write(&engine, "src/a.rs", &lines("a", 1600));
    let fails = |args: &[&str]| {
        let (ok, text) = said(&size(&engine, &[&["--strict"], args].concat()));
        assert_eq!(ok, text.contains("no limit: "), "{args:?}: {text}");
        !ok
    };
    assert!(fails(&[]));
    assert!(fails(&["--branch", "t0007-x"]));
    assert!(fails(&["--title", "[0007] A title"]));
    assert!(!fails(&["--branch", "sonar/x"]));
    assert!(!fails(&["--title", "Release 1.0.0"]));
    assert!(!fails(&["--title", "Ticket 0007: A title"]));

    // Without a title, one that changes only tickets is one that writes them.
    let sections = ENGINE.replace("apart: [\"tickets/**\"],", "");
    let writes = project("writes", &sections, &[]);
    write(&writes, "tickets/open/0007-x.md", &lines("x", 1600));
    let (ok, text) = said(&size(&writes, &["--strict"]));
    assert!(
        ok && text.contains("no limit: it only writes tickets"),
        "{text}"
    );
    write(&writes, "image.bin", "a\0b\n");
    assert!(
        !said(&size(&writes, &["--strict"])).0,
        "a binary file is no ticket"
    );
}

#[test]
fn the_base_can_be_named_and_the_five_largest_files_are_shown() {
    let dir = with("largest", "kinds: {\"tests\": [\"t/**\"]}", &[]);
    for n in 1..=6 {
        write(&dir, &format!("t/{n}.rs"), &lines("t", n * 200));
    }
    commit(&dir);
    let (ok, text) = said(&size(&dir, &[]));
    assert!(ok && text.starts_with("4,200 counted lines"), "{text}");
    assert!(text.contains("by kind: tests 4,200"), "{text}");
    assert!(text.contains("    1,200  t/6.rs\n"), "{text}");
    assert!(!text.contains("t/1.rs"), "{text}");
    assert_eq!(json(&dir, &["--base", "HEAD"])["counted"], 0);
}

#[test]
fn what_cant_be_measured_is_one_line_and_fails_only_strict() {
    let dir = with("no-origin", "limit: Some(1)", &[]);
    write(&dir, "a.rs", "1\n2\n");
    git(&dir, &["update-ref", "-d", "refs/remotes/origin/main"]);
    let broken = with("broken", "limit: Some(1)", &[]);
    fs::write(broken.join(".git/index"), "no index").unwrap_or_else(|e| panic!("{e}"));
    for dir in [dir, broken] {
        let (ok, text) = said(&size(&dir, &[]));
        assert!(ok, "{text}");
        assert_eq!(text.lines().count(), 1, "{text}");
        assert!(text.contains("size couldn't be measured: "), "{text}");
        assert!(!said(&size(&dir, &["--strict"])).0);
    }
}

#[test]
fn without_the_section_it_says_so_and_exits_0() {
    let dir = project("no-section", "", &[]);
    write(&dir, "a.rs", "1\n");
    let (ok, text) = said(&size(&dir, &["--strict"]));
    assert!(ok, "{text}");
    assert_eq!(text.lines().count(), 1, "{text}");
    assert!(text.contains("names no `pr_size` section"), "{text}");
}
