//! Whether a run's pull request can be merged, in one line (ticket 0185):
//! `ready`, `waiting: <on what>` or `needs a fix: <what>`.
//!
//! The verdict is the project's own command's, `land.pr_ready`, else, where
//! `origin` is on `github.com`, Shuyi Crew's by what GitHub says
//! ([`github::verdict`], ticket 0254). Where the pull request stands is read
//! in the same call, before the verdict, so one that merged or closed is
//! never called ready. Both are read afresh at each call; this adds what only the journal
//! knows, a worker still at work on the run. An answer that is missing,
//! late or can't be read is never `ready`.
//!
//! The same lines answer for every open pull request of the course: in
//! each `step` and `status` ([`lines`]), and in `watch --until-event`
//! ([`Watching::pass`]), which journals a `pull-requests` event when a pull
//! request into the base merged or closed, when the base moved, and when a
//! verdict went from ready to not ready or back. The event is written
//! before it is printed, and carries what was last seen of the base and of
//! the ended pull requests, so a watcher that starts later goes on from it.
//! The reads and the wait for the host to settle ([`settle`]) hold no lock
//! of the store.
//!
//! A pull request with no item (ticket 0256) is put on the course by its
//! number ([`add`]), and its line has `#<n>` and its title for the item.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{ExitCode, Stdio};
use std::time::{Duration, Instant};

use shuyi_crew::deadline;
use shuyi_crew::fix::{PrState, pr_word};
use shuyi_crew_plan::{MergePr, Target};

use crate::config::{Config, Land};
use crate::fix_cmd::plain_branch;
use crate::github::{self, Depth, Pr, Sought, State};
use crate::merged::branches_of_runs;
use crate::others::{self, Ended, Host};
use crate::prose::short;
use crate::pull::{self, Reader};
use crate::run::{ProjectCommand, check_id};
use crate::store::{
    Event, Kind, PrLine, Store, Waits, Writer, idle, open_starts, paused, start_item, waits,
};
use crate::watch::question::Told;
use crate::{git, refusal, rerun};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew pr <item>            one line: whether the item's pull request can
                                  be merged now (`ready`), what it waits for
                                  or what fix it needs, by the project's
                                  `land.pr_ready`, else by GitHub, read
                                  afresh; `merged` or `closed` once it is; a
                                  run whose worker is still at work is never
                                  `ready`
  shuyi-crew pr <number>          the same of a pull request, whatever its run;
                                  a number that is an item's id is that item,
                                  \"#<number>\" and a URL never are
  shuyi-crew pr <item> --wait
                                  block until that pull request merged or
                                  closed, by the project's `land.pr_state`,
                                  else by GitHub, and print which: for the background of a
                                  worker's own chat (ticket 0097)
  shuyi-crew pr --add <number>    put a pull request that has no item, such as
                                  one that only adds tickets, on the course in
                                  force, by its number or URL: the watcher
                                  hears it as any other until it merges or
                                  closes; on github.com alone
  shuyi-crew pr --drop <number>   take it off again
";

/// The words of a verdict, in a line and in the journal.
pub const READY: &str = "ready";
/// It waits, for what the line says.
pub const WAITING: &str = "waiting";
/// It needs a fix, which the line says.
pub const FIX: &str = "needs a fix";
/// It is merged: `pr <item>` alone says so, as no other line is of one that
/// ended.
const MERGED: &str = "merged";
/// It closed unmerged.
const CLOSED: &str = "closed";

/// The most bytes of a title in a line.
pub const TITLE: usize = 100;

/// The most bytes of a line.
const LINE_BYTES: usize = 300;

/// What a line says while the host has not worked out the merge.
const UNSETTLED: &str = "the host hasn't worked out yet whether it merges";

/// How long the host is given to settle after a merge or a close.
const SETTLE: Duration = Duration::from_secs(90);

/// How long a base that moved waits for its pull request to be listed.
const NAMED: Duration = Duration::from_secs(15);

/// The longest a report waits, however many merges come meanwhile.
const LONGEST: Duration = Duration::from_secs(300);

/// Between two reads while the host settles.
const AGAIN: Duration = Duration::from_secs(5);

/// The most ended pull requests a head line names.
const NAMES: usize = 5;

/// What one verdict is, before its line is written.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Verdict {
    word: &'static str,
    why: String,
    /// It waits on nothing but the host working out the merge.
    settling: bool,
    /// It needs the base taken in ([`PrLine::again`]).
    again: bool,
    /// The read failed: it is no verdict.
    unread: bool,
}

impl Verdict {
    fn new(word: &'static str, why: impl Into<String>) -> Self {
        Self {
            word,
            why: why.into(),
            settling: false,
            again: false,
            unread: false,
        }
    }

    fn waiting(why: impl Into<String>) -> Self {
        Self::new(WAITING, why)
    }

    /// Of a pull request whose state couldn't be read.
    fn unread(why: &str) -> Self {
        Self::failed(format!("couldn't read it ({why})"))
    }

    /// [`Self::waiting`] on a read that failed.
    fn failed(why: impl Into<String>) -> Self {
        Self {
            unread: true,
            ..Self::waiting(why)
        }
    }
}

impl From<github::Verdict> for Verdict {
    fn from(verdict: github::Verdict) -> Self {
        match verdict {
            github::Verdict::Ready(note) => Self::new(READY, note),
            github::Verdict::Waiting(why) => Self::waiting(why),
            github::Verdict::Unread(why) => Self::unread(&why),
            github::Verdict::Unsettled => Self {
                settling: true,
                ..Self::waiting(UNSETTLED)
            },
            github::Verdict::Fix(why) => Self::new(FIX, why),
            github::Verdict::Behind(why) => Self {
                again: true,
                ..Self::new(FIX, why)
            },
        }
    }
}

/// A pull request as a caller names it: `7`, `#7` or its URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    number: u64,
    /// The `<owner>/<repo>` of its URL; empty for a URL on another host.
    repo: Option<String>,
}

impl Named {
    fn parse(text: &str) -> Option<Self> {
        let number = |text: &str| {
            let plain = !text.starts_with('0') && text.bytes().all(|b| b.is_ascii_digit());
            plain.then(|| text.parse().ok()).flatten()
        };
        let Some((_, rest)) = text.split_once("://") else {
            let number = number(text.strip_prefix('#').unwrap_or(text))?;
            return Some(Self { number, repo: None });
        };
        let path = rest.split(['?', '#']).next()?;
        let mut parts = path.split('/').skip(1);
        let (owner, name) = (parts.next()?, parts.next()?);
        if parts.next()? != "pull" {
            return None;
        }
        let number = number(parts.next()?)?;
        let ours = github::host_of(text).as_deref() == Some(github::HOST);
        let repo = if ours {
            format!("{owner}/{name}")
        } else {
            String::new()
        };
        Some(Self {
            number,
            repo: Some(repo),
        })
    }
}

impl Named {
    /// Refused where its URL is of another repository than `repo`, this one
    /// on `github.com`.
    fn is_of(&self, repo: Option<&str>) -> Result<(), String> {
        let Some(other) = &self.repo else {
            return Ok(());
        };
        if repo.is_some_and(|repo| repo.eq_ignore_ascii_case(other)) {
            return Ok(());
        }
        let other = if other.is_empty() {
            "another host"
        } else {
            other
        };
        let repo = repo.unwrap_or("not on github.com");
        Err(refusal::text(&format!(
            "that pull request is on {other}, and this repository is {repo}.\nGive one of this \
             repository"
        )))
    }
}

/// `pr`'s arguments, checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Args {
    /// An item, or a number that is no item's id, and whether it waits
    /// (`--wait`, ticket 0097).
    Item(String, bool),
    /// A pull request, whatever its run (ticket 0256).
    Pr(Named),
    /// `--add`.
    Add(Named),
    /// `--drop`.
    Drop(Named),
}

/// `pr`'s arguments, or `None` when `words` aren't its.
pub fn parse(words: &[&str]) -> Option<Result<Args, String>> {
    let named = |text: &str| {
        Named::parse(text)
            .ok_or_else(|| format!("`{text}` is no pull request: give its number or its URL"))
    };
    match words {
        ["pr", "--wait"] | ["pr", "--wait", _] => {
            Some(Err("`pr <item> --wait`: the item first".to_owned()))
        }
        ["pr", "--add", pr] => Some(named(pr).map(Args::Add)),
        ["pr", "--drop", pr] => Some(named(pr).map(Args::Drop)),
        ["pr", "--add" | "--drop", ..] => {
            Some(Err("`pr --add` and `pr --drop` take one number".to_owned()))
        }
        ["pr", pr] if pr.starts_with('#') || pr.contains("://") => Some(named(pr).map(Args::Pr)),
        ["pr", item] => Some(check_id(item).map(|()| Args::Item((*item).to_owned(), false))),
        ["pr", item, "--wait"] => {
            Some(check_id(item).map(|()| Args::Item((*item).to_owned(), true)))
        }
        ["pr", ..] => Some(Err("`pr` takes one item, and `--wait`".to_owned())),
        _ => None,
    }
}

/// Runs `pr` in `root`.
pub fn run(root: &Path, config: &Config, args: &Args) -> Result<ExitCode, String> {
    match args {
        Args::Item(item, wait) => return of_item(root, config, item, *wait),
        Args::Pr(named) => {
            let events = Store::open(root)?.events()?;
            println!("{}", of_number(root, config, &events, named)?);
        }
        Args::Add(named) => println!("{}", add(root, config, named)?),
        Args::Drop(named) => println!("{}", drop_added(root, named)?),
    }
    Ok(ExitCode::SUCCESS)
}

/// The pull request `named` as GitHub has it now, and its repository.
/// Refused where a pull request isn't read by its number, for one of
/// another repository, and for a number that is none's.
fn read_named(
    root: &Path,
    config: &Config,
    named: &Named,
    end: Instant,
) -> Result<(String, Pr), String> {
    let number = named.number;
    let repo = match Reader::of(root, config) {
        Reader::GitHub(repo) => repo,
        Reader::Command(_) => {
            return Err(refusal::text(&format!(
                "`land.pr_state` takes a branch, not a number, so #{number} can't be read.\n\
                 On github.com, Shuyi Crew reads it itself once shuyi-crew.ron doesn't name \
                 `land.pr_state`"
            )));
        }
        Reader::Nobody => {
            return Err(refusal::text(&format!(
                "#{number} can't be read: a pull request is read by its number only on \
                 github.com, for a project that lands by pull request.\nLook at it on its host"
            )));
        }
    };
    named.is_of(Some(&repo))?;
    match github::of_number(root, &repo, number, end)? {
        Some(pr) => Ok((repo, pr)),
        None => Err(refusal::text(&format!(
            "{repo} has no pull request #{number}.\nGive the number of one that is open"
        ))),
    }
}

/// `pr #<n>`: the line of the pull request `named`, read afresh.
fn of_number(
    root: &Path,
    config: &Config,
    events: &[Event],
    named: &Named,
) -> Result<String, String> {
    let end = deadline_from_now();
    let (repo, pr) = read_named(root, config, named, end)?;
    // A run at work on its branch keeps it from being ready, as its item's.
    let start = open_starts(events)
        .into_iter()
        .find(|s| own_run(s) && s.branch.as_ref() == Some(&pr.branch) && !pr.fork);
    let run = Run {
        item: format!("#{}", pr.number),
        added: Some((pr.number, pr.title.clone())),
        branch: pr.branch.clone(),
        pr: Some(format!("#{}", pr.number)),
        worker: start.and_then(|s| worker(config, events, s)),
        from: None,
    };
    let verdict = if pr.fork && pr.state == State::Open {
        // Its branch is there: one of the same name here says nothing of it.
        Verdict::waiting("its branch is in a fork, which isn't read here")
    } else {
        stood(root, config, &repo, &run, &pr, end)
    };
    Ok(line(&run, &verdict).line)
}

/// `pr --add`: puts the pull request `named` on the course in force, and
/// says so; one that is on it writes nothing.
fn add(root: &Path, config: &Config, named: &Named) -> Result<String, String> {
    let store = Store::open(root)?;
    let events = store.events()?;
    let no_course = || {
        refusal::text(
            "no course is in force for it to join.\nSet one first (`shuyi-crew course`), then add \
             it",
        )
    };
    if crate::course::now(&events).is_none() {
        return Err(no_course());
    }
    let (repo, pr) = read_named(root, config, named, deadline_from_now())?;
    let named = format!("#{} {}", pr.number, short(&pr.title, TITLE));
    let ended = match pr.state {
        State::Open => None,
        State::Merged => Some("merged"),
        State::Closed => Some("closed"),
    };
    if let Some(ended) = ended {
        return Err(refusal::text(&format!(
            "{named} is {ended}.\nOnly an open pull request can be added"
        )));
    }
    if pr.fork {
        return Err(refusal::text(&format!(
            "{named} comes from another repository, a fork.\nOnly one whose branch is in this \
             repository can be added"
        )));
    }
    Ok(match join(root, &store, &repo, &pr, false)? {
        Joined::Added => format!("{named} is on the course."),
        Joined::Already => format!("{named} is on the course already."),
        Joined::Items(item) => format!("{named} is {item}'s, which the course has already."),
        Joined::Kept => return Err(no_course()),
    })
}

/// What came of putting a pull request on the course.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Joined {
    /// It is on the course now.
    Added,
    /// It was.
    Already,
    /// It is this item's.
    Items(String),
    /// It stays off: no course is in force, or somebody dropped it and this
    /// wasn't asked for.
    Kept,
}

/// Puts `pr`, an open one of `repo`, on the course in force; `by_itself`
/// where nobody asked for it (ticket 0295), which never brings back one that
/// was dropped.
pub fn join(
    root: &Path,
    store: &Store,
    repo: &str,
    pr: &Pr,
    by_itself: bool,
) -> Result<Joined, String> {
    let refused = |events: &[Event]| {
        let is_it = |e: &Event| {
            matches!(e.kind, Kind::PullRequestDropped { number, ended: None, .. }
                if number == pr.number)
        };
        if crate::course::added(events)
            .iter()
            .any(|a| a.number == pr.number)
        {
            return Some(Joined::Already);
        }
        let stays = crate::course::now(events).is_none() || (by_itself && events.iter().any(is_it));
        stays.then_some(Joined::Kept)
    };
    let events = store.events()?;
    // Which item has it may take a call to tell.
    if by_itself && let Some(refused) = refused(&events) {
        return Ok(refused);
    }
    if let Some(item) = crate::hosted::item_of(root, repo, &events, pr)? {
        return Ok(Joined::Items(item));
    }
    let writer = Writer::here(root);
    let lock = store.lock()?;
    if let Some(refused) = refused(&lock.events()?) {
        return Ok(refused);
    }
    let kind = Kind::PullRequestAdded {
        number: pr.number,
        title: pr.title.clone(),
        pr_branch: pr.branch.clone(),
    };
    lock.append(kind, &writer)?;
    Ok(Joined::Added)
}

/// `pr --drop`: takes the pull request `named` off the course.
fn drop_added(root: &Path, named: &Named) -> Result<String, String> {
    if named.repo.is_some() {
        named.is_of(github::repo(root).as_deref())?;
    }
    let number = named.number;
    let store = Store::open(root)?;
    let writer = Writer::here(root);
    let lock = store.lock()?;
    let added = crate::course::added(&lock.events()?);
    let Some(pr) = added.into_iter().find(|a| a.number == number) else {
        return Ok(format!(
            "#{number} wasn't added to the course: nothing to drop."
        ));
    };
    let said = format!("#{number} {} is off the course.", short(&pr.title, TITLE));
    let kind = Kind::PullRequestDropped {
        number,
        title: pr.title,
        ended: None,
    };
    lock.append(kind, &writer)?;
    Ok(said)
}

/// Whether `id` is an item's, on the course or listed by the project.
fn is_item(root: &Path, config: &Config, events: &[Event], id: &str) -> Result<bool, String> {
    if crate::course::now(events).is_some_and(|c| c.items.iter().any(|i| i == id)) {
        return Ok(true);
    }
    if let Some(listing) = crate::course::listing(root, config)? {
        return Ok(listing.items.iter().any(|i| i.id == id));
    }
    let commands = &config.commands;
    let command = ProjectCommand::new("commands.items", &commands.items, &[]);
    let items = command.items(root, commands.items_none.as_deref())?;
    Ok(items.iter().any(|i| i.id == id))
}

/// `pr <item>`; with `wait`, until its pull request merged or closed
/// ([`crate::hosted::until_ended`]). A number that is no item's id is a pull
/// request's.
fn of_item(root: &Path, config: &Config, item: &str, wait: bool) -> Result<ExitCode, String> {
    let store = Store::open(root)?;
    let events = store.events()?;
    let open = open_starts(&events);
    // The open run, else the item's last one: a run that landed may still
    // have its pull request open.
    let start = open
        .iter()
        .rev()
        .copied()
        .find(|s| own_run(s) && start_item(s).is_some_and(|i| i == item))
        .or_else(|| {
            events
                .iter()
                .rev()
                .find(|s| own_run(s) && start_item(s).is_some_and(|i| i == item))
        })
        .ok_or_else(|| format!("no run of `{item}` is in this clone's journal"));
    if let (Err(_), false, Some(named)) = (&start, wait, Named::parse(item))
        && !is_item(root, config, &events, item)?
    {
        println!("{}", of_number(root, config, &events, &named)?);
        return Ok(ExitCode::SUCCESS);
    }
    let start = start?;
    if wait {
        println!(
            "{}",
            crate::hosted::until_ended(root, config, &store, start)?
        );
        return Ok(ExitCode::SUCCESS);
    }
    let worker = open
        .iter()
        .any(|s| s.id == start.id)
        .then(|| worker(config, &events, start))
        .flatten();
    let end = deadline_from_now();
    let mut run = Run {
        item: item.to_owned(),
        added: None,
        branch: start.branch.clone().unwrap_or_default(),
        pr: None,
        worker,
        from: start.head.clone(),
    };
    let verdict = match Reader::of(root, config) {
        Reader::GitHub(repo) => {
            let tip = run.tip(root);
            let sought = Sought {
                branch: &run.branch,
                number: None,
                open: None,
                unread: false,
                tip: tip.as_deref(),
            };
            let taken = branches_of_runs(&events);
            let read = github::read_runs(root, &repo, &[sought], &taken, Depth::Checks, end)
                .remove(&run.branch)
                .unwrap_or_else(|| Err("GitHub's answer leaves it out".to_owned()));
            of_github(root, config, &repo, &mut run, read, start.at, end)
        }
        reader => {
            // At work, `merged` may be an earlier run's: the command gives no
            // time to tell it by.
            let ended = (run.worker.is_none())
                .then(|| stands(root, config, &reader, &run, end))
                .flatten();
            if answers(root, config) && run.worker.is_none() {
                run.pr = others::open_prs(root, left(end))
                    .ok()
                    .and_then(|open| open.get(&run.branch).cloned());
            }
            ended.unwrap_or_else(|| verdict(root, config, &run, None, end))
        }
    };
    println!("{}", line(&run, &verdict).line);
    Ok(ExitCode::SUCCESS)
}

/// The verdict of `run`, started at `since`, by its branch's pull requests
/// as GitHub has them, `read`. One that ended before the run started is an
/// earlier run's (ticket 0215).
fn of_github(
    root: &Path,
    config: &Config,
    repo: &str,
    run: &mut Run,
    read: Result<Vec<Pr>, String>,
    since: u64,
    end: Instant,
) -> Verdict {
    let prs = match read {
        Ok(prs) => prs,
        Err(why) => return Verdict::unread(&why),
    };
    let own = github::current(&prs)
        .filter(|pr| pr.state == State::Open || pr.ended_at.is_none_or(|at| at >= since));
    let Some(pr) = own else {
        let why = run.worker.unwrap_or("its branch has no pull request");
        return Verdict::waiting(why);
    };
    run.pr = Some(format!("#{}", pr.number));
    stood(root, config, repo, run, pr, end)
}

/// The verdict of `run`, whose pull request is `pr`, or how that ended.
fn stood(root: &Path, config: &Config, repo: &str, run: &Run, pr: &Pr, end: Instant) -> Verdict {
    match pr.state {
        State::Open => verdict(root, config, run, Some((repo, pr)), end),
        State::Merged => merged(pr.commit.as_deref()),
        State::Closed => Verdict::new(CLOSED, "without merging"),
    }
}

/// [`MERGED`], as the commit `at` when it is known.
fn merged(at: Option<&str>) -> Verdict {
    let as_commit = at.map_or_else(String::new, |c| format!("as {}", c.get(..12).unwrap_or(c)));
    Verdict::new(MERGED, as_commit)
}

/// What the project's `land.pr_state` settles before any verdict of `run`:
/// that its pull request merged or closed, or can't be read. `None` where it
/// is open or has none, or nobody reads it: the verdict says the rest.
fn stands(
    root: &Path,
    config: &Config,
    reader: &Reader,
    run: &Run,
    end: Instant,
) -> Option<Verdict> {
    if !reader.reads() {
        return None;
    }
    let ask = |line: &str, branch: &str| asked(root, "land.pr_state", line, branch, end);
    let said = reader.said_of(root, &config.land.main, &run.branch, end, &ask);
    let state = match said.as_deref().map(pr_word) {
        Ok(Some(state)) => state,
        Ok(None) => PrState::Unknown(format!(
            "{} printed `{}`",
            reader.name(),
            short(said.as_deref().unwrap_or_default().trim(), 60)
        )),
        Err(why) => PrState::Unknown(why.clone()),
    };
    match state {
        PrState::Merged => {
            // The commit it names is the pull request's own, not `main`'s.
            let head = said.ok()?;
            let head = head.lines().find_map(|l| l.trim().strip_prefix("head "));
            let at = head.map(|h| format!("at {}", short(h.trim(), 12)));
            Some(Verdict::new(MERGED, at.unwrap_or_default()))
        }
        PrState::Closed => Some(Verdict::new(CLOSED, "without merging")),
        PrState::Unknown(why) => Some(Verdict::unread(&why)),
        PrState::Open | PrState::Missing => None,
    }
}

/// Whether `event` starts a run of its own, not a sub-agent's.
fn own_run(event: &Event) -> bool {
    matches!(event.kind, Kind::Start { parent: None, .. }) && event.branch.is_some()
}

/// A run whose pull request is read, or a pull request with no item.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Run {
    /// Its item, or `#<n>`.
    item: String,
    /// The number and the title of one read by its number (ticket 0256).
    added: Option<(u64, String)>,
    branch: String,
    /// Its pull request, `#<n>`, when it is known.
    pr: Option<String>,
    /// Why its worker keeps it from being ready, if it does.
    worker: Option<&'static str>,
    /// The commit it started at, when its start says.
    from: Option<String>,
}

impl Run {
    /// What GitHub's answer for it is given under.
    fn key(&self) -> &str {
        if self.added.is_some() {
            &self.item
        } else {
            &self.branch
        }
    }

    /// Its branch's tip here, once it made one: what a pull request pushed
    /// under another name is found by (ticket 0255).
    fn tip(&self, root: &Path) -> Option<String> {
        let from = self.from.as_ref()?;
        let name = format!("refs/heads/{}", self.branch);
        let tip = git::text(root, &["rev-parse", "--verify", "--quiet", &name]).ok()?;
        (tip != *from).then_some(tip)
    }
}

/// Why the worker of the open run `start` keeps its pull request waiting:
/// `None` once it handed back, its session ended and only the merge to
/// come.
fn worker(config: &Config, events: &[Event], start: &Event) -> Option<&'static str> {
    if paused(events, start).is_some() {
        return Some("its run is paused");
    }
    if !idle(events, start) {
        return Some("its worker is still at work");
    }
    match waits(events, start) {
        Some(Waits::Merge) => None,
        // Nobody waits for the lock there (ticket 0211).
        Some(Waits::Lock) if config.land.side_by_side() => {
            Some("its worker ended with its `land` still to run again")
        }
        Some(Waits::Lock) => Some("its worker's landing is queued for the land lock"),
        None => Some("its worker ended without handing it back"),
    }
}

/// The open runs of the course in force, or of this clone without one.
fn runs(config: &Config, events: &[Event]) -> Vec<Run> {
    let course = crate::course::now(events);
    let mut runs: Vec<Run> = Vec::new();
    for start in open_starts(events) {
        let (true, Some(item), Some(branch)) = (own_run(start), start_item(start), &start.branch)
        else {
            continue;
        };
        if course.as_ref().is_some_and(|c| !c.items.contains(item))
            || runs.iter().any(|r| r.branch == *branch)
        {
            continue;
        }
        runs.push(Run {
            item: item.clone(),
            added: None,
            branch: branch.clone(),
            pr: None,
            worker: worker(config, events, start),
            from: start.head.clone(),
        });
    }
    for pr in crate::course::added(events) {
        runs.push(Run {
            item: pr.id(),
            pr: Some(pr.id()),
            added: Some((pr.number, pr.title)),
            branch: pr.branch,
            worker: None,
            from: None,
        });
    }
    runs
}

fn deadline_from_now() -> Instant {
    Instant::now() + Duration::from_secs(deadline::get().command)
}

/// The whole seconds left until `end`, at least 1.
fn left(end: Instant) -> u64 {
    end.saturating_duration_since(Instant::now())
        .as_secs()
        .max(1)
}

/// [`verdict`] by Shuyi Crew itself, of `run`'s branch in `repo`, where the
/// project's `land.pr_state` says where it stands.
fn judged(root: &Path, config: &Config, repo: &str, run: &Run, end: Instant) -> Verdict {
    let sought = Sought {
        branch: &run.branch,
        number: None,
        open: None,
        unread: false,
        tip: None,
    };
    match github::one(root, repo, sought, end) {
        Ok(prs) => match github::current(&prs).filter(|pr| pr.state == State::Open) {
            Some(pr) => verdict(root, config, run, Some((repo, pr)), end),
            None => Verdict::waiting("its branch has no pull request"),
        },
        Err(why) => Verdict::unread(&why),
    }
}

/// The verdict of `run`, by `end`; `pr` is its open pull request and the
/// repository, where Shuyi Crew read it itself.
fn verdict(
    root: &Path,
    config: &Config,
    run: &Run,
    pr: Option<(&str, &Pr)>,
    end: Instant,
) -> Verdict {
    if let Some(why) = run.worker {
        return Verdict::waiting(why);
    }
    let Some(template) = &config.land.pr_ready else {
        return match pr {
            Some((repo, pr)) => {
                let own = github::verdict(root, repo, pr, end).into();
                // Its own base, which may be another than the main branch.
                let land = Land {
                    main: pr.base.clone(),
                    ..config.land.clone()
                };
                on_the_base(root, &land, &run.branch, own)
            }
            None => match pull::judged(root, config) {
                Some(repo) => judged(root, config, &repo, run, end),
                None => Verdict::waiting("shuyi-crew.ron names no `land.pr_ready` to ask"),
            },
        };
    };
    match asked(root, "land.pr_ready", template, &run.branch, end) {
        Ok(out) => on_the_base(root, &config.land, &run.branch, answer(&out)),
        Err(e) => Verdict::unread(&e),
    }
}

/// The project's `verdict` of `branch`, against what merged since its checks
/// ran (ticket 0212), where items land side by side: a `ready` whose checks
/// depend on it needs the base taken in, and one it can't be told of waits.
/// A fix that is a conflict is marked as one, for `step` to offer.
fn on_the_base(root: &Path, land: &Land, branch: &str, verdict: Verdict) -> Verdict {
    if !land.side_by_side() || verdict.word == WAITING {
        return verdict;
    }
    if verdict.word == FIX {
        let again = verdict.again || conflicts(root, land, branch);
        return Verdict { again, ..verdict };
    }
    match rerun::tips(root, land, branch).and_then(|tips| rerun::needed(root, land, &tips)) {
        Ok(None) => verdict,
        Ok(Some(why)) => Verdict {
            again: true,
            ..Verdict::new(FIX, why)
        },
        Err(why) => Verdict::failed(format!(
            "whether its checks depend on what merged since can't be told: {why}"
        )),
    }
}

/// Whether a branch's pull request can be merged now, as `land` asks it
/// before it merges (ticket 0131).
pub(crate) enum Ready {
    /// It can.
    Yes,
    /// Its checks, or the host, have not ended: why.
    Pending(String),
    /// Its checks depend on what merged since: the base has to be taken in
    /// (ticket 0212).
    Behind(String),
    /// It can't, or no answer that says so could be read: why.
    No(String),
}

/// What the project's `land.pr_ready` says of `branch` now. The run's
/// worker, at work in the `land` that asks, keeps nothing back here.
pub(crate) fn now(root: &Path, config: &Config, branch: &str) -> Ready {
    let Some(template) = &config.land.pr_ready else {
        return Ready::No("shuyi-crew.ron names no `land.pr_ready` to ask".to_owned());
    };
    match asked(root, "land.pr_ready", template, branch, deadline_from_now()) {
        Ok(out) => {
            let pending = out.split_whitespace().next() == Some("pending");
            let said = answer(&out);
            let green = said.word == READY;
            match on_the_base(root, &config.land, branch, said) {
                Verdict { word: READY, .. } => Ready::Yes,
                Verdict {
                    why, again: true, ..
                } if green => Ready::Behind(why),
                Verdict { why, .. } if pending => Ready::Pending(why),
                Verdict { why, .. } => Ready::No(why),
            }
        }
        Err(why) => Ready::No(why),
    }
}

/// Whether `branch`, as pushed, conflicts with the base; false where that
/// can't be told.
pub(crate) fn conflicts(root: &Path, land: &Land, branch: &str) -> bool {
    rerun::tips(root, land, branch).is_ok_and(|tips| rerun::conflicts(root, &tips))
}

/// What the command `template` of `field` prints for `branch`. Its standard
/// error stays out of the store, whose file per command takes one call at a
/// time ([`crate::stderr`]); a failure says its last line.
pub(crate) fn asked(
    root: &Path,
    field: &str,
    template: &str,
    branch: &str,
    end: Instant,
) -> Result<String, String> {
    if !plain_branch(branch) {
        return Err(format!("`{branch}` can't be given to `{field}`"));
    }
    if end <= Instant::now() {
        return Err(format!("no time was left to run `{field}`"));
    }
    let command = ProjectCommand::new(field, template, &[("{branch}", branch)]);
    let mut started = command.shell();
    started.current_dir(root).stdin(Stdio::null());
    let name = format!("`{field}`");
    let out = deadline::output(&mut started, left(end), &name)?;
    if !out.status.success() {
        let said = String::from_utf8_lossy(&out.stderr);
        let last = said.lines().map(str::trim).rfind(|l| !l.is_empty());
        return Err(format!(
            "{name} failed: {}",
            short(last.unwrap_or("no reason given"), 150)
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `land.pr_ready`'s answer read (docs/shuyi-crew-ron.md): `ready`,
/// `pending` or `not-ready` and a reason on the first line, `settling`
/// alone on the second when a `pending` waits only on the host. Any other
/// answer is `waiting`, saying so.
fn answer(out: &str) -> Verdict {
    let mut lines = out.lines().map(str::trim);
    let first = lines.next().unwrap_or_default();
    let (word, why) = first.split_once(char::is_whitespace).unwrap_or((first, ""));
    let why = why.trim();
    let or = |other: &str| if why.is_empty() { other } else { why }.to_owned();
    match word {
        "ready" => Verdict::new(READY, why),
        "pending" if lines.next() == Some("settling") => Verdict {
            settling: true,
            ..Verdict::waiting(UNSETTLED)
        },
        "pending" => Verdict::waiting(or("`land.pr_ready` doesn't say on what")),
        "not-ready" => Verdict::new(FIX, or("`land.pr_ready` doesn't say which")),
        _ => Verdict::waiting(format!(
            "`land.pr_ready` printed `{}`, not `ready`, `pending` or `not-ready`",
            short(first, 60)
        )),
    }
}

/// The line of `run` with `verdict`, at most [`LINE_BYTES`].
fn line(run: &Run, verdict: &Verdict) -> PrLine {
    let pr = match (&run.added, &run.pr) {
        (Some((_, title)), _) => format!(" {}", short(title, TITLE)),
        (None, Some(pr)) => format!(" {pr}"),
        (None, None) => String::new(),
    };
    let head = format!("{}{pr}: {}", run.item, verdict.word);
    let text = match (verdict.word, verdict.why.as_str()) {
        (_, "") => head,
        (READY, note) => format!("{head}, {note}"),
        (MERGED | CLOSED, how) => format!("{head} {how}"),
        (_, why) => format!("{head}: {why}"),
    };
    PrLine {
        item: run.item.clone(),
        branch: run.branch.clone(),
        pr: run.pr.clone(),
        verdict: verdict.word.to_owned(),
        // `short` adds a three-byte ellipsis past its bound.
        line: short(&text, LINE_BYTES - 3),
        settling: verdict.settling,
        again: verdict.again,
        unread: verdict.unread,
        head: None,
        told: None,
    }
}

/// What the line of a pull request with no item says of its merge (ticket
/// 0295), which is the user's: `told` has what was printed before. Each of
/// its commits is called ready once.
fn owned(mut line: PrLine, head: &str, told: &Told) -> PrLine {
    line.head = Some(head.to_owned());
    let knows = line.verdict != FIX && told.knows(&line);
    line.told = knows.then(|| head.to_owned());
    let words = match (line.verdict.as_str(), knows) {
        (READY, false) => ": every check is green. Tell the user that it is theirs to merge.",
        (READY | WAITING, true) => "; the user was told that it is theirs to merge",
        _ => return line,
    };
    // The words stay whole, whatever its title.
    let most = (LINE_BYTES - 3).saturating_sub(words.len() + 3);
    line.line = short(&line.line, most) + words;
    line
}

/// What a line says once a pull request couldn't be read for
/// [`UNREAD_LONG`].
const UNREAD_WORDS: &str = "couldn't be read for 10 minutes";

/// The reads that failed for so many seconds are said, once.
const UNREAD_LONG: u64 = 600;

/// Whether `line` says that its pull request couldn't be read for
/// [`UNREAD_LONG`].
pub fn is_unread_long(line: &PrLine) -> bool {
    line.verdict == WAITING && line.line.contains(UNREAD_WORDS)
}

/// The store's file of the pull requests that couldn't be read, each with
/// since when, in seconds since the Unix epoch: a watcher that ends
/// meanwhile starts no count anew.
const UNREAD: &str = "unread.json";

/// Counts, in `store`, since when each of `lines` couldn't be read at `now`,
/// and words those that couldn't for [`UNREAD_LONG`].
fn unread_since(store: &Store, lines: &mut [PrLine], now: u64) {
    let path = store.dir().join(UNREAD);
    let was: BTreeMap<String, u64> = std::fs::read_to_string(&path)
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default();
    let mut is = BTreeMap::new();
    for line in lines.iter_mut().filter(|l| l.unread) {
        let since = was.get(line.key()).copied().unwrap_or(now);
        is.insert(line.key().to_owned(), since);
        if now.saturating_sub(since) >= UNREAD_LONG {
            let head = format!(": {WAITING}: ");
            line.line = short(
                &line
                    .line
                    .replacen(&head, &format!("{head}{UNREAD_WORDS}: "), 1),
                LINE_BYTES - 3,
            );
        }
    }
    if is != was
        && let Err(e) = serde_json::to_string(&is)
            .map_err(|e| e.to_string())
            .and_then(|text| std::fs::write(&path, text).map_err(|e| e.to_string()))
    {
        eprintln!("shuyi-crew: {}: {e}", path.display());
    }
}

/// The lines of the runs of `events` whose pull request is open, as `reader` says, read
/// side by side by `end`.
fn read(
    root: &Path,
    config: &Config,
    reader: &Reader,
    events: &[Event],
    open: Option<&BTreeMap<String, String>>,
    end: Instant,
) -> Vec<PrLine> {
    let mut runs = runs(config, events);
    let Reader::GitHub(repo) = reader else {
        // No command is given a number.
        runs.retain(|run| run.added.is_none());
        return listed(root, config, reader, runs, open, end);
    };
    let tips: Vec<Option<String>> = runs.iter().map(|r| r.tip(root)).collect();
    let sought: Vec<Sought<'_>> = runs
        .iter()
        .zip(&tips)
        .map(|(run, tip)| Sought {
            branch: run.key(),
            number: run.added.as_ref().map(|(number, _)| *number),
            open: None,
            unread: false,
            tip: tip.as_deref(),
        })
        .collect();
    let taken = branches_of_runs(events);
    let read = github::read_runs(root, repo, &sought, &taken, Depth::Checks, end);
    // One an item has now has that item's line alone.
    let items: BTreeSet<u64> = (runs.iter())
        .filter(|run| run.added.is_none())
        .filter_map(|run| github::current(read.get(run.key())?.as_ref().ok()?))
        .filter(|pr| pr.state == State::Open)
        .map(|pr| pr.number)
        .collect();
    let own = |run: &Run| (run.added.as_ref()).is_none_or(|(number, _)| !items.contains(number));
    let runs: Vec<Run> = runs.iter().filter(|run| own(run)).cloned().collect();
    let told = Store::open(root).map_or_else(|_| Told::default(), |store| Told::read(&store));
    let of_run = |mut run: Run| -> Option<PrLine> {
        match read.get(run.key())? {
            Ok(prs) => {
                let pr = github::current(prs).filter(|pr| pr.state == State::Open)?;
                run.pr = Some(format!("#{}", pr.number));
                let verdict = verdict(root, config, &run, Some((repo, pr)), end);
                let line = line(&run, &verdict);
                Some(if run.added.is_some() {
                    owned(line, pr.head.commit(), &told)
                } else {
                    line
                })
            }
            // Only a run handed back is known to have one.
            Err(why) => (run.worker.is_none()).then(|| line(&run, &Verdict::unread(why))),
        }
    };
    side_by_side(&runs, &|run| of_run(run.clone()))
}

/// `one` of each of `runs`, side by side.
fn side_by_side(runs: &[Run], one: &(dyn Fn(&Run) -> Option<PrLine> + Sync)) -> Vec<PrLine> {
    std::thread::scope(|scope| {
        let reads: Vec<_> = runs
            .iter()
            .map(|run| {
                (
                    run,
                    scope.spawn(shuyi_crew::deadline::same(move || one(run))),
                )
            })
            .collect();
        reads
            .into_iter()
            .filter_map(|(run, read)| {
                read.join().unwrap_or_else(|_| {
                    Some(line(run, &Verdict::waiting("its verdict wasn't read")))
                })
            })
            .collect()
    })
}

/// [`read`] by the project's own commands. `open` is the host's list of open pull requests; without one, a
/// run counts when the project's `land.pr_state` says `open` or can't say,
/// or, with none named, once its worker handed it back.
fn listed(
    root: &Path,
    config: &Config,
    reader: &Reader,
    runs: Vec<Run>,
    open: Option<&BTreeMap<String, String>>,
    end: Instant,
) -> Vec<PrLine> {
    let listed: Vec<Run> = runs
        .into_iter()
        .filter_map(|mut run| match open {
            Some(open) => {
                run.pr = Some(open.get(&run.branch)?.clone());
                Some(run)
            }
            None if !reader.reads() => run.worker.is_none().then_some(run),
            None => Some(run),
        })
        .collect();
    let one = |run: &Run| -> Option<PrLine> {
        // Where the project says only where it stands, that is asked whatever
        // the list has: Shuyi Crew's own verdict doesn't know it.
        let own = config.land.pr_ready.is_none();
        if reader.reads() && (own || open.is_none()) {
            let ask = |line: &str, branch: &str| asked(root, "land.pr_state", line, branch, end);
            let said = reader.said_of(root, &config.land.main, &run.branch, end, &ask);
            match said.as_deref().map(pr_word) {
                // Unread, only a run handed back is known to have one.
                Ok(None | Some(PrState::Unknown(_))) | Err(_) if run.worker.is_some() => {
                    return None;
                }
                Ok(None | Some(PrState::Unknown(_))) if own => {
                    let why = "`land.pr_state` doesn't say where it stands";
                    return Some(line(run, &Verdict::unread(why)));
                }
                Err(why) if own => return Some(line(run, &Verdict::unread(why))),
                Ok(None | Some(PrState::Open | PrState::Unknown(_))) | Err(_) => {}
                Ok(Some(_)) => return None,
            }
        }
        Some(line(run, &verdict(root, config, run, None, end)))
    };
    side_by_side(&listed, &one)
}

/// Whether anybody says if this project's pull requests can be merged.
pub fn answers(root: &Path, config: &Config) -> bool {
    config.land.pr_ready.is_some() || pull::judged(root, config).is_some()
}

/// A line for each open pull request of the course, read afresh under one
/// deadline; none for a project that names no `land.pr_ready` and isn't on
/// `github.com`.
pub fn lines(root: &Path, config: &Config, events: &[Event]) -> Vec<PrLine> {
    let reader = Reader::of(root, config);
    if !answers(root, config) {
        return Vec::new();
    }
    if runs(config, events).is_empty() {
        return Vec::new();
    }
    let end = deadline_from_now();
    // GitHub's own reading needs no list beside it.
    let open = match reader {
        Reader::GitHub(_) => None,
        _ => others::open_prs(root, left(end)).ok(),
    };
    read(root, config, &reader, events, open.as_ref(), end)
}

/// The texts of `lines` as the conductor's prose, within a bound of their
/// own, so no other part of an answer pushes them out: past it each is cut
/// shorter, then the last ones are a count.
pub fn prose(lines: &[PrLine]) -> Vec<String> {
    let bytes = crate::prose::limit();
    let whole: Vec<String> = lines.iter().map(|l| l.line.clone()).collect();
    if crate::prose::fits(&whole, bytes) {
        return whole;
    }
    // What the user is to be told is said whole.
    let most = |l: &PrLine| {
        let owed = l.head.is_some() && l.verdict == READY && l.told.is_none();
        if owed { LINE_BYTES } else { 110 }
    };
    let mut kept: Vec<String> = lines.iter().map(|l| short(&l.line, most(l))).collect();
    let more = |n: usize| format!("{n} more open pull requests: `shuyi-crew pr <item>` says each.");
    let mut cut = 0;
    while kept.len() > 1 && !crate::prose::fits(&kept, bytes.saturating_sub(more(99_999).len() + 1))
    {
        kept.pop();
        cut += 1;
    }
    if cut > 0 {
        kept.push(more(cut));
    }
    kept
}

/// A `pull-requests` event's head line: what ended, or that the base moved.
pub fn head(ended: &[String], moved: bool) -> Option<String> {
    if ended.is_empty() {
        return moved.then(|| "the base moved".to_owned());
    }
    let more = match ended.len().saturating_sub(NAMES) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    let named: Vec<&str> = ended.iter().take(NAMES).map(String::as_str).collect();
    Some(format!("{}{more}", named.join(", ")))
}

/// Why the merge of `run`'s pull request is the user's, `None` where `land`
/// merges it: the one place that says who merges (`AGENTS.md` rule 1).
fn users_to_merge(config: &Config, events: &[Event], run: &Run) -> Option<String> {
    if run.added.is_some() {
        return Some("it has no item, and `land` merges only an item's".to_owned());
    }
    if config.land.merge.is_none() {
        return Some("the project leaves every merge to the user".to_owned());
    }
    let changes = format!("it changes `{}`", crate::config::FILE);
    events
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            Kind::MergeHeld {
                item,
                item_branch,
                user,
                ..
            } if *item == run.item && *item_branch == run.branch => Some(*user),
            Kind::MergeDone {
                item, item_branch, ..
            }
            | Kind::MergeRefused {
                item, item_branch, ..
            }
            | Kind::MergeUnknown {
                item, item_branch, ..
            } if *item == run.item && *item_branch == run.branch => Some(false),
            _ => None,
        })?
        .then_some(changes)
}

/// The course's open pull requests that are ready and the user's to merge
/// (ticket 0304), by number, as the journal and the watcher's record last had
/// them: the host isn't asked. One the user has still to sign off isn't
/// among them: its change is shown to them first.
pub fn to_merge(root: &Path, config: &Config, store: &Store, events: &[Event]) -> Vec<MergePr> {
    let Some(course) = crate::course::now(events).filter(|_| config.land.to == Target::PullRequest)
    else {
        return Vec::new();
    };
    // Each one's last verdict. One that waits only on the host to work out
    // its merge keeps the one before, or each merge would take it away for a
    // moment.
    let mut last: BTreeMap<&str, &PrLine> = BTreeMap::new();
    for event in events {
        let Kind::PullRequests { ended, prs, .. } = &event.kind else {
            continue;
        };
        let gone: Vec<&str> = ended.iter().filter_map(|e| e.split(' ').next()).collect();
        last.retain(|_, line| line.pr.as_deref().is_none_or(|pr| !gone.contains(&pr)));
        for line in prs {
            if !(line.settling && last.contains_key(line.key())) {
                last.insert(line.key(), line);
            }
        }
    }
    let open = crate::unwatched::last_open(&course, events, store.watcher_record().as_ref());
    let previews = crate::preview::shown(events);
    let plan = crate::plan::last_plan(store);
    let unsigned = |item: &String| {
        previews.contains_key(item)
            || (crate::course::signed_off(events, item).is_none()
                && plan.as_ref().is_some_and(|p| p.awaiting.contains(item)))
    };
    let mut found: BTreeMap<u64, MergePr> = BTreeMap::new();
    // An item's comes first, and is that item's alone.
    let mut items: BTreeSet<u64> = BTreeSet::new();
    for run in runs(config, events) {
        let Some(line) = last.get(run.key()) else {
            continue;
        };
        let number = line.pr.as_deref().and_then(|pr| pr.strip_prefix('#'));
        let Some(number) = number.and_then(|n| n.parse().ok()) else {
            continue;
        };
        if run.added.is_none() {
            items.insert(number);
        } else if items.contains(&number) {
            continue;
        }
        if line.verdict != READY
            || run.worker.is_some()
            || unsigned(&run.item)
            || !open.iter().any(|o| o.item == run.item)
        {
            continue;
        }
        let Some(why) = users_to_merge(config, events, &run) else {
            continue;
        };
        let title = match run.added {
            Some((_, title)) => Some(title),
            None => plan.as_ref().and_then(|p| p.titles.get(&run.item).cloned()),
        };
        let pr = MergePr {
            number,
            title,
            url: github::address(root, number),
            why,
        };
        found.insert(number, pr);
    }
    found.into_values().collect()
}

// ---- The watcher's part ---------------------------------------------------

/// What the journal's last `pull-requests` event leaves known.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Known {
    /// That event's id; `None` before the first.
    event: Option<String>,
    /// The base's tip on `origin`.
    base: Option<String>,
    /// When the last ended pull request seen ended; empty for none yet,
    /// `None` while the host's list was never read.
    seen: Option<String>,
    /// Each branch's last line.
    last: BTreeMap<String, PrLine>,
}

fn known(events: &[Event]) -> Known {
    let mut known = Known::default();
    for e in events {
        if let Kind::PullRequests {
            base, seen, prs, ..
        } = &e.kind
        {
            known.event = Some(e.id.clone());
            known.base.clone_from(base);
            known.seen.clone_from(seen);
            for pr in prs {
                known.last.insert(pr.key().to_owned(), pr.clone());
            }
        }
    }
    known
}

/// What happened to the base since `known`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct News {
    ended: Vec<String>,
    moved: bool,
}

impl News {
    fn of(known: &Known, host: &Host) -> Self {
        let ended = match (&known.seen, &host.ended) {
            (Some(seen), Some(ended)) => {
                let mut new: Vec<&Ended> = ended.iter().filter(|e| e.at > *seen).collect();
                new.sort_by(|a, b| a.at.cmp(&b.at));
                new.iter().map(|e| e.text()).collect()
            }
            _ => Vec::new(),
        };
        let moved = matches!((&known.base, &host.base), (Some(was), Some(now)) if was != now);
        Self { ended, moved }
    }

    fn any(&self) -> bool {
        self.moved || !self.ended.is_empty()
    }
}

/// One look at the host and at the course's open pull requests.
#[derive(Debug, Clone, Default)]
struct Look {
    host: Host,
    lines: Vec<PrLine>,
}

/// Looks, tells the time and sleeps: [`Real`], or a test's.
trait Eyes {
    fn now(&mut self) -> Duration;
    fn sleep(&mut self, span: Duration);
    /// The time, in seconds since the Unix epoch.
    fn clock(&mut self) -> u64;
    /// A fresh look; what the host doesn't answer is as in `before`.
    fn look(&mut self, before: &Host) -> Look;
}

struct Real<'a> {
    root: &'a Path,
    config: &'a Config,
    store: &'a Store,
    began: Instant,
}

impl Eyes for Real<'_> {
    fn now(&mut self) -> Duration {
        self.began.elapsed()
    }

    fn sleep(&mut self, span: Duration) {
        std::thread::sleep(span);
    }

    fn clock(&mut self) -> u64 {
        crate::watch::question::now()
    }

    fn look(&mut self, before: &Host) -> Look {
        let reader = Reader::of(self.root, self.config);
        let list = !matches!(reader, Reader::GitHub(_));
        let host = others::host(self.root, &self.config.land.main, list);
        // Never one from before: a pull request merged since is in it.
        let open = host.open.clone();
        let host = host.or(before);
        // The runs too, read anew: a worker hands back while this waits.
        let events = self.store.events().unwrap_or_default();
        let end = deadline_from_now();
        let lines = read(self.root, self.config, &reader, &events, open.as_ref(), end);
        Look { host, lines }
    }
}

/// `look`, taken when `news` was found, waited on until the host settled:
/// read again every [`AGAIN`] until no line waits only on the host and what
/// moved the base is named, for [`SETTLE`] at most. Another merge or close
/// meanwhile starts that time anew, and the news returned names both.
fn settle(eyes: &mut dyn Eyes, known: &Known, mut look: Look) -> (Look, News) {
    let mut news = News::of(known, &look.host);
    let start = eyes.now();
    let mut from = start;
    loop {
        let now = eyes.now();
        let named = !news.ended.is_empty()
            || look.host.ended.is_none()
            || now.saturating_sub(from) >= NAMED;
        let settled = named && !look.lines.iter().any(|l| l.settling);
        if look.lines.is_empty()
            || settled
            || now.saturating_sub(from) >= SETTLE
            || now.saturating_sub(start) >= LONGEST
        {
            return (look, news);
        }
        eyes.sleep(AGAIN);
        let next = eyes.look(&look.host);
        let then = News::of(known, &next.host);
        if next.host.base != look.host.base || then.ended.len() > news.ended.len() {
            from = eyes.now();
        }
        look = next;
        news = then;
    }
}

/// What a watcher keeps from pass to pass: since when each branch's line,
/// last ready, waits only on the host.
#[derive(Debug, Default)]
pub struct Watching {
    unsettled: BTreeMap<String, Duration>,
    began: Option<Instant>,
    /// Its only look: no later one can say that a line settled too late.
    once: bool,
    /// It waits for no host (ticket 0255): a merge is said at once, with what
    /// the host has settled, and [`Self::again`] asks for the rest.
    live: bool,
    /// Since when the base has moved with no pull request named for it.
    unnamed: Option<Duration>,
    /// When a line of the last look waited only on the host.
    settling: bool,
}

impl Watching {
    /// For one look, as `watch --now` has (ticket 0097).
    pub fn once() -> Self {
        Self {
            once: true,
            ..Self::default()
        }
    }

    /// For a watcher that looks again by itself (`watch --until-event`).
    pub fn live() -> Self {
        Self {
            live: true,
            ..Self::default()
        }
    }

    /// Whether to look again soon: the host has something to work out still,
    /// and has had less than [`SETTLE`] for it.
    pub fn again(&self) -> Option<Duration> {
        let now = self.began.map_or(Duration::ZERO, |began| began.elapsed());
        let young = |since: &Duration| now.saturating_sub(*since) < SETTLE;
        (self.unnamed.is_some() || (self.settling && self.unsettled.values().any(young)))
            .then_some(AGAIN)
    }

    /// One timed read (`watch --until-event`): journals a `pull-requests`
    /// event when there is something to say, and says nothing itself. A
    /// project nobody [`answers`] for has none.
    pub fn pass(&mut self, root: &Path, config: &Config, store: &Store) -> Result<(), String> {
        if !answers(root, config) {
            return Ok(());
        }
        let began = *self.began.get_or_insert_with(Instant::now);
        let mut eyes = Real {
            root,
            config,
            store,
            began,
        };
        self.pass_with(&mut eyes, store, &|| Writer::here(root))
    }

    fn pass_with(
        &mut self,
        eyes: &mut dyn Eyes,
        store: &Store,
        writer: &dyn Fn() -> Writer,
    ) -> Result<(), String> {
        let known = known(&store.events()?);
        let mut look = eyes.look(&Host::default());
        // Cut short, it couldn't be read for want of time alone.
        if !shuyi_crew::deadline::is_spent() {
            unread_since(store, &mut look.lines, eyes.clock());
        }
        let found = self.found(eyes, &known, look);
        // Cut short, it may call a ready one unready: the next look tells.
        let Some(kind) = found.filter(|_| !shuyi_crew::deadline::is_spent()) else {
            return Ok(());
        };
        let writer = writer();
        let held = store.lock()?;
        // Another watcher wrote while this one read: its event stands, and
        // the next pass goes on from it.
        if self::known(&held.events()?).event == known.event {
            held.append(kind, &writer)?;
        }
        Ok(())
    }

    /// The event `look` calls for, if any.
    fn found(&mut self, eyes: &mut dyn Eyes, known: &Known, look: Look) -> Option<Kind> {
        self.settling = look.lines.iter().any(|l| l.settling);
        let news = News::of(known, &look.host);
        if news.any() {
            // With none of them read, there is nothing to answer with: the
            // next look has the same news, and tells it with the verdicts.
            if !any_said(known, &look.lines) {
                self.unnamed = None;
                return None;
            }
            let (mut look, news) = if self.live {
                let now = eyes.now();
                if news.ended.is_empty() && look.host.ended.is_some() {
                    // What moved it is listed in a moment.
                    let since = *self.unnamed.get_or_insert(now);
                    if now.saturating_sub(since) < NAMED {
                        return None;
                    }
                }
                (look, news)
            } else {
                settle(eyes, known, look)
            };
            self.unnamed = None;
            if !any_said(known, &look.lines) {
                return None;
            }
            look.lines
                .retain(|l| !l.unread || is_lost(known.last.get(l.key()), l));
            self.unsettled.clear();
            let now = eyes.now();
            for line in look.lines.iter().filter(|l| l.settling) {
                self.unsettled.insert(line.key().to_owned(), now);
            }
            return Some(event(known, &look.host, news, look.lines));
        }
        self.unnamed = None;
        let now = eyes.now();
        let changed: Vec<PrLine> = look
            .lines
            .into_iter()
            .filter(|l| self.changed(known.last.get(l.key()), l, now))
            .collect();
        // The first look at the base or at the list wakes nobody, and is
        // written for the next one to be compared with.
        let first = (known.base.is_none() && look.host.base.is_some())
            || (known.seen.is_none() && look.host.ended.is_some());
        (first || !changed.is_empty()).then(|| event(known, &look.host, News::default(), changed))
    }

    /// Whether `now` is news after `was`, the branch's last line: it went
    /// from ready to not ready or back (a pull request never seen wasn't
    /// ready), or it settled. One that waits only on the host is no news
    /// until it has for [`SETTLE`], or at once where this look is the only one.
    /// One that couldn't be read is no verdict (ticket 0263): `was` stands,
    /// until it couldn't for [`UNREAD_LONG`].
    fn changed(&mut self, was: Option<&PrLine>, now: &PrLine, at: Duration) -> bool {
        if now.unread {
            return is_lost(was, now);
        }
        // Read again, it is written, so that a second long outage is said.
        let was_lost = was.is_some_and(is_unread_long);
        let was_ready = was.is_some_and(|w| w.verdict == READY);
        if now.settling {
            let since = *self.unsettled.entry(now.key().to_owned()).or_insert(at);
            return was_lost || (was_ready && (self.once || at.saturating_sub(since) >= SETTLE));
        }
        self.unsettled.remove(now.key());
        // Another commit of one with no item is ready anew (ticket 0295).
        let another = was.is_some_and(|w| w.head.is_some() && w.head != now.head);
        let is_ready = now.verdict == READY;
        was_lost
            || was.is_some_and(|w| w.settling)
            || was_ready != is_ready
            || (is_ready && another)
    }
}

/// Whether `now`, which couldn't be read, is to be said after `was`, the
/// branch's last line: once, when it couldn't for [`UNREAD_LONG`].
fn is_lost(was: Option<&PrLine>, now: &PrLine) -> bool {
    is_unread_long(now) && !was.is_some_and(is_unread_long)
}

/// Whether one of `lines` is to be said, or there is none at all.
fn any_said(known: &Known, lines: &[PrLine]) -> bool {
    lines.is_empty()
        || lines
            .iter()
            .any(|l| !l.unread || is_lost(known.last.get(l.key()), l))
}

/// The `pull-requests` event of `news` and `prs`, with what is known now.
fn event(known: &Known, host: &Host, news: News, prs: Vec<PrLine>) -> Kind {
    let latest = host
        .ended
        .as_ref()
        .map(|e| e.iter().map(|e| e.at.clone()).max().unwrap_or_default());
    Kind::PullRequests {
        base: host.base.clone().or_else(|| known.base.clone()),
        seen: latest.max(known.seen.clone()),
        ended: news.ended,
        moved: news.moved,
        prs,
    }
}

#[cfg(test)]
mod tests {
    use std::collections::VecDeque;

    use super::*;

    fn run_of(item: &str) -> Run {
        Run {
            item: item.to_owned(),
            added: None,
            branch: format!("t{item}"),
            pr: Some(format!("#{item}")),
            worker: None,
            from: None,
        }
    }

    /// The line of `item` when the project's command prints `out`.
    fn says(item: &str, out: &str) -> PrLine {
        line(&run_of(item), &answer(out))
    }

    fn settling(item: &str) -> PrLine {
        says(item, "pending not yet\nsettling\n")
    }

    #[test]
    fn the_commands_words_become_the_line() {
        let text = |out: &str| says("0159", out).line;
        assert_eq!(text("ready\n"), "0159 #0159: ready");
        assert_eq!(
            text("ready old checks\r\n"),
            "0159 #0159: ready, old checks"
        );
        assert_eq!(text("pending a review\n"), "0159 #0159: waiting: a review");
        assert_eq!(text("not-ready lint"), "0159 #0159: needs a fix: lint");
        assert_eq!(
            text("pending x\nsettling\n"),
            format!("0159 #0159: waiting: {UNSETTLED}")
        );
        for unread in ["", "Ready", "readyish", "yes", "{}"] {
            assert_eq!(says("0159", unread).verdict, WAITING, "{unread}");
        }
        // Only a `pending` settles.
        assert!(!says("0159", "ready\nsettling").settling);
        let long = text(&format!("not-ready {}", "\u{e9}".repeat(400)));
        assert!(long.len() <= LINE_BYTES, "{}", long.len());
    }

    #[test]
    fn the_prose_keeps_its_own_bound_and_counts_what_it_cuts() {
        let many: Vec<PrLine> = (0..60)
            .map(|n| {
                says(
                    &format!("{n:04}"),
                    &format!("not-ready {}", "x".repeat(250)),
                )
            })
            .collect();
        let said = prose(&many);
        assert!(crate::prose::fits(&said, crate::prose::limit()), "{said:?}");
        let last = said.last().map_or("", String::as_str);
        let cut = 60 - (said.len() - 1);
        assert!(last.starts_with(&format!("{cut} more open")), "{last}");
    }

    #[test]
    fn a_head_line_names_what_ended_or_that_the_base_moved() {
        assert_eq!(head(&[], false), None);
        assert_eq!(head(&[], true).as_deref(), Some("the base moved"));
        let ended: Vec<String> = (1..=7).map(|n| format!("#{n} merged")).collect();
        assert_eq!(head(&ended[..1], true).as_deref(), Some("#1 merged"));
        assert_eq!(
            head(&ended, true).as_deref(),
            Some("#1 merged, #2 merged, #3 merged, #4 merged, #5 merged and 2 more")
        );
    }

    /// The looks a test plans, each taken once and the last one kept, on a
    /// clock that only `sleep` moves.
    struct Fake {
        now: Duration,
        looks: VecDeque<Look>,
        /// Run at each look: another watcher, writing meanwhile.
        meanwhile: Option<Box<dyn Fn()>>,
    }

    impl Fake {
        fn new(looks: Vec<Look>) -> Self {
            Self {
                now: Duration::ZERO,
                looks: looks.into(),
                meanwhile: None,
            }
        }

        fn next(&mut self, look: Look) {
            self.looks = [look].into();
        }
    }

    impl Eyes for Fake {
        fn now(&mut self) -> Duration {
            self.now
        }

        fn sleep(&mut self, span: Duration) {
            self.now += span;
        }

        fn clock(&mut self) -> u64 {
            self.now.as_secs()
        }

        fn look(&mut self, _: &Host) -> Look {
            if let Some(meanwhile) = &self.meanwhile {
                meanwhile();
            }
            let next = if self.looks.len() > 1 {
                self.looks.pop_front()
            } else {
                self.looks.front().cloned()
            };
            next.unwrap_or_default()
        }
    }

    /// A look: the base's tip, what ended (number, merged, when), the lines.
    fn look(base: &str, ended: &[(u64, bool, &str)], lines: &[PrLine]) -> Look {
        Look {
            host: Host {
                base: Some(base.to_owned()),
                open: None,
                ended: Some(
                    ended
                        .iter()
                        .map(|(number, merged, at)| Ended {
                            number: *number,
                            merged: *merged,
                            at: (*at).to_owned(),
                        })
                        .collect(),
                ),
            },
            lines: lines.to_vec(),
        }
    }

    /// A store of its own for `name`, gone at the test's end.
    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir()
                .join(format!("shuyi-crew-ready-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
            Self(dir)
        }

        fn store(&self) -> Store {
            Store::at(self.0.clone()).unwrap_or_else(|e| panic!("{e}"))
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    /// One pass; what it wrote that wakes, as the conductor's prose reads
    /// it: the head line first, if any, then the lines.
    fn pass(watching: &mut Watching, eyes: &mut Fake, store: &Store) -> Vec<String> {
        let events = |s: &Store| s.events().unwrap_or_else(|e| panic!("{e}"));
        let before = events(store).len();
        watching
            .pass_with(eyes, store, &Writer::default)
            .unwrap_or_else(|e| panic!("{e}"));
        let after = events(store);
        let new: Vec<&Event> = crate::watch::after(&after, before as u64);
        if new.is_empty() {
            return Vec::new();
        }
        let mut said = crate::watch::wake_prose_in(
            &new,
            &std::collections::BTreeSet::new(),
            1536,
            crate::watch::next_watcher(&new),
        );
        said.pop();
        said
    }

    const OLD: (u64, bool, &str) = (150, true, "2026-12-23T01:00:00Z");
    const M161: (u64, bool, &str) = (161, true, "2026-12-23T02:00:00Z");
    const M162: (u64, bool, &str) = (162, false, "2026-12-23T03:00:00Z");

    /// A watcher that has said that 0159 is ready, on the base `b1`.
    fn begun(store: &Store) -> (Watching, Fake) {
        let mut watching = Watching::default();
        let mut eyes = Fake::new(vec![look("b1", &[OLD], &[says("0159", "ready")])]);
        let first = pass(&mut watching, &mut eyes, store);
        assert_eq!(first, ["0159 #0159: ready"]);
        assert_eq!(pass(&mut watching, &mut eyes, store), Vec::<String>::new());
        (watching, eyes)
    }

    /// 2026-12-23: #161 merged and #159 stayed ready, and nobody said so.
    #[test]
    fn a_merge_is_answered_for_though_the_verdict_stays_ready() {
        let folder = Folder::new("still-ready");
        let store = folder.store();
        let (mut watching, mut eyes) = begun(&store);
        eyes.next(look("b2", &[M161, OLD], &[says("0159", "ready")]));
        assert_eq!(
            pass(&mut watching, &mut eyes, &store),
            ["#161 merged", "0159 #0159: ready"]
        );
        assert_eq!(eyes.now, Duration::ZERO, "it waited for nothing");
        assert_eq!(pass(&mut watching, &mut eyes, &store), Vec::<String>::new());
    }

    /// Two reports read at once: the first said the one that then merged.
    #[test]
    fn a_pull_request_that_merged_since_an_unread_report_isnt_said_again() {
        let folder = Folder::new("unread");
        let store = folder.store();
        let both = [says("0159", "ready"), says("0161", "ready")];
        let mut eyes = Fake::new(vec![look("b1", &[OLD], &both)]);
        assert_eq!(pass(&mut Watching::default(), &mut eyes, &store).len(), 2);
        eyes.next(look("b2", &[M161, OLD], &both[..1]));
        pass(&mut Watching::default(), &mut eyes, &store);
        let events = store.events().unwrap_or_else(|e| panic!("{e}"));
        let said = crate::watch::wake_prose(&crate::watch::after(&events, 0));
        assert_eq!(said[..2], ["#161 merged", "0159 #0159: ready"]);
        assert_eq!(said.len(), 3, "{said:?}");
    }

    #[test]
    fn a_close_and_a_moved_base_are_answered_for_and_a_conflict_beside_a_ready_one() {
        let folder = Folder::new("close");
        let store = folder.store();
        let (mut watching, mut eyes) = begun(&store);
        // Closed unmerged: the base stays.
        let both = [
            says("0159", "ready"),
            says("0160", "not-ready conflict with main in a.rs"),
        ];
        eyes.next(look("b1", &[M162, OLD], &both));
        assert_eq!(
            pass(&mut watching, &mut eyes, &store),
            [
                "#162 closed",
                "0159 #0159: ready",
                "0160 #0160: needs a fix: conflict with main in a.rs"
            ]
        );
        // Moved with no pull request listed, waited for a while.
        eyes.next(look("b2", &[M162, OLD], &both));
        assert_eq!(pass(&mut watching, &mut eyes, &store)[0], "the base moved");
        assert_eq!(eyes.now, NAMED);
        // A host that lists none isn't waited for.
        let mut unlisted = look("b3", &[], &both);
        unlisted.host.ended = None;
        eyes.next(unlisted);
        assert_eq!(pass(&mut watching, &mut eyes, &store)[0], "the base moved");
        assert_eq!(eyes.now, NAMED);
    }

    #[test]
    fn with_no_other_pull_request_open_a_merge_wakes_nobody_then_or_later() {
        let folder = Folder::new("alone");
        let store = folder.store();
        let (mut watching, mut eyes) = begun(&store);
        eyes.next(look("b2", &[M161, OLD], &[]));
        assert_eq!(pass(&mut watching, &mut eyes, &store), Vec::<String>::new());
        // One opened since hears nothing of that merge.
        eyes.next(look("b2", &[M161, OLD], &[says("0160", "pending checks")]));
        assert_eq!(pass(&mut watching, &mut eyes, &store), Vec::<String>::new());
    }

    #[test]
    fn a_verdict_that_settles_in_time_is_reported_once_settled() {
        let folder = Folder::new("settles");
        let store = folder.store();
        let (mut watching, mut eyes) = begun(&store);
        let wait = look("b2", &[M161, OLD], &[settling("0159")]);
        let done = look("b2", &[M161, OLD], &[says("0159", "ready")]);
        eyes.looks = [wait.clone(), wait, done].into();
        assert_eq!(
            pass(&mut watching, &mut eyes, &store),
            ["#161 merged", "0159 #0159: ready"]
        );
        assert_eq!(eyes.now, AGAIN * 2);
        assert_eq!(pass(&mut watching, &mut eyes, &store), Vec::<String>::new());
    }

    #[test]
    fn a_verdict_that_settles_late_is_said_as_waiting_then_once_more() {
        for (n, settled) in ["ready", "not-ready conflict with main", "pending a check"]
            .into_iter()
            .enumerate()
        {
            let folder = Folder::new(&format!("late-{n}"));
            let store = folder.store();
            let (mut watching, mut eyes) = begun(&store);
            eyes.next(look("b2", &[M161, OLD], &[settling("0159")]));
            assert_eq!(
                pass(&mut watching, &mut eyes, &store),
                [
                    "#161 merged".to_owned(),
                    format!("0159 #0159: waiting: {UNSETTLED}")
                ]
            );
            assert_eq!(eyes.now, SETTLE);
            assert_eq!(pass(&mut watching, &mut eyes, &store), Vec::<String>::new());
            // By a new watcher too: the journal has it.
            let mut watching = Watching::default();
            eyes.next(look("b2", &[M161, OLD], &[says("0159", settled)]));
            let said = pass(&mut watching, &mut eyes, &store);
            assert_eq!(said, [says("0159", settled).line]);
            assert_eq!(pass(&mut watching, &mut eyes, &store), Vec::<String>::new());
        }
    }

    #[test]
    fn two_merges_close_together_are_one_report_on_the_newer_base() {
        let folder = Folder::new("two-merges");
        let store = folder.store();
        let (mut watching, mut eyes) = begun(&store);
        let merged = (163, true, "2026-12-23T03:00:00Z");
        let one = look("b2", &[M161, OLD], &[settling("0159")]);
        let two = look("b3", &[merged, M161, OLD], &[settling("0159")]);
        // The second comes a minute in: its own 90 s start there.
        let mut looks = vec![one; 13];
        looks.push(two);
        eyes.looks = looks.into();
        let said = pass(&mut watching, &mut eyes, &store);
        assert_eq!(said[0], "#161 merged, #163 merged");
        assert_eq!(said.len(), 2, "{said:?}");
        assert_eq!(eyes.now, AGAIN * 13 + SETTLE);
        let events = store.events().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(known(&events).base.as_deref(), Some("b3"));
    }

    #[test]
    fn only_a_turn_between_ready_and_not_ready_is_news_between_merges() {
        let folder = Folder::new("turns");
        let store = folder.store();
        let (mut watching, mut eyes) = begun(&store);
        for (out, wakes) in [
            ("ready with a note", false),
            ("pending a review", true),
            ("pending a check", false),
            ("not-ready lint", false),
            ("ready", true),
        ] {
            eyes.next(look("b1", &[OLD], &[says("0159", out)]));
            let said = pass(&mut watching, &mut eyes, &store);
            let want: Vec<String> = wakes.then(|| says("0159", out).line).into_iter().collect();
            assert_eq!(said, want, "{out}");
        }
        // The host at work with no merge known is no turn until it lasts.
        eyes.next(look("b1", &[OLD], &[settling("0159")]));
        assert_eq!(pass(&mut watching, &mut eyes, &store), Vec::<String>::new());
        // The only look there is says it at once, and the next not again.
        let one = Folder::new("one-look");
        let (_, mut eyes_once) = begun(&one.store());
        eyes_once.next(look("b1", &[OLD], &[says("0159", "ready")]));
        pass(&mut Watching::once(), &mut eyes_once, &one.store());
        for wants in [1, 0] {
            eyes_once.next(look("b1", &[OLD], &[settling("0159")]));
            let said = pass(&mut Watching::once(), &mut eyes_once, &one.store());
            assert_eq!(said.len(), wants, "{said:?}");
        }
        eyes.now += SETTLE;
        assert_eq!(pass(&mut watching, &mut eyes, &store).len(), 1);
    }

    /// Ticket 0255: a look cut short, as something else waits to be told,
    /// may call a ready one unready: nothing is written of it.
    #[test]
    fn a_look_cut_short_writes_nothing() {
        use shuyi_crew::deadline;
        let folder = Folder::new("cut-short");
        let store = folder.store();
        let (mut watching, mut eyes) = begun(&store);
        let turned = look("b2", &[OLD], &[says("0159", "not-ready lint")]);
        eyes.next(turned.clone());
        let count = || store.events().unwrap_or_else(|e| panic!("{e}")).len();
        let before = count();
        let all = deadline::share(std::time::Instant::now());
        pass(&mut watching, &mut eyes, &store);
        drop(all);
        assert_eq!(count(), before);
        // The next watcher, with its time, is told.
        eyes.next(turned);
        pass(&mut Watching::default(), &mut eyes, &store);
        assert_eq!(count(), before + 1);
    }

    /// Ticket 0263: a read that failed is no verdict. The last one stands,
    /// and 10 minutes of failures are one line, whichever watcher read.
    #[test]
    fn a_read_that_failed_says_nothing_until_it_lasts_then_once() {
        let folder = Folder::new("unread-long");
        let store = folder.store();
        let (mut watching, mut eyes) = begun(&store);
        let none = Vec::<String>::new();
        let failed = line(&run_of("0159"), &Verdict::unread("No server"));
        let ready = look("b1", &[OLD], &[says("0159", "ready")]);
        let unread = look("b1", &[OLD], std::slice::from_ref(&failed));
        eyes.next(unread.clone());
        assert_eq!(pass(&mut watching, &mut eyes, &store), none);
        eyes.now += Duration::from_secs(97);
        eyes.next(ready.clone());
        assert_eq!(pass(&mut watching, &mut eyes, &store), none);

        eyes.next(unread);
        assert_eq!(pass(&mut watching, &mut eyes, &store), none);
        eyes.now += Duration::from_secs(UNREAD_LONG - 1);
        assert_eq!(pass(&mut Watching::default(), &mut eyes, &store), none);
        eyes.now += Duration::from_secs(1);
        assert_eq!(
            pass(&mut Watching::default(), &mut eyes, &store),
            ["0159 #0159: waiting: couldn't be read for 10 minutes: couldn't read it (No server)"]
        );
        eyes.now += Duration::from_secs(UNREAD_LONG);
        assert_eq!(pass(&mut watching, &mut eyes, &store), none, "said once");
        eyes.next(ready);
        assert_eq!(
            pass(&mut watching, &mut eyes, &store),
            ["0159 #0159: ready"]
        );
    }

    /// Read again without being ready, a second long outage is said too.
    #[test]
    fn a_second_long_outage_is_said_again() {
        let failed = line(&run_of("0159"), &Verdict::unread("No server"));
        let unread = look("b1", &[OLD], std::slice::from_ref(&failed));
        let reads = ["pending a review", "not-ready lint", "pending x\nsettling"];
        for (n, between) in reads.iter().enumerate() {
            let folder = Folder::new(&format!("second-outage-{n}"));
            let store = folder.store();
            let (mut watching, mut eyes) = begun(&store);
            let mut outage = |eyes: &mut Fake| {
                eyes.next(unread.clone());
                let none = Vec::<String>::new();
                assert_eq!(pass(&mut watching, eyes, &store), none);
                eyes.now += Duration::from_secs(UNREAD_LONG);
                let said = pass(&mut watching, eyes, &store);
                assert_eq!(said.len(), 1, "{between}: {said:?}");
                assert!(said[0].contains(UNREAD_WORDS), "{between}: {said:?}");
                eyes.next(look("b1", &[OLD], &[says("0159", between)]));
                let said = pass(&mut watching, eyes, &store);
                assert_eq!(said, [says("0159", between).line]);
            };
            outage(&mut eyes);
            outage(&mut eyes);
        }
    }

    /// A base that moved writes no line of one that couldn't be read, and
    /// with none read, its news waits for one that is.
    #[test]
    fn a_merge_writes_no_line_of_one_that_couldnt_be_read() {
        let folder = Folder::new("unread-merge");
        let store = folder.store();
        let (mut watching, mut eyes) = begun(&store);
        let last = || {
            let events = store.events().unwrap_or_else(|e| panic!("{e}"));
            known(&events).last["t0159"].clone()
        };
        let failed = line(&run_of("0159"), &Verdict::unread("No server"));
        eyes.next(look("b2", &[M161, OLD], std::slice::from_ref(&failed)));
        assert_eq!(pass(&mut watching, &mut eyes, &store), Vec::<String>::new());
        assert_eq!(last(), says("0159", "ready"));
        // Another is read: the merge is told, and the first keeps its line.
        let fix = says("0160", "not-ready lint");
        eyes.next(look("b2", &[M161, OLD], &[failed.clone(), fix.clone()]));
        assert_eq!(
            pass(&mut watching, &mut eyes, &store),
            ["#161 merged".to_owned(), fix.line]
        );
        assert_eq!(last(), says("0159", "ready"));
        // Read by itself, the merge comes with it.
        let merged = (163, true, "2026-12-23T03:00:00Z");
        let all = [merged, M161, OLD];
        eyes.next(look("b3", &all, &[failed]));
        assert_eq!(pass(&mut watching, &mut eyes, &store), Vec::<String>::new());
        eyes.next(look("b3", &all, &[says("0159", "ready")]));
        assert_eq!(
            pass(&mut watching, &mut eyes, &store),
            ["#163 merged", "0159 #0159: ready"]
        );
    }

    /// The watcher that read while another wrote leaves it to that event.
    /// No lock is held while it reads: the other could not write else.
    #[test]
    fn two_watchers_write_one_event() {
        let folder = Folder::new("two-watchers");
        let store = folder.store();
        let (mut watching, mut eyes) = begun(&store);
        let merged = look("b2", &[M161, OLD], &[says("0159", "ready")]);
        eyes.next(merged.clone());
        let other = folder.0.clone();
        eyes.meanwhile = Some(Box::new(move || {
            let store = Store::at(other.clone()).unwrap_or_else(|e| panic!("{e}"));
            Watching::default()
                .pass_with(
                    &mut Fake::new(vec![merged.clone()]),
                    &store,
                    &Writer::default,
                )
                .unwrap_or_else(|e| panic!("{e}"));
        }));
        assert_eq!(
            pass(&mut watching, &mut eyes, &store),
            ["#161 merged", "0159 #0159: ready"]
        );
        assert_eq!(store.events().map(|e| e.len()), Ok(2));
    }
}
