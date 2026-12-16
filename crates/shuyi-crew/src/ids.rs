//! A project's new ids, reserved before they are used (ticket 0034, after
//! this repository's ticket 0032 and Shuyi Engine's engine#2052 and
//! engine#3564): `shuyi-crew id new`, `id reserve` and `id check`, and
//! `land`'s guard ([`docs/ids.md`]).
//!
//! Two sessions that each take "one past the highest" from their own
//! checkout take the same id (this repository's 0011, PRs #15 and #16). So
//! [`Ids::next`] reads every place an id may already be:
//!
//! - `main`'s tree and its whole history (every path ever added, merges
//!   included; a shallow clone is fetched in full, or it is an error), so
//!   an id once given is never given again, even after its file is gone;
//! - the checkout;
//! - the open changes' paths, from the project's `ids.open` command;
//! - the reservations, `refs/shuyi-crew/ids/<kind>/<number>`.
//!
//! Which of those paths are ids is the project's to say: its `ids.of`
//! command gets them on its standard input and names the ids among them
//! ([`Of`]). Shuyi Crew reads no file's name or contents itself
//! (`AGENTS.md`, rule 4).
//!
//! The next id is one past the highest within the kind's range (`from` up
//! to `below`); ids outside it are taken, and never raise it. A gap is
//! never filled: an id once given may be linked from somewhere.
//!
//! It is then reserved: its ref is created with an empty lease, at a commit
//! made for it that names its owner, the change to come
//! (`<owner>/<repo>:<branch>`). A lost race takes the next id. A won ref is
//! checked again (the open changes, `main` fetched anew and its history),
//! and let go when another holds the id. A result the re-check couldn't
//! verify says `NOT VERIFIED`. Each reserving run prunes the kind's refs
//! whose id is on `main`.
//!
//! The guard, [`Ids::check`], fails a change that adds an id not reserved
//! for its head, reserved for another head, the base's under another file,
//! or given before in the base's history. Ids are compared, not paths, so
//! a move or a rename keeps its id.
//!
//! The refs live on `origin`; in a clone with no remote (one clone, many
//! worktrees), they are local refs, which every worktree shares, and
//! `main` is the local branch. What is read from git and the project, and
//! what is written, goes through [`Origin`]: [`GitOrigin`] in a run,
//! [`FakeOrigin`] in the tests.
//!
//! [`docs/ids.md`]: https://github.com/ibasho-corp/shuyi-crew/blob/main/docs/ids.md

use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::{git, refs};

/// Where the reservations' refs live: `refs/shuyi-crew/ids/<kind>/<number>`.
pub const PREFIX: &str = "refs/shuyi-crew/ids/";
/// How many lost races in a row are retried with the next id.
pub const RETRIES: usize = 5;
/// The most ids one `--count` takes.
pub const MAX_COUNT: u32 = 9;
/// The repository a clone with no remote names its owners with: its
/// worktrees share its refs, so their branches tell them apart.
pub const LOCAL_REPO: &str = "local/clone";
/// `origin`'s `main`, as [`FakeOrigin`] has it.
pub const MAIN: &str = "refs/remotes/origin/main";

/// The line of a reservation's commit message that names its owner.
const OWNER: &str = "Owner: ";

/// What a reservation adds when its re-check couldn't read everything: the
/// ref is made, but no one has seen that the id is free.
const UNVERIFIED: &str = "NOT VERIFIED: the re-check couldn't read everything (the warning says what); check \
     the id is free before using it";

/// A kind of id a project numbers: tickets, ADRs, migrations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kind {
    /// Its name, the ref's folder: `ticket`.
    pub name: String,
    /// The digits it is written with, `4` for `0032`: 1 to 9.
    pub digits: u32,
    /// The first id it gives.
    pub from: u32,
    /// The first id past those it gives, if it stops before what `digits`
    /// can write. Ids from here on are read, never given.
    pub below: Option<u32>,
}

impl Kind {
    /// The kind `name`.
    pub fn new(name: &str, digits: u32, from: u32, below: Option<u32>) -> Self {
        Self {
            name: name.to_owned(),
            digits,
            from,
            below,
        }
    }

    /// One past the last id it gives: `below`, or the first number its
    /// digits can't write.
    pub fn end(&self) -> u64 {
        let written = 10_u64.saturating_pow(self.digits);
        self.below
            .map_or(written, |below| u64::from(below).min(written))
    }

    /// Whether `number` is one it gives.
    pub fn gives(&self, number: u32) -> bool {
        number >= self.from && u64::from(number) < self.end()
    }

    /// `number` as it is written: `0032`.
    pub fn written(&self, number: u32) -> String {
        format!("{number:0width$}", width = self.digits as usize)
    }

    /// How a message names `number`: `ticket 0032`.
    pub fn label(&self, number: u32) -> String {
        format!("{} {}", self.name, self.written(number))
    }

    /// The folder its refs are in: `refs/shuyi-crew/ids/ticket/`.
    pub fn prefix(&self) -> String {
        format!("{PREFIX}{}/", self.name)
    }

    /// The ref that reserves `number`: `refs/shuyi-crew/ids/ticket/0032`.
    pub fn ref_name(&self, number: u32) -> String {
        format!("{}{}", self.prefix(), self.written(number))
    }

    /// The number a ref of this kind reserves, in whatever digits it is
    /// written: a ref made while the kind had other digits still holds its
    /// number, never a second claim beside it.
    pub fn ref_number(&self, name: &str) -> Option<u32> {
        let digits = name.strip_prefix(&self.prefix())?;
        ((1..=9).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit()))
            .then(|| digits.parse().ok())
            .flatten()
    }

    /// A number written with exactly its digits: `0032`, never `32` or
    /// `00032`, so an id has one spelling.
    pub fn parse(&self, digits: &str) -> Option<u32> {
        (digits.len() == self.digits as usize && digits.bytes().all(|b| b.is_ascii_digit()))
            .then(|| digits.parse().ok())
            .flatten()
    }

    /// Its range, for a message: `0001 to 3699`.
    pub fn range(&self) -> String {
        let last = u32::try_from(self.end().saturating_sub(1)).unwrap_or(u32::MAX);
        format!("{} to {}", self.written(self.from), self.written(last))
    }

    /// The first id after every one in `taken` within its range; `from`
    /// when there is none. A gap is never filled; ids outside the range
    /// never raise it.
    pub fn first_after(&self, taken: &BTreeSet<u32>) -> Result<u32, String> {
        let end = self.end();
        let next = taken
            .range(self.from..)
            .rev()
            .find(|n| u64::from(**n) < end)
            .map_or(u64::from(self.from), |highest| u64::from(*highest) + 1);
        match u32::try_from(next) {
            Ok(next) if u64::from(next) < end => Ok(next),
            _ => Err(format!(
                "no {} id is left: they run {}",
                self.name,
                self.range()
            )),
        }
    }

    /// The next `count` ids after `taken`, in increasing order.
    pub fn next_ids(&self, taken: &BTreeSet<u32>, count: u32) -> Result<Vec<u32>, String> {
        let mut taken = taken.clone();
        (0..count)
            .map(|_| {
                let next = self.first_after(&taken)?;
                taken.insert(next);
                Ok(next)
            })
            .collect()
    }
}

/// Whether `name` can be a kind's name: letters, digits, `_` and `-`, so
/// it is one folder of a ref and one word of a shell.
pub fn is_kind_name(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-'))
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

/// Whether two owners (`<owner>/<repo>:<branch>`) name one head: the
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

/// An id a path is, as the project's `ids.of` says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Its kind's name.
    pub kind: String,
    /// Its number.
    pub number: u32,
    /// The path.
    pub path: String,
}

/// Which paths are ids: the project's answer, never Shuyi Crew's guess.
pub trait Of {
    /// The ids among `paths`; a path that is none is left out.
    fn of(&self, paths: &[String]) -> Result<Vec<Found>, String>;
}

/// An [`Of`] that asks a function about each path, for a project that
/// links Shuyi Crew's library (this repository's `xtask`) and for tests.
pub struct ByPath<F>(pub F);

impl<F: Fn(&str) -> Option<(String, u32)>> Of for ByPath<F> {
    fn of(&self, paths: &[String]) -> Result<Vec<Found>, String> {
        Ok(paths
            .iter()
            .filter_map(|path| {
                let (kind, number) = (self.0)(path)?;
                Some(Found {
                    kind,
                    number,
                    path: path.clone(),
                })
            })
            .collect())
    }
}

/// The ids in an `ids.of` command's output, `<kind> <number> <path>` a
/// line, of the paths it was `given`. A line about a path it wasn't given
/// is no answer, and is skipped, as is any other line (a tool's banner);
/// a line about a given path whose number isn't one is an error.
pub fn parse_of(out: &str, given: &[String]) -> Result<Vec<Found>, String> {
    let given: BTreeSet<&str> = given.iter().map(String::as_str).collect();
    let mut found = Vec::new();
    for line in out.lines() {
        let line = line.trim_end_matches('\r');
        let mut fields = line.splitn(3, ' ');
        let (Some(kind), Some(number), Some(path)) = (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if !given.contains(path) {
            continue;
        }
        let number = number
            .parse::<u32>()
            .map_err(|_| format!("the line `{line}`: `{number}` isn't a number"))?;
        found.push(Found {
            kind: kind.to_owned(),
            number,
            path: path.to_owned(),
        });
    }
    Ok(found)
}

/// A change not merged yet (a pull request), as the project's `ids.open`
/// says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenChange {
    /// Its head: `<owner>/<repo>:<branch>`.
    pub head: String,
    /// How a message names it (`open PR #16`); its head when `None`.
    pub name: Option<String>,
    /// The paths it changes, as far as they are listed.
    pub paths: Vec<String>,
    /// Whether `paths` is all of them.
    pub complete: bool,
}

impl OpenChange {
    /// How a message names it.
    pub fn label(&self) -> String {
        self.name
            .clone()
            .unwrap_or_else(|| format!("the open change from {}", self.head))
    }
}

/// The open changes, and whether the list is all of them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenList {
    /// Each change given: a conflict among them is known, whatever
    /// `complete` says.
    pub changes: Vec<OpenChange>,
    /// Whether no other change is open: a list cut at a limit isn't.
    pub complete: bool,
}

/// The open changes of the project.
pub trait Open {
    /// Lists them.
    fn open(&self) -> Result<OpenList, String>;
    /// What a person runs to see them, when this failed.
    fn by_hand(&self) -> String;
}

/// The open changes in an `ids.open` command's JSON: a list of
/// `{"head", "paths", "complete", "name"}` (`complete` true and `name` the
/// head when left out), or `{"changes": [...], "complete": false}` for a
/// list that isn't whole.
pub fn parse_open(json: &str) -> Result<OpenList, String> {
    let value: serde_json::Value =
        serde_json::from_str(json.trim()).map_err(|e| format!("answered no JSON: {e}"))?;
    let (changes, complete) = match &value {
        serde_json::Value::Array(changes) => (changes, true),
        serde_json::Value::Object(list) => match list.get("changes") {
            Some(serde_json::Value::Array(changes)) => (
                changes,
                match list.get("complete") {
                    None => true,
                    Some(complete) => complete
                        .as_bool()
                        .ok_or("answered a `complete` that isn't true or false")?,
                },
            ),
            _ => return Err("answered an object without a `changes` list".to_owned()),
        },
        _ => return Err("answered neither a list nor an object".to_owned()),
    };
    let changes = changes
        .iter()
        .enumerate()
        .map(|(i, change)| {
            let head = change
                .get("head")
                .and_then(serde_json::Value::as_str)
                .filter(|head| is_owner(head))
                .ok_or_else(|| format!("change {i}: `head` isn't `<owner>/<repo>:<branch>`"))?;
            let paths = change
                .get("paths")
                .and_then(serde_json::Value::as_array)
                .ok_or_else(|| format!("change {i}: `paths` isn't a list"))?
                .iter()
                .map(|path| {
                    path.as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| format!("change {i}: a path isn't a string"))
                })
                .collect::<Result<Vec<String>, String>>()?;
            let complete = match change.get("complete") {
                None => true,
                Some(complete) => complete
                    .as_bool()
                    .ok_or_else(|| format!("change {i}: `complete` isn't true or false"))?,
            };
            let name = change
                .get("name")
                .and_then(serde_json::Value::as_str)
                .map(str::to_owned);
            Ok(OpenChange {
                head: head.to_owned(),
                name,
                paths,
                complete,
            })
        })
        .collect::<Result<Vec<OpenChange>, String>>()?;
    Ok(OpenList { changes, complete })
}

/// A reservation's ref.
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
    /// The write failed for another reason (no rights, offline): why.
    Refused(String),
}

/// What the ids read from git and the project, and what they write.
pub trait Origin {
    /// The revision `main` is read at: `refs/remotes/origin/main`, or the
    /// local `refs/heads/main` in a clone with no remote.
    fn main_rev(&self) -> String;
    /// How a message names `main`: `origin/main`.
    fn main_name(&self) -> String;
    /// Fetches `main` into [`main_rev`](Self::main_rev), where there is a
    /// remote.
    fn fetch_main(&self) -> Result<(), String>;
    /// Every path of a revision.
    fn tree(&self, rev: &str) -> Result<Vec<String>, String>;
    /// Where `HEAD` left `main`: the base of a local run's guard.
    fn merge_base(&self) -> Result<String, String>;
    /// The checkout's paths: tracked, staged and untracked, not ignored.
    fn local(&self) -> Result<Vec<String>, String>;
    /// Every path ever added in `rev`'s history, merges included: an id
    /// once given stays taken after its file is gone (a revert), and after
    /// its reservation was pruned. A shallow clone's history is fetched in
    /// full first; when it can't be, this is an error, never a shorter
    /// list.
    fn history(&self, rev: &str) -> Result<Vec<String>, String>;
    /// The open changes; `None` when the project names no `ids.open`.
    fn open(&self) -> Option<Result<OpenList, String>>;
    /// What a person runs to list the open changes.
    fn by_hand(&self) -> String;
    /// Which of `paths` are ids: the project's `ids.of`.
    fn of(&self, paths: &[String]) -> Result<Vec<Found>, String>;
    /// The reservations' refs under `prefix`.
    fn reserved(&self, prefix: &str) -> Result<Vec<Held>, String>;
    /// The owner a reservation's commit names, if it names one.
    fn owner(&self, held: &Held) -> Result<Option<String>, String>;
    /// Creates `name` with an empty lease, at a new commit naming `owner`;
    /// gives that commit.
    fn create(&self, name: &str, owner: &str) -> Result<String, NotCreated>;
    /// Moves `name` from `old`, another run's commit for the same owner, to
    /// a new commit naming `owner`, while it still points at `old`; gives
    /// the new commit. A run that still holds `old` can then no longer
    /// delete the reservation.
    fn replace(&self, name: &str, old: &str, owner: &str) -> Result<String, String>;
    /// Deletes `name` while it still points at `commit`.
    fn delete(&self, name: &str, commit: &str) -> Result<(), String>;
    /// How a person deletes `name`, left at `commit` by a delete that
    /// failed, in the ref store it is in.
    fn delete_by_hand(&self, name: &str, commit: &str) -> String {
        remote_delete_by_hand(name, commit)
    }
}

/// [`Origin::delete_by_hand`] for a ref on `origin`.
fn remote_delete_by_hand(name: &str, commit: &str) -> String {
    format!(
        "read it again (`git ls-remote origin {name}`); if it still points at {commit}, it is \
         this branch's, and `git push --force-with-lease={name}:{commit} origin :{name}` \
         deletes it"
    )
}

/// Lists a checkout's paths, given its root.
pub type Listing = fn(&Path) -> Result<Vec<String>, String>;

/// The checkout at `root`: its `origin` holds `main` and the refs, or,
/// with no remote, the clone itself does. The project's `ids.of` and
/// `ids.open` say which paths are ids and which changes are open.
pub struct GitOrigin {
    /// The checkout's root.
    pub root: PathBuf,
    /// The main branch's name.
    pub main: String,
    /// Whether the clone has `origin`.
    pub remote: bool,
    /// Which paths are ids.
    pub of: Box<dyn Of>,
    /// The open changes, if the project lists them.
    pub open: Option<Box<dyn Open>>,
    /// Lists the checkout's paths in place of git (tracked, staged and
    /// untracked, not ignored): a project that links the library and knows
    /// its own folders (this repository's `xtask`).
    pub listing: Option<Listing>,
}

impl GitOrigin {
    /// The checkout at `root`, its main branch `main`; an error when git
    /// can't say whether the clone has `origin`.
    pub fn new(
        root: &Path,
        main: &str,
        of: Box<dyn Of>,
        open: Option<Box<dyn Open>>,
    ) -> Result<Self, String> {
        Ok(Self {
            root: root.to_path_buf(),
            main: main.to_owned(),
            remote: git::has_remote(root, refs::REMOTE)?,
            of,
            open,
            listing: None,
        })
    }

    /// The current branch; a detached `HEAD` is an error.
    pub fn branch(&self) -> Result<String, String> {
        // The full name: `--short` may add `heads/` when a tag shares it.
        // Only exit 1 means detached; any other failure is git's reason.
        let args = ["symbolic-ref", "-q", "HEAD"];
        let out = git::run(&self.root, &args)?;
        match out.status.code() {
            Some(0) => String::from_utf8_lossy(&out.stdout)
                .trim()
                .strip_prefix("refs/heads/")
                .map(str::to_owned)
                .ok_or_else(|| {
                    "HEAD is detached; reserve from the branch the change comes from".to_owned()
                }),
            Some(1) => {
                Err("HEAD is detached; reserve from the branch the change comes from".to_owned())
            }
            _ => Err(format!(
                "`git {}` failed: {}",
                args.join(" "),
                git::reason(&out)
            )),
        }
    }

    /// The repository the owners name: `origin`'s, `<owner>/<repo>`, or
    /// [`LOCAL_REPO`] in a clone with no remote.
    pub fn repo(&self) -> Result<String, String> {
        if self.remote {
            git::text(&self.root, &["remote", "get-url", refs::REMOTE]).map(|url| repo_of(&url))
        } else {
            Ok(LOCAL_REPO.to_owned())
        }
    }

    /// The head this checkout's branch is: its repository and its branch.
    pub fn checkout_owner(&self) -> Result<String, String> {
        let branch = self.branch()?;
        Ok(format!("{}:{branch}", self.repo()?))
    }

    /// `git args`'s standard output split at NULs, each record as it is,
    /// read strictly or not ([`paths_of`]).
    fn names(&self, args: &[&str], strict: bool) -> Result<Vec<String>, String> {
        let out = git::run(&self.root, args)?;
        if !out.status.success() {
            return Err(format!(
                "`git {}` failed: {}",
                args.join(" "),
                git::reason(&out)
            ));
        }
        paths_of(&out.stdout, strict)
    }

    fn shallow(&self) -> Result<bool, String> {
        git::text(&self.root, &["rev-parse", "--is-shallow-repository"])
            .map(|answer| answer == "true")
    }

    /// The commit the local ref `name` points at, if it exists.
    fn local_ref(&self, name: &str) -> Option<String> {
        git::text(&self.root, &["rev-parse", "--verify", "--quiet", name]).ok()
    }

    /// `git update-ref <name> <new> <old>`: `old` empty for "doesn't exist".
    fn update_ref(&self, args: &[&str]) -> Result<(), String> {
        git::text(&self.root, args).map(drop)
    }
}

impl Origin for GitOrigin {
    fn main_rev(&self) -> String {
        if self.remote {
            format!("refs/remotes/{}/{}", refs::REMOTE, self.main)
        } else {
            format!("refs/heads/{}", self.main)
        }
    }

    fn main_name(&self) -> String {
        if self.remote {
            format!("{}/{}", refs::REMOTE, self.main)
        } else {
            self.main.clone()
        }
    }

    fn fetch_main(&self) -> Result<(), String> {
        if !self.remote {
            return Ok(());
        }
        git::text(
            &self.root,
            &[
                "fetch",
                "--no-tags",
                "-q",
                refs::REMOTE,
                &format!("+refs/heads/{}:{}", self.main, self.main_rev()),
            ],
        )
        .map(drop)
        .map_err(|e| format!("{e}; `{}` may be old", self.main_name()))
    }

    fn tree(&self, rev: &str) -> Result<Vec<String>, String> {
        // `-z`: names as they are, not quoted when they hold non-ASCII bytes.
        self.names(
            &["ls-tree", "-z", "-r", "--full-tree", "--name-only", rev],
            false,
        )
    }

    fn merge_base(&self) -> Result<String, String> {
        git::text(&self.root, &["merge-base", "HEAD", &self.main_rev()])
    }

    fn local(&self) -> Result<Vec<String>, String> {
        if let Some(listing) = self.listing {
            return listing(&self.root);
        }
        let listed = self.names(
            &[
                "ls-files",
                "-z",
                "--full-name",
                "--cached",
                "--others",
                "--exclude-standard",
            ],
            true,
        )?;
        let deleted: BTreeSet<String> = self
            .names(&["ls-files", "-z", "--full-name", "--deleted"], true)?
            .into_iter()
            .collect();
        let mut paths: Vec<String> = listed
            .into_iter()
            .filter(|path| !deleted.contains(path))
            .collect();
        paths.sort();
        paths.dedup();
        Ok(paths)
    }

    fn history(&self, rev: &str) -> Result<Vec<String>, String> {
        // A plain fetch keeps a shallow clone's boundary: its history would
        // miss ids given before it. `--unshallow` can succeed and leave it
        // shallow when `origin` is shallow too, so it is asked again.
        if self.shallow()? {
            if !self.remote {
                return Err(
                    "this clone is shallow and has no remote to fetch its history from".to_owned(),
                );
            }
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
            if self.shallow()? {
                return Err(
                    "this clone is still shallow after `git fetch --unshallow origin`: \
                     `origin`'s own history is cut short, so ids given before it can't be \
                     read; run it from a clone of the whole history"
                        .to_owned(),
                );
            }
        }
        // `--full-history`: every parent of a merge is walked;
        // `--diff-merges=separate`: a file a merge adds counts too, whatever
        // `log.diffMerges` says; `-z`: names as they are, never quoted.
        self.names(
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
            ],
            false,
        )
    }

    fn open(&self) -> Option<Result<OpenList, String>> {
        self.open.as_ref().map(|open| open.open())
    }

    fn by_hand(&self) -> String {
        self.open
            .as_ref()
            .map_or_else(|| "the project's list".to_owned(), |open| open.by_hand())
    }

    fn of(&self, paths: &[String]) -> Result<Vec<Found>, String> {
        self.of.of(paths)
    }

    fn reserved(&self, prefix: &str) -> Result<Vec<Held>, String> {
        let pairs = if self.remote {
            refs::list(&self.root, &format!("{prefix}*"))?
        } else {
            git::text(
                &self.root,
                &[
                    "for-each-ref",
                    "--format=%(refname)%09%(objectname)",
                    prefix,
                ],
            )?
            .lines()
            .filter_map(|line| {
                let (name, commit) = line.split_once('\t')?;
                Some((name.to_owned(), commit.to_owned()))
            })
            .collect()
        };
        Ok(pairs
            .into_iter()
            .filter(|(name, _)| name.starts_with(prefix))
            .map(|(name, commit)| Held { name, commit })
            .collect())
    }

    fn owner(&self, held: &Held) -> Result<Option<String>, String> {
        let message = if self.remote {
            refs::message(&self.root, &held.name, &held.commit)
        } else {
            git::text(&self.root, &["cat-file", "commit", &held.commit])
                .ok()
                .and_then(|text| text.split_once("\n\n").map(|(_, m)| m.to_owned()))
        };
        message
            .map(|message| owner_in(&message))
            .ok_or_else(|| format!("{}'s commit {} can't be read", held.name, held.commit))
    }

    fn create(&self, name: &str, owner: &str) -> Result<String, NotCreated> {
        let commit = refs::commit_with(&self.root, &reservation_message(name, owner))
            .map_err(NotCreated::Refused)?;
        if self.remote {
            return match refs::create(&self.root, name, &commit) {
                Ok(()) => Ok(commit),
                Err(refs::NotCreated::Lost { .. }) => Err(NotCreated::Lost),
                Err(refs::NotCreated::Refused(why)) => Err(NotCreated::Refused(why)),
            };
        }
        // An empty old value: only while the ref doesn't exist.
        match self.update_ref(&["update-ref", name, &commit, ""]) {
            Ok(()) => Ok(commit),
            Err(why) => match self.local_ref(name) {
                Some(found) if found != commit => Err(NotCreated::Lost),
                _ => Err(NotCreated::Refused(why)),
            },
        }
    }

    fn replace(&self, name: &str, old: &str, owner: &str) -> Result<String, String> {
        let commit = refs::commit_with(&self.root, &reservation_message(name, owner))?;
        if self.remote {
            refs::replace(&self.root, name, old, &commit)?;
        } else {
            self.update_ref(&["update-ref", name, &commit, old])
                .map_err(|e| format!("{name} was not moved: {e}"))?;
        }
        Ok(commit)
    }

    fn delete(&self, name: &str, commit: &str) -> Result<(), String> {
        if self.remote {
            refs::delete(&self.root, name, commit)
        } else {
            self.update_ref(&["update-ref", "-d", name, commit])
                .map_err(|e| format!("{name} was not deleted: {e}"))
        }
    }

    fn delete_by_hand(&self, name: &str, commit: &str) -> String {
        if self.remote {
            remote_delete_by_hand(name, commit)
        } else {
            format!(
                "it is a local ref: if it still points at {commit}, it is this branch's, and \
                 `git update-ref -d {name} {commit}` deletes it"
            )
        }
    }
}

/// The NUL-separated paths of a git answer, each exactly as git wrote it.
///
/// `strict`, the checkout a change is judged in: a path that isn't UTF-8
/// is an error, since two such paths could read as one and an id they
/// share be judged once; its author can rename it. Not strict, a tree or
/// a history, which no one can rename: such a path is read as best it
/// can be, as it only ever marks an id taken.
pub fn paths_of(out: &[u8], strict: bool) -> Result<Vec<String>, String> {
    out.split(|b| *b == 0)
        .filter(|path| !path.is_empty())
        .map(|path| {
            if !strict {
                return Ok(String::from_utf8_lossy(path).into_owned());
            }
            String::from_utf8(path.to_vec()).map_err(|_| {
                format!(
                    "git names a path that isn't UTF-8, {:?}: ids can't be told apart in it; \
                     rename it",
                    String::from_utf8_lossy(path)
                )
            })
        })
        .collect()
}

/// How messages name the commands that fix what they find: Shuyi Crew's
/// own by default, a project's wrapper (`cargo xtask next-id`) otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Says {
    /// Takes a new id: the kind follows.
    pub new: String,
    /// Reserves a chosen one: the kind and the number follow.
    pub reserve: String,
}

impl Default for Says {
    fn default() -> Self {
        Self {
            new: "shuyi-crew id new".to_owned(),
            reserve: "shuyi-crew id reserve".to_owned(),
        }
    }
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

/// The change the guard judges: its base and its head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// The base revision: set in CI and by `land`, where a failure is an
    /// error. Without it the base is where `HEAD` left `main`, and each
    /// failure is a warning.
    pub base: Option<String>,
    /// The change's head, `<owner>/<repo>:<branch>`, or why it can't be
    /// named.
    pub owner: Result<String, String>,
}

/// What the guard found: errors fail, warnings don't.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Each problem, one line, naming its path.
    pub errors: Vec<String>,
    /// What couldn't be checked, and why.
    pub warnings: Vec<String>,
    /// The reservations (their refs' names) the change's new ids passed
    /// on: what `land` reads again right before it publishes
    /// ([`Ids::still_held`]).
    pub held: Vec<String>,
}

impl Report {
    /// Whether it passes: no errors.
    pub fn passes(&self) -> bool {
        self.errors.is_empty()
    }
}

/// A path of the checkout whose id is new to the base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewId {
    /// Its number.
    pub number: u32,
    /// The path.
    pub path: String,
    /// The base's path that already has this id, when one does: a
    /// collision no reservation clears.
    pub on_base: Option<String>,
    /// The path of the base's history that was given this id, since
    /// removed: an id is never reused, so no reservation clears it either.
    pub given_before: Option<String>,
}

/// The paths of `local` (one kind's ids of a checkout, each with its
/// paths) whose id the base's (`base`) don't carry over. Ids are compared,
/// not folders: a path of the base's moved elsewhere keeps its id, and a
/// path renamed (a new slug, the same id) is the base's still; a renamed
/// path with a new id is checked by that new id. A second path with an id
/// the base has, beside the base's own, is new, and collides with it.
pub fn new_ids(
    local: &BTreeMap<u32, Vec<String>>,
    base: &BTreeMap<u32, Vec<String>>,
) -> Vec<NewId> {
    let file = |path: &str| path.rsplit_once('/').map_or(path, |(_, f)| f).to_owned();
    let mut added = Vec::new();
    for (&number, paths) in local {
        let mut unmatched: Vec<String> = base
            .get(&number)
            .into_iter()
            .flatten()
            .map(|p| file(p))
            .collect();
        // First the paths the base has by name, wherever they moved.
        let mut rest = Vec::new();
        for path in paths {
            match unmatched.iter().position(|f| *f == file(path)) {
                Some(i) => {
                    unmatched.remove(i);
                }
                None => rest.push(path.clone()),
            }
        }
        // Then a base path of this id the change renamed carries one of the
        // rest.
        for path in rest {
            if unmatched.pop().is_some() {
                continue;
            }
            added.push(NewId {
                number,
                path,
                on_base: base.get(&number).and_then(|p| p.first()).cloned(),
                given_before: None,
            });
        }
    }
    added
}

/// Why reserving stopped.
enum Stop {
    /// A write failed for a reason other than a lost race.
    Refused(String),
    /// Too many lost races, or no id is left.
    Failed(String),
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

/// A project's ids: its [`Origin`], its kinds, and how messages name the
/// commands. Which paths are ids is asked once a path.
pub struct Ids<'a> {
    origin: &'a dyn Origin,
    kinds: &'a [Kind],
    says: Says,
    /// Each path asked about: its kind and number, or `None`.
    known: RefCell<BTreeMap<String, Option<(String, u32)>>>,
}

impl<'a> Ids<'a> {
    /// The ids of the project `origin` reaches, of `kinds`.
    pub fn new(origin: &'a dyn Origin, kinds: &'a [Kind], says: Says) -> Self {
        Self {
            origin,
            kinds,
            says,
            known: RefCell::new(BTreeMap::new()),
        }
    }

    /// The kind named `name`.
    pub fn kind(&self, name: &str) -> Result<&'a Kind, String> {
        self.kinds.iter().find(|k| k.name == name).ok_or_else(|| {
            let names: Vec<&str> = self.kinds.iter().map(|k| k.name.as_str()).collect();
            format!(
                "no id kind `{name}`: the project's kinds are {}",
                if names.is_empty() {
                    "none".to_owned()
                } else {
                    names.join(", ")
                }
            )
        })
    }

    /// The ids of `kind` among `paths`, each with its paths in their order.
    pub fn of(&self, paths: &[String], kind: &Kind) -> Result<BTreeMap<u32, Vec<String>>, String> {
        let unknown: Vec<String> = {
            let known = self.known.borrow();
            let mut unknown: Vec<String> = paths
                .iter()
                .filter(|p| !known.contains_key(*p))
                .cloned()
                .collect();
            unknown.sort();
            unknown.dedup();
            unknown
        };
        if !unknown.is_empty() {
            let found = self.origin.of(&unknown)?;
            // The whole answer is checked before any of it is kept: one
            // that fails leaves nothing known, so it is asked again.
            if let Some(f) = found
                .iter()
                .find(|f| !self.kinds.iter().any(|k| k.name == f.kind))
            {
                return Err(format!(
                    "`ids.of` says {} is a `{}`, which isn't one of the project's kinds",
                    f.path, f.kind
                ));
            }
            let mut known = self.known.borrow_mut();
            for path in unknown {
                known.insert(path, None);
            }
            for f in found {
                known.insert(f.path, Some((f.kind, f.number)));
            }
        }
        let known = self.known.borrow();
        let mut found: BTreeMap<u32, Vec<String>> = BTreeMap::new();
        for path in paths {
            if let Some(Some((k, number))) = known.get(path)
                && *k == kind.name
            {
                let at = found.entry(*number).or_default();
                if !at.contains(path) {
                    at.push(path.clone());
                }
            }
        }
        Ok(found)
    }

    /// The ids of `kind` among `paths`, each with the first path that has it.
    pub fn first(&self, paths: &[String], kind: &Kind) -> Result<BTreeMap<u32, String>, String> {
        Ok(self
            .of(paths, kind)?
            .into_iter()
            .filter_map(|(number, paths)| Some((number, paths.into_iter().next()?)))
            .collect())
    }

    /// The reservations of `kind`.
    pub fn reserved(&self, kind: &Kind) -> Result<Vec<Held>, String> {
        Ok(self
            .origin
            .reserved(&kind.prefix())?
            .into_iter()
            .filter(|h| kind.ref_number(&h.name).is_some())
            .collect())
    }

    /// How a message says to take another id of `kind`.
    fn take_new(&self, kind: &Kind) -> String {
        format!("take a new one with `{} {}`", self.says.new, kind.name)
    }

    /// `id new <kind> [--count <n>] [--dry-run]`: the next `count` ids,
    /// reserved for `owner` (this branch's change to come) unless
    /// `dry_run`. `owner` is an error when this checkout can't name one (a
    /// detached `HEAD`): the ids are then printed, not reserved.
    pub fn next(
        &self,
        kind: &Kind,
        count: u32,
        dry_run: bool,
        owner: Result<String, String>,
    ) -> Outcome {
        let mut out = Outcome::default();
        let held = match self.reserved(kind) {
            Ok(held) => held,
            Err(e) => {
                out.warnings.push(format!(
                    "the reservations were not read ({e}), so an id another branch reserved may be \
                     printed"
                ));
                Vec::new()
            }
        };
        let Some(mut taken) = self.taken(kind, &mut out) else {
            return out;
        };
        taken.extend(held.iter().filter_map(|h| kind.ref_number(&h.name)));
        let planned = match kind.next_ids(&taken, count) {
            Ok(planned) => planned,
            Err(e) => {
                out.errors.push(e);
                return out;
            }
        };
        let owner = match owner {
            Ok(_) if dry_run => {
                out.lines = planned.iter().map(|n| kind.written(*n)).collect();
                return out;
            }
            Ok(owner) => owner,
            Err(why) => {
                out.lines = planned.iter().map(|n| kind.written(*n)).collect();
                out.warnings.push(format!("not reserved: {why}"));
                return out;
            }
        };
        for done in 0..count {
            match self.reserve_next(kind, &owner, &mut taken, &mut out.warnings) {
                Ok(number) => out.lines.push(kind.written(number)),
                Err(Stop::Refused(why)) => {
                    let rest = match kind.next_ids(&taken, count - done) {
                        Ok(rest) => rest,
                        Err(e) => {
                            out.errors.push(e);
                            break;
                        }
                    };
                    let rest: Vec<String> = rest.iter().map(|n| kind.written(*n)).collect();
                    out.warnings.push(format!(
                        "not reserved: {why} ({}); the guard fails a change that adds an \
                         unreserved id until `{} {} <number>` succeeds",
                        rest.join(", "),
                        self.says.reserve,
                        kind.name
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
        self.prune(kind, &held);
        out
    }

    /// The ids of `kind` that `main`, its history, the checkout and the
    /// open changes hold; `None` when one that must be read wasn't (the
    /// error is in `out`). What may be skipped is a warning.
    fn taken(&self, kind: &Kind, out: &mut Outcome) -> Option<BTreeSet<u32>> {
        let origin = self.origin;
        let main = origin.main_rev();
        let main_name = origin.main_name();
        if let Err(e) = origin.fetch_main() {
            out.warnings.push(e);
        }
        let mut paths = Vec::new();
        match origin.tree(&main) {
            Ok(found) => paths.extend(found),
            Err(e) => out.warnings.push(format!("{main_name} was not read: {e}")),
        }
        match origin.local() {
            Ok(found) => paths.extend(found),
            Err(e) => out
                .warnings
                .push(format!("this checkout was not read: {e}")),
        }
        match origin.open() {
            Some(Ok(list)) => {
                out.warnings.extend(incomplete(&list));
                paths.extend(list.changes.into_iter().flat_map(|c| c.paths));
            }
            Some(Err(e)) => out.warnings.push(format!(
                "the open changes were not read ({e}): an id an open change has taken may be \
                 printed; check them by hand (`{}`)",
                origin.by_hand()
            )),
            None => out.warnings.push(
                "the open changes are not read (the project names no `ids.open`): an id an open \
                 change has taken may be printed"
                    .to_owned(),
            ),
        }
        match origin.history(&main) {
            Ok(found) => paths.extend(found),
            Err(e) => {
                out.errors.push(format!(
                    "{main_name}'s history was not read ({e}), so an id given before and since \
                     removed could be given again"
                ));
                return None;
            }
        }
        match self.of(&paths, kind) {
            Ok(found) => Some(found.into_keys().collect()),
            Err(e) => {
                out.errors.push(e);
                None
            }
        }
    }

    /// Reserves the first id after `taken`, taking the next on a lost race;
    /// each id tried joins `taken`.
    fn reserve_next(
        &self,
        kind: &Kind,
        owner: &str,
        taken: &mut BTreeSet<u32>,
        warnings: &mut Vec<String>,
    ) -> Result<u32, Stop> {
        let mut lost = Vec::new();
        loop {
            let number = kind.first_after(taken).map_err(Stop::Failed)?;
            taken.insert(number);
            let name = kind.ref_name(number);
            match self.origin.create(&name, owner) {
                Ok(commit) => match self.recheck(kind, number, owner) {
                    Recheck::Clear => return Ok(number),
                    Recheck::Unchecked(why) => {
                        warnings.push(format!("{name} is kept, NOT VERIFIED: {why}"));
                        return Ok(number);
                    }
                    Recheck::Held(holder) => {
                        warnings.extend(self.let_go(&name, &commit));
                        lost.push(format!("{name} ({holder})"));
                    }
                },
                Err(NotCreated::Lost) => lost.push(format!("{name} (reserved by another run)")),
                Err(NotCreated::Refused(why)) => {
                    // Printed unreserved: it stays the next id.
                    taken.remove(&number);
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

    /// Who holds `number` besides `owner`'s change, read anew after its ref
    /// was won: an open change's path, else a path of `main` fetched again,
    /// else of its history. The open changes come first: a change that
    /// merges between the two reads is open at the first or on `main` at
    /// the second. A read that fails is never taken for a clear one.
    fn recheck(&self, kind: &Kind, number: u32, owner: &str) -> Recheck {
        let origin = self.origin;
        let main = origin.main_rev();
        let main_name = origin.main_name();
        let mut unread = Vec::new();
        match origin.open() {
            Some(Ok(list)) => {
                let others = || list.changes.iter().filter(|c| !same_owner(&c.head, owner));
                for change in others() {
                    match self.of(&change.paths, kind) {
                        Ok(found) if found.contains_key(&number) => {
                            return Recheck::Held(format!("in {}", change.label()));
                        }
                        Ok(_) => {}
                        Err(e) => unread.push(format!("{}'s paths ({e})", change.label())),
                    }
                }
                let cut: Vec<String> = others()
                    .filter(|c| !c.complete)
                    .map(OpenChange::label)
                    .collect();
                if !cut.is_empty() {
                    unread.push(format!(
                        "{} changes more paths than `ids.open` lists",
                        cut.join(", ")
                    ));
                }
                if !list.complete {
                    unread.push("the list of open changes isn't whole, so more may be open".into());
                }
            }
            Some(Err(e)) => unread.push(format!("the open changes were not read again ({e})")),
            // The project reads none: `next` said so already.
            None => {}
        }
        match origin
            .fetch_main()
            .and_then(|()| origin.tree(&main))
            .and_then(|tree| self.first(&tree, kind))
        {
            Ok(on_main) => {
                if let Some(path) = on_main.get(&number) {
                    return Recheck::Held(format!("on {main_name}, {path}"));
                }
            }
            Err(e) => unread.push(format!("{main_name} was not read again ({e})")),
        }
        // Its history too: a change that merged and was reverted since the
        // first read gave the id, which is never given again.
        match origin
            .history(&main)
            .and_then(|history| self.first(&history, kind))
        {
            Ok(given) => {
                if let Some(path) = given.get(&number) {
                    return Recheck::Held(format!(
                        "given before ({path}, in {main_name}'s history), and an id is never reused"
                    ));
                }
            }
            Err(e) => unread.push(format!("{main_name}'s history was not read again ({e})")),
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
    /// to: a ref left behind is never pruned when its id never reaches
    /// `main`.
    fn let_go(&self, name: &str, commit: &str) -> Option<String> {
        self.origin
            .delete(name, commit)
            .err()
            .map(|e| format!("{e}: {}", self.origin.delete_by_hand(name, commit)))
    }

    /// Deletes the refs of `held` whose id is on `main`, each leased on the
    /// commit it was listed at. Another run pruning the same ref, or no
    /// rights, only leaves it for a later run. Gives the refs deleted.
    pub fn prune(&self, kind: &Kind, held: &[Held]) -> Vec<String> {
        let Ok(on_main) = self
            .origin
            .tree(&self.origin.main_rev())
            .and_then(|tree| self.first(&tree, kind))
        else {
            return Vec::new();
        };
        held.iter()
            .filter(|h| {
                kind.ref_number(&h.name)
                    .is_some_and(|n| on_main.contains_key(&n))
            })
            .filter(|h| self.origin.delete(&h.name, &h.commit).is_ok())
            .map(|h| h.name.clone())
            .collect()
    }

    /// `id reserve <kind> <number> [--for <owner>]`: reserves `number` for
    /// `owner`, or fails naming who holds it: `main`, its history, another
    /// open change, or a ref naming another owner. `owner`'s own change
    /// and this checkout's paths hold nothing.
    pub fn reserve(&self, kind: &Kind, number: u32, owner: &str) -> Outcome {
        let mut out = Outcome::default();
        match self.reserve_inner(kind, number, owner, &mut out.warnings) {
            Ok(said) => out.lines.push(said),
            Err(e) => out.errors.push(e),
        }
        out
    }

    /// Why `number` can't be reserved for `owner` before any ref is read:
    /// outside the ids `new` gives, on `main`, in its history, or in
    /// another open change.
    fn held_elsewhere(
        &self,
        kind: &Kind,
        number: u32,
        owner: &str,
        warnings: &mut Vec<String>,
    ) -> Result<(), String> {
        let origin = self.origin;
        let label = kind.label(number);
        let take_new = self.take_new(kind);
        let main = origin.main_rev();
        let main_name = origin.main_name();
        if !kind.gives(number) {
            return Err(format!(
                "{label} isn't an id `{} {}` gives: they run {}",
                self.says.new,
                kind.name,
                kind.range()
            ));
        }
        origin.fetch_main()?;
        if let Some(path) = self.first(&origin.tree(&main)?, kind)?.get(&number) {
            return Err(format!("{label} is on {main_name} ({path}); {take_new}"));
        }
        if let Some(path) = self.first(&origin.history(&main)?, kind)?.get(&number) {
            return Err(format!(
                "{label} was given before ({path}, in {main_name}'s history), and an id is never \
                 reused; {take_new}"
            ));
        }
        match origin.open() {
            Some(Ok(list)) => {
                warnings.extend(incomplete(&list));
                for change in list.changes.iter().filter(|c| !same_owner(&c.head, owner)) {
                    if let Some(path) = self.first(&change.paths, kind)?.get(&number) {
                        return Err(format!(
                            "{label} is in {} ({path}, from {}); {take_new}",
                            change.label(),
                            change.head
                        ));
                    }
                }
            }
            Some(Err(e)) => warnings.push(format!(
                "the open changes were not read ({e}); check them by hand (`{}`)",
                origin.by_hand()
            )),
            None => warnings
                .push("the open changes are not read (the project names no `ids.open`)".to_owned()),
        }
        Ok(())
    }

    fn reserve_inner(
        &self,
        kind: &Kind,
        number: u32,
        owner: &str,
        warnings: &mut Vec<String>,
    ) -> Result<String, String> {
        let origin = self.origin;
        let label = kind.label(number);
        let name = kind.ref_name(number);
        let take_new = self.take_new(kind);
        self.held_elsewhere(kind, number, owner, warnings)?;
        let held = self.reserved(kind)?;
        // A ref of this number written in other digits: the kind's digits
        // changed while it was out, and only one spelling may hold it.
        if let Some(other) = held
            .iter()
            .find(|h| h.name != name && kind.ref_number(&h.name) == Some(number))
        {
            return Err(format!(
                "{label} is reserved by {}, written in other digits than this kind's {}: a kind \
                 keeps its digits (docs/ids.md); {take_new}",
                other.name, kind.digits
            ));
        }
        // An existing ref: this owner's already, or another's.
        let existing = |held: &[Held]| -> Option<Result<Held, String>> {
            let found = held.iter().find(|h| h.name == name)?;
            Some(match origin.owner(found) {
                Ok(Some(other)) if same_owner(&other, owner) => Ok(found.clone()),
                Ok(Some(other)) => Err(format!(
                    "{label} is reserved for {other} ({name}): it is another change's id; \
                     {take_new}"
                )),
                Ok(None) => Err(format!(
                    "{label} is reserved by {name}, which names no owner"
                )),
                Err(e) => Err(format!(
                    "{label} is reserved by {name}, whose owner can't be read: {e}"
                )),
            })
        };
        // Already this owner's: the ref moves to this run's own commit, so
        // the run that made it can no longer let it go on an older reading,
        // and is then checked again, as a new ref would be, since a change
        // may have merged or opened with the id after the reads above.
        let confirm = |found: Held, warnings: &mut Vec<String>| {
            // Taken over first, then checked: a holder that shows up after
            // the take-over is seen, and one the earlier run saw first finds
            // its lease refused only after this run checks again.
            let commit = origin.replace(&name, &found.commit, owner).map_err(|e| {
                format!("{name} changed while it was confirmed ({e}); run it again")
            })?;
            match self.recheck(kind, number, owner) {
                Recheck::Clear => Ok(format!("{name} is already reserved for {owner}; confirmed")),
                Recheck::Unchecked(why) => {
                    warnings.push(format!("{name} is kept, but {why}"));
                    Ok(format!(
                        "{name} is already reserved for {owner}; {UNVERIFIED}"
                    ))
                }
                Recheck::Held(holder) => {
                    // The ref is this run's commit now: let go, as a new one is.
                    let left = self
                        .let_go(&name, &commit)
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
                Ok(commit) => match self.recheck(kind, number, owner) {
                    Recheck::Clear => format!("reserved {name} for {owner}"),
                    Recheck::Unchecked(why) => {
                        warnings.push(format!("{name} is kept, but {why}"));
                        format!("reserved {name} for {owner}; {UNVERIFIED}")
                    }
                    Recheck::Held(holder) => {
                        let left = self
                            .let_go(&name, &commit)
                            .map_or_else(String::new, |left| format!("; {left}"));
                        return Err(format!("{label} is {holder}; {take_new}{left}"));
                    }
                },
                // Another run won the race: for this owner too, it is
                // checked again.
                Err(NotCreated::Lost) => match existing(&self.reserved(kind)?) {
                    Some(answer) => confirm(answer?, warnings)?,
                    None => {
                        return Err(format!("{name} changed while it was created; run it again"));
                    }
                },
                Err(NotCreated::Refused(why)) => return Err(format!("not reserved: {why}")),
            }
        };
        self.prune(kind, &held);
        Ok(said)
    }

    /// The guard (`id check`, `land`): each path the change adds whose id
    /// is new to the base needs that id's ref, whose commit names the
    /// change's head; an id the base already has, or its history gave, is
    /// a collision no ref clears. So an id picked by hand, or by a
    /// checkout that couldn't see another's open change, fails on the
    /// change's first push, not as a conflict at its merge.
    ///
    /// With `change.base` (CI, `land`) each failure is an error, and refs
    /// that can't be read fail the paths they would have cleared; without
    /// it (a local run), each is a warning.
    pub fn check(&self, change: &Change) -> Report {
        let mut problems = Vec::new();
        let mut held = Vec::new();
        let origin = self.origin;
        let rev = change.base.clone().map_or_else(|| origin.merge_base(), Ok);
        let base = rev
            .as_ref()
            .map_err(Clone::clone)
            .and_then(|rev| origin.tree(rev));
        match (base, origin.local()) {
            (Ok(base), Ok(local)) => {
                // Read once, for every kind, when one needs it.
                let mut history: Option<Result<Vec<String>, String>> = None;
                for kind in self.kinds {
                    if let Err(e) = self.check_kind(
                        kind,
                        &local,
                        &base,
                        &rev,
                        &mut history,
                        &change.owner,
                        &mut problems,
                        &mut held,
                    ) {
                        problems.push(format!("reserved ids: {e}"));
                    }
                }
            }
            (Err(e), _) => problems.push(format!("reserved ids: the base can't be read ({e})")),
            (_, Err(e)) => {
                problems.push(format!("reserved ids: the checkout can't be listed ({e})"));
            }
        }
        let mut report = Report {
            held,
            ..Report::default()
        };
        if change.base.is_some() {
            report.errors = problems;
        } else {
            report.warnings = problems;
        }
        report
    }

    /// Reads again the reservations `names` (a passing [`Report::held`]):
    /// each must still exist and name `owner`. `land` runs it right before
    /// it publishes (ticket 0036), since a reservation the guard passed on
    /// can go meanwhile: another `id reserve` for the same head takes the
    /// ref over, then deletes it when its re-check finds a conflict. An
    /// error for each that is gone or another's, or one when they can't
    /// be read.
    pub fn still_held(&self, names: &[String], owner: &str) -> Result<(), Vec<String>> {
        let mut problems = Vec::new();
        for kind in self.kinds {
            let mine: Vec<&String> = names
                .iter()
                .filter(|n| kind.ref_number(n).is_some())
                .collect();
            if mine.is_empty() {
                continue;
            }
            let now = match self.reserved(kind) {
                Ok(now) => now,
                Err(e) => {
                    problems.push(format!(
                        "the reservations of {} can't be read again ({e}); a re-run retries",
                        kind.name
                    ));
                    continue;
                }
            };
            for name in mine {
                let found = now.iter().find(|h| h.name == *name);
                match found.map(|held| self.origin.owner(held)) {
                    None => problems.push(format!(
                        "{name} was reserved for this change ({owner}) when the guard ran, and \
                         is gone now: reserve the id again (`{} {} {}`), or take a new one",
                        self.says.reserve,
                        kind.name,
                        kind.ref_number(name)
                            .map_or_else(String::new, |n| kind.written(n))
                    )),
                    Some(Ok(Some(other))) if same_owner(&other, owner) => {}
                    Some(Ok(other)) => problems.push(format!(
                        "{name} was reserved for this change ({owner}) when the guard ran, and \
                         is reserved for {} now: it is another change's id; {} and renumber",
                        other.as_deref().unwrap_or("no named owner"),
                        self.take_new(kind)
                    )),
                    Some(Err(e)) => problems.push(format!(
                        "{name} can't be read again ({e}); a re-run retries"
                    )),
                }
            }
        }
        if problems.is_empty() {
            Ok(())
        } else {
            Err(problems)
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn check_kind(
        &self,
        kind: &Kind,
        local: &[String],
        base: &[String],
        rev: &Result<String, String>,
        history: &mut Option<Result<Vec<String>, String>>,
        owner: &Result<String, String>,
        problems: &mut Vec<String>,
        held: &mut Vec<String>,
    ) -> Result<(), String> {
        let mut added = new_ids(&self.of(local, kind)?, &self.of(base, kind)?);
        if added.is_empty() {
            return Ok(());
        }
        // An id given before, since removed from the base (a revert), is
        // never given again, reserved or not.
        let read =
            history.get_or_insert_with(|| rev.clone().and_then(|rev| self.origin.history(&rev)));
        match read {
            Ok(paths) => {
                let given = self.first(paths, kind)?;
                for n in added.iter_mut().filter(|n| n.on_base.is_none()) {
                    n.given_before = given.get(&n.number).cloned();
                }
            }
            Err(e) => {
                for n in added.iter().filter(|n| n.on_base.is_none()) {
                    problems.push(format!(
                        "{}: {} may have been given before: the base's history can't be read \
                         ({e})",
                        n.path,
                        kind.label(n.number)
                    ));
                }
                added.retain(|n| n.on_base.is_some());
            }
        }
        self.judge(kind, owner, &added, problems, held);
        Ok(())
    }

    /// The guard over `added`, given the change's head (`owner`): reads
    /// the refs of the ids that need one. Each ref that clears an id goes
    /// in `held`.
    fn judge(
        &self,
        kind: &Kind,
        owner: &Result<String, String>,
        added: &[NewId],
        problems: &mut Vec<String>,
        held: &mut Vec<String>,
    ) {
        let next_id = format!("{} and renumber", self.take_new(kind));
        let mut need: Vec<&NewId> = Vec::new();
        for n in added {
            let label = kind.label(n.number);
            match (&n.on_base, &n.given_before) {
                (Some(other), _) => problems.push(format!(
                    "{}: {label} is already the base's, {other}; {next_id}",
                    n.path
                )),
                (None, Some(old)) => problems.push(format!(
                    "{}: {label} was given before ({old}, in the base's history), and an id is \
                     never reused; {next_id}",
                    n.path
                )),
                (None, None) if !kind.gives(n.number) => problems.push(format!(
                    "{}: {label} is new, and isn't an id `{} {}` gives (they run {}); {next_id}",
                    n.path,
                    self.says.new,
                    kind.name,
                    kind.range()
                )),
                (None, None) => {
                    // One id, one path: a second new path with an id this
                    // change adds already collides with the first, whatever
                    // the reservation says.
                    if let Some(first) = need.iter().find(|m| m.number == n.number) {
                        problems.push(format!(
                            "{}: {label} is new in {} too, in this change: one id names one \
                             path; {next_id}",
                            n.path, first.path
                        ));
                    } else {
                        need.push(n);
                    }
                }
            }
        }
        if need.is_empty() {
            return;
        }
        let found = owner.as_ref().map_err(Clone::clone).and_then(|owner| {
            let refs = self.reserved(kind)?;
            let mut owners = BTreeMap::new();
            for n in &need {
                let name = kind.ref_name(n.number);
                if let Some(held) = refs.iter().find(|h| h.name == name) {
                    owners.insert(name, self.origin.owner(held)?);
                }
            }
            Ok((owner.clone(), owners))
        });
        let (owner, owners) = match found {
            Ok(found) => found,
            Err(e) => {
                for n in need {
                    problems.push(format!(
                        "{}: {} may not be reserved for this change: the reservations can't be \
                         read ({e}); a re-run retries",
                        n.path,
                        kind.label(n.number)
                    ));
                }
                return;
            }
        };
        for n in need {
            let name = kind.ref_name(n.number);
            let label = kind.label(n.number);
            let path = &n.path;
            let written = kind.written(n.number);
            match owners.get(&name) {
                Some(Some(other)) if same_owner(other, &owner) => held.push(name),
                Some(other) => problems.push(format!(
                    "{path}: {label} is reserved for {} ({name}): it is another change's id; \
                     {next_id}",
                    other.as_deref().unwrap_or("no named owner")
                )),
                None => problems.push(format!(
                    "{path}: {label} is new and not reserved for this change ({owner}); run \
                     `{reserve} {kind} {written}` from its branch, or, for a fork's change, a \
                     maintainer runs `{reserve} {kind} {written} --for {}` from a clone whose \
                     `origin` is this repository",
                    quoted(&owner),
                    reserve = self.says.reserve,
                    kind = kind.name,
                )),
            }
        }
    }
}

/// A warning for each open change whose paths weren't all listed, and for
/// a list that isn't whole: an id there is not seen.
fn incomplete(list: &OpenList) -> Vec<String> {
    let mut warnings: Vec<String> = list
        .changes
        .iter()
        .filter(|c| !c.complete)
        .map(|c| {
            format!(
                "{} changes paths `ids.open` didn't list; an id among them is not seen, so check \
                 its ids by hand",
                c.label()
            )
        })
        .collect();
    if !list.complete {
        warnings.push(format!(
            "the list of open changes isn't whole ({} given): more may be open, and an id one of \
             them holds is not seen",
            list.changes.len()
        ));
    }
    warnings
}

/// An in-memory [`Origin`], for the tests: `main`, the checkout, the open
/// changes and the refs are fields; a fetch after the first one lands
/// `later_main` on `main`, as a change that merges meanwhile would.
#[derive(Default)]
pub struct FakeOrigin {
    /// `main`'s paths.
    pub main: RefCell<Vec<String>>,
    /// Paths that reach `main` from the second fetch on.
    pub later_main: Vec<String>,
    /// Paths once added on `main`, since removed.
    pub history: Vec<String>,
    /// Paths that enter `main`'s history from the second fetch on, as a
    /// change merged and reverted meanwhile would.
    pub later_history: Vec<String>,
    /// Names another run creates first for this same owner, each the moment
    /// it is pushed.
    pub own_races: RefCell<BTreeSet<String>>,
    /// The base revisions' paths, by name; [`MAIN`] reads `main`.
    pub revs: BTreeMap<String, Vec<String>>,
    /// The checkout's paths.
    pub local: Vec<String>,
    /// Which paths are ids; none when `None`.
    pub of: Option<Box<dyn Of>>,
    /// The open changes, or why they couldn't be read; none open when
    /// `None`.
    pub open: Option<Result<Vec<OpenChange>, String>>,
    /// Whether the project names no `ids.open`.
    pub no_open: bool,
    /// Whether the list of open changes isn't whole.
    pub open_cut: bool,
    /// The refs: name to (commit, owner).
    pub refs: RefCell<BTreeMap<String, (String, Option<String>)>>,
    /// Names another run creates first, each the moment it is pushed.
    pub races: RefCell<BTreeSet<String>>,
    /// Why every write is refused, if it is.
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
    fn main_rev(&self) -> String {
        MAIN.to_owned()
    }

    fn main_name(&self) -> String {
        "origin/main".to_owned()
    }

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

    fn history(&self, _rev: &str) -> Result<Vec<String>, String> {
        let mut found = self.main.borrow().clone();
        found.extend(self.history.iter().cloned());
        if self.fetches.get() >= 2 {
            found.extend(self.later_history.iter().cloned());
        }
        Ok(found)
    }

    fn open(&self) -> Option<Result<OpenList, String>> {
        if self.no_open {
            return None;
        }
        Some(
            self.open
                .clone()
                .unwrap_or_else(|| Ok(Vec::new()))
                .map(|changes| OpenList {
                    changes,
                    complete: !self.open_cut,
                }),
        )
    }

    fn by_hand(&self) -> String {
        "the fake's list".to_owned()
    }

    fn of(&self, paths: &[String]) -> Result<Vec<Found>, String> {
        self.of
            .as_ref()
            .map_or_else(|| Ok(Vec::new()), |of| of.of(paths))
    }

    fn reserved(&self, prefix: &str) -> Result<Vec<Held>, String> {
        if let Some(why) = &self.unreadable {
            return Err(why.clone());
        }
        Ok(self
            .refs
            .borrow()
            .iter()
            .filter(|(name, _)| name.starts_with(prefix))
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
        let commit = format!("new{}", refs.len());
        refs.insert(name.to_owned(), (commit.clone(), Some(owner.to_owned())));
        Ok(commit)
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

#[cfg(test)]
mod tests {
    use super::*;

    fn ticket() -> Kind {
        Kind::new("ticket", 4, 1, Some(3700))
    }

    #[test]
    fn the_next_id_is_one_past_the_highest_in_range_and_fills_no_gap() {
        let kind = ticket();
        let taken: BTreeSet<u32> = [1, 2, 10, 3701, 3768].into();
        assert_eq!(kind.first_after(&taken), Ok(11));
        assert_eq!(kind.next_ids(&taken, 3), Ok(vec![11, 12, 13]));
        assert_eq!(kind.first_after(&BTreeSet::new()), Ok(1));
        assert_eq!(
            kind.first_after(&[3701].into()),
            Ok(1),
            "never raised by 37xx"
        );
        assert!(
            kind.first_after(&[3699].into()).is_err(),
            "3700 is never given"
        );
        let adr = Kind::new("adr", 4, 100, None);
        assert_eq!(adr.first_after(&[5, 50].into()), Ok(100), "below `from`");
        assert_eq!(adr.first_after(&[100, 104].into()), Ok(105));
        assert!(adr.first_after(&[9999].into()).is_err(), "past 4 digits");
        let one = Kind::new("v", 1, 0, None);
        assert_eq!(one.next_ids(&BTreeSet::new(), 3), Ok(vec![0, 1, 2]));
    }

    // Guard of `AGENTS.md` rule 4 here: which paths are ids is the
    // project's `ids.of` to say; this module reads no file of the project.
    #[test]
    fn the_ids_read_no_file_of_the_project() {
        let source = include_str!("ids.rs");
        let code = source
            .split_once("#[cfg(test)]")
            .map_or(source, |(code, _)| code);
        for read in ["std::fs", "fs::read", "read_dir", "File::open"] {
            assert!(!code.contains(read), "ids.rs reads files: `{read}`");
        }
    }

    #[test]
    fn a_kind_writes_and_reads_its_refs() {
        let kind = ticket();
        assert_eq!(kind.ref_name(32), "refs/shuyi-crew/ids/ticket/0032");
        assert_eq!(kind.ref_number("refs/shuyi-crew/ids/ticket/0032"), Some(32));
        assert_eq!(
            kind.ref_number("refs/shuyi-crew/ids/ticket/032"),
            Some(32),
            "a ref of other digits still holds its number"
        );
        assert_eq!(kind.ref_number("refs/shuyi-crew/ids/ticket/32x"), None);
        assert_eq!(kind.ref_number("refs/shuyi-crew/ids/adr/0032"), None);
        assert_eq!(kind.label(7), "ticket 0007");
        assert_eq!(kind.range(), "0001 to 3699");
        assert!(kind.gives(3699) && !kind.gives(3700) && !kind.gives(0));
        assert!(is_kind_name("ticket") && is_kind_name("adr-2"));
        assert!(!is_kind_name("") && !is_kind_name("a.b") && !is_kind_name("a/b"));
    }

    #[test]
    fn of_s_output_answers_only_for_the_paths_it_was_given() {
        let given = vec!["t/0001-a.md".to_owned(), "t/a b.md".to_owned()];
        let out = "\nrunning 1 test\ntest x ... \nticket 1 t/0001-a.md\r\nticket 9 other.md\n\
                   adr 4 t/a b.md\ntest result: ok.\n";
        assert_eq!(
            parse_of(out, &given),
            Ok(vec![
                Found {
                    kind: "ticket".into(),
                    number: 1,
                    path: "t/0001-a.md".into()
                },
                Found {
                    kind: "adr".into(),
                    number: 4,
                    path: "t/a b.md".into()
                },
            ])
        );
        assert!(parse_of("ticket x t/0001-a.md\n", &given).is_err());
    }

    #[test]
    fn git_s_paths_are_kept_exactly_and_one_that_isnt_utf8_is_an_error() {
        assert_eq!(
            paths_of(b"a/0001-x.md\0\0b c\n.md\0", true),
            Ok(vec!["a/0001-x.md".to_owned(), "b c\n.md".to_owned()])
        );
        let odd = b"t/0033-\xFE.md\0t/0033-\xFF.md\0";
        let e = paths_of(odd, true)
            .err()
            .unwrap_or_else(|| panic!("no error"));
        assert!(e.contains("isn't UTF-8"), "{e}");
        // A tree's or a history's never blocks: no one can rename it there.
        assert_eq!(paths_of(odd, false).map(|p| p.len()), Ok(2));
    }

    #[test]
    fn a_failed_answer_of_of_is_asked_again() {
        struct Counting(std::rc::Rc<Cell<u32>>);
        impl Of for Counting {
            fn of(&self, paths: &[String]) -> Result<Vec<Found>, String> {
                self.0.set(self.0.get() + 1);
                Ok(paths
                    .iter()
                    .map(|p| Found {
                        kind: "alien".to_owned(),
                        number: 33,
                        path: p.clone(),
                    })
                    .collect())
            }
        }
        let calls = std::rc::Rc::new(Cell::new(0));
        let fake = FakeOrigin {
            of: Some(Box::new(Counting(std::rc::Rc::clone(&calls)))),
            ..FakeOrigin::default()
        };
        let kinds = [ticket()];
        let ids = Ids::new(&fake, &kinds, Says::default());
        let paths = vec!["tickets/open/0033-new.md".to_owned()];
        assert!(ids.of(&paths, &kinds[0]).is_err());
        assert!(ids.of(&paths, &kinds[0]).is_err(), "never taken for no id");
        assert_eq!(calls.get(), 2);
    }

    #[test]
    fn open_s_json_is_a_list_or_an_object_that_says_it_isnt_whole() {
        let list = parse_open(
            r#"[{"head": "o/r:b", "paths": ["a"], "complete": false, "name": "PR #1"},
               {"head": "o/r:c", "paths": []}]"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert!(list.complete);
        assert_eq!(list.changes[0].label(), "PR #1");
        assert!(!list.changes[0].complete && list.changes[1].complete);
        assert_eq!(list.changes[1].label(), "the open change from o/r:c");
        let cut =
            parse_open(r#"{"changes": [], "complete": false}"#).unwrap_or_else(|e| panic!("{e}"));
        assert!(!cut.complete);
        assert!(parse_open(r#"[{"head": "nobranch", "paths": []}]"#).is_err());
        assert!(parse_open(r#"[{"head": "o/r:b"}]"#).is_err());
        assert!(parse_open("{}").is_err());
        assert!(parse_open("not json").is_err());
    }
}
