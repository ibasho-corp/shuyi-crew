//! A course grows on each landing (ticket 0055): the tickets a course
//! item's worker wrote, named first in its report's `proposed`, join the
//! course once that item is on `main`, each with every open item it waits
//! on, as a goal unfolds.
//!
//! [`grow`] runs in every call that plans, and writes one `course-grown`
//! for one landed item of one course, from what the journal says already:
//! the `landed` event and the item's last `report`. A `proposed` entry whose
//! first word is no item the project lists is an idea nobody ticketed: it
//! is kept in the event's `unknown`, and nothing runs for it.
//!
//! Each item that joins has a generation, 1 for a follow-up of an item the
//! goal unfolded to and one more than its parent's after that. The planner
//! holds one past `course.follow_up_generations`, and naming it in a
//! `course` call puts it at 0.
//!
//! A follow-up the project plans for another milestone than the ones of
//! the items the goal names stays off, unless something on the course
//! waits for it (ticket 0248): the event names it in `left_out`. [`grow`]
//! takes off likewise one that is on the course already and that no run
//! works. [`rows`] says what became of each, for the
//! end report and `status`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use shuyi_crew::answers::{GraphV1, HumanV1};
use shuyi_crew_plan::{Attention, Code, FollowUpKind, FollowUpRow, ItemId, Open, Plan, unfold};

use crate::address::number;
use crate::config::Config;
use crate::course::{self, Now};
use crate::git;
use crate::plan::{Planned, landed_items};
use crate::report::{self, WorkReport};
use crate::store::{
    Event, Follow, HeldFollow, Kind, LeftOut, Outcome, Store, Writer, open_starts, paused,
    start_item,
};

/// The most bytes of an idea's text in a line the user reads.
const IDEA_BYTES: usize = 200;

/// Adds to the course in force the follow-ups of each of its items that
/// landed since, `listing` being the project's open items as read in
/// `root`, and takes off it what [`strays`] says; whether it wrote any, so the caller reads the store again. A
/// failure is one warning, and never the caller's: the next call tries
/// again, and [`pending`] says what is left meanwhile.
pub fn grow(root: &Path, config: &Config, listing: Option<&GraphV1>, events: &[Event]) -> bool {
    let Some(listing) = listing else { return false };
    let ripe: Vec<Due> = due(events)
        .into_iter()
        .filter(|d| d.is_out(listing))
        .collect();
    if ripe.is_empty() && strays(events, listing).is_empty() {
        return false;
    }
    let write = || -> Result<bool, String> {
        let store = Store::open(root)?;
        let last = config.course.follow_up_generations;
        // Read before the lock: a report is written once and never changes.
        let mut reports: BTreeMap<String, WorkReport> = BTreeMap::new();
        for d in ripe {
            match d.read(&store) {
                Ok(read)
                    if read.proposed.is_empty() || unsure(root, events, listing, &d, &read) => {}
                Ok(read) => {
                    reports.insert(d.report, read);
                }
                Err(e) => eprintln!(
                    "shuyi-crew: warning: the follow-ups of {} weren't read: {e}",
                    d.parent
                ),
            }
        }
        if reports.is_empty() && strays(events, listing).is_empty() {
            return Ok(false);
        }
        let writer = Writer::here(root);
        let lock = store.lock()?;
        let mut now = lock.events()?;
        let mut wrote = false;
        for d in due(&now) {
            let Some(report) = reports.get(&d.report) else {
                continue;
            };
            if let Some(kind) = growth(&now, listing, &d.parent, &report.proposed, last) {
                now.push(lock.append(kind, &writer)?);
                wrote = true;
            }
        }
        for kind in strays(&now, listing) {
            lock.append(kind, &writer)?;
            wrote = true;
        }
        Ok(wrote)
    };
    write().unwrap_or_else(|e| {
        eprintln!("shuyi-crew: warning: the course didn't take what landed left: {e}");
        false
    })
}

/// The items of the course in force that landed and whose follow-ups a
/// plan couldn't take yet: the report can't be read, the checkout is behind
/// the landing, or the journal couldn't be written. The course isn't over
/// while there is one.
pub fn pending(root: &Path, events: &[Event]) -> Vec<String> {
    let due = due(events);
    let Some(store) = (!due.is_empty()).then(|| Store::open(root).ok()).flatten() else {
        return due.into_iter().map(|d| d.parent).collect();
    };
    due.into_iter()
        .filter(|d| d.read(&store).map_or(true, |r| !r.proposed.is_empty()))
        .map(|d| d.parent)
        .collect()
}

/// An item of the course that landed, its follow-ups not taken yet.
struct Due {
    parent: String,
    /// The report of the run that landed, a store ref.
    report: String,
    /// The commit that brought it in, when known.
    commit: Option<String>,
}

impl Due {
    /// Whether `listing` no longer has it as open. One it still has waits:
    /// the checkout it was read from is behind the landing, so it doesn't
    /// have the follow-ups either.
    fn is_out(&self, listing: &GraphV1) -> bool {
        !listing.items.iter().any(|i| i.id == self.parent)
    }

    fn read(&self, store: &Store) -> Result<WorkReport, String> {
        let bytes = fs::read(store.dir().join(&self.report))
            .map_err(|e| format!("{}: {e}", self.report))?;
        report::check(&bytes, &self.parent)
    }
}

/// The items of the course in force that landed since it was set and whose
/// follow-ups haven't joined, each once, however often it landed.
fn due(events: &[Event]) -> Vec<Due> {
    let Some(course) = course::now(events) else {
        return Vec::new();
    };
    let mut landed: BTreeMap<&String, &Option<String>> = BTreeMap::new();
    let mut grown: BTreeSet<&String> = BTreeSet::new();
    for e in events.iter().filter(|e| number(&e.id) > number(&course.id)) {
        match &e.kind {
            Kind::Landed { item, commit, .. } if course.items.contains(item) => {
                landed.insert(item, commit);
            }
            Kind::CourseGrown { from, .. } => {
                grown.insert(from);
            }
            _ => {}
        }
    }
    landed
        .into_iter()
        .filter(|(item, _)| !grown.contains(item))
        .filter_map(|(item, commit)| {
            Some(Due {
                parent: item.clone(),
                report: report_of(events, item)?,
                commit: commit.clone(),
            })
        })
        .collect()
}

/// The last report of the run of `item` that landed, as another run of the
/// same item may have reported too; the item's last one where no `finish`
/// says which run it was.
fn report_of(events: &[Event], item: &str) -> Option<String> {
    let run = events.iter().rev().find_map(|e| match &e.kind {
        Kind::Finish {
            item: of, outcome, ..
        } if of == item && Outcome::read(outcome) == Outcome::Landed => {
            crate::landing::start_of(events, e)
        }
        _ => None,
    });
    events.iter().rev().find_map(|e| match &e.kind {
        Kind::Report {
            item: of,
            start,
            report,
            ..
        } if of == item && run.is_none_or(|r| r.id == *start) => Some(report.clone()),
        _ => None,
    })
}

/// Whether `report` names what looks like an item `listing` doesn't have
/// while the checkout in `root` lacks the landing's commit: the item may
/// have come in with it, so nothing is decided until the checkout has it.
fn unsure(
    root: &Path,
    events: &[Event],
    listing: &GraphV1,
    due: &Due,
    report: &WorkReport,
) -> bool {
    let landed = landed(events);
    let missing = report
        .proposed
        .iter()
        .filter_map(|entry| first_word(entry))
        .any(|id| {
            id.contains(|c: char| c.is_ascii_digit())
                && !landed.contains(id)
                && !listing.items.iter().any(|i| i.id == id)
        });
    let has = |commit: &String| {
        git::run(root, &["merge-base", "--is-ancestor", commit, "HEAD"])
            .is_ok_and(|o| o.status.success())
    };
    missing && !due.commit.as_ref().is_none_or(has)
}

/// The item id an entry of `proposed` starts with, if it starts with a
/// word: `0061: what it is`, `` `0061` ``.
fn first_word(entry: &str) -> Option<&str> {
    let word = entry.split_whitespace().next()?;
    let mark = |c: char| matches!(c, ':' | ',' | ';' | '.' | '`' | '"' | '\'' | '(' | ')');
    Some(word.trim_matches(mark)).filter(|w| !w.is_empty())
}

/// The `course-grown` of `parent`, which proposed `proposed`, onto the
/// course in force in `events`; `None` with no course, or nothing proposed.
/// `last` is the last generation that runs.
fn growth(
    events: &[Event],
    listing: &GraphV1,
    parent: &str,
    proposed: &[String],
    last: u32,
) -> Option<Kind> {
    let course = course::now(events).filter(|_| !proposed.is_empty())?;
    let landed = landed(events);
    let open = still_open(listing, &landed);
    let generation = course.generation(parent).saturating_add(1);
    let mut added: Vec<Follow> = Vec::new();
    let mut unknown: Vec<String> = Vec::new();
    let mut outside: Vec<String> = Vec::new();
    let mut named: Vec<&str> = Vec::new();
    for entry in proposed {
        match first_word(entry) {
            Some(id) if open.iter().any(|o| o.id.as_str() == id) => named.push(id),
            // Written, and in already: no idea, and nothing left to run.
            Some(id) if landed.contains(id) => {}
            _ => unknown.push(entry.clone()),
        }
    }
    let planned = milestones(events, &course, listing);
    let joins = |id: &str| {
        course.items.iter().any(|i| i == id) || elsewhere(listing, &planned, id).is_none()
    };
    let on = course.items.iter().map(String::as_str);
    let needed = awaited(
        &open,
        on.chain(named.iter().copied().filter(|id| joins(id))),
    );
    let mut left_out: Vec<LeftOut> = Vec::new();
    named.retain(|id| {
        let stays_off =
            elsewhere(listing, &planned, id).filter(|_| !joins(id) && !needed.contains(id));
        if let Some(milestone) = stays_off
            && !left_out.iter().any(|l| l.item == *id)
        {
            left_out.push(LeftOut {
                item: (*id).to_owned(),
                milestone: milestone.to_owned(),
            });
        }
        stays_off.is_none()
    });
    // On the course already, and no further from the goal than this puts it.
    let has =
        |id: &str| course.items.iter().any(|i| i == id) && course.generation(id) <= generation;
    for id in &named {
        // In a cycle, it joins alone: the plan holds it, and says why.
        let (items, beyond) = unfold(&open, &[ItemId::new(*id)]).map_or_else(
            |_| (vec![ItemId::new(*id)], Vec::new()),
            |u| (u.items(), u.outside),
        );
        for item in items {
            // One on it only for what waits on it is a follow-up from here.
            let first_named = item.as_str() == *id && is_a_blocker(events, &course, id);
            if (has(item.as_str()) && !first_named) || added.iter().any(|a| a.item == item.0) {
                continue;
            }
            let blocks = (!named.contains(&item.as_str())).then(|| (*id).to_owned());
            let nearest = if first_named {
                generation.min(course.generation(id)).max(1)
            } else {
                generation
            };
            added.push(Follow {
                item: item.0,
                generation: nearest,
                blocks,
            });
        }
        for id in beyond {
            if !course.outside.contains(&id.0) && !outside.contains(&id.0) {
                outside.push(id.0);
            }
        }
    }
    let away = course::attention(events) == Attention::HandsOff;
    let held = added
        .iter()
        .filter_map(|a| {
            let listed = listing.items.iter().find(|i| i.id == a.item)?;
            let asks = matches!(listed.human, Some(HumanV1::Decision | HumanV1::Setup));
            let code = if a.generation > last {
                Code::FollowUpDepth
            } else if listed.parked {
                Code::Parked
            } else if away && asks {
                Code::HandsOff
            } else {
                return None;
            };
            Some(HeldFollow {
                item: a.item.clone(),
                code,
            })
        })
        .collect();
    Some(Kind::CourseGrown {
        course: course.id,
        from: parent.to_owned(),
        added,
        held,
        unknown,
        outside,
        left_out,
    })
}

/// The items `listing` has open, less the ones `landed`, each with what it
/// still waits on.
fn still_open(listing: &GraphV1, landed: &BTreeSet<&str>) -> Vec<Open> {
    listing
        .items
        .iter()
        .filter(|i| !landed.contains(i.id.as_str()))
        .map(|i| {
            let waits = i.waits_for.iter().filter(|w| !landed.contains(w.as_str()));
            Open::new(
                i.id.as_str(),
                waits.map(|w| ItemId::new(w.as_str())).collect(),
            )
        })
        .collect()
}

/// The milestones of `course`: the ones it recorded, or, set before it
/// recorded any, those of its `course` event's items still in `listing`.
fn milestones(events: &[Event], course: &Now, listing: &GraphV1) -> Vec<String> {
    course.milestones.clone().unwrap_or_else(|| {
        let set = events.iter().find(|e| e.id == course.id).map(|e| &e.kind);
        let Some(Kind::Course { items, .. }) = set else {
            return Vec::new();
        };
        course::milestones(listing, |id| items.iter().any(|i| i == id))
    })
}

/// The milestone `listing` gives `item`, when it is none of `planned`, a
/// course's; `None` too when either has none.
fn elsewhere<'a>(listing: &'a GraphV1, planned: &[String], item: &str) -> Option<&'a str> {
    let listed = listing.items.iter().find(|i| i.id == item)?;
    let milestone = listed.milestone.as_deref()?;
    let other = !planned.is_empty() && !planned.iter().any(|p| p.eq_ignore_ascii_case(milestone));
    other.then_some(milestone)
}

/// Every item one of `roots` waits on, through any number of others.
fn awaited<'a>(open: &'a [Open], roots: impl Iterator<Item = &'a str>) -> BTreeSet<&'a str> {
    let mut found: BTreeSet<&str> = BTreeSet::new();
    let mut left: Vec<&str> = roots.collect();
    while let Some(id) = left.pop() {
        for item in open.iter().filter(|o| o.id.as_str() == id) {
            for w in &item.waits_for {
                if found.insert(w.as_str()) {
                    left.push(w.as_str());
                }
            }
        }
    }
    found
}

/// What takes off the course in force each item that joined it on a landing
/// though it is planned for another milestone (ticket 0248), one event for
/// each item it came from: a course that grew before the rule, or an item
/// planned anew since. One stays that a run works, or that something left
/// on the course waits for.
fn strays(events: &[Event], listing: &GraphV1) -> Vec<Kind> {
    let Some(course) = course::now(events).filter(|c| !c.generations.is_empty()) else {
        return Vec::new();
    };
    let planned = milestones(events, &course, listing);
    let landed = landed(events);
    let working: BTreeSet<&String> = open_starts(events)
        .into_iter()
        .filter_map(start_item)
        .collect();
    let off: BTreeMap<&str, &str> = course
        .generations
        .keys()
        .filter(|id| !landed.contains(id.as_str()) && !working.contains(id))
        .filter_map(|id| Some((id.as_str(), elsewhere(listing, &planned, id)?)))
        .collect();
    let open = still_open(listing, &landed);
    let stay = course.items.iter().map(String::as_str);
    let needed = awaited(&open, stay.filter(|id| !off.contains_key(id)));
    let mut from: BTreeMap<&str, Vec<LeftOut>> = BTreeMap::new();
    for (item, milestone) in off.into_iter().filter(|(id, _)| !needed.contains(id)) {
        if let Some((parent, _)) = follows(events, &course).find(|(_, f)| f.item == item) {
            from.entry(parent).or_default().push(LeftOut {
                item: item.to_owned(),
                milestone: milestone.to_owned(),
            });
        }
    }
    from.into_iter()
        .map(|(parent, left_out)| Kind::CourseGrown {
            course: course.id.clone(),
            from: parent.to_owned(),
            added: Vec::new(),
            held: Vec::new(),
            unknown: Vec::new(),
            outside: Vec::new(),
            left_out,
        })
        .collect()
}

/// The items on `main`, as the journal says.
pub fn landed(events: &[Event]) -> BTreeSet<&str> {
    let mut landed: BTreeSet<&str> = BTreeSet::new();
    for e in events {
        match &e.kind {
            Kind::Landed { item, .. } => {
                landed.insert(item);
            }
            Kind::Start { item, .. } => {
                landed.remove(item.as_str());
            }
            _ => {}
        }
    }
    let finished = landed_items(events);
    landed.extend(events.iter().filter_map(|e| match &e.kind {
        Kind::Finish { item, .. } if finished.contains_key(item) => Some(item.as_str()),
        _ => None,
    }));
    landed
}

/// Whether `item` joined `course` only because a follow-up waits on it.
pub fn is_a_blocker(events: &[Event], course: &Now, item: &str) -> bool {
    let mut joined = follows(events, course)
        .filter(|(_, f)| f.item == item)
        .peekable();
    joined.peek().is_some() && joined.all(|(_, f)| f.blocks.is_some())
}

/// Each item that joined `course` on a landing, with the item it came from.
fn follows<'a>(
    events: &'a [Event],
    course: &'a Now,
) -> impl Iterator<Item = (&'a str, &'a Follow)> {
    events
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::CourseGrown {
                course: of,
                from,
                added,
                ..
            } if *of == course.id => Some((from.as_str(), added)),
            _ => None,
        })
        .flat_map(|(from, added)| added.iter().map(move |a| (from, a)))
}

/// What became of the follow-ups of the course in force: the ones taken,
/// then the ones held, the ones left out for their milestone, then the
/// ideas proposed and never ticketed. Each line is written for the user. `titles` are the open items', `waiting`
/// the items whose run only waits to land, `pending` what [`pending`] says.
pub fn rows(
    events: &[Event],
    plan: &Plan,
    titles: &BTreeMap<String, String>,
    waiting: &[String],
    pending: &[String],
) -> Vec<FollowUpRow> {
    let Some(course) = course::now(events) else {
        return Vec::new();
    };
    let landed = landed(events);
    let name = |id: &str| {
        let told = || {
            events.iter().rev().find_map(|e| match &e.kind {
                Kind::Landed { item, title, .. } if item == id => title.clone(),
                _ => None,
            })
        };
        titles
            .get(id)
            .cloned()
            .or_else(told)
            .map_or_else(|| id.to_owned(), |t| format!("{id} ({t})"))
    };
    let mut rows: Vec<FollowUpRow> = pending
        .iter()
        .map(|from| FollowUpRow {
            kind: FollowUpKind::Pending,
            item: None,
            from: from.clone(),
            line: format!(
                "what {from} left isn't on the course yet: its report couldn't be read, or this checkout doesn't have its landing yet; the next plan tries again."
            ),
        })
        .collect();
    let on = |id: &str| course.items.iter().any(|i| i == id);
    for (from, follow) in
        follows(events, &course).filter(|(_, f)| f.blocks.is_none() && on(&f.item))
    {
        let id = follow.item.as_str();
        if rows.iter().any(|r| r.item.as_deref() == Some(id)) {
            continue;
        }
        let stays = plan
            .held
            .iter()
            .filter(|_| !landed.contains(id))
            .find(|h| h.item.as_str() == id)
            .and_then(|h| held_clause(h.why.code));
        let (kind, clause) = match stays {
            Some(clause) => (FollowUpKind::Held, clause),
            None => (
                FollowUpKind::Taken,
                outcome(events, plan, &landed, waiting, id),
            ),
        };
        rows.push(FollowUpRow {
            kind,
            item: Some(id.to_owned()),
            from: from.to_owned(),
            line: format!("{}, from {from}: {clause}.", name(id)),
        });
    }
    for e in events {
        let Kind::CourseGrown {
            course: of,
            from,
            unknown,
            left_out,
            ..
        } = &e.kind
        else {
            continue;
        };
        if *of != course.id {
            continue;
        }
        for LeftOut { item, milestone } in left_out {
            let said = rows.iter().any(|r| r.item.as_ref() == Some(item));
            if said || on(item) || landed.contains(item.as_str()) {
                continue;
            }
            rows.push(FollowUpRow {
                kind: FollowUpKind::LeftOut,
                item: Some(item.clone()),
                from: from.clone(),
                line: format!(
                    "{}, from {from}: it is planned for {milestone}, so this course leaves it; `shuyi-crew course --add {item}` takes it in.",
                    name(item)
                ),
            });
        }
        rows.extend(unknown.iter().map(|text| {
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            FollowUpRow {
                kind: FollowUpKind::Idea,
                item: None,
                from: from.clone(),
                line: format!(
                    "\"{}\", from {from}.",
                    crate::prose::short(&text, IDEA_BYTES)
                ),
            }
        }));
    }
    rows.sort_by_key(|r| r.kind);
    rows
}

/// [`rows`] of what `planned` read, for `status`.
pub fn of_plan(root: &Path, planned: &Planned) -> Vec<FollowUpRow> {
    let waiting: Vec<String> = planned.waiting.iter().map(|w| w.item.clone()).collect();
    let (events, titles) = (&planned.events, &planned.titles);
    let pending = pending(root, events);
    rows(events, &planned.plan, titles, &waiting, &pending)
}

/// Why a follow-up is held for the user and what frees it, in plain words;
/// `None` for a hold that goes away on its own.
const fn held_clause(code: Code) -> Option<&'static str> {
    match code {
        Code::Parked => Some("it is parked, and starts once you say so"),
        Code::Human | Code::HandsOff => {
            Some("it needs you, and starts or goes in once you are back and answer it")
        }
        Code::Failed => Some(
            "it failed too often and was set aside, and runs again once its cause is fixed and you clear it",
        ),
        Code::FollowUpDepth => Some(
            "it is further from your goal than a course goes by itself, and runs once you ask for it by its number",
        ),
        _ => None,
    }
}

/// Where a follow-up nothing holds for the user stands.
fn outcome(
    events: &[Event],
    plan: &Plan,
    landed: &BTreeSet<&str>,
    waiting: &[String],
    id: &str,
) -> &'static str {
    if landed.contains(id) {
        return "landed";
    }
    if waiting.iter().any(|w| w == id) {
        return "done, and waits to land";
    }
    if plan.held.iter().any(|h| h.item.as_str() == id) {
        return "waits for other work or a free place";
    }
    if plan
        .run
        .iter()
        .chain(&plan.speculative)
        .any(|i| i.as_str() == id)
    {
        return "ready to run";
    }
    match open_starts(events)
        .into_iter()
        .find(|s| start_item(s).is_some_and(|i| i == id))
    {
        Some(start) if paused(events, start).is_some() => "paused",
        Some(_) => "being worked on",
        None => "waits for its turn",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(n: u32, kind: Kind) -> Event {
        Event {
            v: 1,
            id: format!("E{n}"),
            at: u64::from(n),
            branch: None,
            head: None,
            kind,
        }
    }

    fn kind(json: &str) -> Kind {
        serde_json::from_str(json).unwrap_or_else(|e| panic!("{json}: {e}"))
    }

    /// The course of item `1`, its milestones recorded as `milestones`
    /// says (`None`: an older journal's), and `1` landed.
    fn course(milestones: Option<&str>) -> Vec<Event> {
        let more = milestones.map_or_else(String::new, |m| format!(r#","milestones":{m}"#));
        vec![
            event(
                1,
                kind(&format!(
                    r#"{{"kind":"course","goal":"g","items":["1","2"],"fill":false{more}}}"#
                )),
            ),
            event(
                2,
                kind(r#"{"kind":"finish","item":"1","outcome":"landed"}"#),
            ),
        ]
    }

    /// Open items: each its id, its milestone and what it waits for.
    fn listing(items: &[(&str, Option<&str>, &[&str])]) -> GraphV1 {
        let items: Vec<serde_json::Value> = items
            .iter()
            .map(|(id, milestone, waits)| {
                let mut item = serde_json::json!({"id": id, "waits_for": waits});
                if let Some(m) = milestone {
                    item["milestone"] = (*m).into();
                }
                item
            })
            .collect();
        serde_json::from_value(serde_json::json!({"items": items}))
            .unwrap_or_else(|e| panic!("{e}"))
    }

    /// What `1`, proposing `proposed`, puts on the course and leaves out.
    fn grows(events: &[Event], listing: &GraphV1, proposed: &[&str]) -> (Vec<String>, Vec<String>) {
        let proposed: Vec<String> = proposed.iter().map(|&p| p.to_owned()).collect();
        match growth(events, listing, "1", &proposed, 2) {
            Some(Kind::CourseGrown {
                added, left_out, ..
            }) => (
                added.into_iter().map(|a| a.item).collect(),
                left_out
                    .into_iter()
                    .map(|l| format!("{} {}", l.item, l.milestone))
                    .collect(),
            ),
            other => panic!("{other:?}"),
        }
    }

    // Ticket 0248: an item planned for a later release ran in this one's
    // course.
    #[test]
    fn only_a_follow_up_of_the_courses_milestone_joins() {
        let events = course(Some(r#"["Alpha"]"#));
        let open = listing(&[
            ("2", Some("Alpha"), &[]),
            ("5", Some("ALPHA"), &[]),
            ("6", Some("Beta"), &[]),
            ("7", Some("Later"), &[]),
            ("8", None, &[]),
        ]);
        let (added, left) = grows(&events, &open, &["5", "6", "7", "8", "6 again"]);
        assert_eq!(added, ["5", "8"]);
        assert_eq!(left, ["6 Beta", "7 Later"]);
        // The goal's items have none, so none is another one.
        let (added, left) = grows(&course(Some("[]")), &open, &["6", "7"]);
        assert_eq!((added.len(), left.len()), (2, 0));
    }

    #[test]
    fn a_follow_up_something_waits_for_joins_whatever_its_milestone() {
        let events = course(Some(r#"["Alpha"]"#));
        let open = listing(&[
            ("2", Some("Alpha"), &["6"]),
            ("5", Some("Alpha"), &["7"]),
            ("6", Some("Beta"), &[]),
            ("7", Some("Beta"), &["8"]),
            ("8", Some("Beta"), &[]),
            ("9", Some("Beta"), &["10"]),
            ("10", Some("Beta"), &[]),
        ]);
        let (mut added, left) = grows(&events, &open, &["5", "6", "7", "9", "10"]);
        added.sort();
        assert_eq!(added, ["5", "6", "7", "8"]);
        assert_eq!(left, ["9 Beta", "10 Beta"], "waited for by none that joins");
    }

    #[test]
    fn an_older_course_reads_its_milestones_from_its_open_items() {
        let events = course(None);
        let two = ("2", Some("Alpha"), &[][..]);
        let six = ("6", Some("Beta"), &[][..]);
        let (added, left) = grows(&events, &listing(&[two, six]), &["6"]);
        assert_eq!((added.len(), left), (0, vec!["6 Beta".to_owned()]));
        let (added, left) = grows(&events, &listing(&[six]), &["6"]);
        assert_eq!((added, left.len()), (vec!["6".to_owned()], 0));
    }

    #[test]
    fn an_added_items_milestone_lets_no_follow_up_in() {
        let mut events = course(Some(r#"["Alpha"]"#));
        events.push(event(3, kind(r#"{"kind":"course-added","items":["4"]}"#)));
        let open = listing(&[("4", Some("Beta"), &[]), ("6", Some("Beta"), &[])]);
        assert_eq!(grows(&events, &open, &["6"]).1, ["6 Beta"]);
    }

    // The course that had grown before the rule offered both again.
    #[test]
    fn what_joined_for_another_milestone_comes_off_unless_it_runs_or_is_needed() {
        let mut events = course(None);
        events.push(event(
            3,
            kind(
                r#"{"kind":"course-grown","course":"E1","from":"1","added":[
                    {"item":"5","generation":1},{"item":"6","generation":1},
                    {"item":"7","generation":1},{"item":"8","generation":1}]}"#,
            ),
        ));
        let open = listing(&[
            ("2", Some("Alpha"), &["8"]),
            ("5", Some("Alpha"), &[]),
            ("6", Some("Beta"), &[]),
            ("7", Some("Beta"), &[]),
            ("8", Some("Beta"), &[]),
        ]);
        events.push(event(
            4,
            kind(r#"{"kind":"start","item":"6","worktree":"w"}"#),
        ));
        events.push(event(
            5,
            kind(r#"{"kind":"finish","item":"6","outcome":"abandoned","start":"E4"}"#),
        ));
        events.push(event(
            6,
            kind(r#"{"kind":"start","item":"7","worktree":"w"}"#),
        ));
        let off = strays(&events, &open);
        assert_eq!(off.len(), 1, "{off:?}");
        events.extend(off.into_iter().map(|k| event(7, k)));
        let on = |events: &[Event]| course::now(events).map_or_else(Vec::new, |c| c.items);
        assert_eq!(on(&events), ["1", "2", "5", "7", "8"]);
        assert_eq!(strays(&events, &open), [], "once");
        // Its run given up, the other comes off too; added, it stays.
        events.push(event(
            8,
            kind(r#"{"kind":"finish","item":"7","outcome":"abandoned","start":"E6"}"#),
        ));
        assert_eq!(strays(&events, &open).len(), 1);
        events.push(event(
            9,
            kind(r#"{"kind":"course-added","items":["6","7"]}"#),
        ));
        assert_eq!(strays(&events, &open), []);
        assert!(on(&events).contains(&"6".to_owned()));
    }
}
