//! `cargo xtask tickets pr-ready <branch>` (ticket 0185): whether the
//! branch's pull request can be merged into its base as it is now, this
//! repository's `land.pr_ready` (`docs/shuyi-crew-ron.md`). It prints
//! `ready`, `pending` or `not-ready` and a reason; a `pending` that waits
//! only for GitHub to work out the merge has `settling` on a second line.
//!
//! GitHub works out in the background whether a pull request merges, and
//! after its base moves it answers `UNKNOWN`, or for a while still what it
//! worked out for the base before. A pull request's `baseRefOid` doesn't
//! say which. Its test merge commit does: GitHub's answer counts only when
//! that commit's parents are the base's tip on `origin`, read after it, and
//! the pull request's head. For any other answer git merges the two here,
//! in memory: a conflict git finds is one; a clean merge only means that
//! GitHub hasn't caught up, a `CONFLICTING` of its own included.
//!
//! The rule ([`judge`]) is pure; what it needs is read through a
//! [`Runner`], which the tests fake.

use std::path::Path;

use serde::Deserialize;
use shuyi_crew::ids::repo_of;

use super::feedback::{self, Author};
use super::sessions::Runner;
use super::shipping;

/// The reviewer's login, whose review is asked for in a comment.
const REVIEWER: &str = "coderabbitai";

/// What the reviewer writes in its summary when it won't review: the
/// request is answered then (`AGENTS.md` rule 10: no retry).
const LIMITED: &str = "rate limited by coderabbit.ai";

/// What its summary says once it has looked at a push and won't review it:
/// a push after the request writes this over [`LIMITED`].
const SKIPPED: &str = "skip review by coderabbit.ai";

/// The most rows read of each list; past them the verdict isn't `ready`.
const ROWS: usize = 100;

const QUERY: &str = "query($owner:String!,$name:String!,$branch:String!){\
repository(owner:$owner,name:$name){pullRequests(headRefName:$branch,first:5,\
orderBy:{field:CREATED_AT,direction:DESC}){nodes{number state isDraft mergeable \
mergeStateStatus baseRefName headRefOid headRepository{nameWithOwner} \
baseRef{target{... on Commit{committedDate}}} \
potentialMergeCommit{parents(first:2){nodes{oid}}} \
author{__typename login} \
reviewThreads(first:100){totalCount nodes{isResolved}} \
comments(last:100){totalCount nodes{url createdAt updatedAt lastEditedAt body \
author{__typename login}}} \
reviews(last:100){totalCount nodes{url state submittedAt lastEditedAt body \
author{__typename login}}} \
latestOpinionatedReviews(first:100){totalCount nodes{url state submittedAt lastEditedAt body \
author{__typename login}}} \
commits(last:10){nodes{commit{statusCheckRollup{contexts(first:100){totalCount nodes{\
__typename ... on CheckRun{name status conclusion startedAt \
checkSuite{workflowRun{event workflow{name}}}} \
... on StatusContext{context state createdAt}}}}}}}}}}}";

const MERGED: &str = "query($owner:String!,$name:String!,$base:String!){\
repository(owner:$owner,name:$name){pullRequests(states:MERGED,baseRefName:$base,\
first:50,orderBy:{field:UPDATED_AT,direction:DESC}){nodes{number mergedAt}}}}";

/// A list of GraphQL's.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Nodes<T> {
    #[serde(default)]
    total_count: usize,
    nodes: Vec<T>,
}

/// Whether `author` is the reviewer: GraphQL drops the `[bot]` REST adds.
fn is_reviewer(author: Option<&Author>) -> bool {
    author.is_some_and(|a| a.login.trim_end_matches("[bot]") == REVIEWER)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Comment {
    pub(super) url: String,
    pub(super) created_at: String,
    updated_at: String,
    pub(super) last_edited_at: Option<String>,
    pub(super) body: String,
    pub(super) author: Option<Author>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Review {
    pub(super) url: String,
    pub(super) state: String,
    /// `None` for one begun and not sent.
    pub(super) submitted_at: Option<String>,
    pub(super) last_edited_at: Option<String>,
    pub(super) body: String,
    pub(super) author: Option<Author>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
    is_resolved: bool,
}

/// A check run or a commit status, whichever fields it has.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Check {
    name: Option<String>,
    status: Option<String>,
    conclusion: Option<String>,
    started_at: Option<String>,
    #[serde(rename = "checkSuite")]
    suite: Option<Suite>,
    context: Option<String>,
    state: Option<String>,
    created_at: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Suite {
    workflow_run: Option<WorkflowRun>,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct WorkflowRun {
    event: String,
    workflow: Named,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
struct Named {
    name: String,
}

/// How a check ended, or that it hasn't.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Passed,
    Skipped,
    Failed,
    Pending,
}

impl Check {
    fn label(&self) -> &str {
        let name = self.name.as_deref().or(self.context.as_deref());
        name.unwrap_or("a check")
    }

    fn at(&self) -> &str {
        let at = self.started_at.as_deref().or(self.created_at.as_deref());
        at.unwrap_or_default()
    }

    fn end(&self) -> End {
        if let Some(state) = &self.state {
            return match state.as_str() {
                "SUCCESS" => End::Passed,
                "PENDING" | "EXPECTED" => End::Pending,
                _ => End::Failed,
            };
        }
        if self.status.as_deref() != Some("COMPLETED") {
            return End::Pending;
        }
        match self.conclusion.as_deref() {
            Some("SUCCESS") => End::Passed,
            Some("SKIPPED" | "NEUTRAL") => End::Skipped,
            _ => End::Failed,
        }
    }

    /// Whether it is the reviewer's own, which says nothing of the code's
    /// checks.
    fn is_review(&self) -> bool {
        self.label().eq_ignore_ascii_case("coderabbit")
    }
}

#[derive(Debug, Clone, Deserialize)]
struct CommitNode {
    commit: Commit,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Commit {
    status_check_rollup: Option<Rollup>,
}

#[derive(Debug, Clone, Deserialize)]
struct Rollup {
    contexts: Nodes<Check>,
}

#[derive(Debug, Clone, Deserialize)]
struct Oid {
    oid: String,
}

#[derive(Debug, Clone, Deserialize)]
struct TestMerge {
    parents: Nodes<Oid>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Repository {
    name_with_owner: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Ref {
    target: Tip,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Tip {
    committed_date: Option<String>,
}

/// A pull request, as [`QUERY`] gives it.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Pr {
    number: u64,
    state: String,
    is_draft: bool,
    mergeable: String,
    merge_state_status: String,
    base_ref_name: String,
    head_ref_oid: String,
    head_repository: Option<Repository>,
    base_ref: Option<Ref>,
    potential_merge_commit: Option<TestMerge>,
    author: Option<Author>,
    review_threads: Nodes<Thread>,
    comments: Nodes<Comment>,
    reviews: Nodes<Review>,
    /// Each reviewer's last review that approved or asked for changes.
    latest_opinionated_reviews: Nodes<Review>,
    commits: Nodes<CommitNode>,
}

impl Pr {
    /// Its last commit's checks, each only as it last ran: a check run
    /// again, or cancelled for a newer run, leaves the older one listed.
    fn checks(&self) -> Vec<&Check> {
        let mut last: Vec<&Check> = Vec::new();
        let listed = self
            .commits
            .nodes
            .last()
            .and_then(|c| c.commit.status_check_rollup.as_ref())
            .map_or(&[][..], |r| &r.contexts.nodes);
        for check in listed {
            let same = |c: &&Check| {
                c.label() == check.label()
                    && c.suite == check.suite
                    && c.state.is_some() == check.state.is_some()
            };
            match last.iter_mut().find(|c| same(c)) {
                Some(older) if older.at() <= check.at() => *older = check,
                Some(_) => {}
                None => last.push(check),
            }
        }
        last
    }

    /// Whether every row of each list was read.
    fn whole(&self) -> bool {
        let checks = self
            .commits
            .nodes
            .last()
            .and_then(|c| c.commit.status_check_rollup.as_ref())
            .map_or(0, |r| r.contexts.total_count);
        [
            checks,
            self.review_threads.total_count,
            self.comments.total_count,
            self.reviews.total_count,
            self.latest_opinionated_reviews.total_count,
        ]
        .iter()
        .all(|rows| *rows <= ROWS)
    }

    /// The last comment that asks for a review.
    fn asked(&self) -> Option<&Comment> {
        let asks = |c: &&Comment| {
            !is_reviewer(c.author.as_ref())
                && c.body.lines().any(|line| {
                    let line = line.trim().to_lowercase();
                    let mut words = line.split_whitespace();
                    words
                        .next()
                        .is_some_and(|w| w.strip_prefix('@') == Some(REVIEWER))
                        && matches!(words.next(), Some("review" | "full"))
                })
        };
        self.comments.nodes.iter().rfind(asks)
    }

    /// Whether it had, or was asked for, its one review (`AGENTS.md`
    /// rule 10).
    fn review_begun(&self) -> bool {
        let mut reviews = self.reviews.nodes.iter();
        self.asked().is_some() || reviews.any(|r| is_reviewer(r.author.as_ref()))
    }

    /// Whether the last review asked for in a comment isn't delivered yet:
    /// no review of the reviewer's since, no passed check of its on any of
    /// the last commits (a push may follow the review), and no word that
    /// it won't. A skip counts as that word only while none of its checks
    /// runs: a review of an earlier commit may be at work.
    fn review_owed(&self) -> bool {
        let Some(asked) = self.asked() else {
            return false;
        };
        let asked = asked.created_at.as_str();
        let reviewed = self.reviews.nodes.iter().any(|r| {
            is_reviewer(r.author.as_ref()) && r.submitted_at.as_deref().is_some_and(|at| at > asked)
        });
        let its_checks: Vec<&Check> = self
            .commits
            .nodes
            .iter()
            .filter_map(|c| c.commit.status_check_rollup.as_ref())
            .flat_map(|r| &r.contexts.nodes)
            .filter(|c| c.is_review())
            .collect();
        let passed = its_checks
            .iter()
            .any(|c| c.end() == End::Passed && c.at() > asked);
        let at_work = its_checks.iter().any(|c| c.end() == End::Pending);
        let refused = self.comments.nodes.iter().any(|c| {
            is_reviewer(c.author.as_ref())
                && c.updated_at.as_str() > asked
                && (c.body.contains(LIMITED) || (c.body.contains(SKIPPED) && !at_work))
        });
        !(reviewed || passed || refused)
    }

    /// Whether GitHub worked its answer out for `tip` and this head.
    fn is_current(&self, tip: &str) -> bool {
        self.mergeable == "MERGEABLE"
            && self.potential_merge_commit.as_ref().is_some_and(|m| {
                let parents: Vec<&str> = m.parents.nodes.iter().map(|p| p.oid.as_str()).collect();
                parents == [tip, self.head_ref_oid.as_str()]
            })
    }

    /// When the first of the checks that passed ran.
    fn checked_at(&self) -> Option<&str> {
        self.checks()
            .into_iter()
            .filter(|c| !c.is_review() && c.end() == End::Passed)
            .map(Check::at)
            .min()
    }
}

/// How git merges the head into the base here.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Merge {
    Clean,
    /// The paths in conflict.
    Conflict(Vec<String>),
    /// It couldn't be tried.
    Untried,
}

/// The command's answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Verdict {
    word: &'static str,
    why: String,
    settling: bool,
}

impl Verdict {
    fn new(word: &'static str, why: impl Into<String>) -> Self {
        Self {
            word,
            why: why.into(),
            settling: false,
        }
    }

    /// What is printed.
    pub fn text(&self) -> String {
        let settling = if self.settling { "\nsettling" } else { "" };
        format!("{} {}", self.word, self.why).trim_end().to_owned() + settling
    }
}

/// `names` in one phrase, the first three named.
fn some(all: &[&str]) -> String {
    let more = all.len().saturating_sub(3);
    let first = all[..all.len() - more].join(", ");
    if more == 0 {
        first
    } else {
        format!("{first} and {more} more")
    }
}

/// The rule: whether `pr` can be merged into its base, whose tip on
/// `origin` is `tip`. `merge` is git's own merge of the two, asked for only
/// where GitHub's answer isn't for them. A `ready` has no note yet.
fn judge(pr: &Pr, tip: &str, merge: &mut dyn FnMut() -> Merge) -> Verdict {
    match pr.state.as_str() {
        "OPEN" => {}
        "MERGED" => return Verdict::new("pending", "it is merged already"),
        _ => return Verdict::new("not-ready", "it was closed unmerged"),
    }
    let checks = pr.checks();
    let ended = |end: End| -> Vec<&str> {
        let found = checks.iter().filter(|c| c.end() == end);
        found.map(|c| c.label()).collect()
    };
    let (failed, pending) = (ended(End::Failed), ended(End::Pending));
    let current = pr.is_current(tip);
    let merged = if current { Merge::Clean } else { merge() };

    let mut fixes = Vec::new();
    if !failed.is_empty() {
        fixes.push(format!("failed: {}", some(&failed)));
    }
    let base = &pr.base_ref_name;
    match &merged {
        Merge::Conflict(paths) => {
            let paths: Vec<&str> = paths.iter().map(String::as_str).collect();
            fixes.push(format!("conflict with {base} in {}", some(&paths)));
        }
        Merge::Untried if pr.mergeable == "CONFLICTING" => {
            fixes.push(format!("conflict with {base}"));
        }
        _ => {}
    }
    let open = pr.review_threads.nodes.iter().filter(|t| !t.is_resolved);
    match open.count() {
        0 => {}
        1 => fixes.push("1 unresolved review thread".to_owned()),
        n => fixes.push(format!("{n} unresolved review threads")),
    }
    fixes.extend(feedback::open(
        pr.author.as_ref(),
        &pr.comments.nodes,
        &pr.reviews.nodes,
        &pr.latest_opinionated_reviews.nodes,
    ));
    if pr.merge_state_status == "BEHIND" {
        fixes.push(format!(
            "take in the base: {base} moved, and the host asks for it"
        ));
    }
    if !fixes.is_empty() {
        return Verdict::new("not-ready", fixes.join("; "));
    }

    let mut waits = Vec::new();
    if !pending.is_empty() {
        waits.push(format!("checks still running: {}", some(&pending)));
    } else if pr.checked_at().is_none() {
        waits.push("no check has reported yet".to_owned());
    }
    if pr.review_owed() {
        waits.push("a review was asked for and isn't delivered".to_owned());
    }
    if pr.is_draft {
        waits.push("it is a draft".to_owned());
    }
    if !pr.whole() {
        waits.push(format!(
            "over {ROWS} checks, review threads, comments or reviews, not all read"
        ));
    }
    if current && waits.is_empty() {
        match pr.merge_state_status.as_str() {
            "CLEAN" | "HAS_HOOKS" => {}
            "UNKNOWN" => return unsettled(),
            other => waits.push(format!("the host doesn't let it merge yet ({other})")),
        }
    }
    if !waits.is_empty() {
        return Verdict::new("pending", waits.join("; "));
    }
    if current {
        Verdict::new("ready", "")
    } else {
        unsettled()
    }
}

/// `pending` on nothing but GitHub's own answer.
fn unsettled() -> Verdict {
    Verdict {
        word: "pending",
        why: "GitHub hasn't worked out yet whether it merges into the base as it is".to_owned(),
        settling: true,
    }
}

/// The note of a ready pull request whose checks ran at `checked`, before
/// the base last moved: by `merged`, the pull requests into the base, each
/// with when it merged, the newest and a count.
fn old_checks(checked: &str, merged: &[(u64, String)]) -> String {
    let mut since: Vec<&(u64, String)> = merged
        .iter()
        .filter(|(_, at)| at.as_str() > checked)
        .collect();
    since.sort_by(|a, b| b.1.cmp(&a.1));
    let before = match since.as_slice() {
        [] => "the base moved".to_owned(),
        [one] => format!("#{} merged", one.0),
        [new, old] => format!("#{} and #{} merged", old.0, new.0),
        [new, rest @ ..] => format!("#{} and {} more merged", new.0, rest.len()),
    };
    format!("no conflict; its checks ran before {before} and did not run again")
}

/// The verdict of the pull request of `branch`, in the repository at
/// `root`.
///
/// # Errors
///
/// `git` or `gh` failed, or answered what can't be read.
pub fn run(root: &Path, branch: &str, runner: &dyn Runner) -> Result<Verdict, String> {
    let slug = repo_of(&ok(runner, root, "git", &["remote", "get-url", "origin"])?);
    let (owner, name) = slug
        .split_once('/')
        .ok_or_else(|| format!("origin's `{slug}` is no owner/name"))?;
    let repository = [format!("owner={owner}"), format!("name={name}")];
    let found: Nodes<Pr> = ask(
        runner,
        root,
        QUERY,
        &repository,
        &format!("branch={branch}"),
    )?;
    let own = |pr: &&Pr| {
        pr.head_repository
            .as_ref()
            .is_some_and(|r| r.name_with_owner.eq_ignore_ascii_case(&slug))
    };
    let mut prs = found.nodes.iter().filter(own);
    let Some(pr) = prs
        .clone()
        .find(|pr| pr.state == "OPEN")
        .or_else(|| prs.next())
    else {
        return Ok(Verdict::new("pending", "it has no pull request yet"));
    };
    // After GitHub's answer: a base that moves between the two reads makes
    // the answer an older base's, never the other way round.
    let base = format!("refs/heads/{}", pr.base_ref_name);
    let listed = ok(runner, root, "git", &["ls-remote", "origin", &base])?;
    let tip = listed
        .split_whitespace()
        .next()
        .ok_or_else(|| format!("origin has no {base}"))?;
    let mut verdict = judge(pr, tip, &mut || merge(runner, root, tip, &pr.head_ref_oid));
    if verdict.word == "ready" {
        // Last, as the review is asked for once the checks are green.
        if !pr.review_begun()
            && let Some(size) = review_due(runner, root, tip, &pr.head_ref_oid)?
        {
            return Ok(Verdict::new(
                "not-ready",
                format!("its CodeRabbit review isn't asked for yet (AGENTS.md rule 10: {size})"),
            ));
        }
        verdict.why = note(runner, root, pr, &repository);
    }
    Ok(verdict)
}

/// A merged pull request, as [`MERGED`] gives it.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct MergedPr {
    number: u64,
    merged_at: Option<String>,
}

/// The note of `pr`, ready: none when its checks ran on the base as it is.
fn note(runner: &dyn Runner, root: &Path, pr: &Pr, repository: &[String]) -> String {
    let moved = pr
        .base_ref
        .as_ref()
        .and_then(|r| r.target.committed_date.as_deref());
    let Some(checked) = pr.checked_at().filter(|at| moved.is_none_or(|m| m > *at)) else {
        return String::new();
    };
    let base = format!("base={}", pr.base_ref_name);
    // Unread, the note names no pull request, and still says it.
    let merged: Vec<(u64, String)> = ask::<MergedPr>(runner, root, MERGED, repository, &base)
        .map_or_else(|_| Vec::new(), |m| m.nodes)
        .into_iter()
        .filter(|m| m.number != pr.number)
        .filter_map(|m| Some((m.number, m.merged_at?)))
        .collect();
    old_checks(checked, &merged)
}

/// Why `AGENTS.md` rule 10 gives the change of `head` a review, `None` when
/// it gives none.
fn review_due(
    runner: &dyn Runner,
    root: &Path,
    tip: &str,
    head: &str,
) -> Result<Option<String>, String> {
    fetched(runner, root, tip, head)?;
    Ok(shipping::size(runner, root, tip, head)?.reviewed())
}

/// Has the commits `tip` and `head` here, fetched if need be: no ref moves,
/// `FETCH_HEAD` included, as several of these run at once.
fn fetched(runner: &dyn Runner, root: &Path, tip: &str, head: &str) -> Result<(), String> {
    let here = |commit: &str| {
        let commit = format!("{commit}^{{commit}}");
        ok(runner, root, "git", &["cat-file", "-e", &commit]).is_ok()
    };
    if !(here(tip) && here(head)) {
        let fetch = [
            "-c",
            "maintenance.auto=false",
            "fetch",
            "--quiet",
            "--no-tags",
            "--no-write-fetch-head",
            "--refmap=",
            "origin",
            tip,
            head,
        ];
        ok(runner, root, "git", &fetch)?;
    }
    Ok(())
}

/// Merges `head` into `tip` in memory.
fn merge(runner: &dyn Runner, root: &Path, tip: &str, head: &str) -> Merge {
    if fetched(runner, root, tip, head).is_err() {
        return Merge::Untried;
    }
    let args = [
        "merge-tree",
        "--write-tree",
        "--name-only",
        "--no-messages",
        tip,
        head,
    ];
    match runner.run(root, "git", &args) {
        Ok(ran) if ran.ok => Merge::Clean,
        // The tree, then each path; without a tree, git failed.
        Ok(ran) if ran.code == Some(1) && !ran.stdout.trim().is_empty() => {
            Merge::Conflict(ran.stdout.lines().skip(1).map(str::to_owned).collect())
        }
        _ => Merge::Untried,
    }
}

/// The pull requests GraphQL's `query` gives.
fn ask<T: for<'de> Deserialize<'de>>(
    runner: &dyn Runner,
    root: &Path,
    query: &str,
    repository: &[String],
    third: &str,
) -> Result<Nodes<T>, String> {
    let query = format!("query={query}");
    let mut args = vec!["api", "graphql", "-f", &query];
    for field in repository.iter().map(String::as_str).chain([third]) {
        args.extend(["-f", field]);
    }
    let out = ok(runner, root, "gh", &args)?;
    let mut value: serde_json::Value = serde_json::from_str(&out)
        .map_err(|e| format!("`gh api graphql` answered no JSON: {e}"))?;
    serde_json::from_value(value["data"]["repository"]["pullRequests"].take())
        .map_err(|e| format!("`gh api graphql` answered what can't be read: {e}"))
}

/// What `program args` prints in `root`, or why it failed.
pub(super) fn ok(
    runner: &dyn Runner,
    root: &Path,
    program: &str,
    args: &[&str],
) -> Result<String, String> {
    let ran = runner.run(root, program, args)?;
    if ran.ok {
        return Ok(ran.stdout);
    }
    let shown: Vec<&str> = args.iter().take(2).copied().collect();
    Err(format!(
        "`{program} {}` failed: {}",
        shown.join(" "),
        ran.stderr.trim()
    ))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;

    use serde_json::{Value, json};

    use super::super::sessions::Ran;
    use super::*;

    const TIP: &str = "ba5e";
    const HEAD: &str = "4ead";

    /// A pull request that is ready: a passed check, run after the base
    /// last moved, and a test merge of the base's tip and the head.
    fn good() -> Value {
        json!({
            "number": 159, "state": "OPEN", "isDraft": false,
            "mergeable": "MERGEABLE", "mergeStateStatus": "CLEAN",
            "baseRefName": "main", "headRefOid": HEAD,
            "headRepository": {"nameWithOwner": "o/r"},
            "baseRef": {"target": {"committedDate": "2026-12-23T10:00:00Z"}},
            "potentialMergeCommit": {"parents": {"nodes": [{"oid": TIP}, {"oid": HEAD}]}},
            "author": author("nick"),
            "reviewThreads": {"totalCount": 1, "nodes": [{"isResolved": true}]},
            "comments": {"totalCount": 0, "nodes": []},
            "reviews": {"totalCount": 0, "nodes": []},
            "latestOpinionatedReviews": {"totalCount": 0, "nodes": []},
            "commits": {"nodes": [{"commit": {"statusCheckRollup": {"contexts": {
                "totalCount": 1, "nodes": [check("test", "SUCCESS", "2026-12-23T11:00:00Z")]
            }}}}]},
        })
    }

    fn check(name: &str, conclusion: &str, at: &str) -> Value {
        json!({"__typename": "CheckRun", "name": name, "status": "COMPLETED",
               "conclusion": conclusion, "startedAt": at,
               "checkSuite": {"workflowRun": null}})
    }

    fn status(name: &str, state: &str, at: &str) -> Value {
        json!({"__typename": "StatusContext", "context": name, "state": state, "createdAt": at})
    }

    fn comment(login: &str, body: &str, at: &str) -> Value {
        json!({"url": format!("https://github.com/o/r/pull/159#issuecomment-{}", body.len()),
               "createdAt": at, "updatedAt": at, "lastEditedAt": null, "body": body,
               "author": author(login)})
    }

    fn author(login: &str) -> Value {
        let kind = if login == REVIEWER { "Bot" } else { "User" };
        json!({"login": login, "__typename": kind})
    }

    fn review(login: &str, state: &str, body: &str, at: &str) -> Value {
        json!({"url": "https://github.com/o/r/pull/159#pullrequestreview-1", "state": state,
               "submittedAt": at, "lastEditedAt": null, "body": body, "author": author(login)})
    }

    fn checks(pr: &mut Value, more: Value) {
        let contexts = "/commits/nodes/0/commit/statusCheckRollup/contexts/nodes";
        let list = pr.pointer_mut(contexts).and_then(Value::as_array_mut);
        list.unwrap_or_else(|| panic!("no checks")).push(more);
    }

    /// `git` and `gh` answering for one pull request; `merges` is what
    /// `git merge-tree` prints, with its exit code.
    struct Fake {
        pr: Value,
        merged: Value,
        merges: Option<(i32, &'static str)>,
        /// The lines of shipping code it adds; `None` and git can't say.
        adds: Option<usize>,
        calls: RefCell<Vec<String>>,
    }

    impl Fake {
        fn new(pr: Value) -> Self {
            Self {
                pr,
                merged: json!([]),
                merges: Some((0, "7ree\n")),
                adds: Some(0),
                calls: RefCell::default(),
            }
        }

        fn says(&self) -> String {
            run(Path::new("."), "t0159-x", self).map_or_else(|e| panic!("{e}"), |v| v.text())
        }
    }

    impl Runner for Fake {
        fn run(&self, _: &Path, program: &str, args: &[&str]) -> Result<Ran, String> {
            self.calls.borrow_mut().push(args.join(" "));
            let ran = |code: i32, stdout: String| {
                Ok(Ran {
                    ok: code == 0,
                    code: Some(code),
                    stdout,
                    stderr: String::new(),
                })
            };
            let list = |nodes: Value| {
                json!({"data": {"repository": {"pullRequests": {"nodes": nodes}}}}).to_string()
            };
            match (program, args) {
                ("git", ["remote", ..]) => ran(0, "https://github.com/o/r.git\n".to_owned()),
                ("git", ["ls-remote", ..]) => ran(0, format!("{TIP}\trefs/heads/main\n")),
                ("git", ["cat-file", ..]) => ran(i32::from(self.merges.is_none()), String::new()),
                ("git", ["merge-tree", ..]) => {
                    let (code, out) = self.merges.unwrap_or((128, ""));
                    ran(code, out.to_owned())
                }
                ("git", ["-c", _, "diff", ..]) => match self.adds {
                    Some(n) => {
                        let file = "diff --git a/deny.toml b/deny.toml\n--- a/deny.toml\n\
                                    +++ b/deny.toml\n@@ -0,0 +1 @@\n";
                        ran(0, file.to_owned() + &"+x\n".repeat(n))
                    }
                    None => ran(128, String::new()),
                },
                ("git", _) => ran(1, String::new()),
                (_, a) if a.iter().any(|a| a.contains("states:MERGED")) => {
                    ran(0, list(self.merged.clone()))
                }
                _ => ran(0, list(json!([self.pr]))),
            }
        }
    }

    /// What the command says of [`good`] changed by `change`.
    fn said(change: impl FnOnce(&mut Value)) -> String {
        let mut pr = good();
        change(&mut pr);
        Fake::new(pr).says()
    }

    #[test]
    fn with_nothing_open_it_is_ready_without_a_note() {
        let fake = Fake::new(good());
        assert_eq!(fake.says(), "ready");
        // GitHub's answer first, the base's tip after it.
        let calls = fake.calls.borrow();
        let at = |what: &str| calls.iter().position(|c| c.contains(what));
        assert!(at("graphql") < at("ls-remote"), "{calls:?}");
        assert_eq!(at("merge-tree"), None, "{calls:?}");
    }

    #[test]
    fn whatever_is_open_keeps_it_from_ready_and_is_said() {
        let late = "2026-12-23T12:00:00Z";
        let mut running = check("slow", "SUCCESS", late);
        running["status"] = json!("IN_PROGRESS");
        for (more, want) in [
            (check("lint", "FAILURE", late), "not-ready failed: lint"),
            (check("lint", "CANCELLED", late), "not-ready failed: lint"),
            (
                status("deploy", "FAILURE", late),
                "not-ready failed: deploy",
            ),
            (running, "pending checks still running: slow"),
            (
                status("CodeRabbit", "PENDING", late),
                "pending checks still running: CodeRabbit",
            ),
        ] {
            assert_eq!(said(|pr| checks(pr, more)), want);
        }
        assert_eq!(
            said(|pr| pr["reviewThreads"]["nodes"] = json!([{"isResolved": false}])),
            "not-ready 1 unresolved review thread"
        );
        assert_eq!(
            said(|pr| pr["isDraft"] = json!(true)),
            "pending it is a draft"
        );
        assert_eq!(
            said(|pr| pr["mergeStateStatus"] = json!("BLOCKED")),
            "pending the host doesn't let it merge yet (BLOCKED)"
        );
        assert_eq!(
            said(|pr| pr["state"] = json!("CLOSED")),
            "not-ready it was closed unmerged"
        );
        assert_eq!(
            said(|pr| pr["headRepository"] = json!({"nameWithOwner": "fork/r"})),
            "pending it has no pull request yet"
        );
        assert_eq!(
            said(|pr| pr["reviewThreads"]["totalCount"] = json!(101)),
            "pending over 100 checks, review threads, comments or reviews, not all read"
        );
    }

    /// Feedback outside the threads (ticket 0132): a green pull request
    /// isn't ready with any of it open, or with an answer it can't read.
    #[test]
    fn feedback_outside_the_threads_keeps_it_from_ready() {
        let late = "2026-12-23T12:00:00Z";
        assert_eq!(
            said(|pr| pr["comments"]["nodes"] = json!([comment("nick", "Not yet.", late)])),
            "not-ready a comment by nick isn't answered: \
             https://github.com/o/r/pull/159#issuecomment-8"
        );
        let asks = review("ann", "CHANGES_REQUESTED", "", late);
        assert_eq!(
            said(|pr| pr["latestOpinionatedReviews"]["nodes"] = json!([asks])),
            "not-ready changes requested by ann"
        );
        for list in ["comments", "reviews", "latestOpinionatedReviews"] {
            assert_eq!(
                said(|pr| pr[list]["totalCount"] = json!(101)),
                "pending over 100 checks, review threads, comments or reviews, not all read"
            );
            let mut pr = good();
            pr[list] = Value::Null;
            assert!(run(Path::new("."), "t0159-x", &Fake::new(pr)).is_err());
        }
        let mut pr = good();
        let mut unknown = comment("nick", "Not yet.", late);
        unknown["author"] = json!({"login": "nick"});
        pr["comments"]["nodes"] = json!([unknown]);
        assert!(run(Path::new("."), "t0159-x", &Fake::new(pr)).is_err());
    }

    /// `CodeRabbit` reports a skipped check within seconds of a push, before
    /// any of the code's own.
    #[test]
    fn a_skipped_review_alone_is_no_check_reported() {
        for nodes in [
            json!([]),
            json!([check("CodeRabbit", "SKIPPED", "2026-12-23T11:00:00Z")]),
        ] {
            let said = said(|pr| {
                pr["commits"]["nodes"][0]["commit"]["statusCheckRollup"]["contexts"]["nodes"] =
                    nodes;
            });
            assert_eq!(said, "pending no check has reported yet");
        }
        assert_eq!(
            said(|pr| pr["commits"]["nodes"][0]["commit"]["statusCheckRollup"] = Value::Null),
            "pending no check has reported yet"
        );
    }

    #[test]
    fn a_check_run_again_counts_as_it_last_ran() {
        let said = said(|pr| {
            checks(pr, check("lint", "SUCCESS", "2026-12-23T11:30:00Z"));
            checks(pr, check("lint", "CANCELLED", "2026-12-23T11:10:00Z"));
        });
        assert_eq!(said, "ready");
    }

    /// 2026-12-21: the review was asked for before any status showed.
    #[test]
    fn a_review_asked_for_is_waited_for_until_it_is_delivered() {
        let asked = "2026-12-23T12:00:00Z";
        let after = "2026-12-23T12:20:00Z";
        let owed = "pending a review was asked for and isn't delivered";
        let ask = |pr: &mut Value| {
            pr["comments"]["nodes"] = json!([
                comment("coderabbitai", "a summary", "2026-12-23T11:00:00Z"),
                comment("nick", "@coderabbitai review", asked),
            ]);
        };
        assert_eq!(said(ask), owed);
        // An earlier review, or the check skipped since, delivers nothing.
        assert_eq!(
            said(|pr| {
                ask(pr);
                pr["reviews"]["nodes"] = json!([
                    review(REVIEWER, "COMMENTED", "", "2026-12-23T11:30:00Z"),
                    review("nick", "COMMENTED", "", after),
                ]);
                checks(pr, check("CodeRabbit", "SKIPPED", after));
            }),
            owed
        );
        // Its review, its passed check, or its word that the limit is
        // reached, written into its first comment.
        assert_eq!(
            said(|pr| {
                ask(pr);
                pr["reviews"]["nodes"] = json!([review(REVIEWER, "COMMENTED", "", after)]);
            }),
            "ready"
        );
        assert_eq!(
            said(|pr| {
                ask(pr);
                checks(pr, check("CodeRabbit", "SUCCESS", after));
            }),
            "ready"
        );
        assert_eq!(
            said(|pr| {
                ask(pr);
                pr["comments"]["nodes"][0]["body"] = json!(format!("<!-- {LIMITED} -->"));
                pr["comments"]["nodes"][0]["updatedAt"] = json!(after);
            }),
            "ready"
        );
    }

    /// Rule 10's review of a big change (ticket 0132): due once the rest is
    /// green, until it is asked for or was given.
    #[test]
    fn a_big_change_isnt_ready_before_its_one_review_is_asked_for() {
        let mut fake = Fake::new(good());
        fake.adds = Some(299);
        assert_eq!(fake.says(), "ready");
        fake.adds = Some(300);
        assert_eq!(
            fake.says(),
            "not-ready its CodeRabbit review isn't asked for yet (AGENTS.md rule 10: 300 lines \
             of shipping code)"
        );
        // A size git can't tell is no `ready`.
        fake.adds = None;
        assert!(run(Path::new("."), "t0159-x", &fake).is_err());
        fake.adds = Some(300);
        fake.pr["reviews"]["nodes"] =
            json!([review(REVIEWER, "COMMENTED", "", "2026-12-23T12:20:00Z")]);
        assert_eq!(fake.says(), "ready");
        // Its open thread waits for the worker's answer.
        fake.pr["reviewThreads"]["nodes"] = json!([{"isResolved": false}]);
        assert_eq!(fake.says(), "not-ready 1 unresolved review thread");
        fake.pr = good();
        fake.pr["comments"]["nodes"] = json!([comment(
            "nick",
            "@coderabbitai review",
            "2026-12-23T12:00:00Z"
        )]);
        assert_eq!(
            fake.says(),
            "pending a review was asked for and isn't delivered"
        );
    }

    /// 2026-12-24, on this ticket's own pull request: the request met the
    /// review limit, and the next push wrote over the word of it.
    #[test]
    fn a_push_after_the_request_doesnt_leave_the_review_owed_for_good() {
        let after = "2026-12-23T12:20:00Z";
        // The pull request once pushed to: `earlier` is the reviewer's
        // check on the commit it was asked for.
        let pushed = |earlier: Value| {
            said(|pr| {
                let mut summary = comment(
                    "coderabbitai",
                    &format!("<!-- {SKIPPED} -->"),
                    "2026-12-23T11:00:00Z",
                );
                summary["updatedAt"] = json!(after);
                let ask = comment("nick", "@coderabbitai review", "2026-12-23T12:00:00Z");
                pr["comments"]["nodes"] = json!([summary, ask]);
                let head = pr["commits"]["nodes"][0].clone();
                let old = json!({"commit": {"statusCheckRollup": {"contexts": {
                    "totalCount": 1, "nodes": [earlier]}}}});
                pr["commits"]["nodes"] = json!([old, head]);
                let skipped = check("CodeRabbit", "SKIPPED", after);
                let list = "/commits/nodes/1/commit/statusCheckRollup/contexts/nodes";
                let list = pr.pointer_mut(list).and_then(Value::as_array_mut);
                list.unwrap_or_else(|| panic!("no checks")).push(skipped);
            })
        };
        let earlier = check("CodeRabbit", "SKIPPED", "2026-12-23T11:00:00Z");
        assert_eq!(pushed(earlier), "ready");
        assert_eq!(
            pushed(check("CodeRabbit", "SUCCESS", "2026-12-23T12:01:00Z")),
            "ready"
        );
        // A review of the earlier commit still at work is waited for.
        let mut running = check("CodeRabbit", "SUCCESS", "2026-12-23T12:01:00Z");
        running["status"] = json!("IN_PROGRESS");
        assert_eq!(
            pushed(running),
            "pending a review was asked for and isn't delivered"
        );
    }

    /// GitHub's answer counts only for the base's tip and this head.
    #[test]
    fn an_unknown_answer_or_one_for_an_older_base_only_settles() {
        let settling = "pending GitHub hasn't worked out yet whether it merges into the base as \
                        it is\nsettling";
        assert_eq!(
            said(|pr| {
                pr["mergeable"] = json!("UNKNOWN");
                pr["potentialMergeCommit"] = Value::Null;
            }),
            settling
        );
        assert_eq!(
            said(|pr| pr["potentialMergeCommit"]["parents"]["nodes"][0]["oid"] = json!("01d")),
            settling
        );
        assert_eq!(
            said(|pr| pr["mergeStateStatus"] = json!("UNKNOWN")),
            settling
        );
        // Something else open too: the host settling alone won't do.
        assert_eq!(
            said(|pr| {
                pr["mergeable"] = json!("UNKNOWN");
                pr["isDraft"] = json!(true);
            }),
            "pending it is a draft"
        );
    }

    /// 2026-12-23: GitHub called #165 a conflict twice when git merged it.
    #[test]
    fn a_conflict_is_gits_and_githubs_alone_only_settles() {
        let mut pr = good();
        pr["mergeable"] = json!("CONFLICTING");
        pr["mergeStateStatus"] = json!("DIRTY");
        pr["potentialMergeCommit"] = Value::Null;
        let mut fake = Fake::new(pr);
        assert!(fake.says().ends_with("\nsettling"), "{}", fake.says());
        fake.merges = Some((1, "7ree\na.rs\nb.rs\nc.rs\nd.rs\n"));
        assert_eq!(
            fake.says(),
            "not-ready conflict with main in a.rs, b.rs, c.rs and 1 more"
        );
        // Git couldn't try: GitHub's word stands.
        fake.merges = None;
        assert_eq!(fake.says(), "not-ready conflict with main");
        // Git finds one before GitHub has an answer.
        fake.pr["mergeable"] = json!("UNKNOWN");
        fake.merges = Some((1, "7ree\na.rs\n"));
        assert_eq!(fake.says(), "not-ready conflict with main in a.rs");
    }

    #[test]
    fn a_host_that_asks_for_the_base_isnt_ready_behind_it() {
        assert_eq!(
            said(|pr| pr["mergeStateStatus"] = json!("BEHIND")),
            "not-ready take in the base: main moved, and the host asks for it"
        );
    }

    #[test]
    fn checks_older_than_the_base_count_with_a_note_naming_the_merges() {
        let mut pr = good();
        pr["baseRef"]["target"]["committedDate"] = json!("2026-12-23T12:00:00Z");
        let mut fake = Fake::new(pr);
        let note = |before: &str| {
            format!("ready no conflict; its checks ran before {before} and did not run again")
        };
        // Moved with none known, then by one, two and four.
        assert_eq!(fake.says(), note("the base moved"));
        let merged = |n: u64, at: &str| json!({"number": n, "mergedAt": at});
        let before = merged(150, "2026-12-23T10:00:00Z");
        let one = merged(161, "2026-12-23T12:00:00Z");
        fake.merged = json!([before, one]);
        assert_eq!(fake.says(), note("#161 merged"));
        let two = merged(163, "2026-12-23T12:10:00Z");
        fake.merged = json!([before, one, two]);
        assert_eq!(fake.says(), note("#161 and #163 merged"));
        let three = merged(140, "2026-12-23T12:20:00Z");
        fake.merged = json!([three, before, one, two]);
        assert_eq!(fake.says(), note("#140 and 2 more merged"));
    }
}
