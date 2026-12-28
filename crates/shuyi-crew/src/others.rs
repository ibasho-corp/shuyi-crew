//! Other clones' runs, read-only (ticket 0020): with `watch --fetch`, the
//! branches on `origin` that another clone's run is on are found and
//! fetched into `refs/remotes/origin/`, and [`crate::watch::pass`] merges
//! each live branch of this clone with them. A run is found by its
//! exclusive claim ref (`refs/shuyi-crew/claims/res/*`, whose commit names
//! its branch) or by its open pull request, where `gh` can list them.
//! A branch whose pull request is merged or closed, at the tip `origin`
//! still has, is no run (ticket 0121), even with a claim ref left behind.
//! Nor is a claim ref whose item the project's `commands.done` names
//! (ticket 0147).
//! Nothing is pushed, and nothing is written but those remote-tracking
//! branches: the journal and messaging stay per clone.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::git;
use crate::refs::{self, REMOTE};
use crate::run::ProjectCommand;
use shuyi_crew::deadline;
use shuyi_crew::ids::repo_of;

/// How a side that is another clone's run is named in the journal:
/// `origin/<branch>`, its remote-tracking branch.
pub const SIDE: &str = "origin/";

/// The most open pull requests read; a list this long may be cut, so a
/// branch not in it isn't known to have none.
const PR_LIMIT: usize = 1000;

/// The `why` of a `cleared` for a pair whose other clone's run is gone.
pub const GONE: &str = "remote run gone";

/// What a pass's discovery found on `origin`, every read and the fetch
/// done.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Remote {
    /// Each branch another clone's run is on, as found, with its open
    /// pull request's URL when one is known. This clone's own runs are
    /// among them (their claim refs and pull requests are on `origin`
    /// too): the pass leaves those out.
    pub runs: BTreeMap<String, Option<String>>,
    /// `origin`'s branches, as listed.
    pub heads: BTreeSet<String>,
    /// Whether the open pull requests were all read: only then is a
    /// branch still on `origin`, with no claim ref, known to be no run.
    pub prs_read: bool,
    /// The branches on `origin` whose pull request is merged or closed at
    /// the tip `origin` has, with none open (ticket 0121): no run, though
    /// a claim ref may still name them.
    pub ended: BTreeSet<String>,
}

impl Remote {
    /// Whether the other clone's run `branch`, not found this pass, is
    /// known to be gone: its branch is no longer on `origin`, or it is but
    /// has no claim ref and, the open pull requests all read, none. A
    /// branch that is still on `origin` while the pull requests couldn't
    /// be read may be one's head, so it isn't.
    pub fn gone(&self, branch: &str) -> bool {
        !self.runs.contains_key(branch)
            && (!self.heads.contains(branch) || self.prs_read || self.ended.contains(branch))
    }
}

/// A pull request whose head is a branch on `origin`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Pr {
    branch: String,
    url: String,
    /// Its head's commit, when `gh` gave it.
    oid: Option<String>,
    /// Whether it merged (`state` `MERGED`), not only closed.
    merged: bool,
    /// When it merged, in seconds since the Unix epoch, when `gh` gave it.
    merged_at: Option<u64>,
    /// The commit it merged as, when `gh` gave it.
    commit: Option<String>,
}

/// Finds the runs of other clones on `origin` and fetches their branches
/// (`main`, the base's branch, left out). `None`, with a note saying why,
/// when `origin` or its refs can't be read, or the fetch fails: the pass
/// then merges no other clone's run and clears none. Open pull requests
/// that can't be read are a note too, and the claim refs' branches are
/// still found.
///
/// `done` is the project's `commands.done` line (ticket 0147): a claim ref
/// whose item it names finds no run. The branch's open pull request still
/// does, as it is work whatever its item.
pub fn discover(root: &Path, main: &str, done: Option<&str>) -> (Option<Remote>, Vec<String>) {
    let mut notes = Vec::new();
    // A clone without `origin` has said so in `--fetch`'s own note.
    if !git::has_remote(root, REMOTE).unwrap_or(false) {
        return (None, notes);
    }
    let unread = |e: String| {
        format!("{e}: other clones' runs aren't merged this pass, and no pair with one is cleared")
    };
    let listed = match git::text(
        root,
        &[
            "ls-remote",
            REMOTE,
            "refs/heads/*",
            &format!("{}*", refs::PREFIX),
        ],
    ) {
        Ok(listed) => listed,
        Err(e) => {
            notes.push(unread(format!("`{REMOTE}`'s branches weren't read: {e}")));
            return (None, notes);
        }
    };
    let (tips, claims) = read_listing(&listed);
    let heads: BTreeSet<String> = tips.keys().cloned().collect();

    let mut runs: BTreeMap<String, Option<String>> = BTreeMap::new();
    if !claims.is_empty() {
        let names: Vec<String> = claims.iter().map(|(name, _)| name.clone()).collect();
        if let Err(e) = refs::fetch_commits(root, &names) {
            notes.push(unread(format!("the claim refs weren't fetched: {e}")));
            return (None, notes);
        }
        let mut claimed = Vec::new();
        for (name, commit) in &claims {
            match refs::claim_here(root, commit) {
                Some(claim) => claimed.push(claim),
                None => notes.push(format!(
                    "the claim ref {name} names no branch: its run isn't watched"
                )),
            }
        }
        // Asked only when a claim names an item it could answer for.
        let done = done
            .filter(|_| claimed.iter().any(|(_, item)| item.is_some()))
            .map_or_else(|| Ok(BTreeSet::new()), |line| done_items(root, line))
            .unwrap_or_else(|e| {
                notes.push(format!(
                    "{e}: a claim ref's branch is watched though its item may be done"
                ));
                BTreeSet::new()
            });
        for (branch, item) in claimed {
            if !item.is_some_and(|item| done.contains(&item)) {
                runs.entry(branch).or_default();
            }
        }
    }

    // The branches with an open pull request, once the open ones are read.
    let mut open = None;
    let prs_read = match prs(root, "open") {
        Ok((prs, complete)) => {
            let open = open.get_or_insert_with(BTreeSet::new);
            for pr in prs {
                open.insert(pr.branch.clone());
                runs.insert(pr.branch, Some(pr.url));
            }
            if !complete {
                notes.push(format!(
                    "`gh pr list` gave {PR_LIMIT} open pull requests, perhaps not all: a pair \
                     with a branch still on `{REMOTE}` isn't cleared"
                ));
            }
            complete
        }
        Err(e) => {
            notes.push(format!(
                "open pull requests weren't read ({e}): only the claim refs' branches are \
                 watched, and a pair with a branch still on `{REMOTE}` isn't cleared"
            ));
            false
        }
    };

    // A branch whose pull request is merged or closed (ticket 0121): a
    // claim ref a finished run left on `origin` names no live run. Not
    // read where the open ones weren't: a reopened one would be missed.
    let ended = match open.map(|open| (prs(root, "closed"), open)) {
        None => BTreeSet::new(),
        Some((Ok((closed, _)), open)) => ended(&tips, &open, &closed),
        Some((Err(e), _)) => {
            notes.push(format!(
                "merged and closed pull requests weren't read ({e}): a claim ref's branch \
                 is watched though its pull request may be merged"
            ));
            BTreeSet::new()
        }
    };

    // A claim on a branch that isn't pushed: its work is in its clone
    // alone, which nothing here can read.
    runs.retain(|branch, _| branch != main && heads.contains(branch) && !ended.contains(branch));
    let branches: Vec<String> = runs.keys().cloned().collect();
    if let Err(e) = git::fetch_branches(root, REMOTE, &branches) {
        notes.push(unread(format!(
            "other clones' branches weren't fetched: {e}"
        )));
        return (None, notes);
    }
    (
        Some(Remote {
            runs,
            heads,
            prs_read,
            ended,
        }),
        notes,
    )
}

/// The items the project's `commands.done`, `line`, names: the first word
/// of each line it prints. None printed is none done.
pub fn done_items(root: &Path, line: &str) -> Result<BTreeSet<String>, String> {
    let printed = ProjectCommand::new("commands.done", line, &[]).output(root)?;
    Ok(printed
        .lines()
        .filter_map(|l| l.split_whitespace().next())
        .map(str::to_owned)
        .collect())
}

/// The branches whose pull request in `closed` (merged or closed) has the
/// head `tips` gives the branch on `origin`, and that have no pull request
/// in `open` (ticket 0121). A branch pushed to after its pull request
/// closed is work again, and stays a run.
fn ended(
    tips: &BTreeMap<String, String>,
    open: &BTreeSet<String>,
    closed: &[Pr],
) -> BTreeSet<String> {
    closed
        .iter()
        .filter(|pr| !open.contains(&pr.branch))
        .filter(|pr| pr.oid.is_some() && tips.get(&pr.branch) == pr.oid.as_ref())
        .map(|pr| pr.branch.clone())
        .collect()
}

/// `ls-remote`'s listing read: `origin`'s branches with their tips, and
/// its claim refs with their commits. A pattern of `ls-remote` matches a
/// ref's last components, so only refs whose full name starts with the
/// prefix count.
fn read_listing(listed: &str) -> (BTreeMap<String, String>, Vec<(String, String)>) {
    let (mut heads, mut claims) = (BTreeMap::new(), Vec::new());
    for line in listed.lines() {
        let Some((commit, name)) = line.split_once('\t') else {
            continue;
        };
        let (commit, name) = (commit.trim(), name.trim());
        if let Some(branch) = name.strip_prefix("refs/heads/") {
            heads.insert(branch.to_owned(), commit.to_owned());
        } else if name.starts_with(refs::PREFIX) {
            claims.push((name.to_owned(), commit.to_owned()));
        }
    }
    (heads, claims)
}

/// The pull requests in `state` (`open`, or `closed`, which has the
/// merged ones too) whose head is a branch on `origin`, as `gh pr list`
/// gives them, and whether the list is whole. `gh` picks the repository
/// from the clone's remotes, perhaps another than `origin` (an
/// `upstream`), so a pull request counts only when its head's repository
/// is `origin`'s: a fork's branch isn't on `origin`.
fn prs(root: &Path, state: &str) -> Result<(Vec<Pr>, bool), String> {
    prs_within(root, state, deadline::get().network_git)
}

/// [`prs`], read within `secs`.
fn prs_within(root: &Path, state: &str, secs: u64) -> Result<(Vec<Pr>, bool), String> {
    let url = git::text(root, &["remote", "get-url", REMOTE])?;
    let repo = repo_of(&url);
    let limit = PR_LIMIT.to_string();
    let args = [
        "pr",
        "list",
        "--state",
        state,
        "--limit",
        &limit,
        "--json",
        "number,url,state,mergedAt,mergeCommit,headRefName,headRefOid,headRepository,headRepositoryOwner",
    ];
    let name = format!("`gh pr list --state {state}`");
    let name = name.as_str();
    let text = gh(root, &args, secs, name)?;
    let (prs, count) = parse_prs(&text, &repo).map_err(|e| format!("{name} {e}"))?;
    Ok((prs, count < PR_LIMIT))
}

/// The merged and closed pull requests whose head is a branch on `origin`,
/// each with its head's commit and its merge's time, by the one `gh pr list --state closed` read
/// (ticket 0183: this clone's runs whose pull request merged at their tip;
/// ticket 0195: those whose pull request closed unmerged).
pub fn ended_prs(root: &Path) -> Result<Vec<crate::merged::EndedPr>, String> {
    let (closed, _) = prs(root, "closed")?;
    Ok(closed
        .into_iter()
        .filter_map(|pr| {
            Some(crate::merged::EndedPr {
                oid: pr.oid?,
                branch: pr.branch,
                url: pr.url,
                merged: pr.merged,
                merged_at: pr.merged_at,
                commit: pr.commit,
            })
        })
        .collect())
}

/// The branches on `origin` with an open pull request, every one read: an
/// error when `gh`'s list may be cut.
pub fn open_branches(root: &Path) -> Result<BTreeSet<String>, String> {
    let (open, complete) = prs(root, "open")?;
    if !complete {
        return Err(format!(
            "`gh pr list` gave {PR_LIMIT} open pull requests, perhaps not all"
        ));
    }
    Ok(open.into_iter().map(|pr| pr.branch).collect())
}

/// Each open pull request's branch and body, where `origin` is on GitHub
/// (ticket 3752): the waits a body names.
pub fn open_bodies(root: &Path) -> Result<Vec<(String, String)>, String> {
    if !git::text(root, &["remote", "get-url", REMOTE]).is_ok_and(|u| u.contains("github.com")) {
        return Ok(Vec::new());
    }
    let limit = PR_LIMIT.to_string();
    let args = [
        "pr",
        "list",
        "--state",
        "open",
        "--limit",
        &limit,
        "--json",
        "headRefName,body",
    ];
    let secs = deadline::get().network_git;
    let text = gh(root, &args, secs, "`gh pr list --state open`")?;
    let list: Vec<serde_json::Value> =
        serde_json::from_str(text.trim()).map_err(|e| format!("`gh pr list` answered {e}"))?;
    let word = |pr: &serde_json::Value, field: &str| pr[field].as_str().map(str::to_owned);
    Ok(list
        .iter()
        .filter_map(|pr| Some((word(pr, "headRefName")?, word(pr, "body")?)))
        .collect())
}

/// The branch and the title of the pull request `number` (ticket 3752).
pub fn pr_named(root: &Path, number: &str) -> Result<(String, String), String> {
    let args = ["pr", "view", number, "--json", "headRefName,title"];
    let secs = deadline::get().network_git;
    let text = gh(root, &args, secs, "`gh pr view`")?;
    let pr: serde_json::Value =
        serde_json::from_str(text.trim()).map_err(|e| format!("`gh pr view` answered {e}"))?;
    match (pr["headRefName"].as_str(), pr["title"].as_str()) {
        (Some(branch), Some(title)) => Ok((branch.to_owned(), title.to_owned())),
        _ => Err(format!("`gh pr view {number}` names no branch and title")),
    }
}

/// What `origin`'s host says of the base and its pull requests (ticket
/// 0185); each `None` when it couldn't be read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Host {
    /// The base's tip.
    pub base: Option<String>,
    /// Each branch of `origin` with an open pull request, and its `#<n>`.
    pub open: Option<BTreeMap<String, String>>,
    /// The pull requests into the base last seen merged or closed.
    pub ended: Option<Vec<Ended>>,
}

/// A pull request into the base, whoever's, that merged or closed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    /// Its number.
    pub number: u64,
    /// Whether it merged.
    pub merged: bool,
    /// When it ended, as the host writes it (UTC, so its order is time's).
    pub at: String,
}

impl Ended {
    /// `#161 merged`, or `#161 closed`.
    pub fn text(&self) -> String {
        let how = if self.merged { "merged" } else { "closed" };
        format!("#{} {how}", self.number)
    }
}

impl Host {
    /// This look, with `before`'s answer where it has none.
    pub fn or(self, before: &Self) -> Self {
        Self {
            base: self.base.or_else(|| before.base.clone()),
            open: self.open.or_else(|| before.open.clone()),
            ended: self.ended.or_else(|| before.ended.clone()),
        }
    }
}

/// Looks at the host of `origin` for `main`. The tip is read last, so it is
/// never older than a merge the lists have.
pub fn host(root: &Path, main: &str) -> Host {
    if !git::has_remote(root, REMOTE).unwrap_or(false) {
        return Host::default();
    }
    let secs = deadline::get().network_git;
    let ended = ended_into(root, main, secs).ok();
    let open = open_prs(root, secs).ok();
    let name = format!("refs/heads/{main}");
    let base = git::text(root, &["ls-remote", REMOTE, &name])
        .ok()
        .and_then(|listed| read_listing(&listed).0.remove(main));
    Host { base, open, ended }
}

/// Each branch of `origin` with an open pull request and its `#<n>`, read
/// within `secs`: an error when the list may be cut.
pub fn open_prs(root: &Path, secs: u64) -> Result<BTreeMap<String, String>, String> {
    let (open, complete) = prs_within(root, "open", secs)?;
    if !complete {
        return Err(format!("`gh pr list` gave {PR_LIMIT} open pull requests"));
    }
    Ok(open
        .into_iter()
        .map(|pr| {
            let number = pr.url.rsplit(['/', '#']).next().unwrap_or_default();
            (pr.branch, format!("#{number}"))
        })
        .collect())
}

/// The pull requests into `main` that ended, the last updated first, from
/// any branch or fork.
fn ended_into(root: &Path, main: &str, secs: u64) -> Result<Vec<Ended>, String> {
    let repo = repo_of(&git::text(root, &["remote", "get-url", REMOTE])?);
    let endpoint = format!(
        "repos/{repo}/pulls?state=closed&base={main}&sort=updated&direction=desc&per_page=50"
    );
    let jq = "[.[] | {number, merged_at, closed_at}]";
    let out = gh(
        root,
        &["api", &endpoint, "--jq", jq],
        secs,
        "`gh api pulls`",
    )?;
    parse_ended(&out)
}

/// [`ended_into`]'s answer read.
fn parse_ended(text: &str) -> Result<Vec<Ended>, String> {
    #[derive(serde::Deserialize)]
    struct Row {
        number: u64,
        merged_at: Option<String>,
        closed_at: Option<String>,
    }
    let rows: Vec<Row> = serde_json::from_str(text.trim())
        .map_err(|e| format!("`gh api pulls` answered no list: {e}"))?;
    Ok(rows
        .into_iter()
        .filter_map(|r| {
            Some(Ended {
                number: r.number,
                merged: r.merged_at.is_some(),
                at: r.closed_at.or(r.merged_at)?,
            })
        })
        .collect())
}

/// What `gh args` prints in `root` within `secs`; `name` is how an error
/// names it. The tests put their own `gh` in `SHUYI_CREW_GH`.
fn gh(root: &Path, args: &[&str], secs: u64, name: &str) -> Result<String, String> {
    let program = std::env::var_os("SHUYI_CREW_GH").unwrap_or_else(|| "gh".into());
    let mut command = Command::new(program);
    command
        .args(args)
        .current_dir(root)
        .env("GH_PROMPT_DISABLED", "1")
        .stdin(Stdio::null());
    let out = deadline::output(&mut command, secs, name)?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        let line = err.lines().map(str::trim).find(|l| !l.is_empty());
        return Err(format!(
            "{name} failed: {}",
            line.unwrap_or("no reason given")
        ));
    }
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// `gh pr list --json number,url,state,mergedAt,mergeCommit,headRefName,headRefOid,
/// headRepository,headRepositoryOwner`'s answer read: the pull requests whose head's
/// repository is `repo` (`<owner>/<repo>`, any case), and how many it
/// listed in all.
fn parse_prs(text: &str, repo: &str) -> Result<(Vec<Pr>, usize), String> {
    let value: serde_json::Value =
        serde_json::from_str(text.trim()).map_err(|e| format!("answered no JSON: {e}"))?;
    let list = value.as_array().ok_or("answered no list")?;
    let mut prs = Vec::new();
    for pr in list {
        let field = |path: &[&str]| {
            path.iter()
                .try_fold(pr, |v, k| v.get(k))
                .and_then(serde_json::Value::as_str)
        };
        let (Some(branch), Some(owner), Some(name)) = (
            field(&["headRefName"]),
            field(&["headRepositoryOwner", "login"]),
            field(&["headRepository", "name"]),
        ) else {
            continue;
        };
        if !format!("{owner}/{name}").eq_ignore_ascii_case(repo) {
            continue;
        }
        let url = field(&["url"]).map_or_else(
            || {
                pr.get("number")
                    .and_then(serde_json::Value::as_u64)
                    .map_or_else(|| branch.to_owned(), |n| format!("#{n}"))
            },
            str::to_owned,
        );
        prs.push(Pr {
            branch: branch.to_owned(),
            url,
            oid: field(&["headRefOid"]).map(str::to_owned),
            merged: field(&["state"]).is_some_and(|s| s.eq_ignore_ascii_case("merged")),
            merged_at: pr.get("mergedAt").and_then(crate::merged::seconds),
            commit: field(&["mergeCommit", "oid"]).map(str::to_owned),
        });
    }
    Ok((prs, list.len()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_listing_gives_origins_branches_and_its_claim_refs_only() {
        let listed = format!(
            "c1\trefs/heads/main\nc2\trefs/heads/feature/x\nc3\t{p}0123456789abcdef\n\
             c4\trefs/remotes/x/refs/heads/odd\nc5\trefs/tags/v1\nc6\trefs/x/{p}00\n",
            p = refs::PREFIX
        );
        let (heads, claims) = read_listing(&listed);
        assert_eq!(
            heads.into_iter().collect::<Vec<_>>(),
            [
                ("feature/x".to_owned(), "c2".to_owned()),
                ("main".to_owned(), "c1".to_owned())
            ]
        );
        assert_eq!(
            claims,
            [(format!("{}0123456789abcdef", refs::PREFIX), "c3".to_owned())]
        );
    }

    #[test]
    fn only_a_pull_request_whose_head_is_on_origin_counts() {
        let text = r#"[
            {"number": 7, "url": "https://github.com/o/r/pull/7", "state": "MERGED",
             "mergedAt": "2026-12-24T03:50:12Z", "headRefName": "t1",
             "headRefOid": "c7", "headRepository": {"name": "r"}, "headRepositoryOwner": {"login": "O"}},
            {"number": 8, "url": "https://github.com/o/r/pull/8", "headRefName": "t2",
             "headRepository": {"name": "r"}, "headRepositoryOwner": {"login": "fork"}},
            {"number": 9, "state": "CLOSED", "mergedAt": null, "headRefName": "t3",
             "headRepository": {"name": "r"}, "headRepositoryOwner": {"login": "o"}},
            {"number": 10, "headRefName": "t4", "headRepository": null}
        ]"#;
        let (prs, count) = parse_prs(text, "o/r").unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(count, 4);
        assert_eq!(
            prs,
            [
                Pr {
                    branch: "t1".to_owned(),
                    url: "https://github.com/o/r/pull/7".to_owned(),
                    oid: Some("c7".to_owned()),
                    merged: true,
                    merged_at: Some(1_798_084_212),
                    commit: None,
                },
                Pr {
                    branch: "t3".to_owned(),
                    url: "#9".to_owned(),
                    oid: None,
                    merged: false,
                    merged_at: None,
                    commit: None,
                },
            ]
        );
        assert!(parse_prs("{}", "o/r").is_err());
        assert!(parse_prs("not json", "o/r").is_err());
    }

    // Ticket 0121: old branches of finished items, whose claim refs are
    // still on `origin`, are no runs once their pull request is merged.
    #[test]
    fn a_branch_whose_pull_request_is_merged_at_its_tip_is_no_run() {
        let pr = |branch: &str, oid: Option<&str>| Pr {
            branch: branch.to_owned(),
            url: format!("#{branch}"),
            oid: oid.map(str::to_owned),
            merged: true,
            merged_at: None,
            commit: None,
        };
        let tips: BTreeMap<String, String> = [
            ("merged", "m1"),
            ("pushed-after", "p2"),
            ("reopened", "r1"),
            ("no-oid", "n1"),
            ("live", "l1"),
        ]
        .into_iter()
        .map(|(b, c)| (b.to_owned(), c.to_owned()))
        .collect();
        let open: BTreeSet<String> = ["reopened".to_owned(), "live".to_owned()].into();
        let closed = [
            pr("merged", Some("m1")),
            pr("pushed-after", Some("p1")),
            pr("reopened", Some("r1")),
            pr("no-oid", None),
            pr("deleted", Some("d1")),
        ];
        assert_eq!(
            ended(&tips, &open, &closed).into_iter().collect::<Vec<_>>(),
            ["merged"]
        );

        // An ended branch is gone, its pairs cleared, whatever was read of
        // the open pull requests.
        let remote = Remote {
            runs: BTreeMap::new(),
            heads: tips.keys().cloned().collect(),
            prs_read: false,
            ended: ["merged".to_owned()].into(),
        };
        assert!(remote.gone("merged"));
        assert!(!remote.gone("pushed-after"));
    }

    #[test]
    fn a_run_not_found_is_gone_only_when_it_is_known_to_be() {
        let remote = |prs_read| Remote {
            runs: [("found".to_owned(), None)].into(),
            heads: ["found".to_owned(), "pushed".to_owned()].into(),
            prs_read,
            ended: BTreeSet::new(),
        };
        // Found: not gone.
        assert!(!remote(true).gone("found"));
        // Its branch deleted on `origin`: gone, the pull requests read or not.
        assert!(remote(false).gone("deleted"));
        assert!(remote(true).gone("deleted"));
        // Still on `origin`, no claim ref: gone only once every open pull
        // request was read and none is its.
        assert!(remote(true).gone("pushed"));
        assert!(!remote(false).gone("pushed"));
    }
}
