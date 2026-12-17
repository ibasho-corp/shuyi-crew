//! `cargo xtask crew` (ticket 0064): Shuyi Crew runs on its own
//! repository, from the checkout a session is changing.
//!
//! [`build`] runs `cargo build --locked -p shuyi-crew --bin shuyi-crew` in
//! a workspace and returns the program's absolute path, read from cargo's
//! own JSON messages, so a `CARGO_TARGET_DIR` or a `build.target-dir` is
//! followed. Cargo's progress and diagnostics go to standard error:
//! standard output carries the path alone ([`path_line`]), or, with
//! `--run`, the program's own output.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// The package, and its program, that `crew` builds.
pub const PROGRAM: &str = "shuyi-crew";

/// What `cargo xtask crew` was asked to do.
#[derive(Debug, PartialEq, Eq)]
pub enum Crew {
    /// Build, then print the program's path.
    Path,
    /// Build, then run the program with these arguments.
    Run(Vec<String>),
}

impl Crew {
    /// The words after `crew`; `None` on bad usage. `--run` takes every
    /// word after it, flags included, as the program's.
    #[must_use]
    pub fn parse(rest: &[&str]) -> Option<Self> {
        match rest {
            [] => Some(Self::Path),
            ["--run", args @ ..] => Some(Self::Run(args.iter().map(|a| (*a).to_owned()).collect())),
            _ => None,
        }
    }
}

/// The cargo to build with: the one that runs `cargo xtask` (`CARGO`), or
/// `cargo` on `PATH`.
#[must_use]
pub fn cargo() -> OsString {
    std::env::var_os("CARGO").unwrap_or_else(|| OsString::from("cargo"))
}

/// Builds [`PROGRAM`] in the workspace at `root` with `cargo`, and returns
/// the program's absolute path. Cargo's own output goes to standard error.
///
/// # Errors
///
/// When cargo can't run, the build fails, or cargo names no program.
pub fn build(cargo: &OsString, root: &Path) -> Result<PathBuf, String> {
    let out = Command::new(cargo)
        .args([
            "build",
            "--locked",
            "--package",
            PROGRAM,
            "--bin",
            PROGRAM,
            "--message-format=json-render-diagnostics",
        ])
        .current_dir(root)
        .stdin(Stdio::null())
        .stderr(Stdio::inherit())
        .output()
        .map_err(|e| format!("cargo didn't run in {}: {e}", root.display()))?;
    if !out.status.success() {
        return Err(format!(
            "`cargo build -p {PROGRAM}` failed in {} ({})",
            root.display(),
            out.status
        ));
    }
    let messages = String::from_utf8_lossy(&out.stdout);
    let path = executable(&messages)
        .ok_or_else(|| format!("cargo built no `{PROGRAM}` program in {}", root.display()))?;
    let path = if path.is_absolute() {
        path
    } else {
        root.join(path)
    };
    Ok(path)
}

/// The executable of the `shuyi-crew` bin in cargo's JSON `messages`, one
/// a line.
#[must_use]
pub fn executable(messages: &str) -> Option<PathBuf> {
    messages
        .lines()
        .filter_map(|line| serde_json::from_str::<serde_json::Value>(line).ok())
        .filter(|m| m["reason"] == "compiler-artifact")
        .filter(|m| m["target"]["name"] == PROGRAM)
        .filter(|m| {
            m["target"]["kind"]
                .as_array()
                .is_some_and(|kinds| kinds.iter().any(|k| k == "bin"))
        })
        .find_map(|m| m["executable"].as_str().map(PathBuf::from))
}

/// The one line `cargo xtask crew` prints: the path, ending in a newline;
/// `None` for a path that would print as more than one line or as
/// something other than itself (not valid Unicode).
#[must_use]
pub fn path_line(path: &Path) -> Option<String> {
    let text = path.to_str()?;
    if text.is_empty() || text.contains(['\n', '\r']) {
        return None;
    }
    Some(format!("{text}\n"))
}

/// Runs the program at `path` with `args`, its standard streams this
/// process's, and returns the exit code to leave with: its own, or 1 when
/// it has none that fits (killed by a signal, or out of `0..=255`).
///
/// # Errors
///
/// When the program can't start.
pub fn run(path: &Path, args: &[String]) -> Result<u8, String> {
    let status = Command::new(path)
        .args(args)
        .status()
        .map_err(|e| format!("{} didn't run: {e}", path.display()))?;
    Ok(status
        .code()
        .and_then(|code| u8::try_from(code).ok())
        .unwrap_or(1))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_takes_nothing_or_run_and_its_words() {
        assert_eq!(Crew::parse(&[]), Some(Crew::Path));
        assert_eq!(Crew::parse(&["--run"]), Some(Crew::Run(vec![])));
        assert_eq!(
            Crew::parse(&["--run", "status", "--json"]),
            Some(Crew::Run(vec!["status".to_owned(), "--json".to_owned()]))
        );
        assert_eq!(
            Crew::parse(&["--run", "--run"]),
            Some(Crew::Run(vec!["--run".to_owned()]))
        );
        assert_eq!(Crew::parse(&["status"]), None);
        assert_eq!(Crew::parse(&["--help"]), None);
    }

    #[test]
    fn the_path_is_one_line() {
        let line = path_line(Path::new("/w/target/debug/shuyi-crew")).unwrap_or_default();
        assert_eq!(line, "/w/target/debug/shuyi-crew\n");
        assert_eq!(line.lines().count(), 1);
        assert_eq!(path_line(Path::new("/w/a\nb")), None);
        assert_eq!(path_line(Path::new("/w/a\rb")), None);
        assert_eq!(path_line(Path::new("")), None);
    }

    #[test]
    fn the_executable_is_the_shuyi_crew_bins() {
        let messages = concat!(
            "{\"reason\":\"compiler-artifact\",\"target\":{\"name\":\"shuyi-crew\",\"kind\":[\"lib\"]},\"executable\":null}\n",
            "not json\n",
            "{\"reason\":\"compiler-artifact\",\"target\":{\"name\":\"other\",\"kind\":[\"bin\"]},\"executable\":\"/t/other\"}\n",
            "{\"reason\":\"compiler-artifact\",\"target\":{\"name\":\"shuyi-crew\",\"kind\":[\"bin\"]},\"executable\":\"/t/shuyi-crew\"}\n",
            "{\"reason\":\"build-finished\",\"success\":true}\n",
        );
        assert_eq!(executable(messages), Some(PathBuf::from("/t/shuyi-crew")));
        assert_eq!(executable("{\"reason\":\"build-finished\"}\n"), None);
    }
}
