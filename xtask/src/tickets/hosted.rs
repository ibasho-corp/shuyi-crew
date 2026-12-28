//! What this repository's `shuyi-crew.ron` gives the course's watcher
//! (ticket 0134, `docs/shuyi-crew-ron.md`):
//!
//! - `cargo xtask tickets pr-state <branch>`, its `land.pr_state`: where the
//!   branch's pull request stands, one word, and the commit that merged
//!   ([`pr_state`]);
//! - `cargo xtask tickets pr-wait <branch>`, its `land.pr_wait`: blocks until
//!   GitHub's event stream tells of a change to it, or [`LISTEN_TIMEOUT`]
//!   ran out ([`pr_wait`]);
//! - `cargo xtask tickets landed <id>`, its `land.landed`: the copy of a
//!   landed ticket that was never committed in this checkout goes
//!   ([`landed`]).
//!
//! `pr-wait` is `watch-own`'s listener (0113) without its loop: the watcher
//! reads the state at each exit, and listens again, itself.

use std::path::Path;

use serde::Deserialize;
use shuyi_crew::ids::repo_of;

use super::sessions::{Runner, Tickets};
use super::wait::{LISTEN_TIMED_OUT, LISTEN_TIMEOUT, PR_STATE_CHANGED, git};

/// The events that may change what `pr-ready` says (ticket 0185): merged,
/// closed, a draft or not; a push; a conflict; a finished check suite; a
/// review; a comment. GitHub has none for a commit status, a check that
/// starts or a thread resolved: the watcher's timed read is for those.
pub const EVENTS: [&str; 6] = [
    PR_STATE_CHANGED,
    "com.github.pull_request.head.changed.v1",
    "com.github.pull_request.merge_conflict.v1",
    "com.github.pull_request.check_suite.status.changed.v1",
    "com.github.pull_request.review.submitted.v1",
    "com.github.pull_request.comment.created.v1",
];

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pr {
    url: String,
    state: String,
    #[serde(default)]
    is_draft: bool,
    is_cross_repository: bool,
    #[serde(default)]
    base_ref_name: String,
    #[serde(default)]
    head_ref_oid: String,
}

/// The pull request of `origin`'s branch `branch` (never a fork's of its
/// name): the open one, else the newest.
fn of_branch(root: &Path, branch: &str, runner: &dyn Runner) -> Result<Option<Pr>, String> {
    let slug = repo_of(&git(runner, root, &["remote", "get-url", "origin"])?);
    let args = [
        "pr",
        "list",
        "--repo",
        slug.as_str(),
        "--head",
        branch,
        "--state",
        "all",
        "--limit",
        "20",
        "--json",
        "url,state,isDraft,isCrossRepository,baseRefName,headRefOid",
    ];
    let ran = runner.run(root, "gh", &args)?;
    if !ran.ok {
        return Err(format!(
            "`gh pr list --head {branch}` failed: {}",
            ran.stderr.trim()
        ));
    }
    let mut prs: Vec<Pr> = serde_json::from_str(&ran.stdout)
        .map_err(|e| format!("`gh pr list --head {branch}` gave no list ({e})"))?;
    prs.retain(|pr| !pr.is_cross_repository);
    let at = prs.iter().position(|pr| pr.state == "OPEN").unwrap_or(0);
    Ok((at < prs.len()).then(|| prs.swap_remove(at)))
}

/// `open`, `draft`, `merged`, `closed` or `none`: where `branch`'s pull request
/// stands. After `merged`, a line `head <commit>`: its commit that merged,
/// which frees a land lock of a push it has (ticket 0252); left out for one
/// merged into another branch than `main`, whose push isn't on `main`.
///
/// # Errors
///
/// `git` or `gh` failed, or answered no state: why.
pub fn pr_state(root: &Path, branch: &str, runner: &dyn Runner) -> Result<String, String> {
    let word = |w: &str| Ok(w.to_owned());
    match of_branch(root, branch, runner)? {
        None => word("none"),
        Some(pr) => match pr.state.as_str() {
            "OPEN" if pr.is_draft => word("draft"),
            "OPEN" => word("open"),
            "MERGED" if pr.base_ref_name == "main" && !pr.head_ref_oid.is_empty() => {
                Ok(format!("merged\nhead {}", pr.head_ref_oid))
            }
            "MERGED" => word("merged"),
            "CLOSED" => word("closed"),
            other => Err(format!("{} is {other}, no state known here", pr.url)),
        },
    }
}

/// Blocks until something about `branch`'s open pull request changed, or
/// for [`LISTEN_TIMEOUT`]. What it heard isn't said: the caller looks.
///
/// # Errors
///
/// No open pull request to listen for, or `gh` can't listen (none of its
/// versions before 2.108 can): why. The watcher then reads on time alone.
pub fn pr_wait(root: &Path, branch: &str, runner: &dyn Runner) -> Result<(), String> {
    let pr = of_branch(root, branch, runner)?
        .filter(|pr| pr.state == "OPEN")
        .ok_or_else(|| format!("`{branch}` has no open pull request to listen for"))?;
    let events = EVENTS.join(",");
    let listen = [
        "event",
        "listen",
        "--resource",
        pr.url.as_str(),
        "--event",
        events.as_str(),
        "--timeout",
        LISTEN_TIMEOUT,
    ];
    let ran = runner.run(root, "gh", &listen)?;
    if ran.ok || ran.code == Some(LISTEN_TIMED_OUT) {
        Ok(())
    } else {
        Err(format!("`gh event listen` failed: {}", ran.stderr.trim()))
    }
}

/// Removes each `tickets/open/<id>-*.md` of the checkout `root` that git
/// doesn't track there, once `origin/main` has the ticket in
/// `tickets/done/`: the copy a ticket was planned from before it was on
/// `main`, which would else be listed as work for good. Any other is left.
/// What it did, a line each.
///
/// # Errors
///
/// `git` failed, or a file couldn't be read or removed: why.
pub fn landed(root: &Path, id: &str, runner: &dyn Runner) -> Result<Vec<String>, String> {
    let open = root.join("tickets").join("open");
    let said = |e: std::io::Error| format!("{}: {e}", open.display());
    let mut names = Vec::new();
    for entry in std::fs::read_dir(&open).map_err(said)? {
        let name = entry.map_err(said)?.file_name();
        let name = name.to_string_lossy().into_owned();
        if name.starts_with(&format!("{id}-"))
            && Path::new(&name).extension().is_some_and(|e| e == "md")
        {
            names.push(name);
        }
    }
    names.sort();
    if names.is_empty() {
        return Ok(Vec::new());
    }
    let tree = git(
        runner,
        root,
        &[
            "ls-tree",
            "-r",
            "--name-only",
            "origin/main",
            "--",
            "tickets/done",
        ],
    )?;
    let done = Tickets::from_tree(&tree).done.contains(id);
    let mut lines = Vec::new();
    for name in names {
        let path = format!("tickets/open/{name}");
        let tracked = !git(runner, root, &["ls-files", "--", &path])?
            .trim()
            .is_empty();
        lines.push(if tracked {
            let changed = !git(runner, root, &["status", "--porcelain", "--", &path])?
                .trim()
                .is_empty();
            let how = if changed {
                "tracked here, with changes"
            } else {
                "tracked here: a merge of main moves it"
            };
            format!("left {path}: {how}")
        } else if !done {
            format!("left {path}: {id} isn't in tickets/done/ on origin/main")
        } else {
            std::fs::remove_file(open.join(&name)).map_err(|e| format!("{path}: {e}"))?;
            format!("removed {path}: {id} is done on origin/main")
        });
    }
    Ok(lines)
}

/// Gives the running program one more name beside its own on Windows, so a
/// build can replace it while it listens for minutes: Windows refuses to
/// remove the last name of a program that runs (ticket 0209's finding).
/// Names left by listeners that ended go first. Nothing depends on it, so
/// what fails is let be.
pub fn stay_replaceable() {
    const NAME: &str = "xtask-listening-";
    if !cfg!(windows) {
        return;
    }
    let Ok(me) = std::env::current_exe() else {
        return;
    };
    let Some(folder) = me.parent() else {
        return;
    };
    for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(NAME) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    let _ = std::fs::hard_link(
        &me,
        folder.join(format!("{NAME}{}.exe", std::process::id())),
    );
}

#[cfg(test)]
mod tests;
