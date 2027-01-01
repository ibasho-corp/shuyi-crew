//! A course's order of priority (ticket 0281): `course --order`, `--next`
//! and `--not-next`, what they write, and what the planner and `status`
//! read of them. The order in force is `groups::in_force`'s.

use std::collections::BTreeSet;
use std::fmt::Write as _;

use shuyi_crew::answers::GraphV1;
use shuyi_crew_plan::{Grouping, ItemId, LineFor, NextLine, Place, Priority};

use super::{Now, now, title_in};
use crate::groups;
use crate::grown;
use crate::plan::Planned;
use crate::store::{Event, Kind, Marked, keeps_slot, open_starts, start_item, waits};

/// What a call orders, as typed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ordered {
    /// The groups that go first, in order.
    pub order: Vec<String>,
    /// The tickets and groups marked next, in order.
    pub next: Vec<String>,
    /// Those marked no more.
    pub not_next: Vec<String>,
}

impl Ordered {
    /// Whether the call orders nothing.
    pub fn is_empty(&self) -> bool {
        self.order.is_empty() && self.next.is_empty() && self.not_next.is_empty()
    }

    /// Every name in it, with its flag.
    pub fn names(&self) -> impl Iterator<Item = (&'static str, &String)> {
        let order = self.order.iter().map(|n| ("--order", n));
        let next = self.next.iter().map(|n| ("--next", n));
        let not_next = self.not_next.iter().map(|n| ("--not-next", n));
        order.chain(next).chain(not_next)
    }

    /// Its flags, for the call a read id's use names.
    pub fn call(&self) -> String {
        let flags: Vec<String> = self.names().map(|(f, n)| format!("{f} {n}")).collect();
        flags.join(" ")
    }

    /// The order `words` give, and `words` without it.
    pub fn of<'a>(words: &[&'a str]) -> Result<(Self, Vec<&'a str>), String> {
        let mut ordered = Self::default();
        let mut rest = Vec::new();
        let mut words = words.iter().copied();
        while let Some(word) = words.next() {
            let names = match word {
                "--order" => &mut ordered.order,
                "--next" => &mut ordered.next,
                "--not-next" => &mut ordered.not_next,
                _ => {
                    rest.push(word);
                    continue;
                }
            };
            let name = words.next().map_or_default(str::trim);
            if name.is_empty() || name.starts_with('-') {
                let what = if word == "--order" {
                    "a group"
                } else {
                    "an id or a group"
                };
                return Err(format!("`{word}` takes {what}, the flag again for each"));
            }
            if !names.iter().any(|n| n == name) {
                names.push(name.to_owned());
            }
        }
        Ok((ordered, rest))
    }

    /// Refuses an order given with what sets a course.
    pub fn alone(&self) -> Result<(), String> {
        if self.is_empty() {
            return Ok(());
        }
        Err(
            "`--order`, `--next` and `--not-next` go with `--add`, or alone, the flag again for \
             each name: a course set anew takes the order of its `--group` flags"
                .to_owned(),
        )
    }
}

/// `ordered` as the event to write, `None` when nothing changes, and what
/// else its answer says. `events` are the journal's with what the same call
/// adds. An error writes nothing.
pub fn event(
    ordered: &Ordered,
    events: &[Event],
    listing: &GraphV1,
) -> Result<(Option<Kind>, Vec<String>), String> {
    let course = now(events).ok_or("no course is in force; nothing is written")?;
    let force = groups::in_force(events);
    let landed = grown::landed(events);
    let is_group = |name: &str| force.groups.iter().any(|g| g.name == name);
    let no_group = |name: &str| {
        let names: Vec<String> = force
            .groups
            .iter()
            .map(|g| format!("`{}`", g.name))
            .collect();
        format!(
            "no group in force is named `{name}`: {}; nothing is written",
            if names.is_empty() {
                "the course has none".to_owned()
            } else {
                format!("the course has {}", names.join(", "))
            }
        )
    };
    let resolve = |name: &String| {
        if is_group(name) {
            Ok(LineFor::Group(name.clone()))
        } else if course.items.contains(name) || landed.contains(name.as_str()) {
            Ok(LineFor::Item(name.clone()))
        } else if listing.items.iter().any(|i| i.id == *name) {
            Err(format!(
                "{name} is off the course: `shuyi-crew course --add {name} --next {name}` adds it \
                 and marks it next; nothing is written"
            ))
        } else {
            Err(no_group(name))
        }
    };
    if let Some(name) = ordered.order.iter().find(|n| !is_group(n)) {
        return Err(no_group(name));
    }
    if let Some(name) = ordered.next.iter().find(|n| ordered.not_next.contains(n)) {
        return Err(format!(
            "`{name}` is both `--next` and `--not-next`; nothing is written"
        ));
    }
    let at_work = at_work(events);
    let begun = |i: &str| landed.contains(i) || at_work.contains(i);
    let mut said = Vec::new();
    let mut next = Vec::new();
    for name in &ordered.next {
        let of = resolve(name)?;
        match &of {
            LineFor::Item(i) if landed.contains(i.as_str()) => {
                said.push(format!("{i} has landed: it needs no mark"));
            }
            LineFor::Item(i) if at_work.contains(i) => {
                said.push(format!("{i} runs already: it needs no mark"));
            }
            LineFor::Group(g)
                if force
                    .groups
                    .iter()
                    .any(|have| have.name == *g && have.items.iter().all(|i| begun(i))) =>
            {
                said.push(format!(
                    "everything in the {g} group runs or has landed: it needs no mark"
                ));
            }
            _ => next.push(marked(&of)),
        }
    }
    let mut not_next = Vec::new();
    for name in &ordered.not_next {
        let of = resolve(name)?;
        if force.next.iter().any(|m| m.of == of) {
            not_next.push(marked(&of));
        } else {
            said.push(format!("{name} isn't marked next: nothing to take off"));
        }
    }
    let order = ordered.order.clone();
    let any = !(order.is_empty() && next.is_empty() && not_next.is_empty());
    let kind = any.then_some(Kind::CourseOrdered {
        order,
        next,
        not_next,
    });
    Ok((kind, said))
}

fn marked(of: &LineFor) -> Marked {
    let (group, item) = match of {
        LineFor::Group(g) => (Some(g.clone()), None),
        LineFor::Item(i) => (None, Some(i.clone())),
    };
    Marked { group, item }
}

/// The items whose run a worker is on, or whose work is done and waits: a
/// run that ended early is offered again, and isn't one.
fn at_work(events: &[Event]) -> BTreeSet<String> {
    open_starts(events)
        .into_iter()
        .filter(|s| keeps_slot(events, s) || waits(events, s).is_some())
        .filter_map(|s| start_item(s).cloned())
        .collect()
}

/// An open blocker of what is marked.
struct Blocker<'a> {
    id: &'a String,
    /// Whether the project lists it.
    listed: bool,
    /// Whether it was reached through one off the course, which the planner
    /// doesn't know.
    past: bool,
}

/// The open blockers of `own` as `listing` gives them, through every level,
/// `course`'s items and the others. What is `done` waits for none.
fn blockers<'a>(
    own: &BTreeSet<&'a String>,
    course: &[String],
    listing: Option<&'a GraphV1>,
    done: impl Fn(&str) -> bool,
) -> Vec<Blocker<'a>> {
    let mut found = Vec::new();
    let mut stack: Vec<(&String, bool)> = own.iter().map(|i| (*i, false)).collect();
    let mut seen = own.clone();
    while let Some((id, past)) = stack.pop() {
        if done(id) {
            continue;
        }
        let listed = listing.and_then(|l| l.items.iter().find(|i| i.id == *id));
        if !own.contains(id) {
            found.push(Blocker {
                id,
                listed: listed.is_some(),
                past,
            });
        }
        let off = !course.contains(id);
        let waits = listed.into_iter().flat_map(|i| &i.waits_for);
        stack.extend(waits.filter(|b| seen.insert(b)).map(|b| (b, off)));
    }
    found
}

/// The planner's order of the course in force in `events`: each mark, then
/// each group, with their items not landed. A mark has too what its items
/// wait for through a ticket off the course, as the project's `listing` gives
/// it: the planner moves up only what it finds through the course's own.
pub fn places(events: &[Event], listing: Option<&GraphV1>) -> Vec<Place> {
    let force = groups::in_force(events);
    let landed = grown::landed(events);
    let at_work = at_work(events);
    let course = now(events).map_or_else(Vec::new, |c| c.items);
    let open = |items: Vec<&String>| -> Vec<ItemId> {
        let left = items.into_iter().filter(|i| !landed.contains(i.as_str()));
        left.map(|i| ItemId::new(i.as_str())).collect()
    };
    let marks = force.next.iter().map(|m| {
        let by = match &m.of {
            LineFor::Item(i) => Priority::NextItem(ItemId::new(i.as_str())),
            LineFor::Group(g) => Priority::NextGroup(g.clone()),
        };
        let own: BTreeSet<&String> = m.items.iter().collect();
        let done = |i: &str| landed.contains(i) || at_work.contains(i);
        let past = blockers(&own, &course, listing, done).into_iter();
        let past = past.filter(|b| b.past && course.contains(b.id));
        Place::new(by, open(m.items.iter().chain(past.map(|b| b.id)).collect()))
    });
    let groups = force.groups.iter().map(|g| {
        let by = Priority::Group(g.name.clone());
        Place::new(by, open(g.items.iter().collect()))
    });
    marks.chain(groups).collect()
}

/// The marks in force in `events`, each with the open blockers of its items
/// as the project's `listing` gives them, through every level.
pub fn marks(events: &[Event], listing: Option<&GraphV1>) -> Vec<NextLine> {
    let force = groups::in_force(events);
    let (Some(course), false) = (now(events), force.next.is_empty()) else {
        return Vec::new();
    };
    let landed = grown::landed(events);
    let at_work = at_work(events);
    let lines = force.next.iter().map(|mark| {
        let mut line = NextLine::default();
        match &mark.of {
            LineFor::Item(i) => line.item = Some(i.clone()),
            LineFor::Group(g) => line.group = Some(g.clone()),
        }
        let own: BTreeSet<&String> = mark.items.iter().collect();
        let done = |i: &str| landed.contains(i) || at_work.contains(i);
        for b in blockers(&own, &course.items, listing, done) {
            let ids = if !b.listed {
                &mut line.elsewhere
            } else if course.items.contains(b.id) {
                &mut line.up
            } else {
                &mut line.off_course
            };
            ids.push(b.id.clone());
        }
        for ids in [&mut line.up, &mut line.off_course, &mut line.elsewhere] {
            ids.sort();
        }
        line
    });
    lines.collect()
}

/// The part of a call's answer on the marks: what `said` says, then each
/// mark in force, its items with what the plan does with them now, and
/// their blockers.
pub fn answer(out: &mut String, said: &[String], planned: &Planned, listing: &GraphV1) {
    for line in said {
        let _ = writeln!(out, "{line}");
    }
    let force: Grouping = groups::in_force(&planned.events);
    for (mark, line) in force.next.iter().zip(&planned.marks) {
        let state = |id: &str| {
            let state = super::state_of(id, planned);
            format!("{id}  {}  {state}", title_in(listing, id))
        };
        if line.item.is_some() {
            let _ = writeln!(out, "next  {}", state(&line.name()));
        } else {
            let _ = writeln!(out, "next  {}", line.name());
            for id in &mark.items {
                let _ = writeln!(out, "      {}", state(id));
            }
        }
        for blockers in line.blockers() {
            let _ = writeln!(out, "      {blockers}");
        }
    }
}

/// The head of the answer of a call that only orders.
pub fn head(event: Option<&Event>, course: &Now) -> String {
    let named = course.title.as_deref().unwrap_or(&course.goal);
    match event {
        Some(e) => format!("course {}: the order of {named}\n", e.id),
        None => format!("course {}: nothing changed in {named}\n", course.id),
    }
}
