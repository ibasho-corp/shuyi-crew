//! Pull requests as GitHub has them, read through `gh` (ticket 0254): one
//! call for every branch asked for. `gh` signs in by itself; Shuyi Crew
//! never sees a token and changes no setting of it.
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

/// The branches of one call.
const BRANCHES: usize = 100;

/// How long after a push a commit without checks may still get some.
const NO_CHECK_YET: Duration = Duration::from_secs(120);

/// The most names of checks in a reason.
const NAMES: usize = 3;

/// The fragment of a list of them.
const MANY: &str = "fragment f on PullRequestConnection{totalCount nodes{...p}}";

/// What is read of each pull request.
const ONE: &str = "fragment p on PullRequest{number title url state isDraft \
mergeable mergeStateStatus reviewDecision createdAt mergedAt closedAt \
baseRefName headRefName headRefOid headRepository{name} headRepositoryOwner{login} \
mergeCommit{oid} potentialMergeCommit{parents(first:2){nodes{oid}}} \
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

/// The pull requests of `branches` in `repo`, by `end`, in one `gh` call
/// (one more for each hundred branches).
pub fn read(root: &Path, repo: &str, branches: &[&str], end: Instant) -> Read {
    read_with(root, repo, branches, &[], end)
}

/// [`read`], with the pull requests `numbered` in the same call, each its
/// number and the name its answer is given under.
fn read_with(
    root: &Path,
    repo: &str,
    branches: &[&str],
    numbered: &[(u64, &str)],
    end: Instant,
) -> Read {
    let mut found = Read::new();
    let mut parts: Vec<&[&str]> = branches.chunks(BRANCHES).collect();
    if parts.is_empty() && !numbered.is_empty() {
        parts.push(&[]);
    }
    for (n, some) in parts.into_iter().enumerate() {
        let numbered = if n == 0 { numbered } else { &[] };
        let numbers: Vec<u64> = numbered.iter().map(|(number, _)| *number).collect();
        let query = query(some.len(), &numbers);
        let answer = ask(root, repo, ("h", some), &query, end);
        let part = answer.and_then(|text| {
            let mut part = parse(&text, repo, some)?;
            for (number, name) in numbered {
                let own = parse_number(&text, repo, *number)
                    .and_then(|pr| pr.ok_or_else(|| "GitHub's answer leaves it out".to_owned()));
                part.insert((*name).to_owned(), own.map(|pr| vec![pr]));
            }
            Ok(part)
        });
        match part {
            Ok(part) => found.extend(part),
            Err(why) => {
                let names = some.iter().chain(numbered.iter().map(|(_, name)| name));
                found.extend(names.map(|b| ((*b).to_owned(), Err(why.clone()))));
            }
        }
    }
    found
}

/// The pull request `number` of `repo`, by `end`; `None` where GitHub has
/// none, as for an issue's number.
pub fn of_number(root: &Path, repo: &str, number: u64, end: Instant) -> Result<Option<Pr>, String> {
    match ask(root, repo, ("h", &[]), &query(0, &[number]), end) {
        Ok(text) => parse_number(&text, repo, number),
        Err(why) if why.contains("Could not resolve to a PullRequest") => Ok(None),
        Err(why) => Err(why),
    }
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
    let text = ask(root, repo, ("h", &[]), &query, end)?;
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

/// The pull requests of `branch` alone.
pub fn of_branch(root: &Path, repo: &str, branch: &str, end: Instant) -> Result<Vec<Pr>, String> {
    read(root, repo, &[branch], end)
        .remove(branch)
        .unwrap_or_else(|| Err("GitHub's answer leaves it out".to_owned()))
}

/// [`read`], and for each of `sought` whose branch's name no pull request
/// has, the ones whose head is its tip (ticket 0255): it was pushed under
/// another name. Never one of a branch in `taken`, another run's: a run may
/// start at the tip of that one's.
pub fn read_runs(
    root: &Path,
    repo: &str,
    sought: &[Sought<'_>],
    taken: &BTreeSet<&str>,
    end: Instant,
) -> Read {
    let by_branch = sought.iter().filter(|s| s.number.is_none());
    let branches: Vec<&str> = by_branch.map(|s| s.branch).collect();
    let numbered: Vec<(u64, &str)> = sought
        .iter()
        .filter_map(|s| Some((s.number?, s.branch)))
        .collect();
    let mut found = read_with(root, repo, &branches, &numbered, end);
    let missing: Vec<(&str, &str)> = sought
        .iter()
        .filter(|s| matches!(found.get(s.branch), Some(Ok(prs)) if prs.is_empty()))
        .filter_map(|s| Some((s.branch, s.tip?)))
        .collect();
    for some in missing.chunks(BRANCHES) {
        // Unread, whether they have one isn't known, whatever their names
        // say.
        match asked_by_tip(root, repo, some, end) {
            Ok(text) => found.extend(parse_tips(&text, repo, some, taken)),
            Err(why) => {
                found.extend(
                    some.iter()
                        .map(|(b, _)| ((*b).to_owned(), Err(why.clone()))),
                );
            }
        }
    }
    found
}

/// The whole seconds left until `end`; an error with none.
fn left(end: Instant) -> Result<u64, String> {
    let left = end.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err("no time was left to read it".to_owned());
    }
    Ok(left.as_secs().max(1))
}

/// GitHub's answer for the commits of `missing`, a branch and its tip each.
fn asked_by_tip(
    root: &Path,
    repo: &str,
    missing: &[(&str, &str)],
    end: Instant,
) -> Result<String, String> {
    use std::fmt::Write as _;
    let tips: Vec<&str> = missing.iter().map(|(_, tip)| *tip).collect();
    let (mut head, mut body) = (String::new(), String::new());
    for n in 0..tips.len() {
        let _ = write!(head, ",$t{n}:GitObjectID!");
        let _ = write!(
            body,
            "c{n}:object(oid:$t{n}){{... on Commit{{\
             associatedPullRequests(first:{NEWEST}){{...f}}}}}} "
        );
    }
    let query = format!(
        "query($owner:String!,$name:String!{head}){{\
         repository(owner:$owner,name:$name){{{body}}}}} {MANY} {ONE}"
    );
    ask(root, repo, ("t", &tips), &query, end)
}

/// What GitHub answers `query`, whose variables are `values`, each named by
/// the letter and its place.
fn ask(
    root: &Path,
    repo: &str,
    (letter, values): (&str, &[&str]),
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
    for (n, value) in values.iter().enumerate() {
        field(&format!("{letter}{n}"), value);
    }
    field("query", query);
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    others::gh(root, &args, left(end)?, "`gh api graphql`")
}

/// The query for `count` branches, each a variable `h<n>` and its answer
/// under `b<n>`, the newest, and `o<n>`, the open ones: one may be older
/// than all of those; and for each of `numbers`, its pull request under
/// `p<number>`.
fn query(count: usize, numbers: &[u64]) -> String {
    use std::fmt::Write as _;
    let (mut head, mut body) = (String::new(), String::new());
    for n in 0..count {
        let _ = write!(head, ",$h{n}:String!");
        let _ = write!(
            body,
            "b{n}:pullRequests(headRefName:$h{n},first:{NEWEST},\
             orderBy:{{field:CREATED_AT,direction:DESC}}){{...f}} \
             o{n}:pullRequests(headRefName:$h{n},states:OPEN,first:{NEWEST}){{...f}} "
        );
    }
    // GitHub refuses a fragment nothing uses.
    let many = if count == 0 { "" } else { MANY };
    for number in numbers {
        let _ = write!(body, "p{number}:pullRequest(number:{number}){{...p}} ");
    }
    format!(
        "query($owner:String!,$name:String!{head}){{\
         repository(owner:$owner,name:$name){{{body}}}}} {many} {ONE}"
    )
}

/// The pull request `number` in GitHub's answer; `None` where it has none.
fn parse_number(text: &str, repo: &str, number: u64) -> Result<Option<Pr>, String> {
    let unread = || "GitHub's answer can't be read".to_owned();
    let value: Value =
        serde_json::from_str(text.trim()).map_err(|e| format!("GitHub answered no JSON: {e}"))?;
    let all = value["data"]["repository"].as_object();
    let all = all.ok_or_else(|| format!("GitHub shows no repository `{repo}`"))?;
    match all.get(&format!("p{number}")) {
        None | Some(Value::Null) => Ok(None),
        Some(node) => {
            let mut pr = pr(node).ok_or_else(unread)?;
            pr.fork = !own_repo(node, repo);
            Ok(Some(pr))
        }
    }
}

/// GitHub's answer for `branches`, asked in this order.
fn parse(text: &str, repo: &str, branches: &[&str]) -> Result<Read, String> {
    let value: Value =
        serde_json::from_str(text.trim()).map_err(|e| format!("GitHub answered no JSON: {e}"))?;
    let all = &value["data"]["repository"];
    if !all.is_object() {
        return Err(format!("GitHub shows no repository `{repo}`"));
    }
    Ok(branches
        .iter()
        .enumerate()
        .map(|(n, branch)| {
            let of = |part: &str| of_answer(&all[format!("{part}{n}")], repo, branch);
            let own = of("o").and_then(|mut own| {
                let open: Vec<u64> = own.iter().map(|pr| pr.number).collect();
                let newest = match of("b") {
                    // An open one stands for its branch, whatever ended.
                    Err(_) if !own.is_empty() => Vec::new(),
                    newest => newest?,
                };
                own.extend(newest.into_iter().filter(|pr| !open.contains(&pr.number)));
                own.sort_by_key(|pr| std::cmp::Reverse(pr.number));
                Ok(own)
            });
            ((*branch).to_owned(), own)
        })
        .collect())
}

/// The pull requests of `missing` in GitHub's answer for their tips, newest
/// first: none for a commit GitHub hasn't, and an error for what can't be
/// read.
fn parse_tips(text: &str, repo: &str, missing: &[(&str, &str)], taken: &BTreeSet<&str>) -> Read {
    let value: Value = serde_json::from_str(text.trim()).unwrap_or_default();
    let of = |n: usize, tip: &str| {
        let unread = || "GitHub's answer for its commit can't be read".to_owned();
        let all = value["data"]["repository"].as_object().ok_or_else(unread)?;
        let commit = all.get(&format!("c{n}")).ok_or_else(unread)?;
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
        own.retain(|pr| pr.head.commit == tip && !taken.contains(pr.branch.as_str()));
        own.sort_by_key(|pr| std::cmp::Reverse(pr.number));
        Ok(own)
    };
    let each = |(n, (branch, tip)): (usize, &(&str, &str))| ((*branch).to_owned(), of(n, tip));
    missing.iter().enumerate().map(each).collect()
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
        return waits(why);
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
            let missing = [("t1", "c7")];
            parse_tips(&answer.to_string(), "o/r", &missing, &BTreeSet::new()).remove("t1")
        };
        let none = json!({"data": {"repository": {"c0": null}}});
        assert_eq!(of(&none), Some(Ok(Vec::new())));
        let nodes = json!({"associatedPullRequests": {"nodes": []}});
        let none = json!({"data": {"repository": {"c0": nodes}}});
        assert_eq!(of(&none), Some(Ok(Vec::new())));
        for unread in [
            json!({"data": {"repository": null}}),
            json!({"data": {"repository": {}}}),
            json!({"data": {"repository": {"c0": {"associatedPullRequests": null}}}}),
        ] {
            assert!(matches!(of(&unread), Some(Err(_))), "{unread}");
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
        parse(answer, "o/r", &["t1"])?
            .remove("t1")
            .unwrap_or_else(|| Err("left out".to_owned()))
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
