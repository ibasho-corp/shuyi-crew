//! Shuyi Crew's live state: `<git common dir>/shuyi-crew/`, which every
//! worktree of a clone shares, which no branch tracks, and which outlives
//! a crashed chat (`docs/live-state.md`).
//!
//! - `lock`: held while the journal or the claims are written, so two
//!   writers, in two worktrees or two threads, take turns. A waiter waits
//!   at most `deadlines.lock_wait_secs`, then fails naming the holder
//!   (ticket 0024): `lock.holder`, which the holder writes once it holds
//!   the lock (its process id and when it took it) and empties when it
//!   lets go. It is a file of its own because a lock on Windows keeps
//!   every other reader out of the locked file.
//! - `journal.jsonl`: append-only, one [`Event`] a line, its id `E<n>`
//!   one more than the last line's. Schema:
//!   `schemas/journal-event.v1.json`.
//! - `claims.ron`: the resources each live run holds ([`Claims`]), a
//!   claim pending while its ref's push or delete runs outside the lock
//!   ([`Pending`], ticket 0059).
//! - `land.lock`: the land lock of a project that lands on its local
//!   `main`, held by the system while its lander runs ([`LandLock`]), and
//!   `land.holder`, which landing holds it ([`LandHolder`]); `land/`, each
//!   landing step's output (ticket 3704), and `land/<item>/lander.lock`
//!   and `lander.holder`, held while a lander of the item runs in this
//!   clone, so a second never touches its worktree (ticket 0031).
//! - `clone-id`: this clone's id, written once at its first use
//!   ([`Store::clone_id`]): a landing's attempt is `<clone>-<folder>`, so
//!   two clones' attempts never share a name (ticket 0031).
//! - `merges.json`: what a watcher's pass read of commits, for the next
//!   (ticket 0264);
//! - `watch.pass`: when a watcher's pass last ended, for `status`'s clock
//!   (ticket 0017).
//!
//! A line is written whole, with its newline, and synced before the lock
//! is let go: a reader takes only lines that end in a newline, so it never
//! reads a half-written one, and the next writer cuts off what a crash
//! left half-written (it was never acknowledged).

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File, OpenOptions};
use std::io::{ErrorKind, Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use shuyi_crew::conduct::WAITS_ON_MERGE;

use crate::git;
use crate::process;
use crate::refusal::text as refused;

/// The folder's name in the git common directory.
pub const DIR: &str = "shuyi-crew";
/// The folder of the workers' reports in the store ([`Store::report_file`]).
const REPORTS: &str = "reports";
/// The journal's schema version, each event's `v`.
pub const VERSION: u32 = 1;
/// The claims file's newest schema version: 2 adds a claim's `pending`
/// (ticket 0059). A file with no pending claim is written as version 1,
/// which an older build reads the same.
pub const CLAIMS_VERSION: u32 = 2;
/// The oldest claims file this build reads.
const CLAIMS_OLDEST: u32 = 1;

const LOCK: &str = "lock";
const LOCK_HOLDER: &str = "lock.holder";
const JOURNAL: &str = "journal.jsonl";
const CLAIMS: &str = "claims.ron";
const LAND_LOCK: &str = "land.lock";
const LAND_HOLDER: &str = "land.holder";
const LANDER_LOCK: &str = "lander.lock";
const LANDER_HOLDER: &str = "lander.holder";
const CLONE_ID: &str = "clone-id";
const WATCH_PASS: &str = "watch.pass";

/// What a watcher's pass read of commits, for the next one (ticket 0264).
const MERGES: &str = "merges.json";
const HANDLED: &str = "handled";
const STOP_HOOK: &str = "stop-hook.json";
/// Held by the one watcher of the clone while it lives (ticket 0255).
const WATCHER_LOCK: &str = "watcher.lock";
/// What it says of itself, beside its lock, which none but it can read.
const WATCHER: &str = "watcher.json";
/// When the conductor of a course of chats last called, in seconds since the
/// epoch (ticket 0258).
const CALLED: &str = "watcher.called";
/// Why the last watcher beside such a course ended.
const ENDED: &str = "watcher.ended";
/// The watcher that waits to take over, by its process.
const WATCHER_NEXT: &str = "watcher.next";
/// The last plan `plan` or `status` wrote, for the pane (ticket 0045).
const PANE_PLAN: &str = "pane/plan.json";

/// One line of the journal.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Event {
    /// The schema version, [`VERSION`].
    pub v: u32,
    /// `E<n>`: unique, and rising down the file.
    pub id: String,
    /// When it was written, in seconds since the Unix epoch.
    pub at: u64,
    /// The branch it was written on, if any.
    pub branch: Option<String>,
    /// The commit `HEAD` was at when it was written, if any.
    pub head: Option<String>,
    /// What happened.
    #[serde(flatten)]
    pub kind: Kind,
}

pub use shuyi_crew::conduct::ScoredAgainst;

/// A run a `landed` event reaches (ticket 3752).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reached {
    /// The run: its branch.
    pub run: String,
    /// `fixes` or `builds-on`, a wait's reason, or `shares`: it waits for
    /// nothing, but works on what the item changed.
    pub reason: String,
    /// What makes it so, in words.
    pub why: String,
}

/// The reason of a wait that gives none.
pub const BUILDS_ON: &str = "builds-on";

fn builds_on() -> String {
    BUILDS_ON.to_owned()
}

/// What an event says happened.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum Kind {
    /// A worker started `item` on the event's branch, in `worktree`.
    Start {
        /// The item.
        item: String,
        /// The worktree's root.
        worktree: String,
        /// The worker's session handle (the harness's task or session id),
        /// when the conductor gave one (ticket 3708).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<String>,
        /// For a sub-agent's branch, its parent's branch: parent and child
        /// are one holder and one run (ticket 3708).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        parent: Option<String>,
        /// The harness its worker was launched in, when `step` started it
        /// (ticket 0102): a session's usage is keyed to it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        harness: Option<String>,
        /// The effort its worker was launched at, when `step` started it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        effort: Option<String>,
        /// The harness's model argument its worker was launched with, when
        /// `step` or `next` started it (ticket 0238): a chat takes no item
        /// of another.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        model: Option<String>,
        /// The slots the item reserves, its worker counted in them, when
        /// `step` started it (ticket 0042): the sub-agent hook refuses a
        /// spawn past this less one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agents: Option<u32>,
        /// For an item `step` started as speculative (ticket 0125), each
        /// item of its `Soft` edges in the plan, with the resources the
        /// pair shares; a clean item's start has none.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        scored_against: Vec<ScoredAgainst>,
    },
    /// A session of `item` ended with `outcome`, one of [`Outcome`]'s
    /// words. Only `landed` and `abandoned` (and a word from an older
    /// journal) close the run's start; `capped`, `errored` and
    /// `ended-unfinished` end the session, and the run's successor resumes
    /// in its worktree and branch (ticket 3708).
    Finish {
        /// The item.
        item: String,
        /// How it ended: [`Outcome`]'s word.
        outcome: String,
        /// The `start` event it closes, or whose session it ends. A finish
        /// written before it was recorded has none, and closes the start of
        /// its own branch and item.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        start: Option<String>,
        /// Why, in a line, if given.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
        /// On `ended-unfinished`, what the run only waits for (ticket
        /// 0195): [`Waits`]'s word. None in an event written before, or
        /// for work left undone.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        waits: Option<String>,
    },
    /// The worker of `start` went away (its branch or worktree is gone)
    /// before it said how `item` ended.
    OutcomeUnknown {
        /// The item.
        item: String,
        /// The `start` event it closes.
        start: String,
        /// Why the worker is taken as gone.
        why: String,
    },
    /// The event's branch claimed `resources`.
    Claim {
        /// The resources, newly claimed.
        resources: Vec<String>,
    },
    /// The claims of `holder` on `resources` were let go.
    Release {
        /// The branch that held them.
        holder: String,
        /// The resources.
        resources: Vec<String>,
        /// Why: `released`, or why the holder is taken as gone.
        why: String,
    },
    /// A claim of the event's branch was refused `resources`, because
    /// `holder_branch` holds them exclusively (ticket 0016): one event per
    /// blocking holder. A commit's is a wait: the commit is made, and the
    /// branch can't land before the holder does (ticket 0151). Open until
    /// the holder releases, shares them all with the event's run or its
    /// run's start closes, or, for a holder in another clone, until none of
    /// `refs` points at its commit on `origin`. `plan` reads an open one as
    /// a discovered edge from `holder_item` to the refused run's item.
    Refused {
        /// The resources refused.
        resources: Vec<String>,
        /// The branch that holds them.
        holder_branch: String,
        /// The item of the holder's open start, from this clone's journal or
        /// the claim ref's `Item:` line; absent when neither gives one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        holder_item: Option<String>,
        /// For a holder in another clone, the claim refs on `origin` that
        /// refused, each with the commit it pointed at.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        refs: Vec<RefAt>,
    },
    /// `holder` let the run on `with` in on `resources`, which it holds
    /// (ticket 0151): both hold them, and neither's claim refuses the
    /// other's commit or landing, until either lets go ([`Shares`]).
    Share {
        /// The resources shared.
        resources: Vec<String>,
        /// The branch that held them.
        holder: String,
        /// The branch let in.
        with: String,
        /// The item of its open start.
        with_item: String,
    },
    /// `item` is redone because of `caused_by`, another item or a
    /// decision, not a defect of its own.
    Rework {
        /// The item redone.
        item: String,
        /// The item or decision that made the redo necessary.
        caused_by: String,
    },
    /// `a` and `b` (a branch, or the base) no longer merge cleanly.
    Conflict {
        /// One side.
        a: String,
        /// The other side.
        b: String,
        /// The paths that conflict.
        paths: Vec<String>,
        /// Of `paths`, those that are mechanical (ticket 0019): in a
        /// resource the project marks `regenerated`, which `land`
        /// rewrites, changed on both sides and deleted by neither. Left
        /// out when none is; a reader older than it passes over it.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        mechanical: Vec<String>,
        /// When `b` is another clone's run (`origin/<branch>`, ticket
        /// 0020), its open pull request, when one is known. Left out
        /// otherwise; a reader older than it passes over it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pr: Option<String>,
    },
    /// `a` and `b`, which conflicted, merge cleanly again, or one of them
    /// is no longer a live run (ticket 0017).
    Cleared {
        /// One side.
        a: String,
        /// The other side.
        b: String,
        /// Why, when it isn't a clean merge: the side that is gone, and
        /// how. Absent before ticket 0017 and for a clean merge.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// Two runs of this clone, `a` and `b`, change one resource or more,
    /// committed or not (ticket 0126): the watcher read it from their
    /// worktrees, before either commits. It claims nothing.
    Overlap {
        /// One run's branch.
        a: String,
        /// The other's.
        b: String,
        /// The resources both change (`path:<path>` for a file).
        resources: Vec<String>,
        /// Of `resources`, those one side changes only uncommitted (no
        /// commit since its fork touches its paths in it). Left out when
        /// none is.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        uncommitted: Vec<String>,
        /// Of `resources`, those holding a path both sides added. Left
        /// out when none does.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        add_add: Vec<String>,
        /// Of `resources`, those only `regenerated`, which `land`
        /// rewrites. Left out when none is.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        mechanical: Vec<String>,
    },
    /// `a` and `b`, which overlapped, change no resource in common any
    /// more, or one of them is no longer a live run (`why` says which).
    OverlapCleared {
        /// One run's branch.
        a: String,
        /// The other's.
        b: String,
        /// The side that is gone; absent when they no longer overlap.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// The land lock (`lock`: `ref` or `file`) of `item`'s landing: its
    /// `action` is `take`, `release` (`landed`, `merged`, `adopter
    /// broken`) or `keep` (a landing that failed or was stopped with the
    /// ref still held, ticket 0142); `wait`, and a `release` with the item not on `main`, only
    /// in a journal written before ticket 0031, which writes
    /// [`Kind::LandQueued`] and [`Kind::LandReleased`] for them.
    LandLock {
        /// The item whose landing holds it, or waits for it.
        item: String,
        /// `ref` (`refs/shuyi-crew/land` on `origin`) or `file`
        /// (`land.lock`).
        lock: String,
        /// `take`, `wait`, `release` or `keep`.
        action: String,
        /// Why: `taken`, `adopted`, who holds it, or why it is let go of.
        why: String,
        /// A `take`'s attempt, `<clone>-<folder>` (ticket 0031): the lock
        /// names it, and a holder is this clone's only when this journal
        /// has its `take`. None before ticket 0031.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        attempt: Option<String>,
    },
    /// `item`'s landing is queued (ticket 0031): another landing holds the
    /// land lock, and `land` returned at once, exit 3 (or past its
    /// `--wait`). Each holder field is `null` when its record can't be
    /// read.
    LandQueued {
        /// The item queued.
        item: String,
        /// The holder's item.
        behind: Option<String>,
        /// The holder's branch (the event's own `branch` is the writer's).
        behind_branch: Option<String>,
        /// The holder's attempt, `<clone>-<folder>`; `null` for a lock
        /// taken before ticket 0031.
        attempt: Option<String>,
    },
    /// The land lock of `item`'s landing was let go of with the item not
    /// on `main` (ticket 0031): a failed step, a stop, its pull request
    /// closed, its lander gone, or `land --break`. A run queued behind it
    /// runs `land` again.
    LandReleased {
        /// The item whose lock it was.
        item: String,
        /// Its branch (the event's own `branch` is the writer's, which may
        /// be another landing's).
        item_branch: String,
        /// Its landing's attempt; `null` for a lock taken before ticket
        /// 0031.
        attempt: Option<String>,
        /// Why: `failed at <step>`, `stopped at <step>`, `closed`,
        /// `holder-gone` or `broken`; `merge held`, `merge refused` or `merge unknown`, the lock
        /// a merge took side by side (ticket 0131).
        why: String,
    },
    /// A step of `item`'s landing ran: `rebase`, a project command
    /// (`renumber`, `regenerate`, `bless`, `checks`), `push` or `merge`.
    LandStep {
        /// The item.
        item: String,
        /// The step.
        step: String,
        /// Whether it passed.
        ok: bool,
        /// A command's exit code, if it ran and exited.
        code: Option<i32>,
        /// The file its output is kept in, if it printed any.
        log: Option<String>,
        /// The commit it made or moved to, if any.
        commit: Option<String>,
        /// A rebase's paths whose conflict was taken from `main`.
        paths: Vec<String>,
        /// The step's wall-clock milliseconds (ticket 3708); none in an
        /// event written before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ms: Option<u64>,
    },
    /// `land` didn't merge `item`'s pushed pull request (ticket 0131), in a
    /// project whose `land.merge` has it merge: it waits, for what `why`
    /// says.
    MergeHeld {
        /// The item.
        item: String,
        /// The pull request's branch.
        item_branch: String,
        /// What it waits for.
        why: String,
        /// Its merge is the user's, not `land`'s (ticket 0304).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        user: bool,
    },
    /// `land` merged `item`'s pull request with the project's `land.merge`,
    /// and `land.pr_state` says so (ticket 0131).
    MergeDone {
        /// The item.
        item: String,
        /// The pull request's branch.
        item_branch: String,
        /// The commit on `main` that has it; `null` when git shows none.
        commit: Option<String>,
    },
    /// The project's `land.merge` ran, and whether it merged `item`'s pull
    /// request couldn't be read (ticket 0131): the next `land` of the item
    /// reads it again, and writes the `merge-done` of one that merged.
    MergeUnknown {
        /// The item.
        item: String,
        /// The pull request's branch.
        item_branch: String,
        /// How the command ended, and why its state can't be read.
        why: String,
    },
    /// What became of the preview of the sign-off item `item`, of
    /// `item_branch`, for the user to look at (ticket 0166,
    /// [`crate::preview`]).
    Preview {
        /// The item.
        item: String,
        /// Its branch.
        item_branch: String,
        /// `loaded`: the user can look at it. `waiting`: another item's is
        /// before it. `conflict`: it conflicts with the main branch, and
        /// nothing was shown. `none`: it couldn't be shown. `restored`: it
        /// was taken down. `declined`: the user said no.
        action: String,
        /// The patch it was made from, `sha256:<hex>`.
        patch: String,
        /// Where a `loaded` one is, when that isn't the studio pane.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        /// Why, for any but `loaded`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// The project's `land.merge` failed, or returned with the pull request
    /// not merged (ticket 0131).
    MergeRefused {
        /// The item.
        item: String,
        /// The pull request's branch.
        item_branch: String,
        /// What the command, or the look after it, said.
        why: String,
    },
    /// The user's answer to a floor question (`push-main`): the floor is
    /// what leaves the machine.
    Floor {
        /// The question.
        question: String,
        /// `yes` or `no`.
        answer: String,
        /// What it is about: for `push-main`, the branch pushed.
        target: String,
    },
    /// `worker` read the charter, whose digest was `digest`: the event's
    /// id `E<n>` gives the read id `R<n>` (ticket 3705).
    CharterRead {
        /// The worker the read id is issued to.
        worker: String,
        /// The charter's digest, `sha256:<hex>`.
        digest: String,
    },
    /// A state-changing call of `worker` used the read id `read`.
    Ack {
        /// The worker.
        worker: String,
        /// The read id, `R<n>`.
        read: String,
        /// The call: `land <item>` or `claim`.
        call: String,
    },
    /// `worker`'s chat was compacted: its read ids before this expire.
    Compacted {
        /// The worker.
        worker: String,
    },
    /// The local `main`'s commit `commit` pushed to `origin`: `started`
    /// (the floor answer used, before git runs), then `pushed`, `failed`, or
    /// `unknown` when `origin` couldn't say whether it arrived.
    PushMain {
        /// The commit pushed.
        commit: String,
        /// The branch pushed: a push of it uses only the answers for it.
        target: String,
        /// `started`, `pushed`, `failed` or `unknown`.
        state: String,
        /// Why it failed, or may have.
        why: Option<String>,
    },
    /// A successor session took over the open start `start`, with the
    /// handle `session` (ticket 3708): the run is live again.
    Session {
        /// The `start` event of the run.
        start: String,
        /// The successor's session handle.
        session: String,
    },
    /// The session working the open start `start` recorded its own handle
    /// `session` (ticket 0087): a session the user started, in the desktop
    /// app its own session id, never a conductor's helper, whose handle is
    /// the conductor's to record ([`Kind::Session`]). Written only on a run
    /// no conductor's handle is on, that its own session started, so a
    /// helper's own handle never replaces or pre-empts its conductor's.
    OwnSession {
        /// The `start` event of the run.
        start: String,
        /// The session's own handle.
        session: String,
    },
    /// A run or the conductor reported a problem with `item`'s task or its
    /// environment (ticket 3708): information, never approval. A blocking
    /// one holds the item (plan reason `problem`) until it is resolved.
    Problem {
        /// The item.
        item: String,
        /// `env`, `tool`, `ticket` or `other`.
        class: String,
        /// What is wrong, at most [`WHY_BYTES`] bytes.
        what: String,
        /// What it is about (a question `Q-…`, a file, an event), if given.
        #[serde(rename = "ref", default, skip_serializing_if = "Option::is_none")]
        reference: Option<String>,
        /// Whether it holds the item.
        blocking: bool,
    },
    /// The problem `problem` (its event) of `item` was resolved: its hold
    /// clears.
    Resolved {
        /// The item.
        item: String,
        /// The `problem` event.
        problem: String,
        /// How, if said.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// A worker's report on `item` was checked (ticket 3708): the report
    /// and the branch's actual paths are kept in the store (`out/<sha256>`),
    /// and the counts computed from the branch's diff, never from the
    /// worker's account.
    Report {
        /// The item.
        item: String,
        /// The `start` event of its run.
        start: String,
        /// The report as checked, a store ref (`out/<sha256>`).
        report: String,
        /// Every path the branch changed, a store ref.
        paths: String,
        /// How many paths it changed.
        changed: u32,
        /// How many fall outside the predicted footprint.
        outside: u32,
        /// The first few of those.
        first: Vec<String>,
        /// The paths changed that the worker's own list leaves out, when it
        /// gave one.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unlisted: Option<u32>,
        /// The paths the worker's list names that the branch didn't change.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        unchanged: Option<u32>,
        /// The most sub-agents it ran at once.
        most_at_once: u32,
        /// That number over the item's `agents` less one, when known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        overrun: Option<u32>,
    },
    /// One session an item spawned (a worker, a successor, a sub-agent, a
    /// validator), as its harness reported it (ticket 3708): what 3719's
    /// spend cap, 3742's retro, 3717 and 3768 read. A field the harness
    /// doesn't report is absent, never 0.
    Usage {
        /// The item.
        item: String,
        /// The `start` event of the item's run it is keyed to.
        start: String,
        /// The session's role: worker, successor, sub-agent or validator.
        role: String,
        /// The harness, as harnesses.ron names it.
        harness: String,
        /// The effort the session ran at.
        effort: String,
        /// The session's handle, when the usage was given by it (`journal
        /// sessions --usage`, ticket 0102): one session's usage is
        /// journaled once.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        session: Option<String>,
        /// Shuyi Crew's version.
        crew: String,
        /// The digest of the project's `shuyi-crew.ron`.
        config: String,
        /// The digest of harnesses.ron.
        harnesses: String,
        /// What the harness reported.
        #[serde(flatten)]
        reported: Box<Reported>,
    },
    /// The user set a course (ticket 3732): `goal` as they gave it,
    /// unfolded into `items` (its blockers included), which `plan` takes
    /// first, and nothing off it without `fill`. It replaces any earlier
    /// course.
    Course {
        /// The goal as given: a milestone, ids, a range.
        goal: String,
        /// The items it unfolded to, in wave order.
        items: Vec<String>,
        /// Whether a slot the course leaves idle takes a ready item off it.
        fill: bool,
        /// The conductor's short title in the user's words ("3D
        /// rendering"), the pane's goal.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        /// The conductor's groups, each a name and its items.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        groups: Vec<Group>,
        /// The ids its items wait on that the project's graph doesn't list.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        outside: Vec<String>,
        /// The worktree of the conductor that set it: its chat is the one
        /// the stop hook continues.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        worktree: Option<String>,
        /// The most workers the user allows at once, when they gave a
        /// count (ticket 0193); none in an older journal.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agents: Option<u32>,
        /// The harness its workers are launched in, once a call named one
        /// (ticket 0134): `step` and the watcher use it with no
        /// `--harness`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        harness: Option<String>,
        /// Its workers are chats of their own (`course --chats`, ticket
        /// 0097).
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        chats: bool,
        /// The milestones of the items the goal itself names (ticket 0248):
        /// a follow-up with another one stays off the course. Empty when
        /// they have none; `None` in an older journal.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        milestones: Option<Vec<String>>,
    },
    /// Items the user added to the course in force (ticket 0120), each
    /// with every open item it waits on that the course didn't hold, and
    /// the branches given for items that already have one. The course
    /// keeps its goal, title, groups and lines; `groups` revise them as a
    /// `groups` event does. One with only `agents` changes the user's
    /// limit (ticket 0193), one with only `harness` the course's harness
    /// (ticket 0134).
    CourseAdded {
        /// The items it added, in wave order; none when it only gives
        /// branches or a limit.
        items: Vec<String>,
        /// The groups it names, each whole: the items the group held and
        /// the ones the call put in it (a new name adds one).
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        groups: Vec<Group>,
        /// The ids the added items wait on that the project's graph
        /// doesn't list.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        outside: Vec<String>,
        /// The items that already have a branch (and maybe a pull
        /// request): `step` starts each there, never on a new branch.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        branches: Vec<GivenBranch>,
        /// The most workers the user allows at once from here on, when the
        /// call gave a count (ticket 0193).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agents: Option<u32>,
        /// The harness its workers are launched in, from here on
        /// (ticket 0134): `step` and the watcher use it with no
        /// `--harness`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        harness: Option<String>,
    },
    /// The course took the follow-ups of `from`, one of its items that
    /// landed (ticket 0055): written once for a course and an item, by the
    /// first call that plans after the landing, from the item's last
    /// report. Another with nothing `added` takes off the course what
    /// joined it from `from` and is planned for another milestone (ticket
    /// 0248).
    CourseGrown {
        /// The `course` event of the course that grew.
        course: String,
        /// The item that landed.
        from: String,
        /// The items it added, each follow-up after the open items it
        /// waits on.
        added: Vec<Follow>,
        /// The ones of `added` held as they joined, and why.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        held: Vec<HeldFollow>,
        /// What the report proposed that names no item the project lists:
        /// ideas nobody ticketed, for which nothing runs.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        unknown: Vec<String>,
        /// The ids the added items wait on that the project's graph
        /// doesn't list.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        outside: Vec<String>,
        /// The follow-ups planned for another milestone than the course's
        /// (ticket 0248): off the course from here on, until the user adds
        /// one.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        left_out: Vec<LeftOut>,
    },
    /// The course's order of priority changed (ticket 0281). The order in
    /// force is folded from these, as the groups are.
    CourseOrdered {
        /// The groups that go first, in order, as named; the others follow
        /// in the order they had.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        order: Vec<String>,
        /// What is marked next, in order, ahead of the marks in force.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        next: Vec<Marked>,
        /// What is marked no more.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        not_next: Vec<Marked>,
    },
    /// The course was ended (ticket 3732): the plan goes back to every
    /// ready item.
    CourseEnded {},
    /// The user's attention (ticket 3732): `attended` or `hands-off`.
    Mode {
        /// `attended` or `hands-off`.
        mode: String,
    },
    /// The user signed off `item`'s result at `patch` (ticket 3732): `land`
    /// lands a sign-off item only while its patch is still this one.
    SignOff {
        /// The item.
        item: String,
        /// Its patch's identity, `sha256:<hex>` (`docs/course.md`).
        patch: String,
    },
    /// The conductor hands out fix attempt `attempt` of `item` (ticket
    /// 3732), answering the failure `after` (its event): a new execution.
    Retry {
        /// The item.
        item: String,
        /// Which fix attempt, from 1.
        attempt: u32,
        /// The failing event it answers.
        after: String,
    },
    /// The user cleared `item`'s `failed` hold once its cause was fixed
    /// (ticket 3732): its attempts count from after `after`, the last
    /// failing event, which stays in the journal.
    FailedCleared {
        /// The item.
        item: String,
        /// The last failing event before the clear.
        after: String,
    },
    /// `done` refused `item` (ticket 3714 writes it): a failure the retry
    /// bound counts (ticket 3732).
    DoneRefused {
        /// The item.
        item: String,
        /// Why, in a line.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// The conductor named or revised its groups, or wrote lines for a
    /// group or an item (ticket 0045). A call names only what it changes:
    /// a group given replaces that group's items (an item is in one group,
    /// so naming it in another moves it), a group with no items is removed,
    /// and a line replaces that group's or item's line, `null` clearing
    /// it. The first set is the course's groups.
    Groups {
        /// The groups it gives.
        groups: Vec<Group>,
        /// The lines it writes.
        lines: Vec<Wording>,
    },
    /// The worker of the open start `start` put a question to the user in
    /// its own session and waits for the answer (ticket 0089): its run
    /// reads needs-you until an `answered` of it, a `session` of it (a
    /// successor took over) or a `finish` of it.
    Ask {
        /// The item.
        item: String,
        /// The `start` event of the run.
        start: String,
    },
    /// The chat that works the open start `start` recorded where it does
    /// (ticket 0097): `worktree`, a folder the app made, on the event's
    /// branch. Read in the start's place from then on.
    Adopted {
        /// The `start` event of the run.
        start: String,
        /// The worktree's root.
        worktree: String,
    },
    /// The user answered the question the worker of `start` asked (ticket
    /// 0089): its run is at work again.
    Answered {
        /// The item.
        item: String,
        /// The `start` event of the run.
        start: String,
    },
    /// The user paused the open start `start` (ticket 0130): its worker
    /// stops at its next checkpoint and waits, its start open and its slot
    /// kept, until a `resumed` of it.
    Paused {
        /// The item.
        item: String,
        /// The `start` event of the run.
        start: String,
        /// Why, if said.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
    },
    /// The user resumed the paused start `start` (ticket 0130): its run is
    /// as it was before the pause.
    Resumed {
        /// The item.
        item: String,
        /// The `start` event of the run.
        start: String,
    },
    /// Something is owed (ticket 0136): a promise the event's branch's chat
    /// made for later. Open until an `owed-kept` or `owed-dropped` of it.
    Owed {
        /// What, in a sentence.
        what: String,
        /// To whom: `user`, or an item's id for its worker.
        to: String,
        /// When: `after-compaction`, `after:<item>`, `course-end` or
        /// `next-message`.
        due: String,
    },
    /// The `owed` line `owed` was done (ticket 0136).
    OwedKept {
        /// The `owed` event.
        owed: String,
    },
    /// The user no longer wants what the `owed` line `owed` promised
    /// (ticket 0136).
    OwedDropped {
        /// The `owed` event.
        owed: String,
        /// What the user said, at most [`WHY_BYTES`] bytes.
        why: String,
    },
    /// Shuyi Studio held a notice that needs nothing back from the
    /// conductor's chat (ticket 0262), so it took no turn there. It wakes
    /// nobody.
    NoticeHeld {
        /// Which notice: `worker-waits`, `worker-reported` or `no-review`.
        notice: String,
        /// What it came from: the agent's id, or `#<pull request>`.
        from: String,
    },
    /// A run says it starts on `resources`, and why (ticket 3730): every
    /// other live run whose claims, predicted footprint or intents share
    /// one of them hears it (`docs/messages.md`).
    Intent {
        /// The run: its branch.
        run: String,
        /// The resources it starts on (`path:<path>` for a file).
        resources: Vec<String>,
        /// The paths it named, those it gave as resources left out.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        paths: Vec<String>,
        /// Why, at most [`WHY_BYTES`] bytes.
        why: String,
    },
    /// A run's answer to the event `to` (ticket 3730). `answer` is the
    /// reply's kind: `overlap` (me too), `tell_me` (send me your choice),
    /// `concern` (it holds the next commit of `resources` until an `ack`
    /// or an `agree`) or `ack`. An `overlap` with `with` was synthesized,
    /// not replied: a claim took or was refused on a resource another
    /// live run holds outside a predicted footprint.
    Reply {
        /// The event answered, `E<n>`.
        to: String,
        /// The run answering: its branch.
        run: String,
        /// `overlap`, `tell_me`, `concern` or `ack`.
        answer: String,
        /// What it is about: of `to`'s resources, all of them when not
        /// given.
        resources: Vec<String>,
        /// Why, at most [`WHY_BYTES`] bytes.
        why: String,
        /// A synthesized overlap's other run: its branch.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        with: Option<String>,
        /// A synthesized overlap's other run's item, when one is known.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        with_item: Option<String>,
    },
    /// `run` waits for the item `on` to land (ticket 3752): `wait-for`, or
    /// `reply --kind waits`. Closed by `on`'s `landed`, or with the run.
    Waits {
        /// The run waiting: its branch.
        run: String,
        /// The item it waits for.
        on: String,
        /// Why, at most [`WHY_BYTES`] bytes.
        why: String,
        /// `fixes` (`on` fixes a failure of the run's) or `builds-on` (the
        /// run reads or reuses its code), which one written without it is.
        #[serde(default = "builds_on")]
        reason: String,
        /// The event it answers, `E<n>`, when it was a reply.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        to: Option<String>,
    },
    /// `item` is on `main` (ticket 3752), however it landed: written once,
    /// by the first call that sees it. Its readers are decided then.
    Landed {
        /// The item.
        item: String,
        /// Its pull request, `#<n>`, when known.
        pr: Option<String>,
        /// The commit of `main` that brought it in, when known.
        commit: Option<String>,
        /// `main` just before it, when known.
        base: Option<String>,
        /// Its title, when known.
        title: Option<String>,
        /// The runs it reaches, and why each.
        to: Vec<Reached>,
    },
    /// The push that wakes the run `to` for the `landed` event `line`
    /// (ticket 3752): `sending` before it is sent, which counts for 60
    /// seconds, then `sent` or `failed`.
    Woke {
        /// The `landed` event, `E<n>`.
        line: String,
        /// The run woken: its branch.
        to: String,
        /// `sending`, `sent` or `failed`.
        state: String,
    },
    /// A run's decision on `resources` (ticket 3730), sent to those who
    /// asked `tell_me` on `thread`; or, with `owner`, the hand-over of an
    /// agreement's shared piece to `owner`, its owner before `from` gone
    /// before its item was done.
    Choice {
        /// The run deciding: its branch.
        run: String,
        /// The resources.
        resources: Vec<String>,
        /// What it decided, at most [`WHY_BYTES`] bytes.
        what: String,
        /// The thread it answers, `E<n>`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        thread: Option<String>,
        /// A hand-over's new owner.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        owner: Option<String>,
        /// A hand-over's owner before.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<String>,
    },
    /// `run` agrees that `owner` builds the shared piece of `thread`, its
    /// shape `shape` (ticket 3730): ownership, never an order.
    Agree {
        /// The thread, `E<n>`.
        thread: String,
        /// The run that builds the shared piece: its branch.
        owner: String,
        /// The piece's shape (a signature, a file, a name), at most
        /// [`WHY_BYTES`] bytes.
        shape: String,
        /// The run agreeing: its branch.
        run: String,
    },
    /// Anything else a run wants others to read (ticket 3730): free text,
    /// tags in the run's own words. No code acts on its tags, and it never
    /// assigns work.
    Note {
        /// The run: its branch, or `main` for the conductor.
        run: String,
        /// The resources it is about; none reaches only `to` and the
        /// conductor.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        resources: Vec<String>,
        /// The event it answers, `E<n>`.
        #[serde(rename = "re", default, skip_serializing_if = "Option::is_none")]
        re: Option<String>,
        /// Its tags.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        tags: Vec<String>,
        /// The runs it is sent to by hand.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        to: Vec<String>,
        /// The text, at most [`WHY_BYTES`] bytes.
        text: String,
    },
    /// A permission request of `item`'s worker was denied, not left
    /// waiting, because nobody answers one while the mode is hands-off
    /// (ticket 0142): the harness's hook wrote it. The call was outside
    /// what the user's own settings allow; nothing widened them.
    Denied {
        /// The item.
        item: String,
        /// The `start` event of the run.
        start: String,
        /// The tool the worker called.
        tool: String,
        /// The call, cut short (a shell command's first line); absent for
        /// a tool with none to name, or one with a credential's shape.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        call: Option<String>,
    },
    /// The user changed `item`'s scope while it ran (ticket 0158): the
    /// conductor journaled the user's own words, checked against what the
    /// harness's hook recorded of its session. Open until a
    /// `scope-accepted` or a `scope-declined` names it.
    ScopeAmended {
        /// The item.
        item: String,
        /// The user's words, as typed.
        words: String,
        /// The digest of the prompt that held them.
        prompt: String,
        /// The session the user typed it in.
        session: String,
    },
    /// `item`'s worker took the amendment into its ticket (ticket 0158).
    ScopeAccepted {
        /// The item.
        item: String,
        /// The `scope-amended` event, `E<n>`.
        amendment: String,
    },
    /// `item`'s worker declined the amendment, which becomes a ticket of
    /// its own (ticket 0158).
    ScopeDeclined {
        /// The item.
        item: String,
        /// The `scope-amended` event, `E<n>`.
        amendment: String,
        /// `touches`, `size` or `green`.
        reason: String,
        /// Why, at most [`WHY_BYTES`] bytes.
        why: String,
    },
    /// `fix claim` or `fix release` changed who fixes a check that fails on
    /// `main` (tickets 0084 and 0168), written once the claim's ref was.
    /// Every live run hears it, and a run that starts later hears a check's
    /// last one while its claim stands (`docs/messages.md`). The ref is the
    /// truth; this event only tells of it.
    Fix {
        /// The check's key, the last part of its claim's ref.
        key: String,
        /// The check.
        check: String,
        /// The branch that claims it or let it go.
        owner: String,
        /// `claimed` (a renewal or a takeover too), `released` (its fix
        /// landed) or `gave-up`.
        state: String,
    },
    /// A long call of `item` (`call`: `land`) was started detached (ticket
    /// 0142): the command returned once this was written, and the call
    /// runs on, its output in `log`. Open until a `detached-finish` names
    /// it, or a later `detached-start` of the same item and call.
    DetachedStart {
        /// The item.
        item: String,
        /// The call: `land`.
        call: String,
        /// The file its output is kept in.
        log: String,
    },
    /// The detached call `start` (its `detached-start` event) ended with
    /// the exit code `code`, `None` when it ended without one (killed).
    /// Written by the call's own supervisor, never by its caller.
    DetachedFinish {
        /// The item.
        item: String,
        /// The call: `land`.
        call: String,
        /// The `detached-start` event.
        start: String,
        /// The call's exit code, if it exited with one.
        code: Option<i32>,
    },
    /// The watcher answered for the course's open pull requests (ticket
    /// 0185): a pull request into the base merged or closed, the base
    /// moved, or a verdict went from ready to not ready or back. Written
    /// before it is printed; with no line in `prs` it wakes nobody and only
    /// keeps `base` and `seen` for the next look.
    PullRequests {
        /// The base's tip on `origin` as last read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        base: Option<String>,
        /// When the last ended pull request the host listed ended, as the
        /// host writes it; empty when it listed none, absent while its list
        /// was never read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        seen: Option<String>,
        /// What ended since the event before, `#161 merged` or
        /// `#161 closed` each.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        ended: Vec<String>,
        /// Whether the base's tip moved since the event before.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        moved: bool,
        /// Each open pull request answered for.
        prs: Vec<PrLine>,
    },
    /// The host closed the pull request of `item`'s run `start` unmerged
    /// (ticket 0134), seen by the watcher: whether to reopen it, work on or
    /// drop the item is the conductor's to settle. Nothing is released.
    PullRequestClosed {
        /// The item.
        item: String,
        /// The run's `start` event.
        start: String,
        /// The branch's tip then: a later push, or a reopened one closed
        /// again, is news again.
        tip: String,
        /// The pull request's URL, when the host's list gave it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pr: Option<String>,
    },
    /// Something about the open pull request of `item`'s run `start`
    /// changed (ticket 0255), read from the host by the watcher: once for a
    /// commit and a change, and never of a commit that isn't its head any
    /// more.
    PullRequestChanged {
        /// The item, or `#<n>` of one that has none (ticket 0256).
        item: String,
        /// Its title, of one that has no item.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        title: Option<String>,
        /// The run's `start` event, or the `pull-request-added` one.
        start: String,
        /// The pull request's URL.
        pr: String,
        /// Its head commit, which this is about.
        commit: String,
        /// `conflict`, with its base; `check-failed`, one, others perhaps
        /// still running; or `checks-finished`, every one.
        change: String,
        /// Which: the checks that failed, the base, or how many finished.
        what: String,
    },
    /// A pull request that has no item joined the course in force (ticket
    /// 0256): the watcher hears it as an item's, until a
    /// `pull-request-dropped` of it or the course's end.
    PullRequestAdded {
        /// Its number.
        number: u64,
        /// Its title, as the host gave it.
        title: String,
        /// Its branch on `origin`: `branch` is the writer's.
        pr_branch: String,
    },
    /// The pull request `number`, added so, is on the course no more.
    PullRequestDropped {
        /// Its number.
        number: u64,
        /// Its title, as it was added.
        title: String,
        /// `merged` or `closed`, as the watcher read it; none when it was
        /// dropped by `pr --drop`.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        ended: Option<String>,
    },
    /// The watcher stopped hearing pull requests live, or does again (ticket
    /// 0255), each reason said once. It wakes nobody.
    Watching {
        /// Whether they are heard live again.
        live: bool,
        /// Why not: `no-gh`, `signed-out`, `too-old`, `not-enabled`,
        /// `limit`, `too-many` or `stream`; or `no-watcher`, said by the
        /// `Stop` hook as it let a turn go (ticket 0257).
        #[serde(default, skip_serializing_if = "Option::is_none")]
        why: Option<String>,
        /// Which pull requests, `#<n>`; none for every one.
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        prs: Vec<String>,
        /// The line said.
        line: String,
    },
    /// A kind this build doesn't know, written by a newer one (ticket
    /// 0040): read, its id counted, and passed over by every reader but
    /// the watcher, which tells of it (ticket 0263), so
    /// a newer build's events never make the journal unreadable. Never
    /// written: `journal` prints its line as it was.
    #[serde(other)]
    Unknown,
}

/// Whether one run's pull request can be merged (ticket 0185), as
/// `shuyi-crew pr` says it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PrLine {
    /// The item, or `#<n>` of one that has none (ticket 0256).
    pub item: String,
    /// Its branch.
    pub branch: String,
    /// Its pull request, `#<n>`, when the host listed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pr: Option<String>,
    /// `ready`, `waiting` or `needs a fix`.
    pub verdict: String,
    /// The whole line, at most 300 bytes.
    pub line: String,
    /// It waits only for the host to work out whether it merges.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub settling: bool,
    /// It needs the base taken in and its checks run again: a conflict, or
    /// a merge its checks depend on (ticket 0212). `step` offers its run.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub again: bool,
    /// It couldn't be read: no verdict (ticket 0263). Never journaled as
    /// such.
    #[serde(skip)]
    pub unread: bool,
    /// Its head commit, where it has no item (ticket 0295): the user is told
    /// once of each that is ready.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub head: Option<String>,
    /// That commit again, once the user was told that it is ready.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub told: Option<String>,
}

impl PrLine {
    /// What its line is the last one of: its branch, or the pull request
    /// itself where it has no item, as two may have one branch.
    pub fn key(&self) -> &str {
        if self.item.starts_with('#') {
            &self.item
        } else {
            &self.branch
        }
    }
}

/// A course's group (ticket 3732): a name the conductor wrote in the
/// user's words, and its items.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Group {
    /// The name ("lighting").
    pub name: String,
    /// Its items.
    pub items: Vec<String>,
}

/// An item a course took on a landing (ticket 0055).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Follow {
    /// The item.
    pub item: String,
    /// How far from the goal it is: 1 for a follow-up of an item the goal
    /// unfolded to, one more than its parent's for a follow-up's own.
    pub generation: u32,
    /// The follow-up that waits on it, when it joined only for that.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub blocks: Option<String>,
}

/// An item a course took and holds (ticket 0055).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HeldFollow {
    /// The item.
    pub item: String,
    /// The plan's code for the hold.
    pub code: shuyi_crew_plan::Code,
}

/// A follow-up a course leaves out (ticket 0248).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LeftOut {
    /// The item.
    pub item: String,
    /// The milestone the project plans it for.
    pub milestone: String,
}

/// An item's branch, given when it joined the course (ticket 0120): the
/// branch that already carries it, and its pull request, if one is open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GivenBranch {
    /// The item.
    pub item: String,
    /// Its branch.
    pub branch: String,
    /// Its pull request's number.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pr: Option<u64>,
}

/// A line the conductor wrote for a group or an item (ticket 0045): one
/// of `group` and `item`, and the words, `None` clearing it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Wording {
    /// The group, by name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// The item, by id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// The words, in the user's terms; `None` clears the line.
    pub line: Option<String>,
}

/// What a `course-ordered` event marks (ticket 0281): one of `group` and
/// `item`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Marked {
    /// The group, by name: the items it held as the event was written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub group: Option<String>,
    /// The item, by id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
}

/// A ref on `origin` and the commit it pointed at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefAt {
    /// The ref's full name.
    pub name: String,
    /// The commit.
    pub commit: String,
}

/// What a harness reported of one session; each field it doesn't report
/// is absent (harnesses.ron's `usage` row says which it does).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Reported {
    /// The harness's version.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub harness_version: Option<String>,
    /// The served model or models, as the harness's result names them.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<Vec<String>>,
    /// Token counts by billing class (`input`, `output`, `cache_read`, ...).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tokens: Option<BTreeMap<String, u64>>,
    /// The cost, as the harness wrote it (`0.42 USD`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost: Option<String>,
    /// The turns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turns: Option<u64>,
    /// The tool calls.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<u64>,
    /// The wall-clock milliseconds.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub wall_ms: Option<u64>,
    /// Why the session ended, as the harness said it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub end_reason: Option<String>,
    /// The transcript's path or the session's id.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transcript: Option<String>,
    /// The commit of Shuyi Studio's mod, when one ran.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mod_commit: Option<String>,
}

impl Reported {
    /// The names of the fields given, in order.
    pub fn given(&self) -> Vec<&'static str> {
        let mut out = Vec::new();
        let mut add = |name, has: bool| {
            if has {
                out.push(name);
            }
        };
        add("harness_version", self.harness_version.is_some());
        add("models", self.models.is_some());
        add("tokens", self.tokens.is_some());
        add("cost", self.cost.is_some());
        add("turns", self.turns.is_some());
        add("tool_calls", self.tool_calls.is_some());
        add("wall_ms", self.wall_ms.is_some());
        add("end_reason", self.end_reason.is_some());
        add("transcript", self.transcript.is_some());
        out
    }
}

/// Who writes an event: the branch and the commit it is at.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Writer {
    /// The branch, if any.
    pub branch: Option<String>,
    /// `HEAD`'s commit, if any.
    pub head: Option<String>,
    /// Why git couldn't say the branch or the commit: git's reason, kept
    /// so a write reports it instead of "HEAD is detached" (ticket 0013).
    pub unreadable: Option<String>,
}

impl Writer {
    /// The writer in `dir`'s worktree now: git is asked each time, in one
    /// process (ticket 0196). A writer is a value to pass on, never past
    /// what can move `HEAD`: a git command that writes, a project's command
    /// or a wait (a lock, a poll, a sleep). When the one process can't say
    /// both, two calls tell a branch with no commit from a detached `HEAD`
    /// and from a git that can't answer (ticket 0013).
    pub fn here(dir: &Path) -> Self {
        if let Some(at) = git::at(dir) {
            return Self::read(at);
        }
        let mut unreadable = None;
        let branch = git::current_branch(dir).unwrap_or_else(|e| {
            unreadable = Some(e);
            None
        });
        let head = git::head(dir).unwrap_or_else(|e| {
            unreadable.get_or_insert(e);
            None
        });
        Self {
            branch,
            head,
            unreadable,
        }
    }

    /// The writer of `place`, as it was read; asked again when that read
    /// couldn't say.
    pub fn of(place: &git::Place) -> Self {
        place
            .at
            .clone()
            .map_or_else(|| Self::here(&place.root), Self::read)
    }

    fn read((branch, head): git::At) -> Self {
        Self {
            branch,
            head: Some(head),
            unreadable: None,
        }
    }

    /// The writer's branch; an error when git couldn't say (its reason),
    /// else `detached` when `HEAD` is detached.
    pub fn on_branch_or(&self, detached: &str) -> Result<&str, String> {
        self.read_branch()?.ok_or_else(|| detached.to_owned())
    }

    /// The writer's branch, `None` when `HEAD` is detached; an error when
    /// git couldn't say (its reason), never read as "detached".
    pub fn read_branch(&self) -> Result<Option<&str>, String> {
        self.readable().map(|()| self.branch.as_deref())
    }

    /// An error when git couldn't say the branch or the commit: its reason.
    pub fn readable(&self) -> Result<(), String> {
        match &self.unreadable {
            Some(why) => Err(format!("git can't say this worktree's branch: {why}")),
            None => Ok(()),
        }
    }

    /// The writer's branch: [`Writer::on_branch_or`] with [`git::DETACHED`].
    pub fn on_branch(&self) -> Result<&str, String> {
        self.on_branch_or(git::DETACHED)
    }
}

/// How a session or a run ended (ticket 3708): a closed set, so plumbing
/// is never read as a failed ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// It landed: the run is over.
    Landed,
    /// It was given up: the run is over.
    Abandoned,
    /// A limit ended the session (a backstop, the context, a time limit),
    /// not a failure: the run goes on.
    Capped(Cap),
    /// The session ended on an error of its environment: the run goes on.
    Errored(ErrorClass),
    /// The session returned with neither a work report nor a finish (it
    /// ended on a question, a plan or a promise): the run goes on.
    EndedUnfinished,
    /// A word an older journal wrote that this set doesn't have: read, and
    /// never as a failure. It closes the run, as it did when written.
    Other(String),
}

/// The limit a `capped` session met.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cap {
    /// The harness row's tool-call backstop.
    ToolCalls,
    /// The harness row's byte backstop.
    Bytes,
    /// The harness's hard context limit.
    Context,
    /// A tool call's time limit.
    Time,
}

/// The class of an `errored` session's error.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorClass {
    /// The model's API.
    Api,
    /// The subscription's usage limit.
    UsageLimit,
    /// The harness crashed.
    HarnessCrash,
    /// The served model wasn't the one asked for.
    ModelMismatch,
    /// A tool failed.
    Tool,
}

/// The outcomes of one word, with no `:<class>`.
const PLAIN: [(&str, Outcome); 3] = [
    ("landed", Outcome::Landed),
    ("abandoned", Outcome::Abandoned),
    ("ended-unfinished", Outcome::EndedUnfinished),
];

const CAPS: [(&str, Cap); 4] = [
    ("tool-calls", Cap::ToolCalls),
    ("bytes", Cap::Bytes),
    ("context", Cap::Context),
    ("time", Cap::Time),
];

const CLASSES: [(&str, ErrorClass); 5] = [
    ("api", ErrorClass::Api),
    ("usage-limit", ErrorClass::UsageLimit),
    ("harness-crash", ErrorClass::HarnessCrash),
    ("model-mismatch", ErrorClass::ModelMismatch),
    ("tool", ErrorClass::Tool),
];

/// The most bytes of a finish's `why`.
pub const WHY_BYTES: usize = 2048;

impl Outcome {
    /// The words `journal finish` takes, for its refusal.
    pub const WORDS: &str = "landed, abandoned, capped:<cap> (tool-calls, bytes, context, time), \
         errored:<class> (api, usage-limit, harness-crash, model-mismatch, tool), \
         ended-unfinished";

    /// Every word [`Outcome::parse`] takes, the closed set: the help lists
    /// each (ticket 0029's coverage test).
    #[cfg(test)]
    pub fn words() -> Vec<String> {
        let plain = PLAIN.iter().map(|(n, _)| (*n).to_owned());
        let caps = CAPS.iter().map(|(n, _)| format!("capped:{n}"));
        let classes = CLASSES.iter().map(|(n, _)| format!("errored:{n}"));
        plain.chain(caps).chain(classes).collect()
    }

    /// The outcome `word` names, or a refusal naming the allowed words.
    pub fn parse(word: &str) -> Result<Self, String> {
        match Self::read(word) {
            Self::Other(_) => Err(format!(
                "`{word}` isn't an outcome: the allowed ones are {}",
                Self::WORDS
            )),
            outcome => Ok(outcome),
        }
    }

    /// The outcome `word` names, as a reader takes it: a word this set
    /// doesn't have (an older journal's) is [`Outcome::Other`].
    pub fn read(word: &str) -> Self {
        match word.split_once(':') {
            None => PLAIN
                .iter()
                .find(|(n, _)| *n == word)
                .map_or_else(|| Self::Other(word.to_owned()), |(_, o)| o.clone()),
            Some(("capped", c)) => {
                of(&CAPS, c).map_or_else(|| Self::Other(word.to_owned()), Self::Capped)
            }
            Some(("errored", c)) => {
                of(&CLASSES, c).map_or_else(|| Self::Other(word.to_owned()), Self::Errored)
            }
            Some(_) => Self::Other(word.to_owned()),
        }
    }

    /// Its word, as the journal writes it.
    pub fn word(&self) -> String {
        match self {
            Self::Landed => "landed".to_owned(),
            Self::Abandoned => "abandoned".to_owned(),
            Self::Capped(c) => format!("capped:{}", name(&CAPS, *c)),
            Self::Errored(e) => format!("errored:{}", name(&CLASSES, *e)),
            Self::EndedUnfinished => "ended-unfinished".to_owned(),
            Self::Other(w) => w.clone(),
        }
    }

    /// Whether it closes the run's start (0014's open-start check): only
    /// `landed`, `abandoned` and an older journal's word.
    pub fn closes(&self) -> bool {
        matches!(self, Self::Landed | Self::Abandoned | Self::Other(_))
    }
}

/// The value of `word` in `table`.
fn of<T: Copy>(table: &[(&str, T)], word: &str) -> Option<T> {
    table.iter().find(|(n, _)| *n == word).map(|t| t.1)
}

/// The word of `value` in `table`.
fn name<T: Copy + PartialEq>(table: &[(&'static str, T)], value: T) -> &'static str {
    table.iter().find(|(_, x)| *x == value).map_or("", |t| t.0)
}

/// Whether a `finish` event closes its run's start: one written before
/// ticket 0014 named no start and always did.
pub fn finish_closes(outcome: &str, start: Option<&String>) -> bool {
    start.is_none() || Outcome::read(outcome).closes()
}

/// `claims.ron`: every claim of every live run of this clone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claims {
    /// The schema version, [`CLAIMS_VERSION`].
    pub version: u32,
    /// The claims, oldest first.
    pub claims: Vec<Claim>,
}

impl Default for Claims {
    fn default() -> Self {
        Self {
            version: CLAIMS_VERSION,
            claims: Vec::new(),
        }
    }
}

/// One resource held by one run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Claim {
    /// The resource's id, as the project's `resources` command names it,
    /// or `path:<path>`.
    pub resource: String,
    /// Whether no other run may write it while this one holds it.
    pub exclusive: bool,
    /// The holder: its branch.
    pub branch: String,
    /// The holder's worktree.
    pub worktree: String,
    /// The `claim` event that took it.
    pub event: String,
    /// For an exclusive resource, its shared ref on `origin`.
    pub shared: Option<SharedRef>,
    /// Set while a process claims or releases it outside the lock, its
    /// ref's push or delete in flight (ticket 0059). A pending claim
    /// holds, as a claim does; one whose process is gone is let go of by
    /// the sweep. Absent in a version-1 file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pending: Option<Pending>,
}

/// What a process is doing to a claim outside the lock, and which process.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    /// Claiming it or releasing it.
    pub op: Op,
    /// Its process id.
    pub pid: u32,
    /// When its process started, in seconds since the Unix epoch: with
    /// the id, it names one process.
    pub started: u64,
}

/// What a [`Pending`] claim waits on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Op {
    /// Its claim: its ref is being pushed. Made held, or removed, once
    /// the push is done.
    Claim,
    /// Its release: its ref is being deleted. Removed once the delete is
    /// done, or held again when it timed out.
    Release,
}

impl Pending {
    /// This process, doing `op`.
    pub fn me(op: Op) -> Self {
        let pid = std::process::id();
        Self {
            op,
            pid,
            started: crate::process::started(pid).unwrap_or(0),
        }
    }

    /// Whether its process still runs.
    pub fn alive(&self) -> bool {
        crate::process::alive(self.pid, self.started)
    }
}

/// An exclusive claim's ref, `refs/shuyi-crew/claims/res/<h>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedRef {
    /// The ref's full name.
    pub name: String,
    /// The commit made for it, which a release leases on.
    pub commit: String,
    /// Whether `origin` has it; `false` when it was out of reach, and the
    /// next claim pushes it again.
    pub pushed: bool,
}

/// The live state of one clone.
#[derive(Debug, Clone)]
pub struct Store {
    dir: PathBuf,
}

/// Who holds a land lock in this clone: `land.holder`, or a lander's own
/// `land/<item>/lander.holder` (ticket 0031), as its holder wrote it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LandHolder {
    /// The item landing.
    pub item: String,
    /// Its branch.
    pub branch: String,
    /// Its attempt, `<clone>-<folder>`; none in a record written before
    /// ticket 0031.
    pub attempt: Option<String>,
}

impl LandHolder {
    /// Its record: one `key: value` line each.
    pub fn text(&self) -> String {
        let attempt = self
            .attempt
            .as_ref()
            .map_or_else(String::new, |a| format!("attempt: {a}\n"));
        format!("item: {}\nbranch: {}\n{attempt}", self.item, self.branch)
    }

    /// The holder a record's `text` names, if it names one; a record
    /// written before ticket 0031, `<item> on <branch>`, too.
    pub fn read(text: &str) -> Option<Self> {
        let field = |key: &str| {
            text.lines().find_map(|l| {
                l.strip_prefix(key)
                    .and_then(|r| r.strip_prefix(": "))
                    .map(|v| v.trim().to_owned())
            })
        };
        if let (Some(item), Some(branch)) = (field("item"), field("branch")) {
            return Some(Self {
                item,
                branch,
                attempt: field("attempt"),
            });
        }
        let (item, branch) = text.trim().split_once(" on ")?;
        Some(Self {
            item: item.to_owned(),
            branch: branch.to_owned(),
            attempt: None,
        })
    }
}

/// How many times [`Store::try_land`] tries a lock that a look may have.
const LOOKED_AT: u32 = 10;

/// What a look at the land lock of a local `main` saw
/// ([`Store::land_held`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LandHeld {
    /// No lander holds it.
    Free,
    /// A lander does, as its record says, if it can be read.
    By(Option<LandHolder>),
}

/// The land lock of a project landing on its local `main`, or a lander's
/// own lock of its item, held until this is dropped or its process ends.
pub struct LandLock {
    holder: PathBuf,
    _lock: File,
}

impl Drop for LandLock {
    fn drop(&mut self) {
        let _ = fs::write(&self.holder, "");
    }
}

/// The clone's one watcher (ticket 0255), until this is dropped or its
/// process ends, however it ends.
#[derive(Debug)]
pub struct WatcherLock {
    _lock: File,
    store: Store,
}

impl Drop for WatcherLock {
    /// Notes, before another can take over, since when nothing hears the
    /// pull requests this one heard (ticket 0260).
    fn drop(&mut self) {
        let own = self.store.watcher_record();
        if let Some(record) = own.filter(|r| r.process == std::process::id())
            && let Err(e) = self.store.set_watcher_record(&record.ended(now()))
        {
            eprintln!("shuyi-crew: {e}");
        }
    }
}

/// How long a watcher waits for the one before it to end.
const TAKE_OVER: std::time::Duration = std::time::Duration::from_secs(180);

/// How one pull request of the course is watched, in the watcher's record.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Watched {
    /// The item, or `#<n>` of a pull request that has none.
    pub item: String,
    /// The branch.
    pub branch: String,
    /// Its pull request's URL, where the host gave it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pr: Option<String>,
    /// `live`, `polled`, or `no`: it couldn't be read at all.
    pub heard: String,
    /// Why it isn't `live`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
    /// Since when nothing hears it live, in seconds since the epoch, kept
    /// from one watcher to the next (ticket 0260); none while it is `live`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub since: Option<u64>,
}

/// What the watcher says of itself in `watcher.json`. It lives while
/// `watcher.lock` is held.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatcherRecord {
    /// The harness' session that started it, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session: Option<String>,
    /// Its process.
    pub process: u32,
    /// Its last look at the host, or its start before the first, in seconds
    /// since the epoch.
    pub looked: u64,
    /// The course of chats it was started beside by Shuyi Crew itself
    /// (ticket 0258): it is that conductor's, though its session isn't.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub course: Option<String>,
    /// When it began, in seconds since the epoch (ticket 0260).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub began: Option<u64>,
    /// What it is at between two looks (ticket 0291); none once it looked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<At>,
    /// The course's open pull requests as it watches them.
    pub prs: Vec<Watched>,
}

/// The one call a watcher waits for.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct At {
    /// Its command.
    pub what: String,
    /// When its deadline is over, in seconds since the epoch.
    pub until: u64,
}

impl WatcherRecord {
    /// This record, written after `before`: each pull request not heard live
    /// goes on from when it last was (ticket 0260).
    pub fn after(mut self, before: Option<&Self>) -> Self {
        for pr in &mut self.prs {
            let was = before.and_then(|r| {
                let its = r.prs.iter().find(|w| w.item == pr.item)?;
                // `looked` is 0 once it stopped, which noted the time itself.
                its.since.or((r.looked > 0).then_some(r.looked))
            });
            pr.since = (pr.heard != "live").then(|| was.unwrap_or(self.looked));
        }
        self
    }

    /// This record as its watcher ends at `at`: nothing hears any from then.
    fn ended(mut self, at: u64) -> Self {
        for pr in &mut self.prs {
            pr.since.get_or_insert(at);
        }
        self
    }
}

/// The store, its lock held until this is dropped.
pub struct Locked<'a> {
    store: &'a Store,
    _lock: File,
}

impl Drop for Locked<'_> {
    fn drop(&mut self) {
        // Emptied before the lock is let go of: a record is never read as
        // a later holder's.
        let _ = fs::write(self.store.dir.join(LOCK_HOLDER), "");
    }
}

/// Who holds the store's lock, as `lock.holder` says: `pid <pid> at
/// <seconds since the Unix epoch>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockHolder {
    /// Its process id.
    pub pid: u32,
    /// When it took the lock, in seconds since the Unix epoch.
    pub at: u64,
}

impl LockHolder {
    /// This process, now.
    fn me() -> Self {
        Self {
            pid: std::process::id(),
            at: now(),
        }
    }

    /// Its line in `lock.holder`.
    fn line(self) -> String {
        format!("pid {} at {}\n", self.pid, self.at)
    }

    /// The holder a `lock.holder`'s `text` names, if it names one.
    pub fn read(text: &str) -> Option<Self> {
        let rest = text.trim().strip_prefix("pid ")?;
        let (pid, at) = rest.split_once(" at ")?;
        Some(Self {
            pid: pid.parse().ok()?,
            at: at.parse().ok()?,
        })
    }
}

/// Takes the file lock `path` for `holder`, written to `holder_path` once
/// held; `Ok(None)` while another process holds it.
fn try_file_lock(
    path: &Path,
    holder_path: &Path,
    holder: &LandHolder,
) -> Result<Option<LandLock>, String> {
    let file = OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    match file.try_lock() {
        Ok(()) => {
            fs::write(holder_path, holder.text())
                .map_err(|e| format!("{}: {e}", holder_path.display()))?;
            Ok(Some(LandLock {
                holder: holder_path.to_path_buf(),
                _lock: file,
            }))
        }
        Err(std::fs::TryLockError::WouldBlock) => Ok(None),
        Err(std::fs::TryLockError::Error(e)) => Err(format!("{}: can't lock: {e}", path.display())),
    }
}

/// `git hash-object` of `text`, written to a file of its own in `dir`
/// first (git, run by [`git::text`], is waited for under its deadline).
fn hash_object(dir: &Path, text: &str) -> Result<String, String> {
    let seed = dir.join(format!("{CLONE_ID}.{}.seed", std::process::id()));
    fs::write(&seed, text).map_err(|e| format!("{}: {e}", seed.display()))?;
    let id = git::text(dir, &["hash-object", "--", &seed.to_string_lossy()]);
    let _ = fs::remove_file(&seed);
    let id = id?;
    if id.is_empty() {
        return Err("`git hash-object` printed nothing".to_owned());
    }
    Ok(id)
}

/// The error of a wait for the lock that ended at `secs` seconds, while
/// `holder` (as `lock.holder` said, if it said) held it, at `now`.
fn lock_wait_error(path: &Path, secs: u64, holder: Option<LockHolder>, now: u64) -> String {
    let who = match holder {
        Some(h) => format!(
            "process {} holds it, since {} ({}s ago)",
            h.pid,
            h.at,
            now.saturating_sub(h.at)
        ),
        None => format!("its holder isn't named in {LOCK_HOLDER} yet"),
    };
    format!(
        "{}: waited {secs}s for the store's lock and gave up: {who}. Nothing was written; \
         try again, and if the same process still holds it, see what it is waiting on \
         (a network git call ends at `deadlines.network_git_secs`)",
        path.display()
    )
}

impl Store {
    /// The store of the clone `dir` is in, made if it is missing.
    pub fn open(dir: &Path) -> Result<Self, String> {
        Self::at(git::common_dir(dir)?.join(DIR))
    }

    /// The store in the folder `dir`, made if it is missing.
    pub fn at(dir: PathBuf) -> Result<Self, String> {
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        Ok(Self { dir })
    }

    /// Takes the lock, waiting for another writer to let it go for at
    /// most the lock's bound (`deadlines.lock_wait_secs`), then fails
    /// naming its holder. Once held, its holder record is written.
    pub fn lock(&self) -> Result<Locked<'_>, String> {
        use shuyi_crew::deadline;
        self.lock_within(deadline::at_most(deadline::get().lock_wait))
    }

    /// [`Store::lock`], waiting at most `secs` seconds.
    pub fn lock_within(&self, secs: u64) -> Result<Locked<'_>, String> {
        let path = self.dir.join(LOCK);
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let end = std::time::Instant::now() + std::time::Duration::from_secs(secs);
        let mut pause = std::time::Duration::from_millis(1);
        loop {
            if shuyi_crew::deadline::is_cut() {
                return Err(shuyi_crew::deadline::cut("the wait for the store's lock"));
            }
            match file.try_lock() {
                Ok(()) => break,
                Err(std::fs::TryLockError::WouldBlock) => {}
                Err(std::fs::TryLockError::Error(e)) => {
                    return Err(format!("{}: can't lock: {e}", path.display()));
                }
            }
            let left = end.saturating_duration_since(std::time::Instant::now());
            if left.is_zero() {
                return Err(lock_wait_error(&path, secs, self.lock_holder(), now()));
            }
            std::thread::sleep(pause.min(left));
            pause = (pause * 2).min(std::time::Duration::from_millis(50));
        }
        let locked = Locked {
            store: self,
            _lock: file,
        };
        let holder = self.dir.join(LOCK_HOLDER);
        fs::write(&holder, LockHolder::me().line())
            .map_err(|e| format!("{}: {e}", holder.display()))?;
        Ok(locked)
    }

    /// Who holds the lock now, as its record says; `None` when no one
    /// does, or the record is empty.
    pub fn lock_holder(&self) -> Option<LockHolder> {
        fs::read_to_string(self.dir.join(LOCK_HOLDER))
            .ok()
            .and_then(|t| LockHolder::read(&t))
    }

    /// The folder the store is in.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    /// The file the worker on `branch` writes its report in (ticket 0137):
    /// in the store, so its worktree stays as its commits have it.
    pub fn report_file(&self, branch: &str) -> PathBuf {
        self.dir.join(REPORTS).join(format!("{branch}.json"))
    }

    /// Takes the land lock for `holder` (who lands what), or `Ok(None)`
    /// while another lander holds it. The system lets go of it when its
    /// process ends, a crash too.
    ///
    /// Tried a few times in a moment: a look at the lock
    /// ([`Self::land_held`]) has it for an instant, and must not make a
    /// landing queue (ticket 0195).
    pub fn try_land(&self, holder: &LandHolder) -> Result<Option<LandLock>, String> {
        for _ in 0..LOOKED_AT {
            let taken = try_file_lock(
                &self.dir.join(LAND_LOCK),
                &self.dir.join(LAND_HOLDER),
                holder,
            )?;
            if taken.is_some() {
                return Ok(taken);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(None)
    }

    /// Whether a lander holds the land lock now, and who. The lock itself
    /// says it, tried and let go of at once, never its record: a lander
    /// that just took it has written none yet, and one that crashed left
    /// its own. Nothing is written.
    pub fn land_held(&self) -> Result<LandHeld, String> {
        let path = self.dir.join(LAND_LOCK);
        let file = match OpenOptions::new().write(true).open(&path) {
            Ok(file) => file,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(LandHeld::Free),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        match file.try_lock() {
            Ok(()) => Ok(LandHeld::Free),
            Err(std::fs::TryLockError::WouldBlock) => {
                let record = fs::read_to_string(self.dir.join(LAND_HOLDER)).unwrap_or_default();
                Ok(LandHeld::By(LandHolder::read(&record)))
            }
            Err(std::fs::TryLockError::Error(e)) => {
                Err(format!("{}: can't be looked at: {e}", path.display()))
            }
        }
    }

    /// Takes the lock of `holder.item`'s lander in this clone (ticket
    /// 0031), or `Ok(None)` while another lander of the item runs here:
    /// held for the lander's whole life, so a second `land` of the item
    /// never touches the worktree the first one works in. The system lets
    /// go of it when its process ends, a crash too.
    pub fn try_lander(&self, holder: &LandHolder) -> Result<Option<LandLock>, String> {
        let dir = self.dir.join("land").join(&holder.item);
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        try_file_lock(&dir.join(LANDER_LOCK), &dir.join(LANDER_HOLDER), holder)
    }

    /// Takes the preview (ticket 0166) for this process: one at a time
    /// loads, or takes down, what the user looks at. `None` while another
    /// process does. The system lets go of it when its process ends.
    pub fn try_preview(&self, holder: &LandHolder) -> Result<Option<LandLock>, String> {
        let dir = self.dir.join("preview");
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        try_file_lock(&dir.join("lock"), &dir.join("lock.holder"), holder)
    }

    /// Takes one of this clone's `slots` for a landing's local work (ticket
    /// 0212), `Err` naming who has them. The system lets go of it when its
    /// process ends, a crash too.
    pub fn try_slot(
        &self,
        slots: u32,
        holder: &LandHolder,
    ) -> Result<Result<LandLock, Vec<LandHolder>>, String> {
        let mut holders = Vec::new();
        for n in 1..=slots {
            let record = self.dir.join(format!("land-slot-{n}.holder"));
            let lock = self.dir.join(format!("land-slot-{n}.lock"));
            if let Some(slot) = try_file_lock(&lock, &record, holder)? {
                return Ok(Ok(slot));
            }
            holders.extend(LandHolder::read(
                &fs::read_to_string(record).unwrap_or_default(),
            ));
        }
        Ok(Err(holders))
    }

    /// Who runs a lander of `item` in this clone, as it wrote it; `None`
    /// when none does, or its record is empty.
    pub fn lander_holder(&self, item: &str) -> Option<LandHolder> {
        let path = self.dir.join("land").join(item).join(LANDER_HOLDER);
        LandHolder::read(&fs::read_to_string(path).unwrap_or_default())
    }

    /// This clone's id, `<git common dir>/shuyi-crew/clone-id`: written once,
    /// at its first use, as the `git hash-object` of the host's name, this
    /// folder's absolute path and the clock in nanoseconds (ticket 0031).
    /// Two clones, on one machine or two, never share one.
    pub fn clone_id(&self) -> Result<String, String> {
        let path = self.dir.join(CLONE_ID);
        let read = || {
            fs::read_to_string(&path)
                .ok()
                .map(|t| t.trim().to_owned())
                .filter(|t| !t.is_empty())
        };
        if let Some(id) = read() {
            return Ok(id);
        }
        let dir = fs::canonicalize(&self.dir).unwrap_or_else(|_| self.dir.clone());
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let seed = format!(
            "{}\n{}\n{nanos}\n",
            sysinfo::System::host_name().unwrap_or_default(),
            dir.display()
        );
        let id = hash_object(&self.dir, &seed)?;
        // Written whole beside it, then linked into place, which fails when
        // another writer got there first: its id is the clone's then.
        let new = self
            .dir
            .join(format!("{CLONE_ID}.{}.new", std::process::id()));
        fs::write(&new, format!("{id}\n")).map_err(|e| format!("{}: {e}", new.display()))?;
        let linked = fs::hard_link(&new, &path);
        let _ = fs::remove_file(&new);
        match linked {
            Ok(()) => Ok(id),
            Err(e) if e.kind() == ErrorKind::AlreadyExists => {
                read().ok_or_else(|| format!("{}: written by another, but empty", path.display()))
            }
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// Keeps `bytes` in `out/<sha256>`, written once: its store ref.
    pub fn put(&self, bytes: &[u8]) -> Result<String, String> {
        use sha2::{Digest as _, Sha256};
        let hash = Sha256::digest(bytes);
        let name = crate::charter::digest_hex(&hash);
        let dir = self.dir.join("out");
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join(&name);
        if !path.exists() {
            let new = dir.join(format!("{name}.new"));
            fs::write(&new, bytes).map_err(|e| format!("{}: {e}", new.display()))?;
            fs::rename(&new, &path).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(format!("out/{name}"))
    }

    /// Records that a watcher's pass ended at `at` (seconds since the
    /// epoch), in `watch.pass`: `status` shows its age, so a watcher that
    /// died is seen (ticket 0017).
    pub fn passed(&self, at: u64) -> Result<(), String> {
        let path = self.dir.join(WATCH_PASS);
        let new = self.dir.join(format!("{WATCH_PASS}.new"));
        fs::write(&new, format!("{at}\n")).map_err(|e| format!("{}: {e}", new.display()))?;
        fs::rename(&new, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// What the last watcher's pass read of commits (`watch::kept`, ticket
    /// 0264), if one kept any.
    pub fn merges(&self) -> Option<String> {
        fs::read_to_string(self.dir.join(MERGES)).ok()
    }

    /// Keeps `text` for the next pass, in place of the last one's. Two
    /// watchers may write at once, so each writes a file of its own first.
    pub fn keep_merges(&self, text: &str) -> Result<(), String> {
        let path = self.dir.join(MERGES);
        let new = self
            .dir
            .join(format!("{MERGES}.{}.new", std::process::id()));
        let kept = fs::write(&new, text).and_then(|()| fs::rename(&new, &path));
        kept.map_err(|e| {
            let _ = fs::remove_file(&new);
            format!("{}: {e}", path.display())
        })
    }

    /// Records the conductor's last handled event, `E<n>` (ticket 3732):
    /// the `--after` it gave `watch --until-event`. The stop hook takes
    /// the events after it as not yet handled.
    pub fn handled(&self, n: u64) -> Result<(), String> {
        self.write_small(HANDLED, &format!("{n}\n"))
    }

    /// The conductor's last handled event's number, `None` when it never
    /// said one here.
    pub fn last_handled(&self) -> Option<u64> {
        fs::read_to_string(self.dir.join(HANDLED))
            .ok()?
            .trim()
            .parse()
            .ok()
    }

    /// Makes this process the clone's one watcher, waiting for the one before
    /// it to see that and end. `None` when a later one took this one's turn
    /// meanwhile.
    pub fn watcher(&self) -> Result<Option<WatcherLock>, String> {
        let path = self.dir.join(WATCHER_LOCK);
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        let pid = std::process::id();
        let me = format!("{pid} {}\n", process::started(pid).unwrap_or(0));
        let next = self.dir.join(WATCHER_NEXT);
        let end = std::time::Instant::now() + TAKE_OVER;
        let mut asked = false;
        loop {
            let mine = !asked || fs::read_to_string(&next).is_ok_and(|now| now == me);
            match file.try_lock() {
                Ok(()) => {
                    if asked && mine {
                        let _ = fs::remove_file(&next);
                    }
                    return Ok(Some(WatcherLock {
                        _lock: file,
                        store: self.clone(),
                    }));
                }
                Err(std::fs::TryLockError::WouldBlock) => {}
                Err(std::fs::TryLockError::Error(e)) => {
                    return Err(format!("{}: can't lock: {e}", path.display()));
                }
            }
            if !mine {
                return Ok(None);
            }
            if !asked {
                self.write_small(WATCHER_NEXT, &me)?;
                asked = true;
            }
            if std::time::Instant::now() >= end {
                let _ = fs::remove_file(&next);
                let old = self.watcher_record().map_or(0, |r| r.process);
                return Err(format!(
                    "the watcher before this one (process {old}) didn't end within {} s: end \
                     that process, then start this one again",
                    TAKE_OVER.as_secs()
                ));
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
    }

    /// Whether a watcher holds its lock now. The look shares the lock, so it
    /// is never taken for a watcher by another look.
    pub fn watcher_runs(&self) -> bool {
        File::open(self.dir.join(WATCHER_LOCK)).is_ok_and(|file| {
            matches!(
                file.try_lock_shared(),
                Err(std::fs::TryLockError::WouldBlock)
            )
        })
    }

    /// Whether another watcher waits to take this one's place.
    pub fn watcher_is_replaced(&self) -> bool {
        let path = self.dir.join(WATCHER_NEXT);
        let Ok(text) = fs::read_to_string(&path) else {
            return false;
        };
        let mut words = text.split_whitespace().map(str::parse::<u64>);
        let (Some(Ok(pid)), Some(Ok(at))) = (words.next(), words.next()) else {
            return false;
        };
        let waits = u32::try_from(pid).is_ok_and(|pid| process::alive(pid, at));
        if !waits {
            // It ended while it waited: nobody takes over.
            let _ = fs::remove_file(&path);
        }
        waits
    }

    /// What the last watcher said of itself.
    pub fn watcher_record(&self) -> Option<WatcherRecord> {
        let text = fs::read_to_string(self.dir.join(WATCHER)).ok()?;
        serde_json::from_str(&text).ok()
    }

    /// Writes what this watcher says of itself.
    pub fn set_watcher_record(&self, record: &WatcherRecord) -> Result<(), String> {
        let text = serde_json::to_string(record).map_err(|e| e.to_string())?;
        self.write_small(WATCHER, &(text + "\n"))
    }

    /// Notes that the conductor of a course of chats called at `at`.
    pub fn conductor_called(&self, at: u64) -> Result<(), String> {
        // Two calls at once would write one file beside it.
        let _one = self.lock()?;
        self.write_small(CALLED, &format!("{at}\n"))
    }

    /// When it last did.
    pub fn last_called(&self) -> Option<u64> {
        let text = fs::read_to_string(self.dir.join(CALLED)).ok()?;
        text.trim().parse().ok()
    }

    /// Notes that this watcher is about to end: its record is that of one
    /// that no longer looks.
    pub fn watcher_stops(&self) -> Result<(), String> {
        let record = self.watcher_record().unwrap_or_default().ended(now());
        self.set_watcher_record(&WatcherRecord {
            looked: 0,
            at: None,
            ..record
        })
    }

    /// Notes why the watcher beside a course of chats ended.
    pub fn watcher_ended(&self, why: &str) -> Result<(), String> {
        self.write_small(ENDED, &format!("{why}\n"))
    }

    /// The journal's length in bytes: it grows with each event.
    pub fn journal_len(&self) -> u64 {
        fs::metadata(self.dir.join(JOURNAL)).map_or(0, |m| m.len())
    }

    /// The stop hook's record (ticket 3732): the reasons it continued the
    /// conductor's turn for since it last ran without `stop_hook_active`.
    pub fn stop_hook_record(&self) -> String {
        fs::read_to_string(self.dir.join(STOP_HOOK)).unwrap_or_default()
    }

    /// Writes the stop hook's record.
    pub fn set_stop_hook_record(&self, text: &str) -> Result<(), String> {
        self.write_small(STOP_HOOK, text)
    }

    /// Writes the small file `name` whole: a reader sees the old or the
    /// new, never half.
    fn write_small(&self, name: &str, text: &str) -> Result<(), String> {
        let path = self.dir.join(name);
        let new = self.dir.join(format!("{name}.new"));
        fs::write(&new, text).map_err(|e| format!("{}: {e}", new.display()))?;
        fs::rename(&new, &path).map_err(|e| format!("{}: {e}", path.display()))
    }

    /// The last plan `plan` or `status` wrote (ticket 0045), as written;
    /// `None` when none was, or it can't be read.
    pub fn pane_plan(&self) -> Option<String> {
        fs::read_to_string(self.dir.join(PANE_PLAN)).ok()
    }

    /// Writes the last plan, whole: written beside, then renamed over, so
    /// the pane reads the old or the new, never half.
    pub fn set_pane_plan(&self, text: &str) -> Result<(), String> {
        let dir = self.dir.join("pane");
        fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        self.write_small(PANE_PLAN, text)
    }

    /// When a watcher's pass last ended, `None` when none has here, or
    /// when what `watch.pass` holds can't be read as a time.
    pub fn last_pass(&self) -> Option<u64> {
        fs::read_to_string(self.dir.join(WATCH_PASS))
            .ok()?
            .trim()
            .parse()
            .ok()
    }

    /// Who holds the land lock, as its holder wrote it; `None` when none
    /// does, or its record is empty.
    pub fn land_holder(&self) -> Option<LandHolder> {
        LandHolder::read(&fs::read_to_string(self.dir.join(LAND_HOLDER)).unwrap_or_default())
    }

    /// Every whole event in the journal, in order; a last line without its
    /// newline is a write in progress or a crash's, and isn't read.
    pub fn events(&self) -> Result<Vec<Event>, String> {
        let path = self.dir.join(JOURNAL);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        let mut events = whole_lines(&bytes)
            .enumerate()
            .map(|(i, line)| {
                let event: Event = serde_json::from_slice(line)
                    .map_err(|e| format!("{JOURNAL}: line {}: {e}", i + 1))?;
                // A new kind keeps v1 and is passed over; a change to a
                // kind's fields raises `v`, which this build refuses.
                if event.v != VERSION {
                    return Err(format!(
                        "{JOURNAL}: line {} is version {}, which this program doesn't read \
                         (only {VERSION}): a newer shuyi-crew wrote it",
                        i + 1,
                        event.v
                    ));
                }
                Ok(event)
            })
            .collect::<Result<Vec<Event>, String>>()?;
        crate::adopt::settle(&mut events);
        Ok(events)
    }

    /// Where the journal's last whole line ends, in bytes: a line cut short
    /// after it is taken away by the next write, which may be shorter.
    pub fn journal_end(&self) -> u64 {
        let bytes = fs::read(self.dir.join(JOURNAL)).unwrap_or_default();
        let end = bytes.iter().rposition(|&b| b == b'\n');
        end.map_or(0, |end| end as u64 + 1)
    }

    /// Whether what was written to the journal past `from` may add a pull
    /// request to the course or drop one (ticket 0256); `from` is moved on.
    /// It reads that part alone, and nothing where there is none, as a
    /// watcher asks every other second.
    pub fn pull_requests_since(&self, from: &mut u64) -> bool {
        use std::io::{Read as _, Seek as _, SeekFrom};
        let path = self.dir.join(JOURNAL);
        if self.journal_len() <= *from {
            return false;
        }
        let mut new = Vec::new();
        let read = File::open(&path).and_then(|mut file| {
            file.seek(SeekFrom::Start(*from))?;
            file.read_to_end(&mut new)
        });
        // A line half written is read whole the next time.
        let Some(end) = new.iter().rposition(|&b| b == b'\n') else {
            return false;
        };
        if read.is_err() {
            return false;
        }
        *from += end as u64 + 1;
        String::from_utf8_lossy(&new[..end])
            .lines()
            .any(|l| l.contains("\"pull-request-added\"") || l.contains("\"pull-request-dropped\""))
    }

    /// Every whole line of the journal as it was written, for `journal`:
    /// one of a kind this build doesn't know is printed unchanged.
    pub fn lines(&self) -> Result<Vec<String>, String> {
        let path = self.dir.join(JOURNAL);
        let bytes = match fs::read(&path) {
            Ok(bytes) => bytes,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        whole_lines(&bytes)
            .map(|line| String::from_utf8(line.to_vec()).map_err(|e| format!("{JOURNAL}: {e}")))
            .collect()
    }
}

/// Now, in seconds since the Unix epoch.
fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The lines of `bytes` that end in a newline, without it.
fn whole_lines(bytes: &[u8]) -> impl Iterator<Item = &[u8]> {
    let whole = bytes.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
    bytes[..whole]
        .split(|&b| b == b'\n')
        .filter(|l| !l.is_empty())
}

impl Locked<'_> {
    /// [`Store::events`], under the lock: no event is added meanwhile.
    pub fn events(&self) -> Result<Vec<Event>, String> {
        self.store.events()
    }

    /// Appends an event of `kind` by `writer`, synced to disk, and returns
    /// it. A `start` or a `finish` is refused: they go through
    /// [`Locked::start`] and [`Locked::finish`], which check the open
    /// starts first (ticket 0014).
    pub fn append(&self, kind: Kind, writer: &Writer) -> Result<Event, String> {
        if matches!(kind, Kind::Unknown) {
            return Err("an event of a kind this build doesn't know is never written".to_owned());
        }
        if matches!(kind, Kind::Start { .. } | Kind::Finish { .. }) {
            return Err(
                "a `start` or `finish` is journaled through Locked::start or Locked::finish"
                    .to_owned(),
            );
        }
        self.append_any(kind, writer)
    }

    /// Journals that `writer`'s branch starts `item` in `worktree`, unless
    /// it has an open start already: of `item` in `worktree`, that start is
    /// returned, `false` (nothing is appended, so a resumed worker takes no
    /// second slot); of `item` in another worktree, or of another item, it
    /// is refused (one run: one item, one branch, one worktree). A new
    /// start is returned with `true`.
    #[cfg(test)]
    pub fn start(
        &self,
        item: &str,
        worktree: String,
        writer: &Writer,
    ) -> Result<(Event, bool), String> {
        self.start_with(item, worktree, &StartWith::default(), writer)
    }

    /// [`Locked::start`], with the worker's session handle and, for a
    /// sub-agent's branch, its parent's branch: refused unless the parent
    /// has an open start of `item`, and the child's own start of it is
    /// the child's. A start again with a session handle new to the open
    /// start journals a `session` event: a successor took the run over;
    /// so does the handle the run has, while it is idle ([`takes`]).
    /// A session's own handle (`with.own`, ticket 0087) is journaled as an
    /// `own-session` event on a start it makes, and on an open start only
    /// when [`owns_its_handle`]; otherwise nothing.
    pub fn start_with(
        &self,
        item: &str,
        worktree: String,
        with: &StartWith,
        writer: &Writer,
    ) -> Result<(Event, bool), String> {
        let branch = writer.on_branch()?;
        let events = self.events()?;
        if let Some(parent) = &with.parent {
            if parent == branch {
                return Err(refused(&format!(
                    "`--parent {parent}` names this branch: a sub-agent's branch is its own.\n\
                     Start it from the sub-agent's own branch, or without `--parent`."
                )));
            }
            let has = open_starts(&events).into_iter().any(|s| {
                s.branch.as_deref() == Some(parent.as_str())
                    && start_item(s).map(String::as_str) == Some(item)
            });
            if !has {
                return Err(refused(&format!(
                    "branch `{parent}` has no open start of `{item}`: a sub-agent's branch \
                     starts under its parent's run.\nRun `shuyi-crew journal start {item}` \
                     on `{parent}` first, then start here again."
                )));
            }
        }
        if let Some(open) = open_starts(&events)
            .into_iter()
            .find(|s| s.branch.as_deref() == Some(branch))
        {
            let other = start_item(open).map_or("", String::as_str);
            let at = match &open.kind {
                Kind::Start { worktree, .. } => worktree.as_str(),
                _ => "",
            };
            if other == item && at == worktree {
                // A session's own handle, new to the run, is journaled only
                // on a run its own session started and no conductor's handle
                // is on (ticket 0087): a helper's, on its conductor's run,
                // journals nothing, whichever of the two comes first.
                if let Some(handle) = &with.own
                    && takes(&events, open, handle)
                    && owns_its_handle(&events, open)
                {
                    self.append_any(
                        Kind::OwnSession {
                            start: open.id.clone(),
                            session: handle.clone(),
                        },
                        writer,
                    )?;
                    return Ok((open.clone(), false));
                }
                // A successor's session handle, new to the run, is
                // journaled: the run is live again (ticket 3708), as it is
                // when a message resumed the same session (0186). The same
                // handle again on a run that isn't idle journals nothing.
                if let Some(handle) = &with.session
                    && takes(&events, open, handle)
                {
                    let id = open.id.clone();
                    self.append_any(
                        Kind::Session {
                            start: id,
                            session: handle.clone(),
                        },
                        writer,
                    )?;
                    return Ok((open.clone(), false));
                }
                // A start whose append failed after its line was written
                // (its sync) is acknowledged only once it is on disk.
                self.sync()?;
                return Ok((open.clone(), false));
            }
            if other == item {
                return Err(refused(&format!(
                    "branch `{branch}`'s open start of `{item}` ({}) is in worktree {at}, \
                     not this one: a run is one branch in one worktree.\nIf that run is \
                     over, finish it (`shuyi-crew journal finish {item} <outcome>`), then \
                     start here again.",
                    open.id
                )));
            }
            return Err(refused(&format!(
                "branch `{branch}` has an open start of `{other}` ({}): a branch works one \
                 item at a time.\nFinish it first (`shuyi-crew journal finish {other} \
                 <outcome>`), or start `{item}` on a branch of its own.",
                open.id
            )));
        }
        let event = self.append_any(
            Kind::Start {
                item: item.to_owned(),
                worktree,
                session: with.session.clone(),
                parent: with.parent.clone(),
                harness: with.launch.as_ref().map(|(h, _)| h.clone()),
                effort: with.launch.as_ref().map(|(_, e)| e.clone()),
                model: with.model.clone(),
                agents: with.agents,
                scored_against: with.scored_against.clone(),
            },
            writer,
        )?;
        // A session the user started records its own handle on the start
        // it makes, which marks the run as its own (ticket 0087).
        if let Some(handle) = &with.own {
            self.append_any(
                Kind::OwnSession {
                    start: event.id.clone(),
                    session: handle.clone(),
                },
                writer,
            )?;
        }
        Ok((event, true))
    }

    /// Journals that the worker of `item`'s open start on the writer's
    /// branch asks the user (`answered` false) or has the answer (true)
    /// (ticket 0089). Refused with no open start of `item` there: only a
    /// run's own worker asks in its session.
    pub fn ask(&self, item: &str, answered: bool, writer: &Writer) -> Result<Event, String> {
        let events = self.events()?;
        let branch = writer.read_branch()?;
        let start = Replay::of(&events)
            .open
            .into_iter()
            .find(|s| {
                start_item(s).map(String::as_str) == Some(item) && s.branch.as_deref() == branch
            })
            .ok_or_else(|| {
                let on = branch.map_or_else(
                    || "here: HEAD is detached".to_owned(),
                    |b| format!("on this branch, `{b}`"),
                );
                refused(&format!(
                    "`{item}` has no open start {on}: a question is journaled by the worker \
                     of the run, in its own worktree"
                ))
            })?;
        let (item, start) = (item.to_owned(), start.id.clone());
        let kind = if answered {
            Kind::Answered { item, start }
        } else {
            Kind::Ask { item, start }
        };
        self.append(kind, writer)
    }

    /// Journals that `item`'s open run is paused (ticket 0130): its start
    /// stays open. The conductor calls it from its own worktree, so the
    /// item names the run; of two runs of it, the one on the writer's
    /// branch. A run paused already, for the same `why` or with none
    /// given, journals nothing: its `paused` event is returned.
    pub fn pause(&self, item: &str, why: Option<&str>, writer: &Writer) -> Result<Event, String> {
        within_why(why)?;
        let events = self.events()?;
        let start = run_to_pause(&events, item, writer)?;
        if let Some(event) = paused(&events, start)
            && (why.is_none() || paused_why(event) == why)
        {
            self.sync()?;
            return Ok(event.clone());
        }
        let kind = Kind::Paused {
            item: item.to_owned(),
            start: start.id.clone(),
            why: why.map(str::to_owned),
        };
        self.append(kind, writer)
    }

    /// Journals that `item`'s paused run is resumed (ticket 0130), found as
    /// [`Self::pause`] finds it. `None`, nothing journaled, for a run that
    /// isn't paused.
    pub fn resume(&self, item: &str, writer: &Writer) -> Result<Option<Event>, String> {
        let events = self.events()?;
        let start = run_to_pause(&events, item, writer)?;
        if paused(&events, start).is_none() {
            self.sync()?;
            return Ok(None);
        }
        let kind = Kind::Resumed {
            item: item.to_owned(),
            start: start.id.clone(),
        };
        self.append(kind, writer).map(Some)
    }

    /// Journals that `item` ended with `outcome`, closing the open start
    /// `by` names: `writer`'s branch's by default. `FinishBy::Start` may
    /// also name a start the sweep closed as `outcome-unknown`, to record
    /// how it really ended (a landing the journal missed). Refused when
    /// there is no such start, naming `item`'s open starts and the flag
    /// that closes each, so a finish that would close nothing never looks
    /// like one that did.
    ///
    /// An outcome that doesn't close ([`Outcome::closes`]) ends a session
    /// of an open run, so it names an open start; the start stays open.
    pub fn finish(
        &self,
        item: &str,
        outcome: &Outcome,
        why: Option<&str>,
        by: &FinishBy,
        writer: &Writer,
    ) -> Result<Event, String> {
        self.finish_waiting(item, outcome, (why, None), by, writer)
    }

    /// [`Self::finish`], its why beside what the run only waits for now,
    /// if it does (ticket 0195): refused with an outcome other than
    /// `ended-unfinished`.
    pub fn finish_waiting(
        &self,
        item: &str,
        outcome: &Outcome,
        (why, waits): (Option<&str>, Option<Waits>),
        by: &FinishBy,
        writer: &Writer,
    ) -> Result<Event, String> {
        within_why(why)?;
        let events = self.events()?;
        let by = &by.agreed(&events, item)?;
        let replay = Replay::of(&events);
        let of_item: Vec<&&Event> = replay
            .open
            .iter()
            .filter(|s| start_item(s).map(String::as_str) == Some(item))
            .collect();
        // `item`'s starts the sweep closed as `outcome-unknown` whose run no
        // finish has given an outcome: `--start` records it late. Read only
        // when no open start is the one meant.
        let unknown = || -> Vec<&Event> {
            events
                .iter()
                .filter(|s| start_item(s).map(String::as_str) == Some(item))
                .filter(|s| replay.awaits_outcome(s))
                .collect()
        };
        let open_on = |b: &str| -> Option<&Event> {
            of_item
                .iter()
                .find(|s| s.branch.as_deref() == Some(b))
                .map(|s| **s)
        };
        let found: Option<&Event> = match by {
            FinishBy::Here => writer.read_branch()?.and_then(open_on),
            FinishBy::Branch(b) => open_on(b),
            FinishBy::Start(id) => of_item
                .iter()
                .find(|s| &s.id == id)
                .map(|s| **s)
                .or_else(|| unknown().into_iter().find(|s| &s.id == id)),
            FinishBy::StartOn(..) => None,
        };
        let Some(start) = found else {
            // The run it means has its outcome already (a retry of a finish
            // whose sync failed, say): say so, and make sure it is on disk.
            let meant = match by {
                FinishBy::Here => writer
                    .branch
                    .as_deref()
                    .and_then(|b| replay.last_run(b, item)),
                FinishBy::Branch(b) => replay.last_run(b, item),
                FinishBy::Start(id) | FinishBy::StartOn(id, _) => events
                    .iter()
                    .find(|e| &e.id == id && start_item(e).map(String::as_str) == Some(item))
                    .map(|e| e.id.as_str()),
            };
            let open_list = open_list(item, &of_item);
            if let Some((first, by_finish)) = meant.and_then(|id| replay.outcome_of(id)) {
                self.sync()?;
                let next = open_list.unwrap_or_else(|| "`shuyi-crew journal` shows it.".to_owned());
                return Err(refused(&format!(
                    "`{item}`'s run of {first} has its outcome already, journaled by \
                     {by_finish}: nothing more to finish.\n{next}"
                )));
            }
            let which = match by {
                FinishBy::Here => match writer.branch.as_deref() {
                    Some(b) => format!("on this branch, `{b}`"),
                    None => "here: HEAD is detached".to_owned(),
                },
                FinishBy::Branch(b) => format!("on `{b}`"),
                FinishBy::Start(id) | FinishBy::StartOn(id, _) => format!("with the id {id}"),
            };
            let unknown = unknown();
            let recovery = match (open_list, unknown.last()) {
                (Some(list), _) => list,
                (None, Some(late)) => format!(
                    "`{item}` has no open start; {} was closed as outcome-unknown: record \
                     how it ended with `--start {}`.",
                    late.id, late.id
                ),
                (None, None) => format!(
                    "`{item}` has no open start: there is nothing to finish \
                     (`shuyi-crew journal` lists the starts)."
                ),
            };
            return Err(refused(&format!(
                "no open start of `{item}` {which}: nothing to finish.\n{recovery}"
            )));
        };
        ends_an_open_session(outcome, start, of_item.iter().any(|s| s.id == start.id))?;
        // A detached call's return is never a call cut off at its time
        // limit (ticket 0142): its outcome is its own `detached-finish`.
        never_capped_while_detached(&events, item, outcome)?;
        self.append_any(
            Kind::Finish {
                item: item.to_owned(),
                outcome: outcome.word(),
                start: Some(start.id.clone()),
                why: why.map(str::to_owned),
                waits: waits_word(outcome, waits)?,
            },
            writer,
        )
    }

    /// The `finish landed` that ended the run a `finish <item> landed` by
    /// `by` means, when one has and no start of it is open since: another
    /// would say nothing new (ticket 0134).
    pub fn landed_before(
        &self,
        item: &str,
        by: &FinishBy,
        writer: &Writer,
    ) -> Result<Option<String>, String> {
        let events = self.events()?;
        let replay = Replay::of(&events);
        let run = match by.agreed(&events, item)? {
            FinishBy::Here => writer
                .branch
                .as_deref()
                .and_then(|b| replay.last_run(b, item)),
            FinishBy::Branch(b) => replay.last_run(&b, item),
            FinishBy::Start(id) | FinishBy::StartOn(id, _) => events
                .iter()
                .find(|e| e.id == id && start_item(e).map(String::as_str) == Some(item))
                .map(|e| e.id.as_str()),
        };
        // An old journal's finish may have given a run its outcome with a
        // start of it still open, which this one is to close.
        let is_open = |id: &str| {
            let of = replay.run_of.get(id);
            replay
                .open
                .iter()
                .any(|s| replay.run_of.get(s.id.as_str()) == of)
        };
        Ok(run
            .filter(|id| !is_open(id))
            .and_then(|id| replay.outcome_of(id))
            .and_then(|(_, by)| events.iter().find(|e| e.id == by))
            .filter(|e| is_landing(e))
            .map(|e| e.id.clone()))
    }

    /// Journals that the run of `start`, closed before with another outcome,
    /// landed after all (ticket 0134): its pull request merged. `None` when
    /// a `finish landed` ended it already.
    pub fn landed_late(
        &self,
        item: &str,
        start: &str,
        why: &str,
        writer: &Writer,
    ) -> Result<Option<Event>, String> {
        within_why(Some(why))?;
        let by = FinishBy::Start(start.to_owned());
        if self.landed_before(item, &by, writer)?.is_some() {
            return Ok(None);
        }
        self.append_any(
            Kind::Finish {
                item: item.to_owned(),
                outcome: Outcome::Landed.word(),
                start: Some(start.to_owned()),
                why: Some(why.to_owned()),
                waits: None,
            },
            writer,
        )
        .map(Some)
    }

    /// Syncs the journal to disk, if it exists.
    fn sync(&self) -> Result<(), String> {
        let path = self.store.dir.join(JOURNAL);
        match OpenOptions::new().write(true).open(&path) {
            Ok(file) => file.sync_data(),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e),
        }
        .map_err(|e| format!("{}: {e}", path.display()))
    }

    /// [`Locked::append`] of any kind, unchecked.
    fn append_any(&self, kind: Kind, writer: &Writer) -> Result<Event, String> {
        let path = self.store.dir.join(JOURNAL);
        let err = |e: std::io::Error| format!("{}: {e}", path.display());
        let mut file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(&path)
            .map_err(err)?;
        let mut bytes = Vec::new();
        file.read_to_end(&mut bytes).map_err(err)?;
        let whole = bytes.iter().rposition(|&b| b == b'\n').map_or(0, |i| i + 1);
        if whole < bytes.len() {
            // A crash's half line: never acknowledged, so cut off.
            file.set_len(whole as u64).map_err(err)?;
        }
        let last = whole_lines(&bytes).last().map(last_id).transpose()?;
        let event = Event {
            v: VERSION,
            id: format!("E{}", last.unwrap_or(0) + 1),
            at: now(),
            branch: writer.branch.clone(),
            head: writer.head.clone(),
            kind,
        };
        let mut line = serde_json::to_vec(&event).map_err(|e| e.to_string())?;
        line.push(b'\n');
        file.seek(SeekFrom::Start(whole as u64)).map_err(err)?;
        file.write_all(&line).map_err(err)?;
        file.sync_data().map_err(err)?;
        Ok(event)
    }

    /// The claims, none when the file is missing.
    pub fn claims(&self) -> Result<Claims, String> {
        let path = self.store.dir.join(CLAIMS);
        let text = match fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Claims::default()),
            Err(e) => return Err(format!("{}: {e}", path.display())),
        };
        read_claims(&text)
    }

    /// Replaces the claims: written beside, synced, then renamed over, so
    /// a crash leaves the old file or the new one, never half of one.
    pub fn write_claims(&self, claims: &Claims) -> Result<(), String> {
        let path = self.store.dir.join(CLAIMS);
        let new = self.store.dir.join(format!("{CLAIMS}.new"));
        let err = |e: std::io::Error| format!("{}: {e}", path.display());
        let text = claims_text(claims)?;
        let mut file = File::create(&new).map_err(err)?;
        file.write_all(text.as_bytes()).map_err(err)?;
        file.write_all(b"\n").map_err(err)?;
        file.sync_data().map_err(err)?;
        drop(file);
        fs::rename(&new, &path).map_err(err)
    }
}

/// The claims `text` holds, of a version this build reads.
fn read_claims(text: &str) -> Result<Claims, String> {
    let claims: Claims = ron::from_str(text).map_err(|e| format!("{CLAIMS}: {e}"))?;
    if !(CLAIMS_OLDEST..=CLAIMS_VERSION).contains(&claims.version) {
        return Err(format!(
            "{CLAIMS}: version {} is not one this program reads ({CLAIMS_OLDEST} to \
             {CLAIMS_VERSION}): a newer shuyi-crew wrote it",
            claims.version
        ));
    }
    Ok(claims)
}

/// `claims`' text, its version the oldest that holds it: 1 while no claim
/// is pending, so an older build in another worktree reads it.
fn claims_text(claims: &Claims) -> Result<String, String> {
    let version = if claims.claims.iter().any(|c| c.pending.is_some()) {
        CLAIMS_VERSION
    } else {
        CLAIMS_OLDEST
    };
    let claims = Claims {
        version,
        claims: claims.claims.clone(),
    };
    ron::ser::to_string_pretty(&claims, ron::ser::PrettyConfig::default())
        .map_err(|e| e.to_string())
}

/// A finish's `why`, if any, within [`WHY_BYTES`]: never cut.
pub fn within_why(why: Option<&str>) -> Result<(), String> {
    match why {
        Some(why) if why.len() > WHY_BYTES => Err(format!(
            "a why is at most {WHY_BYTES} bytes; this one is {}: say it shorter, \
             nothing is cut",
            why.len()
        )),
        _ => Ok(()),
    }
}

/// A detached call's return is never a call cut off at its time limit
/// (ticket 0142): while `item` has a detached step with no finish, a
/// `capped:time` of its run is refused, and its outcome is the step's
/// own `detached-finish`.
fn never_capped_while_detached(
    events: &[Event],
    item: &str,
    outcome: &Outcome,
) -> Result<(), String> {
    if *outcome != Outcome::Capped(Cap::Time) {
        return Ok(());
    }
    match crate::detach::open(events)
        .into_iter()
        .find(|s| s.item == item)
    {
        None => Ok(()),
        Some(step) => Err(refused(&format!(
            "`{item}` has a detached `{}` open ({}): its return is never `capped:time`, and \
             its outcome is its own `detached-finish`.\n\
             Read it with `shuyi-crew land --detached {item}`.",
            step.call, step.start
        ))),
    }
}

/// An outcome that doesn't close ends a session of an open run: refused
/// when `start` isn't `open`.
fn ends_an_open_session(outcome: &Outcome, start: &Event, open: bool) -> Result<(), String> {
    if outcome.closes() || open {
        return Ok(());
    }
    Err(refused(&format!(
        "`{}` ends a session of an open run, and {} isn't open.\nRecord how its run ended \
         with a closing outcome: `shuyi-crew journal finish <item> landed` or `abandoned`, \
         with `--start {}`.",
        outcome.word(),
        start.id,
        start.id
    )))
}

/// The number of a whole line's id, `E<n>`.
fn last_id(line: &[u8]) -> Result<u64, String> {
    #[derive(Deserialize)]
    struct Id {
        id: String,
    }
    serde_json::from_slice::<Id>(line)
        .ok()
        .and_then(|e| e.id.strip_prefix('E')?.parse().ok())
        .ok_or_else(|| format!("{JOURNAL}: its last line has no id `E<n>`"))
}

/// What a start carries beside its item and worktree (ticket 3708).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct StartWith {
    /// The worker's session handle, as its conductor records it.
    pub session: Option<String>,
    /// The session's own handle, as a session the user started records it
    /// (ticket 0087): never with `session` or `parent`.
    pub own: Option<String>,
    /// A sub-agent branch's parent branch.
    pub parent: Option<String>,
    /// The harness and the effort `step` launches its worker in and at
    /// (ticket 0102).
    pub launch: Option<(String, String)>,
    /// The harness's model argument it is launched with (ticket 0238).
    pub model: Option<String>,
    /// The slots the item reserves, as `step` launches it (ticket 0042).
    pub agents: Option<u32>,
    /// What a speculative item was scored against (ticket 0125).
    pub scored_against: Vec<ScoredAgainst>,
}

/// Which open start a `finish` closes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FinishBy {
    /// The writer's branch's start of the item.
    Here,
    /// That branch's start of the item: a conductor finishing a worker's
    /// run from its own worktree.
    Branch(String),
    /// The start with this id.
    Start(String),
    /// The start with this id, on this branch: refused when it isn't.
    StartOn(String, String),
}

impl FinishBy {
    /// This, with a start given beside its branch read as the start alone
    /// once the two agree; refused, naming the mismatch, when they don't.
    fn agreed(&self, events: &[Event], item: &str) -> Result<Self, String> {
        let Self::StartOn(id, branch) = self else {
            return Ok(self.clone());
        };
        let start = events
            .iter()
            .find(|e| &e.id == id && matches!(e.kind, Kind::Start { .. }))
            .ok_or_else(|| refused(&format!("{id} is no start: nothing to finish.")))?;
        let (of, on) = (
            start_item(start).map_or("", String::as_str),
            start.branch.as_deref().unwrap_or("no branch"),
        );
        if of != item || on != branch {
            return Err(refused(&format!(
                "`--start {id}` is `{of}`'s start on `{on}`, not `{item}`'s on `{branch}`: \
                 nothing to finish.\nGive `--branch` or `--start` alone, or the two of one run."
            )));
        }
        Ok(Self::Start(id.clone()))
    }
}

/// Whether `event` is a `finish landed`.
pub fn is_landing(event: &Event) -> bool {
    matches!(&event.kind, Kind::Finish { outcome, .. } if Outcome::read(outcome) == Outcome::Landed)
}

/// `open`, `item`'s open starts, each with the flag that finishes it.
fn open_list(item: &str, open: &[&&Event]) -> Option<String> {
    let each: Vec<String> = open
        .iter()
        .map(|s| {
            let b = s.branch.as_deref().unwrap_or("?");
            format!("{} on `{b}` (`--branch {b}` or `--start {}`)", s.id, s.id)
        })
        .collect();
    (!each.is_empty()).then(|| {
        format!(
            "`{item}`'s open starts: {}. Finish one with its flag.",
            each.join(", ")
        )
    })
}

/// The journal's runs, replayed: one item on one branch, from its first
/// start until no start of it is open. A journal written before ticket
/// 0014 may hold one run as several starts.
struct Replay<'a> {
    /// The journal.
    events: &'a [Event],
    /// Each start's run, an index into `runs`.
    run_of: BTreeMap<&'a str, usize>,
    /// Each run's first start.
    runs: Vec<&'a Event>,
    /// The starts still open, in order.
    open: Vec<&'a Event>,
    /// The runs a `finish` gave an outcome, with that finish's id.
    ended: BTreeMap<usize, &'a str>,
    /// The starts the sweep closed as `outcome-unknown`.
    swept: BTreeSet<&'a str>,
}

impl<'a> Replay<'a> {
    fn of(events: &'a [Event]) -> Self {
        let mut r = Replay {
            events,
            run_of: BTreeMap::new(),
            runs: Vec::new(),
            open: Vec::new(),
            ended: BTreeMap::new(),
            swept: BTreeSet::new(),
        };
        for event in events {
            match &event.kind {
                Kind::Start { .. } => {
                    let joined = r
                        .open
                        .iter()
                        .find(|s| s.branch == event.branch && start_item(s) == start_item(event))
                        .and_then(|s| r.run_of.get(s.id.as_str()).copied());
                    let run = joined.unwrap_or_else(|| {
                        r.runs.push(event);
                        r.runs.len() - 1
                    });
                    r.run_of.insert(&event.id, run);
                    r.open.push(event);
                }
                Kind::Finish {
                    start: Some(start),
                    outcome,
                    ..
                } => {
                    // The named start's run, open or swept: all of it ends,
                    // unless the outcome ends only a session (ticket 3708).
                    if let Some(&run) = r.run_of.get(start.as_str())
                        && Outcome::read(outcome).closes()
                    {
                        r.end(run, &event.id);
                    }
                }
                Kind::Finish {
                    item, start: None, ..
                } => {
                    // Written before ticket 0014: it ends the runs of its
                    // branch and item it closes.
                    let runs: BTreeSet<usize> = r
                        .open
                        .iter()
                        .filter(|s| s.branch == event.branch && start_item(s) == Some(item))
                        .filter_map(|s| r.run_of.get(s.id.as_str()).copied())
                        .collect();
                    if runs.is_empty() {
                        // It closed none (a conductor's, from its own
                        // branch): whose outcome it gave can't be told, so
                        // each run of its item with none yet takes it as
                        // its own, and none takes another late. Their
                        // starts stay open, as they did.
                        for (run, first) in r.runs.iter().enumerate() {
                            if start_item(first) == Some(item) {
                                r.ended.entry(run).or_insert(&event.id);
                            }
                        }
                    }
                    for run in runs {
                        r.end(run, &event.id);
                    }
                }
                Kind::OutcomeUnknown { start, .. } => {
                    r.open.retain(|s| &s.id != start);
                    r.swept.insert(start);
                }
                _ => {}
            }
        }
        r
    }

    /// `run` got its outcome from the finish `by`: none of its starts is
    /// open any more.
    fn end(&mut self, run: usize, by: &'a str) {
        self.ended.insert(run, by);
        let run_of = &self.run_of;
        self.open
            .retain(|s| run_of.get(s.id.as_str()).copied() != Some(run));
    }

    /// Whether the sweep closed `start` as `outcome-unknown` and no finish
    /// has given its run an outcome: one naming any start of its run, or
    /// one written before ticket 0014 that the run took as its own.
    fn awaits_outcome(&self, start: &Event) -> bool {
        self.swept.contains(start.id.as_str())
            && self
                .run_of
                .get(start.id.as_str())
                .is_some_and(|run| !self.ended.contains_key(run))
    }

    /// The last start of `item` on `branch`, if any.
    fn last_run(&self, branch: &str, item: &str) -> Option<&'a str> {
        self.events
            .iter()
            .rev()
            .find(|e| {
                e.branch.as_deref() == Some(branch)
                    && start_item(e).map(String::as_str) == Some(item)
            })
            .map(|e| e.id.as_str())
    }

    /// The first start of `start`'s run and the finish that gave the run
    /// its outcome, if one has.
    fn outcome_of(&self, start: &str) -> Option<(&'a str, &'a str)> {
        let run = *self.run_of.get(start)?;
        let by = *self.ended.get(&run)?;
        Some((self.runs[run].id.as_str(), by))
    }
}

/// The `start` events that no `finish` or `outcome-unknown` closed. A
/// `finish` that names a start ends that start's run: every start of it,
/// open or swept (a journal written before ticket 0014 may hold one run as
/// several starts). One that names none ends the runs of its own branch
/// and item.
pub fn open_starts(events: &[Event]) -> Vec<&Event> {
    Replay::of(events).open
}

/// The branches whose last run landed (a `finish landed`), with no start,
/// no other end and no claim of theirs since: what they still hold is
/// kept, never a run at work (ticket 0183). One that claims again after it
/// landed is at work again.
pub fn landed_branches(events: &[Event]) -> BTreeSet<String> {
    let of_start: BTreeMap<&str, &String> = events
        .iter()
        .filter(|e| matches!(e.kind, Kind::Start { .. }))
        .filter_map(|e| Some((e.id.as_str(), e.branch.as_ref()?)))
        .collect();
    let mut landed = BTreeSet::new();
    for e in events {
        match &e.kind {
            Kind::Finish { outcome, start, .. } if finish_closes(outcome, start.as_ref()) => {
                let branch = match start {
                    Some(id) => of_start.get(id.as_str()).copied(),
                    None => e.branch.as_ref(),
                };
                let Some(branch) = branch else { continue };
                if Outcome::read(outcome) == Outcome::Landed {
                    landed.insert(branch.clone());
                } else {
                    landed.remove(branch);
                }
            }
            Kind::Start { .. } | Kind::Claim { .. } => {
                if let Some(branch) = &e.branch {
                    landed.remove(branch);
                }
            }
            _ => {}
        }
    }
    landed
}

/// The session handle `start`'s run has now: the last `session` or
/// `own-session` event's, or the start's own.
pub fn session_of(events: &[Event], start: &Event) -> Option<String> {
    events
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            Kind::Session { start: s, session } | Kind::OwnSession { start: s, session }
                if *s == start.id =>
            {
                Some(session.clone())
            }
            _ => None,
        })
        .or_else(|| match &start.kind {
            Kind::Start { session, .. } => session.clone(),
            _ => None,
        })
}

/// Whether the worker of `start` waits on the user's answer (ticket
/// 0089): an `ask` of it came after its start, and no `answered`,
/// `session`, `own-session` (ticket 0087) or `finish` of it since.
pub fn asking(events: &[Event], start: &Event) -> bool {
    let Some(from) = events.iter().position(|e| e.id == start.id) else {
        return false;
    };
    let mut asking = false;
    for e in &events[from..] {
        match &e.kind {
            Kind::Ask { start: s, .. } if *s == start.id => asking = true,
            Kind::Answered { start: s, .. }
            | Kind::Session { start: s, .. }
            | Kind::OwnSession { start: s, .. }
                if *s == start.id =>
            {
                asking = false;
            }
            Kind::Finish { start: Some(s), .. } if *s == start.id => asking = false,
            _ => {}
        }
    }
    asking
}

/// The open run of `item` a pause or a resume names (ticket 0130), never a
/// sub-agent's branch under it: its only one, or the one on `writer`'s
/// branch.
fn run_to_pause<'e>(events: &'e [Event], item: &str, writer: &Writer) -> Result<&'e Event, String> {
    let mut runs = open_starts(events);
    runs.retain(|s| matches!(&s.kind, Kind::Start { item: i, parent: None, .. } if i == item));
    if let [run] = runs[..] {
        return Ok(run);
    }
    if runs.is_empty() {
        return Err(refused(&format!(
            "`{item}` has no open start: there is no run to pause or resume"
        )));
    }
    let branch = writer.read_branch()?;
    let on: Vec<&str> = runs.iter().filter_map(|s| s.branch.as_deref()).collect();
    runs.iter()
        .find(|s| branch.is_some() && s.branch.as_deref() == branch)
        .copied()
        .ok_or_else(|| {
            refused(&format!(
                "`{item}` has open starts on `{}`: run this in the worktree of the one you mean",
                on.join("`, `")
            ))
        })
}

/// The `paused` event in force on `start`'s run (ticket 0130): its last,
/// with no `resumed` after it. Nothing else ends a pause: not a handle
/// recorded again, nor the end of the worker's session.
pub fn paused<'e>(events: &'e [Event], start: &Event) -> Option<&'e Event> {
    events
        .iter()
        .rev()
        .find(|e| {
            matches!(&e.kind, Kind::Paused { start: s, .. } | Kind::Resumed { start: s, .. }
                if *s == start.id)
        })
        .filter(|e| matches!(e.kind, Kind::Paused { .. }))
}

/// Why the `paused` event `event` was written, if it says.
pub fn paused_why(event: &Event) -> Option<&str> {
    match &event.kind {
        Kind::Paused { why, .. } => why.as_deref(),
        _ => None,
    }
}

/// Whether `start`'s open run keeps its worker slot: a session is on it, or
/// the user paused it (ticket 0130), so nothing is started in its place and
/// it goes on when resumed. An [`idle`] one that isn't paused gave it up.
pub fn keeps_slot(events: &[Event], start: &Event) -> bool {
    !idle(events, start) || paused(events, start).is_some()
}

/// Whether `start`'s run records its own session's handle (ticket 0087):
/// its own session started it (an `own-session` event names it), and no
/// conductor's handle is on it (none on the start, no `session` event). A
/// run its conductor started has no `own-session` event, so a helper's own
/// handle is never journaled on it, before its conductor's record or after.
pub fn owns_its_handle(events: &[Event], start: &Event) -> bool {
    if matches!(
        &start.kind,
        Kind::Start {
            session: Some(_),
            ..
        }
    ) {
        return false;
    }
    let mut own = false;
    for e in events {
        match &e.kind {
            Kind::Session { start: s, .. } if *s == start.id => return false,
            Kind::OwnSession { start: s, .. } if *s == start.id => own = true,
            _ => {}
        }
    }
    own
}

/// Whether `start`'s run is idle: a session of it ended (a finish that
/// keeps the start open) after its start and after its last `session`
/// event, so no session works it now and its successor is due.
pub fn idle(events: &[Event], start: &Event) -> bool {
    let Some(from) = events.iter().position(|e| e.id == start.id) else {
        return false;
    };
    let mut idle = false;
    for e in &events[from..] {
        match &e.kind {
            Kind::Session { start: s, .. } | Kind::OwnSession { start: s, .. }
                if *s == start.id =>
            {
                idle = false;
            }
            Kind::Finish {
                start: Some(s),
                outcome,
                ..
            } if *s == start.id && !Outcome::read(outcome).closes() => idle = true,
            _ => {}
        }
    }
    idle
}

/// What a run whose session ended only waits for (ticket 0195): there is
/// nothing for a worker to do until it comes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Waits {
    /// Its pull request's merge.
    Merge,
    /// The land lock, which another landing holds.
    Lock,
}

/// Why `--waits` is refused with another outcome.
pub const WAITS_UNFINISHED: &str =
    "`--waits` goes with `ended-unfinished` alone: any other outcome leaves nothing to wait for";

/// The word of `waits` on a `finish` with `outcome`: refused with any but
/// `ended-unfinished`.
fn waits_word(outcome: &Outcome, waits: Option<Waits>) -> Result<Option<String>, String> {
    if waits.is_some() && *outcome != Outcome::EndedUnfinished {
        return Err(WAITS_UNFINISHED.to_owned());
    }
    Ok(waits.map(|w| w.word().to_owned()))
}

impl Waits {
    /// Its word, in a `finish` and on the command line.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Merge => "merge",
            Self::Lock => "lock",
        }
    }

    /// The one `word` names.
    pub fn read(word: &str) -> Option<Self> {
        [Self::Merge, Self::Lock]
            .into_iter()
            .find(|w| w.word() == word)
    }
}

/// What `start`'s [`idle`] run only waits for, as its last `finish` says
/// (ticket 0195). One that says nothing (an older journal's, or a call
/// that forgot it) waits for its merge when its `why` holds the brief's
/// words ([`WAITS_ON_MERGE`]), else for the lock while its landing is
/// still queued ([`queued_at`]). `None` for a run at work, and for one
/// with work left: any outcome but `ended-unfinished`, or neither wait.
pub fn waits(events: &[Event], start: &Event) -> Option<Waits> {
    if !idle(events, start) {
        return None;
    }
    let (outcome, why, waits) = events.iter().rev().find_map(|e| match &e.kind {
        Kind::Finish {
            start: Some(s),
            outcome,
            why,
            waits,
            ..
        } if *s == start.id => Some((outcome, why, waits)),
        _ => None,
    })?;
    if Outcome::read(outcome) != Outcome::EndedUnfinished {
        return None;
    }
    if let Some(said) = waits.as_deref().and_then(Waits::read) {
        return Some(said);
    }
    if why.as_ref().is_some_and(|w| w.contains(WAITS_ON_MERGE)) {
        return Some(Waits::Merge);
    }
    queued_at(events, start).map(|_| Waits::Lock)
}

/// Where `start`'s run stands in the queue for the land lock: the index
/// in `events` of its first `land-queued` since its start with no `take` of
/// the lock by it after it, nor a push that took none (ticket 0211). `None` when it isn't queued. Its own are its
/// item's from its branch, or from no branch (written while `HEAD` was
/// detached): the item may have a run on another.
pub fn queued_at(events: &[Event], start: &Event) -> Option<usize> {
    let item = start_item(start)?;
    let from = events.iter().position(|e| e.id == start.id)?;
    let mut queued = None;
    let own = |e: &Event| e.branch.is_none() || e.branch == start.branch;
    for (at, e) in events.iter().enumerate().skip(from) {
        match &e.kind {
            _ if !own(e) => {}
            Kind::LandQueued { item: i, .. } if i == item => queued = queued.or(Some(at)),
            Kind::LandLock {
                item: i, action, ..
            } if i == item && action == "take" => queued = None,
            Kind::LandStep {
                item: i,
                step,
                ok: true,
                ..
            } if i == item && step == "push" => queued = None,
            _ => {}
        }
    }
    queued
}

/// Whether `handle`, given for `start`'s run, is news to journal: new to
/// the run, or the one it has while the run is idle, as a message resumes
/// an ended session under its own id (ticket 0186).
pub fn takes(events: &[Event], start: &Event, handle: &str) -> bool {
    session_of(events, start).as_deref() != Some(handle) || idle(events, start)
}

/// Whether `start` is one `step` made that no worker's handle is on yet
/// (ticket 0142): its worker was never launched, as far as the journal
/// says. A start naming no harness is a session's the user started, at
/// work with no handle (ticket 0089).
pub fn unlaunched(events: &[Event], start: &Event) -> bool {
    matches!(
        &start.kind,
        Kind::Start {
            harness: Some(_),
            ..
        }
    ) && !idle(events, start)
        && session_of(events, start).is_none()
}

/// Whether a worker is on `start`'s open run now (ticket 0186): the run
/// isn't [`idle`], nor [`unlaunched`].
pub fn live(events: &[Event], start: &Event) -> bool {
    !idle(events, start) && !unlaunched(events, start)
}

/// Whether `start`'s run is idle and its branch has claimed since its last
/// session ended (ticket 0186): a sign that a message resumed that session
/// and nobody recorded it, never proof, as a landing's own process may
/// write on that branch.
pub fn claimed_while_idle(events: &[Event], start: &Event) -> bool {
    let ended = events
        .iter()
        .rposition(|e| matches!(&e.kind, Kind::Finish { start: Some(s), .. } if *s == start.id));
    idle(events, start)
        && start.branch.is_some()
        && ended.is_some_and(|at| {
            events[at..]
                .iter()
                .any(|e| matches!(e.kind, Kind::Claim { .. }) && e.branch == start.branch)
        })
}

/// The holder `branch` claims as: for a sub-agent's branch (an open start
/// with a parent, ticket 3708), its parent's branch and the parent run's
/// worktree, so parent and child are one holder and neither's commit is
/// refused on the other's claim; `None` for any other branch.
pub fn parent_holder(events: &[Event], branch: &str) -> Option<(String, String)> {
    let open = open_starts(events);
    let (item, parent) = open.iter().find_map(|s| match &s.kind {
        Kind::Start {
            item,
            parent: Some(p),
            ..
        } if s.branch.as_deref() == Some(branch) => Some((item, p)),
        _ => None,
    })?;
    open.iter().find_map(|s| match &s.kind {
        Kind::Start {
            item: i,
            worktree,
            parent: None,
            ..
        } if i == item && s.branch.as_deref() == Some(parent.as_str()) => {
            Some((parent.clone(), worktree.clone()))
        }
        _ => None,
    })
}

/// The item of `branch`'s open start: of its run, or, for a sub-agent's
/// branch, of its parent's (one item).
pub fn open_item<'e>(open: &[&'e Event], branch: &str) -> Option<&'e String> {
    open.iter()
        .find(|s| s.branch.as_deref() == Some(branch))
        .and_then(|s| start_item(s))
}

/// Who shares which resource now (ticket 0151), read from the journal: the
/// runs its `share` events let in, less each that let go of it since.
#[derive(Debug, Default)]
pub struct Shares {
    /// Each shared resource's holders, one group.
    groups: BTreeMap<String, BTreeSet<String>>,
}

impl Shares {
    /// The shares in force after `events`.
    pub fn of(events: &[Event]) -> Self {
        let mut groups: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
        for e in events {
            match &e.kind {
                Kind::Share {
                    resources,
                    holder,
                    with,
                    ..
                } => {
                    for r in resources {
                        let group = groups.entry(r.clone()).or_default();
                        group.insert(holder.clone());
                        group.insert(with.clone());
                    }
                }
                Kind::Release {
                    holder, resources, ..
                } => {
                    for r in resources {
                        if let Some(group) = groups.get_mut(r) {
                            group.remove(holder);
                        }
                    }
                }
                _ => {}
            }
        }
        Self { groups }
    }

    /// Whether the runs on `a` and `b` share `resource`.
    pub fn both(&self, resource: &str, a: &str, b: &str) -> bool {
        self.groups
            .get(resource)
            .is_some_and(|g| g.contains(a) && g.contains(b))
    }
}

/// The `refused` events still open by the journal (ticket 0016): no
/// `release` of their holder came after, the refused run wasn't let in on
/// every resource since (ticket 0151), and the holder's run, if it had
/// an open start when refused, has it open still (a landed or abandoned
/// run, or one the sweep let go, closes it). A holder in another clone's
/// is also closed when its refs are gone from `origin`, which only the
/// caller can read ([`RefAt`]).
pub fn open_refusals(events: &[Event]) -> Vec<&Event> {
    let now: BTreeSet<&str> = open_starts(events)
        .into_iter()
        .map(|s| s.id.as_str())
        .collect();
    let mut open = Vec::new();
    for (i, e) in events.iter().enumerate() {
        let Kind::Refused {
            holder_branch,
            resources,
            ..
        } = &e.kind
        else {
            continue;
        };
        // A sub-agent's branch claims as its parent, which is let in.
        let me = e.branch.as_deref().map(|b| {
            parent_holder(&events[..i], b).map_or_else(|| b.to_owned(), |(parent, _)| parent)
        });
        let let_in = |r: &String| {
            events[i + 1..].iter().any(|later| {
                matches!(&later.kind, Kind::Share { resources, with, .. }
                    if resources.contains(r) && Some(with) == me.as_ref())
            })
        };
        if !resources.is_empty() && resources.iter().all(let_in) {
            continue;
        }
        let released = events[i + 1..].iter().any(
            |later| matches!(&later.kind, Kind::Release { holder, .. } if holder == holder_branch),
        );
        if released {
            continue;
        }
        let then = open_starts(&events[..i]);
        let ended = then
            .iter()
            .find(|s| s.branch.as_deref() == Some(holder_branch.as_str()))
            .is_some_and(|s| !now.contains(s.id.as_str()));
        if !ended {
            open.push(e);
        }
    }
    open
}

/// The item of a `start` event.
pub fn start_item(event: &Event) -> Option<&String> {
    match &event.kind {
        Kind::Start { item, .. } => Some(item),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> Store {
        let dir =
            std::env::temp_dir().join(format!("shuyi-crew-store-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Store::at(dir).unwrap_or_else(|e| panic!("{e}"))
    }

    // Ticket 0183: a branch is landed until it works again; how its run
    // ended otherwise, or a claim made since, says it isn't.
    #[test]
    fn a_landed_branch_is_one_whose_last_run_landed_and_did_nothing_since() {
        let event = |n: u32, branch: &str, kind: &str| {
            let line =
                format!(r#"{{"v":1,"id":"E{n}","at":1,"branch":"{branch}","head":"h",{kind}}}"#);
            serde_json::from_str::<Event>(&line).unwrap_or_else(|e| panic!("{e}: {line}"))
        };
        let start = r#""kind":"start","item":"1","worktree":"w""#;
        let claim = r#""kind":"claim","resources":["path:a"]"#;
        let finish = |outcome: &str, start: &str| {
            format!(r#""kind":"finish","item":"1","outcome":"{outcome}","start":"{start}""#)
        };
        let mut events = vec![
            event(1, "a", start),
            event(2, "a", claim),
            event(3, "b", start),
            // Another run's session writes `a`'s finish.
            event(4, "main", &finish("landed", "E1")),
            event(5, "b", &finish("abandoned", "E3")),
        ];
        let landed = |events: &[Event]| landed_branches(events).into_iter().collect::<Vec<_>>();
        assert_eq!(landed(&events), ["a"]);
        events.push(event(6, "a", claim));
        assert_eq!(landed(&events), Vec::<String>::new());
    }

    // Ticket 0258: two calls of the conductor's at once are each noted.
    #[test]
    fn calls_of_the_conductor_at_once_are_each_noted() {
        let store = temp("called-at-once");
        std::thread::scope(|s| {
            for _ in 0..4 {
                s.spawn(|| {
                    for at in 1..=25 {
                        let noted = store.conductor_called(at);
                        noted.unwrap_or_else(|e| panic!("{e}"));
                    }
                });
            }
        });
        assert_eq!(store.last_called(), Some(25));
    }

    // Ticket 0258: a watcher about to end counts as none, and what it knew of
    // the pull requests stays.
    #[test]
    fn a_watcher_that_stops_counts_as_none_and_keeps_what_it_knew() {
        use crate::unwatched::{Watcher, watcher};
        let store = temp("watcher-stops");
        let _lock = store.watcher().unwrap_or_else(|e| panic!("{e}"));
        let record = WatcherRecord {
            looked: now(),
            process: 7,
            ..WatcherRecord::default()
        };
        let set = store.set_watcher_record(&record);
        set.unwrap_or_else(|e| panic!("{e}"));
        assert!(matches!(watcher(&store, &[]), Watcher::Runs(_)));
        store.watcher_stops().unwrap_or_else(|e| panic!("{e}"));
        assert!(matches!(watcher(&store, &[]), Watcher::None(_)));
        assert_eq!(store.watcher_record().map(|r| r.process), Some(7));
    }

    // Ticket 0260: however a watcher ends, it notes the time for those it
    // heard live, and leaves the record of another be.
    #[test]
    fn a_watcher_that_ends_notes_since_when_nothing_hears_its_pull_requests() {
        let store = temp("watcher-ends");
        let ended = |process| {
            let lock = store.watcher().unwrap_or_else(|e| panic!("{e}"));
            let pr = |item: &str, heard: &str, since| Watched {
                item: item.to_owned(),
                branch: "b".to_owned(),
                pr: None,
                heard: heard.to_owned(),
                why: None,
                since,
            };
            let record = WatcherRecord {
                looked: 1000,
                process,
                prs: vec![pr("0001", "live", None), pr("0002", "polled", Some(900))],
                ..WatcherRecord::default()
            };
            let set = store.set_watcher_record(&record);
            set.unwrap_or_else(|e| panic!("{e}"));
            drop(lock);
            let left = store.watcher_record().unwrap_or_default();
            left.prs.iter().map(|w| w.since).collect::<Vec<_>>()
        };
        let own = ended(std::process::id());
        assert!(own[0].is_some_and(|at| at > 1000), "{own:?}");
        assert_eq!(own[1], Some(900));
        assert_eq!(ended(u32::MAX), [None, Some(900)]);
    }

    // Ticket 0024: the lock is waited for up to a bound, and its holder
    // names itself while it holds it.
    #[test]
    fn the_lock_names_its_holder_and_a_waiter_gives_up_naming_it() {
        let store = temp("lock-holder");
        assert_eq!(store.lock_holder(), None);
        let lock = store.lock_within(1).unwrap_or_else(|e| panic!("{e}"));
        let me = store
            .lock_holder()
            .unwrap_or_else(|| panic!("no holder record"));
        assert_eq!(me.pid, std::process::id());
        assert!(now().abs_diff(me.at) < 60, "{me:?}");

        // Another writer (its own handle, as another process has) waits
        // its bound, then fails naming the holder.
        let started = std::time::Instant::now();
        let e = std::thread::scope(|s| {
            s.spawn(|| store.lock_within(1).err())
                .join()
                .unwrap_or_else(|_| panic!("the waiter panicked"))
        })
        .unwrap_or_else(|| panic!("a second holder took the lock"));
        assert!(started.elapsed() >= std::time::Duration::from_secs(1));
        assert!(
            e.contains(&format!("process {} holds it, since {}", me.pid, me.at)),
            "{e}"
        );
        assert!(e.contains("waited 1s"), "{e}");

        // Let go of, the record is empty, and the next writer takes it.
        drop(lock);
        assert_eq!(store.lock_holder(), None);
        drop(store.lock_within(1).unwrap_or_else(|e| panic!("{e}")));
    }

    #[test]
    fn a_holder_record_reads_back_and_an_empty_or_bad_one_is_none() {
        let h = LockHolder {
            pid: 42,
            at: 1_700_000_000,
        };
        assert_eq!(LockHolder::read(&h.line()), Some(h));
        for bad in ["", "\n", "pid x at 1", "pid 1", "42 at 1"] {
            assert_eq!(LockHolder::read(bad), None, "{bad:?}");
        }
        let e = lock_wait_error(Path::new("lock"), 5, None, 10);
        assert!(e.contains("isn't named in lock.holder yet"), "{e}");
        let e = lock_wait_error(Path::new("lock"), 5, Some(h), 1_700_000_090);
        assert!(
            e.contains("process 42 holds it, since 1700000000 (90s ago)"),
            "{e}"
        );
        // A wait that gave up is an error, not a refusal (ticket 0062).
        assert!(!crate::refusal::is(&e), "{e}");
    }

    fn start(item: &str) -> Kind {
        Kind::Start {
            item: item.to_owned(),
            worktree: "w".to_owned(),
            session: None,
            parent: None,
            harness: None,
            effort: None,
            model: None,
            agents: None,
            scored_against: Vec::new(),
        }
    }

    #[test]
    fn two_writers_append_every_event_with_unique_rising_ids() {
        let store = temp("threads");
        std::thread::scope(|s| {
            for t in 0..2 {
                let store = &store;
                s.spawn(move || {
                    for i in 0..50 {
                        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
                        lock.append_any(start(&format!("{t}-{i}")), &Writer::default())
                            .unwrap_or_else(|e| panic!("{e}"));
                    }
                });
            }
        });
        let events = store.events().unwrap_or_else(|e| panic!("{e}"));
        let ids: Vec<String> = events.iter().map(|e| e.id.clone()).collect();
        let expected: Vec<String> = (1..=100).map(|n| format!("E{n}")).collect();
        assert_eq!(ids, expected);
        for t in 0..2 {
            for i in 0..50 {
                let item = format!("{t}-{i}");
                assert!(
                    events.iter().any(|e| start_item(e) == Some(&item)),
                    "{item}"
                );
            }
        }
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_half_written_line_is_never_read_and_the_next_write_cuts_it_off() {
        let store = temp("torn");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        lock.append_any(start("a"), &Writer::default())
            .unwrap_or_else(|e| panic!("{e}"));
        let path = store.dir.join(JOURNAL);
        let mut file = OpenOptions::new()
            .append(true)
            .open(&path)
            .unwrap_or_else(|e| panic!("{e}"));
        file.write_all(br#"{"v":1,"id":"E2","at":0,"kind":"sta"#)
            .unwrap_or_else(|e| panic!("{e}"));
        drop(file);
        assert_eq!(store.events().map(|e| e.len()), Ok(1));
        let e = lock
            .append_any(start("b"), &Writer::default())
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(e.id, "E2");
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(text.lines().count(), 2, "{text}");
        assert!(text.ends_with('\n'));
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn the_land_lock_is_one_holders_until_dropped() {
        let store = temp("land");
        let holder = |item: &str, branch: &str| LandHolder {
            item: item.to_owned(),
            branch: branch.to_owned(),
            attempt: Some(format!("c-{item}")),
        };
        let held = store
            .try_land(&holder("0001", "a"))
            .unwrap_or_else(|e| panic!("{e}"))
            .unwrap_or_else(|| panic!("not taken"));
        // The holder reads back, its attempt too.
        assert_eq!(store.land_holder(), Some(holder("0001", "a")));
        assert!(
            store
                .try_land(&holder("0002", "b"))
                .unwrap_or_else(|e| panic!("{e}"))
                .is_none()
        );
        drop(held);
        assert_eq!(store.land_holder(), None);
        assert!(
            store
                .try_land(&holder("0002", "b"))
                .unwrap_or_else(|e| panic!("{e}"))
                .is_some()
        );
        // A lander's own lock is its item's: another item's lander runs.
        let lander = store
            .try_lander(&holder("0003", "c"))
            .unwrap_or_else(|e| panic!("{e}"))
            .unwrap_or_else(|| panic!("not taken"));
        assert_eq!(store.lander_holder("0003"), Some(holder("0003", "c")));
        assert!(
            store
                .try_lander(&holder("0003", "c"))
                .unwrap_or_else(|e| panic!("{e}"))
                .is_none()
        );
        assert!(
            store
                .try_lander(&holder("0004", "d"))
                .unwrap_or_else(|e| panic!("{e}"))
                .is_some()
        );
        drop(lander);
        assert_eq!(store.lander_holder("0003"), None);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_land_holder_reads_back_and_an_old_one_reads() {
        let new = LandHolder {
            item: "0001".to_owned(),
            branch: "t0001-x/y".to_owned(),
            attempt: Some("ab12-1765500000-42".to_owned()),
        };
        assert_eq!(LandHolder::read(&new.text()), Some(new.clone()));
        let none = LandHolder {
            attempt: None,
            ..new
        };
        assert_eq!(LandHolder::read(&none.text()), Some(none.clone()));
        // Written before ticket 0031: `<item> on <branch>`.
        assert_eq!(LandHolder::read("0001 on t0001-x/y"), Some(none));
        assert_eq!(LandHolder::read(""), None);
    }

    /// Two clones get two ids, each kept once written; so two attempts
    /// whose log folders have the same name name two attempts.
    #[test]
    fn two_clones_have_two_ids_and_keep_them() {
        let one = temp("clone-one");
        let two = temp("clone-two");
        let a = one.clone_id().unwrap_or_else(|e| panic!("{e}"));
        let b = two.clone_id().unwrap_or_else(|e| panic!("{e}"));
        assert_ne!(a, b);
        assert!(
            a.len() >= 40 && a.chars().all(|c| c.is_ascii_hexdigit()),
            "{a}"
        );
        assert_eq!(one.clone_id().as_deref(), Ok(a.as_str()));
        let folder = "1765500000-42";
        assert_ne!(format!("{a}-{folder}"), format!("{b}-{folder}"));
        let _ = fs::remove_dir_all(&one.dir);
        let _ = fs::remove_dir_all(&two.dir);
    }

    #[test]
    fn claims_round_trip_and_start_out_empty() {
        let store = temp("claims");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(lock.claims(), Ok(Claims::default()));
        let mut claims = Claims {
            version: CLAIMS_OLDEST,
            claims: vec![held_rules()],
        };
        lock.write_claims(&claims).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(lock.claims(), Ok(claims.clone()));

        // A pending claim is written as version 2, its process named.
        let pending = Pending {
            op: Op::Claim,
            pid: 4242,
            started: 1_765_843_200,
        };
        claims.claims[0].pending = Some(pending);
        lock.write_claims(&claims).unwrap_or_else(|e| panic!("{e}"));
        let text = fs::read_to_string(store.dir.join(CLAIMS)).unwrap_or_else(|e| panic!("{e}"));
        assert!(text.contains("version: 2"), "{text}");
        assert!(
            text.contains("pending: Some((") && text.contains("op: Claim"),
            "{text}"
        );
        claims.version = CLAIMS_VERSION;
        assert_eq!(lock.claims(), Ok(claims.clone()));

        // Let go of: version 1 again, with no `pending` in it.
        claims.claims[0].pending = None;
        lock.write_claims(&claims).unwrap_or_else(|e| panic!("{e}"));
        let text = fs::read_to_string(store.dir.join(CLAIMS)).unwrap_or_else(|e| panic!("{e}"));
        assert!(text.contains("version: 1"), "{text}");
        assert!(!text.contains("pending"), "{text}");
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    /// A claim of `rules` held by `t1`, its ref recorded as not pushed.
    fn held_rules() -> Claim {
        Claim {
            resource: "rules".to_owned(),
            exclusive: true,
            branch: "t1".to_owned(),
            worktree: "D:/w".to_owned(),
            event: "E1".to_owned(),
            shared: Some(SharedRef {
                name: "refs/shuyi-crew/claims/res/0123456789abcdef".to_owned(),
                commit: "abc".to_owned(),
                pushed: false,
            }),
            pending: None,
        }
    }

    #[test]
    fn a_version_1_file_reads_with_no_claim_pending_and_a_newer_one_is_refused() {
        // As a build from before ticket 0059 wrote it.
        let v1 = r#"(
    version: 1,
    claims: [
        (
            resource: "rules",
            exclusive: true,
            branch: "t1",
            worktree: "D:/w",
            event: "E1",
            shared: Some((
                name: "refs/shuyi-crew/claims/res/0123456789abcdef",
                commit: "abc",
                pushed: false,
            )),
        ),
    ],)
"#;
        assert_eq!(
            read_claims(v1),
            Ok(Claims {
                version: 1,
                claims: vec![held_rules()],
            })
        );
        let e = read_claims(&v1.replace("version: 1", "version: 3"))
            .err()
            .unwrap_or_else(|| panic!("a version 3 file was read"));
        assert!(
            e.contains("version 3 is not one this program reads (1 to 2)"),
            "{e}"
        );
    }

    #[test]
    fn a_pending_claim_of_this_process_is_alive_and_of_another_start_is_not() {
        let me = Pending::me(Op::Release);
        assert_eq!(me.pid, std::process::id());
        assert!(me.alive(), "{me:?}");
        let other = Pending {
            started: me.started + 1,
            ..me
        };
        assert!(!other.alive(), "{other:?}");
    }

    /// Ticket 0089: a start's `ask` is open until an `answered`, a
    /// `session`, an `own-session` (0087) or a `finish` of it; another
    /// start's events leave it.
    #[test]
    fn an_ask_is_open_until_answered_or_its_session_changes_or_ends() {
        let event = |id: &str, kind: Kind| Event {
            v: VERSION,
            id: id.to_owned(),
            at: 0,
            branch: Some("a".to_owned()),
            head: None,
            kind,
        };
        let (s, w) = (|| "E1".to_owned(), || "w".to_owned());
        let ask = || {
            event(
                "E2",
                Kind::Ask {
                    item: w(),
                    start: s(),
                },
            )
        };
        let after = |kind: Kind| [event("E1", start("1")), ask(), event("E3", kind)];
        let asking_after = |kind: Kind| {
            let events = after(kind);
            asking(&events, &events[0])
        };
        let events = [event("E1", start("1")), ask()];
        assert!(asking(&events, &events[0]));
        assert!(!asking(&events[..1], &events[0]));
        assert!(asking_after(Kind::Answered {
            item: w(),
            start: "E9".to_owned()
        }));
        assert!(!asking_after(Kind::Answered {
            item: w(),
            start: s()
        }));
        assert!(!asking_after(Kind::Session {
            start: s(),
            session: w()
        }));
        assert!(!asking_after(Kind::OwnSession {
            start: s(),
            session: w()
        }));
        assert!(!asking_after(Kind::Finish {
            item: w(),
            outcome: "ended-unfinished".to_owned(),
            start: Some(s()),
            why: None,
            waits: None,
        }));
    }

    /// Ticket 0130: a pause holds until a `resumed` of that start; a new
    /// handle or the end of its session leaves it, and its slot kept.
    #[test]
    fn a_pause_holds_until_its_own_resume_and_keeps_the_slot() {
        let event = |n: usize, kind: Kind| Event {
            v: VERSION,
            id: format!("E{n}"),
            at: 0,
            branch: Some("a".to_owned()),
            head: None,
            kind,
        };
        let w = || "w".to_owned();
        let resumed = |start: &str| Kind::Resumed {
            item: w(),
            start: start.to_owned(),
        };
        let mut events = vec![event(1, start("1"))];
        assert!(paused(&events, &events[0]).is_none());
        for kind in [
            Kind::Paused {
                item: w(),
                start: "E1".to_owned(),
                why: Some(w()),
            },
            Kind::Session {
                start: "E1".to_owned(),
                session: w(),
            },
            Kind::Finish {
                item: w(),
                outcome: "ended-unfinished".to_owned(),
                start: Some("E1".to_owned()),
                why: None,
                waits: None,
            },
            resumed("E9"),
        ] {
            events.push(event(events.len() + 1, kind));
            let pause = paused(&events, &events[0]);
            assert_eq!(pause.map(|e| e.id.as_str()), Some("E2"));
            assert_eq!(pause.and_then(paused_why), Some("w"));
            assert!(keeps_slot(&events, &events[0]));
        }
        events.push(event(6, resumed("E1")));
        assert!(paused(&events, &events[0]).is_none());
        // Its session ended meanwhile: its successor is due again.
        assert!(!keeps_slot(&events, &events[0]));
    }

    /// Ticket 0195: what an idle run waits for, over journals with the
    /// `waits` field and without: the field first, then the brief's words,
    /// then the queue; and no wait for a run at work or with work left.
    #[test]
    fn an_idle_run_waits_for_what_its_finish_says_or_its_queue() {
        let journal = |kinds: Vec<serde_json::Value>| -> Vec<Event> {
            let start = serde_json::json!({"kind": "start", "item": "1", "worktree": "w"});
            std::iter::once(start)
                .chain(kinds)
                .enumerate()
                .map(|(i, mut kind)| {
                    kind["v"] = 1.into();
                    kind["id"] = format!("E{}", i + 1).into();
                    kind["at"] = 1.into();
                    kind["branch"] = "a".into();
                    kind["head"] = "h".into();
                    serde_json::from_value(kind).unwrap_or_else(|e| panic!("{e}"))
                })
                .collect()
        };
        let finish = |outcome: &str, why: &str, waits: Option<&str>| {
            let mut f = serde_json::json!({"kind": "finish", "item": "1", "outcome": outcome,
                                           "start": "E1", "why": why});
            if let Some(waits) = waits {
                f["waits"] = waits.into();
            }
            f
        };
        let queued = |item: &str| {
            serde_json::json!({"kind": "land-queued", "item": item, "behind": "2",
                               "behind_branch": "b", "attempt": null})
        };
        let take = || {
            serde_json::json!({"kind": "land-lock", "item": "1", "lock": "ref",
                               "action": "take", "why": "taken"})
        };
        let words = format!("pushed for pull request #7: {WAITS_ON_MERGE}");
        let unfinished = |why: &str| finish("ended-unfinished", why, None);
        let session = serde_json::json!({"kind": "session", "start": "E1", "session": "s"});
        for (kinds, want) in [
            // The field says it, whatever the rest does.
            (
                vec![finish("ended-unfinished", "x", Some("merge"))],
                Some(Waits::Merge),
            ),
            (
                vec![finish("ended-unfinished", &words, Some("lock"))],
                Some(Waits::Lock),
            ),
            // An older journal, or a word of a later one.
            (vec![unfinished(&words)], Some(Waits::Merge)),
            (vec![queued("1"), unfinished("x")], Some(Waits::Lock)),
            (vec![queued("1"), unfinished(&words)], Some(Waits::Merge)),
            (
                vec![queued("1"), finish("ended-unfinished", "x", Some("moon"))],
                Some(Waits::Lock),
            ),
            // Neither: work is left.
            (vec![unfinished("x")], None),
            (vec![queued("2"), unfinished("x")], None),
            (vec![queued("1"), take(), unfinished("x")], None),
            (vec![finish("capped:context", &words, None)], None),
            (vec![queued("1"), finish("errored:api", "x", None)], None),
            // At work, before its end and once resumed.
            (vec![queued("1")], None),
            (vec![unfinished(&words), session], None),
        ] {
            let events = journal(kinds);
            assert_eq!(waits(&events, &events[0]), want, "{events:?}");
        }
        // Another branch's run of the item has a place of its own.
        let mut events = journal(vec![queued("1"), unfinished("x")]);
        events[1].branch = Some("b".to_owned());
        assert_eq!(waits(&events, &events[0]), None);
        // Its place is its first look since it last had the lock.
        let events = journal(vec![queued("1"), take(), queued("1"), queued("1")]);
        assert_eq!(queued_at(&events, &events[0]), Some(3));
    }

    /// Ticket 0195: a look at the local land lock sees its holder and
    /// writes nothing, and a record a crash left holds nothing.
    #[test]
    fn a_look_at_the_land_lock_sees_who_holds_it_and_leaves_it() {
        let store = temp("land-held");
        let held = || store.land_held().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(held(), LandHeld::Free);
        let holder = LandHolder {
            item: "1".to_owned(),
            branch: "a".to_owned(),
            attempt: None,
        };
        let taken = store.try_land(&holder).unwrap_or_else(|e| panic!("{e}"));
        assert!(taken.is_some());
        assert_eq!(held(), LandHeld::By(Some(holder.clone())));
        drop(taken);
        assert_eq!(held(), LandHeld::Free);
        let record = |text: &str| {
            let path = store.dir().join(LAND_HOLDER);
            fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
        };
        record(&holder.text());
        assert_eq!(held(), LandHeld::Free);
        // Taken, its record not written yet.
        let taken = store.try_land(&holder);
        record("");
        assert_eq!(held(), LandHeld::By(None));
        drop(taken);
        // A look that has the lock for a moment makes no landing queue.
        let path = store.dir().join(LAND_LOCK);
        let look = File::open(&path).unwrap_or_else(|e| panic!("{e}"));
        look.lock().unwrap_or_else(|e| panic!("{e}"));
        let looks = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(30));
            drop(look);
        });
        assert!(store.try_land(&holder).is_ok_and(|taken| taken.is_some()));
        assert!(looks.join().is_ok());
    }

    /// Ticket 0186: who is on a run. A start `step` made is live once a
    /// handle is on it; one a session made is live without; an idle one is
    /// neither, takes its own handle again, and is live from there; and a
    /// claim of its branch since it ended is the sign it was resumed.
    #[test]
    fn a_run_is_live_with_a_worker_on_it_and_takes_its_handle_again_when_idle() {
        let event = |id: &str, branch: &str, kind: Kind| Event {
            v: VERSION,
            id: id.to_owned(),
            at: 0,
            branch: Some(branch.to_owned()),
            head: None,
            kind,
        };
        let session = |id: &str| {
            event(
                id,
                "a",
                Kind::Session {
                    start: "E1".to_owned(),
                    session: "a1".to_owned(),
                },
            )
        };
        let claim = |id: &str, on: &str| event(id, on, Kind::Claim { resources: vec![] });
        let mut by_step = start("1");
        if let Kind::Start { harness, .. } = &mut by_step {
            *harness = Some("claude-code".to_owned());
        }
        // A session's own start: live with no handle.
        let own = [event("E1", "a", start("1"))];
        assert!(live(&own, &own[0]) && !unlaunched(&own, &own[0]));
        // `step`'s: not until its handle is on it.
        let mut events = vec![event("E1", "a", by_step)];
        let says = |events: &[Event]| {
            let s = &events[0];
            (
                live(events, s),
                unlaunched(events, s),
                takes(events, s, "a1"),
                claimed_while_idle(events, s),
            )
        };
        assert_eq!(says(&events), (false, true, true, false));
        events.push(session("E2"));
        events.push(claim("E3", "a"));
        assert_eq!(says(&events), (true, false, false, false));
        // Its session ended: idle, and its own handle is news again.
        events.push(event(
            "E4",
            "a",
            Kind::Finish {
                item: "1".to_owned(),
                outcome: "ended-unfinished".to_owned(),
                start: Some("E1".to_owned()),
                why: None,
                waits: None,
            },
        ));
        assert_eq!(says(&events), (false, false, true, false));
        // Another branch's claim says nothing; its own does.
        events.push(claim("E5", "b"));
        assert_eq!(says(&events), (false, false, true, false));
        events.push(claim("E6", "a"));
        assert_eq!(says(&events), (false, false, true, true));
        // Recorded again: live, and the handle is no news.
        events.push(session("E7"));
        assert_eq!(says(&events), (true, false, false, false));
    }

    #[test]
    fn a_start_is_open_until_its_finish_or_outcome_unknown() {
        let event = |id: &str, branch: &str, kind: Kind| Event {
            v: VERSION,
            id: id.to_owned(),
            at: 0,
            branch: Some(branch.to_owned()),
            head: None,
            kind,
        };
        let events = [
            event("E1", "a", start("1")),
            event("E2", "b", start("2")),
            event("E3", "c", start("3")),
            event(
                "E4",
                "a",
                Kind::Finish {
                    item: "1".to_owned(),
                    outcome: "landed".to_owned(),
                    start: None,
                    why: None,
                    waits: None,
                },
            ),
            event(
                "E5",
                "x",
                Kind::OutcomeUnknown {
                    item: "2".to_owned(),
                    start: "E2".to_owned(),
                    why: "gone".to_owned(),
                },
            ),
        ];
        let open: Vec<&str> = open_starts(&events).iter().map(|e| e.id.as_str()).collect();
        assert_eq!(open, ["E3"]);
        // A finish naming its start closes it from any branch; one that
        // names none closes only its own branch's.
        let finish = |id: &str, branch: &str, start: Option<&str>| {
            event(
                id,
                branch,
                Kind::Finish {
                    item: "3".to_owned(),
                    outcome: "landed".to_owned(),
                    start: start.map(str::to_owned),
                    why: None,
                    waits: None,
                },
            )
        };
        let mut more = events.to_vec();
        more.push(finish("E6", "main", None));
        assert_eq!(open_starts(&more).len(), 1);
        more.push(finish("E7", "main", Some("E3")));
        assert_eq!(open_starts(&more).len(), 0);
    }

    /// One event of each kind, its optional fields left out.
    /// The kinds of a pair of runs: an overlap's (ticket 0126), and a share
    /// (ticket 0151).
    fn overlap_samples() -> [Kind; 3] {
        let w = || "w".to_owned();
        [
            Kind::Share {
                resources: vec![],
                holder: w(),
                with: w(),
                with_item: w(),
            },
            Kind::Overlap {
                a: w(),
                b: w(),
                resources: vec![],
                uncommitted: vec![],
                add_add: vec![],
                mechanical: vec![],
            },
            Kind::OverlapCleared {
                a: w(),
                b: w(),
                why: None,
            },
        ]
    }

    /// The kinds of a merge `land` makes (ticket 0131), and a preview's
    /// (ticket 0166).
    fn merge_samples() -> [Kind; 5] {
        let w = || "w".to_owned();
        [
            Kind::Preview {
                item: w(),
                item_branch: w(),
                action: w(),
                patch: w(),
                url: None,
                why: None,
            },
            Kind::MergeHeld {
                item: w(),
                item_branch: w(),
                why: w(),
                user: false,
            },
            Kind::MergeDone {
                item: w(),
                item_branch: w(),
                commit: None,
            },
            Kind::MergeUnknown {
                item: w(),
                item_branch: w(),
                why: w(),
            },
            Kind::MergeRefused {
                item: w(),
                item_branch: w(),
                why: w(),
            },
        ]
    }

    fn samples() -> Vec<Kind> {
        let w = || "w".to_owned();
        vec![
            start("1"),
            Kind::Finish {
                item: w(),
                outcome: w(),
                start: None,
                why: None,
                waits: None,
            },
            Kind::OutcomeUnknown {
                item: w(),
                start: w(),
                why: w(),
            },
            Kind::Claim { resources: vec![] },
            Kind::Release {
                holder: w(),
                resources: vec![],
                why: w(),
            },
            Kind::Refused {
                resources: vec![],
                holder_branch: w(),
                holder_item: None,
                refs: vec![],
            },
            Kind::Rework {
                item: w(),
                caused_by: w(),
            },
            Kind::Conflict {
                a: w(),
                b: w(),
                paths: vec![],
                mechanical: vec![],
                pr: None,
            },
            Kind::Cleared {
                a: w(),
                b: w(),
                why: None,
            },
            Kind::LandLock {
                item: w(),
                lock: w(),
                action: w(),
                why: w(),
                attempt: None,
            },
            Kind::LandQueued {
                item: w(),
                behind: None,
                behind_branch: None,
                attempt: None,
            },
            Kind::LandReleased {
                item: w(),
                item_branch: w(),
                attempt: None,
                why: w(),
            },
            Kind::LandStep {
                item: w(),
                step: w(),
                ok: true,
                code: None,
                log: None,
                commit: None,
                paths: vec![],
                ms: None,
            },
            Kind::Floor {
                question: w(),
                answer: w(),
                target: w(),
            },
            Kind::PushMain {
                commit: w(),
                target: w(),
                state: w(),
                why: None,
            },
            Kind::CharterRead {
                worker: w(),
                digest: w(),
            },
            Kind::Ack {
                worker: w(),
                read: w(),
                call: w(),
            },
            Kind::Compacted { worker: w() },
        ]
        .into_iter()
        .chain(samples_3708().into_iter().chain(samples_0255()))
        .chain(samples_3732())
        .chain(overlap_samples().into_iter().chain(merge_samples()))
        .chain(samples_3730())
        .collect()
    }

    /// The kinds ticket 3752 added.
    fn samples_3752() -> Vec<Kind> {
        let w = || "w".to_owned();
        vec![
            Kind::Waits {
                run: w(),
                on: w(),
                why: w(),
                reason: w(),
                to: None,
            },
            Kind::Landed {
                item: w(),
                pr: None,
                commit: None,
                base: None,
                title: None,
                to: vec![Reached {
                    run: w(),
                    reason: w(),
                    why: w(),
                }],
            },
            Kind::Woke {
                line: w(),
                to: w(),
                state: w(),
            },
        ]
    }

    /// A `waits` written before `reason` was reads as `builds-on`.
    #[test]
    fn a_wait_with_no_reason_builds_on() {
        let line = r#"{"kind":"waits","run":"b","on":"1","why":"x"}"#;
        let kind: Kind = serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}"));
        assert!(matches!(kind, Kind::Waits { reason, .. } if reason == BUILDS_ON));
    }

    /// The kinds ticket 3730 added, each with only its required fields.
    fn samples_3730() -> Vec<Kind> {
        let w = || "w".to_owned();
        vec![
            Kind::Intent {
                run: w(),
                resources: vec![w()],
                paths: vec![],
                why: w(),
            },
            Kind::Reply {
                to: w(),
                run: w(),
                answer: w(),
                resources: vec![w()],
                why: w(),
                with: None,
                with_item: None,
            },
            Kind::Choice {
                run: w(),
                resources: vec![w()],
                what: w(),
                thread: None,
                owner: None,
                from: None,
            },
            Kind::Agree {
                thread: w(),
                owner: w(),
                shape: w(),
                run: w(),
            },
            Kind::Note {
                run: w(),
                resources: vec![],
                re: None,
                tags: vec![],
                to: vec![],
                text: w(),
            },
        ]
    }

    /// The kinds ticket 3732 added, and 3752's.
    fn samples_3732() -> Vec<Kind> {
        let w = || "w".to_owned();
        let mut all = samples_3752();
        all.extend([
            Kind::Course {
                goal: w(),
                items: vec![w()],
                fill: false,
                title: None,
                groups: Vec::new(),
                outside: Vec::new(),
                worktree: None,
                agents: None,
                harness: None,
                chats: false,
                milestones: None,
            },
            Kind::CourseEnded {},
            Kind::CourseGrown {
                course: "E1".to_owned(),
                from: w(),
                added: vec![Follow {
                    item: w(),
                    generation: 1,
                    blocks: Some(w()),
                }],
                held: Vec::new(),
                unknown: Vec::new(),
                outside: Vec::new(),
                left_out: Vec::new(),
            },
            Kind::CourseAdded {
                items: vec![w()],
                groups: Vec::new(),
                outside: Vec::new(),
                branches: Vec::new(),
                agents: None,
                harness: None,
            },
            Kind::CourseOrdered {
                order: Vec::new(),
                next: Vec::new(),
                not_next: Vec::new(),
            },
            Kind::Mode { mode: w() },
            Kind::SignOff {
                item: w(),
                patch: w(),
            },
            Kind::Retry {
                item: w(),
                attempt: 1,
                after: w(),
            },
            Kind::FailedCleared {
                item: w(),
                after: w(),
            },
            Kind::DoneRefused {
                item: w(),
                why: None,
            },
            Kind::Groups {
                groups: vec![Group {
                    name: w(),
                    items: vec![w()],
                }],
                lines: vec![Wording {
                    group: None,
                    item: Some(w()),
                    line: None,
                }],
            },
        ]);
        all
    }

    /// What the watcher hears of a pull request, and that it can't (ticket
    /// 0255).
    fn samples_0255() -> [Kind; 2] {
        let w = || "w".to_owned();
        [
            Kind::PullRequestChanged {
                item: w(),
                title: None,
                start: w(),
                pr: w(),
                commit: w(),
                change: w(),
                what: w(),
            },
            Kind::Watching {
                live: false,
                why: None,
                prs: vec![],
                line: w(),
            },
        ]
    }

    /// A pull request with no item (ticket 0256).
    fn samples_0256() -> [Kind; 2] {
        let w = || "w".to_owned();
        [
            Kind::PullRequestAdded {
                number: 7,
                title: w(),
                pr_branch: w(),
            },
            Kind::PullRequestDropped {
                number: 7,
                title: w(),
                ended: None,
            },
        ]
    }

    /// The user's scope change and its answers (ticket 0158).
    fn samples_0158() -> Vec<Kind> {
        let w = || "w".to_owned();
        vec![
            Kind::ScopeAmended {
                item: w(),
                words: w(),
                prompt: w(),
                session: w(),
            },
            Kind::ScopeAccepted {
                item: w(),
                amendment: w(),
            },
            Kind::ScopeDeclined {
                item: w(),
                amendment: w(),
                reason: w(),
                why: w(),
            },
        ]
    }

    /// Who fixes a failing check (ticket 0168).
    fn sample_0168() -> Kind {
        let w = || "w".to_owned();
        Kind::Fix {
            key: w(),
            check: w(),
            owner: w(),
            state: w(),
        }
    }

    /// The kinds ticket 0130 added.
    fn samples_0130() -> [Kind; 2] {
        let w = || "w".to_owned();
        [
            Kind::Paused {
                item: w(),
                start: w(),
                why: None,
            },
            Kind::Resumed {
                item: w(),
                start: w(),
            },
        ]
    }

    /// The kinds ticket 0136 added.
    fn samples_0136() -> [Kind; 3] {
        let w = || "w".to_owned();
        [
            Kind::Owed {
                what: w(),
                to: w(),
                due: w(),
            },
            Kind::OwedKept { owed: w() },
            Kind::OwedDropped {
                owed: w(),
                why: w(),
            },
        ]
    }

    /// The kind ticket 0262 added.
    fn sample_0262() -> Kind {
        Kind::NoticeHeld {
            notice: "w".to_owned(),
            from: "w".to_owned(),
        }
    }

    /// The kinds ticket 3708 added, and those after it.
    fn samples_3708() -> Vec<Kind> {
        let mut kinds = samples_0158();
        kinds.push(sample_0168());
        kinds.extend(samples_0130());
        kinds.extend(samples_0136());
        kinds.push(sample_0262());
        kinds.extend(samples_0256());
        let w = || "w".to_owned();
        kinds.extend([
            Kind::Ask {
                item: w(),
                start: w(),
            },
            Kind::Adopted {
                start: w(),
                worktree: w(),
            },
            Kind::Answered {
                item: w(),
                start: w(),
            },
            Kind::Session {
                start: w(),
                session: w(),
            },
            Kind::OwnSession {
                start: w(),
                session: w(),
            },
            Kind::Denied {
                item: w(),
                start: w(),
                tool: w(),
                call: None,
            },
            Kind::DetachedStart {
                item: w(),
                call: w(),
                log: w(),
            },
            Kind::DetachedFinish {
                item: w(),
                call: w(),
                start: w(),
                code: None,
            },
            Kind::PullRequests {
                base: None,
                seen: None,
                ended: vec![],
                moved: false,
                prs: vec![],
            },
            Kind::PullRequestClosed {
                item: w(),
                start: w(),
                tip: w(),
                pr: None,
            },
            Kind::Report {
                item: w(),
                start: w(),
                report: w(),
                paths: w(),
                changed: 0,
                outside: 0,
                first: vec![],
                unlisted: None,
                unchanged: None,
                most_at_once: 0,
                overrun: None,
            },
            Kind::Problem {
                item: w(),
                class: w(),
                what: w(),
                reference: None,
                blocking: true,
            },
            Kind::Resolved {
                item: w(),
                problem: w(),
                why: None,
            },
            Kind::Usage {
                item: w(),
                start: w(),
                role: w(),
                harness: w(),
                effort: w(),
                session: None,
                crew: w(),
                config: w(),
                harnesses: w(),
                reported: Box::default(),
            },
        ]);
        kinds
    }

    /// Ticket 0256: a line cut short, longer than what is written after it,
    /// hides nothing from a watcher that began beside it.
    #[test]
    fn an_addition_after_a_line_cut_short_is_seen_by_a_watcher() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-cut-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        let store = Store::at(dir.clone()).unwrap_or_else(|e| panic!("{e}"));
        let append = |kind: Kind| {
            let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
            lock.append(kind, &Writer::default())
                .unwrap_or_else(|e| panic!("{e}"));
        };
        append(Kind::CourseEnded {});
        let path = dir.join(JOURNAL);
        let mut text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
        text += &"x".repeat(2000);
        fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
        let mut from = store.journal_end();
        assert!(!store.pull_requests_since(&mut from));
        let [added, _] = samples_0256();
        append(added);
        assert!(store.pull_requests_since(&mut from));
        assert!(!store.pull_requests_since(&mut from));
        append(Kind::CourseEnded {});
        assert!(!store.pull_requests_since(&mut from));
        let _ = fs::remove_dir_all(&dir);
    }

    /// Guard of ticket 0031: every kind, in an event, reads back as it
    /// was written. A kind's field named as one of the event's own
    /// (`branch`, `head`, `at`, `id`, `v`) writes that key twice, and makes
    /// the whole journal unreadable.
    #[test]
    fn every_kind_reads_back_inside_an_event() {
        for kind in samples() {
            let event = Event {
                v: VERSION,
                id: "E1".to_owned(),
                at: 1,
                branch: Some("writer".to_owned()),
                head: Some("h".to_owned()),
                kind,
            };
            let line = serde_json::to_string(&event).unwrap_or_else(|e| panic!("{e}"));
            let back: Event = serde_json::from_str(&line).unwrap_or_else(|e| panic!("{e}: {line}"));
            assert_eq!(back, event, "{line}");
        }
    }

    /// The schema file names every kind, and each kind's fields, as the
    /// code writes them.
    #[test]
    fn the_schema_file_matches_the_events() {
        let schema: serde_json::Value =
            serde_json::from_str(include_str!("../schemas/journal-event.v1.json"))
                .unwrap_or_else(|e| panic!("{e}"));
        let kinds = schema["$defs"]
            .as_object()
            .unwrap_or_else(|| panic!("no $defs"));
        let w = || "w".to_owned();
        let samples = samples();
        assert_eq!(kinds.len(), samples.len(), "one $defs entry per kind");
        let one_of = schema["oneOf"].as_array().map_or(&[][..], Vec::as_slice);
        for name in kinds.keys() {
            let to = format!("#/$defs/{name}");
            let there = one_of.iter().any(|r| r["$ref"] == to.as_str());
            assert!(there, "the root `oneOf` lacks `{name}`");
        }
        for kind in samples {
            let value = serde_json::to_value(&kind).unwrap_or_else(|e| panic!("{e}"));
            let name = value["kind"].as_str().unwrap_or_else(|| panic!("no kind"));
            let def = &kinds
                .get(name)
                .unwrap_or_else(|| panic!("the schema has no `{name}`"));
            let mut fields: Vec<&str> = value
                .as_object()
                .map_or_else(Vec::new, |o| o.keys().map(String::as_str).collect());
            fields.sort_unstable();
            let mut required: Vec<&str> = def["required"]
                .as_array()
                .map_or_else(Vec::new, |a| a.iter().filter_map(|v| v.as_str()).collect());
            required.sort_unstable();
            assert_eq!(fields, required, "`{name}`'s fields");
        }
        // A finish's `start`, which the code leaves out when it is none.
        let finish = serde_json::to_value(Kind::Finish {
            item: w(),
            outcome: w(),
            start: Some("E1".to_owned()),
            why: None,
            waits: None,
        })
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(finish["start"], "E1");
        assert!(kinds["finish"]["properties"].get("start").is_some());
        // A cleared's `why` (ticket 0017), left out for a clean merge.
        let cleared = serde_json::to_value(Kind::Cleared {
            a: w(),
            b: w(),
            why: Some(w()),
        })
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(cleared["why"], "w");
        assert!(kinds["cleared"]["properties"].get("why").is_some());
    }

    // Guard of ticket 0013: a writer git can't read keeps git's reason, so
    // a write reports it instead of "HEAD is detached".
    #[test]
    fn a_writer_git_cant_read_says_why_and_not_detached() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-writer-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        let writer = Writer::here(&dir);
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(writer.branch, None);
        for e in [writer.on_branch().err(), writer.readable().err()] {
            let e = e.unwrap_or_default();
            assert!(e.contains("not a git repository"), "{e}");
            assert!(!e.contains("detached"), "{e}");
        }
        // A detached HEAD that git read is still "detached".
        let detached = Writer::default();
        assert_eq!(detached.on_branch(), Err(git::DETACHED.to_owned()));
    }

    fn here(branch: &str) -> Writer {
        Writer {
            branch: Some(branch.to_owned()),
            head: None,
            unreadable: None,
        }
    }

    fn refused(holder: &str) -> Kind {
        Kind::Refused {
            resources: vec!["rules".to_owned()],
            holder_branch: holder.to_owned(),
            holder_item: Some("0001".to_owned()),
            refs: vec![],
        }
    }

    #[test]
    fn a_refusal_is_open_until_its_holder_releases_or_its_run_closes() {
        let store = temp("refusals");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let ok = |r: Result<Event, String>| r.unwrap_or_else(|e| panic!("{e}"));
        lock.start("0001", "w".to_owned(), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        lock.start("0002", "w".to_owned(), &here("b"))
            .unwrap_or_else(|e| panic!("{e}"));
        let by_a = ok(lock.append(refused("a"), &here("b")));
        let by_c = ok(lock.append(refused("c"), &here("b")));
        let open = |lock: &Locked<'_>| -> Vec<String> {
            let events = lock.events().unwrap_or_else(|e| panic!("{e}"));
            open_refusals(&events)
                .iter()
                .map(|e| e.id.clone())
                .collect()
        };
        assert_eq!(open(&lock), [by_a.id.clone(), by_c.id.clone()]);
        // A release of another holder closes nothing; of `c`, its refusal.
        let release = |holder: &str| Kind::Release {
            holder: holder.to_owned(),
            resources: vec!["rules".to_owned()],
            why: "released".to_owned(),
        };
        ok(lock.append(release("d"), &here("d")));
        ok(lock.append(release("c"), &here("c")));
        assert_eq!(open(&lock), std::slice::from_ref(&by_a.id));
        // A session of `a` ending keeps its run, and the refusal, open...
        ok(lock.finish(
            "0001",
            &Outcome::EndedUnfinished,
            None,
            &FinishBy::Here,
            &here("a"),
        ));
        assert_eq!(open(&lock), std::slice::from_ref(&by_a.id));
        // ...its landing closes them.
        ok(lock.finish(
            "0001",
            &Outcome::Landed,
            None,
            &FinishBy::Branch("a".to_owned()),
            &here("a"),
        ));
        assert_eq!(open(&lock), Vec::<String>::new());
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    // Ticket 0151: a refusal is over once each resource of it is shared
    // with the refused run, and a share once one of the two lets go.
    #[test]
    fn a_share_of_every_refused_resource_closes_the_refusal_until_a_release() {
        let store = temp("shares");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let write = |kind: Kind, branch: &str| {
            lock.append(kind, &here(branch))
                .unwrap_or_else(|e| panic!("{e}"));
        };
        let share = |resource: &str, with: &str| Kind::Share {
            resources: vec![resource.to_owned()],
            holder: "a".to_owned(),
            with: with.to_owned(),
            with_item: "2".to_owned(),
        };
        let events = || lock.events().unwrap_or_else(|e| panic!("{e}"));
        write(
            Kind::Refused {
                resources: vec!["x".to_owned(), "y".to_owned()],
                holder_branch: "a".to_owned(),
                holder_item: None,
                refs: vec![],
            },
            "b",
        );
        write(share("x", "b"), "a");
        write(share("y", "c"), "a");
        assert_eq!(open_refusals(&events()).len(), 1, "`y` is `c`'s");
        write(share("y", "b"), "a");
        assert_eq!(open_refusals(&events()).len(), 0);
        let shares = Shares::of(&events());
        assert!(shares.both("y", "b", "c") && shares.both("x", "b", "a"));
        assert!(!shares.both("x", "a", "c"));
        write(
            Kind::Release {
                holder: "b".to_owned(),
                resources: vec!["x".to_owned(), "y".to_owned()],
                why: "released".to_owned(),
            },
            "b",
        );
        let shares = Shares::of(&events());
        assert!(!shares.both("x", "a", "b") && !shares.both("y", "a", "b"));
        assert!(shares.both("y", "a", "c"));
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_start_twice_on_one_branch_and_item_is_one_event() {
        let store = temp("start-twice");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let (first, new) = lock
            .start("0001", "w".to_owned(), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(new);
        let (again, new) = lock
            .start("0001", "w".to_owned(), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(!new);
        assert_eq!(again.id, first.id);
        assert_eq!(lock.events().map(|e| e.len()), Ok(1));
        // Another branch may start it too: the cap counts that run.
        assert!(
            lock.start("0001", "w".to_owned(), &here("b"))
                .is_ok_and(|(_, new)| new)
        );
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_start_of_another_item_on_a_started_branch_is_refused() {
        let store = temp("start-other");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        lock.start("0001", "w".to_owned(), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        let err = lock
            .start("0002", "w".to_owned(), &here("a"))
            .err()
            .unwrap_or_else(|| panic!("not refused"));
        assert!(err.contains("open start of `0001` (E1)"), "{err}");
        assert!(
            err.lines()
                .last()
                .is_some_and(|l| l.contains("journal finish 0001")),
            "{err}"
        );
        assert!(
            lock.start("0001", "w".to_owned(), &Writer::default())
                .is_err()
        );
        // Once it is finished, the branch may start another.
        lock.finish(
            "0001",
            &Outcome::read("landed"),
            None,
            &FinishBy::Here,
            &here("a"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(lock.start("0002", "w".to_owned(), &here("a")).is_ok());
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_finish_closes_the_start_it_names_or_is_refused() {
        let store = temp("finish");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        lock.start("0001", "w".to_owned(), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        lock.start("0002", "w".to_owned(), &here("b"))
            .unwrap_or_else(|e| panic!("{e}"));
        let open = |lock: &Locked<'_>| -> Vec<String> {
            let events = lock.events().unwrap_or_else(|e| panic!("{e}"));
            open_starts(&events).iter().map(|e| e.id.clone()).collect()
        };
        let before = lock.events().map(|e| e.len());

        // From `main`, without a flag, or a mistyped item: refused, and
        // nothing is journaled.
        let err = lock
            .finish(
                "0001",
                &Outcome::read("landed"),
                None,
                &FinishBy::Here,
                &here("main"),
            )
            .err()
            .unwrap_or_else(|| panic!("not refused"));
        assert!(err.contains("on this branch, `main`"), "{err}");
        assert!(
            err.contains("E1 on `a` (`--branch a` or `--start E1`)"),
            "{err}"
        );
        let err = lock
            .finish(
                "0009",
                &Outcome::read("landed"),
                None,
                &FinishBy::Here,
                &here("a"),
            )
            .err()
            .unwrap_or_else(|| panic!("not refused"));
        assert!(err.contains("`0009` has no open start"), "{err}");
        for by in [
            FinishBy::Branch("b".to_owned()),
            FinishBy::Start("E2".to_owned()),
            FinishBy::Start("E9".to_owned()),
        ] {
            assert!(
                lock.finish("0001", &Outcome::read("landed"), None, &by, &here("main"))
                    .is_err(),
                "{by:?}"
            );
        }
        assert_eq!(lock.events().map(|e| e.len()), before);
        assert_eq!(open(&lock), ["E1", "E2"]);

        // With the flag, from `main`: it closes the start it names.
        let e = lock
            .finish(
                "0001",
                &Outcome::read("landed"),
                None,
                &FinishBy::Branch("a".to_owned()),
                &here("main"),
            )
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(e.branch.as_deref(), Some("main"));
        assert!(matches!(&e.kind, Kind::Finish { start: Some(s), .. } if s == "E1"));
        assert_eq!(open(&lock), ["E2"]);
        lock.finish(
            "0002",
            &Outcome::read("abandoned"),
            None,
            &FinishBy::Start("E2".to_owned()),
            &here("x"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(open(&lock), Vec::<String>::new());
        // A second finish closes nothing, so it is refused.
        assert!(
            lock.finish(
                "0002",
                &Outcome::read("landed"),
                None,
                &FinishBy::Here,
                &here("b")
            )
            .is_err()
        );
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_finish_closes_every_start_a_journal_from_before_0014_holds_for_its_run() {
        let store = temp("legacy");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        // What `journal start` wrote twice before ticket 0014.
        for _ in 0..2 {
            lock.append_any(start("0001"), &here("a"))
                .unwrap_or_else(|e| panic!("{e}"));
        }
        lock.append_any(start("0001"), &here("b"))
            .unwrap_or_else(|e| panic!("{e}"));
        let open = |lock: &Locked<'_>| -> Vec<String> {
            let events = lock.events().unwrap_or_else(|e| panic!("{e}"));
            open_starts(&events).iter().map(|e| e.id.clone()).collect()
        };
        // A resumed start returns the first; nothing is added.
        let (again, new) = lock
            .start("0001", "w".to_owned(), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((again.id.as_str(), new), ("E1", false));
        // One finish ends a's run, both its starts: no slot is left for the
        // planner, nor a start for the sweep to call `outcome-unknown`.
        lock.finish(
            "0001",
            &Outcome::read("landed"),
            None,
            &FinishBy::Here,
            &here("a"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(open(&lock), ["E3"]);
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_start_of_its_item_from_another_worktree_is_refused() {
        let store = temp("start-moved");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        lock.start("0001", "D:/w/old".to_owned(), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        let err = lock
            .start("0001", "D:/w/new".to_owned(), &here("a"))
            .err()
            .unwrap_or_else(|| panic!("not refused"));
        assert!(err.contains("(E1) is in worktree D:/w/old"), "{err}");
        assert!(
            err.lines()
                .last()
                .is_some_and(|l| l.contains("journal finish 0001")),
            "{err}"
        );
        assert_eq!(lock.events().map(|e| e.len()), Ok(1));
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_start_closed_as_outcome_unknown_takes_its_outcome_late_by_its_id() {
        let store = temp("late");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        lock.start("0001", "w".to_owned(), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        lock.append(
            Kind::OutcomeUnknown {
                item: "0001".to_owned(),
                start: "E1".to_owned(),
                why: "branch `a` is gone".to_owned(),
            },
            &here("main"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let err = lock
            .finish(
                "0001",
                &Outcome::read("landed"),
                None,
                &FinishBy::Branch("a".to_owned()),
                &here("main"),
            )
            .err()
            .unwrap_or_else(|| panic!("not refused"));
        assert!(
            err.contains("record how it ended with `--start E1`"),
            "{err}"
        );
        let e = lock
            .finish(
                "0001",
                &Outcome::read("landed"),
                None,
                &FinishBy::Start("E1".to_owned()),
                &here("main"),
            )
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(matches!(&e.kind, Kind::Finish { start: Some(s), .. } if s == "E1"));
        // Once it has its outcome, it takes no other.
        assert!(
            lock.finish(
                "0001",
                &Outcome::read("abandoned"),
                None,
                &FinishBy::Start("E1".to_owned()),
                &here("main")
            )
            .is_err()
        );
        // Nor does a start of another item, or one no sweep closed.
        assert!(
            lock.finish(
                "0002",
                &Outcome::read("landed"),
                None,
                &FinishBy::Start("E1".to_owned()),
                &here("main")
            )
            .is_err()
        );
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_swept_run_takes_one_late_outcome_whatever_its_starts_and_a_later_run_its_own() {
        let store = temp("late-run");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let sweep = |lock: &Locked<'_>, id: &str| {
            lock.append(
                Kind::OutcomeUnknown {
                    item: "0001".to_owned(),
                    start: id.to_owned(),
                    why: "branch `a` is gone".to_owned(),
                },
                &here("main"),
            )
            .unwrap_or_else(|e| panic!("{e}"));
        };
        let late = |lock: &Locked<'_>, id: &str| {
            lock.finish(
                "0001",
                &Outcome::read("landed"),
                None,
                &FinishBy::Start(id.to_owned()),
                &here("main"),
            )
        };
        // One run as two starts (before ticket 0014), both swept: one late
        // outcome through either id, then none through the other.
        for _ in 0..2 {
            lock.append_any(start("0001"), &here("a"))
                .unwrap_or_else(|e| panic!("{e}"));
        }
        sweep(&lock, "E1");
        sweep(&lock, "E2");
        assert!(late(&lock, "E1").is_ok());
        assert!(late(&lock, "E2").is_err());

        // A late outcome written before ticket 0014 names no start: it is
        // the run's, so none is taken after it.
        lock.append_any(start("0001"), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        sweep(&lock, "E6");
        lock.append_any(
            Kind::Finish {
                item: "0001".to_owned(),
                outcome: "landed".to_owned(),
                start: None,
                why: None,
                waits: None,
            },
            &here("main"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(late(&lock, "E6").is_err());

        // A later run of the same branch and item is its own.
        let (next, _) = lock
            .start("0001", "w".to_owned(), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        sweep(&lock, &next.id);
        assert!(late(&lock, &next.id).is_ok());
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_later_run_started_first_doesnt_let_an_earlier_run_take_two_late_outcomes() {
        let store = temp("late-later");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let sweep = |lock: &Locked<'_>, id: &str| {
            lock.append(
                Kind::OutcomeUnknown {
                    item: "0001".to_owned(),
                    start: id.to_owned(),
                    why: "worktree gone".to_owned(),
                },
                &here("main"),
            )
            .unwrap_or_else(|e| panic!("{e}"));
        };
        let late = |lock: &Locked<'_>, id: &str| {
            lock.finish(
                "0001",
                &Outcome::read("landed"),
                None,
                &FinishBy::Start(id.to_owned()),
                &here("main"),
            )
        };
        // One run as two starts (before ticket 0014), both swept.
        for _ in 0..2 {
            lock.append_any(start("0001"), &here("a"))
                .unwrap_or_else(|e| panic!("{e}"));
        }
        sweep(&lock, "E1");
        sweep(&lock, "E2");
        // The branch starts the item again before either late finish.
        let (next, _) = lock
            .start("0001", "w".to_owned(), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(next.id, "E5");
        assert!(late(&lock, "E1").is_ok());
        assert!(late(&lock, "E2").is_err());
        // The later run is still open, and keeps its own outcome.
        let events = lock.events().unwrap_or_else(|e| panic!("{e}"));
        let open: Vec<&str> = open_starts(&events).iter().map(|e| e.id.as_str()).collect();
        assert_eq!(open, ["E5"]);
        sweep(&lock, "E5");
        assert!(late(&lock, "E5").is_ok());
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_finish_through_a_partly_swept_runs_start_ends_all_of_it() {
        let store = temp("partly-swept");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        // One run as two starts (before ticket 0014); a sweep cut short
        // closed only E1.
        for _ in 0..2 {
            lock.append_any(start("0001"), &here("a"))
                .unwrap_or_else(|e| panic!("{e}"));
        }
        lock.append(
            Kind::OutcomeUnknown {
                item: "0001".to_owned(),
                start: "E1".to_owned(),
                why: "branch `a` is gone".to_owned(),
            },
            &here("main"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        lock.finish(
            "0001",
            &Outcome::read("landed"),
            None,
            &FinishBy::Start("E1".to_owned()),
            &here("main"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let events = lock.events().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(open_starts(&events).len(), 0, "{events:?}");
        assert!(
            lock.finish(
                "0001",
                &Outcome::read("abandoned"),
                None,
                &FinishBy::Start("E2".to_owned()),
                &here("main")
            )
            .is_err()
        );
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn another_branchs_finish_naming_no_start_leaves_a_swept_run_its_late_outcome() {
        let store = temp("other-branch");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        lock.append_any(start("0001"), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        lock.append_any(start("0001"), &here("b"))
            .unwrap_or_else(|e| panic!("{e}"));
        lock.append(
            Kind::OutcomeUnknown {
                item: "0001".to_owned(),
                start: "E1".to_owned(),
                why: "branch `a` is gone".to_owned(),
            },
            &here("main"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        // b finishes its own run the way it did before ticket 0014.
        let unlinked = Kind::Finish {
            item: "0001".to_owned(),
            outcome: "landed".to_owned(),
            start: None,
            why: None,
            waits: None,
        };
        lock.append_any(unlinked.clone(), &here("b"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(
            lock.finish(
                "0001",
                &Outcome::read("abandoned"),
                None,
                &FinishBy::Start("E1".to_owned()),
                &here("main")
            )
            .is_ok()
        );
        // One that closed no run can't be placed: it blocks a late one.
        lock.append_any(start("0002"), &here("c"))
            .unwrap_or_else(|e| panic!("{e}"));
        lock.append(
            Kind::OutcomeUnknown {
                item: "0002".to_owned(),
                start: "E6".to_owned(),
                why: "branch `c` is gone".to_owned(),
            },
            &here("main"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let unplaced = Kind::Finish {
            item: "0002".to_owned(),
            outcome: "landed".to_owned(),
            start: None,
            why: None,
            waits: None,
        };
        lock.append_any(unplaced, &here("main"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(
            lock.finish(
                "0002",
                &Outcome::read("landed"),
                None,
                &FinishBy::Start("E6".to_owned()),
                &here("main")
            )
            .is_err()
        );
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_conductors_old_finish_gives_its_runs_their_outcome_before_or_between_sweeps() {
        let sweep = |lock: &Locked<'_>, id: &str| {
            lock.append(
                Kind::OutcomeUnknown {
                    item: "0001".to_owned(),
                    start: id.to_owned(),
                    why: "branch `a` is gone".to_owned(),
                },
                &here("main"),
            )
            .unwrap_or_else(|e| panic!("{e}"));
        };
        let unlinked = || Kind::Finish {
            item: "0001".to_owned(),
            outcome: "landed".to_owned(),
            start: None,
            why: None,
            waits: None,
        };
        let late = |lock: &Locked<'_>, id: &str| {
            lock.finish(
                "0001",
                &Outcome::read("abandoned"),
                None,
                &FinishBy::Start(id.to_owned()),
                &here("main"),
            )
        };
        // Before the sweep: the conductor's finish from `main` (before
        // ticket 0014) closed nothing, and the sweep came after.
        let store = temp("old-before");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        lock.append_any(start("0001"), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        lock.append_any(unlinked(), &here("main"))
            .unwrap_or_else(|e| panic!("{e}"));
        sweep(&lock, "E1");
        let err = late(&lock, "E1")
            .err()
            .unwrap_or_else(|| panic!("not refused"));
        assert!(err.contains("journaled by E2"), "{err}");
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);

        // Between two sweeps of one run: both its starts honor it.
        let store = temp("old-between");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        for _ in 0..2 {
            lock.append_any(start("0001"), &here("a"))
                .unwrap_or_else(|e| panic!("{e}"));
        }
        sweep(&lock, "E1");
        lock.append_any(unlinked(), &here("main"))
            .unwrap_or_else(|e| panic!("{e}"));
        sweep(&lock, "E2");
        assert!(late(&lock, "E1").is_err());
        assert!(late(&lock, "E2").is_err());
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_finish_again_says_its_run_has_its_outcome() {
        let store = temp("finish-again");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        lock.start("0001", "w".to_owned(), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        lock.finish(
            "0001",
            &Outcome::read("landed"),
            None,
            &FinishBy::Here,
            &here("a"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let err = lock
            .finish(
                "0001",
                &Outcome::read("landed"),
                None,
                &FinishBy::Here,
                &here("a"),
            )
            .err()
            .unwrap_or_else(|| panic!("not refused"));
        assert!(
            err.contains("run of E1 has its outcome already, journaled by E2"),
            "{err}"
        );
        assert_eq!(lock.events().map(|e| e.len()), Ok(2));
        // With another branch's run of the item open, it names that one.
        lock.start("0001", "w".to_owned(), &here("b"))
            .unwrap_or_else(|e| panic!("{e}"));
        let err = lock
            .finish(
                "0001",
                &Outcome::read("landed"),
                None,
                &FinishBy::Here,
                &here("a"),
            )
            .err()
            .unwrap_or_else(|| panic!("not refused"));
        assert!(err.contains("journaled by E2"), "{err}");
        assert!(
            err.lines()
                .last()
                .is_some_and(|l| l.contains("E3 on `b` (`--branch b` or `--start E3`)")),
            "{err}"
        );
        assert_eq!(lock.events().map(|e| e.len()), Ok(3));
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_start_or_finish_is_never_appended_unchecked() {
        let store = temp("unchecked");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        assert!(lock.append(start("1"), &here("a")).is_err());
        let finish = Kind::Finish {
            item: "1".to_owned(),
            outcome: "landed".to_owned(),
            start: None,
            why: None,
            waits: None,
        };
        assert!(lock.append(finish, &here("a")).is_err());
        assert_eq!(lock.events().map(|e| e.len()), Ok(0));
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    /// Guard of ticket 0040: a line of a kind a newer build wrote is read,
    /// counted and passed over, never an error that stops every command.
    #[test]
    fn a_kind_this_build_doesnt_know_is_read_and_passed_over() {
        let store = temp("unknown-kind");
        let future =
            r#"{"v":1,"id":"E2","at":5,"branch":"a","head":null,"kind":"a-future-kind","x":[1,2]}"#;
        {
            let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
            lock.start("1", "w".to_owned(), &here("a"))
                .unwrap_or_else(|e| panic!("{e}"));
        }
        let path = store.dir.join(JOURNAL);
        let mut text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
        text.push_str(future);
        text.push('\n');
        fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));

        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let events = lock.events().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(events.len(), 2);
        assert_eq!(events[1].kind, Kind::Unknown);
        assert_eq!(events[1].id, "E2");
        // The next id counts past it, and the run it sits in still closes.
        let claim = lock
            .append(Kind::Claim { resources: vec![] }, &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(claim.id, "E3");
        assert_eq!(open_starts(&lock.events().unwrap_or_default()).len(), 1);
        let finish = lock
            .finish(
                "1",
                &Outcome::read("landed"),
                None,
                &FinishBy::Here,
                &here("a"),
            )
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(finish.id, "E4");
        assert_eq!(open_starts(&lock.events().unwrap_or_default()).len(), 0);
        // `journal` prints its line as it was written.
        assert_eq!(store.lines().map(|l| l[1].clone()), Ok(future.to_owned()));
        // Never written by this build.
        assert!(lock.append(Kind::Unknown, &here("a")).is_err());
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_line_of_another_version_is_refused_by_name() {
        let store = temp("other-version");
        let line =
            r#"{"v":2,"id":"E1","at":5,"branch":null,"head":null,"kind":"claim","resources":[]}"#;
        fs::write(store.dir.join(JOURNAL), format!("{line}\n")).unwrap_or_else(|e| panic!("{e}"));
        let e = match store.events() {
            Ok(events) => panic!("read: {events:?}"),
            Err(e) => e,
        };
        assert!(
            e.contains("line 1 is version 2, which this program doesn't read (only 1)"),
            "{e}"
        );
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn every_listed_outcome_parses_and_the_refusal_names_its_parts() {
        let words = Outcome::words();
        assert_eq!(words.len(), 12, "{words:?}");
        for word in &words {
            let outcome = Outcome::parse(word).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(&outcome.word(), word);
            let part = word.split_once(':').map_or(word.as_str(), |(_, c)| c);
            assert!(Outcome::WORDS.contains(part), "{word}: {}", Outcome::WORDS);
        }
    }

    #[test]
    fn the_outcome_set_is_closed_and_an_older_word_reads_as_other() {
        for word in [
            "landed",
            "abandoned",
            "capped:tool-calls",
            "capped:bytes",
            "capped:context",
            "capped:time",
            "errored:api",
            "errored:usage-limit",
            "errored:harness-crash",
            "errored:model-mismatch",
            "errored:tool",
            "ended-unfinished",
        ] {
            assert!(Outcome::words().iter().any(|w| w == word), "{word}");
            let outcome = Outcome::parse(word).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(outcome.word(), word);
            assert_eq!(
                outcome.closes(),
                matches!(word, "landed" | "abandoned"),
                "{word}"
            );
        }
        for bad in ["failed", "capped", "capped:moon", "errored:", "done"] {
            let err = Outcome::parse(bad).err().unwrap_or_default();
            assert!(err.contains("landed, abandoned, capped:<cap>"), "{err}");
            // A reader takes it as `other`, never as a failure, and it
            // closes the run as it did when written.
            assert_eq!(Outcome::read(bad), Outcome::Other(bad.to_owned()));
            assert!(Outcome::read(bad).closes());
        }
    }

    #[test]
    fn a_session_end_keeps_the_start_open_and_the_successor_resumes_in_it() {
        let store = temp("session-end");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let (first, _) = lock
            .start("0001", "D:/w/a".to_owned(), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        let open = |lock: &Locked<'_>| -> Vec<String> {
            let events = lock.events().unwrap_or_else(|e| panic!("{e}"));
            open_starts(&events).iter().map(|e| e.id.clone()).collect()
        };
        for word in ["errored:api", "capped:context", "ended-unfinished"] {
            let e = lock
                .finish(
                    "0001",
                    &Outcome::parse(word).unwrap_or_else(|e| panic!("{e}")),
                    Some("the session ended"),
                    &FinishBy::Branch("a".to_owned()),
                    &here("main"),
                )
                .unwrap_or_else(|e| panic!("{e}"));
            assert!(
                matches!(&e.kind, Kind::Finish { outcome, why: Some(_), .. } if outcome == word)
            );
            assert_eq!(open(&lock), std::slice::from_ref(&first.id), "{word}");
        }
        // The successor resumes in the same start: nothing new is taken.
        let (again, new) = lock
            .start("0001", "D:/w/a".to_owned(), &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((again.id.as_str(), new), (first.id.as_str(), false));
        lock.finish("0001", &Outcome::Landed, None, &FinishBy::Here, &here("a"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(open(&lock), Vec::<String>::new());
        // A session end of a run that is over is refused.
        assert!(
            lock.finish(
                "0001",
                &Outcome::EndedUnfinished,
                None,
                &FinishBy::Start(first.id.clone()),
                &here("main"),
            )
            .is_err()
        );
        // A why over the limit is refused, naming it and its size.
        lock.start("0002", "w".to_owned(), &here("b"))
            .unwrap_or_else(|e| panic!("{e}"));
        let long = "x".repeat(WHY_BYTES + 1);
        let err = lock
            .finish(
                "0002",
                &Outcome::Abandoned,
                Some(&long),
                &FinishBy::Here,
                &here("b"),
            )
            .err()
            .unwrap_or_default();
        assert!(err.contains("2048") && err.contains("2049"), "{err}");
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }

    #[test]
    fn a_sub_agents_branch_starts_only_under_its_parents_open_run() {
        let store = temp("parent");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let child = StartWith {
            parent: Some("a".to_owned()),
            ..StartWith::default()
        };
        assert!(
            lock.start_with("0001", "w2".to_owned(), &child, &here("a-sub"))
                .is_err()
        );
        lock.start_with(
            "0001",
            "w".to_owned(),
            &StartWith {
                session: Some("task-7".to_owned()),
                ..StartWith::default()
            },
            &here("a"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let (e, new) = lock
            .start_with("0001", "w2".to_owned(), &child, &here("a-sub"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(new);
        assert!(matches!(&e.kind, Kind::Start { parent: Some(p), .. } if p == "a"));
        let events = lock.events().unwrap_or_else(|e| panic!("{e}"));
        assert!(matches!(&events[0].kind, Kind::Start { session: Some(s), .. } if s == "task-7"));
        drop(lock);
        let _ = fs::remove_dir_all(&store.dir);
    }
}
