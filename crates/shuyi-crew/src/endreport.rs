//! `shuyi-crew course --report`: the loop's end report, written for the
//! user (ticket 3732), who reads no code and wants no technical question.
//!
//! Its form: one outcome sentence (landed N of M; what is open and why);
//! then what the user must do, one plain sentence and one action each,
//! the one that frees the most first; then the problems reported and the
//! redone items; then what was assumed or turned on, each with how to turn
//! it off; then where the details are. No hold code and no ref appears
//! without a plain clause saying what it means: a journal event is always
//! "journal event E12" and what it records.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use shuyi_crew::answers::{GraphV1, HumanV1};
use shuyi_crew_plan::{Attention, Code, FollowUpKind, Plan};

use crate::config::Config;
use crate::course::{self, Now};
use crate::plan;
use crate::problem;
use crate::store::{Event, Kind, open_starts, paused, start_item};

/// What the report is written from.
pub struct Input<'a> {
    /// The course in force, if any.
    pub course: Option<&'a Now>,
    /// The plan now.
    pub plan: &'a Plan,
    /// The project's graph, when it names one.
    pub listing: Option<&'a GraphV1>,
    /// The journal.
    pub events: &'a [Event],
    /// The retry bound, and whether `shuyi-crew.ron` set it.
    pub bound: (u32, bool),
    /// The user's attention.
    pub attention: Attention,
    /// The items whose run only waits, for its merge or the land lock
    /// (ticket 0195).
    pub waiting: Vec<String>,
    /// The landed items whose follow-ups aren't on the course yet (ticket
    /// 0055).
    pub pending: Vec<String>,
}

/// The end report of the project in `root`.
pub fn run(root: &Path, config: &Config) -> Result<String, String> {
    // What landed since the last call is told first: its follow-ups join the
    // course as this plans (ticket 0055).
    crate::landed::sweep(root, config);
    let planned = plan::wave(root, config, None, None, None)?;
    let listing = course::listing(root, config)?;
    let now = course::now(&planned.events);
    let input = Input {
        course: now.as_ref(),
        plan: &planned.plan,
        listing: listing.as_ref(),
        events: &planned.events,
        bound: (
            config.retry.bound,
            config.retry.bound != crate::config::RETRY_BOUND,
        ),
        attention: course::attention(&planned.events),
        waiting: planned.waiting.iter().map(|w| w.item.clone()).collect(),
        pending: crate::grown::pending(root, &planned.events),
    };
    Ok(render(&input))
}

/// What the user must do about one item.
struct Ask {
    frees: usize,
    id: String,
    text: String,
}

/// The held items, sorted: what the user must do (the one that frees the
/// most first), how many of those failed, and how many wait on other work.
struct Held {
    asks: Vec<Ask>,
    failed: usize,
    blocked: usize,
}

/// The report of `input`.
pub fn render(input: &Input<'_>) -> String {
    let held = held(input);
    let mut out = outcome(input, &held);
    if !held.asks.is_empty() {
        out.push_str("\nWhat you need to do, the one that frees the most first:\n");
        for ask in &held.asks {
            let _ = writeln!(out, "- {}", ask.text);
        }
    }
    out.push_str(&follow_ups(input));
    out.push_str(&owed(input));
    out.push_str(&problems(input));
    out.push_str(&unwatched(input));
    out.push_str(&redone(input));
    out.push_str(&assumed(input));
    out.push_str(
        "\nThe details: `shuyi-crew status` for the state now, `shuyi-crew journal` for every event.\n",
    );
    out
}

/// What became of the follow-ups the course's work left (ticket 0055): the
/// ones taken, the ones held and what frees each, the ones left out, the
/// ideas nobody ticketed.
fn follow_ups(input: &Input<'_>) -> String {
    let titles: BTreeMap<String, String> = input
        .listing
        .iter()
        .flat_map(|l| &l.items)
        .filter_map(|i| Some((i.id.clone(), i.title.clone()?)))
        .collect();
    let rows = crate::grown::rows(
        input.events,
        input.plan,
        &titles,
        &input.waiting,
        &input.pending,
    );
    let mut out = String::new();
    for (kind, heading) in [
        (FollowUpKind::Pending, "Follow-ups not on the course yet:"),
        (
            FollowUpKind::Taken,
            "Follow-ups the finished work left, taken on:",
        ),
        (FollowUpKind::Held, "Follow-ups held:"),
        (
            FollowUpKind::LeftOut,
            "Follow-ups left for another milestone:",
        ),
        (
            FollowUpKind::Idea,
            "Proposed, not ticketed, so nothing runs for them:",
        ),
    ] {
        let mut of = rows.iter().filter(|r| r.kind == kind).peekable();
        if of.peek().is_some() {
            let _ = writeln!(out, "\n{heading}");
        }
        for row in of {
            let _ = writeln!(out, "- {}", row.line);
        }
    }
    out
}

/// What is owed and not closed (ticket 0136), under a heading of its own:
/// a course doesn't end with a promise unsaid.
fn owed(input: &Input<'_>) -> String {
    let rows = crate::owed::rows(input.events, true);
    if rows.is_empty() {
        return String::new();
    }
    let mut out = "\nWhat was promised and isn't done yet:\n".to_owned();
    for row in rows {
        let to = if row.to == "user" {
            "you".to_owned()
        } else {
            crate::owed::whom(&row)
        };
        let _ = writeln!(
            out,
            "- {} (promised to {to}: journal event {}).",
            row.what, row.id
        );
    }
    out
}

/// `id`, with its title when the project gives one.
fn title_of(input: &Input<'_>, id: &str) -> String {
    input
        .listing
        .and_then(|l| l.items.iter().find(|i| i.id == id))
        .and_then(|i| i.title.clone())
        .map_or_else(|| id.to_owned(), |t| format!("{id} ({t})"))
}

/// Whether the report counts `id`: an item of the course, or any without
/// one.
fn counted(input: &Input<'_>, id: &str) -> bool {
    input.course.is_none_or(|c| c.items.iter().any(|i| i == id))
}

/// The course's held items (every held item without a course), sorted.
fn held(input: &Input<'_>) -> Held {
    let mut held = Held {
        asks: Vec::new(),
        failed: 0,
        blocked: 0,
    };
    for h in &input.plan.held {
        let id = h.item.as_str();
        if !counted(input, id) {
            continue;
        }
        let frees = frees(input.listing, id);
        let freeing = match frees {
            0 => String::new(),
            1 => "; doing it frees 1 more item".to_owned(),
            n => format!("; doing it frees {n} more items"),
        };
        let name = title_of(input, id);
        let text = match h.why.code {
            Code::Human | Code::HandsOff => match need(input.listing, id) {
                Some(HumanV1::Decision) => format!(
                    "{name} needs a design decision from you before it can start{freeing}.\n  Action: answer its question; I ask them three at a time."
                ),
                Some(HumanV1::Setup) => format!(
                    "{name} needs a setup step only you can take, before it can start{freeing}.\n  Action: follow its setup checklist in order, then tell me it is done."
                ),
                _ => format!(
                    "{name} is built and waits for you to look at its result before it goes in{freeing}.\n  Action: look at its result, then say \"sign off {id}\", or what to change."
                ),
            },
            Code::Parked => format!(
                "{name} is parked: it starts only when you say so{freeing}.\n  Action: say whether to start it."
            ),
            // One a follow-up waits on is freed with it: one question.
            Code::FollowUpDepth if !freed_with_another(input, id) => {
                format!(
                    "{name} was found while doing follow-up work, further from your goal than a course goes by itself{freeing}.\n  Action: say \"add {id}\" to have it done in this course."
                )
            }
            Code::Failed => {
                held.failed += 1;
                failed_text(input, id, &name, &freeing)
            }
            _ => {
                held.blocked += 1;
                continue;
            }
        };
        held.asks.push(Ask {
            frees,
            id: id.to_owned(),
            text,
        });
    }
    held.asks
        .sort_by(|a, b| b.frees.cmp(&a.frees).then_with(|| a.id.cmp(&b.id)));
    held
}

/// Whether `id` joined the course only for a follow-up that still waits on
/// it: naming that one frees both.
fn freed_with_another(input: &Input<'_>, id: &str) -> bool {
    let waits = |on: &Now, i: &shuyi_crew::answers::GraphItem| {
        on.items.contains(&i.id) && i.waits_for.iter().any(|w| w == id)
    };
    input.course.is_some_and(|c| {
        crate::grown::is_a_blocker(input.events, c, id)
            && input
                .listing
                .is_some_and(|l| l.items.iter().any(|i| waits(c, i)))
    })
}

/// What the user must do about `id`, held `failed`.
fn failed_text(input: &Input<'_>, id: &str, name: &str, freeing: &str) -> String {
    let attempts = course::attempts(input.events, id);
    let last = attempts
        .last
        .as_deref()
        .and_then(|l| input.events.iter().find(|e| e.id == l))
        .map_or_else(String::new, |e| {
            format!(
                " Its last failure is journal event {}, the record of {}.",
                e.id,
                what_failed(e)
            )
        });
    format!(
        "{name} failed {} times, its first run and its {} fix attempts, so it was set aside while the rest went on{freeing}.{last}\n  Action: fix the cause, then ask me to clear it so it runs again.",
        attempts.failed, input.bound.0
    )
}

/// The items a run works now: an open start the plan neither offers again
/// nor holds, that doesn't only wait, isn't paused, and not landed.
fn at_work(input: &Input<'_>, landed: &BTreeSet<String>) -> usize {
    let planned: BTreeSet<&str> = ready(input)
        .chain(input.plan.held.iter().map(|h| h.item.as_str()))
        .chain(input.waiting.iter().map(String::as_str))
        .collect();
    let working: BTreeSet<&str> = open_starts(input.events)
        .into_iter()
        .filter(|s| paused(input.events, s).is_none())
        .filter_map(start_item)
        .map(String::as_str)
        .filter(|id| counted(input, id) && !planned.contains(id) && !landed.contains(*id))
        .collect();
    working.len()
}

/// The items whose open run is paused (ticket 0130), not landed.
fn paused_items(input: &Input<'_>, landed: &BTreeSet<String>) -> usize {
    let items: BTreeSet<&String> = open_starts(input.events)
        .into_iter()
        .filter(|s| paused(input.events, s).is_some())
        .filter_map(start_item)
        .filter(|id| counted(input, id) && !landed.contains(*id))
        .collect();
    items.len()
}

/// The items the plan would start now, of those the report counts.
fn ready<'a>(input: &'a Input<'_>) -> impl Iterator<Item = &'a str> {
    input
        .plan
        .run
        .iter()
        .chain(&input.plan.speculative)
        .map(shuyi_crew_plan::ItemId::as_str)
        .filter(|id| counted(input, id))
}

/// The outcome sentence: landed N of M; what is open and why. Each item is
/// counted once (ticket 0182): the plan leaves a landed one out.
fn outcome(input: &Input<'_>, held: &Held) -> String {
    let landed = landed(input);
    let at_work = at_work(input, &landed);
    let ready = ready(input).count();
    let waiting_on_you = held.asks.len() - held.failed;
    let mut open: Vec<String> = Vec::new();
    if waiting_on_you > 0 {
        open.push(format!("{waiting_on_you} wait on you"));
    }
    if held.failed > 0 {
        open.push(format!(
            "{} failed too often and were set aside",
            held.failed
        ));
    }
    if held.blocked > 0 {
        open.push(format!("{} wait on other work", held.blocked));
    }
    if at_work > 0 {
        open.push(format!("{at_work} are being worked on"));
    }
    let paused = paused_items(input, &landed);
    if paused > 0 {
        open.push(format!("{paused} are paused"));
    }
    let to_land: BTreeSet<&String> = input
        .waiting
        .iter()
        .filter(|id| counted(input, id) && !landed.contains(*id))
        .collect();
    if !to_land.is_empty() {
        open.push(format!("{} are done and wait to land", to_land.len()));
    }
    if ready > 0 {
        open.push(format!("{ready} are ready to run"));
    }
    if !input.pending.is_empty() {
        let n = input.pending.len();
        open.push(format!("{n} landed with follow-ups still to take on"));
    }
    let open = if open.is_empty() {
        "nothing is left open".to_owned()
    } else {
        format!("open: {}", open.join(", "))
    };
    match input.course {
        Some(c) => format!(
            "Landed {} of {} items for \"{}\"; {open}.\n",
            landed.len(),
            c.items.len(),
            c.title.as_deref().unwrap_or(&c.goal)
        ),
        None => format!("Landed {} items; {open}.\n", landed.len()),
    }
}

/// The problems the runs reported, not yet resolved.
fn problems(input: &Input<'_>) -> String {
    let mut out = String::new();
    let open = problem::open_problems(input.events);
    if open.is_empty() {
        return out;
    }
    out.push_str("\nProblems the runs reported, not yet resolved:\n");
    for e in open {
        if let Kind::Problem {
            item,
            class,
            what,
            blocking,
            ..
        } = &e.kind
        {
            let kind = match class.as_str() {
                "env" => "an environment",
                "tool" => "a tool",
                "ticket" => "a ticket",
                _ => "a",
            };
            let holds = if *blocking {
                ", which holds it until resolved"
            } else {
                ""
            };
            let _ = writeln!(
                out,
                "- Journal event {} reports {kind} problem with {}{holds}: {what}",
                e.id,
                title_of(input, item)
            );
        }
    }
    out
}

/// What the user was told of open pull requests that nobody watched, since
/// the course began (ticket 0257).
fn unwatched(input: &Input<'_>) -> String {
    if input.course.is_none() {
        return String::new();
    }
    let ended = |e: &Event| matches!(e.kind, Kind::CourseEnded {});
    let from = input.events.iter().rposition(ended).map_or(0, |at| at + 1);
    let mut lines: Vec<&str> = Vec::new();
    for e in &input.events[from..] {
        if let Kind::Watching {
            why: Some(why),
            line,
            ..
        } = &e.kind
            && why == crate::stophook::NO_WATCHER
            && !lines.contains(&line.as_str())
        {
            lines.push(line);
        }
    }
    if lines.is_empty() {
        return String::new();
    }
    let mut out = "\nSaid as nothing was watching for a merge or a failed check:\n".to_owned();
    for line in lines {
        let _ = writeln!(out, "- {line}");
    }
    out
}

/// The items redone because of other work, beside their failed attempts.
fn redone(input: &Input<'_>) -> String {
    let mut out = String::new();
    let mut redone: BTreeMap<&str, usize> = BTreeMap::new();
    for e in input.events {
        if let Kind::Rework { item, .. } = &e.kind {
            *redone.entry(item.as_str()).or_default() += 1;
        }
    }
    if redone.is_empty() {
        return out;
    }
    out.push_str("\nRedone because other work changed under them (not counted as failures):\n");
    for (item, n) in redone {
        let times = if n == 1 {
            "once".to_owned()
        } else {
            format!("{n} times")
        };
        let attempts = course::attempts(input.events, item).failed;
        let _ = writeln!(
            out,
            "- {}: redone {times}; failed attempts beside that: {attempts}.",
            title_of(input, item)
        );
    }
    out
}

/// What was assumed or turned on, each with how to turn it off.
fn assumed(input: &Input<'_>) -> String {
    let mut out = String::from("\nAssumed or turned on, and how to turn it off:\n");
    if input.attention == Attention::HandsOff {
        out.push_str("- Hands-off mode is on: what needs you was held, not asked, and nothing was decided for you. To turn it off, say \"attended\", and I ask the held questions.\n");
    }
    if input.course.is_some_and(|c| c.fill) {
        out.push_str("- Spare capacity also ran ready work outside the goal. To stop that, set the goal again without filling.\n");
    }
    let (bound, set) = input.bound;
    let whose = if set {
        "as the project's settings say"
    } else {
        "the default"
    };
    let _ = writeln!(
        out,
        "- Each item gets {bound} fix attempts after its first failure ({whose}). To change it, set `retry: (bound: <n>)` in `shuyi-crew.ron`."
    );
    if let Some(c) = input.course.filter(|c| !c.outside.is_empty()) {
        let _ = writeln!(
            out,
            "- Some of the goal's work waits on work this project doesn't list ({}): it stays waiting until that is done elsewhere.",
            c.outside.join(", ")
        );
    }
    out
}

/// The course's items landed, or every landed item without a course: one
/// the journal says landed, or one the project no longer lists. A landed
/// item started again, which the project lists, is open.
fn landed(input: &Input<'_>) -> BTreeSet<String> {
    let journaled = plan::landed_items(input.events);
    let gone = |id: &str| {
        input
            .listing
            .is_some_and(|l| !l.items.iter().any(|i| i.id == id))
    };
    match input.course {
        Some(c) => c
            .items
            .iter()
            .filter(|id| journaled.contains_key(*id) || gone(id))
            .cloned()
            .collect(),
        None => journaled.into_keys().collect(),
    }
}

/// What `id` needs of the user, as the project says.
fn need(listing: Option<&GraphV1>, id: &str) -> Option<HumanV1> {
    listing?.items.iter().find(|i| i.id == id)?.human
}

/// How many open items wait on `id`, directly or not.
fn frees(listing: Option<&GraphV1>, id: &str) -> usize {
    let Some(listing) = listing else {
        return 0;
    };
    let mut freed: BTreeSet<&str> = BTreeSet::new();
    let mut stack = vec![id];
    while let Some(at) = stack.pop() {
        for item in &listing.items {
            if item.waits_for.iter().any(|w| w == at) && freed.insert(item.id.as_str()) {
                stack.push(item.id.as_str());
            }
        }
    }
    freed.len()
}

/// What a failing event records, in plain words.
fn what_failed(event: &Event) -> String {
    match &event.kind {
        Kind::LandStep { step, .. } => format!("its `{step}` check failing while it went in"),
        Kind::DoneRefused { .. } => "its finished work being refused".to_owned(),
        _ => "a failure".to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use shuyi_crew::answers::GraphItem;
    use shuyi_crew_plan::{Held as Hold, Why};

    use crate::store::Group;

    fn event(n: u32, kind: Kind) -> Event {
        Event {
            v: 1,
            id: format!("E{n}"),
            at: 1,
            branch: None,
            head: None,
            kind,
        }
    }

    fn item(id: &str, waits: &[&str], human: Option<HumanV1>) -> GraphItem {
        GraphItem {
            id: id.to_owned(),
            title: Some(format!("title {id}")),
            milestone: None,
            waits_for: waits.iter().map(|w| (*w).to_owned()).collect(),
            human,
            parked: false,
            reason: None,
            ..GraphItem::default()
        }
    }

    fn held(id: &str, code: Code) -> Hold {
        Hold::new(id, Why::new(code, format!("{id} waits: x")))
    }

    /// The hold codes that are no plain word: a report never shows one.
    /// (`parked` and `failed` are English too: they may appear, never as
    /// a code.)
    const CODES: [&str; 4] = ["human", "hands-off", "off-course", "no-footprint"];

    fn fixture() -> String {
        let mut plan = Plan::new();
        plan.held = vec![
            held("2", Code::HandsOff),
            held("3", Code::Blocked),
            held("4", Code::Blocked),
            held("5", Code::HandsOff),
            held("6", Code::Failed),
            held("7", Code::Blocked),
        ];
        let (course, listing) = course_and_listing();
        render(&Input {
            course: Some(&course),
            plan: &plan,
            listing: Some(&listing),
            events: &events(),
            bound: (2, false),
            attention: Attention::HandsOff,
            waiting: Vec::new(),
            pending: Vec::new(),
        })
    }

    fn course_and_listing() -> (Now, GraphV1) {
        let listing = GraphV1 {
            items: vec![
                item("2", &[], Some(HumanV1::Decision)),
                item("3", &["2"], None),
                item("4", &["3"], None),
                item("5", &[], Some(HumanV1::Setup)),
                item("6", &[], None),
                item("7", &["6"], None),
            ],
        };
        let course = Now {
            agents: None,
            harness: None,
            chats: false,
            generations: BTreeMap::new(),
            milestones: None,
            id: "E1".to_owned(),
            goal: "3D".to_owned(),
            items: ["1", "2", "3", "4", "5", "6", "7"]
                .iter()
                .map(|s| (*s).to_owned())
                .collect(),
            fill: false,
            title: Some("3D rendering".to_owned()),
            groups: vec![Group {
                name: "lighting".to_owned(),
                items: vec!["2".to_owned()],
            }],
            outside: Vec::new(),
            worktree: None,
            branches: Vec::new(),
        };
        (course, listing)
    }

    fn events() -> Vec<Event> {
        vec![
            event(
                2,
                Kind::Finish {
                    item: "1".to_owned(),
                    outcome: "landed".to_owned(),
                    start: None,
                    why: None,
                    waits: None,
                },
            ),
            event(
                3,
                Kind::LandStep {
                    item: "6".to_owned(),
                    step: "checks".to_owned(),
                    ok: false,
                    code: Some(1),
                    log: None,
                    commit: None,
                    paths: Vec::new(),
                    ms: None,
                },
            ),
            event(
                4,
                Kind::Retry {
                    item: "6".to_owned(),
                    attempt: 1,
                    after: "E3".to_owned(),
                },
            ),
            event(
                5,
                Kind::DoneRefused {
                    item: "6".to_owned(),
                    why: None,
                },
            ),
            event(
                6,
                Kind::Retry {
                    item: "6".to_owned(),
                    attempt: 2,
                    after: "E5".to_owned(),
                },
            ),
            event(
                7,
                Kind::DoneRefused {
                    item: "6".to_owned(),
                    why: None,
                },
            ),
            event(
                8,
                Kind::Problem {
                    item: "5".to_owned(),
                    class: "env".to_owned(),
                    what: "the build cache is full".to_owned(),
                    reference: None,
                    blocking: false,
                },
            ),
            event(
                9,
                Kind::Rework {
                    item: "3".to_owned(),
                    caused_by: "1".to_owned(),
                },
            ),
        ]
    }

    #[test]
    fn the_first_line_is_the_outcome_sentence() {
        let report = fixture();
        let first = report.lines().next().unwrap_or_default();
        assert_eq!(
            first,
            "Landed 1 of 7 items for \"3D rendering\"; open: 2 wait on you, 1 failed too often and were set aside, 3 wait on other work."
        );
    }

    #[test]
    fn what_the_user_must_do_comes_largest_unblocking_first_one_action_each() {
        let report = fixture();
        let asks: Vec<&str> = report
            .lines()
            .skip_while(|l| !l.starts_with("What you need to do"))
            .skip(1)
            .take_while(|l| !l.is_empty())
            .collect();
        // 2 frees 3 and 4; 6 frees 7; 5 frees none.
        assert!(
            asks[0].starts_with("- 2 (title 2) needs a design decision"),
            "{asks:?}"
        );
        assert!(asks[0].contains("frees 2 more items"), "{asks:?}");
        assert!(
            asks[2].starts_with("- 6 (title 6) failed 3 times"),
            "{asks:?}"
        );
        assert!(
            asks[4].starts_with("- 5 (title 5) needs a setup step"),
            "{asks:?}"
        );
        assert_eq!(
            asks.iter()
                .filter(|l| l.trim_start().starts_with("Action: "))
                .count(),
            3
        );
    }

    #[test]
    fn no_hold_code_or_ref_appears_without_a_plain_clause() {
        let report = fixture();
        for word in report.split(|c: char| c.is_whitespace() || ",;:.()\"".contains(c)) {
            assert!(!CODES.contains(&word), "a bare code `{word}` in:\n{report}");
        }
        for code in [
            "human",
            "hands-off",
            "parked",
            "failed",
            "off-course",
            "blocked",
            "cap",
        ] {
            assert!(
                !report.contains(&format!("`{code}`")),
                "`{code}` in:\n{report}"
            );
        }
        assert!(!report.contains("code "), "{report}");
        // Each journal ref is named as a journal event, with what it is.
        let mut refs = 0;
        for (at, _) in report.match_indices(" E") {
            let rest = &report[at + 2..];
            if rest.starts_with(|c: char| c.is_ascii_digit()) {
                refs += 1;
                let before = &report[..at];
                assert!(
                    before.to_lowercase().ends_with("journal event"),
                    "a bare ref at {at} in:\n{report}"
                );
            }
        }
        assert_eq!(refs, 2, "{report}");
        assert!(
            report.contains("the record of its finished work being refused"),
            "{report}"
        );
        assert!(report.contains("Hands-off mode is on"), "{report}");
        assert!(report.contains("say \"attended\""), "{report}");
        assert!(
            report.ends_with("`shuyi-crew journal` for every event.\n"),
            "{report}"
        );
    }

    #[test]
    fn redone_items_are_shown_beside_their_failed_attempts() {
        let report = fixture();
        assert!(
            report.contains("- 3 (title 3): redone once; failed attempts beside that: 0."),
            "{report}"
        );
    }
}
