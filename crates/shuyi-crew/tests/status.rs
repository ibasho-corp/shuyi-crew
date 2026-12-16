//! `shuyi-crew status`, `charter` and the `--ack` refusal on fixture
//! projects (ticket 3705): git repositories in temporary folders whose
//! commands print files the test writes. Each session needs 1 core, 1 MiB
//! of memory and 1 MiB of disk, and `--agents 1` keeps the cap at one.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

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

fn crew_env(dir: &Path, args: &[&str], env: &[(&str, &Path)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
    command
        .args(args)
        .current_dir(dir)
        .env_remove("SHUYI_CREW_ARM");
    for (k, v) in env {
        command.env(k, v);
    }
    command
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn crew(dir: &Path, args: &[&str]) -> Output {
    crew_env(dir, args, &[])
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = crew(dir, args);
    assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
    text(&out.stdout)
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

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("status")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("fp")).unwrap_or_else(|e| panic!("{e}"));
    dir
}

fn write(dir: &Path, file: &str, text: &str) {
    fs::write(dir.join(file), text).unwrap_or_else(|e| panic!("{e}"));
}

/// `n` standing rules, a list line each, led by its id.
fn rules(n: usize) -> String {
    let mut text = String::from("# Standing rules\n\n");
    for i in 1..=n {
        let _ = writeln!(
            text,
            "- [`D-2026-10-14.{i}`](decisions.md#x): rule number {i} of the project."
        );
    }
    text
}

/// A git repository on `main` in `dir`, its items `items`, each writing
/// `shared.rs`, its charter `charter.md` and its brief `brief.txt`.
fn project(dir: &Path, items: usize) {
    let listing = if cfg!(windows) {
        format!("echo {LISTING}")
    } else {
        format!("echo '{LISTING}'")
    };
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: {:?},\n        \
         items_none: Some(\"No ticket is ready.\"),\n        footprint: {:?},\n        \
         conflicts: {:?},\n        resources: Some({listing:?}),\n        checks: [],\n        \
         charter: Some({:?}),\n        brief: Some({:?}),\n    ),\n    \
         session: Some((cores: 1, memory_mib: 1, disk_mib: 1)),\n)\n",
        print_file("items.txt"),
        print_file("fp/{id}.json"),
        ignoring(&print_file("conflicts.json"), "{ids}"),
        print_file("charter.md"),
        print_file("brief.txt"),
    );
    write(dir, "shuyi-crew.ron", &ron);
    let ids: Vec<String> = (1..=items).map(|i| format!("{i:04}")).collect();
    let listed = if ids.is_empty() {
        "No ticket is ready.\n".to_owned()
    } else {
        ids.join("\n") + "\n"
    };
    write(dir, "items.txt", &listed);
    for id in &ids {
        let fp = json!({
            "paths": [{"path": "src/shared.rs", "planned": false, "reasons": []}],
            "resources": [],
        });
        write(dir, &format!("fp/{id}.json"), &fp.to_string());
    }
    write(dir, "conflicts.json", &json!({"pairs": []}).to_string());
    write(dir, "charter.md", &rules(60));
    write(
        dir,
        "brief.txt",
        "One pane for a whole game: state as data, a pure planner.\n",
    );
    write(dir, "rules.txt", "one\n");
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
}

/// The answer without its clock lines, which no digest covers.
fn body(answer: &str) -> String {
    answer
        .lines()
        .filter(|l| !l.starts_with("clock "))
        .fold(String::new(), |mut out, l| {
            let _ = writeln!(out, "{l}");
            out
        })
}

/// `status --json`'s answer, checked against its schema.
fn status_json(dir: &Path, args: &[&str]) -> (Value, usize) {
    let mut all = vec!["status", "--json", "--agents", "1"];
    all.extend(args);
    let out = ok(dir, &all);
    let value: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("schemas/status.v1.json");
    let schema: Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}")))
            .unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    let errors: Vec<String> = validator
        .iter_errors(&value)
        .map(|e| e.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:?} in {value}");
    (value, out.len())
}

/// The read id `charter` printed.
fn read_id(charter: &str) -> String {
    charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no read id in:\n{charter}"))
        .to_owned()
}

#[test]
fn status_on_forty_items_fits_its_budget_and_says_what_it_cut() {
    let dir = folder("forty");
    project(&dir, 40);
    // Long enough a charter that the whole answer doesn't fit.
    write(&dir, "charter.md", &rules(300));
    let answer = ok(&dir, &["status", "--agents", "1"]);
    assert!(answer.len() <= 6_144, "{} bytes:\n{answer}", answer.len());
    assert!(
        answer.contains("brief        One pane for a whole game"),
        "{answer}"
    );
    assert!(answer.contains("run          0001"), "{answer}");
    assert!(answer.contains("cut          charter.rules: "), "{answer}");
    assert!(answer.contains("(300 rules)"), "{answer}");
    assert!(
        !answer.contains("--ack") && !answer.lines().any(|l| l.starts_with("read ")),
        "status never issues a read id:\n{answer}"
    );

    let (value, bytes) = status_json(&dir, &[]);
    assert!(bytes <= 6_144, "{bytes} bytes");
    assert_eq!(value["charter"]["rule_count"], 300);
    assert!(!value["limits"]["cut"].as_array().is_some_and(Vec::is_empty));
    assert_eq!(value["next_wave"]["run"][0]["item"], "0001");

    // A bigger budget keeps more; one too small for the run list says so.
    let (big, _) = status_json(&dir, &["--budget", "65536"]);
    assert_eq!(big["limits"]["cut"], json!([]));
    assert_eq!(big["next_wave"]["held"].as_array().map(Vec::len), Some(39));
    let small = ok(&dir, &["status", "--agents", "1", "--budget", "100"]);
    assert!(small.contains("over the budget by "), "{small}");
}

#[test]
fn two_calls_on_unchanged_state_are_the_same_bytes_but_for_the_clock() {
    let dir = folder("same");
    project(&dir, 3);
    ok(&dir, &["journal", "start", "0001"]);
    let first = ok(&dir, &["status", "--agents", "1"]);
    let (a, _) = status_json(&dir, &[]);
    std::thread::sleep(Duration::from_millis(1_100));
    let second = ok(&dir, &["status", "--agents", "1"]);
    let (b, _) = status_json(&dir, &[]);
    assert_eq!(body(&first), body(&second));
    assert_eq!(a["digest"], b["digest"]);
    // A client recomputes the digest from the answer: its JSON without
    // `schema`, `digest` and `clock`, compact.
    let mut rest = a.clone();
    if let Value::Object(map) = &mut rest {
        for key in ["schema", "digest", "clock"] {
            map.remove(key);
        }
    }
    let body_json = serde_json::to_string(&rest).unwrap_or_default();
    let hash = Sha256::digest(body_json.as_bytes());
    let hex: String = hash.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    });
    assert_eq!(a["digest"], format!("sha256:{hex}"));
    assert_ne!(a["clock"]["now"], b["clock"]["now"], "a second apart");
    assert!(first.contains("clock        the run began "), "{first}");
    assert!(
        first.contains("running      0001 on main (journal:E1, 0 events ago)"),
        "{first}"
    );

    // --since the same digest: one line, and the clock.
    let digest = a["digest"].as_str().unwrap_or_default();
    let same = ok(&dir, &["status", "--agents", "1", "--since", digest]);
    assert_eq!(
        same.lines().next(),
        Some(format!("unchanged    {digest}: nothing changed since that answer").as_str())
    );
    let (unchanged, _) = status_json(&dir, &["--since", digest]);
    assert_eq!(unchanged["unchanged"], true);
    ok(&dir, &["journal", "rework", "0002", "--caused-by", "0001"]);
    let changed = ok(&dir, &["status", "--agents", "1", "--since", digest]);
    assert!(changed.starts_with("status       sha256:"), "{changed}");
}

#[test]
fn a_held_rows_age_in_events_grows_as_other_events_are_written() {
    let dir = folder("age");
    project(&dir, 3);
    ok(&dir, &["journal", "rework", "0003", "--caused-by", "0001"]);
    let age = |dir: &Path| -> (Value, Value) {
        let (v, _) = status_json(dir, &[]);
        let row = v["next_wave"]["held"]
            .as_array()
            .and_then(|h| h.iter().find(|r| r["item"] == "0003").cloned())
            .unwrap_or_else(|| panic!("0003 isn't held: {v}"));
        (row["last"].clone(), row["age"].clone())
    };
    assert_eq!(age(&dir), (json!("journal:E1"), json!(0)));
    ok(&dir, &["journal", "--compacted"]);
    ok(&dir, &["journal", "--compacted"]);
    assert_eq!(age(&dir), (json!("journal:E1"), json!(2)));
    let (v, _) = status_json(&dir, &[]);
    let rows = v["clock"]["rows"].as_array().cloned().unwrap_or_default();
    assert!(
        rows.iter()
            .any(|r| r["item"] == "0003" && r["since"] == "journal:E1"),
        "{v}"
    );
}

#[test]
fn a_claim_quotes_a_fresh_read_id_or_is_refused_with_its_cause() {
    let dir = folder("ack");
    project(&dir, 1);
    let claim = |extra: &[&str]| -> Output {
        let mut args = vec!["claim", "rules.txt"];
        args.extend(extra);
        crew(&dir, &args)
    };
    let refused = |out: &Output, why: &str| {
        assert_eq!(out.status.code(), Some(3), "{out:?}");
        let err = text(&out.stderr);
        assert!(
            err.contains(&format!(
                "ack-refused: {why}: read `shuyi-crew charter` for a new id"
            )),
            "{err}"
        );
    };
    refused(&claim(&[]), "no --ack given");
    let out = claim(&["--json"]);
    let v: Value = serde_json::from_str(&text(&out.stdout)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        (v["error"].clone(), v["cause"].clone()),
        (json!("ack-refused"), json!("missing"))
    );

    // The charter prints the rules first, then the read id.
    let charter = ok(&dir, &["charter"]);
    assert!(charter.starts_with("# Standing rules\n"), "{charter}");
    assert!(charter.contains("(60 rules)"), "{charter}");
    let read = read_id(&charter);
    let out = claim(&["--ack", &read]);
    assert!(out.status.success(), "{out:?}");
    assert!(
        text(&out.stderr).contains(&format!("{read}: 24 of 25 left")),
        "{out:?}"
    );
    assert!(text(&out.stdout).contains("claimed  rules"), "{out:?}");

    // Another worker's id.
    let theirs = read_id(&ok(&dir, &["charter", "--as", "w2"]));
    refused(
        &claim(&["--ack", &theirs]),
        &format!("{theirs} was issued to worker w2, not to main"),
    );
    let out = claim(&["--ack", &theirs, "--as", "w2"]);
    assert!(out.status.success(), "{out:?}");

    // A compaction of this worker, after the read.
    let compacted = ok(&dir, &["journal", "--compacted"]);
    refused(
        &claim(&["--ack", &read]),
        &format!("compacted at {} after {read}", compacted.trim()),
    );
    // Not w2's: its id holds.
    assert!(claim(&["--ack", &theirs, "--as", "w2"]).status.success());

    // The charter changed since the read.
    let fresh = read_id(&ok(&dir, &["charter"]));
    write(&dir, "charter.md", &rules(61));
    let out = claim(&["--ack", &fresh, "--json"]);
    assert_eq!(out.status.code(), Some(3));
    let v: Value = serde_json::from_str(&text(&out.stdout)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v["cause"], "charter-changed");
    assert!(
        v["message"]
            .as_str()
            .is_some_and(|m| m.starts_with(&format!("charter changed since {fresh} (digest "))),
        "{v}"
    );

    // Only the exact guard is exempt: a path beside `--staged` is never
    // claimed without a read id, and a path that looks like a flag is
    // refused, never dropped.
    assert_eq!(claim(&["--staged"]).status.code(), Some(2));
    let out = claim(&["--ack", &read, "--frob"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(
        text(&out.stderr).contains("is written `./--frob`"),
        "{out:?}"
    );
    // A call made as a worker is told to read the charter as it.
    let out = claim(&["--as", "w3", "--ack", &read]);
    assert!(
        text(&out.stderr).contains("read `shuyi-crew charter --as w3` for a new id"),
        "{out:?}"
    );

    // `claim --staged` is git's guard: it takes no read id.
    assert_eq!(
        crew(&dir, &["claim", "--staged", "--ack", "R1"])
            .status
            .code(),
        Some(2)
    );
    assert!(ok(&dir, &["claim", "--staged"]).contains("nothing staged"));
}

#[test]
fn only_an_eval_arms_config_changes_a_read_ids_uses() {
    let dir = folder("arm");
    project(&dir, 1);
    let arm = dir.with_file_name("arm.ron");
    write(
        dir.parent().unwrap_or(&dir),
        "arm.ron",
        "(read_id_uses: Some(2))\n",
    );
    let env = [("SHUYI_CREW_ARM", arm.as_path())];
    let charter = text(&crew_env(&dir, &["charter"], &env).stdout);
    assert!(
        charter.contains("2 uses (set by the eval arm's config "),
        "{charter}"
    );
    let read = read_id(&charter);
    for left in ["1 of 2", "0 of 2"] {
        let out = crew_env(&dir, &["claim", "rules.txt", "--ack", &read], &env);
        assert!(out.status.success(), "{out:?}");
        assert!(
            text(&out.stderr).contains(&format!("{read}: {left} left")),
            "{out:?}"
        );
    }
    let out = crew_env(
        &dir,
        &["claim", "rules.txt", "--ack", &read, "--json"],
        &env,
    );
    assert_eq!(out.status.code(), Some(3));
    let v: Value = serde_json::from_str(&text(&out.stdout)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v["cause"], "used-up");
    assert_eq!(
        v["message"],
        format!("{read} is used: 2 of 2: read `shuyi-crew charter` for a new id")
    );
    // Without the arm, the ADR's 25, and where it comes from.
    let charter = ok(&dir, &["charter"]);
    assert!(
        charter.contains("25 uses (set by ADR-0187 §4 of Shuyi Engine, carried by ticket 3705; no round has measured it yet)"),
        "{charter}"
    );
    // An arm may change the number, never remove the check.
    write(
        dir.parent().unwrap_or(&dir),
        "arm.ron",
        "(read_id_uses: Some(0))\n",
    );
    let out = crew_env(&dir, &["charter"], &env);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stderr).contains("never remove the check"),
        "{out:?}"
    );
    // A project's shuyi-crew.ron can't set it.
    let ron = fs::read_to_string(dir.join("shuyi-crew.ron")).unwrap_or_default();
    write(
        &dir,
        "shuyi-crew.ron",
        &ron.replacen(
            "    version: 1,",
            "    version: 1,\n    read_id_uses: 100,",
            1,
        ),
    );
    let out = crew(&dir, &["charter"]);
    assert_eq!(out.status.code(), Some(1));
    assert!(
        text(&out.stderr).contains("`read_id_uses` is an eval arm's setting, never a project's"),
        "{out:?}"
    );
}

#[test]
fn a_project_without_a_charter_command_still_guards_its_calls() {
    let dir = folder("no-charter");
    project(&dir, 1);
    let ron = fs::read_to_string(dir.join("shuyi-crew.ron")).unwrap_or_default();
    let line = format!("        charter: Some({:?}),\n", print_file("charter.md"));
    write(&dir, "shuyi-crew.ron", &ron.replacen(&line, "", 1));
    let out = crew(&dir, &["charter"]);
    assert!(out.status.success(), "{out:?}");
    assert!(
        text(&out.stderr).contains("names no `commands.charter`"),
        "{out:?}"
    );
    let read = read_id(&text(&out.stdout));
    assert_eq!(crew(&dir, &["claim", "rules.txt"]).status.code(), Some(3));
    assert!(
        crew(&dir, &["claim", "rules.txt", "--ack", &read])
            .status
            .success()
    );
}

/// Guard of ticket 0040: a journal holding a line of a kind a newer build
/// wrote still serves every command, and `journal` prints the line as it
/// was written.
#[test]
fn every_command_keeps_working_past_a_kind_this_build_doesnt_know() {
    let dir = folder("unknown-kind");
    project(&dir, 2);
    ok(&dir, &["journal", "start", "0001"]);
    let future =
        r#"{"v":1,"id":"E2","at":5,"branch":"main","head":null,"kind":"a-future-kind","x":1}"#;
    let journal = dir.join(".git/shuyi-crew/journal.jsonl");
    let mut text = fs::read_to_string(&journal).unwrap_or_else(|e| panic!("{e}"));
    text.push_str(future);
    text.push('\n');
    fs::write(&journal, text).unwrap_or_else(|e| panic!("{e}"));

    // The run around it, the plan and the ages read past it.
    let answer = ok(&dir, &["status", "--agents", "1"]);
    assert!(answer.contains("running      0001 on main"), "{answer}");
    // A read id and its use count past it.
    let read = read_id(&ok(&dir, &["charter"]));
    assert_eq!(read, "R3");
    assert!(
        crew(&dir, &["claim", "rules.txt", "--ack", &read])
            .status
            .success()
    );
    // The pre-commit guard and the watcher.
    write(&dir, "rules.txt", "two\n");
    git(&dir, &["add", "rules.txt"]);
    assert!(ok(&dir, &["claim", "--staged"]).contains("holds them already"));
    ok(&dir, &["watch", "--once", "--base", "main"]);
    // The run closes, and `journal` prints the line unchanged.
    ok(&dir, &["journal", "finish", "0001", "landed"]);
    let lines = ok(&dir, &["journal"]);
    assert!(lines.lines().any(|l| l == future), "{lines}");
}

/// A worktree of `dir` beside it on a new branch `branch`.
fn worktree(dir: &Path, branch: &str) -> PathBuf {
    let path = dir.with_file_name(format!(
        "{}-{branch}",
        dir.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    ));
    let _ = fs::remove_dir_all(&path);
    git(
        dir,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            branch,
            &path.to_string_lossy(),
        ],
    );
    path
}

/// Each item writes a file of its own, so nothing but a problem or the
/// cap holds one.
fn apart(dir: &Path, items: usize) {
    for i in 1..=items {
        let fp = json!({
            "paths": [{"path": format!("src/own{i}.rs"), "planned": false, "reasons": []}],
            "resources": [],
        });
        write(dir, &format!("fp/{i:04}.json"), &fp.to_string());
    }
}

fn plan_json(dir: &Path, agents: &str) -> Value {
    let out = ok(dir, &["plan", "--agents", agents, "--json"]);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

fn ran(plan: &Value) -> Vec<String> {
    plan["run"].as_array().map_or_else(Vec::new, |a| {
        a.iter()
            .filter_map(|v| v.as_str().map(str::to_owned))
            .collect()
    })
}

#[test]
fn a_blocking_problem_holds_its_item_once_its_session_ends_and_a_resolve_clears_it() {
    let dir = folder("problem");
    project(&dir, 3);
    apart(&dir, 3);
    let t1 = worktree(&dir, "t0001-a");
    let t2 = worktree(&dir, "t0002-b");
    ok(&t1, &["journal", "start", "0001"]);
    ok(&t2, &["journal", "start", "0002"]);

    let r = read_id(&ok(&t1, &["charter"]));
    let problem = ok(
        &t1,
        &[
            "problem",
            "0001",
            "--kind",
            "env",
            "--what",
            "the token expired",
            "--blocking",
            "--ack",
            &r,
        ],
    )
    .trim()
    .to_owned();

    // Its worker is still running: the slot stays held, the item runs.
    let p = plan_json(&dir, "3");
    assert_eq!(ran(&p), ["0003"], "{p}");
    // The worker stops at its checkpoint; once its session has ended, the
    // item is held by the problem, named, and the rest of the wave runs.
    ok(
        &dir,
        &[
            "journal",
            "finish",
            "0001",
            "ended-unfinished",
            "--branch",
            "t0001-a",
        ],
    );
    let p = plan_json(&dir, "3");
    assert_eq!(ran(&p), ["0003"], "{p}");
    let held = &p["held"][0];
    assert_eq!(held["item"], "0001", "{p}");
    assert_eq!(held["why"]["code"], "problem", "{p}");
    assert!(
        held["why"]["line"]
            .as_str()
            .is_some_and(|l| l.contains(&problem)),
        "{p}"
    );
    let (s, _) = status_json(&dir, &[]);
    assert_eq!(s["problems"][0]["ref"], format!("journal:{problem}"));
    assert_eq!(s["problems"][0]["blocking"], true);

    // A problem about a question is resolved only once it is answered.
    let rm = read_id(&ok(&dir, &["charter"]));
    let q = ok(
        &dir,
        &[
            "problem",
            "0003",
            "--kind",
            "ticket",
            "--what",
            "is the premise right?",
            "--ref",
            "Q-7",
            "--blocking",
            "--ack",
            &rm,
        ],
    )
    .trim()
    .to_owned();
    // It is a refusal, exit 3, its last line the recovery (ticket 0061).
    let out = crew(&dir, &["problem", "0003", "--resolve", &q, "--ack", &rm]);
    assert!(text(&out.stderr).contains("question Q-7"), "{out:?}");
    refused_with(&out, "Answer Q-7 first");
    // Without a read id, a resolve is refused.
    let out = crew(&dir, &["problem", "0001", "--resolve", &problem]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    ok(
        &dir,
        &[
            "problem",
            "0001",
            "--resolve",
            &problem,
            "--ack",
            &rm,
            "--why",
            "renewed",
        ],
    );

    // The hold clears; the plan runs the item, which resumes in its open
    // start: a successor's session takes its slot again.
    let p = plan_json(&dir, "3");
    assert!(ran(&p).contains(&"0001".to_owned()), "{p}");
    let out = crew(&t1, &["journal", "start", "0001", "--session", "s2"]);
    assert!(
        text(&out.stderr).contains("resumes its open start (E1)"),
        "{out:?}"
    );
    let p = plan_json(&dir, "3");
    assert!(!ran(&p).contains(&"0001".to_owned()), "{p}");
    let out = crew(&t1, &["journal", "start", "0001", "--session", "s2"]);
    assert!(text(&out.stderr).contains("already started"), "{out:?}");
}

#[test]
fn with_a_cap_of_one_a_blocking_problem_keeps_its_slot_until_its_session_ends() {
    let dir = folder("problem-cap");
    project(&dir, 2);
    apart(&dir, 2);
    let t1 = worktree(&dir, "t0001-a");
    ok(&t1, &["journal", "start", "0001"]);
    let r = read_id(&ok(&t1, &["charter"]));
    ok(
        &t1,
        &[
            "problem",
            "0001",
            "--kind",
            "env",
            "--what",
            "no network",
            "--blocking",
            "--ack",
            &r,
        ],
    );
    let p = plan_json(&dir, "1");
    assert_eq!(ran(&p), Vec::<String>::new(), "{p}");
    assert_eq!(p["held"][0]["why"]["code"], "cap", "{p}");
    ok(
        &dir,
        &[
            "journal",
            "finish",
            "0001",
            "ended-unfinished",
            "--branch",
            "t0001-a",
        ],
    );
    let p = plan_json(&dir, "1");
    assert_eq!(ran(&p), ["0002"], "{p}");
}

/// The conductor's steps on a worker whose session returns a bare
/// question, twice: each end is journaled `ended-unfinished`, the first
/// resumed in its worktree, the second held with a blocking problem.
#[test]
fn a_worker_ending_unfinished_twice_is_resumed_once_then_held_and_its_slot_freed() {
    let dir = folder("unfinished");
    project(&dir, 2);
    apart(&dir, 2);
    let t1 = worktree(&dir, "t0001-a");
    ok(&t1, &["journal", "start", "0001", "--session", "s1"]);
    let end = [
        "journal",
        "finish",
        "0001",
        "ended-unfinished",
        "--branch",
        "t0001-a",
        "--why",
    ];
    let mut first = end.to_vec();
    first.push("returned a question, no report and no finish");
    ok(&dir, &first);
    // Idle: no slot taken, and the plan offers it to resume.
    let p = plan_json(&dir, "1");
    assert_eq!(ran(&p), ["0001"], "{p}");
    ok(&t1, &["journal", "start", "0001", "--session", "s2"]);
    let mut second = end.to_vec();
    second.push("returned a plan, no report and no finish");
    ok(&dir, &second);
    let r = read_id(&ok(&dir, &["charter"]));
    ok(
        &dir,
        &[
            "problem",
            "0001",
            "--kind",
            "other",
            "--what",
            "ended unfinished twice: a question and a plan",
            "--blocking",
            "--ack",
            &r,
        ],
    );
    let p = plan_json(&dir, "1");
    assert_eq!(ran(&p), ["0002"], "{p}");
    assert_eq!(p["held"][0]["why"]["code"], "problem", "{p}");
    // One start, one worktree for the run, throughout.
    let journal = ok(&dir, &["journal"]);
    assert_eq!(
        journal.matches("\"kind\":\"start\"").count(),
        1,
        "{journal}"
    );
    assert_eq!(
        journal.matches("\"outcome\":\"ended-unfinished\"").count(),
        2
    );
}

/// Asserts `out` is a refusal (exit 3) whose last line, its recovery,
/// starts with `recovery` (ticket 0061).
fn refused_with(out: &std::process::Output, recovery: &str) {
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let e = text(&out.stderr);
    let last = e.trim_end().lines().last().unwrap_or_default();
    assert!(last.starts_with(recovery), "{e}");
}

#[test]
fn a_problem_without_its_read_id_over_the_limit_or_from_another_run_is_refused() {
    let dir = folder("problem-refused");
    project(&dir, 2);
    apart(&dir, 2);
    let t1 = worktree(&dir, "t0001-a");
    let t2 = worktree(&dir, "t0002-b");
    ok(&t1, &["journal", "start", "0001"]);
    ok(&t2, &["journal", "start", "0002"]);
    // Without a read id, refused; over the limit, refused naming both.
    let what = [
        "problem",
        "0001",
        "--kind",
        "env",
        "--what",
        "the token expired",
        "--blocking",
    ];
    let out = crew(&t1, &what);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(text(&out.stderr).contains("--ack"), "{out:?}");
    let long = "x".repeat(2049);
    let out = crew(&t1, &["problem", "0001", "--kind", "env", "--what", &long]);
    assert!(
        text(&out.stderr).contains("at most 2048 bytes; this one is 2049"),
        "{out:?}"
    );
    // Another item's run may not write it.
    // Another item's run may not write it: a refusal, exit 3, its last
    // line the recovery (ticket 0061).
    let out = crew(&t2, &["problem", "0001", "--kind", "env", "--what", "x"]);
    assert!(text(&out.stderr).contains("runs `0002`"), "{out:?}");
    refused_with(&out, "Report it from `0001`'s own run");

    let journal = ok(&dir, &["journal"]);
    assert!(!journal.contains("\"kind\":\"problem\""), "{journal}");

    // A broken journal is an error, exit 1, never a refusal.
    let path = dir.join(".git/shuyi-crew/journal.jsonl");
    let mut broken = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    broken.push_str("{not json\n");
    fs::write(&path, broken).unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&t1, &["problem", "0001", "--kind", "env", "--what", "x"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
}

/// A usage reading's file in `dir`: the seven-day window at `used`,
/// recorded `age` seconds ago, resetting in four hours.
fn usage_file(dir: &Path, used: u32, age: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let text = format!(
        r#"{{"schema":"shuyi-crew/usage-window/v1","harness":"claude-code","recorded_at":{},"windows":[{{"window":"seven_day","used":{used},"resets_at":{}}}]}}"#,
        now - age,
        now + 4 * 3_600 + 30,
    );
    write(dir, "usage.json", &text);
    dir.join("usage.json").to_string_lossy().into_owned()
}

#[test]
fn status_shows_the_usage_window_under_its_cap_and_nothing_without_one() {
    let dir = folder("usage");
    project(&dir, 2);
    let (plain, _) = status_json(&dir, &[]);
    assert_eq!(plain["cap"]["bound"], "agents");
    assert_eq!(plain["cap"].get("usage"), None);
    assert_eq!(plain["cap"].get("why"), None);
    let text = ok(&dir, &["status", "--agents", "1"]);
    assert!(!text.contains("\nusage        "), "{text}");

    // A stale reading under 100% is none.
    let stale = usage_file(&dir, 60, 31 * 60);
    let (same, _) = status_json(&dir, &["--usage", &stale]);
    assert_eq!(same["cap"], plain["cap"]);
    assert_eq!(same["digest"], plain["digest"]);

    // In force but not binding: the user's count still binds.
    let file = usage_file(&dir, 80, 60);
    let (v, _) = status_json(&dir, &["--usage", &file]);
    assert_eq!(v["cap"]["cap"], 1);
    assert_eq!(v["cap"]["bound"], "agents");
    assert_eq!(v["cap"]["why"], "the count you gave");
    assert_eq!(v["cap"]["usage"][0]["window"], "seven_day");
    assert_eq!(v["cap"]["usage"][0]["used"], 80);
    // The usage note is outside the digest, like the clock.
    assert_eq!(v["digest"], plain["digest"]);

    // Used up: paused, however old the reading.
    let file = usage_file(&dir, 100, 2 * 3_600);
    let (v, _) = status_json(&dir, &["--usage", &file]);
    assert_eq!(v["cap"]["cap"], 0);
    assert_eq!(v["cap"]["bound"], "usage");
    assert_eq!(
        v["cap"]["why"],
        "paused: this week's usage is used up, resets in 4h00m"
    );
    assert!(v["cap"]["usage"][0]["age"].as_u64() >= Some(7_200));
    assert_eq!(v["next_wave"]["run"], json!([]));
    let text = ok(&dir, &["status", "--agents", "1", "--usage", &file]);
    assert!(
        text.contains("usage        paused: this week's usage is used up, resets in 4h00m\n"),
        "{text}"
    );
}
