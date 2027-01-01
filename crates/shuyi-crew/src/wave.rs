//! From a project's answers and the live runs to the planner's inputs, and
//! from its plan to what `shuyi-crew plan` prints. Pure: the program runs
//! the commands and reads the live state, this only maps.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use shuyi_crew_plan::{
    Discovered, Edge, EdgeKind, Given, Graph, Item, ItemId, Mode, PATH, Params, Permille, Plan,
    Problem, ProblemId, Resource, ResourceId, Running, Verdict,
};

use crate::answers::{Conflicts, Footprint, Kind};

/// A run in flight: an open `start` of the journal, and what its branch
/// claimed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveRun {
    /// The item it started.
    pub item: String,
    /// Its branch.
    pub branch: String,
    /// The resources its branch holds, each with whether it holds it
    /// exclusively.
    pub claims: Vec<(String, bool)>,
    /// Whether it has an open `start`. A branch that holds claims with
    /// none (it claimed before it started, or kept its claims after it
    /// finished) is a run whose item is `branch:<branch>`: its claims
    /// count, and it takes no slot of the cap ([`cap`]). A run that only
    /// waits, for its merge or the land lock, is one too, under its own
    /// item (ticket 0195).
    pub started: bool,
}

/// The graph of the ready `items`, each with its footprint, beside the
/// `live` runs: each path an item writes is a `path:` resource, each of
/// its resources a declared [`Resource`] whose mode is its kind. A
/// resource two footprints or a claim give two kinds takes the stricter
/// (`Exclusive`; else `Semantic` at the higher rate when either is; else
/// the higher `Ordinary` rate; else `Append`); a claim
/// held exclusively makes its resource `Exclusive`.
pub fn graph(items: &[(String, Footprint)], live: &[LiveRun]) -> Graph {
    let mut modes: BTreeMap<String, Mode> = BTreeMap::new();
    let mut declare = |id: &str, mode: Mode| {
        modes
            .entry(id.to_owned())
            .and_modify(|m| *m = stricter(*m, mode))
            .or_insert(mode);
    };
    let mut graph_items = Vec::new();
    for (id, footprint) in items {
        let mut resources: Vec<ResourceId> = footprint
            .paths
            .iter()
            .map(|p| ResourceId::new(format!("{PATH}{}", p.path)))
            .collect();
        for r in &footprint.resources {
            declare(&r.id, mode(r.kind));
            resources.push(ResourceId::new(r.id.clone()));
        }
        graph_items.push(Item::new(id.as_str()).with_resources(resources));
    }
    for run in live {
        for (resource, exclusive) in &run.claims {
            if *exclusive && !resource.starts_with(PATH) {
                declare(resource, Mode::Exclusive);
            }
        }
    }
    Graph::new(graph_items).with_resources(
        modes
            .into_iter()
            .map(|(id, mode)| Resource::new(id, mode))
            .collect(),
    )
}

/// An open refused claim (ticket 0016), as `plan` reads it: the refused
/// run's item, the holder's item when known, the holder's branch, the
/// branch the refusal was journaled on, and the resources refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Refused {
    /// The refused run's item.
    pub item: String,
    /// The holder's item, when known.
    pub on: Option<String>,
    /// The holder's branch.
    pub holder: String,
    /// The branch that was refused.
    pub worker: String,
    /// The resources the holder holds exclusively that were refused.
    pub resources: Vec<String>,
}

/// `graph` with each of `refused` read in: a `Discovered` edge from the
/// holder's item to the refused run's (`from` goes first, `to` waits),
/// one a pair, its why `<resources> held exclusively by <holder's item>`.
/// An end that the project's `items` doesn't list but that is `running`
/// is added as an item of its own, never planned (it runs), so the edge
/// is drawn. A refusal whose holder's item isn't known, is the refused
/// run's own, or is neither listed nor running is no edge: it holds the
/// refused item naming the holder's branch (the second list, for
/// [`params`]).
pub fn refusals(
    mut graph: Graph,
    refused: &[Refused],
    running: &[Running],
) -> (Graph, Vec<(String, String)>) {
    let running: BTreeSet<&str> = running.iter().map(|r| r.item.as_str()).collect();
    let mut known: BTreeSet<String> = graph.items.iter().map(|i| i.id.to_string()).collect();
    // Each pair once, with every resource its refusals name, and the
    // first refusal's branch as the finder.
    let mut found: BTreeMap<(&str, &str), (&str, BTreeSet<&str>)> = BTreeMap::new();
    let mut by_branch = Vec::new();
    for r in refused {
        let edge =
            r.on.as_ref()
                .filter(|on| **on != r.item)
                .filter(|on| known.contains(*on) || running.contains(on.as_str()))
                .filter(|_| known.contains(&r.item) || running.contains(r.item.as_str()));
        match edge {
            Some(on) => {
                for end in [on, &r.item] {
                    if known.insert(end.clone()) {
                        graph.items.push(Item::new(end.as_str()));
                    }
                }
                found
                    .entry((r.item.as_str(), on.as_str()))
                    .or_insert_with(|| (r.worker.as_str(), BTreeSet::new()))
                    .1
                    .extend(r.resources.iter().map(String::as_str));
            }
            None => by_branch.push((r.holder.clone(), r.item.clone())),
        }
    }
    graph
        .discovered
        .extend(found.into_iter().map(|((item, on), (worker, resources))| {
            let resources: Vec<&str> = resources.into_iter().collect();
            Discovered::new(item, on, worker)
                .with_why(format!("{} held exclusively by {on}", resources.join(", ")))
        }));
    (graph, by_branch)
}

/// Why `live` can't be planned, if it can't: a branch holds a `path:`
/// resource exclusively, which `claim` no longer takes but an older
/// version could have stored. The planner reads a `path:` id as a path,
/// never exclusive, so it would plan an item that claim then refuses.
pub fn unplannable(live: &[LiveRun]) -> Option<String> {
    let held: BTreeSet<(&str, &str)> = live
        .iter()
        .flat_map(|run| {
            run.claims
                .iter()
                .filter(|(r, exclusive)| *exclusive && r.starts_with(PATH))
                .map(|(r, _)| (run.branch.as_str(), r.as_str()))
        })
        .collect();
    let (branch, resource) = held.first()?;
    Some(format!(
        "branch `{branch}` holds {resource} exclusively, which an older shuyi-crew \
         could claim and the plan can't weigh: it is freed with \
         `shuyi-crew release --holder {branch}` once that run has landed or the user \
         says it is abandoned, then plan again"
    ))
}

/// The planner's mode of a footprint's kind.
pub fn mode(kind: Kind) -> Mode {
    match kind {
        Kind::Exclusive => Mode::Exclusive,
        Kind::Append => Mode::Append,
        Kind::Ordinary(p) => Mode::Ordinary(Permille::saturating(p)),
        Kind::Semantic(p) => Mode::Semantic(Permille::saturating(p)),
    }
}

/// The stricter of two modes, in either order: `Exclusive`; else, when
/// either is `Semantic`, `Semantic` at the higher of the two rates (an
/// `Ordinary` rate counts, `Append` has none); else the higher `Ordinary`
/// rate; else `Append`.
fn stricter(a: Mode, b: Mode) -> Mode {
    let rate = |m: Mode| match m {
        Mode::Ordinary(p) | Mode::Semantic(p) => Some(p),
        _ => None,
    };
    let higher = rate(a).max(rate(b));
    match (a, b) {
        (Mode::Exclusive, _) | (_, Mode::Exclusive) => Mode::Exclusive,
        (Mode::Semantic(_), _) | (_, Mode::Semantic(_)) => {
            Mode::Semantic(higher.unwrap_or(Permille::ZERO))
        }
        (Mode::Ordinary(_), _) | (_, Mode::Ordinary(_)) => {
            Mode::Ordinary(higher.unwrap_or(Permille::ZERO))
        }
        _ => Mode::Append,
    }
}

/// The planner's running items: one per item a live run works, with every
/// resource its runs' branches hold.
pub fn running(live: &[LiveRun]) -> Vec<Running> {
    let mut claims: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for run in live {
        claims
            .entry(run.item.as_str())
            .or_default()
            .extend(run.claims.iter().map(|(r, _)| r.as_str()));
    }
    claims
        .into_iter()
        .map(|(item, held)| {
            Running::new(item).with_claimed(held.into_iter().map(ResourceId::from).collect())
        })
        .collect()
}

/// The cap the planner plans with, `cap` agents beside the `live` runs,
/// of which it is given `running` ([`running`]'s, less those a caller
/// leaves out): each started run beyond one an item (two branches that
/// started the same item, which the planner, keeping one running entry an
/// item, sees as one) takes a slot off it; each entry of `running` with no
/// started run (a branch holding claims, a run that only waits) gives its
/// slot back. One the planner doesn't count gives none (ticket 0195).
pub fn cap(cap: u32, live: &[LiveRun], running: &[Running]) -> u32 {
    let started: Vec<&str> = live
        .iter()
        .filter(|r| r.started)
        .map(|r| r.item.as_str())
        .collect();
    let items: BTreeSet<&str> = started.iter().copied().collect();
    let extra = u32::try_from(started.len() - items.len()).unwrap_or(u32::MAX);
    let holders = running
        .iter()
        .filter(|r| !items.contains(r.item.as_str()))
        .count();
    let holders = u32::try_from(holders).unwrap_or(u32::MAX);
    cap.saturating_sub(extra).saturating_add(holders)
}

/// Whether a slot of `cap` is free beside the `live` runs, `running` as
/// [`cap`] takes them.
pub fn slot_free(agents: u32, live: &[LiveRun], running: &[Running]) -> bool {
    usize::try_from(cap(agents, live, running)).is_ok_and(|cap| cap > running.len())
}

/// The verdicts of `conflicts`' rows on two of `ids`: a row `together:
/// false` that is `trusted` holds its pair apart; one that isn't trusted
/// lets them run together at its score (speculative from the planner's
/// `speculate_from`); a row `together: true` lets them run together.
pub fn verdicts(conflicts: &Conflicts, ids: &BTreeSet<&str>) -> Vec<Given> {
    conflicts
        .pairs
        .iter()
        .filter(|row| ids.contains(row.a.as_str()) && ids.contains(row.b.as_str()))
        .map(|row| {
            let together = row.together || !row.trusted;
            let verdict = Verdict::new(together, Permille::saturating(row.score_permille))
                .with_reasons(row.reasons.clone());
            Given::new(row.a.as_str(), row.b.as_str(), verdict)
        })
        .collect()
}

/// The pairs of `ids` that `conflicts` gives no row, in either order, each
/// `(a, b)` in `ids`' order. Such a pair is planned on its footprints
/// alone (ticket 0018).
pub fn missing_pairs(conflicts: &Conflicts, ids: &[String]) -> Vec<(String, String)> {
    let rows: BTreeSet<(&str, &str)> = conflicts
        .pairs
        .iter()
        .flat_map(|r| [(r.a.as_str(), r.b.as_str()), (r.b.as_str(), r.a.as_str())])
        .collect();
    let mut missing = Vec::new();
    for (i, a) in ids.iter().enumerate() {
        for b in &ids[i + 1..] {
            if !rows.contains(&(a.as_str(), b.as_str())) {
                missing.push((a.clone(), b.clone()));
            }
        }
    }
    missing
}

/// How many pairs [`missing_pairs`]' warning names.
const PAIRS_NAMED: usize = 3;

/// The warning for `missing` of the `ids` given to `command`, `None` when
/// no pair is missing.
pub fn missing_pairs_warning(
    command: &str,
    ids: &[String],
    missing: &[(String, String)],
) -> Option<String> {
    if missing.is_empty() {
        return None;
    }
    let n = ids.len();
    let all = n * n.saturating_sub(1) / 2;
    let named: Vec<String> = missing
        .iter()
        .take(PAIRS_NAMED)
        .map(|(a, b)| format!("{a}-{b}"))
        .collect();
    let more = if missing.len() > PAIRS_NAMED {
        ", …"
    } else {
        ""
    };
    Some(format!(
        "warning: {command} gave no row for {} of {all} pairs ({}{more}): \
         they are planned on their footprints alone",
        missing.len(),
        named.join(", ")
    ))
}

/// What text `plan` prints when every ready item is already running, so
/// the plan has nothing to say: `nothing to start: N running (ids)`.
/// `None` when the plan says something, or no ready item runs.
pub fn nothing_to_start(plan: &Plan, ready: &[String], live: &[LiveRun]) -> Option<String> {
    if !(plan.run.is_empty() && plan.speculative.is_empty() && plan.held.is_empty()) {
        return None;
    }
    let running: Vec<&str> = ready
        .iter()
        .map(String::as_str)
        .filter(|id| live.iter().any(|r| r.item == *id))
        .collect();
    (!running.is_empty()).then(|| {
        format!(
            "nothing to start: {} running ({})",
            running.len(),
            running.join(", ")
        )
    })
}

/// The params of a plan: up to `cap` agents (as [`cap`] gives it),
/// `verdicts` given, the items blocking `problems` hold, the items
/// refused claims hold on a branch (`by_branch`, from [`refusals`]),
/// every weight and threshold the planner's default.
pub fn params(
    cap: u32,
    verdicts: Vec<Given>,
    problems: Vec<(String, String)>,
    by_branch: Vec<(String, String)>,
) -> Params {
    Params::new(cap)
        .with_verdicts(verdicts)
        .with_open_problems(
            problems
                .into_iter()
                .map(|(p, item)| (ProblemId::new(p), ItemId::new(item)))
                .collect(),
        )
        .with_blocked_on_branch(
            by_branch
                .into_iter()
                .map(|(branch, item)| (branch, ItemId::new(item)))
                .collect(),
        )
}

/// `graph` without the items a problem names, and a warning for each
/// problem.
pub fn sound(mut graph: Graph, problems: &[Problem]) -> (Graph, Vec<String>) {
    let mut unsound: BTreeSet<&ItemId> = BTreeSet::new();
    for problem in problems {
        match problem {
            Problem::Cycle { items } => unsound.extend(items),
            Problem::UnknownBlocker { item, .. }
            | Problem::DoubtedNotBlocker { item, .. }
            | Problem::DanglingResource { item, .. }
            | Problem::DanglingAssumes { item, .. }
            | Problem::NoAgents { item } => {
                unsound.insert(item);
            }
            // A duplicate the planner reads once, the least; an edge a
            // worker found names no item of this graph.
            _ => {}
        }
    }
    let warnings = problems
        .iter()
        .map(|p| format!("warning: {} ({}): left out of the plan", p, p.code()))
        .collect();
    graph.items.retain(|item| !unsound.contains(&item.id));
    (graph, warnings)
}

/// What `plan` prints: the items to run, then the speculative ones, each
/// with what it lands after, then each held item with its why.
pub fn text(plan: &Plan) -> String {
    let mut out = String::new();
    for id in &plan.run {
        let _ = writeln!(out, "run          {id}");
    }
    for id in &plan.speculative {
        let after: Vec<&str> = plan
            .edges
            .iter()
            .filter(|e| e.kind == EdgeKind::Soft && e.to == *id)
            .map(|e| e.from.as_str())
            .collect();
        if after.is_empty() {
            let _ = writeln!(out, "speculative  {id}");
        } else {
            let _ = writeln!(out, "speculative  {id}  (lands after {})", after.join(", "));
        }
    }
    for held in &plan.held {
        let _ = writeln!(out, "held         {}", held.why.line);
    }
    out
}

/// The tag of `plan --json`'s answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum PlanTag {
    /// Version 1.
    #[serde(rename = "shuyi-crew/plan/v1")]
    V1,
}

/// `shuyi-crew plan --json`: the wave, the form the conductor reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(title = "shuyi-crew/plan/v1", deny_unknown_fields)]
pub struct PlanV1 {
    /// `shuyi-crew/plan/v1`.
    pub schema: PlanTag,
    /// The items to start, in the order they were picked.
    pub run: Vec<String>,
    /// The items to start as speculative, each scored against the items of
    /// its `Soft` edges: it lands when it passes, before or after them.
    pub speculative: Vec<String>,
    /// Every other ready item, each with one why.
    pub held: Vec<HeldV1>,
    /// The edges the planner saw, sorted.
    pub edges: Vec<EdgeV1>,
    /// The items to start though a mark or an earlier group of the course
    /// still has one that hasn't started; left out when there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub passed_over: Vec<PassedOverV1>,
}

/// An item to start, and what it passes over.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PassedOverV1 {
    /// The item to start.
    pub item: String,
    /// The marks and groups ahead of it, in order.
    pub over: Vec<OverV1>,
    /// One line for the user, `<item> started: <why>`, at most 160 bytes.
    #[schemars(length(max = 160))]
    pub line: String,
}

/// A mark or a group passed over: one of `item` and `group`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct OverV1 {
    /// The item marked next.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// The group, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// Whether it is marked next.
    pub next: bool,
    /// Its items that haven't started, counted by why, the most first.
    pub held: Vec<PassedV1>,
}

/// How many items haven't started for one reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct PassedV1 {
    /// The reason.
    pub why: PassedWhyV1,
    /// How many.
    pub items: u32,
}

/// Why an item ahead of the one to start hasn't started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum PassedWhyV1 {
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

/// An item held, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct HeldV1 {
    /// The item.
    pub item: String,
    /// Why it waits.
    pub why: WhyV1,
}

/// Why an item waits, or why an edge is there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct WhyV1 {
    /// The kind of the first reason.
    pub code: CodeV1,
    /// One line, `<item> waits: <reason>[; <reason>]`, at most 160 bytes.
    #[schemars(length(max = 160))]
    pub line: String,
}

/// The kind of a why.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum CodeV1 {
    /// A blocker not done.
    Blocked,
    /// Both write an `Exclusive` resource.
    Exclusive,
    /// Both say a word lifting at or over the hold.
    Lift,
    /// The pair's score.
    Score,
    /// No slot left under the cap.
    Cap,
    /// An open blocking question.
    Question,
    /// A blocker a worker found.
    Discovered,
    /// A cycle of blockers.
    Cycle,
    /// An open blocking problem a run reported.
    Problem,
    /// Its footprint couldn't be read: never started.
    #[serde(rename = "no-footprint")]
    NoFootprint,
    /// It needs the user (a decision, a setup, a sign-off), who is asked.
    Human,
    /// It needs the user, who is away (hands-off): held, not asked.
    #[serde(rename = "hands-off")]
    HandsOff,
    /// Parked: starting it is the user's call.
    Parked,
    /// It failed past its retry bound: the user clears it once its cause
    /// is fixed.
    Failed,
    /// Off the course, which doesn't fill idle slots.
    #[serde(rename = "off-course")]
    OffCourse,
    /// A follow-up past the generations the course takes: the user frees
    /// it by naming it in a `course` call.
    #[serde(rename = "follow-up-depth")]
    FollowUpDepth,
}

/// An edge: `to` waits for `from`, or was scored against it (`Soft`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(deny_unknown_fields)]
pub struct EdgeV1 {
    /// The item that goes first.
    pub from: String,
    /// The item that waits.
    pub to: String,
    /// Its kind.
    pub kind: EdgeKindV1,
    /// Why it is there.
    pub why: WhyV1,
    /// A hard edge whose blocker is doubted.
    pub doubted: bool,
}

/// The kind of an edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub enum EdgeKindV1 {
    /// A blocker.
    Hard,
    /// A shared `Exclusive` resource or a high-lift word.
    InferredExclusive,
    /// A score in `[speculate_from, hold_at)`: `to` runs as speculative,
    /// scored against `from`; it orders nothing at landing.
    Soft,
    /// A blocker a worker found.
    Discovered,
}

impl PlanV1 {
    /// `plan` in version 1: an error when the planner says something this
    /// version has no word for.
    pub fn new(plan: &Plan) -> Result<Self, String> {
        let ids = |ids: &[ItemId]| ids.iter().map(ToString::to_string).collect();
        Ok(Self {
            schema: PlanTag::V1,
            run: ids(&plan.run),
            speculative: ids(&plan.speculative),
            held: plan
                .held
                .iter()
                .map(|h| {
                    Ok(HeldV1 {
                        item: h.item.to_string(),
                        why: why(&h.why)?,
                    })
                })
                .collect::<Result<_, String>>()?,
            edges: plan.edges.iter().map(edge).collect::<Result<_, _>>()?,
            passed_over: plan
                .passed_over
                .iter()
                .map(|p| {
                    Ok(PassedOverV1 {
                        item: p.item.to_string(),
                        over: p.over.iter().map(over).collect::<Result<_, String>>()?,
                        line: p.line.clone(),
                    })
                })
                .collect::<Result<_, String>>()?,
        })
    }
}

fn over(over: &shuyi_crew_plan::Over) -> Result<OverV1, String> {
    use shuyi_crew_plan::Priority;
    let (item, group, next) = match &over.by {
        Priority::NextItem(id) => (Some(id.to_string()), None, true),
        Priority::NextGroup(name) => (None, Some(name.clone()), true),
        Priority::Group(name) => (None, Some(name.clone()), false),
        _ => return Err("the plan passes over what plan/v1 has no word for".to_owned()),
    };
    let held = over.held.iter().map(|(why, items)| {
        Ok(PassedV1 {
            why: same(why)?,
            items: *items,
        })
    });
    Ok(OverV1 {
        item,
        group,
        next,
        held: held.collect::<Result<_, String>>()?,
    })
}

fn why(why: &shuyi_crew_plan::Why) -> Result<WhyV1, String> {
    Ok(WhyV1 {
        code: same(&why.code)?,
        line: why.line.clone(),
    })
}

fn edge(edge: &Edge) -> Result<EdgeV1, String> {
    Ok(EdgeV1 {
        from: edge.from.to_string(),
        to: edge.to.to_string(),
        kind: same(&edge.kind)?,
        why: why(&edge.why)?,
        doubted: edge.doubted,
    })
}

/// The planner's `value` as this version's type of the same JSON.
fn same<T: Serialize, V: for<'de> Deserialize<'de>>(value: &T) -> Result<V, String> {
    let json = serde_json::to_value(value).map_err(|e| e.to_string())?;
    serde_json::from_value(json.clone())
        .map_err(|_| format!("the plan says {json}, which plan/v1 has no word for"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::answers::{PathEntry, ResourceEntry, Row};
    use shuyi_crew_plan::{Code, Why, plan};

    fn footprint(paths: &[&str], resources: &[(&str, Kind)]) -> Footprint {
        Footprint {
            paths: paths
                .iter()
                .map(|p| PathEntry {
                    path: (*p).to_owned(),
                    planned: false,
                    reasons: vec![],
                })
                .collect(),
            resources: resources
                .iter()
                .map(|(id, kind)| ResourceEntry {
                    id: (*id).to_owned(),
                    kind: *kind,
                    reasons: vec![],
                })
                .collect(),
        }
    }

    fn row(a: &str, b: &str, together: bool, score: u16, trusted: bool) -> Row {
        Row {
            a: a.to_owned(),
            b: b.to_owned(),
            together,
            score_permille: score,
            reasons: vec!["r".to_owned()],
            trusted,
        }
    }

    #[test]
    fn paths_are_path_resources_and_each_kind_is_its_mode() {
        let items = [
            (
                "1".to_owned(),
                footprint(
                    &["a/b.rs", "docs/"],
                    &[("reg", Kind::Exclusive), ("idx", Kind::Append)],
                ),
            ),
            (
                "2".to_owned(),
                footprint(&[], &[("m", Kind::Ordinary(120))]),
            ),
        ];
        let g = graph(&items, &[]);
        let ids: Vec<&str> = g.items[0]
            .resources
            .iter()
            .map(ResourceId::as_str)
            .collect();
        assert_eq!(ids, ["path:a/b.rs", "path:docs/", "reg", "idx"]);
        let modes: Vec<(&str, Mode)> = g
            .resources
            .iter()
            .map(|r| (r.id.as_str(), r.mode))
            .collect();
        assert_eq!(
            modes,
            [
                ("idx", Mode::Append),
                ("m", Mode::Ordinary(Permille::saturating(120))),
                ("reg", Mode::Exclusive),
            ]
        );
        assert_eq!(shuyi_crew_plan::check(&g), []);
    }

    #[test]
    fn each_kind_maps_to_its_mode() {
        let p = Permille::saturating;
        assert_eq!(mode(Kind::Exclusive), Mode::Exclusive);
        assert_eq!(mode(Kind::Append), Mode::Append);
        assert_eq!(mode(Kind::Ordinary(120)), Mode::Ordinary(p(120)));
        assert_eq!(mode(Kind::Semantic(300)), Mode::Semantic(p(300)));
    }

    /// Every pair of kinds, in both orders: `Exclusive`; else `Semantic`
    /// at the higher rate when either is (an `Ordinary` rate counts,
    /// `Append` has none); else the higher `Ordinary` rate; else `Append`.
    #[test]
    fn stricter_takes_the_same_mode_of_each_pair_in_either_order() {
        let o = |n| Mode::Ordinary(Permille::saturating(n));
        let s = |n| Mode::Semantic(Permille::saturating(n));
        let (x, a) = (Mode::Exclusive, Mode::Append);
        for (one, other, want) in [
            (x, x, x),
            (x, a, x),
            (x, o(500), x),
            (x, s(800), x),
            (a, a, a),
            (a, o(10), o(10)),
            (a, s(300), s(300)),
            (o(100), o(300), o(300)),
            (o(500), s(300), s(500)),
            (o(100), s(300), s(300)),
            (s(100), s(800), s(800)),
        ] {
            assert_eq!(stricter(one, other), want, "{one:?} beside {other:?}");
            assert_eq!(stricter(other, one), want, "{other:?} beside {one:?}");
        }
    }

    #[test]
    fn two_kinds_of_one_resource_take_the_stricter() {
        let p = |n| Mode::Ordinary(Permille::saturating(n));
        assert_eq!(stricter(Mode::Append, Mode::Exclusive), Mode::Exclusive);
        assert_eq!(stricter(p(300), Mode::Exclusive), Mode::Exclusive);
        assert_eq!(stricter(p(100), p(300)), p(300));
        assert_eq!(stricter(Mode::Append, p(10)), p(10));
        assert_eq!(stricter(p(10), Mode::Append), p(10));
        assert_eq!(stricter(Mode::Append, Mode::Append), Mode::Append);
        let items = [
            ("1".to_owned(), footprint(&[], &[("r", Kind::Append)])),
            ("2".to_owned(), footprint(&[], &[("r", Kind::Ordinary(40))])),
        ];
        let live = [LiveRun {
            item: "9".to_owned(),
            branch: "t9".to_owned(),
            claims: vec![("held".to_owned(), true), ("path:x".to_owned(), true)],
            started: true,
        }];
        let g = graph(&items, &live);
        let modes: Vec<(&str, Mode)> = g
            .resources
            .iter()
            .map(|r| (r.id.as_str(), r.mode))
            .collect();
        assert_eq!(modes, [("held", Mode::Exclusive), ("r", p(40))]);
    }

    #[test]
    fn a_live_run_holds_its_claims() {
        let live = [LiveRun {
            item: "9".to_owned(),
            branch: "t9".to_owned(),
            claims: vec![("held".to_owned(), true), ("path:x".to_owned(), false)],
            started: true,
        }];
        let r = running(&live);
        assert_eq!(
            r,
            [Running::new("9").with_claimed(vec!["held".into(), "path:x".into()])]
        );
        assert_eq!(cap(4, &live, &running(&live)), 4);
        let items = [(
            "1".to_owned(),
            footprint(&[], &[("held", Kind::Ordinary(10))]),
        )];
        let p = plan(
            &graph(&items, &live),
            &r,
            &params(cap(4, &live, &running(&live)), vec![], vec![], vec![]),
        );
        assert!(p.run.is_empty(), "{p:?}");
        assert_eq!(p.held[0].why.line, "1 waits: apart from 9: both write held");
    }

    #[test]
    fn two_runs_of_one_item_keep_both_claims_and_both_slots() {
        let run = |branch: &str, claim: &str| LiveRun {
            item: "9".to_owned(),
            branch: branch.to_owned(),
            claims: vec![(claim.to_owned(), true)],
            started: true,
        };
        let live = [run("a", "ra"), run("b", "rb")];
        let r = running(&live);
        assert_eq!(
            r,
            [Running::new("9").with_claimed(vec!["ra".into(), "rb".into()])]
        );
        assert_eq!(cap(3, &live, &running(&live)), 2);
        let items = [
            ("1".to_owned(), footprint(&[], &[("rb", Kind::Append)])),
            ("2".to_owned(), footprint(&["x.rs"], &[])),
            ("3".to_owned(), footprint(&["y.rs"], &[])),
        ];
        // Three agents: the two runs take two, so one item runs.
        let p = plan(
            &graph(&items, &live),
            &r,
            &params(cap(3, &live, &running(&live)), vec![], vec![], vec![]),
        );
        assert_eq!(p.run, [ItemId::from("2")], "{p:?}");
        let whys: Vec<&str> = p.held.iter().map(|h| h.why.line.as_str()).collect();
        assert_eq!(
            whys,
            [
                "1 waits: apart from 9: both write rb",
                "3 waits: cap: 2 of 2 running"
            ]
        );
    }

    #[test]
    fn an_exclusive_path_claim_stored_by_an_older_version_stops_the_plan() {
        let run = |claims: Vec<(String, bool)>| LiveRun {
            item: "9".to_owned(),
            branch: "t9".to_owned(),
            claims,
            started: true,
        };
        let old = [run(vec![
            ("rules".to_owned(), true),
            ("path:rules.txt".to_owned(), true),
        ])];
        let e = unplannable(&old).unwrap_or_default();
        assert!(
            e.starts_with("branch `t9` holds path:rules.txt exclusively"),
            "{e}"
        );
        assert!(e.contains("shuyi-crew release --holder t9"), "{e}");
        let now = [run(vec![
            ("rules".to_owned(), true),
            ("path:rules.txt".to_owned(), false),
        ])];
        assert_eq!(unplannable(&now), None);
    }

    #[test]
    fn a_branch_holding_claims_without_a_start_holds_but_takes_no_slot() {
        // `b` holds `r` though not exclusively: an item writing it
        // exclusively would be refused its claim.
        let live = [LiveRun {
            item: "branch:b".to_owned(),
            branch: "b".to_owned(),
            claims: vec![("r".to_owned(), false)],
            started: false,
        }];
        let items = [
            ("1".to_owned(), footprint(&[], &[("r", Kind::Exclusive)])),
            ("2".to_owned(), footprint(&["x.rs"], &[])),
        ];
        assert_eq!(cap(1, &live, &running(&live)), 2);
        let p = plan(
            &graph(&items, &live),
            &running(&live),
            &params(cap(1, &live, &running(&live)), vec![], vec![], vec![]),
        );
        assert_eq!(p.run, [ItemId::from("2")], "{p:?}");
        assert_eq!(
            p.held[0].why.line,
            "1 waits: apart from branch:b: both write r"
        );
    }

    // Ticket 0195: a slot is given back only for a run the planner counts.
    // A branch with claims alone whose item also has a started run is one
    // entry with it, and one the caller leaves out is none.
    #[test]
    fn a_slot_is_given_back_only_for_a_run_the_planner_counts() {
        let run = |item: &str, branch: &str, started: bool| LiveRun {
            item: item.to_owned(),
            branch: branch.to_owned(),
            claims: vec![],
            started,
        };
        let live = [run("9", "a", true), run("9", "b", false)];
        assert_eq!(cap(2, &live, &running(&live)), 2);
        let items = ["1", "2", "3"].map(|id| (id.to_owned(), footprint(&[id], &[])));
        let started = |live: &[LiveRun], agents: u32| {
            let running = running(live);
            let params = params(cap(agents, live, &running), vec![], vec![], vec![]);
            plan(&graph(&items, live), &running, &params).run.len()
        };
        assert_eq!(started(&live, 2), 1);
        // Two that only wait, each its own item, and one at work.
        let waits = [
            run("9", "a", true),
            run("8", "b", false),
            run("7", "c", false),
        ];
        assert_eq!(started(&waits, 3), 2);
        assert!(slot_free(3, &waits, &running(&waits)));
        assert!(!slot_free(1, &waits, &running(&waits)));
        // Two branches of one waiting item are one entry.
        let twice = [run("8", "b", false), run("8", "c", false)];
        assert_eq!(cap(1, &twice, &running(&twice)), 2);
        assert_eq!(cap(1, &twice, &[]), 1);
    }

    fn refusal(item: &str, on: Option<&str>, holder: &str) -> Refused {
        Refused {
            item: item.to_owned(),
            on: on.map(str::to_owned),
            holder: holder.to_owned(),
            worker: format!("t{item}"),
            resources: vec![format!("r{}", on.unwrap_or("?"))],
        }
    }

    /// The edges of `p`, `from → to` with their code.
    fn edges_of(p: &Plan) -> Vec<String> {
        p.edges
            .iter()
            .map(|e| format!("{} → {} {:?} {:?}", e.from, e.to, e.kind, e.why.code))
            .collect()
    }

    #[test]
    fn a_refusal_is_an_edge_from_the_holders_item_to_the_refused_runs() {
        // 2 was refused on what 1's run holds; both run, neither listed.
        let live: Vec<LiveRun> = [("1", "t1"), ("2", "t2")]
            .into_iter()
            .map(|(item, branch)| LiveRun {
                item: item.to_owned(),
                branch: branch.to_owned(),
                claims: vec![],
                started: true,
            })
            .collect();
        let items = [("3".to_owned(), footprint(&["x.rs"], &[]))];
        let r = running(&live);
        let (g, by_branch) = refusals(graph(&items, &live), &[refusal("2", Some("1"), "t1")], &r);
        assert_eq!(by_branch, Vec::<(String, String)>::new());
        let p = plan(&g, &r, &params(4, vec![], vec![], by_branch));
        assert_eq!(edges_of(&p), ["1 → 2 Discovered Discovered"], "{p:?}");
        assert_eq!(p.edges[0].why.line, "2 waits: r1 held exclusively by 1");
        // The added ends run: neither is planned again.
        assert_eq!(p.run, [ItemId::from("3")], "{p:?}");

        // An idle refused run, listed again: held, the edge its why.
        let items = [
            ("2".to_owned(), footprint(&["x.rs"], &[])),
            ("3".to_owned(), footprint(&["y.rs"], &[])),
        ];
        let r = running(&live[..1]);
        let (g, by_branch) = refusals(
            graph(&items, &live[..1]),
            &[refusal("2", Some("1"), "t1")],
            &r,
        );
        let p = plan(&g, &r, &params(4, vec![], vec![], by_branch));
        assert_eq!(p.held.len(), 1, "{p:?}");
        assert_eq!(p.held[0].why.code, Code::Discovered);
        assert_eq!(p.held[0].why.line, "2 waits: r1 held exclusively by 1");

        // Two refusals by one holder, on two resources: one edge naming both.
        let mut other = refusal("2", Some("1"), "t1");
        other.resources = vec!["r0".to_owned()];
        let (g, by_branch) = refusals(
            graph(&items, &live[..1]),
            &[refusal("2", Some("1"), "t1"), other],
            &r,
        );
        let p = plan(&g, &r, &params(4, vec![], vec![], by_branch));
        assert_eq!(edges_of(&p), ["1 → 2 Discovered Discovered"]);
        assert_eq!(p.edges[0].why.line, "2 waits: r0, r1 held exclusively by 1");
        assert_eq!(p.run, [ItemId::from("3")], "{p:?}");
    }

    #[test]
    fn two_holders_are_two_edges_and_an_unknown_holder_item_is_none() {
        let live: Vec<LiveRun> = ["1", "3"]
            .into_iter()
            .map(|item| LiveRun {
                item: item.to_owned(),
                branch: format!("t{item}"),
                claims: vec![],
                started: true,
            })
            .collect();
        let items = [("2".to_owned(), footprint(&["x.rs"], &[]))];
        let r = running(&live);
        let both = [refusal("2", Some("1"), "t1"), refusal("2", Some("3"), "t3")];
        let (g, by_branch) = refusals(graph(&items, &live), &both, &r);
        let p = plan(&g, &r, &params(4, vec![], vec![], by_branch));
        assert_eq!(
            edges_of(&p),
            ["1 → 2 Discovered Discovered", "3 → 2 Discovered Discovered"]
        );
        // After 1's run lets go, its refusal is closed: only 3 → 2.
        let (g, by_branch) = refusals(graph(&items, &live), &both[1..], &r);
        let p = plan(&g, &r, &params(4, vec![], vec![], by_branch));
        assert_eq!(edges_of(&p), ["3 → 2 Discovered Discovered"]);

        // A holder whose item isn't known (another clone's older ref): no
        // edge, and 2's why names its branch.
        let (g, by_branch) = refusals(graph(&items, &[]), &[refusal("2", None, "t-a")], &[]);
        assert_eq!(by_branch, [("t-a".to_owned(), "2".to_owned())]);
        let p = plan(&g, &[], &params(4, vec![], vec![], by_branch));
        assert_eq!(edges_of(&p), Vec::<String>::new());
        assert_eq!(
            p.held[0].why.line,
            "2 waits: blocked on branch `t-a` (its item unknown here)"
        );
        // So is a holder whose item is neither listed nor running, and a
        // holder of the refused run's own item: no item is added.
        for r in [
            refusal("2", Some("8"), "t8"),
            refusal("2", Some("2"), "t2b"),
        ] {
            let (g, by_branch) = refusals(graph(&items, &[]), std::slice::from_ref(&r), &[]);
            assert_eq!(g.items.len(), 1, "{r:?}");
            assert_eq!(by_branch, [(r.holder.clone(), "2".to_owned())]);
        }
    }

    #[test]
    fn a_row_becomes_a_verdict_apart_only_when_trusted() {
        let ids: BTreeSet<&str> = ["1", "2", "3"].into();
        let c = Conflicts {
            pairs: vec![
                row("1", "2", false, 1000, true),
                row("1", "3", false, 600, false),
                row("2", "3", true, 100, false),
                row("1", "#812", false, 1000, true),
            ],
        };
        let v = verdicts(&c, &ids);
        let got: Vec<(&str, &str, bool, u16)> = v
            .iter()
            .map(|g| {
                (
                    g.a.as_str(),
                    g.b.as_str(),
                    g.verdict.together,
                    g.verdict.score_permille.get(),
                )
            })
            .collect();
        assert_eq!(
            got,
            [
                ("1", "2", false, 1000),
                ("1", "3", true, 600),
                ("2", "3", true, 100)
            ]
        );
        assert_eq!(v[0].verdict.reasons, ["r"]);
    }

    /// A pair of the ids given with no row, in either order, is named;
    /// `{"pairs": []}` misses every pair (ticket 0018).
    #[test]
    fn a_pair_with_no_row_is_named_in_a_warning() {
        let ids: Vec<String> = ["1", "2", "3"].map(String::from).into();
        let c = Conflicts {
            pairs: vec![
                row("2", "1", true, 0, true),
                row("1", "#812", true, 0, true),
            ],
        };
        let missing = missing_pairs(&c, &ids);
        let pair = |a: &str, b: &str| (a.to_owned(), b.to_owned());
        assert_eq!(missing, [pair("1", "3"), pair("2", "3")]);
        assert_eq!(
            missing_pairs_warning("`commands.conflicts` (`c`)", &ids, &missing).as_deref(),
            Some(
                "warning: `commands.conflicts` (`c`) gave no row for 2 of 3 pairs (1-3, 2-3): \
                 they are planned on their footprints alone"
            )
        );

        let two: Vec<String> = ["1", "2"].map(String::from).into();
        let empty = Conflicts { pairs: vec![] };
        let missing = missing_pairs(&empty, &two);
        assert_eq!(missing, [pair("1", "2")]);
        let w = missing_pairs_warning("c", &two, &missing).unwrap_or_default();
        assert!(w.contains("1 of 1 pairs (1-2)"), "{w}");

        let five: Vec<String> = ["1", "2", "3", "4", "5"].map(String::from).into();
        let missing = missing_pairs(&empty, &five);
        assert_eq!(missing.len(), 10);
        let w = missing_pairs_warning("c", &five, &missing).unwrap_or_default();
        assert!(w.contains("10 of 10 pairs (1-2, 1-3, 1-4, …)"), "{w}");
        assert_eq!(missing_pairs_warning("c", &two, &[]), None);
    }

    /// With every ready item running, the plan says nothing, and the text
    /// says so (ticket 0018).
    #[test]
    fn every_ready_item_running_is_nothing_to_start() {
        let run = |item: &str| LiveRun {
            item: item.to_owned(),
            branch: format!("b{item}"),
            claims: vec![],
            started: true,
        };
        let ready: Vec<String> = ["1", "2"].map(String::from).into();
        let live = [run("1"), run("2"), run("9")];
        assert_eq!(
            nothing_to_start(&Plan::new(), &ready, &live).as_deref(),
            Some("nothing to start: 2 running (1, 2)")
        );
        assert_eq!(nothing_to_start(&Plan::new(), &ready, &[]), None);
        let mut p = Plan::new();
        p.run = vec!["3".into()];
        assert_eq!(nothing_to_start(&p, &ready, &live), None);
    }

    #[test]
    fn an_unsound_item_is_left_out_with_a_warning() {
        let g = Graph::new(vec![
            Item::new("1").with_resources(vec!["nowhere".into()]),
            Item::new("2"),
        ]);
        let problems = shuyi_crew_plan::check(&g);
        let (g, warnings) = sound(g, &problems);
        let ids: Vec<&str> = g.items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["2"]);
        assert_eq!(
            warnings,
            [
                "warning: 1 writes nowhere, which is no resource (dangling-resource): left out of the plan"
            ]
        );
    }

    #[test]
    fn the_text_lists_run_then_speculative_then_held() {
        let mut p = Plan::new();
        p.run = vec!["1".into()];
        p.speculative = vec!["2".into()];
        p.held = vec![shuyi_crew_plan::Held::new(
            "3",
            Why::new(Code::Cap, "3 waits: cap: 2 of 2 running"),
        )];
        p.edges = vec![Edge::new(
            "1",
            "2",
            EdgeKind::Soft,
            Why::new(Code::Score, "2 lands after 1: 350‰"),
        )];
        assert_eq!(
            text(&p),
            "run          1\nspeculative  2  (lands after 1)\nheld         3 waits: cap: 2 of 2 running\n"
        );
        let v1 = PlanV1::new(&p).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(v1.held[0].why.code, CodeV1::Cap);
        assert_eq!(v1.edges[0].kind, EdgeKindV1::Soft);
        let json = serde_json::to_value(&v1).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(json["schema"], "shuyi-crew/plan/v1");
    }

    /// Every code and edge kind the planner has is one plan/v1 has: its
    /// JSON reads back as the same JSON.
    #[test]
    fn every_code_and_edge_kind_has_its_word() {
        for code in [
            Code::Blocked,
            Code::Exclusive,
            Code::Lift,
            Code::Score,
            Code::Cap,
            Code::Question,
            Code::Discovered,
            Code::Cycle,
            Code::Problem,
            Code::NoFootprint,
            Code::Human,
            Code::HandsOff,
            Code::Parked,
            Code::Failed,
            Code::OffCourse,
            Code::FollowUpDepth,
        ] {
            let v: CodeV1 = same(&code).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(
                serde_json::to_value(v).ok(),
                serde_json::to_value(code).ok()
            );
        }
        for kind in [
            EdgeKind::Hard,
            EdgeKind::InferredExclusive,
            EdgeKind::Soft,
            EdgeKind::Discovered,
        ] {
            let v: EdgeKindV1 = same(&kind).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(
                serde_json::to_value(v).ok(),
                serde_json::to_value(kind).ok()
            );
        }
    }
}
