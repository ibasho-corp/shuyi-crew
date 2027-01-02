//! Shuyi Studio's pane (ticket 0045): `shuyi-crew status --pane --json`,
//! everything the pane draws in one store-only answer.
//!
//! The program reads the journal and the last plan written; this module
//! decides, with no I/O and no clock:
//!
//! - [`run_state`]: a run's state from what the store says of its item,
//!   paused before needs-you before snag before waiting before working
//!   before queued,
//!   working only with a live worker, a landed item with no run open
//!   landed;
//! - [`merge`]: the conductor's groups and lines in force, from the
//!   course's groups and each `groups` event after it;
//! - [`counts`]: each group's ready, running, waiting and landed items;
//! - [`window`]: where this stretch of work's landed items start;
//! - [`pane`]: the snapshot, every user string through
//!   [`check`](crate::plain::check) or left out.
//!
//! It adds no word of its own but "paused" (ticket 0130): a user reads the
//! conductor's line, an item's title, or nothing.

use alloc::borrow::ToOwned;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use serde::Serialize;

use crate::model::Code;
use crate::plain::{Known, check};
use crate::status::CapLine;

/// A run's state, as the pane colours it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum RunState {
    /// Its worker is at it.
    Working,
    /// It waits on the user: a decision, a setup, a sign-off, a question.
    NeedsYou,
    /// It waits on other work: a blocker, a claim, the cap, a score.
    Waiting,
    /// Something went wrong: a failing check, a blocking problem, too many
    /// failed attempts.
    Snag,
    /// It landed in this stretch of work.
    Landed,
    /// It is ready and the plan starts it.
    Queued,
}

/// An item's row in the last plan written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    /// To run.
    Run,
    /// To run as speculative.
    Speculative,
    /// Held, with its code.
    Held(Code),
}

/// How far the preview of a sign-off item is (ticket 0166).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PreviewState {
    /// The user can look at it now.
    Loaded,
    /// It is green, and another item's preview is before it.
    Waiting,
    /// It conflicts with the main branch, so nothing is shown.
    Conflict,
}

/// A sign-off item's preview, as the pane draws it (ticket 0166).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Preview {
    /// How far it is.
    pub state: PreviewState,
    /// Where to look: `null` when it is loaded in the pane itself, or when
    /// nothing is loaded.
    pub url: Option<String>,
}

/// What the store says of one item, for [`run_state`] and [`tally`].
#[expect(
    clippy::struct_excessive_bools,
    reason = "each is one independent fact the store reads; the state rule weighs them all"
)]
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Signals {
    /// Its row in the last plan written, if it has one.
    pub row: Option<Row>,
    /// A run of it is open.
    pub open: bool,
    /// A worker is on that open run now (ticket 0186): its session hasn't
    /// ended, and it isn't a start `step` made that no worker's handle is
    /// on. False with no run open.
    pub live: bool,
    /// It landed in this stretch of work.
    pub landed: bool,
    /// Its last landing's checks failed, and its run hasn't ended since.
    pub failing_check: bool,
    /// A blocking problem holds it.
    pub blocking_problem: bool,
    /// A claim its run made was refused, and the refusal is open.
    pub refused_claim: bool,
    /// It waits on the user's answer to a question: its worker put one to
    /// the user in its own session (`journal ask`, ticket 0089), or one is
    /// posted for the user (3751's).
    pub question: bool,
    /// The user paused its open run (ticket 0130).
    pub paused: bool,
    /// Its preview for the user's sign-off, if it has one (ticket 0166).
    pub shown: Option<PreviewState>,
}

/// The state of the item `s` says, `None` when nothing places it.
///
/// Landed when it landed in this stretch and no run of it is open; waiting
/// while its open run is paused, whatever else it waits for (ticket 0130),
/// as the user said to leave it; else the first of needs-you (a question, a hold for the user, a loaded
/// preview, ticket 0166), snag (a failing check, a blocking problem, a
/// preview that conflicts, a `failed` or `problem` hold), waiting (a
/// refused claim, a preview behind another's, any other hold), working (a live worker on
/// its open run) and queued (to run, or to run as speculative, with no run
/// open); with none of these, waiting. So an open run with no live worker
/// waits, and a run is working only with one (ticket 0186). A hold is the
/// last plan's word: with a worker on the run since, it isn't read, and
/// what holds that run comes from the journal's facts alone.
pub fn run_state(s: &Signals) -> Option<RunState> {
    if s.landed && !s.open {
        return Some(RunState::Landed);
    }
    if is_paused(*s) {
        return Some(RunState::Waiting);
    }
    let held = match s.row {
        Some(Row::Held(code)) if !at_work(*s) => Some(code),
        _ => None,
    };
    let needs_you = s.question
        || s.shown == Some(PreviewState::Loaded)
        || matches!(held, Some(Code::Human | Code::Question));
    let snag = s.failing_check
        || s.blocking_problem
        || s.shown == Some(PreviewState::Conflict)
        || matches!(held, Some(Code::Failed | Code::Problem));
    let waiting = s.refused_claim || s.shown == Some(PreviewState::Waiting) || held.is_some();
    let queued = !s.open && matches!(s.row, Some(Row::Run | Row::Speculative));
    [
        (needs_you, RunState::NeedsYou),
        (snag, RunState::Snag),
        (waiting, RunState::Waiting),
        (at_work(*s), RunState::Working),
        (queued, RunState::Queued),
        // An item of the course nothing else places (the last plan has no
        // row for it, from a checkout without its ticket) waits in its
        // group rather than leave it (ticket 0156).
        (true, RunState::Waiting),
    ]
    .into_iter()
    .find_map(|(yes, state)| yes.then_some(state))
}

/// Where an item counts in its group.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tally {
    /// Queued in the last plan.
    Ready,
    /// A live worker is on its open run.
    Running,
    /// Held in the last plan, or its open run has no live worker.
    Waiting,
    /// Landed in this stretch.
    Landed,
}

/// Where the item `s` says counts: landed with no run open, running with a
/// live worker, waiting on a run with none (ticket 0186) or on a paused one
/// (ticket 0130), queued in the
/// last plan, or held there; `None` when none. So a group's items are its
/// workers at desks, what comes next (ready and waiting) and its landed.
pub fn tally(s: &Signals) -> Option<Tally> {
    if s.landed && !s.open {
        return Some(Tally::Landed);
    }
    if s.open {
        return Some(if s.live && !s.paused {
            Tally::Running
        } else {
            Tally::Waiting
        });
    }
    match s.row {
        Some(Row::Run | Row::Speculative) => Some(Tally::Ready),
        // No row: it waits, as its run does (ticket 0156).
        Some(Row::Held(_)) | None => Some(Tally::Waiting),
    }
}

/// A group in force: its name, its items, and the conductor's line for it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Group {
    /// Its name, in the user's words.
    pub name: String,
    /// Its items.
    pub items: Vec<String>,
    /// The conductor's line for it, if any.
    pub line: Option<String>,
    /// Its place by when it was first named (ticket 0281), which no new
    /// order changes: the pane colours it by that.
    pub named: u32,
}

/// What a line or a mark is for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LineFor {
    /// A group, by name.
    Group(String),
    /// An item, by id.
    Item(String),
}

/// One `groups` event: the groups it gives and the lines it writes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    /// Each group it gives, with its items: none removes the group.
    pub groups: Vec<(String, Vec<String>)>,
    /// Each line it writes: `None` clears it.
    pub lines: Vec<(LineFor, Option<String>)>,
}

/// One `course-ordered` event (ticket 0281).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Reorder {
    /// The groups that go first, in order; the others follow as they were.
    pub order: Vec<String>,
    /// What is marked next, in order, ahead of the marks in force.
    pub next: Vec<LineFor>,
    /// What is marked no more.
    pub not_next: Vec<LineFor>,
}

/// An item or a group marked next (ticket 0281).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Mark {
    /// What the user named.
    pub of: LineFor,
    /// The items it marks: a group's are those it held when it was marked,
    /// less each that left it since, which no return marks again.
    pub items: Vec<String>,
}

/// The groups and lines in force.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Grouping {
    /// The groups, in the course's order of priority: the one they were
    /// first named in, until a [`Reorder`].
    pub groups: Vec<Group>,
    /// Each item's line.
    pub lines: BTreeMap<String, String>,
    /// What is marked next, the first first (ticket 0281).
    pub next: Vec<Mark>,
    /// Each group's [`Group::named`], one removed since included.
    named: BTreeMap<String, u32>,
    /// The next one's.
    count: u32,
}

impl Grouping {
    /// The group `item` is in, if any.
    pub fn group_of(&self, item: &str) -> Option<&Group> {
        self.groups
            .iter()
            .find(|g| g.items.iter().any(|i| i == item))
    }

    /// The conductor's line for `item`: its own, else its group's.
    pub fn line_of(&self, item: &str) -> Option<&str> {
        self.lines
            .get(item)
            .map(String::as_str)
            .or_else(|| self.group_of(item).and_then(|g| g.line.as_deref()))
    }

    /// Applies `change`: a group given replaces that group's items (an
    /// item is in one group, so naming it in another moves it), a group
    /// given with no items is removed with its line, and a line replaces
    /// that group's or item's line, `None` clearing it. A line for a group
    /// not in force is passed over. A new group goes last, but one with all
    /// the items of a group the same change removes, a rename, takes its
    /// place and its mark (ticket 0281).
    pub fn apply(&mut self, change: &Change) {
        self.rename(change);
        for (name, items) in &change.groups {
            let mut seen = BTreeSet::new();
            let items: Vec<String> = items
                .iter()
                .filter(|i| seen.insert(i.as_str()))
                .cloned()
                .collect();
            for g in self.groups.iter_mut().filter(|g| g.name != *name) {
                g.items.retain(|i| !items.contains(i));
            }
            let at = self.groups.iter().position(|g| g.name == *name);
            match (at, items.is_empty()) {
                (Some(at), true) => {
                    self.groups.remove(at);
                    self.next.retain(|m| m.of != LineFor::Group(name.clone()));
                }
                (Some(at), false) => self.groups[at].items = items,
                (None, true) => {}
                (None, false) => {
                    let named = *self.named.entry(name.clone()).or_insert_with(|| {
                        self.count += 1;
                        self.count - 1
                    });
                    self.groups.push(Group {
                        name: name.clone(),
                        items,
                        line: None,
                        named,
                    });
                }
            }
        }
        for mark in &mut self.next {
            let LineFor::Group(name) = &mark.of else {
                continue;
            };
            if let Some(g) = self.groups.iter().find(|g| g.name == *name) {
                mark.items.retain(|i| g.items.contains(i));
            }
        }
        for (target, line) in &change.lines {
            match target {
                LineFor::Group(name) => {
                    if let Some(g) = self.groups.iter_mut().find(|g| g.name == *name) {
                        g.line.clone_from(line);
                    }
                }
                LineFor::Item(item) => match line {
                    Some(line) => {
                        self.lines.insert(item.clone(), line.clone());
                    }
                    None => {
                        self.lines.remove(item);
                    }
                },
            }
        }
    }
}

impl Grouping {
    /// Gives each group `change` renames its new name, before its items.
    fn rename(&mut self, change: &Change) {
        for (new, items) in &change.groups {
            if items.is_empty() || self.groups.iter().any(|g| g.name == *new) {
                continue;
            }
            let gone = |g: &&mut Group| {
                !g.items.is_empty()
                    && g.items.iter().all(|i| items.contains(i))
                    && change
                        .groups
                        .iter()
                        .any(|(name, items)| *name == g.name && items.is_empty())
            };
            let Some(g) = self.groups.iter_mut().find(gone) else {
                continue;
            };
            let old = core::mem::replace(&mut g.name, new.clone());
            g.line = None;
            self.named.remove(&old);
            self.named.insert(new.clone(), g.named);
            for mark in &mut self.next {
                if mark.of == LineFor::Group(old.clone()) {
                    mark.of = LineFor::Group(new.clone());
                }
            }
        }
    }

    /// Applies `reorder` (ticket 0281): the last call's marks go first. A
    /// group not in force is passed over.
    pub fn reorder(&mut self, reorder: &Reorder) {
        let turn = |name: &str| {
            let at = reorder.order.iter().position(|n| n == name);
            at.unwrap_or(reorder.order.len())
        };
        self.groups.sort_by_key(|g| turn(&g.name));
        let mut next: Vec<Mark> = Vec::new();
        for of in &reorder.next {
            let items = match of {
                LineFor::Item(item) => alloc::vec![item.clone()],
                LineFor::Group(name) => match self.groups.iter().find(|g| g.name == *name) {
                    Some(g) => g.items.clone(),
                    None => continue,
                },
            };
            if !next.iter().any(|m| m.of == *of) {
                next.push(Mark {
                    of: of.clone(),
                    items,
                });
            }
        }
        let again: Vec<LineFor> = next.iter().map(|m| m.of.clone()).collect();
        self.next
            .retain(|m| !again.contains(&m.of) && !reorder.not_next.contains(&m.of));
        next.append(&mut self.next);
        self.next = next;
    }

    /// Ends each mark all of whose items are `landed`.
    pub fn end_marks(&mut self, landed: impl Fn(&str) -> bool) {
        self.next.retain(|m| m.items.iter().any(|i| !landed(i)));
    }
}

/// The groups and lines in force: the course's groups (`start`, with no
/// lines), then each change in order.
pub fn merge(start: &[(String, Vec<String>)], changes: &[Change]) -> Grouping {
    let mut grouping = Grouping::default();
    grouping.apply(&Change {
        groups: start.to_vec(),
        lines: Vec::new(),
    });
    for change in changes {
        grouping.apply(change);
    }
    grouping
}

/// A group's counts, as the pane's "up next" draws them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct GroupCount {
    /// Its name: `null` for the items in no group.
    pub name: Option<String>,
    /// Its items queued in the last plan.
    pub ready: u32,
    /// Its items with a live worker.
    pub running: u32,
    /// Its items held in the last plan, or whose open run has no live
    /// worker or is paused.
    pub waiting: u32,
    /// Its items landed in this stretch.
    pub landed: u32,
    /// The conductor's line for it, or `null`.
    pub line: Option<String>,
    /// Its place by when it was first named, which no new order changes
    /// (ticket 0281): `null` for the items in no group.
    pub named: Option<u32>,
}

impl GroupCount {
    fn add(&mut self, tally: Option<Tally>) {
        let slot = match tally {
            Some(Tally::Ready) => &mut self.ready,
            Some(Tally::Running) => &mut self.running,
            Some(Tally::Waiting) => &mut self.waiting,
            Some(Tally::Landed) => &mut self.landed,
            None => return,
        };
        *slot = slot.saturating_add(1);
    }
}

/// Each group's counts of `items` (the course's, each with its tally), in
/// the groups' order, then the items in no group under `name: null`,
/// when one of `items` is in none.
pub fn counts(grouping: &Grouping, items: &[(String, Option<Tally>)]) -> Vec<GroupCount> {
    let mut out: Vec<GroupCount> = grouping
        .groups
        .iter()
        .map(|g| GroupCount {
            name: Some(g.name.clone()),
            line: g.line.clone(),
            named: Some(g.named),
            ..GroupCount::default()
        })
        .collect();
    let mut none: Option<GroupCount> = None;
    for (item, tally) in items {
        let at = grouping
            .groups
            .iter()
            .position(|g| g.items.iter().any(|i| i == item));
        match at {
            Some(at) => out[at].add(*tally),
            None => none.get_or_insert_with(GroupCount::default).add(*tally),
        }
    }
    out.extend(none);
    out
}

/// The last plan written, as [`window`] reads it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LastPlan {
    /// Its landed window's first event: items landed after it count.
    pub window: u64,
    /// Whether it queued an item (to run, or to run as speculative).
    pub queued: bool,
}

/// The landed window of a plan written now, `events` the journal's last
/// event's number: it starts a new one (at `events`) when it is the first
/// written, or when it is written from idle (no run open, and the last
/// plan queued nothing) and queues work; else it keeps the last one's.
/// So a stretch of work's landed items stay counted while it ends, and
/// the next stretch starts from none.
pub fn window(last: Option<LastPlan>, open: bool, queues: bool, events: u64) -> u64 {
    match last {
        None => events,
        Some(last) if !open && !last.queued && queues => events,
        Some(last) => last.window,
    }
}

/// One item on the pane's board, as the program read it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaneItem {
    /// Its id.
    pub id: String,
    /// Its title, as the project lists it.
    pub title: Option<String>,
    /// What the store says of it.
    pub signals: Signals,
    /// The handle the journal holds for its open start (ticket 0086): a
    /// successor's when one came, else the start's own; `None` without one.
    pub session: Option<String>,
    /// Why its run is paused (ticket 0130), as the user put it; `None` for
    /// one that isn't, or that didn't say.
    pub paused_why: Option<String>,
    /// Its preview for the user's sign-off, if it has one (ticket 0166).
    pub preview: Option<Preview>,
}

/// What the program read, for [`pane`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaneInput {
    /// The run's cap, if measured.
    pub cap: Option<CapLine>,
    /// The course's title in the user's words, if a course is in force.
    pub goal: Option<String>,
    /// Whether the course's workers are chats of their own (ticket 0244).
    pub chats: bool,
    /// The board's items: the course's, and none without a course in force
    /// (ticket 0110).
    pub items: Vec<PaneItem>,
    /// The groups and lines in force.
    pub grouping: Grouping,
    /// The journal events since the last plan written, if one was.
    pub plan_age: Option<u64>,
    /// The ids and branches a user string is checked against.
    pub ids: Vec<String>,
    /// The run branches.
    pub branches: Vec<String>,
    /// The item of the open run on the branch of the worktree the command
    /// runs in (ticket 0080), if one is.
    pub me: Option<String>,
    /// The harness's id of the session that conducts (ticket 0262), if one
    /// is noted.
    pub conductor: Option<String>,
    /// The pairs of live runs with unread messages (ticket 0167).
    pub threads: Vec<Thread>,
    /// The course's open pull requests that aren't watched live (ticket 0257).
    pub unwatched: Vec<UnwatchedPr>,
    /// The course's open pull requests that are ready and the user's to
    /// merge (ticket 0304).
    pub to_merge: Vec<MergePr>,
}

/// An open pull request that is ready and the user's to merge (ticket 0304).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MergePr {
    /// Its number.
    pub number: u64,
    /// Its title, `null` when there is none or it isn't plain.
    pub title: Option<String>,
    /// Its address, on the repository's own host; `null` where it has none.
    pub url: Option<String>,
    /// Why `land` doesn't merge it.
    pub why: String,
}

/// An open pull request of the course that isn't watched live (ticket 0257).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct UnwatchedPr {
    /// Its number, `null` where nothing said it yet.
    pub number: Option<u64>,
    /// Its title, `null` when there is none or it isn't plain.
    pub title: Option<String>,
    /// Why it isn't.
    pub why: String,
    /// Since when, in seconds since the epoch, where that is known (ticket
    /// 0260).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
}

/// One run on the board.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct PaneRun {
    /// Its item: a key, never drawn.
    pub item: String,
    /// Its title, `null` when the project gives none or it isn't plain.
    pub title: Option<String>,
    /// Its group, `null` when it is in none.
    pub group: Option<String>,
    /// Its state.
    pub state: RunState,
    /// "paused", with why when that is plain, while its run is paused
    /// (ticket 0130); else the conductor's line for it, else its group's,
    /// else `null`.
    pub reason: Option<String>,
    /// The review it waits for (0054's): `null` until 0054.
    pub review: Option<String>,
    /// The session working it (ticket 0086): the journal's handle for its
    /// open start, the id the harness opens it by. A key, never drawn;
    /// `null` with no handle, and whenever `at_work` is false.
    pub session: Option<String>,
    /// Whether a worker is at work on it (tickets 0089, 0186): a run of it
    /// is open, not idle, and not one `step` started whose worker's handle
    /// was never recorded. A run with none draws as an empty desk, and is
    /// never `working`. Not `session` alone: a session the user started
    /// that passed no `--own` is at work with no handle.
    pub at_work: bool,
    /// Its preview for the user's sign-off (ticket 0166); left out when it
    /// has none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub preview: Option<Preview>,
}

/// A mark on the pane (ticket 0281): `{"item": …}` or `{"group": …}`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum NextMark {
    /// An item: a key, never drawn.
    Item(String),
    /// A group, by name.
    Group(String),
}

/// Two runs that talk, and the unread messages between them (tickets
/// 3730, 0167): a pair with none is no thread.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Thread {
    /// The two runs' items, in order.
    pub runs: [String; 2],
    /// The messages of one that the other hasn't read, both ways.
    pub unread: u32,
}

/// The pull requests waiting for the user's review (0054's).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Reviews {
    /// Held for a sign-off.
    pub waiting: u32,
    /// Landed, in the course's end review.
    pub batch: u32,
}

/// The snapshot, before its schema, digest and usage window.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Pane {
    /// The run's cap and what bound it.
    pub cap: Option<CapLine>,
    /// The course's title in the user's words, `null` without one.
    pub goal: Option<String>,
    /// Whether the course's workers are chats of their own (ticket 0244);
    /// left out when they aren't.
    #[serde(skip_serializing_if = "core::ops::Not::not")]
    pub chats: bool,
    /// How much the user is asked (3710's `direction`): `null` until 3710.
    pub level: Option<String>,
    /// The board's runs.
    pub runs: Vec<PaneRun>,
    /// The threads, by their pairs' items.
    pub threads: Vec<Thread>,
    /// The questions waiting for the user (3751's, 0039's).
    pub questions: u32,
    /// The reviews waiting (0054's).
    pub reviews: Reviews,
    /// Each group's counts, in the course's order of priority.
    pub groups: Vec<GroupCount>,
    /// What is marked next and hasn't started, the first first (ticket
    /// 0281); left out when there is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub next: Vec<NextMark>,
    /// The journal events since the last plan written, `null` when none was.
    pub plan_age: Option<u64>,
    /// The `item` of the run of the worktree the command runs in (ticket
    /// 0080): a key, never drawn; `null` when no run on the board is its.
    pub me: Option<String>,
    /// The harness's id of the session that conducts (ticket 0262): a key,
    /// never drawn; `null` when none is noted.
    pub conductor: Option<String>,
    /// The open pull requests that aren't watched live, each with why
    /// (ticket 0257); left out when there is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unwatched: Vec<UnwatchedPr>,
    /// The open pull requests that are ready and the user's to merge (ticket
    /// 0304); left out when there is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub to_merge: Vec<MergePr>,
}

/// Whether a worker is at work on the item `s` says (tickets 0089, 0186):
/// the one fact the state, the counts and the drawing all read.
const fn at_work(s: Signals) -> bool {
    s.open && s.live
}

/// Whether the item `s` says has its open run paused (ticket 0130).
const fn is_paused(s: Signals) -> bool {
    s.open && s.paused
}

/// The session a run's worker can be opened by (ticket 0086): its open
/// start's handle, while a session is at work on it ([`at_work`]).
fn session(item: &PaneItem) -> Option<String> {
    item.session.clone().filter(|_| at_work(item.signals))
}

/// `title` without the ticket's number it starts with, as `[0042] ` or
/// `Ticket 0042: `; `None` where it starts with none.
fn unnumbered(title: &str) -> Option<&str> {
    let (head, rest) = match title.strip_prefix('[') {
        Some(inner) => inner.split_once(']')?,
        None => title.split_once(": ")?,
    };
    head.chars()
        .any(|c| c.is_ascii_digit())
        .then(|| rest.trim_start())
}

/// The snapshot of `input`. Every user string (the goal, a title, a
/// group's name or line, a reason) passes [`check`] against the input's
/// ids and branches, or is `null`. `me` names a run on the board, or is
/// `null`.
pub fn pane(input: &PaneInput) -> Pane {
    let known = Known {
        ids: &input.ids,
        branches: &input.branches,
    };
    let plain = |text: Option<&str>| -> Option<String> {
        text.filter(|t| !t.trim().is_empty() && check(t, known).is_ok())
            .map(ToOwned::to_owned)
    };
    let grouping = &input.grouping;
    let runs: Vec<PaneRun> = input
        .items
        .iter()
        .filter_map(|item| {
            let state = run_state(&item.signals)?;
            Some(PaneRun {
                state,
                item: item.id.clone(),
                title: plain(item.title.as_deref()),
                group: plain(grouping.group_of(&item.id).map(|g| g.name.as_str())),
                reason: if is_paused(item.signals) {
                    Some(
                        plain(item.paused_why.as_deref())
                            .map_or_else(|| "paused".to_owned(), |why| format!("paused: {why}")),
                    )
                } else {
                    plain(grouping.line_of(&item.id))
                },
                review: None,
                session: session(item),
                at_work: at_work(item.signals),
                preview: item.preview.clone(),
            })
        })
        .collect();
    let me = input
        .me
        .as_ref()
        .filter(|me| runs.iter().any(|r| r.item == **me))
        .cloned();
    let tallies: Vec<(String, Option<Tally>)> = input
        .items
        .iter()
        .map(|i| (i.id.clone(), tally(&i.signals)))
        .collect();
    let groups = counts(grouping, &tallies)
        .into_iter()
        .map(|mut g| {
            g.line = plain(g.line.as_deref());
            g
        })
        .filter(|g| g.name.is_none() || plain(g.name.as_deref()).is_some())
        .collect();
    let begun = |id: &String| {
        let item = input.items.iter().find(|i| i.id == *id);
        item.is_some_and(|i| i.signals.open || i.signals.landed)
    };
    let next = grouping
        .next
        .iter()
        .filter(|m| m.items.iter().any(|i| !begun(i)))
        .filter_map(|m| match &m.of {
            LineFor::Item(id) => Some(NextMark::Item(id.clone())),
            LineFor::Group(name) => plain(Some(name)).map(NextMark::Group),
        })
        .collect();
    Pane {
        next,
        cap: input.cap.clone(),
        goal: plain(input.goal.as_deref()),
        chats: input.chats,
        level: None,
        runs,
        threads: input.threads.clone(),
        questions: 0,
        reviews: Reviews::default(),
        groups,
        plan_age: input.plan_age,
        me,
        conductor: input.conductor.clone(),
        unwatched: input
            .unwatched
            .iter()
            .map(|pr| UnwatchedPr {
                title: plain(pr.title.as_deref()),
                ..pr.clone()
            })
            .collect(),
        to_merge: input
            .to_merge
            .iter()
            .map(|pr| MergePr {
                title: pr
                    .title
                    .as_deref()
                    .and_then(|t| plain(Some(t)).or_else(|| plain(unnumbered(t)))),
                ..pr.clone()
            })
            .collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;
    use alloc::vec;

    const fn signals(row: Option<Row>) -> Signals {
        Signals {
            row,
            open: false,
            live: false,
            landed: false,
            failing_check: false,
            blocking_problem: false,
            refused_claim: false,
            question: false,
            paused: false,
            shown: None,
        }
    }

    /// `row` and the facts `facts` names: `o` a run open with a live
    /// worker, `i` one open with none (idle, or never launched), `l` landed, `c` a
    /// failing check, `p` a blocking problem, `r` a refused claim, `q` a
    /// posted question, `z` a paused run, `L`, `W` and `C` a preview
    /// loaded, waiting and in conflict.
    fn with(row: Option<Row>, facts: &str) -> Signals {
        Signals {
            row,
            open: facts.contains(['o', 'i']),
            live: facts.contains('o'),
            landed: facts.contains('l'),
            failing_check: facts.contains('c'),
            blocking_problem: facts.contains('p'),
            refused_claim: facts.contains('r'),
            question: facts.contains('q'),
            paused: facts.contains('z'),
            shown: [
                ('L', PreviewState::Loaded),
                ('W', PreviewState::Waiting),
                ('C', PreviewState::Conflict),
            ]
            .into_iter()
            .find_map(|(c, state)| facts.contains(c).then_some(state)),
        }
    }

    /// The state rule's golden table: what the store says, and the state.
    fn state_table() -> Vec<(&'static str, Signals, Option<RunState>)> {
        use RunState::*;
        let held = |c| Some(Row::Held(c));
        vec![
            ("nothing: waits in its group", with(None, ""), Some(Waiting)),
            ("to run", with(Some(Row::Run), ""), Some(Queued)),
            (
                "speculative",
                with(Some(Row::Speculative), ""),
                Some(Queued),
            ),
            ("a run open", with(None, "o"), Some(Working)),
            ("a blocker", with(held(Code::Blocked), ""), Some(Waiting)),
            ("the cap", with(held(Code::Cap), ""), Some(Waiting)),
            ("hands-off", with(held(Code::HandsOff), ""), Some(Waiting)),
            ("parked", with(held(Code::Parked), ""), Some(Waiting)),
            ("a refused claim", with(None, "or"), Some(Waiting)),
            ("a decision", with(held(Code::Human), ""), Some(NeedsYou)),
            (
                "a blocking question",
                with(held(Code::Question), ""),
                Some(NeedsYou),
            ),
            (
                "a question asked or posted",
                with(None, "oq"),
                Some(NeedsYou),
            ),
            ("a paused run", with(None, "oz"), Some(Waiting)),
            (
                "a paused run, whatever else it says",
                with(None, "oqcpz"),
                Some(Waiting),
            ),
            ("a loaded preview", with(None, "iL"), Some(NeedsYou)),
            ("one behind another", with(None, "oW"), Some(Waiting)),
            ("one in conflict", with(None, "oC"), Some(Snag)),
            ("one of a landed item", with(None, "lL"), Some(Landed)),
            ("a failing check", with(None, "oc"), Some(Snag)),
            (
                "a blocking problem",
                with(held(Code::Problem), "p"),
                Some(Snag),
            ),
            (
                "failed past its bound",
                with(held(Code::Failed), ""),
                Some(Snag),
            ),
            (
                "needs-you before snag",
                with(held(Code::Human), "c"),
                Some(NeedsYou),
            ),
            ("snag before waiting", with(None, "orc"), Some(Snag)),
            (
                "an older plan's hold on a live run isn't read",
                with(held(Code::Score), "o"),
                Some(Working),
            ),
            (
                "nor its hold for the user",
                with(held(Code::Human), "o"),
                Some(Working),
            ),
            (
                "a live run's own facts are",
                with(held(Code::Score), "oq"),
                Some(NeedsYou),
            ),
            (
                "a hold on a run with no worker is read",
                with(held(Code::Discovered), "i"),
                Some(Waiting),
            ),
            (
                "and one for the user",
                with(held(Code::Human), "i"),
                Some(NeedsYou),
            ),
            ("open, no live worker", with(None, "i"), Some(Waiting)),
            (
                "the same, offered again",
                with(Some(Row::Run), "i"),
                Some(Waiting),
            ),
            ("the same, its checks failed", with(None, "ic"), Some(Snag)),
            (
                "working before queued",
                with(Some(Row::Run), "o"),
                Some(Working),
            ),
            ("landed", with(None, "l"), Some(Landed)),
            (
                "landed, then started again",
                with(None, "lo"),
                Some(Working),
            ),
        ]
    }

    #[test]
    fn each_run_takes_the_state_the_table_says() {
        let mut wrong = Vec::new();
        for (name, s, want) in &state_table() {
            if run_state(s) != *want {
                wrong.push(format!("{name}: want {want:?}, got {:?}", run_state(s)));
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
    }

    /// Ticket 0186's guard, over every row and every set of facts: a run
    /// is working only with a live worker, a group counts running exactly
    /// the live ones, and no waiting or queued run without one is left out
    /// of what comes next.
    #[test]
    fn the_state_and_the_counts_read_one_fact_on_every_set_of_signals() {
        let rows = [
            None,
            Some(Row::Run),
            Some(Row::Speculative),
            Some(Row::Held(Code::Score)),
            Some(Row::Held(Code::Human)),
            Some(Row::Held(Code::Failed)),
        ];
        for row in rows {
            for bits in 0..128_u32 {
                let facts: String = "oilcprq"
                    .chars()
                    .enumerate()
                    .filter_map(|(n, c)| (bits & (1 << n) != 0).then_some(c))
                    .collect();
                let s = with(row, &facts);
                let (state, tally) = (run_state(&s), tally(&s));
                let said = format!("{row:?} {facts}: {state:?}, {tally:?}");
                assert!(state != Some(RunState::Working) || at_work(s), "{said}");
                assert_eq!(tally == Some(Tally::Running), at_work(s), "{said}");
                assert_eq!(
                    tally == Some(Tally::Landed),
                    state == Some(RunState::Landed),
                    "{said}"
                );
                if matches!(state, Some(RunState::Waiting | RunState::Queued)) && !at_work(s) {
                    assert!(
                        matches!(tally, Some(Tally::Ready | Tally::Waiting)),
                        "{said}"
                    );
                }
            }
        }
    }

    #[test]
    fn each_item_counts_where_the_table_says() {
        let table: &[(Signals, Option<Tally>)] = &[
            (signals(None), Some(Tally::Waiting)),
            (signals(Some(Row::Run)), Some(Tally::Ready)),
            (signals(Some(Row::Speculative)), Some(Tally::Ready)),
            (signals(Some(Row::Held(Code::Cap))), Some(Tally::Waiting)),
            (
                with(Some(Row::Held(Code::Human)), "o"),
                Some(Tally::Running),
            ),
            // Open with no live worker: it waits, whatever the plan said.
            (with(None, "i"), Some(Tally::Waiting)),
            (with(Some(Row::Run), "i"), Some(Tally::Waiting)),
            (
                Signals {
                    landed: true,
                    ..signals(None)
                },
                Some(Tally::Landed),
            ),
        ];
        for (s, want) in table {
            assert_eq!(tally(s), *want, "{s:?}");
        }
    }

    fn group(name: &str, items: &[&str]) -> (String, Vec<String>) {
        (
            name.to_owned(),
            items.iter().map(|i| (*i).to_owned()).collect(),
        )
    }

    fn line(target: LineFor, words: Option<&str>) -> (LineFor, Option<String>) {
        (target, words.map(ToOwned::to_owned))
    }

    fn names(g: &Grouping) -> Vec<(String, Vec<String>, Option<String>)> {
        g.groups
            .iter()
            .map(|g| (g.name.clone(), g.items.clone(), g.line.clone()))
            .collect()
    }

    /// The merge's golden table: the course's groups, the changes after
    /// it, and the groups and lines in force.
    #[test]
    fn the_groups_in_force_merge_as_the_table_says() {
        let start = [group("lighting", &["1", "2"]), group("shadows", &["3"])];
        let s = |t: &str| Some(t.to_owned());
        // A group given replaces its items; naming an item in another
        // group moves it; a new group goes last.
        let moved = merge(
            &start,
            &[Change {
                groups: vec![group("shadows", &["3", "2"]), group("tests", &["4"])],
                lines: vec![],
            }],
        );
        assert_eq!(
            names(&moved),
            vec![
                ("lighting".to_owned(), vec!["1".to_owned()], None),
                (
                    "shadows".to_owned(),
                    vec!["3".to_owned(), "2".to_owned()],
                    None
                ),
                ("tests".to_owned(), vec!["4".to_owned()], None),
            ]
        );
        // Lines: a group's and an item's; a later call changing one line
        // leaves the rest as they were.
        let worded = merge(
            &start,
            &[
                Change {
                    groups: vec![],
                    lines: vec![
                        line(LineFor::Group("shadows".to_owned()), Some("after lighting")),
                        line(LineFor::Item("1".to_owned()), Some("after your answer")),
                        line(LineFor::Group("nowhere".to_owned()), Some("lost")),
                    ],
                },
                Change {
                    groups: vec![],
                    lines: vec![line(
                        LineFor::Group("shadows".to_owned()),
                        Some("after the sky"),
                    )],
                },
            ],
        );
        assert_eq!(worded.groups[1].line, s("after the sky"));
        assert_eq!(worded.groups[0].line, None);
        assert_eq!(worded.line_of("1"), Some("after your answer"));
        assert_eq!(worded.line_of("3"), Some("after the sky"));
        assert_eq!(worded.line_of("2"), None);
        assert_eq!(worded.line_of("9"), None);
        // `<target>=` clears; a group given no items is removed with its
        // line, and its items are in none.
        let cleared = merge(
            &start,
            &[
                Change {
                    groups: vec![],
                    lines: vec![
                        line(LineFor::Group("shadows".to_owned()), Some("after lighting")),
                        line(LineFor::Item("1".to_owned()), Some("after your answer")),
                    ],
                },
                Change {
                    groups: vec![group("shadows", &[])],
                    lines: vec![line(LineFor::Item("1".to_owned()), None)],
                },
            ],
        );
        assert_eq!(names(&cleared).len(), 1);
        assert_eq!(cleared.group_of("3"), None);
        assert_eq!(cleared.line_of("1"), None);
        // Named again, a removed group starts with no line.
        let again = merge(
            &start,
            &[
                Change {
                    groups: vec![],
                    lines: vec![line(LineFor::Group("shadows".to_owned()), Some("x"))],
                },
                Change {
                    groups: vec![group("shadows", &[])],
                    lines: vec![],
                },
                Change {
                    groups: vec![group("shadows", &["3"])],
                    lines: vec![],
                },
            ],
        );
        assert_eq!(again.groups[1].line, None);
        // An item named twice in one group is in it once.
        let twice = merge(&[group("a", &["1", "1"])], &[]);
        assert_eq!(twice.groups[0].items, vec!["1".to_owned()]);
    }

    fn order(g: &Grouping) -> Vec<(&str, u32)> {
        g.groups
            .iter()
            .map(|g| (g.name.as_str(), g.named))
            .collect()
    }

    /// Each mark in force, and the items it marks now.
    fn marks(g: &Grouping) -> Vec<(String, String)> {
        let name = |of: &LineFor| match of {
            LineFor::Item(n) | LineFor::Group(n) => n.clone(),
        };
        let marks = g.next.iter();
        marks.map(|m| (name(&m.of), m.items.join(" "))).collect()
    }

    fn regroup(groups: Vec<(String, Vec<String>)>) -> Change {
        Change {
            groups,
            lines: vec![],
        }
    }

    /// Ticket 0281: a new order moves the groups, never what colours them.
    #[test]
    fn a_new_order_moves_the_groups_and_a_rename_keeps_its_place() {
        let (item, of) = (
            |i: &str| LineFor::Item(i.to_owned()),
            |g: &str| LineFor::Group(g.to_owned()),
        );
        let mut g = merge(
            &[
                group("a", &["1", "2"]),
                group("b", &["3"]),
                group("c", &["4"]),
            ],
            &[],
        );
        assert_eq!(order(&g), [("a", 0), ("b", 1), ("c", 2)]);
        g.reorder(&Reorder {
            order: vec!["c".to_owned(), "a".to_owned()],
            next: vec![item("3"), of("a")],
            not_next: vec![],
        });
        assert_eq!(order(&g), [("c", 2), ("a", 0), ("b", 1)]);
        // The last call's marks go first, each once.
        g.reorder(&Reorder {
            next: vec![item("4"), item("3")],
            ..Reorder::default()
        });
        let said = |list: &[(&str, &str)]| -> Vec<(String, String)> {
            let own = |(a, b): &(&str, &str)| ((*a).to_owned(), (*b).to_owned());
            list.iter().map(own).collect()
        };
        assert_eq!(marks(&g), said(&[("4", "4"), ("3", "3"), ("a", "1 2")]));
        // One that joins a marked group isn't marked, and a rename keeps the
        // place, the colour and the mark, whichever flag comes first.
        g.apply(&regroup(vec![group("a", &["1", "2", "5"])]));
        for (from, to) in [("a", "sky"), ("sky", "light")] {
            let mut change = vec![group(to, &["1", "2", "5"]), group(from, &[])];
            if from == "sky" {
                change.reverse();
            }
            g.apply(&regroup(change));
            assert_eq!(order(&g), [("c", 2), (to, 0), ("b", 1)]);
            assert_eq!(marks(&g)[2], (to.to_owned(), "1 2".to_owned()));
        }
        // A group that takes only some is a new one, last; the mark goes with
        // the group removed.
        let mut part = g.clone();
        part.apply(&regroup(vec![group("new", &["1"]), group("light", &[])]));
        assert_eq!(order(&part), [("c", 2), ("b", 1), ("new", 3)]);
        assert_eq!(marks(&part), said(&[("4", "4"), ("3", "3")]));
        // One that leaves a marked group is marked no more, back in it too.
        let mut back = g.clone();
        back.apply(&regroup(vec![group("b", &["3", "1"])]));
        back.apply(&regroup(vec![group("light", &["1", "2", "5"])]));
        assert_eq!(marks(&back)[2], ("light".to_owned(), "2".to_owned()));
        // A mark ends once all its items landed.
        g.end_marks(|i| ["1", "3"].contains(&i));
        assert_eq!(marks(&g), said(&[("4", "4"), ("light", "1 2")]));
        g.end_marks(|i| ["1", "2"].contains(&i));
        assert_eq!(marks(&g), said(&[("4", "4")]));
        g.reorder(&Reorder {
            not_next: vec![item("4")],
            ..Reorder::default()
        });
        assert_eq!(marks(&g), said(&[]));
    }

    /// Ticket 0281: the pane lists the marks that haven't started.
    #[test]
    fn the_snapshot_lists_the_marks_that_havent_started() {
        let mut grouping = merge(&[group("sky", &["1", "2"]), group("sea", &["3"])], &[]);
        grouping.reorder(&Reorder {
            order: vec!["sea".to_owned()],
            next: vec![
                LineFor::Item("3".to_owned()),
                LineFor::Group("sky".to_owned()),
            ],
            ..Reorder::default()
        });
        let snapshot = |facts: [&str; 3]| {
            let items = ["1", "2", "3"].iter().zip(facts);
            let items = items.map(|(id, f)| PaneItem {
                id: (*id).to_owned(),
                signals: with(None, f),
                ..PaneItem::default()
            });
            pane(&PaneInput {
                items: items.collect(),
                grouping: grouping.clone(),
                ..PaneInput::default()
            })
        };
        let first = snapshot(["", "", ""]);
        let json = serde_json::to_value(&first).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            json["next"],
            serde_json::json!([{"item": "3"}, {"group": "sky"}])
        );
        let named: Vec<_> = first.groups.iter().map(|g| g.named).collect();
        assert_eq!(named, [Some(1), Some(0)]);
        let sky = [NextMark::Group("sky".to_owned())];
        assert_eq!(snapshot(["o", "", "o"]).next, sky);
        let none = serde_json::to_value(snapshot(["o", "l", "o"]));
        assert!(none.is_ok_and(|n| n.get("next").is_none()));
    }

    /// The counts' golden table.
    #[test]
    fn each_group_counts_its_items() {
        let mut grouping = merge(
            &[
                group("lighting", &["1", "2", "3"]),
                group("shadows", &["4"]),
            ],
            &[],
        );
        grouping.groups[1].line = Some("after lighting".to_owned());
        let items = [
            ("1", Some(Tally::Ready)),
            ("2", Some(Tally::Running)),
            ("3", Some(Tally::Landed)),
            ("4", Some(Tally::Waiting)),
            ("5", Some(Tally::Ready)),
            ("6", None),
        ]
        .map(|(i, t)| (i.to_owned(), t));
        let got = counts(&grouping, &items);
        let row = |name: Option<&str>, r, n, w, l, line: Option<&str>| GroupCount {
            named: name.map(|n| u32::from(n == "shadows")),
            name: name.map(ToOwned::to_owned),
            ready: r,
            running: n,
            waiting: w,
            landed: l,
            line: line.map(ToOwned::to_owned),
        };
        assert_eq!(
            got,
            vec![
                row(Some("lighting"), 1, 1, 0, 1, None),
                row(Some("shadows"), 0, 0, 1, 0, Some("after lighting")),
                row(None, 1, 0, 0, 0, None),
            ]
        );
        // Every item in a group: no `null` row.
        assert_eq!(counts(&grouping, &items[..4]).len(), 2);
    }

    /// The window rule's golden table.
    #[test]
    fn a_plan_from_idle_starts_a_new_window_and_one_beside_a_run_keeps_it() {
        let last = |window, queued| Some(LastPlan { window, queued });
        let table: &[(&str, Option<LastPlan>, bool, bool, u64)] = &[
            ("the first plan", None, false, false, 9),
            ("from idle, queuing work", last(3, false), false, true, 9),
            (
                "from idle, queuing nothing",
                last(3, false),
                false,
                false,
                3,
            ),
            ("a run open", last(3, false), true, true, 3),
            ("the last plan queued work", last(3, true), false, true, 3),
        ];
        for (name, last, open, queues, want) in table {
            assert_eq!(window(*last, *open, *queues, 9), *want, "{name}");
        }
    }

    #[test]
    fn the_snapshot_says_no_id_path_or_code_to_the_user() {
        let grouping = merge(
            &[group("lighting", &["0001"]), group("src/a.rs", &["0002"])],
            &[Change {
                groups: vec![],
                lines: vec![
                    line(LineFor::Item("0001".to_owned()), Some("after your answer")),
                    line(LineFor::Group("lighting".to_owned()), Some("waits on 0002")),
                ],
            }],
        );
        let item = |id: &str, title: &str, row| PaneItem {
            id: id.to_owned(),
            title: Some(title.to_owned()),
            signals: signals(Some(row)),
            ..PaneItem::default()
        };
        let input = PaneInput {
            goal: Some("3D rendering".to_owned()),
            items: vec![
                item("0001", "The sky's light", Row::Held(Code::Human)),
                item("0002", "Fix t0002-x's build", Row::Run),
                item("0003", "`blocked`", Row::Held(Code::Blocked)),
            ],
            grouping,
            plan_age: Some(2),
            ids: vec!["0001".to_owned(), "0002".to_owned(), "0003".to_owned()],
            branches: vec!["t0002-x".to_owned()],
            ..PaneInput::default()
        };
        let p = pane(&input);
        assert_eq!(p.goal.as_deref(), Some("3D rendering"));
        assert_eq!(p.runs.len(), 3);
        assert_eq!(p.runs[0].state, RunState::NeedsYou);
        assert_eq!(p.runs[0].title.as_deref(), Some("The sky's light"));
        assert_eq!(p.runs[0].reason.as_deref(), Some("after your answer"));
        assert_eq!(p.runs[0].group.as_deref(), Some("lighting"));
        assert_eq!(p.runs[1].title, None);
        assert_eq!(p.runs[1].group, None);
        assert_eq!(p.runs[2].title, None);
        // The group whose name is a path is left out; the line naming an
        // id is `null`.
        assert_eq!(p.groups.len(), 2);
        assert_eq!(p.groups[0].line, None);
        assert_eq!(p.groups[1].name, None);
        assert_eq!((p.questions, p.reviews), (0, Reviews::default()));
        assert!(p.runs.iter().all(|r| r.review.is_none()));
        assert_eq!(p.me, None);
    }

    /// `me` names this worktree's run when it is on the board, else `null`.
    #[test]
    fn me_names_a_run_on_the_board_or_nothing() {
        let input = |me: Option<&str>| PaneInput {
            items: vec![PaneItem {
                id: "0001".to_owned(),
                title: None,
                signals: with(None, "o"),
                ..PaneItem::default()
            }],
            me: me.map(ToOwned::to_owned),
            ..PaneInput::default()
        };
        assert_eq!(pane(&input(Some("0001"))).me.as_deref(), Some("0001"));
        assert_eq!(pane(&input(Some("0009"))).me, None);
        assert_eq!(pane(&input(None)).me, None);
    }

    /// Ticket 0257: each keeps its number and why, and its title only when it
    /// is plain; with none, the field is left out.
    #[test]
    fn unwatched_pull_requests_are_named_with_a_plain_title_or_none() {
        let pr = |title: &str| UnwatchedPr {
            number: Some(12),
            title: Some(title.to_owned()),
            why: "no watcher runs".to_owned(),
            since: Some(1000),
        };
        let p = pane(&PaneInput {
            unwatched: vec![pr("Faster shadows"), pr("Split crates/plan/src/pane.rs")],
            ..PaneInput::default()
        });
        assert_eq!(p.unwatched[0], pr("Faster shadows"));
        let untitled = UnwatchedPr {
            title: None,
            ..pr("")
        };
        assert_eq!(p.unwatched[1], untitled);
        let field = |p: &Pane| {
            let json = serde_json::to_value(p).unwrap_or_else(|e| panic!("{e}"));
            json.get("unwatched").is_some()
        };
        assert!(field(&p));
        assert!(!field(&pane(&PaneInput::default())));
    }

    /// Ticket 0304: a title that starts with its ticket's number keeps the
    /// rest, and one that isn't plain is none.
    #[test]
    fn a_pull_request_to_merge_has_a_plain_title_or_none() {
        let pr = |title: &str| MergePr {
            number: 253,
            title: Some(title.to_owned()),
            url: None,
            why: "x".to_owned(),
        };
        let titles = [
            "Faster shadows",
            "[0042] Faster shadows",
            "Tickets 0042 and 0043: Faster shadows",
            "Split crates/plan/src/pane.rs",
        ];
        let p = pane(&PaneInput {
            to_merge: titles.map(pr).to_vec(),
            ids: vec!["0042".to_owned(), "0043".to_owned()],
            ..PaneInput::default()
        });
        let said: Vec<Option<&str>> = p.to_merge.iter().map(|m| m.title.as_deref()).collect();
        let plain = Some("Faster shadows");
        assert_eq!(said, [plain, plain, plain, None]);
        let none = serde_json::to_value(pane(&PaneInput::default()));
        assert!(none.is_ok_and(|json| json.get("to_merge").is_none()));
    }

    /// Ticket 0086: a run's `session` is its open start's handle, and
    /// `null` with none, when the run is idle, queued or landed.
    #[test]
    fn session_is_the_open_starts_handle_unless_idle_queued_or_landed() {
        let item = |facts: &str, row: Option<Row>, session: Option<&str>| PaneItem {
            id: "0001".to_owned(),
            title: None,
            signals: with(row, facts),
            paused_why: None,
            preview: None,
            session: session.map(ToOwned::to_owned),
        };
        let session_of = |i: PaneItem| {
            pane(&PaneInput {
                items: vec![i],
                ..PaneInput::default()
            })
            .runs
            .first()
            .and_then(|r| r.session.clone())
        };
        let s = Some("a1");
        let want = Some("a1".to_owned());
        // Open, in any state a worker is at: working, waiting, needs-you, snag.
        assert_eq!(session_of(item("o", None, s)), want);
        assert_eq!(session_of(item("or", None, s)), want);
        assert_eq!(session_of(item("oq", None, s)), want);
        assert_eq!(session_of(item("oc", None, s)), want);
        // No handle, idle, queued (no run open) or landed: none.
        assert_eq!(session_of(item("o", None, None)), None);
        assert_eq!(session_of(item("i", None, s)), None);
        assert_eq!(session_of(item("", Some(Row::Run), s)), None);
        assert_eq!(session_of(item("l", None, s)), None);
        // A hold with no run open: no session at work.
        assert_eq!(session_of(item("", Some(Row::Held(Code::Human)), s)), None);
    }

    /// Ticket 0130: a paused run counts as waiting, and its reason says it
    /// is paused, and why when that is plain, before the conductor's line.
    #[test]
    fn a_paused_run_says_so_and_why_and_counts_as_waiting() {
        let said = |facts: &str, why: Option<&str>| {
            let snapshot = pane(&PaneInput {
                items: vec![PaneItem {
                    id: "0001".to_owned(),
                    title: None,
                    signals: with(None, facts),
                    session: None,
                    paused_why: why.map(ToOwned::to_owned),
                    preview: None,
                }],
                grouping: Grouping {
                    groups: vec![],
                    lines: [("0001".to_owned(), "the light pass".to_owned())].into(),
                    ..Grouping::default()
                },
                ids: vec!["0001".to_owned()],
                ..PaneInput::default()
            });
            let group = &snapshot.groups[0];
            (
                snapshot.runs[0].reason.clone().unwrap_or_default(),
                group.running,
                group.waiting,
            )
        };
        let first = "a fix goes first";
        assert_eq!(
            said("oz", Some(first)),
            ("paused: a fix goes first".to_owned(), 0, 1)
        );
        assert_eq!(said("oz", None), ("paused".to_owned(), 0, 1));
        // A why that names an id isn't drawn.
        assert_eq!(said("oz", Some("0001 first")), ("paused".to_owned(), 0, 1));
        assert_eq!(said("o", None), ("the light pass".to_owned(), 1, 0));
    }

    /// Tickets 0089 and 0186: a run has a worker at work when a run of it
    /// is open with a live one, a handle recorded or not; a needs-you or a
    /// snag with none draws as an empty desk, as does a waiting one.
    #[test]
    fn at_work_is_an_open_run_with_a_live_worker_a_handle_or_not() {
        use RunState::*;
        let run = |facts: &str, row: Option<Row>, session: Option<&str>| {
            pane(&PaneInput {
                items: vec![PaneItem {
                    id: "0001".to_owned(),
                    title: None,
                    signals: with(row, facts),
                    paused_why: None,
                    preview: None,
                    session: session.map(ToOwned::to_owned),
                }],
                ..PaneInput::default()
            })
            .runs
            .first()
            .map(|r| (r.state, r.at_work, r.session.is_some()))
        };
        let s = Some("a1");
        // Its worker asks in its own session, or fixes its failed landing:
        // at work, and opened by its handle.
        assert_eq!(run("oq", None, s), Some((NeedsYou, true, true)));
        assert_eq!(run("oc", None, s), Some((Snag, true, true)));
        // A run whose start recorded no handle (a session that passed no
        // `--own`, ticket 0087) is at work all the same.
        assert_eq!(run("o", None, None), Some((Working, true, false)));
        // Paused (ticket 0130): it waits, whatever else it says, and its
        // worker's desk still opens its session.
        assert_eq!(run("oqz", None, s), Some((Waiting, true, true)));
        assert_eq!(run("iz", None, s), Some((Waiting, false, false)));
        // Its session ended, a successor due: no session at work.
        assert_eq!(run("ic", None, s), Some((Snag, false, false)));
        // The same with nothing stronger to say, and a start never
        // launched: it waits at an empty desk.
        assert_eq!(run("i", None, s), Some((Waiting, false, false)));
        assert_eq!(run("i", None, None), Some((Waiting, false, false)));
        // A hold with no run open: none.
        let held = |c| Some(Row::Held(c));
        // Resumed since the plan that held it: at work.
        assert_eq!(run("o", held(Code::Score), s), Some((Working, true, true)));
        assert_eq!(
            run("", held(Code::Question), s),
            Some((NeedsYou, false, false))
        );
        assert_eq!(run("", held(Code::Failed), s), Some((Snag, false, false)));
        assert_eq!(run("", Some(Row::Run), s), Some((Queued, false, false)));
        assert_eq!(run("l", None, s), Some((Landed, false, false)));
    }
}
