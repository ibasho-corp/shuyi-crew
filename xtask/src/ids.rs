//! `cargo xtask next-id`: the next ticket id that neither `origin/main`,
//! this checkout, an open PR nor a reservation has taken, reserved for this
//! branch's PR to come (ticket 0032, after Shuyi Engine's engine#2052 and
//! engine#3564).
//!
//! Two sessions each took "one past the highest" from their own checkout,
//! and both took 0011 (PRs #15 and #16). `next-id ticket` reads the
//! reserved refs (`refs/shuyi-crew/ids/ticket/NNNN` on `origin`),
//! `origin/main`'s tree, this checkout's files and every open PR's files
//! (`gh pr list`), and takes one past the highest below 3700: the tickets
//! moved from Shuyi Engine keep their 37xx numbers and are never extended.
//! A gap is never filled: an id once given may be linked from somewhere.
//! Without `gh`, it warns that it read the rest only.
//!
//! It then reserves the id by creating its ref with an empty lease
//! (`shuyi_crew::refs::create`), at a commit made for it whose message
//! names the owner, the PR to come (`<owner>/<repo>:<branch>`). A lost race
//! takes the next id, at most [`RETRIES`] times. A won ref is checked again:
//! the open PRs' files, then `origin/main` fetched anew, so an id that
//! merged after the first read is let go and the next taken. Each reserving
//! run prunes the refs whose id is on `origin/main`. A push refused for
//! another reason (no rights, offline) prints the id as `not reserved`: the
//! ticket lint's guard ([`crate::ticket_lint::reservations`]) fails the PR
//! until `next-id reserve ticket NNNN` succeeds.
//!
//! What it reads from git and `gh` and what it pushes go through
//! [`Origin`]: [`GitOrigin`] in a run, [`FakeOrigin`] in the tests.

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use shuyi_crew::{git, refs};

/// The folders whose file names hold ticket ids.
pub const TICKET_DIRS: [&str; 2] = ["tickets/open", "tickets/done"];
/// Where the reserved ids' refs live on `origin`.
pub const REF_PREFIX: &str = "refs/shuyi-crew/ids/ticket/";
/// `origin`'s `main`, as fetched.
pub const MAIN: &str = "refs/remotes/origin/main";
/// How many lost races in a row are retried with the next id.
pub const RETRIES: usize = 5;
/// The most ids one `--count` takes.
pub const MAX_COUNT: u32 = 9;
/// The first id of the tickets moved from Shuyi Engine: ids from here on
/// are never given.
pub const MOVED_FROM: u32 = 3700;

/// The command that lists the open PRs, for a person to run when `gh`
/// couldn't: of `origin`'s repository when it can be named.
fn by_hand(origin: &dyn Origin) -> String {
    match origin.repo() {
        Ok(repo) => format!("gh pr list --repo {repo} --state open --limit 1000"),
        Err(_) => "gh pr list --state open --limit 1000".to_owned(),
    }
}
/// What `reserve` adds when its re-check couldn't read everything: the
/// ref is made, but no one has seen that the id is free.
const UNVERIFIED: &str = "NOT VERIFIED: the re-check couldn't read everything (the warning says what); check \
     the id is free before using it";

/// The most open PRs `gh pr list` is asked for; an answer this long may
/// not be all of them.
pub const PR_LIMIT: &str = "1000";

/// How an error says to take another id.
const TAKE_NEW: &str = "take a new one with `cargo xtask next-id ticket`";

/// The line of a reservation's commit message that names its owner.
const OWNER: &str = "Owner: ";

/// The ref that reserves `id`: `refs/shuyi-crew/ids/ticket/0032`.
pub fn ref_name(id: u32) -> String {
    format!("{REF_PREFIX}{id:04}")
}

/// The id a reservation's ref holds.
pub fn ref_id(name: &str) -> Option<u32> {
    let digits = name.strip_prefix(REF_PREFIX)?;
    parse_id(digits)
}

/// An id written as four digits, `0032`.
pub fn parse_id(digits: &str) -> Option<u32> {
    (digits.len() == 4 && digits.bytes().all(|b| b.is_ascii_digit()))
        .then(|| digits.parse().ok())
        .flatten()
}

/// How a message names `id`: `ticket 0032`.
pub fn label(id: u32) -> String {
    format!("ticket {id:04}")
}

/// The number of a ticket file's name, `0032` of `0032-slug.md`: exactly
/// four digits, a `-`, a slug that isn't empty, and `.md` (lower case, the
/// only files the lint reads). The ticket lint and the guard share this
/// one rule, so a file one of them reads is never skipped by the other,
/// and an id has one spelling: `00032` or a number too long to hold is no
/// ticket, which the lint fails.
pub fn ticket_number(file: &str) -> Option<&str> {
    let (number, slug) = file.strip_suffix(".md")?.split_once('-')?;
    (parse_id(number).is_some() && !slug.is_empty()).then_some(number)
}

/// The id of a ticket file, `tickets/open/0032-slug.md`; `None` for any
/// other path.
pub fn file_id(path: &str) -> Option<u32> {
    let (dir, name) = path.rsplit_once('/')?;
    if !TICKET_DIRS.contains(&dir) {
        return None;
    }
    ticket_number(name)?.parse().ok()
}

/// The ids among `paths`, each with the first path that has it.
pub fn ids<'a>(paths: impl IntoIterator<Item = &'a String>) -> BTreeMap<u32, String> {
    let mut found = BTreeMap::new();
    for path in paths {
        if let Some(id) = file_id(path) {
            found.entry(id).or_insert_with(|| path.clone());
        }
    }
    found
}

/// The first id after every one in `taken` below [`MOVED_FROM`]; `0001`
/// when there is none. A gap is never filled.
pub fn first_after(taken: &BTreeSet<u32>) -> Result<u32, String> {
    let next = taken
        .range(..MOVED_FROM)
        .next_back()
        .map_or(1, |highest| highest + 1);
    if next < MOVED_FROM {
        Ok(next)
    } else {
        Err(format!(
            "no ticket id is left below {MOVED_FROM}, where the tickets moved from Shuyi \
             Engine start"
        ))
    }
}

/// The next `count` ids after `taken`, in increasing order.
pub fn next_ids(taken: &BTreeSet<u32>, count: u32) -> Result<Vec<u32>, String> {
    let mut taken = taken.clone();
    (0..count)
        .map(|_| {
            let next = first_after(&taken)?;
            taken.insert(next);
            Ok(next)
        })
        .collect()
}

/// Whether `owner` has the form `<owner>/<repo>:<branch>`.
pub fn is_owner(owner: &str) -> bool {
    owner.split_once(':').is_some_and(|(repo, branch)| {
        !branch.is_empty()
            && repo
                .split_once('/')
                .is_some_and(|(o, r)| !o.is_empty() && !r.is_empty() && !r.contains('/'))
    })
}

/// Whether two owners (`<owner>/<repo>:<branch>`) name one PR head: the
/// repository without case, as GitHub compares it, the branch exactly.
pub fn same_owner(a: &str, b: &str) -> bool {
    match (a.split_once(':'), b.split_once(':')) {
        (Some((repo_a, branch_a)), Some((repo_b, branch_b))) => {
            repo_a.eq_ignore_ascii_case(repo_b) && branch_a == branch_b
        }
        _ => a == b,
    }
}

/// The owner a reservation's commit message names.
pub fn owner_in(message: &str) -> Option<String> {
    message
        .lines()
        .find_map(|line| line.strip_prefix(OWNER))
        .map(|owner| owner.trim().to_owned())
        .filter(|owner| !owner.is_empty())
}

/// The message of the commit that reserves `name` for `owner`; the commit
/// adds a nonce, so no two are the same commit.
pub fn reservation_message(name: &str, owner: &str) -> String {
    format!("Reserve {name}\n\n{OWNER}{owner}")
}

/// The `<owner>/<repo>` a remote's URL names: the last two segments of
/// its path, never of its host or port. The path of a URL with a scheme
/// (`ssh://git@ssh.github.com:443/o/r.git`) follows its authority; of an
/// scp-like one (`git@github.com:o/r.git`) the first `:`; else it is the
/// whole (a local path).
pub fn repo_of(url: &str) -> String {
    let url = url.trim().trim_end_matches(['/', '\\']);
    let url = url.strip_suffix(".git").unwrap_or(url);
    let path = match url.split_once("://") {
        Some((_, rest)) => rest.split_once('/').map_or("", |(_, path)| path),
        None => match url.split_once(':') {
            // `C:\…` is a Windows drive, not an scp-like host.
            Some((host, path)) if host.len() > 1 && !host.contains(['/', '\\']) => path,
            _ => url,
        },
    };
    let mut parts = path.rsplit(['/', '\\']).filter(|p| !p.is_empty());
    let repo = parts.next().unwrap_or_default();
    let owner = parts.next().unwrap_or_default();
    format!("{owner}/{repo}")
}

/// `text` as one word of a POSIX shell, quoted: a branch's name may hold
/// `$`, `;` or a quote.
pub fn quoted(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// An open PR, as `gh pr list` gives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenPr {
    /// Its number.
    pub number: u64,
    /// Its head: `<owner>/<repo>:<branch>`.
    pub head: String,
    /// The files it changes, as far as `gh` lists them.
    pub paths: Vec<String>,
    /// How many of its changed files `paths` lacks: `gh` lists at most 100.
    pub unlisted: u64,
}

/// The open PRs `gh pr list` gave, and whether that may not be all.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrList {
    /// Each PR given: a conflict among them is known, whatever `cut` says.
    pub prs: Vec<OpenPr>,
    /// Whether `gh` gave as many as its limit, [`PR_LIMIT`]: more may be
    /// open, unseen, so a read without a conflict is not a clean one.
    pub cut: bool,
}

/// A reservation's ref on `origin`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// Its full name.
    pub name: String,
    /// The commit it points at.
    pub commit: String,
}

/// Why a reservation's ref was not created.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotCreated {
    /// It exists: another run took the id first.
    Lost,
    /// The push failed for another reason (no rights, offline): why.
    Refused(String),
}

/// What `next-id` and the guard read from git and `gh`, and what they push.
pub trait Origin {
    /// Fetches `origin`'s `main` into [`MAIN`].
    fn fetch_main(&self) -> Result<(), String>;
    /// The ticket files of a revision of this repository.
    fn tree(&self, rev: &str) -> Result<Vec<String>, String>;
    /// Where `HEAD` left [`MAIN`]: the base of a local run's guard.
    fn merge_base(&self) -> Result<String, String>;
    /// This checkout's ticket files, on disk.
    fn local(&self) -> Result<Vec<String>, String>;
    /// The open PRs of `origin`'s repository.
    fn open_prs(&self) -> Result<PrList, String>;
    /// `origin`'s repository, `<owner>/<repo>`.
    fn repo(&self) -> Result<String, String>;
    /// Every ticket file ever added in `rev`'s history, merges included:
    /// an id once given stays taken after its file is gone (a revert), and
    /// after its reservation was pruned. A shallow clone's history is
    /// fetched in full first; when it can't be, this is an error, never a
    /// shorter list.
    fn history(&self, rev: &str) -> Result<Vec<String>, String>;
    /// Moves `name` from `old`, another run's commit for the same owner, to
    /// a new commit naming `owner`, while it still points at `old`; gives
    /// the new commit. A run that still holds `old` can then no longer
    /// delete the reservation.
    fn replace(&self, name: &str, old: &str, owner: &str) -> Result<String, String>;
    /// The reservations' refs on `origin`.
    fn reserved(&self) -> Result<Vec<Held>, String>;
    /// The owner a reservation's commit names, if it names one.
    fn owner(&self, held: &Held) -> Result<Option<String>, String>;
    /// Creates `name` with an empty lease, at a new commit naming `owner`;
    /// gives that commit.
    fn create(&self, name: &str, owner: &str) -> Result<String, NotCreated>;
    /// Deletes `name` while it still points at `commit`.
    fn delete(&self, name: &str, commit: &str) -> Result<(), String>;
}

/// The checkout at `root`, whose `origin` holds `main` and the refs, and
/// `gh` for the open PRs.
pub struct GitOrigin {
    /// The checkout's root.
    pub root: PathBuf,
    /// The program that lists the open PRs: `gh`, or another name in a
    /// test.
    pub gh: String,
}

impl GitOrigin {
    /// The checkout at `root`, with `gh`.
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            gh: "gh".to_owned(),
        }
    }

    /// The PR head this checkout's branch will open: `origin`'s repository
    /// and the current branch.
    pub fn checkout_owner(&self) -> Result<String, String> {
        let branch = self.branch()?;
        Ok(format!("{}:{branch}", self.origin_repo()?))
    }

    /// The current branch; a detached `HEAD` is an error.
    pub fn branch(&self) -> Result<String, String> {
        // The full name: `--short` may add `heads/` when a tag shares it.
        git::text(&self.root, &["symbolic-ref", "-q", "HEAD"])
            .ok()
            .and_then(|full| full.strip_prefix("refs/heads/").map(str::to_owned))
            .ok_or_else(|| "HEAD is detached; reserve from the branch that opens the PR".to_owned())
    }

    /// `origin`'s repository, `<owner>/<repo>`.
    pub fn origin_repo(&self) -> Result<String, String> {
        git::text(&self.root, &["remote", "get-url", refs::REMOTE]).map(|url| repo_of(&url))
    }
}

impl Origin for GitOrigin {
    fn fetch_main(&self) -> Result<(), String> {
        git::text(
            &self.root,
            &[
                "fetch",
                "--no-tags",
                "-q",
                refs::REMOTE,
                &format!("+refs/heads/main:{MAIN}"),
            ],
        )
        .map(drop)
        .map_err(|e| format!("{e}; `origin/main` may be old"))
    }

    fn tree(&self, rev: &str) -> Result<Vec<String>, String> {
        // `-z`: names as they are, not quoted when they hold non-ASCII bytes.
        let out = git::run(
            &self.root,
            &[
                "ls-tree",
                "-z",
                "-r",
                "--name-only",
                rev,
                "--",
                "tickets/open/",
                "tickets/done/",
            ],
        )?;
        if !out.status.success() {
            return Err(format!("`git ls-tree {rev}` failed: {}", git::reason(&out)));
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .split('\0')
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .collect())
    }

    fn merge_base(&self) -> Result<String, String> {
        git::text(&self.root, &["merge-base", "HEAD", MAIN])
    }

    fn local(&self) -> Result<Vec<String>, String> {
        listed(&self.root)
    }

    fn open_prs(&self) -> Result<PrList, String> {
        // `origin`'s, named: `gh` would otherwise follow `GH_REPO` or its
        // own choice of remote.
        let repo = self.origin_repo()?;
        let out = Command::new(&self.gh)
            .args([
                "pr",
                "list",
                "--repo",
                &repo,
                "--state",
                "open",
                "--limit",
                PR_LIMIT,
                "--json",
                "number,files,changedFiles,headRefName,headRepository,headRepositoryOwner",
            ])
            .current_dir(&self.root)
            .output()
            .map_err(|e| format!("`{}` didn't run: {e}", self.gh))?;
        if !out.status.success() {
            return Err(format!(
                "`{} pr list` failed: {}",
                self.gh,
                String::from_utf8_lossy(&out.stderr).trim()
            ));
        }
        open_prs(&String::from_utf8_lossy(&out.stdout))
    }

    fn repo(&self) -> Result<String, String> {
        self.origin_repo()
    }

    fn history(&self, rev: &str) -> Result<Vec<String>, String> {
        // A plain fetch keeps a shallow clone's boundary: its history would
        // miss ids given before it. `--unshallow` can succeed and leave it
        // shallow when `origin` is shallow too, so it is asked again.
        let shallow = || {
            git::text(&self.root, &["rev-parse", "--is-shallow-repository"])
                .map(|answer| answer == "true")
        };
        if shallow()? {
            git::text(
                &self.root,
                &["fetch", "--no-tags", "-q", "--unshallow", refs::REMOTE],
            )
            .map_err(|e| {
                format!(
                    "this clone is shallow and its history couldn't be fetched ({e}); run \
                     `git fetch --unshallow origin`"
                )
            })?;
            if shallow()? {
                return Err(
                    "this clone is still shallow after `git fetch --unshallow origin`: \
                     `origin`'s own history is cut short, so ids given before it can't be \
                     read; run it from a clone of the whole history"
                        .to_owned(),
                );
            }
        }
        // `--full-history`: every parent of a merge is walked, never only
        // one whose tickets match (a merge that drops a ticket would hide
        // its addition); `--diff-merges=separate`: a file a merge adds
        // counts too, whatever `log.diffMerges` says; `-z`: names as they
        // are, never quoted.
        let out = git::run(
            &self.root,
            &[
                "log",
                "-z",
                "--full-history",
                "--diff-merges=separate",
                "--format=",
                "--name-only",
                "--no-renames",
                "--diff-filter=A",
                rev,
                "--",
                "tickets/open/",
                "tickets/done/",
            ],
        )?;
        if !out.status.success() {
            return Err(format!("`git log {rev}` failed: {}", git::reason(&out)));
        }
        Ok(String::from_utf8_lossy(&out.stdout)
            .split('\0')
            .map(|path| path.trim_matches('\n'))
            .filter(|path| !path.is_empty())
            .map(str::to_owned)
            .collect())
    }

    fn replace(&self, name: &str, old: &str, owner: &str) -> Result<String, String> {
        let commit = refs::commit_with(&self.root, &reservation_message(name, owner))?;
        refs::replace(&self.root, name, old, &commit).map(|()| commit)
    }

    fn reserved(&self) -> Result<Vec<Held>, String> {
        Ok(refs::list(&self.root, &format!("{REF_PREFIX}*"))?
            .into_iter()
            .filter(|(name, _)| ref_id(name).is_some())
            .map(|(name, commit)| Held { name, commit })
            .collect())
    }

    fn owner(&self, held: &Held) -> Result<Option<String>, String> {
        refs::message(&self.root, &held.name, &held.commit)
            .map(|message| owner_in(&message))
            .ok_or_else(|| format!("{}'s commit {} can't be fetched", held.name, held.commit))
    }

    fn create(&self, name: &str, owner: &str) -> Result<String, NotCreated> {
        let commit = refs::commit_with(&self.root, &reservation_message(name, owner))
            .map_err(NotCreated::Refused)?;
        match refs::create(&self.root, name, &commit) {
            Ok(()) => Ok(commit),
            Err(refs::NotCreated::Lost { .. }) => Err(NotCreated::Lost),
            Err(refs::NotCreated::Refused(why)) => Err(NotCreated::Refused(why)),
        }
    }

    fn delete(&self, name: &str, commit: &str) -> Result<(), String> {
        refs::delete(&self.root, name, commit)
    }
}

/// The ticket files of the checkout at `root`, on disk, as repository
/// paths. A folder that doesn't exist holds none; one that can't be listed
/// is an error, never taken for an empty one.
pub fn listed(root: &Path) -> Result<Vec<String>, String> {
    let mut paths = Vec::new();
    for dir in TICKET_DIRS {
        let entries = match std::fs::read_dir(root.join(dir)) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{dir} can't be listed: {e}")),
        };
        for entry in entries {
            let entry = entry.map_err(|e| format!("{dir} can't be listed: {e}"))?;
            paths.push(format!("{dir}/{}", entry.file_name().to_string_lossy()));
        }
    }
    paths.sort();
    Ok(paths)
}

/// The PRs in `gh pr list --json number,files,changedFiles,headRefName,
/// headRepository,headRepositoryOwner`'s answer.
pub fn open_prs(json: &str) -> Result<PrList, String> {
    let prs: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("`gh pr list` answered no JSON: {e}"))?;
    let Some(prs) = prs.as_array() else {
        return Err("`gh pr list` answered no list".to_owned());
    };
    // As many as asked for: more may be open, unseen. The ones given are
    // kept, so a conflict among them still counts.
    let cut = PR_LIMIT
        .parse()
        .is_ok_and(|limit: usize| prs.len() >= limit);
    let text = |pr: &serde_json::Value, path: &[&str]| -> String {
        path.iter()
            .try_fold(pr, |value, key| value.get(key))
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default()
            .to_owned()
    };
    let prs = prs
        .iter()
        .map(|pr| {
            let paths: Vec<String> = pr
                .get("files")
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
                .filter_map(|file| file.get("path")?.as_str())
                .map(str::to_owned)
                .collect();
            let listed = u64::try_from(paths.len()).unwrap_or(u64::MAX);
            OpenPr {
                number: pr
                    .get("number")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0),
                head: format!(
                    "{}/{}:{}",
                    text(pr, &["headRepositoryOwner", "login"]),
                    text(pr, &["headRepository", "name"]),
                    text(pr, &["headRefName"])
                ),
                unlisted: pr
                    .get("changedFiles")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(0)
                    .saturating_sub(listed),
                paths,
            }
        })
        .collect();
    Ok(PrList { prs, cut })
}

/// A warning for each PR whose files `gh` didn't all list, and for a list
/// cut at its limit: an id there is not seen.
fn unlisted(list: &PrList) -> Vec<String> {
    let mut warnings: Vec<String> = list
        .prs
        .iter()
        .filter(|pr| pr.unlisted > 0)
        .map(|pr| {
            format!(
                "open PR #{} changes {} files `gh pr list` didn't list; an id among them is \
                 not seen, so check its tickets by hand",
                pr.number, pr.unlisted
            )
        })
        .collect();
    if list.cut {
        warnings.push(format!(
            "`gh pr list` gave {} open PRs, its limit of {PR_LIMIT}: more may be open, and an \
             id one of them holds is not seen",
            list.prs.len()
        ));
    }
    warnings
}

/// What a run gave: the lines to print, its warnings and its errors.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Outcome {
    /// What goes to standard output: an id a line, or what `reserve` did.
    pub lines: Vec<String>,
    /// Each warning, for standard error.
    pub warnings: Vec<String>,
    /// Each error: the run fails.
    pub errors: Vec<String>,
}

/// `next-id ticket [--count <n>] [--dry-run]`: the next `count` ids,
/// reserved for `owner` (this branch's PR to come) unless `dry_run`.
/// `owner` is an error when this checkout can't name one (a detached
/// `HEAD`): the ids are then printed, not reserved.
pub fn next(
    origin: &dyn Origin,
    count: u32,
    dry_run: bool,
    owner: Result<String, String>,
) -> Outcome {
    let mut out = Outcome::default();
    let held = match origin.reserved() {
        Ok(held) => held,
        Err(e) => {
            out.warnings.push(format!(
                "the reservations were not read ({e}), so an id another branch reserved may be \
                 printed"
            ));
            Vec::new()
        }
    };
    if let Err(e) = origin.fetch_main() {
        out.warnings.push(e);
    }
    let mut paths = Vec::new();
    match origin.tree(MAIN) {
        Ok(found) => paths.extend(found),
        Err(e) => out.warnings.push(format!(
            "origin/main was not read: {e}; run `git fetch origin`"
        )),
    }
    match origin.local() {
        Ok(found) => paths.extend(found),
        Err(e) => out
            .warnings
            .push(format!("this checkout was not read: {e}")),
    }
    match origin.open_prs() {
        Ok(list) => {
            out.warnings.extend(unlisted(&list));
            paths.extend(list.prs.into_iter().flat_map(|pr| pr.paths));
        }
        Err(e) => out.warnings.push(format!(
            "the open PRs were not read ({e}): an id an open PR has taken may be printed; \
             check them by hand (`{}`)",
            by_hand(origin)
        )),
    }
    match origin.history(MAIN) {
        Ok(found) => paths.extend(found),
        Err(e) => {
            out.errors.push(format!(
                "origin/main's history was not read ({e}), so an id given before and since \
                 removed could be given again"
            ));
            return out;
        }
    }
    let mut taken: BTreeSet<u32> = ids(&paths).into_keys().collect();
    taken.extend(held.iter().filter_map(|h| ref_id(&h.name)));
    let planned = match next_ids(&taken, count) {
        Ok(planned) => planned,
        Err(e) => {
            out.errors.push(e);
            return out;
        }
    };
    let owner = match owner {
        Ok(_) if dry_run => {
            out.lines = planned.iter().map(|id| format!("{id:04}")).collect();
            return out;
        }
        Ok(owner) => owner,
        Err(why) => {
            out.lines = planned.iter().map(|id| format!("{id:04}")).collect();
            out.warnings.push(format!("not reserved: {why}"));
            return out;
        }
    };
    for done in 0..count {
        match reserve_next(origin, &owner, &mut taken, &mut out.warnings) {
            Ok(id) => out.lines.push(format!("{id:04}")),
            Err(Stop::Refused(why)) => {
                let rest = match next_ids(&taken, count - done) {
                    Ok(rest) => rest,
                    Err(e) => {
                        out.errors.push(e);
                        break;
                    }
                };
                let rest: Vec<String> = rest.iter().map(|id| format!("{id:04}")).collect();
                out.warnings.push(format!(
                    "not reserved: {why} ({}); the ticket lint fails a PR that adds an \
                     unreserved id until `cargo xtask next-id reserve ticket NNNN` succeeds",
                    rest.join(", ")
                ));
                out.lines.extend(rest);
                break;
            }
            Err(Stop::Failed(e)) => {
                out.errors.push(e);
                break;
            }
        }
    }
    prune(origin, &held);
    out
}

/// Why reserving stopped.
enum Stop {
    /// A push failed for a reason other than a lost race.
    Refused(String),
    /// Too many lost races, or no id is left.
    Failed(String),
}

/// Reserves the first id after `taken`, taking the next on a lost race;
/// each id tried joins `taken`.
fn reserve_next(
    origin: &dyn Origin,
    owner: &str,
    taken: &mut BTreeSet<u32>,
    warnings: &mut Vec<String>,
) -> Result<u32, Stop> {
    let mut lost = Vec::new();
    loop {
        let id = first_after(taken).map_err(Stop::Failed)?;
        taken.insert(id);
        let name = ref_name(id);
        match origin.create(&name, owner) {
            Ok(commit) => match recheck(origin, id, owner) {
                Recheck::Clear => return Ok(id),
                Recheck::Unchecked(why) => {
                    warnings.push(format!("{name} is kept, but {why}"));
                    return Ok(id);
                }
                Recheck::Held(holder) => {
                    warnings.extend(let_go(origin, &name, &commit));
                    lost.push(format!("{name} ({holder})"));
                }
            },
            Err(NotCreated::Lost) => lost.push(format!("{name} (reserved by another run)")),
            Err(NotCreated::Refused(why)) => {
                // Printed unreserved: it stays the next id.
                taken.remove(&id);
                return Err(Stop::Refused(why));
            }
        }
        if lost.len() > RETRIES {
            return Err(Stop::Failed(format!(
                "lost {} ids in a row: {}; run it again",
                lost.len(),
                lost.join(", ")
            )));
        }
    }
}

/// What the re-check of a won ref found.
#[derive(Debug, PartialEq, Eq)]
enum Recheck {
    /// No one else holds the id.
    Clear,
    /// Another holds it: who.
    Held(String),
    /// It couldn't be checked again: why. The first read found it free.
    Unchecked(String),
}

/// Who holds `id` besides `owner`'s PR, read anew after its ref was won:
/// an open PR's file, else a file of `origin/main` fetched again. The PRs
/// come first: a PR that merges between the two reads is open at the
/// first or on `main` at the second. A read that fails is never taken for
/// a clear one.
fn recheck(origin: &dyn Origin, id: u32, owner: &str) -> Recheck {
    let mut unread = Vec::new();
    match origin.open_prs() {
        Ok(list) => {
            let others = || list.prs.iter().filter(|pr| !same_owner(&pr.head, owner));
            if let Some(pr) = others().find(|pr| ids(&pr.paths).contains_key(&id)) {
                return Recheck::Held(format!("in open PR #{}", pr.number));
            }
            let cut: Vec<String> = others()
                .filter(|pr| pr.unlisted > 0)
                .map(|pr| format!("#{}", pr.number))
                .collect();
            if !cut.is_empty() {
                unread.push(format!(
                    "open PR {} changes more files than `gh` lists",
                    cut.join(", ")
                ));
            }
            if list.cut {
                unread.push(format!(
                    "`gh pr list` gave its limit of {PR_LIMIT} open PRs, so more may be open"
                ));
            }
        }
        Err(e) => unread.push(format!("the open PRs were not read again ({e})")),
    }
    match origin.fetch_main().and_then(|()| origin.tree(MAIN)) {
        Ok(main) => {
            if let Some(path) = ids(&main).get(&id) {
                return Recheck::Held(format!("on origin/main, {path}"));
            }
        }
        Err(e) => unread.push(format!("origin/main was not read again ({e})")),
    }
    // Its history too: a ticket that merged and was reverted since the
    // first read gave the id, which is never given again.
    match origin.history(MAIN) {
        Ok(history) => {
            if let Some(path) = ids(&history).get(&id) {
                return Recheck::Held(format!(
                    "given before ({path}, in origin/main's history), and an id is never reused"
                ));
            }
        }
        Err(e) => unread.push(format!("origin/main's history was not read again ({e})")),
    }
    if unread.is_empty() {
        Recheck::Clear
    } else {
        Recheck::Unchecked(format!(
            "{}; check the id is free, or delete the ref",
            unread.join("; ")
        ))
    }
}

/// Deletes `name`, won at `commit` for an id another holds, or says how
/// to: a ref left behind is never pruned when its id never reaches `main`.
fn let_go(origin: &dyn Origin, name: &str, commit: &str) -> Option<String> {
    origin.delete(name, commit).err().map(|e| {
        format!(
            "{e}: read it again (`git ls-remote origin {name}`); if it still points at \
             {commit}, it is this branch's, and `git push --force-with-lease={name}:{commit} \
             origin :{name}` deletes it"
        )
    })
}

/// Deletes the refs of `held` whose id is on `origin/main`, each leased on
/// the commit it was listed at. Another run pruning the same ref, or no
/// rights, only leaves it for a later run. Gives the refs deleted.
pub fn prune(origin: &dyn Origin, held: &[Held]) -> Vec<String> {
    let Ok(main) = origin.tree(MAIN) else {
        return Vec::new();
    };
    let on_main = ids(&main);
    held.iter()
        .filter(|h| ref_id(&h.name).is_some_and(|id| on_main.contains_key(&id)))
        .filter(|h| origin.delete(&h.name, &h.commit).is_ok())
        .map(|h| h.name.clone())
        .collect()
}

/// `next-id reserve ticket NNNN [--for <owner>]`: reserves `id` for
/// `owner`, or fails naming who holds it: `origin/main`, another open PR,
/// or a ref naming another owner. `owner`'s own PR and this checkout's
/// files hold nothing.
pub fn reserve(origin: &dyn Origin, id: u32, owner: &str) -> Outcome {
    let mut out = Outcome::default();
    match reserve_inner(origin, id, owner, &mut out.warnings) {
        Ok(said) => out.lines.push(said),
        Err(e) => out.errors.push(e),
    }
    out
}

/// Why `id` can't be reserved for `owner` before any ref is read: outside
/// the ids `next-id` gives, on `origin/main`, in its history, or in
/// another open PR.
fn held_elsewhere(
    origin: &dyn Origin,
    id: u32,
    owner: &str,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    let label = label(id);
    let take_new = TAKE_NEW;
    if id == 0 || id >= MOVED_FROM {
        return Err(format!(
            "{label} isn't an id `next-id` gives: ids run from 0001 to {}; the 37xx tickets \
             moved from Shuyi Engine are never extended",
            MOVED_FROM - 1
        ));
    }
    origin.fetch_main()?;
    let main = origin.tree(MAIN)?;
    if let Some(path) = ids(&main).get(&id) {
        return Err(format!("{label} is on origin/main ({path}); {take_new}"));
    }
    if let Some(path) = ids(&origin.history(MAIN)?).get(&id) {
        return Err(format!(
            "{label} was given before ({path}, in origin/main's history), and an id is never \
             reused; {take_new}"
        ));
    }
    match origin.open_prs() {
        Ok(list) => {
            warnings.extend(unlisted(&list));
            if let Some((pr, path)) = list
                .prs
                .iter()
                .filter(|pr| !same_owner(&pr.head, owner))
                .find_map(|pr| Some((pr, ids(&pr.paths).remove(&id)?)))
            {
                return Err(format!(
                    "{label} is in open PR #{} ({path}, from {}); {take_new}",
                    pr.number, pr.head
                ));
            }
        }
        Err(e) => warnings.push(format!(
            "the open PRs were not read ({e}); check them by hand (`{}`)",
            by_hand(origin)
        )),
    }
    Ok(())
}

fn reserve_inner(
    origin: &dyn Origin,
    id: u32,
    owner: &str,
    warnings: &mut Vec<String>,
) -> Result<String, String> {
    let label = label(id);
    let name = ref_name(id);
    let take_new = TAKE_NEW;
    held_elsewhere(origin, id, owner, warnings)?;
    let held = origin.reserved()?;
    // An existing ref: this owner's already, or another's.
    let existing = |held: &[Held]| -> Option<Result<Held, String>> {
        let found = held.iter().find(|h| h.name == name)?;
        Some(match origin.owner(found) {
            Ok(Some(other)) if same_owner(&other, owner) => Ok(found.clone()),
            Ok(Some(other)) => Err(format!(
                "{label} is reserved for {other} ({name}): it is another PR's id; {take_new}"
            )),
            Ok(None) => Err(format!(
                "{label} is reserved by {name}, which names no owner"
            )),
            Err(e) => Err(format!(
                "{label} is reserved by {name}, whose owner can't be read: {e}"
            )),
        })
    };
    // Already this owner's: the ref moves to this run's own commit, so the
    // run that made it can no longer let it go on an older reading, and is
    // then checked again, as a new ref would be, since a PR may have merged
    // or opened with the id after the reads above.
    let confirm = |found: Held, warnings: &mut Vec<String>| {
        // Taken over first, then checked: a holder that shows up after the
        // take-over is seen, and one the earlier run saw first finds its
        // lease refused only after this run checks again.
        let commit = origin
            .replace(&name, &found.commit, owner)
            .map_err(|e| format!("{name} changed while it was confirmed ({e}); run it again"))?;
        match recheck(origin, id, owner) {
            Recheck::Clear => Ok(format!("{name} is already reserved for {owner}; confirmed")),
            Recheck::Unchecked(why) => {
                warnings.push(format!("{name} is kept, but {why}"));
                Ok(format!(
                    "{name} is already reserved for {owner}; {UNVERIFIED}"
                ))
            }
            Recheck::Held(holder) => {
                // The ref is this run's commit now: let go, as a new one is.
                let left = let_go(origin, &name, &commit)
                    .map_or_else(String::new, |left| format!("; {left}"));
                Err(format!(
                    "{label} is {holder}, though {name} was reserved for {owner}; \
                     {take_new}{left}"
                ))
            }
        }
    };
    let said = if let Some(answer) = existing(&held) {
        confirm(answer?, warnings)?
    } else {
        match origin.create(&name, owner) {
            Ok(commit) => match recheck(origin, id, owner) {
                Recheck::Clear => format!("reserved {name} for {owner}"),
                Recheck::Unchecked(why) => {
                    warnings.push(format!("{name} is kept, but {why}"));
                    format!("reserved {name} for {owner}; {UNVERIFIED}")
                }
                Recheck::Held(holder) => {
                    let left = let_go(origin, &name, &commit)
                        .map_or_else(String::new, |left| format!("; {left}"));
                    return Err(format!("{label} is {holder}; {take_new}{left}"));
                }
            },
            // Another run won the race: for this owner too, it is checked
            // again.
            Err(NotCreated::Lost) => match existing(&origin.reserved()?) {
                Some(answer) => confirm(answer?, warnings)?,
                None => return Err(format!("{name} changed while it was created; run it again")),
            },
            Err(NotCreated::Refused(why)) => return Err(format!("not reserved: {why}")),
        }
    };
    prune(origin, &held);
    Ok(said)
}

/// An in-memory [`Origin`], for the tests: `main`, the checkout, the open
/// PRs and the refs are fields; a fetch after the first one lands
/// `later_main` on `main`, as a PR that merges meanwhile would.
#[derive(Debug, Default)]
pub struct FakeOrigin {
    /// `origin/main`'s ticket files.
    pub main: RefCell<Vec<String>>,
    /// Files that reach `main` from the second fetch on.
    pub later_main: Vec<String>,
    /// Ticket files once added on `main`, since removed.
    pub history: Vec<String>,
    /// Ticket files that enter `main`'s history from the second fetch on,
    /// as a ticket merged and reverted meanwhile would.
    pub later_history: Vec<String>,
    /// Names another run creates first for this same owner, each the moment
    /// it is pushed.
    pub own_races: RefCell<BTreeSet<String>>,
    /// The base revisions' ticket files, by name; [`MAIN`] reads `main`.
    pub revs: BTreeMap<String, Vec<String>>,
    /// The checkout's ticket files.
    pub local: Vec<String>,
    /// The open PRs, or why `gh` failed.
    pub prs: Option<Result<Vec<OpenPr>, String>>,
    /// Whether `gh` gave as many PRs as its limit: more may be open.
    pub prs_cut: bool,
    /// The refs: name to (commit, owner).
    pub refs: RefCell<BTreeMap<String, (String, Option<String>)>>,
    /// Names another run creates first, each the moment it is pushed.
    pub races: RefCell<BTreeSet<String>>,
    /// Why every push is refused, if it is.
    pub refuse: Option<String>,
    /// Why the refs can't be read, if they can't.
    pub unreadable: Option<String>,
    /// How many fetches ran.
    pub fetches: Cell<u32>,
}

impl FakeOrigin {
    /// The reservation of `name` for `owner`, made by another run.
    #[must_use]
    pub fn with_ref(self, name: &str, owner: Option<&str>) -> Self {
        let commit = format!("c{}", self.refs.borrow().len());
        self.refs
            .borrow_mut()
            .insert(name.to_owned(), (commit, owner.map(str::to_owned)));
        self
    }

    /// The owner each ref names, by name.
    pub fn owners(&self) -> BTreeMap<String, Option<String>> {
        self.refs
            .borrow()
            .iter()
            .map(|(name, (_, owner))| (name.clone(), owner.clone()))
            .collect()
    }
}

impl Origin for FakeOrigin {
    fn fetch_main(&self) -> Result<(), String> {
        self.fetches.set(self.fetches.get() + 1);
        if self.fetches.get() >= 2 {
            let mut main = self.main.borrow_mut();
            for path in &self.later_main {
                if !main.contains(path) {
                    main.push(path.clone());
                }
            }
        }
        Ok(())
    }

    fn tree(&self, rev: &str) -> Result<Vec<String>, String> {
        if rev == MAIN {
            return Ok(self.main.borrow().clone());
        }
        self.revs
            .get(rev)
            .cloned()
            .ok_or_else(|| format!("no revision {rev}"))
    }

    fn merge_base(&self) -> Result<String, String> {
        Ok(MAIN.to_owned())
    }

    fn local(&self) -> Result<Vec<String>, String> {
        Ok(self.local.clone())
    }

    fn open_prs(&self) -> Result<PrList, String> {
        let prs = self.prs.clone().unwrap_or_else(|| Ok(Vec::new()))?;
        Ok(PrList {
            prs,
            cut: self.prs_cut,
        })
    }

    fn repo(&self) -> Result<String, String> {
        Err("no remote".to_owned())
    }

    fn history(&self, _rev: &str) -> Result<Vec<String>, String> {
        let mut found = self.main.borrow().clone();
        found.extend(self.history.iter().cloned());
        if self.fetches.get() >= 2 {
            found.extend(self.later_history.iter().cloned());
        }
        Ok(found)
    }

    fn replace(&self, name: &str, old: &str, owner: &str) -> Result<String, String> {
        let mut refs = self.refs.borrow_mut();
        match refs.get(name) {
            Some((found, _)) if found == old => {
                let commit = format!("{old}+");
                refs.insert(name.to_owned(), (commit.clone(), Some(owner.to_owned())));
                Ok(commit)
            }
            _ => Err(format!("{name} no longer points at {old}")),
        }
    }

    fn reserved(&self) -> Result<Vec<Held>, String> {
        if let Some(why) = &self.unreadable {
            return Err(why.clone());
        }
        Ok(self
            .refs
            .borrow()
            .iter()
            .map(|(name, (commit, _))| Held {
                name: name.clone(),
                commit: commit.clone(),
            })
            .collect())
    }

    fn owner(&self, held: &Held) -> Result<Option<String>, String> {
        self.refs
            .borrow()
            .get(&held.name)
            .map(|(_, owner)| owner.clone())
            .ok_or_else(|| format!("{} is gone", held.name))
    }

    fn create(&self, name: &str, owner: &str) -> Result<String, NotCreated> {
        if let Some(why) = &self.refuse {
            return Err(NotCreated::Refused(why.clone()));
        }
        let mut refs = self.refs.borrow_mut();
        if self.races.borrow_mut().remove(name) {
            refs.insert(
                name.to_owned(),
                ("race".to_owned(), Some("other/repo:racer".to_owned())),
            );
        }
        if self.own_races.borrow_mut().remove(name) {
            refs.insert(
                name.to_owned(),
                ("own-race".to_owned(), Some(owner.to_owned())),
            );
        }
        if refs.contains_key(name) {
            return Err(NotCreated::Lost);
        }
        let mut commit = String::new();
        let _ = write!(commit, "new{}", refs.len());
        refs.insert(name.to_owned(), (commit.clone(), Some(owner.to_owned())));
        Ok(commit)
    }

    fn delete(&self, name: &str, commit: &str) -> Result<(), String> {
        let mut refs = self.refs.borrow_mut();
        match refs.get(name) {
            Some((found, _)) if found == commit => {
                refs.remove(name);
                Ok(())
            }
            _ => Err(format!(
                "{name} was not deleted: it no longer points at {commit}"
            )),
        }
    }
}
