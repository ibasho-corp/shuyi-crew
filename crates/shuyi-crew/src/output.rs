//! The build folders of finished work (ticket 0274). A run that only waits
//! for its merge, or that was given up or left, keeps its worktree, its
//! branch and every file git knows; the folders a build writes again, which
//! `session.build_folders` names, go.
//!
//! [`may_go`] says whose, from the journal alone. Then each folder is looked
//! at ([`Trees::fit`]), the journal is read again under the store's lock, and
//! the folder is moved into the store's [`REMOVING`] in one rename, which
//! Windows refuses while a file in it is open. From then on nobody can meet
//! its deletion, which a process of its own does in the background
//! ([`delete`]), one for a clone at a time. That one deletes what is in
//! [`REMOVING`], follows no link, and knows no other folder.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::Serialize;
use shuyi_crew::process::{Running, key};

use crate::config::{self, Config, Priority};
use crate::detach;
use crate::git;
use crate::kept::Sizes;
use crate::ready::READY;
use crate::removal;
use crate::store::{
    Event, Kind, Outcome, PrLine, Store, Waits, finish_closes, open_starts, start_item, waits,
};

/// How long a run without a sign is left alone, in seconds: longer than the
/// five-hour usage window a worker that was cut off waits out.
pub const QUIET: u64 = 6 * 3600;

/// The store's folder of what is being deleted.
const REMOVING: &str = "removing";

/// The lock the one process that deletes it holds.
const LOCK: &str = "removing.lock";

/// What was deleted and not said yet: a line a folder, its run's start and
/// its bytes.
const FREED: &str = "freed";

/// From how many bytes on it is said.
const SAID_FROM: u64 = 10 << 30;

/// The checkout whose clone the process started with it deletes for.
const ROOT: &str = "SHUYI_CREW_REMOVING_ROOT";

/// A test's file: the deletion waits while it is there.
const HELD: &str = "SHUYI_CREW_REMOVING_HELD";

/// What was freed, as the step's answer says it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Freed {
    /// How many runs' build folders.
    runs: usize,
    /// Their files' bytes.
    bytes: u64,
    /// The runs, by their starts, so that none counts twice.
    #[serde(skip)]
    starts: BTreeSet<String>,
}

impl Freed {
    pub fn new(starts: BTreeSet<String>, bytes: u64) -> Self {
        Self {
            runs: starts.len(),
            bytes,
            starts,
        }
    }

    /// Its line in the step's prose.
    pub fn line(&self) -> String {
        format!(
            "Freed {}: the build folders of {} finished item{}.",
            crate::kept::size(self.bytes),
            self.runs,
            if self.runs == 1 { "" } else { "s" }
        )
    }

    /// Both, as one.
    pub fn and(mut self, other: Self) -> Self {
        self.starts.extend(other.starts);
        Self::new(self.starts, self.bytes.saturating_add(other.bytes))
    }
}

/// A run whose build folders may go, as far as the journal says.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Run {
    /// Its `start`.
    start: String,
    worktree: PathBuf,
    /// Only where its worktree holds no change: a change is a sign of work,
    /// so it has the six hours too.
    if_clean: bool,
}

/// When `start`'s run last gave a sign, and whether that was the end of its
/// session: any event of the run or of its branch is one. A usage is
/// journaled after the end it belongs to, and a change of the pull request by
/// the watcher, so they start nothing anew but the time.
pub fn last_sign(events: &[Event], start: &Event) -> (u64, bool) {
    let Some(from) = events.iter().position(|e| e.id == start.id) else {
        return (u64::MAX, false);
    };
    let (mut last, mut is_end) = (start.at, false);
    for e in &events[from + 1..] {
        let on_branch = start.branch.is_some() && e.branch == start.branch;
        // Another run took the branch: what follows is its.
        if on_branch && matches!(e.kind, Kind::Start { .. }) {
            break;
        }
        let names = match &e.kind {
            Kind::Finish { start: Some(s), .. }
            | Kind::OutcomeUnknown { start: s, .. }
            | Kind::Session { start: s, .. }
            | Kind::OwnSession { start: s, .. }
            | Kind::Ask { start: s, .. }
            | Kind::Answered { start: s, .. }
            | Kind::Paused { start: s, .. }
            | Kind::Resumed { start: s, .. }
            | Kind::Report { start: s, .. }
            | Kind::Usage { start: s, .. }
            | Kind::Denied { start: s, .. }
            | Kind::PullRequestClosed { start: s, .. } => *s == start.id,
            _ => false,
        };
        if !on_branch && !names {
            continue;
        }
        last = last.max(e.at);
        match &e.kind {
            Kind::Finish { .. } => is_end = true,
            // The watcher's word, not the run's.
            Kind::Usage { .. } | Kind::PullRequestChanged { .. } => {}
            _ => is_end = false,
        }
    }
    (last, is_end)
}

/// Whether `start`'s run has given no sign for six hours at `now`.
pub fn is_quiet(events: &[Event], start: &Event, now: u64) -> bool {
    now.saturating_sub(last_sign(events, start).0) >= QUIET
}

/// The outcome of the `finish` that closed `start`, the last one.
fn closed_as(events: &[Event], start: &Event) -> Option<Outcome> {
    let item = start_item(start);
    events.iter().rev().find_map(|e| match &e.kind {
        Kind::Finish {
            item: i,
            outcome,
            start: s,
            ..
        } if finish_closes(outcome, s.as_ref())
            && match s {
                Some(s) => *s == start.id,
                None => Some(i) == item && e.branch == start.branch,
            } =>
        {
            Some(Outcome::read(outcome))
        }
        _ => None,
    })
}

/// The pull requests a step read itself.
#[derive(Debug, Clone, Copy)]
pub struct Read<'a> {
    pub prs: &'a [PrLine],
    /// How many events the journal had before: a verdict after them is newer.
    pub after: usize,
}

/// The last verdict on the pull request of each branch, the journal's or the
/// step's own `read`.
fn verdicts(events: &[Event], read: Read<'_>) -> BTreeMap<String, String> {
    let (before, since) = events.split_at(read.after.min(events.len()));
    let journaled = |events: &'_ [Event]| {
        let prs = events.iter().filter_map(|e| match &e.kind {
            Kind::PullRequests { prs, .. } => Some(prs.clone()),
            _ => None,
        });
        prs.flatten().collect::<Vec<_>>()
    };
    let mut all = BTreeMap::new();
    let lines = [journaled(before), read.prs.to_vec(), journaled(since)];
    for line in lines.iter().flatten() {
        // One that couldn't be read is no verdict.
        let verdict = if line.unread { "" } else { &line.verdict };
        all.insert(line.key().to_owned(), verdict.to_owned());
    }
    all
}

/// The runs whose build folders may go at `now`, by the journal's `events`
/// and the pull requests' `verdicts`: of each worktree a step made its last
/// run, if its session ended, no other run is open there and nobody took its
/// branch over. At once if it waits for its merge with a pull request that is
/// ready, or was abandoned; else after six hours without a sign. None of
/// `busy` (the starts this step launches or resumes), none the app made or a
/// chat sits in, and none that landed: its worktree goes whole. `there` says
/// whether a worktree has a build folder at all.
fn may_go(
    events: &[Event],
    verdicts: &BTreeMap<String, String>,
    busy: &BTreeSet<String>,
    now: u64,
    there: impl Fn(&Path) -> bool,
) -> Vec<Run> {
    let starts: Vec<(String, &Event)> = events
        .iter()
        .filter_map(|e| match &e.kind {
            // As the disk has it: a run that reached the folder by a link or
            // another drive's letter is in the same one.
            Kind::Start { worktree, .. } if !worktree.is_empty() => {
                Some((real_key(Path::new(worktree)), e))
            }
            _ => None,
        })
        .collect();
    let open = open_starts(events);
    let mut seen = BTreeSet::new();
    let mut runs = Vec::new();
    for (at, (tree, start)) in starts.iter().enumerate().rev() {
        let Kind::Start {
            worktree,
            harness: Some(_),
            ..
        } = &start.kind
        else {
            // A person's, whoever had the folder before.
            seen.insert(tree);
            continue;
        };
        if !seen.insert(tree) || busy.contains(&start.id) || !there(Path::new(worktree)) {
            continue;
        }
        let taken_over = start.branch.is_some()
            && starts[at + 1..]
                .iter()
                .any(|(_, s)| s.branch == start.branch);
        let here = || starts.iter().filter(|(t, _)| t == tree);
        if taken_over
            || here().any(|(_, s)| s.id != start.id && open.iter().any(|o| o.id == s.id))
            || here().any(|(_, s)| crate::adopt::is_the_apps(events, &s.id))
            || crate::next::sits_in(events, start)
        {
            continue;
        }
        let at_once = match closed_as(events, start) {
            Some(Outcome::Landed) => continue,
            Some(Outcome::Abandoned) => true,
            Some(_) => false,
            None if !crate::step::session_ended(events, start) => continue,
            None => {
                let verdict = start.branch.as_ref().and_then(|b| verdicts.get(b));
                waits(events, start) == Some(Waits::Merge) && verdict.is_some_and(|v| v == READY)
            }
        };
        let is_quiet = is_quiet(events, start, now);
        if is_quiet || (at_once && last_sign(events, start).1) {
            runs.push(Run {
                start: start.id.clone(),
                worktree: PathBuf::from(worktree),
                if_clean: !is_quiet,
            });
        }
    }
    runs
}

/// A folder itself, no link nor junction to one.
fn is_plain_folder(meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt as _;
        /// `FILE_ATTRIBUTE_REPARSE_POINT`.
        const REPARSE_POINT: u32 = 0x400;
        if meta.file_attributes() & REPARSE_POINT != 0 {
            return false;
        }
    }
    meta.is_dir()
}

/// `path` as the disk has it, to compare; as given when it isn't there.
fn real_key(path: &Path) -> String {
    key(fs::canonicalize(path).as_deref().unwrap_or(path))
}

/// Whether `path` is `folder` or in it, both as [`key`] gives them.
fn is_within(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with(std::path::MAIN_SEPARATOR))
}

/// The build folder `folder` of `tree`, a real one: no part of its path
/// under the worktree is a link or a junction, and it lies in the worktree.
fn real_folder(tree: &Path, folder: &str) -> Result<PathBuf, String> {
    let mut at = tree.to_owned();
    for part in folder.split('/') {
        at.push(part);
        let meta = fs::symlink_metadata(&at).map_err(|e| format!("{}: {e}", at.display()))?;
        if !is_plain_folder(&meta) {
            return Err(format!("{} is a link or no folder", at.display()));
        }
    }
    let (top, real) = (real_key(tree), real_key(&at));
    if real == top || !is_within(&real, &top) {
        return Err(format!("{} lies outside its worktree", at.display()));
    }
    Ok(at)
}

/// Refuses the build folder `folder` when it holds the worktree of a
/// repository outside it, another clone's say: its work would be lost for
/// good. One whose repository is in the folder too, as a test makes them, is
/// a build's. Only the listings are read, and each `.git` file; what can't be
/// read is a refusal.
fn no_ones_worktree(folder: &Path) -> Result<(), String> {
    let mut left = vec![folder.to_owned()];
    while let Some(dir) = left.pop() {
        let failed = |e: std::io::Error| format!("{} can't be read: {e}", dir.display());
        for entry in fs::read_dir(&dir).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let kind = entry.file_type().map_err(failed)?;
            if kind.is_dir() {
                left.push(entry.path());
            } else if entry.file_name().eq_ignore_ascii_case(".git")
                && !repository_is_in(&entry.path(), folder)
            {
                return Err(format!("{} has another's worktree in it", dir.display()));
            }
        }
    }
    Ok(())
}

/// Whether the `.git` file `file` names a repository in `folder`.
fn repository_is_in(file: &Path, folder: &Path) -> bool {
    let Ok(text) = fs::read_to_string(file) else {
        return false;
    };
    let (Some(to), Some(dir)) = (text.trim().strip_prefix("gitdir:"), file.parent()) else {
        return false;
    };
    let to = dir.join(to.trim());
    match fs::canonicalize(&to) {
        Ok(real) => is_within(&key(&real), &real_key(folder)),
        // It is gone: by its name, which mustn't lead out again.
        Err(_) => {
            !to.components()
                .any(|part| part == std::path::Component::ParentDir)
                && (is_within(&key(&to), &key(folder)) || is_within(&key(&to), &real_key(folder)))
        }
    }
}

/// The clone's worktrees, as git lists them.
struct Trees {
    /// Each one's path as [`real_key`] gives it, and whether it is locked;
    /// the main checkout first.
    listed: Vec<(String, bool)>,
    /// The one this call runs in.
    here: String,
}

impl Trees {
    fn of(root: &Path) -> Result<Self, String> {
        let mut listed = Vec::new();
        for line in git::text(root, &["worktree", "list", "--porcelain"])?.lines() {
            if let Some(path) = line.strip_prefix("worktree ") {
                listed.push((real_key(Path::new(path)), false));
            } else if (line == "locked" || line.starts_with("locked "))
                && let Some(last) = listed.last_mut()
            {
                last.1 = true;
            }
        }
        Ok(Self {
            listed,
            here: real_key(Path::new(&git::toplevel(root)?)),
        })
    }

    /// Whether `tree` is a linked worktree of this clone, and locked; `None`
    /// for the main checkout, the one the call runs in and any other folder.
    fn linked(&self, tree: &Path) -> Option<bool> {
        let at = real_key(tree);
        // Without its `.git`, git would answer for the checkout it is in.
        if at == self.here || !tree.join(".git").is_file() {
            return None;
        }
        let (_, is_locked) = self.listed.iter().skip(1).find(|(t, _)| *t == at)?;
        Some(*is_locked)
    }

    /// The build folder `folder` of `tree`, or why it stays: it is a link or
    /// behind one, git doesn't ignore it, tracks a file in it, or a worktree
    /// is in it.
    fn fit(&self, tree: &Path, folder: &str) -> Result<PathBuf, String> {
        let path = real_folder(tree, folder)?;
        let inside = real_key(&path);
        if self.listed.iter().any(|(t, _)| is_within(t, &inside)) {
            return Err(format!("{} has a worktree in it", path.display()));
        }
        let ignored = git::run(tree, &["check-ignore", "--quiet", "--", folder])?;
        if ignored.status.code() != Some(0) {
            return Err(format!("git doesn't ignore {}", path.display()));
        }
        // In any case: a disk that knows none has one folder for them all.
        let spec = format!(":(top,literal,icase){folder}");
        let tracked = git::run(tree, &["ls-files", "-z", "--", &spec])?;
        if !tracked.status.success() {
            return Err(git::reason(&tracked));
        }
        if !tracked.stdout.is_empty() {
            return Err(format!("git tracks a file in {}", path.display()));
        }
        no_ones_worktree(&path)?;
        Ok(path)
    }

    /// Those of `folders` in `tree` that may go.
    fn fits(&self, tree: &Path, folders: &[String]) -> Vec<String> {
        let fit = |f: &&String| self.fit(tree, f).is_ok();
        folders.iter().filter(fit).cloned().collect()
    }
}

/// Whether `tree` has one of `folders`.
fn has_any(tree: &Path, folders: &[String]) -> bool {
    folders
        .iter()
        .any(|f| fs::symlink_metadata(tree.join(f)).is_ok())
}

/// The store's [`REMOVING`], made if it is missing; refused when it is a
/// link, as what is in it is deleted.
fn removing(store: &Store) -> Result<PathBuf, String> {
    let dir = store.dir().join(REMOVING);
    let failed = |e: std::io::Error| format!("{}: {e}", dir.display());
    match fs::create_dir(&dir) {
        Err(e) if e.kind() != std::io::ErrorKind::AlreadyExists => return Err(failed(e)),
        _ => {}
    }
    if !is_plain_folder(&fs::symlink_metadata(&dir).map_err(failed)?) {
        return Err(format!("{} is a link or no folder", dir.display()));
    }
    Ok(dir)
}

/// Moves each of `folders` of `tree`, the run `start`'s, into the store's
/// [`REMOVING`], in one rename each: one that is refused (a file in it is
/// open, or it lies on another volume) is left as it was. Whether one went.
fn move_all(store: &Store, tree: &Path, start: &str, folders: &[String]) -> Result<bool, String> {
    let to = removing(store)?;
    let since = SystemTime::now().duration_since(UNIX_EPOCH);
    let nanos = since.map_or(0, |d| d.as_nanos());
    let mut any = false;
    for (n, folder) in folders.iter().enumerate() {
        // Looked at again: it may have changed since.
        let Ok(from) = real_folder(tree, folder) else {
            continue;
        };
        let name = format!("{start}-{nanos}-{}-{n}", std::process::id());
        any |= fs::rename(&from, to.join(name)).is_ok();
    }
    if any {
        let mut sizes = Sizes::open(store, detach::now());
        sizes.forget(tree);
        sizes.save();
    }
    Ok(any)
}

/// Whether a process runs in `tree`, by either of its names.
fn is_running_in(running: &Running, tree: &Path) -> bool {
    let real = fs::canonicalize(tree);
    running.first_in(tree).is_some() || real.is_ok_and(|real| running.first_in(&real).is_some())
}

/// Moves away the build folders of the runs that are finished with, for the
/// step in `root`: `read` is the pull requests it read, `busy` the starts it
/// launches or resumes. What can't be looked at stays, and the next step
/// looks again.
pub fn free(
    root: &Path,
    config: &Config,
    store: &Store,
    events: &[Event],
    read: Read<'_>,
    busy: &BTreeSet<String>,
) -> Result<(), String> {
    let folders = config.build_folders();
    if folders.is_empty() {
        return Ok(());
    }
    let now = detach::now();
    let runs = |events: &[Event]| {
        let there = |tree: &Path| has_any(tree, folders);
        may_go(events, &verdicts(events, read), busy, now, there)
    };
    let found = runs(events);
    if found.is_empty() {
        return Ok(());
    }
    let trees = Trees::of(root)?;
    // Asked again below: here it spares the look at each folder's files.
    let running = Running::now()?;
    let mut ready = Vec::new();
    for run in found {
        if is_running_in(&running, &run.worktree)
            || trees.linked(&run.worktree).is_none()
            || (run.if_clean && removal::clean(&run.worktree, false).is_err())
        {
            continue;
        }
        let fits = trees.fits(&run.worktree, folders);
        if !fits.is_empty() {
            ready.push((run, fits));
        }
    }
    if ready.is_empty() {
        return Ok(());
    }
    // From here on no run starts, and none gives a sign.
    let locked = store.lock()?;
    let still = runs(&locked.events()?);
    let running = Running::now()?;
    for (run, fits) in ready {
        if still.contains(&run) && !is_running_in(&running, &run.worktree) {
            move_all(store, &run.worktree, &run.start, &fits)?;
        }
    }
    Ok(())
}

/// Moves away the build folders of the landed `worktree`, before it is
/// removed: one with a change or a lock stays whole, as its removal is
/// refused, and so does one that `is_done`, asked of the journal under the
/// store's lock, says is somebody's again.
pub fn free_landed(
    root: &Path,
    config: &Config,
    store: &Store,
    worktree: &Path,
    start: &str,
    is_done: impl Fn(&[Event]) -> bool,
) -> Result<(), String> {
    let folders = config.build_folders();
    if !has_any(worktree, folders) {
        return Ok(());
    }
    let trees = Trees::of(root)?;
    if trees.linked(worktree) != Some(false) {
        return Ok(());
    }
    removal::clean(worktree, false)?;
    let fits = trees.fits(worktree, folders);
    if fits.is_empty() {
        return Ok(());
    }
    let locked = store.lock()?;
    if is_done(&locked.events()?) && !is_running_in(&Running::now()?, worktree) {
        move_all(store, worktree, start, &fits)?;
    }
    Ok(())
}

/// Takes the lock of the process that deletes, held until the file is
/// dropped; `None` while another has it.
fn take(store: &Store) -> Option<fs::File> {
    let file = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(store.dir().join(LOCK))
        .ok()?;
    file.try_lock().ok().map(|()| file)
}

/// Starts the process that deletes what [`REMOVING`] holds, where it holds
/// anything and none runs. One that can't be started is the next step's.
pub fn start(root: &Path, store: &Store) -> Result<(), String> {
    let waits = fs::read_dir(store.dir().join(REMOVING)).is_ok_and(|mut d| d.next().is_some());
    if !waits || take(store).is_none() {
        return Ok(());
    }
    let root = std::path::absolute(root).map_err(|e| e.to_string())?;
    detach::launch_at(
        &[
            (ROOT, &root.to_string_lossy()),
            // One a detached landing left behind is none of this process's.
            (detach::START, ""),
        ],
        Priority::BelowNormal,
    )
}

/// What was deleted since it was last said, once nothing deletes any more
/// and it is enough to say; it is then said, and forgotten here.
pub fn freed(store: &Store) -> Result<Option<Freed>, String> {
    let file = store.dir().join(FREED);
    if !file.exists() || take(store).is_none() {
        return Ok(None);
    }
    let _locked = store.lock()?;
    let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    let (mut runs, mut bytes) = (BTreeSet::new(), 0u64);
    for (start, size) in text.lines().filter_map(|l| l.split_once(' ')) {
        runs.insert(start.to_owned());
        bytes = bytes.saturating_add(size.parse().unwrap_or(0));
    }
    if bytes < SAID_FROM {
        return Ok(None);
    }
    fs::remove_file(&file).map_err(|e| format!("{}: {e}", file.display()))?;
    Ok(Some(Freed::new(runs, bytes)))
}

/// Whether this process was started to delete.
pub fn deletes() -> bool {
    std::env::var_os(ROOT).is_some()
}

/// The process that deletes.
pub fn delete() -> ExitCode {
    match deletion() {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

fn deletion() -> Result<(), String> {
    let root = PathBuf::from(std::env::var_os(ROOT).ok_or("no checkout is named")?);
    let store = Store::open(&root)?;
    // A step that looks whether one runs has the lock for an instant.
    let end = Instant::now() + Duration::from_secs(1);
    let _one = loop {
        match take(&store) {
            Some(lock) => break lock,
            None if Instant::now() >= end => return Ok(()),
            None => std::thread::sleep(Duration::from_millis(20)),
        }
    };
    if let Ok(Some(config)) = config::load(&root)
        && let Some(crew) = &config.crew
    {
        // It may run for minutes: its checkout can be built meanwhile.
        let attempt = format!("{}-{}", detach::now(), std::process::id());
        crate::handoff::keep_name(&root, crew, &attempt);
    }
    // No worktree's folder is this process's, so each can be removed.
    std::env::set_current_dir(store.dir()).map_err(|e| e.to_string())?;
    if let Some(held) = std::env::var_os(HELD) {
        while Path::new(&held).exists() {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
    delete_all(&store)
}

/// Deletes what [`REMOVING`] holds, and what is moved there meanwhile, and
/// notes each folder's bytes. What can't be deleted is left for the next.
fn delete_all(store: &Store) -> Result<(), String> {
    // As the disk has it: on Windows a path of this form may be of any length.
    let dir = removing(store)?;
    let dir = fs::canonicalize(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let volume = fs::symlink_metadata(&dir).map(|m| volume(&m)).ok();
    let mut tried = BTreeSet::new();
    loop {
        let entries = fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let new: Vec<fs::DirEntry> = entries
            .flatten()
            .filter(|e| !tried.contains(&e.file_name()))
            .collect();
        if new.is_empty() {
            return Ok(());
        }
        for entry in new {
            tried.insert(entry.file_name());
            let mut bytes = 0;
            let is_gone = delete_entry(&entry, volume, &mut bytes);
            if is_gone || bytes > 0 {
                let name = entry.file_name().to_string_lossy().into_owned();
                let start = name.split('-').next().unwrap_or_default();
                note(store, start, bytes)?;
            }
        }
    }
}

/// Notes the `bytes` deleted of the run `start`'s, to be said.
fn note(store: &Store, start: &str, bytes: u64) -> Result<(), String> {
    let _locked = store.lock()?;
    let file = store.dir().join(FREED);
    fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
        .and_then(|mut f| writeln!(f, "{start} {bytes}"))
        .map_err(|e| format!("{}: {e}", file.display()))
}

/// The volume `meta`'s file is on. Windows mounts one by a junction, which is
/// no folder here.
#[cfg(unix)]
fn volume(meta: &fs::Metadata) -> u64 {
    use std::os::unix::fs::MetadataExt as _;
    meta.dev()
}

/// The volume `meta`'s file is on. Windows mounts one by a junction, which is
/// no folder here.
#[cfg(not(unix))]
fn volume(_meta: &fs::Metadata) -> u64 {
    0
}

/// Deletes `entry` and all it holds, adding the length of each file to
/// `bytes`, and says whether it is gone. A link goes, never what it points
/// to; a folder of another volume than `on` is left.
fn delete_entry(entry: &fs::DirEntry, on: Option<u64>, bytes: &mut u64) -> bool {
    let path = entry.path();
    // The entry's own, which Windows gives with the listing (ticket 0234).
    let Ok(meta) = entry.metadata() else {
        return false;
    };
    if is_plain_folder(&meta) {
        if Some(volume(&meta)) != on {
            return false;
        }
        let Ok(entries) = fs::read_dir(&path) else {
            return false;
        };
        let mut is_empty = true;
        for entry in entries {
            is_empty &= entry.is_ok_and(|e| delete_entry(&e, on, bytes));
        }
        return is_empty && unlocked(&path, &meta, |p| fs::remove_dir(p));
    }
    // A link to a folder is a folder's to delete on Windows.
    let gone = unlocked(&path, &meta, |p| {
        fs::remove_file(p).or_else(|e| fs::remove_dir(p).map_err(|_| e))
    });
    if gone && meta.is_file() {
        *bytes = bytes.saturating_add(meta.len());
    }
    gone
}

/// Whether `delete` deletes `path`, on Windows once more without the
/// read-only mark that refuses it. A link's mark would be its target's.
fn unlocked(
    path: &Path,
    meta: &fs::Metadata,
    delete: impl Fn(&Path) -> std::io::Result<()>,
) -> bool {
    if delete(path).is_ok() {
        return true;
    }
    #[cfg(windows)]
    if meta.permissions().readonly() && (meta.is_file() || is_plain_folder(meta)) {
        let mut open = meta.permissions();
        #[allow(
            clippy::permissions_set_readonly_false,
            reason = "on Windows it is the one mark, and who may write stays"
        )]
        open.set_readonly(false);
        return fs::set_permissions(path, open).is_ok() && delete(path).is_ok();
    }
    let _ = meta;
    false
}

#[cfg(test)]
mod tests;
