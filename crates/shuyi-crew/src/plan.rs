//! `shuyi-crew plan`: what can run now. It runs the project's `items`,
//! then `footprint` for each item, then `conflicts` once for all of them
//! (with a course in force and no `--fill`, only for the course's items
//! and those a live run works, ticket 0192); reads the live runs from the
//! store, under its lock; and hands the planner the graph, the runs and
//! the cap.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use shuyi_crew::answers::{self, Conflicts, Footprint, GraphV1};
use shuyi_crew::cap::{
    Bound, Cap, Held, Resource, SessionNeed, building_sessions_beside, run_cap, with_usage,
};
use shuyi_crew::machine::{Machine, Measures, ThisMachine};
use shuyi_crew::need::Need;
use shuyi_crew::process::key;
use shuyi_crew::wave::{self, LiveRun, PlanV1, Refused};
use shuyi_crew_plan::{LastPlan, code_word};

use serde::{Deserialize, Serialize};

use crate::claim;
use crate::config::Config;
use crate::course::{self, Planning};
use crate::kept::Sizes;
use crate::land::Look;
use crate::need_cmd;
use crate::problem;
use crate::run::ProjectCommand;
use crate::store::{
    Event, Kind, Outcome, RefAt, ScoredAgainst, Store, idle, keeps_slot, open_item, open_refusals,
    open_starts, start_item,
};
use crate::usage_cmd;
use crate::waiting::{self, Turn, Waiting};
use crate::{git, refs};

/// `plan`'s arguments.
pub struct Args {
    /// The user's agent count.
    pub agents: Option<u32>,
    /// Print the plan as JSON.
    pub json: bool,
    /// A usage reading's file, read instead of the one kept.
    pub usage: Option<PathBuf>,
}

/// `words`, after `plan`, as its arguments.
pub fn parse(mut words: &[&str]) -> Result<Args, String> {
    let mut args = Args {
        agents: None,
        json: false,
        usage: None,
    };
    loop {
        words = match words {
            [] => return Ok(args),
            ["--json", rest @ ..] => {
                args.json = true;
                rest
            }
            ["--agents", n, rest @ ..] => {
                args.agents =
                    Some(n.parse().ok().filter(|&n| n > 0).ok_or_else(|| {
                        format!("`--agents` takes a whole number from 1, not `{n}`")
                    })?);
                rest
            }
            ["--usage", f, rest @ ..] => {
                args.usage = Some(PathBuf::from(f));
                rest
            }
            [other, ..] => return Err(format!("`plan` doesn't take `{other}`")),
        };
    }
}

/// What can run now, and the cap it was planned under.
pub struct Planned {
    /// The plan; empty when no item is ready.
    pub plan: shuyi_crew_plan::Plan,
    /// The run's cap; `None` when no item is ready, so nothing was
    /// measured.
    pub cap: Option<Cap>,
    /// The runs in flight the plan saw, and the journal they were read
    /// from: one snapshot of the store, so `status` shows the running
    /// items the plan left out, never others.
    pub live: Vec<LiveRun>,
    /// The journal, as read with `live`.
    pub events: Vec<Event>,
    /// The ready items `items` listed, in its order.
    pub ready: Vec<String>,
    /// Each item's title, as the project's `graph` gives it, else the rest
    /// of its `items` line (ticket 0045).
    pub titles: BTreeMap<String, String>,
    /// What each speculative item was scored against, and on which
    /// resources (ticket 0125): `step` journals it on the item's start.
    pub scored: BTreeMap<String, Vec<ScoredAgainst>>,
    /// The runs that only wait (ticket 0195), less the one offered: in
    /// `live` with no slot.
    pub waiting: Vec<Waiting>,
    /// The runs that take a slot, with the disk each holds (ticket 0188).
    pub at_work: AtWork,
    /// The items waiting for the user's sign-off, their slot freed.
    pub awaiting: Vec<String>,
    /// The runs whose turn to land it is, first in the plan's `run`: the
    /// one whose turn at the land lock it is, or, where items land side by
    /// side (ticket 0211), each with its `land` left to run. `step` resumes
    /// this start, whatever others its item has.
    pub turns: Vec<Turn>,
    /// What the look at the land lock had to say.
    pub notes: Vec<String>,
    /// What is marked next, each with its open blockers (ticket 0281).
    pub marks: Vec<shuyi_crew_plan::NextLine>,
}

impl Planned {
    /// Says the notes on stderr: for a command whose answer has none.
    pub fn say(&self) {
        for note in &self.notes {
            eprintln!("shuyi-crew: {note}");
        }
    }
}

/// Runs `plan` in the project's root `root`.
pub fn run(root: &Path, config: &Config, args: &Args) -> Result<ExitCode, String> {
    // A run whose pull request merged takes no slot (ticket 0183).
    let over = crate::merged::say(root, config);
    // A preview whose turn is over, or a crash left (ticket 0166).
    for note in crate::preview::settle(root, config, &Store::open(root)?) {
        eprintln!("shuyi-crew: {note}");
    }
    let planned = wave(
        root,
        config,
        args.agents,
        args.usage.as_deref(),
        Some(&over),
    )?;
    planned.say();
    write_pane(root, &planned);
    if planned.cap.is_none() {
        if args.json {
            print_json(&planned.plan)?;
        } else {
            println!("nothing is ready");
            print!("{}", waiting_lines(&planned.waiting));
        }
        return Ok(ExitCode::SUCCESS);
    }
    if args.json {
        print_json(&planned.plan)?;
    } else {
        let waits = |r: &LiveRun| planned.waiting.iter().any(|w| w.branch == r.branch);
        let working: Vec<LiveRun> = planned.live.iter().filter(|r| !waits(r)).cloned().collect();
        match wave::nothing_to_start(&planned.plan, &planned.ready, &working) {
            Some(line) => println!("{line}"),
            None => print!("{}", wave::text(&planned.plan)),
        }
        print!("{}", waiting_lines(&planned.waiting));
    }
    Ok(ExitCode::SUCCESS)
}

/// A line for each run that only waits.
fn waiting_lines(waiting: &[Waiting]) -> String {
    let mut out = String::new();
    for w in waiting {
        let _ = writeln!(out, "waiting      {} for {}", w.item, w.text());
    }
    out
}

/// Plans what can run now in the project's root `root`, under the cap of
/// `agents` (else the limit the course keeps, [`course::limit`]), the machine and the usage window (`usage`'s file, or the one
/// kept): the project's `items`, each one's `footprint`, `conflicts` once
/// for all, and the live runs from the store, under its lock.
///
/// With a course in force and no `--fill`, only the footprints of the
/// course's items and of those a live run works are read, and `conflicts`
/// is given those alone ([`to_read`]): the planner holds any other item
/// `off-course` before it looks at either (ticket 0192).
///
/// An item whose footprint can't be read is held (`no-footprint`) and the
/// others planned; when none can be, it is an error. A pair `conflicts`
/// gives no row, and a run whose branch or worktree is gone, are said on
/// stderr (ticket 0018).
///
/// An item the journal says landed ([`landed_items`]) is dropped, whatever
/// `items` and `graph` still list, and said on stderr: they read the
/// checkout, which can be behind the main it landed on (ticket 0182).
///
/// A run that only waits ([`crate::waiting`], ticket 0195) takes no slot
/// and isn't offered, its claims held. `over` is what
/// [`crate::merged::close`] read: the starts whose wait for a merge ended
/// unmerged, offered as any idle run. Given it, the land lock is looked at
/// too when a run waits for it, and the run whose turn it is takes a free
/// slot before any item. `None` looks at neither: every such run waits, and
/// the disk the runs hold is the last plan's, not walked again.
///
/// Where items land side by side (`land.host_checks`, ticket 0211), no run
/// waits for the lock and none is looked at: each run that says it does is
/// offered, as many as there are free slots, before any item. One past them
/// is planned as any item of an idle run.
pub fn wave(
    root: &Path,
    config: &Config,
    agents: Option<u32>,
    usage: Option<&Path>,
    over: Option<&BTreeSet<String>>,
) -> Result<Planned, String> {
    wave_again(root, config, agents, usage, over, &BTreeMap::new())
}

/// [`wave`], offering the runs whose start is in `again` too, each with why, where items
/// land side by side: their pull request needs the base taken in (ticket
/// 0212). Each is in `over` as well, since it waits no longer.
pub fn wave_again(
    root: &Path,
    config: &Config,
    agents: Option<u32>,
    usage: Option<&Path>,
    over: Option<&BTreeSet<String>>,
    again: &BTreeMap<String, String>,
) -> Result<Planned, String> {
    let none_over = BTreeSet::new();
    let ended = over.unwrap_or(&none_over);
    let commands = &config.commands;
    let listing_of = ProjectCommand::new("commands.items", &commands.items, &[]);
    let none = commands.items_none.as_deref();
    let (mut ids, mut titles) = ready(root, &listing_of, none)?;
    // The course, the user and the retries (ticket 3732): a course's items
    // that aren't ready are planned too, held with why.
    let (mut listing, elsewhere) = course::listing_elsewhere(root, config)?;
    ready_elsewhere(&listing_of, none, &elsewhere, &mut ids);
    titles.extend(titles_of(listing.as_ref()));
    let mut seen = live_runs(root, config, ended)?;
    // The follow-ups of what landed join the course (ticket 0055).
    if crate::grown::grow(root, config, listing.as_ref(), &seen.1) {
        seen = live_runs(root, config, ended)?;
    }
    let (live, events, refused) = seen;
    drop_landed(&events, &mut ids, &mut listing);
    let on_course = course::now(&events).is_some_and(|c| !c.items.is_empty())
        || !course::worked(&events).is_empty();
    if ids.is_empty() && (listing.is_none() || !on_course) {
        return nothing_ready(root, config, (live, events), ids, titles, over);
    }

    let Answered {
        items,
        no_footprint,
        conflicts,
        seen: (mut live, events, refused),
    } = answered(
        root,
        config,
        &elsewhere,
        (live, events, refused),
        ended,
        &mut ids,
        &mut listing,
    )?;
    let planning = Planning::read(root, config, listing, &events);
    for note in gone_runs(root)? {
        eprintln!("shuyi-crew: {note}");
    }
    if let Some(why) = wave::unplannable(&live) {
        return Err(why);
    }
    let need = need_cmd::here(root, Some(config));
    let at_work = at_work(root, need, &events, &planning.awaiting, over.is_some())?;
    let cap = cap_of(root, need, course::limit(&events, agents), usage, &at_work)?;

    let (mut waiting, look, notes) = looked(root, config, &events, over);
    let sources = Sources {
        ids: &ids,
        items: &items,
        no_footprint: &no_footprint,
        conflicts: &conflicts,
        events: &events,
        refused: &refused,
        planning: &planning,
        cap: cap.cap,
    };
    let held = sources.held();
    let (turns, beside) = if config.land.side_by_side() {
        let queue = waiting::left_to_land(&events, &held, again);
        let mut runs = live.clone();
        runs.extend(left_runs(root, &queue)?);
        let (turns, mut runs) = sources.turns(queue.clone(), runs, usize::MAX);
        // One not offered is no run in flight, as any idle run.
        runs.retain(|r| r.started || !queue.iter().any(|t| t.branch == r.branch));
        (turns, runs)
    } else {
        let queue = look.map_or_else(Vec::new, |look| {
            waiting::turns(&events, &waiting, &held, &look)
        });
        sources.turns(queue, live.clone(), 1)
    };
    let made = sources.plan(&beside)?;
    let say = |warning| eprintln!("shuyi-crew: {warning}");
    made.warnings.iter().for_each(say);
    let mut plan = made.plan;
    for turn in turns.iter().rev() {
        plan.run
            .insert(0, shuyi_crew_plan::ItemId::new(turn.item.as_str()));
        // Offered, it is no run in flight, as any idle run.
        waiting.retain(|w| w.start != turn.start);
        live.retain(|r| r.started || r.branch != turn.branch);
    }
    // An item a run works is never held: the planner leaves it out too.
    plan.hold(
        no_footprint
            .iter()
            .filter(|(id, _)| !live.iter().any(|r| r.item == *id))
            .map(|(id, e)| shuyi_crew_plan::no_footprint(id.as_str(), e)),
    );
    Ok(Planned {
        marks: course::order::marks(&events, planning.listing.as_ref()),
        scored: scored(&plan, &made.graph, &made.running),
        plan,
        cap: Some(cap),
        live,
        events,
        ready: ids,
        titles,
        waiting,
        at_work,
        awaiting: planning.awaiting,
        turns,
        notes,
    })
}

/// The title of each item of `listing` that has one.
fn titles_of(listing: Option<&GraphV1>) -> impl Iterator<Item = (String, String)> {
    let items = listing.into_iter().flat_map(|l| &l.items);
    items.filter_map(|item| {
        let title = item.title.as_ref().filter(|t| !t.trim().is_empty())?;
        Some((item.id.clone(), title.clone()))
    })
}

/// What [`wave`] planned with nothing ready to plan: no cap, but the pane
/// shows one, so what the runs hold of the disk is read all the same.
fn nothing_ready(
    root: &Path,
    config: &Config,
    (live, events): (Vec<LiveRun>, Vec<Event>),
    ready: Vec<String>,
    titles: BTreeMap<String, String>,
    over: Option<&BTreeSet<String>>,
) -> Result<Planned, String> {
    let (waiting, _, notes) = looked(root, config, &events, over);
    let awaiting = kept_awaiting(&Store::open(root)?, &events);
    let need = need_cmd::here(root, Some(config));
    let at_work = at_work(root, need, &events, &awaiting, over.is_some())?;
    Ok(Planned {
        plan: shuyi_crew_plan::Plan::new(),
        cap: None,
        live,
        events,
        ready,
        titles,
        scored: BTreeMap::new(),
        waiting,
        at_work,
        awaiting,
        turns: Vec::new(),
        notes,
        marks: Vec::new(),
    })
}

/// The runs of `events` that only wait, with the look at the land lock and
/// its notes; no look without `over` ([`wave`]).
fn looked(
    root: &Path,
    config: &Config,
    events: &[Event],
    over: Option<&BTreeSet<String>>,
) -> (Vec<Waiting>, Option<Look>, Vec<String>) {
    let side_by_side = config.land.side_by_side();
    let Some(over) = over else {
        let waiting = waiting::of(events, &BTreeSet::new(), side_by_side);
        return (waiting, None, Vec::new());
    };
    let mut waiting = waiting::of(events, over, side_by_side);
    let (look, notes) = waiting::look(root, config, &mut waiting);
    (waiting, look, notes)
}

/// The runs of `queue`, not at work, each with what its branch claims.
fn left_runs(root: &Path, queue: &[Turn]) -> Result<Vec<LiveRun>, String> {
    if queue.is_empty() {
        return Ok(Vec::new());
    }
    let claims = Store::open(root)?.lock()?.claims()?.claims;
    Ok(queue
        .iter()
        .map(|turn| LiveRun {
            item: turn.item.clone(),
            branch: turn.branch.clone(),
            claims: claims
                .iter()
                .filter(|c| c.branch == turn.branch)
                .map(|c| (c.resource.clone(), c.exclusive))
                .collect(),
            started: false,
        })
        .collect())
}

/// `live` with the run `turn` at work, as it is once offered (one that
/// isn't among them, its pull request closed, joins them); or, not
/// `at_work`, without any run of its item that waits, so the item is
/// planned as any other.
fn with_turn(live: &[LiveRun], turn: &Turn, at_work: bool) -> Vec<LiveRun> {
    let own = |r: &LiveRun| r.branch == turn.branch;
    let mut runs: Vec<LiveRun> = live
        .iter()
        .filter(|r| at_work || r.started || r.item != turn.item)
        .cloned()
        .map(|mut r| {
            r.started |= own(&r);
            r
        })
        .collect();
    if at_work && !runs.iter().any(own) {
        runs.push(LiveRun {
            item: turn.item.clone(),
            branch: turn.branch.clone(),
            claims: Vec::new(),
            started: true,
        });
    }
    runs
}

/// All a plan is made from but the live runs.
struct Sources<'a> {
    ids: &'a [String],
    items: &'a [(String, Footprint)],
    no_footprint: &'a [(String, String)],
    conflicts: &'a Conflicts,
    events: &'a [Event],
    refused: &'a [Refused],
    planning: &'a Planning,
    /// The run's cap.
    cap: u32,
}

/// A plan as the planner made it, and what it was given.
struct Made {
    plan: shuyi_crew_plan::Plan,
    graph: shuyi_crew_plan::Graph,
    running: Vec<shuyi_crew_plan::Running>,
    /// What was left out of the graph, and why.
    warnings: Vec<String>,
}

impl Sources<'_> {
    /// The planner's running items of `live`: a sign-off item worked and
    /// waiting for the user frees its slot.
    fn running(&self, live: &[LiveRun]) -> Vec<shuyi_crew_plan::Running> {
        wave::running(live)
            .into_iter()
            .filter(|r| !self.planning.awaiting.contains(&r.item.0))
            .collect()
    }

    /// The plan beside the `live` runs.
    fn plan(&self, live: &[LiveRun]) -> Result<Made, String> {
        let running = self.running(live);
        let graph = graph_of(self.ids, self.items, self.no_footprint, live);
        let (mut graph, by_branch) = wave::refusals(graph, self.refused, &running);
        let (planned_items, not_ready) = self.planning.items(std::mem::take(&mut graph.items));
        graph.items = planned_items;
        let problems = shuyi_crew_plan::check(&graph);
        let had = graph.items.len();
        let (graph, warnings) = wave::sound(graph, &problems);
        if had > 0 && graph.items.is_empty() {
            for warning in &warnings {
                eprintln!("shuyi-crew: {warning}");
            }
            return Err("no ready item is sound: nothing to plan".to_owned());
        }
        let planned: BTreeSet<&str> = graph.items.iter().map(|i| i.id.as_str()).collect();
        let params = self.planning.params(
            wave::params(
                wave::cap(self.cap, live, &running),
                wave::verdicts(self.conflicts, &planned),
                problem::holds(self.events),
                by_branch,
            ),
            not_ready,
        );
        Ok(Made {
            plan: shuyi_crew_plan::plan(&graph, &running, &params),
            graph,
            running,
            warnings,
        })
    }

    /// The items whose run is never offered now: a blocking problem's, a
    /// refused claim's.
    fn held(&self) -> BTreeSet<String> {
        problem::holds(self.events)
            .into_iter()
            .map(|(_, item)| item)
            .chain(self.refused.iter().map(|r| r.item.clone()))
            .collect()
    }

    /// The runs of `queue` offered now, `most` at most, and `live` with
    /// them at work: in its order those that nothing holds, while a slot is
    /// free (tickets 0195 and 0211).
    /// Its work is done, so another item's files or the pair's score never
    /// hold it (two runs of one queue would wait on each other for good);
    /// what the planner holds an item for on its own does (off the course,
    /// past its retry bound, the user), and it is passed over.
    fn turns(
        &self,
        queue: Vec<Turn>,
        mut live: Vec<LiveRun>,
        most: usize,
    ) -> (Vec<Turn>, Vec<LiveRun>) {
        let mut offered = Vec::new();
        for turn in queue {
            if offered.len() == most || !wave::slot_free(self.cap, &live, &self.running(&live)) {
                break;
            }
            let id = shuyi_crew_plan::ItemId::new(turn.item.as_str());
            let goes = self
                .plan(&with_turn(&live, &turn, false))
                .is_ok_and(|made| {
                    let plan = made.plan;
                    plan.run.contains(&id)
                        || plan.speculative.contains(&id)
                        || plan
                            .held
                            .iter()
                            .any(|h| h.item == id && beside_others(h.why.code))
                });
            if goes {
                live = with_turn(&live, &turn, true);
                offered.push(turn);
            }
        }
        (offered, live)
    }
}

/// Whether an item is held only for what runs beside it.
const fn beside_others(code: shuyi_crew_plan::Code) -> bool {
    use shuyi_crew_plan::Code;
    matches!(code, Code::Cap | Code::Exclusive | Code::Lift | Code::Score)
}

/// What the project's commands answered for the items a plan reads
/// ([`to_read`]), and the store as read after them.
struct Answered {
    /// The items with their footprints.
    items: Vec<(String, Footprint)>,
    /// Those whose footprint can't be read, each with why.
    no_footprint: Vec<(String, String)>,
    /// `conflicts`' answer for the items.
    conflicts: Conflicts,
    /// The live runs, the journal and the open refused claims.
    seen: Seen,
}

/// Runs the project's `footprint` for each of `ids` the plan reads, then
/// `conflicts` once for all of them, `seen` the store as read before. An
/// item that lands meanwhile is dropped from `ids` and `listing`.
fn answered(
    root: &Path,
    config: &Config,
    elsewhere: &BTreeMap<String, PathBuf>,
    seen: Seen,
    over: &BTreeSet<String>,
    ids: &mut Vec<String>,
    listing: &mut Option<GraphV1>,
) -> Result<Answered, String> {
    let commands = &config.commands;
    let (mut live, mut events, mut refused) = seen;
    let (mut items, mut no_footprint): Footprints = (Vec::new(), Vec::new());
    let mut conflicts = Conflicts { pairs: Vec::new() };
    // The store is read again after the project's commands: a run that
    // started, or a course that changed, meanwhile has its footprints read
    // in one more turn. Each turn reads an item not read yet, so it ends.
    let wanted = loop {
        let wanted = to_read(ids, &events, &live);
        let new: Vec<String> = wanted
            .iter()
            .filter(|id| !items.iter().any(|(i, _)| i == *id))
            .filter(|id| !no_footprint.iter().any(|(i, _)| i == *id))
            .cloned()
            .collect();
        if new.is_empty() {
            break wanted;
        }
        let (more, unreadable) = footprints(root, &commands.footprint, &new, elsewhere);
        items.extend(more);
        no_footprint.extend(unreadable);
        if let Some((_, first)) = no_footprint.first()
            && no_footprint.len() == ids.len()
        {
            return Err(format!(
                "no ready item has a footprint, so nothing can be planned: {first}"
            ));
        }
        // The checkout's `conflicts` doesn't know an item only its branch
        // carries: its pairs are left to the footprints.
        let given: Vec<String> = items
            .iter()
            .map(|(id, _)| id.clone())
            .filter(|id| !elsewhere.contains_key(id))
            .collect();
        conflicts = conflicts_of(root, &commands.conflicts, &given)?;

        (live, events, refused) = live_runs(root, config, over)?;
        // One that landed while the project's commands ran is no longer
        // live: the journal the plan is made from drops it too.
        let landed = drop_landed(&events, ids, listing);
        items.retain(|(id, _)| !landed.contains_key(id));
        no_footprint.retain(|(id, _)| !landed.contains_key(id));
    };
    no_footprint.retain(|(id, _)| wanted.contains(id));
    Ok(Answered {
        items,
        no_footprint,
        conflicts,
        seen: (live, events, refused),
    })
}

/// The items of `ids`, in their order, whose footprints a plan needs: with
/// a course in force and no `--fill`, those on it and those a `live` run
/// works; else every one (ticket 0192).
fn to_read(ids: &[String], events: &[Event], live: &[LiveRun]) -> Vec<String> {
    let only = course::now(events).filter(|c| !c.fill).map(|c| c.items);
    ids.iter()
        .filter(|id| {
            only.as_ref()
                .is_none_or(|only| only.contains(id) || live.iter().any(|r| r.item == **id))
        })
        .cloned()
        .collect()
}

/// The graph of `items`, each with its footprint, beside the `live` runs,
/// and of the others of `ids`, the ready ones, whose footprints weren't
/// read: with none, for the planner to hold them `off-course`. Those of
/// `no_footprint` are left out ([`shuyi_crew_plan::no_footprint`]).
fn graph_of(
    ids: &[String],
    items: &[(String, Footprint)],
    no_footprint: &[(String, String)],
    live: &[LiveRun],
) -> shuyi_crew_plan::Graph {
    let mut graph = wave::graph(items, live);
    graph.items.extend(
        ids.iter()
            .filter(|id| !items.iter().any(|(i, _)| i == *id))
            .filter(|id| !no_footprint.iter().any(|(i, _)| i == *id))
            .map(|id| shuyi_crew_plan::Item::new(id.as_str())),
    );
    graph
}

/// The items whose work is in, each with its landing's event: a `finish
/// landed` with no `start` of the item after it (a deliberate re-run opens
/// it again). Another run's later end (a stale duplicate given up) doesn't
/// undo a landing (ticket 0182).
pub fn landed_items(events: &[Event]) -> BTreeMap<String, String> {
    let mut landed = BTreeMap::new();
    for e in events {
        match &e.kind {
            Kind::Start { item, .. } => {
                landed.remove(item);
            }
            Kind::Finish { item, outcome, .. } if Outcome::read(outcome) == Outcome::Landed => {
                landed.insert(item.clone(), e.id.clone());
            }
            _ => {}
        }
    }
    landed
}

/// Drops the items `events` say landed from `ids`, the ready ones, each
/// said on stderr, and from `listing`; returns [`landed_items`].
fn drop_landed(
    events: &[Event],
    ids: &mut Vec<String>,
    listing: &mut Option<GraphV1>,
) -> BTreeMap<String, String> {
    let landed = landed_items(events);
    ids.retain(|id| {
        let at = landed.get(id);
        if let Some(at) = at {
            eprintln!(
                "shuyi-crew: note: {id} landed at {at}; the items command still lists it: \
                 it isn't planned"
            );
        }
        at.is_none()
    });
    if let Some(listing) = listing {
        listing.items.retain(|i| !landed.contains_key(&i.id));
    }
    landed
}

/// What each speculative item of `plan` was scored against (ticket 0125):
/// the item of each of its `Soft` edges, with the resources of its own
/// that can name one of that item's (its footprint's, and a running
/// item's claims too), as `graph` and `running` give them.
fn scored(
    plan: &shuyi_crew_plan::Plan,
    graph: &shuyi_crew_plan::Graph,
    running: &[shuyi_crew_plan::Running],
) -> BTreeMap<String, Vec<ScoredAgainst>> {
    let resources_of = |id: &shuyi_crew_plan::ItemId| -> Vec<&str> {
        let listed = graph
            .items
            .iter()
            .filter(|i| i.id == *id)
            .flat_map(|i| i.resources.iter());
        let claimed = running
            .iter()
            .filter(|r| r.item == *id)
            .flat_map(|r| r.claimed.iter());
        listed
            .chain(claimed)
            .map(shuyi_crew_plan::ResourceId::as_str)
            .collect()
    };
    let meet = |a: &str, b: &str| match (
        a.strip_prefix(shuyi_crew_plan::PATH),
        b.strip_prefix(shuyi_crew_plan::PATH),
    ) {
        (Some(x), Some(y)) => shuyi_crew_plan::paths_overlap(x, y),
        (None, None) => a == b,
        _ => false,
    };
    let mut scored: BTreeMap<String, Vec<ScoredAgainst>> = BTreeMap::new();
    for item in &plan.speculative {
        let own = resources_of(item);
        let mut against: Vec<ScoredAgainst> = Vec::new();
        for edge in plan
            .edges
            .iter()
            .filter(|e| e.kind == shuyi_crew_plan::EdgeKind::Soft && e.to == *item)
        {
            if against.iter().any(|a| a.item == edge.from.0) {
                continue;
            }
            let theirs = resources_of(&edge.from);
            let mut shared: Vec<String> = own
                .iter()
                .filter(|r| theirs.iter().any(|t| meet(r, t)))
                .map(|r| (*r).to_owned())
                .collect();
            shared.sort();
            shared.dedup();
            against.push(ScoredAgainst {
                item: edge.from.0.clone(),
                resources: shared,
            });
        }
        against.sort_by(|a, b| a.item.cmp(&b.item));
        scored.insert(item.0.clone(), against);
    }
    scored
}

/// The items with their footprints, and those whose footprint can't be
/// read, each with why.
type Footprints = (Vec<(String, Footprint)>, Vec<(String, String)>);

/// The project's ready items as its `items` command lists them in `root`,
/// each once, and the title each line gave.
fn ready(
    root: &Path,
    items: &ProjectCommand,
    none: Option<&str>,
) -> Result<(Vec<String>, BTreeMap<String, String>), String> {
    let mut ids: Vec<String> = Vec::new();
    let mut titles: BTreeMap<String, String> = BTreeMap::new();
    for item in items.items(root, none)? {
        if !item.rest.is_empty() {
            titles.entry(item.id.clone()).or_insert(item.rest.clone());
        }
        if ids.contains(&item.id) {
            eprintln!(
                "shuyi-crew: warning: {} lists {} twice: planned once",
                items.name(),
                item.id
            );
        } else {
            ids.push(item.id);
        }
    }
    Ok((ids, titles))
}

/// Joins to `ids` each item of the course only its given branch carries
/// (ticket 0120) that is ready: the project's `items`, run in its worktree,
/// lists it. A failure there is said, and the item isn't ready.
fn ready_elsewhere(
    items: &ProjectCommand,
    none: Option<&str>,
    elsewhere: &BTreeMap<String, PathBuf>,
    ids: &mut Vec<String>,
) {
    for (id, dir) in elsewhere {
        if ids.contains(id) {
            continue;
        }
        match items.items(dir, none) {
            Ok(there) => {
                if there.iter().any(|i| i.id == *id) {
                    ids.push(id.clone());
                }
            }
            Err(e) => eprintln!(
                "shuyi-crew: warning: {id}'s `items` in {} failed: {e}",
                dir.display()
            ),
        }
    }
}

/// The footprint of each of `ids`, read with the project's `footprint`
/// command `template` in `root` (in its worktree for an item only its
/// given branch carries, ticket 0120), and each item whose footprint can't
/// be read, with why: it is held, never started (what it writes is unknown),
/// and the others are planned.
fn footprints(
    root: &Path,
    template: &str,
    ids: &[String],
    elsewhere: &BTreeMap<String, PathBuf>,
) -> Footprints {
    let mut items = Vec::new();
    let mut no_footprint: Vec<(String, String)> = Vec::new();
    for id in ids {
        let dir = elsewhere.get(id).map_or(root, PathBuf::as_path);
        match footprint(dir, template, id) {
            Ok(footprint) => {
                // An empty footprint shares nothing, so nothing holds its
                // item apart: said, so a missing estimate isn't silent
                // (ticket 0022).
                if footprint.paths.is_empty() && footprint.resources.is_empty() {
                    eprintln!(
                        "shuyi-crew: note: {id}'s footprint names no path and no resource: \
                         it is planned as writing nothing"
                    );
                }
                items.push((id.clone(), footprint));
            }
            Err(e) => {
                // A held line is one line: a failure's stderr tail, the
                // lines after its first, is said here only (ticket 0026).
                let (first, tail) = e.split_once('\n').unwrap_or((&e, ""));
                eprintln!("shuyi-crew: warning: {first}: {id} is held, never started");
                if !tail.is_empty() {
                    eprintln!("{tail}");
                }
                no_footprint.push((id.clone(), first.to_owned()));
            }
        }
    }
    (items, no_footprint)
}

/// The project's `conflicts` answer, its command `template`, for `ids`
/// (none asked for fewer than two, which a project's command may need),
/// with a warning on stderr naming the pairs it gives no row.
fn conflicts_of(root: &Path, template: &str, ids: &[String]) -> Result<Conflicts, String> {
    if ids.len() < 2 {
        return Ok(Conflicts { pairs: Vec::new() });
    }
    let joined = ids.join(" ");
    let command = ProjectCommand::new("commands.conflicts", template, &[("{ids}", &joined)]);
    let conflicts: Conflicts = answers::read(&command.json(root)?).map_err(|e| {
        format!(
            "{} printed conflicts of {joined} that aren't conflicts v1 \
             (docs/shuyi-crew-ron.md): {e}",
            command.name()
        )
    })?;
    let missing = wave::missing_pairs(&conflicts, ids);
    if let Some(warning) = wave::missing_pairs_warning(&command.name(), ids, &missing) {
        eprintln!("shuyi-crew: {warning}");
    }
    Ok(conflicts)
}

/// `id`'s footprint, read with the project's `footprint` command `template`
/// in `root`: an error naming the command when it fails or its answer
/// isn't footprint v1. Every one read is kept for the pane (ticket 0167).
pub(crate) fn footprint(root: &Path, template: &str, id: &str) -> Result<Footprint, String> {
    let command = ProjectCommand::new("commands.footprint", template, &[("{id}", id)]);
    let read = answers::read(&command.json(root)?).map_err(|e| {
        format!(
            "{} printed a footprint of {id} that isn't footprint v1 \
             (docs/shuyi-crew-ron.md): {e}",
            command.name()
        )
    })?;
    crate::work::keep_footprint(root, id, &read);
    Ok(read)
}

/// A warning for each live run whose branch or worktree is gone, read
/// with git and the file system and never written: `plan` is a reader,
/// and `watch` (or `claim`) lets go of such a run. A run whose liveness
/// can't be read is said too (ticket 0018).
fn gone_runs(root: &Path) -> Result<Vec<String>, String> {
    let store = Store::open(root)?;
    let lock = store.lock()?;
    let mut notes = Vec::new();
    for (branch, worktree) in claim::runs(&lock)? {
        match claim::gone(root, &branch, &worktree) {
            Ok(None) => {}
            Ok(Some(why)) => notes.push(format!(
                "warning: the run on `{branch}` looks dead ({why}), yet it counts as \
                 running here: `shuyi-crew watch --once` lets go of it"
            )),
            Err(e) => notes.push(format!(
                "warning: the run on `{branch}` counts as running, its liveness \
                 unread: {e}"
            )),
        }
    }
    Ok(notes)
}

/// The item, branch and worktree of the run `start` began; `None` for a
/// sub-agent's, whose slot is one its parent's item reserved (ticket 3708).
fn run_of(start: &Event) -> Option<(&str, &str, &str)> {
    match (&start.kind, &start.branch) {
        (
            Kind::Start {
                item,
                parent: None,
                worktree,
                ..
            },
            Some(branch),
        ) => Some((item, branch, worktree)),
        _ => None,
    }
}

/// The start and the worktree of each run of `events` that takes a slot
/// ([`keeps_slot`]), a paused one included (ticket 0130):
/// not an idle one, so not one that only waits (ticket 0195), nor one of
/// `awaiting`, the items that wait for the user's sign-off.
pub fn working<'a>(
    events: &'a [Event],
    awaiting: &'a [String],
) -> impl Iterator<Item = (&'a Event, &'a str)> {
    open_starts(events).into_iter().filter_map(move |start| {
        let (item, _, worktree) = run_of(start)?;
        (keeps_slot(events, start) && !awaiting.iter().any(|a| a == item))
            .then_some((start, worktree))
    })
}

/// The worktrees of the clone of `root`, read from the files git keeps
/// them in (`worktrees/<name>/gitdir`), as `status` starts no git process
/// more for them (ticket 0196). What can't be read is left out.
pub fn listed_worktrees(root: &Path) -> Vec<PathBuf> {
    let Ok(common) = git::common_dir(root) else {
        return Vec::new();
    };
    let main = common
        .parent()
        .filter(|_| common.file_name().is_some_and(|n| n == ".git"));
    let mut trees: Vec<PathBuf> = main.into_iter().map(Path::to_path_buf).collect();
    for admin in std::fs::read_dir(common.join("worktrees"))
        .into_iter()
        .flatten()
        .flatten()
    {
        // The path of the worktree's `.git` file, which may be relative.
        if let Ok(file) = std::fs::read_to_string(admin.path().join("gitdir"))
            && let Some(tree) = admin.path().join(file.trim()).parent()
        {
            trees.push(tree.to_path_buf());
        }
    }
    trees
}

/// The runs that take a slot of the cap, by their worktrees, and what each
/// holds on disk: what the cap adds back to the machine's free memory and
/// disk, so a running worker counts once (ticket 0188).
#[derive(Debug, Clone, Default)]
pub struct AtWork {
    /// Their worktrees, each once, then every other one of the clone: a
    /// process or a folder is the deepest one's.
    trees: Vec<PathBuf>,
    /// The `start` of each run, as `trees` begins with their worktrees: the
    /// first one's, where two share a worktree.
    runs: Vec<String>,
    /// The MiB each run's worktree takes, by its `start`.
    disk: BTreeMap<String, u64>,
    /// The volume `disk` was read for, whose free disk it lowers.
    volume: Option<String>,
}

impl AtWork {
    /// The runs of `events` that take a slot ([`working`]), in the clone of
    /// `root`. Their disk isn't read yet ([`Self::walked`], [`Self::kept`]).
    pub fn of(root: &Path, events: &[Event], awaiting: &[String]) -> Self {
        let mut seen = BTreeSet::new();
        let mut trees: Vec<PathBuf> = Vec::new();
        let mut add = |tree: &str, trees: &mut Vec<PathBuf>| {
            let new = seen.insert(key(Path::new(tree)));
            if new {
                trees.push(PathBuf::from(tree));
            }
            new
        };
        let mut runs = Vec::new();
        for (start, worktree) in working(events, awaiting) {
            if add(worktree, &mut trees) {
                runs.push(start.id.clone());
            }
        }
        if !runs.is_empty() {
            for e in events {
                if let Kind::Start { worktree, .. } = &e.kind {
                    add(worktree, &mut trees);
                }
            }
            // One no run was started in: git's own list knows it.
            for tree in listed_worktrees(root) {
                add(&tree.to_string_lossy(), &mut trees);
            }
        }
        Self {
            trees,
            runs,
            ..Self::default()
        }
    }

    /// With each run's disk read by a walk of its worktree, up to `need`'s;
    /// a size read less than ten minutes ago, as `store` keeps it, stands
    /// ([`Sizes`]).
    pub fn walked(
        self,
        machine: &impl Machine,
        root: &Path,
        need: SessionNeed,
        store: &Store,
    ) -> Self {
        if self.runs.is_empty() {
            return self;
        }
        let mut sizes = Sizes::open(store, usage_cmd::now());
        let read = self.measured(machine, root, need, &mut sizes);
        sizes.save();
        read
    }

    /// [`Self::walked`] for a caller that uses the cap alone, not what makes
    /// it: nothing is walked when the disk can't bind the cap whatever the
    /// runs hold ([`disk_cannot_bind`], ticket 0234).
    fn walked_for_cap(
        self,
        machine: &impl Machine,
        root: &Path,
        need: SessionNeed,
        store: &Store,
    ) -> Self {
        let spared = !self.runs.is_empty()
            && machine
                .measure(root)
                .is_ok_and(|m| disk_cannot_bind(m, self.runs.len(), need));
        if spared {
            return self;
        }
        self.walked(machine, root, need, store)
    }

    /// [`Self::walked`] on the kept `sizes`.
    fn measured(
        mut self,
        machine: &impl Machine,
        root: &Path,
        need: SessionNeed,
        sizes: &mut Sizes,
    ) -> Self {
        self.volume = machine.volume(root);
        self.disk = self
            .runs
            .iter()
            .zip(&self.trees)
            .map(|(start, tree)| {
                // Its own row: this size stops at the need, and leaves out
                // the worktrees inside.
                let volume = self.volume.as_deref().unwrap_or_default();
                let row = format!("cap {} {volume} {}", need.disk_mib, key(tree));
                let (mib, _) = sizes.read(row, || {
                    let mib = machine.disk_held(root, tree, &self.trees, need.disk_mib);
                    (mib, false)
                });
                (start.clone(), mib)
            })
            .collect();
        self
    }

    /// With each run's disk as the last plan written in `store` read it:
    /// nothing for a run that started since, nor when `root` lies on
    /// another volume than that plan's.
    pub fn kept(mut self, machine: &impl Machine, root: &Path, store: &Store) -> Self {
        if !self.runs.is_empty()
            && let Some(plan) = last_plan(store)
            && !plan.disk.is_empty()
            && plan.volume.is_some()
            && plan.volume == machine.volume(root)
        {
            self.disk = plan.disk;
            self.volume = plan.volume;
        }
        self
    }

    /// The MiB of memory each run holds, by its `start`; nothing when no
    /// process can be listed.
    pub fn memory(&self, machine: &impl Machine) -> Vec<(String, u64)> {
        if self.runs.is_empty() {
            return Vec::new();
        }
        let held = machine.memory_held(&self.trees).unwrap_or_default();
        let held = held.into_iter().map(|m| m.resident_mib);
        self.runs.iter().cloned().zip(held).collect()
    }

    /// What each run holds; nothing when no process can be listed.
    fn held(&self, machine: &impl Machine) -> Vec<Held> {
        if self.runs.is_empty() {
            return Vec::new();
        }
        let Some(memory) = machine.memory_held(&self.trees) else {
            return Vec::new();
        };
        self.runs
            .iter()
            .zip(memory)
            .map(|(start, memory)| Held {
                memory_mib: memory.resident_mib,
                disk_mib: self.disk.get(start).copied().unwrap_or(0),
                commit_mib: memory.commit_mib,
            })
            .collect()
    }
}

/// Whether the free disk of `machine` alone fits more sessions at `need`
/// each than another resource does, even if each of the `runs` at work held
/// its whole need of that one. The disk they hold then changes no cap and
/// no resource that binds it (ticket 0234).
fn disk_cannot_bind(machine: Measures, runs: usize, need: SessionNeed) -> bool {
    let most = Held {
        memory_mib: u64::MAX,
        disk_mib: 0,
        commit_mib: u64::MAX,
    };
    let fit = building_sessions_beside(machine, &vec![most; runs], need);
    fit.all()
        .find(|s| s.resource == Resource::Disk)
        .is_some_and(|disk| disk.fits > fit.sessions)
}

/// [`AtWork::of`] for a plan, the disk walked, or as kept.
fn at_work(
    root: &Path,
    need: Need,
    events: &[Event],
    awaiting: &[String],
    walk: bool,
) -> Result<AtWork, String> {
    let runs = AtWork::of(root, events, awaiting);
    let store = Store::open(root)?;
    Ok(if walk {
        runs.walked_for_cap(&ThisMachine, root, need.session, &store)
    } else {
        runs.kept(&ThisMachine, root, &store)
    })
}

/// The items that wait for the user's sign-off with their slot freed, as
/// the last plan written in `store` read them, less those reported on no
/// more or signed off since, as `events` say:
/// for a reader that runs no project command, which alone says an item is a
/// sign-off one.
pub fn kept_awaiting(store: &Store, events: &[Event]) -> Vec<String> {
    if course::attention(events) != shuyi_crew_plan::Attention::HandsOff {
        return Vec::new();
    }
    let Some(plan) = last_plan(store) else {
        return Vec::new();
    };
    let since = |e: &&Event| {
        let n: Option<u64> = e.id.trim_start_matches('E').parse().ok();
        n.is_some_and(|n| n > plan.events)
    };
    let signed: BTreeSet<&str> = events
        .iter()
        .filter(since)
        .filter_map(|e| match &e.kind {
            Kind::SignOff { item, .. } => Some(item.as_str()),
            _ => None,
        })
        .collect();
    let worked = course::worked(events);
    let mut kept = plan.awaiting;
    kept.retain(|i| worked.contains(i) && !signed.contains(i.as_str()));
    kept
}

/// The run's cap in `root`, the one place it is measured: `agents` (as
/// [`course::limit`] gives it), the `machine` at a session's `need`, with
/// what the runs `at_work` hold of it, and the usage window (`usage`'s
/// file, or the one kept). It runs no project command and walks no folder:
/// the pane reads it (ticket 0045).
pub fn measure_cap(
    machine: &impl Machine,
    root: &Path,
    need: Need,
    agents: Option<u32>,
    usage: Option<&Path>,
    at_work: &AtWork,
) -> Result<Cap, String> {
    let measures = machine
        .measure(root)
        .map_err(|e| format!("can't measure the machine: {e}"))?;
    let reading = usage_cmd::reading(root, usage)?;
    let mut cap = run_cap(agents, need.fit(measures, &at_work.held(machine)));
    cap.memory = Some(need.memory);
    Ok(with_usage(cap, reading.as_ref(), usage_cmd::now()))
}

/// [`measure_cap`] for the pane, from `store` and its `events`: the disk
/// the runs hold is the last plan's, since a refresh walks no worktree, and
/// the processes are listed once at most (ticket 0188).
pub fn pane_cap(
    machine: &impl Machine,
    root: &Path,
    need: Need,
    agents: Option<u32>,
    usage: Option<&Path>,
    (store, events): (&Store, &[Event]),
) -> Result<Cap, String> {
    let at_work =
        AtWork::of(root, events, &kept_awaiting(store, events)).kept(machine, root, store);
    measure_cap(machine, root, need, agents, usage, &at_work)
}

/// [`measure_cap`], with a cap of 0 or one the usage window binds said on
/// stderr.
fn cap_of(
    root: &Path,
    need: Need,
    agents: Option<u32>,
    usage: Option<&Path>,
    at_work: &AtWork,
) -> Result<Cap, String> {
    let cap = measure_cap(&ThisMachine, root, need, agents, usage, at_work)?;
    if let Bound::Usage(_) = cap.bound {
        eprintln!(
            "shuyi-crew: {}",
            shuyi_crew::cap::why(&cap).unwrap_or_default()
        );
    } else if cap.cap == 0 {
        eprintln!(
            "shuyi-crew: warning: the machine can't build one session ({} is short): \
             every item waits for the cap",
            cap.fit.bound.name()
        );
    }
    Ok(cap)
}

/// The last plan `plan` or `status` wrote (ticket 0045), in the store's
/// `pane/plan.json`: what the pane reads instead of planning, which would
/// run the project's commands.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PanePlan {
    /// Its version, 1.
    pub v: u32,
    /// The journal's last event's number when it was written.
    pub events: u64,
    /// Its landed window's first event: items landed after it count.
    pub window: u64,
    /// Each item it planned: to run, to run as speculative, then held.
    pub items: Vec<PlanRow>,
    /// Every title the plan saw, a running item's too: the pane names a
    /// run by it.
    #[serde(default)]
    pub titles: BTreeMap<String, String>,
    /// The MiB each running worker's worktree takes, by its `start`'s
    /// event (ticket 0188): the walk is too slow for the pane.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub disk: BTreeMap<String, u64>,
    /// The volume `disk` was read for.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub volume: Option<String>,
    /// The items that wait for the user's sign-off, their slot freed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub awaiting: Vec<String>,
}

/// One item of the last plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PlanRow {
    /// Its id.
    pub id: String,
    /// Its title, as the project lists it.
    pub title: Option<String>,
    /// `run`, `speculative` or `held`.
    pub row: String,
    /// A held item's code.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
}

impl PanePlan {
    /// Whether it queued an item.
    pub fn queued(&self) -> bool {
        self.items.iter().any(|r| r.row != "held")
    }
}

/// The last plan written in `store`, `None` when none was or it can't be
/// read.
pub fn last_plan(store: &Store) -> Option<PanePlan> {
    serde_json::from_str(&store.pane_plan()?).ok()
}

/// Writes what `planned` planned to the store's `pane/plan.json`, with
/// the journal's length then and its landed window
/// ([`shuyi_crew_plan::window`]). A write that fails is said on stderr,
/// and the plan stands: the pane reads an older one.
pub fn write_pane(root: &Path, planned: &Planned) {
    if let Err(e) = try_write_pane(root, planned) {
        eprintln!("shuyi-crew: warning: the pane's copy of the plan isn't written: {e}");
    }
}

fn try_write_pane(root: &Path, planned: &Planned) -> Result<(), String> {
    let title = |id: &str| planned.titles.get(id).cloned();
    let row = |id: &str, row: &str, code: Option<String>| PlanRow {
        id: id.to_owned(),
        title: title(id),
        row: row.to_owned(),
        code,
    };
    let plan = &planned.plan;
    let items: Vec<PlanRow> = plan
        .run
        .iter()
        .map(|i| row(i.as_str(), "run", None))
        .chain(
            plan.speculative
                .iter()
                .map(|i| row(i.as_str(), "speculative", None)),
        )
        .chain(plan.held.iter().map(|h| {
            row(
                h.item.as_str(),
                "held",
                Some(code_word(h.why.code).to_owned()),
            )
        }))
        .collect();
    let events = planned
        .events
        .last()
        .and_then(|e| e.id.trim_start_matches('E').parse().ok())
        .unwrap_or(0);
    let store = Store::open(root)?;
    // Under the store's lock, so two writers read and replace it in turn.
    let _lock = store.lock()?;
    let last = last_plan(&store).map(|p| LastPlan {
        window: p.window,
        queued: p.queued(),
    });
    let open = planned.live.iter().any(|r| r.started);
    let mut pane = PanePlan {
        v: 1,
        events,
        window: 0,
        items,
        titles: planned.titles.clone(),
        disk: planned.at_work.disk.clone(),
        volume: planned.at_work.volume.clone(),
        awaiting: planned.awaiting.clone(),
    };
    pane.window = shuyi_crew_plan::window(last, open, pane.queued(), events);
    let text = serde_json::to_string(&pane).map_err(|e| e.to_string())?;
    store.set_pane_plan(&format!("{text}\n"))
}

/// Prints `plan` as plan/v1's JSON.
fn print_json(plan: &shuyi_crew_plan::Plan) -> Result<(), String> {
    let v1 = PlanV1::new(plan)?;
    let text = serde_json::to_string_pretty(&v1).map_err(|e| e.to_string())?;
    println!("{text}");
    Ok(())
}

/// The live runs, the journal and the open refused claims, read at once.
pub type Seen = (Vec<LiveRun>, Vec<Event>, Vec<Refused>);

/// The runs in flight, read through the store under its lock: one per
/// open `start`, its item, and the resources its branch holds. A branch
/// that holds claims with no open start (it claimed before it started, or
/// kept its claims after it finished) is a run too, its item
/// `branch:<branch>`, taking no slot, so no item that a claim would refuse
/// is planned beside it. Returned with the journal they were read from,
/// under the same lock, and the open refused claims ([`refused`]). A run
/// that only waits is one with `started` false, under its own item (ticket
/// 0195), unless its start is in `over` ([`waiting::of`]).
pub fn live_runs(root: &Path, config: &Config, over: &BTreeSet<String>) -> Result<Seen, String> {
    let store = Store::open(root)?;
    let lock = store.lock()?;
    let events = lock.events()?;
    let waiting = waiting::of(&events, over, config.land.side_by_side());
    let claims = lock.claims()?.claims;
    let (refused, elsewhere) = refused(root, &events);
    let held_by = |branch: &str| -> Vec<(String, bool)> {
        claims
            .iter()
            .filter(|c| c.branch == branch)
            .map(|c| (c.resource.clone(), c.exclusive))
            .collect()
    };
    let mut live: Vec<LiveRun> = open_starts(&events)
        .into_iter()
        .filter_map(|start| {
            // An idle run (its session ended, no successor yet) takes no
            // slot: its start stays open, and the plan offers its item to
            // resume in it (ticket 3708), unless it only waits.
            // A paused one keeps its slot and isn't offered (ticket 0130).
            let at_work = keeps_slot(&events, start);
            if !at_work && !waiting.iter().any(|w| w.start == start.id) {
                return None;
            }
            let (item, branch, _) = run_of(start)?;
            Some(LiveRun {
                item: item.to_owned(),
                branch: branch.to_owned(),
                claims: held_by(branch),
                started: at_work,
            })
        })
        .collect();
    let mut started: BTreeSet<String> = live.iter().map(|r| r.branch.clone()).collect();
    // An idle run's claims are its own item's when it resumes, so they
    // hold no other run here; while a blocking problem or a refused claim
    // holds its item, they stay a holder's, so nothing else is planned
    // onto them.
    let held: BTreeSet<String> = problem::holds(&events)
        .into_iter()
        .map(|(_, item)| item)
        .chain(refused.iter().map(|r| r.item.clone()))
        .collect();
    started.extend(open_starts(&events).into_iter().filter_map(|s| {
        let item = start_item(s)?;
        (idle(&events, s) && !held.contains(item))
            .then(|| s.branch.clone())
            .flatten()
    }));
    started.extend(open_starts(&events).into_iter().filter_map(|s| {
        matches!(
            &s.kind,
            Kind::Start {
                parent: Some(_),
                ..
            }
        )
        .then(|| s.branch.clone())
        .flatten()
    }));
    let holders: BTreeSet<&str> = claims
        .iter()
        .filter(|c| !started.contains(&c.branch))
        .map(|c| c.branch.as_str())
        .collect();
    for branch in holders {
        live.push(LiveRun {
            item: format!("branch:{branch}"),
            branch: branch.to_owned(),
            claims: held_by(branch),
            started: false,
        });
    }
    for run in elsewhere {
        if !live.iter().any(|r| r.branch == run.branch) {
            live.push(run);
        }
    }
    Ok((live, events, refused))
}

/// The refused claims still open (ticket 0016), each with the refused
/// run's item, that of the open start of the branch it was journaled on: a
/// refusal of a branch with none is no wait of an item. One whose holder
/// is in another clone closes once none of its refs points at its commit
/// on `origin`; when `origin` can't be read, it stays open. Beside them,
/// each such holder whose item is known, as a run that takes no slot and
/// holds the refused resources exclusively: it runs, in its own clone, so
/// its item is never planned here, and the edge to the refused run is
/// drawn from it.
fn refused(root: &Path, events: &[Event]) -> (Vec<Refused>, Vec<LiveRun>) {
    let open = open_starts(events);
    // When git can't say whether there is an `origin`, no ref is read as
    // gone: the refusal stays open.
    let remote = git::has_remote(root, refs::REMOTE).unwrap_or(false);
    let gone = |r: &RefAt| {
        remote && refs::listed(root, &r.name).is_ok_and(|now| now.as_deref() != Some(&r.commit))
    };
    let mut found = Vec::new();
    let mut elsewhere: Vec<LiveRun> = Vec::new();
    for e in open_refusals(events) {
        let Kind::Refused {
            resources,
            holder_branch,
            holder_item,
            refs,
        } = &e.kind
        else {
            continue;
        };
        if !refs.is_empty() && refs.iter().all(gone) {
            continue;
        }
        let Some(worker) = e.branch.clone() else {
            continue;
        };
        let Some(item) = open_item(&open, &worker) else {
            continue;
        };
        if let (false, Some(on)) = (refs.is_empty(), holder_item) {
            let claims = resources.iter().map(|r| (r.clone(), true));
            match elsewhere.iter_mut().find(|r| r.branch == *holder_branch) {
                Some(run) => run.claims.extend(claims),
                None => elsewhere.push(LiveRun {
                    item: on.clone(),
                    branch: holder_branch.clone(),
                    claims: claims.collect(),
                    started: false,
                }),
            }
        }
        found.push(Refused {
            item: item.clone(),
            on: holder_item.clone(),
            holder: holder_branch.clone(),
            worker,
            resources: resources.clone(),
        });
    }
    (found, elsewhere)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use shuyi_crew::machine::MemoryHeld;
    use shuyi_crew_plan::{Course, ItemId, Running};
    use std::cell::Cell;

    /// A machine of fixed figures: 21 GiB of memory free and 34 GiB under
    /// the commit limit, and 3 GiB, 6 GiB committed and 5 GiB of disk held by
    /// each worktree of `/w`.
    #[derive(Default)]
    struct Fixed {
        listed: Cell<u32>,
        walked: Cell<u32>,
        /// No process can be listed.
        blind: bool,
        /// Other measures than those above.
        free: Option<Measures>,
    }

    impl Machine for Fixed {
        fn measure(&self, _: &Path) -> std::io::Result<Measures> {
            Ok(self.free.unwrap_or(Measures {
                cores: 64,
                memory_mib: 21 * 1024,
                disk_mib: 60 * 1024,
                commit_mib: Some(34 * 1024),
            }))
        }

        fn memory_held(&self, trees: &[PathBuf]) -> Option<Vec<MemoryHeld>> {
            self.listed.set(self.listed.get() + 1);
            let held = MemoryHeld {
                resident_mib: 3 * 1024,
                commit_mib: 6 * 1024,
            };
            (!self.blind).then(|| vec![held; trees.len()])
        }

        fn volume(&self, _: &Path) -> Option<String> {
            Some("/w".to_owned())
        }

        fn disk_held(&self, _: &Path, _: &Path, _: &[PathBuf], most: u64) -> u64 {
            self.walked.set(self.walked.get() + 1);
            most.min(5 * 1024)
        }
    }

    /// The need `need`, as a project's file asks for it.
    fn asked(need: SessionNeed) -> Need {
        Need::of(Some(need), true, &[])
    }

    /// A journal of these events, each with its branch: `(kind, branch)`.
    fn journal(events: &[(Value, &str)]) -> Vec<Event> {
        events
            .iter()
            .enumerate()
            .map(|(n, (kind, branch))| {
                let mut event = kind.clone();
                event["v"] = json!(1);
                event["id"] = json!(format!("E{}", n + 1));
                event["at"] = json!(1);
                event["branch"] = json!(branch);
                serde_json::from_value(event).unwrap_or_else(|e| panic!("{e}"))
            })
            .collect()
    }

    fn start(item: &str) -> (Value, String) {
        (
            json!({"kind": "start", "item": item, "worktree": format!("/w/{item}")}),
            format!("t{item}"),
        )
    }

    /// Four runs at work, and five that take no slot: an idle one, one that
    /// waits for its merge, one whose worker reported and that waits for
    /// the sign-off, a landed one and a sub-agent's.
    fn four_at_work() -> Vec<Event> {
        let mut events: Vec<(Value, String)> =
            ["1", "2", "3", "4", "5", "6", "7", "8"].map(start).to_vec();
        let end = |item: &str, more: Value| {
            let mut e = json!({"kind": "finish", "item": item, "start": format!("E{item}")});
            for (k, v) in more.as_object().into_iter().flatten() {
                e[k] = v.clone();
            }
            (e, format!("t{item}"))
        };
        events.push(end("5", json!({"outcome": "capped"})));
        events.push(end(
            "6",
            json!({"outcome": "ended-unfinished", "waits": "merge"}),
        ));
        events.push(end("8", json!({"outcome": "landed"})));
        events.push((
            json!({"kind": "start", "item": "1", "worktree": "/w/9", "parent": "t1"}),
            "t1-sub".to_owned(),
        ));
        let events: Vec<(Value, &str)> = events
            .iter()
            .map(|(e, branch)| (e.clone(), branch.as_str()))
            .collect();
        journal(&events)
    }

    /// A folder in a git repository of its own, with a store.
    fn repo(name: &str) -> (PathBuf, Store) {
        let dir =
            std::env::temp_dir().join(format!("shuyi-crew-plan-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        git::text(&dir, &["init", "--quiet"]).unwrap_or_else(|e| panic!("{e}"));
        let store = Store::open(&dir).unwrap_or_else(|e| panic!("{e}"));
        (dir, store)
    }

    /// A worktree no run was started in is known, or its processes would be
    /// the main checkout's run's.
    #[test]
    fn a_worktree_of_no_run_is_listed_as_git_lists_it() {
        let (dir, _) = repo("listed");
        let tree = dir.join("inner");
        let shown = tree.to_string_lossy().into_owned();
        for args in [
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--quiet",
                "--allow-empty",
                "-m",
                "start",
            ][..],
            &["worktree", "add", "--quiet", "--detach", &shown],
        ] {
            git::text(&dir, args).unwrap_or_else(|e| panic!("{e}"));
        }
        let whole = |p: &Path| {
            let p = std::fs::canonicalize(p).unwrap_or_else(|e| panic!("{}: {e}", p.display()));
            key(&p)
        };
        let listed: Vec<String> = listed_worktrees(&dir).iter().map(|t| whole(t)).collect();
        assert_eq!(listed, [whole(&dir), whole(&tree)]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Ticket 0188's example: 4 workers hold 3 GiB each, 21 GiB is free and
    /// a session needs 4 GiB. 8 fit in all, so 4 start beside them; what
    /// takes no slot adds nothing.
    #[test]
    fn four_more_start_beside_four_that_hold_three_of_the_four_they_need() {
        let (dir, store) = repo("example");
        let need = SessionNeed::DEFAULT;
        let events = four_at_work();
        let machine = Fixed::default();
        let read =
            || AtWork::of(&dir, &events, &["7".to_owned()]).walked(&machine, &dir, need, &store);
        let at_work = read();
        assert_eq!(at_work.runs, ["E1", "E2", "E3", "E4"], "{at_work:?}");
        assert_eq!(machine.walked.get(), 4);
        // A second call soon after walks none again (ticket 0234).
        assert_eq!(read().disk, at_work.disk);
        assert_eq!(machine.walked.get(), 4);
        let cap = measure_cap(&machine, &dir, asked(need), None, None, &at_work)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(cap.fit.shares[1].fits, 8, "{cap:?}");
        // 60 free and 4 times 5 held, at 10 a session.
        assert_eq!(cap.fit.shares[2].fits, 8, "{cap:?}");
        assert_eq!(cap.cap, 8);
        // The user's limit still caps it.
        let limited = measure_cap(&machine, &dir, asked(need), Some(5), None, &at_work)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(limited.cap, 5);
        // 34 free under the commit limit and 4 times 6 held, at 8 a session
        // (ticket 0220).
        let commits = SessionNeed {
            commit_mib: Some(8 * 1024),
            ..need
        };
        let weighed = measure_cap(&machine, &dir, asked(commits), None, None, &at_work)
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            (weighed.cap, weighed.bound),
            (7, Bound::Machine(Resource::Commit))
        );

        let live: Vec<LiveRun> = ["1", "2", "3", "4"]
            .map(|item| LiveRun {
                item: item.to_owned(),
                branch: format!("t{item}"),
                claims: Vec::new(),
                started: true,
            })
            .to_vec();
        let ids: Vec<String> = (11..=20).map(|n| n.to_string()).collect();
        let items: Vec<(String, Footprint)> = ids
            .iter()
            .map(|id| {
                let f = json!({"paths": [], "resources": []});
                let f = serde_json::from_value(f).unwrap_or_else(|e| panic!("{e}"));
                (id.clone(), f)
            })
            .collect();
        let running = wave::running(&live);
        let plan = shuyi_crew_plan::plan(
            &graph_of(&ids, &items, &[], &live),
            &running,
            &wave::params(wave::cap(cap.cap, &live, &running), vec![], vec![], vec![]),
        );
        assert_eq!(plan.run.len(), 4, "{plan:?}");

        // No process listed, or no run: what is free alone.
        let blind = Fixed {
            blind: true,
            ..Fixed::default()
        };
        for (machine, at_work) in [(&blind, &at_work), (&machine, &AtWork::default())] {
            let cap = measure_cap(machine, &dir, asked(need), None, None, at_work)
                .unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(cap.cap, 5);
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The cap is the same with the walk skipped as with it, on the figures
    /// of the test above and of `tests/cap.rs`, at free disks on both
    /// sides of where it starts to bind; and with disk to spare none is walked
    /// (ticket 0234).
    #[test]
    fn no_worktree_is_walked_when_the_disk_cannot_bind_and_the_cap_is_the_same() {
        let (dir, store) = repo("skip");
        let events = four_at_work();
        let at_work = || AtWork::of(&dir, &events, &["7".to_owned()]);
        let example = (64, 21 * 1024, Some(34 * 1024), SessionNeed::DEFAULT);
        let commits = SessionNeed {
            commit_mib: Some(8 * 1024),
            ..SessionNeed::DEFAULT
        };
        let read = SessionNeed {
            memory_mib: 5888,
            commit_mib: Some(12288),
            ..SessionNeed::DEFAULT
        };
        let unset = SessionNeed {
            commit_mib: None,
            ..read
        };
        let cases = [
            example,
            (64, 21 * 1024, Some(34 * 1024), commits),
            (24, 37098, Some(56885), read),
            (24, 37098, Some(56885), unset),
            (24, 37098, None, read),
            (2, 37098, Some(0), read),
        ];
        let (mut skipped, mut walked) = (0, 0);
        for (cores, memory_mib, commit_mib, need) in cases {
            for disk in (0..=200).step_by(5).chain([512_000 / 1024]) {
                for blind in [false, true] {
                    let machine = Fixed {
                        blind,
                        free: Some(Measures {
                            cores,
                            memory_mib,
                            disk_mib: disk * 1024,
                            commit_mib,
                        }),
                        ..Fixed::default()
                    };
                    let cap = |at_work: &AtWork| {
                        let cap = measure_cap(&machine, &dir, asked(need), None, None, at_work)
                            .unwrap_or_else(|e| panic!("{e}"));
                        (cap.cap, cap.bound, cap.fit.sessions, cap.fit.bound)
                    };
                    let as_planned = cap(&at_work().walked_for_cap(&machine, &dir, need, &store));
                    // The next machine's are its own.
                    let _ = std::fs::remove_file(store.dir().join("sizes.json"));
                    match machine.walked.replace(0) {
                        0 => skipped += 1,
                        _ => walked += 1,
                    }
                    let whole =
                        cap(&at_work().measured(&machine, &dir, need, &mut Sizes::default()));
                    assert_eq!(machine.walked.get(), 4);
                    assert_eq!(as_planned, whole, "{disk} GiB free, {need:?}");
                }
            }
            // The most sessions another resource fits is 32, at 10 GiB each.
            let machine = Fixed {
                free: Some(Measures {
                    cores,
                    memory_mib,
                    disk_mib: 330 * 1024,
                    commit_mib,
                }),
                ..Fixed::default()
            };
            let spared = at_work().walked_for_cap(&machine, &dir, need, &store);
            assert_eq!(machine.walked.get(), 0, "{need:?}");
            assert!(spared.disk.is_empty(), "{spared:?}");
        }
        assert!(skipped > 0 && walked > 0, "{skipped} {walked}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The pane's refresh walks no worktree and lists the processes once;
    /// it reads the disk the last plan kept, and who waits for a sign-off.
    #[test]
    fn the_panes_cap_walks_nothing_and_lists_the_processes_once() {
        let (dir, store) = repo("pane");
        let need = SessionNeed::DEFAULT;
        let mut events = four_at_work();
        let more = journal(&[
            (json!({"kind": "mode", "mode": "hands-off"}), "main"),
            (
                json!({"kind": "report", "item": "7", "start": "E7", "report": "r",
                       "paths": "p", "changed": 0, "outside": 0, "first": [], "most_at_once": 1}),
                "t7",
            ),
        ]);
        events.extend(more.into_iter().enumerate().map(|(n, mut e)| {
            e.id = format!("E{}", 100 + n);
            e
        }));
        let disk = [("E1", 5 * 1024), ("E5", 5 * 1024)];
        let machine = Fixed::default();
        let pane = |events: &[Event], volume: &str, awaiting: &[&str], disk: &[(&str, u64)]| {
            let plan = json!({
                "v": 1, "events": 101, "volume": volume, "window": 0, "items": [], "awaiting": awaiting,
                "disk": disk.iter().copied().collect::<BTreeMap<_, _>>(),
            });
            store
                .set_pane_plan(&plan.to_string())
                .unwrap_or_else(|e| panic!("{e}"));
            pane_cap(&machine, &dir, asked(need), None, None, (&store, events))
                .unwrap_or_else(|e| panic!("{e}"))
                .fit
        };
        let fit = pane(&events, "/w", &["7"], &disk);
        assert_eq!((machine.listed.get(), machine.walked.get()), (1, 0));
        assert_eq!(fit.shares[1].held, 12 * 1024);
        assert_eq!(fit.shares[2].held, 5 * 1024, "the idle run's adds nothing");
        // What was read for another volume says nothing of this one's.
        let fit = pane(&events, "/other", &["7"], &disk);
        assert_eq!(fit.shares[2].held, 0);
        // An older plan's file says neither.
        let fit = pane(&events, "/w", &[], &[]);
        assert_eq!(fit.shares[1].held, 15 * 1024);
        // Signed off since the plan, its run takes its slot again.
        let mut signed = events.clone();
        let mut sign_off = journal(&[(
            json!({"kind": "sign-off", "item": "7", "patch": "p"}),
            "main",
        )]);
        sign_off[0].id = "E102".to_owned();
        signed.extend(sign_off);
        let fit = pane(&signed, "/w", &["7"], &disk);
        assert_eq!(fit.shares[1].held, 15 * 1024);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The next of a fixed sequence of numbers, under `below`.
    fn next(state: &mut u32, below: u32) -> u32 {
        *state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (*state >> 16) % below
    }

    /// A made-up footprint: files out of 12, and shared resources, each
    /// with the one kind the project gives it.
    fn made_up(state: &mut u32) -> Footprint {
        let paths: Vec<Value> = (0..next(state, 3))
            .map(|_| {
                let path = format!("src/{}.rs", next(state, 12));
                json!({"path": path, "planned": false, "reasons": []})
            })
            .collect();
        let kinds = [
            json!("Exclusive"),
            json!("Append"),
            json!({"Ordinary": 200}),
            json!({"Semantic": 300}),
        ];
        let resources: Vec<Value> = kinds
            .iter()
            .enumerate()
            .filter(|_| next(state, 5) == 0)
            .map(|(n, kind)| json!({"id": format!("r{n}"), "kind": kind, "reasons": []}))
            .collect();
        serde_json::from_value(json!({"paths": paths, "resources": resources}))
            .unwrap_or_else(|e| panic!("{e}"))
    }

    /// Over made-up graphs with live runs on the course and off it, the
    /// plan that reads only [`to_read`]'s footprints and conflicts is the
    /// one that reads them all, whole: what runs, what runs as speculative,
    /// what is held and every why (ticket 0192).
    #[test]
    fn the_courses_footprints_alone_give_the_plan_every_footprint_gives() {
        let (mut ran, mut speculative, mut apart) = (0, 0, 0);
        for seed in 0..200 {
            let mut state = seed;
            let ids: Vec<String> = (1..=24).map(|n| format!("{n:04}")).collect();
            let all: Vec<(String, Footprint)> = ids
                .iter()
                .map(|id| (id.clone(), made_up(&mut state)))
                .collect();
            let course: Vec<String> = ids
                .iter()
                .filter(|_| next(&mut state, 3) == 0)
                .cloned()
                .collect();
            let mut live: Vec<LiveRun> = Vec::new();
            for id in &ids {
                if next(&mut state, 10) == 0 {
                    live.push(LiveRun {
                        item: id.clone(),
                        branch: format!("t{id}"),
                        claims: vec![(format!("path:src/{}.rs", next(&mut state, 12)), false)],
                        started: true,
                    });
                }
            }
            let mut pairs = Vec::new();
            for (i, a) in ids.iter().enumerate() {
                for b in &ids[i + 1..] {
                    if next(&mut state, 8) == 0 {
                        pairs.push(json!({
                            "a": a, "b": b, "together": next(&mut state, 2) == 0,
                            "trusted": next(&mut state, 2) == 0,
                            "score_permille": next(&mut state, 1000), "reasons": ["made up"],
                        }));
                    }
                }
            }
            let conflicts: Conflicts =
                serde_json::from_value(json!({"pairs": pairs})).unwrap_or_else(|e| panic!("{e}"));
            let event: Event = serde_json::from_value(json!({
                "v": 1, "id": "E1", "at": 1, "kind": "course", "goal": "g",
                "items": course, "fill": false,
            }))
            .unwrap_or_else(|e| panic!("{e}"));

            let planned = |read: &[String]| {
                let items: Vec<(String, Footprint)> = all
                    .iter()
                    .filter(|(id, _)| read.contains(id))
                    .cloned()
                    .collect();
                let graph = graph_of(&ids, &items, &[], &live);
                let given: BTreeSet<&str> = read.iter().map(String::as_str).collect();
                let running: Vec<Running> = wave::running(&live);
                let params = wave::params(8, wave::verdicts(&conflicts, &given), vec![], vec![])
                    .with_course(Some(Course::new(
                        course.iter().map(|i| ItemId::new(i.as_str())).collect(),
                    )));
                shuyi_crew_plan::plan(&graph, &running, &params)
            };
            let read = to_read(&ids, std::slice::from_ref(&event), &live);
            assert!(read.len() < ids.len(), "seed {seed} leaves none unread");
            let plan = planned(&read);
            assert_eq!(plan, planned(&ids), "seed {seed}");
            ran += plan.run.len();
            speculative += plan.speculative.len();
            apart += plan
                .held
                .iter()
                .filter(|h| h.why.line.contains("apart from"))
                .count();
        }
        // The graphs are worth comparing: each outcome comes up.
        assert!(
            ran > 0 && speculative > 0 && apart > 0,
            "{ran} {speculative} {apart}"
        );
    }
}
