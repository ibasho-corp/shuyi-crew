//! The hand-off (ticket 0115): in a project whose `shuyi-crew.ron` names
//! `crew`, the checkout's own build of `shuyi-crew`, the `shuyi-crew` on
//! `PATH` runs that build with the same arguments and streams, and exits
//! with its code. It is how Shuyi Crew's own repository runs the code each
//! worktree is changing while every skill, hook and the Studio mod run
//! plain `shuyi-crew`.
//!
//! It never builds: a hook has a few seconds and the pane asks every few.
//! Where the build is missing it says so on standard error and runs itself;
//! where a file under `crew.sources` is newer than the build it says so and
//! runs the build anyway. Each line names `crew.build`, the command that
//! builds it.
//!
//! A hook (`hook <harness> <event>`) differs twice (ticket 0138). It goes
//! by the folder its input names, not the process's: a harness starts it
//! where the session was opened. And no build can block a tool call: a
//! stale one isn't run (this program answers), and one that fails in any
//! way ends in exit 0 with a line on standard error, since a harness reads
//! a hook's exit 2 as a refusal. Every other call goes by the process's
//! folder, so a caller names a folder by starting it there.
//!
//! `--version`, the help and `studio` are never handed off: they
//! answer for the `shuyi-crew` that was installed.

use std::ffi::OsString;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{ExitCode, Stdio};
use std::time::SystemTime;

use serde::Deserialize;

use crate::config::FILE;
use crate::{hook, share};

/// Set on the build a hand-off starts, so it never hands off again.
pub const GUARD: &str = "SHUYI_CREW_HANDED_OFF";

/// `crew` in `shuyi-crew.ron`, as the hand-off reads it: a reading that
/// leaves every other field alone, so an installed `shuyi-crew` older than
/// the project's schema still finds it.
#[derive(Debug, Deserialize)]
struct Lenient {
    #[serde(default)]
    crew: Option<Crew>,
}

/// `crew`: the checkout's own build of `shuyi-crew`.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Crew {
    /// The build, from the project's root (`target/debug/shuyi-crew`); the
    /// platform's executable suffix is added where the file has none.
    pub path: String,
    /// The files and folders, from the root, the build is made from: a file
    /// under one newer than the build makes it stale.
    #[serde(default)]
    pub sources: Vec<String>,
    /// The command that builds it, named in what the hand-off says.
    pub build: String,
}

/// Whether `words` (the arguments, `--verbose` included) answer for the
/// installed `shuyi-crew` alone.
pub fn is_own(words: &[&str]) -> bool {
    let words = words.strip_prefix(&["--verbose"]).unwrap_or(words);
    matches!(
        words.first(),
        None | Some(&("--version" | "-V" | "--help" | "-h" | "help" | "studio"))
    )
}

/// Whether `words` are a hook's call, which must never fail (ticket 0138):
/// `hook ...`, or `stop-hook`, `hook claude-code Stop`'s old name.
fn is_hook(words: &[&str]) -> bool {
    let words = words.strip_prefix(&["--verbose"]).unwrap_or(words);
    matches!(words.first(), Some(&("hook" | "stop-hook")))
}

/// The nearest folder at or above `start` holding a `shuyi-crew.ron`.
pub fn project_root(start: &Path) -> Option<PathBuf> {
    start
        .ancestors()
        .find(|dir| dir.join(FILE).is_file())
        .map(Path::to_path_buf)
}

/// `crew` from the `shuyi-crew.ron` at `root`, if it names one; a file that
/// doesn't read names none, and the run that reads it in full says why.
fn crew_at(root: &Path) -> Option<Crew> {
    let text = std::fs::read_to_string(root.join(FILE)).ok()?;
    ron::from_str::<Lenient>(&text).ok()?.crew
}

/// The build `crew.path` names at `root`, the executable suffix added where
/// the file without it isn't there.
pub fn build_path(root: &Path, crew: &Crew) -> PathBuf {
    let path = root.join(&crew.path);
    if path.is_file() || std::env::consts::EXE_SUFFIX.is_empty() {
        return path;
    }
    let mut with: OsString = path.clone().into_os_string();
    with.push(std::env::consts::EXE_SUFFIX);
    PathBuf::from(with)
}

/// The newest modification time of a file at or under `path`.
fn newest(path: &Path) -> Option<SystemTime> {
    let meta = std::fs::symlink_metadata(path).ok()?;
    if meta.is_file() {
        return meta.modified().ok();
    }
    if !meta.is_dir() {
        return None;
    }
    std::fs::read_dir(path)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| newest(&entry.path()))
        .max()
}

/// What the hand-off does at `root` for `crew`.
#[derive(Debug, PartialEq, Eq)]
pub enum Plan {
    /// Run the build: `stale` when a source is newer than it.
    Run { build: PathBuf, stale: bool },
    /// The build isn't there: run this program.
    Missing,
}

/// Where the hand-off goes at `root` for `crew`.
pub fn plan(root: &Path, crew: &Crew) -> Plan {
    let build = build_path(root, crew);
    let Some(made) = std::fs::metadata(&build)
        .ok()
        .filter(std::fs::Metadata::is_file)
        .and_then(|m| m.modified().ok())
    else {
        return Plan::Missing;
    };
    let stale = crew
        .sources
        .iter()
        .filter_map(|source| newest(&root.join(source)))
        .any(|t| t > made);
    Plan::Run { build, stale }
}

/// Whether `a` and `b` name one file.
fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// What follows the build's file name in the names [`keep_name`] makes,
/// before the attempt.
const KEPT: &str = ".land-";

/// Keeps a second name (a hard link) for this program beside the build
/// `crew` names at `root`, when it is that build (ticket 0209): Windows
/// refuses to remove a running program's last name, so without it a
/// landing's checks couldn't replace the build the landing runs from.
/// `attempt` (`<secs>-<pid>`) makes the name unique.
///
/// The names earlier landings left are removed first, as a program can't
/// remove its own last one; one still in use is skipped. A link that can't
/// be made is said on standard error, and stops nothing. Elsewhere than on
/// Windows a running program's file can be removed: nothing is made.
pub fn keep_name(root: &Path, crew: &Crew, attempt: &str) {
    if !cfg!(windows) {
        return;
    }
    let build = build_path(root, crew);
    let is_me = std::env::current_exe().is_ok_and(|me| same_file(&build, &me));
    let (Some(folder), Some(name)) = (build.parent(), build.file_name()) else {
        return;
    };
    if !is_me {
        return;
    }
    let name = name.to_string_lossy();
    for entry in std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
    {
        if is_kept(&name, &entry.file_name().to_string_lossy()) {
            let _ = std::fs::remove_file(entry.path());
        }
    }
    if let Err(e) = std::fs::hard_link(&build, folder.join(format!("{name}{KEPT}{attempt}"))) {
        eprintln!(
            "shuyi-crew: warning: this checkout's own build ({}) got no second name: {e}; if the \
             checks can't replace it while it runs, bring main in, run `{}`, then land again",
            crew.path, crew.build
        );
    }
}

/// Whether `file` is a name [`keep_name`] makes for the build `build`.
fn is_kept(build: &str, file: &str) -> bool {
    file.strip_prefix(build)
        .and_then(|rest| rest.strip_prefix(KEPT))
        .is_some_and(|attempt| {
            attempt.starts_with(|c: char| c.is_ascii_digit())
                && attempt.chars().all(|c| c.is_ascii_digit() || c == '-')
        })
}

/// Hands this call off where the project names its own build: `Some` with
/// the build's exit code, `None` where this program answers it.
pub fn run(args: &[String]) -> Option<ExitCode> {
    if std::env::var_os(GUARD).is_some() {
        return None;
    }
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    if is_own(&words) {
        return None;
    }
    let input = if is_hook(&words) {
        // Not a hook's words: this program says so, and exits 0.
        if words.first() == Some(&"hook") && words.len() != 3 {
            return None;
        }
        // Too long or unreadable, it can't be handed on: this program says so.
        Some(hook::input().as_ref().ok()?)
    } else {
        None
    };
    let folder = input
        .and_then(|bytes| hook::folder_named(bytes))
        .or_else(|| std::env::current_dir().ok())?;
    let root = project_root(&folder)?;
    let crew = crew_at(&root)?;
    let me = std::env::current_exe().ok()?;
    match plan(&root, &crew) {
        Plan::Missing => {
            eprintln!(
                "shuyi-crew: this checkout's own build isn't there ({}): `{}` builds it; \
                 the installed shuyi-crew {} runs meanwhile",
                crew.path,
                crew.build,
                env!("CARGO_PKG_VERSION")
            );
            None
        }
        Plan::Run { build, .. } if same_file(&build, &me) => None,
        Plan::Run { stale: true, .. } if input.is_some() => {
            eprintln!(
                "shuyi-crew: this checkout's own build ({}) is older than its sources: \
                 `{}` rebuilds it; the installed shuyi-crew {} answers this hook",
                crew.path,
                crew.build,
                env!("CARGO_PKG_VERSION")
            );
            None
        }
        Plan::Run { build, stale } => {
            if let Some(input) = input {
                run_hook(&build, &crew, args, input);
                return Some(ExitCode::SUCCESS);
            }
            if stale {
                eprintln!(
                    "shuyi-crew: this checkout's own build is older than its sources: \
                     `{}` rebuilds it; the older build runs meanwhile",
                    crew.build
                );
            }
            // The build stops with the call that a caller stops (0229).
            #[cfg(windows)]
            let leash = (words.first() == Some(&"run")).then(share::Leash::new);
            let ran = shuyi_crew::process::command(&build)
                .args(args)
                .env(GUARD, "1")
                .status();
            #[cfg(windows)]
            if let Some(leash) = leash {
                leash.release();
            }
            Some(match ran {
                Ok(status) => share::exit_as(status),
                Err(e) => {
                    eprintln!("shuyi-crew: {} didn't run: {e}", build.display());
                    ExitCode::from(1)
                }
            })
        }
    }
}

/// Runs the hook `args` in `build` on `input`: prints its answer when that
/// is a whole JSON object, and says on standard error how the build failed
/// when it did. It returns whatever the build's end, so the caller exits 0.
fn run_hook(build: &Path, crew: &Crew, args: &[String], input: &[u8]) {
    let (answer, failed) = match hook_output(build, args, input) {
        Err(e) => (Vec::new(), Some(format!("didn't run: {e}"))),
        Ok(out) => {
            let is_empty = out.stdout.iter().all(u8::is_ascii_whitespace);
            let is_whole = serde_json::from_slice::<serde_json::Value>(&out.stdout)
                .is_ok_and(|v| v.is_object());
            let failed = if !out.status.success() {
                Some(format!("failed ({})", out.status))
            } else if !is_empty && !is_whole {
                Some("printed an answer that is no whole JSON object".to_owned())
            } else {
                None
            };
            (if is_whole { out.stdout } else { Vec::new() }, failed)
        }
    };
    if let Some(how) = failed {
        eprintln!(
            "shuyi-crew: this checkout's own build {} {how}: that blocks nothing; `{}` rebuilds it",
            build.display(),
            crew.build
        );
    }
    // A harness that stopped listening is no failure of the hook's.
    let mut stdout = std::io::stdout().lock();
    let _ = stdout.write_all(&answer).and_then(|()| stdout.flush());
}

/// What `build` prints and how it ends, given `args` and `input` on its
/// standard input. Its standard error is this process's.
fn hook_output(
    build: &Path,
    args: &[String],
    input: &[u8],
) -> std::io::Result<std::process::Output> {
    let mut child = shuyi_crew::process::command(build)
        .args(args)
        .env(GUARD, "1")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let stdin = child.stdin.take();
    std::thread::scope(|scope| {
        // Written beside the read, so neither pipe fills; a build that
        // ends without reading its input breaks this one, which is fine.
        scope.spawn(move || stdin.map(|mut pipe| pipe.write_all(input)));
        child.wait_with_output()
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_version_the_help_and_studio_are_the_installed_ones() {
        for words in [
            &[][..],
            &["--version"],
            &["-V"],
            &["--help"],
            &["help"],
            &["studio", "install"],
            &["--verbose", "--version"],
        ] {
            assert!(is_own(words), "{words:?}");
        }
        for words in [&["status", "--pane"][..], &["hook", "claude-code", "Stop"]] {
            assert!(!is_own(words), "{words:?}");
        }
    }

    #[test]
    fn only_the_names_a_landing_makes_are_its_leftovers() {
        let build = "shuyi-crew.exe";
        for file in [
            "shuyi-crew.exe.land-1798078769-67036",
            "shuyi-crew.exe.land-1798078769-67036-2",
        ] {
            assert!(is_kept(build, file), "{file}");
        }
        for file in [
            "shuyi-crew.exe",
            "shuyi-crew.exe.land-",
            "shuyi-crew.exe.land-notes.txt",
            "shuyi-crew.pdb",
            "other.exe.land-1798078769-67036",
        ] {
            assert!(!is_kept(build, file), "{file}");
        }
    }

    #[test]
    fn a_hook_is_known_by_both_its_names() {
        for words in [
            &["hook", "claude-code", "Stop"][..],
            &["stop-hook"],
            &["--verbose", "hook", "codex", "PreToolUse"],
        ] {
            assert!(is_hook(words), "{words:?}");
        }
        for words in [&["status", "--pane"][..], &["journal", "--handoff"], &[]] {
            assert!(!is_hook(words), "{words:?}");
        }
    }

    #[test]
    fn crew_reads_from_a_profile_with_fields_this_program_doesnt_know() {
        let crew: Lenient = ron::from_str(
            "(version: 1, commands: (items: \"x\"), a_field_from_later: 3, \
             crew: Some((path: \"target/debug/shuyi-crew\", sources: [\"crates\"], \
             build: \"cargo xtask crew\")))",
        )
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            crew.crew,
            Some(Crew {
                path: "target/debug/shuyi-crew".into(),
                sources: vec!["crates".into()],
                build: "cargo xtask crew".into(),
            })
        );
        let none: Lenient = ron::from_str("(version: 1, commands: (items: \"x\"))")
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(none.crew, None);
    }
}
