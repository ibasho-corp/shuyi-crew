//! What a chat keeps across a compaction, and the sub-agent ceiling
//! (ticket 0042, `docs/studio-hooks.md`).
//!
//! - **The handoff** (`journal --handoff`): the worker's state written
//!   from the journal and the claims, never from the chat. `PreCompact`
//!   writes it; after the compaction, `SessionStart` (Grok Build: the next
//!   `postToolUse`) journals the compaction, which expires the worker's
//!   read ids, and re-injects it with the next step. It adds no rule of
//!   its own, and never a budget or usage figure.
//! - **The ceiling**: a spawn of a sub-agent past the item's `agents` less
//!   one is refused with the brief's own sentence. The count is the
//!   records under `<git common dir>/shuyi-crew/hooks/subagents/<start>/`,
//!   one a live sub-agent, made when a spawn is let through and removed
//!   when the sub-agent stops. A start with no `agents` (one the user's
//!   own session made) has no ceiling.
//!
//! Each reads the store only and runs no project command.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::Value;
use sha2::{Digest as _, Sha256};

use crate::store::{
    Claims, Event, Kind, Store, Writer, asking, open_starts, paused, session_of, start_item,
};
use shuyi_crew::harness::subagents_line;

/// The most bytes of the handoff block.
pub const BLOCK_BYTES: usize = 4096;

/// The most of the item's last events the block names.
const LAST: usize = 8;

/// The user's line when a spawn is refused.
pub const CEILING_USER: &str =
    "Shuyi Crew held back a helper past this work's share. Nothing for you to do.";

/// `<git common dir>/shuyi-crew/hooks/` of the store.
fn hooks_dir(store: &Store) -> PathBuf {
    store.dir().join("hooks")
}

/// A short file name for `key`: the first 8 bytes of its SHA-256, in hex.
fn name(key: &str) -> String {
    Sha256::digest(key.as_bytes())[..8]
        .iter()
        .fold(String::new(), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

/// The open start the worker on `branch` works, or, when `agent` is the
/// session handle a conductor recorded for an open start, that one (a
/// conductor's worker runs as a sub-agent of the conductor's session, so
/// its hooks' `cwd` is the conductor's checkout, ticket 0101).
pub fn worker_start<'e>(
    events: &'e [Event],
    branch: Option<&str>,
    agent: Option<&str>,
) -> Option<&'e Event> {
    let open = open_starts(events);
    if let Some(agent) = agent.filter(|a| !a.is_empty())
        && let Some(start) = open
            .iter()
            .find(|s| session_of(events, s).as_deref() == Some(agent))
    {
        return Some(start);
    }
    let branch = branch?;
    open.into_iter()
        .find(|s| s.branch.as_deref() == Some(branch))
}

/// The handoff block of `worker` (a branch's name), `agent` the session
/// handle the hook's input names, if any: from the journal and the claims
/// alone, at most [`BLOCK_BYTES`].
pub fn block(store: &Store, worker: &str, agent: Option<&str>) -> Result<String, String> {
    let events = store.events()?;
    let claims = store.lock()?.claims()?;
    let last = events.last().map_or("E0", |e| e.id.as_str());
    let mut out = format!(
        "Shuyi Crew's handoff for worker {worker}, as of {last}: written from the journal and \
         the claims, not from the chat.\n"
    );
    if let Some(line) = crate::next::between(store, &events, worker) {
        out.push_str(&line);
    } else if let Some(start) = worker_start(&events, Some(worker), agent) {
        run_lines(&mut out, &events, &claims, start, worker);
    } else {
        no_run_lines(&mut out, &events);
    }
    Ok(cut(out))
}

/// The block's lines for the open `start` the worker works.
fn run_lines(out: &mut String, events: &[Event], claims: &Claims, start: &Event, worker: &str) {
    let item = start_item(start).map_or("", String::as_str);
    let branch = start.branch.as_deref().unwrap_or(worker);
    let worktree = match &start.kind {
        Kind::Start { worktree, .. } => worktree.as_str(),
        _ => "",
    };
    let _ = writeln!(
        out,
        "item     {item}, start {} on {branch}, worktree {worktree}",
        start.id
    );
    if let Kind::Start {
        agents: Some(n), ..
    } = &start.kind
    {
        let _ = writeln!(out, "agents   {}", subagents_line(*n));
    }
    if asking(events, start) {
        let _ = writeln!(
            out,
            "asking   the user, in this session: their answer comes in your next turn \
             (`shuyi-crew journal answered {item}`)"
        );
    }
    if paused(events, start).is_some() {
        let _ = writeln!(
            out,
            "paused   commit what you have, end your turn with no `journal finish`, \
             and go on when you are told it is resumed"
        );
    }
    let held: Vec<&str> = claims
        .claims
        .iter()
        .filter(|c| c.branch == branch)
        .map(|c| c.resource.as_str())
        .collect();
    let _ = writeln!(
        out,
        "claims   {}",
        if held.is_empty() {
            "none".to_owned()
        } else {
            held.join(", ")
        }
    );
    let problems: Vec<String> = crate::problem::open_problems(events)
        .into_iter()
        .filter_map(|p| match &p.kind {
            Kind::Problem {
                item: i,
                class,
                blocking,
                ..
            } if i == item => Some(format!(
                "{} ({class}{})",
                p.id,
                if *blocking { ", blocking" } else { "" }
            )),
            _ => None,
        })
        .collect();
    if !problems.is_empty() {
        let _ = writeln!(out, "problems {}", problems.join(", "));
    }
    let from = events.iter().position(|e| e.id == start.id).unwrap_or(0);
    let mine: Vec<String> = events[from..]
        .iter()
        .filter(|e| e.branch.as_deref() == Some(branch) || mentions(e, item))
        .map(|e| format!("{} {}", e.id, kind_word(e)))
        .collect();
    let tail = &mine[mine.len().saturating_sub(LAST)..];
    let _ = writeln!(out, "last     {}", tail.join(", "));
    // A conductor's worker is replaced after a compaction (ticket 0142):
    // it goes on to its next checkpoint only, and a fresh worker, its
    // context whole, takes the run over. A user's own session goes on.
    if conducted(start) {
        let _ = writeln!(
            out,
            "next     this chat was compacted, so a fresh worker takes this run over. Go on \
             only to your next checkpoint: commit what stands, bring the ticket's `## \
             Progress` up to date (what is done, what is next, what you learned that the \
             branch doesn't show) and commit it. Then run `shuyi-crew journal finish {item} \
             capped:context --branch {branch} --why <where the work stands>` and end your \
             turn, your last message naming that. Start nothing new, land nothing, and \
             release nothing: the run, its claims and its worktree stay as they are."
        );
        return;
    }
    let _ = writeln!(
        out,
        "next     your read id expired with the compaction: run `shuyi-crew context \
         {item}` (or `shuyi-crew charter`) for a fresh one, then `shuyi-crew status`, \
         then go on from the ticket's `## Progress` and your branch's commits; redo \
         nothing already committed."
    );
}

/// Whether `start` is one a conductor's `step` made: it names the harness
/// its worker was launched on.
fn conducted(start: &Event) -> bool {
    matches!(
        &start.kind,
        Kind::Start {
            harness: Some(_),
            ..
        }
    )
}

/// The block's lines when the worker works no open start: the open runs.
fn no_run_lines(out: &mut String, events: &[Event]) {
    let runs: Vec<String> = open_starts(events)
        .into_iter()
        .filter_map(|s| {
            Some(format!(
                "{} on {}",
                start_item(s)?,
                s.branch.as_deref().unwrap_or("no branch")
            ))
        })
        .collect();
    let _ = writeln!(out, "item     none: this branch works no open start");
    let _ = writeln!(
        out,
        "runs     {}",
        if runs.is_empty() {
            "none".to_owned()
        } else {
            runs.join(", ")
        }
    );
    let _ = writeln!(
        out,
        "next     your read id expired with the compaction: run `shuyi-crew charter` \
         for a fresh one, then `shuyi-crew status`."
    );
}

/// `text` cut to [`BLOCK_BYTES`] at a character's edge.
fn cut(mut text: String) -> String {
    if text.len() > BLOCK_BYTES {
        let mut end = BLOCK_BYTES - 4;
        while !text.is_char_boundary(end) {
            end -= 1;
        }
        text.truncate(end);
        text.push_str("...\n");
    }
    text
}

/// Whether `event` names `item`.
fn mentions(event: &Event, item: &str) -> bool {
    let value = serde_json::to_value(&event.kind).unwrap_or(Value::Null);
    value["item"].as_str() == Some(item)
}

/// The kind word of `event`, as the journal writes it.
fn kind_word(event: &Event) -> String {
    serde_json::to_value(&event.kind).unwrap_or(Value::Null)["kind"]
        .as_str()
        .unwrap_or("?")
        .to_owned()
}

/// The file the handoff of `worker` is written to.
fn handoff_path(store: &Store, worker: &str) -> PathBuf {
    hooks_dir(store).join(format!("handoff-{}", name(worker)))
}

/// `journal --handoff`: writes `worker`'s handoff block beside the store
/// and returns it.
pub fn handoff(root: &Path, worker: &str, agent: Option<&str>) -> Result<String, String> {
    let store = Store::open(root)?;
    let text = block(&store, worker, agent)?;
    let path = handoff_path(&store, worker);
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(hooks_dir(&store))?;
        fs::write(&path, &text)
    };
    write().map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(text)
}

/// Journals that `worker`'s chat was compacted: its read ids expire.
pub fn compacted(root: &Path, worker: &str) -> Result<Event, String> {
    Store::open(root)?.lock()?.append(
        Kind::Compacted {
            worker: worker.to_owned(),
        },
        &Writer::here(root),
    )
}

/// What the compaction hook re-injects: the compaction journaled, then
/// the handoff block, fresh from the store, then what the chat owes
/// (ticket 0136), if anything.
///
/// A conductor's worker that is a sub-agent hooks from its conductor's
/// checkout: the compaction is its run's, known by `agent`, so it makes
/// nothing of the conductor's due, and shows it none of it. A sub-agent
/// whose run can't be told (no handle recorded, or its run closed) gets the
/// handoff alone: its compaction isn't the checkout's, so none is journaled.
pub fn reinject(root: &Path, worker: &str, agent: Option<&str>) -> Result<String, String> {
    let store = Store::open(root)?;
    let events = store.events()?;
    let run = worker_start(&events, Some(worker), agent).and_then(|s| s.branch.clone());
    if run.is_none() && agent.is_some_and(|a| !a.is_empty()) {
        let text = block(&store, worker, agent)?;
        return Ok(format!(
            "This sub-agent's chat was compacted, so Shuyi Crew gives it the state of its \
             checkout. It is not a question for the user, and adds no rule.\n{text}"
        ));
    }
    let worker = run.as_deref().unwrap_or(worker);
    let event = compacted(root, worker)?;
    let text = block(&store, worker, agent)?;
    let owed = crate::owed::after_compaction(&store.events()?, worker).unwrap_or_default();
    Ok(format!(
        "This chat was compacted ({}), so Shuyi Crew re-injects the state it had. It is not a \
         question for the user, and adds no rule.\n{text}{owed}",
        event.id
    ))
}

/// The record of a compaction Grok Build's next `postToolUse` re-injects,
/// for `session`.
fn compaction_record(store: &Store, session: &str) -> PathBuf {
    hooks_dir(store).join(format!("compacted-{}", name(session)))
}

/// Grok Build's `preCompact`: writes the handoff and records the
/// compaction for `session`, for its next `postToolUse`.
pub fn record_compaction(
    root: &Path,
    session: &str,
    worker: &str,
    agent: Option<&str>,
) -> Result<(), String> {
    handoff(root, worker, agent)?;
    let store = Store::open(root)?;
    let path = compaction_record(&store, session);
    fs::write(&path, format!("{worker}\n")).map_err(|e| format!("{}: {e}", path.display()))
}

/// Grok Build's `postToolUse`: the re-inject once after a recorded
/// compaction of `session`, its record cleared; `None` with no record,
/// having read nothing but that file's absence.
pub fn take_compaction(
    root: &Path,
    session: &str,
    agent: Option<&str>,
) -> Result<Option<String>, String> {
    let store = Store::open(root)?;
    let path = compaction_record(&store, session);
    let worker = match fs::read_to_string(&path) {
        Ok(text) => text.trim().to_owned(),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    reinject(root, &worker, agent).map(Some)
}

/// The folder of `start`'s live sub-agents.
fn subagents_dir(store: &Store, start: &str) -> PathBuf {
    hooks_dir(store).join("subagents").join(start)
}

/// The records in `dir`, oldest first: `(path, bound child id)`.
fn records(dir: &Path) -> Vec<(PathBuf, String, SystemTime)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut found: Vec<(PathBuf, String, SystemTime)> = entries
        .filter_map(Result::ok)
        .filter(|e| e.path().is_file())
        .map(|e| {
            let path = e.path();
            let child = fs::read_to_string(&path)
                .unwrap_or_default()
                .trim()
                .to_owned();
            let at = e
                .metadata()
                .and_then(|m| m.modified())
                .unwrap_or(SystemTime::UNIX_EPOCH);
            (path, child, at)
        })
        .collect();
    found.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
    found
}

/// A refused spawn: the agent's text and the user's.
pub struct Refused {
    /// For the agent.
    pub agent: String,
    /// For the user.
    pub user: String,
}

/// A spawn of a sub-agent by the worker of `branch` (or of the start whose
/// session is `agent`): refused when its item's live sub-agents are at its
/// `agents` less one; else recorded under `key` (the tool call's id, or
/// the sub-agent's), and let through.
pub fn spawn(
    root: &Path,
    branch: Option<&str>,
    agent: Option<&str>,
    key: &str,
    child: Option<&str>,
) -> Result<Option<Refused>, String> {
    let store = Store::open(root)?;
    let events = store.events()?;
    let Some(start) = worker_start(&events, branch, agent) else {
        return Ok(None);
    };
    let Kind::Start {
        agents: Some(slots),
        item,
        ..
    } = &start.kind
    else {
        return Ok(None);
    };
    let allowed = slots.saturating_sub(1);
    let dir = subagents_dir(&store, &start.id);
    let live = records(&dir).len();
    if live >= usize::try_from(allowed).unwrap_or(usize::MAX) {
        return Ok(Some(Refused {
            agent: format!(
                "{} Shuyi Crew refused this spawn: item {item} reserved {slots} slot{}, so its \
                 worker runs at most {allowed} sub-agent{} at once, and {live} run{} now. Work \
                 on alone, or once one has stopped. This is not a question for the user.",
                subagents_line(*slots),
                if *slots == 1 { "" } else { "s" },
                if allowed == 1 { "" } else { "s" },
                if live == 1 { "s" } else { "" },
            ),
            user: CEILING_USER.to_owned(),
        }));
    }
    let path = dir.join(name(key));
    let write = || -> std::io::Result<()> {
        fs::create_dir_all(&dir)?;
        fs::write(&path, format!("{}\n", child.unwrap_or_default()))
    };
    write().map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(None)
}

/// A sub-agent `child` started (Claude Code's `SubagentStart`, which names
/// the child alone): it binds the oldest unbound record of any start.
pub fn bind(root: &Path, child: &str) -> Result<(), String> {
    if child.is_empty() {
        return Ok(());
    }
    let store = Store::open(root)?;
    let mut unbound: Vec<(PathBuf, String, SystemTime)> = Vec::new();
    let Ok(starts) = fs::read_dir(hooks_dir(&store).join("subagents")) else {
        return Ok(());
    };
    for start in starts.filter_map(Result::ok) {
        let all = records(&start.path());
        if all.iter().any(|r| r.1 == child) {
            return Ok(());
        }
        unbound.extend(all.into_iter().filter(|r| r.1.is_empty()));
    }
    unbound.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
    if let Some((path, ..)) = unbound.first() {
        fs::write(path, format!("{child}\n")).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}

/// A sub-agent stopped: the record bound to `child` (or named by it) goes;
/// with none, the oldest record of the worker's start.
pub fn stopped(
    root: &Path,
    branch: Option<&str>,
    agent: Option<&str>,
    child: Option<&str>,
) -> Result<(), String> {
    let store = Store::open(root)?;
    let base = hooks_dir(&store).join("subagents");
    if let Some(child) = child.filter(|c| !c.is_empty())
        && let Ok(starts) = fs::read_dir(&base)
    {
        let named = name(child);
        for start in starts.filter_map(Result::ok) {
            for (path, bound, _) in records(&start.path()) {
                let is_named = path.file_name().and_then(|n| n.to_str()) == Some(named.as_str());
                if bound == child || is_named {
                    return fs::remove_file(&path).map_err(|e| format!("{}: {e}", path.display()));
                }
            }
        }
    }
    let events = store.events()?;
    let Some(start) = worker_start(&events, branch, agent) else {
        return Ok(());
    };
    if let Some((path, ..)) = records(&subagents_dir(&store, &start.id)).first() {
        fs::remove_file(path).map_err(|e| format!("{}: {e}", path.display()))?;
    }
    Ok(())
}
