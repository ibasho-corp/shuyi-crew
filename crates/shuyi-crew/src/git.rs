//! Running git in a worktree, for the few questions the live state asks
//! it. A failure is an error naming the command and git's reason.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// A `git` to run in `dir`, the one way this crate starts git:
///
/// - `GIT_OPTIONAL_LOCKS=0`: a read (`status`, `diff`) never takes
///   `index.lock` to refresh the index, so it can't make another
///   process's `git add` in the same worktree fail on the lock (ticket
///   0033). A git that writes still takes the locks it needs.
/// - `GIT_TERMINAL_PROMPT=0` and no standard input: it never prompts for
///   a password, so a push that needs one fails instead of waiting.
pub fn command(dir: &Path) -> Command {
    let mut git = Command::new("git");
    git.current_dir(dir)
        .env("GIT_OPTIONAL_LOCKS", "0")
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null());
    git
}

/// Runs `git args` in `dir` ([`command`]).
pub fn run(dir: &Path, args: &[&str]) -> Result<Output, String> {
    command(dir)
        .args(args)
        .output()
        .map_err(|e| format!("`git` didn't run: {e}"))
}

/// `git args`'s standard output, trimmed; an exit other than 0 is an error.
pub fn text(dir: &Path, args: &[&str]) -> Result<String, String> {
    let out = run(dir, args)?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
    } else {
        Err(format!("`git {}` failed: {}", args.join(" "), reason(&out)))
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

/// The branch checked out in `dir`'s worktree; a detached `HEAD` is an
/// error, since a run works on a branch.
pub fn branch(dir: &Path) -> Result<String, String> {
    text(dir, &["symbolic-ref", "--quiet", "--short", "HEAD"])
        .map_err(|_| "HEAD is detached here: a run works on a branch".to_owned())
}

/// The commit `HEAD` is at, if any.
pub fn head(dir: &Path) -> Option<String> {
    text(dir, &["rev-parse", "--verify", "--quiet", "HEAD"]).ok()
}

/// Whether the branch `name` exists in this clone.
pub fn has_branch(dir: &Path, name: &str) -> bool {
    has_ref(dir, &format!("refs/heads/{name}"))
}

/// Whether the ref `name` (a full name) exists in this clone.
pub fn has_ref(dir: &Path, name: &str) -> bool {
    run(dir, &["show-ref", "--verify", "--quiet", name]).is_ok_and(|o| o.status.success())
}

/// Whether the clone has the remote `name`.
pub fn has_remote(dir: &Path, name: &str) -> bool {
    run(dir, &["config", "--get", &format!("remote.{name}.url")]).is_ok_and(|o| o.status.success())
}

/// The paths staged in `dir`'s worktree: added, changed, deleted, both
/// sides of a rename.
pub fn staged(dir: &Path) -> Result<Vec<String>, String> {
    let args = ["diff", "--cached", "--name-only", "--no-renames", "-z"];
    let out = run(dir, &args)?;
    if !out.status.success() {
        return Err(format!("`git {}` failed: {}", args.join(" "), reason(&out)));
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
