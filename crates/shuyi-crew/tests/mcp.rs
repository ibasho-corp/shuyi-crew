//! `shuyi-crew mcp`, Shuyi Studio's MCP server for Codex (ticket 0048),
//! over a fixture store: `initialize`, the status line's tool and resource,
//! its update after a journal event, and nothing in a repository without a
//! `shuyi-crew.ron`. Every project command of the fixture fails and writes
//! a marker, so a read that ran one shows.

use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{Value, json};

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("mcp")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    dir
}

/// A folder outside every repository and every `shuyi-crew.ron`.
fn outside(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("shuyi-crew-mcp-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    dir
}

fn repo(dir: &Path) {
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
}

/// The command that writes `ran.txt` and fails.
fn failing() -> String {
    if cfg!(windows) {
        "echo ran> ran.txt & exit 1".to_owned()
    } else {
        "echo ran > ran.txt; exit 1".to_owned()
    }
}

/// A Crew project in `dir` whose every command fails and leaves `ran.txt`.
fn project(dir: &Path) {
    let f = failing();
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: {f:?},\n        \
         footprint: {f:?},\n        conflicts: {f:?},\n        resources: Some({f:?}),\n        \
         checks: [{f:?}],\n    ),\n    session: Some((cores: 1, memory_mib: 1, disk_mib: 1)),\n)\n"
    );
    fs::write(dir.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    repo(dir);
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
}

/// Appends an event of `kind` on `branch` to `dir`'s journal, as the store
/// writes one. Returns its id.
fn append(dir: &Path, branch: &str, kind: &Value) -> String {
    let path = dir.join(".git").join("shuyi-crew").join("journal.jsonl");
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

/// A running `shuyi-crew mcp` in `dir`.
struct Server {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next: u64,
}

impl Server {
    fn start(dir: &Path) -> Self {
        let mut child = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
            .arg("mcp")
            .current_dir(dir)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
        let stdin = child.stdin.take().unwrap_or_else(|| panic!("no stdin"));
        let stdout = BufReader::new(child.stdout.take().unwrap_or_else(|| panic!("no stdout")));
        Self {
            child,
            stdin,
            stdout,
            next: 1,
        }
    }

    fn send(&mut self, message: &Value) {
        writeln!(self.stdin, "{message}").unwrap_or_else(|e| panic!("{e}"));
        self.stdin.flush().unwrap_or_else(|e| panic!("{e}"));
    }

    /// The answer to `method` with `params`.
    fn ask(&mut self, method: &str, params: &Value) -> Value {
        let id = self.next;
        self.next += 1;
        self.send(&json!({"jsonrpc": "2.0", "id": id, "method": method, "params": params}));
        let mut line = String::new();
        self.stdout
            .read_line(&mut line)
            .unwrap_or_else(|e| panic!("{e}"));
        let answer: Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"));
        assert_eq!(answer["jsonrpc"], "2.0", "{answer}");
        assert_eq!(answer["id"], id, "{answer}");
        answer
    }

    /// `initialize`, then the `initialized` notification, which gets no
    /// answer.
    fn init(&mut self) -> Value {
        let answer = self.ask(
            "initialize",
            &json!({"protocolVersion": "2025-06-18", "capabilities": {}, "clientInfo": {"name": "codex", "version": "0"}}),
        );
        self.send(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"}));
        answer
    }

    /// The status line's UI tree, as `resources/read` answers it.
    fn line(&mut self, meta: &Value) -> Value {
        let answer = self.ask(
            "resources/read",
            &json!({"uri": "ui://shuyi-studio/status-line", "_meta": meta}),
        );
        let contents = &answer["result"]["contents"];
        assert_eq!(contents.as_array().map(Vec::len), Some(1), "{answer}");
        assert_eq!(contents[0]["mimeType"], "application/json", "{answer}");
        let text = contents[0]["text"].as_str().unwrap_or_default();
        assert!(text.len() <= 64 * 1024, "the tree's cap");
        serde_json::from_str(text).unwrap_or_else(|e| panic!("{e}: {text}"))
    }

    fn tools(&mut self) -> Vec<Value> {
        self.ask("tools/list", &json!({}))["result"]["tools"]
            .as_array()
            .cloned()
            .unwrap_or_else(|| panic!("no tools array"))
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Every string a UI tree draws.
fn leaves(tree: &Value, out: &mut Vec<String>) {
    match tree {
        Value::String(s) => out.push(s.clone()),
        Value::Array(a) => a.iter().for_each(|v| leaves(v, out)),
        Value::Object(o) => {
            if let Some(kids) = o.get("children") {
                leaves(kids, out);
            }
        }
        _ => {}
    }
}

/// The words of a tree, its strings joined by a space.
fn words(tree: &Value) -> String {
    let mut all = Vec::new();
    leaves(tree, &mut all);
    all.join(" ")
}

#[test]
fn the_status_line_reads_the_store_and_follows_a_journal_event() {
    let dir = folder("board");
    project(&dir);
    let mut server = Server::start(&dir);
    let init = server.init();
    assert_eq!(init["result"]["protocolVersion"], "2025-06-18", "{init}");
    assert_eq!(init["result"]["serverInfo"]["name"], "shuyi-studio");
    assert!(init["result"]["capabilities"]["resources"].is_object());

    // The one tool, Codex's status line entrypoint.
    let tools = server.tools();
    assert_eq!(tools.len(), 1, "{tools:?}");
    assert_eq!(tools[0]["name"], "status_line");
    assert_eq!(
        tools[0]["_meta"]["openai/ui"],
        json!({"entrypoints": [
            {"type": "statusline", "resourceUri": "ui://shuyi-studio/status-line"}
        ]})
    );

    // No course: an empty line, in words too, and neither read makes the
    // store the project doesn't have yet.
    assert_eq!(server.line(&json!({})), Value::Null);
    let call = server.ask("tools/call", &json!({"name": "status_line"}));
    assert_eq!(call["result"]["isError"], false, "{call}");
    assert!(
        !dir.join(".git").join("shuyi-crew").exists(),
        "a read made the store"
    );

    // A course of two, one at work and one landed.
    append(
        &dir,
        "main",
        &json!({"kind": "course", "goal": "0001,0002", "items": ["0001", "0002"], "fill": false}),
    );
    let first = append(
        &dir,
        "t0001-a",
        &json!({"kind": "start", "item": "0001", "worktree": "elsewhere"}),
    );
    let landed = append(
        &dir,
        "t0002-a",
        &json!({"kind": "start", "item": "0002", "worktree": "elsewhere"}),
    );
    append(
        &dir,
        "main",
        &json!({"kind": "finish", "item": "0002", "outcome": "landed", "start": landed}),
    );
    let before = server.line(&json!({}));
    assert_eq!(before["type"], "row", "{before}");
    assert_eq!(words(&before), "● ● 1 of 2 landed", "{before}");
    assert_eq!(before["children"][0]["props"]["color"], "info");

    // Its worker asks the user: the next read says so.
    append(
        &dir,
        "t0001-a",
        &json!({"kind": "ask", "item": "0001", "start": first}),
    );
    let after = server.line(&json!({}));
    assert_eq!(words(&after), "● ● 1 of 2 landed 1 needs you", "{after}");
    assert_eq!(after["children"][0]["props"]["color"], "danger");

    // The tool says the same in words.
    let called = server.ask(
        "tools/call",
        &json!({"name": "status_line", "arguments": {}}),
    );
    assert_eq!(
        called["result"]["content"][0]["text"], "●● 1 of 2 landed · 1 needs you",
        "{called}"
    );

    // No string it drew names an id, a branch or a path.
    let mut texts = Vec::new();
    leaves(&after, &mut texts);
    for text in &texts {
        for banned in ["0001", "0002", "t0001", "E1", "/", "\\"] {
            assert!(!text.contains(banned), "{banned} in {text}");
        }
    }

    // An unknown resource, tool and method are errors; ping answers.
    let bad = server.ask("resources/read", &json!({"uri": "ui://other"}));
    assert!(bad["error"]["code"].is_i64(), "{bad}");
    let bad = server.ask("tools/call", &json!({"name": "answer"}));
    assert!(bad["error"]["code"].is_i64(), "{bad}");
    let bad = server.ask("sampling/createMessage", &json!({}));
    assert_eq!(bad["error"]["code"], -32601, "{bad}");
    assert_eq!(server.ask("ping", &json!({}))["result"], json!({}));

    assert!(
        !dir.join("ran.txt").exists(),
        "a read ran a project command"
    );
}

#[test]
fn the_thread_cwd_codex_hands_a_read_names_the_project() {
    let dir = folder("thread");
    project(&dir);
    append(
        &dir,
        "main",
        &json!({"kind": "course", "goal": "0001", "items": ["0001"], "fill": false}),
    );
    append(
        &dir,
        "t0001-a",
        &json!({"kind": "start", "item": "0001", "worktree": "elsewhere"}),
    );
    // The server starts outside every project; the read's state names it.
    let away = outside("thread");
    let mut server = Server::start(&away);
    server.init();
    assert_eq!(server.line(&json!({})), Value::Null);
    let meta =
        json!({"com.openai/codex-statusline-state": {"thread": {"cwd": dir.to_string_lossy()}}});
    assert_eq!(words(&server.line(&meta)), "● 0 of 1 landed");
}

/// A folder that comes to lie in another checkout is asked of git again:
/// the line never draws the board of the project it was in before.
#[test]
fn a_folder_that_becomes_another_checkout_draws_its_own_board() {
    let dir = folder("moved");
    project(&dir);
    append(
        &dir,
        "main",
        &json!({"kind": "course", "goal": "0001", "items": ["0001"], "fill": false}),
    );
    append(
        &dir,
        "t0001-a",
        &json!({"kind": "start", "item": "0001", "worktree": "elsewhere"}),
    );
    let inner = dir.join("inner");
    fs::create_dir_all(&inner).unwrap_or_else(|e| panic!("{e}"));
    let away = outside("moved");
    let mut server = Server::start(&away);
    server.init();
    let meta = json!({"com.openai/codex-statusline-state": {"cwd": inner.to_string_lossy()}});
    assert_eq!(words(&server.line(&meta)), "● 0 of 1 landed");
    // `inner` becomes a project of its own, with no piece on its board.
    project(&inner);
    assert_eq!(server.line(&meta), Value::Null);
}

#[test]
fn without_a_ron_it_offers_no_tool_and_an_empty_line() {
    let plain = folder("no-ron");
    repo(&plain);
    let away = outside("no-ron");
    for dir in [&plain, &away] {
        let mut server = Server::start(dir);
        let init = server.init();
        assert!(init["result"]["protocolVersion"].is_string(), "{init}");
        assert_eq!(server.tools(), Vec::<Value>::new());
        let resources = server.ask("resources/list", &json!({}));
        assert_eq!(resources["result"]["resources"], json!([]), "{resources}");
        assert_eq!(server.line(&json!({})), Value::Null);
        let call = server.ask("tools/call", &json!({"name": "status_line"}));
        assert!(call["error"].is_object(), "{call}");
    }
}

#[test]
fn a_bad_line_is_answered_and_the_server_goes_on() {
    let dir = folder("bad");
    project(&dir);
    let mut server = Server::start(&dir);
    writeln!(server.stdin, "{{not json").unwrap_or_else(|e| panic!("{e}"));
    let mut line = String::new();
    server
        .stdout
        .read_line(&mut line)
        .unwrap_or_else(|e| panic!("{e}"));
    let answer: Value = serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(answer["error"]["code"], -32700, "{answer}");
    assert!(server.init()["result"].is_object());
}

/// Ticket 0048: `harness --json` shows Codex's cells as `harnesses.ron`
/// writes them: the elicitation cell corrected, each re-checked cell dated.
#[test]
fn harness_json_shows_codexs_cells_as_written() {
    let dir = outside("harness");
    let out = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["harness", "--json"])
        .current_dir(&dir)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    assert!(out.status.success(), "{out:?}");
    let all: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}"));
    let codex = all["harnesses"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|h| h["name"] == "codex")
        .unwrap_or_else(|| panic!("no codex: {all}"));
    let cell = |row: &str| {
        codex["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| r["row"] == row)
            .map_or_else(|| panic!("no {row}"), |r| r["cell"].clone())
    };
    let questions = cell("StructuredQuestions");
    let known = questions["Known"].as_str().unwrap_or_default();
    assert!(known.contains("`on-request`"), "{questions}");
    assert!(known.contains("2026-12-19"), "{questions}");
    assert!(
        !codex
            .to_string()
            .contains("only with a granular approval policy"),
        "{codex}"
    );
    for row in [
        "ParallelWorkers",
        "ClaimOnWrite",
        "RefuseSubagentSpawn",
        "UnansweredPermissionPrompt",
        "ReportsWaitingForInput",
        "ListAndStopSessions",
    ] {
        let c = cell(row);
        let text = c["Known"].as_str().unwrap_or_default();
        assert!(text.contains("2026-12-"), "{row}: {c}");
    }
}

/// A path that becomes another clone's worktree, its first clone still
/// there: the root is the same, the board isn't (ticket 0196, review of
/// PR #148).
#[test]
fn a_path_reused_by_another_clone_draws_that_clones_board() {
    let top = folder("reused");
    let (one, two) = (top.join("one"), top.join("two"));
    for (dir, items) in [(&one, &["0001"][..]), (&two, &["0001", "0002"])] {
        fs::create_dir_all(dir).unwrap_or_else(|e| panic!("{e}"));
        project(dir);
        append(
            dir,
            "main",
            &json!({"kind": "course", "goal": items.join(","), "items": items, "fill": false}),
        );
    }
    let shared = top.join("shared");
    let path = shared.to_string_lossy().into_owned();
    git(&one, &["worktree", "add", "--quiet", "-b", "w", &path]);
    let mut server = Server::start(&outside("reused"));
    server.init();
    let meta = json!({"com.openai/codex-statusline-state": {"cwd": path}});
    let first = words(&server.line(&meta));
    assert!(first.contains("of 1 landed"), "{first}");
    fs::remove_dir_all(&shared).unwrap_or_else(|e| panic!("{e}"));
    git(&two, &["worktree", "add", "--quiet", "-b", "w", &path]);
    let second = words(&server.line(&meta));
    assert!(second.contains("of 2 landed"), "{second}");
}
