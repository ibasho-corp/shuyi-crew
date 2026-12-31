//! `shuyi-crew scope`: the user's own scope change on its way to a running
//! worker (ticket 0158, `docs/scope.md`). The user types it in the
//! conductor's chat; the conductor journals it word for word; the worker
//! reads it from the journal and takes it, or declines it for one of
//! three reasons.
//!
//! What makes the words the user's, each checked by [`amend`]:
//!
//! 1. The harness's `UserPromptSubmit` hook recorded their digest in the
//!    conductor's session ([`record`]), after the item's start.
//! 2. The harness's own transcript of that session, at the path the hook
//!    was given, says a human sent a prompt holding them, after the item's
//!    start. The hook alone can't say so: it also runs for another
//!    session's message, a sub-agent's report and a scheduled task, and
//!    its input doesn't tell them apart.
//!
//! Anything it can't check is a refusal, never a pass. The hook's record
//! holds digests and no text.

use std::collections::BTreeSet;
use std::io::{BufRead as _, BufReader, Write as _};
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};
use shuyi_crew::{secret, usage};

use crate::charter;
use crate::config::Config;
use crate::refusal;
use crate::run::{ProjectCommand, check_id};
use crate::store::{Event, Kind, Store, WHY_BYTES, Waits, Writer, idle, open_starts, start_item};
use crate::store::{paused, session_of, waits};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew scope <item> [--json]
                                  the user's scope changes to <item>, from
                                  the journal: each open, accepted or
                                  declined, in the user's words
  shuyi-crew scope amend <item> --words <text> --ack R<n>
                                  the conductor's: journal a scope change the
                                  user typed in this chat since <item>
                                  started; <text> is a whole prompt or a
                                  whole paragraph of it, as typed, else
                                  refused (exit 3), and never a secret value
                                  or a file's contents. Prints E<n> and the
                                  line to send the worker (docs/scope.md)
  shuyi-crew scope accept <item> E<n>
                                  the worker's: write the words into the
                                  ticket's Scope here, by `context.amend`,
                                  and journal that the item takes them
  shuyi-crew scope decline <item> E<n> --reason touches|size|green --why <text>
                                  the worker's: journal that it doesn't, and
                                  why, never a secret value or a file's
                                  contents; the change becomes a ticket of
                                  its own
";

/// Why a worker may decline an amendment.
pub const REASONS: [&str; 3] = ["touches", "size", "green"];

/// The variable in which Claude Code gives a command its session's id.
const SESSION: &str = "CLAUDE_CODE_SESSION_ID";

/// The store's folder of the prompts' digests, a file per session.
const PROMPTS: &str = "prompts";

/// The store's file naming the session that conducts.
const CONDUCTOR: &str = "conductor-session";

/// `scope`'s arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Args {
    /// Print the item's amendments.
    Show { item: String, json: bool },
    /// Journal the user's words.
    Amend { item: String, words: String },
    /// Take an amendment.
    Accept { item: String, event: String },
    /// Decline one.
    Decline {
        item: String,
        event: String,
        reason: String,
        why: String,
    },
}

impl Args {
    /// The item.
    pub fn item(&self) -> &str {
        match self {
            Args::Show { item, .. }
            | Args::Amend { item, .. }
            | Args::Accept { item, .. }
            | Args::Decline { item, .. } => item,
        }
    }

    /// Refuses a credential in its text (ticket 0028).
    pub fn no_credential(&self) -> Result<(), String> {
        match self {
            Args::Amend { words, .. } => secret::refuse("`--words`", words),
            Args::Decline { why, .. } => secret::refuse("`--why`", why),
            Args::Show { .. } | Args::Accept { .. } => Ok(()),
        }
    }
}

/// Whether `words` change an item's scope, so they quote a read id.
pub fn gated(words: &[&str]) -> bool {
    matches!(words, ["scope", "amend", ..])
}

/// `words` as `scope`'s arguments (its gate's flags taken out): `None`
/// when they are another subcommand's.
pub fn parse(words: &[&str]) -> Option<Result<Args, String>> {
    let ["scope", rest @ ..] = words else {
        return None;
    };
    Some(match rest {
        ["amend", item, "--words", text] => id(item).and_then(|item| {
            within("--words", text)?;
            Ok(Args::Amend {
                item,
                words: (*text).to_owned(),
            })
        }),
        ["amend", ..] => Err("`scope amend` takes <item> --words <text> --ack R<n>".to_owned()),
        ["accept", item, event] => id(item).and_then(|item| {
            Ok(Args::Accept {
                item,
                event: event_id(event)?,
            })
        }),
        ["accept", ..] => Err("`scope accept` takes <item> E<n>".to_owned()),
        ["decline", item, event, flags @ ..] => decline(item, event, flags),
        ["decline", ..] => Err(DECLINE.to_owned()),
        [item] => id(item).map(|item| Args::Show { item, json: false }),
        [item, "--json"] => id(item).map(|item| Args::Show { item, json: true }),
        _ => Err("`scope` takes <item> [--json], `amend`, `accept` or `decline`".to_owned()),
    })
}

const DECLINE: &str =
    "`scope decline` takes <item> E<n> --reason touches|size|green --why <text>, both flags needed";

fn decline(item: &str, event: &str, flags: &[&str]) -> Result<Args, String> {
    let (["--reason", reason, "--why", why] | ["--why", why, "--reason", reason]) = flags else {
        return Err(DECLINE.to_owned());
    };
    if !REASONS.contains(reason) {
        return Err(format!(
            "`--reason` takes {}, not `{reason}`: \"the conductor asked\" is none, as the journal \
             says the user did",
            REASONS.join(", ")
        ));
    }
    within("--why", why)?;
    Ok(Args::Decline {
        item: id(item)?,
        event: event_id(event)?,
        reason: (*reason).to_owned(),
        why: (*why).to_owned(),
    })
}

fn id(item: &str) -> Result<String, String> {
    check_id(item).map(|()| item.to_owned())
}

fn event_id(text: &str) -> Result<String, String> {
    text.strip_prefix('E')
        .filter(|n| !n.starts_with('0') && n.parse::<u64>().is_ok())
        .map(|_| text.to_owned())
        .ok_or_else(|| format!("`{text}` isn't an event: E and a number"))
}

/// Refuses a blank text, or one over [`WHY_BYTES`]: never cut.
fn within(flag: &str, text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err(format!("`{flag}` is blank"));
    }
    if text.len() > WHY_BYTES {
        return Err(format!(
            "`{flag}` is at most {WHY_BYTES} bytes; this one is {}: nothing is cut. Give one \
             paragraph of it",
            text.len()
        ));
    }
    Ok(())
}

/// Where an amendment stands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "state", rename_all = "lowercase")]
pub enum State {
    /// The worker hasn't answered it.
    Open,
    /// The worker took it into its ticket.
    Accepted,
    /// The worker declined it.
    Declined {
        /// One of [`REASONS`].
        reason: String,
        /// Its words on it.
        why: String,
    },
}

/// One `scope-amended` event and what became of it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Amendment {
    /// The event, `E<n>`.
    pub event: String,
    /// The user's words.
    pub words: String,
    /// Where it stands.
    #[serde(flatten)]
    pub state: State,
}

/// `item`'s amendments, in the journal's order.
pub fn amendments(events: &[Event], item: &str) -> Vec<Amendment> {
    let mut found: Vec<Amendment> = Vec::new();
    for e in events {
        match &e.kind {
            Kind::ScopeAmended { item: i, words, .. } if i == item => found.push(Amendment {
                event: e.id.clone(),
                words: words.clone(),
                state: State::Open,
            }),
            Kind::ScopeAccepted { item: i, amendment } if i == item => {
                if let Some(a) = found.iter_mut().find(|a| a.event == *amendment) {
                    a.state = State::Accepted;
                }
            }
            Kind::ScopeDeclined {
                item: i,
                amendment,
                reason,
                why,
            } if i == item => {
                if let Some(a) = found.iter_mut().find(|a| a.event == *amendment) {
                    a.state = State::Declined {
                        reason: reason.clone(),
                        why: why.clone(),
                    };
                }
            }
            _ => {}
        }
    }
    found
}

/// The open amendments of `item` for its context pack: empty for none.
pub fn open_block(events: &[Event], item: &str) -> String {
    let open: Vec<String> = amendments(events, item)
        .into_iter()
        .filter(|a| a.state == State::Open)
        .map(|a| format!("{}:\n\n{}", a.event, quoted(&a.words)))
        .collect();
    if open.is_empty() {
        return String::new();
    }
    format!(
        "**The user's scope change, open** (journaled, in the user's own words; `shuyi-crew scope \
         {item}`). Take each at your next checkpoint (`shuyi-crew scope accept {item} E<n>`), or \
         decline it (`shuyi-crew scope decline {item} E<n> --reason touches|size|green --why \
         <text>`):\n\n{}",
        open.join("\n\n")
    )
}

/// `text` as a Markdown quote, so none of its lines reads as a heading.
fn quoted(text: &str) -> String {
    text.trim()
        .lines()
        .map(|l| format!("> {l}").trim_end().to_owned())
        .collect::<Vec<_>>()
        .join("\n")
}

/// Runs `scope` in the worktree `root`.
pub fn run(root: &Path, config: &Config, args: &Args) -> Result<ExitCode, String> {
    let store = Store::open(root)?;
    match args {
        Args::Show { item, json } => show(&store, item, *json)?,
        Args::Amend { item, words } => amend(root, &store, item, words)?,
        Args::Accept { item, event } => accept(root, config, &store, item, event)?,
        Args::Decline {
            item,
            event,
            reason,
            why,
        } => {
            let _answering = answering(&store, item)?;
            let lock = store.lock()?;
            let writer = Writer::here(root);
            open_amendment(&lock.events()?, item, event, &writer)?;
            let kind = Kind::ScopeDeclined {
                item: item.clone(),
                amendment: event.clone(),
                reason: reason.clone(),
                why: why.clone(),
            };
            println!("{}", lock.append(kind, &writer)?.id);
        }
    }
    Ok(ExitCode::SUCCESS)
}

fn show(store: &Store, item: &str, as_json: bool) -> Result<(), String> {
    let found = amendments(&store.events()?, item);
    if as_json {
        println!(
            "{}",
            json!({"schema": "shuyi-crew/scope/v1", "item": item, "amendments": found})
        );
        return Ok(());
    }
    if found.is_empty() {
        println!("{item} has no amendment: its Scope is its ticket's");
    }
    for a in found {
        let state = match &a.state {
            State::Open => "open".to_owned(),
            State::Accepted => "accepted".to_owned(),
            State::Declined { reason, why } => format!("declined ({reason}): {why}"),
        };
        println!("{}  {state}\n{}", a.event, quoted(&a.words));
    }
    Ok(())
}

/// Journals the user's `words` as an amendment of `item`, or refuses.
fn amend(root: &Path, store: &Store, item: &str, words: &str) -> Result<(), String> {
    let session = conducting(store)?;
    let lock = store.lock()?;
    let writer = Writer::here(root);
    let branch = writer.read_branch()?;
    let events = lock.events()?;
    let open = open_starts(&events);
    if let Some(own) = open
        .iter()
        .find(|s| branch.is_some() && s.branch.as_deref() == branch)
    {
        return Err(refusal::text(&format!(
            "this branch runs `{}`: only the conductor's chat journals the user's scope change.\n\
             Work from what `shuyi-crew scope <item>` prints.",
            start_item(own).map_or("", String::as_str)
        )));
    }
    let start = open
        .into_iter()
        .find(|s| matches!(&s.kind, Kind::Start { item: i, parent: None, .. } if i == item))
        .ok_or_else(|| {
            refusal::text(&format!(
                "`{item}` has no open start: an amendment is for an item that is running.\n\
                 Change its ticket instead, or write a new one."
            ))
        })?;
    if waits(&events, start) == Some(Waits::Merge) {
        return Err(refusal::text(&format!(
            "`{item}`'s run has finished: it only waits for its pull request's merge.\n\
             Write a new ticket for the change."
        )));
    }
    let prompt = typed(store, &session, start.at, words)?;
    let event = lock.append(
        Kind::ScopeAmended {
            item: item.to_owned(),
            words: words.trim().to_owned(),
            prompt,
            session,
        },
        &writer,
    )?;
    println!("{}\n[shuyi-scope] {item} amended, {}", event.id, event.id);
    if paused(&events, start).is_some() {
        eprintln!(
            "shuyi-crew: `{item}` is paused: send the line to nobody until it is resumed \
             (`shuyi-crew journal resume {item}`), then with it"
        );
    } else if idle(&events, start) {
        eprintln!(
            "shuyi-crew: no session is at work on `{item}`: send the line to nobody, its next \
             worker's `context` prints the amendment"
        );
    } else if let Some(to) = session_of(&events, start) {
        eprintln!("shuyi-crew: send that line to `{to}`");
    }
    Ok(())
}

/// The calling session's id, when it is the one that conducts.
fn conducting(store: &Store) -> Result<String, String> {
    let session = own_session().ok_or_else(|| {
        refusal::text(
            "this harness doesn't say which session calls, so nothing shows that the user typed \
             these words here.\nWrite a ticket for the change.",
        )
    })?;
    if !is_conductor(store, &session) {
        return Err(refusal::text(
            "this session isn't the conductor's: the one that last ran `shuyi-crew step` is.\n\
             The user's scope change is journaled from the chat that conducts the course.",
        ));
    }
    Ok(session)
}

/// The id of the session noted as the conductor's, if one is.
pub fn conductor(store: &Store) -> Option<String> {
    let noted = std::fs::read_to_string(store.dir().join(CONDUCTOR)).ok()?;
    let id = noted.trim();
    (!id.is_empty()).then(|| id.to_owned())
}

/// Since when that session is the conductor's, in seconds since the epoch.
pub fn conductor_since(store: &Store) -> Option<u64> {
    let noted = std::fs::metadata(store.dir().join(CONDUCTOR)).ok()?;
    let since = noted.modified().ok()?.duration_since(std::time::UNIX_EPOCH);
    since.ok().map(|d| d.as_secs())
}

/// Whether `session` is the one noted as the conductor's.
pub fn is_conductor(store: &Store, session: &str) -> bool {
    conductor(store).is_some_and(|id| id == session)
}

pub fn own_session() -> Option<String> {
    std::env::var(SESSION).ok().filter(|s| !s.trim().is_empty())
}

/// Notes the calling session as the one that conducts: `step`'s caller.
/// A note that can't be written only makes `scope amend` refuse. One that
/// stands isn't written again: its file's time is [`conductor_since`].
pub fn note_conductor(store: &Store) {
    if let Some(session) = own_session()
        && !is_conductor(store, session.trim())
        && let Err(e) = std::fs::write(store.dir().join(CONDUCTOR), format!("{session}\n"))
    {
        eprintln!("shuyi-crew: warning: the conductor's session can't be noted: {e}");
    }
}

/// Takes the open amendment `event` into the ticket, then journals it.
fn accept(
    root: &Path,
    config: &Config,
    store: &Store,
    item: &str,
    event: &str,
) -> Result<(), String> {
    let _answering = answering(store, item)?;
    let words = open_amendment(&store.events()?, item, event, &Writer::here(root))?;
    // Outside the store's lock: a project's command may take its time. It
    // writes nothing the second time, so a call cut off here is run again.
    let amend = config.context.as_ref().and_then(|c| c.amend.as_deref());
    if let Some(line) = amend {
        let command =
            ProjectCommand::new("context.amend", line, &[("{id}", item), ("{event}", event)]);
        let said = command.output_with(root, Some(&words))?;
        print!("{said}");
    }
    let lock = store.lock()?;
    // Read again: the project's command or the wait may have moved `HEAD`.
    let writer = Writer::here(root);
    open_amendment(&lock.events()?, item, event, &writer)?;
    let kind = Kind::ScopeAccepted {
        item: item.to_owned(),
        amendment: event.to_owned(),
    };
    println!("{}", lock.append(kind, &writer)?.id);
    if amend.is_some() {
        println!(
            "Commit the ticket, and add what the change needs to its Touches and its acceptance \
             criteria."
        );
    } else {
        println!(
            "shuyi-crew.ron names no `context.amend`: write this into the item's Scope yourself, \
             and commit it:\n\n**Amended ({event}):**\n\n{}",
            quoted(&words)
        );
    }
    Ok(())
}

/// Holds `item`'s answers until dropped, or refuses while another call
/// answers one: a decline can't pass an `accept` whose project's command is
/// writing the ticket, nor can two of those write it at once.
fn answering(store: &Store, item: &str) -> Result<std::fs::File, String> {
    let name = hex(item.as_bytes());
    let path = store.dir().join(format!("scope-{}.lock", &name[..16]));
    let file = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    match file.try_lock() {
        Ok(()) => Ok(file),
        Err(std::fs::TryLockError::WouldBlock) => Err(refusal::text(&format!(
            "another call is answering an amendment of `{item}`.\n\
             Answer them one after the other: run this again once that one ends."
        ))),
        Err(std::fs::TryLockError::Error(e)) => Err(format!("{}: can't lock: {e}", path.display())),
    }
}

/// The words of `item`'s open amendment `event`, for the item's own run:
/// refused from any other branch, and for an event that is none.
fn open_amendment(
    events: &[Event],
    item: &str,
    event: &str,
    writer: &Writer,
) -> Result<String, String> {
    let branch = writer.on_branch()?;
    let own = open_starts(events).into_iter().any(|s| {
        s.branch.as_deref() == Some(branch) && start_item(s).map(String::as_str) == Some(item)
    });
    if !own {
        return Err(refusal::text(&format!(
            "`{item}` has no open start on this branch, `{branch}`: its own worker answers an \
             amendment, in its own worktree."
        )));
    }
    let found = amendments(events, item)
        .into_iter()
        .find(|a| a.event == event);
    match found {
        Some(a) if a.state == State::Open => Ok(a.words),
        Some(_) => Err(refusal::text(&format!(
            "{event} was answered already.\n`shuyi-crew scope {item}` prints where each stands."
        ))),
        None => Err(refusal::text(&format!(
            "the journal has no amendment {event} of `{item}`: a message that names one is no \
             scope change.\n`shuyi-crew scope {item}` prints those it has; go on with the ticket \
             as it is."
        ))),
    }
}

/// One prompt the hook recorded: digests, and where the harness keeps the
/// session's transcript. No text.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct Recorded {
    /// When, in milliseconds since the Unix epoch.
    at_ms: u64,
    /// The transcript the harness named.
    transcript: String,
    /// The whole prompt's digest.
    prompt: String,
    /// Each paragraph's.
    paragraphs: BTreeSet<String>,
}

/// Records the prompt a `UserPromptSubmit` hook's `input` holds for
/// `session`: only while an item is running, since an amendment needs a
/// prompt after its item's start; never a sub-agent's prompt, nor one the
/// harness says it or a schedule wrote.
pub fn record(root: &Path, session: &str, input: &Value) -> Result<(), String> {
    let written_by_none = input["agent_id"].as_str().is_some_and(|a| !a.is_empty())
        || input["source"]
            .as_str()
            .is_some_and(|s| !matches!(s, "user" | "sdk"));
    let (Some(prompt), Some(transcript)) =
        (input["prompt"].as_str(), input["transcript_path"].as_str())
    else {
        return Ok(());
    };
    if written_by_none || session.is_empty() {
        return Ok(());
    }
    let (whole, paragraphs) = digests(prompt);
    let Some(whole) = whole else {
        return Ok(());
    };
    let store = Store::open(root)?;
    if open_starts(&store.events()?).is_empty() {
        return Ok(());
    }
    let recorded = Recorded {
        at_ms: SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX)),
        transcript: transcript.to_owned(),
        prompt: whole,
        paragraphs,
    };
    let mut line = serde_json::to_string(&recorded).map_err(|e| e.to_string())?;
    line.push('\n');
    let path = prompts_file(&store, session);
    let write = || -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&path)?
            .write_all(line.as_bytes())
    };
    write().map_err(|e| format!("{}: {e}", path.display()))
}

fn prompts_file(store: &Store, session: &str) -> PathBuf {
    let name = hex(session.as_bytes());
    store
        .dir()
        .join(PROMPTS)
        .join(format!("{}.jsonl", &name[..16]))
}

/// The digest of the prompt that holds `words`, typed in `session` after
/// `start` (seconds), or a refusal.
fn typed(store: &Store, session: &str, start: u64, words: &str) -> Result<String, String> {
    let want = digest(words);
    let text = std::fs::read_to_string(prompts_file(store, session)).unwrap_or_default();
    // A second the start shares with the prompt can't be told apart: it
    // counts as before.
    let recorded = text
        .lines()
        .filter_map(|l| serde_json::from_str::<Recorded>(l).ok())
        .filter(|r| r.at_ms / 1000 > start)
        .find(|r| r.prompt == want || r.paragraphs.contains(&want))
        .ok_or_else(|| {
            refusal::text(
                "these words are no whole prompt, nor a whole paragraph of one, that the user \
                 typed in this chat since the item started.\n\
                 Give the user's own words, unchanged; a change they didn't type here is a ticket.",
            )
        })?;
    if by_a_human(Path::new(&recorded.transcript), start, &want) {
        Ok(recorded.prompt)
    } else {
        Err(refusal::text(
            "this chat was sent these words, but the harness's own record of it doesn't say that \
             the user typed them: a message, a report or a scheduled task is no scope change.\n\
             Write a ticket for the change.",
        ))
    }
}

/// Whether the transcript at `path` has a prompt sent after `start` that
/// holds the words of digest `want`, and says a human sent it. A
/// transcript that can't be read, or whose rows have another shape, says
/// no.
fn by_a_human(path: &Path, start: u64, want: &str) -> bool {
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    BufReader::new(file)
        .split(b'\n')
        .map_while(Result::ok)
        .filter_map(|line| {
            // Most rows are no prompt: only one that can be is parsed.
            let text = String::from_utf8(line).ok()?;
            text.contains("\"human\"")
                .then(|| serde_json::from_str::<Value>(&text).ok())?
        })
        .any(|row| row_says_human(&row, start, want))
}

fn row_says_human(row: &Value, start: u64, want: &str) -> bool {
    // A prompt sent while a turn ran is kept as an attachment of it.
    let queued = &row["attachment"];
    let (said, content) = match row["type"].as_str() {
        Some("user") => (row, &row["message"]["content"]),
        Some("attachment") if queued["type"] == "queued_command" => (queued, &queued["prompt"]),
        _ => return false,
    };
    let not_typed = ["hostSaysNotTyped", "textNotTyped"]
        .iter()
        .any(|k| row[*k] == true || said[*k] == true);
    let after = row["timestamp"]
        .as_str()
        .and_then(usage::rfc3339)
        .is_some_and(|at| at > start);
    if said["origin"]["kind"] != "human" || not_typed || !after {
        return false;
    }
    let text = match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|b| b["text"].as_str())
            .collect::<Vec<_>>()
            .join("\n\n"),
        _ => return false,
    };
    let (whole, paragraphs) = digests(&text);
    whole.as_deref() == Some(want) || paragraphs.contains(want)
}

/// The digests of `prompt`, whole and of each paragraph, of what the user
/// typed in it ([`typed_part`]); no whole one when nothing is left.
fn digests(prompt: &str) -> (Option<String>, BTreeSet<String>) {
    let text = typed_part(prompt);
    let mut paragraphs = BTreeSet::new();
    let mut paragraph = String::new();
    for line in text.lines().chain([""]) {
        if line.trim().is_empty() {
            if !paragraph.is_empty() {
                paragraphs.insert(digest(&paragraph));
                paragraph.clear();
            }
        } else {
            paragraph.push_str(line);
            paragraph.push('\n');
        }
    }
    let whole = (!paragraphs.is_empty()).then(|| digest(&text));
    (whole, paragraphs)
}

/// `prompt` without the blocks the harness puts in one, and without what
/// the user only pasted, which may be anyone's words. A block that isn't
/// closed takes the rest with it.
fn typed_part(prompt: &str) -> String {
    typed_part_counted(prompt).0
}

/// [`typed_part`], and how many `<` it looked at: each at most once, so a
/// long prompt is read in the few seconds the hook has.
fn typed_part_counted(prompt: &str) -> (String, usize) {
    const BLOCKS: [&str; 4] = [
        "system-reminder",
        "pasted_content",
        "ide_selection",
        "ide_opened_file",
    ];
    let mut looked = 0;
    let mut out = String::new();
    let mut rest = prompt;
    loop {
        let next = rest.match_indices('<').find_map(|(at, _)| {
            looked += 1;
            let opens = |tag: &&&str| {
                rest[at + 1..]
                    .strip_prefix(**tag)
                    .is_some_and(|r| r.starts_with(|c: char| c == '>' || c.is_whitespace()))
            };
            BLOCKS.iter().find(opens).map(|tag| (at, *tag))
        });
        let Some((at, tag)) = next else {
            out.push_str(rest);
            return (out, looked);
        };
        out.push_str(&rest[..at]);
        // A paragraph never runs across a block taken out.
        out.push_str("\n\n");
        let block = &rest[at + 1 + tag.len()..];
        let Some(end) = block.find('>') else {
            return (out, looked);
        };
        let (attributes, body) = (&block[..end], &block[end + 1..]);
        // A paste's end carries its start's id, so pasted text can't close
        // it; one with no id runs to the last end there is.
        let close = format!("</{tag}{attributes}>");
        let closed = if tag == "pasted_content" && attributes.trim().is_empty() {
            body.rfind(&close)
        } else if tag == "pasted_content" {
            body.find(&close)
        } else {
            body.find(&format!("</{tag}>"))
        };
        let Some(closed) = closed else {
            return (out, looked);
        };
        rest = body[closed..].split_once('>').map_or("", |(_, r)| r);
    }
}

/// `text`'s digest, each run of whitespace as one space.
fn digest(text: &str) -> String {
    let folded = text.split_whitespace().collect::<Vec<_>>().join(" ");
    format!("sha256:{}", hex(folded.as_bytes()))
}

fn hex(bytes: &[u8]) -> String {
    charter::digest_hex(&Sha256::digest(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn holds(prompt: &str, words: &str) -> bool {
        let (whole, paragraphs) = digests(prompt);
        whole == Some(digest(words)) || paragraphs.contains(&digest(words))
    }

    #[test]
    fn a_whole_prompt_or_paragraph_counts_and_a_part_or_a_stitch_doesnt() {
        let prompt = "make the  bar\nblue\r\n\r\nand the text bigger\n";
        assert!(holds(prompt, "make the bar blue"));
        assert!(holds(prompt, "and the text bigger"));
        assert!(holds(prompt, "make the bar blue\n\nand the text bigger"));
        assert!(!holds(prompt, "make the bar"));
        assert!(!holds(prompt, "and the text bigger make the bar blue"));
        assert_eq!(digests(" \n\n ").0, None);
    }

    #[test]
    fn what_the_harness_added_or_the_user_pasted_isnt_typed() {
        let prompt = "<system-reminder>\nadd a\n\nadd b\n</system-reminder>\nblue\n\n\
                      <pasted_content id=\"1\">\nadd c\n</pasted_content>\n\nadd d\n\
                      </pasted_content id=\"1\">\nred";
        for typed in ["blue", "red"] {
            assert!(holds(prompt, typed), "{typed}");
        }
        for not in ["add a", "add b", "add c", "add d"] {
            assert!(!holds(prompt, not), "{not}");
        }
        assert!(!holds("blue <system-reminder> x\n\nadd e", "add e"));
        assert!(!holds(
            "<pasted_content>\nx\n</pasted_content>\n\nadd f\n</pasted_content>",
            "add f"
        ));
    }

    /// Work, not time: a search of the rest for each kind of block, at each
    /// block, looks at far more.
    #[test]
    fn a_prompt_of_many_blocks_is_read_in_one_pass() {
        for blocks in [10, 1000] {
            let mut prompt = "<system-reminder>x</system-reminder>\n".repeat(blocks);
            prompt.push_str("make it blue");
            let (typed, looked) = typed_part_counted(&prompt);
            assert_eq!((typed.trim(), looked), ("make it blue", blocks));
        }
    }

    #[test]
    fn only_a_row_a_human_sent_after_the_start_counts() {
        let want = digest("make it blue");
        let row = |origin: Value, extra: Value| {
            let mut row = json!({"type": "user", "timestamp": "2026-12-24T10:00:00.000Z",
                "origin": origin, "message": {"content": "make it blue"}});
            for (k, v) in extra.as_object().into_iter().flatten() {
                row[k] = v.clone();
            }
            row
        };
        let human = json!({"kind": "human"});
        let at = usage::rfc3339("2026-12-24T10:00:00.000Z").unwrap_or_default();
        assert!(row_says_human(
            &row(human.clone(), json!({})),
            at - 1,
            &want
        ));
        assert!(!row_says_human(&row(human.clone(), json!({})), at, &want));
        for other in [
            Value::Null,
            json!({"kind": "peer"}),
            json!({"kind": "task-notification"}),
        ] {
            assert!(!row_says_human(&row(other, json!({})), at - 1, &want));
        }
        let injected = json!({"hostSaysNotTyped": true});
        assert!(!row_says_human(
            &row(human.clone(), injected),
            at - 1,
            &want
        ));
        let queued = json!({"type": "attachment", "timestamp": "2026-12-24T10:00:00Z",
            "attachment": {"type": "queued_command", "origin": human,
                           "prompt": [{"type": "text", "text": "make it blue"}]}});
        assert!(row_says_human(&queued, at - 1, &want));
    }

    #[test]
    fn a_decline_needs_one_of_the_three_reasons_and_a_why() {
        let words = |s: &'static str| s.split(' ').collect::<Vec<_>>();
        assert!(matches!(
            parse(&words("scope decline 0001 E5 --reason size --why big")),
            Some(Ok(Args::Decline { .. }))
        ));
        for bad in [
            "scope decline 0001 E5",
            "scope decline 0001 E5 --why big",
            "scope decline 0001 E5 --reason size",
            "scope decline 0001 E5 --reason asked --why big",
            "scope decline 0001 5 --reason size --why big",
            "scope accept 0001",
            "scope amend 0001",
            "scope",
        ] {
            assert!(matches!(parse(&words(bad)), Some(Err(_))), "{bad}");
        }
        assert!(parse(&words("status")).is_none());
        assert!(gated(&words("scope amend 0001")) && !gated(&words("scope 0001")));
    }
}
