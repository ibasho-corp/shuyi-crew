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
//! `course` call puts it at 0. [`rows`] says what became of each, for the
//! end report and `status`.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use shuyi_crew::answers::{GraphV1, HumanV1};
use shuyi_crew_plan::{Attention, Code, FollowUpKind, FollowUpRow, ItemId, Open, Plan, unfold};

use crate::address::number;
use crate::config::Config;
use crate::course::{self, Now};
use crate::plan::landed_items;
use crate::report::{self, WorkReport};
use crate::store::{
    Event, Follow, HeldFollow, Kind, Store, Writer, open_starts, paused, start_item,
};

/// The most bytes of an idea's text in a line the user reads.
const IDEA_BYTES: usize = 200;

/// Adds to the course in force the follow-ups of each of its items that
/// landed since, `listing` being the project's open items, and to `events`
/// what it wrote. A failure is one warning, and never the caller's: the
/// next call tries again.
pub fn grow(root: &Path, config: &Config, listing: Option<&GraphV1>, events: &mut Vec<Event>) {
    let Some(listing) = listing else { return };
    if due(events, listing).is_empty() {
        return;
    }
    let write = |events: &mut Vec<Event>| -> Result<(), String> {
        let store = Store::open(root)?;
        let last = config.course.follow_up_generations;
        let writer = Writer::here(root);
        // Read before the lock: a report is written once and never changes.
        let mut reports: BTreeMap<String, Option<WorkReport>> = BTreeMap::new();
        for (parent, reference) in due(events, listing) {
            let read = fs::read(store.dir().join(&reference))
                .map_err(|e| format!("{reference}: {e}"))
                .and_then(|bytes| report::check(&bytes, &parent));
            let read = read.map_err(|e| {
                eprintln!("shuyi-crew: warning: the follow-ups of {parent} weren't read: {e}");
            });
            reports.insert(reference, read.ok());
        }
        if !reports.values().flatten().any(|r| !r.proposed.is_empty()) {
            return Ok(());
        }
        let lock = store.lock()?;
        let mut now = lock.events()?;
        for (parent, reference) in due(&now, listing) {
            let Some(Some(report)) = reports.get(&reference) else {
                continue;
            };
            if let Some(kind) = growth(&now, listing, &parent, &report.proposed, last) {
                now.push(lock.append(kind, &writer)?);
            }
        }
        *events = now;
        Ok(())
    };
    if let Err(e) = write(events) {
        eprintln!("shuyi-crew: warning: the course didn't take what landed left: {e}");
    }
}

/// The items of the course in force that landed since it was set and whose
/// follow-ups haven't joined, each with its last report's store ref. One
/// `listing` still has as open waits: the checkout it was read from is
/// behind the landing, so it doesn't have the follow-ups either.
fn due(events: &[Event], listing: &GraphV1) -> Vec<(String, String)> {
    let Some(course) = course::now(events) else {
        return Vec::new();
    };
    let since = events.iter().filter(|e| number(&e.id) > number(&course.id));
    let mut landed: Vec<&String> = Vec::new();
    let mut grown: BTreeSet<&String> = BTreeSet::new();
    for e in since {
        match &e.kind {
            Kind::Landed { item, .. } if course.items.contains(item) => landed.push(item),
            Kind::CourseGrown { from, .. } => {
                grown.insert(from);
            }
            _ => {}
        }
    }
    landed
        .into_iter()
        .filter(|item| !grown.contains(item))
        .filter(|item| !listing.items.iter().any(|i| i.id == **item))
        .filter_map(|item| {
            let report = events.iter().rev().find_map(|e| match &e.kind {
                Kind::Report {
                    item: of, report, ..
                } if of == item => Some(report.clone()),
                _ => None,
            })?;
            Some((item.clone(), report))
        })
        .collect()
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
    let open: Vec<Open> = listing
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
        .collect();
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
            if has(item.as_str()) || added.iter().any(|a| a.item == item.0) {
                continue;
            }
            let blocks = (!named.contains(&item.as_str())).then(|| (*id).to_owned());
            added.push(Follow {
                item: item.0,
                generation,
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
            let code = if generation > last {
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
    })
}

/// The items on `main`, as the journal says.
fn landed(events: &[Event]) -> BTreeSet<&str> {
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
/// then the ones held, then the ideas proposed and never ticketed. Each
/// line is written for the user. `titles` are the open items', `waiting`
/// the items whose run only waits to land.
pub fn rows(
    events: &[Event],
    plan: &Plan,
    titles: &BTreeMap<String, String>,
    waiting: &[String],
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
    let mut rows: Vec<FollowUpRow> = Vec::new();
    for (from, follow) in follows(events, &course).filter(|(_, f)| f.blocks.is_none()) {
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
            ..
        } = &e.kind
        else {
            continue;
        };
        if *of != course.id {
            continue;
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
