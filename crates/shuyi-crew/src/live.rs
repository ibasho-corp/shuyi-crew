//! The live-state subcommands, `journal`, `claim`, `release` and `watch`:
//! their arguments, and what each prints.

use std::path::Path;
use std::process::ExitCode;
use std::time::Duration;

use crate::charter;
use crate::claim;
use crate::config::Commands;
use crate::git;
use crate::run::{ProjectCommand, check_id};
use crate::store::{FinishBy, Kind, Store, Writer};
use crate::watch;

/// The help lines of these subcommands.
pub const HELP: &str = "\
\x20 shuyi-crew journal              print the journal, one event a line (JSON)
  shuyi-crew journal start <item>       a worker starts <item> on this branch;
                                  again, it prints the open start's id and
                                  journals nothing
  shuyi-crew journal finish <item> <outcome> [--branch <b> | --start E<n>]
                                  ... and ends it (landed, ...): it closes
                                  <item>'s open start on this branch, on <b>,
                                  or E<n>, and is refused when there is none;
                                  --start names one run, --branch whichever
                                  is open there now
  shuyi-crew journal rework <item> --caused-by <id>
                                  <item> is redone because of <id>
  shuyi-crew claim --staged       claim the resources the staged paths write,
                                  or refuse (exit 1) when another live run
                                  holds one exclusively
  shuyi-crew claim <path>...      the same, for these paths
  shuyi-crew release [--holder <branch>]
                                  let go of this branch's claims, or
                                  <branch>'s, on origin too
  shuyi-crew watch [--every <seconds>] [--once] [--base <ref>]
                                  merge every pair of live branches, and each
                                  with <ref> (origin/main), every <seconds>
                                  (60); journal each new conflict
";

/// A live-state subcommand, its arguments checked.
pub enum Live {
    /// Print the journal.
    Journal,
    /// Journal an event of this kind.
    Note(Note),
    /// Claim what these paths write; `None` is the staged ones.
    Claim(Option<Vec<String>>),
    /// Let go of a holder's claims; `None` is this branch.
    Release(Option<String>),
    /// A worker's chat was compacted; `None` is this branch's worker.
    Compacted(Option<String>),
    /// Watch for conflicts.
    Watch {
        /// Seconds between passes.
        every: u64,
        /// One pass only.
        once: bool,
        /// What each branch is merged with too.
        base: String,
    },
}

/// An event a worker journals.
pub enum Note {
    Start(String),
    Finish(String, String, FinishBy),
    Rework(String, String),
}

/// `words` as a live-state subcommand: `None` when they are another one,
/// an error when they are this one's, badly.
pub fn parse(words: &[&str]) -> Option<Result<Live, String>> {
    let id = |id: &str| check_id(id).map(|()| id.to_owned());
    Some(match words {
        ["journal"] => Ok(Live::Journal),
        ["journal", "start", item] => id(item).map(|i| Live::Note(Note::Start(i))),
        ["journal", "finish", item, outcome, by @ ..] => {
            let by = match by {
                [] => Ok(FinishBy::Here),
                ["--branch", b] => Ok(FinishBy::Branch((*b).to_owned())),
                ["--start", e]
                    if e.strip_prefix('E').is_some_and(|n| {
                        !n.starts_with('0')
                            && !n.is_empty()
                            && n.bytes().all(|b| b.is_ascii_digit())
                    }) =>
                {
                    Ok(FinishBy::Start((*e).to_owned()))
                }
                _ => Err("`journal finish <item> <outcome>` takes nothing more, or \
                     `--branch <b>` or `--start E<n>`"
                    .to_owned()),
            };
            id(item).and_then(|i| Ok(Live::Note(Note::Finish(i, id(outcome)?, by?))))
        }
        ["journal", "rework", item, "--caused-by", by] => {
            id(item).and_then(|i| Ok(Live::Note(Note::Rework(i, id(by)?))))
        }
        ["journal", "--compacted"] => Ok(Live::Compacted(None)),
        ["journal", "--compacted", "--as", worker] => {
            Ok(Live::Compacted(Some((*worker).to_owned())))
        }
        ["journal", ..] => {
            Err("`journal` takes nothing, or start, finish, rework or --compacted".to_owned())
        }
        ["claim", "--staged"] => Ok(Live::Claim(None)),
        ["claim", "--staged", ..] => Err(
            "`claim --staged` takes nothing more: it is git's guard, run for any commit, \
             and takes no --ack"
                .to_owned(),
        ),
        ["claim", paths @ ..] if let Some(flag) = paths.iter().find(|p| p.starts_with("--")) => {
            Err(format!(
                "`claim` takes `--staged` or paths, not `{flag}`: a path that starts with \
                 `--` is written `./{flag}`"
            ))
        }
        ["claim", paths @ ..] if !paths.is_empty() => paths
            .iter()
            .map(|p| repo_path(p))
            .collect::<Result<Vec<String>, String>>()
            .map(|paths| Live::Claim(Some(paths))),
        ["claim", ..] => Err("`claim` takes `--staged` or paths".to_owned()),
        ["release"] => Ok(Live::Release(None)),
        ["release", "--holder", holder] => Ok(Live::Release(Some((*holder).to_owned()))),
        ["release", ..] => Err("`release` takes nothing or `--holder <branch>`".to_owned()),
        ["watch", flags @ ..] => watch_flags(flags),
        _ => return None,
    })
}

/// A claim's path as git writes it, relative to the repository: each
/// leading `./` (or `.\`) dropped, so `./a.rs` and `a.rs`, or `./--x`
/// and the file git calls `--x`, are one resource. A path that names the
/// root itself is refused.
fn repo_path(path: &str) -> Result<String, String> {
    let mut rest = path;
    while let Some(r) = rest.strip_prefix("./").or_else(|| rest.strip_prefix(".\\")) {
        rest = r.trim_start_matches(['/', '\\']);
    }
    if rest.is_empty() || rest == "." {
        return Err(format!(
            "`claim` takes paths of files or folders, not `{path}`, the repository's root"
        ));
    }
    Ok(rest.to_owned())
}

fn watch_flags(mut flags: &[&str]) -> Result<Live, String> {
    let (mut every, mut once, mut base) = (60, false, "origin/main".to_owned());
    loop {
        flags = match flags {
            [] => return Ok(Live::Watch { every, once, base }),
            ["--once", rest @ ..] => {
                once = true;
                rest
            }
            ["--every", n, rest @ ..] => {
                every =
                    n.parse().ok().filter(|&n| n > 0).ok_or_else(|| {
                        format!("`--every` takes whole seconds from 1, not `{n}`")
                    })?;
                rest
            }
            ["--base", r, rest @ ..] => {
                (*r).clone_into(&mut base);
                rest
            }
            [other, ..] => return Err(format!("`watch` doesn't take `{other}`")),
        };
    }
}

/// Runs `live` in the worktree `root`, the project's `commands` at hand.
pub fn run(root: &Path, commands: &Commands, live: Live) -> Result<ExitCode, String> {
    let store = Store::open(root)?;
    let writer = Writer::here(root);
    match live {
        Live::Journal => {
            // Read first, so a journal this build can't read is an error;
            // then each line as it was written, a newer kind's unchanged.
            store.events()?;
            for line in store.lines()? {
                println!("{line}");
            }
        }
        Live::Note(note) => {
            if writer.branch.is_none() {
                return Err("HEAD is detached here: a run works on a branch".to_owned());
            }
            let lock = store.lock()?;
            let event = match note {
                Note::Start(item) => {
                    let (event, new) = lock.start(&item, git::toplevel(root)?, &writer)?;
                    if !new {
                        eprintln!(
                            "shuyi-crew: `{item}` is already started on this branch ({}): \
                             nothing journaled",
                            event.id
                        );
                    }
                    event
                }
                Note::Finish(item, outcome, by) => lock.finish(&item, &outcome, &by, &writer)?,
                Note::Rework(item, caused_by) => {
                    lock.append(Kind::Rework { item, caused_by }, &writer)?
                }
            };
            println!("{}", event.id);
        }
        Live::Compacted(worker) => return charter::compacted(root, worker.as_deref()),
        Live::Claim(paths) => return claim(root, commands, &store, &writer, paths),
        Live::Release(holder) => {
            let remote_too = holder.is_some();
            let holder = match holder {
                Some(h) => h,
                None => git::branch(root)?,
            };
            let lock = store.lock()?;
            for note in claim::release(&lock, root, &writer, &holder, "released", remote_too)? {
                eprintln!("shuyi-crew: {note}");
            }
            println!("released the claims of `{holder}`");
        }
        Live::Watch { every, once, base } => loop {
            let (events, notes) = {
                let lock = store.lock()?;
                watch::pass(&lock, root, &writer, &base)?
            };
            for note in notes {
                eprintln!("shuyi-crew: {note}");
            }
            for event in events {
                println!(
                    "{}",
                    serde_json::to_string(&event).map_err(|e| e.to_string())?
                );
            }
            if once {
                break;
            }
            std::thread::sleep(Duration::from_secs(every));
        },
    }
    Ok(ExitCode::SUCCESS)
}

/// `claim`: maps the paths to resources through the project's `resources`
/// command, then claims them.
fn claim(
    root: &Path,
    commands: &Commands,
    store: &Store,
    writer: &Writer,
    paths: Option<Vec<String>>,
) -> Result<ExitCode, String> {
    let paths = match paths {
        Some(paths) => paths,
        None => git::staged(root)?,
    };
    if paths.is_empty() {
        println!("nothing staged: nothing to claim");
        return Ok(ExitCode::SUCCESS);
    }
    let listed = match &commands.resources {
        Some(line) => {
            let command = ProjectCommand::new("commands.resources", line, &[]);
            let input = paths.join("\n") + "\n";
            let json = command.json_with(root, Some(&input))?;
            Some((command, json))
        }
        None => None,
    };
    let name = listed.as_ref().map(|(c, _)| c.name());
    let wanted = claim::wanted(&paths, listed.map(|(_, json)| json))
        .map_err(|e| format!("{} printed {e}", name.unwrap_or_default()))?;
    let worktree = git::toplevel(root)?;
    let lock = store.lock()?;
    let done = claim::claim(&lock, root, writer, &worktree, &wanted)?;
    for note in &done.notes {
        eprintln!("shuyi-crew: {note}");
    }
    if done.new.is_empty() {
        println!("this branch holds them already");
    }
    for resource in done.new {
        println!("claimed  {resource}");
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_claims_paths_are_written_as_git_writes_them() {
        assert_eq!(repo_path("./--x.rs"), Ok("--x.rs".to_owned()));
        assert_eq!(repo_path("././a/b.rs"), Ok("a/b.rs".to_owned()));
        assert_eq!(repo_path(".\\a.rs"), Ok("a.rs".to_owned()));
        assert_eq!(repo_path("a.rs"), Ok("a.rs".to_owned()));
        assert_eq!(repo_path(".github/ci.yml"), Ok(".github/ci.yml".to_owned()));
        for root in ["./", ".", "./.", ".//"] {
            assert!(repo_path(root).is_err(), "{root}");
        }
        let Some(Ok(Live::Claim(Some(paths)))) = parse(&["claim", "./--json", "a.rs"]) else {
            panic!("not a claim of paths");
        };
        assert_eq!(paths, ["--json", "a.rs"]);
    }
}
