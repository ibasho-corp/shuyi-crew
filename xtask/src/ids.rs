//! `cargo xtask next-id`: this repository's ticket ids, given and reserved
//! by Shuyi Crew's own allocator ([`shuyi_crew::ids`], ticket 0034; ticket
//! 0032 built it here first). What is this repository's alone is here:
//!
//! - its one kind, `ticket`: four digits, from 0001 and below 3700, since
//!   the tickets moved from Shuyi Engine keep their 37xx numbers and are
//!   never extended ([`kind`]);
//! - which paths are ticket ids: `tickets/open/NNNN-slug.md` and
//!   `tickets/done/NNNN-slug.md` ([`file_id`]), the one rule the ticket
//!   lint reads too;
//! - its open changes, its pull requests as `gh pr list` lists them
//!   ([`GhOpen`]);
//! - its commands' names in messages, `cargo xtask next-id` ([`says`]).
//!
//! The reservations are `refs/shuyi-crew/ids/ticket/NNNN` on `origin`, as
//! before.

use std::path::{Path, PathBuf};
use std::process::Command;

use shuyi_crew::git;
pub use shuyi_crew::ids::{
    ByPath, FakeOrigin, Found, GitOrigin, Held, Ids, Kind, MAIN, NotCreated, Of, Open, OpenChange,
    OpenList, Origin, Outcome, Says, is_owner, owner_in, quoted, repo_of, reservation_message,
    same_owner,
};

/// The folders whose file names hold ticket ids.
pub const TICKET_DIRS: [&str; 2] = ["tickets/open", "tickets/done"];
/// The first id of the tickets moved from Shuyi Engine: ids from here on
/// are never given.
pub const MOVED_FROM: u32 = 3700;
/// The most open PRs `gh pr list` is asked for; an answer this long may
/// not be all of them.
pub const PR_LIMIT: &str = "1000";

/// This repository's one kind of id: `ticket`, four digits, 0001 to 3699.
pub fn kind() -> Kind {
    Kind::new("ticket", 4, 1, Some(MOVED_FROM))
}

/// How messages name this repository's commands.
pub fn says() -> Says {
    Says {
        new: "cargo xtask next-id".to_owned(),
        reserve: "cargo xtask next-id reserve".to_owned(),
    }
}

/// The ref that reserves `id`: `refs/shuyi-crew/ids/ticket/0032`.
pub fn ref_name(id: u32) -> String {
    kind().ref_name(id)
}

/// An id written as four digits, `0032`.
pub fn parse_id(digits: &str) -> Option<u32> {
    kind().parse(digits)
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

/// A function saying of a path the kind and number of its id, if any.
pub type IdOfPath = fn(&str) -> Option<(String, u32)>;

/// Which paths are ticket ids: [`file_id`], as the allocator asks.
pub fn ticket_of() -> ByPath<IdOfPath> {
    ByPath(|path| file_id(path).map(|id| ("ticket".to_owned(), id)))
}

/// The checkout at `root`, its open PRs read with `gh`.
pub fn origin(root: &Path) -> Result<GitOrigin, String> {
    origin_with(root, "gh")
}

/// The checkout at `root`, its open PRs read with the program `gh` (a
/// name that doesn't exist, in a test).
pub fn origin_with(root: &Path, gh: &str) -> Result<GitOrigin, String> {
    // The checkout is its ticket folders on disk, as the ticket lint reads
    // them: a ticket git ignores is still one.
    let mut origin = GitOrigin::new(
        root,
        "main",
        Box::new(ticket_of()),
        Some(Box::new(GhOpen {
            root: root.to_path_buf(),
            gh: gh.to_owned(),
        })),
    )?;
    origin.listing = Some(listed);
    Ok(origin)
}

/// `next-id ticket [--count <n>] [--dry-run]`: the crate's [`Ids::next`].
pub fn next(
    origin: &dyn Origin,
    count: u32,
    dry_run: bool,
    owner: Result<String, String>,
) -> Outcome {
    let kinds = [kind()];
    Ids::new(origin, &kinds, says()).next(&kinds[0], count, dry_run, owner)
}

/// `next-id reserve ticket NNNN [--for <owner>]`: the crate's
/// [`Ids::reserve`].
pub fn reserve(origin: &dyn Origin, id: u32, owner: &str) -> Outcome {
    let kinds = [kind()];
    Ids::new(origin, &kinds, says()).reserve(&kinds[0], id, owner)
}

/// This repository's open PRs, as `gh pr list` lists them.
pub struct GhOpen {
    /// The checkout's root.
    pub root: PathBuf,
    /// The program: `gh`, or another name in a test.
    pub gh: String,
}

impl GhOpen {
    fn repo(&self) -> Result<String, String> {
        git::text(&self.root, &["remote", "get-url", "origin"]).map(|url| repo_of(&url))
    }
}

impl Open for GhOpen {
    fn open(&self) -> Result<OpenList, String> {
        // `origin`'s, named: `gh` would otherwise follow `GH_REPO` or its
        // own choice of remote.
        let repo = self.repo()?;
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

    fn by_hand(&self) -> String {
        match self.repo() {
            Ok(repo) => format!("gh pr list --repo {repo} --state open --limit {PR_LIMIT}"),
            Err(_) => format!("gh pr list --state open --limit {PR_LIMIT}"),
        }
    }
}

/// The PRs in `gh pr list --json number,files,changedFiles,headRefName,
/// headRepository,headRepositoryOwner`'s answer: each named `open PR #N`,
/// complete when `gh` listed all its files (it lists at most 100), and the
/// list whole when it is shorter than [`PR_LIMIT`].
pub fn open_prs(json: &str) -> Result<OpenList, String> {
    let prs: serde_json::Value =
        serde_json::from_str(json).map_err(|e| format!("`gh pr list` answered no JSON: {e}"))?;
    let Some(prs) = prs.as_array() else {
        return Err("`gh pr list` answered no list".to_owned());
    };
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
    let changes = prs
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
            let changed = pr
                .get("changedFiles")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            let number = pr
                .get("number")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            OpenChange {
                head: format!(
                    "{}/{}:{}",
                    text(pr, &["headRepositoryOwner", "login"]),
                    text(pr, &["headRepository", "name"]),
                    text(pr, &["headRefName"])
                ),
                name: Some(format!("open PR #{number}")),
                paths,
                complete: changed <= listed,
            }
        })
        .collect();
    Ok(OpenList {
        changes,
        complete: !cut,
    })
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
