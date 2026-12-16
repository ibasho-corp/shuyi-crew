//! `shuyi-crew plan` on fixture projects: git repositories in temporary
//! folders whose commands print files the test writes (no network, no
//! engine). Each session needs 1 core, 1 MiB of memory and 1 MiB of disk,
//! and no test plans more than two at once, so any machine of two cores
//! fits them (`two_sessions_fit` says so when one doesn't).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

/// What `resources` lists for `rules.txt`: `rules`, exclusive.
const LISTING: &str = r#"{"resources":[{"id":"rules","exclusive":true,"paths":["rules.txt"]}]}"#;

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

/// The command printing the file `path` (folders split by `/`).
fn print_file(path: &str) -> String {
    if cfg!(windows) {
        format!("type {}", path.replace('/', "\\"))
    } else {
        format!("cat {path}")
    }
}

/// `command`, then `placeholder` in a comment, so the command names it and
/// ignores its value.
fn ignoring(command: &str, placeholder: &str) -> String {
    if cfg!(windows) {
        format!("{command} & rem {placeholder}")
    } else {
        format!("{command} # {placeholder}")
    }
}

/// A fresh folder for `name`.
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("plan")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("fp")).unwrap_or_else(|e| panic!("{e}"));
    dir
}

/// A git repository on `main` in `dir`: its `items` prints `items.txt`,
/// its `footprint` prints `fp/<id>.json`, its `conflicts` prints
/// `conflicts.json` (no pair when not written), and its `resources` lists
/// [`LISTING`].
fn project(dir: &Path, items: &[&str]) {
    let listing = if cfg!(windows) {
        format!("echo {LISTING}")
    } else {
        format!("echo '{LISTING}'")
    };
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: {:?},\n        \
         items_none: Some(\"No ticket is ready.\"),\n        footprint: {:?},\n        \
         conflicts: {:?},\n        resources: Some({listing:?}),\n        checks: [],\n    ),\n    \
         session: Some((cores: 1, memory_mib: 1, disk_mib: 1)),\n)\n",
        print_file("items.txt"),
        print_file("fp/{id}.json"),
        ignoring(&print_file("conflicts.json"), "{ids}"),
    );
    fs::write(dir.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    write(dir, "items.txt", &(items.join("\n") + "\n"));
    write(dir, "conflicts.json", &json!({"pairs": []}).to_string());
    write(dir, "rules.txt", "one\n");
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
}

fn write(dir: &Path, file: &str, text: &str) {
    fs::write(dir.join(file), text).unwrap_or_else(|e| panic!("{e}"));
}

/// `id`'s footprint: these paths, and these resources with their kinds.
fn footprint(dir: &Path, id: &str, paths: &[&str], resources: &[(&str, Value)]) {
    let value = json!({
        "schema": "shuyi-tickets/footprint/v1",
        "ticket": id,
        "paths": paths.iter().map(|p| json!({"path": p, "planned": false, "reasons": []}))
            .collect::<Vec<_>>(),
        "resources": resources.iter().map(|(r, kind)| json!({"id": r, "kind": kind, "reasons": ["named"]}))
            .collect::<Vec<_>>(),
        "lift_words": [],
    });
    write(dir, &format!("fp/{id}.json"), &value.to_string());
}

/// `plan --json`'s output, checked against `docs/schemas/plan.v1.json`.
fn plan_json(dir: &Path, args: &[&str]) -> Value {
    let mut all = vec!["plan", "--json"];
    all.extend(args);
    let out = ok(dir, &all);
    let value: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    let schema_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/schemas/plan.v1.json");
    let schema: Value =
        serde_json::from_str(&fs::read_to_string(&schema_path).unwrap_or_else(|e| panic!("{e}")))
            .unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    let errors: Vec<String> = validator
        .iter_errors(&value)
        .map(|e| e.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:?} in {value}");
    value
}

/// Asserts the machine fits the two sessions these tests plan at most:
/// with 1 core a session, any machine of two cores or more.
fn two_sessions_fit(dir: &Path) {
    let report = ok(dir, &["cap"]);
    let fits: u32 = report
        .lines()
        .find_map(|l| l.strip_prefix("building: "))
        .and_then(|l| l.split_whitespace().next())
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("no `building:` line in:\n{report}"));
    assert!(
        fits >= 2,
        "these tests plan two sessions at once; this machine fits {fits}:\n{report}"
    );
}

#[test]
fn two_items_sharing_nothing_run_and_a_third_on_an_exclusive_resource_waits() {
    let dir = folder("exclusive");
    project(&dir, &["0001  MVP  first", "0002  second", "0003  third"]);
    two_sessions_fit(&dir);
    footprint(
        &dir,
        "0001",
        &["src/a.rs"],
        &[("registry", json!("Exclusive"))],
    );
    footprint(
        &dir,
        "0002",
        &["docs/"],
        &[("registry", json!("Exclusive"))],
    );
    footprint(&dir, "0003", &["src/b.rs"], &[("index", json!("Append"))]);
    assert_eq!(
        ok(&dir, &["plan", "--agents", "2"]),
        "run          0001\n\
         run          0003\n\
         held         0002 waits: apart from 0001: both write registry\n"
    );
    let v = plan_json(&dir, &["--agents", "2"]);
    assert_eq!(v["schema"], "shuyi-crew/plan/v1");
    assert_eq!(v["run"], json!(["0001", "0003"]));
    assert_eq!(v["held"][0]["item"], "0002");
    assert_eq!(v["held"][0]["why"]["code"], "exclusive");
    assert_eq!(v["edges"][0]["kind"], "InferredExclusive");
}

#[test]
fn a_live_runs_exclusive_claim_holds_an_item_and_its_own_item_isnt_run_again() {
    let dir = folder("live/repo");
    project(&dir, &["0001", "0002", "0003"]);
    two_sessions_fit(&dir);
    footprint(&dir, "0001", &[], &[("rules", json!({"Ordinary": 100}))]);
    footprint(&dir, "0002", &["rules.txt"], &[]);
    footprint(&dir, "0003", &["src/c.rs"], &[]);
    let run = dir.with_file_name("repo-a");
    let _ = fs::remove_dir_all(&run);
    git(
        &dir,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "a",
            &run.to_string_lossy(),
        ],
    );
    assert_eq!(ok(&run, &["journal", "start", "0002"]).trim(), "E1");
    // A resumed worker starts it again: no second event, so no second slot.
    assert_eq!(ok(&run, &["journal", "start", "0002"]).trim(), "E1");
    // A claim of paths quotes a fresh read id of the charter (ticket 3705).
    let charter = ok(&run, &["charter"]);
    let read = charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no read id: {charter}"))
        .to_owned();
    assert!(ok(&run, &["claim", "rules.txt", "--ack", &read]).contains("claimed  rules"));

    // The run takes one of the two slots; 0002, its item, isn't planned.
    assert_eq!(
        ok(&dir, &["plan", "--agents", "2"]),
        "run          0003\n\
         held         0001 waits: apart from 0002: both write rules\n"
    );
    let v = plan_json(&dir, &["--agents", "2"]);
    assert_eq!(v["run"], json!(["0003"]));
    assert_eq!(v["held"].as_array().map(Vec::len), Some(1));

    // Finished but still holding `rules`, the branch is a run of its own
    // that takes no slot: a claim would refuse 0001 beside it.
    ok(&run, &["journal", "finish", "0002", "landed"]);
    assert_eq!(
        ok(&dir, &["plan", "--agents", "2"]),
        "run          0002\n\
         run          0003\n\
         held         0001 waits: apart from branch:a: both write rules\n"
    );

    // Once it lets go, nothing it held counts.
    ok(&run, &["release"]);
    assert_eq!(
        ok(&dir, &["plan", "--agents", "2"]),
        "run          0001\n\
         run          0002\n\
         held         0003 waits: cap: 2 of 2 running\n"
    );
}

#[test]
fn a_trusted_apart_holds_a_pair_whose_footprints_share_nothing() {
    let dir = folder("trusted");
    project(&dir, &["1", "2", "3"]);
    two_sessions_fit(&dir);
    for id in ["1", "2", "3"] {
        footprint(&dir, id, &[&format!("src/{id}.rs")], &[]);
    }
    let row = |a: &str, b: &str, score: u16, trusted: bool| {
        json!({"a": a, "b": b, "pr_ticket": null, "together": false,
               "score_permille": score, "reasons": ["measured apart"], "trusted": trusted})
    };
    write(
        &dir,
        "conflicts.json",
        &json!({"schema": "shuyi-tickets/conflicts/v1", "hold_at_permille": 500,
                "pairs": [row("1", "2", 1000, true), row("1", "3", 400, false),
                          row("1", "#812", 1000, true)]})
        .to_string(),
    );
    assert_eq!(
        ok(&dir, &["plan", "--agents", "2"]),
        "run          1\n\
         speculative  3  (lands after 1)\n\
         held         2 waits: apart from 1: 1000‰ (measured apart)\n"
    );
    let v = plan_json(&dir, &["--agents", "2"]);
    assert_eq!(v["speculative"], json!(["3"]));
}

/// A `Semantic` resource two items share, which `conflicts` gives no row,
/// is scored with its rate: at 300 permille, the second runs as
/// speculative, landing after the first. A row `together: true` at 0 is
/// the project's word on the pair: both run, the rate not counted.
#[test]
fn a_semantic_pair_is_scored_with_its_rate_unless_a_row_says_otherwise() {
    let dir = folder("semantic");
    project(&dir, &["1", "2"]);
    two_sessions_fit(&dir);
    for id in ["1", "2"] {
        footprint(
            &dir,
            id,
            &[&format!("src/{id}.rs")],
            &[("save-format", json!({"Semantic": 300}))],
        );
    }
    assert_eq!(
        ok(&dir, &["plan", "--agents", "2"]),
        "run          1\n\
         speculative  2  (lands after 1)\n"
    );
    let v = plan_json(&dir, &["--agents", "2"]);
    assert_eq!(v["run"], json!(["1"]));
    assert_eq!(v["speculative"], json!(["2"]));
    assert_eq!(v["edges"][0]["kind"], "Soft");
    let why = v["edges"][0]["why"]["line"].as_str().unwrap_or_default();
    assert!(why.contains("300") && why.contains("save-format"), "{why}");

    write(
        &dir,
        "conflicts.json",
        &json!({"pairs": [{"a": "1", "b": "2", "together": true, "score_permille": 0,
                           "reasons": ["checked together"], "trusted": true}]})
        .to_string(),
    );
    assert_eq!(
        ok(&dir, &["plan", "--agents", "2"]),
        "run          1\nrun          2\n"
    );
    let v = plan_json(&dir, &["--agents", "2"]);
    assert_eq!(v["run"], json!(["1", "2"]));
    assert_eq!(v["speculative"], json!([]));
    assert_eq!(v["edges"], json!([]));
}

#[test]
fn one_agent_runs_one_item_and_holds_the_rest_for_the_cap() {
    let dir = folder("cap");
    project(&dir, &["1", "2"]);
    footprint(&dir, "1", &["a.rs"], &[]);
    footprint(&dir, "2", &["b.rs"], &[]);
    assert_eq!(
        ok(&dir, &["plan", "--agents", "1"]),
        "run          1\nheld         2 waits: cap: 1 of 1 running\n"
    );
    assert_eq!(
        plan_json(&dir, &["--agents", "1"])["held"][0]["why"]["code"],
        "cap"
    );
}

#[test]
fn no_ready_item_is_said_and_exits_zero() {
    let dir = folder("none");
    project(&dir, &["No ticket is ready."]);
    assert_eq!(ok(&dir, &["plan"]), "nothing is ready\n");
    let v = plan_json(&dir, &[]);
    assert_eq!(v["run"], json!([]));
    assert_eq!(v["held"], json!([]));
}

#[test]
fn a_footprint_missing_resources_fails_naming_the_command_the_item_and_the_field() {
    let dir = folder("bad-footprint");
    project(&dir, &["0001", "0002"]);
    footprint(&dir, "0001", &[], &[]);
    write(&dir, "fp/0002.json", r#"{"paths": []}"#);
    let out = crew(&dir, &["plan"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
    let e = String::from_utf8_lossy(&out.stderr);
    for part in [
        "`commands.footprint`",
        "a footprint of 0002",
        "missing field `resources`",
    ] {
        assert!(e.contains(part), "no `{part}` in: {e}");
    }
}

#[test]
fn a_conflicts_answer_that_isnt_v1_fails_naming_its_field() {
    let dir = folder("bad-conflicts");
    project(&dir, &["1", "2"]);
    footprint(&dir, "1", &[], &[]);
    footprint(&dir, "2", &[], &[]);
    write(
        &dir,
        "conflicts.json",
        r#"{"pairs": [{"a": "1", "b": "2"}]}"#,
    );
    let out = crew(&dir, &["plan"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let e = String::from_utf8_lossy(&out.stderr);
    assert!(e.contains("`commands.conflicts`"), "{e}");
    assert!(e.contains("at `pairs[0]`: missing field `together`"), "{e}");
}

#[test]
fn without_the_file_plan_does_nothing_and_bad_flags_are_usage() {
    let dir = folder("no-config");
    let out = crew(&dir, &["plan"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
    for bad in [
        &["plan", "--agents", "0"][..],
        &["plan", "--agents"],
        &["plan", "--fast"],
    ] {
        assert_eq!(crew(&dir, bad).status.code(), Some(2), "{bad:?}");
    }
}
