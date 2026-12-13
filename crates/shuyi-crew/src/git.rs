//! Running git in a worktree, for the few questions the live state asks
//! it. A failure is an error naming the command and git's reason.

use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// Runs `git args` in `dir`, never prompting for a password: a push that
/// needs one fails instead of waiting.
pub fn run(dir: &Path, args: &[&str]) -> Result<Output, String> {
    Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_TERMINAL_PROMPT", "0")
        .stdin(Stdio::null())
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
