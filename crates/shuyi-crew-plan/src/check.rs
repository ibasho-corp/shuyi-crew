//! [`check`]: what is wrong with a graph, before it is planned.

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::vec;
use alloc::vec::Vec;
use core::fmt;

use serde::{Deserialize, Serialize};

use crate::model::{DecisionId, Discovered, Graph, Item, ItemId, PATH, ResourceId};

/// A problem [`check`] found.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Problem {
    /// These items wait for each other through hard or discovered edges
    /// (one strongly connected set, sorted).
    Cycle {
        /// The items, sorted.
        items: Vec<ItemId>,
    },
    /// Two items share this id.
    DuplicateItem {
        /// The id.
        item: ItemId,
    },
    /// Two resources share this id.
    DuplicateResource {
        /// The id.
        resource: ResourceId,
    },
    /// An item waits for an id that is neither an item nor done.
    UnknownBlocker {
        /// The item.
        item: ItemId,
        /// The id it waits for.
        blocker: ItemId,
    },
    /// An item doubts an id that is not one of its blockers.
    DoubtedNotBlocker {
        /// The item.
        item: ItemId,
        /// The id it doubts.
        doubted: ItemId,
    },
    /// A discovered edge names an id that is neither an item nor done.
    UnknownDiscovered {
        /// The item that waits.
        item: ItemId,
        /// The item it waits on.
        on: ItemId,
    },
    /// An item writes a resource the graph doesn't declare (a `path:` entry
    /// needs none).
    DanglingResource {
        /// The item.
        item: ItemId,
        /// The resource.
        resource: ResourceId,
    },
    /// An item builds on a decision the graph doesn't know.
    DanglingAssumes {
        /// The item.
        item: ItemId,
        /// The decision.
        decision: DecisionId,
    },
    /// An item runs with no agent.
    NoAgents {
        /// The item.
        item: ItemId,
    },
}

impl Problem {
    /// Its code, for JSON and for a person to search.
    pub fn code(&self) -> &'static str {
        match self {
            Self::Cycle { .. } => "cycle",
            Self::DuplicateItem { .. } => "duplicate-item",
            Self::DuplicateResource { .. } => "duplicate-resource",
            Self::UnknownBlocker { .. } => "unknown-blocker",
            Self::DoubtedNotBlocker { .. } => "doubted-not-blocker",
            Self::UnknownDiscovered { .. } => "unknown-discovered",
            Self::DanglingResource { .. } => "dangling-resource",
            Self::DanglingAssumes { .. } => "dangling-assumes",
            Self::NoAgents { .. } => "no-agents",
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Cycle { items } => {
                f.write_str("in a cycle:")?;
                for item in items {
                    write!(f, " {item}")?;
                }
                Ok(())
            }
            Self::DuplicateItem { item } => write!(f, "two items are {item}"),
            Self::DuplicateResource { resource } => write!(f, "two resources are {resource}"),
            Self::UnknownBlocker { item, blocker } => {
                write!(f, "{item} is blocked by {blocker}, which is no item")
            }
            Self::DoubtedNotBlocker { item, doubted } => {
                write!(f, "{item} doubts {doubted}, which doesn't block it")
            }
            Self::UnknownDiscovered { item, on } => {
                write!(
                    f,
                    "{item} was found blocked on {on}, and one of them is no item"
                )
            }
            Self::DanglingResource { item, resource } => {
                write!(f, "{item} writes {resource}, which is no resource")
            }
            Self::DanglingAssumes { item, decision } => {
                write!(f, "{item} assumes {decision}, which is no decision")
            }
            Self::NoAgents { item } => write!(f, "{item} runs with no agent"),
        }
    }
}

/// Every problem of `graph`, sorted: cycles, unknown ids, dangling
/// resources and `assumes`, duplicates, an item with no agent.
pub fn check(graph: &Graph) -> Vec<Problem> {
    let mut problems = BTreeSet::new();
    let mut ids: BTreeMap<&ItemId, usize> = BTreeMap::new();
    for item in &graph.items {
        *ids.entry(&item.id).or_default() += 1;
    }
    for (id, count) in &ids {
        if *count > 1 {
            problems.insert(Problem::DuplicateItem {
                item: (*id).clone(),
            });
        }
    }
    let mut resources: BTreeMap<&ResourceId, usize> = BTreeMap::new();
    for resource in &graph.resources {
        *resources.entry(&resource.id).or_default() += 1;
    }
    for (id, count) in &resources {
        if *count > 1 {
            problems.insert(Problem::DuplicateResource {
                resource: (*id).clone(),
            });
        }
    }
    let known = |id: &ItemId| ids.contains_key(id) || graph.done.contains(id);
    let decisions: BTreeSet<&DecisionId> = graph.decisions.iter().collect();
    for item in &graph.items {
        let id = &item.id;
        for blocker in item.blocked_by.iter().filter(|b| !known(b)) {
            problems.insert(Problem::UnknownBlocker {
                item: id.clone(),
                blocker: blocker.clone(),
            });
        }
        for doubted in item.doubted.iter().filter(|d| !item.blocked_by.contains(d)) {
            problems.insert(Problem::DoubtedNotBlocker {
                item: id.clone(),
                doubted: doubted.clone(),
            });
        }
        for resource in &item.resources {
            if !resource.as_str().starts_with(PATH) && !resources.contains_key(resource) {
                problems.insert(Problem::DanglingResource {
                    item: id.clone(),
                    resource: resource.clone(),
                });
            }
        }
        for decision in item.assumes.iter().filter(|d| !decisions.contains(d)) {
            problems.insert(Problem::DanglingAssumes {
                item: id.clone(),
                decision: decision.clone(),
            });
        }
        if item.agents == 0 {
            problems.insert(Problem::NoAgents { item: id.clone() });
        }
    }
    for found in &graph.discovered {
        if !known(&found.item) || !known(&found.on) {
            problems.insert(Problem::UnknownDiscovered {
                item: found.item.clone(),
                on: found.on.clone(),
            });
        }
    }
    let graph = graph.normalized();
    let nodes: Vec<&ItemId> = graph.items.iter().map(|i| &i.id).collect();
    for component in cyclic_components(&waits_for(&graph.items, &graph.discovered, &nodes)) {
        problems.insert(Problem::Cycle {
            items: component.into_iter().map(|i| nodes[i].clone()).collect(),
        });
    }
    problems.into_iter().collect()
}

/// For each of `nodes` (sorted, each once), the indices of the nodes it
/// waits for: its blockers and what it was found blocked on, sorted.
pub(crate) fn waits_for<'x>(
    items: impl IntoIterator<Item = &'x Item>,
    discovered: impl IntoIterator<Item = &'x Discovered>,
    nodes: &[&ItemId],
) -> Vec<Vec<usize>> {
    let index = |id: &ItemId| nodes.binary_search(&id).ok();
    let mut adjacent = vec![Vec::new(); nodes.len()];
    for item in items {
        let Some(from) = index(&item.id) else {
            continue;
        };
        adjacent[from].extend(item.blocked_by.iter().filter_map(index));
    }
    for found in discovered {
        if let (Some(from), Some(on)) = (index(&found.item), index(&found.on)) {
            adjacent[from].push(on);
        }
    }
    for list in &mut adjacent {
        list.sort_unstable();
        list.dedup();
    }
    adjacent
}

/// The sets of nodes on a cycle: each strongly connected set with an edge
/// inside it, its members sorted, the sets in order of their least member.
pub(crate) fn cyclic_components(adjacent: &[Vec<usize>]) -> Vec<Vec<usize>> {
    let n = adjacent.len();
    let reach: Vec<Vec<bool>> = (0..n).map(|s| reachable(adjacent, s)).collect();
    let mut seen = vec![false; n];
    let mut components = Vec::new();
    for s in 0..n {
        if seen[s] || !reach[s][s] {
            continue;
        }
        let component: Vec<usize> = (0..n).filter(|&t| reach[s][t] && reach[t][s]).collect();
        for &t in &component {
            seen[t] = true;
        }
        components.push(component);
    }
    components
}

/// Which nodes a path of one edge or more leads to from `start`.
fn reachable(adjacent: &[Vec<usize>], start: usize) -> Vec<bool> {
    let mut reached = vec![false; adjacent.len()];
    let mut stack: Vec<usize> = adjacent[start].clone();
    while let Some(node) = stack.pop() {
        if !reached[node] {
            reached[node] = true;
            stack.extend(&adjacent[node]);
        }
    }
    reached
}

/// A shortest cycle through `start` in `component`, starting and ending at
/// `start`: `[start, …, start]`.
pub(crate) fn cycle_through(
    adjacent: &[Vec<usize>],
    component: &[usize],
    start: usize,
) -> Vec<usize> {
    let mut parent: BTreeMap<usize, usize> = BTreeMap::new();
    let mut queue = VecDeque::from([start]);
    while let Some(node) = queue.pop_front() {
        for &next in &adjacent[node] {
            if next == start {
                // Back from `node` to `start`, then forwards, and close.
                let mut path = vec![node];
                let mut at = node;
                while at != start {
                    at = parent[&at];
                    path.push(at);
                }
                path.reverse();
                path.push(start);
                return path;
            }
            if component.contains(&next) && !parent.contains_key(&next) {
                parent.insert(next, node);
                queue.push_back(next);
            }
        }
    }
    vec![start]
}
