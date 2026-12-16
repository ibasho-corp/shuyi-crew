//! `shuyi-crew usage record`: keeps the harness's usage window where
//! `cap`, `plan` and `status` find it (ticket 0050), and how they read it
//! back.

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use shuyi_crew::cap::UsageReading;
use shuyi_crew::git;
use shuyi_crew::usage::{self, Harness, MAX_INPUT};

use crate::store;

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew usage record --harness <name>
                                  keep the usage window <name>'s JSON on
                                  stdin reports (64 KiB at most), for the
                                  cap; input with no window keeps nothing
";

/// `usage record`'s arguments: the harness.
pub struct Args {
    /// Whose format stdin is in.
    pub harness: Harness,
}

/// `words` as `usage`'s arguments: `None` when they are another
/// subcommand's.
pub fn parse(words: &[&str]) -> Option<Result<Args, String>> {
    Some(match words {
        ["usage", "record", "--harness", name] => Harness::named(name)
            .map(|harness| Args { harness })
            .ok_or_else(|| format!("`usage record` reads `claude-code` or `codex`, not `{name}`")),
        ["usage", ..] => Err("`usage` takes `record --harness <name>`".to_owned()),
        _ => return None,
    })
}

/// Now, in seconds since the Unix epoch.
pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// The store file of the clone `root` is in, if it is in one.
fn path(root: &Path) -> Option<PathBuf> {
    let dir = git::common_dir(root).ok()?;
    Some(dir.join(store::DIR).join(usage::FILE))
}

/// Runs `usage record` in `root`, stdin its input.
pub fn run(root: &Path, args: &Args) -> Result<ExitCode, String> {
    let mut text = String::new();
    let limit = u64::try_from(MAX_INPUT + 1).unwrap_or(u64::MAX);
    std::io::stdin()
        .take(limit)
        .read_to_string(&mut text)
        .map_err(|e| format!("can't read stdin: {e}"))?;
    let now = now();
    let (windows, warnings) = usage::read_windows(args.harness, &text, now)?;
    for warning in warnings {
        eprintln!("shuyi-crew: warning: {warning}");
    }
    if windows.is_empty() {
        return Ok(ExitCode::SUCCESS);
    }
    let path = path(root).ok_or("not in a git clone: nowhere to keep the reading")?;
    usage::write(&path, args.harness, &windows, now)?;
    Ok(ExitCode::SUCCESS)
}

/// The usage reading for the cap: the file `given` (`--usage <file>`),
/// where an error is one; or else the store's, where a missing file or a
/// clone-less folder is no reading and a bad file a warning.
pub fn reading(root: &Path, given: Option<&Path>) -> Result<Option<UsageReading>, String> {
    if let Some(file) = given {
        return match usage::read(file)? {
            Some(reading) => Ok(Some(reading)),
            None => Err(format!("{}: no such file", file.display())),
        };
    }
    let Some(path) = path(root) else {
        return Ok(None);
    };
    Ok(usage::read(&path).unwrap_or_else(|e| {
        eprintln!("shuyi-crew: warning: the usage reading is left out: {e}");
        None
    }))
}
