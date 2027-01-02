//! Pull requests as GitHub has them, read through `gh` (ticket 0254). `gh`
//! signs in by itself; Shuyi Crew never sees a token and changes no setting
//! of it.
//!
//! GitHub gives up on a query after about ten seconds, and the checks are
//! what takes it long (ticket 0294). So the pull requests are found without
//! them, and then the open ones alone are read again by number, with them,
//! for a caller that judges. Each call asks for a few, some calls go side by
//! side, and one that fails is asked again in two halves and says so of its
//! own pull requests only.
//!
//! A pull request's head commit and that commit's checks come from the same
//! answer and stay together in [`Head`], so no caller can put one commit's
//! checks on another; the verdict takes them only once `origin`'s branch is
//! read, after them, to be at that commit still. What can't be read, or isn't whole, is an error or a
//! wait, never `open` and never ready.
//!
//! GitHub works out in the background whether a pull request merges, and
//! for a while after its base moved still answers for the base before. Its
//! test merge commit says which: the answer counts only where that commit's
//! parents are the base's tip on `origin`, read after it, and the head
//! (ticket 0185's rule). For any other, git merges the two in memory: a
//! conflict it finds is one, a clean merge only means that GitHub hasn't
//! caught up.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::merged::seconds;
use crate::prose::short;
use crate::{git, others, refs, rerun};

/// The one host read here. GitHub Enterprise Server and GHE.com aren't:
/// `gh`'s events are for `github.com` alone.
pub const HOST: &str = "github.com";

/// Its other name, for ssh over the https port.
const SSH_HOST: &str = "ssh.github.com";

/// The pull requests of one branch name read, the newest first.
const NEWEST: usize = 5;

/// The rows read of a commit's checks; past them, not every one is known.
const ROWS: usize = 100;

/// The branches of one call, or whatever else is asked for without checks.
const BRANCHES: usize = 25;

/// The pull requests of one call that reads their checks.
const WITH_CHECKS: usize = 15;

/// The calls at once.
const AT_ONCE: usize = 4;

/// How long after a push a commit without checks may still get some.
const NO_CHECK_YET: Duration = Duration::from_secs(120);

/// The most names of checks in a reason.
const NAMES: usize = 3;

/// The fragment of a list of them.
const MANY: &str = "fragment f on PullRequestConnection{totalCount nodes{...l}}";

/// What is read of each pull request, light enough for many at once.
const LIGHT: &str = "fragment l on PullRequest{number title url state isDraft \
mergeable mergeStateStatus reviewDecision createdAt mergedAt closedAt \
baseRefName headRefName headRefOid headRepository{name} headRepositoryOwner{login} \
mergeCommit{oid} potentialMergeCommit{parents(first:2){nodes{oid}}}}";

/// The same, and the checks of its last commit.
const ONE: &str = "fragment p on PullRequest{...l \
commits(last:1){nodes{commit{oid \
checkSuites(first:100){totalCount nodes{status workflowRun{event workflow{name}}}} \
statusCheckRollup{contexts(first:100){totalCount nodes{__typename \
... on CheckRun{name status conclusion startedAt checkSuite{workflowRun{event workflow{name}}}} \
... on StatusContext{context state createdAt}}}}}}}}";

/// The host a remote's URL names, in lower case: of `https://`, `ssh://` and
/// their like the authority without its user and port, of an scp-like one
/// (`git@github.com:o/r.git`) what is before the first `:`. `None` for a
/// path, whatever its folders are called.
pub fn host_of(url: &str) -> Option<String> {
    let url = url.trim();
    let authority = match url.split_once("://") {
        Some((scheme, _)) if scheme.eq_ignore_ascii_case("file") => return None,
        Some((_, rest)) => rest.split(['/', '?', '#']).next().unwrap_or_default(),
        // `C:\…` is a Windows drive, not an scp-like host.
        None => match url.split_once(':') {
            Some((host, _)) if host.len() > 1 && !host.contains(['/', '\\']) => host,
            _ => return None,
        },
    };
    let host = authority.rsplit('@').next().unwrap_or_default();
    let host = host.split(':').next().unwrap_or_default();
    (!host.is_empty()).then(|| host.to_ascii_lowercase())
}

/// The `<owner>/<repo>` of `origin`, where it is on `github.com`.
pub fn repo(root: &Path) -> Option<String> {
    let url = git::text(root, &["remote", "get-url", refs::REMOTE]).ok()?;
    let host = host_of(&url)?;
    (host == HOST || host == SSH_HOST).then(|| shuyi_crew::ids::repo_of(&url))
}

/// The address of pull request `number` of `origin`, on `origin`'s own host;
/// `None` where that is a path.
pub fn address(root: &Path, number: u64) -> Option<String> {
    let url = git::text(root, &["remote", "get-url", refs::REMOTE]).ok()?;
    let host = match host_of(&url)? {
        host if host == SSH_HOST => HOST.to_owned(),
        host => host,
    };
    let repo = shuyi_crew::ids::repo_of(&url);
    Some(format!("https://{host}/{repo}/pull/{number}"))
}

/// Where a pull request stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    Open,
    Merged,
    Closed,
}

/// One check of a commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Ended {
    Passed,
    Failed,
    /// Not ended, or a word not known here.
    Not,
}

/// A commit's checks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct Checks {
    /// Those that failed.
    failed: Vec<String>,
    /// Those that haven't ended.
    running: Vec<String>,
    /// How many there are.
    count: usize,
    /// Why not all of them are known, if so.
    unread: Option<String>,
    /// They are to be asked for again: their read failed.
    missed: bool,
    /// The commit GitHub gave them for isn't the head: it has yet to catch up.
    behind: bool,
}

/// A pull request's head: its commit, and the checks of that commit alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    commit: String,
    checks: Checks,
}

impl Head {
    /// The commit.
    pub fn commit(&self) -> &str {
        &self.commit
    }

    /// The checks of it that failed, as a line names them; `None` with none.
    pub fn failed(&self) -> Option<String> {
        (!self.checks.failed.is_empty()).then(|| named(&self.checks.failed))
    }

    /// Whether a check of it still runs.
    pub fn running(&self) -> bool {
        !self.checks.running.is_empty()
    }

    /// Whether its checks weren't read, though they were asked for.
    pub fn missed(&self) -> bool {
        self.checks.missed
    }

    /// Whether another read soon may have the checks this one hasn't. Where
    /// there are more than GitHub gives at once, none does.
    pub fn is_unsettled(&self) -> bool {
        self.checks.missed || self.checks.behind
    }

    /// How many checks it has, once there is one and every one has ended:
    /// `None` while one runs, or where not all of them are known.
    pub fn finished(&self) -> Option<usize> {
        let checks = &self.checks;
        (checks.count > 0 && checks.running.is_empty() && checks.unread.is_none())
            .then_some(checks.count)
    }
}

/// A pull request, as one answer of GitHub's had it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pr {
    pub number: u64,
    pub title: String,
    pub url: String,
    pub state: State,
    pub draft: bool,
    pub branch: String,
    /// Whether that branch is a fork's: one read by its number alone.
    pub fork: bool,
    /// The branch it merges into.
    pub base: String,
    pub head: Head,
    /// When it was opened, merged and ended, in seconds since the epoch.
    opened: Option<u64>,
    pub merged_at: Option<u64>,
    pub ended_at: Option<u64>,
    /// The commit it merged as.
    pub commit: Option<String>,
    /// The base and the head of GitHub's own test merge.
    tested: Option<(String, String)>,
    mergeable: String,
    merge_state: String,
    review: String,
}

impl Pr {
    /// What a project's `land.pr_state` would print of it
    /// (`docs/shuyi-crew-ron.md`): `head <commit>` only for one merged into
    /// `main`, as another's push isn't there, and for a closed one, as a
    /// push after it closed isn't its.
    pub fn answer(&self, main: &str) -> String {
        match self.state {
            State::Open if self.draft => "draft".to_owned(),
            State::Open => "open".to_owned(),
            State::Merged if self.base == main => format!("merged\nhead {}", self.head.commit),
            State::Merged => "merged".to_owned(),
            State::Closed => format!("closed\nhead {}", self.head.commit),
        }
    }
}

/// What the pull request of a run is found by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sought<'a> {
    /// Its branch here; of one found by its number, the name its answer is
    /// given under.
    pub branch: &'a str,
    /// Its number, where it has no item (ticket 0256).
    pub number: Option<u64>,
    /// The branch's tip here, where the run made it: one pushed under
    /// another name is found by it.
    pub tip: Option<&'a str>,
    /// The number of its pull request, where that was open when last read
    /// (ticket 0294): then it is read by it, in one call and not two.
    pub open: Option<u64>,
    /// It, or its checks, couldn't be read last time: no call asks for it together with one
    /// that could.
    pub unread: bool,
}

/// How much is read of each pull request.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Depth {
    /// Where it stands: open, merged or closed.
    State,
    /// The checks of the open one too.
    Checks,
}

/// The one of `prs`, newest first, that stands for their branch: the open
/// one, else the newest.
pub fn current(prs: &[Pr]) -> Option<&Pr> {
    prs.iter()
        .find(|pr| pr.state == State::Open)
        .or_else(|| prs.first())
}

/// What was read of each branch asked for: its pull requests, newest first
/// and never a fork's, or why they aren't known.
pub type Read = BTreeMap<String, Result<Vec<Pr>, String>>;

/// Why what an answer doesn't have isn't known.
pub const LEFT_OUT: &str = "GitHub's answer leaves it out";

/// Where the pull requests of `branches` in `repo` stand, by `end`.
pub fn read(root: &Path, repo: &str, branches: &[&str], end: Instant) -> Read {
    let wants: Vec<Want<'_>> = branches
        .iter()
        .map(|branch| Want {
            key: branch,
            by: By::Branch,
            unread: false,
        })
        .collect();
    let answers = answers(root, repo, &wants, end).into_iter();
    answers
        .map(|(want, read)| (want.key.to_owned(), read))
        .collect()
}

/// The pull request `number` of `repo`, by `end`; `None` where GitHub has
/// none, as for an issue's number.
pub fn of_number(root: &Path, repo: &str, number: u64, end: Instant) -> Result<Option<Pr>, String> {
    let sought = Sought {
        branch: "",
        number: Some(number),
        tip: None,
        open: None,
        unread: false,
    };
    match one(root, repo, sought, end) {
        Ok(mut prs) => Ok(prs.pop()),
        Err(why) if unresolved(&why) == Some(number) || why == LEFT_OUT => Ok(None),
        Err(why) => Err(why),
    }
}

/// The pull requests `sought`, with the checks of the open one.
pub fn one(root: &Path, repo: &str, sought: Sought<'_>, end: Instant) -> Result<Vec<Pr>, String> {
    read_runs(root, repo, &[sought], &BTreeSet::new(), Depth::Checks, end)
        .remove(sought.branch)
        .unwrap_or_else(|| Err(LEFT_OUT.to_owned()))
}

/// When each of `numbers` in `repo` merged or closed, by `end`, in seconds
/// since the epoch, in one call that reads nothing else of them: one that is
/// open, or that GitHub doesn't answer for, isn't among them. A number it
/// has no pull request for fails the whole call, so the others are asked for
/// again without it.
pub fn ended(
    root: &Path,
    repo: &str,
    numbers: &BTreeSet<u64>,
    end: Instant,
) -> Result<BTreeMap<u64, u64>, String> {
    let mut left = numbers.clone();
    loop {
        match ended_of(root, repo, &left, end) {
            Err(why) if unresolved(&why).is_some_and(|number| left.remove(&number)) => {}
            answer => return answer,
        }
        if left.is_empty() {
            return Ok(BTreeMap::new());
        }
    }
}

/// The number GitHub said it has no pull request for, if that is `why`.
fn unresolved(why: &str) -> Option<u64> {
    let (_, rest) = why.split_once("Could not resolve to a PullRequest with the number of ")?;
    let digits = rest.split(|c: char| !c.is_ascii_digit()).next()?;
    digits.parse().ok()
}

fn ended_of(
    root: &Path,
    repo: &str,
    numbers: &BTreeSet<u64>,
    end: Instant,
) -> Result<BTreeMap<u64, u64>, String> {
    use std::fmt::Write as _;
    let mut body = String::new();
    for number in numbers {
        let _ = write!(body, "p{number}:pullRequest(number:{number}){{...e}} ");
    }
    let query = format!(
        "query($owner:String!,$name:String!){{\
         repository(owner:$owner,name:$name){{{body}}}}} \
         fragment e on PullRequest{{number state mergedAt closedAt}}"
    );
    let text = ask(root, repo, &[], &query, end)?;
    let value: Value =
        serde_json::from_str(text.trim()).map_err(|e| format!("GitHub answered no JSON: {e}"))?;
    let all = &value["data"]["repository"];
    let of = |number: &u64| {
        let node = &all[format!("p{number}")];
        let its = node["number"].as_u64() == Some(*number);
        let over = its && matches!(node["state"].as_str(), Some("MERGED" | "CLOSED"));
        Some((*number, over.then(|| ended_at(node)).flatten()?))
    };
    Ok(numbers.iter().filter_map(of).collect())
}

/// When `node`, a pull request, merged or closed.
fn ended_at(node: &Value) -> Option<u64> {
    seconds(&node["mergedAt"]).or_else(|| seconds(&node["closedAt"]))
}

/// Where the pull requests of `branch` alone stand.
pub fn of_branch(root: &Path, repo: &str, branch: &str, end: Instant) -> Result<Vec<Pr>, String> {
    read(root, repo, &[branch], end)
        .remove(branch)
        .unwrap_or_else(|| Err(LEFT_OUT.to_owned()))
}

/// The pull requests of each of `sought`, and for one whose branch's name no
/// pull request has, the ones whose head is its tip (ticket 0255): it was
/// pushed under another name. Never one of a branch in `taken`, another
/// run's: a run may start at the tip of that one's.
///
/// With [`Depth::Checks`], the one that stands for each and is open has its
/// checks. One whose checks couldn't be read is still known to be open: they
/// count as unknown ([`Head::missed`]).
pub fn read_runs(
    root: &Path,
    repo: &str,
    sought: &[Sought<'_>],
    taken: &BTreeSet<&str>,
    depth: Depth,
    end: Instant,
) -> Read {
    let mut found = Read::new();
    // Why the checks of one weren't read: they aren't asked for once more.
    let mut missed: BTreeMap<&str, String> = BTreeMap::new();
    let mut whole: BTreeSet<&str> = BTreeSet::new();
    let light = |s: &Sought<'_>| s.number.map_or(By::Branch, By::Number);
    let checked = |s: &Sought<'_>| s.open.filter(|_| depth == Depth::Checks).map(By::Checked);
    let wants: Vec<Want<'_>> = sought
        .iter()
        .map(|s| Want {
            key: s.branch,
            by: checked(s).unwrap_or_else(|| light(s)),
            unread: s.unread,
        })
        .collect();
    for (want, read) in answers(root, repo, &wants, end) {
        if matches!(want.by, By::Checked(_)) {
            match &read {
                Err(why) => drop(missed.insert(want.key, why.clone())),
                Ok(prs) if is_open(prs) => drop(whole.insert(want.key)),
                Ok(_) => {}
            }
        }
        found.insert(want.key.to_owned(), read);
    }
    // One read by its number that isn't open any more may have a newer one,
    // and one that wasn't read may be without its checks.
    let again: Vec<Want<'_>> = sought
        .iter()
        .filter(|s| checked(s).is_some() && !whole.contains(s.branch))
        .filter(|s| s.number.is_none() || missed.contains_key(s.branch))
        .map(|s| Want {
            key: s.branch,
            by: light(s),
            unread: s.unread,
        })
        .collect();
    for (want, read) in answers(root, repo, &again, end) {
        let known = matches!(found.get(want.key), Some(Ok(_)));
        // What its number said stands where its branch says nothing.
        if !known || matches!(&read, Ok(prs) if !prs.is_empty()) {
            found.insert(want.key.to_owned(), read);
        }
    }
    let by_tip: Vec<Want<'_>> = sought
        .iter()
        .filter(|s| matches!(found.get(s.branch), Some(Ok(prs)) if prs.is_empty()))
        .filter_map(|s| {
            Some(Want {
                key: s.branch,
                by: By::Tip(s.tip?),
                unread: s.unread,
            })
        })
        .collect();
    // Unread, whether they have one isn't known, whatever their names say.
    for (want, mut read) in answers(root, repo, &by_tip, end) {
        if let Ok(prs) = &mut read {
            prs.retain(|pr| !taken.contains(pr.branch.as_str()));
        }
        found.insert(want.key.to_owned(), read);
    }
    if depth == Depth::Checks {
        with_checks(root, repo, sought, &whole, missed, &mut found, end);
    }
    found
}

/// Whether the one of `prs` that stands for their branch is open.
fn is_open(prs: &[Pr]) -> bool {
    current(prs).is_some_and(|pr| pr.state == State::Open)
}

/// Reads each open one of `found` again, with its checks, but those of
/// `whole`, which have them, and of `missed`, whose read failed: why.
fn with_checks<'a>(
    root: &Path,
    repo: &str,
    sought: &[Sought<'a>],
    whole: &BTreeSet<&str>,
    mut missed: BTreeMap<&'a str, String>,
    found: &mut Read,
    end: Instant,
) {
    let number = |s: &Sought<'_>| {
        let prs = found.get(s.branch)?.as_ref().ok()?;
        current(prs)
            .filter(|pr| pr.state == State::Open)
            .map(|pr| pr.number)
    };
    let wants: Vec<Want<'a>> = sought
        .iter()
        .filter(|s| !whole.contains(s.branch) && !missed.contains_key(s.branch))
        .filter_map(|s| {
            Some(Want {
                key: s.branch,
                by: By::Checked(number(s)?),
                unread: s.unread,
            })
        })
        .collect();
    for (want, read) in answers(root, repo, &wants, end) {
        let By::Checked(number) = want.by else {
            continue;
        };
        match read {
            // All of it from the one answer: the head, and its checks.
            Ok(now) => {
                let prs = found.get_mut(want.key).and_then(|prs| prs.as_mut().ok());
                let its = prs.and_then(|prs| prs.iter_mut().find(|pr| pr.number == number));
                if let Some((its, now)) = its.zip(now.into_iter().next()) {
                    *its = now;
                }
            }
            Err(why) => drop(missed.insert(want.key, why)),
        }
    }
    for (key, why) in missed {
        let prs = found.get_mut(key).and_then(|prs| prs.as_mut().ok());
        for pr in prs.into_iter().flatten() {
            pr.head.checks = Checks {
                unread: Some(format!("its checks weren't read: {why}")),
                missed: true,
                ..Checks::default()
            };
        }
    }
}

// ---- The calls ------------------------------------------------------------

/// What one pull request, or one branch's, is asked for by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum By<'a> {
    /// The name of their branch.
    Branch,
    /// The commit that is their head.
    Tip(&'a str),
    /// Its number.
    Number(u64),
    /// Its number, with its checks.
    Checked(u64),
}

impl By<'_> {
    /// Its kind, and how many of that one call asks for.
    const fn kind(&self) -> (u8, usize) {
        match self {
            Self::Branch => (0, BRANCHES),
            Self::Tip(_) => (1, BRANCHES),
            Self::Number(_) => (2, BRANCHES),
            Self::Checked(_) => (3, WITH_CHECKS),
        }
    }
}

/// One thing asked for, and the name its answer is given under: its
/// branch's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Want<'a> {
    key: &'a str,
    by: By<'a>,
    /// Whether it failed last time ([`Sought::unread`]).
    unread: bool,
}

impl Want<'_> {
    /// What one call has in common.
    const fn call(&self) -> ((u8, usize), bool) {
        (self.by.kind(), self.unread)
    }
}

/// What GitHub said of one.
type Answer<'a> = (Want<'a>, Result<Vec<Pr>, String>);

/// What GitHub says of each of `wants`, by `end`: no call asks for more than
/// the limits above. One that fails is asked again at once, in two halves,
/// and then says so of its own alone.
fn answers<'a>(root: &Path, repo: &str, wants: &[Want<'a>], end: Instant) -> Vec<Answer<'a>> {
    let ask = |part: &Vec<Want<'a>>| answer(root, repo, part, end);
    let parts = parts(wants);
    let mut found = Vec::new();
    let mut halves = Vec::new();
    let failed = |part: Vec<Want<'a>>, why: &str| {
        let each = move |want| (want, Err(why.to_owned()));
        part.into_iter().map(each).collect::<Vec<_>>()
    };
    let read = side_by_side(&parts, &ask);
    for (mut part, read) in parts.into_iter().zip(read) {
        match read {
            Ok(read) => found.extend(read),
            // Without a `gh`, or time, there is nothing to ask again.
            Err(why) if why.contains("didn't start") || left(end).is_err() => {
                found.extend(failed(part, &why));
            }
            Err(_) => {
                let rest = part.split_off(part.len().div_ceil(2));
                halves.extend([part, rest].into_iter().filter(|half| !half.is_empty()));
            }
        }
    }
    let read = side_by_side(&halves, &ask);
    for (half, read) in halves.into_iter().zip(read) {
        found.extend(read.unwrap_or_else(|why| failed(half, &why)));
    }
    found
}

/// `wants` as the calls ask for them, one kind a call, and what failed last
/// time apart from the rest.
fn parts<'a>(wants: &[Want<'a>]) -> Vec<Vec<Want<'a>>> {
    let mut wants = wants.to_vec();
    // In the order given within a kind.
    wants.sort_by_key(Want::call);
    wants
        .chunk_by(|a, b| a.call() == b.call())
        .flat_map(|own| own.chunks(own[0].by.kind().1))
        .map(<[Want<'_>]>::to_vec)
        .collect()
}

/// `one` of each of `all`, [`AT_ONCE`] at once, in their order.
fn side_by_side<T: Sync, R: Send>(all: &[T], one: &(dyn Fn(&T) -> R + Sync)) -> Vec<R> {
    let next = AtomicUsize::new(0);
    let work = || {
        let mut own = Vec::new();
        loop {
            let n = next.fetch_add(1, Ordering::Relaxed);
            let Some(part) = all.get(n) else {
                return own;
            };
            own.push((n, one(part)));
        }
    };
    let mut done = std::thread::scope(|scope| {
        let others: Vec<_> = (1..all.len().min(AT_ONCE))
            .map(|_| scope.spawn(shuyi_crew::deadline::same(work)))
            .collect();
        let mut done = work();
        for other in others {
            match other.join() {
                Ok(more) => done.extend(more),
                Err(panic) => std::panic::resume_unwind(panic),
            }
        }
        done
    });
    done.sort_by_key(|(n, _)| *n);
    done.into_iter().map(|(_, read)| read).collect()
}

/// One call's answer for each of `part`, all of one kind. A number GitHub
/// has no pull request for fails the whole call, so the others are asked for
/// again without it.
fn answer<'a>(
    root: &Path,
    repo: &str,
    part: &[Want<'a>],
    end: Instant,
) -> Result<Vec<Answer<'a>>, String> {
    let mut part = part.to_vec();
    let mut found = Vec::new();
    while !part.is_empty() {
        let (query, values) = query(&part);
        let why = match ask(root, repo, &values, &query, end) {
            Ok(text) => {
                found.extend(parse(&text, repo, &part)?);
                break;
            }
            Err(why) => why,
        };
        let none = unresolved(&why);
        let is_it = |want: &Want<'_>| match want.by {
            By::Number(n) | By::Checked(n) => Some(n) == none,
            By::Branch | By::Tip(_) => false,
        };
        let (gone, rest): (Vec<_>, Vec<_>) = part.iter().copied().partition(is_it);
        if gone.is_empty() {
            return Err(why);
        }
        found.extend(gone.into_iter().map(|want| (want, Err(why.clone()))));
        part = rest;
    }
    Ok(found)
}

/// The whole seconds left until `end`; an error with none.
fn left(end: Instant) -> Result<u64, String> {
    let left = end.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err("no time was left to read it".to_owned());
    }
    Ok(left.as_secs().max(1))
}

/// What GitHub answers `query`, whose variables are `values`, each its name
/// and its value.
fn ask(
    root: &Path,
    repo: &str,
    values: &[(String, &str)],
    query: &str,
    end: Instant,
) -> Result<String, String> {
    let (owner, name) = repo.split_once('/').unwrap_or((repo, ""));
    let mut args: Vec<String> = ["api", "graphql", "--hostname", HOST]
        .map(str::to_owned)
        .into();
    // Raw fields: a branch's name is a string, whatever is in it.
    let mut field =
        |key: &str, value: &str| args.extend(["-f".to_owned(), format!("{key}={value}")]);
    field("owner", owner);
    field("name", name);
    for (key, value) in values {
        field(key, value);
    }
    field("query", query);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    others::gh(root, &args, left(end)?, "`gh api graphql`")
}

/// The query for `part`, and its variables. The answer has the `n`th's under
/// `b<n>`, its branch's newest, and `o<n>`, the open ones, as one may be
/// older than all of those; under `c<n>`, its commit's; or under
/// `p<number>`.
fn query<'a>(part: &[Want<'a>]) -> (String, Vec<(String, &'a str)>) {
    use std::fmt::Write as _;
    let (mut head, mut body) = (String::new(), String::new());
    let mut values = Vec::new();
    // GitHub refuses a fragment nothing uses.
    let (mut many, mut one) = ("", "");
    for (n, want) in part.iter().enumerate() {
        let _ = match want.by {
            By::Branch => {
                many = MANY;
                let _ = write!(head, ",$h{n}:String!");
                values.push((format!("h{n}"), want.key));
                write!(
                    body,
                    "b{n}:pullRequests(headRefName:$h{n},first:{NEWEST},\
                     orderBy:{{field:CREATED_AT,direction:DESC}}){{...f}} \
                     o{n}:pullRequests(headRefName:$h{n},states:OPEN,first:{NEWEST}){{...f}} "
                )
            }
            By::Tip(tip) => {
                many = MANY;
                let _ = write!(head, ",$t{n}:GitObjectID!");
                values.push((format!("t{n}"), tip));
                write!(
                    body,
                    "c{n}:object(oid:$t{n}){{... on Commit{{\
                     associatedPullRequests(first:{NEWEST}){{...f}}}}}} "
                )
            }
            By::Number(number) => write!(body, "p{number}:pullRequest(number:{number}){{...l}} "),
            By::Checked(number) => {
                one = ONE;
                write!(body, "p{number}:pullRequest(number:{number}){{...p}} ")
            }
        };
    }
    let query = format!(
        "query($owner:String!,$name:String!{head}){{\
         repository(owner:$owner,name:$name){{{body}}}}} {many} {one} {LIGHT}"
    );
    (query, values)
}

/// GitHub's answer for `part`.
fn parse<'a>(text: &str, repo: &str, part: &[Want<'a>]) -> Result<Vec<Answer<'a>>, String> {
    let value: Value =
        serde_json::from_str(text.trim()).map_err(|e| format!("GitHub answered no JSON: {e}"))?;
    let all = &value["data"]["repository"];
    if !all.is_object() {
        return Err(format!("GitHub shows no repository `{repo}`"));
    }
    let of = |(n, want): (usize, &Want<'a>)| {
        let read = match want.by {
            By::Branch => named_so(all, n, repo, want.key),
            By::Tip(tip) => at_tip(all, n, repo, tip),
            By::Number(number) | By::Checked(number) => numbered(all, repo, number),
        };
        (*want, read)
    };
    Ok(part.iter().enumerate().map(of).collect())
}

/// The pull request `number` in GitHub's answer `all`.
fn numbered(all: &Value, repo: &str, number: u64) -> Result<Vec<Pr>, String> {
    let node = &all[format!("p{number}")];
    if node.is_null() {
        return Err(LEFT_OUT.to_owned());
    }
    let mut pr = pr(node).ok_or("GitHub's answer can't be read")?;
    pr.fork = !own_repo(node, repo);
    Ok(vec![pr])
}

/// The pull requests of `branch`, the `n`th asked for, in GitHub's answer
/// `all`, newest first.
fn named_so(all: &Value, n: usize, repo: &str, branch: &str) -> Result<Vec<Pr>, String> {
    let of = |part: &str| of_answer(&all[format!("{part}{n}")], repo, branch);
    let mut own = of("o")?;
    let open: Vec<u64> = own.iter().map(|pr| pr.number).collect();
    let newest = match of("b") {
        // An open one stands for its branch, whatever ended.
        Err(_) if !own.is_empty() => Vec::new(),
        newest => newest?,
    };
    own.extend(newest.into_iter().filter(|pr| !open.contains(&pr.number)));
    own.sort_by_key(|pr| std::cmp::Reverse(pr.number));
    Ok(own)
}

/// The pull requests whose head is `tip`, the `n`th asked for, in GitHub's
/// answer `all`, newest first: none for a commit GitHub hasn't, and an error
/// for what can't be read.
fn at_tip(all: &Value, n: usize, repo: &str, tip: &str) -> Result<Vec<Pr>, String> {
    let unread = || "GitHub's answer for its commit can't be read".to_owned();
    let commit = all.get(format!("c{n}")).ok_or_else(unread)?;
    if commit.is_null() {
        return Ok(Vec::new());
    }
    let nodes = commit["associatedPullRequests"]["nodes"].as_array();
    let mut own = nodes
        .ok_or_else(unread)?
        .iter()
        .filter(|node| own_repo(node, repo))
        .map(|node| pr(node).ok_or_else(unread))
        .collect::<Result<Vec<Pr>, String>>()?;
    own.retain(|pr| pr.head.commit == tip);
    own.sort_by_key(|pr| std::cmp::Reverse(pr.number));
    Ok(own)
}

/// Whether the head of `node`, a pull request, is a branch of `repo`: a
/// fork's isn't, nor one whose fork is gone.
fn own_repo(node: &Value, repo: &str) -> bool {
    let (owner, name) = (
        node["headRepositoryOwner"]["login"].as_str(),
        node["headRepository"]["name"].as_str(),
    );
    owner
        .zip(name)
        .is_some_and(|(owner, name)| format!("{owner}/{name}").eq_ignore_ascii_case(repo))
}

/// The pull requests of `branch` in its part of the answer.
fn of_answer(part: &Value, repo: &str, branch: &str) -> Result<Vec<Pr>, String> {
    let unread = || "GitHub's answer can't be read".to_owned();
    let nodes = part["nodes"].as_array().ok_or_else(unread)?;
    let mut own = Vec::new();
    for node in nodes {
        if own_repo(node, repo) && node["headRefName"].as_str() == Some(branch) {
            own.push(pr(node).ok_or_else(unread)?);
        }
    }
    let count = part["totalCount"].as_u64().ok_or_else(unread)?;
    if own.is_empty() && count > nodes.len() as u64 {
        return Err(format!(
            "{count} pull requests have its branch's name, and the {} read are forks'",
            nodes.len()
        ));
    }
    Ok(own)
}

/// One pull request; `None` when a field every one has isn't there.
fn pr(node: &Value) -> Option<Pr> {
    let text = |field: &str| node[field].as_str().unwrap_or_default().to_owned();
    let commit = node["headRefOid"].as_str()?.to_owned();
    let last = &node["commits"]["nodes"][0]["commit"];
    let checks = if last["oid"].as_str() == Some(commit.as_str()) {
        checks(last)
    } else {
        Checks {
            unread: Some("GitHub gave no checks of its last commit".to_owned()),
            behind: true,
            ..Checks::default()
        }
    };
    let parents = &node["potentialMergeCommit"]["parents"]["nodes"];
    let parent = |n: usize| parents[n]["oid"].as_str().map(str::to_owned);
    Some(Pr {
        number: node["number"].as_u64()?,
        title: text("title"),
        url: node["url"].as_str()?.to_owned(),
        state: match node["state"].as_str()? {
            "OPEN" => State::Open,
            "MERGED" => State::Merged,
            "CLOSED" => State::Closed,
            _ => return None,
        },
        // Not known to be none is a draft: nothing is called ready on it.
        draft: node["isDraft"].as_bool().unwrap_or(true),
        branch: text("headRefName"),
        fork: false,
        base: text("baseRefName"),
        head: Head { commit, checks },
        opened: seconds(&node["createdAt"]),
        merged_at: seconds(&node["mergedAt"]),
        ended_at: ended_at(node),
        commit: node["mergeCommit"]["oid"].as_str().map(str::to_owned),
        tested: parent(0).zip(parent(1)),
        mergeable: text("mergeable"),
        merge_state: text("mergeStateStatus"),
        review: text("reviewDecision"),
    })
}

/// The checks of `commit`: each check run and commit status, of several
/// runs of one check the last, and each workflow at work that has no run to
/// show yet.
fn checks(commit: &Value) -> Checks {
    let mut checks = Checks::default();
    let suites = &commit["checkSuites"];
    let contexts = &commit["statusCheckRollup"]["contexts"];
    let rows = |list: &Value| list["nodes"].as_array().cloned().unwrap_or_default();
    let whole = |list: &Value| {
        list["totalCount"]
            .as_u64()
            .is_some_and(|n| n <= ROWS as u64)
    };
    // A commit without checks has no rollup.
    if !whole(suites) || !(commit["statusCheckRollup"].is_null() || whole(contexts)) {
        checks.unread = Some(format!(
            "not every check was read: GitHub gives {ROWS} at once"
        ));
    }
    // A check is one name in one workflow for one event; `~` sorts one not
    // begun after every time.
    let mut last: BTreeMap<(String, String, String), (String, Ended)> = BTreeMap::new();
    for row in rows(contexts) {
        let run = &row["checkSuite"]["workflowRun"];
        let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
        let (name, at, ended) = if row["__typename"] == "StatusContext" {
            (&row["context"], &row["createdAt"], status(&row["state"]))
        } else {
            (&row["name"], &row["startedAt"], ran(&row))
        };
        let key = (
            text(name),
            text(&run["workflow"]["name"]),
            text(&run["event"]),
        );
        let at = at.as_str().unwrap_or("~").to_owned();
        let row = (at, ended);
        match last.get(&key) {
            // Of two of the same moment, the worse stands.
            Some((was, how)) if *was > row.0 || (*was == row.0 && *how != Ended::Passed) => {}
            _ => {
                last.insert(key, row);
            }
        }
    }
    checks.count = last.len();
    for ((name, ..), (_, ended)) in last {
        match ended {
            Ended::Passed => {}
            Ended::Failed => checks.failed.push(name),
            Ended::Not => checks.running.push(name),
        }
    }
    // An app that never checks here keeps a suite queued for good, so only
    // a workflow's says something.
    for suite in rows(suites) {
        if !suite["workflowRun"].is_null() && suite["status"] != "COMPLETED" {
            checks.count += 1;
            if checks.running.is_empty() {
                let name = suite["workflowRun"]["workflow"]["name"].as_str();
                checks.running.push(name.unwrap_or("a workflow").to_owned());
            }
        }
    }
    checks
}

fn ran(row: &Value) -> Ended {
    if row["status"] != "COMPLETED" {
        return Ended::Not;
    }
    match row["conclusion"].as_str().unwrap_or_default() {
        "SUCCESS" | "NEUTRAL" | "SKIPPED" => Ended::Passed,
        "FAILURE" | "TIMED_OUT" | "CANCELLED" | "ACTION_REQUIRED" | "STARTUP_FAILURE" | "STALE" => {
            Ended::Failed
        }
        _ => Ended::Not,
    }
}

fn status(state: &Value) -> Ended {
    match state.as_str().unwrap_or_default() {
        "SUCCESS" => Ended::Passed,
        "FAILURE" | "ERROR" => Ended::Failed,
        _ => Ended::Not,
    }
}

// ---- The verdict ----------------------------------------------------------

/// Whether an open pull request can be merged now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// It can; a note, or nothing.
    Ready(String),
    /// It waits: for what.
    Waiting(String),
    /// It waits on nothing but GitHub, which hasn't caught up.
    Unsettled,
    /// Its checks weren't read, so there is none: why.
    Unread(String),
    /// It needs a fix: which.
    Fix(String),
    /// It needs the base taken in.
    Behind(String),
}

/// Whether a pull request merges into its base as that is now.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Merges {
    /// GitHub's answer, for this very base and head.
    Yes,
    Conflict,
    /// GitHub hasn't worked it out yet.
    Unsettled,
    /// Its branch was pushed again since: what was read is an old commit's.
    Moved,
    /// It couldn't be told: why.
    Unread(String),
}

/// The verdict of the open `pr` of `repo`, where the project names no
/// `land.pr_ready`, by `end`.
pub fn verdict(root: &Path, repo: &str, pr: &Pr, end: Instant) -> Verdict {
    let said = judge(pr, &|| merges(root, pr, end), &|| {
        quiet_for(root, repo, pr, end)
    });
    in_time(said, end)
}

/// `said`, but no `ready` once `end` has passed.
fn in_time(said: Verdict, end: Instant) -> Verdict {
    match (said, left(end)) {
        (Verdict::Ready(_), Err(why)) => Verdict::Waiting(why),
        (said, _) => said,
    }
}

/// The rule. `merges` and `quiet`, how long ago the head was pushed, are
/// asked only where they decide.
fn judge(
    pr: &Pr,
    merges: &dyn Fn() -> Merges,
    quiet: &dyn Fn() -> Result<Duration, String>,
) -> Verdict {
    let waits = |why: &str| Verdict::Waiting(why.to_owned());
    if pr.draft {
        return waits("it is a draft");
    }
    // First whether its head is still the branch's: else its checks are an
    // old commit's.
    let merges = match merges() {
        Merges::Moved => return Verdict::Unsettled,
        Merges::Unread(why) => {
            return Verdict::Waiting(format!("whether it merges can't be told: {why}"));
        }
        merges => merges,
    };
    let checks = &pr.head.checks;
    // Each of these holds whatever the checks say, so one is said though they
    // weren't read.
    if !checks.failed.is_empty() {
        return Verdict::Fix(format!("{} failed", named(&checks.failed)));
    }
    if merges == Merges::Conflict {
        return Verdict::Fix(format!("it conflicts with `{}`", pr.base));
    }
    if pr.review == "CHANGES_REQUESTED" {
        return Verdict::Fix("a review asks for changes".to_owned());
    }
    if let Some(why) = &checks.unread {
        return if checks.missed {
            Verdict::Unread(why.clone())
        } else {
            waits(why)
        };
    }
    if !checks.running.is_empty() {
        return Verdict::Waiting(format!("{} still running", named(&checks.running)));
    }
    let mut note = String::new();
    if checks.count == 0 {
        match quiet() {
            Err(why) => {
                return Verdict::Waiting(format!(
                    "no check has reported yet, and when it was pushed can't be read: {why}"
                ));
            }
            Ok(since) if since < NO_CHECK_YET => return waits("no check has reported yet"),
            Ok(_) => "no check ran on it".clone_into(&mut note),
        }
    }
    match &pr.review[..] {
        "" | "APPROVED" => {}
        _ => return waits("it needs a review"),
    }
    if merges != Merges::Yes {
        return Verdict::Unsettled;
    }
    // GitHub's own word on this base and head, as `merges` said so.
    match &pr.merge_state[..] {
        // Unstable: a check that isn't required, whose last run is above.
        "CLEAN" | "HAS_HOOKS" | "UNSTABLE" => Verdict::Ready(note),
        "BEHIND" => Verdict::Behind(format!(
            "take in the base: GitHub wants `{}` in it before it merges",
            pr.base
        )),
        "BLOCKED" => waits("GitHub's rules for the branch hold it back"),
        _ => Verdict::Unsettled,
    }
}

/// `names` as a reason has them, a few of many.
fn named(names: &[String]) -> String {
    let some: Vec<String> = names.iter().take(NAMES).map(|n| short(n, 60)).collect();
    let more = match names.len().saturating_sub(NAMES) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    format!("{}{more}", some.join(", "))
}

/// Whether `pr` merges, against the tips `origin` has now, read after it
/// and by `end`.
fn merges(root: &Path, pr: &Pr, end: Instant) -> Merges {
    let tips = rerun::tips_of(root, &pr.base, &pr.branch, Some(end));
    let tips = match tips.and_then(|tips| left(end).map(|_| tips)) {
        Ok(tips) => tips,
        Err(why) => return Merges::Unread(why),
    };
    if tips.branch != pr.head.commit {
        return Merges::Moved;
    }
    let tested = pr.tested.as_ref();
    let fresh = tested.is_some_and(|(base, head)| *base == tips.base && *head == tips.branch);
    match &pr.mergeable[..] {
        "MERGEABLE" if fresh => Merges::Yes,
        "CONFLICTING" if fresh => Merges::Conflict,
        _ if rerun::conflicts(root, &tips) => Merges::Conflict,
        _ => Merges::Unsettled,
    }
}

/// Whether `pr` conflicts with its base as that is now, by [`merges`]'s
/// rule: `None` where that can't be told, or its branch was pushed again.
pub fn conflicts(root: &Path, pr: &Pr, end: Instant) -> Option<bool> {
    // Asked only where GitHub thinks so: its event comes once it does.
    if pr.mergeable != "CONFLICTING" {
        return Some(false);
    }
    match merges(root, pr, end) {
        Merges::Conflict => Some(true),
        Merges::Yes | Merges::Unsettled => Some(false),
        Merges::Moved | Merges::Unread(_) => None,
    }
}

/// How long ago `pr` last could have been given checks: since its head was
/// pushed, or since it was opened if that is later.
fn quiet_for(root: &Path, repo: &str, pr: &Pr, end: Instant) -> Result<Duration, String> {
    let path = format!("repos/{repo}/activity");
    let branch = format!("ref=refs/heads/{}", pr.branch);
    let args = [
        "api",
        &path,
        "--hostname",
        HOST,
        "--method",
        "GET",
        "-f",
        &branch,
        "-f",
        "per_page=1",
    ];
    let text = others::gh(root, &args, left(end)?, "`gh api activity`")?;
    let rows: Value =
        serde_json::from_str(text.trim()).map_err(|e| format!("GitHub answered no JSON: {e}"))?;
    let last = &rows[0];
    if last["after"].as_str() != Some(pr.head.commit()) {
        return Err("GitHub's last push of its branch is another commit".to_owned());
    }
    let pushed = seconds(&last["timestamp"]).ok_or("GitHub gave no time")?;
    let from = pushed.max(pr.opened.unwrap_or(u64::MAX));
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    Ok(Duration::from_secs(now.saturating_sub(from)))
}

/// A pull request of `branch` into `main`, green and merging, for tests.
#[cfg(test)]
pub fn example(branch: &str, state: State, merged_at: Option<u64>) -> Pr {
    Pr {
        fork: false,
        title: String::new(),
        number: 7,
        url: "https://github.com/o/r/pull/7".to_owned(),
        state,
        draft: false,
        branch: branch.to_owned(),
        base: "main".to_owned(),
        head: Head {
            commit: "c7".to_owned(),
            checks: Checks {
                count: 1,
                ..Checks::default()
            },
        },
        opened: Some(0),
        merged_at,
        ended_at: merged_at,
        commit: None,
        tested: Some(("b1".to_owned(), "c7".to_owned())),
        mergeable: "MERGEABLE".to_owned(),
        merge_state: "CLEAN".to_owned(),
        review: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// `gh`'s own words, as 2.108.0 has them.
    #[test]
    fn a_number_with_no_pull_request_is_named_by_the_error() {
        let why = "`gh api graphql` failed: gh: Could not resolve to a PullRequest with the \
                   number of 99999.";
        assert_eq!(unresolved(why), Some(99_999));
        assert_eq!(unresolved("`gh api graphql` failed: HTTP 502"), None);
    }

    #[test]
    fn the_host_is_read_from_the_url_and_never_from_a_part_of_its_text() {
        for url in [
            "https://github.com/o/r.git",
            "https://GitHub.com/o/r",
            "https://user:x@github.com/o/r.git",
            "https://github.com:443/o/r.git",
            "ssh://git@github.com/o/r.git",
            "git@github.com:o/r.git",
            "github.com:o/r.git",
            "git://github.com/o/r.git",
        ] {
            assert_eq!(host_of(url).as_deref(), Some(HOST), "{url}");
        }
        let ssh = host_of("ssh://git@ssh.github.com:443/o/r.git");
        assert_eq!(ssh.as_deref(), Some(SSH_HOST));
        for url in [
            "https://github.com.example.org/o/r.git",
            "https://github.com@example.org/o/r.git",
            "https://example.org/github.com/r.git",
            "https://notgithub.com/o/r.git",
            "git@example.org:github.com/r.git",
            "https://acme.ghe.com/o/r.git",
            "/srv/github.com/o/r.git",
            "../github.com/r.git",
            "C:\\src\\github.com\\r.git",
            "C:/src/github.com/r.git",
            "file:///srv/github.com/r.git",
            "file://github.com/o/r.git",
            "",
        ] {
            let host = host_of(url);
            assert!(
                host.as_deref() != Some(HOST) && host.as_deref() != Some(SSH_HOST),
                "{url}: {host:?}"
            );
        }
    }

    /// A commit GitHub hasn't has no pull request; an answer without its
    /// part, or with no list in it, says nothing (ticket 0255).
    #[test]
    fn an_unread_answer_for_a_tip_is_never_none() {
        let of = |answer: &Value| {
            let want = Want {
                key: "t1",
                by: By::Tip("c7"),
                unread: false,
            };
            let mut read = parse(&answer.to_string(), "o/r", &[want])?;
            read.pop()
                .map_or_else(|| Err("none".to_owned()), |(_, read)| read)
        };
        let none = json!({"data": {"repository": {"c0": null}}});
        assert_eq!(of(&none), Ok(Vec::new()));
        let nodes = json!({"associatedPullRequests": {"nodes": []}});
        let none = json!({"data": {"repository": {"c0": nodes}}});
        assert_eq!(of(&none), Ok(Vec::new()));
        for unread in [
            json!({"data": {"repository": null}}),
            json!({"data": {"repository": {}}}),
            json!({"data": {"repository": {"c0": {"associatedPullRequests": null}}}}),
        ] {
            assert!(of(&unread).is_err(), "{unread}");
        }
    }

    /// A row of GitHub's, its head `c7` with the check rows `contexts` and
    /// the check suites `suites`.
    fn row(contexts: &Value, suites: &Value) -> Value {
        let count = |rows: &Value| rows.as_array().map_or(0, Vec::len);
        let rollup = (count(contexts) > 0)
            .then(|| json!({"contexts": {"totalCount": count(contexts), "nodes": contexts}}));
        json!({"number": 7, "url": "https://github.com/o/r/pull/7", "state": "OPEN",
            "isDraft": false, "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN",
            "reviewDecision": null, "createdAt": "2026-12-24T03:50:12Z", "mergedAt": null,
            "closedAt": null, "baseRefName": "main", "headRefName": "t1", "headRefOid": "c7",
            "headRepository": {"name": "r"}, "headRepositoryOwner": {"login": "O"},
            "mergeCommit": null,
            "potentialMergeCommit": {"parents": {"nodes": [{"oid": "b1"}, {"oid": "c7"}]}},
            "commits": {"nodes": [{"commit": {"oid": "c7",
                "checkSuites": {"totalCount": count(suites), "nodes": suites},
                "statusCheckRollup": rollup}}]}})
    }

    fn answer(count: u64, rows: &[Value]) -> String {
        let open: Vec<&Value> = rows.iter().filter(|r| r["state"] == "OPEN").collect();
        json!({"data": {"repository": {"b0": {"totalCount": count, "nodes": rows},
            "o0": {"totalCount": open.len(), "nodes": open}}}})
        .to_string()
    }

    /// What is read of the branch `t1` in `answer`.
    fn own(answer: &str) -> Result<Vec<Pr>, String> {
        let want = Want {
            key: "t1",
            by: By::Branch,
            unread: false,
        };
        let mut read = parse(answer, "o/r", &[want])?;
        read.pop()
            .map_or_else(|| Err("none".to_owned()), |(_, read)| read)
    }

    fn only(row: Value) -> Pr {
        let mut prs = own(&answer(1, &[row])).unwrap_or_else(|e| panic!("{e}"));
        prs.pop().unwrap_or_else(|| panic!("none"))
    }

    fn run(name: &str, conclusion: Option<&str>, at: Option<&str>) -> Value {
        let status = conclusion.map_or("IN_PROGRESS", |_| "COMPLETED");
        json!({"__typename": "CheckRun", "name": name, "status": status,
               "conclusion": conclusion, "startedAt": at,
               "checkSuite": {"workflowRun": {"event": "push", "workflow": {"name": "CI"}}}})
    }

    #[test]
    fn a_forks_pull_request_of_the_name_is_never_the_branchs() {
        let mut fork = row(&json!([]), &json!([]));
        fork["headRepositoryOwner"]["login"] = json!("someone");
        let gone = json!({"headRepository": null, "headRepositoryOwner": null});
        let rows = [fork.clone(), gone];
        assert_eq!(own(&answer(2, &rows)), Ok(Vec::new()));
        // More of them than are read: its own may be past them.
        let hidden = own(&answer(9, &rows));
        assert!(hidden.is_err_and(|e| e.contains("forks'")));
        let own = own(&answer(9, &[fork, row(&json!([]), &json!([]))]));
        assert_eq!(own.map(|prs| prs.len()), Ok(1));
    }

    #[test]
    fn an_open_one_older_than_those_read_is_still_the_branchs() {
        let mut closed = row(&json!([]), &json!([]));
        closed["number"] = json!(12);
        closed["state"] = json!("CLOSED");
        let open = row(&json!([]), &json!([]));
        let part = |count: u64, node: &Value| json!({"totalCount": count, "nodes": [node]});
        let all = json!({"b0": part(9, &closed), "o0": part(1, &open)});
        let text = json!({"data": {"repository": all}}).to_string();
        let prs = own(&text).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(prs.len(), 2);
        assert_eq!(current(&prs).map(|pr| pr.number), Some(7));
        // The open ones left out are an answer that isn't whole.
        let all = json!({"b0": part(9, &closed)});
        assert!(own(&json!({"data": {"repository": all}}).to_string()).is_err());
    }

    #[test]
    fn an_answer_that_isnt_whole_is_an_error_and_never_open() {
        for text in [
            "",
            "{}",
            r#"{"data": {"repository": null}}"#,
            r#"{"data": {"repository": {}}}"#,
            r#"{"data": {"repository": {"b0": {"nodes": []}}}}"#,
        ] {
            assert!(own(text).is_err(), "{text}");
        }
        let mut odd = row(&json!([]), &json!([]));
        odd["state"] = json!("HALF_OPEN");
        assert!(own(&answer(1, &[odd])).is_err());
    }

    #[test]
    fn one_commits_checks_are_never_anothers() {
        let mut pushed = row(
            &json!([run("lint", Some("SUCCESS"), Some("1"))]),
            &json!([]),
        );
        assert_eq!(only(pushed.clone()).head.checks.count, 1);
        // The head moved, and the answer still has the commit before.
        pushed["headRefOid"] = json!("c8");
        let pr = only(pushed);
        assert_eq!(pr.head.commit(), "c8");
        assert_eq!(pr.head.checks.count, 0);
        assert!(pr.head.checks.unread.is_some());
    }

    #[test]
    fn of_two_runs_of_a_check_the_last_counts() {
        let checks = |rows: Value, suites: Value| only(row(&rows, &suites)).head.checks;
        let (fail, pass) = (Some("FAILURE"), Some("SUCCESS"));
        let again = checks(
            json!([run("lint", pass, Some("2")), run("lint", fail, Some("1"))]),
            json!([]),
        );
        assert!(again.failed.is_empty() && again.count == 1, "{again:?}");
        // One queued again hasn't begun.
        let queued = checks(
            json!([run("lint", None, None), run("lint", pass, Some("1"))]),
            json!([]),
        );
        assert_eq!(queued.running, ["lint"]);
        let status = |state: &str| {
            json!([{"__typename": "StatusContext", "context": "ci/x",
                                           "state": state, "createdAt": "1"}])
        };
        assert_eq!(checks(status("ERROR"), json!([])).failed, ["ci/x"]);
        assert_eq!(checks(status("EXPECTED"), json!([])).running, ["ci/x"]);
        assert_eq!(checks(status("NEW_WORD"), json!([])).running, ["ci/x"]);
        // A workflow between two of its jobs, and an app that never checks.
        let at_work = json!([{"status": "IN_PROGRESS",
                              "workflowRun": {"event": "push", "workflow": {"name": "CI"}}},
                             {"status": "QUEUED", "workflowRun": null}]);
        let suites = checks(json!([run("lint", pass, Some("1"))]), at_work);
        assert_eq!(suites.running, ["CI"]);
        let idle = json!([{"status": "QUEUED", "workflowRun": null}]);
        assert_eq!(checks(json!([]), idle).count, 0);
        // More than were read.
        let mut many = row(&json!([run("lint", pass, Some("1"))]), &json!([]));
        many["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"]["totalCount"] =
            json!(101);
        assert!(only(many).head.checks.unread.is_some());
    }

    /// Whatever its size, no call asks for more than GitHub answers in time.
    #[test]
    fn a_call_asks_for_a_few_of_one_kind() {
        let kinds = [By::Branch, By::Tip("c7"), By::Number(7), By::Checked(7)];
        let want = |by, unread| Want {
            key: "t1",
            by,
            unread,
        };
        let all: Vec<Want<'_>> = (0..53)
            .flat_map(|_| kinds.map(|by| want(by, false)))
            .collect();
        let parts = parts(&all);
        assert_eq!(parts.iter().map(Vec::len).sum::<usize>(), all.len());
        let sizes = |by: By<'_>| -> Vec<usize> {
            let own = parts.iter().filter(|part| part[0].by == by);
            own.map(|part| {
                assert!(part.iter().all(|want| want.by == by), "{part:?}");
                part.len()
            })
            .collect()
        };
        for light in [By::Branch, By::Tip("c7"), By::Number(7)] {
            assert_eq!(sizes(light), [25, 25, 3]);
        }
        assert_eq!(sizes(By::Checked(7)), [15, 15, 15, 8]);
        // What failed last time drags no other along.
        let (well, failed) = (want(By::Branch, false), want(By::Branch, true));
        let apart = super::parts(&[well, failed, well]);
        assert_eq!(apart, [vec![well, well], vec![failed]]);
    }

    #[test]
    fn a_few_are_done_at_once_and_kept_in_their_order() {
        let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let all: Vec<usize> = (0..20).collect();
        let done = side_by_side(&all, &|n| {
            most.fetch_max(now.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
            std::thread::sleep(Duration::from_millis(5));
            now.fetch_sub(1, Ordering::SeqCst);
            *n
        });
        assert_eq!(done, all);
        assert!(most.into_inner() <= AT_ONCE);
        assert_eq!(side_by_side(&[] as &[usize], &|n| *n), [0_usize; 0]);
    }

    #[test]
    fn unread_checks_are_never_ready_and_never_failed() {
        let mut pr = example("t1", State::Open, None);
        pr.head.checks = Checks {
            unread: Some("HTTP 504".to_owned()),
            missed: true,
            ..Checks::default()
        };
        let said = judged(&pr, &Merges::Yes, 3600);
        assert_eq!(said, Verdict::Unread("HTTP 504".to_owned()));
        assert_eq!((pr.head.failed(), pr.head.finished()), (None, None));
        // What needs a fix whatever they say is said all the same.
        let fix = |why: &str| Verdict::Fix(why.to_owned());
        let said = judged(&pr, &Merges::Conflict, 3600);
        assert_eq!(said, fix("it conflicts with `main`"));
        pr.review = "CHANGES_REQUESTED".to_owned();
        let said = judged(&pr, &Merges::Yes, 3600);
        assert_eq!(said, fix("a review asks for changes"));
    }

    fn judged(pr: &Pr, merges: &Merges, quiet: u64) -> Verdict {
        judge(pr, &|| merges.clone(), &|| Ok(Duration::from_secs(quiet)))
    }

    #[test]
    fn only_a_pull_request_nothing_holds_is_ready() {
        let green = example("t1", State::Open, None);
        let yes = |pr: &Pr| judged(pr, &Merges::Yes, 0);
        let waits = |why: &str| Verdict::Waiting(why.to_owned());
        assert_eq!(yes(&green), Verdict::Ready(String::new()));
        let with = |change: &dyn Fn(&mut Pr)| {
            let mut pr = green.clone();
            change(&mut pr);
            pr
        };
        let draft = with(&|pr| pr.draft = true);
        assert_eq!(yes(&draft), waits("it is a draft"));
        let failed = with(&|pr| {
            pr.head.checks.failed = ["a", "b", "c", "d"].map(str::to_owned).into();
            pr.head.checks.running = vec!["e".to_owned()];
        });
        let fix = |why: &str| Verdict::Fix(why.to_owned());
        assert_eq!(yes(&failed), fix("a, b, c and 1 more failed"));
        // Pushed again since: they failed on an old commit.
        assert_eq!(judged(&failed, &Merges::Moved, 0), Verdict::Unsettled);
        let running = with(&|pr| pr.head.checks.running = vec!["test".to_owned()]);
        assert_eq!(yes(&running), waits("test still running"));
        let conflict = judged(&running, &Merges::Conflict, 0);
        assert_eq!(conflict, fix("it conflicts with `main`"));
        assert_eq!(judged(&green, &Merges::Unsettled, 0), Verdict::Unsettled);
        // While a check runs, GitHub's own work isn't all it waits for.
        let both = judged(&running, &Merges::Unsettled, 0);
        assert_eq!(both, waits("test still running"));
        let unread = judged(&green, &Merges::Unread("offline".to_owned()), 0);
        assert!(matches!(unread, Verdict::Waiting(why) if why.contains("offline")));
        for (review, want) in [
            ("APPROVED", Verdict::Ready(String::new())),
            ("REVIEW_REQUIRED", waits("it needs a review")),
            ("NEW_WORD", waits("it needs a review")),
            ("CHANGES_REQUESTED", fix("a review asks for changes")),
        ] {
            assert_eq!(yes(&with(&|pr| review.clone_into(&mut pr.review))), want);
        }
        let state = |word: &str| yes(&with(&|pr| word.clone_into(&mut pr.merge_state)));
        assert!(matches!(state("BLOCKED"), Verdict::Waiting(_)));
        assert!(matches!(state("BEHIND"), Verdict::Behind(_)));
        assert_eq!(state("UNSTABLE"), Verdict::Ready(String::new()));
        assert_eq!(state("UNKNOWN"), Verdict::Unsettled);
        assert_eq!(state("NEW_WORD"), Verdict::Unsettled);
    }

    #[test]
    fn nothing_is_ready_or_asked_once_the_time_is_up() {
        let past = Instant::now();
        let late = in_time(Verdict::Ready(String::new()), past);
        assert!(matches!(late, Verdict::Waiting(why) if why.contains("no time")));
        let fix = Verdict::Fix("lint failed".to_owned());
        assert_eq!(in_time(fix.clone(), past), fix);
        // The folder isn't there: a git that started would say so.
        let asked = git::text_by(Path::new("no-such-folder"), &["ls-remote"], past);
        assert!(asked.is_err_and(|why| why.contains("no time was left")));
    }

    #[test]
    fn no_check_waits_two_minutes_and_is_then_said() {
        let mut pr = example("t1", State::Open, None);
        pr.head.checks.count = 0;
        let waits = Verdict::Waiting("no check has reported yet".to_owned());
        assert_eq!(judged(&pr, &Merges::Yes, 119), waits);
        let ready = Verdict::Ready("no check ran on it".to_owned());
        assert_eq!(judged(&pr, &Merges::Yes, 120), ready);
        let unread = judge(&pr, &|| Merges::Yes, &|| Err("offline".to_owned()));
        assert!(matches!(unread, Verdict::Waiting(why) if why.contains("offline")));
    }

    #[test]
    fn the_answer_is_what_a_projects_command_would_print() {
        let mut pr = example("t1", State::Merged, Some(1));
        assert_eq!(pr.answer("main"), "merged\nhead c7");
        assert_eq!(pr.answer("trunk"), "merged");
        pr.state = State::Closed;
        assert_eq!(pr.answer("main"), "closed\nhead c7");
        pr.state = State::Open;
        assert_eq!(pr.answer("main"), "open");
        pr.draft = true;
        assert_eq!(pr.answer("main"), "draft");
    }
}
