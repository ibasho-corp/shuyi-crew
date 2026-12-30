//! Whether a process still runs, by its id and its start time: a process
//! that started at another time is another one with the same id. Land's
//! lock record (ticket 3704) and a pending claim (ticket 0059) name their
//! process so.
//!
//! And whose memory is whose: what the processes of each worktree hold
//! ([`held`], ticket 0188).

use std::ffi::OsStr;
use std::path::Path;
use std::process::Command;

use crate::deadline::{Bytes, Proc, Resident, descendants};

/// `program`, to be started with no console window of its own (ticket 0255):
/// the one way this crate starts a process, which a test below holds.
///
/// Windows gives a console program a window when its parent has no console
/// to share, as a harness' background command may not. Where there is one it
/// is shared, so a Ctrl-C still reaches both.
pub fn command(program: impl AsRef<OsStr>) -> Command {
    command_with(program, 0)
}

/// [`command`], with Windows' creation `flags` too: set beside it, they
/// would take the place of its own.
#[cfg(windows)]
pub fn command_with(program: impl AsRef<OsStr>, flags: u32) -> Command {
    use std::os::windows::process::CommandExt as _;
    let mut command = Command::new(program);
    command.creation_flags(flags | windowless(has_console()));
    command
}

/// [`command`]; no flags exist here.
#[cfg(not(windows))]
pub fn command_with(program: impl AsRef<OsStr>, _flags: u32) -> Command {
    Command::new(program)
}

/// The flag that keeps a window away, where there is no console to share.
#[cfg(windows)]
const fn windowless(shared: bool) -> u32 {
    /// `CREATE_NO_WINDOW`.
    const NO_WINDOW: u32 = 0x0800_0000;
    if shared { 0 } else { NO_WINDOW }
}

/// Whether this process has a console: only then can its output be opened.
#[cfg(windows)]
fn has_console() -> bool {
    static HAS: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HAS.get_or_init(|| {
        let mut out = std::fs::OpenOptions::new();
        out.write(true).open("CONOUT$").is_ok()
    })
}

/// When the process `pid` started, in seconds since the Unix epoch, if it
/// runs.
pub fn started(pid: u32) -> Option<u64> {
    let mut system = sysinfo::System::new().ok()?;
    let pid = sysinfo::Pid::from_u32(pid);
    system.refresh_processes(sysinfo::ProcessesToUpdate::Some(&[pid]), true);
    system.process(pid).map(sysinfo::Process::start_time)
}

/// Whether the process `pid`, started at `at`, still runs: one that
/// started at another time is another process with its id.
pub fn alive(pid: u32, at: u64) -> bool {
    match sysinfo::System::new() {
        // Unable to look: taken as alive, so nothing is freed on a guess.
        Err(_) => true,
        Ok(_) => started(pid) == Some(at),
    }
}

/// `path` as text to compare: without Windows' verbatim prefix nor a last
/// separator, and on Windows in one case with one separator.
pub fn key(path: &Path) -> String {
    let text = path.to_string_lossy();
    // A share's verbatim form is `\\?\UNC\server\share`.
    let share = text
        .strip_prefix(r"\\?\UNC\")
        .map(|rest| format!(r"\\{rest}"));
    let text = match &share {
        Some(share) => share,
        None => text.strip_prefix(r"\\?\").unwrap_or(&text),
    };
    if cfg!(windows) {
        let text = text.replace('/', "\\").to_lowercase();
        text.trim_end_matches('\\').to_owned()
    } else {
        text.trim_end_matches('/').to_owned()
    }
}

/// [`key`] of a process's path. On Windows a process keeps the short name
/// it was given (`RUNNER~1`), which only the disk can spell out.
fn process_key(path: &Path) -> String {
    if cfg!(windows)
        && path.to_string_lossy().contains('~')
        && let Ok(long) = std::fs::canonicalize(path)
    {
        return key(&long);
    }
    key(path)
}

/// The deepest of `trees` that `path` is in, both as [`key`] gives them.
fn tree_of(path: &str, trees: &[String]) -> Option<usize> {
    let mut deepest: Option<usize> = None;
    for (i, tree) in trees.iter().enumerate() {
        let within = path
            .strip_prefix(tree.as_str())
            .is_some_and(|rest| rest.is_empty() || rest.starts_with(std::path::MAIN_SEPARATOR));
        if within && deepest.is_none_or(|d| tree.len() > trees[d].len()) {
            deepest = Some(i);
        }
    }
    deepest
}

/// The memory of the processes of each of `trees`
/// (worktrees, as [`key`] gives them), from `table`. A process is of the
/// deepest one its folder or its program is in (its folder's, when neither
/// is deeper), as worktrees may lie inside the main checkout; one in none
/// is of its nearest ancestor's that is in one ([`descendants`]'s walk, so
/// a reused id makes no ancestor); each is of one worktree at most. What
/// can't be read counts nothing.
pub(crate) fn held(table: &[Resident], trees: &[String]) -> Vec<Bytes> {
    let mut held = vec![Bytes::default(); trees.len()];
    let own: Vec<Option<usize>> = table
        .iter()
        .map(|r| {
            let of = |p: &Option<std::path::PathBuf>| tree_of(&process_key(p.as_deref()?), trees);
            let (folder, program) = (of(&r.folder), of(&r.program));
            match (folder, program) {
                (Some(f), Some(p)) if trees[p].len() > trees[f].len() => Some(p),
                (f, p) => f.or(p),
            }
        })
        .collect();
    let memory: std::collections::HashMap<u32, Bytes> =
        table.iter().map(|r| (r.proc.pid, r.memory)).collect();
    // Each walk sees its own root and the processes in no worktree: it
    // stops at one with its own, so each is reached from its nearest.
    let mut walked: Vec<Proc> = table
        .iter()
        .zip(&own)
        .filter(|(_, own)| own.is_none())
        .map(|(r, _)| r.proc)
        .collect();
    for (r, own) in table.iter().zip(&own) {
        let Some(tree) = *own else {
            continue;
        };
        held[tree] = held[tree].plus(r.memory);
        walked.push(r.proc);
        for pid in descendants(r.proc.pid, r.proc.pid, &walked) {
            let bytes = memory.get(&pid).copied().unwrap_or_default();
            held[tree] = held[tree].plus(bytes);
        }
        walked.pop();
    }
    held
}

/// [`held`] of the processes that run now; `None` when none can be listed.
pub fn held_now(trees: &[String]) -> Option<Vec<Bytes>> {
    let table = crate::deadline::resident_table();
    (!table.is_empty()).then(|| held(&table, trees))
}

/// A process that runs in the worktree `tree` now: its folder or its program
/// is in it (ticket 0215). An error when no process can be listed.
pub fn running_in(tree: &Path) -> Result<Option<u32>, String> {
    let table = crate::deadline::resident_table();
    if table.is_empty() {
        return Err("the running processes can't be listed".to_owned());
    }
    Ok(first_in(&table, &key(tree)))
}

/// The first process of `table` whose folder or program is in `tree`, a
/// worktree as [`key`] gives it.
fn first_in(table: &[Resident], tree: &str) -> Option<u32> {
    let trees = [tree.to_owned()];
    let within = |p: &Option<std::path::PathBuf>| {
        p.as_deref()
            .is_some_and(|p| tree_of(&process_key(p), &trees).is_some())
    };
    table
        .iter()
        .find(|r| within(&r.folder) || within(&r.program))
        .map(|r| r.proc.pid)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    /// A process of `memory` bytes in `folder`, twice that committed, its
    /// program elsewhere.
    fn at(pid: u32, parent: u32, started: u64, folder: Option<&str>, memory: u64) -> Resident {
        Resident {
            proc: Proc {
                pid,
                parent: Some(parent),
                started,
            },
            folder: folder.map(PathBuf::from),
            program: Some(PathBuf::from("/usr/bin/tool")),
            memory: Bytes {
                resident: memory,
                committed: 2 * memory,
            },
        }
    }

    /// [`super::held`]'s resident bytes, the committed ones checked beside
    /// them: both are summed over the same processes.
    fn held(table: &[Resident], trees: &[String]) -> Vec<u64> {
        let held = super::held(table, trees);
        assert!(held.iter().all(|b| b.committed == 2 * b.resident));
        held.iter().map(|b| b.resident).collect()
    }

    fn keys(trees: &[&str]) -> Vec<String> {
        trees.iter().map(|t| key(Path::new(t))).collect()
    }

    #[test]
    fn a_process_is_of_its_deepest_worktree_or_its_nearest_ancestors() {
        let trees = keys(&["/w/main", "/w/main/.worktrees/1", "/w/main/.worktrees/2"]);
        let mut table = vec![
            at(10, 1, 100, Some("/w/main/src"), 1),
            // Inside the main checkout: the worktree's, for no other.
            at(20, 10, 100, Some("/w/main/.worktrees/1/"), 10),
            // In another folder, or in one that can't be read: its parent's.
            at(21, 20, 101, Some("/tmp"), 100),
            at(22, 21, 102, None, 1_000),
            // Its own folder wins over its parent's, for its children too.
            at(30, 20, 103, Some("/w/main/.worktrees/2/x"), 10_000),
            at(31, 30, 104, Some("/tmp"), 100_000),
            // A name that only starts the same, and a stranger.
            at(40, 1, 100, Some("/w/main/.worktrees/10"), 2),
            at(41, 1, 100, Some("/w/mainly"), 1_000_000),
        ];
        assert_eq!(held(&table, &trees), [3, 1_110, 110_000]);
        // A program built in a worktree is its, wherever it runs.
        table[7].program = Some(PathBuf::from("/w/main/.worktrees/2/target/t"));
        assert_eq!(held(&table, &trees), [3, 1_110, 1_110_000]);
        assert_eq!(held(&[], &trees), [0, 0, 0]);
        assert_eq!(held(&table, &[]), [0u64; 0]);
    }

    #[test]
    fn a_process_runs_in_the_worktree_its_folder_or_its_program_is_in() {
        let tree = &keys(&["/w/main/.worktrees/1"])[0];
        let mut table = vec![
            at(10, 1, 100, Some("/w/main"), 1),
            at(11, 1, 100, Some("/w/main/.worktrees/10"), 1),
            at(12, 1, 100, None, 1),
        ];
        assert_eq!(first_in(&table, tree), None);
        table.push(at(13, 1, 100, Some("/w/main/.worktrees/1/src"), 0));
        assert_eq!(first_in(&table, tree), Some(13));
        table[2].program = Some(PathBuf::from("/w/main/.worktrees/1/target/t"));
        assert_eq!(first_in(&table, tree), Some(12));
    }

    /// Ticket 0255: no process of the watcher's, nor of any other call,
    /// opens a console window. Each is started by [`command`].
    #[test]
    fn every_process_is_started_without_a_window() {
        let mut wrong = Vec::new();
        let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
        let mut seen = 0;
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{e}")) {
                let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                if path.extension().is_none_or(|e| e != "rs") || path.ends_with("process.rs") {
                    continue;
                }
                seen += 1;
                let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
                for (n, line) in text.lines().enumerate() {
                    // A test's own processes come after its module begins.
                    if line.starts_with("mod tests {") {
                        break;
                    }
                    let code = line.split("//").next().unwrap_or_default();
                    let own = code.replace("ProjectCommand::new", "");
                    if own.contains("Command::new(") || own.contains(".creation_flags(") {
                        wrong.push(format!("{}:{}: {line}", path.display(), n + 1));
                    }
                }
            }
        }
        assert!(seen > 50, "{seen}");
        assert!(
            wrong.is_empty(),
            "start it by `process::command`:\n{}",
            wrong.join("\n")
        );
    }

    /// Ticket 0255: a process is waited for by `crate::deadline`, where one
    /// deadline can be put on all of them; so a call written anew can't hold
    /// up what the watcher has to tell. The files here run none for it.
    #[test]
    fn every_process_is_waited_for_by_the_deadlines() {
        const OTHERS: [&str; 4] = ["deadline.rs", "detach.rs", "handoff.rs", "share.rs"];
        let mut wrong = Vec::new();
        let mut folders = vec![Path::new(env!("CARGO_MANIFEST_DIR")).join("src")];
        while let Some(folder) = folders.pop() {
            for entry in std::fs::read_dir(&folder).unwrap_or_else(|e| panic!("{e}")) {
                let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
                if path.is_dir() {
                    folders.push(path);
                    continue;
                }
                if OTHERS.iter().any(|name| path.ends_with(name)) {
                    continue;
                }
                let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
                for (n, line) in text.lines().enumerate() {
                    if line.starts_with("mod tests {") {
                        break;
                    }
                    let code = line.split("//").next().unwrap_or_default();
                    // Where no deadline is shared, a local git has none.
                    let local = path.ends_with("git.rs") && code.contains("Unbounded => git");
                    if [".output()", ".wait()", ".status()", ".wait_with_output()"]
                        .iter()
                        .any(|way| code.contains(way) && !local)
                    {
                        wrong.push(format!("{}:{}: {line}", path.display(), n + 1));
                    }
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "wait for it by `deadline`'s `output`, `status`, `collect` or `wait`:\n{}",
            wrong.join("\n")
        );
    }

    #[cfg(windows)]
    #[test]
    fn a_process_without_a_console_gives_its_own_no_window() {
        assert_eq!(windowless(false), 0x0800_0000);
        assert_eq!(windowless(true), 0);
    }

    #[test]
    fn a_verbatim_path_has_the_key_of_its_plain_one() {
        for (verbatim, plain) in [
            (r"\\?\D:\crew", r"D:\crew"),
            (r"\\?\UNC\server\share\crew", r"\\server\share\crew"),
        ] {
            assert_eq!(key(Path::new(verbatim)), key(Path::new(plain)));
        }
    }

    #[test]
    fn a_reused_id_makes_no_ancestor_and_a_loop_ends() {
        let trees = keys(&["/w/1"]);
        // 21 started before 20 did: another process had 20's id then.
        let reused = [
            at(20, 1, 200, Some("/w/1"), 1),
            at(21, 20, 150, Some("/tmp"), 10),
            at(22, 21, 160, None, 100),
        ];
        assert_eq!(held(&reused, &trees), [1]);
        let looped = [
            at(20, 22, 100, Some("/w/1"), 1),
            at(21, 20, 100, None, 10),
            at(22, 21, 100, None, 100),
        ];
        assert_eq!(held(&looped, &trees), [111]);
    }

    #[test]
    fn this_process_is_alive_and_another_start_time_is_not() {
        let pid = std::process::id();
        let at = started(pid).unwrap_or_else(|| panic!("this process has no start time"));
        assert!(alive(pid, at), "{at}");
        assert!(!alive(pid, at + 1));
    }
}
