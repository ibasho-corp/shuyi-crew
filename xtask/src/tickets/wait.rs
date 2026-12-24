//! `cargo xtask tickets wait-landed` (ticket 0076): the one look at GitHub
//! a wait needs. It returns when each named ticket has **landed** (its file
//! in `tickets/done/` on `origin/main`, or its pull request merged, unless
//! the merge left it in `tickets/open/`, ticket 0215), been
//! **dropped** (its pull requests all closed unmerged, none open on its
//! branch), or is **unknown** (`git fetch`, `git` or `gh` failed
//! [`FAILURES`] polls in a row).
//!
//! It is the interim that 3752's `landed` event replaces: a session whose
//! pull request has subscribers (its `Waited on by:` line) runs it in the
//! background on its own id, and its exit wakes the session to send each
//! one `[shuyi-landed] <id> merged <sha>`; a waiter runs it itself only
//! when no publisher acknowledged its `waits` (the `work-ticket` skill,
//! step 1).
//!
//! A ticket's pull requests are those titled `[NNNN] …` or whose head is
//! this repository's branch `t<NNNN>-…` (after any `…/` prefix). A
//! `Ticket NNNN: …` pull request writes the ticket and is not its work.
//!
//! `cargo xtask tickets watch-own` (ticket 0113) is a session's watch on
//! its own pull request, waiter or not ([`watch_own`]): it waits on
//! GitHub's event stream (`gh event listen`) rather than polling, and
//! falls back to [`wait_landed`]'s poll where `gh` has no `event listen`.
//! Its exit wakes the session at the merge, to send `[shuyi-landed]` to
//! every session it told and then stay done.
//!
//! The rule ([`settle`]) is pure; the loop ([`wait_landed`]) reads through
//! a [`Runner`] and a [`Clock`], so the tests fake both and never sleep.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Deserialize;
use serde_json::{Value, json};
use shuyi_crew::ids::repo_of;

use super::sessions::{PrState, Runner, Tickets, branch_ticket};

/// The schema name of `--json`'s answer.
pub const SCHEMA: &str = "shuyi-crew-tickets/wait-landed/v1";

/// The default seconds between two polls.
pub const DEFAULT_INTERVAL: u64 = 120;

/// The fewest seconds between two polls: one look at GitHub is cheap, a
/// look every few seconds from every waiting session is not.
pub const MIN_INTERVAL: u64 = 30;

/// Failed polls in a row that make the tickets still waiting unknown.
pub const FAILURES: u32 = 3;

/// The exit code when a ticket is unknown.
pub const EXIT_UNKNOWN: u8 = 3;

/// The exit code when `--timeout` runs out first.
pub const EXIT_TIMEOUT: u8 = 4;

/// Where a ticket stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// Neither landed nor dropped yet: an open pull request, or none.
    Waiting,
    /// In `tickets/done/` on `origin/main`, or its pull request merged.
    Landed,
    /// Its pull requests all closed unmerged.
    Dropped,
    /// It couldn't be read [`FAILURES`] polls in a row.
    Unknown,
}

impl State {
    /// Its word, in the text and the JSON.
    pub fn word(self) -> &'static str {
        match self {
            Self::Waiting => "waiting",
            Self::Landed => "landed",
            Self::Dropped => "dropped",
            Self::Unknown => "unknown",
        }
    }
}

/// One pull request of this repository, as the wait reads it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LandPr {
    /// Its number.
    pub number: u32,
    /// Its head branch when it is this repository's, else empty.
    pub branch: String,
    /// Open, merged or closed.
    pub state: PrState,
    /// Its merge commit, when merged.
    pub merge_commit: Option<String>,
    /// Its title.
    pub title: String,
    /// The tickets waited for that its merge commit still has in
    /// `tickets/open/`: it wrote or changed them, and didn't finish them
    /// (ticket 0215).
    pub left_open: BTreeSet<String>,
    /// Its merge commit couldn't be read here (it isn't on `main`), so what
    /// it left open isn't known.
    pub unread: bool,
}

impl LandPr {
    /// Whether it is ticket `id`'s work: titled `[id] …`, or its head is
    /// this repository's `t<id>-…`.
    pub fn works(&self, id: &str) -> bool {
        let titled = self
            .title
            .trim()
            .strip_prefix('[')
            .and_then(|rest| rest.split_once(']'))
            .is_some_and(|(n, _)| n == id);
        titled || branch_ticket(&self.branch).as_deref() == Some(id)
    }
}

/// Where one ticket stands, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Settled {
    /// The ticket's id.
    pub id: String,
    /// Its state.
    pub state: State,
    /// The pull request that decided it, if any.
    pub pr: Option<u32>,
    /// That pull request's merge commit, when it merged.
    pub merge_commit: Option<String>,
    /// Why, in a few words.
    pub why: String,
}

impl Settled {
    /// Its line of text: `<id> <state>: <why>`.
    pub fn line(&self) -> String {
        format!("{} {}: {}", self.id, self.state.word(), self.why)
    }

    /// Its JSON object.
    pub fn json(&self) -> Value {
        json!({
            "id": self.id,
            "state": self.state.word(),
            "pr": self.pr,
            "merge_commit": self.merge_commit,
            "why": self.why,
        })
    }
}

/// The rule: where ticket `id` stands, `done` when its file is in
/// `tickets/done/` on the fetched `origin/main`, among `prs`, every pull
/// request of this repository.
pub fn settle(id: &str, done: bool, prs: &[LandPr]) -> Settled {
    let mut theirs: Vec<&LandPr> = prs.iter().filter(|pr| pr.works(id)).collect();
    theirs.sort_by_key(|pr| std::cmp::Reverse(pr.number));
    // A pull request that only added the ticket, from the branch it is then
    // worked on, merged without landing it.
    let (added, theirs): (Vec<&LandPr>, Vec<&LandPr>) = theirs
        .into_iter()
        .partition(|pr| pr.state == PrState::Merged && (pr.unread || pr.left_open.contains(id)));
    let merged = theirs.iter().find(|pr| pr.state == PrState::Merged);
    let open = theirs.iter().rev().find(|pr| pr.state == PrState::Open);
    let row = |state, pr: Option<&&LandPr>, why: String| Settled {
        id: id.to_owned(),
        state,
        pr: pr.map(|pr| pr.number),
        merge_commit: pr.and_then(|pr| pr.merge_commit.clone()),
        why,
    };
    let merged_words = |pr: &LandPr| match &pr.merge_commit {
        Some(sha) => format!("PR #{} merged {sha}", pr.number),
        None => format!("PR #{} merged", pr.number),
    };
    if done {
        let why = match merged {
            Some(pr) => format!("in tickets/done/ on origin/main, {}", merged_words(pr)),
            None => "in tickets/done/ on origin/main".to_owned(),
        };
        return row(State::Landed, merged, why);
    }
    if let Some(pr) = merged {
        let why = format!(
            "{}, its tickets/done/ file not on the fetched origin/main yet",
            merged_words(pr)
        );
        return row(State::Landed, Some(pr), why);
    }
    if let Some(pr) = open {
        return row(State::Waiting, Some(pr), format!("PR #{} open", pr.number));
    }
    if let Some(pr) = theirs.first() {
        let why = format!(
            "PR #{} closed unmerged, and no open PR on its branch",
            pr.number
        );
        return row(State::Dropped, Some(pr), why);
    }
    if let Some(pr) = added.first() {
        let how = if pr.unread {
            "but its merge commit isn't on the fetched main"
        } else {
            "with the ticket still open, no other PR yet"
        };
        let why = format!("PR #{} merged {how}", pr.number);
        return row(State::Waiting, None, why);
    }
    row(State::Waiting, None, "no PR yet".to_owned())
}

/// Tells the time and sleeps: [`RealClock`] for real, a fake in the tests.
pub trait Clock {
    /// The time since some fixed start.
    fn now(&self) -> Duration;
    /// Waits `span`.
    fn sleep(&self, span: Duration);
}

/// The [`Clock`] that sleeps.
#[derive(Debug, Clone, Copy)]
pub struct RealClock {
    start: Instant,
}

impl Default for RealClock {
    fn default() -> Self {
        Self {
            start: Instant::now(),
        }
    }
}

impl Clock for RealClock {
    fn now(&self) -> Duration {
        self.start.elapsed()
    }

    fn sleep(&self, span: Duration) {
        std::thread::sleep(span);
    }
}

/// What `wait-landed` was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// The tickets, each once, in the order named.
    pub ids: Vec<String>,
    /// Seconds between two polls, at least [`MIN_INTERVAL`].
    pub interval: u64,
    /// Seconds after which it gives up, exit [`EXIT_TIMEOUT`].
    pub timeout: Option<u64>,
    /// Answer as JSON.
    pub json: bool,
}

impl Options {
    /// Reads `wait-landed`'s arguments (after the words `tickets
    /// wait-landed`).
    ///
    /// # Errors
    ///
    /// No id, a word that is neither an id nor a flag, a flag without a
    /// number, or an `--interval` below [`MIN_INTERVAL`]: why, for the
    /// usage error.
    pub fn parse(args: &[&str]) -> Result<Self, String> {
        let mut options = Self {
            ids: Vec::new(),
            interval: DEFAULT_INTERVAL,
            timeout: None,
            json: false,
        };
        let mut it = args.iter();
        let seconds = |flag: &str, value: Option<&&str>| -> Result<u64, String> {
            value
                .and_then(|v| v.parse().ok())
                .ok_or_else(|| format!("{flag} takes a number of seconds"))
        };
        while let Some(word) = it.next() {
            match *word {
                "--interval" => options.interval = seconds("--interval", it.next())?,
                "--timeout" => options.timeout = Some(seconds("--timeout", it.next())?),
                "--json" => options.json = true,
                id if id.len() == 4 && id.bytes().all(|b| b.is_ascii_digit()) => {
                    if !options.ids.iter().any(|known| known == id) {
                        options.ids.push(id.to_owned());
                    }
                }
                other => return Err(format!("`{other}` is neither a ticket id nor a flag")),
            }
        }
        if options.ids.is_empty() {
            return Err("name at least one ticket id".to_owned());
        }
        if options.interval < MIN_INTERVAL {
            return Err(format!(
                "--interval {} is below {MIN_INTERVAL} s: one poll every {MIN_INTERVAL} s at most",
                options.interval
            ));
        }
        Ok(options)
    }
}

/// How the wait ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// Each ticket, in the order named.
    pub tickets: Vec<Settled>,
    /// 0, [`EXIT_UNKNOWN`] or [`EXIT_TIMEOUT`].
    pub code: u8,
    /// How many polls it made.
    pub polls: u32,
}

impl Outcome {
    /// Its answer: one line a ticket, or `--json`'s object.
    pub fn render(&self, json: bool) -> String {
        if json {
            let tickets: Vec<Value> = self.tickets.iter().map(Settled::json).collect();
            json!({ "schema": SCHEMA, "tickets": tickets }).to_string() + "\n"
        } else {
            self.tickets
                .iter()
                .map(|t| t.line() + "\n")
                .collect::<String>()
        }
    }
}

/// One poll: `git fetch origin main`, then `origin/main`'s tickets, every
/// pull request of `origin`'s repository, and its `owner/name`. A merged one
/// of a ticket of `ids` that isn't done says whether it left it open.
fn poll(
    root: &Path,
    runner: &dyn Runner,
    ids: &[String],
) -> Result<(Tickets, Vec<LandPr>, String), String> {
    git(runner, root, &["fetch", "--quiet", "origin", "main"])?;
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
    let slug = repo_of(&git(runner, root, &["remote", "get-url", "origin"])?);
    let mut prs = read_prs(runner, root, &slug)?;
    let on_main = Tickets::from_tree(&tree);
    for pr in &mut prs {
        let theirs: Vec<&String> = ids
            .iter()
            .filter(|id| !on_main.done.contains(*id) && pr.works(id))
            .collect();
        if theirs.is_empty() || pr.state != PrState::Merged {
            continue;
        }
        let Some(sha) = pr.merge_commit.as_deref() else {
            pr.unread = true;
            continue;
        };
        // It may have merged since the fetch. One that can't be read stops
        // no other ticket.
        let open = open_at(runner, root, sha).or_else(|_| {
            git(runner, root, &["fetch", "--quiet", "origin", "main"])?;
            open_at(runner, root, sha)
        });
        pr.unread = open.is_err();
        let open = open.unwrap_or_default();
        pr.left_open = theirs
            .into_iter()
            .filter(|id| open.contains(*id))
            .cloned()
            .collect();
    }
    Ok((on_main, prs, slug))
}

/// The tickets in `tickets/open/` at the commit `sha`.
fn open_at(runner: &dyn Runner, root: &Path, sha: &str) -> Result<BTreeSet<String>, String> {
    let args = ["ls-tree", "-r", "--name-only", sha, "--", "tickets/open"];
    Ok(Tickets::from_tree(&git(runner, root, &args)?).open)
}

/// `git <args>` in `dir`: its stdout, or why it failed.
pub(super) fn git(runner: &dyn Runner, dir: &Path, args: &[&str]) -> Result<String, String> {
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

/// Every pull request of `slug`, in one paged call.
fn read_prs(runner: &dyn Runner, dir: &Path, slug: &str) -> Result<Vec<LandPr>, String> {
    let endpoint = format!("repos/{slug}/pulls?state=all&per_page=100");
    let jq = ".[] | {number, branch: .head.ref, repo: .head.repo.full_name, state, \
              merged: (.merged_at != null), merge_commit: .merge_commit_sha, title} | @json";
    let args = ["api", "--paginate", endpoint.as_str(), "--jq", jq];
    let ran = runner.run(dir, "gh", &args)?;
    if !ran.ok {
        return Err(format!("`gh api {endpoint}` failed: {}", ran.stderr.trim()));
    }
    parse_prs(&ran.stdout, slug).map_err(|e| format!("`gh api {endpoint}` {e}"))
}

/// The pull requests of `slug` in [`read_prs`]' lines, one JSON object a
/// line. A merge commit counts only for a merged one: GitHub gives an open
/// one a test merge's.
pub fn parse_prs(lines: &str, slug: &str) -> Result<Vec<LandPr>, String> {
    #[derive(Deserialize)]
    struct Row {
        number: u32,
        branch: String,
        repo: Option<String>,
        state: String,
        merged: bool,
        merge_commit: Option<String>,
        title: String,
    }
    let mut prs = Vec::new();
    for line in lines.lines().filter(|l| !l.trim().is_empty()) {
        let row: Row =
            serde_json::from_str(line).map_err(|e| format!("gave a line that is no PR ({e})"))?;
        let state = match (row.state.as_str(), row.merged) {
            ("open", _) => PrState::Open,
            (_, true) => PrState::Merged,
            _ => PrState::Closed,
        };
        prs.push(LandPr {
            number: row.number,
            branch: if row.repo.as_deref() == Some(slug) {
                row.branch
            } else {
                String::new()
            },
            merge_commit: row.merge_commit.filter(|_| state == PrState::Merged),
            state,
            title: row.title,
            left_open: BTreeSet::new(),
            unread: false,
        });
    }
    Ok(prs)
}

/// Waits as `options` say, in the repository at `root`: polls, settles
/// each ticket by [`settle`], and returns when none waits, when
/// [`FAILURES`] polls in a row failed (the waiting ones unknown), or when
/// `--timeout` runs out (they stay waiting). Each failed poll's why goes to
/// `warn`.
pub fn wait_landed(
    root: &Path,
    options: &Options,
    runner: &dyn Runner,
    clock: &dyn Clock,
    warn: &mut dyn FnMut(&str),
) -> Outcome {
    let start = clock.now();
    let interval = Duration::from_secs(options.interval);
    let timeout = options.timeout.map(Duration::from_secs);
    let mut tickets: Vec<Settled> = options
        .ids
        .iter()
        .map(|id| Settled {
            id: id.clone(),
            state: State::Waiting,
            pr: None,
            merge_commit: None,
            why: "not read yet".to_owned(),
        })
        .collect();
    let mut failures = 0;
    let mut polls = 0;
    loop {
        polls += 1;
        match poll(root, runner, &options.ids) {
            Ok((on_main, prs, _)) => {
                failures = 0;
                tickets = options
                    .ids
                    .iter()
                    .map(|id| settle(id, on_main.done.contains(id), &prs))
                    .collect();
                if tickets.iter().all(|t| t.state != State::Waiting) {
                    return Outcome {
                        tickets,
                        code: 0,
                        polls,
                    };
                }
            }
            Err(why) => {
                failures += 1;
                warn(&format!("poll {polls} failed ({failures} in a row): {why}"));
                if failures >= FAILURES {
                    for t in tickets.iter_mut().filter(|t| t.state == State::Waiting) {
                        t.state = State::Unknown;
                        t.why = format!("{FAILURES} polls in a row failed, the last: {why}");
                    }
                    return Outcome {
                        tickets,
                        code: EXIT_UNKNOWN,
                        polls,
                    };
                }
            }
        }
        let elapsed = clock.now().saturating_sub(start);
        let pause = match timeout {
            Some(limit) if elapsed >= limit => {
                return Outcome {
                    tickets,
                    code: EXIT_TIMEOUT,
                    polls,
                };
            }
            Some(limit) => interval.min(limit.saturating_sub(elapsed)),
            None => interval,
        };
        clock.sleep(pause);
    }
}

// -- `watch-own` (ticket 0113) --

/// The event `gh event listen` waits for: a pull request merged, closed,
/// reopened, marked ready or made a draft.
pub const PR_STATE_CHANGED: &str = "com.github.pull_request.state.changed.v1";

/// How long one `gh event listen` waits, as its `--timeout`. The stream
/// replays no event from before it attached, so a merge between the state
/// read and the attach is heard only at the next read: this bounds that
/// gap, and outlives no subscription (they expire after 24 hours).
pub const LISTEN_TIMEOUT: &str = "900s";

/// `gh event listen`'s exit code when its `--timeout` ran out first.
pub const LISTEN_TIMED_OUT: i32 = 8;

/// What `watch-own` was asked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WatchOptions {
    /// The ticket whose pull request it watches.
    pub id: String,
    /// Seconds between two polls when it falls back to polling, and
    /// between two failed tries.
    pub interval: u64,
}

impl WatchOptions {
    /// Reads `watch-own`'s arguments (after the words `tickets
    /// watch-own`).
    ///
    /// # Errors
    ///
    /// Not exactly one id, a word that is neither, an `--interval`
    /// without a number or below [`MIN_INTERVAL`]: why, for the usage
    /// error.
    pub fn parse(args: &[&str]) -> Result<Self, String> {
        let mut id = None;
        let mut interval = DEFAULT_INTERVAL;
        let mut it = args.iter();
        while let Some(word) = it.next() {
            match *word {
                "--interval" => {
                    interval = it
                        .next()
                        .and_then(|v| v.parse().ok())
                        .ok_or("--interval takes a number of seconds")?;
                }
                word if word.len() == 4 && word.bytes().all(|b| b.is_ascii_digit()) => {
                    if id.replace(word.to_owned()).is_some() {
                        return Err("name one ticket id: a session watches its own".to_owned());
                    }
                }
                other => return Err(format!("`{other}` is neither a ticket id nor a flag")),
            }
        }
        let id = id.ok_or("name the ticket id whose pull request it watches")?;
        if interval < MIN_INTERVAL {
            return Err(format!(
                "--interval {interval} is below {MIN_INTERVAL} s: one poll every {MIN_INTERVAL} s at most"
            ));
        }
        Ok(Self { id, interval })
    }
}

/// How `watch-own` ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Watched {
    /// The pull request merged, at this commit when it is known.
    Landed(Option<String>),
    /// The pull request closed unmerged.
    Dropped,
    /// It couldn't watch: why.
    Unknown(String),
}

impl Watched {
    /// Its line: `landed <sha>`, `dropped` or `unknown: <why>`.
    pub fn line(&self) -> String {
        match self {
            Self::Landed(Some(sha)) => format!("landed {sha}"),
            Self::Landed(None) => "landed".to_owned(),
            Self::Dropped => "dropped".to_owned(),
            Self::Unknown(why) => format!("unknown: {why}"),
        }
    }

    /// Its exit code: 0, or [`EXIT_UNKNOWN`].
    pub fn code(&self) -> u8 {
        match self {
            Self::Unknown(_) => EXIT_UNKNOWN,
            _ => 0,
        }
    }
}

/// Counts one failed try: `warn`s it, and gives up after [`FAILURES`] in a
/// row; else sleeps `interval` before the next.
fn failed(
    failures: &mut u32,
    why: &str,
    interval: Duration,
    clock: &dyn Clock,
    warn: &mut dyn FnMut(&str),
) -> Option<Watched> {
    *failures += 1;
    warn(&format!("try failed ({failures} in a row): {why}"));
    if *failures >= FAILURES {
        return Some(Watched::Unknown(format!(
            "{FAILURES} tries in a row failed, the last: {why}"
        )));
    }
    clock.sleep(interval);
    None
}

/// Whether `gh` refused `event listen` as a command it doesn't know.
fn no_event_listen(stderr: &str) -> bool {
    stderr.contains("unknown command")
}

/// A pull request's state, from `gh pr view --json state,mergeCommit`.
fn read_state(
    runner: &dyn Runner,
    root: &Path,
    slug: &str,
    number: u32,
) -> Result<Watched, String> {
    #[derive(Deserialize)]
    struct Commit {
        oid: String,
    }
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct View {
        state: String,
        merge_commit: Option<Commit>,
    }
    let number = number.to_string();
    let args = [
        "pr",
        "view",
        number.as_str(),
        "--repo",
        slug,
        "--json",
        "state,mergeCommit",
    ];
    let ran = runner.run(root, "gh", &args)?;
    if !ran.ok {
        return Err(format!(
            "`gh pr view {number}` failed: {}",
            ran.stderr.trim()
        ));
    }
    let view: View = serde_json::from_str(&ran.stdout)
        .map_err(|e| format!("`gh pr view {number}` gave no state ({e})"))?;
    Ok(match view.state.as_str() {
        "MERGED" => Watched::Landed(view.merge_commit.map(|c| c.oid)),
        "CLOSED" => Watched::Dropped,
        // Still open: [`watch_own`] listens again.
        _ => Watched::Unknown(format!("PR #{number} is {}", view.state)),
    })
}

/// Watches ticket `options.id`'s own pull request, in the repository at
/// `root`, until it merges or closes. It finds the pull request as
/// `wait-landed` does ([`settle`]: one already merged or closed answers at
/// once), then waits on GitHub's event stream, `gh event listen --resource
/// <its url> --event` [`PR_STATE_CHANGED`], which blocks until the state
/// changes or [`LISTEN_TIMEOUT`] runs out, and reads the state then (`gh
/// pr view`). A change that leaves it open, or no change, listens again,
/// at most once every [`MIN_INTERVAL`] seconds.
/// Where `gh` has no `event listen`, it polls as [`wait_landed`] does.
/// [`FAILURES`] failed tries in a row, no pull request to watch, or one that
/// merged with its ticket still open, are [`Watched::Unknown`].
pub fn watch_own(
    root: &Path,
    options: &WatchOptions,
    runner: &dyn Runner,
    clock: &dyn Clock,
    warn: &mut dyn FnMut(&str),
) -> Watched {
    let id = options.id.as_str();
    let interval = Duration::from_secs(options.interval);
    let mut failures = 0;
    let (slug, number) = loop {
        match poll(root, runner, std::slice::from_ref(&options.id)) {
            Ok((on_main, prs, slug)) => {
                let settled = settle(id, on_main.done.contains(id), &prs);
                match (settled.state, settled.pr) {
                    (State::Landed, _) => return Watched::Landed(settled.merge_commit),
                    (State::Dropped, _) => return Watched::Dropped,
                    (State::Waiting, Some(number)) => break (slug, number),
                    _ => {
                        return Watched::Unknown(format!(
                            "{id} has no pull request to watch ({}): open it first",
                            settled.why
                        ));
                    }
                }
            }
            Err(why) => {
                if let Some(out) = failed(&mut failures, &why, interval, clock, warn) {
                    return out;
                }
            }
        }
    };
    failures = 0;
    let url = format!("https://github.com/{slug}/pull/{number}");
    let listen = [
        "event",
        "listen",
        "--resource",
        url.as_str(),
        "--event",
        PR_STATE_CHANGED,
        "--timeout",
        LISTEN_TIMEOUT,
    ];
    loop {
        let started = clock.now();
        let heard = match runner.run(root, "gh", &listen) {
            Ok(ran) if ran.ok || ran.code == Some(LISTEN_TIMED_OUT) => Ok(()),
            Ok(ran) if no_event_listen(&ran.stderr) => {
                warn(&format!(
                    "gh has no `event listen`: polling PR #{number} every {} s",
                    options.interval
                ));
                return fallback(root, options, runner, clock, warn);
            }
            Ok(ran) => Err(format!("`gh event listen` failed: {}", ran.stderr.trim())),
            Err(why) => Err(why),
        };
        let state = heard.and_then(|()| {
            let state = read_state(runner, root, &slug, number)?;
            if state == Watched::Landed(None) {
                return Err(format!(
                    "PR #{number} merged, and GitHub gives no merge commit"
                ));
            }
            // As [`settle`] has it: a merge that left the ticket open isn't
            // its landing.
            let left_open = match &state {
                Watched::Landed(Some(sha)) => {
                    git(runner, root, &["fetch", "--quiet", "origin", "main"])?;
                    open_at(runner, root, sha)?.contains(id)
                }
                _ => false,
            };
            Ok((state, left_open))
        });
        match state {
            Ok((_, true)) => {
                return Watched::Unknown(format!(
                    "PR #{number} merged with ticket {id} still open: its work isn't in"
                ));
            }
            Ok((Watched::Unknown(still), _)) => {
                failures = 0;
                warn(&format!("open: {still}, listening again"));
                let spent = clock.now().saturating_sub(started);
                let rest = Duration::from_secs(MIN_INTERVAL).saturating_sub(spent);
                if !rest.is_zero() {
                    clock.sleep(rest);
                }
            }
            Ok((settled, _)) => return settled,
            Err(why) => {
                if let Some(out) = failed(&mut failures, &why, interval, clock, warn) {
                    return out;
                }
            }
        }
    }
}

/// `watch-own` without `gh event listen`: [`wait_landed`]'s poll, on the
/// one id.
fn fallback(
    root: &Path,
    options: &WatchOptions,
    runner: &dyn Runner,
    clock: &dyn Clock,
    warn: &mut dyn FnMut(&str),
) -> Watched {
    let polling = Options {
        ids: vec![options.id.clone()],
        interval: options.interval,
        timeout: None,
        json: false,
    };
    let outcome = wait_landed(root, &polling, runner, clock, warn);
    match outcome.tickets.into_iter().next() {
        Some(t) if t.state == State::Landed => Watched::Landed(t.merge_commit),
        Some(t) if t.state == State::Dropped => Watched::Dropped,
        Some(t) => Watched::Unknown(t.why),
        None => Watched::Unknown("the poll read no ticket".to_owned()),
    }
}

#[cfg(test)]
mod tests;
