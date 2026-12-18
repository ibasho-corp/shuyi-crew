//! No tracked file is a copy of another (ticket 0085): `cargo xtask
//! copies` on scratch repositories, and on this one.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::copies::{Duplicate, EXCEPTIONS, Exception, MIN_BYTES, find};

/// A text longer than [`MIN_BYTES`], `seed` making it its own.
fn long(seed: &str) -> String {
    format!(
        "{seed}\n{}\n",
        "a line of text that is long enough. ".repeat(4)
    )
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A repository named `name` whose tracked files are `files`, and one
/// untracked file equal to the first, which is never a copy.
fn repository(name: &str, files: &[(&str, &[u8])]) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("copies")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    git(&dir, &["config", "core.autocrlf", "false"]);
    for (path, text) in files {
        let at = dir.join(path);
        fs::create_dir_all(at.parent().unwrap_or(&dir)).unwrap_or_else(|e| panic!("{e}"));
        fs::write(&at, text).unwrap_or_else(|e| panic!("{e}"));
    }
    git(&dir, &["add", "."]);
    if let Some((_, text)) = files.first() {
        fs::write(dir.join("untracked.txt"), text).unwrap_or_else(|e| panic!("{e}"));
    }
    dir
}

const NONE: &[Exception] = &[];

#[test]
fn two_equal_tracked_files_fail_and_the_failure_names_both() {
    let text = long("the skill");
    let dir = repository(
        "two-equal",
        &[
            (".claude/skills/conduct/SKILL.md", text.as_bytes()),
            ("studio/skills/conduct/SKILL.md", text.as_bytes()),
            ("other.md", long("another").as_bytes()),
        ],
    );
    let copies = find(&dir, NONE).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        copies,
        [Duplicate {
            paths: vec![
                ".claude/skills/conduct/SKILL.md".to_owned(),
                "studio/skills/conduct/SKILL.md".to_owned(),
            ],
            bytes: text.len(),
        }]
    );
    let said = copies[0].to_string();
    for words in [
        "`.claude/skills/conduct/SKILL.md` and `studio/skills/conduct/SKILL.md`",
        "keep one and point at it",
        "tickets/README.md, *A check over two tracked files*",
        "xtask/src/copies.rs",
    ] {
        assert!(said.contains(words), "{words} not in: {said}");
    }
}

#[test]
fn line_endings_dont_hide_a_copy() {
    let text = long("crlf");
    let crlf = text.replace('\n', "\r\n");
    let dir = repository(
        "line-endings",
        &[("a.md", text.as_bytes()), ("b.md", crlf.as_bytes())],
    );
    let copies = find(&dir, NONE).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert_eq!(copies[0].paths, ["a.md", "b.md"]);
}

#[test]
fn short_files_and_listed_exceptions_pass() {
    let short = "x".repeat(MIN_BYTES);
    let license = long("license");
    let dir = repository(
        "pass",
        &[
            ("a/mod.rs", short.as_bytes()),
            ("b/mod.rs", short.as_bytes()),
            ("LICENSE-MIT", license.as_bytes()),
            ("crates/one/LICENSE-MIT", license.as_bytes()),
        ],
    );
    let listed = [Exception {
        glob: "**/LICENSE-MIT",
        why: "the test's",
    }];
    assert_eq!(find(&dir, &listed).unwrap_or_else(|e| panic!("{e}")), []);
    // Without the exception, the licenses are a copy and the short files
    // still aren't.
    let copies = find(&dir, NONE).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert_eq!(copies[0].paths, ["LICENSE-MIT", "crates/one/LICENSE-MIT"]);
}

#[test]
fn an_exception_covers_a_group_only_when_it_matches_every_path() {
    let text = long("fixture");
    let dir = repository(
        "partly-listed",
        &[
            ("fixtures/a.md", text.as_bytes()),
            ("docs/a.md", text.as_bytes()),
        ],
    );
    let listed = [Exception {
        glob: "fixtures/**",
        why: "the test's",
    }];
    let copies = find(&dir, &listed).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(copies.len(), 1, "{copies:?}");
    assert_eq!(copies[0].paths, ["docs/a.md", "fixtures/a.md"]);
}

#[test]
fn each_exception_says_why() {
    for e in EXCEPTIONS {
        assert!(
            e.why.split_whitespace().count() >= 8,
            "{}'s reason is too short to say why: {}",
            e.glob,
            e.why
        );
    }
}

#[test]
fn no_tracked_file_of_this_repository_is_a_copy_of_another() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let copies = find(&root, EXCEPTIONS).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        copies.is_empty(),
        "{}",
        copies
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("\n")
    );
}
