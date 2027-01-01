//! `shuyi-crew watch`: merges every pair of live branches, and each with
//! the base, in memory (`git merge-tree --write-tree`), and journals a
//! conflict when a pair starts to conflict, or conflicts on other paths,
//! and `cleared` when it merges cleanly again. What the journal last said
//! of a pair (its paths, and which are mechanical, ticket 0019) is its
//! state, so a pair that keeps conflicting is one event, across passes
//! and across watchers. With `--fetch`, each live branch is merged with
//! other clones' runs too ([`crate::others`], ticket 0020). Each pass
//! also reads each run's worktree, and journals an `overlap` when two
//! runs change one resource before either commits (`overlap`, ticket
//! 0126). A pass holds the store's lock to read the runs and again to
//! write its events, never while git merges (ticket 0127). Its git
//! processes grow with the runs, never with their pairs (ticket 0264): one
//! reads every ref, one merges every pair, and what two commits gave is
//! kept for the next pass and the next watcher (`kept`).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::claim::{runs, sweep_with};
use crate::git::{self, Refs};
use crate::others::{self, Remote};
use crate::run::ProjectCommand;
use crate::store::{
    Event, Kind, Locked, Store, Writer, landed_branches, open_starts, parent_holder,
};
use shuyi_crew::deadline;

pub mod aside;
mod kept;
mod overlap;
pub mod question;

use kept::Kept;

/// The kinds the conduct skill's journal-event table acts on (ticket
/// 3708): `watch --until-event` ends on one of them, where it holds
/// something for the conductor ([`question`]). A worker's own
/// progress wakes nobody (ticket 0122): its `report`, its landing's steps
/// (a failed one is its to fix; a session that ends on it writes the
/// `finish` that wakes), a `land-queued`, a non-blocking `problem`
/// ([`after`]), an `ask` or `answered`, a peer's message.
#[cfg(test)]
pub const ACTS_ON: [&str; 18] = [
    // The course's open pull requests answered for (ticket 0185); one with
    // no line in it is the watcher's own note ([`after`]).
    "pull-requests",
    // The host closed an item's pull request unmerged (ticket 0134).
    "pull-request-closed",
    // One conflicts, a check of it failed, or all have finished (ticket
    // 0255).
    "pull-request-changed",
    // One with no item merged or closed (ticket 0256); one that `pr --drop`
    // took off wakes nobody ([`after`]).
    "pull-request-dropped",
    "conflict",
    "cleared",
    // Two runs on one resource before a commit (ticket 0126); its
    // clearing needs nothing of the conductor, so it wakes none.
    "overlap",
    "finish",
    // An item landed that a run waits on (ticket 3752): the waiter is
    // woken. One nobody waits on wakes nobody ([`after`]).
    "landed",
    // A sign-off item's change is shown to the user, or can't be
    // (ticket 0166): one that waits or was taken down wakes nobody.
    "preview",
    "outcome-unknown",
    "problem",
    "resolved",
    // A worker declined the user's scope change (ticket 0158): it becomes
    // a ticket of its own.
    "scope-declined",
    "rework",
    "refused",
    // A detached landing's own finish (ticket 0142): its conductor acts
    // on it as on a `land` that returned. A `denied` wakes nobody: its
    // worker goes on, or reports a problem, which does.
    "detached-finish",
    // The conductor's own compaction, only when something it owed came due
    // with it (ticket 0136, [`after`]): no other compaction wakes.
    "compacted",
];

/// Every other kind: it needs nothing of the conductor. One in neither
/// list, a newer Shuyi Crew's say, is told all the same (ticket 0263).
pub const QUIET: [&str; 55] = [
    "intent",
    "reply",
    "waits",
    "woke",
    "choice",
    "agree",
    "note",
    "start",
    "claim",
    "release",
    "share",
    "overlap-cleared",
    "land-lock",
    "land-queued",
    "land-released",
    "land-step",
    "merge-held",
    "merge-done",
    "merge-refused",
    "merge-unknown",
    "floor",
    "push-main",
    "charter-read",
    "ack",
    "report",
    "session",
    "ask",
    "adopted",
    "answered",
    "paused",
    "resumed",
    "owed",
    "owed-kept",
    "owed-dropped",
    "own-session",
    "denied",
    "scope-amended",
    "scope-accepted",
    "fix",
    "detached-start",
    "pull-request-added",
    "watching",
    "usage",
    "course",
    "groups",
    "course-ended",
    "course-added",
    "course-grown",
    "course-ordered",
    "mode",
    "sign-off",
    "retry",
    "failed-cleared",
    "done-refused",
    // Kept from the conductor's chat as it needs nothing (ticket 0262).
    "notice-held",
];

/// The events after `E<after>` of a kind not in [`QUIET`], whoever wrote
/// them: this watcher, a `watch --once` of the user's or another
/// session's, or a run. The state is read from the journal, never waited
/// for as an edge. A pair's event (`conflict`, `cleared`, `overlap`)
/// counts only where one side is [`ours`] (ticket 0121): the rest are
/// journaled and wake nobody.
pub fn after(events: &[Event], after: u64) -> Vec<&Event> {
    let ours = ours(events);
    events
        .iter()
        .filter(|e| {
            e.id.trim_start_matches('E')
                .parse::<u64>()
                .is_ok_and(|n| n > after)
        })
        .filter(|e| match &e.kind {
            Kind::Conflict { a, b, .. }
            | Kind::Cleared { a, b, .. }
            | Kind::Overlap { a, b, .. } => ours.contains(a.as_str()) || ours.contains(b.as_str()),
            // A problem that holds nothing is noted for the end report,
            // from the journal: it needs nothing of the conductor now.
            Kind::Problem { blocking, .. } => *blocking,
            Kind::PullRequests { prs, .. } => !prs.is_empty(),
            Kind::PullRequestDropped { ended, .. } => ended.is_some(),
            Kind::Compacted { .. } => crate::owed::comes_due_at(events, e),
            Kind::Preview { action, .. } => {
                matches!(action.as_str(), "loaded" | "conflict" | "none")
            }
            Kind::Landed { to, .. } => to.iter().any(|r| r.reason != crate::landed::SHARES),
            _ => true,
        })
        .filter(|e| !QUIET.contains(&kind_of(e).as_str()))
        .collect()
}

/// Whether `e` is only about pull requests with no item (ticket 0256),
/// which no step has anything to do for.
pub fn has_no_item(e: &Event) -> bool {
    match &e.kind {
        Kind::PullRequestDropped { .. } => true,
        Kind::PullRequestChanged { item, .. } => item.starts_with('#'),
        Kind::PullRequests { prs, .. } => prs.iter().all(|pr| pr.item.starts_with('#')),
        _ => false,
    }
}

/// The branches whose conflicts are the conductor's (ticket 0121): the
/// runs of the course in force, each branch a start of one of its items
/// was on, or, with no course, every branch a run of this clone has held.
/// Another session's run, or two other clones' branches, is no side of
/// it.
fn ours(events: &[Event]) -> BTreeSet<&str> {
    let Some(course) = crate::course::now(events) else {
        return ran(events);
    };
    events
        .iter()
        .filter(|e| matches!(&e.kind, Kind::Start { item, .. } if course.items.contains(item)))
        .filter_map(|e| e.branch.as_deref())
        .collect()
}

/// The most events `--until-event` prints a line each (ticket 0121): past
/// it, a count per kind, so a first pass after a long gap doesn't fill
/// the conductor's context.
pub const WAKE_LINES: usize = 40;

/// What `--until-event` prints of `events`, the ones [`after`] gave: a
/// line each, or, past [`WAKE_LINES`], one line counting each kind,
/// naming the first and the last id and where to read them.
pub fn wake_lines(events: &[&Event]) -> Result<Vec<String>, String> {
    if events.len() <= WAKE_LINES {
        return events
            .iter()
            .map(|e| serde_json::to_string(e).map_err(|e| e.to_string()))
            .collect();
    }
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    for e in events {
        let kind = serde_json::to_value(&e.kind)
            .ok()
            .and_then(|v| v["kind"].as_str().map(str::to_owned))
            .unwrap_or_default();
        *counts.entry(kind).or_default() += 1;
    }
    let counts: Vec<String> = counts.iter().map(|(k, n)| format!("{k} {n}")).collect();
    let (first, last) = (
        events.first().map_or("", |e| e.id.as_str()),
        events.last().map_or("", |e| e.id.as_str()),
    );
    let mut lines = vec![format!(
        "{} events from {first} to {last}, more than {WAKE_LINES} to print: {}; each is in \
         `shuyi-crew journal`",
        events.len(),
        counts.join(", ")
    )];
    // What the conductor owes the user at once is never a count.
    lines.extend(pull_requests(events));
    Ok(lines)
}

/// The course's open pull requests as `events` leave them (ticket 0185):
/// what merged or closed, then each one's last line.
fn pull_requests(events: &[&Event]) -> Vec<String> {
    let (mut ended, mut moved) = (Vec::new(), false);
    let mut last: Vec<crate::store::PrLine> = Vec::new();
    for e in events {
        if let Kind::PullRequestDropped { number, .. } = &e.kind {
            last.retain(|l| l.item != format!("#{number}"));
        }
        if let Kind::PullRequests {
            ended: more,
            moved: again,
            prs,
            ..
        } = &e.kind
        {
            ended.extend(more.iter().cloned());
            moved |= again;
            // A merge's or a close's lines are every one still open: one
            // said before and not among them is the one that ended.
            if *again || !more.is_empty() {
                last.clear();
            }
            for pr in prs {
                last.retain(|l| l.key() != pr.key());
                last.push(pr.clone());
            }
        }
    }
    let mut lines: Vec<String> = crate::ready::head(&ended, moved).into_iter().collect();
    lines.extend(crate::ready::prose(&last));
    lines
}

/// What `--until-event --prose` prints of `events` (ticket 0122), the
/// ones [`after`] gave: a line of prose each, then the next `--after`; past
/// the prose bound, a count per kind. No JSON, and no line a journal
/// record's (`E<n>` first).
#[cfg(test)]
pub fn wake_prose(events: &[&Event]) -> Vec<String> {
    let next = next_watcher(events);
    wake_prose_in(events, &BTreeSet::new(), crate::prose::limit(), next)
}

/// The line a watcher that woke the conductor ends its events on: where
/// the next one starts.
pub fn next_watcher(events: &[&Event]) -> String {
    let last = events.last().map_or("", |e| e.id.as_str());
    format!("Handled through {last}: the next watcher is `--after {last}`.")
}

/// [`wake_prose`] within `bytes`: what the bound leaves beside the step's
/// prose printed after it. `next`, the line on where the next look starts,
/// is always kept; an event whose id is in `told` the step says itself.
pub fn wake_prose_in(
    events: &[&Event],
    told: &BTreeSet<String>,
    bytes: usize,
    next: String,
) -> Vec<String> {
    // The pull requests' lines have a bound of their own (ticket 0185).
    let prs = pull_requests(events);
    let events: Vec<&&Event> = events
        .iter()
        .filter(|e| !matches!(e.kind, Kind::PullRequests { .. }) && !told.contains(&e.id))
        .filter(|e| !is_ready(events, e))
        .collect();
    let lines: Vec<String> = events.iter().map(|e| said(e)).collect();
    let left = bytes.saturating_sub(next.len() + 1);
    let mut said = crate::prose::bounded_in(lines, left, || {
        let mut counts: BTreeMap<String, usize> = BTreeMap::new();
        for e in &events {
            *counts.entry(kind_of(e)).or_default() += 1;
        }
        vec![format!(
            "{} events woke you ({}), too many to print here: each is in \
             `shuyi-crew journal`, and `shuyi-crew status --pane` says where each run is.",
            events.len(),
            crate::prose::counted(&counts)
        )]
    });
    said.extend(prs);
    said.push(next);
    said
}

/// What an end prints of what `holds` has (ticket 0263), in prose, within
/// `bytes`: the events that woke the conductor, the line that counts what
/// was passed over since `E<n>` and, where they fit, a line for each, then
/// `next`.
pub fn end_prose_in(
    holds: &question::Holds<'_>,
    told: &BTreeSet<String>,
    bytes: usize,
    n: u64,
    next: String,
) -> Vec<String> {
    let Some(count) = holds.passed_over(n) else {
        return wake_prose_in(&holds.wakes, told, bytes, next);
    };
    let left = bytes.saturating_sub(count.len() + 1);
    let mut lines = wake_prose_in(&holds.wakes, told, left, next);
    let next = lines.pop();
    let prs = pull_requests(&holds.passed);
    let passed: Vec<String> = holds
        .passed
        .iter()
        .filter(|e| !matches!(e.kind, Kind::PullRequests { .. }))
        .map(|e| said(e))
        .chain(prs)
        .filter(|line| !lines.contains(line))
        .collect();
    let used: usize = lines.iter().chain(&next).map(|l| l.len() + 1).sum();
    lines.push(count);
    // Counted already: past the bound the count is all.
    if crate::prose::fits(&passed, left.saturating_sub(used)) {
        lines.extend(passed);
    }
    lines.extend(next);
    lines
}

/// [`end_prose_in`] as journal lines: the events that woke the conductor
/// but those in `told`, the count, then the events passed over.
pub fn end_lines(
    holds: &question::Holds<'_>,
    told: &BTreeSet<String>,
    n: u64,
) -> Result<Vec<String>, String> {
    let rest: Vec<&Event> = holds
        .wakes
        .iter()
        .copied()
        .filter(|e| !told.contains(&e.id))
        .collect();
    let mut lines = wake_lines(&rest)?;
    if let Some(count) = holds.passed_over(n) {
        lines.push(count);
        if holds.passed.len() <= WAKE_LINES {
            lines.extend(wake_lines(&holds.passed)?);
        }
    }
    Ok(lines)
}

/// Whether `e` says that an item's checks have all finished, where `events`
/// has its verdict, `ready`: that line says it all.
fn is_ready(events: &[&Event], e: &Event) -> bool {
    let Kind::PullRequestChanged { item, change, .. } = &e.kind else {
        return false;
    };
    change == "checks-finished"
        && events.iter().any(|e| {
            matches!(&e.kind, Kind::PullRequests { prs, .. }
                if prs.iter().any(|p| p.item == *item && p.verdict == crate::ready::READY))
        })
}

/// An event's kind word.
fn kind_of(e: &Event) -> String {
    serde_json::to_value(&e.kind)
        .ok()
        .and_then(|v| v["kind"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// A preview for the user's sign-off, as a line of prose (ticket 0166).
fn preview_said(e: &Kind) -> String {
    let Kind::Preview {
        item,
        action,
        url,
        why,
        ..
    } = e
    else {
        return String::new();
    };
    match (action.as_str(), url) {
        ("loaded", None) => format!(
            "{item}'s change is in the studio pane: tell the user \"Needs you: <its title>\", one \
             line and no list to check."
        ),
        ("loaded", Some(url)) => format!(
            "{item}'s change is at {url}: tell the user \"Needs you: <its title>\" with that link, \
             one line and no list to check."
        ),
        _ => format!(
            "{item}'s change couldn't be shown to the user: {}.",
            crate::prose::short(why.as_deref().unwrap_or("no reason was given"), 200)
        ),
    }
}

/// What `said` says of a `pull-request-changed` event, or of a pull request
/// with no item that ended.
fn changed(kind: &Kind) -> String {
    use crate::prose::short;
    if let Kind::PullRequestDropped {
        number,
        title,
        ended,
    } = kind
    {
        let how = match ended.as_deref() {
            Some("merged") => "merged",
            Some(_) => "was closed unmerged",
            None => "was dropped",
        };
        return format!("#{number} {} {how}.", short(title, crate::ready::TITLE));
    }
    let Kind::PullRequestChanged {
        item,
        title,
        pr,
        change,
        what,
        ..
    } = kind
    else {
        return String::new();
    };
    let what = short(what, 200);
    let of = match title {
        Some(title) => format!("{item} {}", short(title, crate::ready::TITLE)),
        None => format!("{item}'s pull request {}", short(pr, 150)),
    };
    match change.as_str() {
        "conflict" => format!("{of} conflicts with `{what}`."),
        "check-failed" => format!("A check failed on {of}: {what}."),
        _ => format!("Every check has finished on {of}: {what}."),
    }
}

/// What `said` says of an event it has no words for.
fn other(e: &Event) -> String {
    if e.kind == Kind::Unknown {
        return "An event this Shuyi Crew is too old to know: `shuyi-crew journal` has it."
            .to_owned();
    }
    format!("A {} event.", kind_of(e))
}

/// One event the conductor acts on, as a line of prose.
fn said(e: &Event) -> String {
    use crate::prose::short;
    let list = |paths: &[String]| short(&paths.join(", "), 200);
    match &e.kind {
        Kind::Conflict {
            a,
            b,
            paths,
            mechanical,
            ..
        } => {
            let only = if !paths.is_empty() && paths.iter().all(|p| mechanical.contains(p)) {
                ", every one mechanical"
            } else {
                ""
            };
            format!("A conflict: `{a}` and `{b}` on {}{only}.", list(paths))
        }
        Kind::Cleared { a, b, why } => match why {
            Some(why) => format!("Cleared: `{a}` and `{b}`: {}.", short(why, 200)),
            None => format!("Cleared: `{a}` and `{b}` merge again."),
        },
        Kind::Overlap {
            a,
            b,
            resources,
            uncommitted,
            ..
        } => {
            let still = if uncommitted.is_empty() {
                String::new()
            } else {
                format!(" ({} not committed yet)", list(uncommitted))
            };
            format!(
                "An overlap: `{a}` and `{b}` both change {}{still}.",
                list(resources)
            )
        }
        Kind::Finish {
            item, outcome, why, ..
        } => match why {
            Some(why) => format!("{item}'s session ended {outcome}: {}.", short(why, 200)),
            None => format!("{item}'s session ended {outcome}."),
        },
        Kind::PullRequestClosed { item, pr, .. } => format!(
            "{item}'s pull request{} was closed unmerged: whether to reopen it, work on it again \
             or drop the item is to be settled.",
            pr.as_ref()
                .map_or_else(String::new, |pr| format!(" {}", short(pr, 150)))
        ),
        kind @ (Kind::PullRequestChanged { .. } | Kind::PullRequestDropped { .. }) => changed(kind),
        Kind::Landed { item, pr, .. } => format!(
            "{item} landed{}, and a run waits on it: `shuyi-crew woke` says whom to wake.",
            pr.as_ref()
                .map_or_else(String::new, |pr| format!(" ({pr})"))
        ),
        Kind::Preview { .. } => preview_said(&e.kind),
        Kind::OutcomeUnknown { item, why, .. } => {
            format!(
                "{item}'s worker is gone without a finish: {}.",
                short(why, 200)
            )
        }
        Kind::Problem {
            item, class, what, ..
        } => format!(
            "A blocking {class} problem on {item}: {}.",
            short(what, 200)
        ),
        Kind::Resolved { item, .. } => format!("{item}'s problem is resolved."),
        Kind::ScopeDeclined {
            item,
            amendment,
            reason,
            why,
        } => format!(
            "{item}'s worker declined the user's change {amendment} ({reason}): {}. It needs a \
             ticket of its own.",
            short(why, 200)
        ),
        Kind::Compacted { .. } => {
            "This chat was compacted, and what it owes after that is due.".to_owned()
        }
        Kind::Rework { item, caused_by } => {
            format!("{item} is to be redone, because of {caused_by}.")
        }
        Kind::Refused {
            resources,
            holder_branch,
            holder_item,
            ..
        } => format!(
            "A claim of `{}` was refused on {}, held by {}.",
            e.branch.as_deref().unwrap_or("a run"),
            list(resources),
            holder_item.as_deref().unwrap_or(holder_branch)
        ),
        _ => other(e),
    }
}

/// One pass: lets go of runs that are gone (the sweep takes the store's
/// lock itself, and deletes their refs on `origin` without it, ticket
/// 0059), reads the live runs under the lock, and lets it go. Without it,
/// it reads the runs' worktrees and merges each pair of the live branches,
/// and each with `base` when it exists. Under the lock again, it reads the
/// runs anew, clears the pairs of a branch that is no longer a live run,
/// and journals what it found of the runs that are still the ones it read
/// (ticket 0127). A conflicting path is marked mechanical when
/// [`mechanical`] says so, the project's `resources` command (`resources`,
/// its line) read for it. Returns the events it wrote and its notes.
///
/// `remote` is what `--fetch` found of other clones' runs (ticket 0020):
/// each live branch is merged with each, named `origin/<branch>`, but a
/// branch that is, or was, a run of this clone, which is this clone's own
/// work pushed. A pair with one that `remote` knows is gone is cleared,
/// with why [`others::GONE`]; without `remote` (no `--fetch`, or a fetch
/// that failed) no pair with one is merged or cleared.
///
/// Only the store's errors end it (ticket 0017): a pair git can't merge
/// is a note naming it and git's reason, and the other pairs are still
/// merged, so a long-running watcher never stops on one bad pair.
pub fn pass(
    store: &Store,
    root: &Path,
    writer: &Writer,
    base: &str,
    resources: Option<&str>,
    remote: Option<&Remote>,
) -> Result<(Vec<Event>, Vec<String>), String> {
    // Read once, first: a branch made since is asked for on its own, and one
    // that moved since is merged as it was, and again at the next pass.
    let refs = Refs::read(root);
    let mut notes = sweep_with(store, root, writer, &refs)?;
    let base_commit = refs.commit(root, base).ok();
    let has_base = base_commit.is_some();
    let mut kept = Kept::read(store, root);
    let then = Runs::read(&store.lock()?)?;
    let changes = overlap::read_all(
        root,
        &then.live,
        base_commit.as_deref(),
        resources,
        &mut kept,
        &mut notes,
    );
    // A sub-agent's branch and its parent are one run (ticket 3708): their
    // pair isn't watched.
    let branches: Vec<&String> = then.live.keys().collect();
    let mut pairs = Vec::new();
    for (i, a) in branches.iter().enumerate() {
        pairs.extend(
            branches[i + 1..]
                .iter()
                .filter(|b| !then.same(a, b))
                .map(|b| ((*a).clone(), (*b).clone())),
        );
    }
    if has_base {
        pairs.extend(branches.iter().map(|a| ((*a).clone(), base.to_owned())));
    } else {
        notes.push(format!(
            "no `{base}` here: the branches are merged with each other only"
        ));
    }

    // Other clones' runs: each live branch with each, but this clone's own
    // branches, whose claim refs and pull requests are on `origin` too.
    let mut prs = BTreeMap::new();
    for (branch, pr) in remote.map(|r| &r.runs).into_iter().flatten() {
        let side = format!("{}{branch}", others::SIDE);
        if then.own(branch) || side == base {
            continue;
        }
        pairs.extend(branches.iter().map(|a| ((*a).clone(), side.clone())));
        if let Some(pr) = pr {
            prs.insert(side, pr.clone());
        }
    }
    let marking = Marking {
        base: has_base.then_some(base),
        resources,
    };
    let (merges, merge_notes) = merge(root, &refs, &mut kept, pairs, &marking);
    notes.extend(merge_notes);
    if let Err(e) = kept.save(store) {
        notes.push(format!(
            "warning: this pass's merges aren't kept, so the next one makes them again: {e}"
        ));
    }

    // Under the lock again: what was read above may be stale by now, so
    // the runs are read anew, and each pair's last state with them.
    let held = store.lock()?;
    // What a pass that was stopped read says nothing sure (ticket 0291).
    if deadline::is_cut() {
        return Ok((Vec::new(), notes));
    }
    let _whole = deadline::alone();
    let lock = &held;
    // Who writes too: the merges, the project's `resources` command and the
    // wait for the lock took time, and `HEAD` may have moved (ticket 0196).
    let writer = &Writer::here(root);
    let now = Runs::read(lock)?;
    // A run that ended by `finish` or `release`, not by the sweep, leaves
    // its pairs too: nothing merges them again. So does another clone's
    // run that is gone (ticket 0020), but for a pair another pass, whose
    // fetch may be newer, journaled since.
    let mut written = clear_since(lock, writer, then.seen, |side, moved| {
        if now.ran.contains(side) && !now.live.contains_key(side) && side != base {
            return Some(format!("`{side}` is no longer a live run"));
        }
        let branch = side.strip_prefix(others::SIDE)?;
        let remote = remote?;
        (side != base && (now.own(branch) || (!moved && remote.gone(branch))))
            .then(|| others::GONE.to_owned())
    })?;
    let still = now.still(&then);
    let stands = |side: &str| {
        side == base
            || still.contains(side)
            || (!then.live.contains_key(side)
                && side
                    .strip_prefix(others::SIDE)
                    .is_some_and(|branch| !now.own(branch)))
    };
    let merges = merges
        .into_iter()
        .filter(|m| stands(&m.a) && stands(&m.b) && !now.same(&m.a, &m.b))
        .collect();
    written.extend(journal(lock, writer, merges, &prs, then.seen)?);
    let changes = changes
        .into_iter()
        .filter(|(branch, _)| still.contains(branch))
        .collect();
    let live: BTreeSet<String> = now.live.keys().cloned().collect();
    written.extend(overlap::journal(
        lock,
        writer,
        &changes,
        &live,
        then.seen,
        |a, b| now.same(a, b),
    )?);
    Ok((written, notes))
}

/// The runs as the store's lock reads them at one moment.
struct Runs {
    /// The runs a pass pairs ([`watched`]), each branch with its worktree.
    live: BTreeMap<String, String>,
    /// Each live sub-agent's branch, with its parent's ([`parent_holder`]).
    parents: BTreeMap<String, String>,
    /// The branches a run has held ([`ran`]).
    ran: BTreeSet<String>,
    /// Each branch with an open start, and its last one's event number.
    started: BTreeMap<String, u64>,
    /// The journal's last event number.
    seen: u64,
}

impl Runs {
    fn read(lock: &Locked<'_>) -> Result<Self, String> {
        let events = lock.events()?;
        let live = watched(lock)?;
        let parents = live
            .keys()
            .filter_map(|b| Some((b.clone(), parent_holder(&events, b)?.0)))
            .collect();
        let mut started = BTreeMap::new();
        for s in open_starts(&events) {
            if let Some(branch) = &s.branch {
                let n: &mut u64 = started.entry(branch.clone()).or_default();
                *n = (*n).max(overlap::number(s));
            }
        }
        Ok(Self {
            live,
            parents,
            ran: ran(&events).into_iter().map(str::to_owned).collect(),
            started,
            seen: events.last().map_or(0, overlap::number),
        })
    }

    /// Whether `a` and `b` are one run: a sub-agent's branch and its
    /// parent, or two of one parent.
    fn same(&self, a: &str, b: &str) -> bool {
        let holder = |s: &str| self.parents.get(s).map_or(s.to_owned(), Clone::clone);
        holder(a) == holder(b)
    }

    /// Whether `branch` is, or was, a run of this clone.
    fn own(&self, branch: &str) -> bool {
        self.ran.contains(branch) || self.live.contains_key(branch)
    }

    /// The live runs that are the ones `then` read, on the same open
    /// start: not one that ended since (its branch is still live while it
    /// keeps a claim), nor a new one started since on its branch, of which
    /// `then`'s readings say nothing.
    fn still(&self, then: &Self) -> BTreeSet<String> {
        self.live
            .keys()
            .filter(|b| then.live.contains_key(*b))
            .filter(|b| self.started.get(*b) == then.started.get(*b))
            .cloned()
            .collect()
    }
}

/// The live runs a pass pairs, each branch with its worktree: every run but
/// one that landed and only kept its claims (ticket 0183), whose work is on
/// the base. Its claims still hold their resources.
fn watched(lock: &Locked<'_>) -> Result<BTreeMap<String, String>, String> {
    let landed = landed_branches(&lock.events()?);
    let mut runs = runs(lock)?;
    runs.retain(|branch, _| !landed.contains(branch));
    Ok(runs)
}

/// What marks a conflicting path mechanical: the base, when it exists
/// (a pair with it is a branch and the base; each run's range starts at
/// its fork with it), and the project's `resources` command's line.
#[derive(Debug, Clone, Copy)]
struct Marking<'a> {
    base: Option<&'a str>,
    resources: Option<&'a str>,
}

/// How a pair merges: its state, or `None` when it merges cleanly.
#[derive(Debug)]
struct Merge {
    a: String,
    b: String,
    state: Option<State>,
}

/// Merges each of `pairs`, without the store's lock: a merge can be slow
/// (ticket 0127). A pair whose two commits `kept` knows isn't merged again,
/// and the others all go to one git ([`merge_commits`], ticket 0264). A
/// pair git can't merge (a branch deleted since the runs were read, a ref
/// git can't read) is a note and left out, its state kept.
fn merge(
    root: &Path,
    refs: &Refs,
    kept: &mut Kept,
    pairs: Vec<(String, String)>,
    marking: &Marking<'_>,
) -> (Vec<Merge>, Vec<String>) {
    let commits: Vec<Result<(String, String), String>> = pairs
        .iter()
        .map(|(a, b)| Ok((refs.commit(root, a)?, refs.commit(root, b)?)))
        .collect();
    let unknown: BTreeSet<&(String, String)> = commits
        .iter()
        .flatten()
        .filter(|(a, b)| kept.merged(a, b).is_err())
        .collect();
    let mut failed = BTreeMap::new();
    for (pair, merged) in
        merge_commits(root, &unknown.into_iter().collect::<Vec<_>>(), kept.drivers)
    {
        match merged {
            Ok(merged) => kept.keep(&pair.0, &pair.1, merged),
            Err(e) => {
                failed.insert(pair, e);
            }
        }
    }

    let (mut done, mut notes) = (Vec::new(), Vec::new());
    if deadline::is_cut() {
        return (done, notes);
    }
    let mut listed = Listed::new();
    for ((a, b), commits) in pairs.into_iter().zip(&commits) {
        let mut state = || -> Result<Option<State>, String> {
            let pair = commits.as_ref().map_err(Clone::clone)?;
            let (of_a, of_b) = (pair.0.as_str(), pair.1.as_str());
            let merged = kept
                .merged(of_a, of_b)
                .map_err(|unknown| failed.get(pair).cloned().unwrap_or(unknown))?;
            let Some(merged) = merged else {
                return Ok(None);
            };
            let base = marking.base.map(|base| refs.commit(root, base));
            let base = base.transpose()?;
            // The runs whose commits a landing replays, each after what its
            // fork is with: the branch alone against the base, or both.
            let runs = match &base {
                Some(base) if marking.base == Some(b.as_str()) => vec![(base.as_str(), of_a)],
                Some(base) => vec![(base.as_str(), of_a), (base.as_str(), of_b)],
                None => vec![(of_b, of_a), (of_a, of_b)],
            };
            let (listed, notes) = (&mut listed, &mut notes);
            let mechanical = marks(root, &merged, &runs, marking, kept, listed, notes)?;
            Ok(Some(State {
                paths: merged.paths,
                mechanical,
            }))
        };
        match state() {
            Ok(state) => done.push(Merge { a, b, state }),
            Err(e) => notes.push(format!(
                "warning: the pair `{a}` / `{b}` isn't merged this pass, its state is \
                 kept: {e}"
            )),
        }
    }
    (done, notes)
}

/// A pair of commits, and how it merges.
type Answer = ((String, String), Result<Option<Merged>, String>);

/// The most pairs one git merges: a pass that is stopped loses what the git
/// at work had answered, and no more (ticket 0291).
const TOGETHER: usize = 64;

/// How each of `pairs`, two commits each, merges: [`TOGETHER`] at a time by
/// one `git merge-tree --stdin` (ticket 0264). Git ends there on a pair it can't
/// merge, so that pair is asked on its own, for its reason, and the ones
/// after it go to another. Where git answers none that way though it
/// merges the first pair on its own (a git without `--stdin`, or
/// [`batch`]'s `drivers`), each is asked on its own.
fn merge_commits(root: &Path, pairs: &[&(String, String)], drivers: bool) -> Vec<Answer> {
    let mut answers: Vec<Answer> = Vec::new();
    let mut left = pairs;
    let mut together = true;
    while let Some((first, rest)) = left.split_first() {
        // Those answered are kept for the next pass.
        if deadline::is_cut() {
            break;
        }
        if together {
            let found = batch(root, &left[..left.len().min(TOGETHER)], drivers);
            if !found.is_empty() {
                let (done, more) = left.split_at(found.len());
                let done = done.iter().map(|pair| (*pair).clone());
                answers.extend(done.zip(found.into_iter().map(Ok)));
                left = more;
                continue;
            }
        }
        let one = conflicts(root, &first.0, &first.1);
        together &= one.is_err();
        answers.push(((*first).clone(), one));
        left = rest;
    }
    answers
}

/// How the first of `pairs` merge, as far as one `git merge-tree --stdin`
/// went.
///
/// A project's merge driver has git's own standard input, so one that reads
/// it takes pairs from git, and the answers after are of other pairs. There
/// are fewer answers than pairs then, and nothing says which are missing: so
/// with `drivers`, where the project may have one, fewer count as none.
/// Without, only git reads its input, and the answers are the first pairs'.
fn batch(root: &Path, pairs: &[&(String, String)], drivers: bool) -> Vec<Option<Merged>> {
    let lines: Vec<String> = pairs.iter().map(|(a, b)| format!("{a} {b}")).collect();
    let input = lines.join("\n") + "\n";
    let args = ["merge-tree", "--write-tree", "--stdin", "--no-messages"];
    let Ok(out) = git::run_with(root, &args, &input) else {
        return Vec::new();
    };
    let found = batched(&String::from_utf8_lossy(&out.stdout));
    let whole = found.len() == pairs.len() && out.status.success();
    if found.len() > pairs.len() || (drivers && !whole) {
        return Vec::new();
    }
    found
}

/// `merge-tree --stdin`'s output read, how each pair merges:
/// `1` (cleanly) or `0`, the tree, the stages ([`stages`]), then an empty
/// entry. One cut short is left out, and so is all after it.
fn batched(out: &str) -> Vec<Option<Merged>> {
    let mut found = Vec::new();
    let mut left = out;
    while let Some((status, rest)) = left.split_once('\0') {
        let Some((_tree, entries)) = rest.split_once('\0') else {
            break;
        };
        // Where the empty entry is.
        let end = if entries.starts_with('\0') {
            0
        } else if let Some(at) = entries.find("\0\0") {
            at + 1
        } else {
            break;
        };
        found.push(match status {
            "1" => None,
            "0" => Some(stages(&entries[..end])),
            _ => break,
        });
        left = &entries[end + 1..];
    }
    found
}

/// Journals, under the store's lock, what changed of `merges`: a conflict
/// that starts, moves to other paths or changes its marks, or a pair that
/// merges cleanly again. `prs` names each other clone's run
/// (`origin/<branch>`) with an open pull request, and its URL.
///
/// `seen` is the journal's last event number when the runs were read: a
/// pair another writer journaled since is left to it, as its reading may
/// be the newer one, so two passes at once never journal one state twice
/// nor an older one over a newer; the next pass merges the pair again.
fn journal(
    lock: &Locked<'_>,
    writer: &Writer,
    merges: Vec<Merge>,
    prs: &BTreeMap<String, String>,
    seen: u64,
) -> Result<Vec<Event>, String> {
    let events = lock.events()?;
    let moved = moved_since(&events, seen);
    let mut last = last_states(&events);
    let mut written = Vec::new();
    for Merge { a, b, state } in merges {
        let pair = (a, b);
        if moved.contains(&pair) {
            continue;
        }
        let was = last.remove(&pair).flatten();
        let (a, b) = pair;
        let kind = match (state, was) {
            (Some(now), was) if was.as_ref() != Some(&now) => Kind::Conflict {
                pr: prs.get(&b).cloned(),
                a,
                b,
                paths: now.paths,
                mechanical: now.mechanical,
            },
            (None, Some(_)) => Kind::Cleared { a, b, why: None },
            _ => continue,
        };
        written.push(lock.append(kind, writer)?);
    }
    Ok(written)
}

/// The pairs with a `conflict` or a `cleared` after `E<seen>`.
fn moved_since(events: &[Event], seen: u64) -> BTreeSet<(String, String)> {
    events
        .iter()
        .filter(|e| overlap::number(e) > seen)
        .filter_map(|e| match &e.kind {
            Kind::Conflict { a, b, .. } | Kind::Cleared { a, b, .. } => {
                Some((a.clone(), b.clone()))
            }
            _ => None,
        })
        .collect()
}

/// Writes `cleared` for each pair whose last state is a conflict and one
/// of whose sides `gone` says is gone, with that why (ticket 0017): a
/// branch that is no longer a live run is never merged again, so nothing
/// else would ever clear it, and a conductor that pauses on conflicts
/// would keep the other side paused with nothing saying why.
pub fn clear(
    lock: &Locked<'_>,
    writer: &Writer,
    gone: impl Fn(&str) -> Option<String>,
) -> Result<Vec<Event>, String> {
    clear_since(lock, writer, u64::MAX, |side, _| gone(side))
}

/// [`clear`], `gone` told too whether the pair was journaled after
/// `E<seen>`, so since what it knows of the side was read.
fn clear_since(
    lock: &Locked<'_>,
    writer: &Writer,
    seen: u64,
    gone: impl Fn(&str, bool) -> Option<String>,
) -> Result<Vec<Event>, String> {
    let events = lock.events()?;
    let moved = moved_since(&events, seen);
    let mut written = Vec::new();
    for (pair, last) in last_states(&events) {
        if last.is_none() {
            continue;
        }
        let moved = moved.contains(&pair);
        let (a, b) = pair;
        if let Some(why) = gone(&a, moved).or_else(|| gone(&b, moved)) {
            let why = Some(why);
            written.push(lock.append(Kind::Cleared { a, b, why }, writer)?);
        }
    }
    Ok(written)
}

/// The branches a run has held: each with a start or a claim.
fn ran(events: &[Event]) -> BTreeSet<&str> {
    events
        .iter()
        .filter(|e| matches!(e.kind, Kind::Start { .. } | Kind::Claim { .. }))
        .filter_map(|e| e.branch.as_deref())
        .collect()
}

/// What the journal says of a conflicting pair: its paths, and which of
/// them are mechanical. A change of either is a new `conflict` event.
#[derive(Debug, Clone, PartialEq, Eq)]
struct State {
    paths: Vec<String>,
    mechanical: Vec<String>,
}

/// What the journal last said of each pair: its state, or `None` once
/// cleared.
fn last_states(events: &[Event]) -> BTreeMap<(String, String), Option<State>> {
    let mut last = BTreeMap::new();
    for e in events {
        match &e.kind {
            Kind::Conflict {
                a,
                b,
                paths,
                mechanical,
                ..
            } => {
                last.insert(
                    (a.clone(), b.clone()),
                    Some(State {
                        paths: paths.clone(),
                        mechanical: mechanical.clone(),
                    }),
                );
            }
            Kind::Cleared { a, b, .. } => {
                last.insert((a.clone(), b.clone()), None);
            }
            _ => {}
        }
    }
    last
}

/// A merge that conflicts: its paths, in git's order, and those of them
/// both sides have (a stage 2 and a stage 3 entry), so neither deleted.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
struct Merged {
    paths: Vec<String>,
    both: BTreeSet<String>,
}

/// How the commits `a` and `b` merge: `None` when cleanly, else its
/// conflicting paths and their stages.
///
/// They are commits, not names: `git merge-tree` exits 1, its "they
/// conflict", for a side it can't read too, so a deleted branch would read
/// as a conflict on no path (ticket 0017). An exit of 1 whose output
/// doesn't start with a tree is an error for the same reason.
fn conflicts(root: &Path, a: &str, b: &str) -> Result<Option<Merged>, String> {
    let args = ["merge-tree", "--write-tree", "-z", "--no-messages", a, b];
    let out = git::run(root, &args)?;
    let text = String::from_utf8_lossy(&out.stdout);
    let (tree, entries) = text.split_once('\0').unwrap_or_default();
    let is_tree = !tree.is_empty() && tree.bytes().all(|c| c.is_ascii_hexdigit());
    match out.status.code() {
        Some(0) => Ok(None),
        Some(1) if is_tree => Ok(Some(stages(entries))),
        _ => Err(format!(
            "`git {}` failed: {}",
            args.join(" "),
            git::reason(&out)
        )),
    }
}

/// `merge-tree`'s entries after the tree read: each stage of each
/// conflicting path (`<mode> <oid> <stage>\t<path>`), up to an empty entry.
fn stages(entries: &str) -> Merged {
    let mut merged = Merged::default();
    let mut seen: BTreeMap<String, (bool, bool)> = BTreeMap::new();
    for entry in entries.split('\0').take_while(|e| !e.is_empty()) {
        let Some((info, path)) = entry.split_once('\t') else {
            continue;
        };
        let stage = info.rsplit(' ').next().unwrap_or_default();
        let has = seen.entry(path.to_owned()).or_insert_with(|| {
            merged.paths.push(path.to_owned());
            (false, false)
        });
        match stage {
            "2" => has.0 = true,
            "3" => has.1 = true,
            _ => {}
        }
    }
    merged.both = seen
        .into_iter()
        .filter(|(_, (ours, theirs))| *ours && *theirs)
        .map(|(p, _)| p)
        .collect();
    merged
}

/// What the project's `resources` command answered for each list of paths
/// this pass asked it about: many pairs conflict on the same ones.
type Listed = BTreeMap<String, Result<serde_json::Value, String>>;

/// Which of `merged`'s paths are mechanical, read from the repository:
/// the project's `resources` command is asked about the paths both sides
/// have, and the paths a commit of a run's range deletes are read with
/// `git log` (each of `runs` is two commits: the one its fork is with, the
/// base or without one the other side, and its tip). A `resources` command that fails
/// is a note, and no path is mechanical: a conflict is never hidden.
fn marks(
    root: &Path,
    merged: &Merged,
    runs: &[(&str, &str)],
    marking: &Marking<'_>,
    kept: &mut Kept,
    before: &mut Listed,
    notes: &mut Vec<String>,
) -> Result<Vec<String>, String> {
    let Some(line) = marking.resources else {
        return Ok(Vec::new());
    };
    let asked: Vec<String> = merged
        .paths
        .iter()
        .filter(|p| merged.both.contains(*p))
        .cloned()
        .collect();
    if asked.is_empty() {
        return Ok(Vec::new());
    }
    let command = ProjectCommand::new("commands.resources", line, &[]);
    let input = asked.join("\n") + "\n";
    let listed = before
        .entry(input)
        .or_insert_with_key(|input| command.json_with(root, Some(input)));
    let listed = match listed {
        Ok(listed) => listed.clone(),
        Err(e) => {
            notes.push(format!("{e}: no conflicting path is marked mechanical"));
            return Ok(Vec::new());
        }
    };
    let mut deleted = BTreeSet::new();
    for (other, tip) in runs {
        let read = || deleted_in_range(root, other, tip);
        deleted.extend(kept.deleted(other, tip, read)?);
    }
    match mechanical(merged, listed, &deleted) {
        Ok(marked) => Ok(marked),
        Err(e) => {
            notes.push(format!(
                "{} printed {e}: no conflicting path is marked mechanical",
                command.name()
            ));
            Ok(Vec::new())
        }
    }
}

/// The paths a commit from the fork of `tip` with `other` to `tip`
/// deletes: a landing's rebase replays that commit and stops on the
/// deletion, though a later commit adds the path back.
fn deleted_in_range(root: &Path, other: &str, tip: &str) -> Result<Vec<String>, String> {
    let args = ["merge-base", other, tip];
    let out = git::run(root, &args)?;
    let range = match out.status.code() {
        Some(0) => format!("{}..{tip}", String::from_utf8_lossy(&out.stdout).trim()),
        // No common commit: the whole of `tip` is replayed.
        Some(1) => tip.to_owned(),
        _ => {
            return Err(format!(
                "`git {}` failed: {}",
                args.join(" "),
                git::reason(&out)
            ));
        }
    };
    let log = [
        "log",
        "-z",
        "--no-renames",
        "--diff-filter=D",
        "--name-only",
        "--format=",
        &range,
    ];
    let out = git::run(root, &log)?;
    if !out.status.success() {
        return Err(format!(
            "`git {}` failed: {}",
            log.join(" "),
            git::reason(&out)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .map(|p| p.trim_start_matches('\n'))
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect())
}

/// Of `merged`'s paths, the mechanical ones, in its order: in a resource
/// the `resources` answer `listed` marks `regenerated` (`land` rewrites
/// it, its `land.mechanical` taking `main`'s side), with a stage on both
/// sides (a path either side deleted is no regenerated file's conflict:
/// `regenerate` need not write it back), and in no commit's deletions of
/// a run's range (`deleted`), on which the rebase would stop. A resource
/// that isn't `regenerated`, an `Append` one among them, makes no path
/// mechanical: two appends at a file's end conflict in content, and no
/// step of `land` resolves them.
fn mechanical(
    merged: &Merged,
    listed: serde_json::Value,
    deleted: &BTreeSet<String>,
) -> Result<Vec<String>, String> {
    let candidates: Vec<String> = merged
        .paths
        .iter()
        .filter(|p| merged.both.contains(*p) && !deleted.contains(*p))
        .cloned()
        .collect();
    crate::claim::regenerated(&candidates, listed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(n: u64, kind: Kind) -> Event {
        Event {
            v: crate::store::VERSION,
            id: format!("E{n}"),
            at: 0,
            branch: None,
            head: None,
            kind,
        }
    }

    #[test]
    fn only_an_acted_on_event_after_the_cursor_ends_the_wait() {
        let pair = || Kind::Cleared {
            a: "a".to_owned(),
            b: "b".to_owned(),
            why: None,
        };
        let events = [
            started(0, "a", "0001"),
            event(1, pair()),
            event(2, Kind::Claim { resources: vec![] }),
            event(
                3,
                Kind::Compacted {
                    worker: "w".to_owned(),
                },
            ),
            event(4, pair()),
        ];
        let ids = |n| -> Vec<&str> { after(&events, n).iter().map(|e| e.id.as_str()).collect() };
        assert_eq!(ids(0), ["E1", "E4"]);
        assert_eq!(ids(1), ["E4"]);
        assert_eq!(ids(4), Vec::<&str>::new());
        assert!(ACTS_ON.contains(&"problem") && ACTS_ON.contains(&"conflict"));
        assert!(ACTS_ON.contains(&"refused"));
        assert!(ACTS_ON.contains(&"detached-finish") && !ACTS_ON.contains(&"denied"));
        assert!(ACTS_ON.contains(&"overlap") && !ACTS_ON.contains(&"overlap-cleared"));
    }

    /// `kind`'s fields as event `E<n>` on `branch`, as a run journals it.
    fn journaled(n: u64, branch: &str, kind: serde_json::Value) -> Event {
        let mut line = serde_json::json!({
            "v": crate::store::VERSION, "id": format!("E{n}"), "at": 0,
            "branch": branch, "head": "h",
        });
        if let (Some(line), serde_json::Value::Object(kind)) = (line.as_object_mut(), kind) {
            line.extend(kind);
        }
        serde_json::from_value(line).unwrap_or_else(|e| panic!("{e}"))
    }

    /// A worker's own progress wakes nobody (ticket 0122): its claims, its
    /// report, its usage, its landing's steps and queue, its question and
    /// answer, and a problem that holds nothing. A blocking one does.
    #[test]
    fn a_workers_own_progress_wakes_nobody() {
        let b = "t0001-x";
        let events = [
            started(1, b, "0001"),
            journaled(
                2,
                b,
                serde_json::json!({"kind": "claim", "resources": ["path:a.rs"]}),
            ),
            journaled(
                3,
                b,
                serde_json::json!({"kind": "ask", "item": "0001", "start": "E1"}),
            ),
            journaled(
                4,
                b,
                serde_json::json!({"kind": "answered", "item": "0001", "start": "E1"}),
            ),
            journaled(
                5,
                b,
                serde_json::json!({
                    "kind": "report", "item": "0001", "start": "E1", "report": "out/r",
                    "paths": "out/p", "changed": 2, "outside": 0, "first": [], "most_at_once": 1,
                }),
            ),
            journaled(
                6,
                b,
                serde_json::json!({
                    "kind": "usage", "item": "0001", "start": "E1", "role": "worker",
                    "harness": "claude-code", "effort": "high", "crew": "0.2.0", "config": "c",
                    "harnesses": "h",
                }),
            ),
            journaled(
                7,
                b,
                serde_json::json!({
                    "kind": "land-queued", "item": "0001", "behind": "0002",
                }),
            ),
            journaled(
                8,
                b,
                serde_json::json!({
                    "kind": "problem", "item": "0001", "class": "env", "what": "slow disk",
                    "blocking": false,
                }),
            ),
            journaled(
                9,
                b,
                serde_json::json!({"kind": "overlap-cleared", "a": b, "b": "t0002-y"}),
            ),
        ];
        assert_eq!(
            after(&events, 1)
                .iter()
                .map(|e| e.id.as_str())
                .collect::<Vec<_>>(),
            Vec::<&str>::new()
        );
        let mut held = events.to_vec();
        held.push(journaled(
            10,
            b,
            serde_json::json!({
                "kind": "problem", "item": "0001", "class": "env", "what": "no disk",
                "blocking": true,
            }),
        ));
        let woke: Vec<&str> = after(&held, 1).iter().map(|e| e.id.as_str()).collect();
        assert_eq!(woke, ["E10"]);
    }

    /// A failure its worker fixes itself (ticket 0122): the checks step of
    /// its landing fails, it repairs the test and lands. Nothing of it
    /// wakes the conductor but the landing's `finish`, which frees a slot.
    #[test]
    fn a_failure_the_worker_fixes_itself_wakes_nobody() {
        let b = "t0001-x";
        let step = |n: u64, ok: bool| {
            journaled(
                n,
                b,
                serde_json::json!({
                    "kind": "land-step", "item": "0001", "step": "checks", "ok": ok,
                    "code": if ok { 0 } else { 101 }, "log": "out/checks.log", "commit": null,
                    "paths": [],
                }),
            )
        };
        let events = [started(1, b, "0001"), step(2, false), step(3, true)];
        assert_eq!(
            after(&events, 1).len(),
            0,
            "the failed and the passing step wake nobody"
        );
        let mut landed = events.to_vec();
        landed.push(journaled(
            4,
            b,
            serde_json::json!({
                "kind": "finish", "item": "0001", "outcome": "landed", "start": "E1",
            }),
        ));
        let woke = after(&landed, 1);
        assert_eq!(
            woke.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(),
            ["E4"]
        );
        let said = wake_prose(&woke);
        assert_eq!(said[0], "0001's session ended landed.");
        assert!(said.iter().all(|l| !l.contains("checks")), "{said:?}");
    }

    /// What the step's prose leaves of the bound is the wake's (ticket
    /// 0122): past it, the counts; the next `--after` stays. A cleared
    /// pair says why when the journal does.
    #[test]
    fn the_wake_fits_beside_the_step_and_a_clearing_says_why() {
        let b = "t0001-x";
        let events = [
            journaled(
                1,
                b,
                serde_json::json!({
                    "kind": "cleared", "a": b, "b": "t0002-y", "why": "t0002-y is no longer a live run",
                }),
            ),
            journaled(
                2,
                b,
                serde_json::json!({"kind": "cleared", "a": b, "b": "t0003-z"}),
            ),
            journaled(
                3,
                b,
                serde_json::json!({
                    "kind": "cleared", "a": b, "b": "t0004-w",
                    "why": "t0004-w is no longer a live run: its worker landed it and the step removed its worktree",
                }),
            ),
        ];
        let woke: Vec<&Event> = events.iter().collect();
        let whole = wake_prose_in(&woke, &BTreeSet::new(), 1536, next_watcher(&woke));
        assert_eq!(
            whole[0],
            "Cleared: `t0001-x` and `t0002-y`: t0002-y is no longer a live run."
        );
        assert_eq!(whole[1], "Cleared: `t0001-x` and `t0003-z` merge again.");
        let total: usize = whole.iter().map(|l| l.len() + 1).sum();
        let tight = wake_prose_in(&woke, &BTreeSet::new(), total - 1, next_watcher(&woke));
        assert!(
            tight[0].starts_with("3 events woke you (cleared 3)"),
            "{tight:?}"
        );
        assert_eq!(
            tight[1],
            "Handled through E3: the next watcher is `--after E3`."
        );
        assert!(crate::prose::fits(&tight, total - 1), "{tight:?}");
    }

    #[test]
    fn past_its_bound_the_prose_wake_is_counts_not_lines() {
        let b = "t0001-x";
        let events: Vec<Event> = (1..=200)
            .map(|n| {
                journaled(
                    n,
                    b,
                    serde_json::json!({
                        "kind": "rework", "item": "0001", "caused_by": "a decision of the user's",
                    }),
                )
            })
            .collect();
        let woke: Vec<&Event> = events.iter().collect();
        let said = wake_prose(&woke);
        assert_eq!(said.len(), 2, "{said:?}");
        assert!(
            said[0].starts_with("200 events woke you (rework 200)"),
            "{said:?}"
        );
        assert_eq!(
            said[1],
            "Handled through E200: the next watcher is `--after E200`."
        );
        assert!(crate::prose::leaks(&said.join("\n")).is_empty(), "{said:?}");
    }

    /// `item` started on `branch`, as event `E<n>`.
    fn started(n: u64, branch: &str, item: &str) -> Event {
        Event {
            branch: Some(branch.to_owned()),
            ..event(
                n,
                Kind::Start {
                    item: item.to_owned(),
                    worktree: format!("D:/{branch}"),
                    session: None,
                    parent: None,
                    harness: None,
                    effort: None,
                    model: None,
                    agents: None,
                    scored_against: Vec::new(),
                },
            )
        }
    }

    fn conflict(n: u64, a: &str, b: &str) -> Event {
        event(
            n,
            Kind::Conflict {
                a: a.to_owned(),
                b: b.to_owned(),
                paths: vec!["x".to_owned()],
                mechanical: Vec::new(),
                pr: None,
            },
        )
    }

    // Ticket 0121: 672 conflicts between branches outside the course
    // woke the conductor; they are journaled, and wake nobody.
    #[test]
    fn a_conflict_outside_the_course_is_journaled_and_wakes_nobody() {
        let course = |n, items: &[&str]| {
            event(
                n,
                Kind::Course {
                    goal: "0.3.0".to_owned(),
                    items: items.iter().map(|&i| i.to_owned()).collect(),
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
            )
        };
        let mut events = vec![
            started(1, "other-session", "0007"),
            started(2, "t0003", "0003"),
            // Another session's run against an old branch on `origin`.
            conflict(3, "other-session", "origin/t0001-old"),
            // A run of the course against the base, and against another
            // clone's run.
            conflict(4, "t0003", "main"),
            conflict(5, "t0003", "origin/t0009"),
            event(
                6,
                Kind::Cleared {
                    a: "other-session".to_owned(),
                    b: "origin/t0001-old".to_owned(),
                    why: None,
                },
            ),
            // Two runs on one file before a commit (ticket 0126).
            event(
                7,
                Kind::Overlap {
                    a: "other-session".to_owned(),
                    b: "elsewhere".to_owned(),
                    resources: vec!["path:x".to_owned()],
                    uncommitted: Vec::new(),
                    add_add: Vec::new(),
                    mechanical: Vec::new(),
                },
            ),
        ];
        let ids = |events: &[Event]| -> Vec<String> {
            after(events, 0).iter().map(|e| e.id.clone()).collect()
        };
        // No course: every run of this clone is the conductor's.
        assert_eq!(ids(&events), ["E3", "E4", "E5", "E6", "E7"]);
        // A course of 0003: only its run's pairs wake.
        events.insert(0, course(0, &["0003"]));
        assert_eq!(ids(&events), ["E4", "E5"]);
        // Still in the journal, each of them.
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e.kind, Kind::Conflict { .. }))
                .count(),
            3
        );
        // The course ended: this clone's runs again.
        events.push(event(8, Kind::CourseEnded {}));
        assert_eq!(ids(&events), ["E3", "E4", "E5", "E6", "E7"]);
    }

    #[test]
    fn past_its_bound_the_wake_is_counts_not_lines() {
        let few: Vec<Event> = (1..=3).map(|n| conflict(n, "a", "b")).collect();
        let lines = wake_lines(&few.iter().collect::<Vec<_>>()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(lines.len(), 3);
        assert!(lines[0].starts_with('{'), "{lines:?}");

        let mut many: Vec<Event> = (1..=670).map(|n| conflict(n, "a", "b")).collect();
        many.push(event(
            671,
            Kind::Cleared {
                a: "a".to_owned(),
                b: "b".to_owned(),
                why: None,
            },
        ));
        many.push(event(
            672,
            Kind::Problem {
                item: "0003".to_owned(),
                class: "env".to_owned(),
                what: "x".to_owned(),
                reference: None,
                blocking: false,
            },
        ));
        let lines = wake_lines(&many.iter().collect::<Vec<_>>()).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            lines,
            [format!(
                "672 events from E1 to E672, more than {WAKE_LINES} to print: cleared 1, \
                 conflict 670, problem 1; each is in `shuyi-crew journal`"
            )]
        );
    }

    /// The writer of these tests, on `main`.
    fn writer() -> Writer {
        Writer {
            branch: Some("main".to_owned()),
            head: None,
            unreadable: None,
        }
    }

    /// A fresh folder for `name`, holding a repository on `main` whose
    /// branches `a` and `b` each edit the one line of `f.txt` (so they
    /// conflict), and a store.
    fn repo(name: &str) -> (std::path::PathBuf, crate::store::Store) {
        let dir =
            std::env::temp_dir().join(format!("shuyi-crew-watch-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        let git = |args: &[&str]| {
            let out = git::run(&dir, args).unwrap_or_else(|e| panic!("{e}"));
            assert!(out.status.success(), "git {args:?}: {out:?}");
        };
        let commit = |line: &str| {
            std::fs::write(dir.join("f.txt"), format!("{line}\n"))
                .unwrap_or_else(|e| panic!("{e}"));
            git(&["add", "f.txt"]);
            git(&[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--quiet",
                "-m",
                line,
            ]);
        };
        git(&["init", "--quiet", "--initial-branch=main"]);
        commit("main");
        for side in ["a", "b"] {
            git(&["switch", "--quiet", "-c", side, "main"]);
            commit(side);
        }
        git(&["switch", "--quiet", "main"]);
        let store = crate::store::Store::at(dir.join("store")).unwrap_or_else(|e| panic!("{e}"));
        (dir, store)
    }

    /// Ticket 0291: a git call of the pass that never ends is stopped, said
    /// once, and a later pass does what it didn't.
    #[test]
    fn a_merge_that_hangs_is_stopped_said_once_and_made_by_a_later_pass() {
        const CONFIG: &str = "(version: 1, commands: (items: \"i\", footprint: \"f {id}\", \
                              conflicts: \"c {ids}\", checks: []))";
        let (dir, store) = repo("hangs");
        let git = |args: &[&str]| git::text(&dir, args).unwrap_or_else(|e| panic!("{e}"));
        let write = |file: &Path, text: &str| {
            std::fs::write(file, text).unwrap_or_else(|e| panic!("{e}"));
        };
        let hold = dir.join(".git/hold");
        write(&hold, "");
        let holds = hold.to_string_lossy().replace('\\', "/");
        let driver = format!("if [ -e '{holds}' ]; then sleep 600; fi; exit 1");
        git(&["config", "merge.slow.driver", &driver]);
        write(&dir.join(".git/info/attributes"), "f.txt merge=slow\n");
        let mut journal = Vec::new();
        for (n, side) in (1..).zip(["a", "b"]) {
            let at = dir.join(format!("at-{side}"));
            let at = at.to_string_lossy();
            git(&["worktree", "add", "--quiet", &at, side]);
            let start = serde_json::json!({"v": 1, "id": format!("E{n}"), "at": 1, "branch": side,
                "head": "h", "kind": "start", "item": side, "worktree": at});
            journal.push(start.to_string());
        }
        write(
            &store.dir().join("journal.jsonl"),
            &(journal.join("\n") + "\n"),
        );

        let config = crate::config::parse(CONFIG).unwrap_or_else(|e| panic!("{e}"));
        let hosted = crate::hosted::Hosted::default();
        let mut aside = aside::Aside::new(&dir, &config, &store, None, false);
        aside.each = 3;
        let mut pass = || {
            let waker = hosted.waker();
            aside.start(waker).unwrap_or_else(|e| panic!("{e}"));
            let end = std::time::Instant::now() + std::time::Duration::from_secs(300);
            while !aside.is_over() {
                assert!(std::time::Instant::now() < end, "the pass hangs");
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            aside.take().unwrap_or_else(|e| panic!("{e}"))
        };
        let mut said = crate::note::Said::default();
        let of_it = |n: &String| {
            n.contains("`a` / `b`") && n.contains("timed out after 3s: `git merge-tree")
        };
        // On a loaded computer a call before it may take that long too.
        let twice: Vec<String> = (0..20)
            .filter_map(|_| pass().into_iter().find(of_it))
            .take(2)
            .collect();
        assert_eq!(twice.len(), 2);
        for note in twice {
            said.say(note);
        }
        assert_eq!(said.count(), 1);
        std::fs::remove_file(&hold).unwrap_or_else(|e| panic!("{e}"));
        let found = || {
            let events = store.events().unwrap_or_else(|e| panic!("{e}"));
            let is_it =
                |e: &Event| matches!(&e.kind, Kind::Conflict { a, b, .. } if a == "a" && b == "b");
            events.iter().any(is_it)
        };
        assert!(!found(), "it was merged");
        // On a loaded computer a merge may take longer than that again.
        assert!((0..20).any(|_| {
            pass();
            found()
        }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// No base, no `resources` command.
    fn unmarked() -> Marking<'static> {
        Marking {
            base: None,
            resources: None,
        }
    }

    /// Merges `pairs` and journals them, as a pass does.
    fn merged(
        store: &Store,
        dir: &Path,
        pairs: Vec<(String, String)>,
    ) -> (Vec<Event>, Vec<String>) {
        let (merges, notes) = merge(
            dir,
            &Refs::read(dir),
            &mut Kept::default(),
            pairs,
            &unmarked(),
        );
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let written = journal(&lock, &writer(), merges, &BTreeMap::new(), 0)
            .unwrap_or_else(|e| panic!("{e}"));
        (written, notes)
    }

    fn pair(a: &str, b: &str) -> (String, String) {
        (a.to_owned(), b.to_owned())
    }

    // Guard of ticket 0017, a branch deleted after the runs were read: its
    // pair is a note naming it and git's reason, and the other pairs are
    // still merged and journaled.
    #[test]
    fn a_pair_whose_branch_is_gone_is_a_note_and_the_others_are_still_merged() {
        let (dir, store) = repo("gone");
        let pairs = vec![pair("a", "deleted"), pair("a", "b"), pair("b", "main")];
        let (written, notes) = merged(&store, &dir, pairs);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("`a` / `deleted`"), "{notes:?}");
        assert!(
            notes[0].contains("`deleted` is no commit here"),
            "{notes:?}"
        );
        let kinds: Vec<&Kind> = written.iter().map(|e| &e.kind).collect();
        assert!(
            matches!(kinds[..], [Kind::Conflict { a, b, .. }] if a == "a" && b == "b"),
            "{kinds:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Guard of ticket 0017, a branch whose ref git can't read (a loose ref
    // holding garbage): its pair is a note, the other pairs still merged.
    #[test]
    fn a_pair_on_a_ref_git_cant_read_is_a_note_and_the_others_are_still_merged() {
        let (dir, store) = repo("broken");
        std::fs::write(dir.join(".git/refs/heads/broken"), "garbage\n")
            .unwrap_or_else(|e| panic!("{e}"));
        let pairs = vec![pair("broken", "a"), pair("a", "b")];
        let (written, notes) = merged(&store, &dir, pairs);
        assert_eq!(notes.len(), 1, "{notes:?}");
        assert!(notes[0].contains("`broken` / `a`"), "{notes:?}");
        assert_eq!(written.len(), 1, "{written:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Ticket 0017: a pair the sweep clears is out of conflict for
    // `last_states`, its why kept; a pair cleared once isn't cleared again.
    #[test]
    fn a_conflict_of_a_gone_side_is_cleared_once_with_its_why() {
        let (dir, store) = repo("clear");
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let conflict = |a: &str, b: &str| Kind::Conflict {
            a: a.to_owned(),
            b: b.to_owned(),
            paths: vec!["f.txt".to_owned()],
            mechanical: vec![],
            pr: None,
        };
        for kind in [conflict("a", "b"), conflict("c", "d")] {
            lock.append(kind, &writer())
                .unwrap_or_else(|e| panic!("{e}"));
        }
        let gone = |side: &str| (side == "b").then(|| "branch `b` is gone".to_owned());
        let cleared = clear(&lock, &writer(), gone).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(cleared.len(), 1, "{cleared:?}");
        assert_eq!(
            cleared[0].kind,
            Kind::Cleared {
                a: "a".to_owned(),
                b: "b".to_owned(),
                why: Some("branch `b` is gone".to_owned()),
            }
        );
        let last = last_states(&lock.events().unwrap_or_else(|e| panic!("{e}")));
        assert_eq!(last.get(&pair("a", "b")), Some(&None));
        assert!(matches!(last.get(&pair("c", "d")), Some(Some(_))));
        assert_eq!(clear(&lock, &writer(), gone).map(|c| c.len()), Ok(0));
        drop(lock);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Ticket 0264: one git for every pair says what one git a pair says, of
    // pairs that conflict, that merge, and that git can't merge (a commit
    // that isn't here, histories with nothing in common), wherever they
    // are in the list.
    #[test]
    fn one_git_for_every_pair_says_what_one_git_a_pair_does() {
        let (dir, _store) = repo("batch");
        let git = |args: &[&str]| git::text(&dir, args).unwrap_or_else(|e| panic!("{e}"));
        let tree = git(&["rev-parse", "a^{tree}"]);
        let who = ["-c", "user.name=t", "-c", "user.email=t@example.invalid"];
        let orphan = git(&[&who[..], &["commit-tree", "-m", "alone", &tree]].concat());
        let [a, b, main] = ["a", "b", "main"].map(|r| git(&["rev-parse", r]));
        let missing = "1234567890123456789012345678901234567890".to_owned();
        let sides = [&missing, &a, &orphan, &b, &main];
        let pairs: Vec<(String, String)> = sides
            .iter()
            .flat_map(|x| sides.iter().map(|y| ((*x).clone(), (*y).clone())))
            .collect();
        let alone: Vec<Answer> = pairs
            .iter()
            .map(|p| (p.clone(), conflicts(&dir, &p.0, &p.1)))
            .collect();
        let count = |f: fn(&Answer) -> bool| alone.iter().filter(|a| f(a)).count();
        assert_eq!(count(|(_, m)| matches!(m, Ok(Some(_)))), 2, "{alone:?}");
        assert!(count(|(_, m)| m.is_err()) >= 9 + 6, "{alone:?}");
        let together = merge_commits(&dir, &pairs.iter().collect::<Vec<_>>(), false);
        assert_eq!(together, alone);
        let _ = std::fs::remove_dir_all(&dir);
    }

    // Ticket 0264: a merge driver that reads its input takes pairs git has
    // yet to read, so the answers after are of other pairs. Read to its end
    // or one line at a time, no answer goes to another pair for it.
    #[test]
    fn a_merge_driver_that_reads_its_input_changes_no_answer() {
        let (dir, _store) = repo("driver");
        let git = |args: &[&str]| git::text(&dir, args).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(dir.join(".git/info/attributes"), "f.txt merge=reads\n")
            .unwrap_or_else(|e| panic!("{e}"));
        let [a, b, main] = ["a", "b", "main"].map(|r| git(&["rev-parse", r]));
        let (conflict, clean) = ((a.clone(), b), (a, main));
        // 82 bytes a pair, so 164 kB: how far git reads ahead is the
        // system's to say, 4 kB on one and 64 on another, and never all of
        // this. Only the first pair starts the driver.
        let mut long = vec![&clean; 2000];
        long[0] = &conflict;
        for reads in ["cat", "head -c 82"] {
            let driver = format!("{reads} > /dev/null; exit 1");
            git(&["config", "merge.reads.driver", &driver]);
            assert_eq!(batch(&dir, &long, true), [], "{reads}");
        }
        // And whether the driver finds something to take or not, each answer
        // is its own pair's. The last ones merge cleanly whichever they are.
        let asked: Vec<&(String, String)> = (0..70)
            .map(|n| {
                if n % 3 == 0 && n < 60 {
                    &conflict
                } else {
                    &clean
                }
            })
            .collect();
        for (at, (_, merged)) in merge_commits(&dir, &asked, true).iter().enumerate() {
            let conflicts = merged.as_ref().is_ok_and(Option::is_some);
            assert_eq!(conflicts, at % 3 == 0 && at < 60, "pair {at}: {merged:?}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_batch_cut_short_keeps_only_its_whole_answers() {
        let whole = "0\0aa\x00100644 11 2\tf\x00100644 22 3\tf\0\x001\0bb\0\0";
        let both = batched(whole);
        assert_eq!(both.len(), 2, "{both:?}");
        assert_eq!(both[0].as_ref().map(|m| m.paths.len()), Some(1));
        assert_eq!(both[1], None);
        for cut in 1..=5 {
            assert_eq!(batched(&whole[..whole.len() - cut]), both[..1], "{cut}");
        }
        assert_eq!(batched("0\0aa\x00100644 11 2\tf\0"), []);
        assert_eq!(batched(""), []);
    }

    /// `merge-tree -z`'s entries after its tree: `(stage, path)` each.
    fn tree_output(entries: &[(u8, &str)]) -> String {
        let entry = |(stage, path): &(u8, &str)| {
            format!("100644 587be6b4c3f93f93c489c0111bba5596147a26cb {stage}\t{path}\0")
        };
        entries.iter().map(entry).collect::<String>() + "\0"
    }

    fn strings(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| (*s).to_owned()).collect()
    }

    /// A fixture `resources` answer: `lock.txt` regenerated, `log.txt`
    /// an `Append` resource not marked, `rules.txt` exclusive.
    fn listed() -> serde_json::Value {
        serde_json::json!({"resources": [
            {"id": "lock", "regenerated": true, "paths": ["lock.txt", "gone.txt", "readded.txt"]},
            {"id": "log", "paths": ["log.txt"]},
            {"id": "rules", "exclusive": true, "paths": ["rules.txt"]},
        ]})
    }

    #[test]
    fn a_regenerated_path_both_sides_have_and_no_commit_deleted_is_mechanical() {
        let merged = stages(&tree_output(&[
            (1, "lock.txt"),
            (2, "lock.txt"),
            (3, "lock.txt"),
            // Both appended at the end of the log: a content conflict.
            (1, "log.txt"),
            (2, "log.txt"),
            (3, "log.txt"),
            (1, "rules.txt"),
            (2, "rules.txt"),
            (3, "rules.txt"),
            // Modify/delete: stages 1 and 2 only.
            (1, "gone.txt"),
            (2, "gone.txt"),
            // All three stages, but a commit of a run's range deleted it.
            (1, "readded.txt"),
            (2, "readded.txt"),
            (3, "readded.txt"),
        ]));
        assert_eq!(
            merged.paths,
            strings(&[
                "lock.txt",
                "log.txt",
                "rules.txt",
                "gone.txt",
                "readded.txt"
            ])
        );
        assert!(!merged.both.contains("gone.txt"));
        let deleted: BTreeSet<String> = ["readded.txt".to_owned()].into();
        assert_eq!(
            mechanical(&merged, listed(), &deleted),
            Ok(strings(&["lock.txt"]))
        );
        // Without `regenerated` anywhere, an older answer: none is.
        let older = serde_json::json!({"resources": [{"id": "lock", "paths": ["lock.txt"]}]});
        assert_eq!(mechanical(&merged, older, &BTreeSet::new()), Ok(Vec::new()));
        assert!(mechanical(&merged, serde_json::json!("x"), &BTreeSet::new()).is_err());
    }

    #[test]
    fn a_change_of_mark_alone_is_a_new_state() {
        let conflict = |n, mechanical: &[&str]| {
            event(
                n,
                Kind::Conflict {
                    a: "a".to_owned(),
                    b: "b".to_owned(),
                    paths: strings(&["lock.txt"]),
                    mechanical: strings(mechanical),
                    pr: None,
                },
            )
        };
        let was = last_states(&[conflict(1, &["lock.txt"])]);
        let now = State {
            paths: strings(&["lock.txt"]),
            mechanical: Vec::new(),
        };
        let key = ("a".to_owned(), "b".to_owned());
        assert_ne!(was[&key].as_ref(), Some(&now));
        let was = last_states(&[conflict(1, &["lock.txt"]), conflict(2, &[])]);
        assert_eq!(was[&key].as_ref(), Some(&now));
    }
}
