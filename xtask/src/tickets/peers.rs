//! `cargo xtask tickets peers [--me <session>] [--json] [--all-repositories]`:
//! which of the harness's sessions a session's `[shuyi-intent]` reaches, and
//! why each other one doesn't (ticket 0065).
//!
//! The interim copy of Shuyi Engine's `cargo xtask tickets peers` (its
//! tickets 3729, 3754 and 3767), ported here, not depended on: ticket 0066
//! replaces it with the mechanism Shuyi Crew vends. Its messages keep the
//! engine's shapes, so the two read each other.
//!
//! It reads the session list as JSON on stdin (an array, one object a
//! session: `sessionId` or `id`, `name`, `cwd`, `branch`, `title`, `state`,
//! `prNumber`, any of them missing, other fields ignored), the shape the desktop app's
//! `list_sessions` gives. A session is told when it works an open ticket of
//! this repository. It is left out, with its reason:
//!
//! - **another repository:** its `cwd` is in no worktree of this repository
//!   (`git worktree list --porcelain`) nor of one listed in git's config
//!   `shuyi-crew.peers.repository` (off by default, as the engine's
//!   `shuyi.peers.repository` is);
//! - **no ticket:** its branch (`t<NNNN>-`), its branch's PR's title and its
//!   own title name no ticket of its repository. Its branch is its
//!   worktree's own, from `git worktree list --porcelain`, when no other
//!   listed session shares that worktree: the harness keeps a session's
//!   first branch name after a rename (engine ticket 3767);
//! - **done:** its ticket is in `tickets/done/` on `origin/main`, or its
//!   PRs (its branch's, and the one `prNumber` names) are all merged or
//!   closed;
//! - **itself:** the session `--me` names.
//!
//! A session it can't place (no `cwd`, or its repository's PRs unread) is
//! **unknown**, never told.
//!
//! [`eligible`] is the rule, pure: no I/O, and it calls nothing of xtask
//! outside this file, so the journal's addressing (engine ticket 3730, and
//! here 0066) can take it whole. [`run`] reads the repositories around it
//! through a [`Runner`].

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};
use shuyi_crew::ids::repo_of;

/// The git config key that lists the other repositories whose sessions are
/// told, one value a repository's root. Shuyi Crew's own section, never the
/// engine's `shuyi.` (`AGENTS.md` rule 5).
pub const CONFIG_KEY: &str = "shuyi-crew.peers.repository";

/// What a program printed, and whether it succeeded.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ran {
    /// It exited 0.
    pub ok: bool,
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
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        })
    }
}

/// One session, as the harness lists it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Session {
    /// The address to message it at (`local_…` in the desktop app).
    #[serde(default, alias = "sessionId")]
    pub id: Option<String>,
    /// A short handle, when the harness gives one.
    #[serde(default)]
    pub name: Option<String>,
    /// The folder it works in.
    #[serde(default)]
    pub cwd: Option<String>,
    /// The branch the harness names for it (its first, after a rename).
    #[serde(default)]
    pub branch: Option<String>,
    /// Its title.
    #[serde(default)]
    pub title: Option<String>,
    /// Working, idle, and so on: read by no rule.
    #[serde(default)]
    pub state: Option<String>,
    /// Its PR, as the harness knows it (`prNumber`): the harness keeps a
    /// session's first branch name after a rename, so its branch alone may
    /// find none.
    #[serde(default, alias = "prNumber")]
    pub pr: Option<u32>,
}

impl Session {
    /// What a reader calls it: its title, else its name, else its id.
    fn label(&self) -> String {
        [&self.title, &self.name, &self.id]
            .into_iter()
            .flatten()
            .find(|s| !s.is_empty())
            .cloned()
            .unwrap_or_default()
    }

    /// Where a message to it goes: its id, else its name.
    fn address(&self) -> String {
        [&self.id, &self.name]
            .into_iter()
            .flatten()
            .find(|s| !s.is_empty())
            .cloned()
            .unwrap_or_default()
    }

    /// Whether `me` names it: its id, name or title.
    fn is(&self, me: &str) -> bool {
        [&self.id, &self.name, &self.title]
            .into_iter()
            .flatten()
            .any(|s| s == me)
    }
}

/// A PR's state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrState {
    /// Open.
    Open,
    /// Merged.
    Merged,
    /// Closed without a merge.
    Closed,
}

/// One PR of a repository, from that repository's own branch.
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

/// A repository whose sessions may be told: this one, or one listed in
/// [`CONFIG_KEY`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Repository {
    /// `<owner>/<repo>`, or its root when its origin is unknown.
    pub slug: String,
    /// Its worktrees' roots, the main one first.
    pub worktrees: Vec<String>,
    /// The branch each worktree is on, by its root as [`normalize`] gives
    /// it; a detached worktree has none.
    pub branches: BTreeMap<String, String>,
    /// The ids in `tickets/open/` on `origin/main`.
    pub open: BTreeSet<String>,
    /// The ids in `tickets/done/` on `origin/main`.
    pub done: BTreeSet<String>,
    /// Its PRs, every state; `None` when they could not be read.
    pub prs: Option<Vec<Pr>>,
    /// Listed in [`CONFIG_KEY`], not this repository.
    pub listed: bool,
}

/// Why a session is left out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    /// Its `cwd` is in no worktree of this repository or a listed one.
    AnotherRepository,
    /// Its branch, its PRs and its title name no ticket of its repository.
    NoTicket,
    /// Its ticket is in `tickets/done/` on `origin/main`, or its PRs are
    /// all merged or closed.
    Done,
    /// The session `--me` names.
    Itself,
}

impl Reason {
    const ALL: [Self; 4] = [
        Self::AnotherRepository,
        Self::NoTicket,
        Self::Done,
        Self::Itself,
    ];

    fn heading(self) -> &'static str {
        match self {
            Self::AnotherRepository => "another repository",
            Self::NoTicket => "no ticket",
            Self::Done => "done",
            Self::Itself => "itself",
        }
    }
}

/// One session's line of the report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Line {
    /// Where to message it.
    pub address: String,
    /// Its title (or name).
    pub name: String,
    /// The repository it works in, when placed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    /// The ticket it works, when found.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ticket: Option<String>,
    /// Why it is told, left out or unknown.
    pub why: String,
}

/// A session left out, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Left {
    /// Why.
    pub reason: Reason,
    /// The session.
    #[serde(flatten)]
    pub line: Line,
}

/// Who to tell, who is left out, and who could not be placed; each list by
/// name, then by address.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Report {
    /// `--all-repositories` was given: no session is left out for its
    /// repository.
    pub all_repositories: bool,
    /// The repositories listed in [`CONFIG_KEY`] it read.
    pub listed: Vec<String>,
    /// The sessions to message.
    pub tell: Vec<Line>,
    /// The sessions left out, each with its reason.
    pub left_out: Vec<Left>,
    /// The sessions it could not place: never told.
    pub unknown: Vec<Line>,
}

/// The verdict on each of `sessions`. `repositories` holds this repository
/// and each listed one; `me` names the session asking; with
/// `all_repositories`, a session in no known repository is told.
pub fn eligible(
    sessions: &[Session],
    repositories: &[Repository],
    me: Option<&str>,
    all_repositories: bool,
) -> Report {
    let mut report = Report {
        all_repositories,
        listed: repositories
            .iter()
            .filter(|r| r.listed)
            .map(|r| r.slug.clone())
            .collect(),
        ..Report::default()
    };
    // The sessions in each worktree: a worktree's branch is a session's
    // own only when no other listed session works in it (the main
    // checkout's branch is the last switcher's).
    let worktree = |s: &Session| {
        s.cwd
            .as_deref()
            .and_then(|cwd| worktree_of(cwd, repositories))
    };
    let mut held: BTreeMap<(&str, String), usize> = BTreeMap::new();
    for (repository, root) in sessions.iter().filter_map(worktree) {
        *held.entry((repository.slug.as_str(), root)).or_default() += 1;
    }
    for session in sessions {
        let own_branch = worktree(session).and_then(|(repository, root)| {
            let branch = repository.branches.get(&root)?;
            (held.get(&(repository.slug.as_str(), root)) == Some(&1)).then_some(branch.as_str())
        });
        let (bucket, repository, ticket, why) =
            judge(session, own_branch, repositories, me, all_repositories);
        let line = Line {
            address: session.address(),
            name: session.label(),
            repository: repository.map(|r| r.slug.clone()),
            ticket,
            why,
        };
        match bucket {
            Bucket::Tell => report.tell.push(line),
            Bucket::Unknown => report.unknown.push(line),
            Bucket::Left(reason) => report.left_out.push(Left { reason, line }),
        }
    }
    let key = |l: &Line| (l.name.clone(), l.address.clone());
    report.tell.sort_by_key(key);
    report.unknown.sort_by_key(key);
    report.left_out.sort_by_key(|l| (l.reason, key(&l.line)));
    report
}

/// Where a session's line goes.
enum Bucket {
    Tell,
    Left(Reason),
    Unknown,
}

/// One session's verdict: where it goes, its repository, its ticket, and
/// why. `live` is the branch its worktree is on, when the worktree is its
/// alone.
fn judge<'a>(
    session: &Session,
    live: Option<&str>,
    repositories: &'a [Repository],
    me: Option<&str>,
    all_repositories: bool,
) -> (Bucket, Option<&'a Repository>, Option<String>, String) {
    if me.is_some_and(|me| session.is(me)) {
        return (
            Bucket::Left(Reason::Itself),
            None,
            None,
            "this session (--me)".into(),
        );
    }
    if session.address().is_empty() {
        // Nothing to message it at: never told with an empty address.
        let why = "no sessionId or name to message it at".into();
        return (Bucket::Unknown, None, None, why);
    }
    let Some(cwd) = session.cwd.as_deref().filter(|c| !c.trim().is_empty()) else {
        return (Bucket::Unknown, None, None, "no cwd".into());
    };
    let Some(repository) = repository_of(cwd, repositories) else {
        return if all_repositories {
            let why = format!("{cwd} is another repository, told by --all-repositories");
            (Bucket::Tell, None, None, why)
        } else {
            let why = format!("{cwd} is in no worktree of this repository or a listed one");
            (Bucket::Left(Reason::AnotherRepository), None, None, why)
        };
    };
    let here = Some(repository);
    // Its branch: its worktree's own when known, which then alone finds its
    // ticket and PRs. The harness's first name for it, and the `prNumber`
    // it keeps, may be an earlier ticket's, merged since: with a live
    // branch, `prNumber` counts only for a PR whose head (a fork's too)
    // has that branch's name.
    let branch = live.or(session.branch.as_deref()).unwrap_or_default();
    let numbered = |pr: &Pr| session.pr == Some(pr.number) && live.is_none_or(|b| pr.head == b);
    let prs: Option<Vec<&Pr>> = repository.prs.as_ref().map(|prs| {
        prs.iter()
            .filter(|pr| (!branch.is_empty() && pr.branch == branch) || numbered(pr))
            .collect()
    });
    let Some(ticket) = ticket_of(session, branch, repository, prs.as_deref()) else {
        return if prs.is_none() {
            let why = format!(
                "no ticket in its branch or title, and {}'s PRs were not read",
                repository.slug
            );
            (Bucket::Unknown, here, None, why)
        } else {
            let why = "its branch, its PRs and its title name no ticket of its repository";
            (Bucket::Left(Reason::NoTicket), here, None, why.into())
        };
    };
    if repository.done.contains(&ticket) {
        let why = format!("ticket {ticket} is in tickets/done/ on origin/main");
        return (Bucket::Left(Reason::Done), here, Some(ticket), why);
    }
    let Some(prs) = prs else {
        let why = format!("{}'s PRs were not read", repository.slug);
        return (Bucket::Unknown, here, Some(ticket), why);
    };
    let open = prs
        .iter()
        .filter(|pr| pr.state == PrState::Open)
        .min_by_key(|pr| pr.number);
    let newest = prs.iter().max_by_key(|pr| pr.number);
    match (open, newest) {
        (Some(pr), _) => {
            let why = format!("ticket {ticket} is open, PR #{} open", pr.number);
            (Bucket::Tell, here, Some(ticket), why)
        }
        (None, Some(pr)) => {
            let state = if pr.state == PrState::Merged {
                "merged"
            } else {
                "closed"
            };
            let why = format!("its PR #{} is {state}", pr.number);
            (Bucket::Left(Reason::Done), here, Some(ticket), why)
        }
        (None, None) => {
            let why = format!("ticket {ticket} is open, no PR yet");
            (Bucket::Tell, here, Some(ticket), why)
        }
    }
}

/// The repository whose worktree holds `cwd`: the deepest such worktree's.
pub fn repository_of<'a>(cwd: &str, repositories: &'a [Repository]) -> Option<&'a Repository> {
    worktree_of(cwd, repositories).map(|(r, _)| r)
}

/// The deepest worktree that holds `cwd`: its repository, and its root as
/// [`normalize`] gives it.
pub fn worktree_of<'a>(
    cwd: &str,
    repositories: &'a [Repository],
) -> Option<(&'a Repository, String)> {
    let cwd = normalize(cwd);
    repositories
        .iter()
        .flat_map(|r| r.worktrees.iter().map(move |w| (r, normalize(w))))
        .filter(|(_, w)| !w.is_empty() && (cwd == *w || cwd.starts_with(&format!("{w}/"))))
        .max_by_key(|(_, w)| w.len())
}

/// A path to compare: `/` for `\`, no `\\?\` prefix, no trailing `/`; and
/// lower case when it starts with a drive letter, as Windows' paths don't
/// tell case apart (`D:\a\b` and `d:/a/b` are one).
pub fn normalize(path: &str) -> String {
    let path = path.trim();
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    let mut out = path.replace('\\', "/");
    while out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    let bytes = out.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        out = out.to_lowercase();
    }
    out
}

/// The ticket `session` works in `repository`: `branch`'s `t<NNNN>-` (its
/// worktree's when known, else the harness's), else its newest PR's title
/// (`[NNNN] …`, `Ticket NNNN: …`), else the first id of its own title that
/// is a ticket of `repository`.
fn ticket_of(
    session: &Session,
    branch: &str,
    repository: &Repository,
    prs: Option<&[&Pr]>,
) -> Option<String> {
    let known = |id: &String| repository.open.contains(id) || repository.done.contains(id);
    if let Some(id) = branch_ticket(branch) {
        // This repository's branch convention: its id is its own, on
        // `main` or not yet.
        return Some(id);
    }
    let mut prs: Vec<&&Pr> = prs.unwrap_or_default().iter().collect();
    prs.sort_by_key(|pr| std::cmp::Reverse(pr.number));
    if let Some(id) = prs.iter().find_map(|pr| pr_title_ticket(&pr.title)) {
        return Some(id);
    }
    session
        .title
        .as_deref()
        .map_or_else(Vec::new, title_ids)
        .into_iter()
        .find(known)
}

/// `t<NNNN>-…`'s id, after any prefix ending in `/` (the harness's
/// `claude/t3598-…`).
fn branch_ticket(branch: &str) -> Option<String> {
    let last = branch.rsplit('/').next().unwrap_or(branch);
    let (id, _) = last.strip_prefix('t')?.split_once('-')?;
    four_digits(id).then(|| id.to_string())
}

/// The ticket a PR's title works: `[NNNN] …`, or the first of a PR that
/// writes tickets, `Ticket NNNN: …` or `Tickets NNNN, MMMM and …: …`
/// (`tickets/README.md`, *Pull requests*). Its tickets may not be on
/// `main` yet.
fn pr_title_ticket(title: &str) -> Option<String> {
    let title = title.trim();
    if let Some(rest) = title.strip_prefix('[')
        && let Some((id, _)) = rest.split_once(']')
        && four_digits(id)
    {
        return Some(id.to_string());
    }
    let rest = title
        .strip_prefix("Tickets ")
        .or_else(|| title.strip_prefix("Ticket "))?;
    let id = rest.get(..4)?;
    let next = rest[4..].chars().next();
    (four_digits(id) && matches!(next, Some(':' | ',' | ' '))).then(|| id.to_string())
}

/// The four-digit ids a session's title names, in order. A word (letters,
/// digits, `-`, `/` and `_`) names ids when it is four digits, or several
/// joined by `-` or `/` (`3717-3718`, `3717/3718`); one joined to letters or
/// other numbers names none (`RUSTSEC-2026-0649/0650`, `2026-12-05`,
/// `t3754-peers`, `a1234`; ticket 3767). Nor does one after `#` (`game#0265`, a PR's `#1234`) or after the
/// word `game`, a range included (`Game 0334-0335` is the game's); a word
/// that only ends in `game` (`Minigame 3730`) is no such word.
fn title_ids(title: &str) -> Vec<String> {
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
        ids.extend(parts.into_iter().map(str::to_string));
    }
    ids
}

fn four_digits(s: &str) -> bool {
    s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit())
}

/// The report as text.
pub fn render(report: &Report) -> String {
    let mut out = String::new();
    if report.all_repositories {
        out.push_str("other repositories: all, for this run (--all-repositories)\n");
    } else if report.listed.is_empty() {
        let _ = writeln!(
            out,
            "other repositories: off (`git config --add {CONFIG_KEY} <root>` turns one on)"
        );
    } else {
        let _ = writeln!(
            out,
            "other repositories: {} ({CONFIG_KEY})",
            report.listed.join(", ")
        );
    }
    let write_line = |out: &mut String, indent: &str, l: &Line| {
        let _ = writeln!(out, "{indent}{}  {}: {}", l.address, l.name, l.why);
    };
    let _ = writeln!(out, "\ntell ({}):", report.tell.len());
    for l in &report.tell {
        write_line(&mut out, "  ", l);
    }
    let _ = writeln!(out, "\nleft out ({}):", report.left_out.len());
    for reason in Reason::ALL {
        let lines: Vec<&Line> = report
            .left_out
            .iter()
            .filter(|l| l.reason == reason)
            .map(|l| &l.line)
            .collect();
        if lines.is_empty() {
            continue;
        }
        let _ = writeln!(out, "  {} ({}):", reason.heading(), lines.len());
        for l in lines {
            write_line(&mut out, "    ", l);
        }
    }
    if !report.unknown.is_empty() {
        let _ = writeln!(out, "\nunknown ({}), not told:", report.unknown.len());
        for l in &report.unknown {
            write_line(&mut out, "  ", l);
        }
    }
    out
}

/// What a run was asked.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Options {
    /// `--me`: the asking session, left out.
    pub me: Option<String>,
    /// `--json`: the report as JSON.
    pub json: bool,
    /// `--all-repositories`: a session of any repository is told.
    pub all_repositories: bool,
}

impl Options {
    /// `[--me <session>] [--json] [--all-repositories]`; `None` on anything
    /// else.
    pub fn parse(args: &[String]) -> Option<Self> {
        let mut options = Self::default();
        let mut args = args.iter();
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--json" => options.json = true,
                "--all-repositories" => options.all_repositories = true,
                "--me" => options.me = Some(args.next()?.clone()),
                _ => return None,
            }
        }
        Some(options)
    }
}

/// `tickets peers`: the sessions of `input` (JSON) against this repository
/// (`root`) and the listed ones, read through `runner`; the report and its
/// warnings.
///
/// # Errors
///
/// When `input` is not a session list, or this repository's worktrees or
/// tickets can't be read.
pub fn run(
    root: &Path,
    input: &str,
    options: &Options,
    runner: &dyn Runner,
) -> Result<(String, Vec<String>), String> {
    let sessions: Vec<Session> = serde_json::from_str(input).map_err(|e| {
        format!("stdin is not a JSON array of sessions ({e}); pipe the harness's session list")
    })?;
    let mut warnings = Vec::new();
    let mut roots: Vec<(PathBuf, bool)> = vec![(root.to_path_buf(), false)];
    let listed = git(
        runner,
        root,
        &["config", "--local", "--get-all", CONFIG_KEY],
    )
    .unwrap_or_default();
    roots.extend(
        listed
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(|l| (PathBuf::from(l), true)),
    );
    let mut repositories = Vec::new();
    for (path, is_listed) in &roots {
        match read_repository(runner, path, *is_listed) {
            Ok(repository) => repositories.push(repository),
            Err(e) if *is_listed => {
                warnings.push(format!("{CONFIG_KEY} {} is left out: {e}", path.display()));
            }
            Err(e) => return Err(e),
        }
    }
    // The PRs, of the repositories some session is in only.
    let placed: BTreeSet<String> = sessions
        .iter()
        .filter_map(|s| s.cwd.as_deref())
        .filter_map(|cwd| repository_of(cwd, &repositories))
        .map(|r| r.slug.clone())
        .collect();
    for repository in &mut repositories {
        if !placed.contains(&repository.slug) {
            repository.prs = Some(Vec::new());
            continue;
        }
        let dir = PathBuf::from(repository.worktrees.first().cloned().unwrap_or_default());
        match read_prs(runner, &dir, &repository.slug) {
            Ok(prs) => repository.prs = Some(prs),
            Err(e) => warnings.push(format!("{}'s PRs were not read: {e}", repository.slug)),
        }
    }
    let report = eligible(
        &sessions,
        &repositories,
        options.me.as_deref(),
        options.all_repositories,
    );
    if !report.unknown.is_empty() {
        warnings.push(format!(
            "{} session(s) could not be placed (no cwd, or their PRs unread): listed under \
             `unknown`, not told",
            report.unknown.len()
        ));
    }
    if options.me.is_none() {
        warnings.push("no --me: this session may be among those to tell".to_string());
    }
    let out = if options.json {
        serde_json::to_string_pretty(&report).map_err(|e| e.to_string())? + "\n"
    } else {
        render(&report)
    };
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

/// A repository's worktrees, tickets and origin, from git in `path`.
fn read_repository(runner: &dyn Runner, path: &Path, listed: bool) -> Result<Repository, String> {
    let (worktrees, branches) =
        parse_worktrees(&git(runner, path, &["worktree", "list", "--porcelain"])?);
    if worktrees.is_empty() {
        return Err(format!("{} lists no worktree", path.display()));
    }
    let tree = git(
        runner,
        path,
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
    let mut repository = Repository {
        slug: git(runner, path, &["remote", "get-url", "origin"])
            .map_or_else(|_| path.display().to_string(), |url| repo_of(&url)),
        worktrees,
        branches,
        listed,
        ..Repository::default()
    };
    add_tickets(&mut repository, &tree);
    Ok(repository)
}

/// `git worktree list --porcelain`'s worktrees, the main one first, and the
/// branch each is on (by its root as [`normalize`] gives it; a `detached`
/// one has none).
fn parse_worktrees(porcelain: &str) -> (Vec<String>, BTreeMap<String, String>) {
    let mut worktrees: Vec<String> = Vec::new();
    let mut branches = BTreeMap::new();
    for line in porcelain.lines() {
        if let Some(w) = line.strip_prefix("worktree ") {
            worktrees.push(w.trim().to_string());
        } else if let Some(branch) = line.strip_prefix("branch ")
            && let Some(w) = worktrees.last()
        {
            let branch = branch.trim();
            let branch = branch.strip_prefix("refs/heads/").unwrap_or(branch);
            branches.insert(normalize(w), branch.to_string());
        }
    }
    (worktrees, branches)
}

/// The open and done ids of `tree`, `git ls-tree --name-only`'s lines.
fn add_tickets(repository: &mut Repository, tree: &str) {
    for file in tree.lines() {
        let Some((folder, name)) = file.trim().rsplit_once('/') else {
            continue;
        };
        let Some(id) = name.get(..4).filter(|id| four_digits(id)) else {
            continue;
        };
        match folder {
            "tickets/open" => repository.open.insert(id.to_string()),
            "tickets/done" => repository.done.insert(id.to_string()),
            _ => false,
        };
    }
}

/// Every PR of `slug` from its own branches, in one paged call.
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

/// The PRs of `slug` in [`read_prs`]' lines, one JSON object a line.
fn parse_prs(lines: &str, slug: &str) -> Result<Vec<Pr>, String> {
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
        // PR a session's `prNumber` may name.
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
