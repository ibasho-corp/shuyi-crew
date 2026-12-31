//! The planner's properties, over every small graph and over random ones.
//!
//! - **Exhaustive** (Shuyi Engine's research 2925, §5): every labelled graph
//!   of up to four items (every set of hard edges between them, cycles
//!   included), each item with at most one exclusive and one ordinary
//!   resource, every valid running set (within the cap, no two running
//!   items on one exclusive resource), caps 1 to 3. No item runs with an
//!   unmet hard edge; never more than the cap; never two running items on
//!   one exclusive resource; every open item appears once across run,
//!   speculative and held, each held item with one why; `check` reports
//!   every cycle.
//! - **Random**: the same inputs in a shuffled order give the same plan,
//!   byte for byte, given verdicts included.

use std::collections::BTreeSet;
use std::thread;

use shuyi_crew_plan::{
    Course, Given, Graph, Item, ItemId, Mode, Params, Permille, Place, Plan, Priority, Problem,
    Resource, ResourceId, Running, Verdict, WHY_BYTES, Word, check, plan,
};

const EXCLUSIVE: &str = "registry:x";
const ORDINARY: &str = "area:o";

fn resources() -> Vec<Resource> {
    vec![
        Resource::new(EXCLUSIVE, Mode::Exclusive),
        // Two items on it score 400: speculative, under the hold of 500.
        Resource::new(ORDINARY, Mode::Ordinary(Permille::saturating(400))),
    ]
}

fn id(i: usize) -> ItemId {
    ItemId::new((i + 1).to_string())
}

/// The ordered pairs `(from, to)` of distinct items among `n`.
fn pairs(n: usize) -> Vec<(usize, usize)> {
    (0..n)
        .flat_map(|a| (0..n).filter(move |&b| b != a).map(move |b| (a, b)))
        .collect()
}

/// The graph of `n` items whose hard edges are the bits of `edges` over
/// [`pairs`] (bit k: `to` blocked by `from`) and whose resources are two
/// bits each of `kinds` (exclusive, ordinary).
fn graph(n: usize, edges: u32, kinds: u32) -> Graph {
    let pairs = pairs(n);
    let items = (0..n)
        .map(|i| {
            let blocked_by = pairs
                .iter()
                .enumerate()
                .filter(|(k, (_, to))| edges >> k & 1 == 1 && *to == i)
                .map(|(_, (from, _))| id(*from))
                .collect();
            let mut held = Vec::new();
            if kinds >> (2 * i) & 1 == 1 {
                held.push(ResourceId::new(EXCLUSIVE));
            }
            if kinds >> (2 * i + 1) & 1 == 1 {
                held.push(ResourceId::new(ORDINARY));
            }
            Item::new(id(i))
                .with_blocked_by(blocked_by)
                .with_resources(held)
        })
        .collect();
    Graph::new(items).with_resources(resources())
}

fn exclusive(item: &Item) -> bool {
    item.resources.iter().any(|r| r.as_str() == EXCLUSIVE)
}

/// Whether item `i` reaches itself through hard edges.
fn on_cycle(graph: &Graph, i: usize) -> bool {
    let start = &graph.items[i].id;
    let mut seen = BTreeSet::new();
    let mut stack: Vec<&ItemId> = graph.items[i].blocked_by.iter().collect();
    while let Some(at) = stack.pop() {
        if at == start {
            return true;
        }
        if seen.insert(at) {
            let item = graph.items.iter().find(|x| &x.id == at);
            stack.extend(item.into_iter().flat_map(|x| &x.blocked_by));
        }
    }
    false
}

/// Every invariant of `got`, planned from `graph`, `running` and `cap`.
fn assert_holds(graph: &Graph, running: &[usize], cap: u32, got: &Plan) {
    let context = || format!("{graph:?}\nrunning {running:?}, cap {cap}\n{got:?}");
    let items = &graph.items;
    let find = |item: &ItemId| {
        items
            .iter()
            .find(|x| &x.id == item)
            .unwrap_or_else(|| panic!("{item} is no item\n{}", context()))
    };
    let started: Vec<&Item> = got.run.iter().chain(&got.speculative).map(find).collect();
    // No item runs with an unmet hard edge (nothing is done here).
    for item in &started {
        assert!(
            item.blocked_by.is_empty(),
            "{} runs blocked\n{}",
            item.id,
            context()
        );
    }
    // Never more than the cap.
    let total = running.len() + started.len();
    assert!(total <= cap as usize, "{total} over {cap}\n{}", context());
    // Never two running items on one exclusive resource.
    let on_x = running.iter().filter(|&&i| exclusive(&items[i])).count()
        + started.iter().filter(|i| exclusive(i)).count();
    assert!(on_x <= 1, "{on_x} on {EXCLUSIVE}\n{}", context());
    // Every open item once, each held item with one why.
    let mut seen: Vec<&ItemId> = got
        .run
        .iter()
        .chain(&got.speculative)
        .chain(got.held.iter().map(|h| &h.item))
        .collect();
    seen.sort();
    let open: Vec<&ItemId> = items
        .iter()
        .enumerate()
        .filter(|(i, _)| !running.contains(i))
        .map(|(_, x)| &x.id)
        .collect();
    assert_eq!(seen, open, "{}", context());
    for held in &got.held {
        let line = &held.why.line;
        assert!(
            line.starts_with(&format!("{} waits: ", held.item)) && line.len() <= WHY_BYTES,
            "{line}\n{}",
            context()
        );
    }
}

/// `check` reports a cycle holding each item on one, and no other.
fn assert_cycles(graph: &Graph) {
    let problems = check(graph);
    let reported: BTreeSet<ItemId> = problems
        .iter()
        .filter_map(|p| match p {
            Problem::Cycle { items } => Some(items.clone()),
            _ => None,
        })
        .flatten()
        .collect();
    let cyclic: BTreeSet<ItemId> = (0..graph.items.len())
        .filter(|&i| on_cycle(graph, i))
        .map(id)
        .collect();
    assert_eq!(reported, cyclic, "{graph:?}\n{problems:?}");
}

/// Each valid running set of `graph` within `cap`: no two on the
/// exclusive resource.
fn running_sets(graph: &Graph, cap: u32) -> Vec<Vec<usize>> {
    let n = graph.items.len();
    (0..1_u32 << n)
        .map(|bits| (0..n).filter(|i| bits >> i & 1 == 1).collect::<Vec<_>>())
        .filter(|set| set.len() <= cap as usize)
        .filter(|set| set.iter().filter(|&&i| exclusive(&graph.items[i])).count() <= 1)
        .collect()
}

/// Every graph of `n` items whose edge bits are `edges`.
fn exhaust(n: usize, edges: u32) -> usize {
    let mut planned = 0;
    for kinds in 0..1_u32 << (2 * n) {
        let graph = graph(n, edges, kinds);
        if kinds == 0 {
            assert_cycles(&graph);
        }
        for cap in 1..=3 {
            let params = Params::new(cap);
            for set in running_sets(&graph, cap) {
                let running: Vec<Running> = set.iter().map(|&i| Running::new(id(i))).collect();
                let got = plan(&graph, &running, &params);
                assert_holds(&graph, &set, cap, &got);
                planned += 1;
            }
        }
    }
    planned
}

/// Every graph of `n` items, spread over the machine's threads: the
/// number of plans made.
fn exhaust_all(n: usize) -> usize {
    let edge_sets = 1_u32 << pairs(n).len();
    let workers = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(16);
    let workers = u32::try_from(workers).unwrap_or(1);
    thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|w| {
                scope.spawn(move || {
                    (0..edge_sets)
                        .filter(|e| e % workers == w)
                        .map(|edges| exhaust(n, edges))
                        .sum::<usize>()
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().unwrap_or_else(|_| panic!("a worker failed")))
            .sum()
    })
}

#[test]
fn every_graph_of_up_to_three_items_plans_within_the_rules() {
    let planned: usize = (1..=3).map(exhaust_all).sum();
    assert_eq!(planned, 70_328);
}

/// About 27 million plans: a minute or more unoptimized, so `cargo test`
/// leaves it out and CI's `exhaustive` job runs it, in release, on every
/// pull request.
#[test]
#[ignore = "about 27 million plans: CI's exhaustive job runs it in release"]
fn every_graph_of_four_items_plans_within_the_rules() {
    let planned = exhaust_all(4);
    assert_eq!(planned, 27_262_976);
}

/// A small, fixed random source: the same numbers on every run.
struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        // xorshift64*
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }

    fn below(&mut self, n: usize) -> usize {
        usize::try_from(self.next() % (n as u64)).unwrap_or(0)
    }

    fn chance(&mut self, in_ten: usize) -> bool {
        self.below(10) < in_ten
    }

    fn shuffle<T>(&mut self, xs: &mut [T]) {
        for i in (1..xs.len()).rev() {
            xs.swap(i, self.below(i + 1));
        }
    }
}

const POOL: [&str; 8] = [
    "registry:x",
    "registry:y",
    "area:o",
    "index:i",
    "path:src/a.rs",
    "path:src/b.rs",
    "path:docs/",
    "path:src/*.rs",
];

fn random_case(rng: &mut Rng) -> (Graph, Vec<Running>, Params) {
    let n = 1 + rng.below(8);
    let words = ["sprite", "schema", "book"];
    let items: Vec<Item> = (0..n)
        .map(|i| {
            let blocked_by = (0..n + 2)
                .filter(|&j| j != i && rng.chance(2))
                .map(id)
                .collect();
            let held = POOL
                .iter()
                .filter(|_| rng.chance(3))
                .map(|r| ResourceId::new(*r))
                .collect();
            let said = words
                .iter()
                .filter(|_| rng.chance(2))
                .map(|w| Word::new(*w))
                .collect();
            let doubted = if rng.chance(3) { vec![id(0)] } else { vec![] };
            Item::new(id(i))
                .with_blocked_by(blocked_by)
                .with_resources(held)
                .with_words(said)
                .with_rank(u16::try_from(rng.below(3)).unwrap_or(0))
                .with_doubted(doubted)
                .with_agents(1 + u32::try_from(rng.below(2)).unwrap_or(0))
        })
        .collect();
    let done = (n..n + 2).filter(|_| rng.chance(5)).map(id).collect();
    let graph = Graph::new(items)
        .with_resources(vec![
            Resource::new("registry:x", Mode::Exclusive),
            Resource::new("registry:y", Mode::Exclusive),
            Resource::new("area:o", Mode::Ordinary(Permille::saturating(400))),
            Resource::new("index:i", Mode::Append).with_globs(vec!["src/a.rs".to_string()]),
        ])
        .with_done(done);
    let mut running = Vec::new();
    for i in 0..n {
        if rng.chance(2) {
            let claimed = if rng.chance(3) {
                vec![ResourceId::new("registry:y")]
            } else {
                vec![]
            };
            running.push(Running::new(id(i)).with_claimed(claimed));
        }
    }
    let verdicts = (0..rng.below(4))
        .map(|_| {
            let together = rng.chance(5);
            let score = Permille::saturating(u16::try_from(rng.below(1001)).unwrap_or(0));
            Given::new(
                id(rng.below(n)),
                id(rng.below(n)),
                Verdict::new(together, score),
            )
        })
        .collect();
    let questions = (0..rng.below(3))
        .map(|q| {
            (
                shuyi_crew_plan::QuestionId::new(format!("Q-{q}")),
                id(rng.below(n)),
            )
        })
        .collect();
    let params = Params::new(1 + u32::try_from(rng.below(4)).unwrap_or(0))
        .with_verdicts(verdicts)
        .with_open_blocking(questions);
    (graph, running, params)
}

/// `case` with every list in a new order.
fn shuffled(rng: &mut Rng, case: &(Graph, Vec<Running>, Params)) -> (Graph, Vec<Running>, Params) {
    let (mut graph, mut running, mut params) = case.clone();
    for item in &mut graph.items {
        rng.shuffle(&mut item.blocked_by);
        rng.shuffle(&mut item.resources);
        rng.shuffle(&mut item.words);
    }
    rng.shuffle(&mut graph.items);
    rng.shuffle(&mut graph.resources);
    rng.shuffle(&mut graph.done);
    rng.shuffle(&mut running);
    rng.shuffle(&mut params.verdicts);
    for given in &mut params.verdicts {
        if rng.chance(5) {
            std::mem::swap(&mut given.a, &mut given.b);
        }
    }
    rng.shuffle(&mut params.open_blocking);
    (graph, running, params)
}

#[test]
fn the_same_inputs_in_any_order_give_the_same_plan() {
    let mut rng = Rng(0x3701_3701_3701_3701);
    for _ in 0..3000 {
        let case = random_case(&mut rng);
        let (graph, running, params) = &case;
        let first = plan(graph, running, params);
        let bytes = serde_json::to_string(&first).unwrap_or_else(|e| panic!("{e}"));
        for _ in 0..3 {
            let (g, r, p) = shuffled(&mut rng, &case);
            let again = serde_json::to_string(&plan(&g, &r, &p)).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(bytes, again, "{case:?}");
        }
        assert_eq!(check(graph), check(&shuffled(&mut rng, &case).0));
    }
}

#[test]
fn random_graphs_never_break_the_cap_or_an_exclusive_resource() {
    let mut rng = Rng(0x0187_0002_0187_0002);
    for _ in 0..3000 {
        let (graph, running, params) = random_case(&mut rng);
        let got = plan(&graph, &running, &params);
        let agents = |item: &ItemId| {
            graph
                .items
                .iter()
                .find(|x| &x.id == item)
                .map_or(1, |x| x.agents.max(1))
        };
        let mut ids: Vec<&ItemId> = running.iter().map(|r| &r.item).collect();
        ids.sort();
        ids.dedup();
        let total: u32 = ids.iter().map(|i| agents(i)).sum::<u32>()
            + got
                .run
                .iter()
                .chain(&got.speculative)
                .map(agents)
                .sum::<u32>();
        let started = got.run.len() + got.speculative.len();
        if started > 0 {
            assert!(total <= params.cap, "{total} > {}\n{got:?}", params.cap);
        }
        for x in ["registry:x", "registry:y"] {
            let on = |item: &ItemId| {
                graph
                    .items
                    .iter()
                    .any(|i| &i.id == item && i.resources.iter().any(|r| r.as_str() == x))
            };
            let new = got
                .run
                .iter()
                .chain(&got.speculative)
                .filter(|i| on(i))
                .count();
            let claimed = running
                .iter()
                .any(|r| on(&r.item) || r.claimed.iter().any(|c| c.as_str() == x));
            assert!(new <= usize::from(!claimed), "{x}: {new} new\n{got:?}");
        }
    }
}

/// [`random_case`] on a course with an order of priority: marks, groups, and
/// items in none or off it.
fn ordered_case(rng: &mut Rng) -> (Graph, Vec<Running>, Params) {
    let (graph, running, params) = random_case(rng);
    let ids: Vec<ItemId> = graph.items.iter().map(|i| i.id.clone()).collect();
    let mut order: Vec<Place> = ids
        .iter()
        .filter(|_| rng.chance(2))
        .map(|i| Place::new(Priority::NextItem(i.clone()), vec![i.clone()]))
        .collect();
    rng.shuffle(&mut order);
    let mut groups: Vec<Vec<ItemId>> = vec![Vec::new(); 3];
    for i in &ids {
        if let Some(group) = groups.get_mut(rng.below(4)) {
            group.push(i.clone());
        }
    }
    for (n, items) in groups.into_iter().enumerate() {
        let name = format!("group {n}");
        let by = if rng.chance(2) {
            Priority::NextGroup(name)
        } else {
            Priority::Group(name)
        };
        order.push(Place::new(by, items));
    }
    let on = ids.into_iter().filter(|_| rng.chance(9)).collect();
    let course = Course::new(on).with_fill(rng.chance(5)).with_order(order);
    (graph, running, params.with_course(Some(course)))
}

/// Ticket 0281: whatever the order, no slot stays empty while an item can
/// start, no running item is touched, and what starts is never ahead of a
/// place it doesn't say it passed over.
#[test]
fn an_order_leaves_no_slot_empty_and_touches_nothing_that_runs() {
    let mut rng = Rng(0x0281_0281_0281_0281);
    let mut passed = 0;
    for _ in 0..3000 {
        let case = ordered_case(&mut rng);
        let (graph, running, params) = &case;
        let got = plan(graph, running, params);
        let started: Vec<&ItemId> = got.run.iter().chain(&got.speculative).collect();
        for run in running {
            let named = started.contains(&&run.item) || got.held.iter().any(|h| h.item == run.item);
            assert!(!named, "{} runs already\n{got:?}", run.item);
        }
        let mut then = running.clone();
        then.extend(started.iter().map(|i| Running::new((*i).clone())));
        let more = plan(graph, &then, params);
        assert!(
            more.run.is_empty() && more.speculative.is_empty(),
            "{more:?} could start beside\n{got:?}\n{case:?}"
        );
        for item in started {
            let ahead = &got.places[..got.turn(item) - 1];
            let waiting = ahead.iter().filter(|p| {
                let held = |i: &ItemId| got.held.iter().any(|h| h.item == *i);
                p.by.is_some() && p.items.iter().any(held)
            });
            let said = got.passed_over.iter().find(|p| p.item == *item);
            let said = said.map_or(0, |p| p.over.len());
            assert_eq!(said, waiting.count(), "{item}\n{got:?}");
            passed += said;
        }
        let bytes = serde_json::to_string(&got).unwrap_or_else(|e| panic!("{e}"));
        let (g, r, mut p) = shuffled(&mut rng, &case);
        if let Some(course) = &mut p.course {
            rng.shuffle(&mut course.items);
            for place in &mut course.order {
                rng.shuffle(&mut place.items);
            }
        }
        let again = serde_json::to_string(&plan(&g, &r, &p)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(bytes, again, "{case:?}");
    }
    assert!(passed > 100, "{passed}");
}

#[test]
fn a_given_verdict_decides_the_pair_whatever_pair_scores() {
    // Three shared `.rs` files: `pair` scores 726, apart. And no file at
    // all: `pair` scores 0, together. The given verdict wins either way.
    let files: Vec<ResourceId> = ["path:a.rs", "path:b.rs", "path:c.rs"]
        .into_iter()
        .map(ResourceId::new)
        .collect();
    for shared in [files, Vec::new()] {
        let graph = Graph::new(vec![
            Item::new("1").with_resources(shared.clone()),
            Item::new("2").with_resources(shared.clone()),
        ]);
        for together in [true, false] {
            for score in [0, 299, 300, 499, 500, 1000] {
                let verdict = Verdict::new(together, Permille::saturating(score));
                let params = Params::new(3).with_verdicts(vec![Given::new("2", "1", verdict)]);
                let got = plan(&graph, &[], &params);
                let two = ItemId::new("2");
                let context = format!("{together} {score} {shared:?}: {got:?}");
                if !together {
                    assert_eq!(got.run, [ItemId::new("1")], "{context}");
                    assert_eq!(got.held.len(), 1, "{context}");
                    assert_eq!(got.held[0].item, two, "{context}");
                } else if score >= 300 {
                    assert_eq!(got.speculative, [two], "{context}");
                } else {
                    assert_eq!(got.run, [ItemId::new("1"), two], "{context}");
                }
            }
        }
    }
}
