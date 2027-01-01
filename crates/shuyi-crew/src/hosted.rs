//! The watcher's ear on the host (ticket 0134): `watch --until-event` hears
//! a pull request of the course merge or close by itself, whoever ended it
//! and whether or not the worker's session is alive.
//!
//! The project's `land.pr_state` says where a branch's pull request stands
//! and `land.pr_wait` blocks until something about it changes; without the
//! first, Shuyi Crew reads the state itself where `origin` is on
//! `github.com` ([`crate::pull`], ticket 0254). The watcher reads the state
//! of every run it listens for at its start and at each timed pass, and
//! keeps one `land.pr_wait` running beside each open pull request, whose
//! exit means only "look now". On GitHub, with no command named, it keeps
//! listeners of its own ([`crate::listen`], ticket 0255), and tells of a
//! conflict, a failed check and all checks finished too. One added to the
//! course with no item (ticket 0256) is heard there as any other; its end
//! only takes it off the course.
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
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use shuyi_crew::deadline;
use shuyi_crew::fix::{PrState, pr_word};
use shuyi_crew_plan::Target;

use crate::config::Config;
use crate::course::AddedPr;
use crate::fix_cmd::plain_branch;
use crate::github::{self, Depth, Pr, Sought};
use crate::joined;
use crate::landing::number;
use crate::listen::{self, Listen, Open, Waker};
use crate::note::{Note, Said};
use crate::pull::{self, Reader};
use crate::ready::asked;
use crate::run::ProjectCommand;
use crate::store::{
    At, Event, GivenBranch, Kind, Outcome, Store, Waits, Watched, WatcherRecord, Writer,
    landed_branches, open_starts, start_item, waits,
};
use crate::unwatched::OpenPr;
use crate::{claim, git, land, merged, refs, scope, unwatched, watch};

/// How long after a listener's exit the host's answer may be an old one.
const FRESH: Duration = Duration::from_secs(90);

/// Between two reads in that time.
const AGAIN: Duration = Duration::from_secs(5);

/// The looks more that `watch --now` gives a merge's proof.
const PROOFS: u32 = 4;

/// How often a wait looks at its listeners.
const TICK: Duration = Duration::from_millis(200);

/// The longest a wait goes without a look at whether another watcher takes
/// over, and at what listeners ended.
const CHECK: Duration = Duration::from_secs(2);

/// How long every check must have been over, and no other begun, before all
/// are said to have finished.
const DONE: Duration = Duration::from_secs(10);

/// When a read that failed is tried again.
const UNREAD: Duration = Duration::from_secs(15);

/// Between two reads while a check runs: GitHub tells of a suite that ended,
/// and of no check that failed before that.
const RUNNING: Duration = Duration::from_secs(15);

/// The words of a `pull-request-changed` event's change.
const CONFLICT: &str = "conflict";
const FAILED: &str = "check-failed";
const FINISHED: &str = "checks-finished";

/// The failures in a row after which a branch is only read on time.
const FAILURES: u32 = 3;

/// A listener that heard something sooner than this so many times in a row
/// is started again only at the next timed pass, so one that never blocks
/// costs no more than none.
const SOON: Duration = Duration::from_secs(2);

/// A run whose pull request is listened for, or a pull request with no item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Heard {
    /// Its item, or `#<n>` of one that has none.
    item: String,
    /// Its last start, or its `pull-request-added`.
    start: String,
    /// Its branch, or `#<n>` again: two may have one branch.
    branch: String,
    /// The pull request itself, where it has no item (ticket 0256).
    added: Option<AddedPr>,
    /// Its branch's tip here.
    tip: String,
    /// The commit it started at, when its start says.
    from: Option<String>,
    /// Whether that start is open.
    open: bool,
    /// Whether it only waits for its pull request's merge.
    waits: bool,
}

impl Heard {
    fn with_no_item(added: AddedPr) -> Self {
        Self {
            item: added.id(),
            start: added.event.clone(),
            branch: added.id(),
            tip: String::new(),
            from: None,
            open: true,
            waits: false,
            added: Some(added),
        }
    }

    /// What its pull request is found by: its tip too, once it made one.
    fn sought(&self) -> Sought<'_> {
        let made = self.from.as_ref().is_some_and(|from| *from != self.tip);
        Sought {
            branch: &self.branch,
            number: self.added.as_ref().map(|a| a.number),
            open: None,
            unread: false,
            tip: made.then_some(self.tip.as_str()),
        }
    }
}

/// The runs to listen for: each of the course's items' last start on its
/// branch, whatever became of its session, but one that landed. With no
/// course, this clone's open starts, and a closed one only while `origin`
/// has its branch. A branch whose name isn't `plain` is left out where it
/// would be put in a command's line, and so is a pull request with no item,
/// which no command is given.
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
            added: None,
        });
    }
    if !plain {
        let added = crate::course::added(events).into_iter();
        found.extend(added.map(Heard::with_no_item));
    }
    found
}

/// The item of the course that has the open pull request `pr` of `repo`, if
/// one has: another one of its branch, into another base, is not its.
pub fn item_of(
    root: &Path,
    repo: &str,
    events: &[Event],
    pr: &Pr,
) -> Result<Option<String>, String> {
    let given = crate::course::now(events).map_or_else(Vec::new, |c| c.branches);
    let own = |h: &Heard| {
        h.added.is_none() && (h.branch == pr.branch || h.sought().tip == Some(pr.head.commit()))
    };
    let item = match runs(root, events, false).into_iter().find(own) {
        Some(run) => run.item,
        None => match given.into_iter().find(|g| g.branch == pr.branch) {
            Some(GivenBranch {
                item, pr: Some(n), ..
            }) => return Ok((n == pr.number).then_some(item)),
            Some(given) => given.item,
            None => return Ok(None),
        },
    };
    let prs = github::of_branch(root, repo, &pr.branch, limit())?;
    let its = github::current(&prs).is_some_and(|its| its.number == pr.number);
    Ok(its.then_some(item))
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

/// How a wait ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Woke {
    /// Its time came.
    Due,
    /// Something was heard, or is to be read again: look now.
    Look,
    /// The branches' pass is over (ticket 0291): the host told of nothing.
    Passed,
    /// Another watcher waits to take over.
    Replaced,
}

/// Something about an open pull request's head that is to be told.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Change {
    run: Heard,
    pr: Pr,
    kind: &'static str,
    what: String,
}

impl Change {
    /// Its event, and what writes it: the pull request's head.
    fn event(self) -> (Kind, Writer) {
        let commit = self.pr.head.commit().to_owned();
        let branch = match &self.run.added {
            Some(_) => self.pr.branch,
            None => self.run.branch,
        };
        let writer = Writer {
            branch: Some(branch),
            head: Some(commit.clone()),
            unreadable: None,
        };
        let kind = Kind::PullRequestChanged {
            item: self.run.item,
            title: self.run.added.map(|added| added.title),
            start: self.run.start,
            pr: self.pr.url,
            commit,
            change: self.kind.to_owned(),
            what: self.what,
        };
        (kind, writer)
    }
}

/// When something is read again, and until when.
type Again = (Instant, Instant);

/// How much of the course's pull requests a look at GitHub reads (ticket
/// 0294).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Extent {
    /// Each one, found by its branch: another one of that may be the one now.
    #[default]
    Anew,
    /// Each one, by its number where that is known.
    All,
    /// Those due by themselves ([`Hosted::is_due`]): nothing was told of the
    /// others.
    Due,
}

/// Whether the main chat's own pull requests were looked for (ticket 0295)
/// since the last timed pass.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Own {
    #[default]
    Looked,
    Due,
}

/// What a watcher keeps of the host from pass to pass.
#[derive(Debug, Default)]
pub struct Hosted {
    /// Shuyi Crew's own listeners, on GitHub.
    listen: Listen,
    /// Each branch's open pull request as GitHub last had it, and its run.
    open: BTreeMap<String, (Heard, Pr)>,
    /// The branches that couldn't be read at the last look.
    unread: BTreeSet<String>,
    /// Of those, the pull request of each this watcher never read, as the
    /// watcher's record has it: it is listened for all the same.
    recorded: BTreeMap<String, Open>,
    /// The branches the last look read.
    seen: BTreeSet<String>,
    /// How much the next look reads.
    extent: Extent,
    /// When to look again at every one, as what was read is known to be old.
    afresh: Option<Instant>,
    /// The heads whose checks all ended: how that is said, and since when.
    done: BTreeMap<String, (String, Instant)>,
    /// When to look again of itself, at the soonest.
    next: Option<Instant>,
    /// After a listener's word, as the host's answer may be an old one.
    word: Option<Again>,
    /// Whether it keeps listeners of its own, and doesn't only look once.
    hears: bool,
    /// Whether what a verdict hangs on may have changed.
    stirred: bool,
    /// Whether the listeners are still to be looked after, put off for
    /// something to tell.
    owed: bool,
    listeners: BTreeMap<String, Listener>,
    /// Each branch's last state read.
    last: BTreeMap<String, PrState>,
    /// The journal's last event when each branch was last read open.
    open_at: BTreeMap<String, u64>,
    /// The branches, each at a tip, whose closed pull request isn't their
    /// run's.
    older: BTreeSet<(String, String)>,
    /// The branches whose state is read again: when next, and until when.
    fresh: BTreeMap<String, Again>,
    /// How much of the journal was looked through for a pull request added
    /// or dropped.
    journal: Option<u64>,
    /// Whether the main chat's own pull requests are still to be looked for.
    own: Own,
    /// What was said on standard error, each thing once.
    said: Said,
    /// The course of chats its watcher was started beside (ticket 0258).
    beside: Option<String>,
}

impl Hosted {
    /// Of the watcher beside `course`, a course of chats.
    pub fn beside(course: &str) -> Self {
        Self {
            beside: Some(course.to_owned()),
            ..Self::default()
        }
    }

    /// Says `note` on standard error, once a watcher.
    pub fn say(&mut self, note: impl Into<Note>) {
        self.said.say(note);
    }

    /// What ends a [`Self::wait`] from another thread, where what it asks
    /// has something to say.
    pub fn waker(&self) -> Waker {
        self.listen.waker()
    }

    /// One look at the host, `timed` when it isn't a listener's or a fresh
    /// read's: journals what merged and what closed unmerged since the
    /// journal's last word, lets go of what a landed run held, and keeps a
    /// listener beside each pull request still open. Only the store's
    /// errors end it. True when the journal has something new to wake for.
    pub fn pass(
        &mut self,
        root: &Path,
        config: &Config,
        store: &Store,
        timed: bool,
    ) -> Result<bool, String> {
        self.journal.get_or_insert_with(|| store.journal_end());
        if timed {
            self.extent = Extent::Anew;
        }
        let before = store.events()?.last().map_or(0, number);
        let runs = if let Reader::GitHub(_) = Reader::of(root, config) {
            self.hear(root, config, store)?
        } else {
            let runs = self.look(root, config, store)?;
            self.listen(root, config, &runs, timed);
            // What the project's own commands say may have changed any time.
            self.stirred = true;
            runs
        };
        // What was cut short says nothing sure of any of them.
        if deadline::is_spent() {
            return Ok(!watch::after(&store.events()?, before).is_empty());
        }
        // The watcher goes on without its record.
        let last = store.watcher_record();
        let mut record = self.record(&runs).after(last.as_ref());
        record.began = last.and_then(|r| r.began);
        if let Err(e) = store.set_watcher_record(&record) {
            self.say(e);
        }
        let news = !watch::after(&store.events()?, before).is_empty();
        if timed {
            self.own = Own::Due;
        }
        // After what ended, and never before it is told. What joins is heard
        // by the next look, which its event calls for.
        if self.own == Own::Due && !news && !deadline::is_shared() {
            self.own = Own::Looked;
            self.join(root, config, store);
        }
        Ok(news)
    }

    /// Puts the main chat's own pull requests on the course (ticket 0295).
    fn join(&mut self, root: &Path, config: &Config, store: &Store) {
        if let Err(e) = joined::look(root, config, store) {
            self.say(Note::because(&e, |e| format!("{}: {e}", joined::UNREAD)));
        }
    }

    /// [`Self::pass`] on GitHub, by Shuyi Crew's own listeners: a merge and
    /// a close first, then what changed about those still open.
    fn hear(&mut self, root: &Path, config: &Config, store: &Store) -> Result<Vec<Heard>, String> {
        let events = store.events()?;
        let before = events.last().map_or(0, number);
        let known = runs(root, &events, false);
        if deadline::is_spent() {
            return Ok(known);
        }
        if known.is_empty() {
            self.open.clear();
            self.recorded.clear();
            self.owed = !self
                .listen
                .tend(root, Vec::new(), false, deadline::is_shared());
            self.listen.rest();
            return Ok(known);
        }
        self.hears = true;
        if !deadline::is_shared() {
            self.listen.probe(root);
        }
        let mut runs = known;
        if !self.listen.by_git() {
            runs = self.look(root, config, store)?;
            let unsettled = |(_, pr): &(Heard, Pr)| pr.head.is_unsettled();
            if self.open.values().any(unsettled) || !self.unread.is_empty() {
                self.sooner(UNREAD);
            }
        }
        if self.listen.by_git() {
            self.by_git(root, config, store, &runs)?;
        } else {
            self.changes(root, store)?;
            let open = self
                .open
                .values()
                .map(|(_, pr)| Open {
                    number: pr.number,
                    url: pr.url.clone(),
                })
                .chain(self.recorded.values().cloned())
                .collect();
            let verdicts = config.land.pr_ready.is_some();
            // Something to tell waits, now or since: what can be put off is.
            let news = !watch::after(&store.events()?, before).is_empty();
            let hurry = news || deadline::is_shared();
            self.owed = !self.listen.tend(root, open, verdicts, hurry);
        }
        self.news(root, store)?;
        Ok(runs)
    }

    /// What was waited for is gathered: the listeners are looked after soon,
    /// should this watcher go on.
    pub fn gathered(&mut self) {
        if std::mem::take(&mut self.owed) {
            self.sooner(TICK);
        }
    }

    /// Looks again in `span`, or before.
    fn sooner(&mut self, span: Duration) {
        let at = Instant::now() + span;
        self.next = Some(self.next.map_or(at, |next| next.min(at)));
    }

    /// Says, and journals, that live watching stopped or is back.
    fn news(&mut self, root: &Path, store: &Store) -> Result<(), String> {
        if self.listen.news(&store.events()?).is_empty() {
            return Ok(());
        }
        let writer = Writer::here(root);
        let lock = store.lock()?;
        for news in self.listen.news(&lock.events()?) {
            eprintln!("shuyi-crew: {}", news.line);
            let kind = Kind::Watching {
                live: news.live,
                why: news.why,
                prs: news.prs,
                line: news.line,
            };
            lock.append(kind, &writer)?;
        }
        Ok(())
    }

    /// Journals what changed about the head of each open pull request, as
    /// this look had it: once for a commit and a change, and only while that
    /// commit is the head.
    fn changes(&mut self, root: &Path, store: &Store) -> Result<(), String> {
        let events = store.events()?;
        let now = Instant::now();
        let mut found: Vec<Change> = Vec::new();
        self.done
            .retain(|_, (_, since)| since.elapsed() < DONE * 30);
        for (branch, (run, pr)) in &self.open {
            // What an earlier look had says nothing of now.
            if !self.seen.contains(branch) {
                continue;
            }
            let mut add = |kind: &'static str, what: String| {
                let change = Change {
                    run: run.clone(),
                    pr: pr.clone(),
                    kind,
                    what,
                };
                if !told(&events, &change) {
                    found.push(change);
                }
            };
            if !was_told(&events, pr, CONFLICT)
                && github::conflicts(root, pr, limit()) == Some(true)
            {
                add(CONFLICT, pr.base.clone());
            }
            let failed = pr.head.failed();
            if let Some(failed) = &failed {
                add(FAILED, failed.clone());
            }
            let head = format!("{} {}", pr.url, pr.head.commit());
            let Some(count) = pr.head.finished() else {
                self.done.remove(&head);
                continue;
            };
            let count = match count {
                1 => "1 check".to_owned(),
                n => format!("{n} checks"),
            };
            let what = failed.map_or_else(
                || format!("{count}, none failed"),
                |failed| format!("{count}, failed: {failed}"),
            );
            let since = match self.done.get(&head) {
                Some((was, since)) if *was == what => *since,
                _ => now,
            };
            self.done.insert(head, (what.clone(), since));
            if now.saturating_duration_since(since) >= DONE {
                add(FINISHED, what);
            }
        }
        if let Some(left) = self.confirming(&events) {
            self.sooner(left);
        }
        if self.open.values().any(|(_, pr)| pr.head.running()) {
            self.sooner(RUNNING);
        }
        if found.is_empty() {
            return Ok(());
        }
        let heads = match heads(root, &found) {
            Ok(heads) => heads,
            Err(e) => {
                self.say(Note::because(&e, |e| {
                    format!("{e}: what changed is looked at again")
                }));
                self.afresh = Some(Instant::now() + AGAIN);
                return Ok(());
            }
        };
        let lock = store.lock()?;
        let events = lock.events()?;
        for change in found {
            let commit = change.pr.head.commit();
            if heads.get(&change.pr.branch).map(String::as_str) != Some(commit) {
                // It was pushed again meanwhile: nothing is said of the old.
                self.afresh = Some(Instant::now() + AGAIN);
                continue;
            }
            // Another watcher may have written it while this one looked, or
            // the pull request been dropped.
            let added = change.run.added.as_ref();
            let dropped = added.is_some_and(|a| !crate::course::added(&events).contains(a));
            if dropped || told(&events, &change) {
                continue;
            }
            let (kind, writer) = change.event();
            lock.append(kind, &writer)?;
        }
        Ok(())
    }

    /// How long until the checks of a head that all ended are looked at once
    /// more, where that is still to be told.
    fn confirming(&self, events: &[Event]) -> Option<Duration> {
        self.open
            .values()
            .filter_map(|(_, pr)| self.confirms(pr, events))
            .min()
    }

    /// [`Self::confirming`], of `pr` alone.
    fn confirms(&self, pr: &Pr, events: &[Event]) -> Option<Duration> {
        let head = format!("{} {}", pr.url, pr.head.commit());
        let (what, since) = self.done.get(&head)?;
        // Its time may pass between two readings of the clock: it is
        // over once it was told, or was never to be.
        let waits =
            since.elapsed() < DONE * 3 && last_told(events, pr, FINISHED) != Some(what.as_str());
        waits.then(|| DONE.saturating_sub(since.elapsed()).max(TICK))
    }

    /// Whether the verdicts are to be read now: something they hang on may
    /// have changed since they were last. While all checks are being seen
    /// to have finished, that waits, so both are told in one wake.
    pub fn verdicts_due(&mut self, store: &Store, asked: bool, news: bool) -> Result<bool, String> {
        self.stirred |= asked;
        if !self.stirred || (!news && self.confirming(&store.events()?).is_some()) {
            return Ok(false);
        }
        self.stirred = false;
        Ok(true)
    }

    /// Looks for merges with git alone, where `gh` can't be asked.
    fn by_git(
        &mut self,
        root: &Path,
        config: &Config,
        store: &Store,
        runs: &[Heard],
    ) -> Result<(), String> {
        // Git alone doesn't know a pull request by its number.
        let all: Vec<&Heard> = runs.iter().filter(|r| r.added.is_none()).collect();
        self.landed_by(root, config, store, &all, &|late| {
            merged::close_by_git(root, config, store, late)
        })
    }

    /// Deletes the subscriptions of ended pull requests, whoever reads those
    /// here, where that is due ([`Listen::tidy`]), in `most` at most.
    pub fn tidy(&mut self, root: &Path, most: Duration) {
        self.listen.tidy(root, most);
    }

    /// What this watcher says of itself: how each open pull request of
    /// `runs` is watched.
    fn record(&self, runs: &[Heard]) -> WatcherRecord {
        let watched = |run: &Heard| {
            let pr = self.open.get(&run.branch).map(|(_, pr)| pr);
            let by_command = || match self.listeners.get(&run.branch) {
                Some(listener) if listener.child.is_some() => ("live", None),
                Some(_) => ("polled", Some("stream")),
                None => ("polled", Some("no-listener")),
            };
            let (heard, why) = if let Some(off) = self.listen.off().filter(|_| self.listen.by_git())
            {
                let heard = if run.added.is_some() { "no" } else { "polled" };
                (heard, Some(off))
            } else if self.unread.contains(&run.branch) {
                match self.number(&run.branch) {
                    Some(number) if self.listen.hears(number) => ("live", None),
                    _ => ("no", Some("unread")),
                }
            } else if let Some(pr) = pr {
                self.listen.how(pr.number)
            } else if run.added.is_none() && self.last.get(&run.branch) == Some(&PrState::Open) {
                by_command()
            } else {
                return None;
            };
            Some(Watched {
                item: run.item.clone(),
                branch: (run.added.as_ref())
                    .map_or(&run.branch, |a| &a.branch)
                    .clone(),
                pr: pr.map(|pr| pr.url.clone()).or_else(|| {
                    let recorded = self.recorded.get(&run.branch);
                    recorded.map(|open| open.url.clone())
                }),
                heard: heard.to_owned(),
                why: why.map(str::to_owned),
                since: None,
            })
        };
        WatcherRecord {
            session: session(self.beside.as_deref()),
            process: std::process::id(),
            looked: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs()),
            course: self.beside.clone(),
            began: None,
            at: None,
            prs: runs.iter().filter_map(watched).collect(),
        }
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
        self.join(root, config, store);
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
        let states = self.states_of(root, config, store, &reader, &events, &runs);
        let mut merges: Vec<&Heard> = Vec::new();
        let now = Instant::now();
        for (run, state) in runs.iter().zip(states) {
            // Not read now: what was last read stands.
            let Some(state) = state else {
                continue;
            };
            let was = self.last.get(&run.branch).cloned();
            let ended = matches!(state, PrState::Merged | PrState::Closed);
            if ended && was == Some(PrState::Open) {
                self.listen.ended();
            }
            if let (Some(added), PrState::Merged | PrState::Closed) = (&run.added, &state) {
                over(root, store, added, state == PrState::Merged)?;
                self.last.insert(run.branch.clone(), state);
                continue;
            }
            match &state {
                // What `gh` lacks is said once, by the listeners.
                PrState::Unknown(_) if self.hears && self.listen.by_git() => continue,
                // Cut short, it is read again by the next pass.
                PrState::Unknown(_) if deadline::is_shared() => continue,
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
                        self.closed(root, store, &events, run)?;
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

    /// Where the pull request of each of `runs` stands now, by `reader`:
    /// GitHub's own answer is kept whole, for what it says of an open one.
    /// `None` for one that isn't read now ([`Self::is_due`]).
    fn states_of(
        &mut self,
        root: &Path,
        config: &Config,
        store: &Store,
        reader: &Reader,
        events: &[Event],
        runs: &[Heard],
    ) -> Vec<Option<PrState>> {
        let Reader::GitHub(repo) = reader else {
            let branches: Vec<&str> = runs.iter().map(|r| r.branch.as_str()).collect();
            let states = states(root, config, reader, &branches);
            return states.into_iter().map(Some).collect();
        };
        let due: BTreeSet<&str> = runs
            .iter()
            .filter(|run| self.extent != Extent::Due || self.is_due(run, events))
            .map(|run| run.branch.as_str())
            .collect();
        let sought: Vec<Sought<'_>> = runs
            .iter()
            .filter(|run| due.contains(run.branch.as_str()))
            .map(|run| Sought {
                open: self
                    .number(&run.branch)
                    .filter(|_| self.extent != Extent::Anew),
                unread: self.failed(&run.branch),
                ..run.sought()
            })
            .collect();
        let taken = merged::branches_of_runs(events);
        let mut read = github::read_runs(root, repo, &sought, &taken, Depth::Checks, limit());
        let was = std::mem::take(&mut self.open);
        let mut recorded = std::mem::take(&mut self.recorded);
        let mut record = None;
        self.unread.clear();
        self.seen.clear();
        let mut states = Vec::new();
        for run in runs {
            if !due.contains(run.branch.as_str()) {
                if let Some((_, pr)) = was.get(&run.branch) {
                    let known = (run.clone(), pr.clone());
                    self.open.insert(run.branch.clone(), known);
                }
                states.push(None);
                continue;
            }
            let prs = read
                .remove(&run.branch)
                .unwrap_or_else(|| Err("GitHub's answer leaves it out".to_owned()));
            let said = match prs {
                Ok(prs) => {
                    self.seen.insert(run.branch.clone());
                    let pr = github::current(&prs);
                    if let Some(pr) = pr.filter(|pr| pr.state == github::State::Open) {
                        let now = (run.clone(), pr.clone());
                        self.open.insert(run.branch.clone(), now);
                    }
                    Ok(pr.map_or_else(|| "none".to_owned(), |pr| pr.answer(&config.land.main)))
                }
                Err(e) => {
                    // It is still listened for.
                    if let Some(known) = was.get(&run.branch) {
                        self.open.insert(run.branch.clone(), known.clone());
                    } else if let Some(open) = recorded.remove(&run.branch).or_else(|| {
                        let record = record.get_or_insert_with(|| store.watcher_record());
                        open_in(record.as_ref()?, run, repo)
                    }) {
                        self.recorded.insert(run.branch.clone(), open);
                    }
                    self.unread.insert(run.branch.clone());
                    Err(e)
                }
            };
            states.push(Some(state(reader, said)));
        }
        // One an item has now is that item's: told of once.
        let items: BTreeSet<u64> = (self.open.values())
            .filter(|(run, _)| run.added.is_none())
            .map(|(_, pr)| pr.number)
            .collect();
        self.open
            .retain(|_, (run, pr)| run.added.is_none() || !items.contains(&pr.number));
        self.stirred |= was != self.open;
        if self.hears && !self.unread.is_empty() && !deadline::is_shared() {
            self.listen.unread(root);
        }
        states
    }

    /// The number of the pull request of `branch`, open as far as is known.
    fn number(&self, branch: &str) -> Option<u64> {
        let read = self.open.get(branch).map(|(_, pr)| pr.number);
        read.or_else(|| self.recorded.get(branch).map(|open| open.number))
    }

    /// Whether the last read of `branch` failed, or that of its checks.
    fn failed(&self, branch: &str) -> bool {
        let missed = |(_, pr): &(Heard, Pr)| pr.head.missed();
        self.unread.contains(branch) || self.open.get(branch).is_some_and(missed)
    }

    /// Whether `run`'s pull request is read by a look that nothing was told
    /// of (ticket 0294): it wasn't read, or its checks are still to be had, no
    /// listener hears it, a check of it runs, or its checks are being seen to
    /// have finished.
    fn is_due(&self, run: &Heard, events: &[Event]) -> bool {
        if self.failed(&run.branch) {
            return true;
        }
        match self.open.get(&run.branch) {
            Some((_, pr)) => {
                pr.head.is_unsettled()
                    || pr.head.running()
                    || !self.listen.hears(pr.number)
                    || self.confirms(pr, events).is_some()
            }
            // One an item has is that item's.
            None => !self.last.contains_key(&run.branch),
        }
    }

    /// Journals that `run`'s pull request closed, where it is its own: the
    /// run waits for its merge, it was seen open here, or it closed at a tip
    /// the run made, as when no watcher ran meanwhile.
    fn closed(
        &mut self,
        root: &Path,
        store: &Store,
        events: &[Event],
        run: &Heard,
    ) -> Result<(), String> {
        let open_at = self.open_at.get(&run.branch).copied();
        let here = (run.branch.clone(), run.tip.clone());
        if known(&store.events()?, run, open_at.unwrap_or(0))
            || (open_at.is_none() && self.older.contains(&here))
        {
            return Ok(());
        }
        let taken = merged::branches_of_runs(events);
        let pr = merged::ended_at(root, run.sought(), &run.tip, &taken);
        if pr.is_none() && deadline::is_spent() {
            // The next look says which it was.
            return Ok(());
        }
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
        self.landed_by(root, config, store, merges, &|late| {
            merged::close_with(root, config, late).notes
        })
    }

    /// [`Self::landed`], `prove` writing each landing it can prove, given
    /// the runs that were closed before.
    fn landed_by(
        &mut self,
        root: &Path,
        config: &Config,
        store: &Store,
        merges: &[&Heard],
        prove: &dyn Fn(&[merged::Late]) -> Vec<String>,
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
        for note in prove(&late) {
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
            // Half a landing would be worse than a late line.
            let _own = deadline::alone();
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

    /// Waits until `until`, holding nothing; ends at once when a listener
    /// says something, when a fresh read does or is due, when a pull request
    /// is added to the course in `store` or dropped, or when `word` says that
    /// another watcher takes over or that the branches' pass is over.
    pub fn wait(
        &mut self,
        root: &Path,
        config: &Config,
        store: Option<&Store>,
        until: Instant,
        word: &dyn Fn() -> Option<Woke>,
    ) -> Woke {
        self.extent = Extent::All;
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
            // First, so that however much there is to look at, another can.
            let word = word();
            if word == Some(Woke::Replaced) {
                return Woke::Replaced;
            }
            let journal = store.zip(self.journal.as_mut());
            let joined = journal.is_some_and(|(store, from)| store.pull_requests_since(from));
            if joined || heard || self.changed(root, config) || self.own_word() {
                return Woke::Look;
            }
            if let Some(word) = word {
                return word;
            }
            let now = Instant::now();
            if until <= now {
                return Woke::Due;
            }
            let own = [
                self.next,
                self.afresh,
                self.word.map(|(next, _)| next),
                self.listen.due(),
            ];
            let soonest = own.into_iter().flatten().fold(until, Instant::min);
            let span = soonest.saturating_duration_since(now);
            if self.listeners.is_empty() {
                // A listener of Shuyi Crew's own ends it by a word.
                self.listen.wait(span.clamp(TICK / 10, CHECK));
            } else {
                std::thread::sleep(span.min(TICK));
            }
        }
    }

    /// Whether to look now: one of Shuyi Crew's own listeners said something,
    /// or a time this watcher set itself has come.
    fn own_word(&mut self) -> bool {
        let heard = self.listen.heard();
        let now = Instant::now();
        if heard.event {
            self.stirred = true;
            self.word = Some((now + AGAIN, now + FRESH));
        }
        let again = match &mut self.word {
            Some((next, _)) if *next <= now => {
                *next = now + AGAIN;
                true
            }
            _ => false,
        };
        self.word = self.word.filter(|(next, until)| next < until);
        let next = self.next.is_some_and(|at| at <= now);
        if next {
            self.next = None;
        }
        let afresh = self.afresh.is_some_and(|at| at <= now);
        if afresh {
            self.afresh = None;
        }
        let look = heard.look || again || next || afresh;
        if look {
            // Told of nothing, only what isn't heard is read.
            let told = heard.event || heard.attached || again || afresh;
            self.extent = if told { Extent::All } else { Extent::Due };
        }
        look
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
        let reader = Reader::of(root, config);
        // One read by the look itself is as good as one before it.
        if matches!(reader, Reader::GitHub(_)) {
            return true;
        }
        states(root, config, &reader, &due)
            .iter()
            .any(|state| matches!(state, PrState::Merged | PrState::Closed))
    }
}

/// How often [`until_ended`] reads the state with nothing heard.
const EVERY: Duration = Duration::from_secs(60);

/// Between two looks at the journal while a watcher hears the pull request.
const JOURNAL: Duration = Duration::from_millis(500);

/// Waits for the journal's word of how the pull request of the run of
/// `start` ended, past the event `E<n>` for one that closed, while a live
/// watcher hears it (ticket 0258). `None` once none does.
fn journaled_end(store: &Store, start: &Event, n: u64) -> Result<Option<&'static str>, String> {
    let branch = start.branch.as_deref().unwrap_or_default();
    let mut read = None;
    loop {
        // Before the journal, as what ended is journaled before the watcher
        // lets go of it.
        let heard = unwatched::hears(store, branch);
        let len = store.journal_len();
        if read != Some(len) {
            read = Some(len);
            let events = store.events()?;
            if let Some(said) = ended_in(&events, start, n) {
                return Ok(Some(said));
            }
        }
        if !heard {
            return Ok(None);
        }
        std::thread::sleep(JOURNAL);
    }
}

/// How the pull request of the run of `start` ended, by `events`: a landing
/// Shuyi Crew proved. One written by hand says nothing of the host.
fn ended_in(events: &[Event], start: &Event, n: u64) -> Option<&'static str> {
    let at = events.iter().position(|e| e.id == start.id)?;
    let proven = |e: &Event| {
        matches!(&e.kind, Kind::Finish { outcome, start: Some(s), why, .. }
            if *s == start.id
                && Outcome::read(outcome) == Outcome::Landed
                && merged::closed_here(why.as_deref()))
    };
    if events[at..].iter().any(proven) {
        return Some("merged");
    }
    watch::after(events, n)
        .iter()
        .any(|e| matches!(&e.kind, Kind::PullRequestClosed { start: s, .. } if *s == start.id))
        .then_some("closed without merging")
}

/// Blocks until the pull request of the run of `start` merged or closed, and says
/// which (`pr <item> --wait`, ticket 0097): a worker in a chat of its own
/// waits so for its merge, in its own background, and its chat's ending
/// turn wakes the conductor. It journals nothing: that is the conductor's
/// next look, on proof. While a watcher hears that pull request, it waits on
/// the journal, and listens itself only when none does (ticket 0258).
pub fn until_ended(
    root: &Path,
    config: &Config,
    store: &Store,
    start: &Event,
) -> Result<String, String> {
    let branch = start.branch.as_deref().unwrap_or_default();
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
        let last = store.events()?.last().map_or(0, number);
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
        if unwatched::hears(store, branch) {
            // Its own listener, from before, ends.
            hosted.listeners.clear();
            match journaled_end(store, start, last)? {
                Some(said) => return Ok(said.to_owned()),
                // Whatever it was, the host is asked before it is listened to.
                None => continue,
            }
        }
        hosted.last.insert(branch.to_owned(), PrState::Open);
        hosted.listen_to(root, config, std::iter::once(branch), timed);
        let until = Instant::now() + EVERY;
        timed = hosted.wait(root, config, None, until, &|| None) == Woke::Due;
    }
}

/// The session a watcher's end wakes: none, for one `beside` a course of
/// chats, whatever session's call started it.
fn session(beside: Option<&str>) -> Option<String> {
    scope::own_session().filter(|_| beside.is_none())
}

/// Notes in `store`, as this process becomes its watcher, that one runs from
/// now on: its first look, which says how each pull request is watched, may
/// take a while (ticket 0257).
/// `beside`, the course of chats it was started beside, if it was.
pub fn begin(store: &Store, beside: Option<&str>) {
    let before = store.watcher_record().unwrap_or_default();
    let now = watch::question::now();
    let starting = |pr: Watched| Watched {
        heard: "polled".to_owned(),
        why: Some("starting".to_owned()),
        ..pr
    };
    let record = WatcherRecord {
        session: session(beside),
        process: std::process::id(),
        looked: now,
        course: beside.map(str::to_owned),
        began: Some(now),
        at: None,
        prs: before.prs.iter().cloned().map(starting).collect(),
    };
    let record = record.after(Some(&before));
    // The watcher goes on without its record.
    if let Err(e) = store.set_watcher_record(&record) {
        eprintln!("shuyi-crew: {e}");
    }
}

/// The calls a watcher waits for side by side, by number, and the next one's.
type Calls = (BTreeMap<u64, At>, u64);

/// From now on the record in `store` says, of the calls this thread waits
/// for, which may take longest and until when (ticket 0291): a watcher at
/// work is told by it from one that hangs. Only a call that begins or ends
/// sets it. The last one that ends leaves it: a step makes one call after
/// another, and between two of them its watcher is at work too.
pub fn say_calls(store: &Store) -> deadline::Shared {
    let store = store.clone();
    let calls: Arc<Mutex<Calls>> = Arc::default();
    deadline::telling(move |what, secs| {
        let at = At {
            what: crate::prose::short(what, 200),
            // What is left of a second is no earlier than its end.
            until: watch::question::now()
                .saturating_add(secs)
                .saturating_add(1),
        };
        // Held as it is written: calls side by side each tell.
        let mut all = calls.lock().unwrap_or_else(PoisonError::into_inner);
        let number = all.1;
        all.1 += 1;
        all.0.insert(number, at);
        say_longest(&store, &all.0);
        drop(all);
        let (store, calls) = (store.clone(), calls.clone());
        deadline::Waited::until(move || {
            let mut all = calls.lock().unwrap_or_else(PoisonError::into_inner);
            all.0.remove(&number);
            say_longest(&store, &all.0);
        })
    })
}

/// Has the record in `store` say which of `calls` may take longest.
fn say_longest(store: &Store, calls: &BTreeMap<u64, At>) {
    let Some(at) = calls.values().max_by_key(|at| at.until) else {
        return;
    };
    // Many calls are short: one that says nothing new writes nothing.
    let old = |r: &WatcherRecord| r.process == std::process::id() && r.at.as_ref() != Some(at);
    if let Some(mut record) = store.watcher_record().filter(old) {
        record.at = Some(at.clone());
        // The watcher goes on without its record.
        let _ = store.set_watcher_record(&record);
    }
}

/// The course's pull requests that `reader` says are open, read by `end`;
/// one it doesn't say is, as `last` has it.
pub fn open_now(
    root: &Path,
    config: &Config,
    reader: &Reader,
    events: &[Event],
    last: &[OpenPr],
    end: Instant,
) -> Vec<OpenPr> {
    let runs = runs(root, events, matches!(reader, Reader::Command(_)));
    if runs.is_empty() {
        return Vec::new();
    }
    let known = |run: &Heard| last.iter().find(|pr| pr.item == run.item).cloned();
    if let Reader::GitHub(repo) = reader {
        let sought: Vec<Sought<'_>> = runs.iter().map(Heard::sought).collect();
        let taken = merged::branches_of_runs(events);
        let read = github::read_runs(root, repo, &sought, &taken, Depth::State, end);
        let is_open = |run: &Heard| match read.get(&run.branch) {
            Some(Ok(prs)) => github::current(prs)
                .filter(|pr| pr.state == github::State::Open)
                .map(|pr| OpenPr {
                    item: run.item.clone(),
                    number: Some(pr.number),
                    title: Some(pr.title.clone()),
                    from: known(run).map_or(0, |pr| pr.from),
                }),
            _ => known(run),
        };
        return runs.iter().filter_map(is_open).collect();
    }
    let branches: Vec<&str> = runs.iter().map(|r| r.branch.as_str()).collect();
    let states = states_by(root, config, reader, &branches, end);
    let is_open = |(run, state): (&Heard, PrState)| match state {
        PrState::Open => Some(known(run).unwrap_or_else(|| OpenPr {
            item: run.item.clone(),
            number: None,
            title: None,
            from: 0,
        })),
        PrState::Unknown(_) => known(run),
        PrState::Merged | PrState::Closed | PrState::Missing => None,
    };
    runs.iter().zip(states).filter_map(is_open).collect()
}

/// The pull request of `run`, one of `repo`, that the watcher's `record` has
/// as open.
fn open_in(record: &WatcherRecord, run: &Heard, repo: &str) -> Option<Open> {
    // `Watched::branch` is the pull request's own, of one with no item.
    let own = |w: &&Watched| w.item == run.item && (run.added.is_some() || w.branch == run.branch);
    let its = record.prs.iter().find(own)?;
    let url = its.pr.clone()?;
    let number = listen::number_in(&url, repo)?;
    Some(Open { number, url })
}

/// When a look at the host that starts now is given up.
fn limit() -> Instant {
    Instant::now() + Duration::from_secs(deadline::get().network_git)
}

/// Where the pull request of each of `branches` stands now, by `reader`.
fn states(root: &Path, config: &Config, reader: &Reader, branches: &[&str]) -> Vec<PrState> {
    states_by(root, config, reader, branches, limit())
}

/// [`states`], read by `end`.
fn states_by(
    root: &Path,
    config: &Config,
    reader: &Reader,
    branches: &[&str],
    end: Instant,
) -> Vec<PrState> {
    let ask = |line: &str, branch: &str| asked(root, "land.pr_state", line, branch, end);
    reader
        .said(root, &config.land.main, branches, end, &ask)
        .into_iter()
        .map(|said| state(reader, said))
        .collect()
}

/// What `reader` said, as a state.
fn state(reader: &Reader, said: Result<String, String>) -> PrState {
    match said {
        Ok(out) => pr_word(&out).unwrap_or_else(|| {
            PrState::Unknown(format!(
                "{} printed `{}`, not `open`, `merged`, `closed` or `none`",
                reader.name(),
                crate::prose::short(&out, 60)
            ))
        }),
        Err(e) => PrState::Unknown(e),
    }
}

/// What was last told of `change` for the head commit of `pr`.
fn last_told<'e>(events: &'e [Event], pr: &Pr, change: &str) -> Option<&'e str> {
    events.iter().rev().find_map(|e| match &e.kind {
        Kind::PullRequestChanged {
            pr: url,
            commit,
            change: was,
            what,
            ..
        } if *url == pr.url && commit == pr.head.commit() && was == change => Some(what.as_str()),
        _ => None,
    })
}

fn was_told(events: &[Event], pr: &Pr, change: &str) -> bool {
    last_told(events, pr, change).is_some()
}

/// Whether the journal has `change` already: checks that ran again on the
/// same commit are told again where they ended otherwise.
fn told(events: &[Event], change: &Change) -> bool {
    match last_told(events, &change.pr, change.kind) {
        Some(what) => change.kind != FINISHED || what == change.what,
        None => false,
    }
}

/// The commit each of the branches of `changes` has on `origin` now.
fn heads(root: &Path, changes: &[Change]) -> Result<BTreeMap<String, String>, String> {
    const HEADS: &str = "refs/heads/";
    let names: BTreeSet<String> = changes
        .iter()
        .map(|c| format!("{HEADS}{}", c.pr.branch))
        .collect();
    let mut args = vec!["ls-remote", refs::REMOTE];
    args.extend(names.iter().map(String::as_str));
    let out = git::text_by(root, &args, limit())?;
    Ok(out
        .lines()
        .filter_map(|line| line.split_once('\t'))
        .filter_map(|(commit, name)| {
            Some((name.strip_prefix(HEADS)?.to_owned(), commit.to_owned()))
        })
        .collect())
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

/// Journals that the pull request `added`, which has no item, merged or
/// closed: it is on the course no more, and nothing else is done for it.
fn over(root: &Path, store: &Store, added: &AddedPr, merged: bool) -> Result<(), String> {
    let writer = Writer::here(root);
    let lock = store.lock()?;
    // Another watcher wrote it, or it was dropped, while this one looked.
    if !crate::course::added(&lock.events()?).contains(added) {
        return Ok(());
    }
    let kind = Kind::PullRequestDropped {
        number: added.number,
        title: added.title.clone(),
        ended: Some(if merged { "merged" } else { "closed" }.to_owned()),
    };
    lock.append(kind, &writer).map(|_| ())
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

    /// Ticket 0291: of calls side by side the one that may take longest
    /// counts, until it ends, whatever begins after it.
    #[test]
    fn a_shorter_call_hides_no_longer_one_beside_it() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-calls-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::at(dir.clone()).unwrap_or_else(|e| panic!("{e}"));
        begin(&store, None);
        let said = || {
            let at = store.watcher_record().and_then(|r| r.at);
            at.unwrap_or_default().what
        };
        let _calls = say_calls(&store);
        let long = deadline::tell("long", 9000);
        let short = deadline::tell("short", 10);
        assert_eq!(said(), "long");
        drop(long);
        assert_eq!(said(), "short", "one that ended counts no more");
        drop(short);
        let _next = deadline::tell("next", 10);
        assert_eq!(said(), "next");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// Ticket 0258: a merge is journaled within 10 s. What this watcher
    /// itself waits for is less, a listener's word seen late and one old
    /// answer of the host's read again: the rest is the host and the machine.
    #[test]
    fn a_merge_heard_waits_under_ten_seconds_of_the_watchers_own() {
        assert!(CHECK + AGAIN < Duration::from_secs(10));
    }

    /// Ticket 0258: `pr --wait` takes only a landing Shuyi Crew proved.
    #[test]
    fn a_landing_written_by_hand_is_no_merge() {
        let event = |id: &str, rest: &str| -> Event {
            serde_json::from_str(&format!(
                "{{\"v\":1,\"id\":\"{id}\",\"at\":1,\"branch\":\"b\",\"head\":\"h\",\
                 \"item\":\"i\",{rest}}}"
            ))
            .unwrap_or_else(|e| panic!("{e}"))
        };
        let start = event("E1", "\"kind\":\"start\",\"worktree\":\"w\"");
        let landed = |why: &str| {
            let rest = "\"kind\":\"finish\",\"outcome\":\"landed\",\"start\":\"E1\"";
            event("E2", &format!("{rest},\"why\":\"{why}\""))
        };
        let said = |why: &str| ended_in(&[start.clone(), landed(why)], &start, 1);
        assert_eq!(said("done"), None);
        assert_eq!(
            said("pull request #7: closed by `shuyi-crew`"),
            Some("merged")
        );
    }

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
