//! A landing reaches the runs that wait on it (ticket 3752). Every call
//! that reads the journal's runs first looks, with [`sweep`], whether an
//! item came in on `main` since the last look, however it came: `land`, a
//! merge on the host, another clone. It journals one `landed` event an
//! item, with every run it reaches, decided then: the runs that said they
//! wait, those that wait without saying so, and those that work on what
//! the item changed. A waiter whose session doesn't read its inbox by
//! itself is woken by whoever `shuyi-crew woke` tells ([`pending`]).
//!
//! An item is in when the project's `commands.done` names it and didn't at
//! the last look, or when a run of it was journaled `landed` (which the
//! host's answer does before any fetch, [`crate::merged`]). The last look is
//! kept in the store ([`LOOK`]). With nothing new a look reads two small
//! files. It fails open: what one look misses, the next one finds.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};
use shuyi_crew::answers::{self, GraphV1};

use crate::address::{self, number};
use crate::config::Config;
use crate::course::target_main;
use crate::run::ProjectCommand;
use crate::store::{
    BUILDS_ON, Event, Kind, Reached, Store, Writer, is_landing, open_starts, session_of, start_item,
};
use crate::{git, merged, others, refs, work};

/// The store's file of the last look.
const LOOK: &str = "landed.json";
/// A wait on the fix of a failure.
pub const FIXES: &str = "fixes";
/// No wait: the run works on what the item changed.
pub const SHARES: &str = "shares";
/// How long a push begun and not settled counts, in seconds.
const SENDING: u64 = 60;

/// What the last look saw.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
struct Look {
    /// `main`'s tip.
    tip: Option<String>,
    /// The items done on it, where the project says.
    done: Option<BTreeSet<String>>,
    /// The journal's last event.
    after: u64,
    /// What each open item waited for, by the project's `graph`: once an
    /// item is done the graph no longer names it.
    #[serde(default)]
    waits_for: BTreeMap<String, BTreeSet<String>>,
}

/// How an item came in, as far as it can be told.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Came {
    pub pr: Option<String>,
    pub commit: Option<String>,
    pub base: Option<String>,
    pub title: Option<String>,
}

/// A commit of `main`'s own line.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Commit {
    id: String,
    parent: Option<String>,
    subject: String,
}

/// Journals each item that landed since the last look. A failure is one
/// warning, and never the caller's.
pub fn sweep(root: &Path, config: &Config) {
    if let Err(e) = look(root, config) {
        eprintln!("shuyi-crew: warning: what landed since the last look wasn't read: {e}");
    }
}

/// `item` landed as `commit` on a `main` that was at `base`: `land` merged
/// it itself, as `writer`.
pub fn merged_here(
    root: &Path,
    config: &Config,
    writer: &Writer,
    item: &str,
    commit: &str,
    base: &str,
) {
    let came = Came {
        commit: Some(commit.to_owned()),
        base: Some(base.to_owned()),
        ..Came::default()
    };
    let write = || -> Result<(), String> {
        let store = Store::open(root)?;
        let events = store.events()?;
        let graph = graph(root, config);
        let mut waits_for = last_look(&store).unwrap_or_default().waits_for;
        waits_of(graph.as_ref(), &mut waits_for);
        let landed = vec![(item.to_owned(), came)];
        let writer = Some(writer);
        journal(
            root,
            &store,
            &events,
            landed,
            graph.as_ref(),
            &waits_for,
            writer,
        )
    };
    if let Err(e) = write() {
        eprintln!("shuyi-crew: warning: the runs that wait on {item} aren't told it landed: {e}");
    }
}

fn last_look(store: &Store) -> Option<Look> {
    let text = fs::read_to_string(store.dir().join(LOOK)).ok()?;
    serde_json::from_str(&text).ok()
}

/// The project's open items, when it names a `graph` command that answers.
fn graph(root: &Path, config: &Config) -> Option<GraphV1> {
    let line = config.commands.graph.as_ref()?;
    let answer = ProjectCommand::new("commands.graph", line, &[])
        .json(root)
        .ok()?;
    answers::read(&answer).ok()
}

/// Adds what `graph`'s items wait for to `waits_for`.
fn waits_of(graph: Option<&GraphV1>, waits_for: &mut BTreeMap<String, BTreeSet<String>>) {
    for item in graph.iter().flat_map(|g| &g.items) {
        waits_for
            .entry(item.id.clone())
            .or_default()
            .extend(item.waits_for.iter().cloned());
    }
}

fn look(root: &Path, config: &Config) -> Result<(), String> {
    let store = Store::open(root)?;
    let file = store.dir().join(LOOK);
    let before = last_look(&store);
    let events = store.events()?;
    let tip = tip_of(root, &store, &target_main(config));
    let last = events.last().map_or(0, |e| number(&e.id));
    let old = before.clone().unwrap_or_default();
    let finished: Vec<&Event> = events
        .iter()
        .filter(|e| before.is_some() && number(&e.id) > old.after && is_landing(e))
        .collect();
    if before.is_some() && tip == old.tip && finished.is_empty() {
        return Ok(());
    }
    let mut now = Look {
        tip: tip.clone(),
        done: old.done.clone(),
        after: last,
        waits_for: BTreeMap::new(),
    };
    let mut new: BTreeSet<String> = BTreeSet::new();
    if let (true, Some(line)) = (tip != old.tip, &config.commands.done) {
        match others::done_items(root, line) {
            Ok(done) => {
                match &old.done {
                    Some(old) => new.extend(done.difference(old).cloned()),
                    // The first look: only what a run already waits on.
                    None => new.extend(waited(&events).intersection(&done).cloned()),
                }
                now.done = Some(done);
            }
            // The next move of `main` is compared with the older list.
            Err(e) => eprintln!("shuyi-crew: warning: the items done on main weren't read: {e}"),
        }
    }
    let mut came: BTreeMap<String, Came> = BTreeMap::new();
    for finish in finished {
        let Kind::Finish { item, why, .. } = &finish.kind else {
            continue;
        };
        new.insert(item.clone());
        came.insert(
            item.clone(),
            from_why(root, why.as_deref().unwrap_or_default()),
        );
    }
    let mut waits_for = old.waits_for.clone();
    if before.is_none() || !new.is_empty() {
        let graph = graph(root, config);
        waits_of(graph.as_ref(), &mut now.waits_for);
        waits_of(graph.as_ref(), &mut waits_for);
        let line = match (&old.tip, &tip) {
            (Some(a), Some(b)) if a != b => own_line(root, a, b),
            _ => Vec::new(),
        };
        let landed = new
            .iter()
            .map(|item| {
                let seen = located(item, &new, &line);
                let told = came.remove(item).unwrap_or_default();
                let came = Came {
                    pr: seen.pr.or(told.pr),
                    base: if seen.commit.is_some() {
                        seen.base
                    } else {
                        told.base
                    },
                    commit: seen.commit.or(told.commit),
                    title: seen.title,
                };
                (item.clone(), came)
            })
            .collect();
        journal(
            root,
            &store,
            &events,
            landed,
            graph.as_ref(),
            &waits_for,
            None,
        )?;
    } else {
        now.waits_for = waits_for;
    }
    keep(&file, &now)
}

fn keep(file: &Path, look: &Look) -> Result<(), String> {
    let text = serde_json::to_string(look).map_err(|e| e.to_string())?;
    let new = file.with_extension(format!("{}.new", std::process::id()));
    fs::write(&new, text)
        .and_then(|()| fs::rename(&new, file))
        .map_err(|e| {
            let _ = fs::remove_file(&new);
            format!("{}: {e}", file.display())
        })
}

/// The commit `main` (`main`, `origin/main`) is at. Read from its ref's own
/// file where git keeps one, as every call looks: git is asked only when it
/// is packed, or kept another way.
fn tip_of(root: &Path, store: &Store, main: &str) -> Option<String> {
    let name = match main.strip_prefix(&format!("{}/", refs::REMOTE)) {
        Some(_) => format!("refs/remotes/{main}"),
        None => format!("refs/heads/{main}"),
    };
    let file = store.dir().parent().map(|common| common.join(&name));
    let loose = file.and_then(|f| fs::read_to_string(f).ok());
    match loose.as_deref().map(str::trim) {
        Some(id) if git::is_commit_id(id) => Some(id.to_owned()),
        _ => commit_of(root, &name),
    }
}

fn commit_of(root: &Path, rev: &str) -> Option<String> {
    let rev = format!("{rev}^{{commit}}");
    git::text(root, &["rev-parse", "--verify", "--quiet", &rev])
        .ok()
        .filter(|s| !s.is_empty())
}

/// The commits of `main`'s own line from `old` to `tip`, the newest first.
fn own_line(root: &Path, old: &str, tip: &str) -> Vec<Commit> {
    let range = format!("{old}..{tip}");
    git::text(
        root,
        &["log", "--first-parent", "--format=%H%x09%P%x09%s", &range],
    )
    .unwrap_or_default()
    .lines()
    .filter_map(|l| {
        let mut parts = l.splitn(3, '\t');
        Some(Commit {
            id: parts.next()?.to_owned(),
            parent: parts.next()?.split_whitespace().next().map(str::to_owned),
            subject: parts.next().unwrap_or_default().to_owned(),
        })
    })
    .collect()
}

/// The first word of `text` that is one of `items`: a title `[0031] …`, a
/// branch `t0031-…`.
fn named<'i>(text: &str, items: &'i BTreeSet<String>) -> Option<&'i String> {
    text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
        .find_map(|w| {
            items
                .get(w)
                .or_else(|| items.get(w.strip_prefix('t').unwrap_or(w)))
        })
}

/// The pull request a merge's subject names: `… (#7)` or `Merge pull
/// request #7 from …`.
fn pr_in(subject: &str) -> Option<String> {
    let digits = |s: &str| -> Option<String> {
        let n: String = s.chars().take_while(char::is_ascii_digit).collect();
        (!n.is_empty()).then(|| format!("#{n}"))
    };
    match subject.strip_prefix("Merge pull request #") {
        Some(rest) => digits(rest),
        None if subject.ends_with(')') => {
            subject.rsplit_once("(#").and_then(|(_, rest)| digits(rest))
        }
        None => None,
    }
}

/// How `item`, one of the `new` ones, came in by `line`: by the newest
/// commit whose subject names it first, or by the only commit when it is
/// the only new item. Nothing is guessed past that.
fn located(item: &str, new: &BTreeSet<String>, line: &[Commit]) -> Came {
    let by_name = line
        .iter()
        .find(|c| named(&c.subject, new).is_some_and(|i| i == item));
    let only = match line {
        [one] if new.len() == 1 => Some(one),
        _ => None,
    };
    by_name.or(only).map_or_else(Came::default, |c| Came {
        pr: pr_in(&c.subject),
        commit: Some(c.id.clone()),
        base: c.parent.clone(),
        title: Some(c.subject.clone()),
    })
}

/// How an item came in, by its `finish`'s `why` ([`merged::merge_of`]).
fn from_why(root: &Path, why: &str) -> Came {
    let merge = merged::merge_of(why);
    let number = |s: &str| -> Option<String> {
        let n = s.split_whitespace().next()?.rsplit(['/', '#']).next()?;
        let n = n.trim_end_matches(|c: char| !c.is_ascii_digit());
        n.parse::<u64>().ok().map(|n| format!("#{n}"))
    };
    let commit = merge
        .rsplit_once(" merged as ")
        .map(|(_, c)| c.trim())
        .filter(|c| c.len() >= 7 && c.chars().all(|c| c.is_ascii_hexdigit()))
        .map(|c| commit_of(root, c).unwrap_or_else(|| c.to_owned()));
    Came {
        pr: merge.strip_prefix("pull request ").and_then(number),
        base: commit
            .as_ref()
            .and_then(|c| commit_of(root, &format!("{c}^1"))),
        commit,
        title: None,
    }
}

/// The items some run said it waits on.
fn waited(events: &[Event]) -> BTreeSet<String> {
    events
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Waits { on, .. } => Some(on.clone()),
            _ => None,
        })
        .collect()
}

/// Whether the run of `start` said it waits on an item that hasn't landed
/// since: its session is idle until then.
pub fn waiting(events: &[Event], start: &Event) -> bool {
    let mut own = events
        .iter()
        .enumerate()
        .skip_while(|(_, e)| e.id != start.id);
    own.any(|(at, e)| {
        matches!(&e.kind, Kind::Waits { run, on, .. }
        if start.branch.as_ref() == Some(run)
            && !events[at..].iter().any(|l| {
                matches!(&l.kind, Kind::Landed { item, .. } if item == on)
            }))
    })
}

/// Whether `item`'s landing is journaled: a run of it started since would
/// be another.
fn told(events: &[Event], item: &str) -> bool {
    let landed = events
        .iter()
        .rposition(|e| matches!(&e.kind, Kind::Landed { item: i, .. } if i == item));
    landed.is_some_and(|at| {
        !events[at..]
            .iter()
            .any(|e| start_item(e).is_some_and(|i| i == item))
    })
}

/// Whether `item` is on `main` already, as far as the clone has seen: a
/// wait on it would never end.
pub fn is_in(store: &Store, events: &[Event], item: &str) -> bool {
    let done = last_look(store).and_then(|l| l.done);
    told(events, item) || done.is_some_and(|d| d.contains(item))
}

/// Writes the `landed` event of each of `landed` not told of yet. What
/// takes long is read first; under the lock an item another call wrote
/// meanwhile is left out.
fn journal(
    root: &Path,
    store: &Store,
    events: &[Event],
    landed: Vec<(String, Came)>,
    graph: Option<&GraphV1>,
    waits_for: &BTreeMap<String, BTreeSet<String>>,
    writer: Option<&Writer>,
) -> Result<(), String> {
    let landed: Vec<(String, Came)> = landed
        .into_iter()
        .filter(|(item, _)| !told(events, item))
        .collect();
    if landed.is_empty() {
        return Ok(());
    }
    let of_graph = |item: &str| graph?.items.iter().find(|i| i.id == item);
    // Only a pull request's number can match a `Waits on: #N` line.
    let bodies = if landed.iter().any(|(_, c)| c.pr.is_some()) {
        others::open_bodies(root).unwrap_or_else(|e| {
            eprintln!("shuyi-crew: warning: the waits open pull requests name weren't read: {e}");
            Vec::new()
        })
    } else {
        Vec::new()
    };
    let changed: Vec<BTreeSet<String>> = landed
        .iter()
        .map(|(item, came)| match (&came.base, &came.commit) {
            // Only another run at work can share something with it.
            (Some(base), Some(commit)) if others_run(events, item) => {
                git::text(root, &["diff", "--name-only", base, commit])
                    .unwrap_or_default()
                    .lines()
                    .map(|p| format!("path:{p}"))
                    .collect()
            }
            _ => BTreeSet::new(),
        })
        .collect();
    let writer = writer.map_or_else(|| Writer::here(root), Writer::clone);
    let lock = store.lock()?;
    for ((item, came), changed) in landed.into_iter().zip(changed) {
        let events = lock.events()?;
        if told(&events, &item) {
            continue;
        }
        let blocked: BTreeSet<String> = waits_for
            .iter()
            .filter(|(_, on)| on.contains(&item))
            .map(|(i, _)| i.clone())
            .collect();
        let by_body: Vec<(String, String)> = bodies
            .iter()
            .filter_map(|(branch, body)| {
                Some((branch.clone(), waits_on(body, came.pr.as_deref()?)?))
            })
            .collect();
        let to = reached(store, &events, &item, &blocked, &by_body, &changed);
        lock.append(
            Kind::Landed {
                title: of_graph(&item).and_then(|i| i.title.clone()).or(came.title),
                item,
                pr: came.pr,
                commit: came.commit,
                base: came.base,
                to,
            },
            &writer,
        )?;
    }
    Ok(())
}

/// Whether a run of another item than `item` is open.
fn others_run(events: &[Event], item: &str) -> bool {
    open_starts(events)
        .into_iter()
        .filter_map(start_item)
        .any(|i| i != item)
}

/// The reason of the wait on `pr` (`#7`) that the pull request body `body`
/// names on a `Waits on:` line: `fixes` when it says so, else `builds-on`.
fn waits_on(body: &str, pr: &str) -> Option<String> {
    body.lines()
        .filter_map(|l| {
            l.trim()
                .trim_start_matches(['-', '*', ' '])
                .strip_prefix("Waits on:")
        })
        .find_map(|rest| {
            let mut words = rest.split([' ', ',']).filter(|w| !w.is_empty()).peekable();
            while let Some(word) = words.next() {
                if word == pr {
                    let fixes = words.peek().is_some_and(|w| w.starts_with("(fixes"));
                    return Some(if fixes { FIXES } else { BUILDS_ON }.to_owned());
                }
            }
            None
        })
}

/// The live runs that `item`'s landing reaches, each once, with why: a
/// wait it said, else one it has without saying so, else what it shares
/// with the item. `blocked` are the items blocked by it, `by_body` the
/// branches whose pull request waits on its own, `changed` what it changed.
fn reached(
    store: &Store,
    events: &[Event],
    item: &str,
    blocked: &BTreeSet<String>,
    by_body: &[(String, String)],
    changed: &BTreeSet<String>,
) -> Vec<Reached> {
    let branches: BTreeSet<&str> = events
        .iter()
        .filter(|e| start_item(e).is_some_and(|i| i == item))
        .filter_map(|e| e.branch.as_deref())
        .collect();
    let mut resources = changed.clone();
    for e in events {
        if let Kind::Claim { resources: r } = &e.kind
            && e.branch.as_deref().is_some_and(|b| branches.contains(b))
        {
            resources.extend(r.iter().cloned());
        }
    }
    let threads = address::Threads::of(events);
    let mut out: Vec<Reached> = Vec::new();
    for start in open_starts(events) {
        let (Kind::Start { parent: None, .. }, Some(run), Some(own)) =
            (&start.kind, &start.branch, start_item(start))
        else {
            continue;
        };
        if own == item || out.iter().any(|r| r.run == *run) {
            continue;
        }
        let since = number(&start.id);
        let wait = said(events, run, since, item)
            .or_else(|| implied(events, &threads, run, since, item, &branches))
            .or_else(|| {
                blocked
                    .contains(own)
                    .then(|| (FIXES.to_owned(), format!("{own} is blocked by it")))
            })
            .or_else(|| {
                let (_, reason) = by_body.iter().find(|(b, _)| b == run)?;
                let why = "its pull request says it waits on it".to_owned();
                Some((reason.clone(), why))
            })
            .or_else(|| {
                let shared = work::shares(store, events, run, own, since, &resources);
                (!shared.is_empty()).then(|| {
                    let more = shared.len().saturating_sub(5);
                    let mut why = format!("shares {}", shared[..shared.len() - more].join(", "));
                    if more > 0 {
                        let _ = write!(why, " and {more} more");
                    }
                    (SHARES.to_owned(), why)
                })
            });
        if let Some((reason, why)) = wait {
            out.push(Reached {
                run: run.clone(),
                reason,
                why,
            });
        }
    }
    out
}

/// The wait on `item` that `run`, started at `since`, last said.
fn said(events: &[Event], run: &str, since: u64, item: &str) -> Option<(String, String)> {
    events
        .iter()
        .rev()
        .take_while(|e| number(&e.id) > since)
        .find_map(|e| match &e.kind {
            Kind::Waits {
                run: r,
                on,
                why,
                reason,
                ..
            } if r == run && on == item => {
                let reason = if reason == FIXES { FIXES } else { BUILDS_ON };
                Some((reason.to_owned(), format!("it waits for it: {why}")))
            }
            _ => None,
        })
}

/// A wait of `run`'s that the journal shows: a claim refused for what
/// `item` held, or an agreement that one of `item`'s `branches` builds the
/// shared piece.
fn implied(
    events: &[Event],
    threads: &address::Threads,
    run: &str,
    since: u64,
    item: &str,
    branches: &BTreeSet<&str>,
) -> Option<(String, String)> {
    let own = || events.iter().filter(|e| number(&e.id) > since);
    let refused = own().any(|e| {
        e.branch.as_deref() == Some(run)
            && matches!(&e.kind, Kind::Refused { holder_item, .. }
                if holder_item.as_deref() == Some(item))
    });
    if refused {
        let why = "its claim was refused for what it held".to_owned();
        return Some((FIXES.to_owned(), why));
    }
    // An agreement's owner now: a hand-over's, else the one agreed on.
    let owner_now = |thread: &str| {
        events.iter().rev().find_map(|e| match &e.kind {
            Kind::Choice {
                thread: Some(t),
                owner: Some(o),
                ..
            } if threads.root_of(t) == thread => Some(o),
            _ => None,
        })
    };
    let thread = own().find_map(|e| match &e.kind {
        Kind::Agree {
            thread,
            owner,
            run: r,
            ..
        } if r == run => {
            let thread = threads.root_of(thread);
            let owner = owner_now(thread).unwrap_or(owner);
            branches.contains(owner.as_str()).then_some(thread)
        }
        _ => None,
    })?;
    let why = format!("it builds the shared piece of {thread}");
    Some((BUILDS_ON.to_owned(), why))
}

/// What a run does once `item` landed, by its `reason`; `main` is where.
pub fn next_step(reason: &str, main: &str) -> String {
    let merge = format!("fetch, merge `{main}` into your branch and run the project's checks now");
    if reason == BUILDS_ON {
        format!("{merge}; once they pass, mark your pull request ready if it is a draft")
    } else {
        format!("{merge}, then go on")
    }
}

/// A waiter not told yet: its session hasn't read the `landed` event
/// `line`, and no push of it counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Wake {
    /// The `landed` event, `E<n>`.
    pub line: String,
    /// The item that landed.
    pub landed: String,
    /// The waiting run: its branch.
    pub run: String,
    /// Its item.
    pub item: String,
    /// Its session's handle; `null` when the journal has none, so nobody
    /// can wake it.
    pub address: Option<String>,
}

/// The waiters to wake at `now` (seconds since the epoch), the oldest
/// landing first. A run the landing only shares something with is none: it
/// hears when it next acts.
pub fn pending(events: &[Event], now: u64, read: impl Fn(&str, u64) -> bool) -> Vec<Wake> {
    let open = open_starts(events);
    let mut out = Vec::new();
    for e in events {
        let Kind::Landed { item, to, .. } = &e.kind else {
            continue;
        };
        for r in to.iter().filter(|r| r.reason != SHARES) {
            let start = open
                .iter()
                .rev()
                .find(|s| s.branch.as_ref() == Some(&r.run) && number(&s.id) < number(&e.id));
            let Some((start, own)) = start.and_then(|s| Some((s, start_item(s)?))) else {
                continue;
            };
            if read(&r.run, number(&e.id)) || pushed(events, &e.id, &r.run, now) {
                continue;
            }
            out.push(Wake {
                line: e.id.clone(),
                landed: item.clone(),
                run: r.run.clone(),
                item: own.clone(),
                address: session_of(events, start),
            });
        }
    }
    out
}

/// Whether the last push of `line` to `run` counts at `now`: it was sent,
/// or was begun less than [`SENDING`] seconds ago.
fn pushed(events: &[Event], line: &str, run: &str, now: u64) -> bool {
    events
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            Kind::Woke { line: l, to, state } if l == line && to == run => Some((e.at, state)),
            _ => None,
        })
        .is_some_and(|(at, state)| match state.as_str() {
            "sent" => true,
            "sending" => now < at + SENDING,
            _ => false,
        })
}

/// The item the pull request `pr` (`#7`) is of: the one its branch started
/// here, else the one of `known` its title or branch names.
pub fn item_of_pr(
    root: &Path,
    events: &[Event],
    known: &BTreeSet<String>,
    pr: &str,
) -> Result<String, String> {
    let (branch, title) = others::pr_named(root, pr.trim_start_matches('#'))?;
    let started = events
        .iter()
        .rev()
        .filter(|e| e.branch.as_ref() == Some(&branch))
        .find_map(start_item);
    started
        .or_else(|| named(&title, known))
        .or_else(|| named(&branch, known))
        .cloned()
        .ok_or_else(|| {
            format!(
                "pull request {pr} (`{branch}`, \"{title}\") names no open item: wait for its \
                 item by its id"
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(n: u64, branch: &str, kind: Kind) -> Event {
        Event {
            v: 1,
            id: format!("E{n}"),
            at: 100,
            branch: Some(branch.to_owned()),
            head: None,
            kind,
        }
    }

    fn start(n: u64, item: &str) -> Event {
        let kind = Kind::Start {
            item: item.to_owned(),
            worktree: "w".to_owned(),
            session: Some(format!("s-{item}")),
            parent: None,
            harness: None,
            effort: None,
            model: None,
            agents: None,
            scored_against: Vec::new(),
        };
        event(n, &format!("t{item}"), kind)
    }

    fn woke(n: u64, state: &str) -> Event {
        let kind = Kind::Woke {
            line: "E2".to_owned(),
            to: "tB".to_owned(),
            state: state.to_owned(),
        };
        event(n, "main", kind)
    }

    fn set(items: &[&str]) -> BTreeSet<String> {
        items.iter().map(|i| (*i).to_owned()).collect()
    }

    /// A push begun counts for 60 seconds, a failed one never, a sent one
    /// for good; a waiter that read the line needs none.
    #[test]
    fn a_wake_is_pending_until_it_is_sent_or_read() {
        let to = vec![Reached {
            run: "tB".to_owned(),
            reason: FIXES.to_owned(),
            why: String::new(),
        }];
        let landed = Kind::Landed {
            item: "A".to_owned(),
            pr: None,
            commit: None,
            base: None,
            title: None,
            to,
        };
        let base = vec![start(1, "B"), event(2, "main", landed)];
        let count = |more: &[Event], now: u64| {
            let events: Vec<Event> = base.iter().chain(more).cloned().collect();
            pending(&events, now, |_, _| false).len()
        };
        assert_eq!(count(&[], 100), 1);
        assert_eq!(count(&[woke(3, "sending")], 159), 0);
        assert_eq!(count(&[woke(3, "sending")], 160), 1);
        assert_eq!(count(&[woke(3, "sending"), woke(4, "failed")], 101), 1);
        assert_eq!(count(&[woke(3, "sending"), woke(4, "sent")], 9999), 0);
        let unread = pending(&base, 100, |run, line| run == "tB" && line == 2);
        assert_eq!(unread, []);
    }

    #[test]
    fn a_commit_is_an_items_only_when_its_subject_says_so_or_nothing_else_came() {
        let commit = |id: &str, subject: &str| Commit {
            id: id.to_owned(),
            parent: Some("p".to_owned()),
            subject: subject.to_owned(),
        };
        let line = [
            commit("c2", "[0240] After 0097 (#9)"),
            commit("c1", "Merge pull request #7 from o/t0097-x"),
        ];
        let new = set(&["0097", "0240"]);
        let one = located("0097", &new, &line);
        assert_eq!(one.commit.as_deref(), Some("c1"));
        assert_eq!(one.pr.as_deref(), Some("#7"));
        assert_eq!(located("0240", &new, &line).pr.as_deref(), Some("#9"));
        let other = [commit("c1", "Tidy"), commit("c0", "More")];
        assert_eq!(located("1", &set(&["1"]), &other), Came::default());
        assert!(located("1", &set(&["1"]), &other[..1]).commit.is_some());
    }

    #[test]
    fn a_body_names_its_waits_on_their_own_lines() {
        let body = "Uses #7.\n- Waits on: #17, #7 (fixes: clippy)\n";
        assert_eq!(waits_on(body, "#7").as_deref(), Some(FIXES));
        assert_eq!(waits_on(body, "#17").as_deref(), Some(BUILDS_ON));
        assert_eq!(waits_on(body, "#1"), None);
    }

    #[test]
    fn an_agreements_owner_and_a_refusals_holder_are_waited_on() {
        let say = event(
            2,
            "tA",
            Kind::Intent {
                run: "tA".to_owned(),
                resources: vec!["path:x".to_owned()],
                paths: Vec::new(),
                why: "w".to_owned(),
            },
        );
        let agree = event(
            3,
            "tB",
            Kind::Agree {
                thread: "E2".to_owned(),
                owner: "tA".to_owned(),
                shape: "s".to_owned(),
                run: "tB".to_owned(),
            },
        );
        let events = [start(1, "B"), say, agree];
        let threads = address::Threads::of(&events);
        let wait = |run: &str, branch: &str| {
            let branches: BTreeSet<&str> = [branch].into();
            implied(&events, &threads, run, 1, "A", &branches).map(|(reason, _)| reason)
        };
        assert_eq!(wait("tB", "tA").as_deref(), Some(BUILDS_ON));
        assert_eq!(wait("tB", "tC"), None);
        assert_eq!(wait("tC", "tA"), None);
    }

    #[test]
    fn a_finishs_why_gives_the_pull_request_and_the_commit() {
        let why = "pull request https://github.com/o/r/pull/7 merged as abcdef012345, seen at \
                   the branch's tip 0123; closed by `shuyi-crew`";
        let came = from_why(Path::new("."), why);
        assert_eq!(came.pr.as_deref(), Some("#7"));
        assert_eq!(came.commit.as_deref(), Some("abcdef012345"));
        assert_eq!(from_why(Path::new("."), "landed by hand"), Came::default());
    }
}
