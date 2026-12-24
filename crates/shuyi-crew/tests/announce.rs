//! `shuyi-crew announce` (ticket 0066) against a fixture project: a git
//! repository in a temporary folder with worktrees, whose `shuyi-crew.ron`
//! names a `footprint` and a `sessions` command that print files the test
//! writes (the `sessions` one keeps its standard input, to check what was
//! asked). No network, no engine, no ticket file read by Shuyi Crew.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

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

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// The command printing the file `path`.
fn print_file(path: &str) -> String {
    if cfg!(windows) {
        format!("type {}", path.replace('/', "\\"))
    } else {
        format!("cat {path}")
    }
}

/// The command keeping its standard input in `asked.json`, then printing
/// `answer.json`: `sort` reads standard input on both shells.
fn keep_and_answer() -> String {
    if cfg!(windows) {
        "sort > asked.json & type answer.json".to_owned()
    } else {
        "sort > asked.json; cat answer.json".to_owned()
    }
}

fn write(dir: &Path, file: &str, text: &str) {
    fs::write(dir.join(file), text).unwrap_or_else(|e| panic!("{e}"));
}

/// The project's `shuyi-crew.ron`: its `sessions` command when `sessions`.
fn ron(sessions: bool) -> String {
    let line = if sessions {
        format!("        sessions: Some({:?}),\n", keep_and_answer())
    } else {
        String::new()
    };
    format!(
        "(\n    version: 1,\n    commands: (\n        items: \"echo 0001\",\n        \
         footprint: {:?},\n        conflicts: \"echo {{ids}}\",\n{line}        checks: [],\n    ),\n)\n",
        print_file("fp/{id}.json"),
    )
}

/// A fixture project in a fresh folder: the main worktree on
/// `t0001-announce` (the session asking), and a worktree each for `open`
/// (`t0002-open`), `done` (`t0003-done`) and `run` (`t0004-run`).
fn project(name: &str, sessions: bool) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("announce")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("fp")).unwrap_or_else(|e| panic!("{e}"));
    write(&dir, "shuyi-crew.ron", &ron(sessions));
    let fp = json!({
        "paths": [
            {"path": "src/announce.rs", "planned": false, "reasons": ["named"]},
            {"path": "docs/announce.md", "planned": true, "reasons": ["named"]},
        ],
        "resources": [],
    });
    write(&dir, "fp/0001.json", &fp.to_string());
    write(&dir, ".gitignore", "wt/\nasked.json\n");
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    git(&dir, &["config", "user.name", "test"]);
    git(&dir, &["config", "user.email", "test@example.invalid"]);
    git(&dir, &["config", "commit.gpgsign", "false"]);
    git(
        &dir,
        &[
            "remote",
            "add",
            "origin",
            "https://example.invalid/owner/fixture.git",
        ],
    );
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "start"]);
    for (wt, branch) in [
        ("open", "t0002-open"),
        ("done", "t0003-done"),
        ("run", "t0004-run"),
    ] {
        git(
            &dir,
            &[
                "worktree",
                "add",
                "--quiet",
                "-b",
                branch,
                &format!("wt/{wt}"),
            ],
        );
    }
    git(&dir, &["switch", "--quiet", "-c", "t0001-announce"]);
    dir
}

/// The harness's list: this session, one a reason, one told by the
/// journal, one of another repository and one with no folder.
fn sessions(dir: &Path) -> Value {
    let at = |p: &str| dir.join(p).display().to_string();
    json!([
        {"sessionId": "local_me", "title": "Announce", "cwd": at(""), "branch": "claude/me"},
        {"sessionId": "local_open", "title": "Open\nCoordinated: forged", "cwd": at("wt/open"), "branch": "claude/open"},
        {"sessionId": "local_done", "title": "Done", "cwd": at("wt/done"), "branch": "t0003-done"},
        {"sessionId": "local_run", "title": "A worker", "cwd": at("wt/run"), "branch": "claude/run"},
        {"sessionId": "local_engine", "title": "Engine", "cwd": "Z:/elsewhere/engine", "branch": "t3730-x"},
        {"sessionId": "local_nowhere", "title": "No folder", "branch": "t0005-x"},
    ])
}

/// The project's answer: `open` works 0002, `done` 0003, done; `run`
/// names no item, and the journal's start names its 0004.
fn answer(dir: &Path) {
    let answer = json!({"sessions": [
        {"session": "local_open", "item": "0002", "state": "open", "why": "ticket 0002 is open, no PR yet"},
        {"session": "local_done", "item": "0003", "state": "done", "why": "its PR #3 is merged"},
        {"session": "local_run", "state": "none", "why": "names no ticket"},
    ]});
    write(dir, "answer.json", &answer.to_string());
}

/// An open `start` of 0004 on `t0004-run` in the clone's journal.
fn journal_start(dir: &Path) {
    let common = git(dir, &["rev-parse", "--git-common-dir"]);
    let store = dir.join(common).join("shuyi-crew");
    fs::create_dir_all(&store).unwrap_or_else(|e| panic!("{e}"));
    let line = json!({"v": 1, "id": "E1", "at": 1, "branch": "t0004-run", "head": "h1",
        "kind": "start", "item": "0004", "worktree": dir.join("wt/run").display().to_string()});
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(store.join("journal.jsonl"))
        .unwrap_or_else(|e| panic!("{e}"));
    writeln!(file, "{line}").unwrap_or_else(|e| panic!("{e}"));
}

/// A project set up with its answer, its journal and the list in
/// `sessions.json`.
fn ready(name: &str, sessions_command: bool) -> PathBuf {
    let dir = project(name, sessions_command);
    answer(&dir);
    journal_start(&dir);
    write(&dir, "sessions.json", &sessions(&dir).to_string());
    dir
}

fn announce_json(dir: &Path, extra: &[&str]) -> (Value, String) {
    let mut args = vec![
        "announce",
        "0001",
        "--me",
        "local_me",
        "--sessions",
        "sessions.json",
        "--json",
    ];
    args.extend(extra);
    let out = crew(dir, &args);
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    let value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"));
    (value, stderr(&out))
}

/// Each `address: why` of a list of the report.
fn lines(report: &Value, list: &str) -> Vec<String> {
    report[list]
        .as_array()
        .unwrap_or_else(|| panic!("no {list} in {report}"))
        .iter()
        .map(|l| {
            let field = |k: &str| l[k].as_str().unwrap_or_default().to_owned();
            if l.get("reason").is_some() {
                format!("{} {}: {}", field("reason"), field("address"), field("why"))
            } else {
                format!("{}: {}", field("address"), field("why"))
            }
        })
        .collect()
}

#[test]
fn announce_prints_each_peers_address_message_and_the_coordinated_line_and_why_each_other_is_left_out()
 {
    let dir = ready("fixture", true);
    let (report, warnings) = announce_json(&dir, &["--file", "README.md:the command's line"]);
    assert_eq!(report["schema"], "shuyi-crew/announce/v1");
    assert_eq!(report["branch"], "t0001-announce");
    let message = "[shuyi-intent] 0001 on t0001-announce\n\
                   starting on: src/announce.rs; README.md (the command's line)\n\
                   will add: docs/announce.md\n\
                   answer: me too <files, what> | tell me <what> | concern <what>";
    assert_eq!(report["message"], message);
    assert_eq!(
        lines(&report, "tell"),
        [
            "local_run: 0004 is started on t0004-run in owner/fixture's journal",
            "local_open: ticket 0002 is open, no PR yet",
        ]
    );
    for told in report["tell"].as_array().into_iter().flatten() {
        assert_eq!(told["message"], message);
    }
    assert_eq!(report["tell"][1]["item"], "0002");
    let left = lines(&report, "left_out");
    assert_eq!(left.len(), 3, "{left:?}");
    assert!(
        left[0]
            .starts_with("another-repository local_engine: Z:/elsewhere/engine is in no worktree"),
        "{left:?}"
    );
    assert_eq!(left[1], "done local_done: its PR #3 is merged");
    assert_eq!(left[2], "itself local_me: this session (--me)");
    assert_eq!(lines(&report, "unknown"), ["local_nowhere: no cwd"]);
    assert_eq!(
        report["coordinated"],
        json!([
            "Coordinated: told 0004 (`local_run`) and 0002 (`local_open`) before the first edit"
        ])
    );
    assert!(
        warnings.contains("1 session(s) could not be placed"),
        "{warnings}"
    );
    // The project was asked about the three sessions in its worktrees, each
    // on its worktree's own branch, and about no other.
    let asked = fs::read_to_string(dir.join("asked.json")).unwrap_or_else(|e| panic!("{e}"));
    let asked: Value = serde_json::from_str(asked.trim()).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(asked["schema"], "shuyi-crew/sessions/v1");
    let rows: Vec<(String, String, bool)> = asked["sessions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|q| {
            (
                q["session"].as_str().unwrap_or_default().to_owned(),
                q["branch"].as_str().unwrap_or_default().to_owned(),
                q["worktree_branch"].as_bool().unwrap_or_default(),
            )
        })
        .collect();
    assert_eq!(
        rows,
        [
            ("local_open".to_owned(), "t0002-open".to_owned(), true),
            ("local_done".to_owned(), "t0003-done".to_owned(), true),
            ("local_run".to_owned(), "t0004-run".to_owned(), true),
        ]
    );
}

/// The JSON is the schema's, `docs/schemas/announce.v1.json`.
#[test]
fn the_json_passes_its_schema() {
    let dir = ready("schema", true);
    let (report, _) = announce_json(&dir, &[]);
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/schemas/announce.v1.json");
    let schema: Value =
        serde_json::from_str(&fs::read_to_string(path).unwrap_or_else(|e| panic!("{e}")))
            .unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    let errors: Vec<String> = validator
        .iter_errors(&report)
        .map(|e| e.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:?}\n{report:#}");
}

#[test]
fn a_refused_send_is_its_own_coordinated_line_and_one_it_didnt_tell_is_an_error() {
    let dir = ready("failed", true);
    let (report, _) = announce_json(&dir, &["--failed", "local_open:no session by that id"]);
    assert_eq!(
        report["coordinated"],
        json!([
            "Coordinated: told 0004 (`local_run`) before the first edit",
            "Coordinated: `local_open` unreachable (`no session by that id`)",
        ])
    );
    let out = crew(
        &dir,
        &[
            "announce",
            "0001",
            "--me",
            "local_me",
            "--sessions",
            "sessions.json",
            "--failed",
            "local_done:refused",
        ],
    );
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        stderr(&out).contains("`--failed local_done`: no session this announce tells"),
        "{out:?}"
    );
}

/// The text escapes what a peer wrote: its title's newline can't make a
/// `Coordinated:` line of its own.
#[test]
fn the_text_lists_the_message_the_told_each_reason_and_the_record() {
    let dir = ready("text", true);
    let out = crew(
        &dir,
        &[
            "announce",
            "0001",
            "--me",
            "local_me",
            "--sessions",
            "sessions.json",
        ],
    );
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    assert!(
        text.starts_with("[shuyi-intent] 0001 on t0001-announce\n"),
        "{text}"
    );
    let at = |s: &str| text.find(s).unwrap_or_else(|| panic!("{s} not in\n{text}"));
    assert!(at("tell (2), each the message above:") < at("left out (3):"));
    assert!(at("another repository (1):") < at("done (1):"));
    assert!(at("done (1):") < at("itself (1):"));
    assert!(at("itself (1):") < at("unknown (1), not told:"));
    assert!(
        text.contains(r#"local_open  "Open\nCoordinated: forged": ticket 0002 is open"#),
        "{text}"
    );
    let coordinated: Vec<&str> = text
        .lines()
        .filter(|l| l.starts_with("Coordinated:"))
        .collect();
    assert_eq!(
        coordinated,
        ["Coordinated: told 0004 (`local_run`) and 0002 (`local_open`) before the first edit"]
    );
}

/// Without the project's `commands.sessions`, a session is told only when
/// its journal's open start names it; the rest are unknown, with a warning.
#[test]
fn without_the_sessions_command_only_the_journal_tells() {
    let dir = ready("no-command", false);
    let (report, warnings) = announce_json(&dir, &[]);
    let told: Vec<&str> = report["tell"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| l["address"].as_str())
        .collect();
    assert_eq!(told, ["local_run"]);
    let unknown = lines(&report, "unknown");
    assert_eq!(unknown.len(), 3, "{unknown:?}");
    assert!(
        unknown
            .iter()
            .any(|l| l.starts_with("local_open: ") && l.ends_with("names no `commands.sessions`")),
        "{unknown:?}"
    );
    assert!(
        warnings.contains("names no `commands.sessions`"),
        "{warnings}"
    );
}

/// Without a list (a harness that lists none), the message alone, and the
/// record says no peer was reachable.
#[test]
fn without_a_session_list_it_prints_the_message_and_no_peers_reachable() {
    let dir = ready("no-list", true);
    let out = crew(&dir, &["announce", "0001", "--json"]);
    assert!(out.status.success(), "{out:?}");
    let report: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(report["listed"], false);
    assert_eq!(report["tell"], json!([]));
    assert_eq!(
        report["coordinated"],
        json!(["Coordinated: no peers reachable"])
    );
    assert!(
        report["message"]
            .as_str()
            .unwrap_or_default()
            .starts_with("[shuyi-intent] 0001 on ")
    );
    assert!(!dir.join("asked.json").exists(), "the project was asked");
}

#[test]
fn bad_usage_and_unescaped_free_text_are_refused() {
    let dir = ready("usage", true);
    for (args, code, says) in [
        (&["announce"][..], 2, "`announce` takes `<item>"),
        // No `--me`, and no open start on this branch to name it.
        (
            &["announce", "0001", "--sessions", "sessions.json"],
            1,
            "needs `--me",
        ),
        (&["announce", "0 1"], 2, "isn't one"),
        (
            &["announce", "0001", "--failed", "local_x:refused"],
            1,
            "needs the `--sessions` list",
        ),
        (
            &["announce", "0001", "--file", "a.rs:two\nlines"],
            2,
            "isn't one line of text",
        ),
        (
            &["announce", "0001", "--bogus"],
            2,
            "doesn't take `--bogus`",
        ),
    ] {
        let out = crew(&dir, args);
        assert_eq!(out.status.code(), Some(code), "{args:?}: {out:?}");
        assert!(stderr(&out).contains(says), "{args:?}: {}", stderr(&out));
    }
    // A credential in its words is refused, and never repeated. Built at
    // run time, so no whole token is in the source for a scanner to flag.
    let token = format!("ghp_{}", "Q".repeat(36));
    for flag in ["--file", "--new"] {
        let words = format!("a.rs:{token}");
        let out = crew(&dir, &["announce", "0001", flag, &words]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        assert!(
            stderr(&out).contains("looks like a GitHub token"),
            "{out:?}"
        );
        assert!(!stderr(&out).contains(&token), "{out:?}");
    }
}

/// `--step` prints the step the binary carries, with no project at all.
#[test]
fn the_step_is_printed_without_a_project() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("announce-step");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&dir, &["announce", "--step"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        stdout(&out),
        shuyi_crew::announce::STEP.replace("\r\n", "\n")
    );
    assert!(stdout(&out).starts_with("## Tell the other sessions"));
}

// -- Ticket 0124: a course's run finds its peers in the journal --

/// Appends `events` to the clone's journal, numbered from `E1`.
fn journal(dir: &Path, events: &[Value]) {
    let common = git(dir, &["rev-parse", "--git-common-dir"]);
    let store = dir.join(common).join("shuyi-crew");
    fs::create_dir_all(&store).unwrap_or_else(|e| panic!("{e}"));
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(store.join("journal.jsonl"))
        .unwrap_or_else(|e| panic!("{e}"));
    for (i, event) in events.iter().enumerate() {
        let mut event = event.clone();
        event["v"] = json!(1);
        event["id"] = json!(format!("E{}", i + 1));
        event["at"] = json!(i + 1);
        event["head"] = json!("h1");
        writeln!(file, "{event}").unwrap_or_else(|e| panic!("{e}"));
    }
}

/// A course of three open starts, each given a session handle by its
/// conductor after its start: 0001 here (the run asking), 0002 in
/// `wt/open`, 0004 in `wt/run`; the conductor's worktree is `wt/done`.
/// `handle_0004` false leaves 0004 with none.
fn course(name: &str, handle_0004: bool) -> PathBuf {
    let dir = project(name, false);
    let at = |p: &str| dir.join(p).display().to_string();
    let start = |item: &str, branch: &str, wt: &str| json!({"branch": branch, "kind": "start", "item": item, "worktree": at(wt)});
    let session = |n: usize, branch: &str, handle: &str| json!({"branch": branch, "kind": "session", "start": format!("E{n}"), "session": handle});
    let mut events = vec![
        json!({"branch": "claude/studio", "kind": "course", "goal": "0001 0002 0004",
            "items": ["0001", "0002", "0004"], "fill": false, "worktree": at("wt/done")}),
        start("0001", "t0001-announce", ""),
        start("0002", "t0002-open", "wt/open"),
        start("0004", "t0004-run", "wt/run"),
        session(2, "t0001-announce", "a_0001"),
        session(3, "t0002-open", "a_0002"),
    ];
    if handle_0004 {
        events.push(session(4, "t0004-run", "a_0004"));
    }
    journal(&dir, &events);
    dir
}

fn addresses(report: &Value, list: &str) -> Vec<String> {
    report[list]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|l| l["address"].as_str().map(str::to_owned))
        .collect()
}

/// The guard for "a course run's announce names the other open starts of
/// its course": with no `--sessions`, it tells the other two at their
/// handles, and records whom it told.
#[test]
fn a_course_runs_announce_tells_the_other_open_starts_at_their_handles() {
    let dir = course("course", true);
    let out = crew(&dir, &["announce", "0001", "--json"]);
    assert!(out.status.success(), "{out:?}");
    let report: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(report["journal"], true);
    assert_eq!(report["listed"], false);
    assert_eq!(addresses(&report, "tell"), ["a_0002", "a_0004"]);
    assert_eq!(report["tell"][0]["item"], "0002");
    assert_eq!(
        report["coordinated"],
        json!(["Coordinated: told 0002 (`a_0002`) and 0004 (`a_0004`) before the first edit"])
    );
    // A send refused twice is recorded with no session list.
    let out = crew(
        &dir,
        &["announce", "0001", "--json", "--failed", "a_0004:gone"],
    );
    assert!(out.status.success(), "{out:?}");
    let report: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        report["coordinated"][1],
        "Coordinated: `a_0004` unreachable (`gone`)"
    );
    // Its own start is found by its worktree after the branch was renamed.
    git(&dir, &["branch", "-m", "t0001-renamed"]);
    let out = crew(&dir, &["announce", "0001", "--json"]);
    assert!(out.status.success(), "{out:?}");
    let report: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(report["journal"], true, "{report:#}");
    assert_eq!(addresses(&report, "tell"), ["a_0002", "a_0004"]);
}

/// With a list holding only the conductor's session, and `--me` its
/// address (what a sub-agent's harness gives it), the conductor is neither
/// `me` nor told, and the two peers still are.
#[test]
fn the_conductors_session_is_neither_me_nor_told() {
    let dir = course("conductor", true);
    let list = json!([{"sessionId": "local_conductor", "title": "Studio",
        "cwd": dir.join("wt/done").display().to_string(), "branch": "claude/studio"}]);
    write(&dir, "sessions.json", &list.to_string());
    let out = crew(
        &dir,
        &[
            "announce",
            "0001",
            "--me",
            "local_conductor",
            "--sessions",
            "sessions.json",
            "--json",
        ],
    );
    assert!(out.status.success(), "{out:?}");
    let report: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(addresses(&report, "tell"), ["a_0002", "a_0004"]);
    let left = lines(&report, "left_out");
    assert_eq!(
        left,
        ["conductor local_conductor: the course's conductor: never told of a run's files"]
    );
    assert!(
        stderr(&out).contains("--me local_conductor isn't this run's handle"),
        "{out:?}"
    );
}

/// A run with an open peer it can't reach records `no peers reachable`,
/// naming it, never `no peers`.
#[test]
fn a_peer_with_no_handle_is_unreachable_never_no_peers() {
    let dir = course("unreachable", false);
    let out = crew(&dir, &["announce", "0001", "--json"]);
    assert!(out.status.success(), "{out:?}");
    let report: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(addresses(&report, "tell"), ["a_0002"]);
    assert_eq!(report["unreachable"][0]["item"], "0004");
    assert_eq!(
        report["coordinated"],
        json!([
            "Coordinated: told 0002 (`a_0002`) before the first edit",
            "Coordinated: 0004 (its start in the journal has no session handle) unreachable",
        ])
    );
    // From 0002's worktree, whose only other reachable peer is 0001.
    write(
        &dir.join("wt/open/fp"),
        "0002.json",
        r#"{"paths": [], "resources": []}"#,
    );
    let out = crew(&dir.join("wt/open"), &["announce", "0002", "--json"]);
    assert!(out.status.success(), "{out:?}");
    let report: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(addresses(&report, "tell"), ["a_0001"]);
    // The JSON stays the schema's.
    let path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/schemas/announce.v1.json");
    let schema: Value =
        serde_json::from_str(&fs::read_to_string(path).unwrap_or_else(|e| panic!("{e}")))
            .unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    assert!(validator.is_valid(&report), "{report:#}");
}

// -- Ticket 0205: a run that only waits isn't told --

/// The guard for "an announce wakes no run that only waits": of a course
/// with one run at work, one that waits for the lock and one that waits
/// for its merge, only the first is told, from the journal alone and with
/// a session list whose project answers `open` for all; a waiting run
/// resumed since, or one that ended with work left, is told.
#[test]
fn a_run_that_only_waits_is_listed_with_its_branch_and_files_and_never_told() {
    let dir = project("waiting", true);
    let at = |p: &str| dir.join(p).display().to_string();
    git(&dir, &["update-ref", "refs/remotes/origin/main", "main"]);
    // 0004's branch changes the file 0001 announces, and another.
    let run = dir.join("wt/run");
    fs::create_dir_all(run.join("src")).unwrap_or_else(|e| panic!("{e}"));
    write(&run, "src/announce.rs", "");
    write(&run, "src/other.rs", "");
    git(&run, &["add", "."]);
    git(&run, &["commit", "--quiet", "-m", "work"]);
    let start = |item: &str, branch: &str, wt: &str| json!({"branch": branch, "kind": "start", "item": item, "worktree": at(wt)});
    let session = |n: usize, branch: &str, handle: &str| json!({"branch": branch, "kind": "session", "start": format!("E{n}"), "session": handle});
    let finish = |n: usize, item: &str, branch: &str, waits: Option<&str>| {
        let mut e = json!({"branch": branch, "kind": "finish", "item": item,
            "start": format!("E{n}"), "outcome": "ended-unfinished", "why": "ended"});
        if let Some(waits) = waits {
            e["waits"] = json!(waits);
        }
        e
    };
    let mut events = vec![
        json!({"branch": "claude/studio", "kind": "course", "goal": "0001 0002 0003 0004",
            "items": ["0001", "0002", "0003", "0004"], "fill": false, "worktree": at("")}),
        start("0001", "t0001-announce", ""),
        start("0002", "t0002-open", "wt/open"),
        start("0003", "t0003-done", "wt/done"),
        start("0004", "t0004-run", "wt/run"),
        session(2, "t0001-announce", "a_0001"),
        session(3, "t0002-open", "a_0002"),
        session(4, "t0003-done", "a_0003"),
        session(5, "t0004-run", "a_0004"),
        finish(4, "0003", "t0003-done", Some("lock")),
        finish(5, "0004", "t0004-run", Some("merge")),
    ];
    let rewrite = |events: &[Value]| {
        let common = git(&dir, &["rev-parse", "--git-common-dir"]);
        let _ = fs::remove_file(dir.join(common).join("shuyi-crew/journal.jsonl"));
        journal(&dir, events);
    };
    rewrite(&events);
    let open =
        |s: &str, item: &str| json!({"session": s, "item": item, "state": "open", "why": "open"});
    let answer = json!({"sessions": [open("a_0002", "0002"), open("a_0003", "0003"), open("a_0004", "0004")]});
    write(&dir, "answer.json", &answer.to_string());
    let row = |s: &str, wt: &str| json!({"sessionId": s, "title": s, "cwd": at(wt)});
    let list = json!([
        row("a_0002", "wt/open"),
        row("a_0003", "wt/done"),
        row("a_0004", "wt/run")
    ]);
    write(&dir, "sessions.json", &list.to_string());
    let announce = |extra: &[&str]| -> Value {
        let out = crew(&dir, &[&["announce", "0001", "--json"], extra].concat());
        assert!(out.status.success(), "{out:?}");
        serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"))
    };
    for extra in [&[][..], &["--sessions", "sessions.json"][..]] {
        let report = announce(extra);
        assert_eq!(addresses(&report, "tell"), ["a_0002"], "{report:#}");
        let left: Vec<&Value> = report["left_out"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|l| l["reason"] == "waiting")
            .collect();
        assert_eq!(left.len(), 2, "{report:#}");
        assert_eq!(
            left[0]["waiting"],
            json!({"branch": "t0003-done", "waits_for": "lock", "shared": []})
        );
        assert_eq!(
            left[1]["waiting"],
            json!({"branch": "t0004-run", "waits_for": "merge", "shared": ["src/announce.rs"]})
        );
        assert_eq!(
            report["coordinated"],
            json!([
                "Coordinated: told 0002 (`a_0002`) before the first edit",
                "Coordinated: 0003 only waits, not told",
                "Coordinated: 0004 only waits, not told",
            ])
        );
        let path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/schemas/announce.v1.json");
        let schema: Value =
            serde_json::from_str(&fs::read_to_string(path).unwrap_or_else(|e| panic!("{e}")))
                .unwrap_or_else(|e| panic!("{e}"));
        let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
        assert!(validator.is_valid(&report), "{report:#}");
    }
    // 0004 is resumed, and 0003 ended with work left: both are told.
    events[9] = finish(4, "0003", "t0003-done", None);
    events.push(session(5, "t0004-run", "a_0004"));
    rewrite(&events);
    let report = announce(&[]);
    assert_eq!(
        addresses(&report, "tell"),
        ["a_0002", "a_0003", "a_0004"],
        "{report:#}"
    );
}

/// A branch git can't read is a warning, never a refusal, and its run
/// still isn't told.
#[test]
fn a_waiting_run_whose_branch_cant_be_read_is_a_warning() {
    let dir = project("waiting-unread", false);
    let at = |p: &str| dir.join(p).display().to_string();
    journal(
        &dir,
        &[
            json!({"branch": "t0001-announce", "kind": "start", "item": "0001", "worktree": at("")}),
            json!({"branch": "t0004-run", "kind": "start", "item": "0004", "worktree": at("wt/run")}),
            json!({"branch": "t0004-run", "kind": "finish", "item": "0004", "start": "E2",
                "outcome": "ended-unfinished", "waits": "merge"}),
        ],
    );
    // The branch the journal names is gone.
    git(&dir, &["branch", "-m", "t0004-run", "t0004-renamed"]);
    let out = crew(&dir, &["announce", "0001", "--json"]);
    assert!(out.status.success(), "{out:?}");
    assert!(
        stderr(&out).contains("the files `t0004-run` changes can't be read"),
        "{out:?}"
    );
    let report: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(report["left_out"][0]["reason"], "waiting");
    assert_eq!(report["left_out"][0]["waiting"].get("shared"), None);
    assert_eq!(
        report["coordinated"],
        json!(["Coordinated: 0004 only waits, not told"])
    );
}
