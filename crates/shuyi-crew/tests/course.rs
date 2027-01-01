//! A course, the user's attention, the retry bound and the stop hook
//! (ticket 3732), on fixture projects: git repositories in temporary
//! folders whose commands print files the test writes (no network, no
//! engine). The project's `graph` command prints `graph.json`, every open
//! item; its `items` command prints `items.txt`, the ready ones.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

mod on_github;

use on_github::GH;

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
    let mut command = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
    // A project's stand-in `gh` ([`on_github`]).
    let gh = dir.join(GH);
    if gh.is_file() {
        command.env("SHUYI_CREW_GH", gh);
    }
    command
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

/// `args` with a fresh read id: `charter` run first (ticket 3705).
fn acked(dir: &Path, args: &[&str]) -> String {
    let charter = ok(dir, &["charter"]);
    let read = charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no read id in:\n{charter}"))
        .to_owned();
    let mut all: Vec<&str> = args.to_vec();
    all.extend(["--ack", &read]);
    ok(dir, &all)
}

/// The command printing the file `path`.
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
        .join("course")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("fp")).unwrap_or_else(|e| panic!("{e}"));
    dir
}

fn write(dir: &Path, file: &str, text: &str) {
    fs::write(dir.join(file), text).unwrap_or_else(|e| panic!("{e}"));
}

/// The project's `shuyi-crew.ron`, each session needing `cores` cores.
fn ron(cores: u32) -> String {
    format!(
        "(\n    version: 1,\n    commands: (\n        items: {:?},\n        \
         items_none: Some(\"No ticket is ready.\"),\n        footprint: {:?},\n        \
         conflicts: {:?},\n        graph: Some({:?}),\n        checks: [],\n    ),\n    \
         session: Some((cores: {cores}, memory_mib: 1, disk_mib: 1)),\n)\n",
        print_file("items.txt"),
        print_file("fp/{id}.json"),
        ignoring(&print_file("conflicts.json"), "{ids}"),
        print_file("graph.json"),
    )
}

/// A project of `graph` (every open item), the ready ones `ready`, each
/// writing a file of its own.
fn project(dir: &Path, graph: &Value, ready: &[&str]) {
    write(dir, "shuyi-crew.ron", &ron(1));
    write(dir, "graph.json", &graph.to_string());
    write(dir, "conflicts.json", &json!({"pairs": []}).to_string());
    ready_now(dir, ready);
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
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

fn plan(dir: &Path, agents: &str) -> Value {
    let out = ok(dir, &["plan", "--json", "--agents", agents]);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

/// The code `plan` holds `item` with.
fn code(plan: &Value, item: &str) -> String {
    plan["held"]
        .as_array()
        .and_then(|held| held.iter().find(|h| h["item"] == item))
        .map_or_else(
            || format!("not held: {plan}"),
            |h| h["why"]["code"].as_str().unwrap_or_default().to_owned(),
        )
}

fn events(dir: &Path) -> Vec<Value> {
    ok(dir, &["journal"])
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect()
}

/// The 3D milestone: 0002 waits on 0001 (another milestone), 0003 on
/// 0002; 0004 is off the course, ready.
fn milestone() -> Value {
    json!({"items": [
        {"id": "0001", "title": "the mesh format", "milestone": "core"},
        {"id": "0002", "title": "lighting", "milestone": "3D", "waits_for": ["0001"]},
        {"id": "0003", "title": "shadows", "milestone": "3D", "waits_for": ["0002"]},
        {"id": "0004", "title": "audio", "milestone": "audio"},
    ]})
}

#[test]
fn a_course_lists_its_blockers_first_and_runs_nothing_off_it_without_fill() {
    let dir = folder("milestone");
    project(&dir, &milestone(), &["0001", "0004"]);
    let answer = acked(&dir, &["course", "3D"]);
    let lines: Vec<&str> = answer.lines().collect();
    assert!(lines[0].contains("3 items"), "{answer}");
    assert!(
        lines[1].starts_with("wave 1  0001  the mesh format  runs now"),
        "{answer}"
    );
    assert!(
        lines[2].starts_with("wave 2  0002  lighting  held (blocked)"),
        "{answer}"
    );
    assert!(
        lines[3].starts_with("wave 3  0003  shadows  held (blocked)"),
        "{answer}"
    );
    let p = plan(&dir, "2");
    assert_eq!(p["run"], json!(["0001"]));
    assert_eq!(code(&p, "0004"), "off-course");
    assert_eq!(code(&p, "0003"), "blocked");
    // With --fill, the idle slot takes 0004, after the course's own.
    acked(&dir, &["course", "3D", "--fill"]);
    assert_eq!(plan(&dir, "2")["run"], json!(["0001", "0004"]));
    // Ended: every ready item again.
    acked(&dir, &["course", "--end"]);
    assert_eq!(plan(&dir, "2")["run"], json!(["0001", "0004"]));
}

#[test]
fn a_course_without_a_fresh_ack_is_refused_and_journals_nothing() {
    let dir = folder("ack");
    project(&dir, &milestone(), &["0001"]);
    let out = crew(&dir, &["course", "3D"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let out = crew(&dir, &["course", "3D", "--ack", "R99"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(!events(&dir).iter().any(|e| e["kind"] == "course"));
    // A cycle in the course is refused too, naming it.
    let cycle = json!({"items": [
        {"id": "0001", "waits_for": ["0002"]},
        {"id": "0002", "waits_for": ["0001"]},
    ]});
    write(&dir, "graph.json", &cycle.to_string());
    let charter = ok(&dir, &["charter"]);
    let read = charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_default()
        .to_owned();
    let out = crew(&dir, &["course", "0001", "--ack", &read]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("in a cycle: 0001 → 0002 → 0001"),
        "{out:?}"
    );
}

#[test]
fn a_course_on_ids_keeps_its_title_and_groups_and_status_gives_them_back() {
    let dir = folder("titled");
    project(&dir, &milestone(), &["0001", "0004"]);
    acked(
        &dir,
        &[
            "course",
            "0002,0003",
            "--title",
            "3D rendering",
            "--group",
            "lighting=0001,0002",
            "--group",
            "shadows=0003",
        ],
    );
    let course = events(&dir)
        .into_iter()
        .find(|e| e["kind"] == "course")
        .unwrap_or_else(|| panic!("no course event"));
    assert_eq!(course["title"], "3D rendering");
    assert_eq!(course["items"], json!(["0001", "0002", "0003"]));
    assert_eq!(
        course["groups"][0],
        json!({"name": "lighting", "items": ["0001", "0002"]})
    );
    // A restarted chat reads them back from `status`.
    let status = ok(&dir, &["status"]);
    assert!(status.contains("course       3D rendering ("), "{status}");
    assert!(
        status.contains("groups       lighting (0001, 0002); shadows (0003)"),
        "{status}"
    );
    assert!(status.contains("mode         attended"), "{status}");
    let json: Value =
        serde_json::from_str(&ok(&dir, &["status", "--json"])).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(json["course"]["title"], "3D rendering");
    // A group naming an item off the course is refused.
    let out = crew(
        &dir,
        &["course", "0002", "--group", "x=0004", "--ack", "R1"],
    );
    assert_ne!(out.status.code(), Some(0), "{out:?}");
}

/// A course of a parked item, a decision, a sign-off and two plain ones.
fn needs_the_user() -> Value {
    json!({"items": [
        {"id": "0001", "title": "plain"},
        {"id": "0002", "title": "the art style", "human": "decision"},
        {"id": "0003", "title": "after the art style", "waits_for": ["0002"]},
        {"id": "0004", "title": "a parked idea", "parked": true},
        {"id": "0005", "title": "the store account", "human": "setup"},
    ]})
}

/// The items `p` offers to run, in id order.
fn runs(p: &Value) -> Vec<String> {
    let mut run: Vec<String> = p["run"].as_array().map_or_default(|r| {
        r.iter()
            .filter_map(|i| i.as_str().map(str::to_owned))
            .collect()
    });
    run.sort();
    run
}

/// Ticket 0089: attended, an item that needs a decision or a setup is
/// offered to run as any other, its worker asking the user in its own
/// session; the conductor holds nothing to ask.
#[test]
fn attended_an_item_that_needs_the_user_runs_and_its_worker_asks() {
    let dir = folder("attended");
    project(&dir, &needs_the_user(), &["0001", "0002", "0005"]);
    acked(&dir, &["course", "0001,0002,0003,0004,0005"]);
    let p = plan(&dir, "4");
    assert_eq!(runs(&p), ["0001", "0002", "0005"]);
    assert_eq!(code(&p, "0003"), "blocked");
    // Parked: held with its own code, whatever the mode.
    assert_eq!(code(&p, "0004"), "parked");
    let held: Vec<&Value> = p["held"].as_array().map_or_default(|h| h.iter().collect());
    assert!(held.iter().all(|h| h["why"]["code"] != "human"), "{p}");
}

#[test]
fn hands_off_holds_every_item_that_needs_the_user_and_the_end_report_lists_them() {
    let dir = folder("hands-off");
    project(&dir, &needs_the_user(), &["0001", "0002", "0005"]);
    acked(
        &dir,
        &["course", "0001,0002,0003,0004,0005", "--title", "the store"],
    );
    let said = acked(&dir, &["mode", "hands-off"]);
    assert!(said.contains("nothing is asked"), "{said}");
    let p = plan(&dir, "4");
    assert_eq!(p["run"], json!(["0001"]));
    assert_eq!(code(&p, "0002"), "hands-off");
    assert_eq!(code(&p, "0005"), "hands-off");
    assert_eq!(code(&p, "0004"), "parked");
    let report = ok(&dir, &["course", "--report"]);
    let first = report.lines().next().unwrap_or_default();
    assert_eq!(
        first,
        "Landed 0 of 5 items for \"the store\"; open: 3 wait on you, 1 wait on other work, 1 are ready to run."
    );
    // The decision frees 0003, so it comes first.
    let asks: Vec<&str> = report.lines().filter(|l| l.starts_with("- 000")).collect();
    assert!(
        asks[0].starts_with("- 0002 (the art style) needs a design decision"),
        "{report}"
    );
    assert!(asks[0].contains("frees 1 more item"), "{report}");
    assert!(
        report.contains("0004 (a parked idea) is parked"),
        "{report}"
    );
    assert!(report.contains("Hands-off mode is on"), "{report}");
    // Back to attended: they run, and their workers ask (ticket 0089).
    acked(&dir, &["mode", "attended"]);
    assert_eq!(runs(&plan(&dir, "4")), ["0001", "0002", "0005"]);
}

/// Appends `kind` (with its fields) to the journal, as a run would.
fn journal(dir: &Path, n: u32, kind: &Value) {
    let common = git(dir, &["rev-parse", "--git-common-dir"]);
    let store = dir.join(common).join("shuyi-crew");
    fs::create_dir_all(&store).unwrap_or_else(|e| panic!("{e}"));
    let mut line = json!({"v": 1, "id": format!("E{n}"), "at": 1, "branch": "t0001", "head": "h1"});
    if let (Some(line), Some(kind)) = (line.as_object_mut(), kind.as_object()) {
        line.extend(kind.clone());
    }
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(store.join("journal.jsonl"))
        .unwrap_or_else(|e| panic!("{e}"));
    writeln!(file, "{line}").unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn an_item_failing_past_its_bound_is_held_failed_until_the_user_clears_it() {
    let dir = folder("failed");
    project(&dir, &milestone(), &["0001", "0004"]);
    let refused = json!({"kind": "done-refused", "item": "0001"});
    journal(&dir, 1, &refused);
    journal(
        &dir,
        2,
        &json!({"kind": "retry", "item": "0001", "attempt": 1, "after": "E1"}),
    );
    journal(&dir, 3, &refused);
    // Two failed executions, one retry left: a retry says which attempt.
    let retry = acked(&dir, &["retry", "0001"]);
    assert!(
        retry.contains("attempt 2 of 2; past 2 the item is held with this failure"),
        "{retry}"
    );
    let n = events(&dir).len();
    journal(&dir, u32::try_from(n + 1).unwrap_or(0), &refused);
    let p = plan(&dir, "2");
    assert_eq!(code(&p, "0001"), "failed");
    // The rest still runs.
    assert_eq!(p["run"], json!(["0004"]));
    // Past the bound, no retry is handed out.
    let out = crew(&dir, &["retry", "0001", "--ack", "R1"]);
    assert_ne!(out.status.code(), Some(0), "{out:?}");
    // Cleared: ready again, the failures still in the journal.
    acked(&dir, &["clear-failed", "0001"]);
    assert_eq!(plan(&dir, "2")["run"], json!(["0001", "0004"]));
    let failures = events(&dir)
        .iter()
        .filter(|e| e["kind"] == "done-refused")
        .count();
    assert_eq!(failures, 3);
}

/// Attended, a worked sign-off item keeps its slot and isn't held: its
/// worker asks for the sign-off in its own session before it lands
/// (ticket 0089). Hands-off, it is held and its slot free.
#[test]
fn a_sign_off_item_is_worked_then_held_for_the_user_before_it_lands() {
    let dir = folder("sign-off");
    let graph = json!({"items": [
        {"id": "0001", "title": "plain"},
        {"id": "0003", "title": "the title screen", "human": "sign-off"},
    ]});
    project(&dir, &graph, &["0001", "0003"]);
    // Not worked yet: it runs like any item.
    assert_eq!(plan(&dir, "4")["run"], json!(["0001", "0003"]));
    // Its run started and wrote its report: held for the user's look,
    // its slot free.
    let worktree = dir.to_string_lossy().into_owned();
    journal(
        &dir,
        1,
        &json!({"kind": "start", "item": "0003", "worktree": worktree}),
    );
    journal(
        &dir,
        2,
        &json!({"kind": "report", "item": "0003", "start": "E1", "report": "out/x",
                "paths": "out/y", "changed": 1, "outside": 0, "first": [], "most_at_once": 1}),
    );
    let p = plan(&dir, "1");
    assert!(
        p["held"]
            .as_array()
            .is_some_and(|h| h.iter().all(|h| h["item"] != "0003")),
        "{p}"
    );
    assert_eq!(p["run"], json!([]));
    acked(&dir, &["mode", "hands-off"]);
    let p = plan(&dir, "1");
    assert_eq!(code(&p, "0003"), "hands-off");
    assert_eq!(p["run"], json!(["0001"]));
    let why = p["held"]
        .as_array()
        .and_then(|h| h.iter().find(|h| h["item"] == "0003"))
        .map_or(Value::Null, |h| h["why"]["line"].clone());
    assert!(
        why.as_str()
            .unwrap_or_default()
            .contains("the user's sign-off on its result before it lands"),
        "{why}"
    );
}

/// Runs the stop hook of a harness that doesn't wake the session on a
/// background exit (Codex's row says `ToVerify`), in `dir` with `active`,
/// its JSON on standard input; what it printed. That harness still runs
/// the loop through the hook (ticket 0098).
fn stop_hook(dir: &Path, active: bool) -> String {
    harness_stop_hook(dir, "codex", active)
}

/// [`stop_hook`] for `harness`.
fn harness_stop_hook(dir: &Path, harness: &str, active: bool) -> String {
    let input = json!({
        "session_id": "conductor",
        "hook_event_name": "Stop",
        "cwd": dir.to_string_lossy(),
        "stop_hook_active": active,
    });
    hook_with(dir, harness, "Stop", &input)
}

/// Claude Code's `event` hook in `dir`, its input's `source` `source`.
fn lifecycle_hook(dir: &Path, event: &str, source: &str) -> String {
    let input = json!({
        "session_id": "conductor",
        "hook_event_name": event,
        "cwd": dir.to_string_lossy(),
        "source": source,
    });
    hook_with(dir, "claude-code", event, &input)
}

/// Runs `harness`'s `event` hook in `dir` with `input`; what it printed.
fn hook_with(dir: &Path, harness: &str, event: &str, input: &Value) -> String {
    let mut child = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["hook", harness, event])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(input.to_string().as_bytes())
            .unwrap_or_else(|e| panic!("{e}"));
    }
    let out = child.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
    assert!(out.status.success(), "{out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// The machine fits no session: every ready item waits for the cap.
fn cap_full(dir: &Path) {
    write(dir, "shuyi-crew.ron", &ron(1_000_000));
}

#[test]
fn with_the_cap_full_the_stop_hook_lets_the_turn_end_and_a_free_slot_continues_it() {
    let dir = folder("stop-cap");
    project(&dir, &milestone(), &["0001", "0004"]);
    acked(&dir, &["course", "0001,0004"]);
    cap_full(&dir);
    assert_eq!(stop_hook(&dir, false), "");
    // A slot frees: the next plan admits an item, so the turn goes on.
    write(&dir, "shuyi-crew.ron", &ron(1));
    let said = stop_hook(&dir, false);
    let v: Value = serde_json::from_str(&said).unwrap_or_else(|e| panic!("{e}: {said}"));
    assert_eq!(v["decision"], "block");
    assert!(
        v["reason"]
            .as_str()
            .unwrap_or_default()
            .contains("admits 0001 into a free slot"),
        "{said}"
    );
}

#[test]
fn the_stop_hook_continues_once_for_each_unhandled_event_then_lets_the_turn_end() {
    let dir = folder("stop-events");
    project(&dir, &milestone(), &["0001", "0004"]);
    acked(&dir, &["course", "0001,0004"]);
    cap_full(&dir);
    // One unhandled event: continued once.
    // A blocking problem: one that holds nothing wakes nobody (ticket 0122).
    acked(
        &dir,
        &[
            "problem",
            "0001",
            "--kind",
            "env",
            "--what",
            "a",
            "--blocking",
        ],
    );
    let a = stop_hook(&dir, false);
    assert!(a.contains("journal event E"), "{a}");
    assert_eq!(stop_hook(&dir, true), "");
    // Two, A and B: A, then B, then the turn ends, never A again.
    acked(
        &dir,
        &[
            "problem",
            "0004",
            "--kind",
            "env",
            "--what",
            "b",
            "--blocking",
        ],
    );
    let first = stop_hook(&dir, false);
    let second = stop_hook(&dir, true);
    let third = stop_hook(&dir, true);
    let id = |s: &str| {
        s.split("journal event ")
            .nth(1)
            .and_then(|r| r.split_whitespace().next())
            .unwrap_or_default()
            .to_owned()
    };
    assert_ne!(id(&first), id(&second), "{first}\n{second}");
    assert!(!id(&second).is_empty(), "{second}");
    assert_eq!(third, "");
    // Handled (the conductor waits past the last one): nothing to continue
    // for, a turn that ended on its own included.
    let last = events(&dir)
        .last()
        .and_then(|e| e["id"].as_str().map(str::to_owned))
        .unwrap_or_default();
    waits_past(&dir, &last);
    assert_eq!(stop_hook(&dir, false), "");
}

/// Starts `watch --until-event --after <last>`, as the conductor does,
/// until it has kept `last` as the conductor's last handled event; then
/// stops it (it waits for a later event, which never comes here).
fn waits_past(dir: &Path, last: &str) {
    let common = git(dir, &["rev-parse", "--git-common-dir"]);
    let handled = dir.join(common).join("shuyi-crew").join("handled");
    let mut watcher = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["watch", "--until-event", "--after", last, "--every", "1"])
        .current_dir(dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    let want = last.trim_start_matches('E');
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while fs::read_to_string(&handled).map_or(true, |t| t.trim() != want) {
        if std::time::Instant::now() > deadline {
            let _ = watcher.kill();
            panic!("the watcher never kept {last}");
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let _ = watcher.kill();
    let _ = watcher.wait();
}

#[test]
fn without_a_course_or_a_project_the_stop_hook_does_nothing() {
    let dir = folder("stop-none");
    project(&dir, &milestone(), &["0001"]);
    assert_eq!(stop_hook(&dir, false), "");
    let bare = folder("stop-bare");
    assert_eq!(stop_hook(&bare, false), "");
}

#[test]
fn the_old_stop_hook_name_reads_empty_input_as_no_input() {
    let dir = folder("stop-empty");
    project(&dir, &milestone(), &["0001", "0004"]);
    acked(&dir, &["course", "0001,0004"]);
    cap_full(&dir);
    ok(&dir, &["problem", "0001", "--kind", "env", "--what", "a"]);
    let out = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .arg("stop-hook")
        .current_dir(&dir)
        .stdin(Stdio::null())
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    // It is `hook claude-code Stop`, which holds no turn (ticket 0098).
    assert!(out.status.success(), "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "", "{out:?}");
    assert_eq!(String::from_utf8_lossy(&out.stderr).trim(), "", "{out:?}");
}

/// Claude Code wakes the session when a background command exits, so its
/// `Stop` hook continues no turn, with an event waiting and a free slot
/// both; Codex's row has no wake, and the same input continues it (ticket
/// 0098).
#[test]
fn where_the_harness_wakes_the_session_the_stop_hook_holds_no_turn() {
    let dir = folder("stop-wakes");
    project(&dir, &milestone(), &["0001", "0004"]);
    acked(&dir, &["course", "0001,0004"]);
    // A blocking problem (one that holds nothing wakes nobody, ticket
    // 0122), on the item the free slot doesn't take.
    acked(
        &dir,
        &[
            "problem",
            "0004",
            "--kind",
            "env",
            "--what",
            "a",
            "--blocking",
        ],
    );
    assert_eq!(harness_stop_hook(&dir, "claude-code", false), "");
    assert_eq!(harness_stop_hook(&dir, "claude-code", true), "");
    let said = harness_stop_hook(&dir, "codex", false);
    let v: Value = serde_json::from_str(&said).unwrap_or_else(|e| panic!("{e}: {said}"));
    assert_eq!(v["decision"], "block", "{said}");
    // The free slot alone, the event handled: still nothing for Claude
    // Code, and Codex goes on to start the admitted item.
    let last = events(&dir)
        .last()
        .and_then(|e| e["id"].as_str().map(str::to_owned))
        .unwrap_or_default();
    waits_past(&dir, &last);
    assert_eq!(harness_stop_hook(&dir, "claude-code", false), "");
    let said = harness_stop_hook(&dir, "codex", false);
    assert!(said.contains("admits 0001 into a free slot"), "{said}");
}

/// With no held turn, nothing is missed: a `finish` that frees a slot is
/// an event the conductor's background `watch --until-event` ends on, so
/// the session wakes, and `plan` then admits the next item (ticket 0098).
#[test]
fn a_finish_that_frees_a_slot_wakes_the_watcher_and_plan_admits_the_next() {
    let dir = folder("finish-wakes");
    project(&dir, &milestone(), &["0001", "0004"]);
    acked(&dir, &["course", "0001,0004"]);
    ok(&dir, &["journal", "start", "0001"]);
    ready_now(&dir, &["0004"]);
    assert_eq!(plan(&dir, "1")["run"], json!([]), "the one slot is 0001's");
    let last = events(&dir)
        .last()
        .and_then(|e| e["id"].as_str().map(str::to_owned))
        .unwrap_or_default();
    let watcher = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["watch", "--until-event", "--after", &last, "--every", "1"])
        .current_dir(&dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    ok(&dir, &["journal", "finish", "0001", "landed"]);
    let out = watcher.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
    assert!(out.status.success(), "{out:?}");
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(
        said.contains("finish"),
        "the watcher ended on the finish: {said}"
    );
    assert_eq!(plan(&dir, "1")["run"], json!(["0004"]));
}

/// Four items a worker can be launched on, as the project's `graph` says
/// (ticket 0102): each its branch, model pair and effort.
fn launchable() -> Value {
    let item = |id: &str, title: &str| {
        json!({"id": id, "title": title, "branch": format!("t{id}-x"),
               "model": "opus-5.5 / gpt-6.1-sol", "effort": "high"})
    };
    json!({"items": [
        item("0001", "one"), item("0002", "two"), item("0003", "three"), item("0004", "four"),
    ]})
}

/// `line`, a `step` answer, read and checked against its schema.
fn step_answer(line: &str) -> Value {
    let value: Value = serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}"));
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("schemas/step.v1.json");
    let schema: Value =
        serde_json::from_str(&fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}")))
            .unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    let errors: Vec<String> = validator
        .iter_errors(&value)
        .map(|e| format!("at `{}`: {e}", e.instance_path()))
        .collect();
    assert!(errors.is_empty(), "{errors:?} in {value}");
    value
}

/// `journal sessions`'s answer, given `args`.
fn sessions(dir: &Path, args: &[&str]) -> String {
    let mut all = vec!["journal", "sessions"];
    all.extend(args);
    ok(dir, &all)
}

/// `step`'s answer, its arguments after `--harness claude-code`.
fn step(dir: &Path, args: &[&str]) -> Value {
    let mut all = vec!["step", "--harness", "claude-code"];
    all.extend(args);
    let out = ok(dir, &all);
    step_answer(out.trim_end())
}

/// The items of `rows` (a step's `launches`, `unlaunched`...).
fn items_of(rows: &Value) -> Vec<String> {
    rows.as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["item"].as_str().map(str::to_owned))
        .collect()
}

/// A course of four items and two slots: `course --harness` makes two
/// worktrees and starts and prints their launches; `step` again makes
/// nothing new; their handles go in one call, which plans nothing; and
/// after a `finish landed` the step removes that worktree and starts the
/// next (ticket 0102).
#[test]
fn a_step_starts_what_is_admitted_once_and_the_next_after_a_landing() {
    let dir = folder("step");
    project(&dir, &launchable(), &["0001", "0002", "0003", "0004"]);
    let said = acked(
        &dir,
        &[
            "course",
            "0001-0004",
            "--harness",
            "claude-code",
            "--agents",
            "2",
        ],
    );
    let first = step_answer(said.lines().last().unwrap_or_default());
    assert_eq!(items_of(&first["launches"]), ["0001", "0002"], "{first}");
    let launch = &first["launches"][0];
    assert_eq!(launch["branch"], "t0001-x");
    assert_eq!(launch["effort"], "high");
    let worktree = PathBuf::from(launch["worktree"].as_str().unwrap_or_default());
    assert!(worktree.ends_with(".worktrees/0001"), "{launch}");
    assert_eq!(git(&worktree, &["branch", "--show-current"]), "t0001-x");
    // The launch is one line naming the brief's file (tickets 0102, 0122).
    let prompt = launch["prompt"].as_str().unwrap_or_default();
    let brief = launch["brief"].as_str().unwrap_or_default();
    assert!(prompt.starts_with("/work-ticket 0001: "), "{prompt}");
    assert!(!prompt.contains('\n'), "{prompt}");
    assert!(prompt.contains(brief), "{prompt}");
    let brief = fs::read_to_string(brief).unwrap_or_else(|e| panic!("{brief}: {e}"));
    assert!(brief.contains("Its start is written"), "{brief}");
    assert!(brief.contains("shuyi-crew context 0001"), "{brief}");
    // The checkout stays clean: the worktrees' folder ignores itself.
    assert_eq!(git(&dir, &["status", "--porcelain"]), "");
    let starts: Vec<Value> = events(&dir)
        .into_iter()
        .filter(|e| e["kind"] == "start")
        .collect();
    assert_eq!(starts.len(), 2);
    assert_eq!(starts[0]["harness"], "claude-code");
    assert_eq!(starts[0]["effort"], "high");

    // Again: nothing new. The two starts have no handle yet.
    let again = step(&dir, &["--agents", "2"]);
    assert_eq!(
        items_of(&again["launches"]),
        Vec::<String>::new(),
        "{again}"
    );
    assert_eq!(items_of(&again["unlaunched"]), ["0001", "0002"], "{again}");
    assert_eq!(
        events(&dir).iter().filter(|e| e["kind"] == "start").count(),
        2
    );

    // The handles, in one call that starts nothing: recorded, and nothing
    // left unlaunched at the next step.
    let said = sessions(&dir, &["--handle", "0001=a1", "--handle", "0002=a2"]);
    assert_eq!(said.matches(": journaled E").count(), 2, "{said}");
    let handles = step(&dir, &["--agents", "2"]);
    assert_eq!(
        items_of(&handles["unlaunched"]),
        Vec::<String>::new(),
        "{handles}"
    );
    // Given again, journaled once.
    let twice = sessions(&dir, &["--handle", "0001=a1"]);
    assert!(twice.contains("on it already"), "{twice}");

    // 0001 lands: its worktree goes, and 0003 takes the free slot.
    ok(&worktree, &["journal", "finish", "0001", "landed"]);
    ready_now(&dir, &["0002", "0003", "0004"]);
    let next = step(&dir, &["--agents", "2"]);
    assert_eq!(items_of(&next["removed"]), ["0001"], "{next}");
    assert!(!worktree.exists());
    assert_eq!(items_of(&next["launches"]), ["0003"], "{next}");
    // Repeated, it removes and starts nothing more.
    let still = step(&dir, &["--agents", "2"]);
    assert_eq!(items_of(&still["removed"]), Vec::<String>::new());
    assert_eq!(items_of(&still["launches"]), Vec::<String>::new());
}

/// Ticket 0130: `step` launches nothing for a paused run, not even one
/// whose session ended meanwhile, and says it is paused; the end report
/// counts it as paused; resumed, it is offered again.
#[test]
fn a_step_starts_no_successor_for_a_paused_run() {
    let dir = folder("step-paused");
    project(&dir, &launchable(), &["0001", "0002"]);
    acked(
        &dir,
        &[
            "course",
            "0001,0002",
            "--harness",
            "claude-code",
            "--agents",
            "1",
        ],
    );
    sessions(&dir, &["--handle", "0001=a1"]);
    acked(&dir, &["journal", "pause", "0001"]);
    let nothing = |answer: &Value| {
        for rows in ["launches", "resume", "unlaunched", "ask"] {
            assert_eq!(items_of(&answer[rows]), Vec::<String>::new(), "{answer}");
        }
        assert!(answer["notes"].to_string().contains("paused"), "{answer}");
    };
    nothing(&step(&dir, &["--agents", "1"]));
    let end = [
        "journal",
        "finish",
        "0001",
        "ended-unfinished",
        "--branch",
        "t0001-x",
    ];
    ok(&dir, &end);
    nothing(&step(&dir, &["--agents", "1"]));
    let said = outcome_line(&dir);
    assert!(
        said.starts_with("Landed 0 of 2") && said.contains("1 are paused"),
        "{said}"
    );
    acked(&dir, &["journal", "resume", "0001"]);
    let on = step(&dir, &["--agents", "1"]);
    assert_eq!(items_of(&on["resume"]), ["0001"], "{on}");
}

/// The cap in `status --json`, given `args`.
fn cap(dir: &Path, args: &[&str]) -> Value {
    let mut all = vec!["status", "--json"];
    all.extend(args);
    let out = ok(dir, &all);
    let status: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    status["cap"].clone()
}

/// How many events of `kind` the journal holds.
fn count(dir: &Path, kind: &str) -> usize {
    events(dir).iter().filter(|e| e["kind"] == kind).count()
}

/// Ticket 0193: a course set with `--agents 3` never has a fourth worker,
/// whichever call plans next, none of them told the count again. A machine
/// that fits fewer than three starts what it fits, never more.
#[test]
fn a_course_keeps_the_users_limit_for_every_later_call() {
    let dir = folder("limit");
    let items: Vec<Value> = (1..=6)
        .map(|n| {
            json!({"id": format!("000{n}"), "title": "x", "branch": format!("t000{n}-x"),
                   "model": "opus-5.5 / gpt-6.1-sol", "effort": "high"})
        })
        .collect();
    let ready = ["0001", "0002", "0003", "0004", "0005", "0006"];
    project(&dir, &json!({ "items": items }), &ready);
    let set = ["course", "0001-0005", "--harness", "claude-code"];
    let said = acked(&dir, &[&set[..], &["--agents", "3"]].concat());
    let first = step_answer(said.lines().last().unwrap_or_default());
    let kept = cap(&dir, &[]);
    let sessions = kept["sessions"].as_u64().unwrap_or_default();
    let most = usize::try_from(sessions.min(3)).unwrap_or_default();
    let started = items_of(&first["launches"]);
    assert_eq!(started, ready[..most], "{first}");

    let bound = if sessions >= 3 { "agents" } else { "machine" };
    assert_eq!(kept["agents"], 3, "{kept}");
    assert_eq!(kept["cap"], most, "{kept}");
    assert_eq!(kept["bound"], bound, "{kept}");
    assert!(ok(&dir, &["cap"]).contains("agents:   3 "));

    let none = Vec::<String>::new();
    assert_eq!(items_of(&step(&dir, &[])["launches"]), none);
    let out = ok(&dir, &["plan", "--json"]);
    let planned: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    assert_eq!(runs(&planned), none);
    let said = acked(&dir, &["course", "--add", "0006"]);
    assert!(!said.contains("runs now"), "{said}");
    // Nothing to add but the call's step.
    let add = ["course", "--add", "0006", "--group", "x=0006"];
    let said = acked(&dir, &[&add[..], &["--harness", "claude-code"]].concat());
    let added = step_answer(said.lines().last().unwrap_or_default());
    assert_eq!(items_of(&added["launches"]), none, "{added}");
    assert_eq!(count(&dir, "start"), most);

    // The watcher's step: one worker ends, and one takes its slot.
    let last = events(&dir).last().map_or(Value::Null, |e| e["id"].clone());
    let worktree = dir.join(".worktrees/0001");
    ok(&worktree, &["journal", "finish", "0001", "landed"]);
    ready_now(&dir, &ready[1..]);
    let watch = ["watch", "--until-event", "--every", "1", "--after"];
    let after = [
        last.as_str().unwrap_or_default(),
        "--harness",
        "claude-code",
    ];
    let said = ok(&dir, &[&watch[..], &after[..]].concat());
    let woke = step_answer(said.lines().last().unwrap_or_default());
    // 0006 is in the course's one group, which goes before what is in none.
    assert_eq!(items_of(&woke["launches"]), ["0006"], "{woke}");
    assert_eq!(cap(&dir, &[])["agents"], 3);
}

/// Ticket 0193: a count on a call that starts work changes the kept
/// limit, once; one on a call that only reads is for that call.
#[test]
fn a_count_on_a_starting_call_changes_the_limit_and_on_a_reading_one_does_not() {
    let dir = folder("limit-changed");
    let ready = ["0001", "0002", "0003", "0004"];
    project(&dir, &launchable(), &ready);
    // No `--harness` needed to keep one.
    acked(&dir, &["course", "0001-0004", "--agents", "2"]);
    assert_eq!(cap(&dir, &[])["agents"], 2);
    let before = events(&dir).len();
    ok(&dir, &["plan", "--agents", "5"]);
    assert_eq!(cap(&dir, &["--agents", "5"])["agents"], 5);
    assert!(ok(&dir, &["cap", "--agents", "5"]).contains("agents:   5 "));
    assert_eq!(cap(&dir, &[])["agents"], 2);
    assert_eq!(events(&dir).len(), before);

    // Lowered to 1, for the next step too, and journaled once.
    let lowered = step(&dir, &["--agents", "1"]);
    assert_eq!(items_of(&lowered["launches"]), ["0001"], "{lowered}");
    for args in [&[][..], &["--agents", "1"]] {
        let next = step(&dir, args);
        assert_eq!(items_of(&next["launches"]), Vec::<String>::new(), "{next}");
    }
    let kept = cap(&dir, &[]);
    assert_eq!((&kept["agents"], &kept["cap"]), (&json!(1), &json!(1)));
    assert_eq!(kept["bound"], "agents", "{kept}");
    // The limit once, and once the harness the first step gave (0134).
    assert_eq!(count(&dir, "course-added"), 2);

    // Above the machine's number: the machine's. The id is on the course
    // already, and the changed limit is what the call writes.
    acked(&dir, &["course", "--add", "0001", "--agents", "4000000"]);
    let high = cap(&dir, &[]);
    assert_eq!(high["agents"], 4_000_000, "{high}");
    assert_eq!(high["cap"], high["sessions"], "{high}");
    assert_eq!(high["bound"], "machine", "{high}");

    // A new course keeps none; with none in force nothing is kept.
    acked(&dir, &["course", "0001-0004"]);
    assert_eq!(cap(&dir, &[])["agents"], Value::Null);
    acked(&dir, &["course", "--end"]);
    let n = count(&dir, "course-added");
    step(&dir, &["--agents", "1"]);
    assert_eq!(count(&dir, "course-added"), n);
    assert_eq!(cap(&dir, &[])["agents"], Value::Null);
}

/// A session's usage, given after its `finish`, is keyed to its start by
/// its handle, journaled once; a handle no start has is refused, and
/// nothing of the call is journaled (ticket 0102).
#[test]
fn a_usage_given_after_its_finish_is_keyed_to_its_start() {
    let dir = folder("step-usage");
    project(&dir, &launchable(), &["0001"]);
    let first = step(&dir, &["--agents", "1"]);
    let start = first["launches"][0]["start"].clone();
    let worktree = PathBuf::from(
        first["launches"][0]["worktree"]
            .as_str()
            .unwrap_or_default(),
    );
    sessions(&dir, &["--handle", "0001=a1"]);
    ok(&worktree, &["journal", "finish", "0001", "landed"]);
    ready_now(&dir, &[]);
    // Given empty before the harness reported its numbers: the numbers
    // that come later are still journaled.
    sessions(&dir, &["--usage", "a1"]);
    let usage = [
        "--usage",
        "a1",
        "--tokens",
        "51234",
        "--tool-calls",
        "40",
        "--wall-ms",
        "912000",
    ];
    let given = sessions(&dir, &usage);
    assert!(given.contains("(worker) on "), "{given}");
    let journaled: Vec<Value> = events(&dir)
        .into_iter()
        .filter(|e| e["kind"] == "usage")
        .collect();
    assert_eq!(journaled.len(), 2);
    assert_eq!(journaled[0]["tokens"], Value::Null);
    let full = &journaled[1];
    assert_eq!(full["start"], start);
    assert_eq!(full["session"], "a1");
    assert_eq!(full["effort"], "high");
    assert_eq!(full["tokens"], json!({"total": 51234}));
    assert_eq!(full["tool_calls"], 40);
    assert_eq!(full["wall_ms"], 912_000);
    // Again: journaled once.
    let again = sessions(&dir, &usage);
    assert!(again.contains("journaled before"), "{again}");
    let n = events(&dir).len();
    let out = crew(
        &dir,
        &["journal", "sessions", "--usage", "nobody", "--tokens", "1"],
    );
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("no start has the session `nobody`"),
        "{out:?}"
    );
    assert_eq!(events(&dir).len(), n);
}

/// `watch --until-event --harness` that ends on a `finish` runs the step
/// first: the slot it freed is taken, and the launch is its last line
/// (ticket 0102).
#[test]
fn a_watcher_ending_on_a_finish_prints_the_next_launch() {
    let dir = folder("step-watch");
    project(&dir, &launchable(), &["0001", "0002"]);
    let first = step(&dir, &["--agents", "1"]);
    assert_eq!(items_of(&first["launches"]), ["0001"]);
    let worktree = PathBuf::from(
        first["launches"][0]["worktree"]
            .as_str()
            .unwrap_or_default(),
    );
    let last = events(&dir)
        .last()
        .and_then(|e| e["id"].as_str().map(str::to_owned))
        .unwrap_or_default();
    let watcher = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args([
            "watch",
            "--until-event",
            "--after",
            &last,
            "--every",
            "1",
            "--harness",
            "claude-code",
            "--agents",
            "1",
        ])
        .current_dir(&dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    ready_now(&dir, &["0002"]);
    ok(&worktree, &["journal", "finish", "0001", "landed"]);
    let out = watcher.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
    assert!(out.status.success(), "{out:?}");
    let said = String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n");
    let lines: Vec<&str> = said.lines().collect();
    assert!(
        lines.iter().any(|l| l.contains("\"finish\"")),
        "the watcher ended on the finish: {said}"
    );
    let answer = step_answer(lines.last().copied().unwrap_or_default());
    assert_eq!(items_of(&answer["launches"]), ["0002"], "{answer}");
    assert_eq!(items_of(&answer["removed"]), ["0001"], "{answer}");
}

/// An item the project's `graph` gives no model and effort is planned, but
/// `step` starts it not, saying why, and makes nothing for it (ticket
/// 0102).
#[test]
fn a_step_starts_no_item_without_its_model_and_effort() {
    let dir = folder("step-no-model");
    project(&dir, &milestone(), &["0001"]);
    let answer = step(&dir, &["--agents", "1"]);
    assert_eq!(items_of(&answer["launches"]), Vec::<String>::new());
    assert_eq!(items_of(&answer["not_started"]), ["0001"], "{answer}");
    let why = answer["not_started"][0]["why"].as_str().unwrap_or_default();
    assert!(why.contains("no `model` and `effort`"), "{why}");
    assert!(!dir.join(".worktrees/0001").exists());
    assert!(events(&dir).iter().all(|e| e["kind"] != "start"));
}

/// For a project that lands by pull request, `step` fetches `origin`
/// before it plans, so the project's `items` sees a branch another clone
/// pushed (the ticket it has taken, ticket 0078), and branches a new item
/// from `origin/<main>` (ticket 0102).
#[test]
fn a_step_fetches_origin_for_a_project_landing_by_pull_request() {
    let dir = folder("step-fetch");
    project(&dir, &launchable(), &["0001"]);
    let ron = ron(1).replace("    session:", "    land: (to: PullRequest),\n    session:");
    write(&dir, "shuyi-crew.ron", &ron);
    git(&dir, &["commit", "--quiet", "-am", "by pull request"]);
    let origin = dir.with_file_name("step-fetch-origin.git");
    let other = dir.with_file_name("step-fetch-other");
    for d in [&origin, &other] {
        let _ = fs::remove_dir_all(d);
    }
    let origin_text = origin.to_string_lossy().into_owned();
    git(&dir, &["init", "--quiet", "--bare", &origin_text]);
    git(&dir, &["remote", "add", "origin", &origin_text]);
    git(&dir, &["push", "--quiet", "origin", "main"]);
    // Another clone pushes a branch this one hasn't fetched.
    let other_text = other.to_string_lossy().into_owned();
    git(&dir, &["clone", "--quiet", &origin_text, &other_text]);
    git(
        &other,
        &[
            "push",
            "--quiet",
            "origin",
            "origin/main:refs/heads/t0009-taken",
        ],
    );
    let seen = |dir: &Path| {
        Command::new("git")
            .args([
                "rev-parse",
                "--verify",
                "--quiet",
                "refs/remotes/origin/t0009-taken",
            ])
            .current_dir(dir)
            .output()
            .is_ok_and(|o| o.status.success())
    };
    assert!(!seen(&dir));
    let answer = step(&dir, &["--agents", "1"]);
    assert!(seen(&dir), "the step fetched nothing: {answer}");
    let worktree = PathBuf::from(
        answer["launches"][0]["worktree"]
            .as_str()
            .unwrap_or_default(),
    );
    assert_eq!(
        git(&worktree, &["rev-parse", "HEAD"]),
        git(&dir, &["rev-parse", "origin/main"])
    );
}

// ---- A speculative item is told what it was scored against (0125) ---------

/// `ready` share the `Semantic` resource `save-format` at 300 permille,
/// the score from which an item runs only as speculative, each writing a
/// file of its own; committed, so the checkout stays clean for `land`.
fn sharing(dir: &Path, ready: &[&str]) {
    for id in ready {
        let fp = json!({
            "paths": [{"path": format!("src/{id}.rs"), "planned": false, "reasons": []}],
            "resources": [{"id": "save-format", "kind": {"Semantic": 300}, "reasons": ["named"]}],
        });
        write(dir, &format!("fp/{id}.json"), &fp.to_string());
    }
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "footprints"]);
}

/// `item`'s worker, in `worktree`: its file committed, its report
/// journaled.
fn work(worktree: &Path, item: &str) {
    fs::create_dir_all(worktree.join("src")).unwrap_or_else(|e| panic!("{e}"));
    write(worktree, &format!("src/{item}.rs"), "// done\n");
    git(worktree, &["add", "."]);
    git(worktree, &["commit", "--quiet", "-m", item]);
    let report = json!({
        "schema": "shuyi-crew/work-report/v1",
        "item": item,
        "failed": [], "skipped": [], "unverified": [], "outside_scope": [],
        "changed": [format!("src/{item}.rs")],
        "acceptance": [{"line": "it works", "result": "pass", "ref": "test a"}],
        "questions": [], "proposed": [],
        "subagents": {"total": 0, "most_at_once": 0},
        "problems": [],
    });
    let file = worktree.with_extension("report.json");
    fs::write(&file, report.to_string()).unwrap_or_else(|e| panic!("{e}"));
    ok(
        worktree,
        &["report", item, "--file", &file.to_string_lossy()],
    );
}

/// The item section of `item`'s pack.
fn item_section(dir: &Path, item: &str) -> String {
    ok(dir, &["context", item, "--section", "item"])
}

/// `step` admits 0001 clean and 0002 and 0003 as speculative: their
/// starts carry `scored_against`, with the items and the resource they
/// share, and their briefs and `context` say it; 0001's say nothing of
/// it. 0002 lands while 0001 still runs, exit 0, with no hold and no
/// draft; then 0003's `context` names 0002 and what it changed, until
/// 0003's branch has merged it (ticket 0125).
#[test]
fn a_speculative_item_is_told_what_it_was_scored_against_and_lands_when_it_passes() {
    let dir = folder("speculative");
    let ids = ["0001", "0002", "0003"];
    project(&dir, &launchable(), &ids);
    sharing(&dir, &ids);
    let first = step(&dir, &["--agents", "3"]);
    assert_eq!(items_of(&first["launches"]), ids, "{first}");
    let launches = first["launches"].as_array().cloned().unwrap_or_default();
    let speculative: Vec<bool> = launches
        .iter()
        .map(|l| l["speculative"].as_bool().unwrap_or_default())
        .collect();
    assert_eq!(speculative, [false, true, true], "{first}");
    let starts: Vec<Value> = events(&dir)
        .into_iter()
        .filter(|e| e["kind"] == "start")
        .collect();
    assert_eq!(starts[0].get("scored_against"), None, "{}", starts[0]);
    assert_eq!(
        starts[1]["scored_against"],
        json!([{"item": "0001", "resources": ["save-format"]}])
    );
    let third = starts[2]["scored_against"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    let against: Vec<&str> = third.iter().filter_map(|a| a["item"].as_str()).collect();
    assert_eq!(against, ["0001", "0002"], "{}", starts[2]);
    // The journal's schema takes the new field.
    for start in &starts {
        let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("schemas/journal-event.v1.json");
        let schema: Value =
            serde_json::from_str(&fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}")))
                .unwrap_or_else(|e| panic!("{e}"));
        let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
        assert!(validator.is_valid(start), "{start}");
    }

    let brief = |n: usize| {
        let path = launches[n]["brief"].as_str().unwrap_or_default();
        fs::read_to_string(path).unwrap_or_else(|e| panic!("{path}: {e}"))
    };
    assert!(!brief(0).contains("Speculative"), "{}", brief(0));
    assert!(
        brief(1).contains("- **Speculative:** you were scored against `0001` on `save-format`."),
        "{}",
        brief(1)
    );
    assert!(
        brief(1).contains("merge `main` then (`git merge main`)"),
        "{}",
        brief(1)
    );
    assert!(!item_section(&dir, "0001").contains("Speculative"));
    let pack = ok(&dir, &["context", "0002"]);
    assert!(
        pack.contains("you were scored against `0001` on `save-format`"),
        "{pack}"
    );
    assert!(!pack.contains("Landed first"), "{pack}");

    // 0002 lands while 0001, which it was scored against, still runs.
    let worktree = |n: usize| PathBuf::from(launches[n]["worktree"].as_str().unwrap_or_default());
    work(&worktree(1), "0002");
    // `acked` asserts exit 0: no hold, no queue.
    let said = acked(&worktree(1), &["land", "0002"]);
    assert!(said.starts_with("landed 0002 on main"), "{said}");
    ok(&worktree(1), &["journal", "finish", "0002", "landed"]);

    // 0003 is told 0002 landed and what it changed, until it merges main.
    let told = item_section(&dir, "0003");
    assert!(
        told.contains("- **Landed first:** `0002` landed (E"),
        "{told}"
    );
    assert!(
        told.contains("it changed none of the files you share"),
        "{told}"
    );
    assert!(told.contains("Merge `main` now"), "{told}");
    assert!(!item_section(&dir, "0002").contains("Landed first"));
    // A list of changed files that can't be read is said, never taken as
    // no shared change.
    let paths = events(&dir)
        .into_iter()
        .rev()
        .find(|e| e["kind"] == "report" && e["item"] == "0002")
        .and_then(|e| e["paths"].as_str().map(str::to_owned))
        .unwrap_or_default();
    let kept = PathBuf::from(git(&dir, &["rev-parse", "--git-common-dir"]));
    let kept = if kept.is_absolute() {
        kept
    } else {
        dir.join(kept)
    };
    fs::remove_file(kept.join("shuyi-crew").join(&paths))
        .unwrap_or_else(|e| panic!("{paths}: {e}"));
    let unread = item_section(&dir, "0003");
    assert!(unread.contains("can't be read"), "{unread}");
    assert!(!unread.contains("changed none"), "{unread}");
    git(&worktree(2), &["merge", "--quiet", "--no-edit", "main"]);
    let merged = item_section(&dir, "0003");
    assert!(!merged.contains("Landed first"), "{merged}");
    assert!(
        merged.contains("you were scored against `0001`"),
        "{merged}"
    );
}

/// `course --add` joins items to the course in force (ticket 0120): the
/// title, the other groups and their lines stay; a new group is named; the
/// added item runs, no longer held off the course.
#[test]
fn an_added_item_joins_the_course_and_keeps_its_words() {
    let dir = folder("add");
    project(&dir, &milestone(), &["0001", "0004"]);
    acked(
        &dir,
        &[
            "course",
            "0002",
            "--title",
            "3D rendering",
            "--group",
            "lighting=0001,0002",
        ],
    );
    acked(&dir, &["groups", "--line", "lighting=after your answer"]);
    assert_eq!(code(&plan(&dir, "2"), "0004"), "off-course");
    let said = acked(
        &dir,
        &["course", "--add", "0004", "--group", "The sound=0004"],
    );
    assert!(
        said.starts_with("course E") && said.contains(": added 0004 to 3D rendering: 3 items now"),
        "{said}"
    );
    assert!(
        said.contains("groups: lighting (2), The sound (1)"),
        "{said}"
    );
    assert!(said.contains("0004  audio  runs now"), "{said}");
    let added = events(&dir)
        .into_iter()
        .find(|e| e["kind"] == "course-added")
        .unwrap_or_else(|| panic!("no course-added event"));
    assert_eq!(added["items"], json!(["0004"]));
    // The course keeps its goal and title; its groups and line stand.
    let status = ok(&dir, &["status"]);
    assert!(status.contains("course       3D rendering ("), "{status}");
    assert!(
        status.contains("groups       lighting (0001, 0002): after your answer; The sound (0004)"),
        "{status}"
    );
    assert_eq!(plan(&dir, "2")["run"], json!(["0001", "0004"]));
    // A group named again keeps what it holds: the added item joins it.
    let said = acked(
        &dir,
        &["course", "--add", "0003", "--group", "lighting=0003"],
    );
    assert!(
        said.contains("groups: lighting (3), The sound (1)"),
        "{said}"
    );
    let status = ok(&dir, &["status"]);
    assert!(
        status.contains(
            "groups       lighting (0001, 0002, 0003): after your answer; The sound (0004)"
        ),
        "{status}"
    );
    // Added again, nothing is written; an id no item has is refused.
    for args in [
        &["course", "--add", "0004", "--ack", "R1"][..],
        &["course", "--add", "0009", "--ack", "R1"],
    ] {
        let out = crew(&dir, args);
        assert_ne!(out.status.code(), Some(0), "{out:?}");
    }
    // Without a course, `--add` is refused.
    acked(&dir, &["course", "--end"]);
    let read = read_id(&dir);
    let out = crew(&dir, &["course", "--add", "0004", "--ack", &read]);
    assert_ne!(out.status.code(), Some(0), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr).contains("no course is in force"),
        "{out:?}"
    );
}

/// The `regroup:` lines of an answer.
fn regroups(answer: &str) -> Vec<&str> {
    answer
        .lines()
        .filter_map(|l| l.strip_prefix("regroup: "))
        .map(str::trim_start)
        .collect()
}

/// Ticket 0152: an item no group names is said by the call that brings it
/// on the course, a new group of one too, and regrouping empties the report;
/// a landed item doesn't count.
#[test]
fn groups_out_of_balance_are_reported_until_they_are_regrouped() {
    let dir = folder("regroup");
    project(&dir, &milestone(), &["0001", "0004"]);
    // The goal names 0002 and 0003; 0001 is pulled in as their blocker.
    let said = acked(&dir, &["course", "3D", "--group", "lighting=0002,0003"]);
    assert_eq!(
        regroups(&said),
        ["0001 is in no group: put it in one of lighting (2)"],
        "{said}"
    );
    let rows = status(&dir)["regroup"].clone();
    assert_eq!(rows[0]["kind"], "ungrouped");
    assert_eq!(rows[0]["item"], "0001");
    assert!(ok(&dir, &["status"]).contains("regroup:     0001 is in no group: "));

    let said = acked(&dir, &["groups", "--group", "lighting=0001,0002,0003"]);
    assert!(regroups(&said).is_empty(), "{said}");
    assert_eq!(status(&dir)["regroup"], json!([]));

    // Added with no group, it is in none.
    let said = acked(&dir, &["course", "--add", "0004"]);
    assert!(said.contains("groups: lighting (3)\n"), "{said}");
    assert_eq!(
        regroups(&said),
        ["0004 is in no group: put it in one of lighting (3)"],
        "{said}"
    );
    // In a new group, it is alone there; on a line's call too.
    let alone = "`sound` holds only 0004: put it in one of lighting (3), or widen one to hold it";
    let said = acked(&dir, &["course", "--add", "0004", "--group", "sound=0004"]);
    assert_eq!(regroups(&said), [alone], "{said}");
    let said = acked(&dir, &["groups", "--line", "sound=after the light"]);
    assert_eq!(regroups(&said), [alone], "{said}");
    // In a group already chosen, nothing is out of balance.
    let said = acked(
        &dir,
        &["course", "--add", "0004", "--group", "lighting=0004"],
    );
    assert!(regroups(&said).is_empty(), "{said}");
    assert_eq!(status(&dir)["regroup"], json!([]));

    // 0001 lands: alone in a group, it isn't counted.
    ok(&dir, &["journal", "start", "0001"]);
    ok(&dir, &["journal", "finish", "0001", "landed"]);
    let said = acked(&dir, &["groups", "--group", "core=0001"]);
    assert!(regroups(&said).is_empty(), "{said}");
    assert_eq!(status(&dir)["regroup"], json!([]));
}

/// An item given a branch as it joins (ticket 0120) starts on that branch:
/// no new branch from `main`, and its brief names the branch and its pull
/// request, so its worker pushes there and opens none.
#[test]
fn an_item_given_a_branch_starts_on_it_and_its_brief_names_its_pull_request() {
    let dir = folder("add-branch");
    project(&dir, &launchable(), &["0001", "0002"]);
    git(&dir, &["branch", "review-120"]);
    acked(&dir, &["course", "0001"]);
    let said = acked(
        &dir,
        &[
            "course",
            "--add",
            "0002",
            "--branch",
            "0002=review-120",
            "--pr",
            "0002=120",
            "--harness",
            "claude-code",
            "--agents",
            "2",
        ],
    );
    assert!(
        said.contains("branch 0002  `review-120` (pull request #120)"),
        "{said}"
    );
    let answer = step_answer(said.lines().last().unwrap_or_default());
    let launch = answer["launches"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["item"] == "0002"))
        .unwrap_or_else(|| panic!("no launch of 0002: {answer}"))
        .clone();
    assert_eq!(launch["branch"], "review-120");
    let worktree = PathBuf::from(launch["worktree"].as_str().unwrap_or_default());
    assert_eq!(git(&worktree, &["branch", "--show-current"]), "review-120");
    // No branch of the graph's name was made.
    assert_eq!(git(&dir, &["branch", "--list", "t0002-x"]), "");
    let brief = launch["brief"].as_str().unwrap_or_default();
    let brief = fs::read_to_string(brief).unwrap_or_else(|e| panic!("{brief}: {e}"));
    assert!(
        brief.contains("- **Your branch was given:** `review-120` already carries your item."),
        "{brief}"
    );
    assert!(brief.contains("its pull request is #120"), "{brief}");
    let start = events(&dir)
        .into_iter()
        .find(|e| e["kind"] == "start" && e["item"] == "0002")
        .unwrap_or_else(|| panic!("no start of 0002"));
    assert_eq!(start["branch"], "review-120");
    // The other item starts on its own branch, from `main`, without a brief
    // line of a given branch.
    let other = answer["launches"]
        .as_array()
        .and_then(|rows| rows.iter().find(|r| r["item"] == "0001"))
        .unwrap_or_else(|| panic!("no launch of 0001: {answer}"));
    assert_eq!(other["branch"], "t0001-x");
    // A branch neither here nor on origin is refused, and nothing written.
    let added = |dir: &Path| {
        events(dir)
            .iter()
            .filter(|e| e["kind"] == "course-added")
            .count()
    };
    let before = added(&dir);
    let read = read_id(&dir);
    let out = crew(
        &dir,
        &[
            "course",
            "--add",
            "0003",
            "--branch",
            "0003=nowhere",
            "--ack",
            &read,
        ],
    );
    assert_ne!(out.status.code(), Some(0), "{out:?}");
    assert!(
        String::from_utf8_lossy(&out.stderr)
            .contains("is neither this clone's nor `origin/nowhere`"),
        "{out:?}"
    );
    assert_eq!(added(&dir), before);
}

/// A fresh read id.
fn read_id(dir: &Path) -> String {
    let charter = ok(dir, &["charter"]);
    charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no read id in:\n{charter}"))
        .to_owned()
}

/// An item whose ticket only its branch carries, not `main` (ticket 0120),
/// is read from that branch: planned, and started there.
#[test]
fn an_item_only_its_branch_carries_is_planned_and_started() {
    let dir = folder("add-branch-only");
    project(&dir, &launchable(), &["0001"]);
    // `main` lists 0001-0004; the branch carries 0005 too.
    git(&dir, &["switch", "--quiet", "-c", "t0005-x"]);
    let mut graph = launchable();
    if let Some(items) = graph["items"].as_array_mut() {
        items.push(json!({"id": "0005", "title": "five", "branch": "t0005-x",
                          "model": "opus-5.5 / gpt-6.1-sol", "effort": "high"}));
    }
    write(&dir, "graph.json", &graph.to_string());
    ready_now(&dir, &["0001", "0005"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "Ticket 0005"]);
    git(&dir, &["switch", "--quiet", "main"]);
    acked(&dir, &["course", "0001"]);
    // The checkout doesn't know 0005: a plain add is refused.
    let out = crew(&dir, &["course", "--add", "0005", "--ack", "R1"]);
    assert_ne!(out.status.code(), Some(0), "{out:?}");
    let said = acked(
        &dir,
        &[
            "course",
            "--add",
            "0005",
            "--branch",
            "0005=t0005-x",
            "--harness",
            "claude-code",
            "--agents",
            "2",
        ],
    );
    assert!(said.contains("0005  five  runs now"), "{said}");
    let answer = step_answer(said.lines().last().unwrap_or_default());
    assert_eq!(items_of(&answer["launches"]), ["0001", "0005"], "{answer}");
    let launch = &answer["launches"][1];
    assert_eq!(launch["branch"], "t0005-x");
    let worktree = PathBuf::from(launch["worktree"].as_str().unwrap_or_default());
    assert!(worktree.join("fp/0005.json").is_file());
}

// ---- A run whose pull request merged holds no slot (0183) -----------------

/// A project landing by pull request, its `land.pr_state` `pr_state`, with
/// an `origin`, and three runs another session started and never
/// finished, as the record of the engine's run had them: `t2337` and
/// `t4063`, whose pull requests merged at their branches' tips, and
/// `t2340`, whose branch has a commit past its merged tip, pushed too.
/// `t2337` holds a claim, as a run that committed does. `prs.cfg` says
/// each pull request merged (`pr.<branch> = merged`), read with git itself
/// so it prints one word on every platform.
fn stale_runs(name: &str, pr_state: &str) -> PathBuf {
    let dir = folder(name);
    project(&dir, &launchable(), &["0001", "0002", "0003", "0004"]);
    let ron = ron(1).replace(
        "    session:",
        &format!("    land: (to: PullRequest, pr_state: Some({pr_state:?})),\n    session:"),
    );
    write(&dir, "shuyi-crew.ron", &ron);
    write(
        &dir,
        "prs.cfg",
        "[pr]\n\tt2337 = merged\n\tt4063 = merged\n\tt2340 = merged\n",
    );
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "by pull request"]);
    let origin = dir.with_file_name(format!("{name}-origin.git"));
    let _ = fs::remove_dir_all(&origin);
    let origin_text = origin.to_string_lossy().into_owned();
    git(&dir, &["init", "--quiet", "--bare", &origin_text]);
    git(&dir, &["remote", "add", "origin", &origin_text]);
    for (item, past) in [("2337", false), ("4063", false), ("2340", true)] {
        let branch = format!("t{item}");
        let worktree = dir.with_file_name(format!("{name}-{item}"));
        let _ = fs::remove_dir_all(&worktree);
        let at = worktree.to_string_lossy().into_owned();
        git(&dir, &["worktree", "add", "--quiet", "-b", &branch, &at]);
        write(&worktree, &format!("{item}.txt"), "work\n");
        git(&worktree, &["add", "."]);
        git(&worktree, &["commit", "--quiet", "-m", "work"]);
        ok(&worktree, &["journal", "start", item]);
        git(&worktree, &["push", "--quiet", "origin", &branch]);
        // Its pull request merges.
        git(
            &dir,
            &["merge", "--quiet", "--no-ff", "-m", "merge", &branch],
        );
        if past {
            write(&worktree, &format!("{item}.txt"), "more work\n");
            git(&worktree, &["commit", "--quiet", "-am", "more work"]);
            git(&worktree, &["push", "--quiet", "origin", &branch]);
        }
        if item == "2337" {
            acked(&worktree, &["claim", "2337.txt"]);
        }
    }
    git(&dir, &["push", "--quiet", "origin", "main"]);
    git(&dir, &["fetch", "--quiet", "origin"]);
    dir
}

/// The `finish landed` events, each its item and why.
fn landed_finishes(dir: &Path) -> Vec<(String, String)> {
    events(dir)
        .into_iter()
        .filter(|e| e["kind"] == "finish" && e["outcome"] == "landed")
        .map(|e| {
            let field = |k: &str| e[k].as_str().unwrap_or_default().to_owned();
            (field("item"), field("why"))
        })
        .collect()
}

/// The items `status --json` lists running.
fn running_in_status(dir: &Path) -> Vec<String> {
    let out = ok(dir, &["status", "--json", "--agents", "3"]);
    let value: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    let mut items: Vec<String> = value["running"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["item"].as_str().map(str::to_owned))
        .collect();
    items.sort();
    items
}

/// The record's stale runs in small: the two merged at their tips are
/// closed as landed, once, naming their pull requests, and hold no slot;
/// the one past its merged tip stays a run. On a `main` without ticket
/// 0183 all three count, and `--agents 3` starts nothing.
#[test]
fn a_run_whose_pull_request_merged_at_its_tip_holds_no_slot() {
    let pr_state = "git config --file prs.cfg pr.{branch}";
    let dir = stale_runs("merged-runs", pr_state);
    // An old journal may hold one run as two starts: one finish ends both.
    let twice = json!({"kind": "start", "item": "4063", "branch": "t4063",
                       "worktree": dir.with_file_name("merged-runs-4063").to_string_lossy()});
    journal(&dir, 900, &twice);
    let said = acked(
        &dir,
        &[
            "course",
            "0001-0004",
            "--harness",
            "claude-code",
            "--agents",
            "3",
        ],
    );
    let first = step_answer(said.lines().last().unwrap_or_default());
    assert_eq!(items_of(&first["launches"]), ["0001", "0002"], "{first}");
    let mut finished = landed_finishes(&dir);
    finished.sort();
    let items: Vec<&str> = finished.iter().map(|(i, _)| i.as_str()).collect();
    assert_eq!(items, ["2337", "4063"], "{finished:?}");
    for (item, why) in &finished {
        assert!(why.contains(&format!("pull request of `t{item}`")), "{why}");
        assert!(why.contains("tip"), "{why}");
    }
    let notes = first["notes"].to_string();
    assert!(!notes.contains("wasn't closed"), "{notes}");
    // `step` and `status` right after write nothing more.
    step(&dir, &["--agents", "3"]);
    assert_eq!(running_in_status(&dir), ["0001", "0002", "2340"]);
    assert_eq!(landed_finishes(&dir).len(), 2);
}

/// A new run that changes a file a closed merged run's worktree changes
/// too pairs with it for no `overlap` or `conflict`; with the run still
/// running past its merged tip, it does.
#[test]
fn a_closed_merged_run_pairs_with_no_new_run() {
    let dir = stale_runs("merged-pairs", "git config --file prs.cfg pr.{branch}");
    let answer = step(&dir, &["--agents", "3"]);
    let worktree = PathBuf::from(
        answer["launches"][0]["worktree"]
            .as_str()
            .unwrap_or_default(),
    );
    assert_eq!(landed_finishes(&dir).len(), 2, "{answer}");
    fs::create_dir_all(worktree.join("src")).unwrap_or_else(|e| panic!("{e}"));
    write(&worktree, "src/shared.rs", "new run\n");
    for item in ["2337", "2340"] {
        let stale = dir.with_file_name(format!("merged-pairs-{item}"));
        fs::create_dir_all(stale.join("src")).unwrap_or_else(|e| panic!("{e}"));
        write(&stale, "src/shared.rs", "stale run\n");
    }
    let out = crew(&dir, &["watch", "--once"]);
    assert!(out.status.success(), "{out:?}");
    let paired: Vec<Value> = events(&dir)
        .into_iter()
        .filter(|e| e["kind"] == "overlap" || e["kind"] == "conflict")
        .collect();
    let with = |branch: &str| paired.iter().any(|e| e["a"] == branch || e["b"] == branch);
    assert!(with("t2340"), "the running one pairs: {paired:?}");
    assert!(!with("t2337"), "{paired:?}");
    assert!(!with("t4063"), "{paired:?}");
}

/// A run whose branch moves while its pull request is read is at work: the
/// tip that merged is no longer its tip, so it isn't closed. The look
/// itself moves `t2337` here, as a commit of its worker would.
#[test]
fn a_run_that_commits_during_the_look_stays_a_run() {
    let look = "git update-ref refs/heads/t2337 refs/heads/t2340 && \
                git config --file prs.cfg pr.{branch}";
    let dir = stale_runs("merged-moving", look);
    let answer = step(&dir, &["--agents", "3"]);
    let finished: Vec<String> = landed_finishes(&dir).into_iter().map(|(i, _)| i).collect();
    assert_eq!(finished, ["4063"], "{answer}");
}

/// A `land.pr_state` that fails is one note, and the count is today's:
/// every run still counts, and none is closed.
#[test]
fn a_pull_request_read_that_fails_is_one_note_and_the_count_stands() {
    let dir = stale_runs("merged-unread", &ignoring("exit 1", "{branch}"));
    let answer = step(&dir, &["--agents", "3"]);
    assert_eq!(
        items_of(&answer["launches"]),
        Vec::<String>::new(),
        "{answer}"
    );
    let notes: Vec<&str> = answer["notes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .filter(|n| n.contains("pull requests merged wasn't read"))
        .collect();
    assert_eq!(notes.len(), 1, "{answer}");
    assert!(notes[0].contains("2 more"), "{answer}");
    assert_eq!(landed_finishes(&dir), Vec::<(String, String)>::new());
}

// ---- A merge before the start closes no run (0215) ------------------------

/// The stand-in `gh` of a project, at its root.
/// Merges `t0001-x` into `main` with a merge commit made at `at` (git's
/// date), and pushes both.
fn merge_at(dir: &Path, at: &str) {
    let out = Command::new("git")
        .args(["merge", "--quiet", "--no-ff", "-m", "merge", "t0001-x"])
        .current_dir(dir)
        .env("GIT_COMMITTER_DATE", at)
        .env("GIT_AUTHOR_DATE", at)
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(out.status.success(), "{out:?}");
    git(dir, &["push", "--quiet", "origin", "main", "t0001-x"]);
}

/// When the ticket's own pull request merged: long before any start.
const EARLIER: &str = "2026-01-02T03:04:05Z";

/// GitHub's pull requests, when the project is there: `#1` merged
/// [`EARLIER`] at `first`, and `#2` merged at `second`, its commit and time.
fn gh_lists(dir: &Path, first: &str, second: Option<(&str, &str)>) {
    let pr = |n: u32, oid: &str, at: &str| {
        on_github::merged(on_github::pr(n, "t0001-x", oid, "0"), at, "0")
    };
    let mut list: Vec<Value> = second.iter().map(|(oid, at)| pr(2, oid, at)).collect();
    list.push(pr(1, first, EARLIER));
    on_github::has(dir, &list);
}

/// A project landing by pull request, by `gh` or by `land.pr_state`, whose
/// branch `t0001-x` first carried the ticket 0001 alone: its only pull
/// request merged [`EARLIER`], at its tip. A course has just started 0001
/// there: the project, and the run's worktree.
fn on_a_merged_branch(name: &str, gh: bool) -> (PathBuf, PathBuf) {
    let dir = folder(name);
    project(&dir, &launchable(), &["0001"]);
    let land = if gh {
        "land: (to: PullRequest)".to_owned()
    } else {
        format!(
            "land: (to: PullRequest, pr_state: Some({:?}))",
            ignoring("echo merged", "{branch}")
        )
    };
    let ron = ron(1).replace("    session:", &format!("    {land},\n    session:"));
    write(&dir, "shuyi-crew.ron", &ron);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "by pull request"]);
    // Only where `gh` is the read is `origin` on GitHub.
    let host = dir.with_file_name(format!("{name}-host"));
    let _ = fs::remove_dir_all(&host);
    let origin = host.join("r.git").to_string_lossy().replace('\\', "/");
    git(&dir, &["init", "--quiet", "--bare", &origin]);
    git(&dir, &["remote", "add", "origin", &origin]);
    if gh {
        on_github::origin(&dir, Path::new(&origin));
    }
    git(&dir, &["switch", "--quiet", "-c", "t0001-x"]);
    write(&dir, "ticket.md", "the ticket\n");
    git(&dir, &["add", "ticket.md"]);
    git(&dir, &["commit", "--quiet", "-m", "Ticket 0001"]);
    git(&dir, &["switch", "--quiet", "main"]);
    merge_at(&dir, EARLIER);
    if gh {
        on_github::gh(&dir);
        gh_lists(&dir, &git(&dir, &["rev-parse", "t0001-x"]), None);
    }
    let course = [
        "course",
        "0001",
        "--harness",
        "claude-code",
        "--agents",
        "2",
    ];
    let said = acked(&dir, &course);
    let first = step_answer(said.lines().last().unwrap_or_default());
    assert_eq!(items_of(&first["launches"]), ["0001"], "{first}");
    assert_eq!(first["launches"][0]["branch"], "t0001-x", "{first}");
    sessions(&dir, &["--handle", "0001=a1"]);
    let worktree = worktree_of(&dir, "0001");
    (dir, worktree)
}

/// Every call that counts the runs leaves 0001's open, its slot held and
/// its worktree whole. Returns the last step's notes.
fn stays_a_run(dir: &Path, worktree: &Path) -> String {
    step(dir, &["--agents", "2"]);
    ok(dir, &["course", "--report"]);
    plan(dir, "2");
    assert_eq!(running_in_status(dir), ["0001"]);
    let again = step(dir, &["--agents", "2"]);
    assert_eq!(items_of(&again["removed"]), Vec::<String>::new(), "{again}");
    assert_eq!(items_of(&again["kept"]), Vec::<String>::new(), "{again}");
    assert_eq!(landed_finishes(dir), Vec::<(String, String)>::new());
    assert!(worktree.join(".git").is_file());
    let top = git(worktree, &["rev-parse", "--show-toplevel"]);
    assert!(top.ends_with(".worktrees/0001"), "{top}");
    again["notes"].to_string()
}

/// The incident of 2026-12-24, by both reads: the branch's only pull request
/// merged before the run started, at the tip it started at. On a `main`
/// without ticket 0215 the first step after the start closes the run and
/// removes its worktree. Once the run's own work merged, it is closed, once.
#[test]
fn a_merge_from_before_the_start_closes_no_run_and_its_own_does() {
    for (name, gh) in [("earlier-gh", true), ("earlier-state", false)] {
        let (dir, worktree) = on_a_merged_branch(name, gh);
        let first = git(&worktree, &["rev-parse", "HEAD"]);
        let notes = stays_a_run(&dir, &worktree);
        assert!(!notes.contains("can't be told"), "{notes}");

        // Its work, not merged yet; handed back, it waits for the merge.
        work(&worktree, "0001");
        stays_a_run(&dir, &worktree);
        ends(&dir, "0001", "ended-unfinished", &["--waits", "merge"]);
        let waits = step(&dir, &["--agents", "2"]);
        assert_eq!(items_of(&waits["waiting"]), ["0001"], "{name}: {waits}");
        assert_eq!(items_of(&waits["resume"]), Vec::<String>::new(), "{waits}");

        // Its own pull request merges.
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        merge_at(&dir, &format!("{now} +0000"));
        let tip = git(&worktree, &["rev-parse", "HEAD"]);
        if gh {
            gh_lists(&dir, &first, Some((&tip, "2099-01-01T00:00:00Z")));
        }
        let landed = step(&dir, &["--agents", "2"]);
        step(&dir, &["--agents", "2"]);
        let finished = landed_finishes(&dir);
        assert_eq!(finished.len(), 1, "{name}: {finished:?}");
        assert_eq!(finished[0].0, "0001");
        // Its session had ended, so its worktree goes with it.
        assert_eq!(items_of(&landed["removed"]), ["0001"], "{name}: {landed}");
    }
}

/// A worker that fast-forwards its merged branch to a newer `main` has done
/// nothing yet, though its tip is on `main`: git keeps no time for it, so
/// the run stays one, with a note that names the call to close it by hand.
#[test]
fn a_run_fast_forwarded_to_a_newer_main_is_not_closed() {
    for (name, gh) in [("forward-gh", true), ("forward-state", false)] {
        let (dir, worktree) = on_a_merged_branch(name, gh);
        write(&dir, "newer.txt", "another's work\n");
        git(&dir, &["add", "newer.txt"]);
        git(&dir, &["commit", "--quiet", "-m", "newer"]);
        git(&dir, &["push", "--quiet", "origin", "main"]);
        git(&worktree, &["merge", "--quiet", "--ff-only", "main"]);
        let notes = stays_a_run(&dir, &worktree);
        assert_eq!(notes.contains("can't be told"), !gh, "{name}: {notes}");
        assert_eq!(
            notes.contains("journal finish 0001 landed --start E"),
            !gh,
            "{notes}"
        );
    }
}

// ---- A merge of more than the local branch (0307) --------------------------

/// The reads and the merges a landing is proven by: by GitHub's answer alone
/// or with `land.pr_state`'s, of a squash or a merge commit.
const PROOFS: [(&str, bool, bool); 4] = [
    ("gh-squash", true, true),
    ("gh-merge", true, false),
    ("state-squash", false, true),
    ("state-merge", false, false),
];

/// A run of [`on_a_merged_branch`] that made a commit, pushed it and waits
/// for its merge: the project, the run's worktree, and a clone that stands
/// in for GitHub's own side, where its *Update branch* has added a merge of a
/// newer `main` to the branch, as its pull request #2.
fn updated_on_github(name: &str, gh: bool) -> (PathBuf, PathBuf, PathBuf) {
    updated_after(name, gh, &["--waits", "merge"])
}

/// [`updated_on_github`], the run's session ended with `flags`.
fn updated_after(name: &str, gh: bool, flags: &[&str]) -> (PathBuf, PathBuf, PathBuf) {
    let (dir, worktree) = on_a_merged_branch(name, gh);
    let origin = dir
        .with_file_name(format!("{name}-host"))
        .join("r.git")
        .to_string_lossy()
        .replace('\\', "/");
    if !gh {
        on_github::origin(&dir, Path::new(&origin));
        on_github::gh(&dir);
    }
    work(&worktree, "0001");
    git(&worktree, &["push", "--quiet", "origin", "t0001-x"]);
    ends(&dir, "0001", "ended-unfinished", flags);
    let host = dir.with_file_name(format!("{name}-github"));
    let _ = fs::remove_dir_all(&host);
    git(
        &dir,
        &["clone", "--quiet", &origin, &host.to_string_lossy()],
    );
    for (key, value) in [
        ("user.name", "GitHub"),
        ("user.email", "github@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        git(&host, &["config", key, value]);
    }
    git(&host, &["switch", "--quiet", "main"]);
    write(&host, "newer.txt", "another's work\n");
    git(&host, &["add", "newer.txt"]);
    git(&host, &["commit", "--quiet", "-m", "newer"]);
    git(&host, &["switch", "--quiet", "t0001-x"]);
    let update = ["merge", "--quiet", "--no-ff", "-m", "update", "main"];
    git(&host, &update);
    (dir, worktree, host)
}

/// GitHub merges #2 of [`updated_on_github`], squashed or not, and deletes
/// its branch. Returns the merged head, which the project lacks.
fn github_merges(dir: &Path, host: &Path, squash: bool) -> String {
    let head = git(host, &["rev-parse", "HEAD"]);
    git(host, &["switch", "--quiet", "main"]);
    if squash {
        git(host, &["merge", "--quiet", "--squash", "t0001-x"]);
        git(host, &["commit", "--quiet", "-m", "squashed"]);
    } else {
        let merge = ["merge", "--quiet", "--no-ff", "-m", "merged", "t0001-x"];
        git(host, &merge);
    }
    let kept = "t0001-x:refs/pull/2/head";
    let push = ["push", "--quiet", "origin", "main", kept, ":t0001-x"];
    git(host, &push);
    let first = git(dir, &["rev-parse", "main^2"]);
    gh_lists(dir, &first, Some((&head, "2099-01-01T00:00:00Z")));
    assert!(!has(dir, &head), "the project has the merged head already");
    head
}

/// Whether the project has the commit.
fn has(dir: &Path, commit: &str) -> bool {
    Command::new("git")
        .args(["cat-file", "-e", commit])
        .current_dir(dir)
        .output()
        .is_ok_and(|out| out.status.success())
}

/// A step's notes.
fn notes_of(step: &Value) -> String {
    step["notes"].to_string()
}

/// The report of 2026-12-31: GitHub added a merge of `main` to the branch
/// before it merged, and the local branch never got it. Nothing is missing,
/// so the run is closed, its head fetched where the merge didn't bring it,
/// and isn't offered again. On a `main` without ticket 0307 it is, as merged
/// "without the branch's tip", but by `land.pr_state` with a merge commit.
#[test]
fn a_run_behind_what_merged_is_landed() {
    for (proof, gh, squash) in PROOFS {
        let (dir, worktree, host) = updated_on_github(&format!("behind-{proof}"), gh);
        // A change not committed stays, and its worktree with it.
        if squash {
            write(&worktree, "src/0001.rs", "// not committed\n");
        }
        github_merges(&dir, &host, squash);
        let landed = step(&dir, &["--agents", "2"]);
        let finished = landed_finishes(&dir);
        assert_eq!(finished.len(), 1, "{proof}: {landed}");
        assert_eq!(items_of(&landed["resume"]), Vec::<String>::new());
        let notes = notes_of(&landed);
        assert!(!notes.contains("without the branch's tip"), "{notes}");
        let row = if squash { "kept" } else { "removed" };
        assert_eq!(items_of(&landed[row]), ["0001"], "{proof}: {landed}");
        assert_eq!(worktree.join("src/0001.rs").is_file(), squash, "{landed}");
    }
}

/// The same with a commit in the local branch that what merged lacks: that
/// one is work still to land, so the run stays open and is offered again,
/// with the warning.
#[test]
fn a_run_with_a_commit_the_merge_lacks_is_offered_again() {
    for (proof, gh, squash) in PROOFS {
        let (dir, worktree, host) = updated_on_github(&format!("lacks-{proof}"), gh);
        write(&worktree, "src/0001.rs", "// more\n");
        git(&worktree, &["commit", "--quiet", "-am", "more"]);
        github_merges(&dir, &host, squash);
        let answer = step(&dir, &["--agents", "2"]);
        assert_eq!(items_of(&answer["resume"]), ["0001"], "{proof}: {answer}");
        assert_eq!(landed_finishes(&dir).len(), 0, "{proof}: {answer}");
        let notes = notes_of(&answer);
        assert!(
            notes.contains("waits for a merge that won't come")
                && notes.contains("merged without the branch's tip"),
            "{proof}: {notes}"
        );
    }
}

/// A merged head that isn't to be had, and one nothing names, prove nothing
/// either way: the run waits on, isn't offered, and the note says why and
/// the call that closes it, which does.
#[test]
fn a_merge_that_cant_be_read_leaves_its_run_waiting() {
    for (name, gh) in [("unread-gh", true), ("unread-state", false)] {
        let (dir, worktree, host) = updated_on_github(name, gh);
        github_merges(&dir, &host, true);
        let first = git(&dir, &["rev-parse", "main^2"]);
        let gone = "ab".repeat(20);
        let second = (gone.as_str(), "2099-01-01T00:00:00Z");
        gh_lists(&dir, &first, Some(second));
        let answer = step(&dir, &["--agents", "2"]);
        assert_eq!(items_of(&answer["waiting"]), ["0001"], "{name}: {answer}");
        assert_eq!(items_of(&answer["resume"]), Vec::<String>::new());
        let notes = notes_of(&answer);
        let why = notes.contains("can't be read") && notes.contains(&gone);
        assert!(why, "{name}: {notes}");
        closes_by_its_note(&dir, &worktree, &notes);
    }

    // `land.pr_state` alone, its word with no commit: a guess no more.
    let dir = three_runs("unnamed-state");
    ends(&dir, "0001", "ended-unfinished", &["--waits", "merge"]);
    pr_is(&dir, "0001", "merged");
    let answer = step(&dir, &["--agents", "1"]);
    assert_eq!(items_of(&answer["waiting"]), ["0001"], "{answer}");
    assert_eq!(items_of(&answer["resume"]), Vec::<String>::new());
    let notes = notes_of(&answer);
    assert!(notes.contains("nothing names the commit"), "{notes}");
    closes_by_its_note(&dir, &worktree_of(&dir, "0001"), &notes);
}

/// An idle run that said nothing of a wait is withheld all the same while
/// what merged can't be read: in the step, and in every plan that reads no
/// pull request, as the stop hook's. Once it can be read, it is closed, or
/// offered again where it has a commit the merge lacks.
#[test]
fn an_idle_run_whose_merge_cant_be_read_is_withheld_too() {
    for (name, gh, more) in [
        ("idle-gh", true, false),
        ("idle-state", false, false),
        ("idle-more", true, true),
    ] {
        let (dir, worktree, host) = updated_after(name, gh, &[]);
        if more {
            write(&worktree, "src/0001.rs", "// more\n");
            git(&worktree, &["commit", "--quiet", "-am", "more"]);
        }
        let head = github_merges(&dir, &host, true);
        let first = git(&dir, &["rev-parse", "main^2"]);
        let at = "2099-01-01T00:00:00Z";
        gh_lists(&dir, &first, Some((&"ab".repeat(20), at)));
        let finishes = count(&dir, "finish");
        for _ in 0..2 {
            let answer = step(&dir, &["--agents", "2"]);
            assert_eq!(items_of(&answer["resume"]), Vec::<String>::new());
            assert_eq!(items_of(&answer["waiting"]), ["0001"], "{name}: {answer}");
            let notes = notes_of(&answer);
            assert!(notes.contains("nor offered again"), "{name}: {notes}");
        }
        assert_eq!(count(&dir, "finish"), finishes + 1, "{name}: said once");
        let stop = stop_hook(&dir, false);
        assert!(!stop.contains("0001"), "{name}: {stop}");

        gh_lists(&dir, &first, Some((&head, at)));
        let answer = step(&dir, &["--agents", "2"]);
        let landed = landed_finishes(&dir).len();
        let resumed = items_of(&answer["resume"]).len();
        let (no, yes) = (usize::from(!more), usize::from(more));
        assert_eq!((landed, resumed), (no, yes), "{name}: {answer}");
    }
}

/// The call `notes` names closes the one run they are of.
fn closes_by_its_note(dir: &Path, worktree: &Path, notes: &str) {
    assert!(!notes.contains("without the branch's tip"), "{notes}");
    assert_eq!(landed_finishes(dir).len(), 0, "{notes}");
    let call = notes
        .split("`shuyi-crew ")
        .find_map(|part| part.split_once("` closes it"))
        .map_or_else(|| panic!("no call in {notes}"), |(call, _)| call);
    ok(worktree, &call.split(' ').collect::<Vec<_>>());
    assert_eq!(landed_finishes(dir).len(), 1, "{notes}");
}

/// A run that has made no commit yet is behind nearly any merge of its
/// branch: one that merged since it started closes it only at its very tip.
#[test]
fn a_run_that_made_nothing_is_not_closed_by_a_newer_merge() {
    for (name, gh) in [("nothing-gh", true), ("nothing-state", false)] {
        let dir = stale_runs(name, "git config --file prs.cfg pr.{branch}");
        if gh {
            let ron = fs::read_to_string(dir.join("shuyi-crew.ron"))
                .unwrap_or_else(|e| panic!("{e}"))
                .replace(
                    ", pr_state: Some(\"git config --file prs.cfg pr.{branch}\")",
                    "",
                );
            assert!(!ron.contains("pr_state"), "{ron}");
            write(&dir, "shuyi-crew.ron", &ron);
            let origin = dir.with_file_name(format!("{name}-origin.git"));
            on_github::origin(&dir, &origin);
            on_github::gh(&dir);
        }
        // Two more, each started at the work it found: one's pull request
        // merges there, the other's once another clone pushed to it.
        let mut rows = Vec::new();
        for (item, newer) in [("5000", false), ("5001", true)] {
            let branch = format!("t{item}");
            let at = dir.with_file_name(format!("{name}-{item}"));
            let _ = fs::remove_dir_all(&at);
            git(
                &dir,
                &[
                    "worktree",
                    "add",
                    "--quiet",
                    "-b",
                    &branch,
                    &at.to_string_lossy(),
                ],
            );
            write(&at, &format!("{item}.txt"), "work\n");
            git(&at, &["add", "."]);
            git(&at, &["commit", "--quiet", "-m", "work"]);
            ok(&at, &["journal", "start", item]);
            let mut head = git(&at, &["rev-parse", "HEAD"]);
            if newer {
                let tree = format!("{head}^{{tree}}");
                let commit = ["commit-tree", &tree, "-p", &head, "-m", "another's"];
                head = git(&dir, &commit);
            }
            git(&dir, &["merge", "--quiet", "--no-ff", "-m", "merge", &head]);
            let key = format!("pr.{branch}");
            git(&dir, &["config", "--file", "prs.cfg", &key, "merged"]);
            let number = item.parse().unwrap_or_default();
            let pr = on_github::pr(number, &branch, &head, "0");
            rows.push(on_github::merged(pr, "2099-01-01T00:00:00Z", "0"));
        }
        git(&dir, &["push", "--quiet", "origin", "main"]);
        git(&dir, &["fetch", "--quiet", "origin"]);
        if gh {
            on_github::has(&dir, &rows);
        }
        let running = running_in_status(&dir);
        let landed: Vec<String> = landed_finishes(&dir).into_iter().map(|(i, _)| i).collect();
        assert!(landed.contains(&"5000".to_owned()), "{name}: {landed:?}");
        assert!(!landed.contains(&"5001".to_owned()), "{name}: {landed:?}");
        assert!(running.contains(&"5001".to_owned()), "{name}: {running:?}");
    }
}

/// A pull request updated on GitHub and then closed unmerged has the run's
/// work all the same: its wait is over, and it is offered again.
#[test]
fn an_updated_pull_request_closed_unmerged_ends_the_wait() {
    let (dir, _, host) = updated_on_github("updated-closed", true);
    git(&host, &["push", "--quiet", "origin", "t0001-x"]);
    let head = git(&host, &["rev-parse", "HEAD"]);
    let pr = on_github::pr(2, "t0001-x", &head, "0");
    on_github::has(&dir, &[on_github::closed(pr, "2099-01-01T00:00:00Z")]);
    let answer = step(&dir, &["--agents", "2"]);
    assert_eq!(items_of(&answer["resume"]), ["0001"], "{answer}");
    let notes = notes_of(&answer);
    assert!(notes.contains("pull/2 closed unmerged"), "{notes}");
    assert_eq!(landed_finishes(&dir).len(), 0, "{answer}");
}

/// The end report's first line.
fn outcome_line(dir: &Path) -> String {
    let report = ok(dir, &["course", "--report"]);
    report.lines().next().unwrap_or_default().to_owned()
}

/// A checkout behind the main its items landed on still lists them, and
/// the report counts them landed, never ready to run (ticket 0182).
#[test]
fn the_end_report_counts_a_landed_item_still_listed_as_landed() {
    let dir = folder("landed-report");
    project(&dir, &launchable(), &["0001", "0002"]);
    acked(&dir, &["course", "0001,0002"]);
    for id in ["0001", "0002"] {
        ok(&dir, &["journal", "start", id]);
        ok(&dir, &["journal", "finish", id, "landed"]);
    }
    let first = outcome_line(&dir);
    assert!(first.starts_with("Landed 2 of 2 items"), "{first}");
    assert!(first.ends_with("nothing is left open."), "{first}");
    let report = ok(&dir, &["course", "--report"]);
    assert!(!report.contains("ready to run"), "{report}");
}

/// A landed item started again by hand is open: worked on, then planned as
/// any started item once its session ended (ticket 0182). Another run's
/// late end doesn't undo a landing.
#[test]
fn a_landed_item_started_again_by_hand_is_planned_again() {
    let dir = folder("landed-again");
    project(&dir, &launchable(), &["0001", "0002"]);
    acked(&dir, &["course", "0001,0002"]);
    ok(&dir, &["journal", "start", "0001"]);
    ok(&dir, &["journal", "finish", "0001", "landed"]);
    assert_eq!(plan(&dir, "2")["run"], json!(["0002"]));
    let first = outcome_line(&dir);
    assert!(
        first.starts_with("Landed 1 of 2") && first.ends_with("open: 1 are ready to run."),
        "{first}"
    );

    ok(&dir, &["journal", "start", "0001"]);
    let first = outcome_line(&dir);
    assert!(
        first.starts_with("Landed 0 of 2")
            && first.ends_with("open: 1 are being worked on, 1 are ready to run."),
        "{first}"
    );
    ok(&dir, &["journal", "finish", "0001", "ended-unfinished"]);
    assert_eq!(plan(&dir, "2")["run"], json!(["0001", "0002"]));

    ok(&dir, &["journal", "finish", "0001", "landed"]);
    let n = u32::try_from(events(&dir).len()).unwrap_or(0);
    let stale = json!({"kind": "finish", "item": "0001", "outcome": "abandoned", "branch": "old"});
    journal(&dir, n + 1, &stale);
    assert_eq!(plan(&dir, "2")["run"], json!(["0002"]));
}

// ---- A course's plan reads only the course (0192) -------------------------

/// Makes `dir`'s `footprint` and `conflicts` commands log each call, a line
/// each, to `.git/calls.log`. The first `footprint` call also appends
/// `.git/late.jsonl` to the journal, when a test writes one: an event of
/// another run, journaled while the project's commands run.
fn logged(dir: &Path) {
    let (log, late, journal, empty, then) = if cfg!(windows) {
        (
            r".git\calls.log",
            r".git\late.jsonl",
            r".git\shuyi-crew\journal.jsonl",
            "type nul",
            "&",
        )
    } else {
        (
            ".git/calls.log",
            ".git/late.jsonl",
            ".git/shuyi-crew/journal.jsonl",
            ":",
            ";",
        )
    };
    let footprint = [
        format!(">>{log} echo footprint {{id}}"),
        format!("{}>>{journal}", print_file(".git/late.jsonl")),
        format!("{empty}>{late}"),
        print_file("fp/{id}.json"),
    ]
    .join(then);
    let conflicts = [
        format!(">>{log} echo conflicts {{ids}}"),
        print_file("conflicts.json"),
    ]
    .join(then);
    let ron = ron(1)
        .replace(
            &format!("{:?}", print_file("fp/{id}.json")),
            &format!("{footprint:?}"),
        )
        .replace(
            &format!("{:?}", ignoring(&print_file("conflicts.json"), "{ids}")),
            &format!("{conflicts:?}"),
        );
    write(dir, "shuyi-crew.ron", &ron);
    write(dir, ".git/late.jsonl", "");
    write(dir, ".git/calls.log", "");
}

/// The calls logged since the last look, each command's in order.
fn calls(dir: &Path) -> Vec<String> {
    let log = fs::read_to_string(dir.join(".git/calls.log")).unwrap_or_else(|e| panic!("{e}"));
    write(dir, ".git/calls.log", "");
    log.lines().map(|l| l.trim().to_owned()).collect()
}

/// A project of the three items of a course and `off` ready items off it,
/// every one launchable, its calls logged.
fn beside(name: &str, off: usize) -> PathBuf {
    let dir = folder(name);
    let ids: Vec<String> = (1..=3 + off).map(|n| format!("{n:04}")).collect();
    let graph: Vec<Value> = ids
        .iter()
        .map(|id| {
            json!({"id": id, "title": format!("item {id}"), "branch": format!("t{id}-x"),
                   "model": "opus-5.5 / gpt-6.1-sol", "effort": "high"})
        })
        .collect();
    let ready: Vec<&str> = ids.iter().map(String::as_str).collect();
    project(&dir, &json!({"items": graph}), &ready);
    logged(&dir);
    git(&dir, &["commit", "--quiet", "-am", "logged"]);
    dir
}

/// The guard: what a course's calls ask of the project's `footprint` and
/// `conflicts` doesn't grow with the ready items off the course. It counts
/// calls, never seconds.
#[test]
fn a_courses_calls_read_the_same_footprints_whatever_is_ready_off_it() {
    let asked = |name: &str, off: usize| {
        let dir = beside(name, off);
        let mut asked = Vec::new();
        acked(&dir, &["course", "0001,0002"]);
        asked.push(("course", calls(&dir)));
        acked(&dir, &["course", "--add", "0003"]);
        asked.push(("course --add", calls(&dir)));
        ok(&dir, &["plan"]);
        asked.push(("plan", calls(&dir)));
        ok(&dir, &["status"]);
        asked.push(("status", calls(&dir)));
        let step = step(&dir, &["--agents", "1"]);
        assert_eq!(items_of(&step["launches"]), ["0001"], "{step}");
        asked.push(("step", calls(&dir)));
        asked
    };
    let few = asked("few-off", 10);
    assert_eq!(few, asked("many-off", 200));
    let read = |ids: &[&str]| {
        let mut lines: Vec<String> = ids.iter().map(|id| format!("footprint {id}")).collect();
        lines.push(format!("conflicts {}", ids.join(" ")));
        lines
    };
    for (call, lines) in &few {
        let ids: &[&str] = if *call == "course" {
            &["0001", "0002"]
        } else {
            &["0001", "0002", "0003"]
        };
        assert_eq!(*lines, read(ids), "{call}");
    }
}

/// With `--fill`, and with no course, every ready item is read, as before.
#[test]
fn a_filling_course_and_no_course_read_every_ready_item() {
    let dir = beside("fill-reads-all", 2);
    let all = "conflicts 0001 0002 0003 0004 0005";
    ok(&dir, &["plan"]);
    let none = calls(&dir);
    assert_eq!(none.len(), 6, "{none:?}");
    assert_eq!(none[5], all);
    acked(&dir, &["course", "0001", "--fill"]);
    calls(&dir);
    // Two slots, so a machine with few cores plans the same.
    assert_eq!(runs(&plan(&dir, "2")), ["0001", "0002"]);
    assert_eq!(calls(&dir), none);
}

/// A ready item off the course is listed `off-course` though its
/// `footprint` would fail, with no warning, beside its title in `status`'
/// pane; a course item whose own fails is held, and `plan` doesn't fail.
#[test]
fn an_off_course_item_with_no_footprint_is_held_off_course_unwarned() {
    let dir = beside("off-unread", 1);
    fs::remove_file(dir.join("fp/0004.json")).unwrap_or_else(|e| panic!("{e}"));
    acked(&dir, &["course", "0001"]);
    let out = crew(&dir, &["plan", "--json", "--agents", "4"]);
    assert!(out.status.success(), "{out:?}");
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(!said.contains("0004"), "{said}");
    let p: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(runs(&p), ["0001"]);
    assert_eq!(code(&p, "0004"), "off-course");
    let pane = fs::read_to_string(dir.join(".git/shuyi-crew/pane/plan.json"))
        .unwrap_or_else(|e| panic!("{e}"));
    let pane: Value = serde_json::from_str(&pane).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(pane["titles"]["0004"], "item 0004", "{pane}");

    fs::remove_file(dir.join("fp/0001.json")).unwrap_or_else(|e| panic!("{e}"));
    let p = plan(&dir, "4");
    assert_eq!(runs(&p), Vec::<String>::new());
    let held = p["held"].as_array().map_or_default(Vec::clone);
    assert!(
        held.iter()
            .any(|h| h["item"] == "0001" && h["why"]["code"] == "no-footprint"),
        "{p}"
    );
    assert_eq!(code(&p, "0002"), "off-course");
}

/// A live run's item off the course keeps its footprint, so the course's
/// items are held apart from it, also when it starts while the project's
/// commands run: the second read of the store sees it.
#[test]
fn a_live_run_off_the_course_keeps_its_footprint_even_one_started_meanwhile() {
    let dir = beside("live-off", 5);
    let schema = json!({
        "paths": [],
        "resources": [{"id": "schema", "kind": "Exclusive", "reasons": ["named"]}],
    });
    for id in ["0001", "0008"] {
        write(&dir, &format!("fp/{id}.json"), &schema.to_string());
    }
    acked(&dir, &["course", "0001,0002"]);
    assert_eq!(runs(&plan(&dir, "4")), ["0001", "0002"]);
    calls(&dir);

    let n = events(&dir).len() + 1;
    let start = json!({"v": 1, "id": format!("E{n}"), "at": 1, "branch": "t0008-x",
                       "head": "h1", "kind": "start", "item": "0008",
                       "worktree": dir.to_string_lossy()});
    write(&dir, ".git/late.jsonl", &format!("{start}\n"));
    let meanwhile = plan(&dir, "4");
    assert_eq!(
        calls(&dir),
        [
            "footprint 0001",
            "footprint 0002",
            "conflicts 0001 0002",
            "footprint 0008",
            "conflicts 0001 0002 0008",
        ]
    );
    // And as any later plan reads it, its start in the first read.
    let after = plan(&dir, "4");
    assert_eq!(meanwhile, after);
    assert_eq!(runs(&after), ["0002"]);
    assert_eq!(code(&after, "0001"), "exclusive");
    assert_eq!(
        calls(&dir),
        [
            "footprint 0001",
            "footprint 0002",
            "footprint 0008",
            "conflicts 0001 0002 0008",
        ]
    );
}

// ---- A run that only waits takes no slot (0195) ---------------------------

/// A project landing by pull request, six items ready, 0001 and 0004 both
/// writing the exclusive resource `schema`; a course of them with
/// `--agents 3` (the fewest slots a CI runner has), whose first step
/// started 0001, 0002 and 0003, a worker's handle on each. `prs.cfg` says
/// each pull request open, and 0001's push holds the land lock on `origin`.
fn three_runs(name: &str) -> PathBuf {
    let dir = folder(name);
    let ids = ["0001", "0002", "0003", "0004", "0005", "0006"];
    let items: Vec<Value> = ids
        .iter()
        .map(|id| {
            json!({"id": id, "title": id, "branch": format!("t{id}-x"),
                   "model": "opus-5.5 / gpt-6.1-sol", "effort": "high"})
        })
        .collect();
    project(&dir, &json!({ "items": items }), &ids);
    for id in ["0001", "0004"] {
        let fp = json!({
            "paths": [{"path": format!("src/{id}.rs"), "planned": false, "reasons": []}],
            "resources": [{"id": "schema", "kind": "Exclusive", "reasons": []}],
        });
        write(&dir, &format!("fp/{id}.json"), &fp.to_string());
    }
    let ron = ron(1).replace(
        "    session:",
        "    land: (to: PullRequest, pr_state: Some(\"git config --file prs.cfg \
         pr.{branch}\")),\n    session:",
    );
    write(&dir, "shuyi-crew.ron", &ron);
    for id in ids {
        pr_is(&dir, id, "open");
    }
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "by pull request"]);
    let origin = dir.with_file_name(format!("{name}-origin.git"));
    let _ = fs::remove_dir_all(&origin);
    let origin = origin.to_string_lossy().into_owned();
    git(&dir, &["init", "--quiet", "--bare", &origin]);
    git(&dir, &["remote", "add", "origin", &origin]);
    git(&dir, &["push", "--quiet", "origin", "main"]);
    let course = [
        "course",
        "0001-0006",
        "--harness",
        "claude-code",
        "--agents",
        "3",
    ];
    let said = acked(&dir, &course);
    let first = step_answer(said.lines().last().unwrap_or_default());
    assert_eq!(items_of(&first["launches"]), ["0001", "0002", "0003"]);
    for id in ["0001", "0002", "0003"] {
        work(&worktree_of(&dir, id), id);
        sessions(&dir, &["--handle", &format!("{id}=a{id}")]);
    }
    git(
        &worktree_of(&dir, "0001"),
        &["push", "--quiet", "origin", "HEAD"],
    );
    hold_lock(&dir, "0001");
    dir
}

fn worktree_of(dir: &Path, item: &str) -> PathBuf {
    dir.join(".worktrees").join(item)
}

/// The land lock on `origin` as `item`'s `land` leaves it once it pushed.
fn hold_lock(dir: &Path, item: &str) {
    let rev = |rev: &str| git(&worktree_of(dir, item), &["rev-parse", rev]);
    let message = format!(
        "Land refs/shuyi-crew/land\n\nItem: {item}\nBranch: t{item}-x\nMain: main\nHost: h\n\
         Pid: 1\nStarted: 1\nState: pushed\nBase: {}\nHead: {}\nTree: {}\n",
        rev("HEAD~1"),
        rev("HEAD"),
        rev("HEAD^{tree}"),
    );
    let commit = git(dir, &["commit-tree", "HEAD^{tree}", "-m", &message]);
    let push = format!("{commit}:refs/shuyi-crew/land");
    git(dir, &["push", "--quiet", "--force", "origin", &push]);
}

fn free_lock(dir: &Path) {
    git(dir, &["push", "--quiet", "origin", ":refs/shuyi-crew/land"]);
}

/// The next event, journaled as a run on `item`'s branch would.
fn next_event(dir: &Path, item: &str, kind: &Value) {
    let mut kind = kind.clone();
    kind["branch"] = json!(format!("t{item}-x"));
    let n = u32::try_from(events(dir).len() + 1).unwrap_or_else(|e| panic!("{e}"));
    journal(dir, n, &kind);
}

/// `item`'s `land` queued behind 0001.
fn queue(dir: &Path, item: &str) {
    let queued = json!({"kind": "land-queued", "item": item, "behind": "0001",
                        "behind_branch": "t0001-x", "attempt": null});
    next_event(dir, item, &queued);
}

/// `item`'s session ends `outcome`, with `flags`.
fn ends(dir: &Path, item: &str, outcome: &str, flags: &[&str]) {
    let mut all = vec!["journal", "finish", item, outcome];
    all.extend(flags);
    ok(&worktree_of(dir, item), &all);
}

/// What `prs.cfg` says of `item`'s pull request.
fn pr_is(dir: &Path, item: &str, state: &str) {
    let key = format!("pr.t{item}-x");
    git(dir, &["config", "--file", "prs.cfg", &key, state]);
}

/// The step after 0001 ended waiting for its merge and 0002 for the lock,
/// 0003 at work, under a cap of 3: two new items start, and nothing is to
/// resume. 0004 writes what 0001 holds, so it waits.
fn two_wait_and_two_start(dir: &Path) {
    let plan = plan(dir, "3");
    assert_eq!(code(&plan, "0004"), "exclusive", "{plan}");
    assert!(
        plan.to_string()
            .contains("apart from 0001: both write schema")
    );
    let answer = step(dir, &[]);
    assert_eq!(
        items_of(&answer["resume"]),
        Vec::<String>::new(),
        "{answer}"
    );
    assert_eq!(items_of(&answer["launches"]), ["0005", "0006"], "{answer}");
    let waiting = &answer["waiting"];
    assert_eq!(items_of(waiting), ["0001", "0002"], "{answer}");
    assert_eq!(waiting[0]["waits_for"], "merge", "{answer}");
    assert_eq!(waiting[0]["branch"], "t0001-x", "{answer}");
    assert_eq!(waiting[1]["waits_for"], "lock", "{answer}");
    assert_eq!(waiting[1]["lock"], "held", "{answer}");
    let by = waiting[1]["held_by"].as_str().unwrap_or_default();
    assert!(by.contains("0001 on `t0001-x`"), "{answer}");
    // Still so with the cap full, in one line of the prose.
    sessions(dir, &["--handle", "0005=a5", "--handle", "0006=a6"]);
    let prose = ok(dir, &["step", "--harness", "claude-code", "--prose"]);
    let line = prose
        .lines()
        .find(|l| l.starts_with("waiting"))
        .unwrap_or_else(|| panic!("{prose}"));
    assert!(line.contains("0001 for its pull request's merge"), "{line}");
    assert!(
        line.contains("0002 for the land lock, held by 0001"),
        "{line}"
    );
}

/// The guard: on a `main` without ticket 0195 both runs that wait are
/// `resume` rows, they fill the cap and nothing new starts.
#[test]
fn a_run_that_only_waits_takes_no_slot_and_is_not_offered() {
    let dir = three_runs("waits");
    ends(&dir, "0001", "ended-unfinished", &["--waits", "merge"]);
    queue(&dir, "0002");
    ends(&dir, "0002", "ended-unfinished", &["--waits", "lock"]);
    two_wait_and_two_start(&dir);
}

/// The same from the journal of the run that found it, whose `finish`
/// events have no `waits`: the merge is in words, the lock in the queue.
#[test]
fn an_older_journals_runs_that_wait_take_no_slot() {
    let dir = three_runs("waits-older");
    queue(&dir, "0002");
    ends(
        &dir,
        "0002",
        "ended-unfinished",
        &["--why", "0001 lands first"],
    );
    let why = "pushed for pull request #7, checks green: waits on its pull request's merge";
    ends(&dir, "0001", "ended-unfinished", &["--why", why]);
    assert!(events(&dir).iter().all(|e| e.get("waits").is_none()));
    two_wait_and_two_start(&dir);
}

/// `--waits` goes with `ended-unfinished` alone, and is one of two words.
#[test]
fn a_finish_waits_only_when_ended_unfinished() {
    let dir = three_runs("waits-refused");
    let before = events(&dir).len();
    for (outcome, waits) in [
        ("landed", "merge"),
        ("capped:context", "lock"),
        ("ended-unfinished", "user"),
    ] {
        let args = ["journal", "finish", "0001", outcome, "--waits", waits];
        let out = crew(&worktree_of(&dir, "0001"), &args);
        assert!(!out.status.success(), "{outcome} {waits}: {out:?}");
    }
    assert_eq!(events(&dir).len(), before);
}

/// The lock free, 0003 queued before 0002: one is offered, the first, ahead
/// of the new items, though `conflicts` holds the two apart; with it resumed
/// and its `land` not run yet, the second still waits; once it took the
/// lock, the second's turn comes. One a blocking problem holds is passed
/// over, and a look that fails leaves them waiting, with a note.
#[test]
fn the_first_in_the_locks_queue_is_offered_alone_and_first() {
    let dir = three_runs("waits-turn");
    for item in ["0003", "0002"] {
        queue(&dir, item);
        ends(&dir, item, "ended-unfinished", &["--waits", "lock"]);
    }
    let apart = json!({"pairs": [{"a": "0002", "b": "0003", "together": false, "trusted": true,
                                  "score_permille": 900, "reasons": ["both"]}]});
    write(&dir, "conflicts.json", &apart.to_string());
    free_lock(&dir);

    let blocked = [
        "problem",
        "0003",
        "--kind",
        "env",
        "--what",
        "x",
        "--blocking",
    ];
    acked(&worktree_of(&dir, "0003"), &blocked);
    assert_eq!(plan(&dir, "2")["run"], json!(["0002"]));
    let problem = events(&dir)
        .into_iter()
        .rfind(|e| e["kind"] == "problem")
        .unwrap_or_default();
    let problem = problem["id"].as_str().unwrap_or_default().to_owned();
    acked(
        &dir,
        &["problem", "0003", "--resolve", &problem, "--why", "done"],
    );

    // No slot free: nobody's turn, and it is said.
    let full = step(&dir, &["--agents", "1"]);
    assert_eq!(items_of(&full["resume"]), Vec::<String>::new(), "{full}");
    assert_eq!(items_of(&full["waiting"]), ["0002", "0003"], "{full}");
    assert_eq!(full["waiting"][0]["lock"], "free", "{full}");

    let first = step(&dir, &["--agents", "2"]);
    assert_eq!(items_of(&first["resume"]), ["0003"], "{first}");
    assert_eq!(items_of(&first["launches"]), Vec::<String>::new());
    assert_eq!(items_of(&first["waiting"]), ["0002"], "{first}");

    sessions(&dir, &["--handle", "0003=a0003"]);
    let still = step(&dir, &["--agents", "2"]);
    assert_eq!(items_of(&still["resume"]), Vec::<String>::new(), "{still}");
    assert_eq!(items_of(&still["waiting"]), ["0002"], "{still}");

    let take = json!({"kind": "land-lock", "item": "0003", "lock": "ref", "action": "take",
                      "why": "taken"});
    next_event(&dir, "0003", &take);
    let second = step(&dir, &["--agents", "3"]);
    assert_eq!(items_of(&second["resume"]), ["0002"], "{second}");
    assert_eq!(items_of(&second["launches"]), Vec::<String>::new());

    git(&dir, &["remote", "set-url", "origin", "./no-such-origin"]);
    let unread = step(&dir, &["--agents", "3"]);
    assert_eq!(items_of(&unread["resume"]), Vec::<String>::new());
    assert_eq!(unread["waiting"][0]["lock"], "unread", "{unread}");
    let notes = unread["notes"].to_string();
    assert!(notes.contains("the land lock wasn't read"), "{unread}");
}

/// The lock held by the push of a run that itself says it waits for the
/// lock: only that run's next `land` can go on, so it is its turn.
#[test]
fn a_run_whose_own_push_holds_the_lock_is_offered() {
    let dir = three_runs("waits-own");
    for item in ["0002", "0001"] {
        queue(&dir, item);
        ends(&dir, item, "ended-unfinished", &["--waits", "lock"]);
    }
    let answer = step(&dir, &["--agents", "2"]);
    assert_eq!(items_of(&answer["resume"]), ["0001"], "{answer}");
    assert_eq!(items_of(&answer["waiting"]), ["0002"], "{answer}");
}

/// A pull request closed unmerged: its run has work again and is offered,
/// with a note; `land.pr_state` frees its lock too, so the run queued for
/// it has its turn. While the read fails, it waits on, with 0183's note.
#[test]
fn a_run_whose_pull_request_closed_unmerged_is_offered_again() {
    let dir = three_runs("waits-closed");
    ends(&dir, "0001", "ended-unfinished", &["--waits", "merge"]);
    pr_is(&dir, "0001", "gibberish");
    let unread = step(&dir, &["--agents", "1"]);
    assert_eq!(items_of(&unread["waiting"]), ["0001"], "{unread}");
    let notes = unread["notes"].to_string();
    assert!(
        notes.contains("pull requests merged wasn't read"),
        "{notes}"
    );

    queue(&dir, "0002");
    ends(&dir, "0002", "ended-unfinished", &["--waits", "lock"]);
    pr_is(&dir, "0001", "closed");
    let answer = step(&dir, &["--agents", "3"]);
    assert_eq!(items_of(&answer["resume"]), ["0002", "0001"], "{answer}");
    assert_eq!(items_of(&answer["waiting"]), Vec::<String>::new());
    let notes = answer["notes"].to_string();
    assert!(notes.contains("closed unmerged"), "{notes}");
}

/// The lock still held by the push of a run with no merge to come (its
/// worker was cut off; a pull request closed with its branch kept is the
/// same): that run is offered, though `conflicts` holds it apart from the
/// one queued behind it, which waits on.
#[test]
fn the_locks_owner_is_offered_though_a_queued_run_is_apart_from_it() {
    let dir = three_runs("waits-owner");
    queue(&dir, "0002");
    ends(&dir, "0002", "ended-unfinished", &["--waits", "lock"]);
    ends(&dir, "0001", "capped:context", &[]);
    let apart = json!({"pairs": [{"a": "0001", "b": "0002", "together": false, "trusted": true,
                                  "score_permille": 900, "reasons": ["both"]}]});
    write(&dir, "conflicts.json", &apart.to_string());
    // `status` offers it too, and lists it as no running run.
    let status = ok(&dir, &["status", "--json", "--agents", "2"]);
    let status: Value = serde_json::from_str(&status).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(items_of(&status["next_wave"]["run"]), ["0001"], "{status}");
    assert!(
        !items_of(&status["running"]).contains(&"0001".to_owned()),
        "{status}"
    );
    let answer = step(&dir, &["--agents", "2"]);
    assert_eq!(items_of(&answer["resume"]), ["0001"], "{answer}");
    assert_eq!(items_of(&answer["waiting"]), ["0002"], "{answer}");
    let report = ok(&dir, &["course", "--report"]);
    assert!(report.contains("1 are being worked on"), "{report}");
    assert!(report.contains("1 are done and wait to land"), "{report}");
}

/// Where the host runs the checks nobody waits for the land lock (ticket
/// 0211): each run that ended queued for it is to resume, all of them, the
/// first queued first and before any new item, whoever holds the lock and
/// though `conflicts` holds two apart; one past the slots is held by the
/// cap as any item, and no answer says a run waits for the lock.
#[test]
fn side_by_side_every_run_queued_for_the_lock_is_offered_at_once() {
    let dir = three_runs("side-by-side");
    let ron = fs::read_to_string(dir.join("shuyi-crew.ron")).unwrap_or_else(|e| panic!("{e}"));
    let ron = ron.replacen("to: PullRequest", "to: PullRequest, host_checks: true", 1);
    write(&dir, "shuyi-crew.ron", &ron);
    ends(&dir, "0001", "ended-unfinished", &["--waits", "merge"]);
    for item in ["0003", "0002"] {
        queue(&dir, item);
        ends(&dir, item, "ended-unfinished", &["--waits", "lock"]);
    }
    let apart = json!({"pairs": [{"a": "0002", "b": "0003", "together": false, "trusted": true,
                                  "score_permille": 900, "reasons": ["both"]}]});
    write(&dir, "conflicts.json", &apart.to_string());

    let one = plan(&dir, "1");
    assert_eq!(one["run"], json!(["0003"]), "{one}");
    assert_eq!(code(&one, "0002"), "cap", "{one}");

    for said in [
        ok(&dir, &["plan", "--agents", "1"]),
        ok(&dir, &["status", "--agents", "1"]),
        ok(&dir, &["course", "--report"]),
        ok(
            &dir,
            &[
                "step",
                "--harness",
                "claude-code",
                "--prose",
                "--agents",
                "1",
            ],
        ),
    ] {
        assert!(!said.contains("land lock"), "{said}");
    }

    let answer = step(&dir, &["--agents", "3"]);
    assert_eq!(items_of(&answer["resume"]), ["0003", "0002"], "{answer}");
    assert_eq!(items_of(&answer["launches"]), ["0005"], "{answer}");
    assert_eq!(items_of(&answer["waiting"]), ["0001"], "{answer}");
    let brief = answer["resume"][0]["brief"].as_str().unwrap_or_default();
    let brief = fs::read_to_string(brief).unwrap_or_else(|e| panic!("{e}"));
    assert!(brief.contains("side by side"), "{brief}");
}

/// A run of 0003 in another clone, known by the claim it refused, is one
/// with this clone's run of 0003: it gives no slot back, so with three at
/// work under a cap of 3 nothing starts.
#[test]
fn a_branch_with_claims_alone_of_a_started_item_gives_no_slot_back() {
    let dir = three_runs("waits-claims");
    let commit = git(&dir, &["rev-parse", "HEAD"]);
    let name = "refs/shuyi-crew/claims/res/r";
    git(
        &dir,
        &["push", "--quiet", "origin", &format!("{commit}:{name}")],
    );
    let refused = json!({"kind": "refused", "resources": ["r"], "holder_branch": "elsewhere",
                         "holder_item": "0003", "refs": [{"name": name, "commit": commit}]});
    next_event(&dir, "0002", &refused);
    let answer = step(&dir, &[]);
    assert_eq!(items_of(&answer["launches"]), Vec::<String>::new());
}

/// A run with work left is offered as before: capped, errored, or handed
/// back with neither wait, one that queued and then took the lock too.
#[test]
fn a_run_with_work_left_is_offered_again() {
    let dir = three_runs("waits-not");
    ends(&dir, "0001", "capped:context", &[]);
    ends(&dir, "0002", "errored:api", &[]);
    queue(&dir, "0003");
    let take = json!({"kind": "land-lock", "item": "0003", "lock": "ref", "action": "take",
                      "why": "taken"});
    next_event(&dir, "0003", &take);
    ends(
        &dir,
        "0003",
        "ended-unfinished",
        &["--why", "a check still fails"],
    );
    let answer = step(&dir, &[]);
    let resume = items_of(&answer["resume"]);
    assert_eq!(resume, ["0001", "0002", "0003"], "{answer}");
    assert_eq!(items_of(&answer["waiting"]), Vec::<String>::new());
}

/// Journals that something is owed to the user, due at `due`; its event.
fn owe(dir: &Path, what: &str, due: &str) -> String {
    let args = [
        "journal", "owe", "--what", what, "--to", "user", "--due", due,
    ];
    ok(dir, &args).trim().to_owned()
}

/// The events of the lines `answer`, a step's or a status's, says are owed.
fn owed_in(answer: &Value) -> Vec<(String, bool)> {
    answer["owed"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|o| {
            let id = o["id"].as_str().unwrap_or_default().to_owned();
            (id, o["is_due"] == true)
        })
        .collect()
}

fn status(dir: &Path) -> Value {
    let out = ok(dir, &["status", "--json"]);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

/// Ticket 0136, the incident of 2026-12-20: a conductor promised a report
/// for after its chat's compaction, and nothing told it when that came. Now
/// the hook, each later step and status, and the watcher do, until a
/// journal line closes it.
#[test]
fn a_promise_for_after_a_compaction_is_said_from_then_until_it_is_kept() {
    let dir = folder("owed-compaction");
    project(&dir, &launchable(), &["0001"]);
    let what = "report how conducting changed";
    let id = owe(&dir, what, "after-compaction");
    let none: [(String, bool); 0] = [];
    let first = step(&dir, &["--agents", "1"]);
    assert_eq!(items_of(&first["launches"]), ["0001"]);
    assert_eq!(owed_in(&first), none, "not due yet: {first}");
    assert_eq!(owed_in(&status(&dir)), [(id.clone(), false)]);

    let said = lifecycle_hook(&dir, "SessionStart", "compact");
    assert!(said.contains(what), "{said}");
    assert!(said.contains(&format!("journal owe --kept {id}")), "{said}");
    assert!(events(&dir).iter().any(|e| e["kind"] == "compacted"));
    // The stop hook holds no turn for it, on a harness it holds one on.
    let stop = harness_stop_hook(&dir, "codex", false);
    assert!(!stop.contains("compacted"), "{stop}");

    let watched = ok(
        &dir,
        &[
            "watch",
            "--until-event",
            "--after",
            &id,
            "--every",
            "1",
            "--harness",
            "claude-code",
            "--prose",
        ],
    );
    assert!(
        watched.contains("what it owes after that is due"),
        "{watched}"
    );
    assert!(
        watched.contains(&format!("owed to the user, due now: {what}")),
        "{watched}"
    );
    for _ in 0..2 {
        assert_eq!(owed_in(&step(&dir, &[])), [(id.clone(), true)]);
        assert_eq!(owed_in(&status(&dir)), [(id.clone(), true)]);
    }
    let text = ok(&dir, &["status"]);
    assert!(
        text.contains(&format!(
            "owed         {id} to user, due now, after-compaction: {what}"
        )),
        "{text}"
    );

    ok(&dir, &["journal", "owe", "--kept", &id]);
    assert_eq!(owed_in(&step(&dir, &[])), none);
    assert_eq!(owed_in(&status(&dir)), none);
}

/// Ticket 0136: a line for an item's landing is due in the first step after
/// it, one for the course's end once nothing is left to run, and the end
/// report has every open one under a heading of its own.
#[test]
fn promises_for_a_landing_and_for_the_end_come_due_there() {
    let dir = folder("owed-end");
    project(&dir, &launchable(), &["0001"]);
    acked(&dir, &["course", "0001,0002"]);
    // Known by the course alone: nothing of it is journaled yet.
    let landed = owe(&dir, "say what it changed", "after:0001");
    let end = owe(&dir, "sum up the day", "course-end");
    let first = step(&dir, &["--agents", "1"]);
    let worktree = first["launches"][0]["worktree"]
        .as_str()
        .unwrap_or_default();
    let none: [(String, bool); 0] = [];
    assert_eq!(owed_in(&first), none, "{first}");
    let compaction = owe(&dir, "report on it", "after-compaction");

    ok(
        Path::new(worktree),
        &["journal", "finish", "0001", "landed"],
    );
    ready_now(&dir, &["0002"]);
    let next = step(&dir, &["--agents", "1"]);
    assert_eq!(items_of(&next["launches"]), ["0002"], "{next}");
    assert_eq!(owed_in(&next), [(landed.clone(), true)], "{next}");

    let worktree = next["launches"][0]["worktree"].as_str().unwrap_or_default();
    ok(
        Path::new(worktree),
        &["journal", "finish", "0002", "landed"],
    );
    ready_now(&dir, &[]);
    let last = step(&dir, &["--agents", "1"]);
    assert_eq!(
        owed_in(&last),
        [(landed, true), (end, true), (compaction, false)],
        "nothing is left to run, so every open one is said: {last}"
    );
    let report = ok(&dir, &["course", "--report"]);
    let at = report
        .find("What was promised and isn't done yet:")
        .unwrap_or_else(|| panic!("{report}"));
    for what in ["say what it changed", "sum up the day", "report on it"] {
        assert!(
            report[at..].contains(&format!("- {what} (promised to you")),
            "{report}"
        );
    }
}

/// Runs `item` in `dir` as far as its report, which proposes `proposed`.
fn reports(dir: &Path, item: &str, proposed: &[&str]) {
    ok(dir, &["journal", "start", item]);
    let report = json!({
        "schema": "shuyi-crew/work-report/v1",
        "item": item,
        "failed": [], "skipped": [], "unverified": [], "outside_scope": [],
        "changed": [], "acceptance": [], "questions": [], "proposed": proposed,
        "subagents": {"total": 0, "most_at_once": 0},
        "problems": [],
    });
    let file = dir.with_extension("report.json");
    fs::write(&file, report.to_string()).unwrap_or_else(|e| panic!("{e}"));
    ok(dir, &["report", item, "--file", &file.to_string_lossy()]);
}

/// `item` lands, and the project lists `open` from then on, `ready` ready.
fn lands(dir: &Path, item: &str, open: &Value, ready: &[&str]) {
    ok(dir, &["journal", "finish", item, "landed"]);
    write(dir, "graph.json", &json!({ "items": open }).to_string());
    ready_now(dir, ready);
}

fn grown(dir: &Path) -> Vec<Value> {
    let of = |e: &Value| e["kind"] == "course-grown";
    events(dir).into_iter().filter(of).collect()
}

/// The end report's lines under `heading`.
fn under(report: &str, heading: &str) -> Vec<String> {
    report
        .lines()
        .skip_while(|l| *l != heading)
        .skip(1)
        .take_while(|l| l.starts_with("- "))
        .map(str::to_owned)
        .collect()
}

const TAKEN: &str = "Follow-ups the finished work left, taken on:";
const HELD: &str = "Follow-ups held:";
const IDEAS: &str = "Proposed, not ticketed, so nothing runs for them:";

/// Ticket 0055: a ticket a course item's worker wrote joins the course on
/// that item's landing, never before, with what it waits on, once.
#[test]
fn a_follow_up_joins_the_course_when_its_parent_lands_and_an_idea_does_not() {
    let dir = folder("grown");
    let before = json!({"items": [
        {"id": "0001", "title": "the mesh format"},
        {"id": "0005", "title": "tidy the format", "waits_for": ["0006"]},
        {"id": "0006", "title": "the format's test"},
    ]});
    project(&dir, &before, &["0001", "0006"]);
    acked(&dir, &["course", "0001"]);
    reports(
        &dir,
        "0001",
        &[
            "0005: tidy it",
            "a dark theme, some day",
            "0099 never written",
        ],
    );
    // Its report is in, its landing isn't.
    assert_eq!(code(&plan(&dir, "2"), "0006"), "off-course");
    assert_eq!(grown(&dir), Vec::<Value>::new());

    // Landed, and this checkout is behind: it still lists the parent.
    ok(&dir, &["journal", "finish", "0001", "landed"]);
    plan(&dir, "2");
    assert_eq!(grown(&dir), Vec::<Value>::new());

    let open = json!([before["items"][1], before["items"][2]]);
    write(&dir, "graph.json", &json!({ "items": open }).to_string());
    ready_now(&dir, &["0006"]);
    let p = plan(&dir, "2");
    assert_eq!(p["run"], json!(["0006"]), "its blocker first: {p}");
    assert_eq!(code(&p, "0005"), "blocked");
    let written = grown(&dir);
    assert_eq!(written.len(), 1, "{written:?}");
    assert_eq!(written[0]["from"], "0001");
    assert_eq!(
        written[0]["added"],
        json!([
            {"item": "0006", "generation": 1, "blocks": "0005"},
            {"item": "0005", "generation": 1},
        ])
    );
    assert_eq!(
        written[0]["unknown"],
        json!(["a dark theme, some day", "0099 never written"])
    );
    plan(&dir, "2");
    ok(&dir, &["status"]);
    assert_eq!(grown(&dir).len(), 1, "once for one parent");

    ok(&dir, &["journal", "start", "0006"]);
    lands(
        &dir,
        "0006",
        &json!([{"id": "0005", "title": "tidy the format"}]),
        &["0005"],
    );
    assert_eq!(plan(&dir, "2")["run"], json!(["0005"]), "a later wave");

    let report = ok(&dir, &["course", "--report"]);
    assert!(report.starts_with("Landed 2 of 3 items"), "{report}");
    assert_eq!(
        under(&report, TAKEN),
        ["- 0005 (tidy the format), from 0001: ready to run."]
    );
    assert_eq!(
        under(&report, IDEAS),
        [
            "- \"a dark theme, some day\", from 0001.",
            "- \"0099 never written\", from 0001."
        ]
    );
    assert!(!report.contains(HELD), "{report}");
    let status: Value =
        serde_json::from_str(&ok(&dir, &["status", "--json"])).unwrap_or_else(|e| panic!("{e}"));
    let rows = status["follow_ups"].as_array().cloned().unwrap_or_default();
    let kinds: Vec<&Value> = rows.iter().map(|r| &r["kind"]).collect();
    assert_eq!(kinds, ["taken", "idea", "idea"], "{status}");
    let said = ok(&dir, &["status"]);
    assert!(
        said.contains("follow-up    taken on: 0005 (tidy the format), from 0001"),
        "{said}"
    );
}

/// Ticket 0248: a follow-up planned for another milestone than the goal's
/// items stays off the course, is said, and joins once the user adds it.
#[test]
fn a_follow_up_for_a_later_release_stays_off_the_course_until_added() {
    let dir = folder("grown-later");
    let first = json!({"items": [
        {"id": "0001", "title": "the mesh format", "milestone": "0.4.0"},
        {"id": "0002", "title": "the mesh viewer", "milestone": "0.4.0"},
    ]});
    project(&dir, &first, &["0001"]);
    acked(&dir, &["course", "0001,0002"]);
    let set = events(&dir)
        .into_iter()
        .find(|e| e["kind"] == "course")
        .unwrap_or_default();
    assert_eq!(set["milestones"], json!(["0.4.0"]));
    let open = json!([
        first["items"][1],
        {"id": "0005", "title": "tidy the format", "milestone": "0.4.0"},
        {"id": "0006", "title": "a faster format", "milestone": "0.4.1"},
        {"id": "0007", "title": "a new format", "milestone": "Later"},
    ]);
    reports(&dir, "0001", &["0005", "0006", "0007"]);
    lands(&dir, "0001", &open, &["0005", "0006", "0007"]);
    let p = plan(&dir, "4");
    assert_eq!(p["run"], json!(["0005"]), "{p}");
    let written = grown(&dir);
    assert_eq!(
        written[0]["added"],
        json!([{"item": "0005", "generation": 1}])
    );
    assert_eq!(
        written[0]["left_out"],
        json!([{"item": "0006", "milestone": "0.4.1"}, {"item": "0007", "milestone": "Later"}])
    );
    let lines = |report: &str| under(report, "Follow-ups left for another milestone:");
    let report = ok(&dir, &["course", "--report"]);
    assert_eq!(
        lines(&report),
        [
            "- 0006 (a faster format), from 0001: it is planned for 0.4.1, so this course leaves it; `shuyi-crew course --add 0006` takes it in.",
            "- 0007 (a new format), from 0001: it is planned for Later, so this course leaves it; `shuyi-crew course --add 0007` takes it in.",
        ]
    );
    let status: Value =
        serde_json::from_str(&ok(&dir, &["status", "--json"])).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(status["follow_ups"][1]["kind"], "left-out", "{status}");
    let said = ok(&dir, &["status"]);
    assert!(said.contains("follow-up    left out: 0006 "), "{said}");

    // All of another's follow-ups left out: written once all the same.
    let open = json!([open[2], open[3], {"id": "0008", "milestone": "Later"}]);
    reports(&dir, "0005", &["0008"]);
    lands(&dir, "0005", &open, &["0006", "0007", "0008"]);
    plan(&dir, "4");
    plan(&dir, "4");
    let written = grown(&dir);
    assert_eq!(written.len(), 2, "{written:?}");
    assert_eq!(written[1]["added"], json!([]));

    acked(&dir, &["course", "--add", "0006"]);
    assert_eq!(plan(&dir, "4")["run"], json!(["0006"]));
    let left = lines(&ok(&dir, &["course", "--report"]));
    assert_eq!(left.len(), 2, "{left:?}");
    assert!(left.iter().all(|l| !l.contains("0006")), "{left:?}");
}

/// Ticket 0055: joining the course lifts no hold.
#[test]
fn a_parked_follow_up_and_one_that_needs_the_user_are_held_as_any_item() {
    let dir = folder("grown-held");
    let first = json!({"items": [{"id": "0001", "title": "the mesh format"}]});
    project(&dir, &first, &["0001"]);
    acked(&dir, &["course", "0001"]);
    acked(&dir, &["mode", "hands-off"]);
    reports(&dir, "0001", &["0005", "0006"]);
    let open = json!([
        {"id": "0005", "title": "a big rewrite", "parked": true},
        {"id": "0006", "title": "pick a name", "human": "decision"},
    ]);
    lands(&dir, "0001", &open, &["0006"]);
    let p = plan(&dir, "2");
    assert_eq!(p["run"], json!([]));
    assert_eq!(code(&p, "0005"), "parked");
    assert_eq!(code(&p, "0006"), "hands-off");
    assert_eq!(
        grown(&dir)[0]["held"],
        json!([{"item": "0005", "code": "parked"}, {"item": "0006", "code": "hands-off"}])
    );
    let report = ok(&dir, &["course", "--report"]);
    let held = under(&report, HELD);
    assert_eq!(held.len(), 2, "{report}");
    assert_eq!(
        held[0],
        "- 0005 (a big rewrite), from 0001: it is parked, and starts once you say so."
    );
    assert!(!report.contains("hands-off:"), "{report}");
    // Attended, its worker asks in its own session, as any item's does.
    acked(&dir, &["mode", "attended"]);
    assert_eq!(plan(&dir, "2")["run"], json!(["0006"]));
}

/// Ticket 0055: follow-ups of follow-ups stop at the bound, until the user
/// names one.
#[test]
fn a_third_generation_follow_up_is_held_until_a_course_call_names_it() {
    let dir = folder("grown-deep");
    let item = |id: &str| json!([{"id": id, "title": format!("work {id}")}]);
    project(&dir, &json!({"items": item("0001")}), &["0001"]);
    acked(&dir, &["course", "0001"]);
    for (parent, next) in [("0001", "0002"), ("0002", "0003"), ("0003", "0004")] {
        assert_eq!(plan(&dir, "1")["run"], json!([parent]));
        reports(&dir, parent, &[next]);
        lands(&dir, parent, &item(next), &[next]);
    }
    let p = plan(&dir, "1");
    assert_eq!(p["run"], json!([]));
    assert_eq!(code(&p, "0004"), "follow-up-depth");
    let last = grown(&dir).pop().unwrap_or_default();
    assert_eq!(last["added"], json!([{"item": "0004", "generation": 3}]));
    assert_eq!(
        last["held"],
        json!([{"item": "0004", "code": "follow-up-depth"}])
    );
    let report = ok(&dir, &["course", "--report"]);
    assert!(report.contains("say \"add 0004\""), "{report}");
    assert_eq!(under(&report, HELD).len(), 1, "{report}");
    assert!(!report.contains("follow-up-depth"), "{report}");

    acked(&dir, &["course", "--add", "0004"]);
    assert_eq!(plan(&dir, "1")["run"], json!(["0004"]));
    // Named, it is the user's own: what it leaves is a first generation.
    reports(&dir, "0004", &["0005"]);
    lands(&dir, "0004", &item("0005"), &["0005"]);
    assert_eq!(plan(&dir, "1")["run"], json!(["0005"]));
}

/// Ticket 0055: two runs of one item, the other's report the later: the
/// landed run's follow-ups join, and an item landed twice grows it once.
#[test]
fn the_landed_runs_report_counts_and_two_landings_grow_the_course_once() {
    let dir = folder("grown-two-runs");
    let first = json!({"items": [{"id": "0001", "title": "the mesh format"}]});
    project(&dir, &first, &["0001"]);
    acked(&dir, &["course", "0001"]);
    reports(&dir, "0001", &["0002"]);
    let of_the_run = events(&dir)
        .into_iter()
        .rfind(|e| e["kind"] == "report")
        .unwrap_or_default();
    let mut other = json!({"start": "E900", "report": "out/of-the-other-run"});
    for key in [
        "kind",
        "item",
        "paths",
        "changed",
        "outside",
        "first",
        "most_at_once",
    ] {
        other[key] = of_the_run[key].clone();
    }
    journal(&dir, 901, &other);
    ok(&dir, &["journal", "finish", "0001", "landed"]);
    plan(&dir, "1");
    assert_eq!(count(&dir, "landed"), 1);
    let again = json!({"kind": "landed", "item": "0001", "to": [],
        "pr": null, "commit": null, "base": null, "title": null});
    journal(&dir, 950, &again);
    let open = json!({"items": [{"id": "0002", "title": "a"}, {"id": "0003", "title": "b"}]});
    write(&dir, "graph.json", &open.to_string());
    ready_now(&dir, &["0002", "0003"]);
    assert_eq!(plan(&dir, "2")["run"], json!(["0002"]));
    assert_eq!(grown(&dir).len(), 1);
}

/// Ticket 0055: a blocker another landed item's worker proposes by itself
/// is a follow-up from then on, and the report says so.
#[test]
fn a_blocker_proposed_by_itself_later_is_reported_as_a_follow_up() {
    let dir = folder("grown-blocker");
    let first = json!({"items": [
        {"id": "0001", "title": "one"}, {"id": "0002", "title": "two"},
    ]});
    project(&dir, &first, &["0001", "0002"]);
    acked(&dir, &["course", "0001,0002"]);
    let five = json!({"id": "0005", "title": "tidy", "waits_for": ["0006"]});
    let six = json!({"id": "0006", "title": "test", "parked": true});
    reports(&dir, "0001", &["0005"]);
    lands(
        &dir,
        "0001",
        &json!([first["items"][1], five, six]),
        &["0002"],
    );
    plan(&dir, "2");
    let report = ok(&dir, &["course", "--report"]);
    assert!(under(&report, HELD).is_empty(), "{report}");
    reports(&dir, "0002", &["0006"]);
    lands(&dir, "0002", &json!([five, six]), &[]);
    plan(&dir, "2");
    assert_eq!(grown(&dir).len(), 2);
    let report = ok(&dir, &["course", "--report"]);
    assert_eq!(
        under(&report, HELD),
        ["- 0006 (test), from 0002: it is parked, and starts once you say so."]
    );
}

/// Ticket 0055: a blocker held as too deep is asked about by itself once
/// nothing waits on it any more.
#[test]
fn a_deep_blocker_nothing_waits_on_is_asked_about_by_itself() {
    let dir = folder("grown-deep-blocker");
    let ron = ron(1).replacen(
        "    session:",
        "    course: (follow_up_generations: 0),\n    session:",
        1,
    );
    project(
        &dir,
        &json!({"items": [{"id": "0001", "title": "one"}]}),
        &["0001"],
    );
    write(&dir, "shuyi-crew.ron", &ron);
    acked(&dir, &["course", "0001"]);
    reports(&dir, "0001", &["0005"]);
    let five = |waits: &[&str]| json!({"id": "0005", "title": "tidy", "waits_for": waits});
    let six = json!({"id": "0006", "title": "test"});
    lands(&dir, "0001", &json!([five(&["0006"]), six]), &["0006"]);
    let report = ok(&dir, &["course", "--report"]);
    assert!(report.contains("say \"add 0005\""), "{report}");
    assert!(!report.contains("say \"add 0006\""), "{report}");
    let open = json!({"items": [five(&[]), six]});
    write(&dir, "graph.json", &open.to_string());
    ready_now(&dir, &["0005", "0006"]);
    let report = ok(&dir, &["course", "--report"]);
    assert!(report.contains("say \"add 0006\""), "{report}");
}

/// Ticket 0055: a checkout without the landing's commit may lack the
/// ticket it brought, so an id not listed there is no idea yet, and the
/// course isn't over.
#[test]
fn an_id_a_checkout_behind_the_landing_lacks_waits_for_it() {
    let dir = folder("grown-behind");
    let first = json!({"items": [{"id": "0001", "title": "one"}]});
    project(&dir, &first, &["0001"]);
    acked(&dir, &["course", "0001"]);
    reports(&dir, "0001", &["0002"]);
    ok(
        &dir,
        &[
            "journal",
            "owe",
            "--what",
            "sum it up",
            "--to",
            "user",
            "--due",
            "course-end",
        ],
    );
    // The landing is on a commit this checkout doesn't have.
    let tree = git(&dir, &["rev-parse", "HEAD^{tree}"]);
    let ahead = git(&dir, &["commit-tree", &tree, "-p", "HEAD", "-m", "work"]);
    let landed = json!({"kind": "landed", "item": "0001", "commit": ahead, "to": [],
        "pr": null, "base": null, "title": null});
    journal(&dir, 900, &landed);
    ok(&dir, &["journal", "finish", "0001", "landed"]);
    write(&dir, "graph.json", &json!({"items": []}).to_string());
    ready_now(&dir, &[]);
    plan(&dir, "1");
    assert_eq!(grown(&dir), Vec::<Value>::new());
    let status: Value =
        serde_json::from_str(&ok(&dir, &["status", "--json"])).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(status["follow_ups"][0]["kind"], "pending", "{status}");
    assert_eq!(status["owed"][0]["is_due"], false, "{status}");

    git(&dir, &["merge", "--quiet", "--ff-only", &ahead]);
    let open = json!({"items": [{"id": "0002", "title": "two"}]});
    write(&dir, "graph.json", &open.to_string());
    ready_now(&dir, &["0002"]);
    assert_eq!(plan(&dir, "1")["run"], json!(["0002"]));
}

/// Ticket 0055: a report that can't be read is said in the end report, not
/// only as a warning, and is read again once it can be.
#[test]
fn follow_ups_that_cant_be_read_keep_the_course_open_and_are_said() {
    let dir = folder("grown-unread");
    project(
        &dir,
        &json!({"items": [{"id": "0001", "title": "one"}]}),
        &["0001"],
    );
    acked(&dir, &["course", "0001"]);
    reports(&dir, "0001", &["0002"]);
    let kept = events(&dir)
        .iter()
        .rfind(|e| e["kind"] == "report")
        .and_then(|e| e["report"].as_str().map(str::to_owned))
        .unwrap_or_default();
    let file = dir.join(".git/shuyi-crew").join(kept);
    let text = fs::read(&file).unwrap_or_else(|e| panic!("{e}"));
    fs::remove_file(&file).unwrap_or_else(|e| panic!("{e}"));
    lands(
        &dir,
        "0001",
        &json!([{"id": "0002", "title": "two"}]),
        &["0002"],
    );
    let report = ok(&dir, &["course", "--report"]);
    assert!(!report.contains("nothing is left open"), "{report}");
    assert_eq!(
        under(&report, "Follow-ups not on the course yet:").len(),
        1,
        "{report}"
    );
    fs::write(&file, text).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(plan(&dir, "1")["run"], json!(["0002"]));
}

// ---- A course's order of priority (ticket 0281) ---------------------------

/// The course's `status --pane`, as JSON.
fn pane(dir: &Path) -> Value {
    let out = ok(dir, &["status", "--pane", "--json"]);
    serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"))
}

/// Each group of the pane by name, with its unchanging place.
fn named(pane: &Value) -> Vec<(String, u64)> {
    let groups = pane["groups"].as_array().into_iter().flatten();
    groups
        .filter_map(|g| Some((g["name"].as_str()?.to_owned(), g["named"].as_u64()?)))
        .collect()
}

/// The store without the files a call makes again from the journal, as after
/// a restart that lost them.
fn forget_caches(dir: &Path) {
    let store = dir.join(".git/shuyi-crew");
    fs::remove_file(store.join("landed.json")).unwrap_or_else(|e| panic!("{e}"));
    fs::remove_dir_all(store.join("pane")).unwrap_or_else(|e| panic!("{e}"));
}

/// `ids` all write one schema, so only one of them runs at once.
fn overlapping(dir: &Path, ids: &[&str]) {
    for id in ids {
        let fp = json!({
            "paths": [{"path": format!("src/{id}.rs"), "planned": false, "reasons": []}],
            "resources": [{"id": "schema", "kind": "Exclusive", "reasons": []}],
        });
        write(dir, &format!("fp/{id}.json"), &fp.to_string());
    }
}

/// The `course` call's step, its answer's last line.
fn stepped(said: &str) -> Value {
    step_answer(said.lines().last().unwrap_or_default())
}

/// A free slot goes to the first group with an item that can start; past a
/// group that overlaps with running work it goes on, and says why. A new
/// order in the middle of the course changes only what starts next.
#[test]
fn a_free_slot_goes_to_the_first_group_and_a_new_order_stops_no_run() {
    let dir = folder("order");
    let ready = ["0001", "0002", "0003", "0004", "0005"];
    let items: Vec<Value> = ready
        .iter()
        .map(|id| {
            json!({"id": id, "title": "x", "branch": format!("t{id}-x"),
                   "model": "opus-5.5 / gpt-6.1-sol", "effort": "high"})
        })
        .collect();
    project(&dir, &json!({ "items": items }), &ready);
    overlapping(&dir, &["0003", "0004"]);
    let course = "course 0001-0005 --group docs=0003,0004 --group sound=0001,0002 \
                  --group art=0005 --harness claude-code --agents 2";
    let first = stepped(&acked(&dir, &course.split_whitespace().collect::<Vec<_>>()));
    assert_eq!(items_of(&first["launches"]), ["0003", "0001"], "{first}");
    assert_eq!(first["launches"][0]["passed_over"], Value::Null, "{first}");
    assert_eq!(
        first["launches"][1]["passed_over"],
        "0001 started: the rest of the docs group overlaps with running work"
    );
    let before = named(&pane(&dir));
    let places = |of: &[(&str, u64)]| -> Vec<(String, u64)> {
        of.iter().map(|(n, at)| ((*n).to_owned(), *at)).collect()
    };
    assert_eq!(before, places(&[("docs", 0), ("sound", 1), ("art", 2)]));

    let said = acked(&dir, &["course", "--order", "art", "--order", "sound"]);
    assert!(
        said.contains("groups: art (1), sound (2), docs (2)"),
        "{said}"
    );
    // The two runs are as they were: open, unpaused, in their worktrees.
    assert_eq!(running_in_status(&dir), ["0001", "0003"]);
    assert_eq!((count(&dir, "start"), count(&dir, "pause")), (2, 0));
    let worktree = dir.join(".worktrees/0001");
    assert!(worktree.is_dir() && dir.join(".worktrees/0003").is_dir());
    // The journal alone holds the order, and a group's place never moves.
    forget_caches(&dir);
    let after = places(&[("art", 2), ("sound", 1), ("docs", 0)]);
    assert_eq!(named(&pane(&dir)), after);
    let status = ok(&dir, &["status"]);
    assert!(
        status.contains("groups       art (0005); sound (0001, 0002); docs (0003, 0004)"),
        "{status}"
    );

    ok(&worktree, &["journal", "finish", "0001", "landed"]);
    ready_now(&dir, &["0002", "0003", "0004", "0005"]);
    overlapping(&dir, &["0003", "0004"]);
    let next = step(&dir, &["--agents", "2"]);
    assert_eq!(items_of(&next["launches"]), ["0005"], "{next}");
    assert_eq!(next["launches"][0]["passed_over"], Value::Null, "{next}");
}

/// A marked ticket goes ahead of every group, what it waits for just before
/// it, through two levels; a blocker nothing starts is named by the call and
/// by `status`; and `--not-next` takes the mark back.
#[test]
fn a_ticket_marked_next_pulls_its_blockers_up_until_it_is_marked_no_more() {
    let dir = folder("next");
    let item = |id: &str, waits: &[&str]| json!({"id": id, "title": "x", "waits_for": waits});
    let graph = |waits: &[&str]| {
        json!({"items": [
            item("0001", &[]), item("0002", &[]), item("0003", waits),
            item("0004", &["0005"]), item("0005", &[]), item("0006", &[]),
        ]})
    };
    let ready = ["0001", "0002", "0005", "0006"];
    project(&dir, &graph(&["0004"]), &ready);
    acked(
        &dir,
        &[
            "course",
            "0001-0005",
            "--group",
            "docs=0001,0002",
            "--group",
            "sound=0003,0004,0005",
        ],
    );
    // Blockers the course never took in: one off it, one of another project.
    let waits = ["0004", "0006", "other#0009"];
    write(&dir, "graph.json", &graph(&waits).to_string());
    assert_eq!(plan(&dir, "1")["run"], json!(["0001"]));

    let said = acked(&dir, &["course", "--next", "0003"]);
    let blockers = [
        "moved up with it: 0004, 0005",
        "waits for 0006, off the course: `shuyi-crew course --add 0006` puts it on",
        "waits for other#0009, another project's",
    ];
    assert!(said.contains("next  0003  x  held"), "{said}");
    forget_caches(&dir);
    let status = ok(&dir, &["status"]);
    for blocker in blockers {
        assert!(said.contains(blocker), "{said}");
        assert!(status.contains(blocker), "{status}");
    }
    assert_eq!(pane(&dir)["next"], json!([{"item": "0003"}]));
    assert_eq!(plan(&dir, "1")["run"], json!(["0005"]));

    acked(&dir, &["course", "--not-next", "0003"]);
    assert_eq!(plan(&dir, "1")["run"], json!(["0001"]));
    assert_eq!(pane(&dir)["next"], Value::Null);

    // What it waits for through one off the course moves up too, as `status`
    // says.
    let mut past = graph(&["0006"]);
    past["items"][5] = item("0006", &["0005"]);
    write(&dir, "graph.json", &past.to_string());
    assert_eq!(plan(&dir, "1")["run"], json!(["0001"]));
    let said = acked(&dir, &["course", "--next", "0003"]);
    assert!(said.contains("moved up with it: 0005"), "{said}");
    assert_eq!(plan(&dir, "1")["run"], json!(["0005"]));
    acked(&dir, &["course", "--not-next", "0003"]);
    write(&dir, "graph.json", &graph(&waits).to_string());

    // A whole group, which a rename neither moves nor unmarks.
    acked(&dir, &["course", "--next", "sound"]);
    assert_eq!(plan(&dir, "1")["run"], json!(["0005"]));
    let rename = ["--group", "sound=", "--group", "The sound=0003,0004,0005"];
    acked(&dir, &[&["groups"][..], &rename].concat());
    assert_eq!(pane(&dir)["next"], json!([{"group": "The sound"}]));
    assert_eq!(
        named(&pane(&dir)),
        [("docs".to_owned(), 0), ("The sound".to_owned(), 1)]
    );
    assert_eq!(plan(&dir, "1")["run"], json!(["0005"]));
}

/// What names nothing in force is refused with what to do, and writes
/// nothing; a ticket at work needs no mark, which is no error.
#[test]
fn an_order_that_names_nothing_in_force_is_refused_and_writes_nothing() {
    let dir = folder("order-refused");
    project(&dir, &launchable(), &["0001", "0002", "0003", "0004"]);
    let refused = |args: &[&str], why: &str| {
        let read = read_id(&dir);
        let out = crew(&dir, &[args, &["--ack", &read]].concat());
        assert_ne!(out.status.code(), Some(0), "{args:?}: {out:?}");
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(said.contains(why), "{args:?}: {said}");
        assert_eq!(count(&dir, "course-ordered"), 0, "{args:?}");
    };
    refused(&["course", "--next", "0001"], "no course is in force");
    let course = "course 0001,0002 --group docs=0001,0002 --harness claude-code --agents 1";
    acked(&dir, &course.split_whitespace().collect::<Vec<_>>());
    refused(&["course", "--order", "sound"], "the course has `docs`");
    refused(&["course", "--next", "sound"], "the course has `docs`");
    refused(
        &["course", "--next", "0003"],
        "`shuyi-crew course --add 0003 --next 0003`",
    );
    let said = acked(&dir, &["course", "--next", "0001"]);
    assert!(
        said.contains("0001 runs already: it needs no mark"),
        "{said}"
    );
    assert_eq!(count(&dir, "course-ordered"), 0);
}

/// Added and marked in one call that starts a worker, a ticket gets the one
/// free slot, not an earlier group's.
#[test]
fn a_ticket_added_and_marked_in_one_call_gets_the_free_slot() {
    let dir = folder("add-next");
    project(&dir, &launchable(), &["0001", "0002", "0003", "0004"]);
    acked(&dir, &["course", "0001,0002", "--group", "docs=0001,0002"]);
    let add = "course --add 0004 --group later=0004 --next 0004 --harness claude-code --agents 1";
    let first = stepped(&acked(&dir, &add.split_whitespace().collect::<Vec<_>>()));
    assert_eq!(items_of(&first["launches"]), ["0004"], "{first}");
    // It landed, so its mark ended and the first group's turn came.
    let worktree = dir.join(".worktrees/0004");
    ok(&worktree, &["journal", "finish", "0004", "landed"]);
    ready_now(&dir, &["0001", "0002", "0003"]);
    let next = step(&dir, &["--agents", "1"]);
    assert_eq!(items_of(&next["launches"]), ["0001"], "{next}");
    assert!(!ok(&dir, &["status"]).contains("\nmarked next "));
}

/// An earlier group's item that couldn't be launched is passed over too.
#[test]
fn a_launch_that_failed_is_said_by_the_later_one_that_starts() {
    let dir = folder("order-failed");
    let mut graph = launchable();
    graph["items"][0]["effort"] = Value::Null;
    project(&dir, &graph, &["0001", "0002"]);
    let set = "course 0001,0002 --group docs=0001 --group sound=0002";
    acked(&dir, &set.split_whitespace().collect::<Vec<_>>());
    let next = step(&dir, &["--agents", "2"]);
    assert_eq!(items_of(&next["not_started"]), ["0001"], "{next}");
    assert_eq!(items_of(&next["launches"]), ["0002"], "{next}");
    assert_eq!(
        next["launches"][0]["passed_over"],
        json!("0002 started: everything in the docs group couldn't be launched")
    );
}
