//! The live-state subcommands, `journal`, `claim`, `release` and `watch`:
//! their arguments, and what each prints.

use std::collections::BTreeSet;
use std::path::Path;
use std::process::ExitCode;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use shuyi_crew::secret;

use crate::charter;
use crate::claim;
use crate::config::{Commands, Config};
use crate::git;
use crate::hosted::{Hosted, Woke};
use crate::listen::TIDIES;
use crate::now::Now;
use crate::others;
use crate::owed::{self, Owe};
use crate::report;
use crate::run::{ProjectCommand, check_id};
use crate::step::StepV1;
use crate::store::{
    Event, FinishBy, Kind, Locked, Outcome, StartWith, Store, WAITS_UNFINISHED, WHY_BYTES, Waits,
    Writer, session_of,
};
use crate::watch;
use crate::watch::aside::Aside;
use crate::watch::question::{self, Asking, Holds, Told};

/// The help lines of these subcommands.
pub const HELP: &str = "\
\x20 shuyi-crew journal              print the journal, one event a line (JSON)
  shuyi-crew journal start <item> [--session <handle>] [--parent <branch>]
                                  a worker starts <item> on this branch, its
                                  harness session <handle> (its conductor's
                                  record); again, it prints the open start's
                                  id and journals nothing but a new handle;
                                  --parent: a sub-agent's branch, one holder
                                  and one run with <branch>; refused (exit 3)
                                  while this branch has another item's start
                                  open, or <item>'s in another worktree
  shuyi-crew journal start <item> --own <handle>
                                  ... a session the user started, recording
                                  its own <handle>; journals it only on a run
                                  it started so and no conductor's handle is
                                  on: never a conductor's worker's to pass
  shuyi-crew journal finish <item> <outcome> [--branch <b>] [--start E<n>]
            [--waits merge|lock] [--why <text>]
                                  ... and ends it. <outcome> is one of:
                                  landed, abandoned (they close <item>'s
                                  open start on this branch, on <b>, or
                                  E<n>); capped:tool-calls, capped:bytes,
                                  capped:context, capped:time, errored:api,
                                  errored:usage-limit, errored:harness-crash,
                                  errored:model-mismatch, errored:tool,
                                  ended-unfinished (they end the session
                                  only, the start kept open); any other
                                  word is bad usage. Refused (exit 3) when
                                  there is no such start. --start names one
                                  run: use it to finish a run you saw
                                  earlier; --branch whichever is open there
                                  now; --waits, with ended-unfinished only:
                                  nothing is left but its pull request's
                                  merge, or its turn at the land lock, so
                                  the run takes no slot and isn't offered
                                  until then; <text> says why, never a
                                  secret value or a file's contents
  shuyi-crew journal usage <item> --harness <h> --role <r> --effort <e>
            --file <json> [--branch <b> | --start E<n>]
                                  journal one session's usage, keyed to
                                  <item>'s start: <r> is worker, successor,
                                  sub-agent or validator; <e> is low,
                                  medium, high, xhigh or max; <json> holds
                                  what the harness reported, and a field its
                                  harnesses.ron row doesn't report is refused
  shuyi-crew journal rework <item> --caused-by <id>
                                  <item> is redone because of <id>
  shuyi-crew journal ask <item>   this run's worker put a question to the
                                  user in its own session and waits: the
                                  run reads needs-you (ticket 0089)
  shuyi-crew journal answered <item>
                                  the user answered it: at work again
  shuyi-crew journal pause <item> [--why <text>]
                                  <item>'s open run is paused: it reads
                                  waiting, keeps its slot, and no step starts
                                  a worker for it; the conductor's call, so
                                  it quotes --ack; safe to repeat; <text>
                                  says why, on the user's map: never a
                                  secret value or a file's contents
  shuyi-crew journal resume <item>
                                  it goes on: at work again; quotes
                                  --ack; safe to repeat
  shuyi-crew journal owe --what <text> --to <user or item> --due <when>
                                  something is owed: a promise made for later,
                                  journaled in the turn that makes it (ticket
                                  0136). <when> is after-compaction (this
                                  checkout's chat's next one), after:<item>
                                  (it landed), course-end (nothing is left to
                                  run) or next-message (the user's next one);
                                  <text> is one line, at most 300 bytes, never
                                  a secret value or a file's contents.
                                  `status` prints the open ones, `step` those
                                  due
  shuyi-crew journal owe --kept E<n>
                                  what the owed line E<n> promised was done
  shuyi-crew journal owe --dropped E<n> --why <text>
                                  the user no longer wants it: <text> is what
                                  they said, never a secret value or a file's
                                  contents
  shuyi-crew journal held worker-waits --from <agent id>
  shuyi-crew journal held worker-reported --from <agent id>
  shuyi-crew journal held no-review --from #<pull request>
                                  a notice that needs nothing was kept from
                                  starting a turn in the conductor's chat:
                                  Shuyi Studio's to call, before it holds one
                                  (ticket 0262); it wakes nobody. With `--by
                                  <ms since the epoch>`, one not written by
                                  then is not counted
  shuyi-crew journal held         how many of each kind were, since the course
                                  began
  shuyi-crew claim <path>...      claim the resources these paths write,
                                  before you write them: an agent's choice,
                                  so it quotes --ack; refused (exit 3),
                                  claiming nothing, when another live run
                                  holds one exclusively
  shuyi-crew claim --staged [--json]
                                  the same for the staged paths, with no
                                  --ack: the pre-commit hook's, run before
                                  every commit, never an agent's to call; it
                                  refuses no commit for another run's claim
                                  but records, and says once, that this
                                  branch can't land before that run;
                                  --json: as `claim --check --json`
  shuyi-crew claim --share <resource> --with <item>
                                  let <item>'s run in on <resource>, which
                                  this run holds, once you two agreed your
                                  edits: both hold it, and neither's commit
                                  or landing waits for the other; an agent's
                                  choice, so it quotes --ack; refused (exit
                                  3) when this run doesn't hold it, or
                                  <item> has no open run in this clone
  shuyi-crew claim --check <path>... [--json]
                                  whether a claim of these paths would be
                                  granted, claiming nothing: no --ack, no
                                  journal event, nothing pushed; it fetches
                                  origin's claim refs first, and when it
                                  can't, says unknown (stale refs never
                                  grant). Exit 0 granted, 1 refused, 3
                                  unknown. --json: {ok, unknown,
                                  last_fetch_secs, refused, agent, user}
  shuyi-crew release              let go of this branch's claims, on origin
                                  too: when your run is done with them;
                                  prints what it freed
  shuyi-crew release --holder <branch>
                                  let go of <branch>'s, once this clone sees
                                  that run is gone: refused (exit 3) while
                                  <branch> is live, or its liveness can't be
                                  read here
  shuyi-crew release --holder <branch> --force --why <reason>
                                  the user's, for a run they say is
                                  abandoned: frees it live or not, <reason>
                                  journaled; never an agent's to pass;
                                  <reason> says why, never a secret value or
                                  a file's contents
  shuyi-crew watch [--every <seconds>] [--base <ref>] [--fetch]
                                  merge every pair of live branches, and each
                                  with <ref> (the main `land` lands on: the
                                  local <main>, or origin/<main> for a pull
                                  request), every <seconds> (60), until
                                  stopped; journal each new conflict, its
                                  paths in a `regenerated` resource marked
                                  mechanical: the conductor's background loop;
                                  --fetch: fetch origin's <main> first, each
                                  pass, and other clones' runs (branches
                                  with a claim ref or an open pull request
                                  on origin), each live branch merged with
                                  them too; nothing is pushed
  shuyi-crew watch --once [--base <ref>] [--fetch]
                                  one pass, then exit 0: to check now, from
                                  a script or between waves
  shuyi-crew watch --until-event --after E<n> [--every <seconds>] [--base <ref>]
            [--fetch] [--harness <h> [--agents <n>]] [--prose]
                                  the loop, until the first pass after which
                                  the journal holds an event the conduct
                                  skill acts on with an id after E<n>,
                                  whoever wrote it: exit 0, printing them;
                                  E<n> is kept as the conductor's last
                                  handled event, which the stop hook reads;
                                  --harness: before it exits, it runs `step`
                                  and prints its answer as the last line,
                                  under the limit the course keeps then:
                                  --agents changes that limit as the watcher
                                  starts, never later (ticket 0193);
                                  --prose: the conductor's form, a line of
                                  prose an event and the step's prose,
                                  bounded (ticket 0122); on GitHub it hears
                                  the course's pull requests live (ticket
                                  0255). One a clone: a second one takes
                                  over, and the first ends. Refused (exit 3)
                                  while a worker of the course is a chat of
                                  its own, whose course calls --now
  shuyi-crew watch --now [--after E<n>] [--base <ref>] [--fetch]
            [--harness <h> [--agents <n>]] [--prose]
                                  one look, for a course whose workers are
                                  chats of their own (ticket 0097): what
                                  merged, every event the conduct skill acts
                                  on since the last one handled, which the
                                  store keeps (E<n>: again from there), then
                                  `step` when it may have something to do.
                                  It waits for no event; with nothing new it
                                  says so and launches nothing. Where none is
                                  alive it starts the watcher beside such a
                                  course, a process of its own (ticket 0258)
";

/// A live-state subcommand, its arguments checked.
pub enum Live {
    /// Print the journal.
    Journal,
    /// Journal an event of this kind.
    Note(Note),
    /// Something is owed, or no longer (`journal owe`, ticket 0136).
    Owe(Owe),
    /// A notice that needs nothing was held back from the conductor's chat:
    /// which, and what it came from; `None` prints the counts (`journal
    /// held`, ticket 0262).
    Held(Option<Counted>),
    /// Claim what these paths write; `None` is the staged ones.
    Claim {
        /// The paths; `None` is the staged ones.
        paths: Option<Vec<String>>,
        /// Answer in JSON (`--staged --json`).
        json: bool,
    },
    /// Check, claiming nothing, whether a claim of these paths would be
    /// granted (ticket 0044).
    Check {
        /// The paths.
        paths: Vec<String>,
        /// Answer in JSON.
        json: bool,
    },
    /// Let another item's run in on a resource this run holds (ticket
    /// 0151).
    Share {
        /// The resource's id.
        resource: String,
        /// The item whose run is let in.
        item: String,
    },
    /// Let go of a holder's claims.
    Release {
        /// The holder; `None` is this branch.
        holder: Option<String>,
        /// With `--force`, the user's reason (`--why`).
        force: Option<String>,
    },
    /// A worker's chat was compacted; `None` is this branch's worker.
    Compacted(Option<String>),
    /// A worker's handoff block, from the journal and the claims (ticket
    /// 0042); `None` is this branch's worker.
    Handoff(Option<String>),
    /// One look at everything since the last event handled (ticket 0097).
    Now(Box<Now>),
    /// Watch for conflicts.
    Watch {
        /// Seconds between passes.
        every: u64,
        /// One pass only.
        once: bool,
        /// What each branch is merged with too; `None` is the `main`
        /// `land` lands on.
        base: Option<String>,
        /// Fetch `origin`'s `main` before each pass.
        fetch: bool,
        /// Until an event the conductor acts on comes after `E<n>`.
        until: Option<u64>,
        /// With `until`, the harness `step` launches in, run before it
        /// exits (ticket 0102), and the user's agent count.
        step: Option<(String, Option<u32>)>,
        /// With `until`, the conductor's prose in place of JSON lines
        /// (ticket 0122).
        prose: bool,
    },
}

/// An event a worker journals.
pub enum Note {
    Usage(Box<UsageArgs>),
    Start(String, StartWith),
    Finish(String, Outcome, FinishBy, Option<String>, Option<Waits>),
    Rework(String, String),
    /// `journal ask <item>` (false) or `journal answered <item>` (true),
    /// ticket 0089.
    Ask(String, bool),
    /// `journal pause <item>`, with its why (ticket 0130).
    Pause(String, Option<String>),
    /// `journal resume <item>`.
    Resume(String),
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
        FinishBy::Start(id) | FinishBy::StartOn(id, _) => {
            events.iter().filter(of_item).find(|s| &s.id == id)
        }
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
        session: None,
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
            [] if with.own.is_some() && (with.session.is_some() || with.parent.is_some()) => {
                return Err(
                    "`--own` is a session the user started, recording its own handle: \
                     it goes without `--session` (a conductor's record of its worker) and \
                     `--parent` (a sub-agent's branch)"
                        .to_owned(),
                );
            }
            [] => return Ok(Live::Note(Note::Start(item, with))),
            ["--own", h, rest @ ..] if with.own.is_none() => {
                check_id(h).map_err(|e| format!("`--own`: {e}"))?;
                with.own = Some((*h).to_owned());
                rest
            }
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
                     `--session <handle>` and `--parent <branch>`, or `--own <handle>`"
                    .to_owned());
            }
        };
    }
}

/// `journal finish <item> <outcome>`'s flags.
fn finish_flags(item: String, outcome: &str, mut flags: &[&str]) -> Result<Live, String> {
    let outcome = Outcome::parse(outcome)?;
    let (mut branch, mut start, mut why, mut waits) = (None, None, None, None);
    loop {
        flags = match flags {
            [] => {
                if waits.is_some() && outcome != Outcome::EndedUnfinished {
                    return Err(WAITS_UNFINISHED.to_owned());
                }
                let by = match (branch, start) {
                    (None, None) => FinishBy::Here,
                    (Some(b), None) => FinishBy::Branch(b),
                    (None, Some(e)) => FinishBy::Start(e),
                    (Some(b), Some(e)) => FinishBy::StartOn(e, b),
                };
                return Ok(Live::Note(Note::Finish(item, outcome, by, why, waits)));
            }
            ["--branch", b, rest @ ..] if branch.is_none() => {
                branch = Some((*b).to_owned());
                rest
            }
            ["--start", e, rest @ ..] if start.is_none() && is_event_id(e) => {
                start = Some((*e).to_owned());
                rest
            }
            ["--waits", w, rest @ ..] if waits.is_none() => {
                waits = Some(
                    Waits::read(w)
                        .ok_or_else(|| format!("`--waits` is `merge` or `lock`, not `{w}`"))?,
                );
                rest
            }
            ["--why", w, rest @ ..] if why.is_none() => {
                why = Some((*w).to_owned());
                rest
            }
            _ => {
                return Err("`journal finish <item> <outcome>` takes nothing more, or \
                     `--branch <b>`, `--start E<n>`, `--waits merge|lock` and `--why <text>`"
                    .to_owned());
            }
        };
    }
}

/// A notice for `journal held` to count (ticket 0262).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Counted {
    /// Which of [`HELD`].
    notice: String,
    /// What it came from.
    from: String,
    /// When its caller stops waiting, in milliseconds since the epoch: past
    /// it the notice got through, so it is never counted as held.
    by: Option<u64>,
}

/// The notices `journal held` counts (ticket 0262).
const HELD: [&str; 3] = ["worker-waits", "worker-reported", "no-review"];

/// `journal held`'s arguments.
fn held_flags(flags: &[&str]) -> Result<Live, String> {
    let (flags, by) = match flags {
        [rest @ .., "--by", by] => (
            rest,
            Some(by.parse::<u64>().map_err(|_| {
                format!("`--by` is a time in milliseconds since the epoch, not `{by}`")
            })?),
        ),
        _ => (flags, None),
    };
    let [notice, "--from", from] = flags else {
        return match flags {
            [] if by.is_none() => Ok(Live::Held(None)),
            _ => Err(
                "`journal held` takes nothing, `worker-waits --from <agent id>`, \
                 `worker-reported --from <agent id>` or `no-review --from #<pull request>`"
                    .to_owned(),
            ),
        };
    };
    let known = match *notice {
        "worker-waits" | "worker-reported" => {
            (1..=128).contains(&from.len())
                && from
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "-_.:@".contains(c))
        }
        "no-review" => from
            .strip_prefix('#')
            .is_some_and(|n| n.parse::<u64>().is_ok_and(|n| n > 0)),
        _ => {
            return Err(format!(
                "`journal held` counts {}, not `{notice}`",
                HELD.join(", ")
            ));
        }
    };
    if !known {
        return Err(
            "`--from` is the id of the agent, or for `no-review` the pull request, \
             `#<number>`"
                .to_owned(),
        );
    }
    Ok(Live::Held(Some(Counted {
        notice: (*notice).to_owned(),
        from: (*from).to_owned(),
        by,
    })))
}

/// A line for each kind of notice, with how many were held since the course
/// in force began, or, with none, in the whole journal.
fn held_counts(events: &[Event]) -> String {
    let began = crate::course::now(events)
        .and_then(|_| {
            events
                .iter()
                .rposition(|e| matches!(e.kind, Kind::Course { .. }))
        })
        .unwrap_or(0);
    HELD.map(|kind| {
        let count = events[began..]
            .iter()
            .filter(|e| matches!(&e.kind, Kind::NoticeHeld { notice, .. } if notice == kind))
            .count();
        format!("{kind} {count}")
    })
    .join("\n")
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
        ["journal", "ask", item] => id(item).map(|i| Live::Note(Note::Ask(i, false))),
        ["journal", "answered", item] => id(item).map(|i| Live::Note(Note::Ask(i, true))),
        ["journal", verb @ ("ask" | "answered"), rest @ ..] => Err(match rest {
            [] => format!("`journal {verb}` takes an item"),
            [_, more, ..] => format!("`journal {verb}` takes the item alone, not `{more}`"),
            [_] => format!("`journal {verb}` takes the item's id"),
        }),
        ["journal", "pause", item] => id(item).map(|i| Live::Note(Note::Pause(i, None))),
        ["journal", "pause", item, "--why", why] => {
            id(item).map(|i| Live::Note(Note::Pause(i, Some((*why).to_owned()))))
        }
        ["journal", "pause", ..] => {
            Err("`journal pause` takes an item, and `--why <text>`".to_owned())
        }
        ["journal", "resume", item] => id(item).map(|i| Live::Note(Note::Resume(i))),
        ["journal", "resume", ..] => Err("`journal resume` takes an item alone".to_owned()),
        ["journal", "owe", flags @ ..] => owed::parse(flags).map(Live::Owe),
        ["journal", "held", flags @ ..] => held_flags(flags),
        ["journal", "--compacted"] => Ok(Live::Compacted(None)),
        ["journal", "--compacted", "--as", worker] => {
            Ok(Live::Compacted(Some((*worker).to_owned())))
        }
        ["journal", "--handoff"] => Ok(Live::Handoff(None)),
        ["journal", "--handoff", "--as", worker] => Ok(Live::Handoff(Some((*worker).to_owned()))),
        ["journal", ..] => Err(
            "`journal` takes nothing, or start, finish, usage, rework, ask, answered, \
             pause, resume, owe, held, --compacted or --handoff"
                .to_owned(),
        ),
        ["claim", "--staged"] => Ok(Live::Claim {
            paths: None,
            json: false,
        }),
        ["claim", "--staged", "--json"] => Ok(Live::Claim {
            paths: None,
            json: true,
        }),
        ["claim", "--staged", ..] => Err(
            "`claim --staged` takes nothing more but `--json`: it is git's guard, run for \
             any commit, and takes no --ack"
                .to_owned(),
        ),
        ["claim", "--check", rest @ ..] => check_flags(rest),
        ["claim", "--share", resource, "--with", item] if !resource.trim().is_empty() => id(item)
            .map(|item| Live::Share {
                resource: (*resource).to_owned(),
                item,
            }),
        ["claim", "--share", ..] => Err(
            "`claim --share` takes one resource's id, then `--with <item>`, the item of the \
             run to let in"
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
            .map(|paths| Live::Claim {
                paths: Some(paths),
                json: false,
            }),
        ["claim", ..] => Err("`claim` takes `--staged`, `--check`, `--share` or paths".to_owned()),
        ["release", flags @ ..] => release_flags(flags),
        ["watch", flags @ ..] => watch_flags(flags),
        _ => return None,
    })
}

/// `claim --check`'s paths and `--json`: no `--ack`, no other flag.
fn check_flags(words: &[&str]) -> Result<Live, String> {
    let json = words.contains(&"--json");
    let mut paths = Vec::new();
    for w in words.iter().filter(|w| **w != "--json") {
        if w.starts_with("--") {
            return Err(format!(
                "`claim --check` takes paths and `--json`, not `{w}`: it claims nothing, so \
                 it takes no --ack; a path that starts with `--` is written `./{w}`"
            ));
        }
        paths.push(repo_path(w)?);
    }
    if paths.is_empty() {
        return Err("`claim --check` takes the paths to check".to_owned());
    }
    Ok(Live::Check { paths, json })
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

/// `release`'s flags: nothing, or `--holder <branch>`, with `--force`
/// and `--why <reason>` together.
fn release_flags(mut flags: &[&str]) -> Result<Live, String> {
    let (mut holder, mut force, mut why) = (None, false, None);
    loop {
        flags = match flags {
            [] => break,
            ["--holder", h, rest @ ..] if holder.is_none() && !h.starts_with("--") => {
                holder = Some((*h).to_owned());
                rest
            }
            ["--force", rest @ ..] if !force => {
                force = true;
                rest
            }
            ["--why", w, rest @ ..] if why.is_none() => {
                why = Some((*w).to_owned());
                rest
            }
            _ => {
                return Err(
                    "`release` takes nothing, or `--holder <branch>`; only the user \
                     adds `--force --why <reason>`"
                        .to_owned(),
                );
            }
        };
    }
    let force = match (force, why) {
        (false, None) => None,
        (true, Some(why)) if holder.is_some() && !why.trim().is_empty() => {
            if why.len() > WHY_BYTES {
                return Err(format!(
                    "`--why` is at most {WHY_BYTES} bytes; this one is {}: say it shorter, \
                     nothing is cut",
                    why.len()
                ));
            }
            Some(why)
        }
        (true, _) if holder.is_none() => {
            return Err("`--force` frees another run: it goes with `--holder <branch>`".to_owned());
        }
        (true, _) => {
            return Err(
                "`--force` is the user's, for a run they say is abandoned, and needs \
                 `--why <their reason>`: nothing is released"
                    .to_owned(),
            );
        }
        (false, Some(_)) => {
            return Err("`--why` goes with `--force`, the user's flag".to_owned());
        }
    };
    Ok(Live::Release { holder, force })
}

/// `watch --now`'s flags (ticket 0097), `words` without the `--now`.
fn now_flags(words: &[&str]) -> Result<Live, String> {
    if let Some(flag) = words
        .iter()
        .find(|w| ["--once", "--until-event", "--every", "--now"].contains(w))
    {
        return Err(format!(
            "`watch --now` is one look at everything since the last event handled: it doesn't \
             take `{flag}`"
        ));
    }
    // The rest are `--until-event`'s, whose `--after` is a must.
    let given = words.contains(&"--after");
    let mut all = vec!["--until-event"];
    if !given {
        all.extend(["--after", "E0"]);
    }
    all.extend_from_slice(words);
    let Live::Watch {
        base,
        fetch,
        until,
        step,
        prose,
        ..
    } = watch_flags(&all)?
    else {
        return Err("`watch --now` takes `watch --until-event`'s flags".to_owned());
    };
    Ok(Live::Now(Box::new(Now {
        after: until.filter(|_| given),
        base,
        fetch,
        step,
        prose,
    })))
}

fn watch_flags(mut flags: &[&str]) -> Result<Live, String> {
    if let ["--now", rest @ ..] = flags {
        return now_flags(rest);
    }
    let (mut every, mut once, mut base, mut fetch) = (60, false, None, false);
    let (mut until, mut after) = (false, None);
    let (mut harness, mut agents) = (None, None);
    let mut prose = false;
    loop {
        flags = match flags {
            [] => {
                if prose && !until {
                    return Err("`--prose` goes with `--until-event`".to_owned());
                }
                let until = match (until, after) {
                    (true, Some(n)) if !once => Some(n),
                    (false, None) => None,
                    _ => {
                        return Err("`--until-event` and `--after E<n>` go together, without \
                             `--once`"
                            .to_owned());
                    }
                };
                let step = match (harness, agents) {
                    (Some(h), agents) if until.is_some() => Some((h, agents)),
                    (None, None) => None,
                    (None, Some(_)) => {
                        return Err("`--agents` goes with `--harness <h>`".to_owned());
                    }
                    (Some(_), _) => {
                        return Err("`--harness` goes with `--until-event`: the step runs \
                             before the watcher exits"
                            .to_owned());
                    }
                };
                return Ok(Live::Watch {
                    every,
                    once,
                    base,
                    fetch,
                    until,
                    step,
                    prose,
                });
            }
            ["--prose", rest @ ..] => {
                prose = true;
                rest
            }
            ["--harness", h, rest @ ..] if harness.is_none() => {
                harness = Some((*h).to_owned());
                rest
            }
            ["--agents", n, rest @ ..] if agents.is_none() => {
                agents =
                    Some(n.parse::<u32>().ok().filter(|&n| n > 0).ok_or_else(|| {
                        format!("`--agents` takes a whole number from 1, not `{n}`")
                    })?);
                rest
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
                base = Some((*r).to_owned());
                rest
            }
            ["--fetch", rest @ ..] => {
                fetch = true;
                rest
            }
            [other, ..] => return Err(format!("`watch` doesn't take `{other}`")),
        };
    }
}

impl Live {
    /// Keeps a watcher's `--agents` and `--harness` as it starts, never at
    /// its end, where it would put back one changed since (tickets 0193,
    /// 0134).
    fn keep_limit(&self, root: &Path, store: &Store) -> Result<(), String> {
        let step = match self {
            Live::Watch { step, .. } => step,
            Live::Now(now) => &now.step,
            _ => return Ok(()),
        };
        let Some((harness, agents)) = step else {
            return Ok(());
        };
        crate::course::keep_limit(root, store, *agents)?;
        crate::course::harness(root, store, Some(harness)).map(|_| ())
    }

    /// Refuses a credential in its text (ticket 0028), before anything
    /// is opened, so a refused call writes nothing.
    pub fn no_credential(&self) -> Result<(), String> {
        match self {
            Live::Note(Note::Finish(_, _, _, Some(why), _) | Note::Pause(_, Some(why)))
            | Live::Release {
                force: Some(why), ..
            } => secret::refuse("`--why`", why),
            Live::Owe(owe) => owe.no_credential(),
            Live::Held(Some(held)) => secret::refuse("`--from`", &held.from),
            _ => Ok(()),
        }
    }
}

/// `journal start <item>`: starts or resumes `item` on this branch, and
/// says on standard error what it journaled when it isn't a new start.
fn start(
    root: &Path,
    lock: &Locked<'_>,
    item: &str,
    with: &StartWith,
    writer: &Writer,
) -> Result<Event, String> {
    let before = lock.events()?.len();
    let (event, new) = lock.start_with(item, git::toplevel(root)?, with, writer)?;
    if new {
        return Ok(event);
    }
    let after = lock.events()?;
    let handle = with.own.as_deref().or(with.session.as_deref());
    if after.len() > before {
        eprintln!(
            "shuyi-crew: `{item}` resumes its open start ({}) with session {}",
            event.id,
            handle.unwrap_or_default()
        );
    } else if with.own.is_some() && session_of(&after, &event).as_deref() != handle {
        // A helper's own handle on its conductor's run, or a run started
        // without one (ticket 0087).
        eprintln!(
            "shuyi-crew: `{item}` is already started on this branch ({}), and not by a \
             session that records its own handle: `--own` journaled nothing. A conductor's \
             worker never passes `--own`; its conductor records its handle with `--session`",
            event.id
        );
    } else {
        eprintln!(
            "shuyi-crew: `{item}` is already started on this branch ({}): nothing journaled",
            event.id
        );
    }
    Ok(event)
}

/// Runs `live` in the worktree `root`, the project's `config` at hand.
pub fn run(root: &Path, config: &Config, live: Live) -> Result<ExitCode, String> {
    let commands = &config.commands;
    let store = Store::open(root)?;
    live.keep_limit(root, &store)?;
    // The writer is read where an event needs it, never before what can
    // move `HEAD` (ticket 0196): `journal` alone writes none.
    match live {
        Live::Journal => {
            // Read first, so a journal this build can't read is an error;
            // then each line as it was written, a newer kind's unchanged.
            store.events()?;
            for line in store.lines()? {
                println!("{line}");
            }
        }
        Live::Note(Note::Start(item, with))
            if let Some(event) = crate::adopt::take(root, config, &store, &item)? =>
        {
            // A handle given with it is recorded as on any other start.
            if with.session.is_some() || with.own.is_some() {
                let lock = store.lock()?;
                start(root, &lock, &item, &with, &Writer::here(root))?;
            }
            println!("{}", event.id);
        }
        Live::Owe(owe) => println!("{}", owed::journal(root, &store, owe)?.id),
        Live::Held(None) => println!("{}", held_counts(&store.events()?)),
        Live::Held(Some(Counted { notice, from, by })) => {
            let (lock, writer) = (store.lock()?, Writer::here(root));
            // Asked last: the wait for the lock, or a busy machine, may have
            // outlasted the caller, whom a stopped parent process can't tell.
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis());
            if by.is_some_and(|by| now > u128::from(by)) {
                return Err(
                    "too late: the notice got through already, so it isn't counted".to_owned(),
                );
            }
            println!(
                "{}",
                lock.append(Kind::NoticeHeld { notice, from }, &writer)?.id
            );
        }
        Live::Note(note) => {
            // Read once the lock is held: the wait for it can be long.
            let lock = store.lock()?;
            let writer = Writer::here(root);
            writer.on_branch()?;
            let event = match note {
                Note::Usage(args) => {
                    let kind = usage_event(root, &args, &lock.events()?, &writer)?;
                    lock.append(kind, &writer)?
                }
                Note::Start(item, with) => start(root, &lock, &item, &with, &writer)?,
                Note::Finish(item, outcome, by, why, waits) => {
                    if outcome == Outcome::Landed
                        && let Some(before) = lock.landed_before(&item, &by, &writer)?
                    {
                        eprintln!(
                            "shuyi-crew: `{item}` is journaled as landed already ({before}): \
                             nothing journaled"
                        );
                        println!("{before}");
                        return Ok(ExitCode::SUCCESS);
                    }
                    lock.finish_waiting(&item, &outcome, (why.as_deref(), waits), &by, &writer)?
                }
                Note::Rework(item, caused_by) => {
                    lock.append(Kind::Rework { item, caused_by }, &writer)?
                }
                Note::Ask(item, answered) => lock.ask(&item, answered, &writer)?,
                Note::Pause(item, why) => lock.pause(&item, why.as_deref(), &writer)?,
                Note::Resume(item) => {
                    let Some(event) = lock.resume(&item, &writer)? else {
                        eprintln!("shuyi-crew: `{item}` isn't paused: nothing journaled");
                        return Ok(ExitCode::SUCCESS);
                    };
                    event
                }
            };
            println!("{}", event.id);
        }
        Live::Compacted(worker) => return charter::compacted(root, worker.as_deref()),
        Live::Handoff(worker) => {
            let worker = charter::worker(root, worker.as_deref())?;
            print!("{}", crate::rehydrate::handoff(root, &worker, None)?);
        }
        Live::Claim { paths, json } => return claim(root, commands, &store, paths, json),
        Live::Share { resource, item } => {
            let writer = Writer::here(root);
            let (said, notes) = claim::share(&store, root, &writer, &resource, &item)?;
            for note in notes {
                eprintln!("shuyi-crew: {note}");
            }
            println!("{said}");
        }
        Live::Check { paths, json } => return check(root, commands, &store, &paths, json),
        Live::Release { holder, force } => {
            release(root, &store, &Writer::here(root), holder, force.as_deref())?;
        }
        Live::Now(args) => crate::now::run(root, config, &store, &args)?,
        live @ Live::Watch { .. } => watch(root, config, &store, &live)?,
    }
    Ok(ExitCode::SUCCESS)
}

/// `watch`, as `live`, a [`Live::Watch`], says: with `--until-event` the
/// watcher ([`watch_until`]), else a pass, and each `every` another.
fn watch(root: &Path, config: &Config, store: &Store, live: &Live) -> Result<(), String> {
    let Live::Watch {
        every,
        once,
        base,
        fetch,
        until,
        ..
    } = live
    else {
        return Ok(());
    };
    if until.is_some() {
        return watch_until(root, config, store, live);
    }
    loop {
        let (events, notes) = watch_pass(store, root, config, base.as_deref(), *fetch)?;
        for note in notes {
            eprintln!("shuyi-crew: {note}");
        }
        // A pass's commands are summed up once a pass, not once a
        // watcher, which may never end (ticket 0026).
        crate::stderr::print_summary();
        for event in &events {
            println!(
                "{}",
                serde_json::to_string(event).map_err(|e| e.to_string())?
            );
        }
        if *once {
            return Ok(());
        }
        std::thread::sleep(Duration::from_secs(*every));
    }
}

/// `watch --until-event`'s loop: the host is looked at first, and the
/// branches' pass runs beside the listening ([`Aside`], ticket 0291).
fn watch_until(root: &Path, config: &Config, store: &Store, live: &Live) -> Result<(), String> {
    let Live::Watch {
        every,
        base,
        fetch,
        until: Some(after),
        ..
    } = live
    else {
        return Ok(());
    };
    crate::now::not_beside_chats(&store.events()?)?;
    // One watcher a clone (ticket 0255), for as long as this process lives.
    let Some(_one) = store.watcher()? else {
        println!("{REPLACED}");
        return Ok(());
    };
    crate::hosted::begin(store, None);
    let _calls = crate::hosted::say_calls(store);
    let replaced = || store.watcher_is_replaced().then_some(Woke::Replaced);
    let mut watching = crate::ready::Watching::live();
    let mut hosted = Hosted::default();
    let mut timed = true;
    let mut due = Instant::now();
    // When the verdicts are read again, the host having more to work out.
    let mut verdicts: Option<Instant> = None;
    let mut passing = Passing::default();
    // Dropped, and so ended, before the lock is let go of.
    let mut aside = Aside::new(root, config, store, base.as_deref(), *fetch);
    // Whether the host is looked at, and not only the pass's end seen.
    let mut looks = true;
    loop {
        // The conductor's last handled event, for the stop hook (ticket
        // 3732): what it waits past is what it has handled.
        if store.last_handled() != Some(*after) {
            store.handled(*after)?;
        }
        // What the pass wrote is printed with the rest of what is waited
        // for, once.
        for note in aside.take()? {
            hosted.say(note);
        }
        // Summed up as it goes: a watcher may never end (ticket 0026).
        crate::stderr::print_summary();
        // The host, read with no lock held: what merged is journaled
        // as landed and let go of (ticket 0134), then the course's
        // open pull requests are answered for (ticket 0185).
        let news = looks && hosted.pass(root, config, store, timed)?;
        if timed {
            // After the look: what merged is heard whatever the pass takes.
            due = Instant::now() + Duration::from_secs(*every);
            aside.start(hosted.waker())?;
        }
        if news && !gather(root, config, store, &mut hosted, &replaced) {
            println!("{REPLACED}");
            break;
        }
        let asked = timed || news || verdicts.is_some_and(|at| at <= Instant::now());
        if hosted.verdicts_due(store, asked, news)? {
            // What isn't read by then, the next watcher tells.
            let all = news.then(|| shuyi_crew::deadline::share(Instant::now() + VERDICTS));
            match watching.pass(root, config, store) {
                Err(e) if news => eprintln!("shuyi-crew: {e}"),
                read => read?,
            }
            drop(all);
            verdicts = watching.again().map(|span| Instant::now() + span);
        } else if asked {
            verdicts = None;
        }
        if tell(root, config, store, live, &mut passing)? {
            break;
        }
        hosted.tidy(root, TIDIES);
        // A listener that heard something is looked at once, the branches
        // merged again only on time.
        let sooner = verdicts.into_iter().chain(passing.due);
        let until = sooner.fold(due, Instant::min);
        let word = || replaced().or_else(|| aside.is_over().then_some(Woke::Passed));
        let woke = hosted.wait(root, config, Some(store), until, &word);
        if woke == Woke::Replaced {
            println!("{REPLACED}");
            break;
        }
        timed = due <= Instant::now();
        looks = timed || woke != Woke::Passed;
    }
    Ok(())
}

/// What a watcher that another one took over from ends with.
const REPLACED: &str = "A newer `shuyi-crew watch` of this clone took over from this one. There \
                        is nothing to do here.";

/// How long nothing new must have come before the conductor is woken.
const QUIET: Duration = Duration::from_secs(3);

/// The longest that waits.
const GATHERED: Duration = Duration::from_secs(10);

/// The longest the ready lines are read for, where something else already
/// waits to be told.
const VERDICTS: Duration = Duration::from_secs(15);

/// Goes on looking after the first news until [`QUIET`] passed with nothing
/// new, so merges close together are one wake (ticket 0255). False when
/// another watcher takes over: it tells what this one journaled.
fn gather(
    root: &Path,
    config: &Config,
    store: &Store,
    hosted: &mut Hosted,
    replaced: &dyn Fn() -> Option<Woke>,
) -> bool {
    // Whatever is asked meanwhile, and by whom: no call is given longer.
    let all = shuyi_crew::deadline::share(Instant::now() + GATHERED);
    let gathered = gather_by(root, config, store, hosted, replaced);
    drop(all);
    hosted.gathered();
    // What came before is told all the same.
    gathered.unwrap_or_else(|e| {
        eprintln!("shuyi-crew: {e}");
        true
    })
}

fn gather_by(
    root: &Path,
    config: &Config,
    store: &Store,
    hosted: &mut Hosted,
    replaced: &dyn Fn() -> Option<Woke>,
) -> Result<bool, String> {
    let end = Instant::now() + GATHERED;
    let mut quiet = Instant::now() + QUIET;
    // In time that is waited anyway, and no more: a second merge is heard in
    // what is left.
    hosted.tidy(root, QUIET);
    loop {
        let woke = hosted.wait(root, config, Some(store), quiet.min(end), replaced);
        if woke == Woke::Replaced {
            return Ok(false);
        }
        if shuyi_crew::deadline::is_spent() {
            return Ok(true);
        }
        if hosted.pass(root, config, store, false)? {
            quiet = Instant::now() + QUIET;
        } else if woke == Woke::Due {
            return Ok(true);
        }
    }
}

/// What a watcher keeps of what it passed over (ticket 0263).
#[derive(Default)]
struct Passing {
    /// The last event a step ran for.
    stepped: u64,
    /// The answer of the steps that ended no wait.
    step: Option<StepV1>,
    /// When something passed over is to be told by itself.
    due: Option<Instant>,
}

/// Whether a watcher waiting past `E<n>` is done, having printed what woke
/// it: first the bookkeeping the events call for, so the session wakes with
/// the launches ready (ticket 0102). A landing Shuyi Crew journaled itself
/// is one of them, whatever its step left to do (ticket 0134): the
/// conductor tells the runs that wait for it. Events that hold nothing for
/// the conductor, nor does the step run once for them, end no wait
/// ([`question`]).
fn tell(
    root: &Path,
    config: &Config,
    store: &Store,
    live: &Live,
    passing: &mut Passing,
) -> Result<bool, String> {
    let Live::Watch {
        step,
        prose,
        until: Some(n),
        ..
    } = live
    else {
        return Ok(true);
    };
    let n = *n;
    let events = store.events()?;
    let new = watch::after(&events, n);
    passing.due = None;
    let Some(last) = new.last().map(|e| crate::landing::number(e)) else {
        return Ok(false);
    };
    let asking = Asking::of(root, config, store, n);
    let mut holds = question::ask(&events, &asking, None);
    let mut answer = None;
    if holds.any() || last > passing.stepped {
        let stepping = Stepping {
            given: step.as_ref(),
            kept: crate::pull::Reader::of(root, config).reads(),
            prose: *prose,
        };
        answer = stepping.step(root, config, &events, &new, n);
        holds = question::ask(&events, &asking, answer.as_ref());
        passing.stepped = last;
    }
    let answer = match (answer, passing.step.take()) {
        (Some(answer), Some(earlier)) => Some(answer.after(earlier)),
        (answer, earlier) => answer.or(earlier.filter(StepV1::did_any)),
    };
    if !holds.any() {
        passing.step = answer;
        passing.due = holds
            .due
            .map(|at| Instant::now() + Duration::from_secs(at.saturating_sub(asking.now).max(1)));
        return Ok(false);
    }
    let next = |_| watch::next_watcher(&new);
    say(root, store, answer, &holds, &events, *prose, n, &next)?;
    Ok(true)
}

/// The step run before events are said, and how both are.
#[derive(Clone, Copy)]
pub struct Stepping<'a> {
    /// The harness it launches in and the user's agent count, when given.
    pub given: Option<&'a (String, Option<u32>)>,
    /// With none given, it runs in the harness the course keeps.
    pub kept: bool,
    /// The conductor's prose in place of JSON lines.
    pub prose: bool,
}

impl Stepping<'_> {
    /// Runs the step for `new`, the events after `E<n>`; `None` where there
    /// is none to run.
    pub fn step(
        self,
        root: &Path,
        config: &Config,
        events: &[Event],
        new: &[&Event],
        n: u64,
    ) -> Option<StepV1> {
        let course = crate::course::now(events);
        // The course keeps both once it is in force, and may have been given
        // others since this watcher started (tickets 0193, 0134).
        let args = match self.given {
            // Nothing for a step to do (ticket 0256).
            _ if !new.is_empty() && new.iter().all(|e| watch::has_no_item(e)) => None,
            Some((harness, agents)) => Some(crate::step::Args {
                harness: course.is_none().then(|| harness.clone()),
                agents: crate::course::for_a_step(events, *agents),
                ..crate::step::Args::default()
            }),
            None => (self.kept && course.is_some_and(|c| c.harness.is_some()))
                .then(crate::step::Args::default),
        }?;
        let args = crate::step::Args {
            prose: self.prose,
            // Said once, by the event, not again by the step.
            answered: new
                .iter()
                .any(|e| matches!(e.kind, Kind::PullRequests { .. })),
            since: Some(n),
            ..args
        };
        Some(crate::step::after(root, config, &args).0)
    }
}

/// Says what `holds` has of those of `events` after `E<n>`, then `answer`,
/// the step's, run first; in prose, `next`, given whether that step failed,
/// ends the events' lines. Notes in `store` what was told. Returns the ids
/// of the landings the step's lines told of, and whether it failed.
#[allow(clippy::too_many_arguments)]
pub fn say(
    root: &Path,
    store: &Store,
    answer: Option<StepV1>,
    holds: &Holds<'_>,
    events: &[Event],
    prose: bool,
    n: u64,
    next: &dyn Fn(bool) -> String,
) -> Result<(BTreeSet<String>, bool), String> {
    // A landing is one line, the step's, never an event line beside it.
    let told: BTreeSet<String> = answer
        .iter()
        .flat_map(|a| a.landed.iter().map(|l| l.finish.clone()))
        .collect();
    let failed = answer.as_ref().is_some_and(|a| a.error.is_some());
    let stepped = answer
        .as_ref()
        .map(|answer| crate::step::said(root, answer, prose));
    let lines = if prose {
        // The step's prose shares the bound (ticket 0122).
        let left =
            crate::prose::limit().saturating_sub(stepped.as_ref().map_or(0, |s| s.len() + 1));
        watch::end_prose_in(holds, &told, left, n, next(failed))
    } else {
        watch::end_lines(holds, &told, n)?
    };
    for line in lines.into_iter().chain(stepped) {
        println!("{line}");
    }
    let prs = answer.map_or_else(Vec::new, |a| a.prs);
    Told::read(store).printed(store, n, events, &prs)?;
    Ok((told, failed))
}

/// One pass of `watch`, its time written to the store: against `base`, or
/// the `main` an item lands on, as `land` rebases on it; with `fetch`,
/// after fetching. Only the store's errors end the watcher (ticket 0017):
/// a pair git can't merge is one of the pass's notes.
pub fn watch_pass(
    store: &Store,
    root: &Path,
    config: &Config,
    base: Option<&str>,
    fetch: bool,
) -> Result<(Vec<crate::store::Event>, Vec<String>), String> {
    let base = base.map_or_else(|| report::target(config), str::to_owned);
    let (remote, mut notes) = if fetch {
        fetch_all(root, config)
    } else {
        (None, Vec::new())
    };
    let resources = config.commands.resources.as_deref();
    // Each pass's own, read after its fetch: a watcher runs for hours, and
    // its worktree's `HEAD` moves meanwhile (ticket 0196).
    let writer = Writer::here(root);
    let (events, more) = watch::pass(store, root, &writer, &base, resources, remote.as_ref())?;
    notes.extend(more);
    // One that was stopped is no pass: the next one does the rest.
    if shuyi_crew::deadline::is_cut() {
        return Ok((events, notes));
    }
    notes.extend(crate::preview::settle(root, config, store));
    crate::need_cmd::observe(&shuyi_crew::machine::ThisMachine, root, store);
    store.passed(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs()),
    )?;
    Ok((events, notes))
}

/// `--fetch`: `origin`'s `main` ([`fetch_main`]), then other clones' runs
/// ([`others::discover`], ticket 0020), found and fetched before the
/// store's lock is taken, which is never held through a network call.
fn fetch_all(root: &Path, config: &Config) -> (Option<others::Remote>, Vec<String>) {
    let main = config.land.main.as_str();
    let mut notes: Vec<String> = fetch_main(root, main).into_iter().collect();
    let (remote, more) = others::discover(root, main, config.commands.done.as_deref());
    notes.extend(more);
    (remote, notes)
}

/// `origin`'s `main` fetched into `origin/<main>`, and nothing else
/// ([`git::fetch_main`]). A clone without `origin`, or a fetch that
/// fails, is a note: the pass compares against what was last fetched.
fn fetch_main(root: &Path, main: &str) -> Option<String> {
    match git::has_remote(root, crate::refs::REMOTE) {
        Ok(true) => git::fetch_main(root, crate::refs::REMOTE, main)
            .err()
            .map(|e| format!("{e}: compared with `origin/{main}` as last fetched")),
        Ok(false) => Some(format!(
            "no `{}` here: nothing fetched",
            crate::refs::REMOTE
        )),
        Err(e) => Some(format!("{e}: nothing fetched")),
    }
}

/// `release`: this branch's claims, or `holder`'s once this clone sees
/// that run is gone, or with the user's `force`.
fn release(
    root: &Path,
    store: &Store,
    writer: &Writer,
    holder: Option<String>,
    force: Option<&str>,
) -> Result<(), String> {
    let (report, notes) = if let Some(holder) = holder {
        claim::release_holder(store, root, writer, &holder, force)?
    } else {
        let holder = git::branch(root)?;
        let freed = claim::release(store, root, writer, &holder, "released", &[])?;
        let report = if freed.claims == 0 && freed.refs == 0 {
            format!("`{holder}` holds no claim here")
        } else {
            claim::released(&holder, &freed)
        };
        let mut notes = freed.notes;
        if freed.kept > 0 {
            notes.push(claim::kept_note(&holder, freed.kept));
        }
        (report, notes)
    };
    for note in &notes {
        eprintln!("shuyi-crew: {note}");
    }
    println!("{report}");
    Ok(())
}

/// The resources writing `paths` needs, through the project's `resources`
/// command when `commands` names one.
pub fn wanted_for(
    root: &Path,
    commands: &Commands,
    paths: &[String],
) -> Result<Vec<claim::Wanted>, String> {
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
    claim::wanted(paths, listed.map(|(_, json)| json))
        .map_err(|e| format!("{} printed {e}", name.unwrap_or_default()))
}

/// Claims what a commit of `paths` writes for this worktree's branch:
/// `claim --staged`'s work, which the commit hook runs in process (ticket
/// 0044), `place` the
/// worktree as the hook read it.
pub fn claim_paths(
    place: &git::Place,
    commands: &Commands,
    store: &Store,
    paths: &[String],
) -> Result<claim::Committed, claim::ClaimError> {
    let root = &place.root;
    let wanted = wanted_for(root, commands, paths)?;
    // Asked again, never `place`'s: the hook has run `git status` since,
    // which runs a configured `core.fsmonitor` command (ticket 0196).
    let writer = Writer::here(root);
    let worktree = root.to_string_lossy();
    commit_wanted(root, commands, store, &writer, &worktree, &wanted)
}

/// Claims `wanted` for the branch of `worktree`, its root as git gives it,
/// then records the overlap each resource it took or was refused on makes
/// with another live run, outside a predicted footprint (ticket 3730):
/// what the conflict weights read as a missed pair.
fn claim_wanted(
    root: &Path,
    commands: &Commands,
    store: &Store,
    writer: &Writer,
    worktree: &str,
    wanted: &[claim::Wanted],
) -> Result<claim::Claimed, claim::ClaimError> {
    let claimed = claim::claim(store, root, writer, worktree, wanted);
    let notes = match &claimed {
        Ok(done) => crate::work::synthesize(root, commands, &done.new, &[]),
        Err(claim::ClaimError::Refused { held, .. }) => {
            crate::work::synthesize(root, commands, &[], held)
        }
        Err(_) => Vec::new(),
    };
    for note in notes {
        eprintln!("shuyi-crew: {note}");
    }
    claimed
}

/// [`claim_wanted`] for a commit, which no other run's claim refuses
/// (ticket 0151): what one holds is a wait, its overlap recorded once.
fn commit_wanted(
    root: &Path,
    commands: &Commands,
    store: &Store,
    writer: &Writer,
    worktree: &str,
    wanted: &[claim::Wanted],
) -> Result<claim::Committed, claim::ClaimError> {
    let done = claim::claim_commit(store, root, writer, worktree, wanted)?;
    // A wait said before has its overlap already.
    for note in crate::work::synthesize(root, commands, &done.claimed.new, &done.fresh) {
        eprintln!("shuyi-crew: {note}");
    }
    Ok(done)
}

/// Checks, claiming nothing, what `paths` write for this worktree's
/// branch: `claim --check`'s work, which the edit hook runs in process
/// (ticket 0044), `place` the worktree as the hook read it, with its `at`
/// only when nothing since can have moved `HEAD`.
pub fn check_paths(
    place: &git::Place,
    commands: &Commands,
    store: &Store,
    paths: &[String],
) -> Result<claim::Checked, String> {
    let wanted = wanted_for(&place.root, commands, paths)?;
    // A project's command can move `HEAD` (ticket 0196).
    let writer = if commands.resources.is_some() {
        Writer::here(&place.root)
    } else {
        Writer::of(place)
    };
    claim::check(store, &place.root, writer.read_branch()?, &wanted)
}

/// `claim`: maps the paths to resources through the project's `resources`
/// command, then claims them; with `json`, answers as `claim --check
/// --json` does (ticket 0044).
fn claim(
    root: &Path,
    commands: &Commands,
    store: &Store,
    paths: Option<Vec<String>>,
    json: bool,
) -> Result<ExitCode, String> {
    let staged = paths.is_none();
    let paths = match paths {
        Some(paths) => paths,
        None => git::staged(root)?,
    };
    if paths.is_empty() {
        if json {
            let said = "nothing staged by this branch: nothing to claim";
            println!("{}", claim::check_json(true, &[], false, None, said, ""));
        } else {
            println!("nothing staged by this branch: nothing to claim");
        }
        return Ok(ExitCode::SUCCESS);
    }
    let wanted = wanted_for(root, commands, &paths)?;
    // The commit guard (ticket 3730): a concern on what the commit writes,
    // unanswered by this run, holds it; a claim of named paths is no
    // commit.
    if staged && let Some(text) = crate::work::concern_refusal(root, commands, &wanted)? {
        if json {
            let user = "A peer's concern on these files waits for this session's answer.";
            println!(
                "{}",
                claim::check_json(false, &[], false, None, &text, user)
            );
        } else {
            eprintln!("shuyi-crew: {text}");
        }
        return Ok(crate::refusal::exit_of(&text));
    }
    let writer = Writer::here(root);
    let worktree = git::toplevel(root)?;
    let claimed = if staged {
        commit_wanted(root, commands, store, &writer, &worktree, &wanted)
    } else {
        claim_wanted(root, commands, store, &writer, &worktree, &wanted).map(|claimed| {
            claim::Committed {
                claimed,
                ..claim::Committed::default()
            }
        })
    };
    let (done, waits, text) = match claimed {
        Ok(done) => (done.claimed, done.waits, done.text),
        Err(claim::ClaimError::Refused { held, text, .. }) if json => {
            let user = held
                .first()
                .map_or_else(String::new, |h| h.user_text(None, None));
            println!(
                "{}",
                claim::check_json(false, &held, false, None, &text, &user)
            );
            return Ok(crate::refusal::exit_of(&text));
        }
        // Nothing claimed with no holder to name (a timeout, a pending claim
        // that never finished): `ok` false, its recovery in `agent`.
        Err(claim::ClaimError::NotClaimed(text)) if json => {
            let user = crate::hook::NOT_CLAIMED_USER;
            println!(
                "{}",
                claim::check_json(false, &[], false, None, &text, user)
            );
            return Ok(crate::refusal::exit_of(&text));
        }
        Err(e) => return Err(e.text()),
    };
    for note in &done.notes {
        eprintln!("shuyi-crew: {note}");
    }
    if json {
        let said = if !text.is_empty() {
            text
        } else if !done.new.is_empty() {
            format!("claimed {}", done.new.join(", "))
        } else if waits.is_empty() {
            "this branch holds them already".to_owned()
        } else {
            "nothing new claimed; this branch waits, as said before".to_owned()
        };
        println!(
            "{}",
            claim::check_json(true, &waits, false, None, &said, "")
        );
        return Ok(ExitCode::SUCCESS);
    }
    if !text.is_empty() {
        eprintln!("shuyi-crew: {text}");
    }
    if done.new.is_empty() && waits.is_empty() {
        println!("this branch holds them already");
    }
    for resource in done.new {
        println!("claimed  {resource}");
    }
    Ok(ExitCode::SUCCESS)
}

/// `claim --check`: exit 0 when a claim would be granted, 1 when refused,
/// 3 when unknown (ticket 0044).
fn check(
    root: &Path,
    commands: &Commands,
    store: &Store,
    paths: &[String],
    json: bool,
) -> Result<ExitCode, String> {
    let wanted = wanted_for(root, commands, paths)?;
    let writer = Writer::here(root);
    let checked = claim::check(store, root, writer.read_branch()?, &wanted)?;
    let agent = claim::check_agent(&checked);
    let (held, unknown, code): (&[claim::Held], bool, u8) = match &checked.verdict {
        claim::Verdict::Granted => (&[], false, 0),
        claim::Verdict::Refused(held) => (held, false, 1),
        claim::Verdict::Unknown(_) => (&[], true, 3),
    };
    if json {
        let user = claim::check_user(&checked);
        let value = claim::check_json(
            code == 0,
            held,
            unknown,
            checked.last_fetch_secs,
            &agent,
            &user,
        );
        println!("{value}");
    } else if code == 0 {
        println!("{agent}");
    } else {
        eprintln!("shuyi-crew: {agent}");
    }
    Ok(ExitCode::from(code))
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
        let Some(Ok(Live::Claim {
            paths: Some(paths),
            json: false,
        })) = parse(&["claim", "./--json", "a.rs"])
        else {
            panic!("not a claim of paths");
        };
        assert_eq!(paths, ["--json", "a.rs"]);
    }

    #[test]
    fn a_check_takes_paths_and_json_and_never_an_ack() {
        let Some(Ok(Live::Check { paths, json: true })) =
            parse(&["claim", "--check", "./a.rs", "--json", "b/c.rs"])
        else {
            panic!("not a check");
        };
        assert_eq!(paths, ["a.rs", "b/c.rs"]);
        for bad in [
            &["claim", "--check"][..],
            &["claim", "--check", "--json"],
            &["claim", "--check", "a.rs", "--ack", "R1"],
            &["claim", "--check", "a.rs", "--staged"],
        ] {
            assert!(matches!(parse(bad), Some(Err(_))), "{bad:?}");
        }
        assert!(matches!(
            parse(&["claim", "--staged", "--json"]),
            Some(Ok(Live::Claim {
                paths: None,
                json: true
            }))
        ));
        assert!(!charter::gated(&["claim", "--check", "a.rs"]));
    }

    #[test]
    fn force_is_refused_without_a_why_and_a_holder() {
        let release = |words: &[&str]| {
            let mut all = vec!["release"];
            all.extend_from_slice(words);
            match parse(&all) {
                Some(Ok(Live::Release { holder, force })) => Ok((holder, force)),
                Some(Ok(_)) => panic!("not a release"),
                Some(Err(e)) => Err(e),
                None => panic!("not parsed"),
            }
        };
        assert_eq!(release(&[]), Ok((None, None)));
        assert_eq!(
            release(&["--holder", "a"]),
            Ok((Some("a".to_owned()), None))
        );
        assert_eq!(
            release(&["--why", "crashed", "--holder", "a", "--force"]),
            Ok((Some("a".to_owned()), Some("crashed".to_owned())))
        );
        let e = release(&["--holder", "a", "--force"])
            .err()
            .unwrap_or_default();
        assert!(e.contains("needs `--why"), "{e}");
        for bad in [
            &["--holder", "a", "--force", "--why", " "][..],
            &["--force", "--why", "crashed"],
            &["--holder", "a", "--why", "crashed"],
            &["--holder"],
            &["--holder", "--force"],
            &["a"],
        ] {
            assert!(release(bad).is_err(), "{bad:?}");
        }
        let long = "x".repeat(WHY_BYTES + 1);
        assert!(release(&["--holder", "a", "--force", "--why", &long]).is_err());
    }
}
