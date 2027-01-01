//! `shuyi-crew status` (ticket 3705, Shuyi Engine's ADR-0187 §4): a
//! chat's working memory rebuilt in one answer within a byte budget.
//!
//! The program reads the store, the project's commands and the plan; this
//! module builds the answer from them ([`status`]), cuts it to a budget
//! in a fixed order ([`fit`]), says the next action, and renders it as
//! text ([`text`]). No clock: an item's age is the number of journal
//! events since its own last one, so a stall shows as a number; the
//! program puts the wall clock beside the answer, outside its digest.

use alloc::borrow::ToOwned;
use alloc::collections::BTreeMap;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::Write as _;

use serde::Serialize;

use crate::model::{Code, EdgeKind, ItemId, Plan};
use crate::pane::Group;

/// The default budget, in bytes (ADR-0187 §4). Set by the ADR; no round
/// of 3717 or 3768 has measured it.
pub const BUDGET: usize = 6_144;

/// The most groups a course reads well with: past it, [`regroup`] says
/// [`RegroupKind::Many`]. The [`crowded`] bound divides by it too, so a
/// course split evenly in this many groups is always balanced.
const GROUPS: usize = 6;

/// The items a group may hold on any course, whatever its size, before it
/// is crowded for its count alone.
const ROOMY: usize = 8;

/// How many times the mean group a group may hold before it is crowded.
const TIMES_THE_MEAN: usize = 2;

/// What the program read, for [`status`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct StatusInput {
    /// The project's brief (a game's) or north star line (the engine's),
    /// as its `brief` command prints it.
    pub brief: Option<String>,
    /// The charter's digest.
    pub charter: String,
    /// The standing rules' ids.
    pub rules: Vec<String>,
    /// The run's cap, if measured.
    pub cap: Option<CapLine>,
    /// The runs in flight.
    pub running: Vec<RunningIn>,
    /// The plan of what can run now.
    pub plan: Plan,
    /// Each item's last journal event, its number.
    pub last: BTreeMap<String, u64>,
    /// Each item's last `checks` step, if it failed.
    pub checks: Vec<CheckIn>,
    /// The journal's last event number, 0 when it is empty.
    pub events: u64,
    /// The open problems runs reported (ticket 3708).
    pub problems: Vec<ProblemIn>,
    /// The course in force (ticket 3732), if any.
    pub course: Option<CourseLine>,
    /// The user's attention (ticket 3732): `attended` or `hands-off`.
    pub mode: String,
    /// The conductor's groups in force, each with its line (ticket 0045),
    /// in the course's order of priority.
    pub groups: Vec<GroupLine>,
    /// What is marked next, the first first (ticket 0281).
    pub next: Vec<NextLine>,
    /// The conductor's line for each item that has one (ticket 0045).
    pub lines: Vec<ItemLine>,
    /// What is out of balance in the groups ([`regroup`], ticket 0152).
    pub regroup: Vec<RegroupRow>,
    /// Whether each open pull request of the course can be merged.
    pub prs: Vec<PrRow>,
    /// The unread messages of the worktree's run (ticket 0167), if any.
    pub inbox: Option<InboxLine>,
    /// What is owed and not closed, the due ones first (ticket 0136).
    pub owed: Vec<OwedRow>,
    /// What became of the course's follow-ups (ticket 0055).
    pub follow_ups: Vec<FollowUpRow>,
    /// The waiters nobody woke yet (ticket 3752).
    pub wakes: Vec<WakeRow>,
}

/// A run that waits on an item that landed, and that hasn't heard yet
/// (ticket 3752).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct WakeRow {
    /// The `landed` event, `journal:E<n>`.
    #[serde(rename = "ref")]
    pub reference: String,
    /// The item that landed.
    pub landed: String,
    /// The waiter's item.
    pub item: String,
    /// Its branch.
    pub run: String,
    /// Its session's handle; `null` for one no push can reach, which reads
    /// it at its own next call.
    pub address: Option<String>,
}

/// The unread messages of the run `status` runs in (ticket 0167), as
/// `shuyi-crew inbox` reads them.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct InboxLine {
    /// How many are unread.
    pub unread: u32,
    /// The oldest one, `journal:E<n>`.
    pub oldest: String,
    /// The threads they are in, by their root and then the other run, as
    /// many as the budget keeps.
    pub threads: Vec<ThreadRow>,
}

/// A thread with unread messages for the run, and the other run in it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ThreadRow {
    /// The event that started it, `journal:E<n>`.
    #[serde(rename = "ref")]
    pub reference: String,
    /// The other run: its branch, or `main` for the conductor.
    pub run: String,
    /// The other run's item, if it has one.
    pub item: Option<String>,
    /// The unread messages of that run in it.
    pub unread: u32,
}

/// What became of something a course's finished work proposed (ticket
/// 0055), in the order they are listed.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum FollowUpKind {
    /// A landed item's follow-ups a plan couldn't take yet.
    Pending,
    /// On the course, and nothing holds it for the user.
    Taken,
    /// On the course, and held until the user acts.
    Held,
    /// Off the course: it is planned for another milestone (ticket 0248).
    LeftOut,
    /// Never ticketed: nothing runs for it.
    Idea,
}

/// A follow-up of the course in force (ticket 0055).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct FollowUpRow {
    /// Taken, held, left out, or an idea.
    pub kind: FollowUpKind,
    /// The item; none for an idea or what isn't taken yet.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// The landed item whose worker proposed it.
    pub from: String,
    /// What became of it, for the user.
    pub line: String,
}

/// Something owed and not closed (ticket 0136).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct OwedRow {
    /// Its `owed` event, `E<n>`: what `journal owe --kept` takes.
    pub id: String,
    /// What is owed.
    pub what: String,
    /// `user`, or an item's id for its worker.
    pub to: String,
    /// When: `after-compaction`, `after:<item>`, `course-end` or
    /// `next-message`.
    pub due: String,
    /// Whether that moment has come.
    pub is_due: bool,
}

/// Whether an open pull request can be merged (ticket 0185), as
/// `shuyi-crew pr` says it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct PrRow {
    /// Its item.
    pub item: String,
    /// `ready`, `waiting` or `needs a fix`.
    pub verdict: String,
    /// The whole line.
    pub line: String,
}

/// The course in force (ticket 3732), as `status` shows it: what the
/// conductor recorded, so a restarted chat reads it back.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct CourseLine {
    /// Its `course` event, `journal:E<n>`.
    #[serde(rename = "ref")]
    pub reference: String,
    /// The conductor's title in the user's words, if it wrote one.
    pub title: Option<String>,
    /// The goal as given.
    pub goal: String,
    /// Its items.
    pub items: u32,
    /// Whether idle slots take ready items off it.
    pub fill: bool,
}

/// A group in force (tickets 3732, 0045): the course's, as `groups`
/// revised it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct GroupLine {
    /// Its name.
    pub name: String,
    /// Its items.
    pub items: Vec<String>,
    /// The conductor's line for it, if it wrote one.
    pub line: Option<String>,
}

/// An item or a group marked next (ticket 0281), and the open blockers of
/// its items.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct NextLine {
    /// The item, when it is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// The group, when it is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// The blockers on the course not started yet: they go just ahead.
    pub up: Vec<String>,
    /// Those the course doesn't hold: nothing starts them.
    pub off_course: Vec<String>,
    /// Those the project doesn't list: another project's.
    pub elsewhere: Vec<String>,
}

impl NextLine {
    /// What it is, for a line.
    pub fn name(&self) -> String {
        match (&self.item, &self.group) {
            (Some(item), _) => item.clone(),
            (None, group) => format!("the {} group", group.as_deref().unwrap_or_default()),
        }
    }

    /// What is said of its blockers, a phrase for each kind there is.
    pub fn blockers(&self) -> Vec<String> {
        let mut said = Vec::new();
        if !self.up.is_empty() {
            said.push(format!("moved up with it: {}", self.up.join(", ")));
        }
        if !self.off_course.is_empty() {
            said.push(format!(
                "waits for {}, off the course: `shuyi-crew course --add {}` puts it on",
                self.off_course.join(", "),
                self.off_course.join(" ")
            ));
        }
        if !self.elsewhere.is_empty() {
            said.push(format!(
                "waits for {}, another project's",
                self.elsewhere.join(", ")
            ));
        }
        said
    }
}

/// The conductor's line for an item (ticket 0045).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct ItemLine {
    /// The item.
    pub item: String,
    /// The line.
    pub line: String,
}

/// What is out of balance in a course's groups (ticket 0152), in the order
/// [`regroup`] lists them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum RegroupKind {
    /// An item in no group, once any group is named.
    Ungrouped,
    /// A group of one item, on a course of two or more.
    Alone,
    /// A group that holds far more than the others, or too many to read.
    Crowded,
    /// More groups than read well.
    Many,
}

/// One thing the conductor regroups (ticket 0152).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RegroupRow {
    /// Which rule it breaks.
    pub kind: RegroupKind,
    /// The item in no group, or alone in its group.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// The group that is alone or crowded.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// The items the crowded group holds, or how many groups there are.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub count: Option<usize>,
    /// What is wrong and what to do about it.
    pub line: String,
}

/// An open problem, as the journal has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProblemIn {
    /// Its `problem` event, its number.
    pub event: u64,
    /// The item.
    pub item: String,
    /// `env`, `tool`, `ticket` or `other`.
    pub kind: String,
    /// Whether it holds the item.
    pub blocking: bool,
}

/// An open problem.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ProblemRow {
    /// Its event, `journal:E<n>`, whose `what` says it whole.
    #[serde(rename = "ref")]
    pub reference: String,
    /// The item.
    pub item: String,
    /// `env`, `tool`, `ticket` or `other`.
    pub kind: String,
    /// Whether it holds the item.
    pub blocking: bool,
}

/// A run in flight, as the store has it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RunningIn {
    /// Its item.
    pub item: String,
    /// Its branch.
    pub branch: String,
    /// The resources its branch holds.
    pub claimed: Vec<String>,
    /// Its branch's last event, its number.
    pub last: Option<u64>,
}

/// A failed `checks` step of a landing.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CheckIn {
    /// The item.
    pub item: String,
    /// The step, `checks`.
    pub step: String,
    /// The `land-step` event, its number.
    pub event: u64,
    /// The command's exit code, if it exited.
    pub code: Option<i32>,
}

/// The run's cap, and what bound it (ticket 0003).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CapLine {
    /// The cap: the lower of the two.
    pub cap: u32,
    /// The user's agent count, if given.
    pub agents: Option<u32>,
    /// The building sessions the machine fits.
    pub sessions: u32,
    /// What bound the cap: `agents` (the user's count is the lower) or
    /// `machine`.
    pub bound: String,
    /// What bound the machine's count: `cores`, `memory`, `disk` or
    /// `commit`.
    pub sessions_bound: String,
    /// The memory a session needs, and whose number that is (ticket 0189).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory: Option<MemoryLine>,
}

/// The memory a building session needs, which the cap divides by (ticket
/// 0189); with less than a learned need free, one session may still build.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct MemoryLine {
    /// The need, in MiB.
    pub mib: u64,
    /// Whose it is: `file` (the project's own), `learned` or `default`.
    pub from: String,
    /// The runs learned from so far.
    pub runs: u32,
}

impl MemoryLine {
    /// It in a few words, for the cap's line.
    fn words(&self) -> String {
        let whose = match self.from.as_str() {
            "file" => "the project's".to_owned(),
            "learned" => format!(
                "learned from {} run{}",
                self.runs,
                if self.runs == 1 { "" } else { "s" }
            ),
            _ => "the default".to_owned(),
        };
        format!("; {} MiB of memory a session, {whose}", self.mib)
    }
}

/// The answer, before its digest.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Status {
    /// The brief or north star line, if the project names one.
    pub brief: Option<String>,
    /// The course in force (ticket 3732): `null` when none is.
    pub course: Option<CourseLine>,
    /// The user's attention (ticket 3732): `attended` or `hands-off`.
    pub mode: String,
    /// The conductor's groups in force, each with its line (ticket 0045),
    /// in the course's order of priority.
    pub groups: Vec<GroupLine>,
    /// What is marked next, the first first (ticket 0281); left out when
    /// nothing is.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub next: Vec<NextLine>,
    /// The conductor's line for each item that has one (ticket 0045).
    pub lines: Vec<ItemLine>,
    /// The held items with no line, their own or their group's: what the
    /// conductor hasn't worded for the user yet (ticket 0045).
    pub unworded: Vec<String>,
    /// What is out of balance in the groups, empty when nothing is
    /// ([`regroup`], ticket 0152).
    pub regroup: Vec<RegroupRow>,
    /// The charter's digest and its rules' ids.
    pub charter: Charter,
    /// The run's cap.
    pub cap: Option<CapLine>,
    /// The course's open pull requests, each with its verdict read with
    /// this answer (ticket 0185); left out when there is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub prs: Vec<PrRow>,
    /// The unread messages of the worktree's run (ticket 0167); left out
    /// when there is none.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub inbox: Option<InboxLine>,
    /// What is owed and not closed, the due ones first (ticket 0136); left
    /// out when there is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub owed: Vec<OwedRow>,
    /// What became of the course's follow-ups (ticket 0055): the ones taken,
    /// the ones held, the ideas nobody ticketed; left out when there is
    /// none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub follow_ups: Vec<FollowUpRow>,
    /// The runs that wait on an item that landed and haven't heard (ticket
    /// 3752); left out when there is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wakes: Vec<WakeRow>,
    /// The runs in flight.
    pub running: Vec<RunningRow>,
    /// The next wave.
    pub next_wave: Wave,
    /// The held items whose why is a blocker not done.
    pub blocked: Vec<HeldRow>,
    /// The last failing checks of items not ended since.
    pub checks: Vec<CheckRow>,
    /// The last playtest: no store holds one yet.
    pub playtest: Option<String>,
    /// The open questions: no store holds one yet.
    pub questions: Vec<String>,
    /// The open problems, oldest first.
    pub problems: Vec<ProblemRow>,
    /// What to do next.
    pub next_action: String,
    /// The budget, and what was cut to keep to it.
    pub limits: Limits,
}

/// The charter, as `status` shows it: never a read id.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Charter {
    /// The digest of its canonical text.
    pub digest: String,
    /// Its rules' ids, as many as the budget keeps.
    pub rules: Vec<String>,
    /// How many rules it has.
    pub rule_count: u32,
}

/// A run in flight.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct RunningRow {
    /// Its item.
    pub item: String,
    /// Its branch.
    pub branch: String,
    /// The resources its branch holds; cut first among a row's details.
    pub claimed: Vec<String>,
    /// Its branch's last event, `journal:E<n>`.
    pub last: Option<String>,
    /// The journal events since that one: since the journal began when
    /// none.
    pub age: u64,
}

/// The next wave: what to start, and every other ready item with why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Wave {
    /// The items to start.
    pub run: Vec<WaveRow>,
    /// The items to start as speculative.
    pub speculative: Vec<WaveRow>,
    /// The held items, but the blocked ones, each with its why.
    pub held: Vec<HeldRow>,
}

/// An item to start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WaveRow {
    /// The item.
    pub item: String,
    /// The items it lands after (a speculative one's).
    pub after: Vec<String>,
    /// Its last event, `journal:E<n>`.
    pub last: Option<String>,
    /// The journal events since that one.
    pub age: u64,
}

/// An item that waits, and why.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct HeldRow {
    /// The item.
    pub item: String,
    /// The kind of the first reason: `blocked`, `exclusive`, `lift`,
    /// `score`, `cap`, `question`, `discovered` or `cycle`.
    pub code: String,
    /// The planner's line, `<item> waits: <reason>`.
    pub why: String,
    /// Its last event, `journal:E<n>`.
    pub last: Option<String>,
    /// The journal events since that one.
    pub age: u64,
}

/// A failing check.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CheckRow {
    /// The item.
    pub item: String,
    /// The step that failed.
    pub check: String,
    /// Its exit code, if it exited.
    pub code: Option<i32>,
    /// Its event, `journal:E<n>`, whose `log` keeps its output.
    #[serde(rename = "ref")]
    pub reference: String,
}

/// The budget and the cuts.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Limits {
    /// The budget, in bytes.
    pub budget_bytes: u64,
    /// What was cut, a line each, saying where the whole is.
    pub cut: Vec<String>,
}

/// A code's word, as `plan --json` writes it.
pub const fn code_word(code: Code) -> &'static str {
    match code {
        Code::Blocked => "blocked",
        Code::Exclusive => "exclusive",
        Code::Lift => "lift",
        Code::Score => "score",
        Code::Cap => "cap",
        Code::Question => "question",
        Code::Discovered => "discovered",
        Code::Cycle => "cycle",
        Code::Problem => "problem",
        Code::NoFootprint => "no-footprint",
        Code::Human => "human",
        Code::HandsOff => "hands-off",
        Code::Parked => "parked",
        Code::Failed => "failed",
        Code::OffCourse => "off-course",
        Code::FollowUpDepth => "follow-up-depth",
    }
}

/// The answer to `input`, uncut: [`fit`] keeps it to a budget.
pub fn status(input: &StatusInput, budget: usize) -> Status {
    let age = |last: Option<u64>| input.events.saturating_sub(last.unwrap_or(0));
    let reference = |last: Option<u64>| last.map(|n| format!("journal:E{n}"));
    let of_item = |item: &str| input.last.get(item).copied();
    let wave_row = |item: &str, after: Vec<String>| {
        let last = of_item(item);
        WaveRow {
            item: item.to_owned(),
            after,
            last: reference(last),
            age: age(last),
        }
    };
    let plan = &input.plan;
    // A running item is never in the next wave: whatever store reads the
    // plan and the runs came from, the answer never tells a conductor to
    // start what it lists as running.
    let running_item = |item: &str| input.running.iter().any(|r| r.item == item);
    let (held, blocked) = held_rows(input, &running_item);
    let running: Vec<RunningRow> = input
        .running
        .iter()
        .map(|r| RunningRow {
            item: r.item.clone(),
            branch: r.branch.clone(),
            claimed: r.claimed.clone(),
            last: reference(r.last),
            age: age(r.last),
        })
        .collect();
    let checks: Vec<CheckRow> = input
        .checks
        .iter()
        .map(|c| CheckRow {
            item: c.item.clone(),
            check: c.step.clone(),
            code: c.code,
            reference: format!("journal:E{}", c.event),
        })
        .collect();
    let next_wave = Wave {
        run: plan
            .run
            .iter()
            .filter(|i| !running_item(i.as_str()))
            .map(|i| wave_row(i.as_str(), Vec::new()))
            .collect(),
        speculative: plan
            .speculative
            .iter()
            .filter(|i| !running_item(i.as_str()))
            .map(|i| {
                let after = plan
                    .edges
                    .iter()
                    .filter(|e| e.kind == EdgeKind::Soft && e.to == *i)
                    .map(|e| e.from.as_str().to_owned())
                    .collect();
                wave_row(i.as_str(), after)
            })
            .collect(),
        held,
    };
    let problems = problem_rows(&input.problems);
    let next_action = next_action(input, &running, &next_wave, &blocked, &checks, &problems);
    let unworded = unworded(input, &next_wave.held, &blocked);
    Status {
        brief: input.brief.clone(),
        course: input.course.clone(),
        mode: mode_word(&input.mode),
        groups: input.groups.clone(),
        next: input.next.clone(),
        lines: input.lines.clone(),
        unworded,
        regroup: input.regroup.clone(),
        charter: Charter {
            digest: input.charter.clone(),
            rules: input.rules.clone(),
            rule_count: u32::try_from(input.rules.len()).unwrap_or(u32::MAX),
        },
        cap: input.cap.clone(),
        prs: input.prs.clone(),
        inbox: input.inbox.clone(),
        owed: input.owed.clone(),
        follow_ups: input.follow_ups.clone(),
        wakes: input.wakes.clone(),
        running,
        next_wave,
        blocked,
        checks,
        playtest: None,
        questions: Vec::new(),
        problems,
        next_action,
        limits: Limits {
            budget_bytes: budget as u64,
            cut: Vec::new(),
        },
    }
}

/// The plan's held items no run works: those a blocker holds, and the
/// rest, each with its why and age.
fn held_rows(input: &StatusInput, running: &dyn Fn(&str) -> bool) -> (Vec<HeldRow>, Vec<HeldRow>) {
    let (mut held, mut blocked) = (Vec::new(), Vec::new());
    for h in input.plan.held.iter().filter(|h| !running(h.item.as_str())) {
        let last = input.last.get(h.item.as_str()).copied();
        let row = HeldRow {
            item: h.item.as_str().to_owned(),
            code: code_word(h.why.code).to_owned(),
            why: h.why.line.clone(),
            last: last.map(|n| format!("journal:E{n}")),
            age: input.events.saturating_sub(last.unwrap_or(0)),
        };
        if h.why.code == Code::Blocked {
            blocked.push(row);
        } else {
            held.push(row);
        }
    }
    (held, blocked)
}

/// The held items, `held` and `blocked`, with no line of their own or
/// their group's (ticket 0045).
fn unworded(input: &StatusInput, held: &[HeldRow], blocked: &[HeldRow]) -> Vec<String> {
    let worded = |item: &str| {
        input.lines.iter().any(|l| l.item == item)
            || input
                .groups
                .iter()
                .any(|g| g.line.is_some() && g.items.iter().any(|i| i == item))
    };
    held.iter()
        .chain(blocked)
        .map(|h| h.item.clone())
        .filter(|i| !worded(i))
        .collect()
}

/// What is out of balance in `groups`, the groups in force, on a course of
/// `items` (ticket 0152). It counts only the items that haven't `landed`:
/// `n` of them, in `g` groups that hold at least one. In this order:
///
/// - each item in no group, once any group is named;
/// - each group of one item, when `n` is 2 or more; one whose other items
///   landed isn't alone;
/// - each crowded group: more than twice the mean, or more than 8 and a
///   sixth of `n`;
/// - the number of groups, past 6.
///
/// At most 6 groups of even size report nothing, so a course
/// always has a grouping that does. It says what is wrong, and never where
/// an item belongs: that is the conductor's (ticket 0045).
pub fn regroup(
    items: &[String],
    groups: &[Group],
    landed: impl Fn(&str) -> bool,
) -> Vec<RegroupRow> {
    let open: Vec<&String> = items.iter().filter(|i| !landed(i)).collect();
    let counted: Vec<(&Group, Vec<&String>)> = groups
        .iter()
        .map(|g| (g, g.items.iter().filter(|i| open.contains(i)).collect()))
        .collect();
    // A group whose items all landed is offered only when no other is left.
    let held: Vec<&(&Group, Vec<&String>)> =
        counted.iter().filter(|(_, of)| !of.is_empty()).collect();
    let choices = |but: Option<&str>| {
        let list = |all: bool| -> Vec<String> {
            counted
                .iter()
                .filter(|(g, of)| (all || !of.is_empty()) && Some(g.name.as_str()) != but)
                .map(|(g, of)| format!("{} ({})", g.name, of.len()))
                .collect()
        };
        let some = list(false);
        if some.is_empty() { list(true) } else { some }.join(", ")
    };
    let row = |kind, line| RegroupRow {
        kind,
        item: None,
        group: None,
        count: None,
        line,
    };
    let mut rows = Vec::new();
    if !groups.is_empty() {
        let into = choices(None);
        for item in &open {
            if !groups.iter().any(|g| g.items.contains(item)) {
                rows.push(RegroupRow {
                    item: Some((*item).clone()),
                    ..row(
                        RegroupKind::Ungrouped,
                        format!("{item} is in no group: put it in one of {into}"),
                    )
                });
            }
        }
    }
    let (n, g) = (open.len(), held.len());
    for (group, _) in held.iter().filter(|(g, _)| n > 1 && g.items.len() == 1) {
        let (name, item) = (&group.name, &group.items[0]);
        let others = choices(Some(name));
        let what = if others.is_empty() {
            "put another item in it".to_owned()
        } else {
            format!("put it in one of {others}, or widen one to hold it")
        };
        rows.push(RegroupRow {
            item: Some(item.clone()),
            group: Some(name.clone()),
            ..row(
                RegroupKind::Alone,
                format!("`{name}` holds only {item}: {what}"),
            )
        });
    }
    for (group, of) in held.iter().filter(|(_, of)| crowded(of.len(), g, n)) {
        let (name, count) = (&group.name, of.len());
        rows.push(RegroupRow {
            group: Some(name.clone()),
            count: Some(count),
            ..row(
                RegroupKind::Crowded,
                format!(
                    "`{name}` holds {count} of the {n} items left: split it, or move some to a \
                     smaller group"
                ),
            )
        });
    }
    if g > GROUPS {
        rows.push(RegroupRow {
            count: Some(g),
            ..row(
                RegroupKind::Many,
                format!("{g} groups are too many: join some, down to {GROUPS} at most"),
            )
        });
    }
    rows
}

/// Whether a group of `count` items is crowded among `groups` groups on a
/// course of `n`: more than [`TIMES_THE_MEAN`] the mean, or more than
/// [`ROOMY`] and a [`GROUPS`]th of the course.
fn crowded(count: usize, groups: usize, n: usize) -> bool {
    count.saturating_mul(groups) > n.saturating_mul(TIMES_THE_MEAN)
        || count > ROOMY.max(n.div_ceil(GROUPS))
}

/// The open problems' rows.
fn problem_rows(problems: &[ProblemIn]) -> Vec<ProblemRow> {
    problems
        .iter()
        .map(|p| ProblemRow {
            reference: format!("journal:E{}", p.event),
            item: p.item.clone(),
            kind: p.kind.clone(),
            blocking: p.blocking,
        })
        .collect()
}

/// The one next action: to start the item whose turn is first, a clean one
/// before a speculative one of the same turn (ticket 0281).
fn next_action(
    input: &StatusInput,
    running: &[RunningRow],
    wave: &Wave,
    blocked: &[HeldRow],
    checks: &[CheckRow],
    problems: &[ProblemRow],
) -> String {
    if let Some(c) = checks.first() {
        return format!(
            "Fix {}'s failing {} ({}), then read `shuyi-crew charter` and \
             `shuyi-crew land {} --ack R<n>` again.",
            c.item, c.check, c.reference, c.item
        );
    }
    let turn = |row: &WaveRow| input.plan.turn(&ItemId::new(row.item.as_str()));
    let speculative = wave.speculative.first();
    let clean = wave.run.first();
    if let Some(first) = clean.filter(|c| speculative.is_none_or(|s| turn(c) <= turn(s))) {
        let more = wave.run.len() - 1;
        let also = if more == 0 {
            String::new()
        } else {
            format!(" {more} more can start beside it (next_wave.run).")
        };
        return format!(
            "Start a worker on {} on a branch of its own: `shuyi-crew journal start {}`.{also}",
            first.item, first.item
        );
    }
    if let Some(first) = speculative {
        return format!(
            "Start {} as speculative: it lands after {}.",
            first.item,
            first.after.join(", ")
        );
    }
    if let Some(p) = problems.iter().find(|p| p.blocking) {
        let id = p.reference.trim_start_matches("journal:");
        return format!(
            "Settle {}'s blocking problem {} ({}): fix what it reports, or ask the user when \
             it is theirs, then `shuyi-crew problem {} --resolve {id} --ack R<n>`.",
            p.item, p.reference, p.kind, p.item
        );
    }
    if !running.is_empty() {
        let items: Vec<&str> = running.iter().map(|r| r.item.as_str()).collect();
        return format!(
            "Wait for a running item to report or land: {}.",
            items.join(", ")
        );
    }
    if !wave.held.is_empty() || !blocked.is_empty() {
        return "Nothing can start: every ready item waits (next_wave.held, blocked).".to_owned();
    }
    "Nothing is ready: write a ticket or unblock one.".to_owned()
}

/// The parts [`fit`] cuts, in order: the first is cut first.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Rules,
    Unworded,
    Regroup,
    Threads,
    FollowUps,
    Blocked,
    Held,
    Problems,
    Checks,
    Claims,
    Brief,
    Owed,
    Prs,
}

const ORDER: [Part; 13] = [
    Part::Rules,
    Part::Unworded,
    Part::Regroup,
    Part::Threads,
    Part::FollowUps,
    Part::Blocked,
    Part::Held,
    Part::Problems,
    Part::Checks,
    Part::Claims,
    Part::Brief,
    Part::Owed,
    Part::Prs,
];

/// How long the brief is cut to, in bytes, once it is cut.
const BRIEF_CUT: usize = 160;

/// `status` kept to `budget` bytes as `measure` counts them: the charter's
/// rule ids are cut first, then the unworded items, what to regroup, the
/// inbox's threads, the follow-ups,
/// the blocked rows, the held rows, the
/// failing checks, the running rows' claims, the brief, what is owed, and last the pull requests, each
/// from its end, one at a time, until the answer fits. `limits.cut` says
/// what was cut and where the whole is. When nothing more can be cut, the
/// answer says by how much it is over.
pub fn fit(mut status: Status, budget: usize, measure: impl Fn(&Status) -> usize) -> Status {
    status.limits.budget_bytes = budget as u64;
    let rows = status.running.len();
    let totals = (
        status.charter.rules.len(),
        status.blocked.len(),
        status.next_wave.held.len(),
        status.checks.len(),
        status.problems.len(),
        status.unworded.len(),
        status.prs.len(),
        status.inbox.as_ref().map_or(0, |i| i.threads.len()),
        status.owed.len(),
        status.follow_ups.len(),
        status.regroup.len(),
    );
    let mut notes: [Option<String>; 13] = Default::default();
    let mut claims_cut = 0_usize;
    let note_all = |status: &mut Status, notes: &[Option<String>; 13]| {
        status.limits.cut = notes.iter().flatten().cloned().collect();
    };
    for (slot, part) in ORDER.iter().enumerate() {
        while measure(&status) > budget {
            let cut = match part {
                Part::Rules => status.charter.rules.pop().map(|_| {
                    let (k, n) = (totals.0 - status.charter.rules.len(), totals.0);
                    format!(
                        "charter.rules: {k} of {n} ids cut; `shuyi-crew charter` prints them all"
                    )
                }),
                Part::Unworded => status.unworded.pop().map(|_| {
                    let (k, n) = (totals.5 - status.unworded.len(), totals.5);
                    format!("unworded: {k} of {n} ids cut; `shuyi-crew plan` lists the held items")
                }),
                Part::Regroup => status.regroup.pop().map(|_| {
                    let (k, n) = (totals.10 - status.regroup.len(), totals.10);
                    format!(
                        "regroup: {k} of {n} cut; `shuyi-crew status --budget <bytes>` with more \
                         lists them all"
                    )
                }),
                Part::Threads => status.inbox.as_mut().and_then(|i| {
                    i.threads.pop()?;
                    let (k, n) = (totals.7 - i.threads.len(), totals.7);
                    Some(format!(
                        "inbox.threads: {k} of {n} cut; `shuyi-crew inbox` prints each message"
                    ))
                }),
                Part::Blocked => status.blocked.pop().map(|_| {
                    let (k, n) = (totals.1 - status.blocked.len(), totals.1);
                    format!("blocked: {k} of {n} rows cut; `shuyi-crew plan` lists them all")
                }),
                Part::Held => status.next_wave.held.pop().map(|_| {
                    let (k, n) = (totals.2 - status.next_wave.held.len(), totals.2);
                    format!("next_wave.held: {k} of {n} rows cut; `shuyi-crew plan` lists them all")
                }),
                Part::Problems => status.problems.pop().map(|_| {
                    let (k, n) = (totals.4 - status.problems.len(), totals.4);
                    format!("problems: {k} of {n} rows cut; `shuyi-crew journal` has each problem")
                }),
                Part::Checks => status.checks.pop().map(|_| {
                    let (k, n) = (totals.3 - status.checks.len(), totals.3);
                    format!("checks: {k} of {n} rows cut; `shuyi-crew journal` has each land-step")
                }),
                Part::Claims => status
                    .running
                    .iter_mut()
                    .rev()
                    .find(|r| !r.claimed.is_empty())
                    .map(|r| {
                        r.claimed.clear();
                        claims_cut += 1;
                        format!(
                            "running[].claimed: cut from {claims_cut} of {rows} rows; \
                             `shuyi-crew journal` has each claim"
                        )
                    }),
                Part::Brief => cut_brief(&mut status.brief),
                Part::FollowUps => status.follow_ups.pop().map(|_| {
                    let (k, n) = (totals.9 - status.follow_ups.len(), totals.9);
                    format!("follow_ups: {k} of {n} cut; `shuyi-crew course --report` says each")
                }),
                Part::Owed => status.owed.pop().map(|_| {
                    let (k, n) = (totals.8 - status.owed.len(), totals.8);
                    format!("owed: {k} of {n} cut; `shuyi-crew journal` has each `owed` line")
                }),
                Part::Prs => status.prs.pop().map(|_| {
                    let (k, n) = (totals.6 - status.prs.len(), totals.6);
                    format!("prs: {k} of {n} cut; `shuyi-crew pr <item>` says each")
                }),
            };
            let Some(cut) = cut else { break };
            notes[slot] = Some(cut);
            note_all(&mut status, &notes);
        }
    }
    note_over(&mut status, &notes, budget, measure);
    status
}

/// Says in `limits.cut`, after the `notes`, by how much `status` is still
/// over `budget`, if it is.
fn note_over(
    status: &mut Status,
    notes: &[Option<String>],
    budget: usize,
    measure: impl Fn(&Status) -> usize,
) {
    let size = measure(status);
    if size <= budget {
        return;
    }
    let mut over = size - budget;
    // The note itself is bytes too: say the over it leaves.
    for _ in 0..3 {
        let mut cut: Vec<String> = notes.iter().flatten().cloned().collect();
        cut.push(format!(
            "over the budget by {over} bytes as measured: nothing more is cut"
        ));
        status.limits.cut = cut;
        over = measure(status).saturating_sub(budget);
    }
}

/// Cuts the brief to its first line, then to [`BRIEF_CUT`] bytes; `None`
/// when it is that short already.
fn cut_brief(brief: &mut Option<String>) -> Option<String> {
    let text = brief.as_mut()?;
    let whole = text.len();
    let first = text
        .lines()
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_owned();
    let mut end = first.len().min(BRIEF_CUT);
    while !first.is_char_boundary(end) {
        end -= 1;
    }
    let cut = &first[..end];
    if cut.len() == text.len() {
        return None;
    }
    cut.clone_into(text);
    Some(format!(
        "brief: cut to {} of {whole} bytes; the project's `brief` command prints it whole",
        cut.len()
    ))
}

/// `attended` when the program says nothing, else its word.
fn mode_word(mode: &str) -> String {
    if mode.is_empty() {
        "attended".to_owned()
    } else {
        mode.to_owned()
    }
}

/// The course's and the mode's lines (ticket 3732), onto `out`.
fn course_text(status: &Status, out: &mut String) {
    if let Some(course) = &status.course {
        let named = course.title.as_deref().unwrap_or(&course.goal);
        let fill = if course.fill {
            "idle slots take items off it"
        } else {
            "nothing off it runs"
        };
        let _ = writeln!(
            out,
            "course       {named} ({}: goal `{}`, {} items; {fill})",
            course.reference, course.goal, course.items
        );
    }
    if !status.groups.is_empty() {
        let groups: Vec<String> = status
            .groups
            .iter()
            .map(|g| {
                let line = g
                    .line
                    .as_deref()
                    .map_or_else(String::new, |l| format!(": {l}"));
                format!("{} ({}){line}", g.name, g.items.join(", "))
            })
            .collect();
        let _ = writeln!(out, "groups       {}", groups.join("; "));
    }
    for n in &status.next {
        let said = [alloc::vec![n.name()], n.blockers()].concat();
        let _ = writeln!(out, "marked next  {}", said.join("; "));
    }
    for l in &status.lines {
        let _ = writeln!(out, "line         {}: {}", l.item, l.line);
    }
    if !status.unworded.is_empty() {
        let _ = writeln!(
            out,
            "unworded     {}: held with no line for the user (`shuyi-crew groups --line`)",
            status.unworded.join(" ")
        );
    }
    for r in &status.regroup {
        let _ = writeln!(out, "regroup:     {}", r.line);
    }
    if status.course.is_some() || status.mode != "attended" {
        let said = if status.mode == "hands-off" {
            "hands-off: what needs the user is held, not asked"
        } else {
            "attended: what needs the user is asked as it is ready"
        };
        let _ = writeln!(out, "mode         {said}");
    }
}

/// The pull requests' lines, what is owed (ticket 0136) and the unread
/// messages' (ticket 0167), onto
/// `out`.
fn mail_text(status: &Status, out: &mut String) {
    for pr in &status.prs {
        let _ = writeln!(out, "pr           {}", pr.line);
    }
    for o in &status.owed {
        let due = if o.is_due { "due now, " } else { "" };
        let _ = writeln!(
            out,
            "owed         {} to {}, {due}{}: {}",
            o.id, o.to, o.due, o.what
        );
    }
    for f in &status.follow_ups {
        let kind = match f.kind {
            FollowUpKind::Pending => "not taken yet",
            FollowUpKind::Taken => "taken on",
            FollowUpKind::Held => "held",
            FollowUpKind::LeftOut => "left out",
            FollowUpKind::Idea => "proposed, not ticketed",
        };
        let _ = writeln!(out, "follow-up    {kind}: {}", f.line);
    }
    for w in &status.wakes {
        let how = w.address.as_ref().map_or_else(
            || "unreachable: it reads it at its next call".to_owned(),
            |a| format!("wake {a}: `shuyi-crew woke`"),
        );
        let _ = writeln!(
            out,
            "waiter       {} on {} waits on {}, landed ({}); {how}",
            w.item, w.run, w.landed, w.reference
        );
    }
    let Some(inbox) = &status.inbox else { return };
    let _ = writeln!(
        out,
        "inbox        {} unread from {}: `shuyi-crew inbox`",
        inbox.unread, inbox.oldest
    );
    for t in &inbox.threads {
        let with = t
            .item
            .as_ref()
            .map_or_else(|| t.run.clone(), |i| format!("{i} on {}", t.run));
        let _ = writeln!(
            out,
            "thread       {} with {with}: {} unread",
            t.reference, t.unread
        );
    }
}

/// The cap's line, when it was measured.
fn cap_text(status: &Status, out: &mut String) {
    let Some(cap) = &status.cap else {
        return;
    };
    let agents = cap.agents.map_or_else(
        || "no agent count".to_owned(),
        |n| format!("{n} agent{}", if n == 1 { "" } else { "s" }),
    );
    let _ = writeln!(
        out,
        "cap          {} ({agents}; the machine fits {}, {} binds; the {} count is the cap{})",
        cap.cap,
        cap.sessions,
        cap.sessions_bound,
        cap.bound,
        cap.memory
            .as_ref()
            .map_or_else(String::new, MemoryLine::words)
    );
}

/// `status` as text, its digest `digest` first. Deterministic: the same
/// status and digest give the same bytes.
pub fn text(status: &Status, digest: &str) -> String {
    let mut out = String::new();
    let age = |last: &Option<String>, age: u64| match last {
        Some(r) => format!("{r}, {age} events ago"),
        None => format!("no event, {age} events in the journal"),
    };
    let _ = writeln!(out, "status       {digest}");
    if let Some(brief) = &status.brief {
        for (i, line) in brief.lines().enumerate() {
            let head = if i == 0 { "brief" } else { "" };
            let _ = writeln!(out, "{head:<12} {line}");
        }
    }
    course_text(status, &mut out);
    let c = &status.charter;
    let _ = writeln!(
        out,
        "charter      {} ({} rules): `shuyi-crew charter` prints them and a read id",
        c.digest, c.rule_count
    );
    if !c.rules.is_empty() {
        let _ = writeln!(out, "rules        {}", c.rules.join(" "));
    }
    cap_text(status, &mut out);
    mail_text(status, &mut out);
    for r in &status.running {
        let _ = write!(
            out,
            "running      {} on {} ({})",
            r.item,
            r.branch,
            age(&r.last, r.age)
        );
        if !r.claimed.is_empty() {
            let _ = write!(out, "; holds {}", r.claimed.join(" "));
        }
        out.push('\n');
    }
    for r in &status.next_wave.run {
        let _ = writeln!(out, "run          {} ({})", r.item, age(&r.last, r.age));
    }
    for r in &status.next_wave.speculative {
        let _ = writeln!(
            out,
            "speculative  {}, lands after {} ({})",
            r.item,
            r.after.join(", "),
            age(&r.last, r.age)
        );
    }
    for r in &status.next_wave.held {
        let _ = writeln!(out, "held         {} ({})", r.why, age(&r.last, r.age));
    }
    for r in &status.blocked {
        let _ = writeln!(out, "blocked      {} ({})", r.why, age(&r.last, r.age));
    }
    for p in &status.problems {
        let hold = if p.blocking { ", blocking" } else { "" };
        let _ = writeln!(
            out,
            "problem      {} of {}: {}{hold}",
            p.reference, p.item, p.kind
        );
    }
    for c in &status.checks {
        let code = c.code.map_or_else(String::new, |n| format!(", exit {n}"));
        let _ = writeln!(
            out,
            "failing      {}'s {} ({}{code})",
            c.item, c.check, c.reference
        );
    }
    if let Some(p) = &status.playtest {
        let _ = writeln!(out, "playtest     {p}");
    }
    for q in &status.questions {
        let _ = writeln!(out, "question     {q}");
    }
    let _ = writeln!(out, "next         {}", status.next_action);
    let _ = write!(out, "limits       {} bytes", status.limits.budget_bytes);
    if status.limits.cut.is_empty() {
        out.push_str("; nothing cut\n");
    } else {
        out.push('\n');
        for cut in &status.limits.cut {
            let _ = writeln!(out, "cut          {cut}");
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Edge, Held, Why};
    use crate::order::{Place, Priority};
    use alloc::vec;

    fn plan(run: &[&str], held: &[(&str, Code)]) -> Plan {
        let mut p = Plan::new();
        p.run = run.iter().map(|i| ItemId::from(*i)).collect();
        p.held = held
            .iter()
            .map(|(i, code)| Held::new(*i, Why::new(*code, format!("{i} waits: for a reason"))))
            .collect();
        p
    }

    fn input(n: usize) -> StatusInput {
        let held: Vec<(String, Code)> = (0..n)
            .map(|i| {
                let code = if i % 2 == 0 {
                    Code::Blocked
                } else {
                    Code::Score
                };
                (format!("{:04}", 100 + i), code)
            })
            .collect();
        let held: Vec<(&str, Code)> = held.iter().map(|(i, c)| (i.as_str(), *c)).collect();
        StatusInput {
            brief: Some("One pane for a whole game.\nThe second line.".to_owned()),
            charter: "sha256:abc".to_owned(),
            rules: (0..30).map(|i| format!("D-2026-10-14.{i}")).collect(),
            cap: Some(CapLine {
                cap: 2,
                agents: Some(4),
                sessions: 2,
                bound: "machine".to_owned(),
                sessions_bound: "disk".to_owned(),
                memory: Some(MemoryLine {
                    mib: 3584,
                    from: "learned".to_owned(),
                    runs: 7,
                }),
            }),
            running: vec![RunningIn {
                item: "0001".to_owned(),
                branch: "t0001".to_owned(),
                claimed: vec!["path:a.rs".to_owned(), "rules".to_owned()],
                last: Some(3),
            }],
            plan: plan(&["0002"], &held),
            last: BTreeMap::from([("0100".to_owned(), 2)]),
            checks: vec![],
            events: 9,
            problems: vec![],
            course: None,
            mode: String::new(),
            groups: vec![],
            next: vec![],
            lines: vec![],
            regroup: vec![],
            prs: vec![],
            inbox: None,
            owed: vec![],
            follow_ups: vec![],
            wakes: Vec::new(),
        }
    }

    /// Ticket 0167: the inbox is left out when nothing is unread, and its
    /// threads are cut, never its count.
    #[test]
    fn the_inbox_names_its_threads_and_keeps_its_count_when_they_are_cut() {
        let quiet = status(&input(0), BUDGET);
        assert!(!text(&quiet, "sha256:0").contains("inbox"));
        let mut i = input(0);
        i.rules.clear();
        i.inbox = Some(InboxLine {
            unread: 40,
            oldest: "journal:E4".to_owned(),
            threads: (0..20)
                .map(|n| ThreadRow {
                    reference: format!("journal:E{}", 4 + n),
                    run: if n == 0 { "main" } else { "t0003" }.to_owned(),
                    item: (n > 0).then(|| "0003".to_owned()),
                    unread: 2,
                })
                .collect(),
        });
        let whole = status(&i, BUDGET);
        let t = text(&whole, "sha256:0");
        assert!(t.contains("inbox        40 unread from journal:E4"), "{t}");
        assert!(
            t.contains("thread       journal:E4 with main: 2 unread"),
            "{t}"
        );
        assert!(
            t.contains("thread       journal:E5 with 0003 on t0003: 2 unread"),
            "{t}"
        );
        let budget = bytes(&whole) - 100;
        let cut = fit(whole, budget, bytes);
        assert!(bytes(&cut) <= budget);
        let inbox = cut.inbox.unwrap_or_default();
        assert_eq!(inbox.unread, 40);
        assert!(!inbox.threads.is_empty() && inbox.threads.len() < 20);
        assert!(cut.limits.cut[0].starts_with("inbox.threads: "));
    }

    #[test]
    fn an_open_problem_is_listed_and_a_blocking_one_is_the_next_action_when_nothing_starts() {
        let mut i = input(0);
        i.plan = plan(&[], &[]);
        i.running.clear();
        i.problems = vec![
            ProblemIn {
                event: 7,
                item: "0003".to_owned(),
                kind: "ticket".to_owned(),
                blocking: false,
            },
            ProblemIn {
                event: 8,
                item: "0002".to_owned(),
                kind: "env".to_owned(),
                blocking: true,
            },
        ];
        let s = status(&i, BUDGET);
        assert_eq!(s.problems.len(), 2);
        assert_eq!(s.problems[1].reference, "journal:E8");
        assert!(s.next_action.contains("--resolve E8"), "{}", s.next_action);
        let t = text(&s, "sha256:0");
        assert!(
            t.contains("problem      journal:E8 of 0002: env, blocking"),
            "{t}"
        );
        assert!(
            t.contains("problem      journal:E7 of 0003: ticket\n"),
            "{t}"
        );
    }

    fn bytes(s: &Status) -> usize {
        text(s, "sha256:0").len()
    }

    #[test]
    fn rows_carry_their_age_in_events() {
        let s = status(&input(4), BUDGET);
        assert_eq!(s.running[0].age, 6);
        assert_eq!(s.running[0].last.as_deref(), Some("journal:E3"));
        // 0100 is blocked (even), its last event E2; 0101 has none.
        assert_eq!(s.blocked[0].item, "0100");
        assert_eq!(s.blocked[0].age, 7);
        assert_eq!(s.next_wave.held[0].item, "0101");
        assert_eq!(s.next_wave.held[0].last, None);
        assert_eq!(s.next_wave.held[0].age, 9);
        let mut later = input(4);
        later.events = 12;
        assert_eq!(status(&later, BUDGET).blocked[0].age, 10);
    }

    #[test]
    fn the_cut_order_is_rules_then_unworded_then_blocked_then_held_then_claims_then_brief() {
        let whole = status(&input(40), BUDGET);
        let full = bytes(&whole);
        // Just under the whole: only rule ids go.
        let s = fit(whole.clone(), full - 1, bytes);
        assert!(s.charter.rules.len() < 30 && !s.charter.rules.is_empty());
        assert_eq!(s.blocked.len(), 20);
        assert!(
            s.limits.cut[0].starts_with("charter.rules: "),
            "{:?}",
            s.limits
        );
        // At every budget, a part is cut only once the parts before it are
        // gone, and what is kept fits.
        for budget in (300..full).step_by(23) {
            let s = fit(whole.clone(), budget, bytes);
            let gone = [
                s.charter.rules.is_empty(),
                s.unworded.is_empty(),
                s.blocked.is_empty(),
                s.next_wave.held.is_empty(),
                s.running[0].claimed.is_empty(),
                s.brief.as_deref() == Some("One pane for a whole game."),
            ];
            let touched = [
                s.charter.rules.len() < 30,
                s.unworded.len() < 40,
                s.blocked.len() < 20,
                s.next_wave.held.len() < 20,
                s.running[0].claimed.is_empty(),
                s.brief.as_deref() != whole.brief.as_deref(),
            ];
            for later in 1..gone.len() {
                if touched[later] {
                    assert!(gone[..later].iter().all(|g| *g), "{budget}: {:?}", s.limits);
                }
            }
            let over = s
                .limits
                .cut
                .iter()
                .any(|c| c.starts_with("over the budget"));
            assert_eq!(bytes(&s) > budget, over, "{budget}: {:?}", s.limits);
        }
        // Tight: everything that can go goes, in order.
        let s = fit(whole.clone(), 300, bytes);
        assert_eq!(s.brief.as_deref(), Some("One pane for a whole game."));
        let cuts: Vec<&str> = s
            .limits
            .cut
            .iter()
            .map(|c| c.split(':').next().unwrap_or(""))
            .collect();
        assert_eq!(
            cuts[..6],
            [
                "charter.rules",
                "unworded",
                "blocked",
                "next_wave.held",
                "running[].claimed",
                "brief"
            ]
        );
        assert!(cuts[6].starts_with("over the budget by "), "{cuts:?}");
        // The run list is never cut: a budget too small says it is over.
        let s = fit(whole, 50, bytes);
        assert_eq!(s.next_wave.run.len(), 1);
        let last = s.limits.cut.last().cloned().unwrap_or_default();
        assert!(last.starts_with("over the budget by "), "{last}");
    }

    #[test]
    fn the_groups_and_lines_in_force_are_given_back_with_what_is_unworded() {
        let mut i = input(4);
        i.groups = vec![GroupLine {
            name: "lighting".to_owned(),
            items: vec!["0100".to_owned(), "0101".to_owned()],
            line: Some("after your answer".to_owned()),
        }];
        i.lines = vec![ItemLine {
            item: "0102".to_owned(),
            line: "after lighting".to_owned(),
        }];
        let s = status(&i, BUDGET);
        assert_eq!(s.unworded, ["0103"]);
        let t = text(&s, "d");
        assert!(
            t.contains("groups       lighting (0100, 0101): after your answer\n"),
            "{t}"
        );
        assert!(t.contains("line         0102: after lighting\n"), "{t}");
        assert!(t.contains("unworded     0103: held with no line"), "{t}");
    }

    /// Groups of the sizes `of`, on a course of their items and `loose`
    /// more in none; the items' ids count up.
    fn grouped(of: &[usize], loose: usize) -> (Vec<String>, Vec<Group>) {
        let mut items: Vec<String> = Vec::new();
        let mut groups = Vec::new();
        for (g, size) in of.iter().enumerate() {
            let from = items.len();
            items.extend((from..from + size).map(|i| format!("{i:04}")));
            groups.push(Group {
                named: 0,
                name: format!("g{g}"),
                items: items[from..].to_vec(),
                line: None,
            });
        }
        let from = items.len();
        items.extend((from..from + loose).map(|i| format!("{i:04}")));
        (items, groups)
    }

    /// What [`regroup`] reports of [`grouped`]: each kind with its item or
    /// group.
    fn reported(of: &[usize], loose: usize) -> Vec<(RegroupKind, String)> {
        let (items, groups) = grouped(of, loose);
        regroup(&items, &groups, |_| false)
            .into_iter()
            .map(|r| (r.kind, r.group.or(r.item).unwrap_or_default()))
            .collect()
    }

    /// Ticket 0152: the course of the user's screenshot, and the same
    /// items in five even groups.
    #[test]
    fn the_screenshots_course_is_reported_and_five_even_groups_are_not() {
        let of = |kind, name: &str| (kind, name.to_owned());
        assert_eq!(
            reported(&[11, 4, 2, 2, 2, 1, 1], 1),
            [
                of(RegroupKind::Ungrouped, "0023"),
                of(RegroupKind::Alone, "g5"),
                of(RegroupKind::Alone, "g6"),
                of(RegroupKind::Crowded, "g0"),
                of(RegroupKind::Many, ""),
            ]
        );
        assert_eq!(reported(&[5, 5, 5, 5, 4], 0), []);
        assert_eq!(reported(&[1], 0), []);
        assert_eq!(reported(&[3], 0), []);
    }

    #[test]
    fn each_regroup_rule_holds_at_its_boundary() {
        let kinds = |of: &[usize], loose| -> Vec<RegroupKind> {
            reported(of, loose).into_iter().map(|(k, _)| k).collect()
        };
        // In no group: said once any group is named.
        assert_eq!(kinds(&[], 3), []);
        assert_eq!(kinds(&[2], 1), [RegroupKind::Ungrouped]);
        // Alone: from two items on.
        assert_eq!(kinds(&[1, 2], 0), [RegroupKind::Alone]);
        // Twice the mean is not crowded, one more is.
        assert_eq!(kinds(&[6, 2, 2, 2], 0), []);
        assert_eq!(kinds(&[7, 2, 2, 2], 0), [RegroupKind::Crowded]);
        // Eight is not, nine is, up to 48 items; then a sixth of them.
        assert_eq!(kinds(&[8, 8], 0), []);
        assert_eq!(kinds(&[9, 9], 0), [RegroupKind::Crowded; 2]);
        assert_eq!(kinds(&[8; 6], 0), []);
        assert_eq!(kinds(&[9, 8, 8, 8, 8, 7], 0), [RegroupKind::Crowded]);
        assert_eq!(kinds(&[9, 8, 8, 8, 8, 8], 0), []);
        // Six groups are not too many, seven are.
        assert_eq!(kinds(&[2; 6], 0), []);
        assert_eq!(kinds(&[2; 7], 0), [RegroupKind::Many]);
        // Every size of course has a grouping that reports nothing.
        for n in 1..200_usize {
            let g = if n < 12 { n.div_ceil(8) } else { 6 };
            let even: Vec<usize> = (0..g).map(|i| n / g + usize::from(i < n % g)).collect();
            assert_eq!(kinds(&even, 0), [], "{n}: {even:?}");
        }
    }

    #[test]
    fn landed_items_are_not_counted_and_leave_no_group_alone() {
        let (items, groups) = grouped(&[3, 9, 1], 1);
        let rows = |landed: &[&str]| -> Vec<String> {
            regroup(&items, &groups, |i| landed.contains(&i))
                .into_iter()
                .map(|r| r.line)
                .collect()
        };
        assert_eq!(
            rows(&[]),
            [
                "0013 is in no group: put it in one of g0 (3), g1 (9), g2 (1)",
                "`g2` holds only 0012: put it in one of g0 (3), g1 (9), or widen one to hold it",
                "`g1` holds 9 of the 14 items left: split it, or move some to a smaller group",
            ]
        );
        // g0 is down to one item, g1 to four, and the loose one landed.
        let most = [
            "0000", "0001", "0003", "0004", "0005", "0006", "0007", "0012", "0013",
        ];
        assert_eq!(rows(&most), Vec::<String>::new());
        let all: Vec<&str> = items.iter().map(String::as_str).collect();
        assert_eq!(rows(&all), Vec::<String>::new());
        // With every grouped item landed, the groups are still offered.
        assert_eq!(
            rows(&all[..13]),
            ["0013 is in no group: put it in one of g0 (0), g1 (0), g2 (0)"]
        );
    }

    #[test]
    fn what_to_regroup_is_said_a_line_each_and_cut_after_the_unworded() {
        let (items, groups) = grouped(&[2, 2], 30);
        let mut i = input(4);
        i.regroup = regroup(&items, &groups, |_| false);
        let whole = status(&i, BUDGET);
        let t = text(&whole, "d");
        assert!(
            t.contains("regroup:     0004 is in no group: put it in one of g0 (2), g1 (2)\n"),
            "{t}"
        );
        let s = fit(whole, 1_800, bytes);
        assert!(bytes(&s) <= 1_800, "{:?}", s.limits);
        assert!(s.unworded.is_empty() && s.regroup.len() < 30);
        assert!(
            s.limits.cut.iter().any(|c| c.starts_with("regroup: ")),
            "{:?}",
            s.limits
        );
        assert_eq!(s.blocked.len(), 2);
    }

    #[test]
    fn a_budget_it_fits_cuts_nothing() {
        let whole = status(&input(2), BUDGET);
        let s = fit(whole.clone(), BUDGET, bytes);
        assert_eq!(s, whole);
        assert!(text(&s, "d").contains("nothing cut"));
    }

    #[test]
    fn the_answer_is_the_same_bytes_from_the_same_input() {
        let a = text(&fit(status(&input(40), BUDGET), 2_000, bytes), "d");
        let b = text(&fit(status(&input(40), BUDGET), 2_000, bytes), "d");
        assert_eq!(a, b);
    }

    /// Guard of the single-snapshot fix: a plan read before `0002`
    /// started, with runs read after, still never lists `0002` both as
    /// running and in the next wave, nor tells a conductor to start it.
    #[test]
    fn a_running_item_is_never_in_the_next_wave() {
        let mut i = input(0);
        i.running[0].item = "0002".to_owned();
        i.plan = plan(&["0002", "0003"], &[("0002", Code::Cap)]);
        i.plan.speculative = vec![ItemId::from("0002")];
        let s = status(&i, BUDGET);
        let ids = |rows: &[WaveRow]| rows.iter().map(|r| r.item.clone()).collect::<Vec<_>>();
        assert_eq!(ids(&s.next_wave.run), ["0003"]);
        assert_eq!(s.next_wave.speculative, Vec::<WaveRow>::new());
        assert!(s.next_wave.held.is_empty() && s.blocked.is_empty());
        assert!(
            s.next_action.starts_with("Start a worker on 0003"),
            "{}",
            s.next_action
        );
    }

    #[test]
    fn the_next_action_follows_the_state() {
        let mut i = input(0);
        assert!(
            status(&i, BUDGET)
                .next_action
                .starts_with("Start a worker on 0002")
        );
        i.checks = vec![CheckIn {
            item: "0001".to_owned(),
            step: "checks".to_owned(),
            event: 7,
            code: Some(1),
        }];
        assert_eq!(
            status(&i, BUDGET).next_action,
            "Fix 0001's failing checks (journal:E7), then read `shuyi-crew charter` and \
             `shuyi-crew land 0001 --ack R<n>` again."
        );
        i.checks.clear();
        i.plan = plan(&[], &[("0003", Code::Cap)]);
        assert!(
            status(&i, BUDGET)
                .next_action
                .starts_with("Wait for a running item")
        );
        i.running.clear();
        assert!(
            status(&i, BUDGET)
                .next_action
                .starts_with("Nothing can start")
        );
        i.plan = Plan::new();
        assert!(
            status(&i, BUDGET)
                .next_action
                .starts_with("Nothing is ready")
        );
        i.plan = plan(&[], &[]);
        i.plan.speculative = vec![ItemId::from("0004")];
        i.plan.edges = vec![Edge::new(
            "0002",
            "0004",
            EdgeKind::Soft,
            Why::new(Code::Score, "0004 waits: score"),
        )];
        assert_eq!(
            status(&i, BUDGET).next_action,
            "Start 0004 as speculative: it lands after 0002."
        );
        // A clean item goes first, but not before an earlier group's.
        i.plan.run = vec![ItemId::from("0003")];
        let said = status(&i, BUDGET).next_action;
        assert!(said.starts_with("Start a worker on 0003"), "{said}");
        let group = |name: &str, item: &str| {
            Place::new(Priority::Group(name.to_owned()), vec![ItemId::from(item)])
        };
        i.plan.places = vec![group("a", "0004"), group("b", "0003")];
        let said = status(&i, BUDGET).next_action;
        assert!(said.starts_with("Start 0004 as speculative"), "{said}");
    }
}
