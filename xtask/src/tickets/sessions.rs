//! `cargo xtask tickets sessions`: this repository's `commands.sessions`
//! (ticket 0066). `shuyi-crew announce` asks it, as
//! `shuyi-crew/sessions/v1` on standard input, which ticket each session
//! of the harness works, and whether that ticket is done; it answers
//! `shuyi-crew/session-items/v1` (`docs/announce.md`). Shuyi Crew decides
//! the rest: whom to tell, the message, the `Coordinated:` lines.
//!
//! It is the half of 0065's `tickets peers` (Shuyi Engine's rule, its
//! tickets 3754 and 3767) that knows this repository's conventions. A
//! session's ticket is:
//!
//! - its branch's `t<NNNN>-`, after any prefix ending in `/` (the
//!   harness's `claude/t3598-…`);
//! - else its newest pull request's title, `[NNNN] …` or `Ticket NNNN:` /
//!   `Tickets NNNN, MMMM and …:` (`tickets/README.md`, *Pull requests*);
//! - else the first id of its own title that is a ticket here.
//!
//! Its pull requests are its branch's, and the one the harness ties to it,
//! when that one's head is its branch or its branch isn't its worktree's
//! own. It is **done** when its ticket is in `tickets/done/` on
//! `origin/main`, or its pull requests are all merged or closed; **open**
//! when its ticket is open with an open pull request or none; **none** when
//! nothing names a ticket; **unknown** when the pull requests that would
//! decide couldn't be read.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::Command;

use serde::Deserialize;
use shuyi_crew::announce::{ItemState, SessionItem, SessionItemsV1, SessionQuery, SessionsV1};
use shuyi_crew::ids::repo_of;

/// What a program printed, and whether it succeeded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ran {
    /// It exited 0.
    pub ok: bool,
    /// Its exit code, when it exited with one.
    pub code: Option<i32>,
    /// Its standard output.
    pub stdout: String,
    /// Its standard error.
    pub stderr: String,
}

/// Runs a program: [`System`] for real, a fake in the tests.
pub trait Runner {
    /// `program args` in `dir`, or why it couldn't start.
    fn run(&self, dir: &Path, program: &str, args: &[&str]) -> Result<Ran, String>;
}

/// The [`Runner`] that starts the program.
#[derive(Debug, Clone, Copy, Default)]
pub struct System;

impl Runner for System {
    fn run(&self, dir: &Path, program: &str, args: &[&str]) -> Result<Ran, String> {
        let out = Command::new(program)
            .args(args)
            .current_dir(dir)
            .output()
            .map_err(|e| format!("`{program}` didn't run: {e}"))?;
        Ok(Ran {
            ok: out.status.success(),
            code: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}

/// The tickets on `origin/main`: the ids in `tickets/open/` and in
/// `tickets/done/`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Tickets {
    /// The open ones.
    pub open: BTreeSet<String>,
    /// The done ones.
    pub done: BTreeSet<String>,
}

impl Tickets {
    /// The ids of `tree`, `git ls-tree --name-only`'s lines.
    pub fn from_tree(tree: &str) -> Self {
        let mut tickets = Self::default();
        for file in tree.lines() {
            let Some((folder, name)) = file.trim().rsplit_once('/') else {
                continue;
            };
            let Some(id) = name.get(..4).filter(|id| four_digits(id)) else {
                continue;
            };
            match folder {
                "tickets/open" => tickets.open.insert(id.to_owned()),
                "tickets/done" => tickets.done.insert(id.to_owned()),
                _ => false,
            };
        }
        tickets
    }

    fn known(&self, id: &str) -> bool {
        self.open.contains(id) || self.done.contains(id)
    }
}

/// A pull request's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrState {
    /// Open.
    Open,
    /// Merged.
    Merged,
    /// Closed without a merge.
    Closed,
}

/// One pull request of this repository.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pr {
    /// Its number.
    pub number: u32,
    /// Its head branch when it is this repository's, else empty.
    pub branch: String,
    /// Its head branch's name wherever it lives: a fork's too.
    pub head: String,
    /// Open, merged or closed.
    pub state: PrState,
    /// Its title.
    pub title: String,
}

/// The answer for `queries`: `tickets` on `origin/main`, and `prs`, every
/// pull request of this repository, or `None` when they couldn't be read.
pub fn answer(queries: &[SessionQuery], tickets: &Tickets, prs: Option<&[Pr]>) -> SessionItemsV1 {
    SessionItemsV1 {
        sessions: queries.iter().map(|q| item(q, tickets, prs)).collect(),
    }
}

/// One session's row.
fn item(query: &SessionQuery, tickets: &Tickets, prs: Option<&[Pr]>) -> SessionItem {
    let row = |item: Option<&str>, state, why: String| SessionItem {
        session: query.session.clone(),
        item: item.map(str::to_owned),
        state,
        why,
    };
    // Its branch is its worktree's when said: the harness's first name for
    // it, and the `prNumber` it keeps, may be an earlier ticket's, merged
    // since. So with its worktree's branch, `pr` counts only for a pull
    // request whose head (a fork's too) has that branch's name.
    let branch = query.branch.as_deref().unwrap_or_default();
    let numbered =
        |pr: &Pr| query.pr == Some(pr.number) && (!query.worktree_branch || pr.head == branch);
    let prs: Option<Vec<&Pr>> = prs.map(|prs| {
        prs.iter()
            .filter(|pr| (!branch.is_empty() && pr.branch == branch) || numbered(pr))
            .collect()
    });
    let Some(id) = ticket_of(query, branch, tickets, prs.as_deref()) else {
        return if prs.is_none() {
            let why = "no ticket in its branch or title, and the pull requests were not read";
            row(None, ItemState::Unknown, why.to_owned())
        } else {
            let why =
                "its branch, its pull requests and its title name no ticket of this repository";
            row(None, ItemState::None, why.to_owned())
        };
    };
    let ticket = Some(id.as_str());
    if tickets.done.contains(&id) {
        let why = format!("ticket {id} is in tickets/done/ on origin/main");
        return row(ticket, ItemState::Done, why);
    }
    let Some(prs) = prs else {
        let why = format!("ticket {id} is open, and the pull requests were not read");
        return row(ticket, ItemState::Unknown, why);
    };
    let open = prs
        .iter()
        .filter(|pr| pr.state == PrState::Open)
        .min_by_key(|pr| pr.number);
    match (open, prs.iter().max_by_key(|pr| pr.number)) {
        (Some(pr), _) => {
            let why = format!("ticket {id} is open, PR #{} open", pr.number);
            row(ticket, ItemState::Open, why)
        }
        (None, Some(pr)) => {
            let state = if pr.state == PrState::Merged {
                "merged"
            } else {
                "closed"
            };
            row(
                ticket,
                ItemState::Done,
                format!("its PR #{} is {state}", pr.number),
            )
        }
        (None, None) => {
            let why = format!("ticket {id} is open, no PR yet");
            row(ticket, ItemState::Open, why)
        }
    }
}

/// The ticket `query` works: `branch`'s `t<NNNN>-` (its id is its own, on
/// `main` or not yet), else its newest pull request's title, else the
/// first id of its own title that is a ticket here.
fn ticket_of(
    query: &SessionQuery,
    branch: &str,
    tickets: &Tickets,
    prs: Option<&[&Pr]>,
) -> Option<String> {
    if let Some(id) = branch_ticket(branch) {
        return Some(id);
    }
    let mut prs: Vec<&&Pr> = prs.unwrap_or_default().iter().collect();
    prs.sort_by_key(|pr| std::cmp::Reverse(pr.number));
    if let Some(id) = prs.iter().find_map(|pr| pr_title_ticket(&pr.title)) {
        return Some(id);
    }
    query
        .title
        .as_deref()
        .map_or_else(Vec::new, title_ids)
        .into_iter()
        .find(|id| tickets.known(id))
}

/// `t<NNNN>-…`'s id, after any prefix ending in `/` (the harness's
/// `claude/t3598-…`).
pub fn branch_ticket(branch: &str) -> Option<String> {
    let last = branch.rsplit('/').next().unwrap_or(branch);
    let (id, _) = last.strip_prefix('t')?.split_once('-')?;
    four_digits(id).then(|| id.to_owned())
}

/// The ticket a pull request's title works: `[NNNN] …`, or the first of a
/// pull request that writes tickets, `Ticket NNNN: …` or `Tickets NNNN,
/// MMMM and …: …` (`tickets/README.md`, *Pull requests*). Its tickets may
/// not be on `main` yet.
pub fn pr_title_ticket(title: &str) -> Option<String> {
    let title = title.trim();
    if let Some(rest) = title.strip_prefix('[')
        && let Some((id, _)) = rest.split_once(']')
        && four_digits(id)
    {
        return Some(id.to_owned());
    }
    let rest = title
        .strip_prefix("Tickets ")
        .or_else(|| title.strip_prefix("Ticket "))?;
    let id = rest.get(..4)?;
    let next = rest[4..].chars().next();
    (four_digits(id) && matches!(next, Some(':' | ',' | ' '))).then(|| id.to_owned())
}

/// The four-digit ids a session's title names, in order. A word (letters,
/// digits, `-`, `/` and `_`) names ids when it is four digits, or several
/// joined by `-` or `/` (`3717-3718`, `3717/3718`); one joined to letters or
/// other numbers names none (`RUSTSEC-2026-0649/0650`, `2026-12-05`,
/// `t3754-peers`, `a1234`; engine ticket 3767). Nor does one after `#`
/// (`game#0265`, a pull request's `#1234`) or after the word `game`, a
/// range included (`Game 0334-0335` is the game's); a word that only ends
/// in `game` (`Minigame 3730`) is no such word.
pub fn title_ids(title: &str) -> Vec<String> {
    let chars: Vec<char> = title.chars().collect();
    let in_word = |c: char| c.is_alphanumeric() || matches!(c, '-' | '/' | '_');
    let mut ids = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if !in_word(chars[i]) {
            i += 1;
            continue;
        }
        let start = i;
        while i < chars.len() && in_word(chars[i]) {
            i += 1;
        }
        let word: String = chars[start..i].iter().collect();
        let head: String = chars[..start].iter().collect::<String>().to_lowercase();
        let head = head.trim_end().trim_end_matches('#');
        // The word `game` itself, not one that ends in it.
        let game = head.strip_suffix("game").is_some_and(|before| {
            !before
                .chars()
                .next_back()
                .is_some_and(char::is_alphanumeric)
        });
        let after_hash = chars[..start].last() == Some(&'#');
        let parts: Vec<&str> = word.split(['-', '/']).collect();
        if after_hash || game || !parts.iter().all(|p| four_digits(p)) {
            continue;
        }
        ids.extend(parts.into_iter().map(str::to_owned));
    }
    ids
}

fn four_digits(s: &str) -> bool {
    s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit())
}

/// `tickets sessions`: the sessions of `input` (`shuyi-crew/sessions/v1`)
/// against this repository at `root`, read through `runner`; the answer
/// as JSON, and warnings for standard error.
///
/// # Errors
///
/// When `input` isn't `shuyi-crew/sessions/v1`, or `origin/main`'s
/// tickets can't be read.
pub fn run(root: &Path, input: &str, runner: &dyn Runner) -> Result<(String, Vec<String>), String> {
    let asked: SessionsV1 = serde_json::from_str(input).map_err(|e| {
        format!("stdin is not shuyi-crew/sessions/v1 ({e}): `shuyi-crew announce` writes it")
    })?;
    let mut warnings = Vec::new();
    let (tickets, prs) = if asked.sessions.is_empty() {
        (Tickets::default(), Some(Vec::new()))
    } else {
        let tree = git(
            runner,
            root,
            &[
                "ls-tree",
                "-r",
                "--name-only",
                "origin/main",
                "--",
                "tickets/open",
                "tickets/done",
            ],
        )?;
        let prs = git(runner, root, &["remote", "get-url", "origin"])
            .and_then(|url| read_prs(runner, root, &repo_of(&url)));
        let prs = prs
            .map_err(|e| warnings.push(format!("the pull requests were not read: {e}")))
            .ok();
        (Tickets::from_tree(&tree), prs)
    };
    let answer = answer(&asked.sessions, &tickets, prs.as_deref());
    let out = serde_json::to_string_pretty(&answer).map_err(|e| e.to_string())? + "\n";
    Ok((out, warnings))
}

/// `git <args>` in `dir`: its stdout, or why it failed.
fn git(runner: &dyn Runner, dir: &Path, args: &[&str]) -> Result<String, String> {
    let ran = runner.run(dir, "git", args)?;
    if ran.ok {
        Ok(ran.stdout)
    } else {
        Err(format!(
            "`git {}` failed: {}",
            args.join(" "),
            ran.stderr.trim()
        ))
    }
}

/// Every pull request of `slug` from its own branches, in one paged call.
fn read_prs(runner: &dyn Runner, dir: &Path, slug: &str) -> Result<Vec<Pr>, String> {
    let endpoint = format!("repos/{slug}/pulls?state=all&per_page=100");
    let jq = ".[] | {number, branch: .head.ref, repo: .head.repo.full_name, state, \
              merged: (.merged_at != null), title} | @json";
    let args = ["api", "--paginate", endpoint.as_str(), "--jq", jq];
    let ran = runner.run(dir, "gh", &args)?;
    if !ran.ok {
        return Err(format!("`gh api {endpoint}` failed: {}", ran.stderr.trim()));
    }
    parse_prs(&ran.stdout, slug).map_err(|e| format!("`gh api {endpoint}` {e}"))
}

/// The pull requests of `slug` in [`read_prs`]' lines, one JSON object a
/// line.
pub fn parse_prs(lines: &str, slug: &str) -> Result<Vec<Pr>, String> {
    #[derive(Deserialize)]
    struct Row {
        number: u32,
        branch: String,
        repo: Option<String>,
        state: String,
        merged: bool,
        title: String,
    }
    let mut prs = Vec::new();
    for line in lines.lines().filter(|l| !l.trim().is_empty()) {
        let row: Row =
            serde_json::from_str(line).map_err(|e| format!("gave a line that is no PR ({e})"))?;
        // A fork's branch, or a deleted one, is not this repository's: its
        // name matches no session's branch, but its number is still the
        // pull request a session's `prNumber` may name.
        let branch = if row.repo.as_deref() == Some(slug) {
            row.branch.clone()
        } else {
            String::new()
        };
        let state = match (row.state.as_str(), row.merged) {
            ("open", _) => PrState::Open,
            (_, true) => PrState::Merged,
            _ => PrState::Closed,
        };
        prs.push(Pr {
            number: row.number,
            branch,
            head: row.branch,
            state,
            title: row.title,
        });
    }
    Ok(prs)
}

#[cfg(test)]
mod tests;
