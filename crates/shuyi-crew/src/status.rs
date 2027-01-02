//! `shuyi-crew status`: a chat's working memory rebuilt in one budgeted
//! answer (ticket 3705, `docs/status.md`).
//!
//! It reads the brief and the charter through the project's commands, the
//! plan as `plan` makes it, and the journal and the claims from the store;
//! the planner's [`status`](shuyi_crew_plan::status) builds the answer and
//! [`fit`](shuyi_crew_plan::fit) keeps it to the budget. The digest is
//! SHA-256 of the answer's JSON without the clock, which goes beside it.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::Value;
use shuyi_crew::cap::{Bound, Cap};
use shuyi_crew_plan::{
    BUDGET, CapLine, CheckIn, CourseLine, GroupLine, InboxLine, ItemLine, MemoryLine, PaneInput,
    PaneItem, PrRow, ProblemIn, RunningIn, Signals, Status, StatusInput, WakeRow,
};

use crate::charter;
use crate::config::Config;
use crate::plan;
use crate::run::ProjectCommand;
use crate::store::{
    Event, Kind, Store, asking, landed_branches, live, open_item, open_refusals, open_starts,
    paused, paused_why, session_of,
};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew status [--json] [--budget <bytes>] [--since <digest>] [--agents <n>]
            [--usage <file>]
                                  the work's state in one answer of at most
                                  <bytes> (6144): the brief, the charter's
                                  digest, the runs, the next wave with each
                                  why, the blocked items, the failing
                                  checks and the next action, the
                                  conductor's groups and lines; --since: one
                                  line when the digest is that one still
  shuyi-crew status --pane [--json [--since <digest>] [--whole]] [--agents <n>]
                                  everything Shuyi Studio's pane draws, from
                                  the store alone (no project command): each
                                  run's state, the conductor's groups and
                                  their counts, the cap. Without --json, a
                                  few lines of prose for the conductor; with
                                  it, past 64 KiB, the counts and the file
                                  the whole is in, unless --whole (the
                                  mod's); --since:
                                  {\"unchanged\":<digest>} when nothing changed
";

/// The tag of `status --json`'s answer.
pub const SCHEMA: &str = "shuyi-crew/status/v1";

/// The tag of `status --pane --json`'s answer (ticket 0045).
pub const PANE_SCHEMA: &str = "shuyi-crew/status-pane/v1";

/// Where the clock's watcher age is read from.
const WATCH_PASS: &str = "store:watch.pass";

/// The JSON clock's widest time, for the budget's reserve.
const WIDEST: u64 = 99_999_999_999;

/// `status`'s arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    /// Print the answer as JSON.
    pub json: bool,
    /// The budget, in bytes.
    pub budget: usize,
    /// The digest of an earlier answer.
    pub since: Option<String>,
    /// The user's agent count.
    pub agents: Option<u32>,
    /// A usage reading's file, read instead of the one kept.
    pub usage: Option<PathBuf>,
    /// The pane's snapshot, from the store alone (ticket 0045).
    pub pane: bool,
    /// The pane's whole JSON, past its bound (the mod's, ticket 0122).
    pub whole: bool,
}

/// `words`, after `status`, as its arguments.
pub fn parse(mut words: &[&str]) -> Result<Args, String> {
    let mut args = Args {
        json: false,
        budget: BUDGET,
        since: None,
        agents: None,
        usage: None,
        pane: false,
        whole: false,
    };
    loop {
        words = match words {
            [] if args.whole && !(args.pane && args.json) => {
                return Err("`--whole` goes with `status --pane --json`".to_owned());
            }
            [] if args.pane && !args.json && args.since.is_some() => {
                return Err("`--since` goes with `status --pane --json`".to_owned());
            }
            [] if args.pane && args.budget != BUDGET => {
                return Err("`status --pane` takes no `--budget`".to_owned());
            }
            [] => return Ok(args),
            ["--pane", rest @ ..] => {
                args.pane = true;
                rest
            }
            ["--whole", rest @ ..] => {
                args.whole = true;
                rest
            }
            ["--json", rest @ ..] => {
                args.json = true;
                rest
            }
            ["--budget", n, rest @ ..] => {
                args.budget = n.parse().ok().filter(|&n| n > 0).ok_or_else(|| {
                    format!("`--budget` takes a whole number of bytes from 1, not `{n}`")
                })?;
                rest
            }
            ["--since", d, rest @ ..] => {
                args.since = Some((*d).to_owned());
                rest
            }
            ["--agents", n, rest @ ..] => {
                args.agents =
                    Some(n.parse().ok().filter(|&n| n > 0).ok_or_else(|| {
                        format!("`--agents` takes a whole number from 1, not `{n}`")
                    })?);
                rest
            }
            ["--usage", f, rest @ ..] => {
                args.usage = Some(PathBuf::from(f));
                rest
            }
            [other, ..] => return Err(format!("`status` doesn't take `{other}`")),
        };
    }
}

/// Runs `status` in the project's root `root`.
pub fn run(root: &Path, config: &Config, args: &Args) -> Result<ExitCode, String> {
    if args.pane {
        return pane(root, config, args);
    }
    let brief = match &config.commands.brief {
        Some(line) => {
            let text = ProjectCommand::new("commands.brief", line, &[]).output(root)?;
            Some(charter::canonical(&text).trim_end().to_owned()).filter(|t| !t.is_empty())
        }
        None => None,
    };
    let now = charter::read(root, &config.commands)?;
    // A run whose pull request merged is no run here (ticket 0183).
    let over = crate::merged::say(root, config);
    // One snapshot of the store: the plan, the running rows and the ages
    // all come from what `wave` read under one lock.
    let planned = plan::wave(
        root,
        config,
        args.agents,
        args.usage.as_deref(),
        Some(&over),
    )?;
    planned.say();
    plan::write_pane(root, &planned);
    let (note, widest_note) = (
        planned.cap.as_ref().and_then(|c| UsageNote::of(c, false)),
        planned.cap.as_ref().and_then(|c| UsageNote::of(c, true)),
    );
    let follow_ups = crate::grown::of_plan(root, &planned);
    let marks = planned.marks;
    let (live, events) = (planned.live, planned.events);

    let mut by_item: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_branch: BTreeMap<&str, u64> = BTreeMap::new();
    for e in &events {
        if let Some(item) = item_of(e) {
            by_item.insert(item.clone(), number(e));
        }
        if let Some(b) = &e.branch {
            by_branch.insert(b, number(e));
        }
    }
    let over = crate::owed::nothing_left(root, &planned.plan, &events);
    // A run that landed and kept its claims isn't running (ticket 0183).
    let landed = landed_branches(&events);
    let input = StatusInput {
        brief,
        rules: charter::rule_ids(&now.text),
        charter: now.digest,
        cap: planned.cap.map(cap_line),
        running: live
            .iter()
            .filter(|r| r.started || !landed.contains(&r.branch))
            .map(|r| RunningIn {
                item: r.item.clone(),
                branch: r.branch.clone(),
                claimed: r.claims.iter().map(|(c, _)| c.clone()).collect(),
                last: by_branch.get(r.branch.as_str()).copied(),
            })
            .collect(),
        plan: planned.plan,
        last: by_item,
        checks: failing_checks(&events),
        events: events.last().map_or(0, number),
        problems: problems_in(&events),
        course: course_line(&events),
        mode: crate::course::attention_word(crate::course::attention(&events)).to_owned(),
        groups: Vec::new(),
        next: marks,
        lines: Vec::new(),
        regroup: Vec::new(),
        prs: pr_rows(root, config, &events),
        inbox: inbox_line(root, config, &events),
        owed: crate::owed::rows(&events, over),
        follow_ups,
        wakes: wake_rows(root, &events),
    };
    let input = with_groups(input, &events);

    let at: BTreeMap<u64, u64> = events.iter().map(|e| (number(e), e.at)).collect();
    let run_began = open_starts(&events).into_iter().map(number).min();
    let whole = shuyi_crew_plan::status(&input, args.budget);
    let now_s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    // Read once: a folder's size is the same in the reserve and the answer.
    let store = Store::open(root)?;
    let matrix = shuyi_crew::harness::load()?;
    let extra = crate::kept::Extra::read(root, &store, &events, &matrix, now_s)
        .watching(crate::unwatched::now(root, config, &store, &events));
    let measure = |s: &Status| {
        let widest = Clock::widest(s, run_began.is_some()).with(extra.clone().widened(WIDEST));
        render(s, &digest_of(s), &widest, widest_note.as_ref(), args.json).len()
    };
    let status = shuyi_crew_plan::fit(whole, args.budget, measure);
    let digest = digest_of(&status);
    let watched = store.last_pass();
    let clock = Clock::of(&status, &at, run_began, watched, now_s).with(extra);
    if args.since.as_deref() == Some(digest.as_str()) {
        say_unchanged(&status, &digest, &clock, args.json);
        return Ok(ExitCode::SUCCESS);
    }
    print!(
        "{}",
        render(&status, &digest, &clock, note.as_ref(), args.json)
    );
    Ok(ExitCode::SUCCESS)
}

/// `--since`'s answer when nothing changed: the clock, and the pull
/// requests' verdicts, which each call says (ticket 0185).
fn say_unchanged(status: &Status, digest: &str, clock: &Clock, json: bool) {
    if json {
        let mut value = serde_json::json!({
            "schema": SCHEMA,
            "digest": digest,
            "unchanged": true,
            "clock": clock,
        });
        if !status.prs.is_empty() {
            value["prs"] = serde_json::json!(status.prs);
        }
        println!("{value}");
        return;
    }
    println!("unchanged    {digest}: nothing changed since that answer");
    for pr in &status.prs {
        println!("pr           {}", pr.line);
    }
    print!("{}", clock.text());
}

/// The verdicts of the course's open pull requests, as the planner's
/// status takes them.
fn pr_rows(root: &Path, config: &Config, events: &[Event]) -> Vec<PrRow> {
    crate::ready::lines(root, config, events)
        .into_iter()
        .map(|l| PrRow {
            item: l.item,
            verdict: l.verdict,
            line: l.line,
        })
        .collect()
}

/// The unread messages of this worktree's run (ticket 0167). A read that
/// fails is a warning: the rest of the answer stands.
fn inbox_line(root: &Path, config: &Config, events: &[Event]) -> Option<InboxLine> {
    crate::work::mail(root, config, events).unwrap_or_else(|e| {
        eprintln!("shuyi-crew: warning: the run's unread messages are left out: {e}");
        None
    })
}

/// The waiters of a landing nobody woke yet (ticket 3752).
fn wake_rows(root: &Path, events: &[Event]) -> Vec<WakeRow> {
    let wakes = Store::open(root).map(|store| crate::work::wakes(&store, events));
    wakes
        .unwrap_or_default()
        .into_iter()
        .map(|w| WakeRow {
            reference: format!("journal:{}", w.line),
            landed: w.landed,
            item: w.item,
            run: w.run,
            address: w.address,
        })
        .collect()
}

/// The open problems, as the planner's status takes them.
fn problems_in(events: &[Event]) -> Vec<ProblemIn> {
    crate::problem::open_problems(events)
        .into_iter()
        .filter_map(|e| match &e.kind {
            Kind::Problem {
                item,
                class,
                blocking,
                ..
            } => Some(ProblemIn {
                event: number(e),
                item: item.clone(),
                kind: class.clone(),
                blocking: *blocking,
            }),
            _ => None,
        })
        .collect()
}

/// `input` with the conductor's groups and lines in force (ticket 0045).
fn with_groups(input: StatusInput, events: &[Event]) -> StatusInput {
    let regroup = crate::groups::regroup(events);
    let grouping = crate::groups::in_force(events);
    StatusInput {
        regroup,
        groups: grouping
            .groups
            .into_iter()
            .map(|g| GroupLine {
                name: g.name,
                items: g.items,
                line: g.line,
            })
            .collect(),
        lines: grouping
            .lines
            .into_iter()
            .map(|(item, line)| ItemLine { item, line })
            .collect(),
        ..input
    }
}

/// The usage window in force under the cap, beside the answer like the
/// clock: outside its digest, since its ages move (ticket 0050).
#[derive(Debug, Clone, Serialize)]
struct UsageNote {
    /// Each window that counts.
    usage: Vec<WindowRow>,
    /// Why the cap is what it is, in plain words.
    why: String,
}

/// One window of the reading in force.
#[derive(Debug, Clone, Serialize)]
struct WindowRow {
    /// `five_hour` or `seven_day`.
    window: &'static str,
    /// The percentage used, 0 to 100.
    used: u32,
    /// When it resets, seconds since the Unix epoch.
    resets_at: u64,
    /// The seconds until then.
    resets_in: u64,
    /// The reading's age, in seconds.
    age: u64,
}

impl UsageNote {
    /// The note of `cap`, `None` without a reading in force; `widest`, its
    /// times at their widest, for the budget's reserve.
    fn of(cap: &Cap, widest: bool) -> Option<Self> {
        let mut cap = *cap;
        let usage = cap.usage.as_mut()?;
        if widest {
            usage.now = 0;
            usage.recorded_at = 0;
            for w in usage.windows.iter_mut().flatten() {
                w.resets_at = WIDEST;
            }
            if let Bound::Usage(w) = &mut cap.bound {
                w.resets_at = WIDEST;
            }
        }
        let usage = cap.usage?;
        let why = shuyi_crew::cap::why(&cap)?;
        let age = if widest { WIDEST } else { usage.age() };
        Some(Self {
            usage: usage
                .windows
                .iter()
                .flatten()
                .map(|w| WindowRow {
                    window: w.kind.key(),
                    used: w.used,
                    resets_at: w.resets_at,
                    resets_in: usage.resets_in(w),
                    age,
                })
                .collect(),
            why,
        })
    }
}

/// The cap as the planner's status shows it.
fn cap_line(c: Cap) -> CapLine {
    CapLine {
        cap: c.cap,
        agents: c.agents,
        sessions: c.fit.sessions,
        bound: match c.bound {
            Bound::Agents => "agents".to_owned(),
            Bound::Machine(_) => "machine".to_owned(),
            Bound::Usage(_) => "usage".to_owned(),
        },
        sessions_bound: c.fit.bound.name().to_owned(),
        memory: c.memory.map(|m| MemoryLine {
            mib: m.mib,
            from: m.source.name().to_owned(),
            runs: m.runs,
        }),
    }
}

/// The answer as printed: text, or JSON and a newline; `note`, the usage
/// window in force, goes into the cap's object, or on its own line.
fn render(
    status: &Status,
    digest: &str,
    clock: &Clock,
    note: Option<&UsageNote>,
    json: bool,
) -> String {
    if json {
        let mut value = serde_json::to_value(status).unwrap_or(Value::Null);
        if let (Some(note), Some(Value::Object(cap))) = (note, value.get_mut("cap")) {
            cap.insert(
                "usage".to_owned(),
                serde_json::to_value(&note.usage).unwrap_or(Value::Null),
            );
            cap.insert("why".to_owned(), Value::from(note.why.clone()));
        }
        if let Value::Object(map) = &mut value {
            map.insert("schema".to_owned(), Value::from(SCHEMA));
            map.insert("digest".to_owned(), Value::from(digest));
            map.insert(
                "clock".to_owned(),
                serde_json::to_value(clock).unwrap_or(Value::Null),
            );
        }
        let mut text = serde_json::to_string(&value).unwrap_or_default();
        text.push('\n');
        text
    } else {
        let usage = note.map_or_else(String::new, |n| format!("usage        {}\n", n.why));
        shuyi_crew_plan::status_text(status, digest) + &usage + &clock.text()
    }
}

/// The digest of `status`: SHA-256 of its JSON as `--json` prints it, its
/// keys in order, without `schema`, `digest` and `clock`, so a client
/// recomputes it from the answer.
fn digest_of(status: &Status) -> String {
    let value = serde_json::to_value(status).unwrap_or(Value::Null);
    charter::digest(&serde_json::to_string(&value).unwrap_or_default())
}

/// The item an event is about, if one.
fn item_of(event: &Event) -> Option<&String> {
    match &event.kind {
        Kind::Start { item, .. }
        | Kind::Finish { item, .. }
        | Kind::OutcomeUnknown { item, .. }
        | Kind::Rework { item, .. }
        | Kind::Ask { item, .. }
        | Kind::Answered { item, .. }
        | Kind::Paused { item, .. }
        | Kind::Resumed { item, .. }
        | Kind::LandLock { item, .. }
        | Kind::LandQueued { item, .. }
        | Kind::LandReleased { item, .. }
        | Kind::LandStep { item, .. }
        | Kind::MergeHeld { item, .. }
        | Kind::MergeDone { item, .. }
        | Kind::MergeRefused { item, .. }
        | Kind::MergeUnknown { item, .. }
        | Kind::Preview { item, .. }
        | Kind::Denied { item, .. }
        | Kind::ScopeAmended { item, .. }
        | Kind::ScopeAccepted { item, .. }
        | Kind::ScopeDeclined { item, .. }
        | Kind::DetachedStart { item, .. }
        | Kind::DetachedFinish { item, .. } => Some(item),
        _ => None,
    }
}

/// An event's number, `E<n>`'s `n`.
fn number(event: &Event) -> u64 {
    event.id.trim_start_matches('E').parse().unwrap_or(0)
}

/// Each item's last `checks` landing step when it failed and its run
/// hasn't ended since, in the journal's order.
///
/// A run is one item on one branch from its first start until a finish or
/// `outcome-unknown` closes it; a journal from before ticket 0014 may hold
/// it as several starts, all one run, its id its first start's number. A
/// check belongs to the run open on its branch when it was written. A
/// close clears it only when it ends that run, so a late finish of an
/// earlier run never hides a successor's failure. A check written with no
/// open run (a landing after its run was closed, or on a branch never
/// started) is cleared by the end of a run that began after it, never by
/// a late finish of one that began before. A later `checks` step of the
/// item replaces it either way.
fn failing_checks(events: &[Event]) -> Vec<CheckIn> {
    let mut runs = Runs::default();
    let mut last: BTreeMap<&str, Failed> = BTreeMap::new();
    let start_number = |id: &str| id.trim_start_matches('E').parse::<u64>().ok();
    for e in events {
        let branch = e.branch.as_deref().unwrap_or_default();
        match &e.kind {
            Kind::Start { item, .. } => runs.start(item, branch, number(e)),
            Kind::LandStep {
                item,
                step,
                ok,
                code,
                ..
            } if step == "checks" => {
                let run = runs.open.get(&(item.as_str(), branch)).copied();
                let failed = (!ok).then(|| {
                    let check = CheckIn {
                        item: item.clone(),
                        step: step.clone(),
                        event: number(e),
                        code: *code,
                    };
                    (check, run)
                });
                last.insert(item, failed);
            }
            Kind::Finish {
                item,
                start,
                outcome,
                ..
            } if crate::store::finish_closes(outcome, start.as_ref()) => {
                let run = match start {
                    Some(id) => start_number(id).and_then(|n| runs.of.get(&n).copied()),
                    // A finish from before 0014 closes its own branch's run.
                    None => runs.open.get(&(item.as_str(), branch)).copied(),
                };
                end(&mut runs, &mut last, item, run);
            }
            Kind::OutcomeUnknown { item, start, .. } => {
                // As the store does: the sweep closes only the start it
                // names, and the run ends once none of its starts is open.
                match start_number(start).filter(|n| runs.of.contains_key(n)) {
                    Some(n) => {
                        if let Some(run) = runs.close_start(n) {
                            clear(&mut last, item, run);
                        }
                    }
                    None => end(&mut runs, &mut last, item, None),
                }
            }
            _ => {}
        }
    }
    let mut checks: Vec<CheckIn> = last.into_values().flatten().map(|(c, _)| c).collect();
    checks.sort_by_key(|c| c.event);
    checks
}

/// The journal's runs, replayed as the store replays them: one item on one
/// branch, from its first start until none of its starts is open. A
/// finish closes every start of its run; an `outcome-unknown` only the
/// start it names (a sweep may close a run from before 0014 one start at
/// a time).
#[derive(Default)]
struct Runs<'a> {
    /// The open run of each item on each branch, by its id.
    open: BTreeMap<(&'a str, &'a str), u64>,
    /// Each start's run.
    of: BTreeMap<u64, u64>,
    /// Each run's item and branch.
    key: BTreeMap<u64, (&'a str, &'a str)>,
    /// Each open run's starts still open.
    starts: BTreeMap<u64, BTreeSet<u64>>,
}

impl<'a> Runs<'a> {
    /// The start `n` of `item` on `branch`: a new run, or one more start of
    /// the run open there (a journal from before 0014).
    fn start(&mut self, item: &'a str, branch: &'a str, n: u64) {
        let run = *self.open.entry((item, branch)).or_insert(n);
        self.of.insert(n, run);
        self.key.insert(run, (item, branch));
        self.starts.entry(run).or_default().insert(n);
    }

    /// The run `run` is closed, every start of it.
    fn close(&mut self, run: u64) {
        self.starts.remove(&run);
        if let Some(key) = self.key.get(&run)
            && self.open.get(key) == Some(&run)
        {
            self.open.remove(key);
        }
    }

    /// The start `n` alone is closed: its run, when that was its last
    /// open start, which then ends.
    fn close_start(&mut self, n: u64) -> Option<u64> {
        let run = *self.of.get(&n)?;
        let open = self.starts.get_mut(&run)?;
        open.remove(&n);
        if !open.is_empty() {
            return None;
        }
        self.close(run);
        Some(run)
    }
}

/// `item`'s run `run` ends: it is closed, and the failed check it ends is
/// cleared. An end whose run no start in the journal names (the item was
/// never started) clears a check written with no open run.
fn end<'a>(
    runs: &mut Runs<'a>,
    last: &mut BTreeMap<&'a str, Failed>,
    item: &str,
    run: Option<u64>,
) {
    match run {
        Some(run) => {
            runs.close(run);
            clear(last, item, run);
        }
        None => clear(last, item, u64::MAX),
    }
}

/// An item's last check when it failed, and the run open on its branch
/// then, if any.
type Failed = Option<(CheckIn, Option<u64>)>;

/// Clears `item`'s failed check when the run `closed` ends it: its own
/// run; or, for a check written with no open run, a run that began after
/// it.
fn clear(last: &mut BTreeMap<&str, Failed>, item: &str, closed: u64) {
    if let Some(slot) = last.get_mut(item)
        && let Some((check, run)) = slot
        && match run {
            Some(run) => *run == closed,
            None => closed > check.event,
        }
    {
        *slot = None;
    }
}

/// The wall clock beside the answer: outside its digest, its `--since`
/// and its byte-identical tests.
#[derive(Debug, Clone, Serialize)]
struct Clock {
    /// Now, UTC.
    now: String,
    /// The run: since its oldest open start.
    run: Option<Age>,
    /// Each row's time since its last event.
    rows: Vec<Row>,
    /// The time since a watcher's last pass ended here (`watch.pass` in
    /// the store), `None` when none has: a watcher that died shows as a
    /// growing age, never as "no conflicts" (ticket 0017).
    watch: Option<Age>,
    /// What a conductor reads beside it (ticket 0142): the kept
    /// worktrees with their disk use, the open detached steps, and each
    /// worker's backstop where its harness sets one.
    #[serde(flatten)]
    extra: crate::kept::Extra,
}

/// A time since an event.
#[derive(Debug, Clone, Serialize)]
struct Age {
    /// The event, `journal:E<n>`.
    since: String,
    /// The seconds since it.
    seconds: u64,
    /// The same, for a reader: `1h02m`.
    span: String,
}

/// A row's wall-clock age.
#[derive(Debug, Clone, Serialize)]
struct Row {
    /// The row's item.
    item: String,
    /// Its age.
    #[serde(flatten)]
    age: Age,
}

impl Clock {
    /// The clock of `status`'s rows, the events' times `at`, the
    /// watcher's last pass `watched`, `now` seconds since the epoch.
    fn of(
        status: &Status,
        at: &BTreeMap<u64, u64>,
        began: Option<u64>,
        watched: Option<u64>,
        now: u64,
    ) -> Self {
        let age = |n: u64| -> Option<Age> {
            let then = *at.get(&n)?;
            let seconds = now.saturating_sub(then);
            Some(Age {
                since: format!("journal:E{n}"),
                seconds,
                span: span(seconds),
            })
        };
        let rows = rows(status)
            .into_iter()
            .filter_map(|(item, last)| {
                Some(Row {
                    item,
                    age: age(last?)?,
                })
            })
            .collect();
        Self {
            now: utc(now),
            run: began.and_then(age),
            rows,
            watch: watched.map(|then| {
                let seconds = now.saturating_sub(then);
                Age {
                    since: WATCH_PASS.to_owned(),
                    seconds,
                    span: span(seconds),
                }
            }),
            extra: crate::kept::Extra::default(),
        }
    }

    /// The clock with a conductor's rows beside it.
    fn with(mut self, extra: crate::kept::Extra) -> Self {
        self.extra = extra;
        self
    }

    /// A clock at least as long as any real one of `status`: every row's
    /// age at its widest, and the run's when one is open (`run_open`, an
    /// open start: a branch holding claims alone makes a running row but
    /// no run), for the budget's reserve.
    fn widest(status: &Status, run_open: bool) -> Self {
        let wide = |n: u64| Age {
            since: format!("journal:E{n}"),
            seconds: WIDEST,
            span: span(WIDEST),
        };
        Self {
            now: utc(WIDEST),
            run: run_open.then(|| wide(u64::MAX)),
            rows: rows(status)
                .into_iter()
                .filter_map(|(item, last)| {
                    Some(Row {
                        item,
                        age: wide(last?),
                    })
                })
                .collect(),
            // Its line is longer than the one saying there is none.
            watch: Some(Age {
                since: WATCH_PASS.to_owned(),
                seconds: WIDEST,
                span: span(WIDEST),
            }),
            extra: crate::kept::Extra::default(),
        }
    }

    /// The clock's lines, after the answer's.
    fn text(&self) -> String {
        let mut out = format!("clock        now {}, outside the digest\n", self.now);
        if let Some(run) = &self.run {
            let _ = writeln!(
                out,
                "clock        the run began {} ago ({})",
                run.span, run.since
            );
        }
        for row in &self.rows {
            let _ = writeln!(
                out,
                "clock        {}: {} since {}",
                row.item, row.age.span, row.age.since
            );
        }
        match &self.watch {
            Some(w) => {
                let _ = writeln!(
                    out,
                    "clock        the watcher's last pass was {} ago ({})",
                    w.span, w.since
                );
            }
            None => out.push_str("clock        no watcher has passed here\n"),
        }
        out.push_str(&self.extra.text(span));
        out
    }
}

/// Each row of `status` with an item, and its last event's number.
fn rows(status: &Status) -> Vec<(String, Option<u64>)> {
    let n = |r: &Option<String>| -> Option<u64> {
        r.as_deref()?.strip_prefix("journal:E")?.parse().ok()
    };
    let wave = &status.next_wave;
    status
        .running
        .iter()
        .map(|r| (r.item.clone(), n(&r.last)))
        .chain(wave.run.iter().map(|r| (r.item.clone(), n(&r.last))))
        .chain(
            wave.speculative
                .iter()
                .map(|r| (r.item.clone(), n(&r.last))),
        )
        .chain(wave.held.iter().map(|r| (r.item.clone(), n(&r.last))))
        .chain(status.blocked.iter().map(|r| (r.item.clone(), n(&r.last))))
        .collect()
}

/// `seconds` for a reader: `45s`, `5m03s`, `2h05m`, `3d04h`.
fn span(seconds: u64) -> String {
    let (d, h, m, s) = (
        seconds / 86_400,
        seconds / 3_600 % 24,
        seconds / 60 % 60,
        seconds % 60,
    );
    if d > 0 {
        format!("{d}d{h:02}h")
    } else if h > 0 {
        format!("{h}h{m:02}m")
    } else if m > 0 {
        format!("{m}m{s:02}s")
    } else {
        format!("{s}s")
    }
}

/// `seconds` since the Unix epoch as a UTC time, `2026-12-14T10:22:03Z`.
fn utc(seconds: u64) -> String {
    let days = i64::try_from(seconds / 86_400).unwrap_or(i64::MAX / 2);
    let rest = seconds % 86_400;
    // Howard Hinnant's days-to-civil.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest / 60 % 60,
        rest % 60
    )
}

/// The course in force (ticket 3732), as `status` shows it.
fn course_line(events: &[crate::store::Event]) -> Option<CourseLine> {
    crate::course::now(events).map(|c| CourseLine {
        reference: format!("journal:{}", c.id),
        title: c.title,
        goal: c.goal,
        items: u32::try_from(c.items.len()).unwrap_or(u32::MAX),
        fill: c.fill,
    })
}

/// `status --pane --json` (ticket 0045): the pane's snapshot from the
/// store alone, the journal and the last plan written, and the machine
/// for the cap. It runs no project command.
fn pane(root: &Path, config: &Config, args: &Args) -> Result<ExitCode, String> {
    let store = crate::store::Store::open(root)?;
    let events = store.events()?;
    let agents = crate::course::limit(&events, args.agents);
    let cap = match plan::pane_cap(
        &shuyi_crew::machine::ThisMachine,
        root,
        crate::need_cmd::here(root, Some(config)),
        agents,
        args.usage.as_deref(),
        (&store, &events),
    ) {
        Ok(cap) => Some(cap),
        Err(e) => {
            eprintln!("shuyi-crew: warning: the pane's cap is left out: {e}");
            None
        }
    };
    let note = cap.as_ref().and_then(|c| UsageNote::of(c, false));
    // The studio's line doesn't say what a worker takes (ticket 0189).
    let cap = cap.map(|cap| CapLine {
        memory: None,
        ..cap_line(cap)
    });
    // From the store alone: the host isn't asked.
    let unwatched = crate::unwatched::offline(root, config, &store, &events);
    let watching = unwatched.lines();
    let with_since = |r: crate::unwatched::Row| shuyi_crew_plan::UnwatchedPr {
        since: r.since,
        ..r.pr
    };
    let rows = unwatched.rows.into_iter().map(with_since).collect();
    let to_merge = crate::ready::to_merge(root, config, &store, &events);
    let snapshot = pane_snapshot(root, cap, rows, to_merge)?;
    if !args.json {
        let why = note.as_ref().map(|n| n.why.as_str());
        let has_course = crate::course::now(&events).is_some();
        for line in pane_prose(&snapshot, why, has_course, &watching) {
            println!("{line}");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let mut value = serde_json::to_value(&snapshot).map_err(|e| e.to_string())?;
    // The digest covers the snapshot, `me` included (a branch switched in
    // this worktree changes it with no journal event, and `--since` must
    // not hide that), not the usage window's moving ages.
    let digest = charter::digest(&serde_json::to_string(&value).map_err(|e| e.to_string())?);
    if args.since.as_deref() == Some(digest.as_str()) {
        println!("{}", serde_json::json!({ "unchanged": digest }));
        return Ok(ExitCode::SUCCESS);
    }
    if let (Some(note), Some(Value::Object(cap))) = (&note, value.get_mut("cap")) {
        cap.insert(
            "usage".to_owned(),
            serde_json::to_value(&note.usage).unwrap_or(Value::Null),
        );
        cap.insert("why".to_owned(), Value::from(note.why.clone()));
    }
    if let Value::Object(map) = &mut value {
        map.insert("schema".to_owned(), Value::from(PANE_SCHEMA));
        map.insert("digest".to_owned(), Value::from(digest.clone()));
    }
    let text = serde_json::to_string(&value).map_err(|e| e.to_string())?;
    if args.whole || text.len() <= crate::prose::pane_json_limit() {
        println!("{text}");
        return Ok(ExitCode::SUCCESS);
    }
    // Past its bound (ticket 0122): the counts, and the file the whole is in.
    let store = crate::store::Store::open(root)?;
    let path = store.dir().join("pane.json");
    std::fs::write(&path, &text).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut states: BTreeMap<String, u32> = BTreeMap::new();
    for run in &snapshot.runs {
        *states.entry(state_word(run.state).to_owned()).or_default() += 1;
    }
    println!(
        "{}",
        serde_json::json!({
            "schema": PANE_SCHEMA,
            "digest": digest,
            "bounded": {"bytes": text.len(), "runs": snapshot.runs.len(), "states": states},
            "whole": path.display().to_string().replace('\\', "/"),
        })
    );
    Ok(ExitCode::SUCCESS)
}

/// A run's state in words.
fn state_word(state: shuyi_crew_plan::RunState) -> &'static str {
    use shuyi_crew_plan::RunState;
    match state {
        RunState::Working => "working",
        RunState::NeedsYou => "needs you",
        RunState::Waiting => "waiting",
        RunState::Snag => "snag",
        RunState::Landed => "landed",
        RunState::Queued => "queued",
    }
}

/// `status --pane`'s prose (ticket 0122): what the conductor answers the
/// user from, in a few lines: the course, the runs by state, each one that
/// needs the user or is snagged, and the cap's why. Past the prose bound,
/// the counts alone. `has_course`: a course is in force, titled or not;
/// `watching`, what is said of the pull requests not watched live.
pub fn pane_prose(
    snapshot: &shuyi_crew_plan::Pane,
    cap_why: Option<&str>,
    has_course: bool,
    watching: &[String],
) -> Vec<String> {
    use crate::prose::short;
    use shuyi_crew_plan::RunState;
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for run in &snapshot.runs {
        *counts.entry(state_word(run.state).to_owned()).or_default() += 1;
    }
    let head = match (&snapshot.goal, has_course) {
        (Some(goal), _) => format!("The course: {}.", short(goal, 120)),
        (None, true) => "A course is in force, with no title.".to_owned(),
        (None, false) => "No course is set.".to_owned(),
    };
    let runs = if counts.is_empty() {
        "No runs.".to_owned()
    } else {
        format!("Runs: {}.", crate::prose::counted(&counts))
    };
    let cap = snapshot.cap.as_ref().map(|c| {
        let why = cap_why.map_or(String::new(), |w| format!(" {}", short(w, 160)));
        format!("Up to {} at once.{why}", c.cap)
    });
    let mut lines = vec![head.clone(), runs.clone()];
    for run in &snapshot.runs {
        let name = run.title.as_deref().unwrap_or(&run.item);
        let why = run
            .reason
            .as_deref()
            .map_or(String::new(), |r| format!(": {}", short(r, 160)));
        match run.state {
            RunState::NeedsYou if run.preview.is_some() => lines.push(format!(
                "Needs you: {} ({}), {}.",
                short(name, 80),
                run.item,
                run.preview
                    .as_ref()
                    .and_then(|p| p.url.as_deref())
                    .map_or_else(
                        || "in the studio pane".to_owned(),
                        |url| format!("at {url}")
                    )
            )),
            RunState::NeedsYou => lines.push(format!(
                "Needs you: {} ({}){why}.",
                short(name, 80),
                run.item
            )),
            RunState::Snag => lines.push(format!("Snag: {} ({}){why}.", short(name, 80), run.item)),
            _ => {}
        }
    }
    for pr in &snapshot.to_merge {
        let title = pr
            .title
            .as_deref()
            .map_or(String::new(), |t| format!(" {}", short(t, 80)));
        lines.push(format!(
            "Needs you: merge #{}{title}, as {}.",
            pr.number, pr.why
        ));
    }
    if snapshot.questions > 0 {
        lines.push(format!(
            "{} questions wait for the user.",
            snapshot.questions
        ));
    }
    lines.extend_from_slice(watching);
    lines.extend(cap.clone());
    crate::prose::bounded(lines, || {
        let mut over = vec![head, runs];
        over.push(
            "Each run that needs you or is snagged is too many to list here: a sub-agent reads \
             `shuyi-crew status --pane --json`."
                .to_owned(),
        );
        over.extend_from_slice(watching);
        over.extend(cap);
        over
    })
}

/// The pane's snapshot (ticket 0045) from the store alone, with `cap` as
/// measured by the caller (`None` for none): `status --pane` and the MCP
/// server's status line (ticket 0048) read the same board. It runs no
/// project command. `unwatched`: the open pull requests not watched live;
/// `to_merge`: those that are the user's to merge.
pub fn pane_snapshot(
    root: &Path,
    cap: Option<CapLine>,
    unwatched: Vec<shuyi_crew_plan::UnwatchedPr>,
    to_merge: Vec<shuyi_crew_plan::MergePr>,
) -> Result<shuyi_crew_plan::Pane, String> {
    let store = Store::open(root)?;
    let events = store.events()?;
    let last = plan::last_plan(&store);
    let now = events.last().map_or(0, number);
    let course = crate::course::now(&events);
    let board = Board::read(&events, last.as_ref(), course.as_ref(), now);
    let items = board.items();
    let planned: Vec<String> = board.rows.keys().map(|k| (*k).to_owned()).collect();
    let (mut ids, branches) = crate::groups::known(&events, &planned);
    ids.extend(items.iter().map(|i| i.id.clone()));
    ids.sort();
    ids.dedup();

    // The run of the worktree this command runs in (ticket 0080): the open
    // run on its branch. A detached `HEAD` names none; a git failure is a
    // warning, as the snapshot still draws without it.
    let me = match crate::git::current_branch(root) {
        Ok(branch) => branch.and_then(|b| open_item(&open_starts(&events), &b).cloned()),
        Err(e) => {
            eprintln!("shuyi-crew: warning: the pane's `me` is left out: {e}");
            None
        }
    };
    let input = PaneInput {
        cap,
        goal: course.as_ref().and_then(|c| c.title.clone()),
        chats: course.as_ref().is_some_and(|c| c.chats),
        items,
        // No course, no piece on the board and no group (ticket 0110).
        grouping: if course.is_some() {
            crate::groups::in_force(&events)
        } else {
            shuyi_crew_plan::Grouping::default()
        },
        plan_age: last.as_ref().map(|p| now.saturating_sub(p.events)),
        ids,
        branches,
        me,
        conductor: crate::scope::conductor(&store),
        threads: crate::work::talks(&store, &events),
        unwatched,
        to_merge,
    };
    Ok(shuyi_crew_plan::pane(&input))
}

/// What the store says of the pane's items (ticket 0045).
struct Board<'a> {
    /// The items, in the board's order: the course's, and none without a
    /// course in force (ticket 0110).
    order: Vec<String>,
    /// Each item's row in the last plan.
    rows: BTreeMap<&'a str, &'a plan::PlanRow>,
    /// The items with a run open.
    open: BTreeSet<&'a str>,
    /// Each open run's session (ticket 0086): the journal's handle for its
    /// start, and whether a worker is on it now (ticket 0186).
    sessions: BTreeMap<&'a str, (Option<String>, bool)>,
    /// The items whose open run's worker asks the user and waits (ticket
    /// 0089).
    asking: BTreeSet<&'a str>,
    /// The items whose open run is paused, each with why, if said (ticket
    /// 0130).
    paused: BTreeMap<&'a str, Option<&'a str>>,
    /// The items landed in this stretch of work.
    landed: BTreeSet<&'a str>,
    /// The items whose last checks failed.
    failing: BTreeSet<String>,
    /// The items a blocking problem holds.
    problems: BTreeSet<String>,
    /// The items whose run's claim was refused, the refusal open.
    refused: BTreeSet<&'a String>,
    /// The previews of its items for the user's sign-off (ticket 0166).
    previews: BTreeMap<String, shuyi_crew_plan::Preview>,
    /// Every title the last plan saw.
    titles: BTreeMap<String, String>,
}

impl<'a> Board<'a> {
    /// Reads the board from `events`, the last plan `last`, the course
    /// `course`, the journal's last event `now`.
    fn read(
        events: &'a [Event],
        last: Option<&'a plan::PanePlan>,
        course: Option<&crate::course::Now>,
        now: u64,
    ) -> Self {
        // The course's landings, those after its first event; with no
        // course in force the board holds no item (ticket 0110), so none.
        let window = course.map_or(now, |c| course_start(events, number_of(&c.id)));
        let landed: BTreeSet<&str> = events
            .iter()
            .filter(|e| number(e) > window)
            .filter_map(|e| match &e.kind {
                Kind::Finish { item, outcome, .. } if outcome == "landed" => Some(item.as_str()),
                Kind::LandLock {
                    item, action, why, ..
                } if action == "release" && (why == "landed" || why == "merged") => {
                    Some(item.as_str())
                }
                _ => None,
            })
            .collect();
        let starts = open_starts(events);
        let open: BTreeSet<&str> = starts
            .iter()
            .filter_map(|s| match &s.kind {
                Kind::Start {
                    item, parent: None, ..
                } => Some(item.as_str()),
                _ => None,
            })
            .collect();
        let sessions: BTreeMap<&str, (Option<String>, bool)> = starts
            .iter()
            .filter_map(|s| match &s.kind {
                Kind::Start {
                    item, parent: None, ..
                } => Some((item.as_str(), (session_of(events, s), live(events, s)))),
                _ => None,
            })
            .collect();
        let asking: BTreeSet<&str> = starts
            .iter()
            .filter(|s| asking(events, s))
            .filter_map(|s| match &s.kind {
                Kind::Start {
                    item, parent: None, ..
                } => Some(item.as_str()),
                _ => None,
            })
            .collect();
        let paused: BTreeMap<&str, Option<&str>> = starts
            .iter()
            .filter_map(|s| match &s.kind {
                Kind::Start {
                    item, parent: None, ..
                } => Some((item.as_str(), paused_why(paused(events, s)?))),
                _ => None,
            })
            .collect();
        let rows: BTreeMap<&str, &plan::PlanRow> = last
            .iter()
            .flat_map(|p| &p.items)
            .map(|r| (r.id.as_str(), r))
            .collect();
        // The studio is the conductor's view (ticket 0110): the board holds
        // the course's items only, and with no course in force none, however
        // many runs the journal holds open.
        let order: Vec<String> = course.map_or_else(Vec::new, |c| c.items.clone());
        Self {
            order,
            rows,
            open,
            sessions,
            asking,
            paused,
            landed,
            failing: failing_checks(events).into_iter().map(|c| c.item).collect(),
            problems: crate::problem::open_problems(events)
                .into_iter()
                .filter_map(|e| match &e.kind {
                    Kind::Problem {
                        item,
                        blocking: true,
                        ..
                    } => Some(item.clone()),
                    _ => None,
                })
                .collect(),
            refused: open_refusals(events)
                .into_iter()
                .filter_map(|e| open_item(&starts, e.branch.as_deref()?))
                .collect(),
            previews: crate::preview::shown(events),
            titles: last.map_or_else(BTreeMap::new, |p| p.titles.clone()),
        }
    }

    /// The board's items, each with what the store says of it.
    fn items(&self) -> Vec<PaneItem> {
        self.order
            .iter()
            .map(|id| {
                let row = self.rows.get(id.as_str());
                let (session, live) = self.sessions.get(id.as_str()).cloned().unwrap_or_default();
                PaneItem {
                    id: id.clone(),
                    title: row
                        .and_then(|r| r.title.clone())
                        .or_else(|| self.titles.get(id).cloned()),
                    signals: Signals {
                        row: row.and_then(|r| plan_row(r)),
                        open: self.open.contains(id.as_str()),
                        live,
                        landed: self.landed.contains(id.as_str()),
                        failing_check: self.failing.contains(id),
                        blocking_problem: self.problems.contains(id),
                        refused_claim: self.refused.contains(id),
                        question: self.asking.contains(id.as_str()),
                        paused: self.paused.contains_key(id.as_str()),
                        shown: self.previews.get(id).map(|p| p.state),
                    },
                    preview: self.previews.get(id).cloned(),
                    paused_why: self
                        .paused
                        .get(id.as_str())
                        .copied()
                        .flatten()
                        .map(str::to_owned),
                    session,
                }
            })
            .collect()
    }
}

/// The planner's row of a last plan's item.
fn plan_row(row: &plan::PlanRow) -> Option<shuyi_crew_plan::Row> {
    match row.row.as_str() {
        "run" => Some(shuyi_crew_plan::Row::Run),
        "speculative" => Some(shuyi_crew_plan::Row::Speculative),
        "held" => Some(shuyi_crew_plan::Row::Held(shuyi_crew_plan::plain::code_of(
            row.code.as_deref()?,
        )?)),
        _ => None,
    }
}

/// `E<n>`'s `n`.
/// The number of the event that set the course in force, whose `course`
/// event is number `last`: the first `course` event since the last
/// `course-ended` before it, as a re-set (a ticket joining it mid-run)
/// writes another `course` event and keeps its landings (ticket 0156).
fn course_start(events: &[Event], last: u64) -> u64 {
    let mut start = None;
    for e in events.iter().take_while(|e| number(e) <= last) {
        match e.kind {
            Kind::CourseEnded {} => start = None,
            Kind::Course { .. } => start = start.or(Some(number(e))),
            _ => {}
        }
    }
    start.unwrap_or(last)
}

fn number_of(id: &str) -> u64 {
    id.trim_start_matches('E').parse().unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A status with one running row: a branch's, open start or not.
    fn one_running_row() -> Status {
        let input = StatusInput {
            running: vec![RunningIn {
                item: "branch:b".to_owned(),
                branch: "b".to_owned(),
                claimed: vec!["path:a.rs".to_owned()],
                last: Some(2),
            }],
            events: 2,
            ..StatusInput::default()
        };
        shuyi_crew_plan::status(&input, BUDGET)
    }

    #[test]
    fn the_clocks_reserve_holds_a_run_line_only_for_an_open_run() {
        let s = one_running_row();
        // A branch holding claims alone: a running row, but no run.
        let claims_only = Clock::widest(&s, false);
        assert!(claims_only.run.is_none());
        assert!(!claims_only.text().contains("the run began"));
        assert_eq!(claims_only.rows.len(), 1);
        // An open start: the run line is reserved, and it is no shorter
        // than a real one.
        let open = Clock::widest(&s, true);
        assert!(open.text().contains("the run began"));
        let at = BTreeMap::from([(1, 0), (2, 10)]);
        for watched in [None, Some(1_765_707_000)] {
            let real = Clock::of(&s, &at, Some(1), watched, 1_765_707_723);
            assert!(real.text().len() <= open.text().len());
            let real = Clock::of(&s, &at, None, watched, 1_765_707_723);
            assert!(real.text().len() <= claims_only.text().len());
            let json = |c: &Clock| serde_json::to_string(c).unwrap_or_default().len();
            assert!(json(&real) <= json(&claims_only));
        }
    }

    // Ticket 0017: a watcher that died is seen: the clock says how long
    // since its last pass here, or that none has passed.
    #[test]
    fn the_clock_says_how_long_since_the_watchers_last_pass() {
        let s = one_running_row();
        let at = BTreeMap::new();
        let none = Clock::of(&s, &at, None, None, 10_000).text();
        assert!(none.contains("no watcher has passed here"), "{none}");
        let old = Clock::of(&s, &at, None, Some(2_500), 10_000);
        assert!(
            old.text()
                .contains("the watcher's last pass was 2h05m ago (store:watch.pass)"),
            "{}",
            old.text()
        );
        assert_eq!(old.watch.map(|w| w.seconds), Some(7_500));
    }

    #[test]
    fn times_read_as_a_person_writes_them() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(1_765_707_723), "2025-12-14T10:22:03Z");
        assert_eq!(utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(span(45), "45s");
        assert_eq!(span(303), "5m03s");
        assert_eq!(span(7_500), "2h05m");
        assert_eq!(span(273_600), "3d04h");
    }

    #[test]
    fn the_arguments_are_checked() {
        let a = parse(&["--json", "--budget", "100", "--since", "sha256:x"])
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            a,
            Args {
                json: true,
                budget: 100,
                since: Some("sha256:x".to_owned()),
                agents: None,
                usage: None,
                pane: false,
                whole: false,
            }
        );
        assert!(parse(&["--budget", "0"]).is_err());
        // The conductor's prose (ticket 0122); `--whole` is the mod's JSON.
        assert!(parse(&["--pane"]).is_ok_and(|a| a.pane && !a.json));
        assert!(parse(&["--pane", "--whole"]).is_err());
        assert!(parse(&["--pane", "--json", "--whole"]).is_ok_and(|a| a.whole));
        assert!(parse(&["--pane", "--json", "--budget", "9"]).is_err());
        assert!(parse(&["--pane", "--json", "--since", "d"]).is_ok_and(|a| a.pane));
        assert!(parse(&["--frob"]).is_err());
    }

    fn step(id: u64, item: &str, ok: bool) -> Event {
        Event {
            v: 1,
            id: format!("E{id}"),
            at: id,
            branch: None,
            head: None,
            kind: Kind::LandStep {
                item: item.to_owned(),
                step: "checks".to_owned(),
                ok,
                code: (!ok).then_some(1),
                log: None,
                commit: None,
                paths: vec![],
                ms: None,
            },
        }
    }

    fn on(mut e: Event, branch: &str) -> Event {
        e.branch = Some(branch.to_owned());
        e
    }

    fn event(id: u64, kind: Kind) -> Event {
        Event {
            kind,
            ..step(id, "x", true)
        }
    }

    #[test]
    fn a_late_finish_of_an_earlier_run_keeps_a_successors_failed_check() {
        let start = |id, b: &str| {
            let kind = Kind::Start {
                item: "a".to_owned(),
                worktree: "w".to_owned(),
                session: None,
                parent: None,
                harness: None,
                effort: None,
                model: None,
                agents: None,
                scored_against: Vec::new(),
            };
            on(event(id, kind), b)
        };
        let finish = |id, start: &str| {
            let kind = Kind::Finish {
                item: "a".to_owned(),
                outcome: "landed".to_owned(),
                start: Some(start.to_owned()),
                why: None,
                waits: None,
            };
            on(event(id, kind), "main")
        };
        let swept = Kind::OutcomeUnknown {
            item: "a".to_owned(),
            start: "E1".to_owned(),
            why: "gone".to_owned(),
        };
        // b1's run is swept, a successor starts on b2 and fails its
        // checks, then the earlier run's late outcome arrives.
        let events = [
            start(1, "b1"),
            event(2, swept),
            start(3, "b2"),
            on(step(4, "a", false), "b2"),
            finish(5, "E1"),
        ];
        let failing: Vec<u64> = failing_checks(&events).iter().map(|c| c.event).collect();
        assert_eq!(failing, [4]);
        // The successor's own finish clears it.
        let mut ended = events.to_vec();
        ended.push(finish(6, "E3"));
        assert_eq!(failing_checks(&ended), Vec::<CheckIn>::new());
    }

    fn start_on(id: u64, b: &str) -> Event {
        let kind = Kind::Start {
            item: "a".to_owned(),
            worktree: "w".to_owned(),
            session: None,
            parent: None,
            harness: None,
            effort: None,
            model: None,
            agents: None,
            scored_against: Vec::new(),
        };
        on(event(id, kind), b)
    }

    fn finish_of(id: u64, start: Option<&str>, b: &str) -> Event {
        let kind = Kind::Finish {
            item: "a".to_owned(),
            outcome: "landed".to_owned(),
            start: start.map(str::to_owned),
            why: None,
            waits: None,
        };
        on(event(id, kind), b)
    }

    fn failing(events: &[Event]) -> Vec<u64> {
        failing_checks(events).iter().map(|c| c.event).collect()
    }

    #[test]
    fn a_legacy_runs_finish_by_any_of_its_starts_clears_its_check() {
        // Two starts of one run, from before 0014: a finish naming the
        // first ends the run, and the check after the second with it.
        let events = [
            start_on(1, "b"),
            start_on(2, "b"),
            on(step(3, "a", false), "b"),
            finish_of(4, Some("E1"), "main"),
        ];
        assert_eq!(failing(&events), Vec::<u64>::new());
        // So does a finish naming no start, from its own branch.
        let events = [
            start_on(1, "b"),
            start_on(2, "b"),
            on(step(3, "a", false), "b"),
            finish_of(4, None, "b"),
        ];
        assert_eq!(failing(&events), Vec::<u64>::new());
    }

    #[test]
    fn a_partly_swept_legacy_run_keeps_its_check_until_its_last_start_ends() {
        let swept = |id, start: &str| {
            let kind = Kind::OutcomeUnknown {
                item: "a".to_owned(),
                start: start.to_owned(),
                why: "gone".to_owned(),
            };
            event(id, kind)
        };
        // E1 and E2 are one run; a sweep closes E1 alone, so the run is
        // still open on `b` when its check fails, and that check is its.
        let events = [
            start_on(1, "b"),
            start_on(2, "b"),
            swept(3, "E1"),
            on(step(4, "a", false), "b"),
        ];
        assert_eq!(failing(&events), [4]);
        // The finish of E2 ends the run, and clears its check.
        let mut finished = events.to_vec();
        finished.push(finish_of(5, Some("E2"), "main"));
        assert_eq!(failing(&finished), Vec::<u64>::new());
        // So does the sweep of its last start.
        let mut swept_all = events.to_vec();
        swept_all.push(swept(5, "E2"));
        assert_eq!(failing(&swept_all), Vec::<u64>::new());
    }

    #[test]
    fn a_check_with_no_open_run_ends_with_a_later_run_not_an_earlier_one() {
        // A landing after its run closed: the next run's end clears it.
        let events = [
            start_on(1, "b"),
            finish_of(2, Some("E1"), "b"),
            on(step(3, "a", false), "b"),
            start_on(4, "c"),
            finish_of(5, Some("E4"), "c"),
        ];
        assert_eq!(failing(&events), Vec::<u64>::new());
        // A landing on a branch never started, after a run was swept: the
        // swept run's late finish keeps it.
        let swept = Kind::OutcomeUnknown {
            item: "a".to_owned(),
            start: "E1".to_owned(),
            why: "gone".to_owned(),
        };
        let events = [
            start_on(1, "b"),
            event(2, swept),
            on(step(3, "a", false), "c"),
            finish_of(4, Some("E1"), "main"),
        ];
        assert_eq!(failing(&events), [3]);
    }

    #[test]
    fn a_failing_check_shows_until_it_passes_or_its_item_ends() {
        let finish = Event {
            kind: Kind::Finish {
                item: "b".to_owned(),
                outcome: "abandoned".to_owned(),
                start: None,
                why: None,
                waits: None,
            },
            ..step(4, "b", true)
        };
        let events = [
            step(1, "a", false),
            step(2, "b", false),
            step(3, "c", false),
            finish,
            step(5, "c", true),
        ];
        let checks = failing_checks(&events);
        assert_eq!(checks.len(), 1);
        assert_eq!((checks[0].item.as_str(), checks[0].event), ("a", 1));
    }

    // Ticket 0156: a course re-set (a ticket joining it mid-run) writes
    // another `course` event; the items landed before it still count.
    #[test]
    fn a_course_counts_its_landings_before_and_after_a_re_set() {
        let set = |id| {
            let kind = Kind::Course {
                goal: "g".to_owned(),
                items: vec!["a".to_owned(), "b".to_owned(), "c".to_owned()],
                fill: false,
                title: None,
                groups: Vec::new(),
                outside: Vec::new(),
                worktree: None,
                agents: None,
                harness: None,
                chats: false,
                milestones: None,
            };
            event(id, kind)
        };
        let landed = |id, item: &str| {
            let kind = Kind::Finish {
                item: item.to_owned(),
                outcome: "landed".to_owned(),
                start: None,
                why: None,
                waits: None,
            };
            event(id, kind)
        };
        let events = [
            landed(1, "c"),
            set(2),
            landed(3, "a"),
            set(4),
            landed(5, "b"),
            event(6, Kind::CourseEnded {}),
            set(7),
            set(8),
        ];
        assert_eq!(course_start(&events, 4), 2);
        assert_eq!(course_start(&events, 8), 7);
        let now = crate::course::Now {
            agents: None,
            harness: None,
            chats: false,
            milestones: None,
            id: "E4".to_owned(),
            goal: "g".to_owned(),
            items: vec!["a".to_owned(), "b".to_owned(), "c".to_owned()],
            fill: false,
            title: None,
            groups: Vec::new(),
            outside: Vec::new(),
            worktree: None,
            branches: Vec::new(),
            generations: BTreeMap::new(),
        };
        let board = Board::read(&events[..5], None, Some(&now), 5);
        // Both landed in the course count; the one before it began doesn't.
        assert_eq!(board.landed, BTreeSet::from(["a", "b"]));
    }
}
