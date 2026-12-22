//! `shuyi-crew report` on fixture repositories (ticket 3708): the work
//! report's limit, and the footprint computed from the branch's diff
//! against the `main` it lands on, a local one named `trunk` with no
//! remote.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

fn crew(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = crew(dir, args);
    assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn write(dir: &Path, file: &str, text: &str) {
    let path = dir.join(file);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap_or_else(|e| panic!("{e}"));
    }
    fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
}

fn print_file(path: &str) -> String {
    if cfg!(windows) {
        format!("type {}", path.replace('/', "\\"))
    } else {
        format!("cat {path}")
    }
}

/// A repository on `trunk`, which lands locally on `trunk`, with no
/// remote; item 0001's footprint is `src/a.rs`, read from a file outside
/// the repository so a branch can't change it.
fn project(name: &str) -> (PathBuf, PathBuf) {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("report")
        .join(name);
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("repo");
    let fp = root.join("fp");
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    let fp_json = json!({
        "paths": [{"path": "src/a.rs", "planned": false, "reasons": []}],
        "resources": [],
    });
    write(&fp, "0001.json", &fp_json.to_string());
    let footprint = print_file(&format!(
        "{}/{{id}}.json",
        fp.to_string_lossy().replace('\\', "/")
    ));
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: \"echo 0001\",\n        \
         footprint: {footprint:?},\n        conflicts: \"x {{ids}}\",\n        checks: [],\n    ),\n    \
         land: (to: LocalMain, main: \"trunk\"),\n)\n"
    );
    write(&dir, "shuyi-crew.ron", &ron);
    write(&dir, "src/a.rs", "a\n");
    write(&dir, "src/old.rs", "old\n");
    write(&dir, "src/other.rs", "other\n");
    git(&dir, &["init", "--quiet", "--initial-branch=trunk"]);
    git(&dir, &["config", "user.name", "test"]);
    git(&dir, &["config", "user.email", "test@example.invalid"]);
    git(&dir, &["config", "commit.gpgsign", "false"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "start"]);
    (root, dir)
}

fn report(dir: &Path, footprint: Option<&[&str]>) -> PathBuf {
    let mut value = json!({
        "schema": "shuyi-crew/work-report/v1",
        "item": "0001",
        "failed": [],
        "skipped": [],
        "unverified": ["the Windows run"],
        "outside_scope": [],
        "changed": [],
        "acceptance": [{"line": "it works", "result": "pass", "ref": "test a"}],
        "questions": [],
        "proposed": [],
        "subagents": {"total": 2, "most_at_once": 2},
        "problems": [],
    });
    if let Some(f) = footprint {
        value["footprint"] = json!(f);
    }
    let path = dir.join("report.json");
    fs::write(&path, value.to_string()).unwrap_or_else(|e| panic!("{e}"));
    path
}

fn last_report(dir: &Path) -> Value {
    ok(dir, &["journal"])
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .rfind(|e| e["kind"] == "report")
        .unwrap_or_else(|| panic!("no report event"))
}

/// Ticket 0137: with no `--file`, the report is the branch's own file in
/// the store, and a missing one is refused naming it.
#[test]
fn without_a_file_the_report_is_the_branchs_own_in_the_store() {
    let (root, dir) = project("default");
    git(&dir, &["switch", "--quiet", "-c", "team/t0001"]);
    ok(&dir, &["journal", "start", "0001"]);
    let out = crew(&dir, &["report", "0001"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        err.contains("no report at `")
            && err.contains("/.git/shuyi-crew/reports/team/t0001.json`: write it there"),
        "{err}"
    );
    let folder = dir.join(".git/shuyi-crew/reports/team");
    fs::create_dir_all(&folder).unwrap_or_else(|e| panic!("{e}"));
    fs::rename(report(&root, None), folder.join("t0001.json")).unwrap_or_else(|e| panic!("{e}"));
    ok(&dir, &["report", "0001"]);
    assert_eq!(last_report(&dir)["item"], "0001");
    // From another checkout of the clone, `--branch` names whose.
    git(&dir, &["switch", "--quiet", "trunk"]);
    ok(&dir, &["report", "0001", "--branch", "team/t0001"]);
}

#[test]
fn a_report_over_its_limit_is_refused() {
    let (root, dir) = project("limit");
    git(&dir, &["switch", "--quiet", "-c", "t0001"]);
    ok(&dir, &["journal", "start", "0001"]);
    let path = root.join("big.json");
    fs::write(&path, format!("{{\"x\":\"{}\"}}", "y".repeat(5000)))
        .unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&dir, &["report", "0001", "--file", &path.to_string_lossy()]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("at most 4096 bytes; this one is 5008"),
        "{out:?}"
    );
}

#[test]
fn the_footprint_is_computed_from_the_branch_not_the_workers_account() {
    let (root, dir) = project("computed");
    git(&dir, &["switch", "--quiet", "-c", "t0001"]);
    ok(&dir, &["journal", "start", "0001"]);
    write(&dir, "src/a.rs", "a, changed\n");
    write(&dir, "src/b.rs", "b, new\n");
    git(&dir, &["mv", "src/old.rs", "src/new.rs"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "work"]);
    // Another item lands on trunk mid-run, and the branch merges it in.
    git(&dir, &["switch", "--quiet", "trunk"]);
    write(&dir, "src/other.rs", "other, by another item\n");
    git(&dir, &["commit", "--quiet", "-am", "another item"]);
    git(&dir, &["switch", "--quiet", "t0001"]);
    git(&dir, &["merge", "--quiet", "--no-edit", "trunk"]);

    let file = report(&root, Some(&["src/a.rs"]));
    let said = ok(
        &dir,
        &[
            "report",
            "0001",
            "--file",
            &file.to_string_lossy(),
            "--agents",
            "2",
        ],
    );
    assert!(said.contains("against trunk"), "{said}");
    let e = last_report(&dir);
    // a.rs, b.rs, and both paths of the rename; none of the other item's.
    assert_eq!(e["changed"], 4, "{e}");
    assert_eq!(e["outside"], 3, "{e}");
    assert_eq!(
        e["first"],
        json!(["src/b.rs", "src/new.rs", "src/old.rs"]),
        "{e}"
    );
    assert_eq!(e["unlisted"], 3, "{e}");
    assert_eq!(e["unchanged"], 0, "{e}");
    // Two at once with `agents: 2` is one over.
    assert_eq!(e["overrun"], 1, "{e}");
    assert_eq!(e["start"], "E1");
    let paths = fs::read_to_string(
        dir.join(".git/shuyi-crew")
            .join(e["paths"].as_str().unwrap_or_default()),
    )
    .unwrap_or_else(|err| panic!("{err}"));
    assert!(!paths.contains("other.rs"), "{paths}");
}

#[test]
fn two_sub_agents_one_after_the_other_are_no_overrun() {
    let (root, dir) = project("in-turn");
    git(&dir, &["switch", "--quiet", "-c", "t0001"]);
    ok(&dir, &["journal", "start", "0001"]);
    let file = report(&root, None);
    let text = fs::read_to_string(&file)
        .unwrap_or_default()
        .replace("\"most_at_once\":2", "\"most_at_once\":1");
    fs::write(&file, text).unwrap_or_else(|e| panic!("{e}"));
    let said = ok(
        &dir,
        &[
            "report",
            "0001",
            "--file",
            &file.to_string_lossy(),
            "--agents",
            "2",
        ],
    );
    assert!(!said.contains("overrun"), "{said}");
    let e = last_report(&dir);
    assert!(
        e.get("overrun").is_none() && e.get("unlisted").is_none(),
        "{e}"
    );
}
