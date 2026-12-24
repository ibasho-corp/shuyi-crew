//! `cargo xtask ticket start|claim|done`: the exact git steps of starting,
//! claiming and archiving one of this repository's tickets (ticket 0027),
//! which the `work-ticket` skill's steps 2 and 5 call. The judgement
//! (which ticket, what to do when one is taken) stays in the skill.
//!
//! - [`start`]: fetch, then report the ticket taken by a branch checked
//!   out in another worktree, an `origin/t<NNNN>-*` branch or an open PR
//!   `[NNNN] …`; otherwise resume its branch here, or create
//!   `t<NNNN>-<slug>` from `origin/main` and commit `status: in-progress`
//!   with a claim token. On this worktree's own branch with the ticket
//!   still `todo` (a branch a conductor's `step` made), it writes that
//!   commit there (ticket 0129), whatever the branch's name when the
//!   branch itself carries the ticket (ticket 0149). `named` (a ticket the user named) skips the
//!   origin-branch and PR checks and resumes on the pushed branch.
//! - [`holds`] and [`taken`]: the one rule of a taken ticket, which
//!   `start`, `ticket taken`, `tickets ready` and `tickets graph` share
//!   (ticket 0078).
//! - [`claim`]: the leased push that creates the branch on origin only if
//!   origin has none of that name; a branch origin has that this one
//!   builds on is pushed plainly, never with a force.
//! - [`done`]: `status: done`, `completed:`, `git mv` into
//!   `tickets/done/`, and the ticket lint.
//!
//! Each works on the worktree it is run in, not on this checkout: a
//! session runs it from its own worktree.

use std::collections::BTreeMap;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use shuyi_crew::git;

use crate::ids::{parse_id, repo_of};
use crate::ticket_lint::{self, EngineTickets, Report};

/// The exit code of a ticket another session has taken: distinct from an
/// error's 1 and bad usage's 2.
pub const TAKEN_EXIT: u8 = 3;

/// What [`start`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Start {
    /// It committed the claim token on this branch, which it created or
    /// found here with the ticket still `todo`.
    Started(String),
    /// It switched to this branch (or was on it), and committed nothing.
    Resumed(String),
    /// Another session has the ticket: what holds it.
    Taken(String),
}

impl Start {
    /// The line `ticket start` prints.
    pub fn line(&self) -> String {
        match self {
            Self::Started(branch) => format!("started {branch}"),
            Self::Resumed(branch) => format!("resumed {branch}"),
            Self::Taken(what) => format!("taken by {what}"),
        }
    }
}

/// What [`claim`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Claim {
    /// Origin has this branch at this worktree's commit.
    Claimed(String),
    /// Origin has the branch at another commit: what it is at.
    Taken(String),
}

impl Claim {
    /// The line `ticket claim` prints.
    pub fn line(&self) -> String {
        match self {
            Self::Claimed(branch) => format!("claimed {branch}"),
            Self::Taken(what) => format!("taken by {what}"),
        }
    }
}

/// `git args` in `dir`, its output trimmed.
fn git(dir: &Path, args: &[&str]) -> Result<String, String> {
    git::text(dir, args)
}

/// The branch prefix of ticket `id`: `t<NNNN>-`.
fn prefix(id: &str) -> String {
    format!("t{id}-")
}

/// The refs under `pattern`, short names with `strip` taken off.
fn refs(dir: &Path, pattern: &str, strip: &str) -> Result<Vec<String>, String> {
    let out = git(
        dir,
        &[
            "for-each-ref",
            "--format=%(refname)",
            "--sort=refname",
            pattern,
        ],
    )?;
    Ok(out
        .lines()
        .filter_map(|r| r.strip_prefix(strip))
        .map(str::to_owned)
        .collect())
}

/// Each worktree of the clone: its path, and the branch checked out there.
fn worktrees(dir: &Path) -> Result<Vec<(String, Option<String>)>, String> {
    let out = git(dir, &["worktree", "list", "--porcelain"])?;
    let mut list = Vec::new();
    for block in out.split("\n\n") {
        let mut path = None;
        let mut branch = None;
        for line in block.lines() {
            if let Some(p) = line.strip_prefix("worktree ") {
                path = Some(p.to_owned());
            } else if let Some(b) = line.strip_prefix("branch refs/heads/") {
                branch = Some(b.to_owned());
            }
        }
        if let Some(path) = path {
            list.push((path, branch));
        }
    }
    Ok(list)
}

/// Whether two worktree paths as git prints them name one folder.
fn same_path(a: &str, b: &str) -> bool {
    let norm = |p: &str| p.replace('\\', "/").trim_end_matches('/').to_owned();
    if cfg!(windows) {
        norm(a).eq_ignore_ascii_case(&norm(b))
    } else {
        norm(a) == norm(b)
    }
}

/// What holds a ticket another session has taken (ticket 0078).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hold {
    /// Origin has this branch: `t<NNNN>-*`, or one of another name with
    /// the ticket in progress on it.
    Branch(String),
    /// An open PR titled `[NNNN] …`: its number and head branch.
    Review {
        /// The PR's number.
        number: u64,
        /// Its head branch.
        head: String,
    },
}

impl Hold {
    /// Why the ticket isn't ready, as `tickets graph`'s `reason` and
    /// `ticket taken` say it: `taken: origin/<branch>` or `in review: #<n>`.
    pub fn reason(&self) -> String {
        match self {
            Self::Branch(branch) => format!("taken: origin/{branch}"),
            Self::Review { number, .. } => format!("in review: #{number}"),
        }
    }

    /// What holds it, as `ticket start`'s `taken by <what>` says it.
    fn what(&self) -> String {
        match self {
            Self::Branch(branch) => format!("origin/{branch}"),
            Self::Review { number, head } => format!("open PR #{number} ({head})"),
        }
    }
}

/// The ticket id of a branch `t<NNNN>-…`.
fn id_of_branch(branch: &str) -> Option<&str> {
    let (number, rest) = branch.strip_prefix('t')?.split_once('-')?;
    (number.len() == 4 && parse_id(number).is_some() && !rest.is_empty()).then_some(number)
}

/// The ticket id of a PR title `[NNNN] …`.
fn id_of_title(title: &str) -> Option<&str> {
    let (number, _) = title.strip_prefix('[')?.split_once(']')?;
    (number.len() == 4 && parse_id(number).is_some()).then_some(number)
}

/// The ticket's path in `tickets/open/` at `rev`, if it is there.
fn file_at(dir: &Path, rev: &str, id: &str) -> Result<Option<String>, String> {
    let names = git(dir, &["ls-tree", "--name-only", rev, "tickets/open/"])?;
    let start = format!("tickets/open/{id}-");
    Ok(names
        .lines()
        .find(|n| n.starts_with(&start) && Path::new(n).extension().is_some_and(|e| e == "md"))
        .map(str::to_owned))
}

/// Whether `branch` is named for a ticket other than `id`: it may hold
/// `id`'s file only because it was cut from `main` or merged another
/// branch, so it carries `id` only when `main` lacks it.
fn is_anothers(branch: &str, id: &str) -> bool {
    id_of_branch(branch).is_some_and(|own| own != id)
}

/// Each ticket in progress on one of `branches` (names under `base`), as
/// `(id, branch)`: a ticket is worked there whatever the branch's name
/// (ticket 0149).
fn in_progress(
    dir: &Path,
    base: &str,
    branches: &[String],
) -> Result<Vec<(String, String)>, String> {
    let mut found = Vec::new();
    // A command line has a length limit: some branches at a time.
    for some in branches.chunks(100) {
        let revs: Vec<String> = some.iter().map(|b| format!("{base}{b}")).collect();
        let mut args = vec!["grep", "-l", "--full-name", "-e", "^status: in-progress"];
        args.extend(revs.iter().map(String::as_str));
        args.extend(["--", ":/tickets/open/"]);
        let out = git::run(dir, &args)?;
        match out.status.code() {
            Some(0) => {}
            Some(1) => continue,
            _ => {
                return Err(format!(
                    "the branches' tickets can't be read: {}",
                    git::reason(&out)
                ));
            }
        }
        for line in String::from_utf8_lossy(&out.stdout).lines() {
            let Some((rev, path)) = line.split_once(':') else {
                continue;
            };
            let Some(branch) = rev.strip_prefix(base) else {
                continue;
            };
            let Some((id, _)) = path
                .strip_prefix("tickets/open/")
                .and_then(|n| n.split_once('-'))
            else {
                continue;
            };
            // The words may stand in the ticket's body, not its frontmatter.
            if parse_id(id).is_none()
                || field(&git(dir, &["show", line])?, "status") != Some("in-progress")
                || (is_anothers(branch, id) && file_at(dir, "origin/main", id)?.is_some())
            {
                continue;
            }
            found.push((id.to_owned(), branch.to_owned()));
        }
    }
    Ok(found)
}

/// How far a ticket is on the branch that carries it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Carried {
    /// Its start is still to write.
    Todo,
    /// It is started there.
    InProgress,
}

/// Whether this worktree's branch `here`, of a name that isn't the
/// ticket's own, carries ticket `id` (ticket 0149): the ticket is open at
/// its head, and in progress, or missing on `origin/main`, or the branch
/// has commits `origin/main` lacks. A branch still at `main`'s commits
/// (a new session's) carries nothing of its own, and `main` never does.
fn carried(dir: &Path, here: &str, id: &str) -> Result<Option<Carried>, String> {
    if here == "main" {
        return Ok(None);
    }
    let Some(path) = file_at(dir, "HEAD", id)? else {
        return Ok(None);
    };
    let on_main = file_at(dir, "origin/main", id)?.is_some();
    if on_main && is_anothers(here, id) {
        return Ok(None);
    }
    let text = git(dir, &["show", &format!("HEAD:{path}")])?;
    Ok(match field(&text, "status") {
        Some("in-progress") => Some(Carried::InProgress),
        Some("todo") if !on_main || !is_ancestor(dir, "HEAD", "origin/main")? => {
            Some(Carried::Todo)
        }
        _ => None,
    })
}

/// Whether `old` is `new` or a commit `new` builds on; a commit this
/// clone doesn't have is none.
fn is_ancestor(dir: &Path, old: &str, new: &str) -> Result<bool, String> {
    let out = git::run(dir, &["merge-base", "--is-ancestor", old, new])?;
    Ok(out.status.success())
}

/// Every ticket another session has taken, by id: the one rule `tickets
/// ready`, `tickets graph`, `ticket taken` and `ticket start` share
/// (ticket 0078). A ticket is taken when origin has a branch `t<NNNN>-*`
/// (read as last fetched) or a branch of another name on which the ticket
/// is in progress (ticket 0149), or an open PR is titled `[NNNN] …` (read with
/// the program `gh`), unless that branch is checked out in a worktree of
/// this clone: this clone's own run, a conductor's worker or one that
/// crashed and will be resumed. A branch holds before a PR. When `gh`
/// can't answer, the PRs go unchecked with one warning: it fails open.
pub fn holds(dir: &Path, gh: &str) -> Result<(BTreeMap<String, Hold>, Vec<String>), String> {
    let mine: Vec<String> = worktrees(dir)?.into_iter().filter_map(|(_, b)| b).collect();
    let mut held = BTreeMap::new();
    for branch in refs(dir, "refs/remotes/origin/t*", "refs/remotes/origin/")? {
        if mine.contains(&branch) {
            continue;
        }
        if let Some(id) = id_of_branch(&branch) {
            held.entry(id.to_owned())
                .or_insert_with(|| Hold::Branch(branch.clone()));
        }
    }
    let mut others = refs(dir, "refs/remotes/origin/", "refs/remotes/origin/")?;
    others.retain(|b| b != "HEAD" && b != "main" && !mine.contains(b));
    for (id, branch) in in_progress(dir, "refs/remotes/origin/", &others)? {
        held.entry(id).or_insert(Hold::Branch(branch));
    }
    let mut warnings = Vec::new();
    match open_prs(dir, gh) {
        Ok(prs) => {
            for (number, title, head) in prs {
                if mine.contains(&head) {
                    continue;
                }
                if let Some(id) = id_of_title(&title) {
                    held.entry(id.to_owned())
                        .or_insert(Hold::Review { number, head });
                }
            }
        }
        Err(e) => warnings.push(format!("the open PRs weren't checked: {e}")),
    }
    Ok((held, warnings))
}

/// What holds ticket `id`, by [`holds`]' rule, and its warnings.
pub fn taken(dir: &Path, id: &str, gh: &str) -> Result<(Option<Hold>, Vec<String>), String> {
    parse_id(id).ok_or_else(|| format!("`{id}` isn't a ticket id"))?;
    let (mut held, warnings) = holds(dir, gh)?;
    Ok((held.remove(id), warnings))
}

/// The open PRs of origin's repository, each `(number, title, head
/// branch)`, read with the program `gh`.
fn open_prs(dir: &Path, gh: &str) -> Result<Vec<(u64, String, String)>, String> {
    let repo = repo_of(&git(dir, &["remote", "get-url", "origin"])?);
    let out = Command::new(gh)
        .args([
            "pr",
            "list",
            "--repo",
            &repo,
            "--state",
            "open",
            "--limit",
            "1000",
            "--json",
            "number,title,headRefName",
        ])
        .current_dir(dir)
        .output()
        .map_err(|e| format!("`{gh}` didn't run: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "`{gh} pr list` failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let prs: serde_json::Value = serde_json::from_slice(&out.stdout)
        .map_err(|e| format!("`{gh} pr list` answered no JSON: {e}"))?;
    Ok(prs
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|pr| {
            let text = |key: &str| {
                pr.get(key)
                    .and_then(serde_json::Value::as_str)
                    .map(str::to_owned)
            };
            Some((
                pr.get("number")?.as_u64()?,
                text("title")?,
                text("headRefName").unwrap_or_default(),
            ))
        })
        .collect())
}

/// Sets the frontmatter field `key` to `value` in a ticket's text, keeping
/// its line endings; `None` when the frontmatter has no such field.
pub fn set_field(text: &str, key: &str, value: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len() + value.len());
    let mut fences = 0;
    let mut found = false;
    let field = format!("{key}:");
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        let ending = &line[body.len()..];
        if body == "---" {
            fences += 1;
        }
        if fences == 1 && !found && body.starts_with(&field) {
            found = true;
            out.push_str(&field);
            if !value.is_empty() {
                out.push(' ');
                out.push_str(value);
            }
            out.push_str(ending);
        } else {
            out.push_str(line);
        }
    }
    found.then_some(out)
}

/// The frontmatter field `key`'s value, trimmed.
fn field<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let field = format!("{key}:");
    text.lines()
        .skip_while(|l| l.trim_end() != "---")
        .skip(1)
        .take_while(|l| l.trim_end() != "---")
        .find_map(|l| l.strip_prefix(&field))
        .map(str::trim)
}

/// A claim token: 16 hex characters, random enough that two sessions of
/// one author starting one ticket in one second make two commits.
pub fn token() -> String {
    let mut hasher = RandomState::new().build_hasher();
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    hasher.write_u128(nanos);
    hasher.write_u32(std::process::id());
    format!("{:016x}", hasher.finish())
}

/// `ticket start <id>`: see the module's docs. `gh` is the program that
/// lists the open PRs; when it fails, the PR check is a warning.
pub fn start(dir: &Path, id: &str, named: bool, gh: &str) -> Result<(Start, Vec<String>), String> {
    parse_id(id).ok_or_else(|| format!("`{id}` isn't a ticket id"))?;
    let mut warnings = Vec::new();
    git(dir, &["fetch", "--prune", "origin"])?;
    let root = git::toplevel(dir)?;
    let prefix = prefix(id);
    let here = git::current_branch(dir)?;

    let others: Vec<(String, String)> = worktrees(dir)?
        .into_iter()
        .filter(|(path, _)| !same_path(path, &root))
        .filter_map(|(path, branch)| Some((path, branch?)))
        .collect();
    let there = |(path, branch): &(String, String)| {
        Start::Taken(format!("the worktree {path} (branch {branch})"))
    };
    if let Some(other) = others.iter().find(|(_, b)| b.starts_with(&prefix)) {
        return Ok((there(other), warnings));
    }
    let local = refs(dir, &format!("refs/heads/{prefix}*"), "refs/heads/")?;
    let remote = refs(
        dir,
        &format!("refs/remotes/origin/{prefix}*"),
        "refs/remotes/origin/",
    )?;

    // This worktree's own branch: a start made here, pushed or not, or a
    // branch something else made for the ticket (a conductor's `step`),
    // on which the ticket is still `todo` and the start is still to write
    // (ticket 0129).
    if let Some(here) = here.clone().filter(|b| b.starts_with(&prefix)) {
        if named && remote.contains(&here) {
            fast_forward(dir, &here)?;
        }
        if let Some(path) = todo_here(dir, &root, id)? {
            commit_start(&root, id, &path)?;
            return Ok((Start::Started(here), warnings));
        }
        return Ok((Start::Resumed(here), warnings));
    }

    // A branch of another name that carries the ticket, such as a pull
    // request's a course was given (ticket 0149).
    let given = match &here {
        Some(here) => given_here(dir, here, id, named)?,
        None => None,
    };
    if let (Some(here), Some(Carried::InProgress)) = (&here, given) {
        return Ok((Start::Resumed(here.clone()), warnings));
    }
    let checked_out: Vec<String> = others.iter().map(|(_, b)| b.clone()).collect();
    if let Some((_, branch)) = in_progress(dir, "refs/heads/", &checked_out)?
        .iter()
        .find(|(ticket, _)| ticket == id)
        && let Some(other) = others.iter().find(|(_, b)| b == branch)
    {
        return Ok((there(other), warnings));
    }
    if !named {
        let (hold, found) = taken(dir, id, gh)?;
        warnings.extend(found);
        if let Some(hold) = hold {
            return Ok((Start::Taken(hold.what()), warnings));
        }
    }
    if let (Some(here), Some(Carried::Todo)) = (here, given) {
        let path = todo_here(dir, &root, id)?
            .ok_or_else(|| format!("ticket {id} isn't `status: todo` on {here}"))?;
        commit_start(&root, id, &path)?;
        return Ok((Start::Started(here), warnings));
    }
    clean(dir)?;
    if let Some(branch) = local.first() {
        git(dir, &["switch", "--quiet", branch])?;
        if remote.contains(branch) {
            fast_forward(dir, branch)?;
        }
        return Ok((Start::Resumed(branch.clone()), warnings));
    }
    if let Some(branch) = remote.first() {
        let tracking = format!("origin/{branch}");
        git(
            dir,
            &["switch", "--quiet", "--track", "-c", branch, &tracking],
        )?;
        return Ok((Start::Resumed(branch.clone()), warnings));
    }

    // No branch of the ticket's name: one of another name on which it is
    // in progress still has it, named or not.
    if let Some(branch) = worked_elsewhere(dir, id)? {
        return Ok((Start::Taken(branch), warnings));
    }
    Ok((start_from_main(dir, &root, id)?, warnings))
}

/// [`carried`], after a `named` ticket's branch is moved to origin's tip.
fn given_here(dir: &Path, here: &str, id: &str, named: bool) -> Result<Option<Carried>, String> {
    let state = carried(dir, here, id)?;
    if state.is_some() && named && git::has_ref(dir, &format!("refs/remotes/origin/{here}"))? {
        fast_forward(dir, here)?;
        return carried(dir, here, id);
    }
    Ok(state)
}

/// The branch, local or origin's, on which ticket `id` is in progress.
fn worked_elsewhere(dir: &Path, id: &str) -> Result<Option<String>, String> {
    for (base, shown) in [("refs/heads/", ""), ("refs/remotes/origin/", "origin/")] {
        let mut branches = refs(dir, base, base)?;
        branches.retain(|b| b != "HEAD" && b != "main");
        let found = in_progress(dir, base, &branches)?;
        if let Some((_, branch)) = found.iter().find(|(ticket, _)| ticket == id) {
            return Ok(Some(format!("{shown}{branch}")));
        }
    }
    Ok(None)
}

/// Creates `t<NNNN>-<slug>` from `origin/main` here and commits the start.
fn start_from_main(dir: &Path, root: &str, id: &str) -> Result<Start, String> {
    let path = file_at(dir, "origin/main", id)?
        .ok_or_else(|| format!("ticket {id} isn't in tickets/open/ on origin/main"))?;
    let on_main = git(dir, &["show", &format!("origin/main:{path}")])?;
    if field(&on_main, "status") != Some("todo") {
        return Err(format!(
            "{path} on origin/main isn't `status: todo`, so it isn't started"
        ));
    }
    let slug = path
        .trim_end_matches(".md")
        .trim_start_matches(&format!("tickets/open/{id}-"));
    let branch = format!("{}{slug}", prefix(id));
    git(
        dir,
        &[
            "switch",
            "--quiet",
            "--no-track",
            "-c",
            &branch,
            "origin/main",
        ],
    )?;
    commit_start(root, id, &path)?;
    Ok(Start::Started(branch))
}

/// The path of the ticket's file in `tickets/open/` at this worktree's
/// `HEAD`, when its `status` there is `todo`: the ticket's branch exists
/// and its start isn't written. `None` when the ticket is started, or
/// isn't open here. A ticket file with uncommitted changes is an error:
/// the start commit would carry them.
fn todo_here(dir: &Path, root: &str, id: &str) -> Result<Option<String>, String> {
    let Some(path) = file_at(dir, "HEAD", id)? else {
        return Ok(None);
    };
    let committed = git(dir, &["show", &format!("HEAD:{path}")])?;
    if field(&committed, "status") != Some("todo") {
        return Ok(None);
    }
    let changed = git(Path::new(root), &["status", "--porcelain", "--", &path])?;
    if !changed.is_empty() {
        return Err(format!(
            "{path} has uncommitted changes; commit or set them aside before the start is written"
        ));
    }
    Ok(Some(path))
}

/// Sets `status: in-progress` in the ticket at `path` and commits it,
/// alone, as `[NNNN] Start (claim <token>)`.
fn commit_start(root: &str, id: &str, path: &str) -> Result<(), String> {
    let full = PathBuf::from(root).join(path);
    let text = std::fs::read_to_string(&full)
        .map_err(|e| format!("{} can't be read: {e}", full.display()))?;
    let text = set_field(&text, "status", "in-progress")
        .ok_or_else(|| format!("{path} has no `status:` field"))?;
    std::fs::write(&full, text).map_err(|e| format!("{} can't be written: {e}", full.display()))?;
    git(Path::new(root), &["add", "--", path])?;
    let message = format!("[{id}] Start (claim {})", token());
    git(
        Path::new(root),
        &["commit", "--quiet", "-m", &message, "--", path],
    )?;
    Ok(())
}

/// Refuses a worktree with changes to tracked files: a switch would carry
/// them onto the ticket's branch.
fn clean(dir: &Path) -> Result<(), String> {
    let changed = git(dir, &["status", "--porcelain", "--untracked-files=no"])?;
    if changed.is_empty() {
        Ok(())
    } else {
        Err(format!(
            "this worktree has uncommitted changes; commit or set them aside first:\n{changed}"
        ))
    }
}

/// Moves the checked-out `branch` to origin's tip, fast-forward only: a
/// branch that has diverged from origin's is left as it is, an error.
fn fast_forward(dir: &Path, branch: &str) -> Result<(), String> {
    let origin = format!("origin/{branch}");
    git(dir, &["merge", "--quiet", "--ff-only", &origin]).map_err(|e| {
        format!("{branch} and {origin} have diverged; left as they are, for the user: {e}")
    })?;
    Ok(())
}

/// `ticket claim <id>`: pushes this worktree's ticket branch to origin
/// only if origin has no branch of its name, or has it at a commit this
/// one builds on (a given branch with its pull request, ticket 0149): then
/// the push is a plain fast-forward, never a force. Run after `AGENTS.md` rule
/// 9's checks.
pub fn claim(dir: &Path, id: &str) -> Result<Claim, String> {
    parse_id(id).ok_or_else(|| format!("`{id}` isn't a ticket id"))?;
    let branch = git::branch(dir)?;
    if !branch.starts_with(&prefix(id)) && carried(dir, &branch, id)? != Some(Carried::InProgress) {
        return Err(format!(
            "this worktree is on {branch}, not ticket {id}'s branch: run `cargo xtask ticket start {id}` first"
        ));
    }
    let on_origin = || -> Result<Option<String>, String> {
        let name = format!("refs/heads/{branch}");
        let listed = git(dir, &["ls-remote", "origin", &name])?;
        Ok(listed.split_whitespace().next().map(str::to_owned))
    };
    let taken = |sha: &str| {
        Claim::Taken(format!(
            "origin/{branch} at {}",
            sha.get(..12).unwrap_or(sha)
        ))
    };
    let lease = format!("--force-with-lease=refs/heads/{branch}:");
    let mut args = vec!["push", "--quiet", "--set-upstream"];
    match on_origin().map_err(|e| format!("origin's branches can't be read: {e}"))? {
        // Only if origin still has none when the push arrives.
        None => args.push(&lease),
        Some(sha) if is_ancestor(dir, &sha, "HEAD")? => {}
        Some(sha) => return Ok(taken(&sha)),
    }
    args.extend(["origin", &branch]);
    let out = git::run(dir, &args)?;
    if out.status.success() {
        return Ok(Claim::Claimed(branch));
    }
    let refused = git::reason(&out);
    let head = git(dir, &["rev-parse", "HEAD"])?;
    match on_origin()
        .map_err(|e| format!("the push failed ({refused}), and origin can't say why: {e}"))?
    {
        Some(sha) if sha == head => Ok(Claim::Claimed(branch)),
        Some(sha) if !is_ancestor(dir, &sha, "HEAD")? => Ok(taken(&sha)),
        _ => Err(format!("the push failed: {refused}")),
    }
}

/// What [`done`] did: the ticket's new path and the ticket lint's report.
#[derive(Debug)]
pub struct Done {
    /// `tickets/done/<file>`, from the worktree's root.
    pub path: String,
    /// The ticket lint on the worktree's `tickets/`.
    pub lint: Report,
}

/// `ticket done <id>`: sets `status: done` and `completed: <date>`, moves
/// the ticket with `git mv` into `tickets/done/` and runs the ticket lint
/// on the worktree's `tickets/`.
pub fn done(dir: &Path, id: &str, date: &str, engine: &dyn EngineTickets) -> Result<Done, String> {
    parse_id(id).ok_or_else(|| format!("`{id}` isn't a ticket id"))?;
    if !is_date(date) {
        return Err(format!("`{date}` isn't a date YYYY-MM-DD"));
    }
    let root = PathBuf::from(git::toplevel(dir)?);
    let open = root.join("tickets/open");
    let start = format!("{id}-");
    let file = std::fs::read_dir(&open)
        .map_err(|e| format!("{} can't be read: {e}", open.display()))?
        .filter_map(Result::ok)
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .find(|n| n.starts_with(&start) && Path::new(n).extension().is_some_and(|e| e == "md"))
        .ok_or_else(|| format!("ticket {id} isn't in tickets/open/"))?;
    let full = open.join(&file);
    let text = std::fs::read_to_string(&full)
        .map_err(|e| format!("{} can't be read: {e}", full.display()))?;
    let text = set_field(&text, "status", "done")
        .ok_or_else(|| format!("tickets/open/{file} has no `status:` field"))?;
    let text = set_field(&text, "completed", date)
        .ok_or_else(|| format!("tickets/open/{file} has no `completed:` field"))?;
    std::fs::write(&full, text).map_err(|e| format!("{} can't be written: {e}", full.display()))?;
    let from = format!("tickets/open/{file}");
    let to = format!("tickets/done/{file}");
    std::fs::create_dir_all(root.join("tickets/done"))
        .map_err(|e| format!("tickets/done/ can't be made: {e}"))?;
    git(&root, &["mv", &from, &to])?;
    git(&root, &["add", "--", &to])?;
    let lint = ticket_lint::lint(&root.join("tickets"), engine);
    Ok(Done { path: to, lint })
}

/// Whether `text` is `YYYY-MM-DD`.
fn is_date(text: &str) -> bool {
    let b = text.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter()
            .enumerate()
            .all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit())
}

/// Today's date, UTC, as `YYYY-MM-DD`.
pub fn today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    date_of_days(i64::try_from(secs / 86_400).unwrap_or(0))
}

/// The date `days` days after 1970-01-01, as `YYYY-MM-DD` (Howard
/// Hinnant's `civil_from_days`).
pub fn date_of_days(days: i64) -> String {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_from_days() {
        assert_eq!(date_of_days(0), "1970-01-01");
        assert_eq!(date_of_days(59), "1970-03-01");
        assert_eq!(date_of_days(11_016), "2000-02-29");
        assert_eq!(date_of_days(20_804), "2026-12-17");
        assert!(is_date(&today()));
    }

    #[test]
    fn set_field_keeps_line_endings_and_the_body() {
        let text = "---\r\nstatus: todo\r\ncompleted:\r\n---\r\n\r\nstatus: body\r\n";
        let out = set_field(text, "status", "done").unwrap_or_default();
        let out = set_field(&out, "completed", "2026-12-17").unwrap_or_default();
        assert_eq!(
            out,
            "---\r\nstatus: done\r\ncompleted: 2026-12-17\r\n---\r\n\r\nstatus: body\r\n"
        );
        assert_eq!(set_field("---\nid: 1\n---\nx: y\n", "x", "z"), None);
        assert_eq!(field(&out, "status"), Some("done"));
    }

    #[test]
    fn tokens_are_sixteen_hex_and_differ() {
        let (a, b) = (token(), token());
        assert_eq!(a.len(), 16);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }
}
