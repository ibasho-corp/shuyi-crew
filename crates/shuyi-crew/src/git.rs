//! Running git in a worktree, for the few questions the live state asks
//! it. A failure is an error naming the command and git's reason. A
//! network call (`push`, `fetch`, `ls-remote`) runs under the network
//! deadline (ticket 0024, [`crate::deadline`]), and a push that runs the
//! project's pre-push hook under its own (ticket 0198).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use crate::deadline;

/// A `git` to run in `dir`, the one way this crate starts git:
///
/// - `GIT_OPTIONAL_LOCKS=0`: a read (`status`, `diff`) never takes
///   `index.lock` to refresh the index, so it can't make another
///   process's `git add` in the same worktree fail on the lock (ticket
///   0033). A git that writes still takes the locks it needs.
/// - `GIT_TERMINAL_PROMPT=0` and no standard input: it never prompts for
///   a password, so a push that needs one fails instead of waiting. A
///   stalled connection is no prompt: [`finish`] runs it under a deadline.
pub fn command(dir: &Path) -> Command {
    let mut git = crate::process::command("git");
    git.current_dir(dir)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null());
    git
}

/// Runs `git args` in `dir` ([`command`], [`finish`]).
pub fn run(dir: &Path, args: &[&str]) -> Result<Output, String> {
    finish(command(dir).args(args), args)
}

/// [`run`], with `input` on git's standard input.
pub fn run_with(dir: &Path, args: &[&str], input: &str) -> Result<Output, String> {
    let (read, mut write) =
        std::io::pipe().map_err(|e| format!("`git {}` got no input: {e}", args.join(" ")))?;
    std::thread::scope(|scope| {
        // Beside git, which answers while it reads. When git ends early,
        // the pipe closes and the write fails: git's exit says why.
        scope.spawn(move || write.write_all(input.as_bytes()));
        // It holds the pipe's other end, so it is dropped here, before the
        // scope waits for the writer.
        let mut git = command(dir);
        finish(git.args(args).stdin(read), args)
    })
}

/// Runs `git`, a [`command`] given `args`, to its end: a network call
/// ([`is_network`]) for at most its deadline ([`limit`]), then stopped with
/// [`deadline::timed_out`]'s error naming it; any other call as it goes.
/// Every git this crate starts ends here.
pub fn finish(git: &mut Command, args: &[&str]) -> Result<Output, String> {
    let dir = git.get_current_dir().map(Path::to_path_buf);
    let has_hook = || pre_push_hook(dir.as_deref().unwrap_or_else(|| Path::new(".")));
    let name = format!("`git {}`", args.join(" "));
    match limit(args, has_hook) {
        // Its own time is without end; what bounds its thread's calls still
        // ends it.
        Limit::Unbounded if deadline::is_bound() => deadline::output(git, u64::MAX, &name),
        Limit::Unbounded => {
            let _told = deadline::tell(&name, u64::MAX);
            git.output().map_err(|e| format!("`git` didn't run: {e}"))
        }
        Limit::Network => {
            let _ends = deadline::finishing(WRITES);
            deadline::output(git, deadline::get().network_git, &name).map_err(|e| {
                if is_push(args) && deadline::is_timed_out(&e) {
                    format!("{e} (its limit is `deadlines.network_git_secs`)")
                } else {
                    e
                }
            })
        }
        Limit::Hooked => deadline::hooked_push(git, &name),
    }
}

/// The output of `git args` in `dir`, a network call, by `end` at the
/// latest and never past its own deadline.
pub fn text_by(dir: &Path, args: &[&str], end: Instant) -> Result<String, String> {
    let name = format!("`git {}`", args.join(" "));
    let left = end.saturating_duration_since(Instant::now());
    if left.is_zero() {
        return Err(format!("no time was left for {name}"));
    }
    let within = left.as_secs().clamp(1, deadline::get().network_git.max(1));
    let out = deadline::output(command(dir).args(args), within, &name)?;
    if out.status.success() {
        return Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned());
    }
    Err(failed(args, &out))
}

/// How long a fetch still has once its thread's calls are stopped: one
/// stopped as it writes a ref would leave it locked for every later one.
const WRITES: std::time::Duration = std::time::Duration::from_secs(5);

/// What bounds a git call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Limit {
    /// It reaches no remote: nothing.
    Unbounded,
    /// `deadlines.network_git_secs`.
    Network,
    /// A push that runs the project's pre-push hook: `deadlines.push_secs`.
    Hooked,
}

/// What bounds `git args`: the one place that decides it (ticket 0198). A
/// push skips the hooks (`--no-verify`) or is [`Limit::Hooked`] wherever
/// `has_hook` says the clone has one, so none runs a hook under the short
/// deadline.
fn limit(args: &[&str], has_hook: impl FnOnce() -> bool) -> Limit {
    if !is_network(args) {
        Limit::Unbounded
    } else if is_push(args) && !args.contains(&"--no-verify") && has_hook() {
        Limit::Hooked
    } else {
        Limit::Network
    }
}

/// Whether a push from `dir` runs a pre-push hook, by git's own answer:
/// `git hook list`, or, for a git without it, the file where git says its
/// hooks are (`core.hooksPath` counts). When git can't say, it may.
pub fn pre_push_hook(dir: &Path) -> bool {
    match run(dir, &["hook", "list", "pre-push"]).map(|o| o.status.code()) {
        Ok(Some(0)) => return true,
        Ok(Some(1)) => return false,
        _ => {}
    }
    let args = [
        "rev-parse",
        "--path-format=absolute",
        "--git-path",
        "hooks/pre-push",
    ];
    text(dir, &args).map_or(true, |path| runs_as_hook(Path::new(&path)))
}

/// Whether git runs the file at `path` as a hook: on Unix it ignores one
/// that isn't executable.
fn runs_as_hook(path: &Path) -> bool {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        path.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        path.is_file()
    }
}

/// `git args` past any `-c <name>=<value>`: its subcommand first.
fn subcommand<'a, 'b>(args: &'a [&'b str]) -> &'a [&'b str] {
    let mut rest = args;
    while let ["-c", _, tail @ ..] = rest {
        rest = tail;
    }
    rest
}

/// Whether `git args` is a push.
fn is_push(args: &[&str]) -> bool {
    subcommand(args).first() == Some(&"push")
}

/// Whether `git args` reaches a remote: its subcommand, past any `-c
/// <name>=<value>`, is one that talks to one.
pub fn is_network(args: &[&str]) -> bool {
    let rest = subcommand(args);
    matches!(
        rest.first(),
        Some(&("push" | "fetch" | "ls-remote" | "pull" | "clone"))
    ) || matches!(rest, ["remote", "update" | "prune" | "show", ..])
}

/// `git args`'s standard output, trimmed; an exit other than 0 is an error.
pub fn text(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = run(dir, args)?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(failed(args, &out))
    }
}

/// Why a git command failed: its first `fatal:` line, else the last line
/// of its standard error but git's closing "failed to push some refs",
/// else its exit status.
pub fn reason(out: &Output) -> String {
    let text = String::from_utf8_lossy(&out.stderr);
    let mut lines = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with("error: failed to push some refs"));
    lines
        .clone()
        .find(|l| l.starts_with("fatal:"))
        .or_else(|| lines.next_back())
        .map_or_else(|| out.status.to_string(), str::to_owned)
}

/// The common directories git named to this process, by the absolute folder
/// it was asked about (ticket 0196). This is the only answer of git's kept
/// for a process: a branch, a commit or a worktree's root can change while
/// it runs, so none is ever kept here.
static COMMON_DIRS: Mutex<BTreeMap<PathBuf, PathBuf>> = Mutex::new(BTreeMap::new());

/// Keeps `common` as the common directory of the folder `dir`.
fn remember_common_dir(dir: &Path, common: &Path) {
    if let Ok(dir) = std::path::absolute(dir) {
        COMMON_DIRS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(dir, common.to_path_buf());
    }
}

/// Forgets the common directories kept so far: for a process that serves
/// for hours (the MCP server), before each answer, since a folder can come
/// to lie in another clone meanwhile while the first one's is still there.
pub fn forget_common_dirs() {
    COMMON_DIRS
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clear();
}

/// The clone's common directory, which every worktree of it shares. Git is
/// asked once a process for a folder; a failure isn't kept, nor an answer
/// whose directory is gone.
pub fn common_dir(dir: &Path) -> Result<PathBuf, String> {
    let known = std::path::absolute(dir).ok().and_then(|dir| {
        COMMON_DIRS
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(&dir)
            .cloned()
    });
    if let Some(common) = known.filter(|c| c.is_dir()) {
        return Ok(common);
    }
    let common = text(
        dir,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
    .map(PathBuf::from)?;
    remember_common_dir(dir, &common);
    Ok(common)
}

/// The root of the worktree `dir` is in.
pub fn toplevel(dir: &Path) -> Result<String, String> {
    text(dir, &["rev-parse", "--show-toplevel"])
}

/// What a run is told when `HEAD` is detached.
pub const DETACHED: &str = "HEAD is detached here: a run works on a branch";

/// The branch checked out in `dir`'s worktree, `None` when `HEAD` is
/// detached. Only `symbolic-ref --quiet` exiting 1 means detached: any
/// other failure (git missing, not a repository, a `safe.directory`
/// refusal) is an error carrying git's reason.
pub fn current_branch(dir: &Path) -> Result<Option<String>, String> {
    let args = ["symbolic-ref", "--quiet", "--short", "HEAD"];
    let out = run(dir, &args)?;
    match out.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())),
        Some(1) => Ok(None),
        _ => Err(failed(&args, &out)),
    }
}

/// The branch checked out in `dir`'s worktree; a detached `HEAD` is an
/// error ([`DETACHED`]), since a run works on a branch.
pub fn branch(dir: &Path) -> Result<String, String> {
    current_branch(dir)?.ok_or_else(|| DETACHED.to_owned())
}

/// The commit `HEAD` is at, `None` on a branch with no commit yet. Only
/// `rev-parse --verify --quiet` exiting 1 means no commit; any other
/// failure is an error.
pub fn head(dir: &Path) -> Result<Option<String>, String> {
    let args = ["rev-parse", "--verify", "--quiet", "HEAD"];
    let out = run(dir, &args)?;
    match out.status.code() {
        Some(0) => Ok(Some(String::from_utf8_lossy(&out.stdout).trim().to_owned())),
        Some(1) => Ok(None),
        _ => Err(failed(&args, &out)),
    }
}

/// The branch checked out, `None` when `HEAD` is detached, and the commit
/// `HEAD` is at, as one git process read both.
pub type At = (Option<String>, String);

/// What `rev-parse HEAD --abbrev-ref=loose HEAD` printed: the commit, then
/// the branch, shortened as `symbolic-ref --short` shortens it, or `HEAD`
/// when detached (a branch of that name is printed `heads/HEAD`). `None`
/// for anything else.
fn read_at(commit: &str, name: &str) -> Option<At> {
    let full = is_commit_id(commit) && !name.is_empty();
    full.then(|| ((name != "HEAD").then(|| name.to_owned()), commit.to_owned()))
}

/// Whether `id` is a full commit id, whose meaning no ref can move.
pub fn is_commit_id(id: &str) -> bool {
    matches!(id.len(), 40 | 64) && id.bytes().all(|b| b.is_ascii_hexdigit())
}

/// [`current_branch`] and [`head`] in one process (ticket 0196). `None`
/// when that process can't answer for both (a branch with no commit, no
/// repository, a failing git): the two calls then say which it is.
pub fn at(dir: &Path) -> Option<At> {
    let out = run(dir, &["rev-parse", "HEAD", "--abbrev-ref=loose", "HEAD"]).ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = text.lines().collect();
    match lines[..] {
        [commit, name] => read_at(commit, name),
        _ => None,
    }
}

/// The branch checked out in `dir`'s worktree ([`DETACHED`] is an error)
/// and the commit `HEAD` is at, `None` on a branch with no commit yet:
/// [`branch`] and [`head`], in one process where it can answer.
pub fn branch_and_head(dir: &Path) -> Result<(String, Option<String>), String> {
    match at(dir) {
        Some((Some(branch), head)) => Ok((branch, Some(head))),
        Some((None, _)) => Err(DETACHED.to_owned()),
        None => Ok((branch(dir)?, head(dir)?)),
    }
}

/// The worktree a folder is in, as one git process read it (ticket 0196).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Place {
    /// Its root, as [`toplevel`] gives it.
    pub root: PathBuf,
    /// Its clone's common directory, as [`common_dir`] gives it.
    pub common: PathBuf,
    /// Its branch and commit when it was read; `None` when that process
    /// couldn't say both (a branch with no commit yet).
    pub at: Option<At>,
}

/// The [`Place`] of `dir`; `None` when it is in no worktree, an error only
/// when git doesn't run.
pub fn place(dir: &Path) -> Result<Option<Place>, String> {
    // `--path-format` rules what follows it: the root is printed as
    // [`toplevel`]'s is.
    let args = [
        "rev-parse",
        "--show-toplevel",
        "--path-format=absolute",
        "--git-common-dir",
        "HEAD",
        "--abbrev-ref=loose",
        "HEAD",
    ];
    let out = run(dir, &args)?;
    let text = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = text.lines().collect();
    let (root, common, at) = match lines[..] {
        // It ended before the root: no worktree here.
        [] => return Ok(None),
        [root, common, commit, name] if out.status.success() => (
            root.to_owned(),
            PathBuf::from(common),
            read_at(commit, name),
        ),
        // `HEAD` has no commit: git printed the folders, then failed.
        [root, common] | [root, common, "HEAD"] if !out.status.success() => {
            (root.to_owned(), PathBuf::from(common), None)
        }
        // A path with a newline in it: each asked on its own.
        _ => (toplevel(dir)?, common_dir(dir)?, None),
    };
    if root.is_empty() {
        return Ok(None);
    }
    let root = PathBuf::from(root);
    remember_common_dir(dir, &common);
    remember_common_dir(&root, &common);
    Ok(Some(Place { root, common, at }))
}

/// Whether the branch `name` exists in this clone ([`has_ref`]).
pub fn has_branch(dir: &Path, name: &str) -> Result<bool, String> {
    has_ref(dir, &format!("refs/heads/{name}"))
}

/// Whether the ref `name` (a full name) exists in this clone. Only
/// `show-ref --exists` exiting 2 means absent: a broken ref (exit 1), a
/// repository git can't open, or a git older than 2.43 that lacks
/// `--exists` is an error. (`--verify --quiet` exits 1 for a missing ref
/// and a broken one alike.)
pub fn has_ref(dir: &Path, name: &str) -> Result<bool, String> {
    let args = ["show-ref", "--exists", name];
    let out = run(dir, &args)?;
    match out.status.code() {
        Some(0) => Ok(true),
        Some(2) => Ok(false),
        _ => Err(failed(&args, &out)),
    }
}

/// The clone's branches, and `origin`'s as last fetched, read by one git at
/// one moment (ticket 0264), so a watcher's pass over many runs asks for
/// them once. It only ever says that a ref is there: git leaves a broken
/// one out of the list, so a name it doesn't have is asked for on its own.
#[derive(Debug, Default)]
pub struct Refs {
    /// Each ref's full name, and the commit it is at.
    at: BTreeMap<String, String>,
    /// What each name not in `at` was found to be.
    asked: RefCell<BTreeMap<String, Result<String, String>>>,
}

impl Refs {
    /// The refs of the clone `dir` is in; none when git can't list them,
    /// and each is asked for on its own then.
    pub fn read(dir: &Path) -> Self {
        let args = [
            "for-each-ref",
            "--format=%(refname) %(objectname)",
            "refs/heads",
            "refs/remotes/origin",
            // `origin/<name>` names one of these first.
            "refs/origin",
            "refs/tags/origin",
        ];
        let listed = text(dir, &args).unwrap_or_default();
        let at = listed
            .lines()
            .filter_map(|l| l.split_once(' '))
            .map(|(name, commit)| (name.to_owned(), commit.to_owned()))
            .collect();
        Self {
            at,
            asked: RefCell::default(),
        }
    }

    /// [`has_branch`], with no git when it was listed.
    pub fn has_branch(&self, dir: &Path, name: &str) -> Result<bool, String> {
        if self.at.contains_key(&format!("refs/heads/{name}")) {
            return Ok(true);
        }
        has_branch(dir, name)
    }

    /// The commit `s` names: the branch `refs/heads/<s>` when there is
    /// one, else `s` as given (the base). One git can't read is an error
    /// naming it.
    pub fn commit(&self, dir: &Path, s: &str) -> Result<String, String> {
        if let Some(commit) = self.listed(s) {
            return Ok(commit.clone());
        }
        if let Some(known) = self.asked.borrow().get(s) {
            return known.clone();
        }
        let found = commit_of(dir, s);
        self.asked.borrow_mut().insert(s.to_owned(), found.clone());
        found
    }

    fn listed(&self, s: &str) -> Option<&String> {
        let at = |folder: &str| self.at.get(&format!("refs/{folder}{s}"));
        at("heads/").or_else(|| {
            let first = at("").is_some() || at("tags/").is_some();
            at("remotes/").filter(|_| !first)
        })
    }
}

/// The commit `s` names, asked of git ([`Refs::commit`]).
fn commit_of(dir: &Path, s: &str) -> Result<String, String> {
    let name = if has_branch(dir, s)? {
        format!("refs/heads/{s}")
    } else {
        s.to_owned()
    };
    let args = [
        "rev-parse",
        "--verify",
        "--quiet",
        &format!("{name}^{{commit}}"),
    ];
    let out = run(dir, &args)?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(format!(
            "`{s}` is no commit here (a branch deleted since the runs were read?): \
             `git {}` exited {}",
            args.join(" "),
            out.status
                .code()
                .map_or_else(|| "on a signal".to_owned(), |c| c.to_string())
        ))
    }
}

/// Whether the clone has the remote `name`. Only `remote get-url` exiting
/// 2 ("no such remote") means absent; any other failure is an error.
/// (`config --get` would answer "absent" outside a repository, reading
/// the global configuration only.)
pub fn has_remote(dir: &Path, name: &str) -> Result<bool, String> {
    let args = ["remote", "get-url", name];
    let out = run(dir, &args)?;
    match out.status.code() {
        Some(0) => Ok(true),
        Some(2) => Ok(false),
        _ => Err(failed(&args, &out)),
    }
}

/// Fetches `remote`'s branch `main` into `refs/remotes/<remote>/<main>`,
/// and nothing else (ticket 0019, probed on Git 2.55): the destination is
/// explicit, since a bare `git fetch <remote> <main>` moves the
/// remote-tracking branch only when the configured fetch refspec covers
/// it, and succeeds without moving it when not; `--no-tags`, or git also
/// creates the tags that point into what it fetched;
/// `--no-recurse-submodules`, or a fetched commit that moves a populated
/// submodule makes git fetch that submodule too, failing when its remote
/// can't be reached though `<remote>/<main>` moved; and
/// `--no-write-fetch-head`, so it leaves `FETCH_HEAD` alone.
pub fn fetch_main(dir: &Path, remote: &str, main: &str) -> Result<(), String> {
    fetch_branches(dir, remote, &[main.to_owned()])
}

/// How many branches one fetch of [`fetch_branches`] names, so its
/// command line stays short on every platform.
const FETCH_CHUNK: usize = 64;

/// Fetches each of `remote`'s branches `branches` into
/// `refs/remotes/<remote>/<branch>`, forced as a remote-tracking branch
/// is, as [`fetch_main`] fetches `main` (ticket 0020): an explicit
/// destination, no tag, no submodule, no `FETCH_HEAD`. A branch `remote`
/// doesn't have fails the fetch.
pub fn fetch_branches(dir: &Path, remote: &str, branches: &[String]) -> Result<(), String> {
    for chunk in branches.chunks(FETCH_CHUNK) {
        let specs: Vec<String> = chunk
            .iter()
            .map(|b| format!("+refs/heads/{b}:refs/remotes/{remote}/{b}"))
            .collect();
        let mut args = vec![
            "fetch",
            "--quiet",
            "--no-recurse-submodules",
            "--no-write-fetch-head",
            "--no-tags",
            remote,
        ];
        args.extend(specs.iter().map(String::as_str));
        text(dir, &args)?;
    }
    Ok(())
}

/// The error of `git args` that failed: the command and git's reason.
fn failed(args: &[&str], out: &Output) -> String {
    format!("`git {}` failed: {}", args.join(" "), reason(out))
}

/// The paths staged in the worktree whose root is `root`: added, changed,
/// deleted, both sides of a rename. During a merge, only the branch's own:
/// never one the merge brings in ([`Merging`], ticket 0145).
pub fn staged(root: &Path) -> Result<Vec<String>, String> {
    let mut paths = names(
        root,
        &["diff", "--cached", "--name-only", "--no-renames", "-z"],
    )?;
    if let Some(merging) = Merging::of(root)? {
        paths.retain(|p| !merging.brings(p));
    }
    Ok(paths)
}

/// The paths `git args` prints, each ended by a NUL.
fn names(dir: &Path, args: &[&str]) -> Result<Vec<String>, String> {
    let out = run(dir, args)?;
    if !out.status.success() {
        return Err(failed(args, &out));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect())
}

/// A merge in progress in a worktree (`MERGE_HEAD` exists), read against
/// its index (ticket 0145).
#[derive(Debug)]
pub struct Merging {
    /// For each commit being merged, the paths whose staged entry, content
    /// and file mode, isn't that commit's; an unmerged path is in each.
    differs: Vec<BTreeSet<String>>,
}

impl Merging {
    /// The merge in progress in the worktree whose root is `root`; `None`
    /// without one, which starts no git process.
    pub fn of(root: &Path) -> Result<Option<Self>, String> {
        let heads = merge_heads(root)?;
        if heads.is_empty() {
            return Ok(None);
        }
        let mut differs = Vec::new();
        for head in &heads {
            let args = [
                "diff-index",
                "--cached",
                "--name-only",
                "--no-renames",
                "--ignore-submodules=none",
                "-z",
                head,
                "--",
            ];
            differs.push(names(root, &args)?.into_iter().collect());
        }
        Ok(Some(Self { differs }))
    }

    /// Whether `path`, which the index changes from `HEAD`, came in with
    /// the merge: its staged entry is a merged commit's own (absent from
    /// both, when that commit deleted it).
    pub fn brings(&self, path: &str) -> bool {
        self.differs.iter().any(|d| !d.contains(path))
    }
}

/// The commits that the merge in progress in the worktree whose root is
/// `root` brings; none without one. It starts no git process.
pub fn merge_heads(root: &Path) -> Result<Vec<String>, String> {
    let file = git_dir(root)?.join("MERGE_HEAD");
    match std::fs::read_to_string(&file) {
        Ok(text) => Ok(text
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(format!("`{}` can't be read: {e}", file.display())),
    }
}

/// The git directory of the worktree whose root is `root`, read from its
/// `.git` (a folder, or a linked worktree's `gitdir: <path>` file) so that
/// a commit's hook starts no process for it (ticket 0196); git is asked
/// only when there is neither.
fn git_dir(root: &Path) -> Result<PathBuf, String> {
    let dot = root.join(".git");
    if dot.is_dir() {
        return Ok(dot);
    }
    if let Ok(text) = std::fs::read_to_string(&dot)
        && let Some(dir) = text.strip_prefix("gitdir: ")
    {
        return Ok(root.join(dir.trim_end_matches(['\r', '\n'])));
    }
    text(root, &["rev-parse", "--path-format=absolute", "--git-dir"])
        .map(|dir| PathBuf::from(dir.trim()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `GIT_OPTIONAL_LOCKS` a git started by `git` sees: an alias
    /// that prints it.
    fn optional_locks(git: &mut Command) -> String {
        let out = git
            .args([
                "-c",
                "alias.optional=!echo \"[$GIT_OPTIONAL_LOCKS]\"",
                "optional",
            ])
            .output()
            .unwrap_or_else(|e| panic!("git runs: {e}"));
        assert!(out.status.success(), "{}", reason(&out));
        String::from_utf8_lossy(&out.stdout).trim().to_owned()
    }

    fn here() -> &'static Path {
        Path::new(env!("CARGO_MANIFEST_DIR"))
    }

    /// A fresh folder `name` outside every repository, so git run in it
    /// fails: "not a git repository", exit 128.
    fn not_a_repository(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("shuyi-crew-git-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        dir
    }

    /// A repository with one commit on `main`, a remote `origin`, and a
    /// branch `broken` whose loose ref holds garbage.
    fn repository(name: &str) -> PathBuf {
        let dir = not_a_repository(name);
        for args in [
            &["init", "--quiet", "--initial-branch=main"][..],
            &[
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@example.invalid",
                "-c",
                "commit.gpgsign=false",
                "commit",
                "--quiet",
                "--allow-empty",
                "-m",
                "start",
            ],
            &[
                "remote",
                "add",
                "origin",
                "https://example.invalid/origin.git",
            ],
        ] {
            let out = run(&dir, args).unwrap_or_else(|e| panic!("{e}"));
            assert!(out.status.success(), "git {args:?}: {}", reason(&out));
        }
        let common = common_dir(&dir).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(common.join("refs/heads/broken"), "garbage\n")
            .unwrap_or_else(|e| panic!("{e}"));
        dir
    }

    // Guard of ticket 0013: no probe reads git's failure as "absent" or
    // "detached". Each answers for a present name, an absent one, and a
    // git that fails (a folder that isn't a repository).
    #[test]
    fn every_probe_tells_absent_from_a_failing_git() {
        let repo = repository("probes");
        assert_eq!(has_branch(&repo, "main"), Ok(true));
        assert_eq!(has_branch(&repo, "nope"), Ok(false));
        assert_eq!(has_ref(&repo, "refs/heads/main"), Ok(true));
        assert_eq!(has_ref(&repo, "refs/shuyi-crew/nope"), Ok(false));
        assert_eq!(has_remote(&repo, "origin"), Ok(true));
        assert_eq!(has_remote(&repo, "nope"), Ok(false));
        assert_eq!(current_branch(&repo), Ok(Some("main".to_owned())));
        assert_eq!(branch(&repo), Ok("main".to_owned()));
        assert!(matches!(head(&repo), Ok(Some(h)) if h.len() >= 40));

        // A broken ref is an error, never "absent".
        let broken = has_branch(&repo, "broken");
        assert!(broken.is_err(), "{broken:?}");
        let broken = has_ref(&repo, "refs/heads/broken");
        assert!(
            broken.as_ref().is_err_and(|e| e.contains("show-ref")),
            "{broken:?}"
        );

        // Detached is `Ok(None)`; `branch` says so.
        let out = run(&repo, &["switch", "--quiet", "--detach"]).unwrap_or_else(|e| panic!("{e}"));
        assert!(out.status.success(), "{}", reason(&out));
        assert_eq!(current_branch(&repo), Ok(None));
        assert_eq!(branch(&repo), Err(DETACHED.to_owned()));

        let none = not_a_repository("none");
        let not_a_repo = |r: Result<String, String>| {
            assert!(
                r.as_ref()
                    .is_err_and(|e| e.contains("not a git repository")),
                "{r:?}"
            );
        };
        not_a_repo(has_branch(&none, "main").map(|b| b.to_string()));
        not_a_repo(has_ref(&none, "refs/heads/main").map(|b| b.to_string()));
        not_a_repo(has_remote(&none, "origin").map(|b| b.to_string()));
        not_a_repo(current_branch(&none).map(|b| format!("{b:?}")));
        not_a_repo(branch(&none));
        not_a_repo(head(&none).map(|h| format!("{h:?}")));
        let _ = std::fs::remove_dir_all(&repo);
        let _ = std::fs::remove_dir_all(&none);
    }

    /// Runs `git args` in `dir`, which must pass.
    fn ok(dir: &Path, args: &[&str]) {
        let out = run(dir, args).unwrap_or_else(|e| panic!("{e}"));
        assert!(out.status.success(), "git {args:?}: {}", reason(&out));
    }

    // Ticket 0196: the one call for the branch and the commit says what the
    // two calls say, or nothing, and then the two decide.
    #[test]
    fn one_call_says_what_the_two_say_of_the_branch_and_the_commit() {
        let two = |dir: &Path| (current_branch(dir), head(dir));
        let repo = repository("at");
        let same = |what: &str| {
            let (branch, head) = two(&repo);
            let both = branch.and_then(|b| head.map(|h| (b, h)));
            let one = at(&repo).map(|(b, h)| (b, Some(h)));
            assert_eq!(one, both.ok(), "{what}");
            let place = place(&repo).ok().flatten();
            assert_eq!(place.as_ref().and_then(|p| p.at.clone()), at(&repo));
            assert_eq!(
                place.map(|p| p.root.to_string_lossy().into_owned()),
                toplevel(&repo).ok(),
                "{what}"
            );
        };
        same("a branch");
        assert!(matches!(at(&repo), Some((Some(b), _)) if b == "main"));
        // A name a tag has too: both shorten it alike.
        ok(&repo, &["tag", "main"]);
        same("a branch with a tag's name");
        ok(&repo, &["switch", "--quiet", "-c", "some/branch"]);
        same("a branch in a folder");
        assert!(matches!(branch_and_head(&repo), Ok((b, Some(_))) if b == "some/branch"));
        ok(&repo, &["switch", "--quiet", "--detach"]);
        same("a detached `HEAD`");
        assert!(matches!(at(&repo), Some((None, _))));
        assert_eq!(branch_and_head(&repo), Err(DETACHED.to_owned()));

        // A branch with no commit: the one call can't say, the two do.
        ok(&repo, &["switch", "--quiet", "--orphan", "fresh"]);
        assert_eq!(at(&repo), None);
        assert_eq!(two(&repo), (Ok(Some("fresh".to_owned())), Ok(None)));
        assert_eq!(branch_and_head(&repo), Ok(("fresh".to_owned(), None)));
        let fresh = place(&repo).ok().flatten();
        assert!(
            matches!(&fresh, Some(p) if p.at.is_none()
                && Ok(p.root.to_string_lossy().into_owned()) == toplevel(&repo)),
            "{fresh:?}"
        );

        let none = not_a_repository("at-none");
        assert_eq!(at(&none), None);
        assert_eq!(place(&none), Ok(None));
        let failed = branch_and_head(&none);
        assert!(
            failed
                .as_ref()
                .is_err_and(|e| e.contains("not a git repository")),
            "{failed:?}"
        );
        let _ = std::fs::remove_dir_all(&repo);
        let _ = std::fs::remove_dir_all(&none);
    }

    // Ticket 0196: the common directory is kept by the folder asked about,
    // and only once git has named one that is there.
    #[test]
    fn the_common_dir_is_kept_by_folder_and_only_when_git_named_it() {
        let dir = not_a_repository("common");
        assert!(common_dir(&dir).is_err());
        ok(&dir, &["init", "--quiet", "--initial-branch=main"]);
        let first = common_dir(&dir).unwrap_or_else(|e| panic!("{e}"));
        assert!(first.is_dir(), "{first:?}");
        assert!(same_file(&first, &dir.join(".git")), "{first:?}");
        assert_eq!(common_dir(&dir), Ok(first.clone()));

        // Another clone gets its own.
        let other = repository("common-other");
        let second = common_dir(&other).unwrap_or_else(|e| panic!("{e}"));
        assert!(same_file(&second, &other.join(".git")), "{second:?}");
        assert_ne!(first, second);
        assert_eq!(common_dir(&dir), Ok(first));

        // One that is gone is asked for again, and is an error.
        let _ = std::fs::remove_dir_all(dir.join(".git"));
        assert!(common_dir(&dir).is_err());
        let _ = std::fs::remove_dir_all(&dir);
        let _ = std::fs::remove_dir_all(&other);
    }

    fn same_file(a: &Path, b: &Path) -> bool {
        a.canonicalize().ok() == b.canonicalize().ok()
    }

    // Guard of ticket 0196: a branch or a commit kept for the process
    // outlives a fetch, a commit or a switch. The common directories are
    // the one `static` answer of git's; a new one that keeps any is added
    // here only once nothing can change it.
    #[test]
    fn no_static_keeps_an_answer_of_gits_but_the_common_dirs() {
        let text = include_str!("git.rs");
        let statics: Vec<&str> = text
            .lines()
            .map(str::trim)
            .filter(|l| l.starts_with("static ") || l.starts_with("pub static "))
            .collect();
        assert_eq!(statics.len(), 1, "{statics:?}");
        assert!(statics[0].starts_with("static COMMON_DIRS:"), "{statics:?}");
    }

    // Ticket 0024: each call that reaches a remote runs under the network
    // deadline; no local one does.
    #[test]
    fn only_a_call_that_reaches_a_remote_is_a_network_call() {
        for args in [
            &["push", "--porcelain", "origin", "a:b"][..],
            &["fetch", "--no-tags", "origin", "main"],
            &["ls-remote", "origin", "refs/x"],
            &["-c", "protocol.version=2", "fetch", "origin"],
            &["pull"],
            &["clone", "x", "y"],
            &["remote", "update"],
        ] {
            assert!(is_network(args), "{args:?}");
        }
        for args in [
            &["show-ref", "--exists", "refs/heads/push"][..],
            &["remote", "get-url", "origin"],
            &["rev-parse", "HEAD"],
            &["-c", "rebase.updateRefs=false", "rebase", "main"],
            &["commit-tree", "t", "-m", "fetch"],
            &[],
        ] {
            assert!(!is_network(args), "{args:?}");
        }
    }

    #[test]
    fn a_push_skips_the_hooks_or_has_time_for_them() {
        let bound = |args: &[&str], hook| limit(args, || hook);
        for push in [
            &["push", "--quiet", "origin", "a:b"][..],
            &["-c", "push.default=simple", "push", "origin", "a"],
        ] {
            assert_eq!(bound(push, true), Limit::Hooked, "{push:?}");
            assert_eq!(bound(push, false), Limit::Network, "{push:?}");
        }
        let skips = ["push", "--no-verify", "origin", "a:b"];
        assert_eq!(bound(&skips, true), Limit::Network);
        assert_eq!(bound(&["fetch", "origin"], true), Limit::Network);
        assert_eq!(bound(&["status"], true), Limit::Unbounded);
    }

    // Ticket 0198: git says where the hooks are.
    #[test]
    fn a_pre_push_hook_is_found_where_git_looks_for_it() {
        let dir = repository("pre-push-hook");
        ok(&dir, &["init", "--quiet"]);
        let hooks = dir.join("elsewhere");
        std::fs::create_dir_all(&hooks).unwrap_or_else(|e| panic!("{e}"));
        ok(
            &dir,
            &["config", "core.hooksPath", &hooks.to_string_lossy()],
        );
        assert!(!pre_push_hook(&dir));
        let hook = hooks.join("pre-push");
        assert!(!runs_as_hook(&hook));
        std::fs::write(&hook, "#!/bin/sh\nexit 0\n").unwrap_or_else(|e| panic!("{e}"));
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt as _;
            // Git ignores one that isn't executable.
            assert!(!runs_as_hook(&hook) && !pre_push_hook(&dir));
            std::fs::set_permissions(&hook, std::fs::Permissions::from_mode(0o755))
                .unwrap_or_else(|e| panic!("{e}"));
        }
        assert!(runs_as_hook(&hook) && pre_push_hook(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The string literals of the innermost `[...]` around `at` in `text`,
    /// if `at` is in one.
    fn list_around(text: &str, at: usize) -> Option<Vec<&str>> {
        let (mut depth, mut open) = (0, None);
        for (i, c) in text[..at].char_indices().rev() {
            match c {
                ']' => depth += 1,
                '[' if depth == 0 => {
                    open = Some(i);
                    break;
                }
                '[' => depth -= 1,
                ';' | '{' if depth == 0 => return None,
                _ => {}
            }
        }
        let list = &text[open? + 1..];
        let list = &list[..list.find(']')?];
        Some(list.split('"').skip(1).step_by(2).collect())
    }

    // Guard of ticket 0198: a push that runs the project's hook under the
    // network deadline is stopped while the hook still works. Each push
    // written in the crate is one `limit` knows as a push, and every git is
    // run by `finish`, which asks it (`claim.rs`'s one is a fetch).
    #[test]
    fn every_push_of_the_crate_skips_the_hooks_or_runs_under_push_secs() {
        let src = here().join("src");
        let (mut pushes, mut found) = (0, Vec::new());
        for entry in std::fs::read_dir(&src).unwrap_or_else(|e| panic!("src lists: {e}")) {
            let path = entry.unwrap_or_else(|e| panic!("src entry: {e}")).path();
            if path.extension().is_none_or(|e| e != "rs") || path.ends_with("git.rs") {
                continue;
            }
            let text = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("source reads: {e}"))
                .replace("\r\n", "\n");
            // What ships: up to the tests.
            let text = text
                .split("#[cfg(test)]\nmod tests")
                .next()
                .unwrap_or_default();
            let place = |at: usize| format!("{}:{}", path.display(), text[..at].lines().count());
            for (at, _) in text.match_indices("\"push\"") {
                let Some(args) = list_around(text, at) else {
                    continue;
                };
                pushes += 1;
                let bound = limit(&args, || true);
                let skips = args.contains(&"--no-verify") && bound == Limit::Network;
                if bound != Limit::Hooked && !skips {
                    found.push(format!("{}: {args:?} is {bound:?}", place(at)));
                }
            }
            for (at, _) in text.match_indices("git::command(") {
                let before = text[..at].trim_end();
                let fetch = before.ends_with("deadline::output(") && path.ends_with("claim.rs");
                if !before.ends_with("git::finish(") && !fetch {
                    found.push(format!("{}: not run by `git::finish`", place(at)));
                }
            }
        }
        assert!(pushes >= 3, "the pushes weren't found: {pushes}");
        assert!(
            found.is_empty(),
            "a push that may run the project's hook under the network deadline (ticket 0198): \
             run it with `git::run` or `git::finish`, `push` its subcommand: {found:#?}"
        );
    }

    // Ticket 0255: a git that reaches no remote has no deadline of its own,
    // and still ends by the one all calls share.
    #[test]
    fn a_local_git_that_hangs_ends_by_the_shared_deadline() {
        let all = deadline::share(Instant::now() + std::time::Duration::from_secs(1));
        let out = run(here(), &["-c", "alias.hang=!sleep 60", "hang"]);
        assert!(out.is_err_and(|e| deadline::is_timed_out(&e)));
        drop(all);
    }

    // Guard of ticket 0033: a read that takes `index.lock` makes another
    // process's `git add` in the same worktree fail.
    #[test]
    fn every_git_takes_no_optional_lock() {
        assert_eq!(optional_locks(&mut command(here())), "[0]");
        let out = run(
            here(),
            &[
                "-c",
                "alias.optional=!echo \"[$GIT_OPTIONAL_LOCKS]\"",
                "optional",
            ],
        )
        .unwrap_or_else(|e| panic!("git runs: {e}"));
        assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "[0]");
    }

    // Guard of ticket 0033: `command` is the one place the crate starts
    // git, so no git it starts lacks `GIT_OPTIONAL_LOCKS=0`.
    #[test]
    fn no_git_is_started_but_through_command() {
        let src = here().join("src");
        let mut found = Vec::new();
        for entry in std::fs::read_dir(&src).unwrap_or_else(|e| panic!("src lists: {e}")) {
            let path = entry.unwrap_or_else(|e| panic!("src entry: {e}")).path();
            if path.extension().is_none_or(|e| e != "rs") || path.ends_with("git.rs") {
                continue;
            }
            let text =
                std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("source reads: {e}"));
            for (n, line) in text.lines().enumerate() {
                if line.contains("::new(\"git\")") {
                    found.push(format!("{}:{}", path.display(), n + 1));
                }
            }
        }
        assert!(
            found.is_empty(),
            "git started outside `git::command`, without `GIT_OPTIONAL_LOCKS=0`: {found:?}"
        );
    }
}
