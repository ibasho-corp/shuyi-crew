//! `shuyi-crew announce` (ticket 0066): reads the journal's open runs
//! (ticket 0124: a course's run's peers, its own handle), the harness's
//! session list,
//! the worktrees and the journal of this repository and of each one
//! listed in `shuyi-crew.peers.repository`, asks each one's project which
//! item its sessions work (`commands.sessions`), and prints who to tell
//! what, by `shuyi_crew::announce`'s rule. `announce --step` prints the
//! step a project's `work-ticket` follows; `main` answers it at once, as
//! it needs no `shuyi-crew.ron`. It prints the open claims of checks that
//! fail on `main` too (`shuyi-crew fix`, ticket 0084).

use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use shuyi_crew::announce::{
    self, Answers, CONFIG_KEY, Failed, Intent, Named, Repository, SESSIONS_SCHEMA, Session,
    SessionQuery, SessionsV1, Started, Verdicts, Wait,
};
use shuyi_crew::{git, secret};

use crate::config::{self, Config};
use crate::report;
use crate::run::{ProjectCommand, check_id};
use crate::store::{self, Kind, Store, Waits, open_starts, session_of};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew announce <item> [--me <session>] [--sessions <file>|-] [--json]
            [--file <path>[:<what>]]... [--new <path>[:<what>]]...
            [--failed <address>:<words>]...
                                  tell the other sessions what this one starts
                                  on: a run with an open start on this branch
                                  tells the journal's other open runs (of the
                                  course, when one runs) at their handles, its
                                  own handle its --me, the conductor never;
                                  of the harness's session list (JSON, in
                                  <file> or on stdin), the ones to tell, each
                                  with its `[shuyi-intent]` message (the files
                                  of <item>'s footprint, --file and --new),
                                  and why each other one is left out (another
                                  repository, no item, done, itself, or a run
                                  that only waits: its branch and the announced
                                  files it changes, to read, not to message); the
                                  `Coordinated:` lines for the pull request,
                                  and each claimed fix of a check failing on
                                  main (`fix who`), to wait for and never fix;
                                  --failed a send the harness refused twice.
                                  Which item a session works is its project's
                                  `commands.sessions`, or its journal's start.
                                  Without --sessions or a start, the message
                                  alone. Its
                                  words name what changes, never a secret
                                  value or a file's contents
  shuyi-crew announce --step      print the step a project's work-ticket
                                  follows to announce: when, how to send,
                                  answer and record. Needs no shuyi-crew.ron
";

/// `announce`'s arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    /// The item announced.
    pub item: String,
    /// `--me`: the session asking, never told.
    pub me: Option<String>,
    /// `--sessions`: the list's file, `-` for standard input; none read
    /// when left out.
    pub sessions: Option<String>,
    /// `--file`: a file it changes, and what changes.
    pub files: Vec<Named>,
    /// `--new`: a file it adds.
    pub new: Vec<Named>,
    /// `--failed`: a send the harness refused twice.
    pub failed: Vec<Failed>,
    /// `--json`: the report as JSON.
    pub json: bool,
}

impl Args {
    /// Refuses a credential in its free text: the words of `--file`,
    /// `--new` and `--failed`, which go to other sessions or a pull
    /// request's body (ticket 0028).
    pub fn no_credential(&self) -> Result<(), String> {
        for (flag, named) in self
            .files
            .iter()
            .map(|n| ("--file", n))
            .chain(self.new.iter().map(|n| ("--new", n)))
        {
            secret::refuse(flag, &named.path)?;
            if let Some(what) = &named.what {
                secret::refuse(flag, what)?;
            }
        }
        for failed in &self.failed {
            secret::refuse("--failed", &failed.words)?;
        }
        Ok(())
    }
}

/// `words` as `announce`'s arguments: `None` when they are another
/// subcommand's. `--step` is `main`'s.
pub fn parse(words: &[&str]) -> Option<Result<Args, String>> {
    let ["announce", rest @ ..] = words else {
        return None;
    };
    Some(parse_rest(rest))
}

fn parse_rest(rest: &[&str]) -> Result<Args, String> {
    let shape = "`announce` takes `<item> [--me <session>] [--sessions <file>|-]`, or `--step`";
    let Some((item, flags)) = rest
        .split_first()
        .filter(|(item, _)| !item.starts_with('-'))
    else {
        return Err(shape.to_owned());
    };
    check_id(item)?;
    let mut args = Args {
        item: (*item).to_owned(),
        me: None,
        sessions: None,
        files: Vec::new(),
        new: Vec::new(),
        failed: Vec::new(),
        json: false,
    };
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        let mut value = || {
            flags
                .next()
                .map(|v| (*v).to_owned())
                .ok_or_else(|| format!("`{flag}` needs a value"))
        };
        match *flag {
            "--json" => args.json = true,
            "--me" => args.me = Some(value()?),
            "--sessions" => args.sessions = Some(value()?),
            "--file" => args.files.push(Named::parse(&value()?)?),
            "--new" => args.new.push(Named::parse(&value()?)?),
            "--failed" => args.failed.push(Failed::parse(&value()?)?),
            other => return Err(format!("`announce` doesn't take `{other}`: {shape}")),
        }
    }
    Ok(args)
}

/// A repository read for the rule: what it holds, where it is, and its
/// `commands.sessions` line, if its `shuyi-crew.ron` names one.
struct Read {
    repository: Repository,
    root: PathBuf,
    sessions: Option<String>,
}

/// Runs `announce` in `root`, its project's `config`.
pub fn run(root: &Path, config: &Config, args: &Args) -> Result<ExitCode, String> {
    let footprint = crate::plan::footprint(root, &config.commands.footprint, &args.item)?;
    let branch = git::branch(root)?;
    let intent = Intent::new(&args.item, &branch, &footprint, &args.files, &args.new)?;
    let mut warnings = Vec::new();
    let read = repositories(root, config, &mut warnings)?;
    // This worktree's run (ticket 0124): its open start names its handle,
    // and the journal's other open starts are its peers, with no list.
    let here = &read[0].repository;
    // `root` may be `.`: a start records its worktree's top level.
    let top = git::toplevel(root).unwrap_or_else(|_| root.display().to_string());
    let own = announce::own_start(&here.started, &top, &branch).cloned();
    let course = course_of(root);
    let listed_sessions = match &args.sessions {
        Some(from) => read_sessions(from)?,
        None => Vec::new(),
    };
    let conductor = announce::conductor_of(
        &listed_sessions,
        course.as_ref().and_then(|c| c.worktree.as_deref()),
    );
    let (journal_sessions, unreachable, waiting) = match &own {
        Some(own) => announce::journal_peers(
            &here.started,
            own,
            course.as_ref().map(|c| c.items.as_slice()),
        ),
        None => (Vec::new(), Vec::new(), Vec::new()),
    };
    let peers: std::collections::BTreeSet<String> = journal_sessions
        .iter()
        .filter_map(|s| s.id.clone())
        .collect();
    let (sessions, conductor_left) = announce::merge(journal_sessions, listed_sessions, &conductor);
    let (me, note) = announce::pick_me(
        args.me.as_deref(),
        own.as_ref().and_then(|s| s.session.as_deref()),
        &conductor,
    );
    warnings.extend(note);
    sources(args, own.is_some(), me.is_some(), &mut warnings)?;
    let repositories: Vec<Repository> = read.iter().map(|r| r.repository.clone()).collect();
    let me = me.as_deref();
    let asked = announce::queries(&sessions, &repositories, me);
    let answers: Answers = read
        .iter()
        .zip(&asked)
        .map(|(r, queries)| answer(r, queries, &mut warnings))
        .collect();
    let mut verdicts = announce::eligible(&sessions, &repositories, me, &answers);
    verdicts.left_out.extend(conductor_left);
    verdicts.left_out.extend(waiting);
    verdicts.unreachable.extend(unreachable);
    announce::settle(&mut verdicts, &peers);
    shared_files(
        root,
        config,
        &intent,
        &here.name,
        &mut verdicts,
        &mut warnings,
    );
    if !verdicts.unknown.is_empty() {
        warnings.push(format!(
            "{} session(s) could not be placed: listed under `unknown`, not told",
            verdicts.unknown.len()
        ));
    }
    if !verdicts.unreachable.is_empty() {
        warnings.push(format!(
            "{} open run(s) of the journal can't be told: listed under `unreachable`",
            verdicts.unreachable.len()
        ));
    }
    let mut report = announce::report(
        &intent,
        (args.sessions.is_some(), own.is_some()),
        &repositories,
        verdicts,
        &args.failed,
    )?;
    // The claims of checks failing on `main` (ticket 0084): a session that
    // starts after a claim learns it here, with no message. No lock is
    // held: they are read from `origin`.
    match crate::fix_cmd::claims(root, config) {
        Ok(fixes) => report.fixes = fixes,
        Err(e) => warnings.push(format!(
            "the fix claims can't be read ({e}): run `shuyi-crew fix who` before fixing a check \
             that fails on main"
        )),
    }
    if args.json {
        let text = serde_json::to_string_pretty(&report).map_err(|e| e.to_string())?;
        println!("{text}");
    } else {
        print!("{}", announce::render(&report));
    }
    for warning in warnings {
        eprintln!("shuyi-crew: warning: {warning}");
    }
    Ok(ExitCode::SUCCESS)
}

/// Says on each run left out because it only waits (ticket 0205) which of
/// `intent`'s files its branch changes since it left `main`, so the session
/// announcing reads that branch instead of waking its worker. A read that
/// fails is a warning; another repository's paths (not `here`'s) are not
/// compared.
fn shared_files(
    root: &Path,
    config: &Config,
    intent: &Intent,
    here: &str,
    verdicts: &mut Verdicts,
    warnings: &mut Vec<String>,
) {
    let target = report::target(config);
    for left in &mut verdicts.left_out {
        let Some(branch) = left.waiting.as_ref().and_then(|w| w.branch.clone()) else {
            continue;
        };
        if left.line.repository.as_deref().is_some_and(|r| r != here) {
            continue;
        }
        match report::changed(root, &target, &format!("refs/heads/{branch}")) {
            Ok(mut paths) => {
                paths.retain(|path| {
                    intent
                        .starting
                        .iter()
                        .chain(&intent.adding)
                        .any(|named| report::covers(&named.path, path))
                });
                left.share(paths);
            }
            Err(e) => warnings.push(format!(
                "the files `{branch}` changes can't be read ({e}): its run only waits and isn't \
                 told, so read that branch yourself for a file you share"
            )),
        }
    }
}

/// Checks what the announce tells from (ticket 0124): `--sessions` needs a
/// `me` (`--me`, or the run's handle), `--failed` a source (the list, or
/// this branch's open start), and neither source is a warning.
fn sources(
    args: &Args,
    started: bool,
    has_me: bool,
    warnings: &mut Vec<String>,
) -> Result<(), String> {
    if args.sessions.is_some() && !has_me {
        return Err(
            "`--sessions` needs `--me <your address>`: the session asking is never told, and \
             this worktree's open start names no session handle"
                .to_owned(),
        );
    }
    if args.sessions.is_none() && !started {
        if !args.failed.is_empty() {
            return Err(
                "`--failed` needs the `--sessions` list it was told from, or this branch's open \
                 start in the journal"
                    .to_owned(),
            );
        }
        warnings.push(
            "no --sessions and no open start on this branch: no session list was read, so no \
             session is told"
                .to_owned(),
        );
    }
    Ok(())
}

/// The harness's session list, from the file `from` or, for `-`, standard
/// input.
fn read_sessions(from: &str) -> Result<Vec<Session>, String> {
    let text = if from == "-" {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| format!("standard input can't be read: {e}"))?;
        text
    } else {
        std::fs::read_to_string(from).map_err(|e| format!("--sessions {from}: {e}"))?
    };
    serde_json::from_str(&text).map_err(|e| {
        format!(
            "--sessions {from} is not a JSON array of sessions ({e}): give the harness's session \
             list"
        )
    })
}

/// This repository and each one listed in [`CONFIG_KEY`]. A listed one
/// that can't be read is left out with a warning; this one is an error.
fn repositories(
    root: &Path,
    config: &Config,
    warnings: &mut Vec<String>,
) -> Result<Vec<Read>, String> {
    let mut read = vec![Read {
        repository: repository(root, false)?,
        root: root.to_path_buf(),
        sessions: config.commands.sessions.clone(),
    }];
    for listed in listed(root, warnings) {
        let path = PathBuf::from(&listed);
        let sessions = match config::load(&path) {
            Ok(Some(config)) => config.commands.sessions,
            Ok(None) => None,
            Err(e) => {
                warnings.push(format!("{CONFIG_KEY} {listed} is left out: {e}"));
                continue;
            }
        };
        match repository(&path, true) {
            Ok(repository) => read.push(Read {
                repository,
                root: path,
                sessions,
            }),
            Err(e) => warnings.push(format!("{CONFIG_KEY} {listed} is left out: {e}")),
        }
    }
    Ok(read)
}

/// The roots git's config lists in [`CONFIG_KEY`], in this clone's own
/// config: none when it lists none.
fn listed(root: &Path, warnings: &mut Vec<String>) -> Vec<String> {
    let args = ["config", "--local", "--get-all", CONFIG_KEY];
    match git::run(root, &args) {
        Ok(out) if out.status.success() => String::from_utf8_lossy(&out.stdout)
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect(),
        // Exit 1: the key isn't set.
        Ok(out) if out.status.code() == Some(1) => Vec::new(),
        Ok(out) => {
            warnings.push(format!(
                "`git {}` failed ({}): no other repository is read",
                args.join(" "),
                git::reason(&out)
            ));
            Vec::new()
        }
        Err(e) => {
            warnings.push(format!("{e}: no other repository is read"));
            Vec::new()
        }
    }
}

/// The repository whose worktree `root` is in: its worktrees and their
/// branches, its name, and its journal's open starts.
fn repository(root: &Path, listed: bool) -> Result<Repository, String> {
    let (worktrees, branches) =
        announce::parse_worktrees(&git::text(root, &["worktree", "list", "--porcelain"])?);
    if worktrees.is_empty() {
        return Err(format!("{} lists no worktree", root.display()));
    }
    let name = git::text(root, &["remote", "get-url", "origin"]).map_or_else(
        |_| worktrees[0].clone(),
        |url| shuyi_crew::ids::repo_of(&url),
    );
    Ok(Repository {
        name,
        worktrees,
        branches,
        listed,
        started: started(root)?,
    })
}

/// The open starts of the journal of the clone `root` is in; none when it
/// has no store. Read, never made: another repository's git folder gets
/// nothing written to it here.
fn started(root: &Path) -> Result<Vec<Started>, String> {
    let dir = git::common_dir(root)?.join(store::DIR);
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let events = Store::at(dir)?.events()?;
    Ok(open_starts(&events)
        .into_iter()
        .filter_map(|start| {
            let Kind::Start { item, worktree, .. } = &start.kind else {
                return None;
            };
            Some(Started {
                item: item.clone(),
                branch: start.branch.clone(),
                // The handle the run has now: the conductor journals it in
                // a `session` event after the start (ticket 0124).
                session: session_of(&events, start),
                worktree: Some(worktree.clone()).filter(|w| !w.is_empty()),
                // A message would set a paused worker going (ticket 0130).
                waits: if store::paused(&events, start).is_some() {
                    Some(Wait::Paused)
                } else {
                    store::waits(&events, start).map(|w| match w {
                        Waits::Merge => Wait::Merge,
                        Waits::Lock => Wait::Lock,
                    })
                },
            })
        })
        .collect())
}

/// The course in force in this clone's journal, if one runs and the
/// journal can be read: its items and its conductor's worktree.
fn course_of(root: &Path) -> Option<crate::course::Now> {
    let dir = git::common_dir(root).ok()?.join(store::DIR);
    if !dir.is_dir() {
        return None;
    }
    let events = Store::at(dir).ok()?.events().ok()?;
    crate::course::now(&events)
}

/// What `read`'s project answers about `queries`: nothing is asked when
/// there are none; without its `commands.sessions`, or when that fails,
/// why, with a warning.
fn answer(
    read: &Read,
    queries: &[SessionQuery],
    warnings: &mut Vec<String>,
) -> Result<std::collections::BTreeMap<String, announce::SessionItem>, String> {
    let name = &read.repository.name;
    if queries.is_empty() {
        return Ok(std::collections::BTreeMap::new());
    }
    let Some(line) = &read.sessions else {
        warnings.push(format!(
            "{name}'s shuyi-crew.ron names no `commands.sessions`: its sessions are told only by \
             its journal's open starts (docs/announce.md)"
        ));
        return Err(format!(
            "{name}'s shuyi-crew.ron names no `commands.sessions`"
        ));
    };
    let input = serde_json::to_string(&SessionsV1 {
        schema: SESSIONS_SCHEMA.to_owned(),
        sessions: queries.to_vec(),
    })
    .map_err(|e| e.to_string())?;
    let command = ProjectCommand::new("commands.sessions", line, &[]);
    let rows = command
        .json_with(&read.root, Some(&input))
        .and_then(|value| {
            announce::read_answer(&value).map_err(|e| {
                format!(
                    "{} printed an answer that isn't session-items v1 (docs/announce.md): {e}",
                    command.name()
                )
            })
        });
    rows.map_err(|e| {
        warnings.push(e);
        format!("{name}'s `commands.sessions` failed: see its warning")
    })
}
