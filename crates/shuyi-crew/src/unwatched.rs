//! The course's open pull requests that aren't watched live, and why
//! (ticket 0257): `step`, `status` and `status --pane` name them, and the
//! `Stop` hook ([`crate::stophook`]) holds the conductor's turn while one is
//! open and no watcher runs.
//!
//! Whether a watcher runs is read from this computer alone: the lock it
//! holds, and what it says of itself in its record ([`watcher`]). One of
//! another chat wakes that chat, or nobody once it is closed, so it counts
//! as none, and so does one that no longer looks and is in no call that may
//! still take its time.

use std::path::Path;
use std::time::{Duration, Instant};

use serde::Serialize;
use shuyi_crew_plan::{Target, UnwatchedPr};

use crate::config::Config;
use crate::course::{self, Now};
use crate::pull::Reader;
use crate::store::{
    Event, Kind, Store, Waits, Watched, WatcherRecord, landed_branches, open_starts, start_item,
    waits,
};
use crate::watch::question;
use crate::{hosted, plan, scope};

/// How old a watcher's last look may be, in seconds.
const LOOKED: u64 = 180;

/// How long the host has to say what is open.
const ASK: Duration = Duration::from_secs(5);

/// What a watcher that wakes another chat, or is another course's, is to this
/// conductor.
const OTHER_CHAT: &str = "the watcher that runs is another chat's";
const OTHER_COURSE: &str = "the watcher that runs is another course's";

/// The clone's watcher, as the conductor's chat has it.
#[derive(Debug, PartialEq, Eq)]
pub enum Watcher {
    /// It runs, and wakes the conductor.
    Runs(WatcherRecord),
    /// None does: why.
    None(&'static str),
}

/// The clone's watcher now, read from the store alone.
pub fn watcher(store: &Store, events: &[Event]) -> Watcher {
    if !store.watcher_runs() {
        return Watcher::None("no watcher runs");
    }
    let Some(record) = store.watcher_record() else {
        return Watcher::None("no watcher runs");
    };
    // One Shuyi Crew started beside this course of chats is its conductor's.
    if record.course.is_some() {
        let own = |c: &Now| record.course.as_ref() == Some(&c.id) && of_chats(c, events);
        if !course::now(events).as_ref().is_some_and(own) {
            return Watcher::None(OTHER_COURSE);
        }
        return judged(record, None, question::now());
    }
    judged(record, scope::conductor(store).as_deref(), question::now())
}

/// Whether a watcher, whosever it is, hears the pull request of `branch`
/// live now.
pub fn hears(store: &Store, branch: &str) -> bool {
    let live = |r: WatcherRecord| {
        is_at_work(&r, question::now())
            && r.prs
                .iter()
                .any(|w| w.branch == branch && w.heard == "live")
    };
    store.watcher_runs() && store.watcher_record().is_some_and(live)
}

/// Whether the watcher of `record` looked lately, or at `now` is in a call
/// whose own time isn't over (ticket 0291): one that hangs counts as stopped
/// once that is.
fn is_at_work(record: &WatcherRecord, now: u64) -> bool {
    now.saturating_sub(record.looked) < LOOKED
        || record.at.as_ref().is_some_and(|at| now < at.until)
}

/// What the watcher of `record`, which holds its lock, is at `now` to the
/// session `conductor`.
fn judged(record: WatcherRecord, conductor: Option<&str>, now: u64) -> Watcher {
    if conductor.is_some_and(|c| record.session.as_deref() != Some(c)) {
        return Watcher::None(OTHER_CHAT);
    }
    if !is_at_work(&record, now) {
        return Watcher::None("the watcher that runs has stopped looking");
    }
    Watcher::Runs(record)
}

/// A pull request of the course that is open, as far as is known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPr {
    /// Its item, or `#<n>` of one that has none.
    pub item: String,
    /// Its number, when known.
    pub number: Option<u64>,
    /// Its title, when known.
    pub title: Option<String>,
    /// When it opened or joined the course, whichever was later, in seconds
    /// since the epoch: it can't have gone unwatched before; 0 when unknown.
    pub from: u64,
}

/// One that isn't watched live.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Row {
    /// Its item, or `#<n>` of one that has none.
    pub item: String,
    /// Its number, title and why.
    #[serde(flatten)]
    pub pr: UnwatchedPr,
    /// Since when it isn't, in seconds since the epoch, where that is known:
    /// the pane's alone (ticket 0260).
    #[serde(skip)]
    pub since: Option<u64>,
}

impl Row {
    /// What a line calls it: its number, else its item.
    fn name(&self) -> String {
        self.pr
            .number
            .map_or_else(|| self.item.clone(), |n| format!("#{n}"))
    }
}

/// The course's open pull requests that aren't watched live.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Unwatched {
    /// Each, with why.
    pub rows: Vec<Row>,
    /// What to run, where no watcher does.
    pub command: Option<String>,
    /// The course's workers are chats: the command starts the watcher beside
    /// them, and runs in the foreground.
    pub chats: bool,
}

impl Unwatched {
    /// What `step` and `status` say: with no watcher, one line that ends with
    /// the command to run; else one for each reason.
    pub fn lines(&self) -> Vec<String> {
        let mut whys: Vec<(&str, Vec<String>)> = Vec::new();
        for row in &self.rows {
            match whys.iter_mut().find(|(why, _)| *why == row.pr.why) {
                Some((_, names)) => names.push(row.name()),
                None => whys.push((&row.pr.why, vec![row.name()])),
            }
        }
        let run = self.command.as_ref().map_or_else(String::new, |command| {
            let how = if self.chats {
                "Run"
            } else {
                "Run in the background"
            };
            format!(". {how}: `{command}`")
        });
        whys.into_iter()
            .map(|(why, names)| format!("Not watched live: {} ({why}){run}", listed(&names)))
            .collect()
    }

    /// The conductor's next action, where the `Stop` hook holds its turn;
    /// `wakes`, whether its harness wakes it as a background command exits.
    pub fn action(&self, wakes: bool) -> String {
        let names: Vec<String> = self.rows.iter().map(Row::name).collect();
        if self.chats {
            return format!(
                "pull requests of the course are open and nothing watches them: {} ({}). Run this \
                 in the foreground, act on what it says, then end the turn: `{}`",
                listed(&names),
                self.rows.first().map_or("", |r| r.pr.why.as_str()),
                self.command.as_deref().unwrap_or_default()
            );
        }
        format!(
            "pull requests of the course are open and nothing would wake you for them: {} ({}). \
             Run this{}, then end the turn: `{}`",
            listed(&names),
            self.rows.first().map_or("", |r| r.pr.why.as_str()),
            if wakes { " in the background" } else { "" },
            self.command.as_deref().unwrap_or_default()
        )
    }

    /// Each one's `#<n>`, where it is known.
    pub fn numbers(&self) -> Vec<String> {
        let known = self.rows.iter().filter_map(|r| r.pr.number);
        known.map(|n| format!("#{n}")).collect()
    }

    /// The line to the user once the turn is let go: no item id in it, so
    /// one with no number known is only counted.
    pub fn let_go(&self) -> String {
        let numbers = self.numbers();
        let more = self.rows.len() - numbers.len();
        match (numbers.as_slice(), more) {
            ([], 1) => "A pull request isn't watched.".to_owned(),
            ([], n) => format!("{n} pull requests aren't watched."),
            ([one], 0) => format!("This pull request isn't watched: {one}."),
            (some, 0) => format!("These pull requests aren't watched: {}.", some.join(", ")),
            (some, n) => format!(
                "These pull requests aren't watched: {} and {n} more.",
                some.join(", ")
            ),
        }
    }
}

/// The most pull requests a line names: `--json` has each.
const NAMED: usize = 10;

/// `names` in one line, which stays short however many there are.
fn listed(names: &[String]) -> String {
    let first = names[..names.len().min(NAMED)].join(", ");
    match names.len().saturating_sub(NAMED) {
        0 => first,
        more => format!("{first} and {more} more"),
    }
}

/// The course's open pull requests that aren't watched live, now. With no
/// watcher, the host is asked which are open; one it doesn't answer for in
/// [`ASK`] is as it was last known.
pub fn now(root: &Path, config: &Config, store: &Store, events: &[Event]) -> Unwatched {
    read(root, config, store, events, Some(ASK))
}

/// [`now`] from the store alone: the host isn't asked.
pub fn offline(root: &Path, config: &Config, store: &Store, events: &[Event]) -> Unwatched {
    read(root, config, store, events, None)
}

fn read(
    root: &Path,
    config: &Config,
    store: &Store,
    events: &[Event],
    ask: Option<Duration>,
) -> Unwatched {
    let Some(course) = course::now(events).filter(|_| config.land.to == Target::PullRequest) else {
        return Unwatched::default();
    };
    let kept = store.watcher_record();
    let mut open = last_open(&course, events, kept.as_ref());
    let (why, record) = match watcher(store, events) {
        Watcher::Runs(record) => (None, Some(record)),
        Watcher::None(why) => (Some(why), None),
    };
    let mut rows = Vec::new();
    let Some(why) = why else {
        let watched = record.map_or_else(Vec::new, |mut r| {
            // One beside a course of chats was just started by this very call:
            // there is nothing to do about it.
            if r.course.is_some() {
                r.prs.retain(|w| w.why.as_deref() != Some("starting"));
            }
            r.prs
        });
        for pr in open {
            let its = watched.iter().find(|w| w.item == pr.item);
            // One the watcher doesn't know yet, its next look finds.
            if let Some(w) = its.filter(|w| w.heard != "live") {
                rows.push(row(pr, words(w), w.since));
            }
        }
        return Unwatched {
            rows: titled(store, rows),
            ..Unwatched::default()
        };
    };
    let reader = Reader::of(root, config);
    if !reader.reads() {
        // No watcher could hear them: it says so itself.
        return Unwatched::default();
    }
    if let Some(ask) = ask {
        open = hosted::open_now(root, config, &reader, events, &open, Instant::now() + ask);
    }
    if open.is_empty() {
        return Unwatched::default();
    }
    let chats = of_chats(&course, events);
    let gone =
        |pr: &OpenPr| gone_since(kept.as_ref(), &pr.item, why, scope::conductor_since(store));
    rows.extend(open.into_iter().map(|pr| {
        let since = gone(&pr);
        row(pr, why.to_owned(), since)
    }));
    Unwatched {
        rows: titled(store, rows),
        command: Some(if chats {
            "shuyi-crew watch --now --prose".to_owned()
        } else {
            command(&course, store)
        }),
        chats,
    }
}

/// Whether the workers of `course` are chats, whose conductor runs no watcher:
/// it was set so, or one of its open runs is worked in one.
pub fn of_chats(course: &Now, events: &[Event]) -> bool {
    course.chats || crate::now::not_beside_chats(events).is_err()
}

/// Since when no watcher of the conductor's hears `item`'s pull request, for
/// `why`, by the last watcher's `record`; `conducts`, since when the conductor
/// does. 0 for one no watcher knew: it opened since, as the journal says.
fn gone_since(
    record: Option<&WatcherRecord>,
    item: &str,
    why: &str,
    conducts: Option<u64>,
) -> Option<u64> {
    let its = record.and_then(|r| r.prs.iter().find(|w| w.item == item));
    let since = its.and_then(|w| w.since);
    if why == OTHER_CHAT || why == OTHER_COURSE {
        // It may hear it live, but for others, since it began.
        let began = record?.began?;
        let gone = since.map_or(began, |at| at.min(began));
        // Until another chat took over, that watcher was the conductor's.
        let from = conducts.filter(|_| why == OTHER_CHAT).unwrap_or(0);
        return Some(gone.max(from));
    }
    match (its, record) {
        (Some(_), Some(r)) => since.or((r.looked > 0).then_some(r.looked)),
        _ => Some(0),
    }
}

fn row(open: OpenPr, why: String, since: Option<u64>) -> Row {
    Row {
        since: since.map(|at| at.max(open.from)),
        item: open.item,
        pr: UnwatchedPr {
            number: open.number,
            title: open.title,
            why,
            since: None,
        },
    }
}

/// `rows` by number, each with the title the last plan had where it has none.
fn titled(store: &Store, mut rows: Vec<Row>) -> Vec<Row> {
    rows.sort_by_key(|r| r.pr.number.unwrap_or(u64::MAX));
    if rows.iter().any(|r| r.pr.title.is_none())
        && let Some(plan) = plan::last_plan(store)
    {
        for row in rows.iter_mut().filter(|r| r.pr.title.is_none()) {
            row.pr.title = plan.titles.get(&row.item).cloned();
        }
    }
    rows
}

/// The conductor's watcher, ready to run past the last event it handled.
fn command(course: &Now, store: &Store) -> String {
    // A course just set has handled what came before it.
    let set = course.id.strip_prefix('E').and_then(|n| n.parse().ok());
    let after = store.last_handled().max(set).unwrap_or(0);
    let harness = course
        .harness
        .as_ref()
        .map_or_else(String::new, |h| format!(" --harness {h}"));
    format!("shuyi-crew watch --until-event --after E{after}{harness} --prose --fetch")
}

/// The number a pull request's URL, or its `#<n>`, ends on.
fn number_in(text: &str) -> Option<u64> {
    text.trim_end_matches('/')
        .rsplit(['/', '#'])
        .next()?
        .parse()
        .ok()
}

/// The pull requests of `course` last known to be open, by the journal's
/// `events` and the last watcher's `record`: with no command run.
pub fn last_open(course: &Now, events: &[Event], record: Option<&WatcherRecord>) -> Vec<OpenPr> {
    let landed = landed_branches(events);
    let open = open_starts(events);
    let set = events
        .iter()
        .rposition(|e| matches!(e.kind, Kind::Course { .. }));
    let course_on = &events[set.unwrap_or(events.len())..];
    let set = course_on.first().map_or(0, |e| e.at);
    let mut found = Vec::new();
    for item in &course.items {
        let at = events.iter().rposition(|e| {
            matches!(e.kind, Kind::Start { parent: None, .. }) && start_item(e) == Some(item)
        });
        let Some((start, branch)) = at.and_then(|at| Some((at, events[at].branch.as_ref()?)))
        else {
            continue;
        };
        let (since, start) = (&events[start..], &events[start]);
        if landed.contains(branch) && !open.iter().any(|s| s.id == start.id) {
            continue;
        }
        // Whether it is open, and its number once known.
        let (mut is_open, mut pr, mut closed) = (false, None, None);
        let mut from = joined(course_on, item).unwrap_or(set);
        for e in since {
            let was_open = is_open;
            match &e.kind {
                Kind::PullRequestChanged {
                    start: s, pr: url, ..
                } if *s == start.id => {
                    (is_open, pr) = (true, number_in(url));
                }
                Kind::PullRequests { prs, .. } => {
                    let line = prs.iter().find(|l| l.key() == branch.as_str());
                    if let Some(n) = line.and_then(|l| l.pr.as_deref()) {
                        (is_open, pr) = (true, number_in(n));
                    }
                }
                Kind::PullRequestClosed { start: s, .. } if *s == start.id => {
                    (is_open, closed) = (false, Some(e.at));
                }
                Kind::Finish {
                    start: Some(s),
                    waits: w,
                    ..
                } if *s == start.id => {
                    is_open |= w.as_deref().and_then(Waits::read) == Some(Waits::Merge)
                        || waits(events, start) == Some(Waits::Merge);
                }
                _ => {}
            }
            if is_open && !was_open {
                from = from.max(e.at);
            }
        }
        // What closed after the watcher's last look isn't open by its record,
        // nor what closed at all by a line a watcher that starts took over
        // from the one before ([`hosted::begin`]): it hasn't looked yet.
        let looked = record.filter(|r| closed.is_none_or(|at| at <= r.looked));
        let its = looked.and_then(|r| r.prs.iter().find(|w| w.item == *item));
        if let Some(watched) =
            its.filter(|w| closed.is_none() || w.why.as_deref() != Some("starting"))
        {
            is_open = true;
            pr = watched.pr.as_deref().and_then(number_in).or(pr);
        }
        if is_open {
            found.push(OpenPr {
                item: item.clone(),
                number: pr,
                title: None,
                from,
            });
        }
    }
    let at = |id: &str| events.iter().find(|e| e.id == id).map_or(0, |e| e.at);
    found.extend(course::added(events).into_iter().map(|a| OpenPr {
        from: at(&a.event).max(set),
        item: a.id(),
        number: Some(a.number),
        title: Some(a.title),
    }));
    found
}

/// When `item` last joined the course whose events are `on`, if after it was
/// set.
fn joined(on: &[Event], item: &str) -> Option<u64> {
    let joins = |e: &&Event| match &e.kind {
        Kind::CourseAdded { items, .. } => items.iter().any(|i| i == item),
        Kind::CourseGrown { added, .. } => added.iter().any(|a| a.item == item),
        _ => false,
    };
    on.iter().rfind(joins).map(|e| e.at)
}

/// Why the watcher doesn't hear `watched` live, in its own words.
fn words(watched: &Watched) -> String {
    // On GitHub it reads every 15 s; by the project's commands, at each
    // timed pass.
    let on_github = watched.pr.is_some();
    let why = match watched.why.as_deref().unwrap_or_default() {
        "no-gh" => "`gh` can't be started",
        "signed-out" => "`gh` isn't signed in",
        "too-old" => "this `gh` is too old to listen",
        "not-enabled" => "GitHub hasn't enabled live events for this account",
        "limit" => "GitHub allows no more live connections",
        "too-many" => "one watcher listens to 32 pull requests at most",
        "stream" if on_github => "GitHub's live connection keeps failing",
        "stream" => "`land.pr_wait` keeps failing",
        "no-listener" => "the project names no `land.pr_wait`",
        "starting" => "its live connection is still starting",
        "unread" => "its state can't be read right now",
        _ => "it isn't heard live",
    };
    let by_git = matches!(watched.why.as_deref(), Some("no-gh" | "signed-out"));
    if watched.heard == "no" {
        format!("not checked: {why}")
    } else if watched.why.as_deref() == Some("starting") {
        why.to_owned()
    } else if on_github || by_git {
        format!("checked every 15 seconds: {why}")
    } else {
        format!("checked now and then: {why}")
    }
}

/// Every shape of [`Unwatched::let_go`], for the guard on what a user reads.
#[cfg(test)]
pub fn a_let_go() -> String {
    let row = |number| {
        let open = OpenPr {
            item: "0012".to_owned(),
            number,
            title: None,
            from: 0,
        };
        row(open, String::new(), None)
    };
    let said = |rows: Vec<Row>| {
        let open = Unwatched {
            rows,
            ..Unwatched::default()
        };
        open.let_go()
    };
    [
        said(vec![row(Some(12))]),
        said(vec![row(Some(12)), row(Some(14))]),
        said(vec![row(Some(12)), row(None)]),
        said(vec![row(None)]),
        said(vec![row(None), row(None)]),
    ]
    .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::At;

    fn record(session: Option<&str>, looked: u64) -> WatcherRecord {
        WatcherRecord {
            session: session.map(str::to_owned),
            looked,
            ..WatcherRecord::default()
        }
    }

    #[test]
    fn a_watcher_counts_while_it_looks_and_wakes_the_conductor() {
        let runs = |r: WatcherRecord, conductor, now| {
            matches!(judged(r, conductor, now), Watcher::Runs(_))
        };
        assert!(runs(record(Some("a"), 1000), Some("a"), 1179));
        assert!(!runs(record(Some("a"), 1000), Some("a"), 1180));
        assert!(!runs(record(Some("b"), 1000), Some("a"), 1000));
        // The user's own, from a terminal, wakes nobody.
        assert!(!runs(record(None, 1000), Some("a"), 1000));
        // Where the harness names no session, nothing tells them apart.
        assert!(runs(record(None, 1000), None, 1000));
    }

    /// Ticket 0291: one at work on a call is no stopped one, however long ago
    /// it looked, and one whose call is past its own time is.
    #[test]
    fn a_watcher_in_a_call_counts_until_the_calls_time_is_over() {
        let at = At {
            what: "`commands.footprint`".to_owned(),
            until: 2600,
        };
        let in_it = WatcherRecord {
            at: Some(at),
            ..record(Some("a"), 1000)
        };
        let runs = |conductor, now| {
            matches!(
                judged(in_it.clone(), Some(conductor), now),
                Watcher::Runs(_)
            )
        };
        assert!(runs("a", 2599));
        assert!(!runs("a", 2600));
        assert!(!runs("b", 2599), "it still wakes another chat");
    }

    fn watched(heard: &str, why: &str, on_github: bool) -> Watched {
        Watched {
            item: "0001".to_owned(),
            branch: "b".to_owned(),
            pr: on_github.then(|| "https://github.com/o/r/pull/7".to_owned()),
            heard: heard.to_owned(),
            why: Some(why.to_owned()),
            since: None,
        }
    }

    // Ticket 0260: the pane says it only of one unwatched for a while.
    #[test]
    fn a_gap_is_counted_from_the_last_time_it_was_heard_across_watchers() {
        let of = |heard: &str, looked| WatcherRecord {
            looked,
            began: Some(looked),
            prs: vec![watched(heard, "limit", true)],
            ..WatcherRecord::default()
        };
        let since = |r: &WatcherRecord| r.prs[0].since;
        let live = of("live", 1000).after(None);
        assert_eq!(since(&live), None);
        // Killed, it last heard at its last look.
        assert_eq!(gone_since(Some(&live), "0001", "", None), Some(1000));
        // The next ones go on from there, until one hears it.
        let starting = of("polled", 1200).after(Some(&live));
        let polled = of("no", 1500).after(Some(&starting));
        assert_eq!((since(&starting), since(&polled)), (Some(1000), Some(1000)));
        assert_eq!(gone_since(Some(&polled), "0001", "", None), Some(1000));
        assert_eq!(since(&of("live", 1600).after(Some(&polled))), None);
        // One no watcher knew: since it opened.
        assert_eq!(since(&of("polled", 1700).after(None)), Some(1700));
        assert_eq!(gone_since(Some(&live), "0002", "", None), Some(0));
        assert_eq!(gone_since(None, "0001", "", None), Some(0));
    }

    #[test]
    fn anothers_watcher_hears_nothing_for_the_conductor_since_it_began() {
        let mut live = WatcherRecord {
            looked: 9000,
            began: Some(2000),
            prs: vec![watched("live", "", true)],
            ..WatcherRecord::default()
        };
        let gone = |r: &WatcherRecord, why, at| gone_since(Some(r), "0001", why, at);
        assert_eq!(gone(&live, OTHER_CHAT, Some(100)), Some(2000));
        assert_eq!(gone(&live, OTHER_COURSE, None), Some(2000));
        // The chat that conducts took over only then.
        assert_eq!(gone(&live, OTHER_CHAT, Some(8900)), Some(8900));
        // Nothing heard it before that watcher either.
        live.prs[0].since = Some(1500);
        assert_eq!(gone(&live, OTHER_COURSE, None), Some(1500));
        // A watcher of an older Shuyi Crew says no such time.
        live.began = None;
        assert_eq!(gone(&live, OTHER_CHAT, None), None);
    }

    #[test]
    fn each_reason_has_plain_words() {
        for (heard, why, on_github, said) in [
            (
                "polled",
                "limit",
                true,
                "checked every 15 seconds: GitHub allows no more live connections",
            ),
            (
                "polled",
                "signed-out",
                false,
                "checked every 15 seconds: `gh` isn't signed in",
            ),
            (
                "polled",
                "stream",
                false,
                "checked now and then: `land.pr_wait` keeps failing",
            ),
            (
                "polled",
                "starting",
                true,
                "its live connection is still starting",
            ),
            ("no", "no-gh", false, "not checked: `gh` can't be started"),
        ] {
            assert_eq!(words(&watched(heard, why, on_github)), said);
        }
    }

    #[test]
    fn a_line_names_ten_at_most_and_counts_the_rest() {
        let names: Vec<String> = (1..=300).map(|n| format!("#{n}")).collect();
        let ten = "#1, #2, #3, #4, #5, #6, #7, #8, #9, #10";
        assert_eq!(listed(&names[..10]), ten);
        assert_eq!(listed(&names), format!("{ten} and 290 more"));
    }

    #[test]
    fn a_line_groups_what_has_one_reason_and_ends_with_the_command() {
        let of = |item: &str, number, why: &str| {
            let open = OpenPr {
                item: item.to_owned(),
                number,
                title: None,
                from: 0,
            };
            row(open, why.to_owned(), None)
        };
        let mut open = Unwatched {
            rows: vec![
                of("0001", Some(12), "x"),
                of("0002", None, "y"),
                of("0003", Some(14), "x"),
            ],
            ..Unwatched::default()
        };
        let lines = [
            "Not watched live: #12, #14 (x)",
            "Not watched live: 0002 (y)",
        ];
        assert_eq!(open.lines(), lines);
        open.rows.remove(1);
        open.command = Some("run it".to_owned());
        assert_eq!(
            open.lines(),
            ["Not watched live: #12, #14 (x). Run in the background: `run it`"]
        );
        assert_eq!(
            open.let_go(),
            "These pull requests aren't watched: #12, #14."
        );
    }
}
