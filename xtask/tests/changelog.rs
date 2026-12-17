//! A released changelog section stays as it was released (ticket 0071),
//! in scratch repositories whose `CHANGELOG.md` was tagged `v0.1.0`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::changelog::check_repository;

/// The changelog as released at `v0.1.0`.
const RELEASED: &str = "\
# Changelog

Intro.

## 0.1.0 — the first release

- Does a thing (0002).
- Does another (0003).
";

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// A repository whose `CHANGELOG.md` is `RELEASED`, tagged `v0.1.0`.
fn released(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("changelog")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    git(&dir, &["config", "user.name", "test"]);
    git(&dir, &["config", "user.email", "test@example.invalid"]);
    git(&dir, &["config", "commit.gpgsign", "false"]);
    git(&dir, &["config", "tag.gpgsign", "false"]);
    git(&dir, &["config", "core.autocrlf", "false"]);
    write(&dir, RELEASED);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "0.1.0"]);
    git(&dir, &["tag", "-a", "v0.1.0", "-m", "0.1.0"]);
    dir
}

fn write(dir: &Path, text: &str) {
    fs::write(dir.join("CHANGELOG.md"), text).unwrap_or_else(|e| panic!("{e}"));
}

/// `RELEASED` with an `## Unreleased` section holding `lines` above it.
fn with_unreleased(lines: &str) -> String {
    RELEASED.replace("## 0.1.0", &format!("## Unreleased\n\n{lines}## 0.1.0"))
}

fn one_error(dir: &Path, expected: &[&str]) {
    let errors = check_repository(dir);
    assert_eq!(errors.len(), 1, "{errors:?}");
    for part in expected {
        assert!(errors[0].contains(part), "no `{part}` in {errors:?}");
    }
}

#[test]
fn a_line_added_under_a_released_section_fails() {
    let dir = released("added-under-released");
    write(
        &dir,
        &with_unreleased("").replace(
            "- Does another (0003).",
            "- Does another (0003).\n- Does a third (0004).",
        ),
    );
    one_error(
        &dir,
        &["`## 0.1.0`", "`v0.1.0`", "`## Unreleased`", "Does a third"],
    );
}

#[test]
fn a_line_under_unreleased_passes() {
    let dir = released("line-under-unreleased");
    write(&dir, &with_unreleased("- Does a third (0004).\n\n"));
    assert_eq!(check_repository(&dir), Vec::<String>::new());
}

#[test]
fn no_unreleased_while_the_newest_section_is_tagged_fails() {
    let dir = released("no-unreleased");
    // The changelog as tagged: nothing changed, but no place for a line.
    one_error(&dir, &["`## 0.1.0`", "`v0.1.0`", "`## Unreleased`"]);
}

#[test]
fn unreleased_below_a_released_section_fails() {
    let dir = released("unreleased-below");
    write(
        &dir,
        &format!("{RELEASED}\n## Unreleased\n\n- New (0004).\n"),
    );
    one_error(&dir, &["`v0.1.0`", "first section must be `## Unreleased`"]);
}

#[test]
fn a_released_section_removed_fails() {
    let dir = released("section-removed");
    write(&dir, "# Changelog\n\n## Unreleased\n");
    one_error(&dir, &["`## 0.1.0`", "`v0.1.0`", "gone"]);
}

#[test]
fn line_endings_dont_count() {
    let dir = released("crlf");
    write(&dir, &with_unreleased("").replace('\n', "\r\n"));
    assert_eq!(check_repository(&dir), Vec::<String>::new());
}

#[test]
fn the_newest_section_may_await_its_tag() {
    let dir = released("release-prepared");
    // The release PR: Unreleased's lines become 0.2.0, not tagged yet.
    write(
        &dir,
        &RELEASED.replace(
            "## 0.1.0",
            "## 0.2.0 — next\n\n- Does a third (0004).\n\n## 0.1.0",
        ),
    );
    assert_eq!(check_repository(&dir), Vec::<String>::new());
}

#[test]
fn an_older_section_without_its_tag_fails() {
    let dir = released("tags-missing");
    // As in a shallow clone without tags.
    git(&dir, &["tag", "--delete", "v0.1.0"]);
    write(
        &dir,
        &with_unreleased("").replace("## 0.1.0", "## 0.2.0 — next\n\n- New (0004).\n\n## 0.1.0"),
    );
    one_error(&dir, &["`## 0.1.0`", "`v0.1.0`", "git fetch --tags"]);
}

#[test]
fn a_tag_without_a_changelog_freezes_nothing() {
    let dir = released("tag-before-changelog");
    git(&dir, &["rm", "--quiet", "CHANGELOG.md"]);
    fs::write(dir.join("README.md"), "x").unwrap_or_else(|e| panic!("{e}"));
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "before"]);
    git(&dir, &["tag", "-a", "v0.0.1", "-m", "0.0.1"]);
    write(&dir, &with_unreleased(""));
    assert_eq!(check_repository(&dir), Vec::<String>::new());
}
