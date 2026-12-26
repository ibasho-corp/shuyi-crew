//! A run worked in a chat of its own takes the folder the app made for it
//! (ticket 0097).
//!
//! On its own notice, the Claude desktop app starts a chat only where the
//! app makes the worktree itself, and it picks that folder and its branch's
//! name. So for a course of chats `step` journals the start with neither
//! ([`awaited`]), and the chat's first call, `shuyi-crew journal start
//! <item>` in the folder it finds itself in, records both: from then on
//! the store reads the start as made there ([`settle`]), so every reader
//! goes by the branch recorded, never by a name it guesses.
//!
//! The folder is the app's: Crew removes neither it nor its branch.

use std::fs;
use std::path::Path;

use crate::config::Config;
use crate::store::{Event, Kind, Store, Writer, open_starts, start_item};
use crate::{course, git, refusal, report};
use shuyi_crew_plan::Target;

/// What the branch of a start no chat has taken yet opens with. No branch
/// is ever made of that name.
const AWAITS: &str = "shuyi-crew-awaits-a-chat/";

/// In a brief written before the chat's folder is known, the words its
/// `journal start` fills in.
pub const FOLDER: &str = "{{the folder you are in}}";
pub const BRANCH: &str = "{{the branch you are on}}";
pub const REPORT: &str = "{{your report's file}}";

/// The branch a start of `item` has until its chat records its own.
pub fn awaited(item: &str) -> String {
    format!("{AWAITS}{item}")
}

/// Whether `branch` is one no chat has taken yet.
pub fn awaits(branch: &str) -> bool {
    branch.starts_with(AWAITS)
}

/// Reads each start as made where its chat recorded it: its worktree, its
/// branch and head, and the branch of what was journaled for it before.
///
/// An older build beside this one can't read who took a start: it sees the
/// branch no git has and sweeps the run as gone. This build never does, so
/// a sweep that says so ends nothing.
pub fn settle(events: &mut [Event]) {
    for i in 0..events.len() {
        if matches!(&events[i].kind, Kind::OutcomeUnknown { why, .. } if why.contains(AWAITS)) {
            events[i].kind = Kind::Unknown;
        }
        let Kind::Adopted { start, worktree } = &events[i].kind else {
            continue;
        };
        let (id, folder) = (start.clone(), worktree.clone());
        let (branch, head) = (events[i].branch.clone(), events[i].head.clone());
        let Some(at) = events[..i].iter().position(|e| e.id == id) else {
            continue;
        };
        let was = events[at].branch.clone();
        if let Kind::Start { worktree, .. } = &mut events[at].kind {
            *worktree = folder;
        }
        events[at].head = head;
        for e in &mut events[at..i] {
            if e.branch == was {
                e.branch.clone_from(&branch);
            }
        }
    }
}

/// Whether the folder of `start` is one the app made.
pub fn is_the_apps(events: &[Event], start: &str) -> bool {
    events
        .iter()
        .any(|e| matches!(&e.kind, Kind::Adopted { start: s, .. } if s == start))
}

/// Records on `item`'s open start that its chat works it in `root`, when
/// that start waits for one, or was taken here and the branch has changed
/// since (a project's own start step may make its own). `None` for any
/// other run, which starts as ever.
pub fn take(
    root: &Path,
    config: &Config,
    store: &Store,
    item: &str,
) -> Result<Option<Event>, String> {
    if waiting(&store.events()?, item).is_none() {
        return Ok(None);
    }
    // Before the lock: a fetch can be slow.
    if config.land.to == Target::PullRequest {
        let args = ["fetch", "--quiet", crate::refs::REMOTE];
        match git::run(root, &args) {
            Ok(out) if out.status.success() => {}
            Ok(out) => eprintln!(
                "shuyi-crew: warning: `git fetch` failed ({}): your branch starts from what was \
                 last fetched",
                git::reason(&out)
            ),
            Err(e) => eprintln!("shuyi-crew: warning: {e}"),
        }
    }
    let lock = store.lock()?;
    let events = lock.events()?;
    let Some(start) = waiting(&events, item) else {
        return Ok(None);
    };
    let folder = git::toplevel(root)?;
    let here = git::branch(root)?;
    let first = start.branch.as_deref().is_some_and(awaits);
    if !first && !is_at(start, &folder) {
        // Two chats launched for one start: the first to come has it.
        return Err(refusal::text(&format!(
            "another chat works `{item}` already ({}): nothing journaled.\nIf you were started \
             for it, change nothing, say so to the user in one line, and end.",
            start.id
        )));
    }
    if !first && start.branch.as_deref() == Some(here.as_str()) {
        return Ok(None);
    }
    let course = course::now(&events);
    let conductors = course.as_ref().and_then(|c| c.worktree.as_deref()) == Some(folder.as_str());
    if conductors || !Path::new(&folder).join(".git").is_file() {
        return Err(refusal::text(&format!(
            "`{item}` is worked in a folder the app makes for its chat, and `{folder}` is the \
             project's or its conductor's own: nothing journaled.\nIf you are its worker, tell \
             the user your chat started in the wrong folder, and end."
        )));
    }
    if let Some(other) = open_starts(&events)
        .into_iter()
        .find(|s| s.id != start.id && (is_at(s, &folder) || s.branch.as_deref() == Some(&here)))
    {
        return Err(refusal::text(&format!(
            "this folder works `{}` already ({}): a run is one branch in one worktree.\nStart \
             `{item}` in a chat of its own.",
            start_item(other).map_or("", String::as_str),
            other.id
        )));
    }
    if first {
        let given = course.as_ref().and_then(|c| c.branch_of(item));
        match given {
            Some(given) => switch(root, &given.branch)?,
            None => from_main(root, &here, &report::target(config))?,
        }
    }
    let writer = Writer::here(root);
    let id = start.id.clone();
    let branch = writer.branch.clone().unwrap_or(here);
    let report = store.report_file(&branch);
    // The files first: once the event is written, the same call again finds
    // nothing to do, so a failure after it would never be made good.
    if let Some(folder) = report.parent() {
        fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    }
    let brief = store.dir().join("briefs").join(format!("{id}.md"));
    match start.branch.as_deref() {
        Some(was) if !first => rename(&brief, (was, &store.report_file(was)), (&branch, &report))?,
        _ => fill(&brief, &folder, &branch, &report)?,
    }
    let event = lock.append(
        Kind::Adopted {
            start: id.clone(),
            worktree: folder.clone(),
        },
        &writer,
    )?;
    println!(
        "`{item}` ({id}) is worked here, on branch `{branch}`. Your brief is the file `{}`: read \
         it whole before anything else, and follow it.",
        brief.to_string_lossy().replace('\\', "/")
    );
    Ok(Some(event))
}

/// `item`'s own open start, when a chat may still take it: one that waits,
/// or one a chat took.
fn waiting<'e>(events: &'e [Event], item: &str) -> Option<&'e Event> {
    open_starts(events).into_iter().find(|s| {
        matches!(&s.kind, Kind::Start { item: i, parent: None, .. } if i == item)
            && (s.branch.as_deref().is_some_and(awaits) || is_the_apps(events, &s.id))
    })
}

fn is_at(start: &Event, folder: &str) -> bool {
    matches!(&start.kind, Kind::Start { worktree, .. } if worktree == folder)
}

/// Runs git in `root`, its failure an error.
fn git(root: &Path, args: &[&str]) -> Result<String, String> {
    let out = git::run(root, args)?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned());
    }
    Err(format!(
        "`git {}` failed: {}: nothing journaled",
        args.join(" "),
        git::reason(&out)
    ))
}

/// Moves the app's new branch `here` to the current `main` it lands on:
/// the app cuts it from the base it picks, which may be behind, or the
/// conductor's own. Only a branch with no commit of its own is moved, and
/// `--keep` refuses to lose an uncommitted change.
fn from_main(root: &Path, here: &str, main: &str) -> Result<(), String> {
    let but_here = format!("--exclude={here}");
    let own = git(
        root,
        &[
            "rev-list",
            "--count",
            "HEAD",
            "--not",
            main,
            &but_here,
            "--branches",
            "--remotes",
        ],
    )?;
    if own == "0" {
        git(root, &["reset", "--quiet", "--keep", main])?;
    } else {
        eprintln!("shuyi-crew: `{here}` has {own} commits of its own: it stays where it is");
    }
    Ok(())
}

/// Switches the app's folder to `branch`, which already carries the item
/// (ticket 0120): this clone's, or `origin`'s.
fn switch(root: &Path, branch: &str) -> Result<(), String> {
    if git::has_branch(root, branch)? {
        git(root, &["switch", "--quiet", branch])?;
    } else {
        let remote = format!("{}/{branch}", crate::refs::REMOTE);
        git(
            root,
            &["switch", "--quiet", "--track", "-c", branch, &remote],
        )?;
    }
    Ok(())
}

/// Writes in the brief at `path` what its launch couldn't know.
fn fill(path: &Path, folder: &str, branch: &str, report: &Path) -> Result<(), String> {
    let at = |e: std::io::Error| format!("{}: {e}", path.display());
    let text = fs::read_to_string(path).map_err(at)?;
    let text = text
        .replace(FOLDER, folder)
        .replace(BRANCH, branch)
        .replace(REPORT, &slashed(report));
    fs::write(path, text).map_err(at)
}

/// Puts the run's new branch and report file in the brief at `path`, in
/// place of the ones it had.
fn rename(path: &Path, was: (&str, &Path), now: (&str, &Path)) -> Result<(), String> {
    let at = |e: std::io::Error| format!("{}: {e}", path.display());
    let text = fs::read_to_string(path).map_err(at)?;
    // The report's file first: its name holds the branch's.
    let text = text
        .replace(&slashed(was.1), REPORT)
        .replace(was.0, now.0)
        .replace(REPORT, &slashed(now.1));
    fs::write(path, text).map_err(at)
}

fn slashed(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An older build sweeps a start that waits for its chat, and one a chat
    /// took: neither ends the run here. A sweep of a run's real branch does.
    #[test]
    fn an_older_builds_sweep_of_a_chats_start_ends_nothing() {
        let line = |id: &str, branch: &str, rest: &str| -> Event {
            let text = format!(
                "{{\"v\":1,\"id\":\"{id}\",\"at\":1,\"branch\":\"{branch}\",\"head\":\"h\",{rest}}}"
            );
            serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"))
        };
        let awaited = awaited("0001");
        let swept = |id: &str, branch: &str| {
            let rest = format!(
                "\"kind\":\"outcome-unknown\",\"item\":\"0001\",\"start\":\"E1\",\"why\":\"branch \
                 `{branch}` is gone\""
            );
            line(id, "main", &rest)
        };
        let mut events = vec![
            line(
                "E1",
                &awaited,
                "\"kind\":\"start\",\"item\":\"0001\",\"worktree\":\"\"",
            ),
            swept("E2", &awaited),
            line(
                "E3",
                "claude/one",
                "\"kind\":\"adopted\",\"start\":\"E1\",\"worktree\":\"/w/one\"",
            ),
            swept("E4", &awaited),
        ];
        settle(&mut events);
        assert_eq!(open_starts(&events).len(), 1, "{events:?}");
        events.push(swept("E5", "claude/one"));
        settle(&mut events);
        assert!(open_starts(&events).is_empty(), "{events:?}");
    }
}
