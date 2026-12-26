//! Addressing (ticket 3730): which runs an event of the journal reaches,
//! and why. It is computed, never chosen: a run is reached by an event
//! whose resources its claims, its predicted footprint or its intents
//! share, by a thread it takes part in, by `--to`, or by a pair event
//! (`conflict`, `cleared`, a synthesized `overlap`) that names it. A `fix`
//! event reaches every live run, and one whose claim still stands the runs
//! that start later too (ticket 0168). Pure: no I/O (the caller says which
//! claims stand), and every order is by event id, then resource, then run,
//! never a map's iteration (`docs/messages.md`).

use std::collections::{BTreeMap, BTreeSet};

use crate::store::{Event, Kind};

/// The conductor's run name: the reader with no run of its own.
pub const MAIN: &str = "main";

/// What a run's item is predicted to write: its footprint, read once by
/// the caller.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Predicted {
    /// Files (`a/b.rs`), folders (`a/b/`) and globs (`a/*/c.rs`).
    pub paths: Vec<String>,
    /// The project's resource ids.
    pub resources: BTreeSet<String>,
}

impl Predicted {
    /// Whether the footprint names `resource`: a `path:` resource by a
    /// file, a folder or a glob of its paths, any other by its id.
    pub fn covers(&self, resource: &str) -> bool {
        match resource.strip_prefix("path:") {
            Some(path) => self.paths.iter().any(|p| {
                p == path
                    || (p.ends_with('/') && path.starts_with(p.as_str()))
                    || (p.contains('*') && shuyi_crew_plan::glob_matches(p, path))
            }),
            None => self.resources.contains(resource),
        }
    }
}

/// A reader: a run (its branch, or [`MAIN`]), the event number its run
/// started at (0 for the conductor: every event it is sent), and its
/// predicted footprint.
#[derive(Debug, Clone, Copy)]
pub struct Reader<'a> {
    /// Its branch, or [`MAIN`].
    pub run: &'a str,
    /// Its item, when it has one: `--to` may name it.
    pub item: Option<&'a str>,
    /// The number of its run's `start` event: earlier events never reach
    /// it, but for the claims in `standing`.
    pub since: u64,
    /// Its item's footprint.
    pub predicted: &'a Predicted,
    /// Of its [`earlier_claims`], the ids of those whose claim still
    /// stands, read by the caller as `fix who` does.
    pub standing: &'a BTreeSet<String>,
}

/// The fix claims a run on `run`, started at the event `since`, may hear
/// though they were written before it started (ticket 0168): each check's
/// last `fix` event, when it is another run's claim. Whether the claim
/// still stands is the caller's to read. None for [`MAIN`], which is no run.
pub fn earlier_claims<'e>(events: &'e [Event], run: &str, since: u64) -> Vec<&'e Event> {
    let mut last: BTreeMap<&str, &Event> = BTreeMap::new();
    for e in events {
        if let Kind::Fix { key, .. } = &e.kind {
            last.insert(key, e);
        }
    }
    let mut claims: Vec<&Event> = last
        .into_values()
        .filter(|e| {
            run != MAIN
                && (since == 0 || number(&e.id) <= since)
                && matches!(&e.kind, Kind::Fix { owner, state, .. }
                    if state == "claimed" && owner != run)
        })
        .collect();
    claims.sort_by_key(|e| number(&e.id));
    claims
}

/// `E<n>`'s number, 0 when it isn't one.
pub fn number(id: &str) -> u64 {
    id.strip_prefix('E')
        .and_then(|n| n.parse().ok())
        .unwrap_or(0)
}

/// The resources an event is about: a `conflict`'s paths as `path:`
/// resources; none for a kind that names none.
pub fn resources_of(kind: &Kind) -> Vec<String> {
    match kind {
        Kind::Intent { resources, .. }
        | Kind::Reply { resources, .. }
        | Kind::Choice { resources, .. }
        | Kind::Note { resources, .. }
        | Kind::Claim { resources }
        | Kind::Release { resources, .. }
        | Kind::Refused { resources, .. }
        | Kind::Share { resources, .. }
        | Kind::Overlap { resources, .. } => resources.clone(),
        Kind::Conflict { paths, .. } => paths.iter().map(|p| format!("path:{p}")).collect(),
        _ => Vec::new(),
    }
}

/// The event an event answers, if it answers one: a reply's `to`, a
/// choice's or an agreement's thread, a note's `re`.
fn answers(kind: &Kind) -> Option<&str> {
    match kind {
        Kind::Reply { to, .. } => Some(to),
        Kind::Choice { thread, .. } => thread.as_deref(),
        Kind::Agree { thread, .. } => Some(thread),
        Kind::Note { re, .. } => re.as_deref(),
        Kind::Waits { to, .. } => to.as_deref(),
        _ => None,
    }
}

/// Whether `kind` is one of the messages 3730 adds, or a `claim`: what a
/// run says, which reaches the runs that share its resources.
fn spoken(kind: &Kind) -> bool {
    matches!(
        kind,
        Kind::Intent { .. }
            | Kind::Reply { .. }
            | Kind::Choice { .. }
            | Kind::Agree { .. }
            | Kind::Note { .. }
            | Kind::Claim { .. }
    )
}

/// Who wrote `e`, as a run: a message's `run` (a sub-agent's branch
/// speaks as its parent's), else the branch it was written on.
pub fn sender(e: &Event) -> &str {
    match &e.kind {
        Kind::Intent { run, .. }
        | Kind::Reply { run, .. }
        | Kind::Choice { run, .. }
        | Kind::Agree { run, .. }
        | Kind::Waits { run, .. }
        | Kind::Note { run, .. } => run,
        _ => e.branch.as_deref().unwrap_or_default(),
    }
}

/// The other run of `e`, which reaches `run` (ticket 0167): the other side
/// of a pair event, the run a hand-over took the shared piece from, else
/// its sender ([`MAIN`] when no branch wrote it).
pub fn other<'e>(e: &'e Event, run: &str) -> &'e str {
    let of_pair = |a: &'e str, b: &'e str| if a == run { b } else { a };
    let other = match &e.kind {
        Kind::Conflict { a, b, .. } | Kind::Cleared { a, b, .. } => of_pair(a, b),
        Kind::Reply {
            run: from,
            with: Some(with),
            ..
        } => of_pair(from, with),
        Kind::Choice {
            run: to,
            from: Some(from),
            ..
        } => of_pair(to, from),
        // The clone's own news, whichever branch's call wrote it.
        Kind::Landed { .. } => MAIN,
        _ => sender(e),
    };
    if other.is_empty() { MAIN } else { other }
}

/// The journal's threads and what each run said: built in one pass, in
/// event order.
#[derive(Debug, Default)]
pub struct Threads {
    /// Each event's thread root, `E<n>`.
    root: BTreeMap<String, String>,
    /// Each event's author (a run).
    author: BTreeMap<String, String>,
    /// The runs (branches) that wrote into each thread.
    took_part: BTreeMap<String, BTreeSet<String>>,
    /// The runs that asked `tell_me` in each thread.
    asked: BTreeMap<String, BTreeSet<String>>,
}

impl Threads {
    /// The threads of `events`.
    pub fn of(events: &[Event]) -> Self {
        let mut t = Self::default();
        for e in events {
            t.add(e);
        }
        t
    }

    fn add(&mut self, e: &Event) {
        let root = answers(&e.kind).map_or_else(|| e.id.clone(), |to| self.root_of(to).to_owned());
        let writer = sender(e).to_owned();
        self.author.insert(e.id.clone(), writer.clone());
        if spoken(&e.kind) {
            self.took_part
                .entry(root.clone())
                .or_default()
                .insert(writer.clone());
        }
        if let Kind::Reply { answer, .. } = &e.kind
            && answer == "tell_me"
        {
            self.asked.entry(root.clone()).or_default().insert(writer);
        }
        self.root.insert(e.id.clone(), root);
    }

    /// The root of the thread `id` is in: itself when it starts one, or
    /// when the journal doesn't have it.
    pub fn root_of<'a>(&'a self, id: &'a str) -> &'a str {
        self.root.get(id).map_or(id, String::as_str)
    }

    /// The run that wrote `id`: for a thread's root, the run that started
    /// it.
    pub fn author(&self, id: &str) -> Option<&str> {
        self.author.get(id).map(String::as_str)
    }
}

/// What a run holds and has said, up to some event.
#[derive(Debug, Default, Clone)]
struct Said {
    claims: BTreeSet<String>,
    intents: BTreeSet<String>,
}

impl Said {
    /// Whether the run holds `resource`, said it starts on it, or is
    /// predicted to write it.
    fn has(&self, resource: &String, reader: &Reader<'_>) -> bool {
        self.claims.contains(resource)
            || self.intents.contains(resource)
            || reader.predicted.covers(resource)
    }

    /// `e` applied: a claim or a release of `run`'s, or an intent of its
    /// current run (after `since`, its start): an intent of an earlier run
    /// on the same branch is that run's, while a claim may be held across.
    fn apply(&mut self, e: &Event, run: &str, since: u64) {
        match &e.kind {
            Kind::Claim { resources } if e.branch.as_deref() == Some(run) => {
                self.claims.extend(resources.iter().cloned());
            }
            Kind::Release {
                holder, resources, ..
            } if holder == run => {
                for r in resources {
                    self.claims.remove(r);
                }
            }
            Kind::Intent {
                run: r, resources, ..
            } if r == run && number(&e.id) > since => {
                self.intents.extend(resources.iter().cloned());
            }
            _ => {}
        }
    }
}

/// Why the `fix` event `e` of `owner` reaches `reader` (ticket 0168): it
/// was live then, or the claim still stands. A run with no start (`since`
/// 0) wasn't seen to be live then.
fn why_fix(e: &Event, owner: &str, reader: &Reader<'_>) -> Option<String> {
    if owner == reader.run {
        None
    } else if reader.since > 0 && number(&e.id) > reader.since {
        Some("every live run hears who fixes a check".to_owned())
    } else {
        let stands = reader.standing.contains(&e.id);
        stands.then(|| "its claim still stands".to_owned())
    }
}

/// Why `e` reaches `reader`, whose run's claims and intents before `e`
/// are `said`; `None` when it doesn't.
fn why(e: &Event, threads: &Threads, reader: &Reader<'_>, said: &Said) -> Option<String> {
    if let Kind::Fix { owner, .. } = &e.kind {
        return why_fix(e, owner, reader);
    }
    if number(&e.id) <= reader.since {
        return None;
    }
    let run = reader.run;
    let named = |to: &[String]| {
        to.iter()
            .any(|t| t == run || reader.item.is_some_and(|i| i == t))
    };
    let own = sender(e) == run;
    let root = threads.root_of(&e.id);
    match &e.kind {
        // A hand-over is the journal's, whoever wrote it: the build choice
        // reaches the new owner alone, and an agreement's move the
        // thread's runs.
        Kind::Choice {
            owner,
            from: Some(_),
            ..
        } => {
            return if let Some(owner) = owner {
                (owner == run).then(|| "named the new owner".to_owned())
            } else {
                threads
                    .took_part
                    .get(root)
                    .is_some_and(|p| p.contains(run))
                    .then(|| format!("took part in {root}"))
            };
        }
        Kind::Conflict { a, b, .. } | Kind::Cleared { a, b, .. } => {
            return (a == run || b == run).then(|| {
                let other = if a == run { b } else { a };
                format!("a side of the pair with `{other}`")
            });
        }
        // Its readers were decided when it was written (ticket 3752).
        Kind::Landed { to, .. } => {
            return to.iter().find(|r| r.run == run).map(|r| r.why.clone());
        }
        Kind::Waits { on, .. } => {
            return (!own && reader.item == Some(on.as_str()))
                .then(|| "waits for its item to land".to_owned());
        }
        Kind::Refused { holder_branch, .. } => {
            return (holder_branch == run)
                .then(|| "it holds what the claim was refused".to_owned());
        }
        Kind::Share { with, .. } => {
            return (with == run).then(|| "let in on what it shares".to_owned());
        }
        Kind::Reply {
            with: Some(with), ..
        } => {
            return (own || with == run).then(|| "one run of the overlap".to_owned());
        }
        _ if own || !spoken(&e.kind) => return None,
        _ => {}
    }
    match &e.kind {
        Kind::Note { to, .. } if named(to) => return Some("named by --to".to_owned()),
        Kind::Note { resources, .. } if resources.is_empty() => {
            return (run == MAIN)
                .then(|| "the conductor reads every note with no resources".to_owned());
        }
        Kind::Agree { owner, .. } if owner == run => {
            return Some("named the owner".to_owned());
        }
        Kind::Choice { owner: Some(o), .. } if o == run => {
            return Some("named the owner".to_owned());
        }
        Kind::Choice { .. } if threads.asked.get(root).is_some_and(|a| a.contains(run)) => {
            return Some(format!("asked to be told in {root}"));
        }
        Kind::Reply { .. } | Kind::Agree { .. } | Kind::Choice { .. } | Kind::Note { .. }
            if answers(&e.kind).is_some_and(|to| threads.author(to) == Some(run)) =>
        {
            return Some(format!(
                "answers its {}",
                answers(&e.kind).unwrap_or_default()
            ));
        }
        Kind::Reply { .. } | Kind::Agree { .. } | Kind::Choice { .. } | Kind::Note { .. }
            if root != e.id && threads.author(root) == Some(run) =>
        {
            return Some(format!("its thread {root}"));
        }
        Kind::Agree { .. } | Kind::Choice { .. }
            if threads.took_part.get(root).is_some_and(|p| p.contains(run)) =>
        {
            return Some(format!("took part in {root}"));
        }
        _ => {}
    }
    let shared: Vec<String> = resources_of(&e.kind)
        .into_iter()
        .collect::<BTreeSet<_>>()
        .into_iter()
        .filter(|r| said.has(r, reader))
        .collect();
    (!shared.is_empty()).then(|| format!("shares {}", shared.join(", ")))
}

/// The events of `events` that reach `reader`, each with why, oldest
/// first.
/// Each is judged by the threads, claims and intents as they were when it
/// was written, never by what came after it.
pub fn addressed<'e>(events: &'e [Event], reader: &Reader<'_>) -> Vec<(&'e Event, String)> {
    let mut threads = Threads::default();
    let mut said = Said::default();
    let mut out = Vec::new();
    for e in events {
        threads.add(e);
        if let Some(why) = why(e, &threads, reader, &said) {
            out.push((e, why));
        }
        said.apply(e, reader.run, reader.since);
        // A wait on an item is over once it landed (ticket 3752).
        if let Kind::Landed { item, .. } = &e.kind {
            out.retain(|(w, _)| !matches!(&w.kind, Kind::Waits { on, .. } if on == item));
        }
    }
    out
}

/// Which of `resources` `reader` holds, said it starts on or is predicted
/// to write, after `events`.
pub fn shares(events: &[Event], reader: &Reader<'_>, resources: &BTreeSet<String>) -> Vec<String> {
    let mut said = Said::default();
    for e in events {
        said.apply(e, reader.run, reader.since);
    }
    resources
        .iter()
        .filter(|r| said.has(r, reader))
        .cloned()
        .collect()
}

/// Why a new event `e`, not yet journaled, would reach `reader`, given
/// the journal `events` before it.
pub fn reaches(events: &[Event], e: &Event, reader: &Reader<'_>) -> Option<String> {
    let mut threads = Threads::of(events);
    threads.add(e);
    let mut said = Said::default();
    for old in events {
        said.apply(old, reader.run, reader.since);
    }
    why(e, &threads, reader, &said)
}

/// A concern that holds a commit (ticket 3730): its event, its sender,
/// and the resources of the commit it is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holding {
    /// The concern, `E<n>`.
    pub concern: String,
    /// Its sender: a branch.
    pub from: String,
    /// The commit's resources it is about.
    pub resources: Vec<String>,
}

/// The concerns that reach `reader` on one of `writes`, with no `ack`
/// of the concern nor `agree` of its thread from the reader after it:
/// what holds its commit. Only a concern holds one.
pub fn holding(events: &[Event], reader: &Reader<'_>, writes: &[String]) -> Vec<Holding> {
    let threads = Threads::of(events);
    let answered = |concern: &Event| {
        let root = threads.root_of(&concern.id);
        events.iter().any(|e| {
            number(&e.id) > number(&concern.id)
                && sender(e) == reader.run
                && match &e.kind {
                    Kind::Reply { to, answer, .. } => answer == "ack" && *to == concern.id,
                    Kind::Agree { thread, .. } => threads.root_of(thread) == root,
                    _ => false,
                }
        })
    };
    addressed(events, reader)
        .into_iter()
        .filter_map(|(e, _)| match &e.kind {
            Kind::Reply {
                answer, resources, ..
            } if answer == "concern" => {
                let on: Vec<String> = resources
                    .iter()
                    .filter(|r| writes.contains(r))
                    .cloned()
                    .collect();
                (!on.is_empty() && !answered(e)).then(|| Holding {
                    concern: e.id.clone(),
                    from: sender(e).to_owned(),
                    resources: on,
                })
            }
            _ => None,
        })
        .collect()
}

/// A synthesized overlap's pair key: the two branches, ordered, and the
/// resource.
fn pair_key(a: &str, b: &str, resource: &str) -> (String, String, String) {
    let (x, y) = if a <= b { (a, b) } else { (b, a) };
    (x.to_owned(), y.to_owned(), resource.to_owned())
}

/// Whether `events` already hold a synthesized overlap of `a` and `b`
/// on `resource`: it is written once a pair and resource.
pub fn overlap_written(events: &[Event], a: &str, b: &str, resource: &str) -> bool {
    let want = pair_key(a, b, resource);
    events.iter().any(|e| match &e.kind {
        Kind::Reply {
            run,
            with: Some(with),
            resources,
            ..
        } => resources.iter().any(|r| pair_key(run, with, r) == want),
        _ => false,
    })
}

/// An open agreement's hand-over (ticket 3730): its thread, the owner let
/// go of, and the live non-owner whose `agree` came first, which builds
/// the shared piece now; and the other live non-owners, whose agreements
/// move to it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandOver {
    /// The thread, `E<n>`.
    pub thread: String,
    /// The owner before.
    pub from: String,
    /// The new owner.
    pub to: String,
    /// The other non-owners.
    pub others: Vec<String>,
}

/// The hand-overs `events` call for and haven't had: per thread with an
/// `agree`, the owner (the first agreement's, or the last hand-over's)
/// whose claims were let go of (a `release` of its branch after it became
/// the owner) while its item isn't `done`; the new owner is the `live`
/// non-owner whose agreement on the thread came first.
pub fn hand_overs(
    events: &[Event],
    live: &BTreeSet<String>,
    done: impl Fn(&str) -> bool,
) -> Vec<HandOver> {
    let threads = Threads::of(events);
    // Per thread: its owner, since which event, and its non-owners in
    // the order they agreed.
    let mut agreements: BTreeMap<u64, (String, u64, Vec<String>)> = BTreeMap::new();
    for e in events {
        let n = number(&e.id);
        match &e.kind {
            Kind::Agree {
                thread, owner, run, ..
            } => {
                let root = number(threads.root_of(thread));
                let entry = agreements
                    .entry(root)
                    .or_insert_with(|| (owner.clone(), n, Vec::new()));
                if run != &entry.0 && !entry.2.contains(run) {
                    entry.2.push(run.clone());
                }
            }
            Kind::Choice {
                thread: Some(thread),
                owner: Some(owner),
                ..
            } => {
                if let Some(entry) = agreements.get_mut(&number(threads.root_of(thread))) {
                    entry.0.clone_from(owner);
                    entry.1 = n;
                    entry.2.retain(|r| r != owner);
                }
            }
            _ => {}
        }
    }
    let mut out = Vec::new();
    for (root, (owner, since, members)) in agreements {
        let let_go = events.iter().any(|e| {
            number(&e.id) > since
                && matches!(&e.kind, Kind::Release { holder, .. } if *holder == owner)
        });
        if !let_go || done(&owner) {
            continue;
        }
        let mut alive = members.into_iter().filter(|m| live.contains(m));
        if let Some(to) = alive.next() {
            out.push(HandOver {
                thread: format!("E{root}"),
                from: owner,
                to,
                others: alive.collect(),
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ev(n: u64, branch: &str, kind: Kind) -> Event {
        Event {
            v: 1,
            id: format!("E{n}"),
            at: n,
            branch: Some(branch.to_owned()),
            head: None,
            kind,
        }
    }

    fn intent(run: &str, resources: &[&str]) -> Kind {
        Kind::Intent {
            run: run.to_owned(),
            resources: resources.iter().map(|r| (*r).to_owned()).collect(),
            paths: vec![],
            why: "w".to_owned(),
        }
    }

    fn reply(to: &str, run: &str, answer: &str, resources: &[&str]) -> Kind {
        Kind::Reply {
            to: to.to_owned(),
            run: run.to_owned(),
            answer: answer.to_owned(),
            resources: resources.iter().map(|r| (*r).to_owned()).collect(),
            why: "w".to_owned(),
            with: None,
            with_item: None,
        }
    }

    fn predicted(paths: &[&str], resources: &[&str]) -> Predicted {
        Predicted {
            paths: paths.iter().map(|p| (*p).to_owned()).collect(),
            resources: resources.iter().map(|r| (*r).to_owned()).collect(),
        }
    }

    fn reader<'a>(run: &'a str, p: &'a Predicted) -> Reader<'a> {
        Reader {
            run,
            item: None,
            since: 0,
            predicted: p,
            standing: &NONE,
        }
    }

    static NONE: BTreeSet<String> = BTreeSet::new();

    fn fix(n: u64, owner: &str, key: &str, state: &str) -> Event {
        let kind = Kind::Fix {
            key: key.to_owned(),
            check: key.to_owned(),
            owner: owner.to_owned(),
            state: state.to_owned(),
        };
        ev(n, owner, kind)
    }

    /// Ticket 0168.
    #[test]
    fn a_fix_reaches_every_live_run_and_a_later_one_only_while_its_claim_stands() {
        let none = Predicted::default();
        let mut events = vec![fix(2, "a", "x", "claimed"), fix(3, "a", "y", "claimed")];
        let live = Reader {
            since: 1,
            ..reader("b", &none)
        };
        assert_eq!(ids(&addressed(&events, &live)), ["E2", "E3"]);
        // Never its own, nor the conductor's.
        let own = Reader {
            since: 1,
            ..reader("a", &none)
        };
        let nothing = Vec::<String>::new();
        assert_eq!(ids(&addressed(&events, &own)), nothing);
        assert_eq!(ids(&addressed(&events, &reader(MAIN, &none))), nothing);
        assert_eq!(earlier_claims(&events, "a", 9).len(), 0);
        assert_eq!(earlier_claims(&events, MAIN, 0).len(), 0);

        // A run started afterwards: only the claims the caller says stand.
        let earlier = |events: &[Event]| -> Vec<String> {
            let found = earlier_claims(events, "c", 9);
            found.into_iter().map(|e| e.id.clone()).collect()
        };
        assert_eq!(earlier(&events), ["E2", "E3"]);
        let standing: BTreeSet<String> = ["E3".to_owned()].into();
        let late = Reader {
            since: 9,
            standing: &standing,
            ..reader("c", &none)
        };
        assert_eq!(ids(&addressed(&events, &late)), ["E3"]);

        // Renewed, a check's last claim alone; released or given up, none.
        events.push(fix(4, "a", "x", "claimed"));
        assert_eq!(earlier(&events), ["E3", "E4"]);
        events.push(fix(5, "a", "x", "released"));
        events.push(fix(6, "a", "y", "gave-up"));
        assert_eq!(earlier(&events), nothing);
        // The live run hears those too.
        assert_eq!(
            ids(&addressed(&events, &live)),
            ["E2", "E3", "E4", "E5", "E6"]
        );
        // One that started after a claim hears its release.
        let between = Reader {
            since: 4,
            ..reader("c", &none)
        };
        assert_eq!(ids(&addressed(&events, &between)), ["E5", "E6"]);
    }

    fn ids(found: &[(&Event, String)]) -> Vec<String> {
        found.iter().map(|(e, _)| e.id.clone()).collect()
    }

    #[test]
    fn an_intent_reaches_by_footprint_claims_and_intents_and_never_a_stranger() {
        let none = Predicted::default();
        let fp = predicted(&["src/"], &[]);
        let events = vec![
            ev(
                1,
                "b",
                Kind::Claim {
                    resources: vec!["registry:x".to_owned()],
                },
            ),
            ev(2, "c", intent("c", &["path:docs/a.md"])),
            ev(
                3,
                "a",
                intent("a", &["path:src/a.rs", "registry:x", "path:docs/a.md"]),
            ),
        ];
        let b = addressed(&events, &reader("b", &fp));
        assert_eq!(ids(&b), ["E3"]);
        assert_eq!(b[0].1, "shares path:src/a.rs, registry:x");
        let c = addressed(&events, &reader("c", &none));
        assert_eq!(c[0].1, "shares path:docs/a.md");
        assert_eq!(
            ids(&addressed(&events, &reader("d", &none))),
            Vec::<String>::new()
        );
        // Its own events never reach a run.
        assert_eq!(
            ids(&addressed(&events, &reader("a", &fp))),
            Vec::<String>::new()
        );
    }

    #[test]
    fn an_event_before_the_readers_start_and_a_released_claim_reach_nothing() {
        let none = Predicted::default();
        let events = vec![
            ev(
                1,
                "b",
                Kind::Claim {
                    resources: vec!["path:x".to_owned()],
                },
            ),
            ev(
                2,
                "b",
                Kind::Release {
                    holder: "b".to_owned(),
                    resources: vec!["path:x".to_owned()],
                    why: "released".to_owned(),
                },
            ),
            ev(3, "a", intent("a", &["path:x"])),
            ev(4, "a", intent("a", &["path:y"])),
        ];
        assert_eq!(
            ids(&addressed(&events, &reader("b", &none))),
            Vec::<String>::new()
        );
        let late = Reader {
            since: 4,
            ..reader("b", &none)
        };
        assert_eq!(ids(&addressed(&events, &late)), Vec::<String>::new());
    }

    #[test]
    fn replies_reach_the_threads_author_and_choices_those_who_asked() {
        let none = Predicted::default();
        let events = vec![
            ev(1, "a", intent("a", &["path:x"])),
            ev(2, "b", reply("E1", "b", "tell_me", &["path:x"])),
            ev(
                3,
                "a",
                Kind::Choice {
                    run: "a".to_owned(),
                    resources: vec![],
                    what: "w".to_owned(),
                    thread: Some("E1".to_owned()),
                    owner: None,
                    from: None,
                },
            ),
        ];
        assert_eq!(ids(&addressed(&events, &reader("a", &none))), ["E2"]);
        let b = addressed(&events, &reader("b", &none));
        // The intent reached b by nothing it held or said then.
        assert_eq!(ids(&b), ["E3"]);
        assert_eq!(b[0].1, "asked to be told in E1");
    }

    #[test]
    fn a_note_without_resources_reaches_its_to_and_the_conductor_only() {
        let none = Predicted::default();
        let posted = |to: &[&str]| Kind::Note {
            run: "a".to_owned(),
            resources: vec![],
            re: None,
            tags: vec!["progress".to_owned()],
            to: to.iter().map(|t| (*t).to_owned()).collect(),
            text: "w".to_owned(),
        };
        let events = vec![ev(1, "a", posted(&[])), ev(2, "a", posted(&["0002"]))];
        assert_eq!(ids(&addressed(&events, &reader(MAIN, &none))), ["E1", "E2"]);
        let b = Reader {
            item: Some("0002"),
            ..reader("b", &none)
        };
        assert_eq!(ids(&addressed(&events, &b)), ["E2"]);
        assert_eq!(
            ids(&addressed(&events, &reader("c", &none))),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_pair_event_reaches_its_two_runs() {
        let none = Predicted::default();
        let events = vec![
            ev(
                1,
                "watcher",
                Kind::Conflict {
                    a: "a".to_owned(),
                    b: "b".to_owned(),
                    paths: vec!["x".to_owned()],
                    mechanical: vec![],
                    pr: None,
                },
            ),
            ev(
                2,
                "a",
                Kind::Reply {
                    to: "E1".to_owned(),
                    run: "a".to_owned(),
                    answer: "overlap".to_owned(),
                    resources: vec!["path:x".to_owned()],
                    why: "w".to_owned(),
                    with: Some("b".to_owned()),
                    with_item: None,
                },
            ),
        ];
        assert_eq!(ids(&addressed(&events, &reader("a", &none))), ["E1", "E2"]);
        assert_eq!(ids(&addressed(&events, &reader("b", &none))), ["E1", "E2"]);
        assert_eq!(
            ids(&addressed(&events, &reader("c", &none))),
            Vec::<String>::new()
        );
        assert!(overlap_written(&events, "b", "a", "path:x"));
        assert!(!overlap_written(&events, "b", "a", "path:y"));
    }

    #[test]
    fn a_concern_holds_until_acked_and_only_on_its_resources() {
        let none = Predicted::default();
        let mut events = vec![
            ev(1, "a", intent("a", &["path:x", "path:y"])),
            ev(2, "b", reply("E1", "b", "concern", &["path:x"])),
            ev(3, "b", reply("E1", "b", "overlap", &["path:y"])),
        ];
        let a = reader("a", &none);
        let held = holding(&events, &a, &["path:x".to_owned()]);
        assert_eq!(
            held,
            [Holding {
                concern: "E2".to_owned(),
                from: "b".to_owned(),
                resources: vec!["path:x".to_owned()],
            }]
        );
        // An overlap holds nothing, nor a concern on another resource.
        assert_eq!(
            holding(&events, &a, &["path:y".to_owned()]),
            Vec::<Holding>::new()
        );
        events.push(ev(4, "a", reply("E2", "a", "ack", &["path:x"])));
        assert_eq!(
            holding(&events, &a, &["path:x".to_owned()]),
            Vec::<Holding>::new()
        );
    }

    #[test]
    fn the_first_live_agreer_takes_over_and_a_done_owner_hands_nothing() {
        let agree = |run: &str| Kind::Agree {
            thread: "E1".to_owned(),
            owner: "o".to_owned(),
            shape: "w".to_owned(),
            run: run.to_owned(),
        };
        let events = vec![
            ev(1, "o", intent("o", &["path:x"])),
            ev(2, "b", agree("b")),
            ev(3, "c", agree("c")),
            ev(
                4,
                "o",
                Kind::Release {
                    holder: "o".to_owned(),
                    resources: vec!["path:x".to_owned()],
                    why: "gone".to_owned(),
                },
            ),
        ];
        let live: BTreeSet<String> = ["b", "c"].map(str::to_owned).into();
        assert_eq!(
            hand_overs(&events, &live, |_| false),
            [HandOver {
                thread: "E1".to_owned(),
                from: "o".to_owned(),
                to: "b".to_owned(),
                others: vec!["c".to_owned()],
            }]
        );
        assert_eq!(
            hand_overs(&events, &live, |o| o == "o"),
            Vec::<HandOver>::new()
        );
        // A hand-over written moves the ownership: nothing more is due.
        let mut handed = events.clone();
        handed.push(ev(
            5,
            "b",
            Kind::Choice {
                run: "b".to_owned(),
                resources: vec![],
                what: "w".to_owned(),
                thread: Some("E1".to_owned()),
                owner: Some("b".to_owned()),
                from: Some("o".to_owned()),
            },
        ));
        assert_eq!(
            hand_overs(&handed, &live, |_| false),
            Vec::<HandOver>::new()
        );
        // Only a live non-owner takes over.
        let only_c: BTreeSet<String> = ["c"].map(str::to_owned).into();
        assert_eq!(hand_overs(&events, &only_c, |_| false)[0].to, "c");
    }

    // CodeRabbit on PR #137: an intent of an earlier run on the branch,
    // a reply to a reply, a thread joined later and a sub-agent's ack.
    #[test]
    fn addressing_reads_each_event_as_the_journal_was_then() {
        let none = Predicted::default();
        // An earlier run's intent on branch b reaches nothing of b's next.
        let events = vec![
            ev(1, "b", intent("b", &["path:x"])),
            ev(2, "a", intent("a", &["path:x"])),
        ];
        let later = Reader {
            since: 1,
            ..reader("b", &none)
        };
        assert_eq!(ids(&addressed(&events, &later)), Vec::<String>::new());
        assert_eq!(ids(&addressed(&events, &reader("b", &none))), ["E2"]);
        // A concern on B's reply reaches B, who didn't start the thread.
        let events = vec![
            ev(1, "a", intent("a", &["path:x"])),
            ev(2, "b", reply("E1", "b", "overlap", &["path:x"])),
            ev(3, "c", reply("E2", "c", "concern", &["path:x"])),
        ];
        let b = addressed(&events, &reader("b", &none));
        assert_eq!(ids(&b), ["E3"]);
        assert_eq!(b[0].1, "answers its E2");
        // A choice written before b asked to be told doesn't reach b.
        let choice = |n: u64| {
            ev(
                n,
                "a",
                Kind::Choice {
                    run: "a".to_owned(),
                    resources: vec![],
                    what: "w".to_owned(),
                    thread: Some("E1".to_owned()),
                    owner: None,
                    from: None,
                },
            )
        };
        let events = vec![
            ev(1, "a", intent("a", &["path:x"])),
            choice(2),
            ev(3, "b", reply("E1", "b", "tell_me", &["path:x"])),
            choice(4),
        ];
        assert_eq!(ids(&addressed(&events, &reader("b", &none))), ["E4"]);
        // A sub-agent's ack, written on its own branch as its parent's run,
        // answers the parent's concern.
        let events = vec![
            ev(1, "p", intent("p", &["path:x"])),
            ev(2, "b", reply("E1", "b", "concern", &["path:x"])),
            ev(3, "p-child", reply("E2", "p", "ack", &["path:x"])),
        ];
        let p = reader("p", &none);
        assert_eq!(
            holding(&events, &p, &["path:x".to_owned()]),
            Vec::<Holding>::new()
        );
        // A concern a sub-agent raised names its parent's run as sender.
        let events = vec![
            ev(1, "p", intent("p", &["path:x"])),
            ev(2, "b-child", reply("E1", "b", "concern", &["path:x"])),
        ];
        let held = holding(&events, &p, &["path:x".to_owned()]);
        assert_eq!(held.len(), 1, "{held:?}");
        assert_eq!(held[0].from, "b");
    }

    #[test]
    fn a_footprint_covers_files_folders_globs_and_resources() {
        let fp = predicted(&["a.rs", "docs/", "src/*/mod.rs"], &["rules"]);
        assert!(fp.covers("path:a.rs"));
        assert!(fp.covers("path:docs/x/y.md"));
        assert!(fp.covers("path:src/k/mod.rs"));
        assert!(!fp.covers("path:src/k/lib.rs"));
        assert!(fp.covers("rules"));
        assert!(!fp.covers("registry:x"));
    }
}
