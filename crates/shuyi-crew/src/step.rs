//! `shuyi-crew step` (ticket 0102): the conductor's bookkeeping, one
//! command safe to repeat, so a conductor's turn only answers the user and
//! launches. It removes the worktrees of the items that landed, plans, and
//! for each item admitted makes its worktree and branch and journals its
//! start; then it prints each launch ready to send, as `shuyi-crew/step/v1`
//! JSON on one line (`schemas/step.v1.json`). `watch --until-event` and
//! `course` run it when given `--harness`, in the conductor's background.
//!
//! `shuyi-crew journal sessions` is the one call the conductor's turn makes
//! itself: it journals the sub-agents' handles and each ended session's
//! usage, and plans nothing, so it takes no time of the turn.
//!
//! Only the conductor's session launches a sub-agent: this command never
//! does, and never resumes an idle run on its own (its `resume` rows are
//! the conduct skill's to judge, `journal-events.md`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde::Serialize;
use shuyi_crew::answers::GraphV1;
use shuyi_crew::conduct::{self, Place, worker_brief, worker_prompt};
use shuyi_crew::harness::{self, Harnesses};
use shuyi_crew::roles::Role;
use shuyi_crew_plan::{ItemId, Passed, Target};

use crate::config::Config;
use crate::course;
use crate::git;
use crate::landing::{self, LandedRow, Landing};
use crate::output::{self, Freed};
use crate::plan;
use crate::report;
use crate::run::check_id;
use crate::store::{
    Event, GivenBranch, Kind, Locked, Outcome, PrLine, Reported, ScoredAgainst, StartWith, Store,
    Waits, Writer, claimed_while_idle, open_starts, paused, session_of, start_item, takes,
    unlaunched, waits,
};
use crate::waiting::Waiting;

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew step [--harness <h>] [--agents <n>] [--prose]
                                  the conductor's bookkeeping, safe to repeat
                                  (docs/course.md): finish each landing (its
                                  claims, its worktree, never forced, its
                                  branch, `land.landed`); plan;
                                  and for each item admitted make its
                                  worktree and branch and journal its start.
                                  Prints each launch ready to send, with the
                                  worker's prompt (shuyi-crew/step/v1 JSON,
                                  one line). --prose: the conductor's form, a
                                  few lines naming the file the JSON is in.
                                  --harness: the course keeps it, so only the
                                  first call gives it (ticket 0134).
                                  --agents: changes the most workers the
                                  course in force keeps to; left out, the
                                  kept one holds (ticket 0193)
  shuyi-crew journal sessions [--handle <item>=<handle>]...
            [--usage <handle> [--tokens <n>] [--tool-calls <n>] [--wall-ms <n>]]...
            [--harness <h>]
                                  journal each sub-agent's <handle> on
                                  <item>'s open start (the same one again
                                  once a message resumed it), and each ended
                                  session's usage, only what its harness
                                  reported, keyed to the start its <handle>
                                  is on, given late or not, once; plans
                                  nothing. --harness: for a start no `step`
                                  made
";

/// The folder of the worktrees `step` makes, in the conductor's checkout.
pub const WORKTREES: &str = ".worktrees";

/// What this module runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Parsed {
    /// `step`.
    Step(Args),
    /// `journal sessions`.
    Sessions(Sessions),
}

/// `step`'s arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Args {
    /// The harness the workers are launched in; the course's when left out.
    pub harness: Option<String>,
    /// The user's agent count.
    pub agents: Option<u32>,
    /// The conductor's prose in place of the JSON line (ticket 0122).
    pub prose: bool,
    /// The course's pull requests were just answered for: not read again.
    pub answered: bool,
    /// The last event its caller has told of: a landing after it is said.
    pub since: Option<u64>,
}

/// `journal sessions`'s arguments.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Sessions {
    /// The harness of a start no `step` made.
    pub harness: Option<String>,
    /// Each sub-agent's handle, by item.
    pub handles: Vec<(String, String)>,
    /// Each ended session's numbers, by its handle.
    pub usage: Vec<Given>,
}

/// One ended session's numbers, as its harness reported them: a number it
/// didn't report is left out, never made up.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Given {
    /// The session's handle.
    pub session: String,
    /// Its total tokens.
    pub tokens: Option<u64>,
    /// Its tool calls.
    pub tool_calls: Option<u64>,
    /// Its wall-clock milliseconds.
    pub wall_ms: Option<u64>,
}

/// `words` as `step`'s or `journal sessions`'s arguments: `None` when
/// they are another subcommand's.
pub fn parse(words: &[&str]) -> Option<Result<Parsed, String>> {
    match words {
        ["step", flags @ ..] => Some(step_flags(flags).map(Parsed::Step)),
        ["journal", "sessions", flags @ ..] => Some(sessions_flags(flags).map(Parsed::Sessions)),
        _ => None,
    }
}

/// `--agents <n>`'s count.
pub fn count(n: &str) -> Result<u32, String> {
    n.parse()
        .ok()
        .filter(|&n| n > 0)
        .ok_or_else(|| format!("`--agents` takes a whole number from 1, not `{n}`"))
}

fn step_flags(mut flags: &[&str]) -> Result<Args, String> {
    let mut args = Args::default();
    loop {
        flags = match flags {
            [] => break,
            ["--harness", h, rest @ ..] if args.harness.is_none() => {
                args.harness = Some((*h).to_owned());
                rest
            }
            ["--agents", n, rest @ ..] if args.agents.is_none() => {
                args.agents = Some(count(n)?);
                rest
            }
            ["--prose", rest @ ..] if !args.prose => {
                args.prose = true;
                rest
            }
            [other, ..] => return Err(format!("`step` doesn't take `{other}`")),
        };
    }
    Ok(args)
}

/// A whole number of `flag`'s.
fn number(flag: &str, n: &str) -> Result<u64, String> {
    n.parse()
        .map_err(|_| format!("`{flag}` takes a whole number, not `{n}`"))
}

fn sessions_flags(mut flags: &[&str]) -> Result<Sessions, String> {
    let mut args = Sessions::default();
    loop {
        flags = match flags {
            [] => break,
            ["--harness", h, rest @ ..] if args.harness.is_none() => {
                args.harness = Some((*h).to_owned());
                rest
            }
            ["--handle", pair, rest @ ..] => {
                let (item, handle) = pair
                    .split_once('=')
                    .ok_or_else(|| format!("`--handle` is `<item>=<handle>`, not `{pair}`"))?;
                check_id(item)?;
                check_id(handle).map_err(|e| format!("`--handle`: {e}"))?;
                args.handles.push((item.to_owned(), handle.to_owned()));
                rest
            }
            ["--usage", handle, rest @ ..] => {
                check_id(handle).map_err(|e| format!("`--usage`: {e}"))?;
                args.usage.push(Given {
                    session: (*handle).to_owned(),
                    ..Given::default()
                });
                rest
            }
            [
                flag @ ("--tokens" | "--tool-calls" | "--wall-ms"),
                n,
                rest @ ..,
            ] => {
                let given = args.usage.last_mut().ok_or_else(|| {
                    format!("`{flag}` follows the `--usage <handle>` it is a number of")
                })?;
                let slot = match *flag {
                    "--tokens" => &mut given.tokens,
                    "--tool-calls" => &mut given.tool_calls,
                    _ => &mut given.wall_ms,
                };
                if slot.replace(number(flag, n)?).is_some() {
                    return Err(format!("`{flag}` is given twice for `{}`", given.session));
                }
                rest
            }
            [other, ..] => return Err(format!("`journal sessions` doesn't take `{other}`")),
        };
    }
    if args.handles.is_empty() && args.usage.is_empty() {
        return Err("`journal sessions` takes a `--handle` or a `--usage`".to_owned());
    }
    Ok(args)
}

/// `step`'s answer, `shuyi-crew/step/v1`.
#[derive(Debug, Clone, Default, Serialize)]
pub struct StepV1 {
    /// `shuyi-crew/step/v1`.
    pub schema: &'static str,
    /// What landed since the caller's last word, a line each (ticket 0134).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub landed: Vec<LandedRow>,
    /// The landed items' local branches deleted, their work on the host.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub branches: Vec<String>,
    /// The landed items' worktrees removed.
    pub removed: Vec<Removed>,
    /// The landed items' worktrees kept, each with why (git's reason).
    pub kept: Vec<Kept>,
    /// What the build folders of finished work held that were deleted since
    /// this was last said (ticket 0274). Left out under 10 GiB.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub freed: Option<Freed>,
    /// The workers to launch: each item this call started.
    pub launches: Vec<LaunchRow>,
    /// The idle runs the plan offers again (a session ended with the start
    /// open): resume one as the conduct skill's journal-event table says.
    pub resume: Vec<LaunchRow>,
    /// The runs that only wait, for their pull request's merge or the land
    /// lock (ticket 0195): no slot, no `resume` row, nothing to do for one.
    pub waiting: Vec<Waiting>,
    /// The starts a `step` made whose worker's handle isn't journaled, on
    /// a harness whose sessions can be listed: each row's `before` says to
    /// list them first. A session working in the row's worktree is its
    /// worker (the conductor records its handle and launches nothing);
    /// only when none is does the conductor launch it (ticket 0142).
    pub unlaunched: Vec<LaunchRow>,
    /// The same starts on a harness whose sessions can't be listed: a
    /// worker may be running on each, and nothing can tell. No prompt is
    /// given: the conductor launches nothing for one until the user says
    /// its worker is gone (ticket 0142).
    pub ask: Vec<Ask>,
    /// The detached steps of the open runs (`land --detach`, ticket
    /// 0142): one still running, or its finish, read here.
    pub detached: Vec<Detached>,
    /// The items admitted but not started, each with why.
    pub not_started: Vec<NotStarted>,
    /// Whether each open pull request of the course can be merged, read
    /// afresh (ticket 0185). Left out when there is none, or when the
    /// watcher's own event has just said it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub prs: Vec<crate::store::PrLine>,
    /// The course's open pull requests that aren't watched live, each with
    /// why (ticket 0257). Left out when there is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub unwatched: Vec<crate::unwatched::Row>,
    /// The same in lines, with the command to run where no watcher does.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub watching: Vec<String>,
    /// What is owed and due (ticket 0136); once nothing is left to run,
    /// all that is owed. Left out when there is none.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub owed: Vec<shuyi_crew_plan::OwedRow>,
    /// What else it found, in a line each.
    pub notes: Vec<String>,
    /// Why the step failed, when it did: run by `watch` or `course`, a
    /// failed step is this line, never a silence (ticket 0102).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl StepV1 {
    /// Whether it holds something for the conductor to do or tell (ticket
    /// 0263). What it cleaned up, kept, noted or saw waiting doesn't; the
    /// pull requests' verdicts are the watcher's own event.
    pub fn asks(&self) -> bool {
        let Self {
            schema: _,
            landed,
            branches: _,
            removed: _,
            kept: _,
            freed: _,
            launches,
            resume,
            waiting: _,
            unlaunched,
            ask,
            detached,
            not_started,
            prs: _,
            // What the watcher itself never says.
            unwatched: _,
            watching: _,
            owed,
            notes: _,
            error,
        } = self;
        let ended = |d: &Detached| !matches!(d.state, "starting" | "running");
        error.is_some()
            || !(landed.is_empty()
                && launches.is_empty()
                && resume.is_empty()
                && unlaunched.is_empty()
                && ask.is_empty()
                && not_started.is_empty())
            || detached.iter().any(ended)
            || owed.iter().any(|o| o.is_due)
    }

    /// Whether it cleaned up or noted anything.
    pub fn did_any(&self) -> bool {
        !(self.removed.is_empty() && self.branches.is_empty() && self.notes.is_empty())
            || self.freed.is_some()
    }

    /// Takes in what only `earlier`, a step that ended no wait, can say: what
    /// it cleaned up, and its notes.
    pub fn after(mut self, earlier: Self) -> Self {
        let mut notes = earlier.notes;
        notes.retain(|n| !self.notes.contains(n));
        notes.append(&mut self.notes);
        self.notes = notes;
        self.removed.splice(0..0, earlier.removed);
        self.branches.splice(0..0, earlier.branches);
        self.freed = match (earlier.freed, self.freed) {
            (Some(a), Some(b)) => Some(a.and(b)),
            (a, b) => a.or(b),
        };
        self
    }
}

/// What a call journaled of what it was given.
#[derive(Debug, Clone, Default, Serialize)]
pub struct Recorded {
    /// Each handle journaled.
    pub handles: Vec<Handle>,
    /// Each usage journaled.
    pub usage: Vec<UsageRow>,
}

/// A handle journaled on a start.
#[derive(Debug, Clone, Serialize)]
pub struct Handle {
    pub item: String,
    pub start: String,
    pub session: String,
    /// The event that journaled it; `None` when it was already on.
    pub event: Option<String>,
}

/// A usage journaled.
#[derive(Debug, Clone, Serialize)]
pub struct UsageRow {
    pub item: String,
    pub start: String,
    pub session: String,
    pub role: &'static str,
    /// The `usage` event; `None` when that session's was journaled before.
    pub event: Option<String>,
}

/// A worktree removed.
#[derive(Debug, Clone, Serialize)]
pub struct Removed {
    pub item: String,
    pub worktree: String,
}

/// A worktree kept.
#[derive(Debug, Clone, Serialize)]
pub struct Kept {
    pub item: String,
    pub worktree: String,
    /// Its branch, when that is what was kept, the worktree gone.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    pub why: String,
}

/// A start whose worker may be running, on a harness that can't say.
#[derive(Debug, Clone, Serialize)]
pub struct Ask {
    pub item: String,
    /// Its `start` event.
    pub start: String,
    pub branch: String,
    pub worktree: String,
    /// What to ask the user, and what to do with each answer.
    pub why: String,
}

/// A detached step of an open run.
#[derive(Debug, Clone, Serialize)]
pub struct Detached {
    pub item: String,
    /// The call: `land`.
    pub call: String,
    /// Its `detached-start` event.
    pub start: String,
    /// Where its output goes.
    pub log: String,
    /// `starting` (no process recorded yet, within its bound), `running`,
    /// `finished`, or `gone` (its process ended, or none came up within the
    /// bound, and it journaled no finish): `crate::detach::State`.
    pub state: &'static str,
    /// A finished one's exit code; `None` while it runs, and for one a
    /// signal ended.
    pub code: Option<i32>,
    /// What to do with it.
    pub next: String,
}

/// An item admitted, not started.
#[derive(Debug, Clone, Serialize)]
pub struct NotStarted {
    pub item: String,
    pub why: String,
}

/// How a worker's chat is started (ticket 0097): in a worktree the app
/// makes, as it starts none by itself in a folder it never opened. It names
/// no folder, ever.
#[derive(Debug, Clone, Serialize)]
pub struct Chat {
    pub use_worktree: bool,
    /// The app adds its own prefix and suffix.
    pub branch_name: String,
}

impl Chat {
    /// `item`'s, its branch named after `branch`, the project's name for it,
    /// and `start`: a chat whose handle was lost is known by its branch.
    fn of(item: &str, branch: &str, start: &str) -> Self {
        let word = |c: char| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        };
        let name = if branch.contains(item) { branch } else { item };
        let slug: String = name.chars().map(word).take(32).collect();
        Self {
            use_worktree: true,
            branch_name: format!("{}-{}", slug.trim_matches('-'), start.to_lowercase()),
        }
    }

    /// The prose's words for it.
    fn words(&self) -> String {
        format!(" in a chat, branch_name `{}`,", self.branch_name)
    }
}

/// One worker to launch, ready to send.
#[derive(Debug, Clone, Serialize)]
pub struct LaunchRow {
    pub item: String,
    /// Its `start` event.
    pub start: String,
    pub branch: String,
    pub worktree: String,
    /// Admitted as speculative: scored against running or taken items on
    /// what they share (its start's `scored_against`, ticket 0125). It
    /// lands when it passes, before or after them.
    pub speculative: bool,
    pub harness: String,
    /// The harness's model argument.
    pub model: String,
    /// The model word it maps.
    pub model_word: String,
    pub effort: &'static str,
    /// The slots the item reserves, the worker counted in them.
    pub slots: u32,
    /// The worker's launch prompt: send it as it is. It is short, and
    /// names `brief`.
    pub prompt: String,
    /// The file the worker's brief is in, in the store.
    pub brief: String,
    /// In a course of chats, what the app's `start_session` takes beside
    /// `prompt`, `model` and `effort`.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub chat: Option<Chat>,
    /// For a run to resume, how its last session ended (`E<n> <outcome>:
    /// <why>`), or, for one whose pull request needs the base taken in,
    /// that pull request's line (ticket 0212).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ended: Option<String>,
    /// What to do before sending `prompt`, on an `unlaunched` row: its
    /// worker may be running already (ticket 0142).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub before: Option<String>,
    /// Why it started though a mark or an earlier group of the course still
    /// has an item that hasn't, in a line for the user (ticket 0281).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub passed_over: Option<String>,
    /// Its launch's note, an unknown word of the pair passed over (ticket
    /// 0180): said once in the answer's `notes`, not in the row.
    #[serde(skip)]
    pub note: Option<String>,
}

/// Runs `step` or `journal sessions` in the conductor's checkout `root`,
/// printing its answer.
pub fn run(root: &Path, config: &Config, parsed: &Parsed) -> Result<ExitCode, String> {
    // Only its session journals the user's scope change (ticket 0158).
    crate::scope::note_conductor(&Store::open(root)?);
    match parsed {
        Parsed::Step(args) => {
            let (answer, _) = step(root, config, args)?;
            if args.prose {
                let store = Store::open(root)?;
                println!("{}", prose(&answer, &rows_file(&store, &answer)?));
            } else {
                println!("{}", line(&answer)?);
            }
        }
        Parsed::Sessions(args) => {
            let recorded = record(root, &Store::open(root)?, args)?;
            for line in sessions_prose(&recorded) {
                println!("{line}");
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// What `journal sessions` prints (ticket 0122): a line for each handle and
/// usage journaled, or, past the prose bound, their counts.
pub fn sessions_prose(recorded: &Recorded) -> Vec<String> {
    let mut lines = Vec::new();
    for h in &recorded.handles {
        lines.push(format!(
            "handle  {} {} on {}: {}",
            h.item,
            h.session,
            h.start,
            h.event
                .as_ref()
                .map_or_else(|| "on it already".to_owned(), |e| format!("journaled {e}"))
        ));
    }
    for u in &recorded.usage {
        lines.push(format!(
            "usage   {} {} ({}) on {}: {}",
            u.item,
            u.session,
            u.role,
            u.start,
            u.event.as_ref().map_or_else(
                || "journaled before".to_owned(),
                |e| format!("journaled {e}")
            )
        ));
    }
    let (handles, usage) = (recorded.handles.len(), recorded.usage.len());
    crate::prose::bounded(lines, || {
        vec![format!(
            "{handles} handles and {usage} sessions' usage journaled, too many to print here; \
             each is in `shuyi-crew journal`"
        )]
    })
}

/// Writes `answer`, the step's whole JSON, to a file of the store the
/// prose names (ticket 0122): `steps/<the journal's last event>-<n>.json`,
/// a new file each answer (two steps can end at one event), so the rows
/// never pass through the conductor's context. Returns its path.
pub fn rows_file(store: &Store, answer: &StepV1) -> Result<String, String> {
    use std::io::Write as _;
    let last = store
        .events()?
        .last()
        .map_or_else(|| "E0".to_owned(), |e| e.id.clone());
    let folder = store.dir().join("steps");
    fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let text = line(answer)? + "\n";
    for n in 1..10_000 {
        let path = folder.join(format!("{last}-{n}.json"));
        match OpenOptions::new().write(true).create_new(true).open(&path) {
            Ok(mut file) => {
                file.write_all(text.as_bytes())
                    .map_err(|e| format!("{}: {e}", path.display()))?;
                return Ok(path.display().to_string().replace('\\', "/"));
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("{}: {e}", path.display())),
        }
    }
    Err(format!(
        "{}: no free name for {last}'s answer",
        folder.display()
    ))
}

/// The room the count of what is owed always has in the step's prose.
const OWED_COUNT_BYTES: usize = 120;

/// The step's prose (ticket 0122): where its whole answer is, then a line
/// for each launch (its model, its effort and its one-line prompt, to send as it is),
/// each run to resume or launch again, and each other row; past the prose
/// bound, a count per row and the file. No JSON, journal line or help.
pub fn prose(answer: &StepV1, rows: &str) -> String {
    // The pull requests' lines have a bound of their own (ticket 0185).
    let prs = crate::ready::prose(&answer.prs);
    // And so has what landed: the watcher prints no other line on it.
    let landed = answer.landed.iter().map(|l| l.line.clone()).collect();
    let landed = crate::prose::bounded(landed, || {
        let items: Vec<&str> = answer.landed.iter().map(|l| l.item.as_str()).collect();
        vec![format!(
            "{} items landed: {}",
            items.len(),
            crate::prose::short(&items.join(", "), 1000)
        )]
    });
    let watching = answer.watching.clone();
    let freed = answer.freed.as_ref().map(Freed::line).into_iter().collect();
    let mut lines = [rows_prose(answer, rows), landed, freed, prs, watching].concat();
    // What is owed (ticket 0136) takes the room they leave, or is a count.
    let used: usize = lines.iter().map(|l| l.len() + 1).sum();
    let left = crate::prose::limit()
        .saturating_sub(used)
        .max(OWED_COUNT_BYTES);
    let owed = answer.owed.iter().map(crate::owed::line).collect();
    lines.extend(crate::prose::bounded_in(owed, left, || {
        vec![format!(
            "{} promises are open, {} of them due: `shuyi-crew status` has each",
            answer.owed.len(),
            answer.owed.iter().filter(|o| o.is_due).count()
        )]
    }));
    lines.join("\n")
}

/// [`prose`]'s lines but the landings', the pull requests' and what is
/// owed.
fn rows_prose(answer: &StepV1, rows: &str) -> Vec<String> {
    if let Some(e) = &answer.error {
        return vec![format!(
            "The step failed: {}. Run the step once yourself; if it fails again, tell the user \
             its words.",
            crate::prose::short(e, 300)
        )];
    }
    let mut lines = vec![format!("The step's whole answer is in `{rows}`.")];
    if answer
        .launches
        .iter()
        .chain(&answer.unlaunched)
        .any(|r| r.chat.is_some())
    {
        lines.push("Each launch in a chat takes use_worktree true and no cwd.".to_owned());
    }
    for r in &answer.launches {
        lines.push(format!(
            "launch {}{}{} with model `{}`, effort {}, prompt: {}",
            r.item,
            if r.speculative { " (speculative)" } else { "" },
            chat_words(r),
            r.model,
            r.effort,
            r.prompt
        ));
        lines.extend(r.passed_over.clone());
    }
    for r in &answer.resume {
        lines.push(format!(
            "resume {} once, with model `{}`, effort {} (its last session: {}), prompt: {}",
            r.item,
            r.model,
            r.effort,
            r.ended.as_deref().unwrap_or("ended"),
            r.prompt
        ));
    }
    lines.extend(waiting_line(&answer.waiting));
    lines.extend(unlaunched_lines(&answer.unlaunched));
    for a in &answer.ask {
        lines.push(format!(
            "ask about {}: {}",
            a.item,
            crate::prose::short(&a.why, 300)
        ));
    }
    for d in &answer.detached {
        lines.push(format!(
            "detached {} of {}, {}: {}",
            d.call,
            d.item,
            d.state,
            crate::prose::short(&d.next, 300)
        ));
    }
    for n in &answer.not_started {
        lines.push(format!(
            "not started {}: {}",
            n.item,
            crate::prose::short(&n.why, 200)
        ));
    }
    lines.extend(kept_lines(&answer.kept));
    for n in &answer.notes {
        lines.push(format!("note: {}", crate::prose::short(n, 200)));
    }
    if lines.len() == 1 {
        lines.push("It started nothing new.".to_owned());
    }
    let over = || {
        let mut counts = std::collections::BTreeMap::new();
        for (kind, n) in [
            ("launches", answer.launches.len()),
            ("to resume", answer.resume.len()),
            ("waiting", answer.waiting.len()),
            ("unlaunched", answer.unlaunched.len()),
            ("to ask about", answer.ask.len()),
            ("detached", answer.detached.len()),
            ("not started", answer.not_started.len()),
            ("kept", answer.kept.len()),
            ("notes", answer.notes.len()),
        ] {
            if n > 0 {
                counts.insert(kind.to_owned(), n);
            }
        }
        vec![format!(
            "The step has more than fits here ({}): its rows are in `{rows}`. They are \
             read off the thread, and each row's line taken in batches of five, launches first \
             (the off-thread page, *A step past its bound*).",
            crate::prose::counted(&counts)
        )]
    };
    crate::prose::bounded(lines, over)
}

/// The prose's lines on the starts whose worker was never launched, and
/// once for them all, what to check first.
fn unlaunched_lines(rows: &[LaunchRow]) -> Vec<String> {
    let mut lines = Vec::new();
    for r in rows {
        lines.push(format!(
            "unlaunched {}:{} with model `{}`, effort {}, prompt: {}",
            r.item,
            chat_words(r),
            r.model,
            r.effort,
            r.prompt
        ));
    }
    // Once for them all: said on each row, two rows were past the bound
    // (ticket 0097). The rows' file has each `before`.
    if rows.iter().any(|r| r.before.is_some()) {
        lines.push(
            "Before an unlaunched one: launch it only if you hold no handle for it and no session \
             of the harness works on it (a chat's branch holds its branch_name); one that does \
             is its worker, so record that handle (`shuyi-crew journal sessions --handle <item>=<handle>`) and launch nothing."
                .to_owned(),
        );
    }
    lines
}

fn chat_words(r: &LaunchRow) -> String {
    r.chat.as_ref().map_or_else(String::new, Chat::words)
}

/// The prose's lines on what was kept: one for all the worktrees a process
/// runs in, which an open chat's own does until it is archived (ticket
/// 0097), and one for each other.
fn kept_lines(kept: &[Kept]) -> Vec<String> {
    let (busy, other): (Vec<&Kept>, Vec<&Kept>) = kept
        .iter()
        .partition(|k| k.branch.is_none() && k.why.starts_with(RUNS_IN_IT));
    if busy.len() < 2 {
        return kept.iter().map(kept_line).collect();
    }
    let items: Vec<&str> = busy.iter().map(|k| k.item.as_str()).collect();
    let mut lines = vec![format!(
        "kept the worktrees of {}: a process runs in each (its open chat, say), and a later step \
         removes them once it has ended",
        crate::prose::short(&items.join(", "), 200)
    )];
    lines.extend(other.into_iter().map(kept_line));
    lines
}

/// How the reason opens for a worktree kept as a process runs in it.
const RUNS_IN_IT: &str = "the process ";

/// The prose's line on a worktree or a branch kept.
fn kept_line(k: &Kept) -> String {
    let (what, name) = match &k.branch {
        Some(branch) => ("branch", branch),
        None => ("worktree", &k.worktree),
    };
    format!(
        "kept {}'s {what} `{name}`: {}",
        k.item,
        crate::prose::short(&k.why, 200)
    )
}

/// The prose's one line on the runs that only wait (ticket 0195).
fn waiting_line(waiting: &[Waiting]) -> Option<String> {
    // Each wait once, its items beside each other: a queue names its lock's
    // holder one time, and no item is cut off.
    let mut waits: Vec<(String, Vec<&str>)> = Vec::new();
    for w in waiting {
        let text = w.text();
        match waits.iter_mut().find(|(t, _)| *t == text) {
            Some((_, items)) => items.push(&w.item),
            None => waits.push((text, vec![&w.item])),
        }
    }
    let each: Vec<String> = waits
        .iter()
        .map(|(text, items)| {
            format!(
                "{} for {}",
                items.join(", "),
                crate::prose::short(text, 300)
            )
        })
        .collect();
    (!each.is_empty()).then(|| format!("waiting, nothing to do: {}", each.join("; ")))
}

/// The answer as the one line it is printed as.
pub fn line(answer: &StepV1) -> Result<String, String> {
    serde_json::to_string(answer).map_err(|e| e.to_string())
}

/// The step run for `course`, as the line it prints last ([`said`]), and
/// the plan the step made, when it got that far (`course` answers with it,
/// so it plans once).
pub fn after_with(
    root: &Path,
    config: &Config,
    harness: &str,
    agents: Option<u32>,
    prose: bool,
) -> (String, Option<plan::Planned>) {
    let args = Args {
        harness: Some(harness.to_owned()),
        agents,
        prose,
        ..Args::default()
    };
    let (answer, planned) = after(root, config, &args);
    (said(root, &answer, prose), planned)
}

/// The step run for `watch` or `course`: its answer, or, when it failed,
/// one naming why (also said on standard error), so the conductor sees a
/// failure where it reads the launches.
pub fn after(root: &Path, config: &Config, args: &Args) -> (StepV1, Option<plan::Planned>) {
    match step(root, config, args) {
        Ok((answer, planned)) => (answer, Some(planned)),
        Err(e) => {
            eprintln!("shuyi-crew: the step failed: {e}");
            let failed = StepV1 {
                schema: SCHEMA,
                error: Some(e),
                ..StepV1::default()
            };
            (failed, None)
        }
    }
}

/// `answer` as `watch` and `course` print it last: the conductor's prose,
/// or its one line of JSON.
pub fn said(root: &Path, answer: &StepV1, prose: bool) -> String {
    if prose {
        let rows = Store::open(root).and_then(|store| rows_file(&store, answer));
        return match rows {
            Ok(rows) => self::prose(answer, &rows),
            // Its lines all the same: nothing else says them.
            Err(e) => {
                let all = self::prose(answer, "no file");
                let lines = all.strip_prefix("The step's whole answer is in `no file`.\n");
                format!(
                    "The step's answer couldn't be kept in a file: {e}\n{}",
                    lines.unwrap_or(&all)
                )
            }
        };
    }
    line(answer).unwrap_or_else(|e| format!("{{\"schema\":\"{SCHEMA}\",\"error\":{e:?}}}"))
}

/// The answer's schema name.
pub const SCHEMA: &str = "shuyi-crew/step/v1";

/// The step, its answer and the plan it made returned: what `watch
/// --until-event` and `course` print after their own.
pub fn step(root: &Path, config: &Config, args: &Args) -> Result<(StepV1, plan::Planned), String> {
    let matrix = harness::load()?;
    let store = Store::open(root)?;
    let name = course::harness(root, &store, args.harness.as_deref())?;
    matrix.harness(&name)?;
    // One step at a time in a clone: two at once would both admit an item
    // and both print its launch.
    let _held = StepLock::take(&store)?;
    course::keep_limit(root, &store, args.agents)?;
    let mut answer = StepV1 {
        schema: SCHEMA,
        ..StepV1::default()
    };
    let since = args
        .since
        .unwrap_or(store.events()?.last().map_or(0, landing::number));
    let (landings, mut over) = finish_landings(root, config, &store, since, &mut answer)?;

    // Read before the plan: a run whose pull request needs the base taken
    // in has work again (ticket 0212).
    let before = store.events()?;
    let (again, prs) = pull_requests(root, config, &before, args.answered, &mut answer);
    over.extend(again.keys().cloned());

    let planned = plan::wave_again(root, config, args.agents, None, Some(&over), &again)?;
    answer.notes.extend(planned.notes.iter().cloned());
    answer.waiting.clone_from(&planned.waiting);
    plan::write_pane(root, &planned);
    let listing = course::listing(root, config)?;
    let starter = Starter {
        root,
        config,
        store: &store,
        matrix: &matrix,
        harness: &name,
        listing: listing.as_ref(),
        chat: None,
        again: &again,
    };
    let admitted = admitted(&planned);
    let mut made = BTreeSet::new();
    for (item, speculative) in admitted {
        let scored = planned.scored.get(&item).map_or(&[][..], Vec::as_slice);
        let turn = planned.turns.iter().find(|t| t.item == item);
        match starter.start(&item, turn.map(|t| t.start.as_str()), speculative, scored) {
            Ok(Started::New(mut row)) => {
                made.insert(row.start.clone());
                row.passed_over = passed_over(&planned, &item, &failed(&answer));
                answer.notes.extend(row.note.take());
                answer.launches.push(*row);
            }
            Ok(Started::Resume(mut row)) => {
                answer.notes.extend(row.note.take());
                // A conductor gone between this launch and its `journal
                // sessions` would be offered the same resume again: where
                // the harness lists its sessions, it looks there first.
                if lists_sessions(&matrix, &row.harness) {
                    row.before = Some(before_line(&row.item, &row.worktree));
                }
                answer.resume.push(*row);
            }
            Err(why) => answer.not_started.push(NotStarted { item, why }),
        }
    }
    let events = store.events()?;
    let (open, note) = unpaused(&events);
    answer.notes.extend(note);
    for start in open {
        if let Some(note) = resumed_note(&events, start) {
            answer.notes.push(note);
        }
        let Kind::Start {
            harness: Some(launched_on),
            worktree,
            ..
        } = &start.kind
        else {
            continue;
        };
        if made.contains(&start.id) || !unlaunched(&events, start) {
            continue;
        }
        let item = start_item(start).map_or("", String::as_str);
        // A start with no handle is a worker never launched, or one whose
        // conductor was gone before it recorded the handle: the harness
        // it was launched on says which, where it can (ticket 0142).
        if !lists_sessions(&matrix, launched_on) {
            answer.ask.push(Ask {
                item: item.to_owned(),
                start: start.id.clone(),
                branch: start.branch.clone().unwrap_or_default(),
                worktree: worktree.clone(),
                why: ask_why(item, &start.id, launched_on),
            });
            continue;
        }
        match starter.row_of(start, false, None) {
            Ok(mut row) => {
                row.before = Some(before_line(item, worktree));
                answer.unlaunched.push(row);
            }
            Err(why) => answer.notes.push(format!(
                "{item}'s start {} has no handle, and no launch can be made of it: {why}",
                start.id
            )),
        }
    }
    still_open(root, &mut answer, config, &planned, &events);
    let next: Vec<&str> = answer.launches.iter().map(|l| l.item.as_str()).collect();
    answer.landed = landing::rows(&landings, since, &next);
    watched(root, config, &store, &events, &mut answer);
    let read = output::Read {
        prs: &prs,
        after: before.len(),
    };
    free_build_folders(root, config, &store, read, &mut answer);
    Ok((answer, planned))
}

/// Says what was freed since the last step, moves away the build folders of
/// the runs finished with by now, none that `answer` launches or resumes
/// (`read` the pull requests it read), and starts their deletion (ticket
/// 0274). What fails is the next step's, and stops no launch.
fn free_build_folders(
    root: &Path,
    config: &Config,
    store: &Store,
    read: output::Read<'_>,
    answer: &mut StepV1,
) {
    let rows = answer.launches.iter().chain(&answer.resume);
    let busy = rows
        .chain(&answer.unlaunched)
        .map(|r| r.start.clone())
        .collect();
    let said = output::freed(store).map(|freed| answer.freed = freed);
    let moved = store
        .events()
        .and_then(|events| output::free(root, config, store, &events, read, &busy));
    for done in [said, moved, output::start(root, store)] {
        if let Err(e) = done {
            eprintln!("shuyi-crew: warning: finished work's build folders: {e}");
        }
    }
}

/// Names in `answer` the open pull requests that aren't watched live (ticket
/// 0257); nothing as the watcher itself runs the step, and ends.
fn watched(root: &Path, config: &Config, store: &Store, events: &[Event], answer: &mut StepV1) {
    let own = |r: crate::store::WatcherRecord| r.process == std::process::id();
    if store.watcher_record().is_some_and(own) && store.watcher_runs() {
        return;
    }
    let unwatched = crate::unwatched::now(root, config, store, events);
    answer.watching = unwatched.lines();
    answer.unwatched = unwatched.rows;
}

/// The items whose start failed, in `answer` so far.
fn failed(answer: &StepV1) -> Vec<(String, Passed)> {
    let items = answer.not_started.iter().map(|n| n.item.clone());
    items.map(|i| (i, Passed::Launch)).collect()
}

/// Why `item` starts before what is ahead of it, `left` the ready items that
/// didn't start, each with why.
fn passed_over(planned: &plan::Planned, item: &str, left: &[(String, Passed)]) -> Option<String> {
    let left = left.iter().map(|(i, why)| (ItemId::new(i.as_str()), *why));
    let left: Vec<(ItemId, Passed)> = left.collect();
    let passed = planned.plan.passed(&ItemId::new(item), &left)?;
    Some(passed.line)
}

/// The items `planned` admits, in the course's order of priority and then its
/// own, and whether each is speculative.
fn admitted(planned: &plan::Planned) -> Vec<(String, bool)> {
    let run = planned.plan.run.iter().map(|i| (i.0.clone(), false));
    let speculative = planned.plan.speculative.iter();
    let mut all: Vec<(String, bool)> = run
        .chain(speculative.map(|i| (i.0.clone(), true)))
        .collect();
    all.sort_by_cached_key(|(i, _)| planned.plan.turn(&ItemId::new(i.as_str())));
    all
}

/// The chat that asks for its next item (ticket 0238).
pub struct Asker {
    /// Its handle.
    pub session: String,
    /// The model argument and the effort it runs at.
    pub model: String,
    pub effort: String,
}

/// What [`one`] gave.
pub enum One {
    /// The item it started for the chat.
    Row(Box<LaunchRow>),
    /// Nothing yet: a pull request of the chat's own needs the base taken in
    /// (ticket 0212). Its item and its line.
    Again(String, String),
    /// Nothing, and why.
    None(String),
}

/// Starts the one item the chat `asker` works next (ticket 0238), as a
/// step would and under its lock, so no item is given out twice: from the
/// same plan, within the same cap and holds, in the same order. `held` says
/// why the chat takes none, read once no other step runs. An item of
/// another model or effort, and a run to resume, stay for the conductor.
pub fn one(
    root: &Path,
    config: &Config,
    asker: &Asker,
    held: &dyn Fn(&[Event]) -> Option<String>,
) -> Result<One, String> {
    let matrix = harness::load()?;
    let store = Store::open(root)?;
    let name = course::harness(root, &store, None)?;
    let fetched = fetch(root, config);
    let _held = StepLock::take(&store)?;
    let events = store.events()?;
    if let Some(why) = held(&events) {
        return Ok(One::None(why));
    }
    let since = events.last().map_or(0, landing::number);
    let mut answer = StepV1::default();
    let (_, mut over) = finish_landings(root, config, &store, since, &mut answer)?;
    if let Err(e) = output::start(root, &store) {
        eprintln!("shuyi-crew: warning: finished work's build folders: {e}");
    }
    // As the step has it: a run whose pull request needs the base taken in
    // has work again, and a place (ticket 0212). The chat's own comes first.
    let events = store.events()?;
    let (again, _) = pull_requests(root, config, &events, true, &mut answer);
    let own = open_starts(&events).into_iter().find_map(|s| {
        let line = again.get(&s.id)?;
        (session_of(&events, s).as_ref() == Some(&asker.session))
            .then(|| (start_item(s).cloned().unwrap_or_default(), line.clone()))
    });
    if let Some((item, line)) = own {
        return Ok(One::Again(item, line));
    }
    over.extend(again.keys().cloned());
    let mut planned = plan::wave_again(root, config, None, None, Some(&over), &again)?;
    plan::write_pane(root, &planned);
    for note in fetched.iter().chain(&planned.notes) {
        eprintln!("shuyi-crew: {note}");
    }
    let listing = course::listing(root, config)?;
    let starter = Starter {
        root,
        config,
        store: &store,
        matrix: &matrix,
        harness: &name,
        listing: listing.as_ref(),
        chat: Some(&asker.session),
        again: &again,
    };
    let events = store.events()?;
    let open = open_starts(&events);
    let agents = course::now(&events).and_then(|c| c.agents);
    let mut left: Vec<(String, Passed)> = Vec::new();
    let mut failed: Vec<(String, Passed)> = Vec::new();
    loop {
        let before = left.len();
        for (item, speculative) in admitted(&planned) {
            if left.iter().any(|(i, _)| *i == item)
                || open.iter().any(|s| start_item(s) == Some(&item))
            {
                continue;
            }
            match starter.launch_of(&item, &events) {
                Ok(l) if l.model == asker.model && l.effort == asker.effort => {}
                Ok(_) => {
                    left.push((item, Passed::Chat));
                    continue;
                }
                Err(why) => {
                    eprintln!("shuyi-crew: {item} isn't started: {why}");
                    left.push((item, Passed::Launch));
                    continue;
                }
            }
            let scored = planned.scored.get(&item).map_or(&[][..], Vec::as_slice);
            match starter.start(&item, None, speculative, scored) {
                Ok(Started::New(mut row)) => {
                    left.append(&mut failed);
                    row.passed_over = passed_over(&planned, &item, &left);
                    return Ok(One::Row(row));
                }
                Ok(Started::Resume(_)) => {}
                Err(why) => {
                    eprintln!("shuyi-crew: {item} isn't started: {why}");
                    failed.push((item, Passed::Launch));
                }
            }
        }
        // The free place went to an item of another model or effort: look
        // past it for one this chat can run. One item starts at most, in
        // that same place, so the user's count holds.
        let (Some(agents), true) = (agents, left.len() > before) else {
            break;
        };
        let past = agents.saturating_add(u32::try_from(left.len()).unwrap_or(u32::MAX));
        planned = plan::wave_again(root, config, Some(past), None, Some(&over), &again)?;
    }
    let other: Vec<&str> = (left.iter())
        .filter(|(_, why)| *why == Passed::Chat)
        .map(|(i, _)| i.as_str())
        .collect();
    Ok(One::None(if other.is_empty() {
        "no item is ready for it".to_owned()
    } else {
        format!(
            "what is ready ({}) needs another model or effort than this chat's",
            other.join(", ")
        )
    }))
}

/// Adds what is still open to `answer`: the detached steps among `events`,
/// and what is owed and due (ticket 0136), or all of it once nothing is left
/// to run, read from the journal `planned` was made of.
fn still_open(
    root: &Path,
    answer: &mut StepV1,
    config: &Config,
    planned: &plan::Planned,
    events: &[Event],
) {
    answer.detached = detached(events, &config.land);
    let over = crate::owed::nothing_left(root, &planned.plan, &planned.events);
    answer.owed = crate::owed::rows(&planned.events, over);
    answer.owed.retain(|o| over || o.is_due);
}

/// The line of each open pull request, in `answer` unless the caller said
/// them (`answered`): the runs that wait for their merge and need the base
/// taken in, each start with its line. Read all the same where items land
/// side by side, as those are offered again. And the lines themselves.
fn pull_requests(
    root: &Path,
    config: &Config,
    events: &[Event],
    answered: bool,
    answer: &mut StepV1,
) -> (BTreeMap<String, String>, Vec<PrLine>) {
    let merging: Vec<&Event> = open_starts(events)
        .into_iter()
        .filter(|s| waits(events, s) == Some(Waits::Merge))
        .collect();
    if answered && (merging.is_empty() || !config.land.side_by_side()) {
        return (BTreeMap::new(), Vec::new());
    }
    let prs = crate::ready::lines(root, config, events);
    let again = prs
        .iter()
        .filter(|pr| pr.again && !pr.item.starts_with('#'))
        .filter_map(|pr| {
            let start = merging
                .iter()
                .find(|s| s.branch.as_deref() == Some(pr.branch.as_str()))?;
            Some((start.id.clone(), pr.line.clone()))
        })
        .collect();
    if !answered {
        answer.prs.clone_from(&prs);
    }
    (again, prs)
}

/// What `step` does of each landing before it plans, so the plan sees
/// nothing of a landed run left (tickets 0183, 0134): the runs whose pull
/// request merged closed, their claims let go of, their worktrees and
/// branches removed, the project's `land.landed` run. Returns the landings
/// after `E<since>` and [`crate::merged::Read::over`].
fn finish_landings(
    root: &Path,
    config: &Config,
    store: &Store,
    since: u64,
    answer: &mut StepV1,
) -> Result<(Vec<Landing>, BTreeSet<String>), String> {
    if let Some(note) = fetch(root, config) {
        answer.notes.push(note);
    }
    // A run whose pull request merged holds no slot (ticket 0183).
    let merges = crate::merged::close(root, config);
    answer.notes.extend(merges.notes);
    // Whoever wrote the `finish landed`, the plan below sees nothing of the
    // run hold anything (ticket 0134).
    let landings = landing::all(store, &store.events()?, since)?;
    let new = landings.iter().filter(|l| !l.done);
    let branches = new.map(|l| l.branch.clone()).collect();
    let settled = crate::hosted::settle(root, config, store, &branches)?;
    answer.notes.extend(settled.iter().map(ToString::to_string));
    remove_landed(root, config, store, &landings, answer)?;
    answer
        .notes
        .extend(landing::done(root, config, store, &landings));
    Ok((landings, merges.over))
}

/// Whether the harness `name` can list its sessions, as the matrix has
/// it: only a `Known` cell is leaned on, and an unknown harness can't.
pub fn lists_sessions(matrix: &Harnesses, name: &str) -> bool {
    matrix
        .harness(harness::canonical(name))
        .is_ok_and(|h| h.has(harness::Row::ListAndStopSessions))
}

/// The open starts that aren't paused (ticket 0130), and the paused ones'
/// items in one line, so a conductor whose chat was compacted still knows
/// them; `None` with none.
fn unpaused(events: &[Event]) -> (Vec<&Event>, Option<String>) {
    let (held, open): (Vec<&Event>, Vec<&Event>) = open_starts(events)
        .into_iter()
        .partition(|s| paused(events, s).is_some());
    let items: Vec<&str> = held
        .into_iter()
        .filter_map(|s| start_item(s).map(String::as_str))
        .collect();
    let note = (!items.is_empty()).then(|| {
        format!(
            "paused, each until `shuyi-crew journal resume <item>`, so \
             nothing is started for it: {}",
            items.join(", ")
        )
    });
    (open, note)
}

/// The note on an idle run whose branch claimed since its last session
/// ended (ticket 0186): a message may have resumed that session, which
/// nothing journals, so the run stays idle and is offered again. The one
/// call that records its worker comes first, as the prose cuts a long
/// note. `None` for any other run, and for a sub-agent's branch.
fn resumed_note(events: &[Event], start: &Event) -> Option<String> {
    let Kind::Start {
        item, parent: None, ..
    } = &start.kind
    else {
        return None;
    };
    claimed_while_idle(events, start).then(|| {
        let handle = session_of(events, start).unwrap_or_else(|| "<its handle>".to_owned());
        format!(
            "{item}: did you message its worker? Then record it, and resume nothing: `shuyi-crew \
             journal sessions --handle {item}={handle}`. Its branch claimed files since its \
             session ended."
        )
    })
}

/// An `unlaunched` row's `before`: look for its worker first.
fn before_line(item: &str, worktree: &str) -> String {
    format!(
        "This start has no handle on it: its worker was never launched, or it runs and its \
         handle was lost with the conductor before it. List the harness's sessions first. \
         One working in `{worktree}` is this start's worker: record it (`shuyi-crew journal \
         sessions --handle {item}=<its handle>`) and launch nothing. Only when none is, send \
         `prompt` and record the new handle. Never have two workers on one start."
    )
}

/// An `ask` row's `why`.
fn ask_why(item: &str, start: &str, harness: &str) -> String {
    format!(
        "{item}'s start {start} has no handle on it, and {harness} can't list its sessions: a \
         worker may be running on it, and nothing here can tell. Launch nothing for it. Ask \
         the user whether that worker still runs. If it does, record it (`shuyi-crew journal \
         sessions --handle {item}=<its handle>`); once the user says it is gone, end its \
         session in the journal (`shuyi-crew journal finish {item} ended-unfinished --start \
         {start} --why \"its worker was lost with the conductor\"`), and the next step \
         offers the run again under `resume`."
    )
}

/// The detached steps of the open runs: the last of each item's, and only
/// one its open run started (journaled after that run's start), never an
/// earlier run's of the same item. Each in its owner state
/// ([`crate::detach::State`], ticket 0175). On a project whose `land` pushes
/// for a pull request, a landing's exit 0 is a push, a merge only where it
/// merges (ticket 0131).
fn detached(events: &[Event], land: &crate::config::Land) -> Vec<Detached> {
    use crate::detach::State;
    let pull_request = land.to == Target::PullRequest;
    let merges = pull_request && land.merge.is_some();
    let now = crate::detach::now();
    let items: BTreeSet<&str> = open_starts(events)
        .into_iter()
        .filter_map(|s| start_item(s).map(String::as_str))
        .collect();
    items
        .into_iter()
        .filter_map(|item| crate::detach::of_run(events, item).pop())
        .map(|s| {
            let state = s.state(now);
            let code = match state {
                State::Finished(code) => code,
                _ => None,
            };
            let item = &s.item;
            let next = match state {
                State::Starting | State::Running => {
                    "It runs on: act on it at a later step, and if \
                                                     no other step is due, end the turn naming \
                                                     it. Never journal it `capped`."
                        .to_owned()
                }
                State::Finished(Some(0)) if merges => format!(
                    "It pushed {item} for its pull request, and merged it if it was ready: \
                     `shuyi-crew land --detached {item}` prints which. Never journal it \
                     `landed`: the watcher, or the next step, does once it merged."
                ),
                State::Finished(Some(0)) if pull_request => format!(
                    "It pushed {item} for its pull request: nothing is merged yet, and the run \
                     waits on that merge. Never journal it `landed` before the pull request \
                     merged. `shuyi-crew land --detached {item}` prints what it said."
                ),
                State::Finished(Some(0)) => {
                    format!("It landed: `shuyi-crew land --detached {item}` prints what it said.")
                }
                State::Finished(_) => format!(
                    "It ended with a failure or a hold: `shuyi-crew land --detached {item}` \
                     prints its exit code and its last lines; act on them as on a `land` in \
                     the foreground."
                ),
                State::Gone => format!(
                    "Its process is gone and it journaled no finish: read its log, then land \
                     {item} again, detached."
                ),
            };
            Detached {
                item: s.item,
                call: s.call,
                start: s.start,
                log: s.log,
                state: state.word(),
                code,
                next,
            }
        })
        .collect()
}

/// The clone's step lock, held until dropped.
struct StepLock(fs::File);

impl StepLock {
    fn take(store: &Store) -> Result<Self, String> {
        let path = store.dir().join("step.lock");
        let file = OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        file.lock()
            .map_err(|e| format!("{}: can't lock: {e}", path.display()))?;
        Ok(Self(file))
    }
}

impl Drop for StepLock {
    fn drop(&mut self) {
        let _ = self.0.unlock();
    }
}

/// Journals each handle and each usage `args` gives, all checked before
/// any is written: a handle on its item's open start, a usage on the
/// start its handle is on, open or closed, so one given after its
/// `finish` is keyed to it too.
fn record(root: &Path, store: &Store, args: &Sessions) -> Result<Recorded, String> {
    let mut recorded = Recorded::default();
    let matrix = &harness::load()?;
    let name = args.harness.as_deref().map(harness::canonical);
    let lock = store.lock()?;
    let events = lock.events()?;
    let open = open_starts(&events);
    let mut handles = Vec::new();
    for (item, handle) in &args.handles {
        // The item's run, never a sub-agent's branch under it.
        let start = open
            .iter()
            .find(|s| matches!(&s.kind, Kind::Start { item: i, parent: None, .. } if i == item))
            .ok_or_else(|| {
                format!("`{item}` has no open start to record `{handle}` on: nothing journaled")
            })?;
        handles.push((item, handle, *start));
    }
    let given_on: Vec<(&str, &str)> = handles
        .iter()
        .map(|(_, h, s)| (s.id.as_str(), h.as_str()))
        .collect();
    let usage = args
        .usage
        .iter()
        .map(|given| checked(&events, &given_on, matrix, name, given))
        .collect::<Result<Vec<_>, String>>()?;

    for (item, handle, start) in handles {
        // The same handle again is news only on an idle run: a message
        // resumed its session (ticket 0186).
        let event = if takes(&events, start, handle) {
            let kind = Kind::Session {
                start: start.id.clone(),
                session: handle.clone(),
            };
            Some(lock.append(kind, &writer_of(start))?.id)
        } else {
            None
        };
        recorded.handles.push(Handle {
            item: item.clone(),
            start: start.id.clone(),
            session: handle.clone(),
            event,
        });
    }
    let events = lock.events()?;
    for Checked {
        item,
        start,
        harness,
        effort,
        reported,
        given,
    } in usage
    {
        let role = role_of(&events, start, &given.session);
        // Journaled once: an earlier usage of this session with numbers
        // stands, but an empty one, written before the harness reported
        // them, takes the numbers that come later (ticket 0102).
        let before = events.iter().any(|e| {
            matches!(&e.kind, Kind::Usage { start: s, session: Some(h), reported, .. }
                if *s == start.id && *h == given.session && !reported.given().is_empty())
        });
        let event = if before {
            None
        } else {
            let usage = Usage {
                item: &item,
                start,
                role,
                harness: &harness,
                effort: &effort,
                session: &given.session,
            };
            Some(append_usage(root, &lock, &usage, reported)?.id)
        };
        recorded.usage.push(UsageRow {
            item,
            start: start.id.clone(),
            session: given.session.clone(),
            role,
            event,
        });
    }
    Ok(recorded)
}

/// A usage checked, ready to journal.
struct Checked<'e> {
    item: String,
    start: &'e Event,
    harness: String,
    effort: String,
    reported: Reported,
    given: &'e Given,
}

/// `given` checked against `events` (and the handles `given_on` this call
/// records, each `(start, handle)`): the start its handle is on, open or
/// closed, the effort that start was launched at, and only numbers the
/// harness reports.
fn checked<'e>(
    events: &'e [Event],
    given_on: &[(&str, &str)],
    matrix: &Harnesses,
    name: Option<&str>,
    given: &'e Given,
) -> Result<Checked<'e>, String> {
    let named = |s: &&Event| {
        session_of_any(events, s).contains(&given.session.as_str())
            || given_on.contains(&(s.id.as_str(), given.session.as_str()))
    };
    let start = events
        .iter()
        .filter(|e| start_item(e).is_some())
        .find(named)
        .ok_or_else(|| {
            format!(
                "no start has the session `{}`: record its handle (`--handle \
                 <item>={0}`) to key its usage; nothing journaled",
                given.session
            )
        })?;
    let Kind::Start {
        item,
        harness,
        effort,
        ..
    } = &start.kind
    else {
        return Err(format!("{} isn't a start", start.id));
    };
    let effort = effort.clone().ok_or_else(|| {
        format!(
            "{item}'s start {} names no effort (`step` didn't start it): journal its usage \
             with `journal usage {item} --start {} --effort <e> ...`; nothing journaled",
            start.id, start.id
        )
    })?;
    let harness = harness
        .clone()
        .or_else(|| name.map(str::to_owned))
        .ok_or_else(|| {
            format!(
                "{item}'s start {} names no harness (`step` didn't start it): give \
                 `--harness <h>`; nothing journaled",
                start.id
            )
        })?;
    let reported = reported(matrix, &harness, given)?;
    Ok(Checked {
        item: item.clone(),
        start,
        harness,
        effort,
        reported,
        given,
    })
}

/// Who writes an event on `start`'s run: its worktree's writer, or, with
/// the worktree gone, its branch as the start had it.
fn writer_of(start: &Event) -> Writer {
    match &start.kind {
        Kind::Start { worktree, .. } if Path::new(worktree).is_dir() => {
            Writer::here(Path::new(worktree))
        }
        _ => Writer {
            branch: start.branch.clone(),
            head: start.head.clone(),
            unreadable: None,
        },
    }
}

/// Every session handle `start`'s run had: its own, and each `session` or
/// `own-session` event's.
fn session_of_any<'e>(events: &'e [Event], start: &'e Event) -> Vec<&'e str> {
    let own = match &start.kind {
        Kind::Start {
            session: Some(s), ..
        } => Some(s.as_str()),
        _ => None,
    };
    own.into_iter()
        .chain(events.iter().filter_map(|e| match &e.kind {
            Kind::Session { start: s, session } | Kind::OwnSession { start: s, session }
                if *s == start.id =>
            {
                Some(session.as_str())
            }
            _ => None,
        }))
        .collect()
}

/// The role of the session `handle` on `start`'s run: its first session's
/// is the worker's, a later one a successor's.
fn role_of(events: &[Event], start: &Event, handle: &str) -> &'static str {
    match session_of_any(events, start).first() {
        Some(first) if *first != handle => "successor",
        _ => "worker",
    }
}

/// What the harness reported of `given`, each field one its
/// `harnesses.ron` row lists; any other is refused.
fn reported(matrix: &Harnesses, harness: &str, given: &Given) -> Result<Reported, String> {
    let row = matrix.harness(harness)?;
    let reports: Vec<&str> = row.usage.iter().map(|u| u.name()).collect();
    let mut out = Reported::default();
    for (field, flag, value) in [
        ("tokens", "--tokens", given.tokens),
        ("tool_calls", "--tool-calls", given.tool_calls),
        ("wall_ms", "--wall-ms", given.wall_ms),
    ] {
        let Some(value) = value else { continue };
        if !reports.contains(&field) {
            return Err(format!(
                "`{flag}` for `{}`: harnesses.ron says `{harness}` doesn't report `{field}`: a \
                 number the harness doesn't report is left out, never made up; nothing journaled",
                given.session
            ));
        }
        match field {
            "tokens" => out.tokens = Some(BTreeMap::from([("total".to_owned(), value)])),
            "tool_calls" => out.tool_calls = Some(value),
            _ => out.wall_ms = Some(value),
        }
    }
    Ok(out)
}

/// One session's usage to journal.
struct Usage<'a> {
    item: &'a str,
    start: &'a Event,
    role: &'a str,
    harness: &'a str,
    effort: &'a str,
    session: &'a str,
}

/// Journals one session's usage, as `journal usage` does in the project
/// `root`, its handle on it.
fn append_usage(
    root: &Path,
    lock: &Locked<'_>,
    usage: &Usage<'_>,
    reported: Reported,
) -> Result<Event, String> {
    let config = fs::read_to_string(root.join(crate::config::FILE)).unwrap_or_default();
    lock.append(
        Kind::Usage {
            item: usage.item.to_owned(),
            start: usage.start.id.clone(),
            role: usage.role.to_owned(),
            harness: usage.harness.to_owned(),
            effort: usage.effort.to_owned(),
            session: Some(usage.session.to_owned()),
            crew: env!("CARGO_PKG_VERSION").to_owned(),
            config: crate::charter::digest(&config),
            harnesses: crate::charter::digest(shuyi_crew::harness::TEXT),
            reported: Box::new(reported),
        },
        &Writer::here(root),
    )
}

/// For a project that lands by pull request, `origin` fetched and pruned,
/// so its `items` command sees what another clone has taken (ticket
/// 0078). A failure is a note: the plan reads what was last fetched.
fn fetch(root: &Path, config: &Config) -> Option<String> {
    if config.land.to != Target::PullRequest {
        return None;
    }
    match git::has_remote(root, crate::refs::REMOTE) {
        Ok(true) => {}
        Ok(false) => return None,
        Err(e) => return Some(format!("{e}: nothing fetched")),
    }
    let args = ["fetch", "--prune", "--quiet", crate::refs::REMOTE];
    match git::run(root, &args) {
        Ok(out) if out.status.success() => None,
        Ok(out) => Some(format!(
            "`git fetch --prune origin` failed ({}): planned on what was last fetched",
            git::reason(&out)
        )),
        Err(e) => Some(format!("{e}: planned on what was last fetched")),
    }
}

/// Removes the worktree of each start `step` made whose item landed, and of
/// each of `landings` that Shuyi Crew journaled at its merge (ticket 0134),
/// whole or not at all ([`crate::removal`]): one with uncommitted changes, one in
/// use, and one whose worker may still be at work ([`at_work`], ticket 0215)
/// is kept with why, and looked at again next step. The local branch goes
/// with it ([`landing::drop_branch`]).
fn remove_landed(
    root: &Path,
    config: &Config,
    store: &Store,
    landings: &[Landing],
    answer: &mut StepV1,
) -> Result<(), String> {
    let events = store.events()?;
    let open = open_starts(&events);
    let in_use: BTreeSet<&str> = open
        .iter()
        .filter_map(|s| match &s.kind {
            Kind::Start { worktree, .. } => Some(worktree.as_str()),
            _ => None,
        })
        .collect();
    let mut seen = BTreeSet::new();
    for start in &events {
        let Kind::Start {
            item,
            worktree,
            harness,
            ..
        } = &start.kind
        else {
            continue;
        };
        // The app made its folder and removes it, once its chat is archived
        // (ticket 0097).
        if crate::adopt::is_the_apps(&events, &start.id) {
            seen.insert(worktree.clone());
            continue;
        }
        // The folder a chat of the course still sits in (ticket 0238).
        if crate::next::sits_in(&events, start) {
            continue;
        }
        // One no `step` made is a session's own, never the main checkout.
        // While its session may be in it, it is told of once, then waited
        // for.
        let landing = landings.iter().rev().find(|l| l.worktree == *worktree);
        if harness.is_none()
            && (!landing.is_some_and(|l| !l.done || at_work(&events, worktree).is_none())
                || !Path::new(worktree).join(".git").is_file()
                || !landings_here(&events, start))
        {
            continue;
        }
        if in_use.contains(worktree.as_str())
            || !landed(&events, start)
            || !(Path::new(worktree).is_dir() || crate::removal::begun(Path::new(worktree)))
            || !seen.insert(worktree.clone())
        {
            continue;
        }
        let path = Path::new(worktree);
        let removed = at_work(&events, worktree)
            .map_or(Ok(()), Err)
            .and_then(|()| {
                // Not one whose removal was cut off: git may not know it. What
                // stops this stops the removal, which says why.
                if !crate::removal::begun(path) {
                    let is_done = |events: &[Event]| is_still_done(events, start);
                    let _ = output::free_landed(root, config, store, path, &start.id, is_done);
                }
                crate::removal::remove(root, path)
            });
        match removed {
            Ok(()) => {
                answer.removed.push(Removed {
                    item: item.clone(),
                    worktree: worktree.clone(),
                });
                if let Some(branch) = &start.branch {
                    drop_branch(root, config, &events, (item, worktree, branch), answer);
                }
            }
            Err(why) => answer.kept.push(Kept {
                item: item.clone(),
                worktree: worktree.clone(),
                branch: None,
                why,
            }),
        }
    }
    // Those whose worktree somebody else removed, or whose branch couldn't
    // go with it: a branch kept is said once.
    for l in landings {
        if !Path::new(&l.worktree).exists() && !seen.contains(&l.worktree) {
            let said = answer.kept.len();
            let of = (l.item.as_str(), l.worktree.as_str(), l.branch.as_str());
            drop_branch(root, config, &events, of, answer);
            if l.done {
                answer.kept.truncate(said);
            }
        }
    }
    Ok(())
}

/// Deletes the landed `branch` of `item`, or says in `answer` why it is
/// kept.
fn drop_branch(
    root: &Path,
    config: &Config,
    events: &[Event],
    (item, worktree, branch): (&str, &str, &str),
    answer: &mut StepV1,
) {
    match landing::drop_branch(root, config, events, branch) {
        Ok(true) => answer.branches.push(branch.to_owned()),
        Ok(false) => {}
        Err(why) => answer.kept.push(Kept {
            item: item.to_owned(),
            worktree: worktree.to_owned(),
            branch: Some(branch.to_owned()),
            why,
        }),
    }
}

/// Whether Shuyi Crew itself journaled `start`'s landing, at its merge.
fn landings_here(events: &[Event], start: &Event) -> bool {
    landings(events, start).any(crate::merged::closed_here)
}

/// Whether a `finish landed` closed `start`.
fn landed(events: &[Event], start: &Event) -> bool {
    landings(events, start).next().is_some()
}

/// The why of each `finish landed` that closed `start`.
fn landings<'e>(events: &'e [Event], start: &'e Event) -> impl Iterator<Item = Option<&'e str>> {
    let item = start_item(start);
    events.iter().filter_map(move |e| match &e.kind {
        Kind::Finish {
            item: i,
            outcome,
            start: s,
            why,
            ..
        } if outcome == "landed" && Some(i) == item => match s {
            Some(s) => *s == start.id,
            None => e.branch == start.branch,
        }
        .then_some(why.as_deref()),
        _ => None,
    })
}

/// Why a worker may still be at work in the landed `worktree` (ticket 0215),
/// `None` when each run there is known to have ended and no process runs in
/// it. A worker between two commands has no process, so that look alone
/// proves nothing: [`unended`] comes first.
fn at_work(events: &[Event], worktree: &str) -> Option<String> {
    if let Some(why) = unended(events, worktree) {
        return Some(why);
    }
    // Where a removal cut off left it, too: that is what would be emptied.
    let worktree = Path::new(worktree);
    [worktree, &crate::removal::aside_of(worktree)]
        .into_iter()
        .filter(|dir| dir.is_dir())
        .find_map(|dir| match shuyi_crew::process::running_in(dir) {
            Ok(None) => None,
            Ok(Some(pid)) => Some(format!("{RUNS_IN_IT}{pid} runs in it")),
            Err(e) => Some(format!("{e}, so whether one runs in it isn't known")),
        })
}

/// Why the journal doesn't say that each landed run of `worktree` has ended.
/// A run's worker or conductor that wrote its `finish` said so. Shuyi Crew
/// itself closes a run at its merge without asking its worker, so then the
/// session's own end must be journaled. Of a worktree it made, none is waited
/// for past six hours since the landing and the run's last sign (ticket
/// 0274).
fn unended(events: &[Event], worktree: &str) -> Option<String> {
    let now = crate::detach::now();
    let is_past = |s: &Event| {
        matches!(
            &s.kind,
            Kind::Start {
                harness: Some(_),
                ..
            }
        ) && output::is_quiet(events, s, now)
    };
    let unended = events.iter().find(|s| {
        matches!(&s.kind, Kind::Start { worktree: w, .. } if w == worktree)
            && landed(events, s)
            && landings(events, s).all(crate::merged::closed_here)
            && !session_ended(events, s)
            && !is_past(s)
    });
    if let Some(start) = unended {
        let item = start_item(start).map_or("", String::as_str);
        return Some(format!(
            "its run {id} was closed at its merge and no end of its worker's session is \
             journaled, so it may still be at work; once it has ended, journal its usage \
             (`shuyi-crew journal usage {item} --start {id} ...`){or}",
            or = match &start.kind {
                Kind::Start {
                    harness: Some(_), ..
                } => "; else it goes six hours after its last sign",
                _ => "",
            },
            id = start.id
        ));
    }
    None
}

/// Whether the worktree of the landed `start` is still nobody's, by the
/// journal's `events` read again.
fn is_still_done(events: &[Event], start: &Event) -> bool {
    let Kind::Start { worktree, .. } = &start.kind else {
        return false;
    };
    let on_it = |s: &&Event| matches!(&s.kind, Kind::Start { worktree: w, .. } if w == worktree);
    landed(events, start)
        && !open_starts(events).iter().any(on_it)
        && unended(events, worktree).is_none()
}

/// Whether the journal says the last session of `start`'s run ended: a
/// `finish` that ends a session, or that session's usage, with no sign of a
/// session after it (a new handle, a question or its answer, a claim of its
/// branch).
pub fn session_ended(events: &[Event], start: &Event) -> bool {
    let Some(from) = events.iter().position(|e| e.id == start.id) else {
        return false;
    };
    let mut handle = match &start.kind {
        Kind::Start { session, .. } => session.as_deref(),
        _ => None,
    };
    let mut ended = false;
    for e in &events[from + 1..] {
        match &e.kind {
            // Another run took the branch: what follows is its.
            Kind::Start { .. } if e.branch == start.branch => break,
            Kind::Session { start: s, session } | Kind::OwnSession { start: s, session }
                if *s == start.id =>
            {
                handle = Some(session);
                ended = false;
            }
            Kind::Ask { start: s, .. } | Kind::Answered { start: s, .. } if *s == start.id => {
                ended = false;
            }
            Kind::Claim { .. } if start.branch.is_some() && e.branch == start.branch => {
                ended = false;
            }
            Kind::Finish {
                start: Some(s),
                outcome,
                ..
            } if *s == start.id && !Outcome::read(outcome).closes() => ended = true,
            Kind::Usage {
                start: s,
                role,
                session,
                ..
            } if *s == start.id && matches!(role.as_str(), "worker" | "successor") => {
                ended |= session.is_none() || handle.is_none() || session.as_deref() == handle;
            }
            _ => {}
        }
    }
    ended
}

/// What starting an item gave.
enum Started {
    /// A new start: launch it.
    New(Box<LaunchRow>),
    /// An idle run's open start: resume it as the skill says.
    Resume(Box<LaunchRow>),
}

/// What starting an item needs.
struct Starter<'a> {
    root: &'a Path,
    config: &'a Config,
    store: &'a Store,
    matrix: &'a Harnesses,
    harness: &'a str,
    listing: Option<&'a GraphV1>,
    /// The chat that takes the item itself (ticket 0238), its handle: it
    /// works in a folder Crew makes. `None` for the conductor's step.
    chat: Option<&'a str>,
    /// The starts whose pull request needs the base taken in, each with its
    /// line: why their runs are resumed (ticket 0212).
    again: &'a BTreeMap<String, String>,
}

impl Starter<'_> {
    /// Starts `item`: its idle run resumed (that of the start `turn`, when
    /// it is that run's turn to land), or its worktree and branch
    /// made and its start journaled.
    fn start(
        &self,
        item: &str,
        turn: Option<&str>,
        speculative: bool,
        scored: &[ScoredAgainst],
    ) -> Result<Started, String> {
        let events = self.store.events()?;
        let open = open_starts(&events);
        if let Some(start) = open
            .iter()
            .filter(|s| start_item(s).map(String::as_str) == Some(item))
            .find(|s| turn.is_none_or(|turn| s.id == turn))
        {
            let ended = match self.again.get(&start.id) {
                Some(line) => Some(format!("{line}; `shuyi-crew land {item}` takes it in")),
                None => last_end(&events, start),
            };
            return self
                .row_of(start, speculative, ended)
                .map(|row| Started::Resume(Box::new(row)));
        }
        let given = course::now(&events).and_then(|c| c.branch_of(item).cloned());
        let how = self.how(item, given.as_ref())?;
        let launch = harness::launch(
            self.matrix,
            self.harness,
            item,
            &how.model,
            &how.effort,
            how.agents,
            Role::Worker,
        )?;
        // A chat works in the folder the app makes for it (ticket 0097).
        let chats = self.chat.is_none() && course::now(&events).is_some_and(|c| c.chats);
        let with = StartWith {
            session: self.chat.map(str::to_owned),
            launch: Some((self.harness.to_owned(), launch.effort.to_owned())),
            model: Some(launch.model.clone()),
            agents: Some(launch.slots),
            scored_against: scored.to_vec(),
            ..StartWith::default()
        };
        let (worktree, branch, writer) = if chats {
            let branch = crate::adopt::awaited(item);
            let writer = Writer {
                branch: Some(branch.clone()),
                ..Writer::here(self.root)
            };
            (String::new(), branch, writer)
        } else {
            let path = if self.chat.is_some() {
                chats_worktree_path(self.root, item)?
            } else {
                worktree_path(self.root, item)?
            };
            let branch = &how.branch;
            let made = worktree_at(self.root, self.config, item, &path, branch, given.is_some())?;
            let writer = Writer::here(Path::new(&made));
            (git::toplevel(Path::new(&made))?, how.branch.clone(), writer)
        };
        let (start, _) = self
            .store
            .lock()?
            .start_with(item, worktree.clone(), &with, &writer)?;
        Ok(Started::New(Box::new(row(
            self,
            &start,
            &worktree,
            (&branch, &how),
            speculative,
            &launch,
            None,
        )?)))
    }

    /// What `item` would be launched with.
    fn launch_of(&self, item: &str, events: &[Event]) -> Result<harness::Launch, String> {
        let given = course::now(events).and_then(|c| c.branch_of(item).cloned());
        let how = self.how(item, given.as_ref())?;
        harness::launch(
            self.matrix,
            self.harness,
            item,
            &how.model,
            &how.effort,
            how.agents,
            Role::Worker,
        )
    }

    /// The launch of `start`'s run, in its worktree and branch.
    fn row_of(
        &self,
        start: &Event,
        speculative: bool,
        ended: Option<String>,
    ) -> Result<LaunchRow, String> {
        let Kind::Start { item, worktree, .. } = &start.kind else {
            return Err("not a start".to_owned());
        };
        let branch = start.branch.clone().unwrap_or_default();
        let given = course::now(&self.store.events()?)
            .and_then(|c| c.branch_of(item).cloned())
            .filter(|g| g.branch == branch || crate::adopt::awaits(&branch));
        let how = self.how(item, given.as_ref())?;
        let launch = harness::launch(
            self.matrix,
            self.harness,
            item,
            &how.model,
            &how.effort,
            how.agents,
            Role::Worker,
        )?;
        row(
            self,
            start,
            worktree,
            (&branch, &how),
            speculative,
            &launch,
            ended,
        )
    }

    /// How `item` starts, as the project's `graph` says, on the branch
    /// `given` as it joined the course, if one was (ticket 0120).
    fn how(&self, item: &str, given: Option<&GivenBranch>) -> Result<How, String> {
        let entry = self
            .listing
            .and_then(|l| l.items.iter().find(|i| i.id == item))
            .ok_or_else(|| {
                format!(
                    "the project's `graph` command lists no `{item}`: `step` starts an item by \
                     its `model` and `effort` there (docs/shuyi-crew-ron.md)"
                )
            })?;
        let (Some(model), Some(effort)) = (entry.model.clone(), entry.effort.clone()) else {
            return Err(format!(
                "the project's `graph` gives `{item}` no `model` and `effort`: `step` launches no \
                 worker without them, nor guesses them (docs/shuyi-crew-ron.md)"
            ));
        };
        let branch = match given {
            Some(g) => g.branch.clone(),
            None => entry
                .branch
                .clone()
                .unwrap_or_else(|| format!("crew/{item}")),
        };
        Ok(How {
            branch,
            given: given.map(|g| conduct::Given { pr: g.pr }),
            model,
            effort,
            agents: entry.agents,
        })
    }
}

/// The folder of `item`'s worktree in the checkout of `root`.
pub fn worktree_path(root: &Path, item: &str) -> Result<PathBuf, String> {
    Ok(PathBuf::from(git::toplevel(root)?)
        .join(WORKTREES)
        .join(item))
}

/// `item`'s worktree on `branch`, made from the `main` it lands on unless
/// the branch is there already; one made before on that branch is taken
/// as it is. A `given` branch (ticket 0120) is never made from `main`: it
/// is this clone's, or else `origin`'s, checked out tracking it.
pub fn worktree(
    root: &Path,
    config: &Config,
    item: &str,
    branch: &str,
    given: bool,
) -> Result<String, String> {
    worktree_at(
        root,
        config,
        item,
        &worktree_path(root, item)?,
        branch,
        given,
    )
}

/// The folder of `item`'s worktree for a chat that takes it itself (ticket
/// 0238): beside those the app makes, under the clone's own checkout, as
/// the harness lets a session in a worktree switch only to one of those.
fn chats_worktree_path(root: &Path, item: &str) -> Result<PathBuf, String> {
    let common = git::common_dir(root)?;
    let checkout = match common.parent() {
        Some(parent) if common.ends_with(".git") => parent.to_path_buf(),
        _ => PathBuf::from(git::toplevel(root)?),
    };
    Ok(checkout
        .join(".claude")
        .join("worktrees")
        .join(format!("crew-{item}")))
}

/// [`worktree`], in the folder `path`.
fn worktree_at(
    root: &Path,
    config: &Config,
    item: &str,
    path: &Path,
    branch: &str,
    given: bool,
) -> Result<String, String> {
    let folder = path.parent().unwrap_or(root).to_path_buf();
    fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    // The folder ignores itself, so the checkout's `git status` stays
    // clean without a change to its `.gitignore`.
    let ignore = folder.join(".gitignore");
    if !ignore.exists() {
        fs::write(&ignore, "*\n").map_err(|e| format!("{}: {e}", ignore.display()))?;
    }
    let text = path.to_string_lossy().replace('\\', "/");
    if path.exists() {
        let on = git::current_branch(path).ok().flatten();
        let top = git::toplevel(path).ok().map(|t| t.replace('\\', "/"));
        if on.as_deref() == Some(branch) && top.as_deref() == Some(text.as_str()) {
            return Ok(text);
        }
        return Err(format!(
            "`{text}` is there and isn't a worktree on `{branch}`: nothing made; remove it, \
             or finish what is in it"
        ));
    }
    let remote = format!("{}/{branch}", crate::refs::REMOTE);
    let out = if git::has_branch(root, branch)? {
        git::run(root, &["worktree", "add", "--quiet", &text, branch])?
    } else if !given {
        let base = report::target(config);
        git::run(
            root,
            &["worktree", "add", "--quiet", "-b", branch, &text, &base],
        )?
    } else if git::has_ref(root, &format!("refs/remotes/{remote}"))? {
        git::run(
            root,
            &[
                "worktree", "add", "--quiet", "--track", "-b", branch, &text, &remote,
            ],
        )?
    } else {
        return Err(format!(
            "the branch `{branch}` given for {item} is neither this clone's nor `{remote}`: \
             nothing made; fetch it, or name the branch that carries {item}"
        ));
    };
    if !out.status.success() {
        let why = git::reason(&out);
        let hint = if given {
            "; a branch checked out in another checkout (the conductor's own, say) can't have a \
             second worktree: switch that checkout off it (`git switch --detach`), then try again"
        } else {
            ""
        };
        return Err(format!(
            "`git worktree add` for `{branch}` failed: {why}{hint}"
        ));
    }
    Ok(text)
}

/// How an item starts.
struct How {
    branch: String,
    /// The branch was given as the item joined the course, with its pull
    /// request, if it has one.
    given: Option<conduct::Given>,
    model: String,
    effort: String,
    agents: Option<u32>,
}

/// The launch row of `start`.
fn row(
    starter: &Starter<'_>,
    start: &Event,
    worktree: &str,
    (branch, how): (&str, &How),
    speculative: bool,
    launch: &harness::Launch,
    ended: Option<String>,
) -> Result<LaunchRow, String> {
    let item = start_item(start).map_or("", String::as_str);
    let scored_against = match &start.kind {
        Kind::Start { scored_against, .. } => scored_against.as_slice(),
        _ => &[],
    };
    let store = starter.store;
    // Not known until its chat says so (ticket 0097): its `journal start`
    // writes them in.
    let awaits = crate::adopt::awaits(branch);
    let report = if awaits {
        crate::adopt::REPORT.to_owned()
    } else {
        let report = store.report_file(branch);
        // Its folder, so the worker only writes the file (ticket 0137).
        if let Some(folder) = report.parent() {
            fs::create_dir_all(folder).map_err(|e| format!("{}: {e}", folder.display()))?;
        }
        report.to_string_lossy().replace('\\', "/")
    };
    let pull_request = starter.config.land.to == Target::PullRequest;
    let mut text = worker_brief(
        Place {
            item,
            start: &start.id,
            worktree: if awaits {
                crate::adopt::FOLDER
            } else {
                worktree
            },
            branch: if awaits { crate::adopt::BRANCH } else { branch },
            report: &report,
            scored_against,
            main: &report::target(starter.config),
            ended: ended.as_deref(),
            given: how.given,
            pull_request,
            side_by_side: starter.config.land.side_by_side(),
            merges: starter.config.land.merge.is_some(),
        },
        launch,
    );
    if course::now(&store.events()?).is_some_and(|c| c.chats) {
        text.push('\n');
        text.push_str(&conduct::next_line(item, pull_request));
    }
    // The brief in a file of the store, named by its start, so the launch
    // the conductor writes out is a few lines (ticket 0102).
    let folder = store.dir().join("briefs");
    fs::create_dir_all(&folder).map_err(|e| format!("{}: {e}", folder.display()))?;
    let path = folder.join(format!("{}.md", start.id));
    fs::write(&path, text + "\n").map_err(|e| format!("{}: {e}", path.display()))?;
    let brief = path.to_string_lossy().replace('\\', "/");
    let prompt = if awaits {
        conduct::chat_prompt(item)
    } else {
        worker_prompt(item, &brief)
    };
    Ok(LaunchRow {
        item: item.to_owned(),
        start: start.id.clone(),
        branch: branch.to_owned(),
        worktree: worktree.to_owned(),
        // A run resumed or unlaunched is speculative as its start says.
        speculative: speculative || !scored_against.is_empty(),
        harness: launch.harness.clone(),
        model: launch.model.clone(),
        model_word: launch.model_word.clone(),
        effort: launch.effort,
        slots: launch.slots,
        prompt,
        brief,
        chat: awaits.then(|| Chat::of(item, &how.branch, &start.id)),
        ended,
        before: None,
        passed_over: None,
        note: launch.note.clone(),
    })
}

/// How `start`'s last session ended, `E<n> <outcome>: <why>`.
fn last_end(events: &[Event], start: &Event) -> Option<String> {
    events.iter().rev().find_map(|e| match &e.kind {
        Kind::Finish {
            outcome,
            start: Some(s),
            why,
            ..
        } if *s == start.id => Some(match why {
            Some(why) => format!("{} {outcome}: {why}", e.id),
            None => format!("{} {outcome}", e.id),
        }),
        _ => None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The step's prose (ticket 0122) says every row the conductor acts
    /// on: a start to ask the user about and a detached landing too, never
    /// "nothing new" with either waiting.
    #[test]
    fn the_prose_names_an_ask_and_a_detached_landing() {
        let answer = StepV1 {
            schema: SCHEMA,
            ask: vec![Ask {
                item: "0007".to_owned(),
                start: "E3".to_owned(),
                branch: "t0007-x".to_owned(),
                worktree: "D:/r/.worktrees/0007".to_owned(),
                why: "ask the user whether its worker still runs".to_owned(),
            }],
            detached: vec![Detached {
                item: "0008".to_owned(),
                call: "land".to_owned(),
                start: "E4".to_owned(),
                log: "D:/r/log".to_owned(),
                state: "gone",
                code: None,
                next: "retry it".to_owned(),
            }],
            ..StepV1::default()
        };
        let said = prose(&answer, "D:/r/.git/shuyi-crew/steps/E4-1.json");
        assert!(
            said.contains("ask about 0007: ask the user whether its worker still runs"),
            "{said}"
        );
        assert!(
            said.contains("detached land of 0008, gone: retry it"),
            "{said}"
        );
        assert!(!said.contains("nothing new"), "{said}");
    }

    /// Demo 2's step (ticket 0097), three kept and two unlaunched, was past
    /// the bound: five rows in folders as deep as a real course's fit.
    #[test]
    fn five_rows_of_a_course_of_chats_fit_in_the_bound() {
        let root = "D:/crew/.claude/worktrees/studio-as-mod-4058e4";
        let row = |item: &str| {
            let brief = format!("{root}/.git/shuyi-crew/briefs/E1234.md");
            let worktree = format!("{root}/.worktrees/{item}");
            LaunchRow {
                item: item.to_owned(),
                start: "E1234".to_owned(),
                branch: format!("t{item}-x"),
                speculative: false,
                harness: "claude-code".to_owned(),
                model: "claude-opus-5-6".to_owned(),
                model_word: "opus-5.6".to_owned(),
                effort: "low",
                slots: 1,
                prompt: shuyi_crew::conduct::chat_prompt(item),
                brief,
                chat: Some(Chat::of(
                    item,
                    &format!("t{item}-a-ticket-with-a-long-name"),
                    "E4065",
                )),
                ended: None,
                passed_over: None,
                before: Some(before_line(item, &worktree)),
                note: None,
                worktree,
            }
        };
        let kept = |item: &str| Kept {
            item: item.to_owned(),
            worktree: format!("{root}/.worktrees/{item}"),
            branch: None,
            why: format!("{RUNS_IN_IT}84224 runs in it"),
        };
        // A wave of five launches is there whole too.
        let wave = StepV1 {
            launches: ["0101", "0102", "0103", "0104", "0105"].map(row).to_vec(),
            ..StepV1::default()
        };
        let said = prose(&wave, &format!("{root}/.git/shuyi-crew/steps/E1234-1.json"));
        assert!(said.len() <= crate::prose::PROSE_BYTES, "{}", said.len());
        assert_eq!(said.matches("launch 010").count(), 5, "{said}");
        let answer = StepV1 {
            unlaunched: vec![row("0101"), row("0102")],
            kept: vec![kept("0103"), kept("0104"), kept("0105")],
            ..StepV1::default()
        };
        let said = prose(
            &answer,
            &format!("{root}/.git/shuyi-crew/steps/E1234-1.json"),
        );
        assert!(said.len() <= crate::prose::PROSE_BYTES, "{}", said.len());
        for item in ["0101", "0102"] {
            assert!(said.contains(&format!("unlaunched {item}: ")), "{said}");
        }
        assert!(said.contains("the worktrees of 0103, 0104, 0105"), "{said}");
        assert_eq!(said.matches("no handle for it").count(), 1, "{said}");
    }

    fn sessions(words: &[&str]) -> Result<Sessions, String> {
        match parse(words) {
            Some(Ok(Parsed::Sessions(args))) => Ok(args),
            Some(Ok(Parsed::Step(_))) | None => Err("not journal sessions".to_owned()),
            Some(Err(e)) => Err(e),
        }
    }

    #[test]
    fn usage_numbers_follow_their_handle() {
        let args = sessions(&[
            "journal",
            "sessions",
            "--handle",
            "0001=a1",
            "--usage",
            "a0",
            "--tokens",
            "12",
            "--wall-ms",
            "9",
            "--usage",
            "a1",
            "--tool-calls",
            "3",
        ])
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(args.handles, [("0001".to_owned(), "a1".to_owned())]);
        assert_eq!(
            args.usage,
            [
                Given {
                    session: "a0".to_owned(),
                    tokens: Some(12),
                    tool_calls: None,
                    wall_ms: Some(9),
                },
                Given {
                    session: "a1".to_owned(),
                    tokens: None,
                    tool_calls: Some(3),
                    wall_ms: None,
                },
            ]
        );
        for bad in [
            &["journal", "sessions"][..],
            &["journal", "sessions", "--tokens", "1"],
            &["journal", "sessions", "--usage", "a", "--tokens", "x"],
            &[
                "journal", "sessions", "--usage", "a", "--tokens", "1", "--tokens", "2",
            ],
            &["journal", "sessions", "--handle", "0001"],
            &["journal", "sessions", "--handle", "0001=a b"],
            &["journal", "sessions", "--handle", "0001=a", "--agents", "2"],
        ] {
            assert!(sessions(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_step_takes_its_harness_and_a_count_alone() {
        assert_eq!(
            parse(&["step", "--harness", "claude-code", "--agents", "2"]),
            Some(Ok(Parsed::Step(Args {
                harness: Some("claude-code".to_owned()),
                agents: Some(2),
                ..Args::default()
            })))
        );
        for bad in [
            &["step", "--harness"][..],
            &["step", "--harness", "claude-code", "--handle", "0001=a"],
            &["step", "--harness", "claude-code", "--agents", "0"],
            &["step", "--harness", "claude-code", "--json"],
        ] {
            assert!(matches!(parse(bad), Some(Err(_))), "{bad:?}");
        }
        // The course's harness, then (ticket 0134).
        assert_eq!(parse(&["step"]), Some(Ok(Parsed::Step(Args::default()))));
        assert!(parse(&["plan"]).is_none());
        assert!(parse(&["journal", "start", "0001"]).is_none());
    }

    /// Ticket 0136: what is owed takes the room the other lines leave; past
    /// it, one line counts it, and says how much of it is due.
    #[test]
    fn what_is_owed_shares_the_proses_bound_and_is_counted_past_it() {
        let owed = |n: usize| StepV1 {
            schema: SCHEMA,
            owed: (0..n)
                .map(|i| shuyi_crew_plan::OwedRow {
                    id: format!("E{}", i + 1),
                    what: "x".repeat(270),
                    to: "user".to_owned(),
                    due: "after-compaction".to_owned(),
                    is_due: i == 0,
                })
                .collect(),
            ..StepV1::default()
        };
        let rows = "/tmp/project/.git/shuyi-crew/steps/E4-1.json";
        let few = prose(&owed(2), rows);
        assert_eq!(few.matches("owe --kept E").count(), 2, "{few}");
        for n in 3..8 {
            let said = prose(&owed(n), rows);
            assert!(said.len() <= crate::prose::limit(), "{n}: {}", said.len());
        }
        let many = prose(&owed(7), rows);
        assert!(
            many.contains("7 promises are open, 1 of them due"),
            "{many}"
        );
    }
}
