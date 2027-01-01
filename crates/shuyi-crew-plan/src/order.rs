//! A course's order of priority (ticket 0281): which item gets the next
//! free slot, and what was passed over when a later one got it.
//!
//! The order is a list of [`Place`]s: what the user marked next, then each
//! group. [`crate::plan`] looks at them one after another, clean items then
//! speculative ones in each, so a slot goes to the first place with an item
//! that can start. It only chooses what starts next: nothing that runs is
//! touched.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use serde::{Deserialize, Serialize};

use crate::model::{Code, Held, ItemId, Plan};
use crate::plan::{WHY_BYTES, fit};

/// The fewest bytes a group's name is cut to in a line.
const NAME_BYTES: usize = 12;

/// What gives a [`Place`] its priority.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Priority {
    /// An item marked next.
    NextItem(ItemId),
    /// A group marked next.
    NextGroup(String),
    /// A group, by its turn.
    Group(String),
}

/// A step of the order: its items get a free slot before those of the
/// places after it.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Place {
    /// What it is: `None` for the items after every mark and group.
    pub by: Option<Priority>,
    /// Its items. In a [`Plan`], those that run nowhere yet, in the order
    /// they are looked at, a mark's open blockers just ahead of what waits
    /// for them.
    pub items: Vec<ItemId>,
}

impl Place {
    /// The place of `items`, by `by`.
    pub fn new(by: Priority, items: Vec<ItemId>) -> Self {
        Self {
            by: Some(by),
            items,
        }
    }
}

/// Why an item ahead of the one that started hasn't.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Passed {
    /// It waits for other tickets.
    Tickets,
    /// It overlaps with running work.
    Overlap,
    /// It needs more workers than are free.
    Workers,
    /// It waits for the user.
    User,
    /// It is parked.
    Parked,
    /// It failed past its retry bound.
    Failed,
    /// A problem holds it.
    Problem,
    /// Its footprint can't be read.
    Footprint,
    /// It needs another model or effort than the chat that asks.
    Chat,
    /// Its start failed, or the project doesn't say how it starts.
    Launch,
}

impl Passed {
    const fn of(code: Code) -> Self {
        match code {
            Code::Blocked | Code::Discovered | Code::Cycle => Self::Tickets,
            Code::Exclusive | Code::Lift | Code::Score => Self::Overlap,
            Code::Cap => Self::Workers,
            Code::Question
            | Code::Human
            | Code::HandsOff
            | Code::OffCourse
            | Code::FollowUpDepth => Self::User,
            Code::Parked => Self::Parked,
            Code::Failed => Self::Failed,
            Code::Problem => Self::Problem,
            Code::NoFootprint => Self::Footprint,
        }
    }

    /// What `n` items do.
    const fn words(self, n: u32) -> &'static str {
        match (self, n == 1) {
            (Self::Tickets, true) => "waits for other tickets",
            (Self::Tickets, false) => "wait for other tickets",
            (Self::Overlap, true) => "overlaps with running work",
            (Self::Overlap, false) => "overlap with running work",
            (Self::Workers, true) => "needs more workers than are free",
            (Self::Workers, false) => "need more workers than are free",
            (Self::User, true) => "waits for the user",
            (Self::User, false) => "wait for the user",
            (Self::Parked, true) => "is parked",
            (Self::Parked, false) => "are parked",
            (Self::Failed, _) => "failed too many times",
            (Self::Problem, true) => "is held by a problem",
            (Self::Problem, false) => "are held by a problem",
            (Self::Footprint, true) => "has no readable footprint",
            (Self::Footprint, false) => "have no readable footprint",
            (Self::Chat, true) => "needs another model or effort than this chat's",
            (Self::Chat, false) => "need another model or effort than this chat's",
            (Self::Launch, _) => "couldn't be launched",
        }
    }
}

/// A place passed over: how many of its items haven't started, by why, the
/// most first.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Over {
    /// What it is.
    pub by: Priority,
    /// Its items not started, counted by why.
    pub held: Vec<(Passed, u32)>,
}

/// An item that starts though a mark or an earlier group still has one that
/// hasn't.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PassedOver {
    /// The item that starts.
    pub item: ItemId,
    /// The places it passes over, in order.
    pub over: Vec<Over>,
    /// The same in one line for the user, at most [`WHY_BYTES`] bytes.
    pub line: String,
}

/// The items of `open` (indexes into `ids`, sorted as a plan with no order
/// takes them) by place: each of `order`, a mark's with their open blockers
/// on the course ahead of them (`waits`, through every level), then the rest
/// of the course, then what is off it. Each item is in the first that takes
/// it.
pub(crate) fn tiers(
    order: &[Place],
    open: &[usize],
    ids: &[&ItemId],
    waits: &[Vec<usize>],
    off_course: impl Fn(&ItemId) -> bool,
) -> Vec<(Option<Priority>, Vec<usize>)> {
    let turn: BTreeMap<usize, usize> = open.iter().enumerate().map(|(n, &i)| (i, n)).collect();
    let mut seen: BTreeSet<usize> = BTreeSet::new();
    let mut taken: BTreeSet<usize> = BTreeSet::new();
    let mut tiers = Vec::new();
    for place in order {
        let mut tier = Vec::new();
        let marked = matches!(
            place.by,
            Some(Priority::NextItem(_) | Priority::NextGroup(_))
        );
        for &member in open {
            if !place.items.contains(ids[member]) || off_course(ids[member]) {
                continue;
            }
            // Depth first, so a blocker is ahead of what waits for it. An
            // item is put back on the stack to come after its blockers.
            let mut stack = alloc::vec![(member, !marked)];
            while let Some((i, after)) = stack.pop() {
                if after {
                    if turn.contains_key(&i) && !off_course(ids[i]) && taken.insert(i) {
                        tier.push(i);
                    }
                } else if seen.insert(i) {
                    stack.push((i, true));
                    let mut blockers = waits[i].clone();
                    blockers.sort_by_key(|b| core::cmp::Reverse(turn.get(b).copied()));
                    stack.extend(blockers.into_iter().map(|b| (b, false)));
                }
            }
        }
        tiers.push((place.by.clone(), tier));
    }
    let rest = open.iter().copied().filter(|i| !taken.contains(i));
    let (off, on): (Vec<usize>, Vec<usize>) = rest.partition(|&i| off_course(ids[i]));
    tiers.push((None, on));
    tiers.push((None, off));
    tiers
}

impl Plan {
    /// Where `item` is in the order: 0 for one no place has (a run whose
    /// turn it is), as for every item of a plan with no order.
    pub fn turn(&self, item: &ItemId) -> usize {
        let at = self.places.iter().position(|p| p.items.contains(item));
        at.map_or(0, |at| at + 1)
    }

    /// Holds `held` too: items the planner wasn't given.
    pub fn hold(&mut self, held: impl IntoIterator<Item = Held>) {
        self.held.extend(held);
        self.say_passed_over();
    }

    pub(crate) fn say_passed_over(&mut self) {
        let started = self.run.iter().chain(&self.speculative);
        self.passed_over = started.filter_map(|i| self.passed(i, &[])).collect();
    }

    /// What `item` passes over as it starts, if anything: each mark and
    /// group ahead of it with an item held, or left (`left`, ready ones that
    /// didn't start, each with why).
    pub fn passed(&self, item: &ItemId, left: &[(ItemId, Passed)]) -> Option<PassedOver> {
        let why = |id: &ItemId| {
            if let Some((_, why)) = left.iter().find(|(i, _)| i == id) {
                return Some(*why);
            }
            let held = self.held.iter().find(|h| h.item == *id);
            held.map(|h| Passed::of(h.why.code))
        };
        let ahead = self.places.iter().take(self.turn(item).saturating_sub(1));
        let mut line = None;
        let mut over = Vec::new();
        for place in ahead {
            let Some(by) = &place.by else { continue };
            let mut counts: BTreeMap<Passed, u32> = BTreeMap::new();
            for why in place.items.iter().filter_map(why) {
                *counts.entry(why).or_default() += 1;
            }
            let mut held: Vec<(Passed, u32)> = counts.into_iter().collect();
            held.sort_by_key(|(why, n)| (core::cmp::Reverse(*n), *why));
            if held.is_empty() {
                continue;
            }
            if line.is_none() {
                line = Some(match by {
                    Priority::NextItem(id) => Said::Item(id, why(id)),
                    Priority::NextGroup(name) | Priority::Group(name) => Said::Group {
                        name,
                        marked: matches!(by, Priority::NextGroup(_)),
                        some: place.items.iter().any(|i| why(i).is_none()),
                        held: held.clone(),
                    },
                });
            }
            over.push(Over {
                by: by.clone(),
                held,
            });
        }
        let line = line?.line(item, over.len() - 1);
        Some(PassedOver {
            item: item.clone(),
            over,
            line,
        })
    }
}

/// The first place passed over, as its line says it.
enum Said<'a> {
    /// A marked item, and its own reason.
    Item(&'a ItemId, Option<Passed>),
    Group {
        name: &'a str,
        marked: bool,
        /// Whether some of it starts beside.
        some: bool,
        held: Vec<(Passed, u32)>,
    },
}

impl Said<'_> {
    /// Why `item` started before it, and that `more` places are passed over
    /// too. A long group's name is cut before any reason.
    fn line(&self, item: &ItemId, more: usize) -> String {
        let more = match more {
            0 => String::new(),
            n => format!("; {n} more passed over"),
        };
        let (name, marked, some, held) = match self {
            Self::Item(id, why) => {
                let why = why.map_or("hasn't started", |why| why.words(1));
                return fit(format!("{item} started: {id}, marked next, {why}{more}"));
            }
            Self::Group {
                name,
                marked,
                some,
                held,
            } => (*name, *marked, *some, held),
        };
        let mark = if marked { ", marked next," } else { "" };
        let say = |name: &str, counted: bool| {
            let what = if let [(why, _)] = held.as_slice() {
                let all = if some { "the rest of" } else { "everything in" };
                format!("{all} the {name} group{mark} {}", why.words(1))
            } else {
                let none = if some { "nothing more" } else { "nothing" };
                let counts: Vec<String> = held
                    .iter()
                    .map(|(why, n)| format!("{n} {}", why.words(*n)))
                    .collect();
                let counts = if counted {
                    format!(" ({})", counts.join(", "))
                } else {
                    String::new()
                };
                format!("{none} in the {name} group{mark} can start{counts}")
            };
            format!("{item} started: {what}{more}")
        };
        for counted in [true, false] {
            let whole = say(name, counted);
            let Some(excess) = whole.len().checked_sub(WHY_BYTES).filter(|n| *n > 0) else {
                return whole;
            };
            let mut end = name
                .len()
                .saturating_sub(excess + '…'.len_utf8())
                .max(NAME_BYTES)
                .min(name.len());
            while !name.is_char_boundary(end) {
                end -= 1;
            }
            let cut = say(&format!("{}…", &name[..end]), counted);
            if cut.len() <= WHY_BYTES {
                return cut;
            }
        }
        fit(say(name, false))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Why;

    /// A plan where `9` starts after `places`, whose items are each held
    /// with a code.
    fn passing(places: &[(Priority, &[(&str, Code)])]) -> Plan {
        let mut plan = Plan::new();
        plan.run = alloc::vec!["9".into()];
        for (by, items) in places {
            let ids = items.iter().map(|(i, _)| ItemId::new(*i)).collect();
            plan.places.push(Place::new(by.clone(), ids));
            let held = items.iter().map(|(i, c)| Held::new(*i, Why::new(*c, "w")));
            plan.held.extend(held);
        }
        plan.places.push(Place {
            by: None,
            items: alloc::vec!["9".into()],
        });
        plan.say_passed_over();
        plan
    }

    fn said(plan: &Plan) -> String {
        plan.passed_over
            .first()
            .map_or_else(String::new, |p| p.line.clone())
    }

    #[test]
    fn a_line_says_what_was_passed_over_and_why() {
        let docs = || Priority::Group("docs".into());
        let one = passing(&[(docs(), &[("1", Code::Exclusive), ("2", Code::Score)])]);
        assert_eq!(
            said(&one),
            "9 started: everything in the docs group overlaps with running work"
        );
        let mixed: &[(&str, Code)] = &[
            ("1", Code::Exclusive),
            ("2", Code::Blocked),
            ("3", Code::Discovered),
        ];
        assert_eq!(
            said(&passing(&[(docs(), mixed)])),
            "9 started: nothing in the docs group can start (2 wait for other tickets, \
             1 overlaps with running work)"
        );
        let marked = passing(&[
            (Priority::NextItem("1".into()), &[("1", Code::Cap)]),
            (docs(), &[("2", Code::Parked)]),
        ]);
        assert_eq!(
            said(&marked),
            "9 started: 1, marked next, needs more workers than are free; 1 more passed over"
        );
        // One the chat can't run is ahead too, though the plan starts it.
        let mut left = passing(&[(docs(), &[])]);
        assert_eq!(said(&left), "");
        left.places[0].items = alloc::vec!["1".into()];
        left.run.push("1".into());
        for (why, said) in [
            (
                Passed::Chat,
                "needs another model or effort than this chat's",
            ),
            (Passed::Launch, "couldn't be launched"),
        ] {
            let line = left.passed(&"9".into(), &[("1".into(), why)]);
            assert_eq!(
                line.map(|p| p.line),
                Some(format!("9 started: everything in the docs group {said}"))
            );
        }
    }

    #[test]
    fn a_line_keeps_its_reason_and_its_count_however_long_the_name() {
        let long = Priority::NextGroup("é".repeat(40));
        let every = [
            Code::Blocked,
            Code::Score,
            Code::Cap,
            Code::HandsOff,
            Code::Parked,
            Code::Failed,
        ];
        let ids = ["1", "2", "3", "4", "5", "6"];
        let all: Vec<(&str, Code)> = ids.into_iter().zip(every).collect();
        for held in [&all[..], &all[..2], &all[..1]] {
            let line = said(&passing(&[
                (long.clone(), held),
                (Priority::Group("b".into()), &[("7", Code::Blocked)]),
            ]));
            assert!(line.len() <= WHY_BYTES, "{}: {line}", line.len());
            assert!(line.ends_with("; 1 more passed over"), "{line}");
        }
    }
}
