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
use crate::store::{FinishBy, Kind, Outcome, StartWith, Store, Writer};
use crate::watch;

/// The help lines of these subcommands.
pub const HELP: &str = "\
\x20 shuyi-crew journal              print the journal, one event a line (JSON)
  shuyi-crew journal start <item> [--session <handle>] [--parent <branch>]
                                  a worker starts <item> on this branch, its
                                  harness session <handle>; again, it prints
                                  the open start's id and journals nothing;
                                  --parent: a sub-agent's branch, one holder
                                  and one run with <branch>
  shuyi-crew journal finish <item> <outcome> [--branch <b> | --start E<n>]
            [--why <text>]
                                  ... and ends it: landed or abandoned close
                                  <item>'s open start on this branch, on <b>,
                                  or E<n>; capped:<cap>, errored:<class> and
                                  ended-unfinished end the session only, the
                                  start kept open; refused when there is none
                                  or the word isn't one; --start names one
                                  run, --branch whichever is open there now
  shuyi-crew journal usage <item> --harness <h> --role <r> --effort <e>
            --file <json> [--branch <b> | --start E<n>]
                                  journal one session's usage, keyed to
                                  <item>'s start: <r> is worker, successor,
                                  sub-agent or validator; <json> holds what
                                  the harness reported, and a field its
                                  harnesses.ron row doesn't report is refused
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
            [--until-event --after E<n>]
                                  merge every pair of live branches, and each
                                  with <ref> (origin/main), every <seconds>
                                  (60); journal each new conflict;
                                  --until-event: exit 0, printing them, at the
                                  first pass after which the journal holds an
                                  event the conduct skill acts on with an id
                                  after E<n>, whoever wrote it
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
        /// Until an event the conductor acts on comes after `E<n>`.
        until: Option<u64>,
    },
}

/// An event a worker journals.
pub enum Note {
    Usage(Box<UsageArgs>),
    Start(String, StartWith),
    Finish(String, Outcome, FinishBy, Option<String>),
    Rework(String, String),
}

/// `journal usage`'s arguments.
pub struct UsageArgs {
    item: String,
    harness: String,
    role: String,
    effort: String,
    file: String,
    by: FinishBy,
}

/// The roles a `usage` event may name.
const USAGE_ROLES: [&str; 4] = ["worker", "successor", "sub-agent", "validator"];

/// `journal usage <item>`'s flags.
fn usage_flags(item: String, mut flags: &[&str]) -> Result<Live, String> {
    let (mut harness, mut role, mut effort, mut file, mut by) = (None, None, None, None, None);
    loop {
        flags = match flags {
            [] => break,
            ["--harness", h, rest @ ..] => {
                harness = Some((*h).to_owned());
                rest
            }
            ["--role", r, rest @ ..] if USAGE_ROLES.contains(r) => {
                role = Some((*r).to_owned());
                rest
            }
            ["--role", r, ..] => {
                return Err(format!(
                    "`--role` takes {}, not `{r}`",
                    USAGE_ROLES.join(", ")
                ));
            }
            ["--effort", e, rest @ ..] => {
                shuyi_crew::roles::Effort::of_ticket(&item, e)?;
                effort = Some((*e).to_owned());
                rest
            }
            ["--file", f, rest @ ..] => {
                file = Some((*f).to_owned());
                rest
            }
            ["--branch", b, rest @ ..] if by.is_none() => {
                by = Some(FinishBy::Branch((*b).to_owned()));
                rest
            }
            ["--start", e, rest @ ..] if by.is_none() && is_event_id(e) => {
                by = Some(FinishBy::Start((*e).to_owned()));
                rest
            }
            [other, ..] => return Err(format!("`journal usage` doesn't take `{other}`")),
        };
    }
    let (Some(harness), Some(role), Some(effort), Some(file)) = (harness, role, effort, file)
    else {
        return Err(
            "`journal usage <item>` needs --harness, --role, --effort and --file".to_owned(),
        );
    };
    Ok(Live::Note(Note::Usage(Box::new(UsageArgs {
        item,
        harness,
        role,
        effort,
        file,
        by: by.unwrap_or(FinishBy::Here),
    }))))
}

/// The `usage` event `args` describe, in the project `root`, keyed to the
/// start `args.by` names among `events`.
fn usage_event(
    root: &Path,
    args: &UsageArgs,
    events: &[crate::store::Event],
    writer: &Writer,
) -> Result<Kind, String> {
    let matrix = shuyi_crew::harness::load()?;
    let harness = matrix.harness(&args.harness)?;
    let text = std::fs::read_to_string(&args.file).map_err(|e| format!("{}: {e}", args.file))?;
    let reported: crate::store::Reported =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", args.file))?;
    let reports: Vec<&str> = harness.usage.iter().map(|u| u.name()).collect();
    for field in reported.given() {
        if !reports.contains(&field) {
            return Err(format!(
                "{} gives `{field}`, which harnesses.ron says `{}` doesn't report (it reports \
                 {}): a field the harness doesn't report is left out, never made up",
                args.file,
                args.harness,
                if reports.is_empty() {
                    "none".to_owned()
                } else {
                    reports.join(", ")
                }
            ));
        }
    }
    let of_item = |s: &&crate::store::Event| {
        crate::store::start_item(s).map(String::as_str) == Some(args.item.as_str())
    };
    let open = crate::store::open_starts(events);
    let start = match &args.by {
        FinishBy::Start(id) => events.iter().filter(of_item).find(|s| &s.id == id),
        FinishBy::Branch(b) => open
            .into_iter()
            .filter(of_item)
            .find(|s| s.branch.as_deref() == Some(b.as_str())),
        FinishBy::Here => open
            .into_iter()
            .filter(of_item)
            .find(|s| s.branch.is_some() && s.branch == writer.branch),
    }
    .ok_or_else(|| {
        format!(
            "no start of `{}` to key the usage to: name it with `--start E<n>` or `--branch <b>`",
            args.item
        )
    })?;
    let config = std::fs::read_to_string(root.join(crate::config::FILE)).unwrap_or_default();
    Ok(Kind::Usage {
        item: args.item.clone(),
        start: start.id.clone(),
        role: args.role.clone(),
        harness: args.harness.clone(),
        effort: args.effort.clone(),
        crew: env!("CARGO_PKG_VERSION").to_owned(),
        config: charter::digest(&config),
        harnesses: charter::digest(shuyi_crew::harness::TEXT),
        reported: Box::new(reported),
    })
}

/// Whether `e` is an event id, `E<n>`.
fn is_event_id(e: &str) -> bool {
    e.strip_prefix('E').is_some_and(|n| {
        !n.starts_with('0') && !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())
    })
}

/// `journal start <item>`'s flags.
fn start_flags(item: String, mut flags: &[&str]) -> Result<Live, String> {
    let mut with = StartWith::default();
    loop {
        flags = match flags {
            [] => return Ok(Live::Note(Note::Start(item, with))),
            ["--session", h, rest @ ..] if with.session.is_none() => {
                check_id(h).map_err(|e| format!("`--session`: {e}"))?;
                with.session = Some((*h).to_owned());
                rest
            }
            ["--parent", b, rest @ ..] if with.parent.is_none() => {
                with.parent = Some((*b).to_owned());
                rest
            }
            _ => {
                return Err("`journal start <item>` takes nothing more, or \
                     `--session <handle>` and `--parent <branch>`"
                    .to_owned());
            }
        };
    }
}

/// `journal finish <item> <outcome>`'s flags.
fn finish_flags(item: String, outcome: &str, mut flags: &[&str]) -> Result<Live, String> {
    let outcome = Outcome::parse(outcome)?;
    let (mut by, mut why) = (None, None);
    loop {
        flags = match flags {
            [] => {
                return Ok(Live::Note(Note::Finish(
                    item,
                    outcome,
                    by.unwrap_or(FinishBy::Here),
                    why,
                )));
            }
            ["--branch", b, rest @ ..] if by.is_none() => {
                by = Some(FinishBy::Branch((*b).to_owned()));
                rest
            }
            ["--start", e, rest @ ..] if by.is_none() && is_event_id(e) => {
                by = Some(FinishBy::Start((*e).to_owned()));
                rest
            }
            ["--why", w, rest @ ..] if why.is_none() => {
                why = Some((*w).to_owned());
                rest
            }
            _ => {
                return Err("`journal finish <item> <outcome>` takes nothing more, or \
                     `--branch <b>` or `--start E<n>`, and `--why <text>`"
                    .to_owned());
            }
        };
    }
}

/// `words` as a live-state subcommand: `None` when they are another one,
/// an error when they are this one's, badly.
pub fn parse(words: &[&str]) -> Option<Result<Live, String>> {
    let id = |id: &str| check_id(id).map(|()| id.to_owned());
    Some(match words {
        ["journal"] => Ok(Live::Journal),
        ["journal", "start", item, flags @ ..] => id(item).and_then(|i| start_flags(i, flags)),
        ["journal", "usage", item, flags @ ..] => id(item).and_then(|i| usage_flags(i, flags)),
        ["journal", "finish", item, outcome, flags @ ..] => {
            id(item).and_then(|i| finish_flags(i, outcome, flags))
        }
        ["journal", "rework", item, "--caused-by", by] => {
            id(item).and_then(|i| Ok(Live::Note(Note::Rework(i, id(by)?))))
        }
        ["journal", "--compacted"] => Ok(Live::Compacted(None)),
        ["journal", "--compacted", "--as", worker] => {
            Ok(Live::Compacted(Some((*worker).to_owned())))
        }
        ["journal", ..] => Err(
            "`journal` takes nothing, or start, finish, usage, rework or --compacted".to_owned(),
        ),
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
    let (mut until, mut after) = (false, None);
    loop {
        flags = match flags {
            [] => {
                let until = match (until, after) {
                    (true, Some(n)) if !once => Some(n),
                    (false, None) => None,
                    _ => {
                        return Err("`--until-event` and `--after E<n>` go together, without \
                             `--once`"
                            .to_owned());
                    }
                };
                return Ok(Live::Watch {
                    every,
                    once,
                    base,
                    until,
                });
            }
            ["--until-event", rest @ ..] => {
                until = true;
                rest
            }
            ["--after", e, rest @ ..] => {
                after = Some(
                    e.strip_prefix('E')
                        .and_then(|n| n.parse::<u64>().ok())
                        .ok_or_else(|| format!("`--after` takes an event id E<n>, not `{e}`"))?,
                );
                rest
            }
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
                Note::Usage(args) => {
                    let kind = usage_event(root, &args, &lock.events()?, &writer)?;
                    lock.append(kind, &writer)?
                }
                Note::Start(item, with) => {
                    let before = lock.events()?.len();
                    let (event, new) =
                        lock.start_with(&item, git::toplevel(root)?, &with, &writer)?;
                    let resumed = !new && lock.events()?.len() > before;
                    if resumed {
                        eprintln!(
                            "shuyi-crew: `{item}` resumes its open start ({}) with session {}",
                            event.id,
                            with.session.as_deref().unwrap_or_default()
                        );
                    } else if !new {
                        eprintln!(
                            "shuyi-crew: `{item}` is already started on this branch ({}): \
                             nothing journaled",
                            event.id
                        );
                    }
                    event
                }
                Note::Finish(item, outcome, by, why) => {
                    lock.finish(&item, &outcome, why.as_deref(), &by, &writer)?
                }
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
        Live::Watch {
            every,
            once,
            base,
            until,
        } => loop {
            let (events, notes) = {
                let lock = store.lock()?;
                watch::pass(&lock, root, &writer, &base)?
            };
            for note in notes {
                eprintln!("shuyi-crew: {note}");
            }
            // With `--until-event`, what this pass wrote is printed with
            // the rest of what it waited for, once.
            for event in events.iter().filter(|_| until.is_none()) {
                println!(
                    "{}",
                    serde_json::to_string(event).map_err(|e| e.to_string())?
                );
            }
            if once {
                break;
            }
            if let Some(n) = until {
                let events = store.events()?;
                let new = watch::after(&events, n);
                if !new.is_empty() {
                    for e in new {
                        println!("{}", serde_json::to_string(e).map_err(|e| e.to_string())?);
                    }
                    break;
                }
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
