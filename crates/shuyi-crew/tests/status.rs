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
/// recorded `age` seconds ago, resetting in two and a half days: the
/// countdown reads `2 days` for the next 12 hours, however slow the
/// commands that read it are (ticket 0202).
fn usage_file(dir: &Path, used: u32, age: u64) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let text = format!(
        r#"{{"schema":"shuyi-crew/usage-window/v1","harness":"claude-code","recorded_at":{},"windows":[{{"window":"seven_day","used":{used},"resets_at":{}}}]}}"#,
        now - age,
        now + 2 * 86_400 + 12 * 3_600,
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
        "paused: this week's usage is used up, resets in 2 days"
    );
    assert!(v["cap"]["usage"][0]["age"].as_u64() >= Some(7_200));
    assert_eq!(v["next_wave"]["run"], json!([]));
    let text = ok(&dir, &["status", "--agents", "1", "--usage", &file]);
    assert!(
        text.contains("usage        paused: this week's usage is used up, resets in 2 days\n"),
        "{text}"
    );
}

// Ticket 0045: `status --pane --json`, the pane's store-only snapshot, and
// `groups`, the conductor's groups and lines.

/// The journal of the repository in `dir`.
fn journal(dir: &Path) -> PathBuf {
    dir.join(".git").join("shuyi-crew").join("journal.jsonl")
}

/// Appends an event of `kind` written on `branch` to `dir`'s journal, as
/// the store writes one: what a run in another worktree would have
/// journaled. Returns its id.
fn append(dir: &Path, branch: &str, kind: &Value) -> String {
    let path = journal(dir);
    let have = fs::read_to_string(&path).unwrap_or_default();
    let id = format!("E{}", have.lines().count() + 1);
    let mut event = json!({"v": 1, "id": id, "at": 1, "branch": branch, "head": null});
    if let (Value::Object(e), Value::Object(k)) = (&mut event, kind) {
        e.extend(k.clone());
    }
    fs::create_dir_all(path.parent().unwrap_or(dir)).unwrap_or_else(|e| panic!("{e}"));
    fs::write(&path, format!("{have}{event}\n")).unwrap_or_else(|e| panic!("{e}"));
    id
}

/// A start of `item` on `branch`.
fn start(dir: &Path, item: &str, branch: &str) -> String {
    append(
        dir,
        branch,
        &json!({"kind": "start", "item": item, "worktree": "elsewhere"}),
    )
}

/// A start of `item` on `branch` by the session `session`, whose worker
/// asks the user and waits (ticket 0089).
fn asks(dir: &Path, item: &str, branch: &str, session: &str) {
    let start = append(
        dir,
        branch,
        &json!({"kind": "start", "item": item, "worktree": "elsewhere", "session": session}),
    );
    append(
        dir,
        branch,
        &json!({"kind": "ask", "item": item, "start": start}),
    );
}

/// `args` with a fresh read id.
fn acked(dir: &Path, args: &[&str]) -> Output {
    let read = read_id(&ok(dir, &["charter"]));
    let mut all: Vec<&str> = args.to_vec();
    all.extend(["--ack", &read]);
    crew(dir, &all)
}

/// A course of `items` in `dir`'s journal, as `course` writes one: the
/// pane shows a course's items only (ticket 0110).
fn course(dir: &Path, items: &[&str]) {
    append(
        dir,
        "main",
        &json!({"kind": "course", "goal": items.join(","), "items": items, "fill": false}),
    );
}

/// The command that writes `marker` and fails.
fn failing(marker: &str) -> String {
    if cfg!(windows) {
        format!("echo ran> {marker} & exit 1")
    } else {
        format!("echo ran > {marker}; exit 1")
    }
}

/// A project whose every command writes `ran.txt` and exits 1.
fn failing_ron() -> String {
    let f = failing("ran.txt");
    let (fp, cf) = (ignoring(&f, "{id}"), ignoring(&f, "{ids}"));
    format!(
        "(\n    version: 1,\n    commands: (\n        items: {f:?},\n        \
         footprint: {fp:?},\n        conflicts: {cf:?},\n        graph: Some({f:?}),\n        \
         resources: Some({f:?}),\n        checks: [{f:?}],\n        charter: Some({f:?}),\n        \
         brief: Some({f:?}),\n    ),\n    session: Some((cores: 1, memory_mib: 1, disk_mib: 1)),\n)\n"
    )
}

/// The pane's board on `dir`: a course of eight items whose titles name
/// an id, a path, a hold code and a branch, its runs in every state, the
/// conductor's lines, and the plan `plan` wrote.
///
/// - 0001 runs (working); 0002 needs the user's decision (needs-you);
///   0003 waits on 0001 (waiting); 0004 runs, its claim refused (waiting);
///   0005 is held by a blocking problem (snag); 0006's checks failed, and
///   it isn't ready (snag); 0007 landed; 0008 is ready (queued).
/// - Two runs take a slot, and the plan's cap is 3, so 0008 runs on any
///   machine that fits three sessions.
/// - lighting is 0001, 0002 and 0003, its line "after your answer";
///   shadows is 0004 and 0005; 0004's own line is "after the sky is lit".
fn board(dir: &Path) {
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: {:?},\n        \
         items_none: Some(\"No ticket is ready.\"),\n        footprint: {:?},\n        \
         conflicts: {:?},\n        graph: Some({:?}),\n        checks: [],\n        \
         charter: Some({:?}),\n    ),\n    \
         session: Some((cores: 1, memory_mib: 1, disk_mib: 1)),\n)\n",
        print_file("items.txt"),
        print_file("fp/{id}.json"),
        ignoring(&print_file("conflicts.json"), "{ids}"),
        print_file("graph.json"),
        print_file("charter.md"),
    );
    write(dir, "shuyi-crew.ron", &ron);
    let graph = json!({"items": [
        {"id": "0001", "title": "The sky's light"},
        {"id": "0002", "title": "Pick the shadow look", "human": "decision"},
        {"id": "0003", "title": "Soft shadows after 0001", "waits_for": ["0001"]},
        {"id": "0004", "title": "Bake the light maps"},
        {"id": "0005", "title": "Fix src/light.rs"},
        {"id": "0006", "title": "`blocked` tests"},
        {"id": "0007", "title": "Tone mapping"},
        {"id": "0008", "title": "Merge t0001-a"},
    ]});
    write(dir, "graph.json", &graph.to_string());
    // 0002 is started after the plan (below), so it isn't ready here.
    let ready = ["0001", "0004", "0005", "0008"];
    write(dir, "items.txt", &(ready.join("\n") + "\n"));
    for id in [
        "0001", "0002", "0003", "0004", "0005", "0006", "0007", "0008",
    ] {
        let fp = json!({
            "paths": [{"path": format!("src/{id}.rs"), "planned": false, "reasons": []}],
            "resources": [],
        });
        write(dir, &format!("fp/{id}.json"), &fp.to_string());
    }
    write(dir, "conflicts.json", &json!({"pairs": []}).to_string());
    write(dir, "charter.md", &rules(3));
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);

    let out = acked(
        dir,
        &[
            "course",
            "0001-0008",
            "--title",
            "3D rendering",
            "--group",
            "lighting=0001,0002,0003",
            "--group",
            "shadows=0004,0005",
        ],
    );
    assert!(out.status.success(), "{out:?}");
    start(dir, "0001", "t0001-a");
    start(dir, "0004", "t0004-a");
    append(
        dir,
        "t0004-a",
        &json!({"kind": "refused", "resources": ["rules"], "holder_branch": "t0001-a",
                "holder_item": "0001"}),
    );
    append(
        dir,
        "main",
        &json!({"kind": "problem", "item": "0005", "class": "env",
                "what": "the disk is full", "blocking": true}),
    );
    append(
        dir,
        "t0006-a",
        &json!({"kind": "land-step", "item": "0006", "step": "checks", "ok": false,
                "code": 1, "log": null, "commit": null, "paths": []}),
    );
    let landed = start(dir, "0007", "t0007-a");
    append(
        dir,
        "main",
        &json!({"kind": "finish", "item": "0007", "outcome": "landed", "start": landed}),
    );
    let out = acked(
        dir,
        &[
            "groups",
            "--line",
            "lighting=after your answer",
            "--line",
            "0004=after the sky is lit",
        ],
    );
    assert!(out.status.success(), "{out:?}");
    ok(dir, &["plan", "--agents", "3"]);
    // The decision runs, and its worker asks the user in its own session
    // (ticket 0089). Started after the plan, so the plan's free slot goes
    // to 0008 on any runner: a 3-core one fits three runs.
    asks(dir, "0002", "t0002-a", "agent-2");
}

/// `status --pane --json`'s answer, checked against its schema.
fn pane(dir: &Path, args: &[&str]) -> (Value, String) {
    let mut all = vec!["status", "--pane", "--json", "--agents", "1"];
    all.extend(args);
    let out = ok(dir, &all);
    let value: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("schemas/status-pane.v1.json");
    let schema: Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}")))
            .unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    let errors: Vec<String> = validator
        .iter_errors(&value)
        .map(|e| e.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:?} in {value}");
    (value, out)
}

/// The run of `item` in a snapshot.
fn run_of(snapshot: &Value, item: &str) -> Value {
    snapshot["runs"]
        .as_array()
        .and_then(|r| r.iter().find(|r| r["item"] == item).cloned())
        .unwrap_or_else(|| panic!("no run of {item} in {snapshot}"))
}

/// Ticket 0244: the mod compacts no conductor of chats, and knows one by this.
#[test]
fn the_pane_says_a_course_of_chats_and_no_other() {
    let dir = folder("pane-chats");
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    write(&dir, "shuyi-crew.ron", &failing_ron());
    assert_eq!(pane(&dir, &[]).0.get("chats"), None);
    course(&dir, &["0001"]);
    assert_eq!(pane(&dir, &[]).0.get("chats"), None);
    append(
        &dir,
        "main",
        &json!({"kind": "course", "goal": "0001", "items": ["0001"], "fill": false, "chats": true}),
    );
    assert_eq!(pane(&dir, &[]).0["chats"], true);
}

/// A project that lands by pull request on github.com, every command of
/// it failing, with `merge` as its `land.merge`, and a course of 0001 and
/// 0002.
fn hosted(name: &str, merge: bool) -> PathBuf {
    let dir = folder(name);
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    let origin = "git@github.com:o/r.git";
    git(&dir, &["remote", "add", "origin", origin]);
    let mut land = "to: PullRequest".to_owned();
    if merge {
        let f = failing("ran.txt");
        let (ready, merge) = (ignoring(&f, "{branch}"), ignoring(&f, "{branch} {head}"));
        land = format!("{land}, pr_ready: Some({ready:?}), merge: Some({merge:?})");
    }
    let ron = failing_ron().replace(
        "    session:",
        &format!("    land: ({land}),\n    session:"),
    );
    write(&dir, "shuyi-crew.ron", &ron);
    course(&dir, &["0001", "0002"]);
    dir
}

/// A run of `item` handed back, its pull request the only thing it waits for.
fn handed_back(dir: &Path, item: &str) {
    let branch = format!("t{item}-a");
    let start = start(dir, item, &branch);
    append(
        dir,
        &branch,
        &json!({"kind": "finish", "item": item, "outcome": "ended-unfinished", "start": start,
            "waits": "merge"}),
    );
}

/// What the watcher journals: `ended`, and the verdict of each pull request.
fn verdicts(dir: &Path, ended: &[&str], prs: &[(&str, u32, &str)]) {
    let prs: Vec<Value> = prs
        .iter()
        .map(|(item, n, verdict)| {
            let branch = if item.starts_with('#') {
                "tickets-a".to_owned()
            } else {
                format!("t{item}-a")
            };
            json!({"item": item, "branch": branch, "pr": format!("#{n}"), "verdict": verdict,
                "line": format!("{item} #{n}: {verdict}")})
        })
        .collect();
    append(
        dir,
        "main",
        &json!({"kind": "pull-requests", "ended": ended, "prs": prs}),
    );
}

/// The numbers of the pane's pull requests that are the user's to merge.
fn to_merge(dir: &Path) -> Vec<u64> {
    let (snapshot, _) = pane(dir, &[]);
    assert!(!dir.join("ran.txt").exists(), "a command ran: {snapshot}");
    let prs = snapshot.get("to_merge").and_then(Value::as_array).cloned();
    prs.unwrap_or_default()
        .iter()
        .filter_map(|pr| pr["number"].as_u64())
        .collect()
}

/// `land` left 0001's merge to somebody: to the user, or to a later `land`.
fn merge_left(dir: &Path, user: bool) {
    let mut event = json!({"kind": "merge-held", "item": "0001", "item_branch": "t0001-a",
        "why": "it changes `shuyi-crew.ron`"});
    if user {
        event["user"] = json!(true);
    }
    append(dir, "t0001-a", &event);
}

/// Ticket 0304: a change of `shuyi-crew.ron` is the user's to merge, and one
/// that `land` merges by itself is never shown; each goes once it is red,
/// waits, is worked on again, closed or merged.
#[test]
fn the_pane_has_a_ready_pull_request_land_leaves_to_the_user_until_it_isnt() {
    let dir = hosted("pane-to-merge-config", true);
    handed_back(&dir, "0001");
    handed_back(&dir, "0002");
    let both = |verdict| [("0001", 7, verdict), ("0002", 8, "ready")];
    verdicts(&dir, &[], &both("ready"));
    assert_eq!(to_merge(&dir), [0; 0], "`land` merges both");
    merge_left(&dir, false);
    assert_eq!(to_merge(&dir), [0; 0], "`land` runs again");
    merge_left(&dir, true);
    let (snapshot, _) = pane(&dir, &[]);
    let pr = &snapshot["to_merge"][0];
    assert_eq!(pr["url"], "https://github.com/o/r/pull/7");
    assert_eq!(pr["why"], "it changes `shuyi-crew.ron`");
    assert!(ok(&dir, &["status", "--pane"]).contains("Needs you: merge #7"));
    for not in ["needs a fix", "waiting"] {
        verdicts(&dir, &[], &both(not));
        assert_eq!(to_merge(&dir), [0; 0], "{not}");
        verdicts(&dir, &[], &both("ready"));
        assert_eq!(to_merge(&dir), [7], "ready again after {not}");
    }
    // The host works out its merge anew after another's: it stays.
    append(
        &dir,
        "main",
        &json!({"kind": "pull-requests", "moved": true, "prs": [{"item": "0001",
            "branch": "t0001-a", "pr": "#7", "verdict": "waiting", "line": "x", "settling": true}]}),
    );
    assert_eq!(to_merge(&dir), [7]);
    verdicts(&dir, &["#7 merged"], &[("0002", 8, "ready")]);
    assert_eq!(to_merge(&dir), [0; 0], "merged");
    verdicts(&dir, &[], &both("ready"));
    assert_eq!(to_merge(&dir), [7]);
    start(&dir, "0001", "t0001-a");
    assert_eq!(to_merge(&dir), [0; 0], "a worker is on it again");
}

/// Ticket 0304: with no `land.merge`, each that is ready is the user's.
#[test]
fn the_pane_has_every_ready_pull_request_of_a_project_with_no_land_merge() {
    let dir = hosted("pane-to-merge-every", false);
    handed_back(&dir, "0001");
    handed_back(&dir, "0002");
    verdicts(&dir, &[], &[("0001", 7, "ready"), ("0002", 8, "ready")]);
    assert_eq!(to_merge(&dir), [7, 8]);
    // A change shown to the user for their yes is that alone.
    let shown = |action: &str| {
        append(
            &dir,
            "t0001-a",
            &json!({"kind": "preview", "item": "0001", "item_branch": "t0001-a", "action": action,
                "patch": "p"}),
        );
    };
    shown("loaded");
    assert_eq!(to_merge(&dir), [8]);
    shown("restored");
    assert_eq!(to_merge(&dir), [7, 8]);
    append(&dir, "main", &json!({"kind": "course-ended"}));
    assert_eq!(to_merge(&dir), [0; 0], "no course");
}

/// Ticket 0304: one with no item is never `land`'s to merge.
#[test]
fn the_pane_has_a_ready_pull_request_with_no_item() {
    let dir = hosted("pane-to-merge-no-item", true);
    append(
        &dir,
        "main",
        &json!({"kind": "pull-request-added", "number": 9, "title": "Ticket 0002: Faster shadows",
            "pr_branch": "tickets-a"}),
    );
    assert_eq!(to_merge(&dir), [0; 0], "no verdict yet");
    verdicts(&dir, &[], &[("#9", 9, "ready")]);
    let (snapshot, _) = pane(&dir, &[]);
    assert_eq!(snapshot["to_merge"][0]["title"], "Faster shadows");
    assert_eq!(to_merge(&dir), [9]);
    append(
        &dir,
        "main",
        &json!({"kind": "pull-request-dropped", "number": 9, "title": "x", "ended": "closed"}),
    );
    assert_eq!(to_merge(&dir), [0; 0]);
}

#[test]
fn the_pane_reads_the_store_alone_and_runs_no_project_command() {
    let dir = folder("pane-store-only");
    board(&dir);
    write(&dir, "shuyi-crew.ron", &failing_ron());
    let _ = fs::remove_file(dir.join("ran.txt"));
    let (snapshot, _) = pane(&dir, &[]);
    assert!(
        !dir.join("ran.txt").exists(),
        "a project command ran: {snapshot}"
    );
    assert_eq!(snapshot["schema"], "shuyi-crew/status-pane/v1");
    assert_eq!(snapshot["goal"], "3D rendering");
    assert_eq!(snapshot["cap"]["cap"], 1);
    // Not done yet: 3710's level, 3751's and 0039's
    // questions, 0054's reviews.
    assert_eq!(snapshot["level"], Value::Null);
    // 0004's refused claim, which 0001 holds and hasn't read (0167).
    assert_eq!(
        snapshot["threads"],
        json!([{"runs": ["0001", "0004"], "unread": 1}])
    );
    assert_eq!(snapshot["questions"], 0);
    assert_eq!(snapshot["reviews"], json!({"waiting": 0, "batch": 0}));
    // The asking worker's start and its `ask` came after the plan.
    assert_eq!(snapshot["plan_age"], 2);

    // Every state, each hold its own; the reason is the conductor's line
    // where it wrote one, else `null`.
    for (item, state, reason) in [
        ("0001", "working", Some("after your answer")),
        ("0002", "needs-you", Some("after your answer")),
        ("0003", "waiting", Some("after your answer")),
        ("0004", "waiting", Some("after the sky is lit")),
        ("0005", "snag", None),
        ("0006", "snag", None),
        ("0007", "landed", None),
        ("0008", "queued", None),
    ] {
        let run = run_of(&snapshot, item);
        assert_eq!(run["state"], state, "{run}");
        assert_eq!(run["reason"], json!(reason), "{run}");
        assert_eq!(run["review"], Value::Null, "{run}");
    }

    // Every user string passes `plain::check`: the titles naming an id, a
    // path, a hold code or a branch are `null`.
    let ids: Vec<String> = (1..=8).map(|i| format!("{i:04}")).collect();
    let branches: Vec<String> = ["t0001-a", "t0004-a", "t0006-a", "t0007-a"]
        .map(str::to_owned)
        .to_vec();
    let known = shuyi_crew_plan::plain::Known {
        ids: &ids,
        branches: &branches,
    };
    let mut strings: Vec<&Value> = vec![&snapshot["goal"]];
    for run in snapshot["runs"].as_array().into_iter().flatten() {
        strings.extend([&run["title"], &run["group"], &run["reason"]]);
    }
    for group in snapshot["groups"].as_array().into_iter().flatten() {
        strings.extend([&group["name"], &group["line"]]);
    }
    for s in strings.into_iter().filter_map(Value::as_str) {
        assert!(
            shuyi_crew_plan::plain::check(s, known).is_ok(),
            "{s:?} isn't plain"
        );
    }
    assert_eq!(run_of(&snapshot, "0001")["title"], "The sky's light");
    for item in ["0003", "0005", "0006", "0008"] {
        assert_eq!(run_of(&snapshot, item)["title"], Value::Null, "{item}");
    }
}

/// Ticket 0110: the pane is the conductor's view. With no course in force
/// its board is empty, however many runs the journal holds open or landed;
/// with one, it holds the course's items only.
#[test]
fn the_pane_shows_the_courses_items_only_and_none_without_a_course() {
    let dir = folder("pane-no-course");
    project(&dir, 3);
    apart(&dir, 3);
    ok(&dir, &["plan", "--agents", "3"]);
    start(&dir, "0001", "t0001-a");
    start(&dir, "0002", "t0002-a");
    let landed = start(&dir, "0003", "t0003-a");
    append(
        &dir,
        "main",
        &json!({"kind": "finish", "item": "0003", "outcome": "landed", "start": landed}),
    );
    let (empty, _) = pane(&dir, &[]);
    assert_eq!(empty["runs"], json!([]), "{empty}");
    assert_eq!(empty["groups"], json!([]), "{empty}");
    assert_eq!(empty["goal"], Value::Null, "{empty}");
    assert_eq!(empty["me"], Value::Null, "{empty}");
    // The rest of the pane is there to draw.
    assert_eq!(empty["cap"]["cap"], 1, "{empty}");
    assert!(empty["plan_age"].is_u64(), "{empty}");

    // A course of 0002 alone: its item, none of the other open runs.
    course(&dir, &["0002"]);
    let (one, _) = pane(&dir, &[]);
    let items: Vec<&Value> = one["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|r| &r["item"])
        .collect();
    assert_eq!(items, [&json!("0002")], "{one}");
    assert_eq!(run_of(&one, "0002")["state"], "working");

    // The board's course of eight: a run open outside it isn't drawn.
    let other = folder("pane-course-only");
    board(&other);
    start(&other, "0042", "t0042-a");
    let (b, _) = pane(&other, &[]);
    assert_eq!(b["runs"].as_array().map(Vec::len), Some(8), "{b}");
    assert!(
        b["runs"]
            .as_array()
            .into_iter()
            .flatten()
            .all(|r| r["item"] != "0042"),
        "{b}"
    );
}

/// Ticket 0080: `me` is the item of the open run on the branch of the
/// worktree the command runs in, else `null`, and it is in the digest.
#[test]
fn the_pane_names_this_worktrees_run_as_me() {
    let dir = folder("pane-me");
    board(&dir);
    // On `main`: no run of this worktree.
    let (on_main, _) = pane(&dir, &[]);
    assert_eq!(on_main["me"], Value::Null, "{on_main}");

    // In the worktree of 0001's run (a run's branch), `me` is 0001; one
    // store, so the runs are the same.
    let wt = dir.with_file_name(format!(
        "{}-wt",
        dir.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("pane-me")
    ));
    let _ = fs::remove_dir_all(&wt);
    let path = wt.to_string_lossy().into_owned();
    git(
        &dir,
        &["worktree", "add", "--quiet", "-b", "t0001-a", &path],
    );
    let (in_run, _) = pane(&wt, &[]);
    assert_eq!(in_run["me"], "0001", "{in_run}");
    assert_eq!(in_run["runs"], on_main["runs"]);
    // `me` is in the digest: the two worktrees' answers differ, and
    // `--since` the main worktree's digest is no `unchanged` here.
    assert_ne!(in_run["digest"], on_main["digest"]);
    let since = on_main["digest"].as_str().unwrap_or_default();
    let (here, _) = pane(&wt, &["--since", since]);
    assert_eq!(here["me"], "0001", "{here}");

    // A branch with no open run (0007's landed) and a detached `HEAD`
    // name none.
    git(&wt, &["switch", "--quiet", "-c", "t0007-a"]);
    assert_eq!(pane(&wt, &[]).0["me"], Value::Null);
    git(&wt, &["switch", "--quiet", "--detach"]);
    assert_eq!(pane(&wt, &[]).0["me"], Value::Null);
    let _ = fs::remove_dir_all(&wt);
}

/// Ticket 0262: the snapshot names the session that last ran `step`, from
/// every worktree alike, and it is in the digest: Shuyi Studio knows the
/// conductor's chat by it.
#[test]
fn the_pane_names_the_session_that_conducts() {
    let dir = folder("pane-conductor");
    board(&dir);
    let noted = dir.join(".git/shuyi-crew/conductor-session");
    let _ = fs::remove_file(&noted);
    let (none, _) = pane(&dir, &[]);
    assert_eq!(none["conductor"], Value::Null, "{none}");
    fs::write(&noted, "chat-1\n").unwrap_or_else(|e| panic!("{e}"));
    let since = none["digest"].as_str().unwrap_or_default();
    let (named, _) = pane(&dir, &["--since", since]);
    assert_eq!(named["conductor"], "chat-1", "{named}");
}

/// Ticket 0086: each run's `session` is the handle `journal start
/// --session` recorded for its open start, a successor's once one came;
/// `null` with no handle, while idle, and for a queued or a landed run.
#[test]
fn the_pane_names_each_open_runs_session_and_none_for_the_rest() {
    let dir = folder("pane-session");
    project(&dir, 3);
    apart(&dir, 3);
    ok(&dir, &["plan", "--agents", "3"]);
    let t1 = worktree(&dir, "t0001-a");
    let t2 = worktree(&dir, "t0002-b");
    ok(&t1, &["journal", "start", "0001", "--session", "a1"]);
    ok(&t2, &["journal", "start", "0002"]);
    course(&dir, &["0001", "0002", "0003"]);
    let (snapshot, _) = pane(&dir, &[]);
    assert_eq!(run_of(&snapshot, "0001")["session"], "a1", "{snapshot}");
    // A start with no handle.
    assert_eq!(run_of(&snapshot, "0002")["session"], Value::Null);
    // Queued: no session at work.
    assert_eq!(run_of(&snapshot, "0003")["state"], "queued");
    assert_eq!(run_of(&snapshot, "0003")["session"], Value::Null);

    // Its session ended unfinished: idle, a successor due, so none.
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
    let (idle, _) = pane(&dir, &[]);
    assert_eq!(run_of(&idle, "0001")["session"], Value::Null, "{idle}");
    // `session` is in the digest.
    assert_ne!(idle["digest"], snapshot["digest"]);

    // The successor's handle wins over the start's.
    ok(&t1, &["journal", "start", "0001", "--session", "a2"]);
    let (resumed, _) = pane(&dir, &[]);
    assert_eq!(run_of(&resumed, "0001")["session"], "a2", "{resumed}");

    // Landed: none.
    ok(
        &dir,
        &["journal", "finish", "0001", "landed", "--branch", "t0001-a"],
    );
    let (landed, _) = pane(&dir, &[]);
    assert_eq!(run_of(&landed, "0001")["state"], "landed", "{landed}");
    assert_eq!(run_of(&landed, "0001")["session"], Value::Null);

    // The board's other runs: no start recorded a handle but the
    // decision's, whose worker asks in its own session (ticket 0089).
    let other = folder("pane-session-board");
    board(&other);
    let (b, _) = pane(&other, &[]);
    for run in b["runs"].as_array().into_iter().flatten() {
        let want = if run["item"] == "0002" {
            json!("agent-2")
        } else {
            Value::Null
        };
        assert_eq!(run["session"], want, "{run}");
    }
    let _ = fs::remove_dir_all(&t1);
    let _ = fs::remove_dir_all(&t2);
}

/// Ticket 0089: a worker that asks the user in its own session reads
/// needs-you with its session, at work, until it has the answer; one
/// fixing its failed landing reads snag with its session; a run whose
/// session ended has none at work, and draws as an empty desk.
#[test]
fn a_worker_that_asks_or_fixes_its_landing_is_a_session_at_work() {
    let dir = folder("pane-at-work");
    project(&dir, 3);
    apart(&dir, 3);
    ok(&dir, &["plan", "--agents", "3"]);
    let t1 = worktree(&dir, "t0001-a");
    let t2 = worktree(&dir, "t0002-b");
    ok(&t1, &["journal", "start", "0001", "--session", "a1"]);
    // A run in a session the user started: no handle, at work all the same.
    ok(&t2, &["journal", "start", "0002"]);
    course(&dir, &["0001", "0002", "0003"]);
    let state = |item: &str| {
        let (snapshot, _) = pane(&dir, &[]);
        let run = run_of(&snapshot, item);
        (
            run["state"].clone(),
            run["session"].clone(),
            run["at_work"].clone(),
        )
    };
    assert_eq!(state("0001"), (json!("working"), json!("a1"), json!(true)));
    assert_eq!(state("0002"), (json!("working"), Value::Null, json!(true)));
    assert_eq!(state("0003"), (json!("queued"), Value::Null, json!(false)));

    // Its worker asks the user, in its own session: needs-you, opened by
    // its session.
    ok(&t1, &["journal", "ask", "0001"]);
    assert_eq!(
        state("0001"),
        (json!("needs-you"), json!("a1"), json!(true))
    );
    let lines = fs::read_to_string(journal(&dir)).unwrap_or_default();
    let ask: Value = serde_json::from_str(lines.lines().last().unwrap_or_default())
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(ask["kind"], "ask", "{ask}");
    assert_eq!(ask["start"], "E1", "{ask}");
    ok(&t1, &["journal", "answered", "0001"]);
    assert_eq!(state("0001"), (json!("working"), json!("a1"), json!(true)));

    // Only a run's own worker asks: not from a branch with no open start
    // of it.
    let out = crew(&t2, &["journal", "ask", "0001"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let out = crew(&t1, &["journal", "ask", "0001", "--why", "x"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    // A wrong flag is one line, never the whole help (ticket 0097).
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert_eq!(said.lines().count(), 1, "{said}");
    assert!(said.contains("`--why`"), "{said}");
    assert!(said.contains("`shuyi-crew --help`"), "{said}");

    // Its landing's checks failed, its worker fixing them: snag, at work.
    append(
        &dir,
        "t0001-a",
        &json!({"kind": "land-step", "item": "0001", "step": "checks", "ok": false,
                "code": 1, "log": null, "commit": null, "paths": []}),
    );
    assert_eq!(state("0001"), (json!("snag"), json!("a1"), json!(true)));

    // An ask closes when its session ends; the snag stays, no session at
    // work: an empty desk.
    ok(&t1, &["journal", "ask", "0001"]);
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
    assert_eq!(state("0001"), (json!("snag"), Value::Null, json!(false)));
    // A successor takes it up: at work again.
    ok(&t1, &["journal", "start", "0001", "--session", "a2"]);
    assert_eq!(state("0001"), (json!("snag"), json!("a2"), json!(true)));
    let _ = fs::remove_dir_all(&t1);
    let _ = fs::remove_dir_all(&t2);
}

/// Ticket 0186: the board Nick saw. A start `step` made is no worker
/// until its handle is recorded; a session's end empties the desk; a
/// message resumes the same session, whose handle given again puts its
/// worker back, journaled once. The state, `at_work` and the group's
/// counts say the same at each point.
#[test]
fn a_run_is_at_work_only_with_a_live_worker_and_a_resumed_one_is_again() {
    let dir = folder("pane-resumed");
    project(&dir, 3);
    apart(&dir, 3);
    ok(&dir, &["plan", "--agents", "3"]);
    course(&dir, &["0001", "0002", "0003"]);
    append(
        &dir,
        "t0001-a",
        &json!({"kind": "start", "item": "0001", "worktree": "elsewhere",
                "harness": "claude-code", "effort": "medium", "agents": 1}),
    );
    // A session the user started, with no handle: at work all the same.
    start(&dir, "0002", "t0002-b");
    // 0001's state, whether it is at work and its session, then the one
    // group's ready, running and waiting; at every point the runs working
    // are the runs at work, and what comes next is all the rest.
    let said = || {
        let (snapshot, _) = pane(&dir, &[]);
        let runs = snapshot["runs"].as_array().cloned().unwrap_or_default();
        let of = |f: &dyn Fn(&Value) -> bool| runs.iter().filter(|r| f(r)).count();
        let group = snapshot["groups"][0].clone();
        assert_eq!(
            of(&|r| r["state"] == "working"),
            of(&|r| r["at_work"] == true),
            "{snapshot}"
        );
        assert_eq!(
            json!(of(&|r| r["at_work"] == true)),
            group["running"],
            "{snapshot}"
        );
        let run = run_of(&snapshot, "0001");
        json!([
            run["state"],
            run["at_work"],
            run["session"],
            group["ready"],
            group["running"],
            group["waiting"]
        ])
    };
    let events = || {
        fs::read_to_string(journal(&dir))
            .unwrap_or_default()
            .lines()
            .count()
    };
    let record = || ok(&dir, &["journal", "sessions", "--handle", "0001=a1"]);
    assert_eq!(said(), json!(["waiting", false, null, 1, 1, 1]));
    record();
    assert_eq!(said(), json!(["working", true, "a1", 1, 2, 0]));
    // The same handle on a run that isn't idle journals nothing.
    let before = events();
    assert!(record().contains("on it already"));
    assert_eq!(events(), before);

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
    assert_eq!(said(), json!(["waiting", false, null, 1, 1, 1]));
    // A message resumed it: the same handle is journaled, once.
    let before = events();
    assert!(record().contains("journaled E"));
    assert_eq!(events(), before + 1);
    assert_eq!(said(), json!(["working", true, "a1", 1, 2, 0]));
    assert!(record().contains("on it already"));
    assert_eq!(events(), before + 1);
}

/// Ticket 0130: a paused run waits on the board, its start open and its
/// slot kept, whatever its session does meanwhile; resumed, it works again.
/// Both calls quote a read id and are safe to repeat.
#[test]
fn a_paused_run_waits_until_it_is_resumed() {
    let dir = folder("pane-paused");
    project(&dir, 2);
    apart(&dir, 2);
    course(&dir, &["0001", "0002"]);
    append(
        &dir,
        "t0001-a",
        &json!({"kind": "start", "item": "0001", "worktree": "elsewhere", "session": "local_a1"}),
    );
    let run = || {
        let (snapshot, _) = pane(&dir, &[]);
        let run = run_of(&snapshot, "0001");
        json!([run["state"], run["reason"], run["session"]])
    };
    let count = |kind: &str| {
        let kind = format!("\"kind\":\"{kind}\"");
        ok(&dir, &["journal"]).matches(&kind).count()
    };
    assert_eq!(run(), json!(["working", null, "local_a1"]));
    // It is gated, and a run never started can't be paused.
    let out = crew(&dir, &["journal", "pause", "0001"]);
    assert_eq!(out.status.code(), Some(3), "{}", text(&out.stderr));
    let out = acked(&dir, &["journal", "pause", "0002"]);
    assert!(
        text(&out.stderr).contains("no open start"),
        "{}",
        text(&out.stderr)
    );

    let pause = ["journal", "pause", "0001", "--why", "a fix goes first"];
    let first = acked(&dir, &pause);
    assert!(first.status.success(), "{}", text(&first.stderr));
    let again = acked(&dir, &pause);
    assert_eq!(text(&first.stdout), text(&again.stdout));
    assert_eq!(count("paused"), 1);
    let waits = json!(["waiting", "paused: a fix goes first", "local_a1"]);
    assert_eq!(run(), waits);
    assert_eq!(count("finish"), 0);
    // Its slot is kept, and it isn't offered.
    assert_eq!(ran(&plan_json(&dir, "1")), Vec::<String>::new());

    for _ in 0..2 {
        let out = acked(&dir, &["journal", "resume", "0001"]);
        assert!(out.status.success(), "{}", text(&out.stderr));
        assert_eq!(run(), json!(["working", null, "local_a1"]));
    }
    assert_eq!(count("resumed"), 1);
}

/// Ticket 0186: `journal start` takes the handle a run has again too, a
/// conductor's `--session` and a session's own `--own`, once it is idle,
/// and only then.
#[test]
fn a_start_takes_the_same_handle_again_only_on_an_idle_run() {
    let dir = folder("start-same-handle");
    project(&dir, 2);
    let count = |kind: &str| {
        fs::read_to_string(journal(&dir))
            .unwrap_or_default()
            .matches(&format!("\"kind\":\"{kind}\""))
            .count()
    };
    for (item, branch, flag, kind, made) in [
        ("0001", "t0001-a", "--session", "session", 0),
        ("0002", "t0002-b", "--own", "own-session", 1),
    ] {
        let tree = worktree(&dir, branch);
        let start = || ok(&tree, &["journal", "start", item, flag, "a1"]);
        start();
        start();
        assert_eq!(count(kind), made, "{flag}");
        ok(&tree, &["journal", "finish", item, "ended-unfinished"]);
        start();
        assert_eq!(count(kind), made + 1, "{flag}");
        start();
        assert_eq!(count(kind), made + 1, "{flag}");
        let _ = fs::remove_dir_all(&tree);
    }
}

#[test]
fn the_pane_counts_the_groups_the_conductor_names_and_moves() {
    let dir = folder("pane-groups");
    board(&dir);
    // A third group, and 0003 moved from lighting to shadows.
    let out = acked(
        &dir,
        &[
            "groups",
            "--group",
            "shadows=0004,0005,0003",
            "--group",
            "tests=0006,0007",
        ],
    );
    assert!(out.status.success(), "{out:?}");
    assert!(
        text(&out.stdout).contains("group        shadows (0004, 0005, 0003)\n"),
        "{out:?}"
    );
    let (snapshot, _) = pane(&dir, &[]);
    // Each by its place when first named (ticket 0281).
    let named = |name: Option<&str>| {
        let groups = ["lighting", "shadows", "tests"];
        name.and_then(|name| groups.iter().position(|n| *n == name))
    };
    let count = |name: Option<&str>, ready, running, waiting, landed, line: Option<&str>| {
        json!({"name": name, "ready": ready, "running": running, "waiting": waiting,
               "landed": landed, "line": line, "named": named(name)})
    };
    assert_eq!(
        snapshot["groups"],
        json!([
            count(Some("lighting"), 0, 2, 0, 0, Some("after your answer")),
            count(Some("shadows"), 0, 1, 2, 0, None),
            count(Some("tests"), 0, 0, 1, 1, None),
            count(None, 1, 0, 0, 0, None),
        ])
    );
    assert_eq!(run_of(&snapshot, "0003")["group"], "shadows");
    assert_eq!(run_of(&snapshot, "0003")["reason"], Value::Null);
    assert_eq!(run_of(&snapshot, "0008")["group"], Value::Null);

    // A later call changing one line leaves the other groups and lines.
    let out = acked(&dir, &["groups", "--line", "tests=after the checks pass"]);
    assert!(out.status.success(), "{out:?}");
    let (later, _) = pane(&dir, &[]);
    assert_eq!(later["groups"][0], snapshot["groups"][0]);
    assert_eq!(later["groups"][1], snapshot["groups"][1]);
    assert_eq!(later["groups"][2]["line"], "after the checks pass");
    assert_eq!(run_of(&later, "0004")["reason"], "after the sky is lit");
    // `status` gives them back, and the held item no line words.
    let status = ok(&dir, &["status", "--agents", "3"]);
    assert!(
        status.contains(
            "groups       lighting (0001, 0002): after your answer; shadows (0004, 0005, 0003); \
             tests (0006, 0007): after the checks pass\n"
        ),
        "{status}"
    );
    assert!(
        status.contains("line         0004: after the sky is lit\n"),
        "{status}"
    );
    // With the cap at 3 and three runs open, 0008 is held too.
    assert!(status.contains("unworded     0005 0008 0003: "), "{status}");

    // Without a fresh read id, refused.
    let out = crew(&dir, &["groups", "--line", "tests=soon"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let read = read_id(&ok(&dir, &["charter"]));
    ok(&dir, &["journal", "--compacted"]);
    let out = crew(&dir, &["groups", "--line", "tests=soon", "--ack", &read]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
}

#[test]
fn groups_refuses_a_name_or_a_line_that_names_an_id_a_branch_a_path_or_a_code() {
    let dir = folder("pane-refusals");
    board(&dir);
    let events = || fs::read_to_string(journal(&dir)).unwrap_or_default();
    let before = events();
    let refused = |args: &[&str], what: &str| {
        let mut all = vec!["groups"];
        all.extend(args);
        all.extend(["--ack", "R1"]);
        let out = crew(&dir, &all);
        assert_eq!(out.status.code(), Some(1), "{args:?}: {out:?}");
        assert!(text(&out.stderr).contains(what), "{args:?}: {out:?}");
    };
    refused(&["--group", "0004 work=0004"], "names the item id `0004`");
    refused(&["--group", "src/light.rs=0004"], "names the file path");
    refused(
        &["--line", "lighting=edit the .github folder"],
        "names the file path",
    );
    for code in [
        "blocked",
        "exclusive",
        "lift",
        "score",
        "cap",
        "question",
        "discovered",
        "cycle",
        "problem",
        "no-footprint",
        "human",
        "hands-off",
        "parked",
        "failed",
        "off-course",
    ] {
        refused(
            &["--line", &format!("lighting=held: `{code}`")],
            &format!("names the hold code `{code}`"),
        );
    }
    assert_eq!(events(), before, "a refused call wrote nothing");
    // A run's branch that no pattern names is known to the store: refused
    // once read.
    start(&dir, "0008", "light-work");
    let out = acked(&dir, &["groups", "--line", "lighting=on light-work"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        text(&out.stderr).contains("names the branch `light-work`"),
        "{out:?}"
    );
    // A course's title and its groups' names are held to it too.
    let out = crew(
        &dir,
        &["course", "0001", "--title", "after 0045", "--ack", "R1"],
    );
    assert_eq!(out.status.code(), Some(1), "{out:?}");
}

#[test]
fn two_pane_calls_on_one_store_are_the_same_bytes_and_since_says_unchanged() {
    let dir = folder("pane-digest");
    board(&dir);
    let (a, first) = pane(&dir, &[]);
    let (_, second) = pane(&dir, &[]);
    assert_eq!(first, second);
    let digest = a["digest"].as_str().unwrap_or_default();
    // A client recomputes it: the answer without `schema` and `digest`.
    let mut rest = a.clone();
    if let Value::Object(map) = &mut rest {
        map.remove("schema");
        map.remove("digest");
    }
    let hash = Sha256::digest(serde_json::to_string(&rest).unwrap_or_default().as_bytes());
    let hex: String = hash.iter().fold(String::new(), |mut out, b| {
        let _ = write!(out, "{b:02x}");
        out
    });
    assert_eq!(digest, format!("sha256:{hex}"));
    let (same, _) = pane(&dir, &["--since", digest]);
    assert_eq!(same, json!({ "unchanged": digest }));
    ok(&dir, &["journal", "--compacted"]);
    let (changed, _) = pane(&dir, &["--since", digest]);
    assert_eq!(changed["plan_age"], 3, "{changed}");
    assert_ne!(changed["digest"], a["digest"]);

    // `--pane` alone is the conductor's prose (ticket 0122): no JSON.
    let prose = crew(&dir, &["status", "--pane"]);
    assert!(prose.status.success(), "{prose:?}");
    let said = String::from_utf8_lossy(&prose.stdout);
    assert!(
        said.lines()
            .all(|l| serde_json::from_str::<Value>(l).is_err()),
        "{said}"
    );
    assert!(
        said.contains("Runs:") || said.contains("No runs."),
        "{said}"
    );
    // `--since` and `--whole` are the JSON's.
    assert_eq!(
        crew(&dir, &["status", "--pane", "--since", "d"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(
        crew(&dir, &["status", "--pane", "--whole"]).status.code(),
        Some(2)
    );
    // Without a shuyi-crew.ron, nothing on stdout, exit 0.
    let bare = folder("pane-bare");
    git(&bare, &["init", "--quiet"]);
    let out = crew(&bare, &["status", "--pane", "--json"]);
    assert!(out.status.success(), "{out:?}");
    assert!(out.stdout.is_empty(), "{out:?}");
}

/// The landed window of the last plan `dir`'s store holds.
fn window(dir: &Path) -> u64 {
    let path = dir
        .join(".git")
        .join("shuyi-crew")
        .join("pane")
        .join("plan.json");
    let plan: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap_or_default())
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    plan["window"].as_u64().unwrap_or_else(|| panic!("{plan}"))
}

#[test]
fn a_plan_from_idle_starts_a_new_landed_window_and_one_beside_a_run_keeps_it() {
    let dir = folder("pane-window");
    project(&dir, 3);
    let ready = |ids: &[&str]| {
        let listed = if ids.is_empty() {
            "No ticket is ready.\n".to_owned()
        } else {
            ids.join("\n") + "\n"
        };
        write(&dir, "items.txt", &listed);
    };
    ready(&["0001"]);
    ok(&dir, &["plan", "--agents", "1"]);
    assert_eq!(window(&dir), 0);
    let first = start(&dir, "0001", "t0001-a");
    append(
        &dir,
        "main",
        &json!({"kind": "finish", "item": "0001", "outcome": "landed", "start": first}),
    );
    // The stretch ends: nothing ready, and 0001 still counts as landed.
    ready(&[]);
    ok(&dir, &["plan", "--agents", "1"]);
    assert_eq!(window(&dir), 0);
    // The pane shows a course's items only (ticket 0110): with none in
    // force, not the stretch's landing.
    let (snapshot, _) = pane(&dir, &[]);
    assert_eq!(snapshot["runs"], json!([]), "{snapshot}");
    // A plan from idle that queues work starts a new stretch.
    ready(&["0002"]);
    ok(&dir, &["plan", "--agents", "1"]);
    // Past the landing and what tells its waiters of it (ticket 3752).
    assert_eq!(window(&dir), 3);
    // One written while a run is open keeps it, after a plan that queued
    // nothing too.
    start(&dir, "0002", "t0002-a");
    ready(&[]);
    ok(&dir, &["plan", "--agents", "1"]);
    ready(&["0003"]);
    ok(&dir, &["plan", "--agents", "2"]);
    assert_eq!(window(&dir), 3);
}

/// `status.v1.json`'s hold codes: the `held` row's `code` enum.
fn schema_codes() -> Vec<String> {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("schemas/status.v1.json");
    let schema: Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}")))
            .unwrap_or_else(|e| panic!("{e}"));
    schema["$defs"]["held"]["properties"]["code"]["enum"]
        .as_array()
        .unwrap_or_else(|| panic!("no code enum in {}", path.display()))
        .iter()
        .map(|c| c.as_str().unwrap_or_else(|| panic!("{c}")).to_owned())
        .collect()
}

/// Ticket 0077: status v1's held rows take every code the planner writes,
/// and no other. `CODES` holds every code (a compile-time match keeps it
/// whole), so a code added to the planner fails here until the schema
/// takes it.
#[test]
fn the_status_schema_takes_every_hold_code_the_planner_writes() {
    let mut planner: Vec<String> = shuyi_crew_plan::plain::CODES
        .iter()
        .map(|c| shuyi_crew_plan::code_word(*c).to_owned())
        .collect();
    let mut schema = schema_codes();
    planner.sort();
    schema.sort();
    assert_eq!(schema, planner, "status.v1.json's `held.code` enum");
}

/// A course whose items are each held with a code that needs no run of
/// its own: 0001 needs the user's decision, 0002 is parked, 0003's
/// footprint isn't footprint v1, 0005 failed past a bound of 0 fix
/// attempts, and 0004 is ready but off the course.
fn holds(dir: &Path) {
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: {:?},\n        \
         items_none: Some(\"No ticket is ready.\"),\n        footprint: {:?},\n        \
         conflicts: {:?},\n        graph: Some({:?}),\n        checks: [],\n        \
         charter: Some({:?}),\n    ),\n    \
         session: Some((cores: 1, memory_mib: 1, disk_mib: 1)),\n    \
         retry: (bound: 0),\n)\n",
        print_file("items.txt"),
        print_file("fp/{id}.json"),
        ignoring(&print_file("conflicts.json"), "{ids}"),
        print_file("graph.json"),
        print_file("charter.md"),
    );
    write(dir, "shuyi-crew.ron", &ron);
    let graph = json!({"items": [
        {"id": "0001", "title": "Pick the look", "human": "decision"},
        {"id": "0002", "title": "An idea", "parked": true},
        {"id": "0003", "title": "No footprint"},
        {"id": "0004", "title": "Off the course"},
        {"id": "0005", "title": "Keeps failing"},
    ]});
    write(dir, "graph.json", &graph.to_string());
    let ready = ["0001", "0002", "0003", "0004", "0005"];
    write(dir, "items.txt", &(ready.join("\n") + "\n"));
    for id in ready {
        let fp = json!({
            "paths": [{"path": format!("src/{id}.rs"), "planned": false, "reasons": []}],
            "resources": [],
        });
        write(dir, &format!("fp/{id}.json"), &fp.to_string());
    }
    write(dir, "fp/0003.json", "not a footprint\n");
    write(dir, "conflicts.json", &json!({"pairs": []}).to_string());
    write(dir, "charter.md", &rules(3));
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);

    let out = acked(dir, &["course", "0001,0002,0003,0005"]);
    assert!(out.status.success(), "{out:?}");
    append(
        dir,
        "t0005-a",
        &json!({"kind": "land-step", "item": "0005", "step": "checks", "ok": false,
                "code": 1, "log": null, "commit": null, "paths": []}),
    );
}

/// Each held row's code, by item.
fn held_codes(answer: &Value) -> Vec<(String, String)> {
    let mut rows: Vec<(String, String)> = ["next_wave", "blocked"]
        .iter()
        .flat_map(|key| {
            let rows = if *key == "next_wave" {
                &answer[key]["held"]
            } else {
                &answer[key]
            };
            rows.as_array().cloned().unwrap_or_default()
        })
        .map(|row| {
            (
                row["item"].as_str().unwrap_or_default().to_owned(),
                row["code"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect();
    rows.sort();
    rows.dedup();
    rows
}

/// Ticket 0077: `status --json` validates against its schema whatever
/// holds an item, attended and hands-off.
#[test]
fn status_json_validates_with_every_hold_the_program_writes() {
    let dir = folder("every-hold");
    holds(&dir);
    let (answer, _) = status_json(&dir, &[]);
    let codes = held_codes(&answer);
    // Attended, the decision isn't held: its worker asks (ticket 0089).
    assert!(
        codes.iter().all(|(item, _)| item != "0001"),
        "0001 is held: {codes:?} in {answer}"
    );
    for (item, code) in [
        ("0002", "parked"),
        ("0003", "no-footprint"),
        ("0004", "off-course"),
        ("0005", "failed"),
    ] {
        assert!(
            codes.contains(&(item.to_owned(), code.to_owned())),
            "{item} isn't held `{code}`: {codes:?} in {answer}"
        );
    }

    let out = acked(&dir, &["mode", "hands-off"]);
    assert!(out.status.success(), "{out:?}");
    let (answer, _) = status_json(&dir, &[]);
    let codes = held_codes(&answer);
    assert!(
        codes.contains(&("0001".to_owned(), "hands-off".to_owned())),
        "0001 isn't held `hands-off`: {codes:?} in {answer}"
    );
}

/// Ticket 0193: both snapshots carry the limit the course keeps, untold,
/// and a count given to `status` is for that call. A limit of 1 binds on
/// any machine.
#[test]
fn both_snapshots_show_the_limit_the_course_keeps() {
    let dir = folder("kept-limit");
    project(&dir, 2);
    course(&dir, &["0001", "0002"]);
    let cap = |args: &[&str]| -> Value {
        let out = ok(&dir, args);
        let value: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
        value["cap"].clone()
    };
    let both = [
        &["status", "--json"][..],
        &["status", "--pane", "--json"][..],
    ];
    // A course journaled with no limit, as an older version wrote it.
    for args in both {
        assert_eq!(cap(args)["agents"], Value::Null);
        assert_eq!(cap(args)["bound"], "machine");
    }
    append(
        &dir,
        "main",
        &json!({"kind": "course-added", "items": [], "agents": 1}),
    );
    for args in both {
        let kept = cap(args);
        assert_eq!((&kept["agents"], &kept["cap"]), (&json!(1), &json!(1)));
        assert_eq!(kept["bound"], "agents", "{kept}");
        assert_eq!(cap(&[args, &["--agents", "5"]].concat())["agents"], 5);
        assert_eq!(cap(args), kept);
    }
}
