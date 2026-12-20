//! `shuyi-crew mcp` (ticket 0048): Shuyi Studio's MCP server for Codex,
//! JSON-RPC 2.0 over stdin and stdout, one message a line, with no async
//! runtime and no MCP crate.
//!
//! It offers one thing today: Codex's terminal status line. Codex finds it
//! as a tool whose `_meta["openai/ui"]` names a `statusline` resource, and
//! reads that resource with `resources/read` about once a second; each read
//! answers the store-only snapshot of `status --pane` (ticket 0045) as a
//! UI tree: a dot per piece in its state's colour, "3 of 13 landed", and
//! "1 needs you". It never runs the project's commands, changes no state
//! and sends nothing off the machine. In a repository without a
//! `shuyi-crew.ron` it offers no tool and its status line is empty
//! (`AGENTS.md`, rule 6). The waiting questions as forms are 3751's to add
//! here.

use std::collections::HashMap;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};
use shuyi_crew::git;
use shuyi_crew_plan::{Pane, RunState};

use crate::config;
use crate::status;

/// The `mcp` lines of the help.
pub const HELP: &str = "\
\x20 shuyi-crew mcp                  Shuyi Studio's MCP server for Codex, on
                                  stdin and stdout: the terminal's status
                                  line from the store alone (a dot per
                                  piece, \"3 of 13 landed\", \"1 needs you\");
                                  without a shuyi-crew.ron, no tool and an
                                  empty line (docs/studio-plugins.md)
";

/// The status line's resource.
pub const STATUS_URI: &str = "ui://shuyi-studio/status-line";

/// The status line's tool, the entrypoint Codex's `/statusline` lists.
pub const STATUS_TOOL: &str = "status_line";

/// The tool's words when the store can't be read.
const UNREADABLE: &str = "Shuyi Crew can't read its state here.";

/// The tool's words while the board holds no piece.
const EMPTY: &str = "No piece on the board yet.";

/// The tool's title and description, which Codex's picker shows.
const TITLE: &str = "Shuyi Studio";
const DESCRIPTION: &str = "Shuyi Crew's pieces at a glance: a dot per piece in its state's colour, how many landed, how many need you. Read-only.";

/// The key under which Codex hands a read the displayed thread's state.
const CODEX_STATE: &str = "com.openai/codex-statusline-state";

/// The protocol versions this server speaks; it answers the client's own
/// when it is one of them, else the last.
const VERSIONS: [&str; 4] = ["2024-11-05", "2025-03-26", "2025-06-18", "2025-11-25"];

/// The longest line read, so a runaway client can't fill the memory.
const LINE_CAP: usize = 4 * 1024 * 1024;

/// Runs the server on the process's stdin and stdout until stdin closes.
pub fn main() -> ExitCode {
    let here = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let stdin = io::stdin();
    let stdout = io::stdout();
    let mut server = Server::new(here);
    match server.serve(stdin.lock(), &mut stdout.lock()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("shuyi-crew: mcp: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The server: the folder it started in, and each folder's project root.
pub struct Server {
    here: PathBuf,
    roots: HashMap<PathBuf, Option<PathBuf>>,
}

impl Server {
    /// A server started in `here`.
    pub fn new(here: PathBuf) -> Self {
        Self {
            here,
            roots: HashMap::new(),
        }
    }

    /// Answers each request of `input` on `out`, one line each, until the
    /// input ends. A notification and a response get no answer.
    pub fn serve(&mut self, mut input: impl BufRead, out: &mut impl Write) -> io::Result<()> {
        let mut line = Vec::new();
        loop {
            line.clear();
            let cap = u64::try_from(LINE_CAP).unwrap_or(u64::MAX) + 1;
            let read = Read::take(&mut input, cap).read_until(b'\n', &mut line)?;
            if read == 0 {
                return Ok(());
            }
            if line.len() > LINE_CAP && line.last() != Some(&b'\n') {
                // Too long: skip to its end, and say so.
                let mut rest = Vec::new();
                input.read_until(b'\n', &mut rest)?;
                write_line(out, &error(&Value::Null, -32600, "the message is too long"))?;
                continue;
            }
            let text = String::from_utf8_lossy(&line);
            let text = text.trim();
            if text.is_empty() {
                continue;
            }
            if let Some(answer) = self.answer(text) {
                write_line(out, &answer)?;
            }
        }
    }

    /// The answer to one message, `None` for a notification or a response.
    pub fn answer(&mut self, text: &str) -> Option<Value> {
        let Ok(message) = serde_json::from_str::<Value>(text) else {
            return Some(error(&Value::Null, -32700, "the message isn't JSON"));
        };
        if !message.is_object() {
            return Some(error(&Value::Null, -32600, "the message isn't one request"));
        }
        let id = message.get("id").cloned();
        let Some(method) = message["method"].as_str() else {
            // A response to a request this server never sends, or junk.
            return id.map(|id| error(&id, -32600, "the message has no method"));
        };
        let result = self.call(method, &message["params"]);
        let id = id?;
        Some(match result {
            Ok(result) => json!({"jsonrpc": "2.0", "id": id, "result": result}),
            Err((code, why)) => error(&id, code, &why),
        })
    }

    fn call(&mut self, method: &str, params: &Value) -> Result<Value, (i64, String)> {
        match method {
            "initialize" => {
                let asked = params["protocolVersion"].as_str().unwrap_or_default();
                let version = VERSIONS
                    .iter()
                    .find(|v| **v == asked)
                    .unwrap_or(&VERSIONS[VERSIONS.len() - 1]);
                Ok(json!({
                    "protocolVersion": version,
                    "capabilities": {
                        "tools": {"listChanged": false},
                        "resources": {"listChanged": false},
                    },
                    "serverInfo": {
                        "name": "shuyi-studio",
                        "title": "Shuyi Studio",
                        "version": env!("CARGO_PKG_VERSION"),
                    },
                }))
            }
            "ping" => Ok(json!({})),
            "tools/list" => {
                let tools: Vec<Value> = if self.project(params).is_some() {
                    vec![status_tool()]
                } else {
                    Vec::new()
                };
                Ok(json!({"tools": tools}))
            }
            "tools/call" => {
                if params["name"].as_str() != Some(STATUS_TOOL) {
                    return Err((-32602, "no such tool".to_owned()));
                }
                let Some(root) = self.project(params) else {
                    return Err((-32602, "no such tool".to_owned()));
                };
                let text = snapshot(&root).map_or_else(
                    || UNREADABLE.to_owned(),
                    |p| plain_line(&p).unwrap_or_else(|| EMPTY.to_owned()),
                );
                Ok(json!({"content": [{"type": "text", "text": text}], "isError": false}))
            }
            "resources/list" => {
                let resources: Vec<Value> = if self.project(params).is_some() {
                    vec![json!({
                        "uri": STATUS_URI,
                        "name": "status-line",
                        "title": "Shuyi Studio",
                        "mimeType": "application/json",
                    })]
                } else {
                    Vec::new()
                };
                Ok(json!({"resources": resources}))
            }
            "resources/templates/list" => Ok(json!({"resourceTemplates": []})),
            "resources/read" => {
                if params["uri"].as_str() != Some(STATUS_URI) {
                    return Err((-32002, "no such resource".to_owned()));
                }
                let tree = self
                    .project(params)
                    .and_then(|root| snapshot(&root))
                    .map_or(Value::Null, |p| tree(&p));
                Ok(json!({"contents": [{
                    "uri": STATUS_URI,
                    "mimeType": "application/json",
                    "text": tree.to_string(),
                }]}))
            }
            m if m.starts_with("notifications/") => Ok(Value::Null),
            _ => Err((-32601, format!("no method `{method}`"))),
        }
    }

    /// The project root of the request's folder: the `cwd` Codex's state
    /// names, else the server's own; `None` outside a Crew project.
    fn project(&mut self, params: &Value) -> Option<PathBuf> {
        let dir = state_cwd(&params["_meta"][CODEX_STATE])
            .filter(|d| d.is_dir())
            .unwrap_or_else(|| self.here.clone());
        let top = self
            .roots
            .entry(dir.clone())
            .or_insert_with(|| toplevel(&dir))
            .clone()?;
        top.join(config::FILE).is_file().then_some(top)
    }
}

/// The status line's tool.
fn status_tool() -> Value {
    json!({
        "name": STATUS_TOOL,
        "title": TITLE,
        "description": DESCRIPTION,
        "inputSchema": {"type": "object", "properties": {}},
        "annotations": {"readOnlyHint": true, "openWorldHint": false},
        "_meta": {"openai/ui": {"type": "statusline", "resourceUri": STATUS_URI}},
    })
}

/// The first `cwd` the thread's state names, depth first.
fn state_cwd(state: &Value) -> Option<PathBuf> {
    match state {
        Value::Object(map) => {
            for key in ["cwd", "workspace_cwd", "workspaceCwd"] {
                if let Some(s) = map.get(key).and_then(Value::as_str)
                    && !s.is_empty()
                {
                    return Some(PathBuf::from(s));
                }
            }
            map.values().find_map(state_cwd)
        }
        _ => None,
    }
}

/// The root of the worktree `dir` is in, `None` outside one or without git.
fn toplevel(dir: &Path) -> Option<PathBuf> {
    let out = git::run(dir, &["rev-parse", "--show-toplevel"]).ok()?;
    let top = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    (out.status.success() && !top.is_empty()).then(|| PathBuf::from(top))
}

/// The snapshot, `None` when the store can't be read (said on stderr).
fn snapshot(root: &Path) -> Option<Pane> {
    status::pane_snapshot(root, None)
        .map_err(|e| eprintln!("shuyi-crew: mcp: the status line is empty: {e}"))
        .ok()
}

/// The states in the band's order, each with its badge's colour and its
/// glyph: a snag is a cross, as its red is the colour of needing you too.
const STATES: [(RunState, &str, &str); 6] = [
    (RunState::Working, "info", "●"),
    (RunState::NeedsYou, "danger", "●"),
    (RunState::Waiting, "warning", "●"),
    (RunState::Snag, "danger", "✕"),
    (RunState::Landed, "success", "●"),
    (RunState::Queued, "secondary", "●"),
];

/// How many runs are in `state`.
fn count(pane: &Pane, state: RunState) -> usize {
    pane.runs.iter().filter(|r| r.state == state).count()
}

/// How many things wait for the person: the runs that need them, or the
/// questions waiting, whichever the CLI counts more of (the mod's
/// `needsYou`).
fn needs_you(pane: &Pane) -> usize {
    count(pane, RunState::NeedsYou).max(usize::try_from(pane.questions).unwrap_or(usize::MAX))
}

/// "3 of 13 landed".
fn landed_line(pane: &Pane) -> String {
    format!(
        "{} of {} landed",
        count(pane, RunState::Landed),
        pane.runs.len()
    )
}

/// The status line as Codex's UI tree; `null`, which clears it, while the
/// board holds no piece (ticket 0110: the band draws nothing until then).
pub fn tree(pane: &Pane) -> Value {
    if pane.runs.is_empty() {
        return Value::Null;
    }
    let mut children: Vec<Value> = STATES
        .iter()
        .filter_map(|(state, colour, glyph)| {
            let n = count(pane, *state);
            (n > 0).then(|| {
                json!({"type": "badge", "props": {"color": colour}, "children": [glyph.repeat(n)]})
            })
        })
        .collect();
    children.push(json!({"type": "text", "children": [landed_line(pane)]}));
    let needs = needs_you(pane);
    if needs > 0 {
        children.push(json!({
            "type": "badge",
            "props": {"color": "danger"},
            "children": [format!("{needs} needs you")],
        }));
    }
    json!({"type": "row", "props": {"gap": 1}, "children": children})
}

/// The status line's words, `None` while the board holds no piece.
pub fn plain_line(pane: &Pane) -> Option<String> {
    if pane.runs.is_empty() {
        return None;
    }
    let dots: String = STATES
        .iter()
        .map(|(state, _, glyph)| glyph.repeat(count(pane, *state)))
        .collect();
    let needs = match needs_you(pane) {
        0 => String::new(),
        n => format!(" · {n} needs you"),
    };
    Some(format!("{dots} {}{needs}", landed_line(pane)))
}

/// Every text the server can show the person, for 0044's guard that
/// keeps ids, branches, paths and hold codes out of them: the tool's, and
/// the status line's over a board in every state.
#[cfg(test)]
pub fn every_user_text() -> Vec<String> {
    use shuyi_crew_plan::{PaneRun, Reviews};
    let runs = STATES
        .iter()
        .enumerate()
        .map(|(i, (state, _, _))| PaneRun {
            item: format!("{:04}", i + 1),
            title: Some(format!("t{:04}-branch at src/lib.rs", i + 1)),
            group: Some("exclusive".to_owned()),
            state: *state,
            reason: Some("cap".to_owned()),
            review: None,
            session: Some("local_x".to_owned()),
            at_work: true,
        })
        .collect();
    let pane = Pane {
        cap: None,
        goal: Some("E12 on t0001-x".to_owned()),
        level: None,
        runs,
        threads: Vec::new(),
        questions: 2,
        reviews: Reviews::default(),
        groups: Vec::new(),
        plan_age: None,
        me: Some("0001".to_owned()),
    };
    let mut texts: Vec<String> = [UNREADABLE, EMPTY, TITLE, DESCRIPTION]
        .iter()
        .map(|t| (*t).to_owned())
        .collect();
    texts.extend(plain_line(&pane));
    leaves(&tree(&pane), &mut texts);
    texts
}

/// Every string a UI tree draws.
#[cfg(test)]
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

fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "error": {"code": code, "message": message}})
}

fn write_line(out: &mut impl Write, value: &Value) -> io::Result<()> {
    let mut text = value.to_string();
    text.push('\n');
    out.write_all(text.as_bytes())?;
    out.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use shuyi_crew_plan::{PaneRun, Reviews};

    fn run(item: &str, state: RunState) -> PaneRun {
        PaneRun {
            item: item.to_owned(),
            title: Some("Shadows".to_owned()),
            group: Some("Lighting".to_owned()),
            state,
            reason: None,
            review: None,
            session: None,
            at_work: false,
        }
    }

    fn pane(runs: Vec<PaneRun>, questions: u32) -> Pane {
        Pane {
            cap: None,
            goal: Some("3D rendering".to_owned()),
            level: None,
            runs,
            threads: Vec::new(),
            questions,
            reviews: Reviews::default(),
            groups: Vec::new(),
            plan_age: None,
            me: None,
        }
    }

    #[test]
    fn an_empty_board_clears_the_line() {
        let empty = pane(Vec::new(), 0);
        assert_eq!(tree(&empty), Value::Null);
        assert_eq!(plain_line(&empty), None);
    }

    #[test]
    fn the_line_counts_each_state_and_who_needs_you() {
        let p = pane(
            vec![
                run("0001", RunState::Working),
                run("0002", RunState::Landed),
                run("0003", RunState::Landed),
                run("0004", RunState::NeedsYou),
                run("0005", RunState::Snag),
            ],
            0,
        );
        assert_eq!(
            plain_line(&p).as_deref(),
            Some("●●✕●● 2 of 5 landed · 1 needs you")
        );
        let t = tree(&p);
        assert_eq!(t["type"], "row");
        let kids = t["children"].as_array().cloned().unwrap_or_default();
        assert_eq!(kids.len(), 6, "{t}");
        assert_eq!(kids[1]["props"]["color"], "danger");
        assert_eq!(kids[3]["children"][0], "●●");
        // More questions than needs-you runs: the questions count.
        assert!(
            plain_line(&pane(vec![run("0001", RunState::Working)], 3))
                .is_some_and(|l| l.ends_with("3 needs you"))
        );
    }

    #[test]
    fn a_notification_gets_no_answer_and_a_bad_line_an_error() {
        let mut s = Server::new(std::env::temp_dir());
        assert_eq!(
            s.answer(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#),
            None
        );
        let bad = s.answer("{not json").unwrap_or_default();
        assert_eq!(bad["error"]["code"], -32700);
        let unknown = s
            .answer(r#"{"jsonrpc":"2.0","id":7,"method":"nope"}"#)
            .unwrap_or_default();
        assert_eq!(unknown["id"], 7);
        assert_eq!(unknown["error"]["code"], -32601);
    }
}
