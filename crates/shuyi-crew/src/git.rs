//! Running git in a worktree, for the few questions the live state asks
//! it. A failure is an error naming the command and git's reason. A
//! network call (`push`, `fetch`, `ls-remote`) runs under the network
//! deadline (ticket 0024, [`crate::deadline`]).

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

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
    let mut git = Command::new("git");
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

/// Runs `git`, a [`command`] given `args`, to its end: a network call
/// ([`is_network`]) for at most the network deadline, then stopped with
/// [`deadline::timed_out`]'s error naming it; any other call as it goes.
/// Every git this crate starts ends here.
pub fn finish(git: &mut Command, args: &[&str]) -> Result<Output, String> {
    if is_network(args) {
        let secs = deadline::get().network_git;
        deadline::output(git, secs, &format!("`git {}`", args.join(" ")))
    } else {
        git.output().map_err(|e| format!("`git` didn't run: {e}"))
    }
}

/// Whether `git args` reaches a remote: its subcommand, past any `-c
/// <name>=<value>`, is one that talks to one.
pub fn is_network(args: &[&str]) -> bool {
    let mut rest = args;
    while let ["-c", _, tail @ ..] = rest {
        rest = tail;
    }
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

/// The clone's common directory, which every worktree of it shares.
pub fn common_dir(dir: &Path) -> Result<PathBuf, String> {
    text(
        dir,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    )
    .map(PathBuf::from)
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

/// The paths staged in `dir`'s worktree: added, changed, deleted, both
/// sides of a rename.
pub fn staged(dir: &Path) -> Result<Vec<String>, String> {
    let args = ["diff", "--cached", "--name-only", "--no-renames", "-z"];
    let out = run(dir, &args)?;
    if !out.status.success() {
        return Err(failed(&args, &out));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect())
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
