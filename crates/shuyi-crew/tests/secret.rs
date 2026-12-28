//! Free text refuses a credential (ticket 0028), on a fixture repository:
//! each writer of free text refuses a fixture token of each known shape,
//! naming the field and the shape and never the token, and a refused call
//! writes nothing: no event, no file in the store, no ref. Text with no
//! credential shape is written as before.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::json;
use shuyi_crew::secret::SHAPES;

/// What every fixture token carries, and no refusal may print.
const MARK: &str = "QQQQQQQQ";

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

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = crew(dir, args);
    assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn write(path: &Path, text: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap_or_else(|e| panic!("{e}"));
    }
    fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
}

/// A fixture token of each shape, in [`SHAPES`]' order, built at run
/// time so no whole token is in the source for a scanner to flag.
fn tokens() -> Vec<String> {
    let q = |n: usize| "Q".repeat(n);
    let dashes = "-".repeat(5);
    vec![
        ["gh", "p_"].concat() + &q(36),
        ["github", "_pat_"].concat() + &q(82),
        ["sk-", "ant-api03-"].concat() + &q(90),
        ["AK", "IA"].concat() + &q(16),
        format!(
            "{dashes}BEGIN RSA PRIVATE KEY{dashes}\nMIIB{MARK}\n{dashes}END RSA PRIVATE KEY{dashes}"
        ),
    ]
}

/// A repository on `trunk`, which lands locally, whose item 0001's
/// footprint is `src/a.rs`, with a worktree on `t0001-a` that started it.
fn project(name: &str) -> (PathBuf, PathBuf) {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("secret")
        .join(name);
    let _ = fs::remove_dir_all(&root);
    let dir = root.join("repo");
    let fp = root.join("fp").join("0001.json");
    let fp_json = json!({
        "paths": [{"path": "src/a.rs", "planned": false, "reasons": []}],
        "resources": [],
    });
    write(&fp, &fp_json.to_string());
    let fp = root.join("fp").to_string_lossy().replace('\\', "/") + "/{id}.json";
    let footprint = if cfg!(windows) {
        format!("type {}", fp.replace('/', "\\"))
    } else {
        format!("cat {fp}")
    };
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: \"echo 0001\",\n        \
         footprint: {footprint:?},\n        conflicts: \"x {{ids}}\",\n        checks: [],\n    ),\n    \
         land: (to: LocalMain, main: \"trunk\"),\n)\n"
    );
    write(&dir.join("shuyi-crew.ron"), &ron);
    write(&dir.join("src/a.rs"), "a\n");
    git(&dir, &["init", "--quiet", "--initial-branch=trunk"]);
    git(&dir, &["config", "user.name", "test"]);
    git(&dir, &["config", "user.email", "test@example.invalid"]);
    git(&dir, &["config", "commit.gpgsign", "false"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "start"]);
    let a = root.join("repo-a");
    git(
        &dir,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "t0001-a",
            &a.to_string_lossy(),
        ],
    );
    ok(&a, &["journal", "start", "0001"]);
    (dir, a)
}

/// Every file under `dir`, with its size, in order.
fn files(dir: &Path, out: &mut Vec<(PathBuf, u64)>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(fs::DirEntry::path);
    for e in entries {
        let path = e.path();
        if path.is_dir() {
            files(&path, out);
        } else {
            let len = e.metadata().map_or(0, |m| m.len());
            out.push((path, len));
        }
    }
}

/// What a call could have written: the journal, the store's files and
/// the refs.
fn state(dir: &Path) -> (String, Vec<(PathBuf, u64)>, String) {
    let common = PathBuf::from(git(dir, &["rev-parse", "--git-common-dir"]));
    let common = if common.is_absolute() {
        common
    } else {
        dir.join(common)
    };
    let mut store = Vec::new();
    files(&common.join("shuyi-crew"), &mut store);
    let journal = ok(dir, &["journal"]);
    let refs = git(dir, &["for-each-ref"]);
    (journal, store, refs)
}

/// `args` with `{t}` as `token` is refused in `dir`, naming `field` and
/// the shape, never the token, and writes nothing.
fn refused(dir: &Path, args: &[&str], token: &str, field: &str, pattern: &str) {
    let before = state(dir);
    let args: Vec<String> = args.iter().map(|a| a.replace("{t}", token)).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = crew(dir, &args);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{args:?}: {out:?}");
    assert!(
        stderr.contains(field) && stderr.contains(pattern),
        "{field}, {pattern}: {stderr}"
    );
    for printed in [&stdout, &stderr] {
        assert!(
            !printed.contains(MARK) && !printed.contains(token),
            "{printed}"
        );
    }
    assert_eq!(state(dir), before, "{args:?} wrote something");
}

fn read_id(charter: &str) -> String {
    charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no read id in:\n{charter}"))
        .to_owned()
}

/// A work report at `path` whose first acceptance line's ref holds
/// `token`; its path.
fn report_file(path: &Path, token: &str) -> String {
    let value = json!({
        "schema": "shuyi-crew/work-report/v1",
        "item": "0001",
        "failed": [],
        "skipped": [],
        "unverified": [],
        "outside_scope": [],
        "changed": [],
        "acceptance": [{"line": "it works", "result": "pass", "ref": format!("env: {token}")}],
        "questions": [],
        "proposed": [],
        "subagents": {"total": 1, "most_at_once": 1},
        "problems": [],
    });
    write(path, &value.to_string());
    path.to_string_lossy().into_owned()
}

#[test]
fn each_writer_refuses_each_shape_and_writes_nothing() {
    let (dir, a) = project("each");
    let open = ok(
        &dir,
        &[
            "problem",
            "0001",
            "--kind",
            "env",
            "--what",
            "the CI token expired",
        ],
    )
    .trim()
    .to_owned();
    let r = read_id(&ok(&dir, &["charter"]));
    let report = dir.join("report.json");

    for (shape, token) in SHAPES.iter().zip(tokens()) {
        let p = shape.pattern;
        refused(
            &dir,
            &["problem", "0001", "--kind", "env", "--what", "it says {t}"],
            &token,
            "`--what`",
            p,
        );
        // A gated call: refused before its read id's use is journaled.
        refused(
            &dir,
            &[
                "problem",
                "0001",
                "--kind",
                "env",
                "--what",
                "{t}",
                "--blocking",
                "--ack",
                &r,
            ],
            &token,
            "`--what`",
            p,
        );
        refused(
            &dir,
            &[
                "problem",
                "0001",
                "--resolve",
                &open,
                "--ack",
                &r,
                "--why",
                "{t}",
            ],
            &token,
            "`--why`",
            p,
        );
        refused(
            &a,
            &[
                "journal",
                "finish",
                "0001",
                "ended-unfinished",
                "--why",
                "{t}",
            ],
            &token,
            "`--why`",
            p,
        );
        refused(
            &dir,
            &["release", "--holder", "t0001-a", "--force", "--why", "{t}"],
            &token,
            "`--why`",
            p,
        );
        refused(
            &dir,
            &["journal", "pause", "0001", "--why", "{t}", "--ack", &r],
            &token,
            "`--why`",
            p,
        );
        let file = report_file(&report, &token);
        refused(
            &a,
            &["report", "0001", "--file", &file],
            &token,
            "the report's `acceptance[0].ref`",
            p,
        );
    }
}

#[test]
fn text_with_no_credential_shape_is_written_as_before() {
    let (dir, a) = project("clean");
    let what = "the deploy key on the runner expired; ghp_ tokens are the user's";
    let id = ok(&dir, &["problem", "0001", "--kind", "env", "--what", what])
        .trim()
        .to_owned();
    let r = read_id(&ok(&dir, &["charter"]));
    ok(
        &dir,
        &[
            "problem",
            "0001",
            "--resolve",
            &id,
            "--ack",
            &r,
            "--why",
            "rotated",
        ],
    );
    ok(
        &a,
        &[
            "journal",
            "finish",
            "0001",
            "ended-unfinished",
            "--why",
            "AKIA is a prefix",
        ],
    );
    let journal = ok(&dir, &["journal"]);
    for text in [what, "rotated", "AKIA is a prefix"] {
        assert!(journal.contains(text), "{text}: {journal}");
    }
}
