//! `shuyi-crew hook <harness> <event>`: the one command every Shuyi
//! Studio hook calls (ticket 0044, `docs/studio-hooks.md`). It reads the
//! harness's hook JSON on standard input, finds the project's root from
//! the input's `cwd`, and answers in that harness's own JSON, or not at
//! all.
//!
//! - It fails open (`AGENTS.md` rule 6): with no `shuyi-crew.ron` at the
//!   root, or no root, it prints nothing and exits 0, before reading
//!   anything else. It exits 0 always.
//! - Where it can't do its own work in a Crew repository (an unreadable
//!   store, a failing `resources` command, git missing), it adds one line
//!   per session naming the checks that are off (3731's clause).
//! - It only refuses (`deny`) or adds context: it never answers `allow` or
//!   `ask`, and never prints `updatedPermissions` or `setMode`.
//! - Its output is valid JSON or empty: Grok Build's permission hooks block
//!   on malformed JSON, even with exit 0.
//! - It sends nothing anywhere but git's own calls: the commit's claim,
//!   and the claim refs' fetch of an edit's check.

use std::fmt::Write as _;
use std::io::Read;
use std::path::{Component, Path, PathBuf};
use std::process::ExitCode;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use crate::claim;
use crate::config;
use crate::git;
use crate::joined;
use crate::live;
use crate::rehydrate;
use crate::size_hook;
use crate::stophook;
use crate::store::{Store, Writer};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew hook <harness> <event>
                                  the one command Shuyi Studio's hooks call:
                                  reads the harness's hook JSON on standard
                                  input (8 MiB at most) and answers in its
                                  JSON, or nothing; <harness> is claude-code,
                                  codex or grok-build, <event> the harness's
                                  own name for it (docs/studio-hooks.md).
                                  Without a shuyi-crew.ron at the root of
                                  the input's cwd it prints nothing; exit 0
                                  always
";

/// The most bytes of hook input it reads (2925 row 63, as 3731 cites it).
pub const CAP: usize = 8 * 1024 * 1024;

/// A harness whose hook JSON it speaks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Harness {
    /// Claude Code.
    ClaudeCode,
    /// Codex, whose hook JSON is Claude Code's.
    Codex,
    /// Grok Build (Cursor until 2026-11-30).
    GrokBuild,
}

impl Harness {
    /// Every harness.
    pub const ALL: [Harness; 3] = [Harness::ClaudeCode, Harness::Codex, Harness::GrokBuild];

    /// Its word on the command line.
    pub fn word(self) -> &'static str {
        match self {
            Harness::ClaudeCode => "claude-code",
            Harness::Codex => "codex",
            Harness::GrokBuild => "grok-build",
        }
    }

    fn parse(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|h| h.word() == word)
    }

    /// The events it takes, by the harness's own names.
    pub fn events(self) -> &'static [(&'static str, Event)] {
        match self {
            Harness::ClaudeCode => &[
                ("PreToolUse", Event::PreToolUse),
                ("Stop", Event::Stop),
                ("PreCompact", Event::PreCompact),
                ("SessionStart", Event::SessionStart),
                ("SubagentStart", Event::SubagentStart),
                ("SubagentStop", Event::SubagentStop),
                ("PermissionRequest", Event::PermissionRequest),
                ("UserPromptSubmit", Event::UserPrompt),
            ],
            Harness::Codex => &[
                ("PreToolUse", Event::PreToolUse),
                ("Stop", Event::Stop),
                ("SessionStart", Event::SessionStart),
                ("SubagentStop", Event::SubagentStop),
            ],
            Harness::GrokBuild => &[
                ("preToolUse", Event::PreToolUse),
                ("beforeShellExecution", Event::BeforeShell),
                ("preCompact", Event::PreCompact),
                ("postToolUse", Event::PostToolUse),
                ("subagentStart", Event::SubagentStart),
                ("subagentStop", Event::SubagentStop),
            ],
        }
    }
}

/// A hook event it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Event {
    /// Before a tool runs: an edit's check, or a shell command's.
    PreToolUse,
    /// Before a shell command runs (Grok Build's).
    BeforeShell,
    /// The conductor's turn ends (3732's stop hook).
    Stop,
    /// Before a compaction: the handoff is written (ticket 0042).
    PreCompact,
    /// A session starts; on `compact`, the state is re-injected.
    SessionStart,
    /// After a tool ran (Grok Build's): the re-inject a `preCompact`
    /// recorded, once.
    PostToolUse,
    /// A sub-agent starts: Grok Build's may refuse it (the ceiling);
    /// Claude Code's binds the spawn it was let through as.
    SubagentStart,
    /// A sub-agent stops: its record goes.
    SubagentStop,
    /// A tool call is about to ask the user for permission (Claude
    /// Code's): a conductor's worker's is denied while nobody answers
    /// (ticket 0142).
    PermissionRequest,
    /// A prompt is submitted: its digests are recorded, for `scope amend`
    /// (ticket 0158). It never answers anything.
    UserPrompt,
}

impl Event {
    /// Whether it may refuse the call it runs before: unreadable input
    /// then refuses it, rather than let it through unchecked.
    fn refuses(self) -> bool {
        matches!(self, Event::PreToolUse | Event::BeforeShell)
    }
}

/// What the hook answers, before it is put in the harness's JSON.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Nothing: the call goes on as the harness's own rules say.
    Nothing,
    /// Refuse the call: the agent's text and the user's.
    Deny {
        /// What happened and the next step, for the agent.
        agent: String,
        /// One calm line for the user.
        user: String,
    },
    /// Add context for the agent, and maybe a line for the user.
    Context {
        /// For the agent.
        agent: String,
        /// For the user, where the harness shows it.
        user: Option<String>,
    },
    /// Continue the conductor's turn with this next action (`Stop`).
    Continue(String),
}

/// The agent's text when the hook's input can't be read in a Crew
/// repository.
fn unreadable(why: &str) -> Answer {
    Answer::Deny {
        agent: format!(
            "the hook couldn't read its input ({why}), so this call is refused rather than let \
             through unchecked: Shuyi Crew checks claims here. This is not a question for the \
             user. Try the call again; if it is refused again, report it: `shuyi-crew problem \
             <item> --kind tool --what <text>`."
        ),
        user: UNREADABLE_USER.to_owned(),
    }
}

/// The user's text when the hook's input can't be read.
pub const UNREADABLE_USER: &str =
    "Shuyi Crew couldn't read this step, so it held it back. Nothing for you to do.";

/// The user's text when a commit's claim couldn't be made (a push that
/// timed out, a claim another step of the same work hadn't finished).
pub const NOT_CLAIMED_USER: &str = "Shuyi Crew couldn't confirm in time that this step's \
changes are free to commit, so it held the commit back. Nothing for you to do.";

/// The user's text of the failure line.
pub const FAILURE_USER: &str =
    "Shuyi Crew's checks on edits and commits are off for this session. Nothing for you to do.";

/// The failure line: Shuyi Crew can't do its work here, and which checks
/// are off.
fn failure_line(why: &str) -> Answer {
    Answer::Context {
        agent: format!(
            "Shuyi Crew's checks are off in this session ({why}): edits and commits here aren't \
             checked against other runs' claims, and the conductor's loop check doesn't run, \
             until it can work again; `land` still checks claims before anything lands. This \
             is said once a session, and is not a question for the user."
        ),
        user: Some(FAILURE_USER.to_owned()),
    }
}

/// Every user text a hook can write, for the guard that keeps ids,
/// branches, paths and hold codes out of them (ticket 0044): its own,
/// and every one a claim refusal or a check writes.
#[cfg(test)]
pub fn every_user_text() -> Vec<String> {
    let mut texts = claim::every_user_text();
    texts.push(NOT_CLAIMED_USER.to_owned());
    texts.push(DENIED_USER.to_owned());
    texts.push(crate::unwatched::a_let_go());
    // Shuyi Studio's status line for Codex (ticket 0048).
    texts.extend(crate::mcp::every_user_text());
    for answer in [unreadable("x"), failure_line("x")] {
        match answer {
            Answer::Deny { user, .. } => texts.push(user),
            Answer::Context { user, .. } => texts.extend(user),
            Answer::Nothing | Answer::Continue(_) => {}
        }
    }
    texts
}

/// Runs the hook with `args`, `<harness> <event>`. Exit 0 always.
pub fn main(args: &[&str]) -> ExitCode {
    run_main(args, false)
}

/// `shuyi-crew stop-hook`, `hook claude-code Stop`'s old name: as it did,
/// empty input is no input, its folder the process's (ticket 3732).
pub fn legacy_stop() -> ExitCode {
    run_main(&["claude-code", "Stop"], true)
}

/// [`main`], with `empty_is_none`: empty input reads as `{}`.
fn run_main(args: &[&str], empty_is_none: bool) -> ExitCode {
    let [h, e] = args else {
        eprintln!("shuyi-crew: hook takes <harness> <event>: nothing done (the hook fails open)");
        return ExitCode::SUCCESS;
    };
    let Some(harness) = Harness::parse(h) else {
        eprintln!(
            "shuyi-crew: hook: no harness `{h}` (claude-code, codex, grok-build): nothing done (the hook fails open)"
        );
        return ExitCode::SUCCESS;
    };
    let Some(&(name, event)) = harness.events().iter().find(|(w, _)| w == e) else {
        eprintln!(
            "shuyi-crew: hook: `{h}` has no event `{e}` here: nothing done (the hook fails open)"
        );
        return ExitCode::SUCCESS;
    };
    let input = input().clone().map(|bytes| {
        if empty_is_none && bytes.iter().all(u8::is_ascii_whitespace) {
            b"{}".to_vec()
        } else {
            bytes
        }
    });
    let here = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    let answer = run(harness, event, input, &here);
    if let Some(json) = render(harness, name, &answer) {
        println!("{json}");
    }
    ExitCode::SUCCESS
}

/// This hook call's standard input, at most [`CAP`] bytes, read once: the
/// hand-off reads it first, to find the folder it names (ticket 0138), and
/// the hook answers from the same bytes where no build is handed them.
pub fn input() -> &'static Result<Vec<u8>, String> {
    static INPUT: OnceLock<Result<Vec<u8>, String>> = OnceLock::new();
    INPUT.get_or_init(|| read_capped(std::io::stdin().lock(), CAP))
}

/// Reads at most `cap` bytes of `input`: more is an error, as is one that
/// can't be read.
pub fn read_capped(input: impl Read, cap: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    input
        .take(u64::try_from(cap).unwrap_or(u64::MAX).saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| format!("its input can't be read: {e}"))?;
    if bytes.len() > cap {
        return Err(format!("its input passes the {cap}-byte cap"));
    }
    Ok(bytes)
}

/// Where the hook stands.
enum Root {
    /// The worktree the folder is in.
    Found(git::Place),
    /// The folder is in no repository.
    None,
    /// `git` can't run.
    NoGit,
}

/// The worktree `dir` is in: its root, its clone and its writer, in one
/// git process, since a user pays for it at every edit (ticket 0196).
fn find_root(dir: &Path) -> Root {
    // `git::place` fails only when `git` doesn't start.
    match git::place(dir) {
        Err(_) => Root::NoGit,
        Ok(Some(place)) => Root::Found(place),
        Ok(None) => Root::None,
    }
}

/// A hook's input as its JSON object, or why it is none.
fn parse_input(bytes: &[u8]) -> Result<Value, String> {
    let value: Value = serde_json::from_slice(bytes)
        .map_err(|e| format!("its input isn't the hook's JSON: {e}"))?;
    if value.is_object() {
        Ok(value)
    } else {
        Err("its input isn't a JSON object".to_owned())
    }
}

/// The folder a hook call is for, from its input's `bytes`: the hand-off
/// goes by it, and [`run`] by the same reading (ticket 0138). `None` where
/// the input names no folder that is there: the process's own is meant.
pub fn folder_named(bytes: &[u8]) -> Option<PathBuf> {
    input_cwd(&parse_input(bytes).ok()?)
}

/// The answer of `harness`'s `event` hook to `input` (its bytes, or why
/// they can't be read), `here` the process's folder.
pub fn run(harness: Harness, event: Event, input: Result<Vec<u8>, String>, here: &Path) -> Answer {
    let began = Instant::now();
    let parsed = input.and_then(|bytes| parse_input(&bytes));
    // `grok` runs Claude Code's plugins too (its docs, 2026-12-20): there
    // the Grok Build plugin's hook answers, and this one says nothing, so
    // one call gets one answer (ticket 0049).
    if harness == Harness::ClaudeCode && run_by_grok(parsed.as_ref().ok()) {
        return Answer::Nothing;
    }
    let cwd = parsed
        .as_ref()
        .ok()
        .and_then(input_cwd)
        .unwrap_or_else(|| here.to_path_buf());
    let place = match find_root(&cwd) {
        Root::Found(place) if place.root.join(config::FILE).is_file() => place,
        Root::Found(_) | Root::None => return Answer::Nothing,
        Root::NoGit if event == Event::UserPrompt => return Answer::Nothing,
        Root::NoGit => {
            // No git to find the root: a `shuyi-crew.ron` in the folder or
            // a parent says this is a Crew project, whose checks are off.
            return if cwd.ancestors().any(|d| d.join(config::FILE).is_file()) {
                failure_line("`git` can't run, so the claim checks are off")
            } else {
                Answer::Nothing
            };
        }
    };
    let root = place.root.clone();
    let input = match parsed {
        Ok(input) => input,
        Err(why) if event.refuses() => return unreadable(&why),
        Err(_) => return Answer::Nothing,
    };
    let session = input["session_id"]
        .as_str()
        .or_else(|| input["conversation_id"].as_str())
        .or_else(|| input["sessionId"].as_str())
        .unwrap_or_default()
        .to_owned();
    if event == Event::UserPrompt {
        // Said to nobody but standard error: a prompt no record holds only
        // makes `scope amend` refuse it.
        if let Err(e) = crate::scope::record(&root, &session, &input) {
            eprintln!("shuyi-crew: the prompt's digest wasn't recorded: {e}");
        }
        return Answer::Nothing;
    }
    let once = |why: String| failure(&root, &session, &why);
    let config = match config::load(&root) {
        Ok(Some(config)) => config,
        Ok(None) => return Answer::Nothing,
        Err(e) => return once(e),
    };
    shuyi_crew::deadline::set(config.deadlines.get());
    let call = Call {
        place: &place,
        root: &root,
        cwd: &cwd,
        config: &config,
        began,
    };
    let shell = |command: &str, shell| call.noted(&config, &session, command, shell);
    let done = match event {
        Event::PreCompact
        | Event::SessionStart
        | Event::PostToolUse
        | Event::SubagentStart
        | Event::SubagentStop => lifecycle(harness, event, &place, &session, &input),
        Event::Stop => {
            let sub_agent = agent_of(&input).is_some();
            stophook::answer(harness.word(), &root, &config, &session, sub_agent, &input)
        }
        Event::BeforeShell => call.shell(input["command"].as_str().unwrap_or_default()),
        Event::PermissionRequest => permission(&root, &session, &input),
        // Answered above, before the project's file is read.
        Event::UserPrompt => Ok(Answer::Nothing),
        Event::PreToolUse => {
            let (tool, tool_input) = tool_of(&input);
            match (harness, tool) {
                // The sub-agent ceiling (ticket 0042).
                (Harness::ClaudeCode, "Agent" | "Task") | (Harness::Codex, "spawn_agent") => {
                    let key = input["tool_use_id"]
                        .as_str()
                        .map_or_else(|| fresh_key(&session), str::to_owned);
                    ceiling(&place, &input, &key, None)
                }
                (Harness::ClaudeCode, "Bash") => shell(
                    tool_input["command"].as_str().unwrap_or_default(),
                    Shell::Posix,
                ),
                (Harness::Codex, "Bash") | (Harness::GrokBuild, "Shell") => {
                    call.shell(tool_input["command"].as_str().unwrap_or_default())
                }
                // Claude Code's PowerShell tool, on Windows (ticket 0105).
                (Harness::ClaudeCode, "PowerShell") => shell(
                    tool_input["command"].as_str().unwrap_or_default(),
                    Shell::PowerShell,
                ),
                (Harness::Codex, "apply_patch") => call.edit(&patch_paths(tool_input)),
                (
                    Harness::ClaudeCode | Harness::Codex,
                    "Edit" | "Write" | "MultiEdit" | "NotebookEdit",
                )
                | (Harness::GrokBuild, "Write") => call.edit(&edit_paths(tool_input)),
                _ => Ok(Answer::Nothing),
            }
        }
    };
    done.unwrap_or_else(once)
}

/// The user's line when a worker's permission request is denied.
pub const DENIED_USER: &str = "Shuyi Crew turned down a step that needed your approval, since \
you are away. Nothing for you to do now: it is in the end report.";

/// The most bytes of a denied call the journal keeps.
const DENIED_CALL: usize = 200;

/// The longest wait, in seconds, for the store's lock to journal a denial:
/// well inside the 5 seconds the proposed hook entry gives the call.
const DENIED_LOCK_SECS: u64 = 2;

/// A permission request (ticket 0142). A conductor's worker (the
/// sub-agent whose handle is on an open start, or the chat of its own in
/// an open start's worktree, ticket 0226) gets no answer while the mode is
/// hands-off, so its request is denied, not left waiting, and the denial
/// journaled. Any other request (the user's own session, the conductor's, a
/// worker while the user attends) is left to the harness: the user answers
/// it. It never allows a call, and never touches a permission rule.
fn permission(root: &Path, session: &str, input: &Value) -> Result<Answer, String> {
    let store = crate::store::Store::open(root)?;
    let events = store.events()?;
    if crate::course::attention(&events) != shuyi_crew_plan::Attention::HandsOff {
        return Ok(Answer::Nothing);
    }
    let agent = agent_of(input);
    // A chat's hooks name no agent, and their session id is not the app's
    // handle: its worktree says whose it is. The conductor may have stepped
    // into that folder, and its own requests are the user's to answer.
    if agent.is_none() && crate::scope::is_conductor(&store, session) {
        return Ok(Answer::Nothing);
    }
    let Some(start) = crate::store::open_starts(&events)
        .into_iter()
        .find(|s| match agent {
            Some(agent) => crate::store::session_of(&events, s).as_deref() == Some(agent),
            None => stophook::made_in(s, root) && crate::now::conducted_chat(&events, s),
        })
    else {
        return Ok(Answer::Nothing);
    };
    let item = crate::store::start_item(start).cloned().unwrap_or_default();
    let tool = input["tool_name"].as_str().unwrap_or("?").to_owned();
    let call = denied_call(&input["tool_input"]);
    // The request is already a hands-off worker's: it is denied even when
    // the denial can't be journaled, and the lock is waited on only
    // briefly, so the answer reaches the harness within the hook's timeout
    // rather than leaving the worker at a prompt nobody answers.
    let journaled = store.lock_within(DENIED_LOCK_SECS).and_then(|locked| {
        locked.append(
            crate::store::Kind::Denied {
                item: item.clone(),
                start: start.id.clone(),
                tool: tool.clone(),
                call,
            },
            &crate::store::Writer::here(root),
        )
    });
    if let Err(e) = journaled {
        eprintln!("shuyi-crew: the denial of {item}'s `{tool}` call wasn't journaled: {e}");
    }
    Ok(Answer::Deny {
        agent: format!(
            "denied, not paused: this `{tool}` call is outside what the user's settings allow, \
             and nobody answers a permission prompt while the mode is hands-off. Shuyi Crew \
             journaled the denial; it never widens the allowlist, and neither do you. Don't \
             try the call again in another form. Go on with what doesn't need it; if the item \
             can't go on without it, report it (`shuyi-crew problem {item} --kind tool --what \
             <the call and why it is needed> --blocking --ack R<n>`) and stop at your next \
             checkpoint."
        ),
        user: DENIED_USER.to_owned(),
    })
}

/// What the journal keeps of a denied call: a shell command's first line,
/// or the file a tool names, cut to [`DENIED_CALL`] bytes; nothing for a
/// text with a credential's shape.
fn denied_call(tool_input: &Value) -> Option<String> {
    let text = ["command", "file_path", "url"]
        .iter()
        .find_map(|k| tool_input[*k].as_str())?
        .lines()
        .next()?
        .trim();
    if text.is_empty() || shuyi_crew::secret::find(text).is_some() {
        return None;
    }
    let mut end = text.len().min(DENIED_CALL);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    Some(text[..end].to_owned())
}

/// The input's `agent_id`: the sub-agent a hook fires in, when it does
/// (Claude Code), which a conductor records as its worker's handle.
fn agent_of(input: &Value) -> Option<&str> {
    input["agent_id"].as_str().filter(|a| !a.is_empty())
}

/// A key no other spawn has: the session, the process and the clock.
fn fresh_key(session: &str) -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    format!("{session}-{}-{nanos}", std::process::id())
}

/// The sub-agent ceiling for a spawn recorded as `key`, the sub-agent's
/// own id `child` when the harness gives it (ticket 0042).
fn ceiling(
    place: &git::Place,
    input: &Value,
    key: &str,
    child: Option<&str>,
) -> Result<Answer, String> {
    let root = &place.root;
    let writer = Writer::of(place);
    let branch = writer.read_branch()?;
    Ok(
        match rehydrate::spawn(root, branch, agent_of(input), key, child)? {
            Some(refused) => Answer::Deny {
                agent: refused.agent,
                user: refused.user,
            },
            None => Answer::Nothing,
        },
    )
}

/// The compaction and sub-agent events (ticket 0042). Each reads the store
/// alone and runs no project command.
fn lifecycle(
    harness: Harness,
    event: Event,
    place: &git::Place,
    session: &str,
    input: &Value,
) -> Result<Answer, String> {
    let root = place.root.as_path();
    let agent = agent_of(input);
    let worker = || -> Result<String, String> {
        Writer::of(place)
            .read_branch()?
            .map(str::to_owned)
            .ok_or_else(|| "HEAD is detached: no worker to hand off".to_owned())
    };
    match (harness, event) {
        (Harness::GrokBuild, Event::PreCompact) => {
            rehydrate::record_compaction(root, session, &worker()?, agent)?;
            Ok(Answer::Nothing)
        }
        (_, Event::PreCompact) => {
            rehydrate::handoff(root, &worker()?, agent)?;
            Ok(Answer::Nothing)
        }
        (_, Event::SessionStart) => {
            // Only a compaction's start re-injects: a new or resumed
            // session reads `status` itself.
            if input["source"].as_str() != Some("compact") {
                return Ok(Answer::Nothing);
            }
            Ok(Answer::Context {
                agent: rehydrate::reinject(root, &worker()?, agent)?,
                user: None,
            })
        }
        (_, Event::PostToolUse) => Ok(rehydrate::take_compaction(root, session, agent)?.map_or(
            Answer::Nothing,
            |agent| Answer::Context { agent, user: None },
        )),
        (Harness::GrokBuild, Event::SubagentStart) => {
            let child = subagent_id(input);
            let key = child.map_or_else(|| fresh_key(session), str::to_owned);
            ceiling(place, input, &key, child)
        }
        (_, Event::SubagentStart) => {
            if let Some(child) = agent {
                rehydrate::bind(root, child)?;
            }
            Ok(Answer::Nothing)
        }
        (_, Event::SubagentStop) => {
            let branch = Writer::of(place).read_branch()?.map(str::to_owned);
            let child = subagent_id(input).or(agent);
            // The child's id names the record; the spawner's is unknown
            // here, so the worker's start is the branch's.
            rehydrate::stopped(root, branch.as_deref(), None, child)?;
            Ok(Answer::Nothing)
        }
        _ => Ok(Answer::Nothing),
    }
}

/// The sub-agent's own id in a sub-agent event's input.
fn subagent_id(input: &Value) -> Option<&str> {
    ["subagent_id", "agent_id", "id"]
        .iter()
        .find_map(|k| input[*k].as_str())
        .filter(|s| !s.is_empty())
}

/// The tool a tool event names, and its input: `tool_name` and
/// `tool_input`, or `grok`'s camelCase `toolName` and `toolInput` (its
/// hooks docs, 2026-12-20).
fn tool_of(input: &Value) -> (&str, &Value) {
    let tool = input["tool_name"]
        .as_str()
        .or_else(|| input["toolName"].as_str())
        .unwrap_or_default();
    if input["tool_input"].is_null() {
        (tool, &input["toolInput"])
    } else {
        (tool, &input["tool_input"])
    }
}

/// Whether `grok`, Grok Build's terminal UI, runs this hook: it gives
/// every hook process `GROK_HOOK_EVENT`, and its input names the event
/// `hookEventName` where Claude Code's says `hook_event_name` (its hooks
/// docs, 2026-12-20).
fn run_by_grok(input: Option<&Value>) -> bool {
    std::env::var_os("GROK_HOOK_EVENT").is_some_and(|v| !v.is_empty())
        || input
            .is_some_and(|v| v.get("hookEventName").is_some() && v.get("hook_event_name").is_none())
}

/// The folder the hook's input names: its `cwd`, else Grok Build's first
/// workspace root (`workspaceRoot` in `grok`), where it is a folder.
fn input_cwd(input: &Value) -> Option<PathBuf> {
    input["cwd"]
        .as_str()
        .or_else(|| input["workspace_roots"][0].as_str())
        .or_else(|| input["workspaceRoot"].as_str())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .filter(|p| p.is_dir())
}

/// The failure line for `session` in the worktree `root`, once: recorded
/// under `<git common dir>/shuyi-crew/hooks/`; a record that can't be
/// written leaves it said each time.
fn failure(root: &Path, session: &str, why: &str) -> Answer {
    if said_before(root, session) {
        Answer::Nothing
    } else {
        failure_line(why)
    }
}

/// Whether the failure line was said to `session` already; records it
/// when not.
fn said_before(root: &Path, session: &str) -> bool {
    let Ok(common) = git::common_dir(root) else {
        return false;
    };
    let dir = common.join(crate::store::DIR).join("hooks");
    let digest = Sha256::digest(session.as_bytes());
    let name = digest[..8].iter().fold(String::new(), |mut s, b| {
        let _ = write!(s, "{b:02x}");
        s
    });
    let path = dir.join(format!("failed-{name}"));
    if path.is_file() {
        return true;
    }
    let _ =
        std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(&path, format!("{session}\n")));
    false
}

/// One hook call in a Crew repository.
struct Call<'a> {
    /// The worktree, as the hook read it when it began. Its `at` holds only
    /// until a project's command or a `git status` runs.
    place: &'a git::Place,
    /// The worktree's root.
    root: &'a Path,
    /// The folder the call runs in.
    cwd: &'a Path,
    /// The project's settings.
    config: &'a config::Config,
    /// When the hook began.
    began: Instant,
}

/// The longest the count of a pull request's size may take of a hook's 30
/// seconds (`studio/hooks/claude-code.json`), and when it is given up at the
/// latest, from the hook's start: the claim is made before it, and is
/// answered whatever becomes of it (ticket 0273).
const SIZE_TAKES: Duration = Duration::from_secs(10);
const SIZE_ENDS: Duration = Duration::from_secs(20);

/// When the count that starts at `now`, in a hook that `began` then, is given
/// up.
fn size_end(began: Instant, now: Instant) -> Instant {
    (now + SIZE_TAKES).min(began + SIZE_ENDS)
}

impl Call<'_> {
    /// A POSIX shell command: see [`Call::shell_in`].
    fn shell(&self, command: &str) -> Result<Answer, String> {
        self.shell_in(command, Shell::Posix)
    }

    /// [`Call::shell_in`] on Claude Code, which notes the branches that the
    /// main chat works on by it (ticket 0295).
    fn noted(
        &self,
        config: &config::Config,
        session: &str,
        command: &str,
        shell: Shell,
    ) -> Result<Answer, String> {
        let answer = self.shell_in(command, shell);
        if !matches!(answer, Ok(Answer::Deny { .. }))
            && let Err(e) = joined::note(self.place, config, session, self.cwd, command, shell)
        {
            // The command runs all the same.
            eprintln!("shuyi-crew: the branch wasn't noted: {e}");
        }
        answer
    }

    /// A `shell` command: what its commits claim ([`Call::claims_in`]), and,
    /// where the project has limits, the size of a pull request it takes past
    /// one (ticket 0273). That never changes another answer: a refusal and a
    /// check that failed stand as they are.
    fn shell_in(&self, command: &str, shell: Shell) -> Result<Answer, String> {
        let calls = git_calls_in(command, shell);
        let answer = self.claims_in(&calls)?;
        if matches!(answer, Answer::Deny { .. }) {
            return Ok(answer);
        }
        let sizes = self.sizes(&calls);
        if sizes.is_empty() {
            return Ok(answer);
        }
        let claimed = match answer {
            Answer::Context { agent, .. } => Some(agent),
            _ => None,
        };
        let lines: Vec<String> = claimed.into_iter().chain(sizes).collect();
        Ok(Answer::Context {
            agent: lines.join("\n"),
            user: None,
        })
    }

    /// A line for each worktree whose pull request a commit or a push of
    /// `calls` takes past a limit. What can't be measured, or not in time,
    /// says nothing.
    fn sizes(&self, calls: &[GitCall]) -> Vec<String> {
        let _ends = shuyi_crew::deadline::share(size_end(self.began, Instant::now()));
        let mut seen: Vec<PathBuf> = Vec::new();
        let mut lines = Vec::new();
        for call in calls.iter().filter(|c| c.commits() || c.sub == "push") {
            // One that runs elsewhere is measured by the section there.
            if call.dirs.is_empty() && self.config.pr_size.is_none() {
                continue;
            }
            let Ok(Some((place, config))) = self.commit_place(call) else {
                continue;
            };
            if seen.contains(&place.root) {
                continue;
            }
            let config = config.as_ref().unwrap_or(self.config);
            let root = place.root;
            if config.pr_size.is_none() {
                seen.push(root);
                continue;
            }
            let here = |c: &&GitCall| {
                let top = || toplevel_and_prefix(&self.base(c));
                !c.lost && (c.dirs == call.dirs || matches!(top(), Ok(Some((r, _))) if r == root))
            };
            let here: Vec<size_hook::Here<'_>> = calls
                .iter()
                .filter(here)
                .map(|call| size_hook::Here {
                    dir: self.base(call),
                    call,
                })
                .collect();
            lines.extend(size_hook::line(&root, config, &here).ok().flatten());
            seen.push(root);
        }
        lines
    }

    /// The `calls` of a command: each `git commit` in it, and each `git merge
    /// --continue` (ticket 0200), claims, in process, every path its
    /// worktree would commit, and the first refusal denies the command
    /// (ticket 0139). The claims made before it stand. What another run
    /// holds refuses none: each new wait is context (ticket 0151).
    fn claims_in(&self, calls: &[GitCall]) -> Result<Answer, String> {
        // The worktrees claimed for: a claim takes every path the whole
        // command could commit there, so a second commit in one adds none.
        let mut seen: Vec<PathBuf> = Vec::new();
        // A commit whose check can't be made never hides another's refusal,
        // as in [`Call::edit`].
        let mut failed = None;
        let mut waits: Vec<String> = Vec::new();
        // A push claims nothing; [`joined::note`] reads it.
        for commit in calls.iter().filter(|c| c.commits()) {
            let checked = self.commit_place(commit).and_then(|found| match found {
                Some((place, _)) if seen.contains(&place.root) => Ok(Answer::Nothing),
                Some((place, config)) => {
                    seen.push(place.root.clone());
                    let commands = config
                        .as_ref()
                        .map_or(&self.config.commands, |c| &c.commands);
                    self.claim_commit(&place, commands, calls)
                }
                None => Ok(Answer::Nothing),
            });
            match checked {
                Ok(Answer::Nothing) => {}
                Ok(Answer::Context { agent, .. }) => waits.push(agent),
                Ok(answer) => return Ok(answer),
                Err(e) => {
                    failed.get_or_insert(e);
                }
            }
        }
        match failed {
            // A wait is said once, so it is never lost to a failed check.
            _ if !waits.is_empty() => Ok(Answer::Context {
                agent: waits.join("\n"),
                user: None,
            }),
            Some(e) => Err(e),
            None => Ok(Answer::Nothing),
        }
    }

    /// The worktree `commit` runs in, the one its `cd` and `-C` name, else
    /// this call's; with its config when it isn't this call's. `None` when
    /// there is nothing of Shuyi Crew's to check there.
    fn commit_place(
        &self,
        commit: &GitCall,
    ) -> Result<Option<(git::Place, Option<config::Config>)>, String> {
        // A `cd` the reader can't follow: where it commits is unknown, and
        // the session's `cwd` alone never makes its checkout a run (ticket
        // 0101). `land`'s claim check still holds.
        if commit.lost {
            return Ok(None);
        }
        if commit.dirs.is_empty() {
            return Ok(Some((self.place.clone(), None)));
        }
        let dir = self.base(commit);
        if !dir.is_dir() {
            // The commit would fail: nothing to claim.
            return Ok(None);
        }
        match find_root(&dir) {
            Root::Found(p) if p.root == self.root => Ok(Some((self.place.clone(), None))),
            // Another clone's checkout: its `shuyi-crew.ron` isn't this
            // session's to run (CodeRabbit on PR #102).
            Root::Found(p) if !self.same_clone(&p) => Ok(None),
            // No config: not a Crew worktree.
            Root::Found(p) => Ok(crew_config(&p.root)?.map(|config| (p, Some(config)))),
            Root::None => Ok(None),
            Root::NoGit => Err("`git` can't run".to_owned()),
        }
    }

    /// Claims every path a commit in `place` would take, with what the
    /// `git add`s among `calls` stage there. A path another run holds is a
    /// wait, said once as context; a claim that made nothing denies.
    fn claim_commit(
        &self,
        place: &git::Place,
        commands: &config::Commands,
        calls: &[GitCall],
    ) -> Result<Answer, String> {
        let root = place.root.as_path();
        let mut paths = worktree_paths(root)?;
        for c in calls.iter().filter(|c| c.sub == "add" && !c.lost) {
            let base = self.base(c);
            // The worktree the add runs in, and its folder there, as git
            // resolves them (a link included): an add in another worktree
            // stages nothing this commit takes.
            let Some((r, prefix)) = toplevel_and_prefix(&base)? else {
                continue;
            };
            if r != root {
                continue;
            }
            for p in added(&c.args) {
                let rel = if Path::new(&p).is_absolute() || Path::new(&p).has_root() {
                    match self.owner(&base, &p)? {
                        Some((p, Some(rel))) if p.root == root => rel,
                        _ => continue,
                    }
                } else {
                    match inside(&format!("{prefix}{p}")) {
                        Some(rel) => rel,
                        None => continue,
                    }
                };
                // A path in another worktree (a nested `.worktrees/<id>`) is
                // that worktree's, never this commit's.
                if !nested_worktree(root, &rel) {
                    paths.push(rel);
                }
            }
            // A forced add stages the ignored files its pathspecs match,
            // which the status doesn't list: a folder, `.`, a glob. Git
            // matches them itself, from the folder the add runs in.
            if forced(&c.args) && base.is_dir() {
                let mut specs = pathspecs(&c.args);
                // `-A` with no pathspec is the whole tree.
                if specs.is_empty() && short_or_long(&c.args, 'A', "--all") {
                    specs.push(":/".to_owned());
                }
                paths.extend(ignored_matching(&base, &specs)?);
            }
        }
        paths.sort();
        paths.dedup();
        if paths.is_empty() {
            return Ok(Answer::Nothing);
        }
        let store = Store::open(root)?;
        match live::claim_paths(place, commands, &store, &paths) {
            Ok(done) if done.text.is_empty() => Ok(Answer::Nothing),
            Ok(done) => Ok(Answer::Context {
                agent: done.text,
                user: None,
            }),
            Err(claim::ClaimError::Refused { held, text, .. }) => Ok(Answer::Deny {
                user: held
                    .first()
                    .map_or_else(String::new, |h| h.user_text(None, None)),
                agent: text,
            }),
            // Nothing claimed, as `claim --staged` refuses the commit then.
            Err(claim::ClaimError::NotClaimed(text)) => Ok(Answer::Deny {
                agent: text,
                user: NOT_CLAIMED_USER.to_owned(),
            }),
            Err(claim::ClaimError::Other(e)) => Err(e),
        }
    }

    /// An edit of `paths`: denied only where a claim would be refused;
    /// context when the check can't be made. Each path is checked for the
    /// branch of the worktree it is in, not the one the `cwd` names (ticket
    /// 0101): a file under another worktree is that worktree's.
    fn edit(&self, paths: &[String]) -> Result<Answer, String> {
        let mut by_root: Vec<(git::Place, Vec<String>)> = Vec::new();
        for p in paths {
            let Some((place, Some(rel))) = self.owner(self.cwd, p)? else {
                continue;
            };
            match by_root.iter_mut().find(|(p, _)| p.root == place.root) {
                Some((_, v)) => v.push(rel),
                None => by_root.push((place, vec![rel])),
            }
        }
        // Every worktree is checked, so one whose check can't be made
        // never hides another's refusal (CodeRabbit on PR #102).
        let mut answer = Answer::Nothing;
        let mut failed = None;
        for (i, (mut place, paths)) in by_root.into_iter().enumerate() {
            // An earlier worktree's `resources` command may have moved this
            // one's `HEAD`: its writer is asked for again (ticket 0196).
            if i > 0 {
                place.at = None;
            }
            match self.check_in(&place, paths) {
                Ok(Answer::Nothing) => {}
                Ok(deny @ Answer::Deny { .. }) => return Ok(deny),
                Ok(other) => answer = other,
                Err(e) => {
                    failed.get_or_insert(e);
                }
            }
        }
        match failed {
            Some(e) if matches!(answer, Answer::Nothing) => Err(e),
            _ => Ok(answer),
        }
    }

    /// The edit check of `paths` in the worktree `place`.
    fn check_in(&self, place: &git::Place, mut paths: Vec<String>) -> Result<Answer, String> {
        let root = place.root.as_path();
        paths.sort();
        paths.dedup();
        let other;
        let commands = if root == self.root {
            &self.config.commands
        } else {
            // Another clone's checkout: its `shuyi-crew.ron` isn't this
            // session's to run (CodeRabbit on PR #102).
            if !self.same_clone(place) {
                return Ok(Answer::Nothing);
            }
            match crew_config(root)? {
                Some(config) => {
                    other = config;
                    &other.commands
                }
                None => return Ok(Answer::Nothing),
            }
        };
        let store = Store::open(root)?;
        let checked = live::check_paths(place, commands, &store, &paths)?;
        Ok(match &checked.verdict {
            claim::Verdict::Granted => Answer::Nothing,
            claim::Verdict::Refused(_) => Answer::Deny {
                agent: claim::check_agent(&checked),
                user: claim::check_user(&checked),
            },
            claim::Verdict::Unknown(_) => Answer::Context {
                agent: claim::check_agent(&checked),
                user: None,
            },
        })
    }

    /// Whether the worktree `place` is one of this clone's: its git common
    /// dir is this call's root's. Only then is its `shuyi-crew.ron` read and
    /// its commands run.
    fn same_clone(&self, place: &git::Place) -> bool {
        same_dir(&place.common, &self.place.common)
    }

    /// The folder `call` runs in: the hook's `cwd`, moved by its `cd`s and
    /// `-C`s.
    fn base(&self, call: &GitCall) -> PathBuf {
        call.dirs
            .iter()
            .fold(self.cwd.to_path_buf(), |b, d| b.join(d))
    }

    /// The worktree `path` (absolute, or relative to `base`) is in: the
    /// nearest folder at or above it that holds a `.git`, its root as `git`
    /// gives it (this call's root when it is that folder), and the path
    /// relative to it, `None` for the root itself (ticket 0101). With no
    /// such folder, this call's root, as before. `None` in no repository.
    fn owner(
        &self,
        base: &Path,
        path: &str,
    ) -> Result<Option<(git::Place, Option<String>)>, String> {
        let full = normal(&{
            let p = Path::new(path);
            if p.is_absolute() || p.has_root() {
                p.to_path_buf()
            } else {
                base.join(p)
            }
        });
        let Some(top) = full.ancestors().find(|d| d.join(".git").exists()) else {
            return Ok(Some((
                self.place.clone(),
                repo_relative(self.root, base, path),
            )));
        };
        let rel = repo_relative(top, top, &full.to_string_lossy());
        if same_dir(top, self.root) {
            return Ok(Some((self.place.clone(), rel)));
        }
        match find_root(top) {
            Root::Found(r) => Ok(Some((r, rel))),
            Root::None => Ok(None),
            Root::NoGit => Err("`git` can't run".to_owned()),
        }
    }
}

/// The root of the worktree `dir` is in and `dir`'s folder relative to it
/// (`sub/`, empty at the root), as git resolves them, a link included;
/// `None` when `dir` is missing or in no repository.
fn toplevel_and_prefix(dir: &Path) -> Result<Option<(PathBuf, String)>, String> {
    if !dir.is_dir() {
        return Ok(None);
    }
    let out = git::run(dir, &["rev-parse", "--show-toplevel", "--show-prefix"])?;
    if !out.status.success() {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let mut lines = text.lines();
    let top = lines.next().unwrap_or_default().trim();
    if top.is_empty() {
        return Ok(None);
    }
    let prefix = lines.next().unwrap_or_default().trim().to_owned();
    Ok(Some((PathBuf::from(top), prefix)))
}

/// `rel`, a path relative to a worktree's root, with its `.` and `..` parts
/// taken out and `/` between its parts; `None` when it leaves the root or
/// is the root.
fn inside(rel: &str) -> Option<String> {
    let mut out: Vec<String> = Vec::new();
    for c in Path::new(rel).components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                out.pop()?;
            }
            Component::Normal(n) => out.push(n.to_string_lossy().into_owned()),
            Component::Prefix(_) | Component::RootDir => return None,
        }
    }
    (!out.is_empty()).then(|| out.join("/"))
}

/// Whether `rel`, a path in the worktree `root`, is in a worktree nested
/// under it: a folder between them holds a `.git`.
fn nested_worktree(root: &Path, rel: &str) -> bool {
    let mut dir = root.to_path_buf();
    let parts: Vec<&str> = rel.split('/').collect();
    parts[..parts.len().saturating_sub(1)].iter().any(|p| {
        dir.push(p);
        dir.join(".git").exists()
    })
}

/// The `shuyi-crew.ron` of the worktree `root`, `None` when it has none.
fn crew_config(root: &Path) -> Result<Option<config::Config>, String> {
    if root.join(config::FILE).is_file() {
        config::load(root)
    } else {
        Ok(None)
    }
}

/// `path` with its `.` and `..` parts taken out, as written (no link is
/// followed).
pub fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    out.push(c);
                }
            }
            c => out.push(c),
        }
    }
    out
}

/// Whether `a` and `b` name one folder as written: their parts alike, a
/// drive's letter in any case, and on Windows every part in any case.
pub fn same_dir(a: &Path, b: &Path) -> bool {
    let (a, b) = (parts(a), parts(b));
    a.len() == b.len() && a.iter().zip(&b).all(|(x, y)| same_part(x, y))
}

/// `p`'s parts, `..` applied, a drive's prefix in lower case.
fn parts(p: &Path) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for c in p.components() {
        match c {
            Component::Prefix(x) => out.push(x.as_os_str().to_string_lossy().to_lowercase()),
            Component::RootDir | Component::CurDir => {}
            Component::ParentDir => {
                out.pop();
            }
            Component::Normal(n) => out.push(n.to_string_lossy().into_owned()),
        }
    }
    out
}

/// Whether two parts of a path are one: in any case on Windows.
fn same_part(a: &str, b: &str) -> bool {
    if cfg!(windows) {
        a.eq_ignore_ascii_case(b)
    } else {
        a == b
    }
}

/// `answer` in `harness`'s JSON for the event it calls `event`; `None`
/// when it says nothing. It never holds `allow`, `ask`,
/// `updatedPermissions` or `setMode`.
pub fn render(harness: Harness, event: &str, answer: &Answer) -> Option<String> {
    let value = match (harness, answer) {
        // Grok Build has no `Stop` here: nothing to continue.
        (_, Answer::Nothing) | (Harness::GrokBuild, Answer::Continue(_)) => return None,
        // A permission request is denied in its own shape (ticket 0142).
        (Harness::ClaudeCode, Answer::Deny { agent, user }) if event == "PermissionRequest" => {
            json!({
                "hookSpecificOutput": {
                    "hookEventName": event,
                    "decision": { "behavior": "deny", "message": agent },
                },
                "systemMessage": user,
            })
        }
        (Harness::ClaudeCode | Harness::Codex, Answer::Deny { agent, user }) => json!({
            "hookSpecificOutput": {
                "hookEventName": event,
                "permissionDecision": "deny",
                "permissionDecisionReason": agent,
            },
            "systemMessage": user,
        }),
        (Harness::ClaudeCode | Harness::Codex, Answer::Context { agent, user }) => {
            let mut v = if event == "Stop" {
                // `Stop` takes no context: the user's line only.
                json!({})
            } else {
                json!({
                    "hookSpecificOutput": {
                        "hookEventName": event,
                        "additionalContext": agent,
                    },
                })
            };
            if let Some(user) = user {
                v["systemMessage"] = json!(user);
            }
            v
        }
        (Harness::ClaudeCode | Harness::Codex, Answer::Continue(reason)) => json!({
            "decision": "block",
            "reason": reason,
        }),
        // The Agents Window and the editor read `permission`; `grok` reads
        // `decision` and `reason` (their hooks docs, 2026-12-20): one
        // answer carries both, so each surface finds its own refusal
        // (ticket 0049).
        (Harness::GrokBuild, Answer::Deny { agent, user }) => json!({
            "permission": "deny",
            "user_message": user,
            "agent_message": agent,
            "decision": "deny",
            "reason": agent,
        }),
        (Harness::GrokBuild, Answer::Context { agent, .. }) => json!({
            "additional_context": agent,
        }),
    };
    serde_json::to_string(&value).ok()
}

/// A `git` call in a shell command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitCall {
    /// The folders it runs in, each relative to the last, the first to the
    /// hook's `cwd`: every `cd` before it in the command, then each
    /// `-C <dir>`, in order (ticket 0101).
    pub dirs: Vec<String>,
    /// A `cd` before it that the reader can't follow (`cd -`, `popd`,
    /// `cd ~`, a variable), with no absolute `cd` since and no absolute
    /// `-C` of its own (ticket 0207): where it runs is unknown.
    pub lost: bool,
    /// The subcommand: `commit`, `push`, `add`...
    pub sub: String,
    /// The words after it.
    pub args: Vec<String>,
}

impl GitCall {
    /// Whether it commits the worktree's index: `git commit`, or `git merge
    /// --continue`, by any abbreviation git takes (`--con`; `--co` could be
    /// `--commit`). Any other merge commits only what it brings (ticket
    /// 0145).
    pub fn commits(&self) -> bool {
        match self.sub.as_str() {
            "commit" => true,
            "merge" => self
                .args
                .iter()
                .any(|a| a.starts_with("--con") && "--continue".starts_with(a.as_str())),
            _ => false,
        }
    }
}

/// The `git` calls of a shell `command`: each segment split on `&&`,
/// `||`, `;`, `|` and newlines, outside quotes; past the segment's env
/// assignments (`A=b`) and `git`'s own options (`-C <dir>`, `-c <k=v>`,
/// `--no-pager`). A segment whose first word isn't `git` is no call, so
/// `echo git commit` isn't one. A `cd` segment (`cd`, `pushd`,
/// `Set-Location`...) moves the calls after it that run only where it ran
/// ([`cd_sure`]); one they may run without leaves them `lost` (ticket
/// 0101), unless their own `-C` is absolute (ticket 0207). Read as a POSIX
/// shell reads it, not on Windows; [`git_calls_on`] names the shell and
/// the system.
#[cfg(test)]
fn git_calls(command: &str) -> Vec<GitCall> {
    git_calls_on(command, Shell::Posix, false)
}

/// The shell a command is read as: its quotes and escapes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shell {
    /// `sh`/`bash`: `\` escapes, `'...'` is literal, `"..."` takes `\`.
    Posix,
    /// PowerShell (ticket 0105): `\` is a path's separator, never an
    /// escape; a backtick escapes, outside quotes and in `"..."`; `''` in
    /// `'...'` and `""` in `"..."` are the quote itself; a here-string
    /// (`@'` or `@"`, a newline, ..., a newline and `'@` or `"@`) is one
    /// word. A `$` in `"..."` is left as written: the reader expands no
    /// variable, and a `cd` to one is lost.
    PowerShell,
}

/// [`git_calls`] of a command read as `shell` reads it on this system.
pub fn git_calls_in(command: &str, shell: Shell) -> Vec<GitCall> {
    git_calls_on(command, shell, cfg!(windows))
}

/// `word` with Git Bash's form of a Windows drive, `/d` or `/d/...`, written
/// as Windows does, `D:/...` (ticket 0213); any other word as it is.
pub fn drive_path(word: &str) -> String {
    let mut chars = word.chars();
    if let (Some('/'), Some(letter), None | Some('/')) = (chars.next(), chars.next(), chars.next())
        && letter.is_ascii_alphabetic()
    {
        return format!("{}:/{}", letter.to_ascii_uppercase(), chars.as_str());
    }
    word.to_owned()
}

/// [`git_calls`] of a command read as `shell` reads it, on Windows or not:
/// a POSIX shell there is Git Bash, whose folders and `git add` paths are
/// read with [`drive_path`].
fn git_calls_on(command: &str, shell: Shell, windows: bool) -> Vec<GitCall> {
    let segments = segments(command, shell);
    let mut calls = Vec::new();
    for (j, (words, _)) in segments.iter().enumerate() {
        let Some(mut call) = git_call(words) else {
            continue;
        };
        let mut cds: Vec<String> = Vec::new();
        let mut lost = false;
        for (i, (cd, _)) in segments[..j].iter().enumerate() {
            let target = cd_target(cd);
            if matches!(target, Cd::Not) {
                continue;
            }
            match target {
                Cd::To(dir) if cd_sure(&segments, i, j) => {
                    if absolute(&dir) {
                        cds.clear();
                        lost = false;
                    }
                    cds.push(dir);
                }
                _ => lost = true,
            }
        }
        call.lost = lost && !placed(&call.dirs);
        call.dirs.splice(0..0, cds);
        if windows && shell == Shell::Posix {
            let args = (call.sub == "add").then_some(&mut call.args);
            for word in call.dirs.iter_mut().chain(args.into_iter().flatten()) {
                *word = drive_path(word);
            }
        }
        calls.push(call);
    }
    calls
}

/// Whether `dir` names one folder whatever folder it is read from.
pub fn absolute(dir: &str) -> bool {
    let p = Path::new(dir);
    p.is_absolute() || p.has_root()
}

/// Whether the reader can follow `dir`: no `~` and no variable.
pub fn readable(dir: &str) -> bool {
    !dir.starts_with('~') && !dir.contains(['$', '%', '`'])
}

/// Whether a call's own `-C` folders say where it runs, whatever the
/// `cd`s before it (ticket 0207): the last absolute one, and each after
/// it, can be followed.
pub fn placed(dirs: &[String]) -> bool {
    dirs.iter()
        .rposition(|d| absolute(d))
        .is_some_and(|i| dirs[i..].iter().all(|d| readable(d)))
}

/// What follows a shell segment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sep {
    /// `;`, a newline, or the command's end: the next runs whatever this
    /// did.
    Then,
    /// `&&`: the next runs only if this succeeded.
    And,
    /// `||`: the next runs only if this failed.
    Or,
    /// `|` or `&`: this runs in a subshell or the background, and changes
    /// no folder of the next.
    Apart,
}

/// Whether the call in segment `j` runs only once the `cd` in segment `i`
/// has run and taken it there. `&&`/`||` chains are read left to right at
/// one precedence, as a shell does: so the `cd` must not follow an `||`
/// (`a || cd x && git` commits without it) or a `|`/`&`, no `||`, `|` or
/// `&` may stand between them, and a `;` between them needs the `cd`
/// itself to run whatever came before (`false && cd x; git` commits
/// without it). An unconditional `cd` that fails leaves its folder missing,
/// which the commit's check finds.
fn cd_sure(segments: &[(Vec<String>, Sep)], i: usize, j: usize) -> bool {
    let before = if i == 0 { Sep::Then } else { segments[i - 1].1 };
    if matches!(before, Sep::Or | Sep::Apart) {
        return false;
    }
    let between = segments[i..j].iter().map(|(_, s)| *s);
    let mut then = false;
    for sep in between {
        match sep {
            Sep::And => {}
            Sep::Then => then = true,
            Sep::Or | Sep::Apart => return false,
        }
    }
    !then || before == Sep::Then
}

/// What a shell segment does to the folder.
pub enum Cd {
    /// Nothing: it changes no folder.
    Not,
    /// It goes to this folder.
    To(String),
    /// It goes where the reader can't follow (`cd` alone, `cd -`, `popd`,
    /// `~`, a variable, more than one folder).
    Lost,
}

/// What the segment `words` does to the folder.
pub fn cd_target(words: &[String]) -> Cd {
    let Some(first) = words.first().map(|w| w.to_ascii_lowercase()) else {
        return Cd::Not;
    };
    match first.as_str() {
        "cd" | "chdir" | "pushd" | "set-location" | "sl" | "push-location" => {}
        "popd" | "pop-location" => return Cd::Lost,
        _ => return Cd::Not,
    }
    let dirs: Vec<&String> = words[1..].iter().filter(|w| !w.starts_with('-')).collect();
    match dirs.as_slice() {
        [dir] if readable(dir) => Cd::To((*dir).clone()),
        _ => Cd::Lost,
    }
}

pub fn git_call(words: &[String]) -> Option<GitCall> {
    let mut rest = words
        .iter()
        .skip_while(|w| is_assignment(w))
        .map(String::as_str);
    let first = rest.next()?;
    let exe = first.rsplit(['/', '\\']).next().unwrap_or(first);
    if !matches!(exe, "git" | "git.exe") {
        return None;
    }
    let mut dirs = Vec::new();
    loop {
        match rest.next()? {
            "-C" => dirs.push(rest.next()?.to_owned()),
            "-c" => {
                rest.next()?;
            }
            w if w.starts_with('-') => {}
            sub => {
                return Some(GitCall {
                    dirs,
                    lost: false,
                    sub: sub.to_owned(),
                    args: rest.map(str::to_owned).collect(),
                });
            }
        }
    }
}

/// Whether `word` is an env assignment, `NAME=value`.
fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(name, _)| {
        let mut chars = name.chars();
        chars
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
            && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
    })
}

/// `command`'s segments, each its words, quotes taken off, and what
/// follows it, read as `shell` reads it. A newline after `&&`, `||` or `|`
/// continues the line.
pub fn segments(command: &str, shell: Shell) -> Vec<(Vec<String>, Sep)> {
    let mut segments = Vec::new();
    let mut words: Vec<String> = Vec::new();
    let mut word = String::new();
    let mut in_word = false;
    let mut chars = command.chars().collect::<Vec<_>>().into_iter().peekable();
    let end_word = |words: &mut Vec<String>, word: &mut String, in_word: &mut bool| {
        if *in_word {
            words.push(std::mem::take(word));
            *in_word = false;
        }
    };
    // The escape character: `\` in a POSIX shell, a backtick in PowerShell.
    let escape = match shell {
        Shell::Posix => '\\',
        Shell::PowerShell => '`',
    };
    let ps = shell == Shell::PowerShell;
    while let Some(c) = chars.next() {
        match c {
            // A PowerShell here-string: `@'` or `@"`, then a newline, to a
            // line that starts with the quote and `@`.
            '@' if ps && !in_word && here_string(&chars).is_some() => {
                in_word = true;
                chars = read_here_string(chars, &mut word);
            }
            '\'' | '"' => {
                in_word = true;
                read_quoted(&mut chars, &mut word, c, shell, escape);
            }
            c if c == escape => {
                // An escape and a newline is a line continuation.
                if chars.peek() == Some(&'\r') {
                    chars.next();
                }
                if let Some(n) = chars.next().filter(|n| *n != '\n') {
                    in_word = true;
                    word.push(n);
                }
            }
            '&' | '|' | ';' | '\n' => {
                end_word(&mut words, &mut word, &mut in_word);
                let doubled = (c == '&' || c == '|') && chars.peek() == Some(&c);
                if doubled {
                    chars.next();
                }
                let sep = match (c, doubled) {
                    ('&', true) => Sep::And,
                    ('|', true) => Sep::Or,
                    ('&' | '|', false) => Sep::Apart,
                    _ => Sep::Then,
                };
                if !words.is_empty() {
                    segments.push((std::mem::take(&mut words), sep));
                } else if let Some(last) = segments.last_mut()
                    && (last.1 == Sep::Then || sep != Sep::Then)
                {
                    // `a &&` then a newline continues; `a;;` is one `;`.
                    last.1 = sep;
                }
            }
            c if c.is_whitespace() => end_word(&mut words, &mut word, &mut in_word),
            c => {
                in_word = true;
                word.push(c);
            }
        }
    }
    end_word(&mut words, &mut word, &mut in_word);
    if !words.is_empty() {
        segments.push((words, Sep::Then));
    }
    segments
}

/// The characters of a shell command still to read.
type Chars = std::iter::Peekable<std::vec::IntoIter<char>>;

/// Reads a quoted text into `word`, its opening `quote` read: `'...'` is
/// literal, `"..."` takes `escape`; PowerShell's `''` and `""` are the
/// quote itself.
fn read_quoted(chars: &mut Chars, word: &mut String, quote: char, shell: Shell, escape: char) {
    let ps = shell == Shell::PowerShell;
    while let Some(q) = chars.next() {
        match q {
            q if q == quote && ps && chars.peek() == Some(&quote) => {
                chars.next();
                word.push(quote);
            }
            q if q == quote => break,
            q if q == escape && quote == '"' => {
                if let Some(n) = chars.next() {
                    word.push(n);
                }
            }
            _ => word.push(q),
        }
    }
}

/// Reads the PowerShell here-string `chars` opens after its `@` (its
/// quote, blanks and a newline, its text, a newline and the quote and
/// `@`) into `word`, and returns what follows it.
fn read_here_string(chars: Chars, word: &mut String) -> Chars {
    let rest: String = chars.collect();
    let quote = rest.chars().next().unwrap_or('\'');
    let body = rest[quote.len_utf8()..].trim_start_matches([' ', '\t', '\r']);
    let body = body.strip_prefix('\n').unwrap_or(body);
    let close = format!("\n{quote}@");
    let (text, after) = match body.find(&close) {
        Some(at) => (&body[..at], &body[at + close.len()..]),
        // Unclosed: it runs to the end.
        None => (body, ""),
    };
    word.push_str(text.strip_suffix('\r').unwrap_or(text));
    after.chars().collect::<Vec<_>>().into_iter().peekable()
}

/// The quote of the PowerShell here-string that `rest`, the text after an
/// `@`, opens: `'` or `"`, then only blanks to a newline.
fn here_string(rest: &Chars) -> Option<char> {
    let mut ahead = rest.clone();
    let quote = ahead.next().filter(|q| matches!(q, '\'' | '"'))?;
    ahead
        .find(|c| !matches!(c, ' ' | '\t' | '\r'))
        .filter(|c| *c == '\n')
        .map(|_| quote)
}

/// A `git add`'s pathspecs: the words of `args` that aren't options, and
/// every word after `--`.
pub fn pathspecs(args: &[String]) -> Vec<String> {
    let mut specs = Vec::new();
    let mut options = true;
    for a in args {
        if options && a == "--" {
            options = false;
        } else if !(options && a.starts_with('-')) {
            specs.push(a.clone());
        }
    }
    specs
}

/// The paths a `git add`'s `args` name as they are: its pathspecs but
/// globs and magic (`:`), which [`ignored_matching`] and the worktree's
/// status cover, and a word holding a shell expansion (ticket 0128): the
/// reader expands nothing, so it is never the path the add stages, which
/// the status names.
fn added(args: &[String]) -> Vec<String> {
    pathspecs(args)
        .into_iter()
        .filter(|a| !a.contains(['*', '?', '[']) && !a.starts_with(':'))
        .filter(|a| claim::expansion_in(a).is_none())
        .collect()
}

/// Whether a `git add`'s `args` force it (`-f`, `--force`, or `f` in a
/// cluster of short options).
pub fn forced(args: &[String]) -> bool {
    short_or_long(args, 'f', "--force")
}

/// Whether `args`, before any `--`, give the option `long`, or `short` alone
/// or in a cluster of short options.
pub fn short_or_long(args: &[String], short: char, long: &str) -> bool {
    args.iter().take_while(|a| *a != "--").any(|a| {
        a == long || (a.starts_with('-') && !a.starts_with("--") && a[1..].contains(short))
    })
}

/// The ignored, untracked files that `specs`, pathspecs given in the
/// folder `dir`, match, relative to its worktree's root: what a forced add
/// of them stages. Git matches them (a folder, `.`, a glob, magic); the
/// index is only read. No pathspec matches nothing.
fn ignored_matching(dir: &Path, specs: &[String]) -> Result<Vec<String>, String> {
    if specs.is_empty() {
        return Ok(Vec::new());
    }
    let mut args = vec![
        "ls-files",
        "-z",
        "--others",
        "--ignored",
        "--exclude-standard",
        "--full-name",
        "--",
    ];
    args.extend(specs.iter().map(String::as_str));
    let out = git::run(dir, &args)?;
    if !out.status.success() {
        return Err(format!(
            "`git {}` failed: {}",
            args.join(" "),
            git::reason(&out)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect())
}

/// Every path the worktree `root` would commit: staged, modified tracked,
/// and untracked but not ignored, both sides of a rename (`git status
/// --porcelain --untracked-files=all`). During a merge, a path staged as
/// the merged branch has it, and not changed since, is no work of this
/// branch, and is left out (ticket 0145).
pub fn worktree_paths(root: &Path) -> Result<Vec<String>, String> {
    let args = [
        "status",
        "--porcelain=v1",
        "-z",
        "--untracked-files=all",
        "--no-renames",
    ];
    let out = git::run(root, &args)?;
    if !out.status.success() {
        return Err(format!(
            "`git {}` failed: {}",
            args.join(" "),
            git::reason(&out)
        ));
    }
    let merging = git::Merging::of(root)?;
    Ok(porcelain_paths(
        &String::from_utf8_lossy(&out.stdout),
        |xy, path| {
            // Staged, with nothing in the worktree on top of it.
            !xy.starts_with([' ', '?'])
                && xy.ends_with(' ')
                && merging.as_ref().is_some_and(|m| m.brings(path))
        },
    ))
}

/// The paths of `git status --porcelain=v1 -z`'s entries, `XY path`, a
/// rename's or a copy's original path in the next field, but the entries
/// `left_out` says to skip.
fn porcelain_paths(text: &str, left_out: impl Fn(&str, &str) -> bool) -> Vec<String> {
    let mut paths = Vec::new();
    let mut fields = text.split('\0').filter(|f| !f.is_empty());
    while let Some(entry) = fields.next() {
        let (xy, path) = (entry.get(..2).unwrap_or_default(), entry.get(3..));
        if let Some(path) = path
            && !left_out(xy, path)
        {
            paths.push(path.to_owned());
        }
        if xy.contains(['R', 'C'])
            && let Some(from) = fields.next()
        {
            paths.push(from.to_owned());
        }
    }
    paths
}

/// The paths an edit's tool input names.
fn edit_paths(tool_input: &Value) -> Vec<String> {
    [
        "file_path",
        "notebook_path",
        "path",
        "filePath",
        "target_file",
    ]
    .iter()
    .filter_map(|k| tool_input[*k].as_str())
    .map(str::to_owned)
    .collect()
}

/// The paths Codex's `apply_patch` names in its patch's file headers.
fn patch_paths(tool_input: &Value) -> Vec<String> {
    let mut texts: Vec<String> = Vec::new();
    match tool_input {
        Value::String(s) => texts.push(s.clone()),
        Value::Object(_) => {
            for k in ["patch", "input", "command"] {
                match &tool_input[k] {
                    Value::String(s) => texts.push(s.clone()),
                    Value::Array(a) => {
                        texts.extend(a.iter().filter_map(Value::as_str).map(str::to_owned));
                    }
                    _ => {}
                }
            }
        }
        _ => {}
    }
    texts.iter().flat_map(|t| patch_headers(t)).collect()
}

/// The paths a patch's `*** Add File:`, `*** Update File:`, `*** Delete
/// File:` and `*** Move to:` headers name.
pub fn patch_headers(patch: &str) -> Vec<String> {
    patch
        .lines()
        .filter_map(|l| {
            let l = l.trim_end_matches('\r');
            [
                "*** Add File: ",
                "*** Update File: ",
                "*** Delete File: ",
                "*** Move to: ",
            ]
            .iter()
            .find_map(|h| l.strip_prefix(h))
        })
        .map(|p| p.trim().to_owned())
        .filter(|p| !p.is_empty())
        .collect()
}

/// `path` (absolute, or relative to `base`) relative to the worktree
/// `root`, with `/` between its parts; `None` outside it, or the root
/// itself.
pub fn repo_relative(root: &Path, base: &Path, path: &str) -> Option<String> {
    let full = {
        let p = Path::new(path);
        if p.is_absolute() || p.has_root() {
            p.to_path_buf()
        } else {
            base.join(p)
        }
    };
    let (root, full) = (parts(root), parts(&full));
    if full.len() <= root.len() || !root.iter().zip(&full).all(|(a, b)| same_part(a, b)) {
        return None;
    }
    Some(full[root.len()..].join("/"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subs(command: &str) -> Vec<String> {
        git_calls(command).into_iter().map(|c| c.sub).collect()
    }

    #[test]
    fn the_shell_reader_finds_git_calls_and_only_them() {
        assert_eq!(subs("git commit -m x"), ["commit"]);
        assert_eq!(subs("git add new.rs && git commit -m x"), ["add", "commit"]);
        assert_eq!(subs("cargo fmt; git commit -am 'a; b'"), ["commit"]);
        assert_eq!(subs("cargo test || git commit -a"), ["commit"]);
        assert_eq!(
            subs("git status | cat\ngit push origin x"),
            ["status", "push"]
        );
        assert_eq!(subs("GIT_AUTHOR_NAME=a FOO=b git commit"), ["commit"]);
        assert_eq!(
            git_calls("git -C ../w -c user.name=x --no-pager commit")[0],
            GitCall {
                dirs: vec!["../w".to_owned()],
                lost: false,
                sub: "commit".to_owned(),
                args: Vec::new(),
            }
        );
        // A `cd` moves the calls after it, and an absolute one starts
        // again; one the reader can't follow loses them (ticket 0101).
        let calls = git_calls("cd .worktrees/a && git add x && git -C sub commit");
        assert_eq!(calls[0].dirs, [".worktrees/a"]);
        assert_eq!(calls[1].dirs, [".worktrees/a", "sub"]);
        assert!(!calls[1].lost);
        let calls = git_calls("Set-Location -Path w; pushd ../v; git commit");
        assert_eq!(calls[0].dirs, ["w", "../v"]);
        for command in [
            "cd - && git commit",
            "cd && git commit",
            "cd $W && git commit",
        ] {
            assert!(git_calls(command)[0].lost, "{command}");
        }
        let calls = git_calls("popd; cd /w && git commit");
        assert_eq!(
            (calls[0].dirs.clone(), calls[0].lost),
            (vec!["/w".to_owned()], false)
        );
        // A `cd` the call may run without loses it, never moves it
        // (CodeRabbit on PR #102): a `cd` that was skipped, failed into an
        // `||`, or ran in a pipe's subshell.
        for command in [
            "false && cd w; git commit",
            "a || cd w && git commit",
            "cd w || git commit",
            "cd w | git commit",
            "cd w & git commit",
            "cd w && a || git commit",
        ] {
            let call = &git_calls(command)[0];
            assert!(call.lost && call.dirs.is_empty(), "{command}: {call:?}");
        }
        for command in [
            "cd w; git commit",
            "a && cd w && git commit",
            "false && cd w && git commit",
            "a; cd w; b && git commit",
            "cd w &&\n  git commit",
        ] {
            let call = &git_calls(command)[0];
            assert_eq!(
                (call.dirs.clone(), call.lost),
                (vec!["w".to_owned()], false),
                "{command}"
            );
        }
        // An add's path, from its folder's prefix: inside the root only.
        assert_eq!(inside("sub/../x.rs").as_deref(), Some("x.rs"));
        assert_eq!(inside("sub/./a/b.rs").as_deref(), Some("sub/a/b.rs"));
        assert_eq!(inside("../x.rs"), None);
        assert_eq!(inside("."), None);
        assert_eq!(subs("echo cd x && git commit"), ["commit"]);
        assert_eq!(
            git_calls("echo cd x && git commit")[0].dirs,
            Vec::<String>::new()
        );
        assert_eq!(subs("/usr/bin/git commit"), ["commit"]);
        // Not commits.
        assert_eq!(subs("echo git commit"), Vec::<String>::new());
        assert_eq!(subs("git status"), ["status"]);
        assert_eq!(subs("echo 'git commit && x'"), Vec::<String>::new());
        assert_eq!(subs("\"git commit\""), Vec::<String>::new());
        assert_eq!(subs(""), Vec::<String>::new());
        // A quoted message keeps its separators.
        assert_eq!(
            git_calls("git commit -m \"a && b\"")[0].args,
            ["-m", "a && b"]
        );
    }

    // Guard of ticket 0207: an absolute `-C` was lost after an unread `cd`.
    #[test]
    fn an_absolute_c_says_where_a_call_runs_after_an_unread_cd() {
        for shell in [Shell::Posix, Shell::PowerShell] {
            for (command, dirs, lost) in [
                ("cd -; git -C /w commit", &["/w"][..], false),
                ("cd $W; git -C /w add x", &["/w"], false),
                ("popd; git -C /w -C sub commit", &["/w", "sub"], false),
                ("cd -; git -C sub -C /w commit", &["sub", "/w"], false),
                ("cd -; git -C $W -C /w commit", &["$W", "/w"], false),
                ("cd x | git -C /w commit", &["/w"], false),
                ("cd -; git -C w commit", &["w"], true),
                ("cd -; git commit", &[], true),
                // A variable or `~` in what decides the folder.
                ("cd -; git -C $W commit", &["$W"], true),
                ("cd -; git -C ~/w commit", &["~/w"], true),
                ("cd -; git -C /w/$W commit", &["/w/$W"], true),
                ("cd -; git -C /w -C $W commit", &["/w", "$W"], true),
            ] {
                let call = &git_calls_on(command, shell, false)[0];
                assert_eq!(call.dirs, dirs, "{shell:?} {command}");
                assert_eq!(call.lost, lost, "{shell:?} {command}");
            }
            // It places its own call only, never the next.
            let calls = git_calls_in("cd -; git -C /w add x; git commit", shell);
            assert!(!calls[0].lost && calls[1].lost, "{shell:?}: {calls:?}");
        }
    }

    // Guard of ticket 0213: Git Bash's `/d/repo` was read as `D:/d/repo`.
    #[test]
    fn a_git_bash_drive_is_read_as_windows_writes_it_in_a_posix_shell_there_only() {
        let command = "cd /d/w && git -C /e -C sub add -f /d/w/a.rs /tmp/b -- /D/c 'd/e'";
        let read = |shell, windows| {
            let call = git_calls_on(command, shell, windows).remove(0);
            assert!(!call.lost);
            (call.dirs, call.args)
        };
        let words = |w: &[&str]| w.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert_eq!(
            read(Shell::Posix, true),
            (
                words(&["D:/w", "E:/", "sub"]),
                words(&["-f", "D:/w/a.rs", "/tmp/b", "--", "D:/c", "d/e"])
            )
        );
        let written = (
            words(&["/d/w", "/e", "sub"]),
            words(&["-f", "/d/w/a.rs", "/tmp/b", "--", "/D/c", "d/e"]),
        );
        assert_eq!(read(Shell::Posix, false), written);
        assert_eq!(read(Shell::PowerShell, true), written);
        assert_eq!(read(Shell::PowerShell, false), written);
        // Only a folder and an added path: a message is no path.
        let call = &git_calls_on("git commit -m /d/w", Shell::Posix, true)[0];
        assert_eq!(call.args, ["-m", "/d/w"]);
        for word in ["/", "//d/w", "/dev/null", "/1/x", "d/w", "D:/w", ""] {
            assert_eq!(drive_path(word), word);
        }
        assert_eq!(drive_path("/d/"), "D:/");
    }

    #[test]
    fn a_commit_and_a_continued_merge_commit_the_index_and_no_other_call() {
        let commits = |command: &str| git_calls(command)[0].commits();
        for command in [
            "git commit",
            "git merge --continue",
            "git merge --cont",
            "GIT_EDITOR=true git -c core.editor=true merge --continue 2>&1",
        ] {
            assert!(commits(command), "{command}");
        }
        for command in [
            "git merge --abort",
            "git merge --quit",
            "git merge --commit main",
            "git merge main",
            "git merge continue",
            "git rebase --continue",
            "git cherry-pick --continue",
        ] {
            assert!(!commits(command), "{command}");
        }
    }

    #[test]
    fn powershell_is_read_with_its_own_quotes_and_escapes() {
        let ps = |command: &str| git_calls_in(command, Shell::PowerShell);
        // `\` is a path's separator, never an escape.
        assert_eq!(
            ps(r"git add crates\a\b.rs; git commit -m x")[0].args,
            [r"crates\a\b.rs"]
        );
        let calls = ps(r"Set-Location ..\w; git commit");
        assert_eq!(
            (calls[0].dirs.clone(), calls[0].lost),
            (vec![r"..\w".to_owned()], false)
        );
        // A backtick escapes, outside quotes and in `"..."`; `$` stays.
        assert_eq!(ps("git add a` b.rs")[0].args, ["a b.rs"]);
        assert_eq!(
            ps("git commit -m \"a `\"b`\" \"\"c\"\" $x; d\"")[0].args,
            ["-m", "a \"b\" \"c\" $x; d"]
        );
        assert_eq!(ps("git commit -m 'it''s; ok'")[0].args, ["-m", "it's; ok"]);
        // A backtick at a line's end continues it.
        assert_eq!(ps("git commit `\r\n  -m x")[0].args, ["-m", "x"]);
        // A here-string is one word, its quotes and separators kept.
        let message = "git commit -m @'\r\nit's; a && b\r\ngit push\r\n'@; git status";
        let calls = ps(message);
        assert_eq!(
            calls.iter().map(|c| c.sub.as_str()).collect::<Vec<_>>(),
            ["commit", "status"]
        );
        assert_eq!(calls[0].args, ["-m", "it's; a && b\r\ngit push"]);
        assert_eq!(ps("git commit -m @\"\nx\n\"@")[0].args, ["-m", "x"]);
        // Not a here-string: `@` then a quoted word.
        assert_eq!(ps("git commit -m @'x'")[0].args, ["-m", "@x"]);
        // A `cd` to a variable is lost, as in a POSIX shell.
        assert!(ps("Set-Location $env:W; git commit")[0].lost);
        // The POSIX reader still takes `\` as an escape.
        assert_eq!(git_calls(r"git add a\ b.rs")[0].args, ["a b.rs"]);
    }

    #[test]
    fn a_git_add_names_its_paths_ignored_or_not() {
        let call = &git_calls("git add -f ignored.rs src/a.rs -- -odd.rs && git commit")[0];
        assert_eq!(added(&call.args), ["ignored.rs", "src/a.rs", "-odd.rs"]);
        assert!(forced(&call.args));
        let words = |w: &[&str]| w.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        assert!(forced(&words(&["-fA", "x"])));
        assert!(forced(&words(&["--force", "x"])));
        assert!(!forced(&words(&["-A", "x"])));
        assert!(!forced(&words(&["--", "-f"])));
        assert_eq!(
            added(&["-A".to_owned(), "*.rs".to_owned()]),
            Vec::<String>::new()
        );
        // A word with a shell expansion is never a path (ticket 0128):
        // POSIX, PowerShell and cmd.
        assert_eq!(
            added(&words(&[
                "tickets/$t.md",
                "${d}/a.rs",
                "`pwd`/a.rs",
                "$env:T.md",
                "%t%.md",
                "100%.md",
            ])),
            ["100%.md"]
        );
    }

    /// Ticket 0273: after a slow claim the size has what is left, or nothing,
    /// and its git is then stopped before the harness stops the hook.
    #[test]
    fn the_size_is_given_up_before_the_hooks_time_is_over() {
        let began = Instant::now();
        let end = |after: u64| {
            let end = size_end(began, began + Duration::from_secs(after));
            end.duration_since(began).as_secs()
        };
        assert_eq!([end(0), end(3), end(15), end(25)], [10, 13, 20, 20]);
        let _ends = shuyi_crew::deadline::share(began);
        let git = git::run(Path::new("."), &["--version"]);
        assert!(git.is_err_and(|e| shuyi_crew::deadline::is_timed_out(&e)));
    }

    #[test]
    fn the_cap_holds_at_its_edge() {
        assert_eq!(read_capped(&b"abcd"[..], 4).map(|b| b.len()), Ok(4));
        assert!(read_capped(&b"abcde"[..], 4).is_err());
        assert_eq!(read_capped(&b""[..], 4).map(|b| b.len()), Ok(0));
    }

    #[test]
    fn codex_patch_headers_name_every_path() {
        let patch = "*** Begin Patch\n*** Add File: a/new.rs\n+x\n*** Update File: b.rs\r\n\
                     @@\n-x\n+y\n*** Move to: c.rs\n*** Delete File: d.rs\n*** End Patch\n";
        assert_eq!(patch_headers(patch), ["a/new.rs", "b.rs", "c.rs", "d.rs"]);
        let input = json!({"command": ["apply_patch", patch]});
        assert_eq!(patch_paths(&input).len(), 4);
        assert_eq!(patch_paths(&json!(patch)).len(), 4);
        assert_eq!(patch_paths(&json!({"input": patch})).len(), 4);
    }

    #[test]
    fn porcelain_entries_give_every_path_a_commit_would_take() {
        let text = "M  staged.rs\0 M modified.rs\0?? new/u.rs\0R  to.rs\0from.rs\0";
        assert_eq!(
            porcelain_paths(text, |_, _| false),
            ["staged.rs", "modified.rs", "new/u.rs", "to.rs", "from.rs"]
        );
    }

    #[test]
    fn a_path_is_made_relative_to_the_root_or_dropped() {
        let root = if cfg!(windows) {
            PathBuf::from("D:/w/repo")
        } else {
            PathBuf::from("/w/repo")
        };
        let sub = root.join("src");
        assert_eq!(
            repo_relative(&root, &sub, "a.rs"),
            Some("src/a.rs".to_owned())
        );
        assert_eq!(
            repo_relative(&root, &sub, "../b.rs"),
            Some("b.rs".to_owned())
        );
        let abs = root.join("c").join("d.rs");
        assert_eq!(
            repo_relative(&root, &sub, &abs.to_string_lossy()),
            Some("c/d.rs".to_owned())
        );
        assert_eq!(repo_relative(&root, &root, "."), None);
        assert_eq!(repo_relative(&root, &root, "../other/x.rs"), None);
        if cfg!(windows) {
            assert_eq!(
                repo_relative(&root, &root, "d:\\W\\Repo\\e.rs"),
                Some("e.rs".to_owned())
            );
        }
    }

    /// The golden of `name` under `tests/golden/hook/`.
    fn golden(name: &str) -> String {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("tests/golden/hook")
            .join(name);
        std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
            .trim_end()
            .to_owned()
    }

    #[test]
    fn each_harness_answers_in_its_own_shape() {
        let deny = Answer::Deny {
            agent: "AGENT".to_owned(),
            user: "USER".to_owned(),
        };
        let context = Answer::Context {
            agent: "AGENT".to_owned(),
            user: None,
        };
        let failed = failure_line("WHY");
        for harness in Harness::ALL {
            let pre = harness.events()[0].0;
            for (kind, answer) in [("deny", &deny), ("context", &context), ("failure", &failed)] {
                let said = render(harness, pre, answer).unwrap_or_default();
                let file = format!("{}-{kind}.json", harness.word());
                let want = golden(&file);
                let (got, want): (Value, Value) = (
                    serde_json::from_str(&said).unwrap_or_else(|e| panic!("{e}: {said}")),
                    serde_json::from_str(&want).unwrap_or_else(|e| panic!("{file}: {e}")),
                );
                assert_eq!(got, want, "{file}: {said}");
            }
            assert_eq!(render(harness, pre, &Answer::Nothing), None);
        }
        let stop = render(
            Harness::ClaudeCode,
            "Stop",
            &Answer::Continue("next".to_owned()),
        );
        assert_eq!(
            stop.as_deref(),
            Some(r#"{"decision":"block","reason":"next"}"#)
        );
    }

    #[test]
    fn no_answer_allows_asks_or_loosens_anything() {
        let answers = [
            Answer::Deny {
                agent: "a".to_owned(),
                user: "u".to_owned(),
            },
            Answer::Context {
                agent: "a".to_owned(),
                user: Some("u".to_owned()),
            },
            Answer::Continue("c".to_owned()),
            failure_line("w"),
            unreadable("w"),
        ];
        for harness in Harness::ALL {
            for (event, _) in harness.events() {
                for answer in &answers {
                    let Some(said) = render(harness, event, answer) else {
                        continue;
                    };
                    let value: Value =
                        serde_json::from_str(&said).unwrap_or_else(|e| panic!("{e}: {said}"));
                    for banned in ["\"allow\"", "\"ask\"", "updatedPermissions", "setMode"] {
                        assert!(!said.contains(banned), "{banned} in {said}");
                    }
                    assert!(value.is_object(), "{said}");
                }
            }
        }
    }

    /// The words the planner's holds print, each a hold code no user text
    /// may hold: every `const` of the plan schema's code enum (the one
    /// that names `exclusive`), which `tests/schemas.rs` keeps equal to the
    /// planner's types, so a new code joins this guard on its own.
    fn hold_codes() -> Vec<String> {
        let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/schemas/plan.v1.json");
        let text =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let schema: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
        let consts = |def: &Value| -> Vec<String> {
            def["oneOf"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|v| v["const"].as_str().map(str::to_owned))
                .collect()
        };
        let defs = schema["$defs"]
            .as_object()
            .or_else(|| schema["definitions"].as_object())
            .unwrap_or_else(|| panic!("no definitions in {}", path.display()));
        let codes = defs
            .values()
            .map(consts)
            .find(|c| c.iter().any(|w| w == "exclusive") && c.iter().any(|w| w == "cap"))
            .unwrap_or_else(|| panic!("no code enum in {}", path.display()));
        assert!(codes.len() >= 15, "{codes:?}");
        codes
    }

    #[test]
    fn no_user_text_holds_an_id_a_branch_a_path_or_a_hold_code() {
        let codes = hold_codes();
        for text in every_user_text() {
            let words: Vec<String> = text
                .split(|c: char| !c.is_alphanumeric() && c != '-')
                .map(str::to_lowercase)
                .collect();
            for w in &words {
                let id = |p: char| {
                    w.strip_prefix(p)
                        .is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
                };
                assert!(!id('e') && !id('r'), "an id `{w}` in {text}");
                assert!(!codes.contains(w), "a hold code `{w}` in {text}");
            }
            let branch = text
                .as_bytes()
                .windows(6)
                .any(|w| w[0] == b't' && w[1..5].iter().all(u8::is_ascii_digit) && w[5] == b'-');
            assert!(!branch, "a branch in {text}");
            assert!(!text.contains(['/', '\\']), "a path in {text}");
        }
    }
}
