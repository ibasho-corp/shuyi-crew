//! A released changelog section stays as it was released (ticket 0071),
//! and each ticket's entry has a file of its own until `collect` (ticket
//! 0206), in scratch repositories whose `CHANGELOG.md` was tagged `v0.1.0`.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use xtask::changelog::{check_repository, collect};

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

/// Writes `text` as `changelog/<file>`.
fn entry(dir: &Path, file: &str, text: &str) {
    fs::create_dir_all(dir.join("changelog")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join("changelog").join(file), text).unwrap_or_else(|e| panic!("{e}"));
}

/// Writes a ticket file of the id `id`.
fn ticket(dir: &Path, id: &str) {
    let done = dir.join("tickets/done");
    fs::create_dir_all(&done).unwrap_or_else(|e| panic!("{e}"));
    fs::write(done.join(format!("{id}-t.md")), "x").unwrap_or_else(|e| panic!("{e}"));
}

/// Every file of `dir` but git's own, by path, with its text.
fn files(dir: &Path) -> BTreeMap<PathBuf, String> {
    let mut found = BTreeMap::new();
    for item in fs::read_dir(dir).unwrap_or_else(|e| panic!("{e}")) {
        let path = item.unwrap_or_else(|e| panic!("{e}")).path();
        if path.is_dir() && !path.ends_with(".git") {
            found.extend(files(&path));
        } else if path.is_file() {
            let bytes = fs::read(&path).unwrap_or_else(|e| panic!("{e}"));
            found.insert(path, String::from_utf8_lossy(&bytes).into_owned());
        }
    }
    found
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
        &[
            "`## 0.1.0`",
            "`v0.1.0`",
            "`changelog/<NNNN>.md`",
            "Does a third",
        ],
    );
}

#[test]
fn an_entry_under_unreleased_fails_and_in_its_own_file_passes() {
    let dir = released("line-under-unreleased");
    ticket(&dir, "0004");
    write(&dir, &with_unreleased("- Does a third (0004).\n\n"));
    one_error(&dir, &["`- Does a third (0004).`", "`changelog/<NNNN>.md`"]);
    write(&dir, &with_unreleased(""));
    entry(
        &dir,
        "0004.md",
        "### `shuyi-crew`\n\n- Does a third (0004).\n",
    );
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
    write(&dir, &format!("{RELEASED}\n## Unreleased\n"));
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

/// What `git` prints for `args`.
fn git_out(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

#[test]
fn two_branches_entries_merge_without_a_conflict() {
    let dir = released("two-branches");
    ticket(&dir, "0004");
    ticket(&dir, "0005");
    write(&dir, &with_unreleased(""));
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "base"]);
    for id in ["0004", "0005"] {
        git(&dir, &["switch", "--quiet", "-c", id, "main"]);
        entry(
            &dir,
            &format!("{id}.md"),
            &format!("### `shuyi-crew`\n\n- Does ({id}).\n"),
        );
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", id]);
    }
    let [a, b] = ["0004", "0005"].map(|id| git_out(&dir, &["diff", "--name-only", "main", id]));
    assert_eq!(a.trim(), "changelog/0004.md");
    assert_eq!(b.trim(), "changelog/0005.md");
    // `git` fails the test on a conflict: the merge exits 1.
    git(&dir, &["merge", "--quiet", "--no-edit", "0004"]);
    assert_eq!(check_repository(&dir), Vec::<String>::new());
}

#[test]
fn collect_writes_the_section_by_heading_and_id_and_removes_the_files() {
    let dir = released("collect");
    for id in ["0004", "0005", "0006"] {
        ticket(&dir, id);
    }
    write(&dir, &with_unreleased("").replace('\n', "\r\n"));
    entry(
        &dir,
        "0006.md",
        "### Shuyi Studio\n\n- Draws  \n  it (0006).\n\n### `shuyi-crew`\n\n- Says it (0006).\n",
    );
    entry(&dir, "0005.md", "### Shuyi Studio\n\n- Fits (0005).\n");
    entry(
        &dir,
        "0004.md",
        "### `shuyi-crew`\r\n\r\n- Does (0004).\r\n",
    );
    assert_eq!(collect(&dir, "0.1.1"), Ok(3));
    let text = fs::read_to_string(dir.join("CHANGELOG.md")).unwrap_or_else(|e| panic!("{e}"));
    let section = "\
## 0.1.1

### `shuyi-crew`

- Does (0004).
- Says it (0006).

### Shuyi Studio

- Fits (0005).
- Draws  
  it (0006).

";
    let expected = with_unreleased("").replace("## 0.1.0", &format!("{section}## 0.1.0"));
    assert_eq!(text, expected.replace('\n', "\r\n"));
    assert_eq!(
        fs::read_dir(dir.join("changelog"))
            .map(Iterator::count)
            .ok(),
        Some(0)
    );
    assert_eq!(check_repository(&dir), Vec::<String>::new());
}

/// A refusal: its name, the version asked for, the changelog, the files of
/// `changelog/` and what the error says.
type Refusal<'a> = (&'a str, &'a str, String, &'a [(&'a str, &'a str)], &'a str);

/// `collect`'s errors; none when it didn't refuse.
fn refused(dir: &Path, version: &str) -> Vec<String> {
    collect(dir, version).err().unwrap_or_default()
}

#[test]
fn collect_changes_nothing_when_it_refuses() {
    const GOOD: &str = "### `shuyi-crew`\n\n- Does (0004).\n";
    let cases: [Refusal; 7] = [
        (
            "section-exists",
            "0.1.0",
            with_unreleased(""),
            &[("0004.md", GOOD)],
            "already has",
        ),
        (
            "no-version",
            "next",
            with_unreleased(""),
            &[("0004.md", GOOD)],
            "isn't a version",
        ),
        (
            "no-unreleased",
            "0.1.1",
            RELEASED.to_owned(),
            &[("0004.md", GOOD)],
            "first section",
        ),
        (
            "entry-in-changelog",
            "0.1.1",
            with_unreleased("- Old (0003).\n\n"),
            &[("0004.md", GOOD)],
            "`- Old (0003).`",
        ),
        ("nothing", "0.1.1", with_unreleased(""), &[], "no entry"),
        (
            "one-bad-file",
            "0.1.1",
            with_unreleased(""),
            &[("0004.md", GOOD), ("0005.md", "")],
            "changelog/0005.md: it is empty",
        ),
        (
            "no-ticket",
            "0.1.1",
            with_unreleased(""),
            &[("0004.md", GOOD), ("0009.md", GOOD)],
            "changelog/0009.md: its name",
        ),
    ];
    for (name, version, changelog, entries, expected) in cases {
        let dir = released(&format!("refused-{name}"));
        ticket(&dir, "0004");
        ticket(&dir, "0005");
        write(&dir, &changelog);
        for (file, text) in entries {
            entry(&dir, file, text);
        }
        let before = files(&dir);
        let errors = refused(&dir, version);
        assert_eq!(errors.len(), 1, "{name}: {errors:?}");
        assert!(errors[0].contains(expected), "{name}: {errors:?}");
        assert_eq!(files(&dir), before, "{name}");
    }

    // A file that can't be read as text.
    let dir = released("refused-unreadable");
    ticket(&dir, "0004");
    write(&dir, &with_unreleased(""));
    entry(&dir, "0004.md", "");
    fs::write(dir.join("changelog/0004.md"), [0xff, 0xfe]).unwrap_or_else(|e| panic!("{e}"));
    let before = files(&dir);
    let errors = refused(&dir, "0.1.1");
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].contains("changelog/0004.md can't be read"),
        "{errors:?}"
    );
    assert_eq!(files(&dir), before);
}

#[test]
fn a_malformed_entry_file_fails_and_its_corrected_twin_passes() {
    const GOOD: &str = "### `shuyi-crew`\n\n- Does (0004).\n";
    // Each file and its text, what the error says, and the twin's text.
    let cases = [
        ("notes.md", GOOD, "its name isn't a ticket's id", GOOD),
        ("0009.md", GOOD, "its name isn't a ticket's id", GOOD),
        ("0004.txt", GOOD, "its name isn't a ticket's id", GOOD),
        ("0004.md", "\n", "it is empty", GOOD),
        (
            "0004.md",
            "### Docs\n\n- Does (0004).\n",
            "`### Docs`, is none of",
            GOOD,
        ),
        (
            "0004.md",
            "## 0.1.1\n\n- Does (0004).\n",
            "`## 0.1.1`, is none of",
            GOOD,
        ),
        (
            "0004.md",
            "- Does (0004).\n",
            "comes before a heading",
            GOOD,
        ),
        (
            "0004.md",
            "### `shuyi-crew`\n\nDoes (0004).\n",
            "is in no entry",
            GOOD,
        ),
        ("0004.md", "### `shuyi-crew`\n", "has no entry", GOOD),
        (
            "0004.md",
            "### `shuyi-crew`\n\n- Does (0003).\n",
            "`(0004)`",
            GOOD,
        ),
        (
            "0004.md",
            "### `shuyi-crew`\n\n- Does (0004).\n- Fits.\n",
            "`- Fits.` doesn't name its ticket",
            "### `shuyi-crew`\n\n- Does (0004).\n- Fits\n  (0004).\n",
        ),
        (
            "0004.md",
            "### `shuyi-crew`\n\n- A (0004).\n\n### `shuyi-crew`\n\n- B (0004).\n",
            "repeats",
            "### `shuyi-crew`\n\n- A (0004).\n- B (0004).\n",
        ),
    ];
    for (at, (file, text, expected, twin)) in cases.into_iter().enumerate() {
        let dir = released(&format!("malformed-{at}"));
        ticket(&dir, "0004");
        write(&dir, &with_unreleased(""));
        entry(&dir, file, text);
        let errors = check_repository(&dir);
        assert!(
            errors
                .iter()
                .any(|e| e.starts_with(&format!("changelog/{file}")) && e.contains(expected)),
            "{file} {text:?}: {errors:?}"
        );
        fs::remove_file(dir.join("changelog").join(file)).unwrap_or_else(|e| panic!("{e}"));
        entry(&dir, "0004.md", twin);
        assert_eq!(check_repository(&dir), Vec::<String>::new(), "{twin:?}");
    }
}
