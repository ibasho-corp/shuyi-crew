//! A run of this clone whose pull request merged holds no slot (ticket
//! 0183). Before `course`, `step`, `status` and `plan` count what runs,
//! [`close`] reads which of this clone's open starts' branches has a pull
//! request merged with the branch's local tip in it, and journals a `finish
//! landed` for each, whoever started it: a run another session started,
//! before or off the course, never given its own `finish`, would else take
//! a slot of the cap, show in `status`'s runs and pair with every new run
//! for `conflict` and `overlap` for good.
//!
//! The read is the project's `land.pr_state` for each branch where its
//! `shuyi-crew.ron` names one, else one read of [`crate::github`] for all
//! of them where `origin` is on GitHub ([`crate::pull`], ticket 0254), the
//! looks of `land.pr_state` sharing one network deadline and `gh`'s read
//! having its own; none runs under the store's
//! lock, which is held only to write the `finish` lines. A read that fails
//! is one note, and the count is what it was.
//!
//! A run is closed only on proof that what merged has its tip: a branch
//! with commits past its merged tip, pushed or not, is still work, and
//! stays a run. `land.pr_state` answers one word, no commit, so its
//! `merged` counts only where the tip is on the main it lands on, or
//! `gh`'s list has a merged head with it (a squash).
//!
//! The merged head has it where it is that commit or descends from it
//! (ticket 0307, [`Had`]): GitHub's *Update branch* adds a merge of main the
//! local branch never gets. A run that only just started is behind nearly any
//! merge of its branch, so an older tip counts only for one that made a
//! commit or waits for its merge. Where git can't tell, the run is neither
//! closed nor offered, and a note says why: an idle one that said nothing of a
//! wait is journaled as one that waits for its merge ([`hold`]).
//!
//! And only by a merge made after the run started (ticket 0215): a ticket is
//! often worked on the branch that first carried it, whose pull request
//! merged before, at the tip the run starts at. `gh`'s list gives a merge's
//! time; for `land.pr_state` it is read from git ([`came_in`]). Where the
//! time can't be told, the run stays a run, with a note naming the command
//! that closes it by hand.
//!
//! The same read says which run waits for a merge that won't come (ticket
//! 0195): its pull request closed unmerged, or merged without its tip. Such
//! a run has work again, and the plan offers it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, Instant};

use shuyi_crew::deadline;
use shuyi_crew::fix::{PrState, pr_word};
use shuyi_crew_plan::Target;

use crate::config::Config;
use crate::course::target_main;
use crate::fix_cmd::plain_branch;
use crate::github::{Depth, Sought};
use crate::land::{Brought, brought};
use crate::pull::Reader;
use crate::run::ProjectCommand;
use crate::store::{
    Event, FinishBy, Kind, Outcome, Store, Waits, Writer, idle, open_starts, start_item, waits,
};
use crate::{git, github};

/// An open start of this clone, with its branch's local tip.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Run {
    start: String,
    item: String,
    branch: String,
    tip: String,
    /// When it started, in seconds since the Unix epoch: its first start's
    /// time, where an old journal holds several.
    at: u64,
    /// The commit it started at, when its start says.
    from: Option<String>,
    /// It only waits for its pull request's merge (ticket 0195).
    waits: bool,
    /// No session is on it: the plan offers it, unless it waits.
    idle: bool,
    /// Its start was closed with another outcome before the merge (ticket
    /// 0134), as the watcher found it: its landing is journaled all the same.
    late: bool,
}

/// A merged or closed pull request as `gh` lists it: its head's branch, its
/// URL and its head's commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EndedPr {
    /// The head's branch.
    pub branch: String,
    /// Its URL, or `#<number>`.
    pub url: String,
    /// The head's commit when it ended.
    pub oid: String,
    /// Whether it merged.
    pub merged: bool,
    /// When it merged, in seconds since the Unix epoch, when known.
    pub merged_at: Option<u64>,
    /// The commit it merged as, when known.
    pub commit: Option<String>,
    /// The branch it was to merge into.
    pub base: String,
}

impl Run {
    /// Whether its tip is a commit it made: one still at the commit it
    /// started at has that of another, whose merge says nothing of it.
    fn made(&self) -> bool {
        self.from.as_ref().is_some_and(|from| *from != self.tip)
    }

    /// Whether it has done something a merge can have: a tip that is only
    /// older than what merged says nothing of one that just started.
    fn worked(&self) -> bool {
        self.made() || self.waits
    }

    /// What its pull request is found by: its tip too, once it made one.
    fn sought(&self) -> Sought<'_> {
        Sought {
            branch: &self.branch,
            number: None,
            open: None,
            unread: false,
            tip: self.made().then_some(self.tip.as_str()),
        }
    }
}

/// The branches runs of this clone were ever on: a pull request of one is
/// that run's, never another's that has its tip.
pub fn branches_of_runs(events: &[Event]) -> BTreeSet<&str> {
    events
        .iter()
        .filter(|e| matches!(e.kind, Kind::Start { .. }))
        .filter_map(|e| e.branch.as_deref())
        .collect()
}

impl EndedPr {
    /// Whether it merged before `run` started, so it isn't its work. A
    /// merge in the start's own second is after it: the journal's times are
    /// whole seconds.
    fn before(&self, run: &Run) -> bool {
        self.merged && self.merged_at.is_some_and(|at| at < run.at)
    }

    /// Whether it is of `run`'s branch, and no merge from before it started.
    fn of(&self, run: &Run) -> bool {
        self.branch == run.branch && !self.before(run)
    }
}

/// What the head of a pull request that ended has of a run's work, its
/// branch's local tip.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Had {
    /// All of it: the head is the tip, or descends from it.
    All,
    /// Not all: the branch has a commit here that the head lacks.
    Less,
    /// It can't be read, with why.
    Unread(String),
}

/// [`Had`] of each run and each pull request it hangs on, by the run's start
/// and the head: read before the runs are sorted, which asks git nothing.
#[derive(Debug, Default)]
struct Hads(BTreeMap<(String, String), Had>);

impl Hads {
    /// Reads, by `end`, those the landing or the wait of one of `runs` hangs
    /// on. A head this clone lacks is fetched, after the others were read, so
    /// a fetch that hangs or fails keeps none of them from its answer.
    fn read(root: &Path, runs: &[Run], read: &Listed, main: &str, end: Instant) -> Self {
        let mut pairs: Vec<(&Run, &EndedPr)> = Vec::new();
        for run in runs.iter().filter(|run| run.worked()) {
            let own = || read.ended.iter().filter(|pr| pr.of(run));
            // Its very tip merged: nothing hangs on another.
            if own().any(|pr| {
                pr.merged && pr.oid == run.tip && pr.base == main && pr.merged_at.is_some()
            }) {
                continue;
            }
            // What closed ends only a wait, and none with one still open.
            let waits = run.waits && !read.open.contains(&run.branch);
            pairs.extend(
                own()
                    .filter(|pr| pr.oid != run.tip && (pr.merged || waits))
                    .map(|pr| (run, pr)),
            );
        }
        let _by = deadline::share(end);
        pairs.sort_by_cached_key(|(_, pr)| commit(root, &pr.oid).is_none());
        Self(
            pairs
                .into_iter()
                .map(|(run, pr)| {
                    let had = match brought(root, &run.tip, &pr.oid) {
                        Brought::In => Had::All,
                        Brought::Earlier | Brought::Apart => Had::Less,
                        // Its seconds differ each time, and a watcher says
                        // a note once.
                        Brought::Unread(why) if deadline::is_timed_out(&why) => {
                            Had::Unread("git ran out of time".to_owned())
                        }
                        Brought::Unread(why) => Had::Unread(crate::prose::short(&why, 300)),
                    };
                    ((run.start.clone(), pr.oid.clone()), had)
                })
                .collect(),
        )
    }

    /// What `pr`'s head has of `run`'s work. One never asked for is of a run
    /// that did nothing yet, or hangs on nothing.
    fn of(&self, run: &Run, pr: &EndedPr) -> &Had {
        if pr.oid == run.tip {
            return &Had::All;
        }
        self.0
            .get(&(run.start.clone(), pr.oid.clone()))
            .unwrap_or(&Had::Less)
    }

    /// Whether `pr` is `run`'s branch's, merged with the branch's local tip.
    fn merged(&self, run: &Run, pr: &EndedPr) -> bool {
        pr.merged && pr.branch == run.branch && *self.of(run, pr) == Had::All
    }
}

/// `value`, a time as `gh` writes it, in seconds since the Unix epoch.
pub fn seconds(value: &serde_json::Value) -> Option<u64> {
    shuyi_crew::usage::epoch_seconds(&value.to_string())
}

/// How a commit came into a main.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameIn {
    /// By a merge commit made at this time, in seconds since the epoch.
    Merged(u64),
    /// It is on main's own line (its first parents): main's own commit, or
    /// a branch main was fast-forwarded to. Git keeps no time for that.
    OwnLine,
    /// It isn't in main, or git can't say.
    Not,
}

impl CameIn {
    /// Whether a merge brought it in before `time`.
    pub fn before(self, time: u64) -> bool {
        matches!(self, Self::Merged(at) if at < time)
    }
}

/// How `commit` came into `main`: by the first commit of main's own line
/// that holds it.
pub fn came_in(root: &Path, commit: &str, main: &str) -> CameIn {
    brought_in(root, commit, main).0
}

/// [`came_in`], and the commit of main's own line that brought it in, when
/// one did.
fn brought_in(root: &Path, commit: &str, main: &str) -> (CameIn, Option<String>) {
    let inside = git::run(root, &["merge-base", "--is-ancestor", commit, main])
        .is_ok_and(|out| out.status.success());
    if !inside {
        return (CameIn::Not, None);
    }
    let since = format!("{commit}..{main}");
    let (Ok(line), Ok(holding)) = (
        git::text(
            root,
            &["log", "--first-parent", "--format=%H %ct %P", &since],
        ),
        git::text(root, &["rev-list", "--ancestry-path", &since]),
    ) else {
        return (CameIn::Not, None);
    };
    let holding: BTreeSet<&str> = holding.lines().map(str::trim).collect();
    // The oldest is last.
    let first = line.lines().rev().find_map(|l| {
        let mut words = l.split_whitespace();
        let (id, at, parent) = (words.next()?, words.next()?, words.next());
        holding.contains(id).then_some((id, at, parent))
    });
    match first {
        None => (CameIn::OwnLine, None),
        Some((_, _, Some(parent))) if parent == commit => (CameIn::OwnLine, None),
        Some((id, at, _)) => (
            at.parse().map_or(CameIn::Not, CameIn::Merged),
            Some(id.to_owned()),
        ),
    }
}

/// What [`close`] read.
#[derive(Debug, Default)]
pub struct Read {
    /// The notes to say.
    pub notes: Vec<String>,
    /// The starts whose wait for a merge is over with their work not in.
    pub over: BTreeSet<String>,
    /// Whether a run was closed as landed.
    closed: bool,
}

/// The runs found, each with what to say of it, and the reads that failed.
#[derive(Debug, Default)]
struct Found {
    /// Those whose tip merged, with their `finish`'s `why`.
    merged: Vec<(Run, String)>,
    /// Those that wait for a merge that won't come, with why.
    over: Vec<(Run, String)>,
    /// Those whose branch's pull request merged, with why it can't be told
    /// whether that was before they started.
    untold: Vec<(Run, &'static str)>,
    /// Those whose tip merged into another branch than the main they land
    /// on, with what to say of it.
    elsewhere: Vec<(Run, String)>,
    /// Those whose pull request ended, with why it can't be told whether
    /// with their work, and what closes the run.
    unread: Vec<(Run, String)>,
    failed: Vec<String>,
}

impl Found {
    /// Whether `run` is told apart already.
    fn has(&self, run: &Run) -> bool {
        let said = [&self.merged, &self.over, &self.elsewhere, &self.unread];
        said.into_iter().flatten().any(|(r, _)| r == run)
            || self.untold.iter().any(|(r, _)| r == run)
    }
}

/// Closes each open start of this clone whose pull request merged with its
/// branch's local tip in it with a `finish landed`, and returns the notes to
/// say: one per run closed, one per run whose wait for its merge is over
/// unmerged (its start is in `over`, for [`crate::plan::wave`]), one per run
/// whose merge may be older than it or lack its work, and one for a read that
/// failed. A project that doesn't land by pull request has none
/// to read.
pub fn close(root: &Path, config: &Config) -> Read {
    close_with(root, config, &[])
}

/// A closed start whose pull request was seen merged, and its branch's tip
/// then: a tip moved since, or a later run on the branch, is another's.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Late {
    pub start: String,
    pub tip: String,
}

/// Whether a run started on `start`'s branch after it.
fn replaced(events: &[crate::store::Event], start: &str) -> bool {
    let Some(at) = events.iter().position(|e| e.id == start) else {
        return true;
    };
    events[at + 1..]
        .iter()
        .any(|e| matches!(e.kind, Kind::Start { .. }) && e.branch == events[at].branch)
}

/// [`close`], and the same for the runs of the starts `late`, closed before
/// with another outcome (ticket 0134): the watcher saw their pull request
/// merge.
pub fn close_with(root: &Path, config: &Config, late: &[Late]) -> Read {
    let read = close_runs(root, config, late);
    // Now what landed is told to the runs that wait on it (ticket 3752):
    // whole, so with nothing closed it is left to the next look where
    // something waits to be told (ticket 0255).
    if read.closed || !deadline::is_shared() {
        let _own = deadline::alone();
        crate::landed::sweep(root, config);
    }
    read
}

/// Whether `run`'s tip is the work of another run, to whose branch its own
/// was moved: the journal had that commit first on the other's.
fn anothers(events: &[Event], run: &Run) -> bool {
    let first = events
        .iter()
        .find(|e| e.head.as_ref() == Some(&run.tip))
        .and_then(|e| e.branch.as_deref());
    first.is_some_and(|b| b != run.branch && branches_of_runs(events).contains(b))
}

/// [`close_with`] by git alone, where `gh` can't be asked (ticket 0255):
/// each run whose tip, one it made, a merge commit made since it started
/// brought into the main it lands on, as last fetched. A squash, or a branch the main was
/// fast-forwarded to, proves nothing here.
pub fn close_by_git(root: &Path, config: &Config, store: &Store, late: &[Late]) -> Vec<String> {
    let events = match store.events() {
        Ok(events) => events,
        Err(e) => return vec![unread(&e)],
    };
    let runs = runs(root, &events, late);
    let main = target_main(config);
    let merged: Vec<(Run, String)> = runs
        .into_iter()
        .filter(|run| run.made() && !anothers(&events, run))
        .filter_map(|run| {
            let (CameIn::Merged(at), commit) = brought_in(root, &run.tip, &main) else {
                return None;
            };
            let name = run.branch.get(..200).unwrap_or(&run.branch);
            let why = why(&format!("of `{name}`"), &run.tip, commit.as_deref());
            (at >= run.at).then_some((run, why))
        })
        .collect();
    if merged.is_empty() {
        return Vec::new();
    }
    let _own = deadline::alone();
    let notes = finish(root, store, &merged);
    crate::landed::sweep(root, config);
    notes
}

fn close_runs(root: &Path, config: &Config, late: &[Late]) -> Read {
    let failed = |e: &str| Read {
        notes: vec![unread(e)],
        ..Read::default()
    };
    if config.land.to != Target::PullRequest {
        return Read::default();
    }
    let store = match Store::open(root) {
        Ok(store) => store,
        Err(e) => return failed(&e),
    };
    let events = match store.events() {
        Ok(events) => events,
        Err(e) => return failed(&e),
    };
    let runs = runs(root, &events, late);
    let taken = branches_of_runs(&events);
    if runs.is_empty() {
        return Read::default();
    }
    let reader = Reader::of(root, config);
    let found = match &reader {
        Reader::Command(_) => by_pr_state(root, config, &reader, &runs, &taken),
        Reader::GitHub(repo) => {
            let end = network_end();
            let main = &config.land.main;
            let read = by_github(root, repo, &sought(&runs), &taken, end);
            let hads = Hads::read(root, &runs, &read, main, end);
            listed(&runs, &read, &hads, main)
        }
        Reader::Nobody => return Read::default(),
    };
    let mut read = Read::default();
    match found.failed.as_slice() {
        [] => {}
        [only] => read.notes.push(unread(only)),
        [first, rest @ ..] => read
            .notes
            .push(unread(&format!("{first}; and {} more", rest.len()))),
    }
    if !found.merged.is_empty() {
        read.closed = true;
        let _own = deadline::alone();
        read.notes.extend(finish(root, &store, &found.merged));
    }
    for (run, why) in found.over {
        read.notes.push(format!(
            "{}'s run {} waits for a merge that won't come: {why}; it is offered again",
            run.item, run.start
        ));
        read.over.insert(run.start);
    }
    for (run, why) in found.untold {
        read.notes.push(format!(
            "a pull request of `{}` merged, but whether after {}'s run {} started can't be told \
             ({why}): it counts as running. If its work is in, `shuyi-crew journal finish {} \
             landed --start {}` closes it",
            run.branch, run.item, run.start, run.item, run.start
        ));
    }
    for (run, what) in found.elsewhere {
        read.notes.push(format!(
            "{}'s run {} hasn't landed: {what}; it counts as running",
            run.item, run.start
        ));
    }
    for (run, what) in found.unread {
        if let Err(e) = hold(root, &store, &run, &what) {
            read.notes.push(format!(
                "{}'s run {} may be offered again, as its wait wasn't journaled ({e}): {what}",
                run.item, run.start
            ));
            continue;
        }
        read.notes.push(unread_note(&run, &what));
    }
    read
}

/// The note on `run`, whose pull request ended, `what` saying why it can't be
/// told whether with its work. One at work is offered to nobody anyway.
fn unread_note(run: &Run, what: &str) -> String {
    let offered = if run.waits || run.idle {
        ", nor offered again"
    } else {
        ""
    };
    format!(
        "{}'s run {} isn't closed{offered}: {what}",
        run.item, run.start
    )
}

/// Journals that `run`, idle with no word of a wait for its merge, waits for
/// it: its pull request ended, `what` saying why it can't be told whether with
/// its work. Every plan then leaves it alone, the stop hook's too, which reads
/// no pull request, until a later look can tell or someone takes it up. One
/// at work, or that says so already, is left as it is.
fn hold(root: &Path, store: &Store, run: &Run, what: &str) -> Result<(), String> {
    if !run.idle || run.waits || run.late {
        return Ok(());
    }
    let _own = deadline::alone();
    let lock = store.lock()?;
    let events = lock.events()?;
    let still = open_starts(&events)
        .into_iter()
        .any(|s| s.id == run.start && idle(&events, s) && waits(&events, s) != Some(Waits::Merge));
    if !still || commit(root, &format!("refs/heads/{}", run.branch)).as_ref() != Some(&run.tip) {
        return Ok(());
    }
    let writer = Writer {
        branch: Some(run.branch.clone()),
        head: Some(run.tip.clone()),
        unreadable: None,
    };
    let why = (Some(what), Some(Waits::Merge));
    let by = FinishBy::Start(run.start.clone());
    lock.finish_waiting(&run.item, &Outcome::EndedUnfinished, why, &by, &writer)
        .map(|_| ())
}

/// When what reaches the network from now on has to be done.
fn network_end() -> Instant {
    Instant::now() + Duration::from_secs(deadline::get().network_git)
}

/// [`close`], its notes said on stderr: for a command whose answer has no
/// notes of its own. Returns [`Read::over`].
pub fn say(root: &Path, config: &Config) -> BTreeSet<String> {
    let read = close(root, config);
    for note in read.notes {
        eprintln!("shuyi-crew: {note}");
    }
    read.over
}

/// The note for a read that failed.
fn unread(e: &str) -> String {
    format!("which runs' pull requests merged wasn't read ({e}): they count as running")
}

/// This clone's open starts that are runs of their own (a sub-agent's is
/// its parent's), and the starts `late` that are closed, each with its
/// branch's local tip; one whose branch is gone here is the sweep's.
fn runs(root: &Path, events: &[crate::store::Event], late: &[Late]) -> Vec<Run> {
    let open = open_starts(events);
    let is_open = |id: &str| open.iter().any(|s| s.id == id);
    let tip_then = |id: &str| late.iter().find(|l| l.start == id).map(|l| &l.tip);
    let closed = events
        .iter()
        .filter(|e| tip_then(&e.id).is_some() && !is_open(&e.id) && !replaced(events, &e.id));
    open.iter()
        .copied()
        .chain(closed)
        .filter_map(|s| {
            let (Kind::Start { parent: None, .. }, Some(branch), Some(item)) =
                (&s.kind, &s.branch, start_item(s))
            else {
                return None;
            };
            let tip = commit(root, &format!("refs/heads/{branch}"))?;
            if !is_open(&s.id) && tip_then(&s.id) != Some(&tip) {
                return None;
            }
            let first = open
                .iter()
                .copied()
                .filter(|o| o.branch == s.branch && start_item(o) == Some(item))
                .chain([s])
                .min_by_key(|o| o.at)
                .unwrap_or(s);
            Some(Run {
                start: s.id.clone(),
                item: item.clone(),
                branch: branch.clone(),
                tip,
                at: first.at,
                from: first.head.clone(),
                waits: waits(events, s) == Some(Waits::Merge),
                idle: idle(events, s),
                late: !is_open(&s.id),
            })
        })
        .collect()
}

/// The commit `rev` names, when this clone has it.
fn commit(root: &Path, rev: &str) -> Option<String> {
    git::text(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{rev}^{{commit}}"),
        ],
    )
    .ok()
    .filter(|s| !s.is_empty())
}

/// The runs whose pull request merged with their tip since they started, each
/// with the `why` of its `finish`: by `gh`'s list, the merged head has the
/// branch's local tip, and it merged into `main`.
fn merged_with_tip(runs: &[Run], prs: &[EndedPr], hads: &Hads, main: &str) -> Vec<(Run, String)> {
    runs.iter()
        .filter_map(|run| {
            let pr = prs
                .iter()
                .filter(|pr| pr.base == main && pr.merged_at.is_some() && pr.of(run))
                .find(|pr| hads.merged(run, pr))?;
            Some((run.clone(), why(&pr.url, &run.tip, pr.commit.as_deref())))
        })
        .collect()
}

/// The runs whose tip merged since they started, and only into another
/// branch than `main`: their work isn't in it yet. Not one whose merge into
/// `main` can't be read.
fn elsewhere(runs: &[Run], prs: &[EndedPr], hads: &Hads, main: &str) -> Vec<(Run, String)> {
    runs.iter()
        .filter_map(|run| {
            let own = || prs.iter().filter(|pr| pr.merged && pr.of(run));
            if own().any(|pr| pr.base == main && *hads.of(run, pr) != Had::Less) {
                return None;
            }
            let pr = own().find(|pr| hads.merged(run, pr))?;
            let what = format!(
                "pull request {} merged into `{}`, not `{main}`",
                pr.url, pr.base
            );
            Some((run.clone(), what))
        })
        .collect()
}

/// The runs whose tip merged into `main` by `gh`'s list, at no time it
/// gives.
fn undated(runs: &[Run], prs: &[EndedPr], hads: &Hads, main: &str) -> Vec<(Run, &'static str)> {
    runs.iter()
        .filter(|run| {
            let mut own = prs
                .iter()
                .filter(|pr| pr.base == main && hads.merged(run, pr))
                .peekable();
            own.peek().is_some() && own.all(|pr| pr.merged_at.is_none())
        })
        .map(|run| (run.clone(), "`gh` gives no time for the merge"))
        .collect()
}

/// The runs that wait for a merge `prs`, `gh`'s list, says won't come, each
/// with why: the branch's pull request closed unmerged with its local tip, or
/// merged without it. One that merged with the tip is
/// [`merged_with_tip`]'s, one that can't be read is [`unreadable`]'s, and one
/// that merged before the run started says nothing of the run's own.
fn unmerged(runs: &[Run], prs: &[EndedPr], hads: &Hads) -> Vec<(Run, String)> {
    runs.iter()
        .filter(|run| run.waits)
        .filter_map(|run| {
            let own = || prs.iter().filter(|pr| pr.of(run));
            if own().any(|pr| pr.merged && *hads.of(run, pr) != Had::Less) {
                return None;
            }
            let pr = own().find(|pr| pr.merged || *hads.of(run, pr) == Had::All)?;
            let how = if pr.merged {
                "merged without the branch's tip"
            } else {
                "closed unmerged"
            };
            Some((run.clone(), format!("pull request {} {how}", pr.url)))
        })
        .collect()
}

/// The runs of which `prs` has a pull request that ended at a head git can't
/// compare with their tip, each with what to say of it; one that merged
/// before one that closed.
fn unreadable(runs: &[Run], prs: &[EndedPr], hads: &Hads) -> Vec<(Run, String)> {
    runs.iter()
        .filter_map(|run| {
            let (pr, why) = prs
                .iter()
                .filter(|pr| pr.of(run))
                .filter_map(|pr| match hads.of(run, pr) {
                    Had::Unread(why) => Some((pr, why)),
                    Had::All | Had::Less => None,
                })
                .min_by_key(|(pr, _)| !pr.merged)?;
            let (how, then) = if pr.merged {
                ("merged", by_hand(run))
            } else {
                ("closed unmerged", String::new())
            };
            let what = format!(
                "pull request {} {how} at {}, and whether that has the branch's last commit \
                 can't be read ({why}){then}",
                pr.url, pr.oid
            );
            Some((run.clone(), what))
        })
        .collect()
}

/// The end of a note on `run`, whose merge nothing here proves.
fn by_hand(run: &Run) -> String {
    format!(
        ". If its work is in, `shuyi-crew journal finish {} landed --start {}` closes it",
        run.item, run.start
    )
}

/// What GitHub says of `runs`. A branch may have an open pull request beside
/// one that ended: that one's merge is still to come, so no wait of its is
/// over.
fn listed(runs: &[Run], read: &Listed, hads: &Hads, main: &str) -> Found {
    let mut over = unmerged(runs, &read.ended, hads);
    over.retain(|(run, _)| !read.open.contains(&run.branch));
    let mut found = Found {
        merged: merged_with_tip(runs, &read.ended, hads, main),
        over,
        untold: undated(runs, &read.ended, hads, main),
        elsewhere: elsewhere(runs, &read.ended, hads, main),
        unread: Vec::new(),
        failed: read.failed.clone(),
    };
    let mut unread = unreadable(runs, &read.ended, hads);
    unread.retain(|(run, _)| !found.has(run));
    found.unread = unread;
    found
}

/// How the `why` of a `finish` Crew wrote itself ends: no worker said it was
/// done.
const CLOSED_HERE: &str = "closed by `shuyi-crew`";

/// Whether [`close`] wrote the `finish` whose why is `why`, not the run's
/// worker or conductor (ticket 0215).
pub fn closed_here(why: Option<&str>) -> bool {
    why.is_some_and(|why| why.ends_with(CLOSED_HERE))
}

/// A `finish`'s `why`: the pull request, and where its merge was seen.
fn why(pr: &str, tip: &str, commit: Option<&str>) -> String {
    let short = |c: &str| c.get(..12).unwrap_or(c).to_owned();
    let as_commit = commit.map_or_else(String::new, |c| format!(" as {}", short(c)));
    let tip = short(tip);
    format!("pull request {pr} merged{as_commit}, seen at the branch's tip {tip}; {CLOSED_HERE}")
}

/// What `why`, a `finish landed`'s, says of the merge, for a reader who
/// needs neither the tip nor who wrote it.
pub fn merge_of(why: &str) -> &str {
    why.split_once(", seen at the branch's tip")
        .map_or(why, |(merge, _)| merge)
}

/// The URL of the pull request `sought` that ended at `tip`, or closed at a
/// head that has it where the run made it, where `gh` can say; `taken` as [`github::read_runs`] has it.
pub fn ended_at(
    root: &Path,
    sought: Sought<'_>,
    tip: &str,
    taken: &BTreeSet<&str>,
) -> Option<String> {
    let end = network_end();
    let read = by_github(root, &github::repo(root)?, &[sought], taken, end);
    let mut own = read.ended.iter().filter(|pr| pr.branch == sought.branch);
    let _by = deadline::share(end);
    own.clone()
        .find(|pr| pr.oid == tip)
        .or_else(|| {
            sought.tip?;
            own.find(|pr| !pr.merged && brought(root, tip, &pr.oid) == Brought::In)
        })
        .map(|pr| pr.url.clone())
}

/// What GitHub has of some branches' pull requests.
#[derive(Debug, Default)]
struct Listed {
    /// Those that merged or closed.
    ended: Vec<EndedPr>,
    /// The branches with an open one.
    open: BTreeSet<String>,
    /// The branches whose weren't read.
    unread: BTreeSet<String>,
    /// Why they weren't, each reason once.
    failed: Vec<String>,
}

/// What the pull requests of `runs` are found by, each branch once.
fn sought(runs: &[Run]) -> Vec<Sought<'_>> {
    let all: BTreeMap<&str, Sought<'_>> = runs
        .iter()
        .map(|run| (run.branch.as_str(), run.sought()))
        .collect();
    all.into_values().collect()
}

/// The pull requests `sought` in `repo`, by `gh`, in one read, by `end`.
fn by_github(
    root: &Path,
    repo: &str,
    sought: &[Sought<'_>],
    taken: &BTreeSet<&str>,
    end: Instant,
) -> Listed {
    let mut listed = Listed::default();
    for (branch, prs) in github::read_runs(root, repo, sought, taken, Depth::State, end) {
        let prs = match prs {
            Ok(prs) => prs,
            Err(why) => {
                listed.unread.insert(branch);
                if !listed.failed.contains(&why) {
                    listed.failed.push(why);
                }
                continue;
            }
        };
        for pr in prs {
            if pr.state == github::State::Open {
                listed.open.insert(branch.clone());
                continue;
            }
            listed.ended.push(EndedPr {
                branch: branch.clone(),
                merged: pr.state == github::State::Merged,
                merged_at: pr.merged_at,
                commit: pr.commit.clone(),
                base: pr.base.clone(),
                oid: pr.head.commit().to_owned(),
                url: pr.url,
            });
        }
    }
    listed
}

/// The runs `land.pr_state` says merged, where the branch's local tip is
/// proven to be what merged since the run started: a merge commit made since
/// brought it into the main it lands on, or `gh`'s list has a merged head
/// with it. A tip only pushed proves nothing: a branch pushed to again after its
/// merge still answers `merged`. Nor does one on main's own line, where a
/// worker that fast-forwards its branch to a newer main puts it: that is a
/// note. A run that waits for its merge waits no more once the answer is
/// `closed`, or `merged` at a head that lacks its tip, unless the merge
/// is one from before it started. Every look shares one network deadline.
fn by_pr_state(
    root: &Path,
    config: &Config,
    reader: &Reader,
    runs: &[Run],
    taken: &BTreeSet<&str>,
) -> Found {
    let main = target_main(config);
    let end = network_end();
    let mut found = Found::default();
    let mut unproven: Vec<(Run, CameIn)> = Vec::new();
    for run in runs {
        if !plain_branch(&run.branch) {
            continue;
        }
        match state(root, &config.land.main, reader, &run.branch, end) {
            PrState::Merged => {}
            PrState::Unknown(e) => {
                found.failed.push(e);
                continue;
            }
            PrState::Closed if run.waits => {
                let why = "`land.pr_state` says its pull request closed unmerged".to_owned();
                found.over.push((run.clone(), why));
                continue;
            }
            _ => continue,
        }
        match brought_in(root, &run.tip, &main) {
            // Merged before the run: it has done nothing yet.
            (came, _) if came.before(run.at) => {}
            // What merged is only newer than where the run started.
            (CameIn::Merged(_), Some(commit))
                if !run.worked() && !is_parent(root, &run.tip, &commit) => {}
            (CameIn::Merged(_), commit) => {
                // A `finish`'s why is bounded; a branch's name isn't.
                let name = run.branch.get(..200).unwrap_or(&run.branch);
                let pr = format!("of `{name}` (`land.pr_state`: merged)");
                let why = why(&pr, &run.tip, commit.as_deref());
                found.merged.push((run.clone(), why));
            }
            (came, _) => unproven.push((run.clone(), came)),
        }
    }
    if !unproven.is_empty() {
        let end = network_end();
        let runs: Vec<Run> = unproven.iter().map(|(run, _)| run.clone()).collect();
        let read = github::repo(root).map_or_else(Listed::default, |repo| {
            by_github(root, &repo, &sought(&runs), taken, end)
        });
        let hads = Hads::read(root, &runs, &read, &config.land.main, end);
        // One that wasn't read keeps no other from its proof.
        unproven.retain(|(run, _)| !read.unread.contains(&run.branch));
        let mains = (main.as_str(), config.land.main.as_str());
        unproved(root, mains, unproven, (&read.ended, &hads), &mut found);
        found.failed.extend(read.failed);
    }
    found
}

/// Whether `tip` is a parent of the commit `merge`.
fn is_parent(root: &Path, tip: &str, merge: &str) -> bool {
    git::text(root, &["rev-parse", &format!("{merge}^@")])
        .is_ok_and(|parents| parents.lines().any(|p| p.trim() == tip))
}

/// Sorts into `found` the runs `land.pr_state` says merged and git doesn't
/// prove, each with how its tip came into `main`, whose name on the host is
/// `named`, by `gh`'s list `prs` (empty where there is none) and what each
/// head has of their work.
fn unproved(
    root: &Path,
    (main, named): (&str, &str),
    unproven: Vec<(Run, CameIn)>,
    (prs, hads): (&[EndedPr], &Hads),
    found: &mut Found,
) {
    let runs: Vec<Run> = unproven.iter().map(|(run, _)| run.clone()).collect();
    found
        .merged
        .extend(merged_with_tip(&runs, prs, hads, named));
    found.elsewhere.extend(elsewhere(&runs, prs, hads, named));
    let unread = unreadable(&runs, prs, hads);
    for (run, came) in unproven {
        let mut own = prs
            .iter()
            .filter(|pr| pr.merged && pr.branch == run.branch)
            .peekable();
        let listed = own.peek().is_some();
        // The merge it says is one from before the run.
        let older = listed && own.all(|pr| pr.before(&run));
        if older || found.has(&run) {
            continue;
        }
        let from = run.from.as_deref();
        if let Some(no_time) = undated(std::slice::from_ref(&run), prs, hads, named).pop() {
            found.untold.push(no_time);
        } else if came == CameIn::OwnLine {
            let why = "its tip is on main's own line, where git keeps no merge's time";
            found.untold.push((run, why));
        } else if run.waits
            && !listed
            && from.is_some_and(|from| came_in(root, from, main).before(run.at))
        {
            let why = "its branch had merged before it started, and may have merged again";
            found.untold.push((run, why));
        } else if let Some(one) = unread.iter().find(|(r, _)| *r == run) {
            found.unread.push(one.clone());
        } else if run.waits && !listed {
            let what = format!(
                "`land.pr_state` says its pull request merged, and nothing names the commit \
                 it merged at{}",
                by_hand(&run)
            );
            found.unread.push((run, what));
        } else if run.waits {
            let why = "its pull request merged without the branch's tip".to_owned();
            found.over.push((run, why));
        }
    }
}

/// What `reader` answers of `branch` by `end`.
fn state(root: &Path, main: &str, reader: &Reader, branch: &str, end: Instant) -> PrState {
    let ask = |line: &str, branch: &str| {
        let command = ProjectCommand::new("land.pr_state", line, &[("{branch}", branch)]);
        let left = end.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(format!("no time was left to run {}", command.name()));
        }
        command.output_in(root, None, left.as_secs().max(1))
    };
    match reader.said_of(root, main, branch, end, &ask) {
        Ok(out) => pr_word(&out).unwrap_or_else(|| {
            PrState::Unknown(format!(
                "{} printed `{}`, not `open`, `merged`, `closed` or `none`",
                reader.name(),
                out.trim()
            ))
        }),
        Err(e) => PrState::Unknown(e),
    }
}

/// Journals `finish <item> landed --start <start>` for each of `found`
/// still open with its branch still at the tip that merged, under the
/// store's lock held only to write: a second caller finds the `finish` and
/// writes nothing, and a run that committed during the look stays a run.
/// The notes say each run closed, and each that couldn't be: one that
/// fails stops no other.
fn finish(root: &Path, store: &Store, found: &[(Run, String)]) -> Vec<String> {
    let failed = |what: &str, e: &str| {
        format!("{what} pull request merged, but wasn't closed ({e}): it counts as running")
    };
    let lock = match store.lock() {
        Ok(lock) => lock,
        Err(e) => return vec![failed("each run whose", &e)],
    };
    let mut notes = Vec::new();
    for (run, why) in found {
        let name = format!("{}'s run {}, whose", run.item, run.start);
        // Read again each time: a finish closes every open start of its
        // run, which an old journal may hold several of.
        let events = match lock.events() {
            Ok(events) => events,
            Err(e) => {
                notes.push(failed(&name, &e));
                continue;
            }
        };
        let open = open_starts(&events).iter().any(|s| s.id == run.start);
        let tip = commit(root, &format!("refs/heads/{}", run.branch));
        let late = run.late && !replaced(&events, &run.start);
        if (!open && !late) || tip.as_deref() != Some(run.tip.as_str()) {
            continue;
        }
        let writer = Writer {
            branch: Some(run.branch.clone()),
            head: Some(run.tip.clone()),
            unreadable: None,
        };
        let by = FinishBy::Start(run.start.clone());
        let written = if open {
            lock.finish(&run.item, &Outcome::Landed, Some(why), &by, &writer)
                .map(Some)
        } else {
            lock.landed_late(&run.item, &run.start, why, &writer)
        };
        notes.push(match written {
            Ok(None) => continue,
            Ok(Some(event)) => format!(
                "{}: {}'s run {} on `{}` is closed as landed: its {why}",
                event.id, run.item, run.start, run.branch
            ),
            Err(e) => failed(&name, &e),
        });
    }
    notes
}

#[cfg(test)]
mod tests {
    use super::*;

    fn run(start: &str, branch: &str, tip: &str) -> Run {
        Run {
            start: start.to_owned(),
            item: format!("i{start}"),
            branch: branch.to_owned(),
            tip: tip.to_owned(),
            at: 100,
            from: None,
            waits: false,
            idle: false,
            late: false,
        }
    }

    fn pr(branch: &str, oid: &str) -> EndedPr {
        EndedPr {
            branch: branch.to_owned(),
            url: format!("https://github.com/o/r/pull/{branch}"),
            oid: oid.to_owned(),
            merged: true,
            merged_at: Some(200),
            commit: Some("c0ffee".to_owned()),
            base: "main".to_owned(),
        }
    }

    // Ticket 0195: a run that waits for its merge waits no more once its
    // pull request closed unmerged at its tip, or merged without it. One
    // whose tip merged, one closed at an earlier tip, and one that doesn't
    // wait are none of these.
    #[test]
    fn a_wait_is_over_when_its_pull_request_ended_without_its_tip() {
        let waits = |start: &str, branch: &str| Run {
            waits: true,
            ..run(start, branch, "tip")
        };
        let closed = |branch: &str, oid: &str| EndedPr {
            merged: false,
            ..pr(branch, oid)
        };
        let runs = [
            waits("E1", "closed"),
            waits("E2", "past"),
            waits("E3", "in"),
            waits("E4", "earlier"),
            waits("E5", "open"),
            run("E6", "unfinished", "tip"),
        ];
        let prs = [
            closed("closed", "tip"),
            pr("past", "before"),
            closed("in", "tip"),
            pr("in", "tip"),
            closed("earlier", "before"),
            closed("unfinished", "tip"),
        ];
        let over = unmerged(&runs, &prs, &Hads::default());
        let starts: Vec<&str> = over.iter().map(|(r, _)| r.start.as_str()).collect();
        assert_eq!(starts, ["E1", "E2"], "{over:?}");
        assert!(over[0].1.contains("closed unmerged"), "{over:?}");
        assert!(over[1].1.contains("without the branch's tip"), "{over:?}");
    }

    // Ticket 0183: a run whose pull request merged at its local tip is
    // closed; one with a commit past the merged tip, or whose merged pull
    // request is another branch's, stays a run.
    #[test]
    fn only_a_run_whose_pull_request_merged_at_its_tip_is_closed() {
        let runs = [
            run("E1", "t2337", "a1"),
            run("E2", "t2340", "c2"),
            run("E3", "t4062", "d1"),
        ];
        let prs = [pr("t2337", "a1"), pr("t2340", "c1"), pr("t9999", "d1")];
        let found = merged_with_tip(&runs, &prs, &Hads::default(), "main");
        assert_eq!(found.len(), 1, "{found:?}");
        assert_eq!(found[0].0.start, "E1");
        assert!(found[0].1.contains("pull/t2337"), "{}", found[0].1);
        assert!(found[0].1.contains("tip a1"), "{}", found[0].1);
        assert!(found[0].1.contains("merged as c0ffee"), "{}", found[0].1);
        assert!(merge_of(&found[0].1).ends_with("merged as c0ffee"));
    }

    // Ticket 0215: a pull request that merged before the run started, at the
    // very tip it started at, closes no run and ends no wait; one in the
    // start's own second does. One with no time is told, never guessed.
    #[test]
    fn a_merge_before_the_start_is_not_the_runs() {
        let at = |oid: &str, merged_at: Option<u64>| EndedPr {
            merged_at,
            ..pr("t0211", oid)
        };
        let started = [run("E1", "t0211", "a1")];
        assert_eq!(
            merged_with_tip(&started, &[at("a1", Some(99))], &Hads::default(), "main").len(),
            0
        );
        assert_eq!(
            undated(&started, &[at("a1", Some(99))], &Hads::default(), "main").len(),
            0
        );
        assert_eq!(
            merged_with_tip(&started, &[at("a1", Some(100))], &Hads::default(), "main").len(),
            1
        );
        // Its own merges later, at the same tip or past it.
        let both = [at("a1", Some(99)), at("a1", Some(101))];
        assert_eq!(
            merged_with_tip(&started, &both, &Hads::default(), "main").len(),
            1
        );
        let none = [at("a1", None)];
        assert_eq!(
            merged_with_tip(&started, &none, &Hads::default(), "main").len(),
            0
        );
        assert_eq!(undated(&started, &none, &Hads::default(), "main").len(), 1);

        let waits = [Run {
            waits: true,
            ..run("E1", "t0211", "a2")
        }];
        assert_eq!(
            unmerged(&waits, &[at("a1", Some(99))], &Hads::default()).len(),
            0
        );
        assert_eq!(
            unmerged(&waits, &[at("a1", Some(101))], &Hads::default()).len(),
            1
        );
    }

    // Ticket 0307: a merged head past the local tip closes the run where it
    // has the tip, ends its wait where it lacks it, and does neither where
    // git can't tell; a merge into another branch, one at no known time and a
    // close are sorted by the same answer.
    #[test]
    fn each_answer_sorts_a_merge_past_the_tip() {
        let waits = Run {
            waits: true,
            ..run("E1", "t1", "a1")
        };
        let merge = pr("t1", "b2");
        let aside = EndedPr {
            base: "other".to_owned(),
            ..merge.clone()
        };
        let no_time = EndedPr {
            merged_at: None,
            ..merge.clone()
        };
        let closed = EndedPr {
            merged: false,
            ..merge.clone()
        };
        let unread = || Had::Unread("no network".to_owned());
        // How many are merged, over, untold, elsewhere and unread.
        for (pr, had, sorted) in [
            (&merge, Had::All, [1, 0, 0, 0, 0]),
            (&merge, Had::Less, [0, 1, 0, 0, 0]),
            (&merge, unread(), [0, 0, 0, 0, 1]),
            (&aside, Had::All, [0, 0, 0, 1, 0]),
            (&aside, Had::Less, [0, 1, 0, 0, 0]),
            (&aside, unread(), [0, 0, 0, 0, 1]),
            (&no_time, Had::All, [0, 0, 1, 0, 0]),
            (&no_time, Had::Less, [0, 1, 0, 0, 0]),
            (&no_time, unread(), [0, 0, 0, 0, 1]),
            (&closed, Had::All, [0, 1, 0, 0, 0]),
            (&closed, Had::Less, [0, 0, 0, 0, 0]),
            (&closed, unread(), [0, 0, 0, 0, 1]),
        ] {
            let said = format!("{pr:?}, {had:?}");
            let hads = Hads(BTreeMap::from([(("E1".to_owned(), "b2".to_owned()), had)]));
            let count = |f: &Found| {
                [
                    f.merged.len(),
                    f.over.len(),
                    f.untold.len(),
                    f.elsewhere.len(),
                    f.unread.len(),
                ]
            };
            let read = Listed {
                ended: vec![pr.clone()],
                ..Listed::default()
            };
            let found = listed(std::slice::from_ref(&waits), &read, &hads, "main");
            assert_eq!(count(&found), sorted, "{said}: {found:?}");
            for (_, what) in &found.unread {
                assert!(what.contains("no network"), "{what}");
                let by_hand = what.contains("journal finish iE1 landed --start E1");
                assert_eq!(by_hand, pr.merged, "{what}");
            }
            // By `land.pr_state`, which said merged, it is the same.
            if pr.merged {
                let mut found = Found::default();
                let unproven = vec![(waits.clone(), CameIn::Not)];
                let mains = ("main", "main");
                let prs = (read.ended.as_slice(), &hads);
                unproved(Path::new("."), mains, unproven, prs, &mut found);
                assert_eq!(count(&found), sorted, "{said}: {found:?}");
            }
        }

        // One at work is offered to nobody, so its note says nothing of it.
        let at_work = Run {
            waits: false,
            ..waits.clone()
        };
        assert!(unread_note(&waits, "x").contains("isn't closed, nor offered again: x"));
        assert!(unread_note(&at_work, "x").ends_with("isn't closed: x"));

        // Where no list names a merged head, nothing is known of it.
        let mut found = Found::default();
        let unproven = vec![(waits, CameIn::Not)];
        let none = (&[][..], &Hads::default());
        unproved(Path::new("."), ("main", "main"), unproven, none, &mut found);
        assert_eq!((found.over.len(), found.unread.len()), (0, 1), "{found:?}");
        let what = &found.unread[0].1;
        assert!(what.contains("nothing names the commit"), "{what}");
    }

    // Ticket 0255: a merge into another branch has the run's work in no
    // main: it hasn't landed and its wait isn't over, which is said.
    #[test]
    fn a_merge_into_another_branch_lands_nothing_and_is_said() {
        let runs = [Run {
            waits: true,
            ..run("E1", "t1", "a1")
        }];
        let aside = EndedPr {
            base: "other".to_owned(),
            ..pr("t1", "a1")
        };
        let read = |ended: Vec<EndedPr>| Listed {
            ended,
            ..Listed::default()
        };
        let found = listed(&runs, &read(vec![aside.clone()]), &Hads::default(), "main");
        assert_eq!((found.merged.len(), found.over.len()), (0, 0), "{found:?}");
        assert_eq!((found.untold.len(), found.elsewhere.len()), (0, 1));
        assert!(found.elsewhere[0].1.ends_with("into `other`, not `main`"));
        // One into main beside it is the landing.
        let found = listed(
            &runs,
            &read(vec![aside.clone(), pr("t1", "a1")]),
            &Hads::default(),
            "main",
        );
        assert_eq!((found.merged.len(), found.elsewhere.len()), (1, 0));

        let mut found = Found::default();
        let unproven = vec![(runs[0].clone(), CameIn::Not)];
        let mains = ("main", "main");
        unproved(
            Path::new("."),
            mains,
            unproven,
            (&[aside], &Hads::default()),
            &mut found,
        );
        assert_eq!((found.merged.len(), found.over.len()), (0, 0), "{found:?}");
        assert_eq!(found.elsewhere.len(), 1);
    }

    // By `land.pr_state`, `gh`'s list has the tip merged at no time: told,
    // and the wait isn't over.
    #[test]
    fn a_wait_whose_tip_merged_at_no_time_is_not_over() {
        let waits = Run {
            waits: true,
            ..run("E1", "t0211", "a1")
        };
        let prs = [EndedPr {
            merged_at: None,
            ..pr("t0211", "a1")
        }];
        let mut found = Found::default();
        let runs = vec![(waits, CameIn::Not)];
        unproved(
            Path::new("."),
            ("main", "main"),
            runs,
            (&prs, &Hads::default()),
            &mut found,
        );
        assert_eq!((found.untold.len(), found.over.len()), (1, 0));
        assert_eq!(found.merged.len(), 0);
    }

    // A late landing is its own run's: never one a later run on its branch
    // replaced (ticket 0134).
    #[test]
    fn a_closed_run_is_replaced_by_a_later_start_on_its_branch() {
        let line = |id: &str, branch: &str| -> crate::store::Event {
            serde_json::from_str(&format!(
                "{{\"v\":1,\"id\":\"{id}\",\"at\":1,\"branch\":\"{branch}\",\"head\":\"h\",\
                 \"kind\":\"start\",\"item\":\"i\",\"worktree\":\"w\"}}"
            ))
            .unwrap_or_else(|e| panic!("{e}"))
        };
        let events = [line("E1", "a"), line("E2", "b"), line("E3", "a")];
        assert!(replaced(&events, "E1"));
        assert!(!replaced(&events, "E2") && !replaced(&events, "E3"));
        assert!(replaced(&events, "E9"), "a start not there is no run");
    }

    #[test]
    fn only_a_finish_crew_wrote_reads_as_crews() {
        assert!(closed_here(Some(&why("#7", "a1", None))));
        assert!(!closed_here(Some("pull request #7 merged")));
        assert!(!closed_here(None));
    }

    // One run whose finish is refused (its why is past the bound) stops no
    // other, and the notes say which was closed.
    #[test]
    fn a_finish_that_fails_stops_no_other_and_hides_none() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-merged-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        let git = |args: &[&str]| git::text(&dir, args).unwrap_or_else(|e| panic!("{e}"));
        git(&["init", "--quiet", "--initial-branch=main"]);
        git(&[
            "-c",
            "user.name=test",
            "-c",
            "user.email=test@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "--allow-empty",
            "-m",
            "start",
        ]);
        let tip = git(&["rev-parse", "HEAD"]);
        let mut journal = Vec::new();
        for (id, branch) in [("E1", "a"), ("E2", "b"), ("E3", "c")] {
            git(&["branch", branch]);
            journal.push(format!(
                "{{\"v\":1,\"id\":\"{id}\",\"at\":1,\"branch\":\"{branch}\",\"head\":\"h\",\
                 \"kind\":\"start\",\"item\":\"i{id}\",\"worktree\":\"{branch}\"}}\n"
            ));
        }
        let store = Store::at(dir.join("store")).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(dir.join("store/journal.jsonl"), journal.concat())
            .unwrap_or_else(|e| panic!("{e}"));
        let found = [
            (run("E1", "a", &tip), "merged".to_owned()),
            (run("E2", "b", &tip), "x".repeat(5000)),
            (run("E3", "c", &tip), "merged".to_owned()),
        ];
        let notes = finish(&dir, &store, &found);
        assert_eq!(notes.len(), 3, "{notes:?}");
        assert!(notes[0].contains("E1 on `a` is closed"), "{notes:?}");
        assert!(
            notes[1].contains("E2") && notes[1].contains("wasn't closed"),
            "{notes:?}"
        );
        assert!(notes[2].contains("E3 on `c` is closed"), "{notes:?}");
        let events = store.events().unwrap_or_else(|e| panic!("{e}"));
        let open: Vec<&str> = open_starts(&events).iter().map(|s| s.id.as_str()).collect();
        assert_eq!(open, ["E2"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // The looks share the network deadline, not the commands' longer one:
    // `course`, `step` and `status` wait on them.
    #[test]
    fn a_look_past_its_deadline_is_a_failed_read() {
        let slow = if cfg!(windows) {
            "ping -n 60 127.0.0.1"
        } else {
            "sleep 60"
        };
        let reader = Reader::Command(slow.to_owned());
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let why = |end| match state(root, "main", &reader, "a", end) {
            PrState::Unknown(why) => why,
            other => format!("{other:?}"),
        };
        let soon = why(Instant::now() + Duration::from_secs(1));
        assert!(soon.contains("timed out after 1s"), "{soon}");
        let past = why(Instant::now());
        assert!(past.contains("no time was left"), "{past}");
    }
}
