//! The conductor's context stays small (ticket 0122), on fixture
//! projects: git repositories in temporary folders whose commands print
//! files the test writes. What a command prints into the conductor's wake
//! turn is prose, bounded, with the whole in a file it names; a worker's
//! own progress wakes nobody; and a failure that must reach the conductor
//! reaches it condensed.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::Duration;

use serde_json::{Value, json};

/// A watcher the test started, stopped if the test fails before it ends.
struct Watcher(Option<Child>);

impl Watcher {
    fn take(&mut self) -> Child {
        self.0
            .take()
            .unwrap_or_else(|| panic!("the watcher was taken"))
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        if let Some(child) = self.0.as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

/// `watch --until-event --every 1 --prose --after <rest>`, started in `dir`.
fn watch(dir: &Path, rest: &[&str]) -> Watcher {
    let mut args = vec![
        "watch",
        "--until-event",
        "--every",
        "1",
        "--prose",
        "--after",
    ];
    args.extend(rest);
    Watcher(Some(
        Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
            .args(args)
            .current_dir(dir)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("{e}")),
    ))
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// `shuyi-crew args` in `dir`, with `env` set.
fn crew_env(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
    command.args(args).current_dir(dir);
    for (k, v) in env {
        command.env(k, v);
    }
    command
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn ok_env(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> String {
    let out = crew_env(dir, args, env);
    assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn ok(dir: &Path, args: &[&str]) -> String {
    ok_env(dir, args, &[])
}

/// `args` with a fresh read id (ticket 3705), with `env` set.
fn acked_env(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> String {
    let charter = ok(dir, &["charter"]);
    let read = charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no read id in:\n{charter}"))
        .to_owned();
    let mut all: Vec<&str> = args.to_vec();
    all.extend(["--ack", &read]);
    ok_env(dir, &all, env)
}

fn print_file(path: &str) -> String {
    if cfg!(windows) {
        format!("type {}", path.replace('/', "\\"))
    } else {
        format!("cat {path}")
    }
}

fn ignoring(command: &str, placeholder: &str) -> String {
    if cfg!(windows) {
        format!("{command} & rem {placeholder}")
    } else {
        format!("{command} # {placeholder}")
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("wake")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("fp")).unwrap_or_else(|e| panic!("{e}"));
    dir
}

fn write(dir: &Path, file: &str, text: &str) {
    fs::write(dir.join(file), text).unwrap_or_else(|e| panic!("{e}"));
}

fn ron() -> String {
    format!(
        "(\n    version: 1,\n    commands: (\n        items: {:?},\n        \
         items_none: Some(\"No ticket is ready.\"),\n        footprint: {:?},\n        \
         conflicts: {:?},\n        graph: Some({:?}),\n        checks: [],\n    ),\n    \
         session: Some((cores: 1, memory_mib: 1, disk_mib: 1)),\n)\n",
        print_file("items.txt"),
        print_file("fp/{id}.json"),
        ignoring(&print_file("conflicts.json"), "{ids}"),
        print_file("graph.json"),
    )
}

/// `ready` are the ready items now, each with a footprint of its own.
fn ready_now(dir: &Path, ready: &[&str]) {
    let listing = if ready.is_empty() {
        "No ticket is ready.\n".to_owned()
    } else {
        ready.join("\n") + "\n"
    };
    write(dir, "items.txt", &listing);
    for id in ready {
        let fp = json!({
            "paths": [{"path": format!("src/{id}.rs"), "planned": false, "reasons": []}],
            "resources": [],
        });
        write(dir, &format!("fp/{id}.json"), &fp.to_string());
    }
}

/// A project of `n` items a worker can be launched on, every one ready.
fn project(dir: &Path, n: u32) -> Vec<String> {
    let ids: Vec<String> = (1..=n).map(|i| format!("{i:04}")).collect();
    let items: Vec<Value> = ids
        .iter()
        .map(|id| {
            json!({"id": id, "title": format!("item {id}"), "branch": format!("t{id}-x"),
                   "model": "opus-5.5 / gpt-6.1-sol", "effort": "high"})
        })
        .collect();
    write(dir, "shuyi-crew.ron", &ron());
    write(dir, "graph.json", &json!({ "items": items }).to_string());
    write(dir, "conflicts.json", &json!({"pairs": []}).to_string());
    let refs: Vec<&str> = ids.iter().map(String::as_str).collect();
    ready_now(dir, &refs);
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
    ids
}

fn events(dir: &Path) -> Vec<Value> {
    ok(dir, &["journal"])
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect()
}

fn last_event(dir: &Path) -> String {
    events(dir)
        .last()
        .and_then(|e| e["id"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// What the conductor's prose never holds (ticket 0122): a line that
/// parses as JSON, a journal record's line (`E<n>` first), a diff hunk or
/// a command's help text. Each one found.
fn leaks(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in text.lines() {
        let t = line.trim();
        if (t.starts_with('{') || t.starts_with('[')) && serde_json::from_str::<Value>(t).is_ok() {
            found.push(format!("JSON: {t}"));
        }
        let first = t.split_whitespace().next().unwrap_or_default();
        if first.len() > 1
            && first.starts_with('E')
            && first[1..].chars().all(|c| c.is_ascii_digit())
        {
            found.push(format!("a journal line: {t}"));
        }
        if t.starts_with("@@ ") || t.starts_with("diff --git") {
            found.push(format!("a diff: {t}"));
        }
        if t.starts_with("usage:") || t.contains("shuyi-crew: run many agent sessions") {
            found.push(format!("help text: {t}"));
        }
    }
    found
}

/// The rows file the step's prose names on its first line.
fn rows_of(prose: &str) -> Value {
    let path = prose
        .lines()
        .find_map(|l| l.strip_prefix("The step's whole answer is in `"))
        .and_then(|l| l.strip_suffix("`."))
        .unwrap_or_else(|| panic!("no rows file in:\n{prose}"));
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

const SMALL: (&str, &str) = ("SHUYI_CREW_PROSE_BYTES", "600");

/// Past its bound, `course --prose`'s answer and its step print counts and
/// where the whole is, and `journal sessions` the counts: never a line
/// each (ticket 0122). Under it, the step's prose names its rows file and
/// gives each launch on a line.
#[test]
fn past_the_bound_course_step_and_sessions_print_counts_and_where_the_whole_is() {
    let dir = folder("bound");
    project(&dir, 6);
    let said = acked_env(
        &dir,
        &[
            "course",
            "0001-0006",
            "--harness",
            "claude-code",
            "--agents",
            "6",
            "--prose",
        ],
        &[SMALL],
    );
    assert!(leaks(&said).is_empty(), "{:?}\n{said}", leaks(&said));
    assert!(
        said.contains("lines more, too many to print here"),
        "{said}"
    );
    // The machine's cap decides how many start: count them in the rows.
    let file = said
        .split("its rows are in `")
        .nth(1)
        .and_then(|r| r.split('`').next())
        .unwrap_or_else(|| panic!("no file in:\n{said}"));
    let rows: Value = serde_json::from_str(&fs::read_to_string(file).unwrap_or_default())
        .unwrap_or_else(|e| panic!("{file}: {e}"));
    let launched: Vec<String> = rows["launches"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["item"].as_str().map(str::to_owned))
        .collect();
    assert!(!launched.is_empty(), "{rows}");
    let n = launched.len();
    assert!(
        said.contains(&format!("The step has more than fits here (launches {n})")),
        "{said}"
    );

    let handles: Vec<String> = launched.iter().map(|id| format!("{id}=h{id}")).collect();
    let mut args = vec!["journal", "sessions"];
    for h in &handles {
        args.extend(["--handle", h.as_str()]);
    }
    // Under the bound, a line a handle; a bound one byte short of those
    // lines prints the counts (the machine's cap decides how many: from
    // three, the counts are the shorter).
    let lines = ok(&dir, &args);
    assert_eq!(lines.lines().count(), n, "{lines}");
    let counts = format!(
        "{n} handles and 0 sessions' usage journaled, too many to print here; each is in \
         `shuyi-crew journal`"
    );
    if lines.len() > counts.len() + 1 {
        let short = (lines.len() - 1).to_string();
        let sessions = ok_env(&dir, &args, &[("SHUYI_CREW_PROSE_BYTES", short.as_str())]);
        assert_eq!(sessions.trim(), counts);
    }

    // Under the bound: the step's prose, its rows by path, a line a launch.
    let step = ok(&dir, &["step", "--harness", "claude-code", "--prose"]);
    assert!(leaks(&step).is_empty(), "{step}");
    assert_eq!(rows_of(&step)["schema"], "shuyi-crew/step/v1");
}

/// Past its bound, `status --pane` prints the counts, and `status --pane
/// --json` its counts and the file the whole snapshot is in; `--whole`
/// prints it all, for the mod (ticket 0122).
#[test]
fn past_the_bound_the_pane_prints_counts_and_where_the_whole_is() {
    let dir = folder("pane");
    project(&dir, 6);
    acked_env(
        &dir,
        &[
            "course",
            "0001-0006",
            "--harness",
            "claude-code",
            "--agents",
            "6",
            "--prose",
        ],
        &[],
    );
    let prose = ok(&dir, &["status", "--pane"]);
    assert!(leaks(&prose).is_empty(), "{prose}");
    assert!(prose.contains("Runs: "), "{prose}");
    // A course with no title is still a course.
    assert!(
        prose.contains("A course is in force, with no title."),
        "{prose}"
    );
    let small = ok_env(
        &dir,
        &["status", "--pane"],
        &[("SHUYI_CREW_PROSE_BYTES", "30")],
    );
    // Not even the counts fit: no path cut short, the command to run.
    assert_eq!(
        small.trim(),
        "Too much to print here: the same command without `--prose` has its whole answer, read \
         off the thread."
    );

    let bounded = ok_env(
        &dir,
        &["status", "--pane", "--json"],
        &[("SHUYI_CREW_PANE_JSON_BYTES", "100")],
    );
    let v: Value =
        serde_json::from_str(bounded.trim()).unwrap_or_else(|e| panic!("{e}: {bounded}"));
    assert_eq!(v["bounded"]["runs"], 6, "{v}");
    // The bounded answer is one of the pane schema's answers.
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("schemas/status-pane.v1.json");
    let schema: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap_or_default())
        .unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    let errors: Vec<String> = validator.iter_errors(&v).map(|e| e.to_string()).collect();
    assert!(errors.is_empty(), "{errors:?} in {v}");
    assert!(v.get("runs").is_none(), "{v}");
    let whole = v["whole"].as_str().unwrap_or_default();
    let kept: Value = serde_json::from_str(&fs::read_to_string(whole).unwrap_or_default())
        .unwrap_or_else(|e| panic!("{whole}: {e}"));
    assert_eq!(kept["runs"].as_array().map(Vec::len), Some(6));
    let all = ok_env(
        &dir,
        &["status", "--pane", "--json", "--whole"],
        &[("SHUYI_CREW_PANE_JSON_BYTES", "100")],
    );
    let all: Value = serde_json::from_str(all.trim()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(all["runs"].as_array().map(Vec::len), Some(6));
}

/// A recorded wake turn (ticket 0122): one landed item, one launch, one
/// worker's hand-back and one CI event. Every tool result the conduct
/// skill calls for in that turn (the watcher's output, the worker's
/// hand-back, the handles' call) totals at most 2 KB, and none holds
/// JSON, a journal line, a diff or help text. The launch is sent from the
/// rows file the prose names, never from the turn's output.
#[test]
fn a_recorded_wake_turn_is_prose_under_two_kilobytes() {
    let dir = folder("turn");
    project(&dir, 2);
    let first = acked_env(
        &dir,
        &[
            "course",
            "0001,0002",
            "--harness",
            "claude-code",
            "--agents",
            "1",
            "--prose",
        ],
        &[],
    );
    assert!(first.contains("launch 0001 with model"), "{first}");
    ok(&dir, &["journal", "sessions", "--handle", "0001=h1"]);
    ready_now(&dir, &["0002"]);
    let last = last_event(&dir);
    let mut watcher = watch(&dir, &[&last, "--harness", "claude-code", "--agents", "1"]);
    // The CI event: its worker's checks fail, and it fixes them (its own).
    ok(
        &dir,
        &[
            "problem",
            "0001",
            "--kind",
            "tool",
            "--what",
            "CI's checks failed once",
        ],
    );
    ok(
        &dir,
        &["journal", "finish", "0001", "landed", "--branch", "t0001-x"],
    );
    let out = watcher
        .take()
        .wait_with_output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(out.status.success(), "{out:?}");
    let woke = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
    let report = dir.join("work-report.json").display().to_string();
    let handback = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/wake/worker-handback.txt"),
    )
    .unwrap_or_else(|e| panic!("{e}"))
    .replace("{report}", &report);
    let call = ok(
        &dir,
        &[
            "journal",
            "sessions",
            "--handle",
            "0002=h2",
            "--usage",
            "h1",
            "--tokens",
            "1000",
            "--tool-calls",
            "10",
            "--wall-ms",
            "5000",
        ],
    );
    let results = [woke.as_str(), handback.as_str(), call.as_str()];
    let total: usize = results.iter().map(|r| r.len()).sum();
    assert!(total <= 2048, "{total} bytes:\n{}", results.join("\n---\n"));
    for r in results {
        assert!(leaks(r).is_empty(), "{:?} in:\n{r}", leaks(r));
    }
    assert!(woke.contains("0001's session ended landed."), "{woke}");
    assert!(
        !woke.contains("CI's checks"),
        "the CI event woke nobody: {woke}"
    );
    // The launch: its row is read from the file the prose names.
    let rows = rows_of(&woke);
    let row = &rows["launches"][0];
    assert_eq!(row["item"], "0002", "{rows}");
    let prompt = row["prompt"].as_str().unwrap_or_default();
    assert!(!prompt.contains('\n'), "{prompt}");
    assert!(
        woke.contains(&format!(
            "launch 0002 with model `{}`, effort {}, prompt: {prompt}",
            row["model"].as_str().unwrap_or_default(),
            row["effort"].as_str().unwrap_or_default()
        )),
        "{woke}"
    );
}

/// A turn whose only events are a worker's own progress (waiting on its
/// background work, its question, its report, a problem that holds
/// nothing) and a peer's message: the watcher doesn't end on them, so no
/// wake turn starts (ticket 0122).
#[test]
fn a_workers_own_progress_starts_no_wake_turn() {
    let dir = folder("silent");
    project(&dir, 1);
    acked_env(
        &dir,
        &["course", "0001", "--harness", "claude-code", "--prose"],
        &[],
    );
    ok(&dir, &["journal", "sessions", "--handle", "0001=h1"]);
    let last = last_event(&dir);
    let mut watcher = watch(&dir, &[&last]);
    // The worker's own calls, in its worktree.
    let worktree = dir.join(".worktrees").join("0001");
    ok(&worktree, &["journal", "ask", "0001"]);
    ok(&worktree, &["journal", "answered", "0001"]);
    ok(
        &worktree,
        &[
            "problem",
            "0001",
            "--kind",
            "env",
            "--what",
            "waiting on its own checks",
        ],
    );
    std::thread::sleep(Duration::from_secs(4));
    let mut child = watcher.take();
    let running = child.try_wait().unwrap_or_else(|e| panic!("{e}")).is_none();
    let _ = child.kill();
    let out = child.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
    assert!(running, "the watcher ended on a worker's progress: {out:?}");
}

/// Ticket 0263: overlaps of two runs that only wait end no watcher, nor
/// continue a turn of the `Stop` hook; a step runs once for each event, not
/// at each pass; and the next end counts and says them, an earlier
/// watcher's too.
#[test]
fn what_holds_nothing_is_passed_over_and_said_at_the_next_end() {
    let dir = folder("passed-over");
    project(&dir, 3);
    // Each step asks which items are ready.
    let items = print_file("items.txt");
    let counted = format!("echo x >> steps.log && {items}");
    let text = ron().replace(&format!("{items:?}"), &format!("{counted:?}"));
    write(&dir, "shuyi-crew.ron", &text);
    git(&dir, &["commit", "--quiet", "-am", "count"]);
    let steps = || fs::read_to_string(dir.join("steps.log")).map_or(0, |t| t.lines().count());
    let course = [
        "course",
        "0001-0003",
        "--harness",
        "claude-code",
        "--agents",
        "2",
        "--prose",
    ];
    acked_env(&dir, &course, &[]);
    ready_now(&dir, &[]);
    for (item, handle) in [("0001", "0001=h1"), ("0002", "0002=h2")] {
        ok(&dir, &["journal", "sessions", "--handle", handle]);
        let finish = [
            "journal",
            "finish",
            item,
            "ended-unfinished",
            "--waits",
            "merge",
        ];
        ok(&dir.join(".worktrees").join(item), &finish);
    }
    let both_change = |file: &str| {
        for item in ["0001", "0002"] {
            write(&dir.join(".worktrees").join(item), file, item);
        }
    };
    let overlaps = || {
        events(&dir)
            .iter()
            .filter(|e| e["kind"] == "overlap")
            .count()
    };
    let until = |what: &str, done: &dyn Fn() -> bool| {
        for _ in 0..300 {
            if done() {
                return;
            }
            std::thread::sleep(Duration::from_millis(200));
        }
        panic!("never {what}");
    };
    let last = last_event(&dir);
    let before = steps();
    let after = [last.as_str(), "--harness", "claude-code"];
    let mut first = watch(&dir, &after).take();
    both_change("one.txt");
    until("an overlap", &|| overlaps() == 1);
    until("a step", &|| steps() > before);
    std::thread::sleep(Duration::from_secs(2));
    let ran = steps();
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(steps(), ran, "a pass with nothing new started a step");
    let ended = first.try_wait().unwrap_or_else(|e| panic!("{e}"));
    let _ = first.kill();
    let _ = first.wait();
    assert!(ended.is_none(), "it ended on an overlap nobody is told of");

    // Neither the look nor the hook has anything of it.
    let count = format!("Passed over since {last}: 1 overlap");
    let now = ok(&dir, &["watch", "--now", "--prose"]);
    assert_eq!(now, format!("Nothing to do. {count}.\n"));
    assert_eq!(stop_in(&dir, "codex", "", false), "");

    // The next launch ends a watcher started anew from the same event.
    ready_now(&dir, &["0003"]);
    both_change("two.txt");
    // Its own pass runs beside the step, and is stopped as it ends (ticket
    // 0291), so what it passes over is journaled before.
    ok(&dir, &["watch", "--once"]);
    let mut second = watch(&dir, &after);
    let out = second
        .take()
        .wait_with_output()
        .unwrap_or_else(|e| panic!("{e}"));
    let said = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
    assert!(said.contains("launch 0003 with model"), "{said}");
    assert!(
        said.contains(&format!("Passed over since {last}: 2 overlaps")),
        "{said}"
    );
    assert!(said.contains("An overlap: "), "{said}");
    assert!(leaks(&said).is_empty(), "{said}");
    // One that holds something does continue the turn.
    ok(&dir, &["journal", "sessions", "--handle", "0003=h3"]);
    ready_now(&dir, &[]);
    let problem = [
        "problem",
        "0003",
        "--kind",
        "env",
        "--what",
        "a",
        "--blocking",
    ];
    acked_env(&dir, &problem, &[]);
    let held = stop_in(&dir, "codex", "", false);
    assert!(held.contains("(problem) isn't handled yet"), "{held}");
}

/// A large JSON failure log of an item's worker that needs the user's
/// decision (ticket 0122): the condensed hand-back that reaches the
/// conductor (recorded) is a few prose lines naming the item and task,
/// the exact error message, the next action and whose it is, and the raw
/// log's file; no raw log line reaches it.
#[test]
fn a_large_failure_log_reaches_the_conductor_condensed() {
    let dir = folder("condensed");
    let error = "error[E0308]: mismatched types: the save format's version field is a u16 in \
                 one crate and a u32 in the other";
    let mut log = String::new();
    for n in 0..5000 {
        let line = if n == 3172 {
            json!({"level": "error", "step": "checks", "item": "0042", "message": error})
        } else {
            json!({"level": "info", "step": "checks", "item": "0042",
                   "message": format!("Compiling crate {n} of 5000")})
        };
        log.push_str(&line.to_string());
        log.push('\n');
    }
    let raw = dir.join("0042-checks.log");
    fs::write(&raw, &log).unwrap_or_else(|e| panic!("{e}"));
    let raw = raw.display().to_string();
    let handback = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/golden/wake/condensed-handback.txt"),
    )
    .unwrap_or_else(|e| panic!("{e}"))
    .replace("{log}", &raw);
    // A few prose lines.
    assert!(handback.lines().count() <= 5, "{handback}");
    assert!(leaks(&handback).is_empty(), "{handback}");
    // 1. Which item and which task.
    let first = handback.lines().next().unwrap_or_default();
    assert!(
        first.contains("0042") && first.contains("checks step"),
        "{first}"
    );
    // 2. The exact error message, quoted once, as the log has it.
    assert!(log.contains(error), "the fixture's error is in the log");
    assert_eq!(
        handback.matches(&format!("\"{error}\"")).count(),
        1,
        "{handback}"
    );
    // 3. The action and whose it is.
    assert!(
        handback.contains("The action is the user's: decide"),
        "{handback}"
    );
    // The raw file named, and no raw line of it.
    assert!(handback.contains(&raw), "{handback}");
    for line in log.lines() {
        assert!(!handback.contains(line), "a raw line reached it: {line}");
    }
    // The condensing brief asks for exactly that.
    let brief = fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../studio/skills/conduct/references/off-thread.md"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    for want in [
        "**Which item and which task failed**",
        "**The specific error**: its exact message, quoted once",
        "**The action needed and whose it is**",
        "Then the raw file's full path",
    ] {
        assert!(brief.contains(want), "off-thread.md doesn't ask for {want}");
    }
}

/// Ticket 0193: a watcher's `--agents` is kept as it starts, and its step
/// plans with the limit kept at its end, so one changed meanwhile stands.
/// Lowered to 1, so the limit binds on any machine.
#[test]
fn an_old_watcher_never_puts_back_a_limit_changed_since() {
    let dir = folder("limit");
    project(&dir, 4);
    acked_env(&dir, &["course", "0001-0004"], &[]);
    let last = last_event(&dir);
    let mut watcher = watch(&dir, &[&last, "--harness", "claude-code", "--agents", "3"]);
    let limits = || -> Vec<Value> {
        let events = events(&dir);
        let added = events.iter().filter(|e| e["kind"] == "course-added");
        // One with none keeps the harness (ticket 0134).
        let agents = added.map(|e| e["agents"].clone());
        agents.filter(|n| !n.is_null()).collect()
    };
    let end = std::time::Instant::now() + Duration::from_secs(60);
    while limits().is_empty() {
        assert!(std::time::Instant::now() < end, "the watcher kept no limit");
        std::thread::sleep(Duration::from_millis(100));
    }
    ok(
        &dir,
        &[
            "step",
            "--harness",
            "claude-code",
            "--agents",
            "1",
            "--prose",
        ],
    );
    ready_now(&dir, &["0002", "0003", "0004"]);
    ok(
        &dir,
        &["journal", "finish", "0001", "landed", "--branch", "t0001-x"],
    );
    let out = watcher
        .take()
        .wait_with_output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(out.status.success(), "{out:?}");
    let rows = rows_of(&String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"));
    let launched = rows["launches"].as_array().map_or(0, Vec::len);
    assert_eq!(launched, 1, "{rows}");
    assert_eq!(rows["launches"][0]["item"], "0002", "{rows}");
    assert_eq!(limits(), [json!(3), json!(1)]);
}

/// A worktree as the app makes one for a chat (ticket 0097): in a folder
/// of its own, on a branch it names, cut from the `base` it picks.
fn apps_worktree(dir: &Path, name: &str, base: &str) -> std::path::PathBuf {
    let path = dir.join(".claude/worktrees").join(name);
    let branch = format!("claude/{name}");
    git(
        dir,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            &branch,
            &path.to_string_lossy(),
            base,
        ],
    );
    path
}

/// A course of chats names no folder: the app makes each chat's worktree
/// and its branch's name, and the chat's `journal start` there takes both
/// (ticket 0097). Its branch is brought to `main`'s tip, its brief gets
/// the folder and the branch, and the claims, the landing and the end go
/// by that branch. Crew makes no worktree and removes none of the app's.
#[test]
fn a_chat_takes_the_worktree_the_app_made_for_it() {
    let dir = folder("chats-adopt");
    project(&dir, 2);
    let old = git(&dir, &["rev-parse", "HEAD"]).trim().to_owned();
    fs::write(dir.join("newer.txt"), "newer\n").unwrap_or_else(|e| panic!("{e}"));
    git(&dir, &["add", "newer.txt"]);
    git(&dir, &["commit", "--quiet", "-m", "newer"]);
    let main = git(&dir, &["rev-parse", "HEAD"]).trim().to_owned();
    // A conductor whose own branch has a commit `main` lacks: the app may
    // cut a chat's from it.
    git(&dir, &["branch", "conductor"]);
    let conductors = apps_worktree(&dir, "main-chat", "conductor");
    fs::write(conductors.join("mine.txt"), "mine\n").unwrap_or_else(|e| panic!("{e}"));
    git(&conductors, &["add", "mine.txt"]);
    git(&conductors, &["commit", "--quiet", "-m", "mine"]);

    let said = acked_env(
        &dir,
        &[
            "course",
            "0001-0002",
            "--harness",
            "claude-code",
            "--agents",
            "2",
            "--chats",
            "--prose",
        ],
        &[],
    );
    let rows = rows_of(&said);
    for row in rows["launches"]
        .as_array()
        .unwrap_or_else(|| panic!("{rows}"))
    {
        assert_eq!(row["chat"]["use_worktree"], true, "{row}");
        // A chat whose handle was lost is known by the start in its branch.
        let name = row["chat"]["branch_name"].as_str().unwrap_or_default();
        let start = row["start"].as_str().unwrap_or_default().to_lowercase();
        assert!(name.ends_with(&format!("-{start}")), "{row}");
        assert!(row["chat"].get("cwd").is_none(), "{row}");
        assert_eq!(row["worktree"], "", "{row}");
    }
    assert_eq!(rows["launches"].as_array().map_or(0, Vec::len), 2, "{rows}");
    for line in said.lines().filter(|l| l.starts_with("launch ")) {
        assert!(said.contains("use_worktree true and no cwd"), "{said}");
        assert!(line.contains("journal start 000"), "{line}");
        assert!(!line.contains("chats-adopt/.worktrees"), "{line}");
    }
    assert!(!dir.join(".worktrees").exists(), "Crew made a worktree");
    // Before a chat takes it, the start holds its slot and is offered
    // again, never swept as gone.
    let again = ok(&dir, &["watch", "--now", "--prose"]);
    assert!(again.contains("unlaunched 0001: in a chat"), "{again}");
    // The project's own checkout is no chat's folder.
    let out = crew_env(&dir, &["journal", "start", "0001"], &[]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");

    // The step's answer, a chat's launch in it, is as its schema says.
    let answer = ok(&dir, &["step", "--harness", "claude-code"]);
    let answer: Value = serde_json::from_str(&answer).unwrap_or_else(|e| panic!("{e}: {answer}"));
    assert!(answer["unlaunched"][0]["chat"].is_object(), "{answer}");
    fits("step.v1.json", &answer);

    // One cut behind `main`, one from the conductor's branch.
    let one = apps_worktree(&dir, "write-one-73fb42", &old);
    let two = apps_worktree(&dir, "write-two-b7c4ad", "claude/main-chat");
    let brief_of = |item: &str| {
        let row = rows["launches"].as_array().into_iter().flatten();
        let row = row.clone().find(|r| r["item"] == item);
        let brief = row.and_then(|r| r["brief"].as_str()).unwrap_or_default();
        std::path::PathBuf::from(brief)
    };
    unfilled_journals_nothing(&dir, &one, &brief_of("0001"));
    for (chat, item, name) in [
        (&one, "0001", "write-one-73fb42"),
        (&two, "0002", "write-two-b7c4ad"),
    ] {
        // A handle given with it is kept.
        ok(chat, &["journal", "start", item, "--session", "local_x"]);
        assert_eq!(
            events(&dir).last().map(|e| e["session"].clone()),
            Some(json!("local_x"))
        );
        assert_eq!(git(chat, &["rev-parse", "HEAD"]).trim(), main, "{item}");
        let count = events(&dir).len();
        ok(chat, &["journal", "start", item]);
        assert_eq!(events(&dir).len(), count, "taken once");
        let brief = fs::read_to_string(brief_of(item)).unwrap_or_else(|e| panic!("{e}"));
        assert!(
            brief.contains(&format!("your branch `claude/{name}`")),
            "{brief}"
        );
        assert!(!brief.contains("{{"), "{brief}");
    }
    for event in events(&dir).iter().filter(|e| e["kind"] == "adopted") {
        fits("journal-event.v1.json", event);
    }
    // A second chat launched for the same start, its handle lost, gets no
    // run of its own.
    let twin = apps_worktree(&dir, "write-one-again", &main);
    let count = events(&dir).len();
    let out = crew_env(&twin, &["journal", "start", "0001"], &[]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert_eq!(events(&dir).len(), count, "{out:?}");
    // A chat takes neither a folder at work nor a start taken.
    let out = crew_env(&two, &["journal", "start", "0001"], &[]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");

    switched_then_landed(&dir, &one, &brief_of("0001"));
}

/// The chat of `0001` in `one`, its brief in `file`: a branch switched to
/// is followed, then the item lands.
fn switched_then_landed(dir: &Path, one: &Path, file: &Path) {
    // A project's own start step may switch to a branch it names: told
    // again, Crew follows.
    // The first one's name is in the folder's path too, which stays.
    for branch in ["worktrees", "t0001-own"] {
        git(one, &["switch", "--quiet", "-c", branch]);
        ok(one, &["journal", "start", "0001"]);
    }
    let brief = fs::read_to_string(file).unwrap_or_else(|e| panic!("{e}"));
    assert!(brief.contains("your branch `t0001-own`"), "{brief}");
    assert!(brief.contains("t0001-own.json"), "{brief}");
    let path = "/.claude/worktrees/write-one-73fb42";
    assert!(brief.contains(path), "{brief}");
    assert!(!brief.contains("claude/write-one-73fb42"), "{brief}");
    ok(
        dir,
        &[
            "journal",
            "sessions",
            "--handle",
            "0001=local_a",
            "--handle",
            "0002=local_b",
        ],
    );
    ok(one, &["journal", "ask", "0001"]);
    ok(one, &["journal", "answered", "0001"]);
    ok(
        one,
        &[
            "journal",
            "finish",
            "0001",
            "landed",
            "--branch",
            "t0001-own",
        ],
    );
    let woke = ok(dir, &["watch", "--now", "--prose"]);
    assert!(woke.contains("0001's session ended landed."), "{woke}");
    assert!(!woke.contains("kept"), "{woke}");
    left_to_the_app(dir, one);
}

/// The chat of `0001` in `one` starts while its brief, `file`, is away.
fn unfilled_journals_nothing(dir: &Path, one: &Path, file: &Path) {
    // A brief that can't be filled in journals nothing, so the same call
    // makes it good later.
    let aside = dir.join("aside.md");
    fs::rename(file, &aside).unwrap_or_else(|e| panic!("{e}"));
    let count = events(dir).len();
    let out = crew_env(one, &["journal", "start", "0001"], &[]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(events(dir).len(), count, "{out:?}");
    fs::rename(&aside, file).unwrap_or_else(|e| panic!("{e}"));
}

/// Fails unless `value` is as the schema `file` says.
fn fits(file: &str, value: &Value) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("schemas")
        .join(file);
    let schema = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    let schema: Value = serde_json::from_str(&schema).unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    assert!(validator.is_valid(value), "{file}: {value}");
}

/// The landed item's folder is the app's to remove: Crew keeps its hands
/// off it, and `status` doesn't list it as one git wouldn't remove.
fn left_to_the_app(dir: &Path, folder: &Path) {
    assert!(folder.is_dir(), "the app's folder is the app's to remove");
    let status = ok(dir, &["status"]);
    assert!(!status.contains("kept 0001"), "{status}");
}

/// Words that would send a conductor of chats to wait with a background
/// command, or to a sub-agent whose end is one (ticket 0097).
const WAITS_BEHIND: [&str; 4] = ["background", "--until-event", "watcher", "sub-agent"];

/// A course whose workers are chats of their own goes on wave by wave with
/// one call a turn and no watcher (ticket 0097): `watch --now` says what
/// came since the last call and starts what a freed slot fits, says so
/// when there is nothing new, offers again a launch the app refused, and
/// never sends the conductor to wait in the background. A watcher is
/// refused while a chat is at work.
#[test]
fn a_course_of_chats_goes_wave_by_wave_with_one_call_a_turn() {
    let dir = folder("chats");
    project(&dir, 3);
    let first = acked_env(
        &dir,
        &[
            "course",
            "0001-0003",
            "--harness",
            "claude-code",
            "--agents",
            "2",
            "--prose",
        ],
        &[],
    );
    assert!(first.contains("launch 0001 with model"), "{first}");
    assert!(first.contains("launch 0002 with model"), "{first}");
    ok(
        &dir,
        &[
            "journal",
            "sessions",
            "--handle",
            "0001=local_a",
            "--handle",
            "0002=local_b",
        ],
    );
    let now = || ok(&dir, &["watch", "--now", "--prose"]);
    // A worker's turn ended with nothing for the conductor: one line, and
    // nothing journaled.
    let before = events(&dir).len();
    let nothing = now();
    assert!(nothing.starts_with("Nothing new since E"), "{nothing}");
    assert_eq!(nothing.lines().count(), 1, "{nothing}");
    assert_eq!(events(&dir).len(), before);
    // No watcher beside them.
    let out = crew_env(
        &dir,
        &["watch", "--until-event", "--after", &last_event(&dir)],
        &[],
    );
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let refused = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        refused.contains("`shuyi-crew watch --now --prose`"),
        "{refused}"
    );
    // One landed: its slot's next item, in the same call.
    ready_now(&dir, &["0003"]);
    ok(
        &dir,
        &["journal", "finish", "0001", "landed", "--branch", "t0001-x"],
    );
    // A step that fails leaves it all to the next call.
    let aside = dir.join("aside.txt");
    fs::rename(dir.join("items.txt"), &aside).unwrap_or_else(|e| panic!("{e}"));
    let failed = now();
    assert!(failed.contains("The step failed"), "{failed}");
    assert!(!failed.contains("Handled through"), "{failed}");
    fs::rename(&aside, dir.join("items.txt")).unwrap_or_else(|e| panic!("{e}"));
    let woke = now();
    assert!(woke.contains("0001's session ended landed."), "{woke}");
    assert!(woke.contains("launch 0003 with model"), "{woke}");
    // The app refused that launch: the next call offers it again, once
    // more and not as a new one.
    let again = now();
    assert!(again.contains("unlaunched 0003"), "{again}");
    assert!(!again.contains("ended landed"), "said twice: {again}");
    ok(&dir, &["journal", "sessions", "--handle", "0003=local_c"]);
    let quiet = now();
    assert_eq!(quiet.lines().count(), 1, "{quiet}");
    for said in [&first, &nothing, &woke, &again, &quiet] {
        assert!(leaks(said).is_empty(), "{:?} in:\n{said}", leaks(said));
        for word in WAITS_BEHIND {
            assert!(!said.contains(word), "`{word}` in:\n{said}");
        }
    }
    // What it printed can be seen again, from where it says.
    let from = woke
        .split("--now --after ")
        .nth(1)
        .and_then(|r| r.split_whitespace().next())
        .unwrap_or_else(|| panic!("no way back in:\n{woke}"));
    let seen = ok(&dir, &["watch", "--now", "--after", from, "--prose"]);
    assert!(seen.contains("0001's session ended landed."), "{seen}");
}

/// A course past the prose's bound still names no sub-agent and no
/// background to a conductor of chats (ticket 0097).
#[test]
fn past_the_bound_a_course_of_chats_is_sent_to_no_sub_agent() {
    let dir = folder("chats-bound");
    project(&dir, 6);
    let args = [
        "course",
        "0001-0006",
        "--harness",
        "claude-code",
        "--agents",
        "6",
        "--prose",
    ];
    let said = acked_env(&dir, &args, &[SMALL])
        + &ok_env(&dir, &["watch", "--now", "--prose"], &[SMALL])
        + &ok_env(
            &dir,
            &["watch", "--now", "--prose"],
            &[("SHUYI_CREW_PROSE_BYTES", "150")],
        );
    for word in WAITS_BEHIND {
        assert!(!said.contains(word), "`{word}` in:\n{said}");
    }
}

/// What the `Stop` hook of a chat in `dir` answers a turn that ended on
/// `said`.
fn stop(dir: &Path, said: &str, active: bool) -> String {
    stop_in(dir, "claude-code", said, active)
}

/// [`stop`] in `harness`.
fn stop_in(dir: &Path, harness: &str, said: &str, active: bool) -> String {
    let input = json!({
        "session_id": "worker",
        "hook_event_name": "Stop",
        "cwd": dir.to_string_lossy(),
        "stop_hook_active": active,
        "last_assistant_message": said,
    });
    let mut child = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["hook", harness, "Stop"])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    let mut stdin = child.stdin.take().unwrap_or_else(|| panic!("no stdin"));
    std::io::Write::write_all(&mut stdin, input.to_string().as_bytes())
        .unwrap_or_else(|e| panic!("{e}"));
    drop(stdin);
    let out = child.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
    assert!(out.status.success(), "{out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A worker in a chat of its own that waits on the user's answer ends every
/// turn on the waiting line alone (ticket 0097): the app quotes a chat's
/// last message in the conductor's, and a peer's message had one end on a
/// summary of its question. The hook holds the turn once; it holds none of
/// a worker that asked nothing, was answered, or is no chat.
#[test]
fn a_chat_waiting_on_its_question_ends_every_turn_on_the_waiting_line() {
    use shuyi_crew::conduct::{QUESTION_CARD, WAITING_LINE};
    let dir = folder("waiting-line");
    project(&dir, 2);
    acked_env(
        &dir,
        &[
            "course",
            "0001-0002",
            "--harness",
            "claude-code",
            "--agents",
            "2",
            "--prose",
        ],
        &[],
    );
    ok(
        &dir,
        &[
            "journal",
            "sessions",
            "--handle",
            "0001=local_a",
            "--handle",
            "0002=worker-2",
        ],
    );
    let (chat, other) = (dir.join(".worktrees/0001"), dir.join(".worktrees/0002"));
    let summary = "Noted. I still need to know: red or blue?";
    assert_eq!(stop(&chat, summary, false), "", "it asked nothing yet");
    ok(&other, &["journal", "ask", "0002"]);
    ok(&chat, &["journal", "ask", "0001"]);
    let held = stop(&chat, summary, false);
    let v: Value = serde_json::from_str(&held).unwrap_or_else(|e| panic!("{e}: {held}"));
    assert_eq!(v["decision"], "block", "{held}");
    let reason = v["reason"].as_str().unwrap_or_default();
    assert!(reason.ends_with(WAITING_LINE), "{reason}");
    assert!(!held.contains("red or blue"), "{held}");
    assert!(
        reason.contains(QUESTION_CARD),
        "its card comes last: {reason}"
    );
    let line_and_more = format!("{WAITING_LINE} Red or blue?");
    assert_ne!(stop(&chat, &line_and_more, false), "");
    assert_eq!(stop(&chat, WAITING_LINE, false), "");
    assert_eq!(stop(&chat, summary, true), "", "held once, never in a loop");
    assert_eq!(stop(&other, summary, false), "", "a sub-agent's worktree");
    assert_eq!(stop(&dir, summary, false), "", "the conductor's own chat");
    ok(&chat, &["journal", "answered", "0001"]);
    assert_eq!(stop(&chat, summary, false), "", "it was answered");
}
