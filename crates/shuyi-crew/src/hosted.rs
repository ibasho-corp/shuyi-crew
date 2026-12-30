//! The watcher's ear on the host (ticket 0134): `watch --until-event` hears
//! a pull request of the course merge or close by itself, whoever ended it
//! and whether or not the worker's session is alive.
//!
//! The project's `land.pr_state` says where a branch's pull request stands
//! and `land.pr_wait` blocks until something about it changes; without the
//! first, Shuyi Crew reads the state itself where `origin` is on
//! `github.com` ([`crate::pull`], ticket 0254). The watcher reads the state of every run
//! it listens for at its start and at each timed pass, and keeps one
//! `land.pr_wait` running beside each open pull request, whose exit means
//! only "look now".
//!
//! Two holes a listener alone would have are closed here. A listener hears
//! nothing from before it attached, so the state is read as it starts, and
//! at each timed pass. And a host may still answer `open` for a while after
//! it told of the merge (journal E2797): after each exit the state is read
//! again every [`AGAIN`] for [`FRESH`], a new listener already beside it.
//!
//! On a merge, [`crate::merged`] proves it and writes the one `finish
//! landed`, and [`settle`] lets go of the claims and the land lock: here,
//! in the watcher's own process. No lock of the store is held while a
//! command runs or between looks.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Child, Stdio};
use std::time::{Duration, Instant};

use shuyi_crew::deadline;
use shuyi_crew::fix::{PrState, pr_word};
use shuyi_crew_plan::Target;

use crate::config::Config;
use crate::fix_cmd::plain_branch;
use crate::landing::number;
use crate::note::{Note, Said};
use crate::pull::{self, Reader};
use crate::ready::asked;
use crate::run::ProjectCommand;
use crate::store::{
    Event, Kind, Store, Waits, Writer, landed_branches, open_starts, start_item, waits,
};
use crate::{claim, git, land, merged, refs};

/// How long after a listener's exit the host's answer may be an old one.
const FRESH: Duration = Duration::from_secs(90);

/// Between two reads in that time.
const AGAIN: Duration = Duration::from_secs(5);

/// The looks more that `watch --now` gives a merge's proof.
const PROOFS: u32 = 4;

/// How often a wait looks at its listeners.
const TICK: Duration = Duration::from_millis(200);

/// The failures in a row after which a branch is only read on time.
const FAILURES: u32 = 3;

/// A listener that heard something sooner than this so many times in a row
/// is started again only at the next timed pass, so one that never blocks
/// costs no more than none.
const SOON: Duration = Duration::from_secs(2);

/// A run whose pull request is listened for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    item: String,
    /// Its last start.
    start: String,
    branch: String,
    /// Its branch's tip here.
    tip: String,
    /// The commit it started at, when its start says.
    from: Option<String>,
    /// Whether that start is open.
    open: bool,
    /// Whether it only waits for its pull request's merge.
    waits: bool,
}

/// The runs to listen for: each of the course's items' last start on its
/// branch, whatever became of its session, but one that landed. With no
/// course, this clone's open starts, and a closed one only while `origin`
/// has its branch. A branch whose name isn't `plain` is left out where it
/// would be put in a command's line.
fn runs(root: &Path, events: &[Event], plain: bool) -> Vec<Heard> {
    let course = crate::course::now(events);
    let landed = landed_branches(events);
    let open = open_starts(events);
    let mut found: Vec<Heard> = Vec::new();
    for start in events.iter().rev() {
        let (Kind::Start { parent: None, .. }, Some(item), Some(branch)) =
            (&start.kind, start_item(start), &start.branch)
        else {
            continue;
        };
        let is_open = open.iter().any(|s| s.id == start.id);
        if course.as_ref().is_some_and(|c| !c.items.contains(item))
            || (landed.contains(branch) && !is_open)
            || (plain && !plain_branch(branch))
            || found.iter().any(|h| h.branch == *branch)
        {
            continue;
        }
        let there = |name: String| git::text(root, &["rev-parse", "--verify", "--quiet", &name]);
        if course.is_none()
            && !is_open
            && there(format!("refs/remotes/{}/{branch}", refs::REMOTE)).is_err()
        {
            continue;
        }
        // One whose branch is gone here is the sweep's.
        let Ok(tip) = there(format!("refs/heads/{branch}")) else {
            continue;
        };
        found.push(Heard {
            item: item.clone(),
            start: start.id.clone(),
            branch: branch.clone(),
            tip,
            from: start.head.clone(),
            open: is_open,
            waits: waits(events, start) == Some(Waits::Merge),
        });
    }
    found
}

/// One branch's `land.pr_wait`.
#[derive(Debug, Default)]
struct Listener {
    child: Option<(Child, Instant)>,
    /// Its failures in a row.
    failed: u32,
    /// Its exits in a row sooner than [`SOON`].
    soon: u32,
}

impl Drop for Listener {
    fn drop(&mut self) {
        if let Some((mut child, _)) = self.child.take() {
            deadline::stop(&mut child);
        }
    }
}

/// The longest one listener is left to run: a `land.pr_wait` ends by itself
/// well before, and one that doesn't may no longer hear anything.
const LONGEST: Duration = Duration::from_secs(3600);

/// How a listener stands when looked at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ear {
    /// It listens, or isn't running.
    Quiet,
    /// It exited: look now.
    Heard,
    /// It failed.
    Failed,
}

impl Listener {
    /// Starts it unless it runs, or is given up on.
    fn listen(&mut self, root: &Path, line: &str, branch: &str, timed: bool) {
        if self.child.is_some()
            || !plain_branch(branch)
            || self.failed >= FAILURES
            || (!timed && (self.failed > 0 || self.soon >= FAILURES))
        {
            return;
        }
        let command = ProjectCommand::new("land.pr_wait", line, &[("{branch}", branch)]);
        let spawned = command
            .shell()
            .current_dir(root)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn();
        match spawned {
            Ok(child) => self.child = Some((child, Instant::now())),
            Err(_) => self.failed += 1,
        }
    }

    fn look(&mut self) -> Ear {
        let Some((child, since)) = &mut self.child else {
            return Ear::Quiet;
        };
        let ok = match child.try_wait() {
            Ok(None) if since.elapsed() < LONGEST => return Ear::Quiet,
            Ok(None) => {
                deadline::stop(child);
                true
            }
            Ok(Some(status)) => status.success(),
            Err(_) => false,
        };
        let soon = since.elapsed() < SOON;
        self.child = None;
        if !ok {
            self.failed += 1;
            return Ear::Failed;
        }
        self.failed = 0;
        self.soon = if soon { self.soon + 1 } else { 0 };
        Ear::Heard
    }
}

/// What a watcher keeps of the host from pass to pass.
#[derive(Debug, Default)]
pub struct Hosted {
    listeners: BTreeMap<String, Listener>,
    /// Each branch's last state read.
    last: BTreeMap<String, PrState>,
    /// The journal's last event when each branch was last read open.
    open_at: BTreeMap<String, u64>,
    /// The branches, each at a tip, whose closed pull request isn't their
    /// run's.
    older: BTreeSet<(String, String)>,
    /// The branches whose state is read again: when next, and until when.
    fresh: BTreeMap<String, (Instant, Instant)>,
    /// What was said on standard error, each thing once.
    said: Said,
}

impl Hosted {
    fn say(&mut self, note: impl Into<Note>) {
        self.said.say(note);
    }

    /// One look at the host, `timed` when it isn't a listener's or a fresh
    /// read's: journals what merged and what closed unmerged since the
    /// journal's last word, lets go of what a landed run held, and keeps a
    /// listener beside each pull request still open. Only the store's
    /// errors end it.
    pub fn pass(
        &mut self,
        root: &Path,
        config: &Config,
        store: &Store,
        timed: bool,
    ) -> Result<(), String> {
        let runs = self.look(root, config, store)?;
        self.listen(root, config, &runs, timed);
        Ok(())
    }

    /// [`Self::look`], again a few times while a pull request the host calls
    /// merged isn't proven to be: where the workers are chats, nothing looks
    /// again by itself, as the worker that heard the merge has ended.
    pub fn look_until_proven(
        &mut self,
        root: &Path,
        config: &Config,
        store: &Store,
    ) -> Result<(), String> {
        self.look(root, config, store)?;
        for _ in 0..PROOFS {
            if self.fresh.is_empty() {
                return Ok(());
            }
            std::thread::sleep(AGAIN);
            self.look(root, config, store)?;
        }
        Ok(())
    }

    /// [`Self::pass`] with no listener kept: the one look of `watch --now`
    /// (ticket 0097), which waits for nothing. Returns the runs it read.
    pub fn look(
        &mut self,
        root: &Path,
        config: &Config,
        store: &Store,
    ) -> Result<Vec<Heard>, String> {
        if config.land.to != Target::PullRequest {
            return Ok(Vec::new());
        }
        let reader = Reader::of(root, config);
        if !reader.reads() {
            self.say(format!(
                "{}: no pull request is watched here, and a merge is seen only by the next \
                 `land`, `step` or `status`. Name `land.pr_state` to have them watched",
                pull::NOBODY
            ));
            return Ok(Vec::new());
        }
        let events = store.events()?;
        let runs = runs(root, &events, matches!(reader, Reader::Command(_)));
        let branches: Vec<&str> = runs.iter().map(|r| r.branch.as_str()).collect();
        let states = states(root, config, &reader, &branches);
        let mut merges: Vec<&Heard> = Vec::new();
        let now = Instant::now();
        for (run, state) in runs.iter().zip(states) {
            let was = self.last.get(&run.branch).cloned();
            match &state {
                PrState::Unknown(why) => {
                    self.say(format!("{}'s pull request wasn't read: {why}", run.item));
                    continue;
                }
                PrState::Merged => {
                    merges.push(run);
                    if was != Some(PrState::Merged) {
                        // Its proof may come a little after the word.
                        self.fresh
                            .insert(run.branch.clone(), (now + AGAIN, now + FRESH));
                    }
                }
                PrState::Closed => {
                    self.fresh.remove(&run.branch);
                    // One closed before the run opened its own isn't its.
                    if run.open {
                        self.closed(root, store, run)?;
                    }
                }
                PrState::Open => {
                    let last = events.last().map_or(0, number);
                    self.open_at.insert(run.branch.clone(), last);
                }
                PrState::Missing => {}
            }
            self.last.insert(run.branch.clone(), state);
        }
        if !merges.is_empty() {
            self.landed(root, config, store, &merges)?;
        }
        Ok(runs)
    }

    /// Journals that `run`'s pull request closed, where it is its own: the
    /// run waits for its merge, it was seen open here, or it closed at a tip
    /// the run made, as when no watcher ran meanwhile.
    fn closed(&mut self, root: &Path, store: &Store, run: &Heard) -> Result<(), String> {
        let open_at = self.open_at.get(&run.branch).copied();
        let here = (run.branch.clone(), run.tip.clone());
        if known(&store.events()?, run, open_at.unwrap_or(0))
            || (open_at.is_none() && self.older.contains(&here))
        {
            return Ok(());
        }
        let pr = merged::ended_at(root, &run.branch, &run.tip);
        let made = pr.is_some() && run.from.as_ref().is_some_and(|from| *from != run.tip);
        if run.waits || open_at.is_some() || made {
            return closed(store, run, open_at.unwrap_or(0), pr);
        }
        self.older.insert(here);
        Ok(())
    }

    /// Journals the landing of each of `merges` proven to be its run's own,
    /// and lets go of what it held.
    fn landed(
        &mut self,
        root: &Path,
        config: &Config,
        store: &Store,
        merges: &[&Heard],
    ) -> Result<(), String> {
        if let Err(e) = git::fetch_main(root, refs::REMOTE, &config.land.main) {
            self.say(Note::because(&e, |e| {
                format!("{e}: a merge is looked for as last fetched")
            }));
        }
        let late: Vec<merged::Late> = merges
            .iter()
            .filter(|run| !run.open)
            .map(|run| merged::Late {
                start: run.start.clone(),
                tip: run.tip.clone(),
            })
            .collect();
        for note in merged::close_with(root, config, &late).notes {
            self.say(note);
        }
        let landed = landed_branches(&store.events()?);
        let now: BTreeSet<String> = merges
            .iter()
            .map(|run| run.branch.clone())
            .filter(|branch| landed.contains(branch))
            .collect();
        for branch in &now {
            self.fresh.remove(branch);
        }
        if !now.is_empty() {
            for note in settle(root, config, store, &now)? {
                self.say(note);
            }
        }
        Ok(())
    }

    /// A listener beside each of `runs` whose pull request is open, and
    /// none beside any other.
    fn listen(&mut self, root: &Path, config: &Config, runs: &[Heard], timed: bool) {
        self.listen_to(root, config, runs.iter().map(|r| r.branch.as_str()), timed);
    }

    /// [`Self::listen`] for `branches`.
    fn listen_to<'b>(
        &mut self,
        root: &Path,
        config: &Config,
        branches: impl Iterator<Item = &'b str>,
        timed: bool,
    ) {
        let Some(line) = &config.land.pr_wait else {
            return;
        };
        let open: BTreeSet<&str> = branches
            .filter(|b| self.last.get(*b) == Some(&PrState::Open))
            .collect();
        self.listeners.retain(|b, _| open.contains(b.as_str()));
        for branch in open {
            self.listeners
                .entry(branch.to_owned())
                .or_default()
                .listen(root, line, branch, timed);
        }
    }

    /// Waits until `until`, holding nothing. True, at once, when a listener
    /// exited or a fresh read says something new: look now.
    pub fn wait(&mut self, root: &Path, config: &Config, until: Instant) -> bool {
        loop {
            let mut heard = false;
            let mut gave_up = Vec::new();
            for (branch, listener) in &mut self.listeners {
                match listener.look() {
                    Ear::Heard => {
                        heard = true;
                        let now = Instant::now();
                        self.fresh
                            .insert(branch.clone(), (now + AGAIN, now + FRESH));
                    }
                    Ear::Failed if listener.failed >= FAILURES => gave_up.push(branch.clone()),
                    Ear::Quiet | Ear::Failed => {}
                }
            }
            for branch in gave_up {
                self.say(format!(
                    "`land.pr_wait` failed {FAILURES} times in a row for `{branch}`: its pull \
                     request is read every pass instead"
                ));
            }
            if heard || self.changed(root, config) {
                return true;
            }
            let left = until.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            std::thread::sleep(left.min(TICK));
        }
    }

    /// Whether a branch read again now is no longer open: the host caught
    /// up with what it told of.
    fn changed(&mut self, root: &Path, config: &Config) -> bool {
        let now = Instant::now();
        self.fresh.retain(|_, (_, until)| *until > now);
        let mut due = Vec::new();
        for (branch, (next, _)) in &mut self.fresh {
            if *next <= now {
                *next = now + AGAIN;
                due.push(branch.as_str());
            }
        }
        if due.is_empty() {
            return false;
        }
        states(root, config, &Reader::of(root, config), &due)
            .iter()
            .any(|state| matches!(state, PrState::Merged | PrState::Closed))
    }
}

/// How often [`until_ended`] reads the state with nothing heard.
const EVERY: Duration = Duration::from_secs(60);

/// Blocks until the pull request of `branch` merged or closed, and says
/// which (`pr <item> --wait`, ticket 0097): a worker in a chat of its own
/// waits so for its merge, in its own background, and its chat's ending
/// turn wakes the conductor. It journals nothing: that is the conductor's
/// next look, on proof.
pub fn until_ended(root: &Path, config: &Config, branch: &str) -> Result<String, String> {
    let reader = Reader::of(root, config);
    if config.land.to != Target::PullRequest || !reader.reads() {
        return Err(format!(
            "{}, so nothing here can wait for a merge: end without waiting, and the course's \
             next `step` or `status` sees it",
            pull::NOBODY
        ));
    }
    if matches!(reader, Reader::Command(_)) && !plain_branch(branch) {
        return Err(format!("`{branch}` can't be given to `land.pr_state`"));
    }
    let mut hosted = Hosted::default();
    let mut timed = true;
    loop {
        let state = states(root, config, &reader, &[branch]).pop();
        match state.unwrap_or_else(|| PrState::Unknown(pull::NOBODY.to_owned())) {
            PrState::Merged => return Ok("merged".to_owned()),
            PrState::Closed => return Ok("closed without merging".to_owned()),
            PrState::Missing => {
                return Err(format!(
                    "`{branch}` has no pull request: open it, then wait again"
                ));
            }
            PrState::Unknown(why) => {
                hosted.say(format!("{branch}'s pull request wasn't read: {why}"));
            }
            PrState::Open => {}
        }
        hosted.last.insert(branch.to_owned(), PrState::Open);
        hosted.listen_to(root, config, std::iter::once(branch), timed);
        timed = !hosted.wait(root, config, Instant::now() + EVERY);
    }
}

/// When a look at the host that starts now is given up.
fn limit() -> Instant {
    Instant::now() + Duration::from_secs(deadline::get().network_git)
}

/// Where the pull request of each of `branches` stands now, by `reader`.
fn states(root: &Path, config: &Config, reader: &Reader, branches: &[&str]) -> Vec<PrState> {
    let end = limit();
    let ask = |line: &str, branch: &str| asked(root, "land.pr_state", line, branch, end);
    reader
        .said(root, &config.land.main, branches, end, &ask)
        .into_iter()
        .map(|said| match said {
            Ok(out) => pr_word(&out).unwrap_or_else(|| {
                PrState::Unknown(format!(
                    "{} printed `{}`, not `open`, `merged`, `closed` or `none`",
                    reader.name(),
                    crate::prose::short(&out, 60)
                ))
            }),
            Err(e) => PrState::Unknown(e),
        })
        .collect()
}

/// Whether the journal has the close of `run`'s pull request at its tip,
/// after `E<open_at>`.
fn known(events: &[Event], run: &Heard, open_at: u64) -> bool {
    events.iter().filter(|e| number(e) > open_at).any(|e| {
        matches!(&e.kind, Kind::PullRequestClosed { start, tip, .. }
            if *start == run.start && *tip == run.tip)
    })
}

/// Journals that the host closed `run`'s pull request `pr` unmerged, once
/// for its tip since it was last read open, at `E<open_at>`.
fn closed(store: &Store, run: &Heard, open_at: u64, pr: Option<String>) -> Result<(), String> {
    let lock = store.lock()?;
    let events = lock.events()?;
    // Another watcher wrote it, or the run ended, while this one looked.
    if known(&events, run, open_at) || !open_starts(&events).iter().any(|s| s.id == run.start) {
        return Ok(());
    }
    lock.append(
        Kind::PullRequestClosed {
            item: run.item.clone(),
            start: run.start.clone(),
            tip: run.tip.clone(),
            pr,
        },
        &Writer {
            branch: Some(run.branch.clone()),
            head: Some(run.tip.clone()),
            unreadable: None,
        },
    )?;
    Ok(())
}

/// Lets go of what landed runs still hold: their claims here and on
/// `origin`, whoever wrote the `finish landed`, and the land lock where a
/// push of `branches`, just landed, holds it. The notes to say.
pub fn settle(
    root: &Path,
    config: &Config,
    store: &Store,
    branches: &BTreeSet<String>,
) -> Result<Vec<Note>, String> {
    let kept = claim::release_landed(store, root, &Writer::here(root))?;
    let mut notes: Vec<Note> = kept.into_iter().map(Note::from).collect();
    match land::free_landed(root, config, store, branches) {
        Ok(note) => notes.extend(note),
        Err(e) => notes.push(Note::because(&e, |e| {
            format!("the land lock wasn't looked at: {e}")
        })),
    }
    Ok(notes)
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = "(version: 1, commands: (items: \"list\", footprint: \"footprint {id}\", \
        conflicts: \"conflicts {ids}\", checks: [\"check\"]), land: (to: PullRequest, pr_state: Some(\"state {branch}\")))";

    /// What `origin` refuses at each pass is said once, though git words it
    /// anew each time (ticket 0265).
    #[test]
    fn a_refusal_is_said_once_however_git_words_it() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-hosted-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        let git = |args: &[&str]| git::text(&dir, args).unwrap_or_else(|e| panic!("{e}"));
        git(&["init", "--quiet"]);
        let config = crate::config::parse(CONFIG).unwrap_or_else(|e| panic!("{e}"));
        let store = Store::at(dir.join("store")).unwrap_or_else(|e| panic!("{e}"));
        let mut hosted = Hosted::default();
        let mut reasons = BTreeSet::new();
        for gone in ["gone-1", "gone-2"] {
            git(&["config", "remote.origin.url", gone]);
            let refused = git::fetch_main(&dir, refs::REMOTE, "main");
            reasons.insert(
                refused
                    .err()
                    .unwrap_or_else(|| panic!("{gone} was fetched")),
            );
            hosted
                .landed(&dir, &config, &store, &[])
                .unwrap_or_else(|e| panic!("{e}"));
            let branches = BTreeSet::from(["a".to_owned()]);
            let notes = settle(&dir, &config, &store, &branches).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(notes.len(), 1, "{notes:?}");
            for note in notes {
                hosted.say(note);
            }
        }
        assert_eq!(reasons.len(), 2, "{reasons:?}");
        // The fetch of `main`, and the look at the land lock.
        assert_eq!(hosted.said.count(), 2, "{:?}", hosted.said);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A branch a shell reads as more than one word never reaches
    /// `land.pr_wait`, whoever asks for it.
    #[test]
    fn a_branch_that_isnt_plain_is_given_to_no_command() {
        let mut listener = Listener::default();
        listener.listen(Path::new("."), "exit 0", "x;exit", true);
        assert!(listener.child.is_none());
        assert_eq!(listener.failed, 0);
    }
}
