//! [`unfold`]: a course (ticket 3732), the items a user's goal names and
//! every item they wait on, transitively, as one graph.
//!
//! The goal's items are picked by the program (a milestone, a range, the
//! ids the conductor chose); this module only follows the blockers, puts
//! the items in waves, and refuses a course whose items wait on each other
//! in a cycle.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::vec::Vec;
use core::fmt;

use serde::{Deserialize, Serialize};

use crate::check::{cycle_through, cyclic_components};
use crate::model::ItemId;

/// An open item as the project lists it: what it still waits for.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Open {
    /// The item.
    pub id: ItemId,
    /// The ids it still waits for: not done, each a blocker.
    #[serde(default)]
    pub waits_for: Vec<ItemId>,
}

impl Open {
    /// `id`, waiting for `waits_for`.
    pub fn new(id: impl Into<ItemId>, waits_for: Vec<ItemId>) -> Self {
        Self {
            id: id.into(),
            waits_for,
        }
    }
}

/// A course, unfolded.
#[non_exhaustive]
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Unfolded {
    /// Its items, each with its wave (1 for an item that waits on no item
    /// of the course, else one more than the latest wave it waits on), in
    /// wave order, then by id.
    pub waves: Vec<(ItemId, u32)>,
    /// The ids its items wait on that the listing doesn't hold (another
    /// repository's, or one the project couldn't read): never planned, and
    /// what waits on them stays blocked.
    pub outside: Vec<ItemId>,
}

impl Unfolded {
    /// Its items, in wave order.
    pub fn items(&self) -> Vec<ItemId> {
        self.waves.iter().map(|(id, _)| id.clone()).collect()
    }
}

/// Why a goal doesn't unfold.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum NoCourse {
    /// The goal names no item.
    Empty,
    /// A goal id isn't an open item.
    NotOpen(ItemId),
    /// Its items wait on each other: the cycle, its first item again last.
    Cycle(Vec<ItemId>),
}

impl fmt::Display for NoCourse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Empty => f.write_str("the goal names no open item"),
            Self::NotOpen(id) => write!(f, "{id} isn't an open item"),
            Self::Cycle(path) => {
                f.write_str("its items wait on each other in a cycle: ")?;
                for (n, id) in path.iter().enumerate() {
                    if n > 0 {
                        f.write_str(" → ")?;
                    }
                    write!(f, "{id}")?;
                }
                Ok(())
            }
        }
    }
}

/// The course of `goal` over `open`: the goal's items and every open item
/// they wait on through `waits_for`, transitively, in waves. Refused when
/// the goal is empty, names an id `open` doesn't list, or its items wait on
/// each other in a cycle. The same answer whatever the order of the inputs.
pub fn unfold(open: &[Open], goal: &[ItemId]) -> Result<Unfolded, NoCourse> {
    let mut by_id: BTreeMap<&ItemId, BTreeSet<&ItemId>> = BTreeMap::new();
    for item in open {
        by_id.entry(&item.id).or_default().extend(&item.waits_for);
    }
    if goal.is_empty() {
        return Err(NoCourse::Empty);
    }
    let mut members: BTreeSet<&ItemId> = BTreeSet::new();
    let mut outside: BTreeSet<ItemId> = BTreeSet::new();
    let mut stack: Vec<&ItemId> = Vec::new();
    for id in goal {
        if !by_id.contains_key(id) {
            return Err(NoCourse::NotOpen(id.clone()));
        }
        stack.push(id);
    }
    while let Some(id) = stack.pop() {
        if !members.insert(id) {
            continue;
        }
        for blocker in &by_id[id] {
            if by_id.contains_key(blocker) {
                stack.push(blocker);
            } else {
                outside.insert((*blocker).clone());
            }
        }
    }
    let nodes: Vec<&ItemId> = members.iter().copied().collect();
    let index = |id: &ItemId| nodes.binary_search(&id).ok();
    let adjacent: Vec<Vec<usize>> = nodes
        .iter()
        .map(|id| by_id[id].iter().filter_map(|b| index(b)).collect())
        .collect();
    if let Some(component) = cyclic_components(&adjacent).first() {
        let path = cycle_through(&adjacent, component, component[0]);
        return Err(NoCourse::Cycle(
            path.into_iter().map(|n| nodes[n].clone()).collect(),
        ));
    }
    // No cycle: each item's wave is one more than its blockers' latest.
    let mut wave: Vec<Option<u32>> = alloc::vec![None; nodes.len()];
    let mut left = nodes.len();
    while left > 0 {
        for n in 0..nodes.len() {
            if wave[n].is_some() {
                continue;
            }
            let blockers: Option<Vec<u32>> = adjacent[n].iter().map(|&b| wave[b]).collect();
            if let Some(blockers) = blockers {
                wave[n] = Some(blockers.into_iter().max().unwrap_or(0).saturating_add(1));
                left -= 1;
            }
        }
    }
    let mut waves: Vec<(ItemId, u32)> = nodes
        .iter()
        .zip(wave)
        .map(|(id, w)| ((*id).clone(), w.unwrap_or(1)))
        .collect();
    waves.sort_by(|(a, wa), (b, wb)| wa.cmp(wb).then_with(|| a.cmp(b)));
    Ok(Unfolded {
        waves,
        outside: outside.into_iter().collect(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::vec;

    fn ids(list: &[&str]) -> Vec<ItemId> {
        list.iter().map(|s| ItemId::new(*s)).collect()
    }

    fn open(id: &str, waits: &[&str]) -> Open {
        Open::new(id, ids(waits))
    }

    #[test]
    fn a_goal_unfolds_into_its_blockers_first_transitively() {
        // 3 waits on 2, which waits on 1 (outside the goal), and on
        // game#9, which the listing doesn't hold; 4 is unrelated.
        let listing = [
            open("1", &[]),
            open("2", &["1", "game#9"]),
            open("3", &["2"]),
            open("4", &[]),
        ];
        let course = unfold(&listing, &ids(&["3"])).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            course.waves,
            vec![
                (ItemId::new("1"), 1),
                (ItemId::new("2"), 2),
                (ItemId::new("3"), 3)
            ]
        );
        assert_eq!(course.outside, ids(&["game#9"]));
        assert_eq!(course.items(), ids(&["1", "2", "3"]));
    }

    #[test]
    fn the_same_course_whatever_the_order() {
        let a = [open("1", &[]), open("2", &["1"]), open("3", &["1"])];
        let b = [open("3", &["1"]), open("2", &["1"]), open("1", &[])];
        let one = unfold(&a, &ids(&["2", "3"]));
        let two = unfold(&b, &ids(&["3", "2"]));
        assert_eq!(one, two);
    }

    #[test]
    fn a_cycle_in_the_course_is_refused_naming_it() {
        let listing = [open("1", &["2"]), open("2", &["1"]), open("3", &["1"])];
        let refused = unfold(&listing, &ids(&["3"]));
        assert_eq!(refused, Err(NoCourse::Cycle(ids(&["1", "2", "1"]))));
        let text = alloc::format!("{}", NoCourse::Cycle(ids(&["1", "2", "1"])));
        assert_eq!(text, "its items wait on each other in a cycle: 1 → 2 → 1");
    }

    #[test]
    fn a_goal_naming_no_open_item_is_refused() {
        let listing = [open("1", &[])];
        assert_eq!(unfold(&listing, &[]), Err(NoCourse::Empty));
        assert_eq!(
            unfold(&listing, &ids(&["7"])),
            Err(NoCourse::NotOpen(ItemId::new("7")))
        );
    }
}
