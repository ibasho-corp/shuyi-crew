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
    // that takes no slot: a claim would refuse 0001 beside it. 0002 landed,
    // so it isn't planned again, though `items` lists it (ticket 0182).
    ok(&run, &["journal", "finish", "0002", "landed"]);
    assert_eq!(
        ok(&dir, &["plan", "--agents", "2"]),
        "run          0003\n\
         held         0001 waits: apart from branch:a: both write rules\n"
    );

    // Once it lets go, nothing it held counts.
    ok(&run, &["release"]);
    assert_eq!(
        ok(&dir, &["plan", "--agents", "2"]),
        "run          0001\n\
         run          0003\n"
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

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// `plan`'s output in `dir`, which must exit 1: its stdout must be empty;
/// its stderr is returned.
fn plan_fails(dir: &Path) -> String {
    let out = crew(dir, &["plan"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "");
    stderr(&out)
}

/// A worktree of `dir` on a new branch `branch`, beside it, whose run has
/// started `item`.
fn started(dir: &Path, branch: &str, item: &str) -> PathBuf {
    let run = dir.with_file_name(format!("repo-{branch}"));
    let _ = fs::remove_dir_all(&run);
    git(
        dir,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            branch,
            &run.to_string_lossy(),
        ],
    );
    ok(&run, &["journal", "start", item]);
    run
}

/// Two of three slots are free beside a running worker, whose process and
/// files `cap` finds under its run: they are its own, never one more slot
/// taken (ticket 0188).
#[test]
fn a_running_worker_takes_one_slot_and_what_it_holds_is_said() {
    let dir = folder("held").join("repo");
    fs::create_dir_all(dir.join("fp")).unwrap_or_else(|e| panic!("{e}"));
    let ids = ["1", "2", "3", "4"];
    project(&dir, &ids);
    for id in ids {
        footprint(&dir, id, &[&format!("{id}.rs")], &[]);
    }
    let said = |report: &str, what: &str| {
        report
            .lines()
            .any(|l| l.trim_start().starts_with(what) && l.contains("the running workers hold"))
    };
    let before = ok(&dir, &["cap"]);
    assert!(!before.contains("the running workers hold"), "{before}");

    let run = started(&dir, "t1", "1");
    fs::write(run.join("big"), vec![1u8; 2 << 20]).unwrap_or_else(|e| panic!("{e}"));
    let mut worker = Command::new("git")
        .args(["hash-object", "--stdin"])
        .current_dir(&run)
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::null())
        .spawn()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    let mut report = String::new();
    for _ in 0..30 {
        report = ok(&dir, &["cap"]);
        if said(&report, "memory") {
            break;
        }
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
    let planned = plan_json(&dir, &["--agents", "3"]);
    drop(worker.stdin.take());
    let _ = worker.wait();
    assert!(said(&report, "memory"), "{report}");
    assert!(said(&report, "disk"), "{report}");
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    let free = cores.min(3) - 1;
    let runs = planned["run"].as_array().map_or(0, Vec::len);
    assert_eq!(runs, free, "{planned}");

    // Its session ended: idle, it holds nothing of the cap.
    ok(&run, &["journal", "finish", "1", "capped:time"]);
    let after = ok(&dir, &["cap"]);
    assert!(!after.contains("the running workers hold"), "{after}");
}

/// With three ready items, one whose footprint command fails and then one
/// whose answer isn't footprint v1 is held with `no-footprint`, naming the
/// command and the error; the other two are planned (ticket 0018).
#[test]
fn one_item_with_no_footprint_is_held_and_the_others_planned() {
    let dir = folder("bad-footprint");
    project(&dir, &["0001", "0002", "0003"]);
    two_sessions_fit(&dir);
    footprint(&dir, "0001", &["a.rs"], &[]);
    footprint(&dir, "0003", &["c.rs"], &[]);
    // No `fp/0002.json`: its command fails.
    let out = crew(&dir, &["plan", "--agents", "2"]);
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
    assert!(
        text.starts_with("run          0001\nrun          0003\nheld         0002 waits: no footprint: `commands.footprint`"),
        "{text}"
    );
    assert!(text.contains("exited with"), "{text}");
    let e = stderr(&out);
    assert!(
        e.contains("`commands.footprint`") && e.contains("0002 is held, never started"),
        "{e}"
    );
    let v = plan_json(&dir, &["--agents", "2"]);
    assert_eq!(v["run"], json!(["0001", "0003"]));
    assert_eq!(v["held"][0]["item"], "0002");
    assert_eq!(v["held"][0]["why"]["code"], "no-footprint");

    write(&dir, "fp/0002.json", r#"{"paths": []}"#);
    let out = crew(&dir, &["plan", "--agents", "2"]);
    assert!(out.status.success(), "{out:?}");
    let e = stderr(&out);
    for part in [
        "`commands.footprint`",
        "a footprint of 0002",
        "missing field `resources`",
    ] {
        assert!(e.contains(part), "no `{part}` in: {e}");
    }
    let v = plan_json(&dir, &["--agents", "2"]);
    assert_eq!(v["run"], json!(["0001", "0003"]));
    assert_eq!(v["held"][0]["why"]["code"], "no-footprint");
    let line = v["held"][0]["why"]["line"].as_str().unwrap_or_default();
    assert!(
        line.starts_with("0002 waits: no footprint: `commands.footprint`"),
        "{line}"
    );
}

/// When no ready item's footprint can be read, `plan` fails naming the
/// command: a broken command never reads as "nothing to start".
#[test]
fn every_footprint_failing_fails_naming_the_command() {
    let dir = folder("no-footprints");
    project(&dir, &["0001", "0002"]);
    write(&dir, "fp/0002.json", r#"{"paths": []}"#);
    let e = plan_fails(&dir);
    assert!(e.contains("no ready item has a footprint"), "{e}");
    assert!(e.contains("`commands.footprint`"), "{e}");
}

/// An empty items output with `items_none` set is an error naming the
/// command and the none line; without `items_none`, a note, and no item.
#[test]
fn an_empty_items_output_is_an_error_with_items_none_and_a_note_without() {
    let dir = folder("empty-items");
    project(&dir, &[]);
    write(&dir, "items.txt", "");
    let e = plan_fails(&dir);
    assert!(e.contains("`commands.items`"), "{e}");
    assert!(e.contains("`No ticket is ready.`"), "{e}");
    let out = crew(&dir, &["items"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");

    let ron = fs::read_to_string(dir.join("shuyi-crew.ron")).unwrap_or_else(|e| panic!("{e}"));
    let ron = ron
        .lines()
        .filter(|l| !l.contains("items_none"))
        .collect::<Vec<_>>()
        .join("\n");
    write(&dir, "shuyi-crew.ron", &ron);
    let out = crew(&dir, &["plan"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).trim(),
        "nothing is ready"
    );
    let e = stderr(&out);
    assert!(
        e.contains("`commands.items`") && e.contains("empty output"),
        "{e}"
    );
    let out = crew(&dir, &["items"]);
    assert!(out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("empty output"), "{out:?}");
}

/// A line of `items` whose id isn't one is a note naming it, and the
/// others are planned; when every line is such, `plan` fails naming the
/// command, never "nothing is ready".
#[test]
fn a_bad_items_line_is_a_note_and_all_bad_is_an_error() {
    let dir = folder("bad-items-line");
    project(&dir, &["0001", "rm;x y", "0002"]);
    footprint(&dir, "0001", &["a.rs"], &[]);
    footprint(&dir, "0002", &["b.rs"], &[]);
    let out = crew(&dir, &["plan", "--agents", "1"]);
    assert!(out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("`rm;x y`"), "{out:?}");
    let v = plan_json(&dir, &["--agents", "1"]);
    assert_eq!(v["run"], json!(["0001"]));
    assert_eq!(v["held"][0]["item"], "0002");

    write(&dir, "items.txt", "a;b\nrm;x y\n");
    let e = plan_fails(&dir);
    assert!(e.contains("`commands.items`") && e.contains("`a;b`"), "{e}");
}

/// A failing `items` command still fails `plan`.
#[test]
fn a_failing_items_command_fails_plan() {
    let dir = folder("failing-items");
    project(&dir, &["0001"]);
    fs::remove_file(dir.join("items.txt")).unwrap_or_else(|e| panic!("{e}"));
    let e = plan_fails(&dir);
    assert!(
        e.contains("`commands.items`") && e.contains("exited with"),
        "{e}"
    );
}

/// Two ids and a conflicts answer with no row for them: planned on their
/// footprints, with a warning naming the command and the pair.
#[test]
fn a_conflicts_answer_missing_a_pair_warns() {
    let dir = folder("missing-pair");
    project(&dir, &["1", "2"]);
    footprint(&dir, "1", &["a.rs"], &[]);
    footprint(&dir, "2", &["b.rs"], &[]);
    let out = crew(&dir, &["plan", "--agents", "1"]);
    assert!(out.status.success(), "{out:?}");
    let e = stderr(&out);
    assert!(
        e.contains("`commands.conflicts`") && e.contains("no row for 1 of 1 pairs (1-2)"),
        "{e}"
    );
}

/// A run whose worktree is gone is named in a warning, and `plan`, a
/// reader, leaves the journal as it was.
#[test]
fn a_run_whose_worktree_is_gone_is_named_and_the_journal_unchanged() {
    let dir = folder("gone/repo");
    project(&dir, &["0001", "0002"]);
    footprint(&dir, "0001", &["a.rs"], &[]);
    footprint(&dir, "0002", &["b.rs"], &[]);
    let run = started(&dir, "a", "0001");
    git(
        &dir,
        &["worktree", "remove", "--force", &run.to_string_lossy()],
    );
    let journal = dir.join(".git/shuyi-crew/journal.jsonl");
    let before = fs::read(&journal).unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&dir, &["plan", "--agents", "2"]);
    assert!(out.status.success(), "{out:?}");
    let e = stderr(&out);
    assert!(
        e.contains("the run on `a`")
            && e.contains("is gone")
            && e.contains("shuyi-crew watch --once"),
        "{e}"
    );
    assert_eq!(fs::read(&journal).unwrap_or_else(|e| panic!("{e}")), before);
}

/// With every ready item running, text `plan` says so; its JSON is plan/v1
/// as before, with nothing in it.
#[test]
fn every_ready_item_running_is_nothing_to_start() {
    let dir = folder("all-running/repo");
    project(&dir, &["0001", "0002"]);
    footprint(&dir, "0001", &["a.rs"], &[]);
    footprint(&dir, "0002", &["b.rs"], &[]);
    started(&dir, "a", "0001");
    started(&dir, "b", "0002");
    assert_eq!(
        ok(&dir, &["plan", "--agents", "2"]),
        "nothing to start: 2 running (0001, 0002)\n"
    );
    let v = plan_json(&dir, &["--agents", "2"]);
    assert_eq!(v["run"], json!([]));
    assert_eq!(v["speculative"], json!([]));
    assert_eq!(v["held"], json!([]));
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

/// What the noisy `footprint` writes to stderr each call: 100 lines, in
/// colour, like cargo's.
fn noise() -> String {
    (1..=100)
        .map(|i| format!("\u{1b}[1m\u{1b}[32m   Compiling\u{1b}[0m noise {i}\n"))
        .collect::<Vec<_>>()
        .concat()
}

/// A [`project`] whose `footprint` first writes [`noise`] to stderr.
fn noisy_project(dir: &Path, items: &[&str]) {
    project(dir, items);
    write(dir, "noise.txt", &noise());
    let ron = fs::read_to_string(dir.join("shuyi-crew.ron")).unwrap_or_else(|e| panic!("{e}"));
    let old = format!("footprint: {:?}", print_file("fp/{id}.json"));
    let noisy = if cfg!(windows) {
        format!("type noise.txt 1>&2 & {}", print_file("fp/{id}.json"))
    } else {
        format!("cat noise.txt >&2; {}", print_file("fp/{id}.json"))
    };
    assert!(ron.contains(&old), "{ron}");
    write(
        dir,
        "shuyi-crew.ron",
        &ron.replace(&old, &format!("footprint: {noisy:?}")),
    );
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "noisy"]);
}

/// The lines of `text` that say what `field` wrote to stderr.
fn summaries<'a>(text: &'a str, field: &str) -> Vec<&'a str> {
    let start = format!("shuyi-crew: {field} wrote ");
    text.lines().filter(|l| l.starts_with(&start)).collect()
}

/// A noisy `footprint` that passes for every item is one summary line,
/// its count of lines and calls and the store file that has it all; the
/// answer carries none of it (ticket 0026).
#[test]
fn a_noisy_footprint_is_one_summary_line_and_kept_in_the_store() {
    let dir = folder("noisy");
    noisy_project(&dir, &["0001", "0002", "0003"]);
    two_sessions_fit(&dir);
    for id in ["0001", "0002", "0003"] {
        footprint(&dir, id, &[&format!("{id}.rs")], &[]);
    }
    let out = crew(&dir, &["plan", "--agents", "2"]);
    assert!(out.status.success(), "{out:?}");
    let e = stderr(&out);
    assert!(!e.contains("noise "), "{e}");
    let lines = summaries(&e, "commands.footprint");
    assert_eq!(lines.len(), 1, "{e}");
    let (said, file) = lines[0]
        .split_once(": ")
        .and_then(|(_, rest)| rest.split_once(": "))
        .unwrap_or_else(|| panic!("{e}"));
    assert_eq!(said, "commands.footprint wrote 300 stderr lines in 3 calls");
    let file = PathBuf::from(file);
    assert!(
        file.starts_with(dir.join(".git").join("shuyi-crew").join("stderr"))
            || file
                .to_string_lossy()
                .replace('\\', "/")
                .contains("/.git/shuyi-crew/stderr/"),
        "{}",
        file.display()
    );
    let kept = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    assert_eq!(
        kept.matches("Compiling\u{1b}[0m noise").count(),
        300,
        "{kept}"
    );
    assert_eq!(kept.matches("== ").count(), 3, "{kept}");
    // Kept whole: its colour codes too.
    assert!(kept.contains('\u{1b}'), "{kept}");
    // Nothing else wrote to stderr: no other summary line.
    assert_eq!(
        e.lines().filter(|l| l.contains(" stderr line")).count(),
        1,
        "{e}"
    );
}

/// A failing noisy `footprint`'s error carries its last 20 stderr lines,
/// no colour code, and the file; the held line stays one line.
#[test]
fn a_failing_noisy_footprint_carries_its_last_20_lines_and_the_file() {
    let dir = folder("noisy-fails");
    noisy_project(&dir, &["0001", "0002", "0003"]);
    two_sessions_fit(&dir);
    footprint(&dir, "0001", &["a.rs"], &[]);
    footprint(&dir, "0003", &["c.rs"], &[]);
    // No `fp/0002.json`: its command fails, after its noise.
    let out = crew(&dir, &["plan", "--agents", "2"]);
    assert!(out.status.success(), "{out:?}");
    let text = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
    let held = text
        .lines()
        .find(|l| l.starts_with("held         0002"))
        .unwrap_or_else(|| panic!("{text}"));
    // The held line is the exit's: the stderr is said on ours.
    assert!(held.ends_with("exited with 1"), "{held}");
    assert!(!text.contains("noise "), "{text}");
    let e = stderr(&out);
    assert!(!e.contains('\u{1b}'), "{e}");
    let header = e
        .lines()
        .find(|l| l.starts_with("its last 20 of "))
        .unwrap_or_else(|| panic!("{e}"));
    let tail: Vec<&str> = e.lines().filter(|l| l.starts_with("  ")).collect();
    assert_eq!(tail.len(), 20, "{e}");
    assert!(tail.contains(&"     Compiling noise 100"), "{e}");
    assert!(!tail.contains(&"     Compiling noise 81"), "{e}");
    // The file it names has all of it.
    let file = PathBuf::from(
        header
            .split_once("all of it in ")
            .and_then(|(_, rest)| rest.strip_suffix("):"))
            .unwrap_or_else(|| panic!("{header}")),
    );
    let kept = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{}: {e}", file.display()));
    assert_eq!(
        kept.matches("Compiling\u{1b}[0m noise").count(),
        300,
        "{kept}"
    );
    // The two that passed are one summary line.
    let lines = summaries(&e, "commands.footprint");
    assert_eq!(lines.len(), 1, "{e}");
    assert!(
        lines[0].contains("wrote 200 stderr lines in 2 calls: "),
        "{e}"
    );
}

/// `--verbose` shows the commands' stderr as it comes, and keeps none.
#[test]
fn verbose_shows_the_stderr_inline() {
    let dir = folder("noisy-verbose");
    noisy_project(&dir, &["0001", "0002"]);
    footprint(&dir, "0001", &["a.rs"], &[]);
    footprint(&dir, "0002", &["b.rs"], &[]);
    let out = crew(&dir, &["--verbose", "plan", "--agents", "1"]);
    assert!(out.status.success(), "{out:?}");
    let e = stderr(&out);
    assert_eq!(e.matches("Compiling\u{1b}[0m noise").count(), 200, "{e}");
    assert!(e.contains("\u{1b}[32m"), "{e}");
    assert_eq!(summaries(&e, "commands.footprint"), Vec::<&str>::new());
    assert!(!dir.join(".git").join("shuyi-crew").join("stderr").exists());
    // After the subcommand it is no flag of `plan`'s.
    assert_eq!(crew(&dir, &["plan", "--verbose"]).status.code(), Some(2));
}

/// A command that writes nothing to stderr adds no line.
#[test]
fn a_quiet_command_adds_no_line() {
    let dir = folder("quiet");
    project(&dir, &["0001", "0002"]);
    footprint(&dir, "0001", &["a.rs"], &[]);
    footprint(&dir, "0002", &["b.rs"], &[]);
    let out = crew(&dir, &["plan", "--agents", "1"]);
    assert!(out.status.success(), "{out:?}");
    let e = stderr(&out);
    assert!(!e.contains("stderr line"), "{e}");
    assert!(!dir.join(".git").join("shuyi-crew").join("stderr").exists());
}
