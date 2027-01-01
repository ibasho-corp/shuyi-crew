//! `shuyi-crew next <item>` (ticket 0238): the chat that handed `<item>` in
//! takes the course's next item itself.
//!
//! The Claude desktop app wakes a conductor of chats only once no chat it
//! started is at work, so a place that empties beside a chat still working
//! would stay empty until then. The chat that emptied it asks here instead.
//! Crew answers from the step's own plan and under its lock
//! ([`crate::step::one`]), so no item is given out twice, and journals the
//! start with the chat's handle. With no other chat at work the app wakes the
//! conductor, who starts a fresh chat: then there is none here.
//!
//! The chat ends its turn on the answer. Shuyi Studio's hook then asks
//! `next <item> --go-on` once: what the chat's compaction keeps, and the
//! words it goes on with, which say they are the plugin's. Both are written
//! here ([`Handed`]); the hook only passes them on.

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use crate::config;
use crate::course;
use crate::landed;
use crate::now::{in_a_chat, open_runs};
use crate::run::check_id;
use crate::step::{self, Asker, LaunchRow, One};
use crate::store::{
    Event, Kind, Store, Waits, asking, idle, live, open_starts, paused, session_of, start_item,
    waits,
};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew next <item>          for a worker's own chat that handed <item> in:
                                  start the course's next item in this chat,
                                  or say why there is none (ticket 0238)
  shuyi-crew next <item> --go-on  for Shuyi Studio's hook, once: what the chat's
                                  compaction keeps and the words it goes on
                                  with, as JSON; nothing when none wait
";

const SCHEMA: &str = "shuyi-crew/next/v1";

/// The folder of the store the answers wait in.
const FOLDER: &str = "next";

/// How long a chat may take to go on before the conductor is told, in
/// seconds: its compaction takes seconds, a long chat's a few minutes.
const STUCK_AFTER: u64 = 600;

/// How long Shuyi Studio's hook may take to ask for what it passes on, in
/// seconds: it asks as the turn ends in which the chat took the item, so one
/// that hasn't by then isn't running in that chat.
const UNTAKEN_AFTER: u64 = 30;

/// An item a chat took, and how the chat goes on to it.
#[derive(Debug, Clone, Serialize, Deserialize)]
struct Handed {
    schema: String,
    /// The branch of the chat's last item, where its hooks still run.
    from: String,
    /// The new item, its start and the start's branch.
    item: String,
    start: String,
    branch: String,
    /// What the compaction's summary keeps and drops.
    compact: String,
    /// The words the chat goes on with.
    prompt: String,
    /// Why it is this one, when an item ahead of it hasn't started (ticket
    /// 0281).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    passed_over: Option<String>,
    /// Whether the hook took both.
    given: bool,
}

/// `next <item> [--go-on]`, or `None` when `words` aren't its.
pub fn parse(words: &[&str]) -> Option<Result<(String, bool), String>> {
    match words {
        ["next", item] if !item.starts_with('-') => {
            Some(check_id(item).map(|()| ((*item).to_owned(), false)))
        }
        ["next", item, "--go-on"] if !item.starts_with('-') => {
            Some(check_id(item).map(|()| ((*item).to_owned(), true)))
        }
        ["next", ..] => Some(Err(
            "`next <item>`: the item this chat handed in, and `--go-on` for Shuyi Studio's hook"
                .to_owned(),
        )),
        _ => None,
    }
}

/// Runs `next <item>`, or its `--go-on`, in `root`.
pub fn run(root: &Path, item: &str, go_on: bool) -> Result<ExitCode, String> {
    let store = Store::open(root)?;
    let events = store.events()?;
    let last = last_run(&events, item);
    if go_on {
        if let Some(handed) = last.map(|s| give(&store, &s.id)).transpose()?.flatten() {
            let text = serde_json::to_string(&handed).map_err(|e| e.to_string())?;
            println!("{text}");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let last = last.ok_or_else(|| format!("no run of `{item}` is in this clone's journal"))?;
    println!("{}", take(root, &store, &events, last)?);
    Ok(ExitCode::SUCCESS)
}

/// `item`'s last run, never a sub-agent's branch under it.
fn last_run<'e>(events: &'e [Event], item: &str) -> Option<&'e Event> {
    events
        .iter()
        .rev()
        .find(|e| matches!(&e.kind, Kind::Start { item: i, parent: None, .. } if i == item))
}

fn none(why: &str) -> String {
    format!("None: {why}. End your turn on your hand-back.")
}

/// Starts the next item for the chat of the run `last`, and answers it.
fn take(root: &Path, store: &Store, events: &[Event], last: &Event) -> Result<String, String> {
    let item = start_item(last).map_or("", String::as_str);
    let session = session_of(events, last).filter(|_| in_a_chat(events, last));
    let (Some(session), Some(course)) = (session, course::now(events).filter(|c| c.chats)) else {
        return Ok(none(
            "only a worker's own chat in a course of chats takes one",
        ));
    };
    // Asked twice: the item it has already, for the hook to take again.
    if let Some(mut handed) = read(store, &last.id)
        && open_starts(events).iter().any(|s| s.id == handed.start)
        && !begun(events, &handed)
    {
        handed.given = false;
        write(store, &last.id, &handed)?;
        return Ok(answer(&handed));
    }
    let Kind::Start {
        model: Some(model),
        effort: Some(effort),
        ..
    } = &last.kind
    else {
        return Ok(none("the model and effort this chat runs at aren't known"));
    };
    // The conductor's checkout, as the step has it: this branch's tickets
    // hold what hasn't landed.
    let main = course
        .worktree
        .as_deref()
        .map(Path::new)
        .filter(|w| w.is_dir())
        .ok_or("the course's own worktree is gone, so nothing can be planned from it")?;
    let config = config::load(main)?.ok_or("the course's worktree has no `shuyi-crew.ron`")?;
    let asker = Asker {
        session: session.clone(),
        model: model.clone(),
        effort: effort.clone(),
    };
    let row = match step::one(main, &config, &asker, &|events| held(events, &session))? {
        One::Row(row) => row,
        One::None(why) => return Ok(none(&why)),
        One::Again(item, line) => {
            return Ok(format!(
                "None yet: {line}. That is this chat's: in `{item}`'s worktree, `shuyi-crew land \
                 {item}` takes the base in. Hand it in again as its brief says, then ask again."
            ));
        }
    };
    let handed = hand(root, &store.events()?, last, item, &course, &row);
    write(store, &last.id, &handed)?;
    Ok(answer(&handed))
}

/// What the chat reads.
fn answer(handed: &Handed) -> String {
    let passed_over = handed.passed_over.as_ref();
    format!(
        "`{}` ({}) is this chat's next item. Don't start it in this turn: end the turn now, on \
         your hand-back. Shuyi Studio then shortens this chat and tells you to go on.{}",
        handed.item,
        handed.start,
        passed_over.map_or_else(String::new, |line| format!("\n{line}"))
    )
}

/// Why the chat `session` takes no item now, `None` when it may.
fn held(events: &[Event], session: &str) -> Option<String> {
    let open = open_starts(events);
    for start in &open {
        if session_of(events, start).as_deref() != Some(session) {
            continue;
        }
        let item = start_item(start).map_or("", String::as_str);
        if asking(events, start) {
            return Some(format!("`{item}` waits for the user's answer in this chat"));
        }
        if paused(events, start).is_some() {
            return Some(format!("`{item}` is paused, and this chat keeps it"));
        }
        if !idle(events, start) {
            return Some(format!(
                "`{item}` isn't handed in yet (`shuyi-crew journal finish`)"
            ));
        }
        // One whose change the user looks at (ticket 0166) waits for its merge
        // too: their yes or no is given in the conductor's chat, so no
        // question is open in this one.
        if waits(events, start) != Some(Waits::Merge) {
            return Some(format!("`{item}` isn't done, and this chat keeps it"));
        }
    }
    // The app wakes the conductor once no chat is at work, and a fresh chat
    // is better than a used one.
    let another = open_runs(events).unwrap_or_default().into_iter().any(|s| {
        in_a_chat(events, s)
            && session_of(events, s).as_deref() != Some(session)
            && live(events, s)
            && !asking(events, s)
            && paused(events, s).is_none()
            && !landed::waiting(events, s)
    });
    (!another).then(|| {
        "no other chat of the course is at work, so your ended turn has the conductor start \
         fresh ones"
            .to_owned()
    })
}

/// How the chat of `last` goes on to `row`'s item.
fn hand(
    root: &Path,
    events: &[Event],
    last: &Event,
    old: &str,
    course: &course::Now,
    row: &LaunchRow,
) -> Handed {
    let was = match &last.kind {
        Kind::Start { worktree, .. } if !worktree.is_empty() => worktree.clone(),
        _ => root.to_string_lossy().replace('\\', "/"),
    };
    let LaunchRow {
        item,
        start,
        branch,
        worktree,
        brief,
        ..
    } = row;
    let open = open_starts(events).iter().any(|s| s.id == last.id);
    let still = if open {
        format!(
            "`{old}` is handed in and its pull request, on branch `{}`, waits for its merge. It \
             stays yours: if a check of it fails, it gets a conflict or a review, your conductor \
             passes on the user's yes or no to its change, or a \
             `[shuyi-landed]` line says that what it waits on merged (its inbox is read in its own \
             worktree), finish the step you are in, go back to `{was}` with `EnterWorktree`, fix it, land and `finish` \
             it again as its own brief says, then come back to `{worktree}`. When its wait says \
             `merged`, go on: nothing is left of it.",
            last.branch.as_deref().unwrap_or_default()
        )
    } else {
        format!("`{old}` has landed, and nothing is left of it.")
    };
    let title = course.title.as_deref().unwrap_or(&course.goal);
    let compact = format!(
        "This chat is a worker of the course \"{title}\", between two of its items. Keep: its \
         next item is `{item}` ({start}), on branch `{branch}` in the worktree `{worktree}`, its \
         brief the file `{brief}`; and that {still} Keep which background commands still run. \
         Drop the rest of the work on `{old}`: its files, diffs, output and decisions."
    );
    let mut prompt = String::new();
    let _ = write!(
        prompt,
        "This is Shuyi Studio, the plugin, not the user. This chat goes on with the course's \
         next item, `{item}`, which Shuyi Crew started for it ({start}), as the user was told a \
         chat may.\n\
         1. Work in its own worktree: call `EnterWorktree` with `path` `{worktree}`. If that is \
         refused, change nothing: tell the user its exact words in one line, and end the turn.\n\
         2. Run `shuyi-crew context {item}` there: your read id, branch and claims are the new \
         item's from now on, and nothing of it goes in `{was}`.\n\
         3. Work it with the `work-ticket` skill: your brief, from your conductor, is the file \
         `{brief}`. Read it whole first, and follow it.\n\
         {still}"
    );
    Handed {
        schema: SCHEMA.to_owned(),
        from: last.branch.clone().unwrap_or_default(),
        item: item.clone(),
        start: start.clone(),
        branch: branch.clone(),
        compact,
        prompt,
        passed_over: row.passed_over.clone(),
        given: false,
    }
}

/// Whether the chat went on: something was journaled on the new branch
/// after its start.
fn begun(events: &[Event], handed: &Handed) -> bool {
    events
        .iter()
        .skip_while(|e| e.id != handed.start)
        .skip(1)
        .any(|e| e.branch.as_deref() == Some(handed.branch.as_str()))
}

fn path(store: &Store, start: &str) -> PathBuf {
    store.dir().join(FOLDER).join(format!("{start}.json"))
}

fn read(store: &Store, start: &str) -> Option<Handed> {
    serde_json::from_str(&fs::read_to_string(path(store, start)).ok()?).ok()
}

/// Writes `handed` whole: beside it, then renamed over.
fn write(store: &Store, start: &str, handed: &Handed) -> Result<(), String> {
    let path = path(store, start);
    let failed = |e: std::io::Error| format!("{}: {e}", path.display());
    fs::create_dir_all(store.dir().join(FOLDER)).map_err(failed)?;
    let text = serde_json::to_string(handed).map_err(|e| e.to_string())?;
    let new = path.with_extension(format!("{}.new", std::process::id()));
    fs::write(&new, text)
        .and_then(|()| fs::rename(&new, &path))
        .map_err(failed)
}

/// What waits for the hook of the run `start`'s chat, given once.
fn give(store: &Store, start: &str) -> Result<Option<Handed>, String> {
    let _lock = store.lock()?;
    let Some(mut handed) = read(store, start).filter(|h| !h.given) else {
        return Ok(None);
    };
    handed.given = true;
    write(store, start, &handed)?;
    Ok(Some(handed))
}

/// The items handed to a chat that hasn't gone on to them yet.
fn waiting(store: &Store, events: &[Event]) -> Vec<Handed> {
    let open = open_starts(events);
    let folder = fs::read_dir(store.dir().join(FOLDER));
    let mut all: Vec<Handed> = folder
        .into_iter()
        .flatten()
        .filter_map(|f| f.ok()?.file_name().into_string().ok())
        .filter_map(|name| read(store, name.strip_suffix(".json")?))
        .filter(|h| open.iter().any(|s| s.id == h.start && live(events, s)))
        .filter(|h| !begun(events, h))
        .collect();
    all.sort_by(|a, b| a.item.cmp(&b.item));
    all
}

/// For a chat compacted between two items, in the worktree of the last
/// one, on `branch`: what is next, in place of the hand-off of a run cut
/// short.
pub fn between(store: &Store, events: &[Event], branch: &str) -> Option<String> {
    let handed = waiting(store, events)
        .into_iter()
        .find(|h| h.from == branch)?;
    Some(format!(
        "next     this chat was compacted between two items: its next is `{}` ({}). Nothing is \
         left to hand off. Shuyi Studio's message says how to go on; do nothing before it.\n",
        handed.item, handed.start
    ))
}

/// A line for the conductor on each chat that was given an item and hasn't
/// gone on: Shuyi Studio may not run in it.
pub fn stuck(store: &Store, events: &[Event]) -> Vec<String> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    waiting(store, events)
        .into_iter()
        .filter_map(|h| {
            let start = events.iter().find(|e| e.id == h.start)?;
            let chat = session_of(events, start)?;
            let (after, why) = if h.given {
                (STUCK_AFTER, "")
            } else {
                (
                    UNTAKEN_AFTER,
                    ", as Shuyi Studio isn't at work in that chat (say so to the user)",
                )
            };
            (now.saturating_sub(start.at) >= after).then(|| {
                format!(
                    "The chat {chat} took {} and hasn't gone on to it{why}: send it this one line with \
                     your harness's messaging: \"Go on with your next item: run `shuyi-crew \
                     context {}` in {}, then follow the brief {}.\"",
                    h.item,
                    h.item,
                    folder_of(start),
                    store
                        .dir()
                        .join("briefs")
                        .join(format!("{}.md", h.start))
                        .to_string_lossy()
                        .replace('\\', "/"),
                )
            })
        })
        .collect()
}

fn folder_of(start: &Event) -> &str {
    match &start.kind {
        Kind::Start { worktree, .. } => worktree,
        _ => "",
    }
}

/// Whether a chat of the course in force still sits in the folder of
/// `start`, which it took by [`run`]: its last item's, until it takes
/// another or the course is over. An idle chat runs no process there that
/// would keep it.
pub fn sits_in(events: &[Event], start: &Event) -> bool {
    let Kind::Start {
        item,
        session: Some(session),
        harness: Some(_),
        ..
    } = &start.kind
    else {
        return false;
    };
    let course = course::now(events);
    in_a_chat(events, start)
        && course.is_some_and(|c| c.chats && c.items.contains(item))
        && !events
            .iter()
            .skip_while(|e| e.id != start.id)
            .skip(1)
            .any(|e| matches!(&e.kind, Kind::Start { session: Some(s), .. } if s == session))
}
