//! [`plan`]: the next wave, with a why for each item held.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;
use core::cmp::Reverse;

use crate::check::{cycle_through, cyclic_components, waits_for};
use crate::model::{
    Attention, Code, Discovered, Edge, EdgeKind, Graph, Held, Human, Item, ItemId, Mode, Params,
    Plan, Running, Why,
};
use crate::order::{Place, Priority, tiers};
use crate::score::{Hold, Verdict, holds_of, pair};

/// The most bytes of a why's line (ADR-0187 §2).
pub const WHY_BYTES: usize = 160;

/// One reason an item waits: its code and its text.
type Reason = (Code, String);

/// What runs now: running items, then the items this plan starts.
struct Occupant {
    item: Item,
}

/// What [`plan`] found of an item against what runs.
#[derive(Default)]
struct Look {
    /// Why it is held, when it is.
    reasons: Vec<Reason>,
    /// The `InferredExclusive` edges of those reasons.
    inferred: Vec<Edge>,
    /// Its worst score with an occupant it may run beside.
    worst: u16,
    /// The occupants it scored in `[speculate_from, hold_at)` with.
    soft: Vec<Edge>,
}

/// The next wave of `graph`, with `running` in flight.
///
/// An open item (in [`Graph::items`], not done, not running) is ready when
/// each hard edge and each discovered edge is met (its blocker is in
/// [`Graph::done`]), no cycle holds it and no open blocking question holds
/// it, and nothing holds it for the user (ticket 3732): it isn't parked,
/// past its retry bound, a decision or a setup the user hasn't answered,
/// or a sign-off item worked and not signed off; and, on a course that
/// doesn't fill, it is on the course, and as no follow-up past the
/// generations the course takes (ticket 0055). Ready items are taken place by
/// place of the course's order of priority, when it has one (ticket 0281,
/// [`Course::order`](crate::Course)), course first (ticket 3732), then by (rank, critical-path length descending, id)
/// while a slot is left ([`Params::cap`] agents, [`Params::sessions`]
/// sessions), no `Exclusive` resource is shared with a running or taken
/// item, and the pair's verdict ([`Params::verdicts`]' when given, else
/// [`pair`]'s) lets them run together. An item whose worst score is in
/// `[speculate_from, hold_at)` runs as speculative, after the clean items
/// of its place had their slots, scored against those items (a `Soft` edge each). It
/// lands when it passes, before or after them: a `Soft` edge orders
/// nothing at landing (ticket 0125). Every other open item is held, with
/// one why.
///
/// The plan is the same, byte for byte, whatever the order of the inputs.
pub fn plan(graph: &Graph, running: &[Running], params: &Params) -> Plan {
    let graph = graph.normalized();
    let mut running: Vec<Running> = running.to_vec();
    for run in &mut running {
        run.claimed.sort();
        run.claimed.dedup();
    }
    running.sort();
    running.dedup_by(|later, first| later.item == first.item);
    let live = Live::new(&graph, &running);

    let mut open: Vec<usize> = (0..live.items.len())
        .filter(|&i| !live.running.contains(&live.items[i].id))
        .collect();
    let course: Option<BTreeSet<&ItemId>> =
        params.course.as_ref().map(|c| c.items.iter().collect());
    let off_course = |id: &ItemId| course.as_ref().is_some_and(|c| !c.contains(id));
    open.sort_by_key(|&i| {
        let item = live.items[i];
        (
            off_course(&item.id),
            item.rank,
            Reverse(live.critical[i]),
            &item.id,
        )
    });
    let order = params.course.as_ref().map_or(&[][..], |c| &c.order);
    let tiers = if order.is_empty() {
        alloc::vec![(None, open.clone())]
    } else {
        tiers(order, &open, &live.ids, &live.waits, off_course)
    };
    if !order.is_empty() {
        open = tiers.iter().flat_map(|(_, t)| t.iter().copied()).collect();
    }

    let planner = Planner {
        graph: &graph,
        params,
        given: given(params),
    };
    let mut wave = Wave::new(&live, &running);
    wave.edges = hard_edges(&graph, &live);

    // Not ready: a follow-up too deep, a cycle, a blocker, a discovered
    // blocker, a question, the user, off the course.
    let fill = params.course.as_ref().is_some_and(|c| c.fill);
    for &i in &open {
        let mut reasons = too_deep(live.items[i], params);
        reasons.extend(live.not_ready(i, params));
        if off_course(&live.items[i].id) && !fill {
            reasons.push((
                Code::OffCourse,
                String::from("off the course (`--fill` lets an idle slot take it)"),
            ));
        }
        if !reasons.is_empty() {
            let why = why(&live.items[i].id, &reasons);
            wave.outcome.insert(i, Outcome::Held(why));
        }
    }
    // Place by place, first the items that are clean, then the speculative
    // ones.
    for (_, tier) in &tiers {
        let mut deferred = Vec::new();
        for &i in tier {
            if !wave.outcome.contains_key(&i) && !wave.consider(i, live.items[i], &planner, false) {
                deferred.push(i);
            }
        }
        for i in deferred {
            wave.consider(i, live.items[i], &planner, true);
        }
    }
    let mut plan = wave.into_plan(&live, &open);
    if !order.is_empty() {
        plan.places = placed(order, tiers, &live, off_course);
        plan.say_passed_over();
    }
    plan
}

/// The places of `tiers`, made of `order`: each with its open items, then
/// those of the course it names that the graph doesn't hold.
fn placed(
    order: &[Place],
    tiers: Vec<(Option<Priority>, Vec<usize>)>,
    live: &Live<'_>,
    off_course: impl Fn(&ItemId) -> bool,
) -> Vec<Place> {
    let mut seen: BTreeSet<&ItemId> = BTreeSet::new();
    let mut places = Vec::new();
    for (at, (by, tier)) in tiers.into_iter().enumerate() {
        let mut items: Vec<ItemId> = tier.into_iter().map(|i| live.ids[i].clone()).collect();
        let mut unlisted: Vec<&ItemId> = order.get(at).map_or_else(Vec::new, |place| {
            let ids = place.items.iter();
            ids.filter(|id| live.state(id) == "unknown" && !off_course(id))
                .collect()
        });
        unlisted.sort();
        unlisted.retain(|id| seen.insert(id));
        items.extend(unlisted.into_iter().cloned());
        if by.is_some() || !items.is_empty() {
            places.push(Place { by, items });
        }
    }
    places
}

/// The items not done, their waits, their cycles and critical paths.
struct Live<'x> {
    items: Vec<&'x Item>,
    ids: Vec<&'x ItemId>,
    done: BTreeSet<&'x ItemId>,
    running: BTreeSet<&'x ItemId>,
    /// The discovered edges not met.
    discovered: Vec<&'x Discovered>,
    waits: Vec<Vec<usize>>,
    components: Vec<Vec<usize>>,
    cycle_of: Vec<Option<usize>>,
    critical: Vec<u32>,
}

impl<'x> Live<'x> {
    fn new(graph: &'x Graph, running: &'x [Running]) -> Self {
        let done: BTreeSet<&ItemId> = graph.done.iter().collect();
        let items: Vec<&Item> = graph
            .items
            .iter()
            .filter(|i| !done.contains(&i.id))
            .collect();
        let ids: Vec<&ItemId> = items.iter().map(|i| &i.id).collect();
        let discovered: Vec<&Discovered> = graph
            .discovered
            .iter()
            .filter(|d| !done.contains(&d.on))
            .collect();
        let waits = waits_for(items.iter().copied(), discovered.iter().copied(), &ids);
        let components = cyclic_components(&waits);
        let mut cycle_of = alloc::vec![None; items.len()];
        for (c, component) in components.iter().enumerate() {
            for &member in component {
                cycle_of[member] = Some(c);
            }
        }
        let critical = critical_paths(&waits, &cycle_of);
        Self {
            items,
            ids,
            done,
            running: running.iter().map(|r| &r.item).collect(),
            discovered,
            waits,
            components,
            cycle_of,
            critical,
        }
    }

    /// Why item `i` is not ready: a cycle, a blocker, a discovered blocker,
    /// an open blocking question.
    fn not_ready(&self, i: usize, params: &Params) -> Vec<Reason> {
        let item = self.items[i];
        let mut reasons: Vec<Reason> = Vec::new();
        if let Some(c) = self.cycle_of[i] {
            let path = cycle_through(&self.waits, &self.components[c], i);
            let names: Vec<&str> = path.iter().map(|&n| self.ids[n].as_str()).collect();
            reasons.push((Code::Cycle, format!("in a cycle: {}", names.join(" → "))));
        }
        if item.parked {
            reasons.push((
                Code::Parked,
                String::from("parked: starting it is the user's call"),
            ));
        }
        for blocker in item.blocked_by.iter().filter(|b| !self.done.contains(b)) {
            let doubt = if item.doubted.contains(blocker) {
                ", doubted"
            } else {
                ""
            };
            let state = self.state(blocker);
            reasons.push((
                Code::Blocked,
                format!("blocked by {blocker} ({state}{doubt})"),
            ));
        }
        for found in self.discovered.iter().filter(|d| d.item == item.id) {
            reasons.push((Code::Discovered, found.reason()));
        }
        let mut said: Vec<&String> = params
            .not_ready
            .iter()
            .filter(|(held, _)| *held == item.id)
            .map(|(_, why)| why)
            .collect();
        said.sort();
        said.dedup();
        for why in said {
            reasons.push((Code::Blocked, why.clone()));
        }
        let mut branches: Vec<&String> = params
            .blocked_on_branch
            .iter()
            .filter(|(_, held)| *held == item.id)
            .map(|(branch, _)| branch)
            .collect();
        branches.sort();
        branches.dedup();
        for branch in branches {
            reasons.push((
                Code::Discovered,
                format!("blocked on branch `{branch}` (its item unknown here)"),
            ));
        }
        let mut questions: Vec<_> = params
            .open_blocking
            .iter()
            .filter(|(_, held)| *held == item.id)
            .map(|(q, _)| q)
            .collect();
        questions.sort();
        questions.dedup();
        for q in questions {
            reasons.push((Code::Question, format!("waits for {q} (blocking question)")));
        }
        let mut problems: Vec<_> = params
            .open_problems
            .iter()
            .filter(|(_, held)| *held == item.id)
            .map(|(p, _)| p)
            .collect();
        problems.sort();
        problems.dedup();
        for p in problems {
            reasons.push((
                Code::Problem,
                format!("held by problem {p} (blocking; `shuyi-crew problem --resolve {p}`)"),
            ));
        }
        reasons.extend(for_the_user(item, params));
        reasons
    }

    /// The state of blocker `id`, for a why.
    fn state(&self, id: &ItemId) -> &'static str {
        if self.done.contains(id) {
            "done"
        } else if self.running.contains(id) {
            "running"
        } else if self.ids.binary_search(&id).is_ok() {
            "open"
        } else {
            "unknown"
        }
    }
}

/// The hold of a follow-up past the generations its course takes (ticket
/// 0055). It is said first: naming the item is what the user does about it,
/// whatever else it waits for.
fn too_deep(item: &Item, params: &Params) -> Vec<Reason> {
    let course = params.course.as_ref();
    let deep = course.and_then(|c| Some((c.too_deep(&item.id)?, c.follow_up_generations)));
    deep.map(|(n, last)| {
        (
            Code::FollowUpDepth,
            format!(
                "a follow-up of generation {n}, past {last}: `course --add {}` lets it run",
                item.id
            ),
        )
    })
    .into_iter()
    .collect()
}

/// What holds `item` for the user (ticket 3732): past its retry bound, and,
/// hands-off, a decision or a setup not answered or a sign-off item worked
/// and not signed off, held with [`Code::HandsOff`] (nothing is asked).
/// Attended, such an item is offered to run as any other (ticket 0089):
/// its worker asks the user in its own session, which the map opens, so
/// nothing holds it here.
fn for_the_user(item: &Item, params: &Params) -> Vec<Reason> {
    let mut reasons = Vec::new();
    if let Some(failed) = params.failed.iter().filter(|f| f.item == item.id).min() {
        reasons.push((
            Code::Failed,
            format!(
                "failed {} attempts, past the retry bound; last failure {}: fix its cause, \
                 then `shuyi-crew clear-failed {}`",
                failed.attempts, failed.last, item.id
            ),
        ));
    }
    let need = match item.human {
        Some(Human::Decision) => Some("needs a decision only the user makes, before it starts"),
        Some(Human::Setup) => Some("needs a setup step only the user takes, before it starts"),
        Some(Human::SignOff)
            if params.worked.contains(&item.id) && !params.signed_off.contains(&item.id) =>
        {
            Some("worked; needs the user's sign-off on its result before it lands")
        }
        _ => None,
    };
    if let Some(need) = need
        && params.attention == Attention::HandsOff
    {
        reasons.push((
            Code::HandsOff,
            format!("{need}; hands-off, so it is held, not asked"),
        ));
    }
    reasons
}

/// The verdicts given, each pair once (the least, of duplicates), keyed in
/// id order.
fn given(params: &Params) -> BTreeMap<(&ItemId, &ItemId), &Verdict> {
    let mut verdicts: Vec<((&ItemId, &ItemId), &Verdict)> = params
        .verdicts
        .iter()
        .map(|g| {
            let key = if g.a <= g.b {
                (&g.a, &g.b)
            } else {
                (&g.b, &g.a)
            };
            (key, &g.verdict)
        })
        .collect();
    verdicts.sort();
    let mut map = BTreeMap::new();
    for (key, verdict) in verdicts {
        map.entry(key).or_insert(verdict);
    }
    map
}

/// The wave being planned: what runs, the slots in use, what became of
/// each open item, and the edges.
struct Wave {
    /// The running items, then what this plan takes.
    occupants: Vec<Occupant>,
    slots: Slots,
    outcome: BTreeMap<usize, Outcome>,
    edges: Vec<Edge>,
}

impl Wave {
    fn new(live: &Live<'_>, running: &[Running]) -> Self {
        let occupants: Vec<Occupant> = running
            .iter()
            .map(|r| {
                let mut item = live
                    .items
                    .iter()
                    .find(|i| i.id == r.item)
                    .map_or_else(|| Item::new(r.item.clone()), |i| (*i).clone());
                item.resources.extend(r.claimed.iter().cloned());
                item.resources.sort();
                item.resources.dedup();
                Occupant { item }
            })
            .collect();
        let slots = Slots {
            agents: occupants
                .iter()
                .map(|o| o.item.agents.max(1))
                .fold(0, u32::saturating_add),
            sessions: u32::try_from(occupants.len()).unwrap_or(u32::MAX),
        };
        Self {
            occupants,
            slots,
            outcome: BTreeMap::new(),
            edges: Vec::new(),
        }
    }

    /// Decide ready item `i`: held, run, or (in the second pass) run as
    /// speculative. In the first pass, false when it is left for the
    /// second.
    fn consider(&mut self, i: usize, item: &Item, planner: &Planner<'_>, second: bool) -> bool {
        let params = planner.params;
        if let Some(reason) = self.slots.full(item, params) {
            let why = why(&item.id, &[(Code::Cap, reason)]);
            self.outcome.insert(i, Outcome::Held(why));
            return true;
        }
        let look = planner.look(item, &self.occupants);
        if !look.reasons.is_empty() {
            self.outcome
                .insert(i, Outcome::Held(why(&item.id, &look.reasons)));
            self.edges.extend(look.inferred);
            return true;
        }
        let speculative = look.worst >= params.speculate_from.get();
        if speculative && !second {
            return false;
        }
        if speculative {
            self.outcome.insert(i, Outcome::Speculative);
            self.edges.extend(look.soft);
        } else {
            self.outcome.insert(i, Outcome::Run);
        }
        self.slots.take(item);
        self.occupants.push(Occupant { item: item.clone() });
        true
    }

    /// The plan: `open`'s held items in order, the others in the order
    /// taken.
    fn into_plan(mut self, live: &Live<'_>, open: &[usize]) -> Plan {
        let mut plan = Plan::new();
        let mut picked: Vec<(usize, bool)> = Vec::new();
        for &i in open {
            match self.outcome.remove(&i) {
                Some(Outcome::Held(why)) => {
                    plan.held.push(Held::new(live.items[i].id.clone(), why));
                }
                Some(Outcome::Run) => picked.push((i, false)),
                Some(Outcome::Speculative) => picked.push((i, true)),
                None => {}
            }
        }
        let order: Vec<&ItemId> = self.occupants.iter().map(|o| &o.item.id).collect();
        picked.sort_by_key(|(i, _)| order.iter().position(|id| **id == live.items[*i].id));
        for (i, speculative) in picked {
            let id = live.items[i].id.clone();
            if speculative {
                plan.speculative.push(id);
            } else {
                plan.run.push(id);
            }
        }
        self.edges.sort();
        self.edges.dedup();
        plan.edges = self.edges;
        plan
    }
}

/// What became of an open item.
enum Outcome {
    Run,
    Speculative,
    Held(Why),
}

/// The slots in use.
struct Slots {
    agents: u32,
    sessions: u32,
}

impl Slots {
    /// Why `item` can't take a slot, if it can't.
    fn full(&self, item: &Item, params: &Params) -> Option<String> {
        let needs = item.agents.max(1);
        if self.sessions >= params.sessions {
            return Some(format!(
                "cap: {} of {} sessions running",
                self.sessions, params.sessions
            ));
        }
        if self.agents.saturating_add(needs) > params.cap {
            let more = if needs > 1 {
                format!(", it needs {needs}")
            } else {
                String::new()
            };
            return Some(format!(
                "cap: {} of {} running{more}",
                self.agents, params.cap
            ));
        }
        None
    }

    fn take(&mut self, item: &Item) {
        self.agents = self.agents.saturating_add(item.agents.max(1));
        self.sessions = self.sessions.saturating_add(1);
    }
}

/// The graph and params a plan reads.
struct Planner<'x> {
    graph: &'x Graph,
    params: &'x Params,
    given: BTreeMap<(&'x ItemId, &'x ItemId), &'x Verdict>,
}

impl Planner<'_> {
    /// The verdict on `x` and `y`: the given one, else [`pair`]'s, taken
    /// in id order.
    fn verdict(&self, x: &Item, y: &Item) -> Verdict {
        let (lo, hi) = if x.id <= y.id { (x, y) } else { (y, x) };
        match self.given.get(&(&lo.id, &hi.id)) {
            Some(v) => (*v).clone(),
            None => pair(lo, hi, self.graph, self.params),
        }
    }

    /// `item` against each occupant.
    fn look(&self, item: &Item, occupants: &[Occupant]) -> Look {
        let mut look = Look::default();
        for occupant in occupants {
            let other = &occupant.item;
            let mut reasons: Vec<Reason> = Vec::new();
            let direct: Vec<&str> = item
                .listed()
                .into_iter()
                .filter(|r| other.listed().contains(r))
                .filter(|r| {
                    self.graph
                        .resource(r)
                        .is_some_and(|res| res.mode == Mode::Exclusive)
                })
                .collect();
            for resource in &direct {
                reasons.push((
                    Code::Exclusive,
                    format!("apart from {}: both write {resource}", other.id),
                ));
            }
            let verdict = self.verdict(item, other);
            if !verdict.together {
                for hold in holds_of(&verdict) {
                    match hold {
                        Hold::Exclusive(resource) => {
                            if !direct.contains(&resource.as_str()) {
                                reasons.push((
                                    Code::Exclusive,
                                    format!("apart from {}: both write {resource}", other.id),
                                ));
                            }
                        }
                        Hold::Word(word) => {
                            let times = lift_of(&verdict, &word)
                                .map_or_else(String::new, |t| format!(" ({t}×)"));
                            reasons.push((
                                Code::Lift,
                                format!("apart from {}: both say \"{word}\"{times}", other.id),
                            ));
                        }
                        Hold::Score => {
                            let line = scored(&verdict);
                            reasons.push((Code::Score, format!("apart from {}: {line}", other.id)));
                        }
                    }
                }
            } else if direct.is_empty() {
                let score = verdict.score_permille.get();
                look.worst = look.worst.max(score);
                if score >= self.params.speculate_from.get() {
                    let line = format!(
                        "{} scored against {}: {}",
                        item.id,
                        other.id,
                        scored(&verdict)
                    );
                    look.soft.push(Edge::new(
                        other.id.clone(),
                        item.id.clone(),
                        EdgeKind::Soft,
                        Why::new(Code::Score, fit(line)),
                    ));
                }
            }
            for (code, reason) in &reasons {
                if matches!(code, Code::Exclusive | Code::Lift) {
                    let line = format!("{} waits: {reason}", item.id);
                    look.inferred.push(Edge::new(
                        other.id.clone(),
                        item.id.clone(),
                        EdgeKind::InferredExclusive,
                        Why::new(*code, fit(line)),
                    ));
                }
            }
            look.reasons.extend(reasons);
        }
        look
    }
}

/// `<score>‰ (<top reasons>)`: the reasons by their `p`, largest first.
fn scored(verdict: &Verdict) -> String {
    let mut reasons: Vec<&String> = verdict.reasons.iter().collect();
    reasons.sort_by_key(|r| (Reverse(p_of(r)), *r));
    let score = verdict.score_permille;
    if reasons.is_empty() {
        format!("{score}‰")
    } else {
        let top: Vec<&str> = reasons.iter().map(|r| r.as_str()).collect();
        format!("{score}‰ ({})", top.join(", "))
    }
}

/// A score reason's `p`, as [`pair`] writes it: `(350)`, `(120, learned
/// …)`, `(append, 0)`, `(lift 2.8, P 220)`.
fn p_of(reason: &str) -> u16 {
    let Some((_, tail)) = reason.rsplit_once('(') else {
        return 0;
    };
    let number = tail
        .rsplit_once("P ")
        .map_or(tail, |(_, p)| p)
        .trim_start_matches("append, ");
    let digits: String = number.chars().take_while(char::is_ascii_digit).collect();
    digits.parse().unwrap_or(0)
}

/// The lift of `word` as [`pair`] wrote it in `verdict` (`4.8`), if it did.
fn lift_of(verdict: &Verdict, word: &str) -> Option<String> {
    let head = format!("both say \"{word}\" (lift ");
    verdict.reasons.iter().find_map(|r| {
        let rest = r.strip_prefix(head.as_str())?;
        Some(String::from(rest.split([')', ',']).next()?))
    })
}

/// The why of `item` held for `reasons` (at least one).
fn why(item: &ItemId, reasons: &[Reason]) -> Why {
    let texts: Vec<&str> = reasons.iter().map(|(_, r)| r.as_str()).collect();
    let code = reasons.first().map_or(Code::Blocked, |(c, _)| *c);
    Why::new(code, fit(format!("{item} waits: {}", texts.join("; "))))
}

/// `item` held because its footprint can't be read, `error` saying why
/// (the command and its error): what it writes is unknown, so it is
/// never started, and the other items are planned without it (ticket
/// 0018).
pub fn no_footprint(item: impl Into<ItemId>, error: &str) -> Held {
    let item = item.into();
    let line = fit(format!("{item} waits: no footprint: {error}"));
    Held::new(item, Why::new(Code::NoFootprint, line))
}

/// `line`, cut to [`WHY_BYTES`] bytes with a `…` when it is longer.
pub(crate) fn fit(mut line: String) -> String {
    if line.len() <= WHY_BYTES {
        return line;
    }
    let mut end = WHY_BYTES - '…'.len_utf8();
    while !line.is_char_boundary(end) {
        end -= 1;
    }
    line.truncate(end);
    line.push('…');
    line
}

/// Every hard and discovered edge of the live items, met or not.
fn hard_edges(graph: &Graph, live: &Live<'_>) -> Vec<Edge> {
    let mut edges = Vec::new();
    for item in &live.items {
        for blocker in &item.blocked_by {
            let state = live.state(blocker);
            let doubted = item.doubted.contains(blocker);
            let doubt = if doubted { ", doubted" } else { "" };
            let text = format!("{} waits: blocked by {blocker} ({state}{doubt})", item.id);
            edges.push(
                Edge::new(
                    blocker.clone(),
                    item.id.clone(),
                    EdgeKind::Hard,
                    Why::new(Code::Blocked, fit(text)),
                )
                .with_doubted(doubted),
            );
        }
    }
    for found in &graph.discovered {
        if live.ids.binary_search(&&found.item).is_err() {
            continue;
        }
        let text = format!("{} waits: {}", found.item, found.reason());
        edges.push(Edge::new(
            found.on.clone(),
            found.item.clone(),
            EdgeKind::Discovered,
            Why::new(Code::Discovered, fit(text)),
        ));
    }
    edges
}

/// Each live item's critical path: the most items on a chain of items that
/// wait for it, itself included (0 for an item on a cycle).
fn critical_paths(waits: &[Vec<usize>], cycle_of: &[Option<usize>]) -> Vec<u32> {
    let n = waits.len();
    let on_cycle = |i: usize| cycle_of[i].is_some();
    // The items each item waits for, off the cycles: a DAG.
    let mut blockers_left = alloc::vec![0_usize; n];
    let mut dependents: Vec<Vec<usize>> = alloc::vec![Vec::new(); n];
    for (item, blockers) in waits.iter().enumerate() {
        if on_cycle(item) {
            continue;
        }
        for &blocker in blockers.iter().filter(|&&b| !on_cycle(b)) {
            dependents[blocker].push(item);
            blockers_left[item] += 1;
        }
    }
    // Blockers before what waits for them (Kahn's order).
    let mut order: Vec<usize> = (0..n)
        .filter(|&i| !on_cycle(i) && blockers_left[i] == 0)
        .collect();
    let mut at = 0;
    while at < order.len() {
        let item = order[at];
        at += 1;
        for &dependent in &dependents[item] {
            blockers_left[dependent] -= 1;
            if blockers_left[dependent] == 0 {
                order.push(dependent);
            }
        }
    }
    let mut length = alloc::vec![0_u32; n];
    for &item in order.iter().rev() {
        let longest = dependents[item]
            .iter()
            .map(|&d| length[d])
            .max()
            .unwrap_or(0);
        length[item] = longest.saturating_add(1);
    }
    length
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_line_is_cut_to_the_limit_on_a_char_boundary() {
        let line = "é".repeat(100);
        let cut = fit(line);
        assert!(cut.len() <= WHY_BYTES, "{}", cut.len());
        assert!(cut.ends_with('…'));
        assert_eq!(fit(String::from("short")), "short");
    }

    #[test]
    fn an_item_with_no_footprint_is_held_with_its_code_and_the_error() {
        let held = no_footprint("0002", "`commands.footprint` (`fp 0002`) exited with 1");
        assert_eq!(held.item, ItemId::new("0002"));
        assert_eq!(held.why.code, Code::NoFootprint);
        assert_eq!(
            held.why.line,
            "0002 waits: no footprint: `commands.footprint` (`fp 0002`) exited with 1"
        );
        assert_eq!(
            serde_json::to_value(held.why.code).ok(),
            Some(serde_json::json!("no-footprint"))
        );
        assert_eq!(crate::code_word(Code::NoFootprint), "no-footprint");
        let long = no_footprint("0002", &"x".repeat(400));
        assert!(long.why.line.len() <= WHY_BYTES, "{}", long.why.line);
    }

    #[test]
    fn a_reasons_p_is_read_from_each_form() {
        assert_eq!(p_of("both write a.rs (350)"), 350);
        assert_eq!(p_of("both write a.rs (120, learned over 9 pairs)"), 120);
        assert_eq!(p_of("both write index:adr (append, 0)"), 0);
        assert_eq!(p_of("both say \"schema\" (lift 2.8, P 220)"), 220);
        assert_eq!(p_of("both write under crates/x/ (50)"), 50);
        assert_eq!(p_of("already open as #5"), 0);
    }

    #[test]
    fn the_critical_path_counts_the_longest_chain_waiting() {
        // 2 waits for 1, 3 waits for 2, 4 waits for 1.
        let waits = alloc::vec![
            alloc::vec![],
            alloc::vec![0],
            alloc::vec![1],
            alloc::vec![0]
        ];
        assert_eq!(critical_paths(&waits, &[None; 4]), [3, 2, 1, 1]);
    }
}
