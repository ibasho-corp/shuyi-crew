//! The conductor's `Stop` hook (ticket 3732), `shuyi-crew hook <harness>
//! Stop`'s case (ticket 0044; `shuyi-crew stop-hook` is its old name),
//! which Shuyi Studio's plugin registers on the harness (never a project's
//! tracked settings, ADR-0210). `hook` reads its JSON (Claude Code's and
//! Codex's shape: `session_id`, `cwd`, `stop_hook_active`) and finds the
//! root.
//!
//! Where the harness wakes the session when a background command exits
//! (its matrix row `NotifiesOnBackgroundExit` is `Known`: Claude Code),
//! it continues no turn (ticket 0098): the conductor runs `watch
//! --until-event` in the background and ends each turn, the watcher's exit
//! starts the next, and the user's messages fit in between. A `finish`
//! that frees a slot is an event the watcher ends on, so the item `plan`
//! then admits starts at that wake. Elsewhere, so a harness with no wake
//! still runs the loop, this continues the conductor's turn with its next
//! action only when there is one:
//!
//! - `plan` admits an item into a free slot now (ready items a full cap
//!   holds are no reason: the turn ends, and the harness's notification of
//!   a worker's end resumes the conductor);
//! - or the journal has an event that holds something for the conductor
//!   after its last handled one (the `--after E<n>` it gave `watch
//!   --until-event`): the watcher's own question, so a turn goes on for
//!   nothing the watcher passes over (ticket 0263).
//!
//! A user's interrupt runs no `Stop` hook, and `stop_hook_active` says only
//! that a stop hook already continued the turn, so the hook keeps, in the
//! store, every reason it continued for since it last ran without
//! `stop_hook_active` (which clears them), and with it set continues only
//! for a reason not among them: a reason the conductor doesn't act on then
//! ends the turn instead of looping, and two can't take turns. The
//! harness's own cap on continuations is a backstop, not the guard.
//!
//! One turn it does continue there (ticket 0097): a worker in a chat of its
//! own, waiting on the user's answer, that ends a turn on anything but its
//! waiting line ([`waiting_line`]). The app quotes a chat's last message in
//! the conductor's, which holds no more of a question than its card.
//!
//! It acts only on the chat of the conductor that set the course (its
//! worktree), and only while a course is set. It fails open (`AGENTS.md`
//! rule 6): without a `shuyi-crew.ron` it prints nothing, and on an error
//! `hook` says its failure line once a session; either way it exits 0,
//! and the turn ends.

use std::path::Path;

use serde::{Deserialize, Serialize};
use shuyi_crew::conduct::{QUESTION_CARD, WAITING_LINE};
use shuyi_crew::harness::{self, Row};

use crate::config;
use crate::course;
use crate::git;
use crate::plan;
use crate::store::{self, Event, Kind, Store};
use crate::watch::question::{self, Asking};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew stop-hook             the old name of `hook claude-code Stop`,
                                  kept until the mod's hooks file names
                                  the new one
";

/// Whether the harness `name` wakes its session when a background command
/// exits: its matrix's `NotifiesOnBackgroundExit` row is `Known` (ticket
/// 0098). There the hook holds no turn; the conductor's watcher, running
/// in the background, wakes it.
pub fn wakes_on_background_exit(name: &str) -> Result<bool, String> {
    Ok(harness::load()?
        .harness(name)?
        .has(Row::NotifiesOnBackgroundExit))
}

/// One reason to continue the turn: its key in the record, and the next
/// action it gives the conductor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    /// `event:E<n>` or `item:<id>`.
    pub key: String,
    /// What the conductor does next.
    pub action: String,
}

/// The reasons the hook continued for, as the store keeps them.
#[derive(Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
struct Record {
    session: String,
    continued: Vec<String>,
}

/// The next action to continue with, if any, for the conductor's chat in
/// the worktree `root`, the hook's `session_id` and `stop_hook_active`.
/// `shuyi-crew hook`'s `Stop` case (ticket 0044) found the root, read the
/// input and answers in the harness's JSON; an error is its failure line.
pub fn answer_in(
    root: &Path,
    session_id: &str,
    stop_hook_active: bool,
) -> Result<Option<String>, String> {
    let root = root.to_path_buf();
    let Some(config) = config::load(&root)? else {
        return Ok(None);
    };
    shuyi_crew::deadline::set(config.deadlines.get());
    let store = Store::open(&root)?;
    let events = store.events()?;
    let Some(now) = course::now(&events) else {
        return Ok(None);
    };
    if let Some(conductor) = &now.worktree
        && !same_path(&git::toplevel(&root)?, conductor)
    {
        return Ok(None);
    }
    let after = store
        .last_handled()
        .or_else(|| number(&now.id))
        .unwrap_or(0);
    let mut reasons = unhandled(&events, &Asking::of(&root, &config, &store, after));
    let planned = plan::wave(&root, &config, None, None, None)?;
    reasons.extend(admitted(&planned.plan));
    let record: Record = serde_json::from_str(&store.stop_hook_record()).unwrap_or_default();
    let had = if record.session == session_id {
        record.continued
    } else {
        Vec::new()
    };
    let (pick, continued) = decide(&reasons, stop_hook_active, had);
    let record = Record {
        session: session_id.to_owned(),
        continued,
    };
    let text = serde_json::to_string(&record).map_err(|e| e.to_string())?;
    store.set_stop_hook_record(&text)?;
    Ok(pick.map(|i| reasons[i].action.clone()))
}

/// What a worker's chat in the worktree `root` is told when it ends a turn
/// on `said` while its question waits (ticket 0097): to end on
/// [`WAITING_LINE`] alone, whatever opened the turn. `None` for one that
/// did, for a run with no open question, and for one no conductor started
/// as a chat: nobody else's chat quotes it.
pub fn waiting_line(root: &Path, said: Option<&str>) -> Result<Option<String>, String> {
    let Some(said) = said else {
        return Ok(None);
    };
    let events = Store::open(root)?.events()?;
    let waits = store::open_starts(&events).into_iter().any(|start| {
        made_in(start, root)
            && crate::now::in_a_chat(&events, start)
            && store::asking(&events, start)
    });
    if !waits {
        return Ok(None);
    }
    Ok((said.trim() != WAITING_LINE).then(|| {
        format!(
            "Your question to the user is still open, and the app quotes your last message in \
             your conductor's chat, which must hold no more of it than its card. What you wrote stays \
             here for the user. Show the question's card (`{QUESTION_CARD}`) again if this turn \
             didn't, so it is the last thing they see, then end this turn now on this line alone, with nothing before or after it: \
             {WAITING_LINE}"
        )
    }))
}

/// Which of `reasons` to continue for, and the reasons continued for now:
/// without `active` (a turn that ended on its own), the record is cleared
/// and the first reason taken; with it, the first reason not in `had`, or
/// none, which ends the turn.
pub fn decide(reasons: &[Reason], active: bool, had: Vec<String>) -> (Option<usize>, Vec<String>) {
    let mut continued = if active { had } else { Vec::new() };
    let pick = reasons.iter().position(|r| !continued.contains(&r.key));
    if let Some(i) = pick {
        continued.push(reasons[i].key.clone());
    }
    (pick, continued)
}

/// The events since the last handled one that hold something for the
/// conductor, as the watcher asks it ([`question`]), each a reason, oldest
/// first.
fn unhandled(events: &[Event], asking: &Asking) -> Vec<Reason> {
    question::ask(events, asking, None)
        .wakes
        .into_iter()
        // What is owed holds no turn: the user may have just dropped it in
        // the chat (ticket 0136).
        .filter(|e| !matches!(e.kind, Kind::Compacted { .. }))
        .map(|e| {
            let kind = serde_json::to_value(&e.kind)
                .ok()
                .and_then(|v| v["kind"].as_str().map(str::to_owned))
                .unwrap_or_default();
            Reason {
                key: format!("event:{}", e.id),
                action: format!(
                    "journal event {} ({kind}) isn't handled yet: act on it as the conduct skill's references/journal-events.md says, then go on with the loop (`shuyi-crew watch --now --after {}` records it handled and says what came since)",
                    e.id, e.id
                ),
            }
        })
        .collect()
}

/// The items `plan` admits into a free slot now, each a reason.
fn admitted(plan: &shuyi_crew_plan::Plan) -> Vec<Reason> {
    plan.run
        .iter()
        .chain(&plan.speculative)
        .map(|id| Reason {
            key: format!("item:{id}"),
            action: format!(
                "`shuyi-crew plan` admits {id} into a free slot now: start it (the conduct skill's step 3), and go on with the loop"
            ),
        })
        .collect()
}

/// `E<n>`'s number.
fn number(id: &str) -> Option<u64> {
    id.strip_prefix('E')?.parse().ok()
}

/// Whether `start`'s run is worked in the worktree `root`.
pub fn made_in(start: &Event, root: &Path) -> bool {
    matches!(&start.kind, Kind::Start { worktree, .. }
        if same_path(worktree, &root.to_string_lossy()))
}

/// Whether two paths git printed name one folder: `\\` and `/` alike,
/// and, on Windows, whose file names ignore case, any case alike.
fn same_path(a: &str, b: &str) -> bool {
    let norm = |p: &str| {
        let p = p.replace('\\', "/").trim_end_matches('/').to_owned();
        if cfg!(windows) {
            p.to_ascii_lowercase()
        } else {
            p
        }
    };
    norm(a) == norm(b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reason(key: &str) -> Reason {
        Reason {
            key: key.to_owned(),
            action: format!("do {key}"),
        }
    }

    #[test]
    fn one_unhandled_reason_continues_the_turn_once() {
        let reasons = [reason("event:E5")];
        let (pick, had) = decide(&reasons, false, Vec::new());
        assert_eq!(pick, Some(0));
        let (pick, had) = decide(&reasons, true, had);
        assert_eq!(pick, None, "it continued for it already: the turn ends");
        assert_eq!(had, vec!["event:E5".to_owned()]);
    }

    #[test]
    fn two_reasons_continue_once_each_then_the_turn_ends() {
        let reasons = [reason("event:E5"), reason("event:E6")];
        let (a, had) = decide(&reasons, false, Vec::new());
        let (b, had) = decide(&reasons, true, had);
        let (c, _) = decide(&reasons, true, had);
        assert_eq!((a, b, c), (Some(0), Some(1), None));
    }

    #[test]
    fn a_turn_that_ended_on_its_own_clears_the_record() {
        let reasons = [reason("event:E5")];
        let (pick, had) = decide(&reasons, false, vec!["event:E5".to_owned()]);
        assert_eq!(pick, Some(0));
        assert_eq!(had, vec!["event:E5".to_owned()]);
    }

    #[test]
    fn no_reason_lets_the_turn_end() {
        assert_eq!(decide(&[], false, Vec::new()), (None, Vec::new()));
    }

    #[test]
    fn only_a_harness_that_wakes_on_a_background_exit_holds_no_turn() {
        assert_eq!(wakes_on_background_exit("claude-code"), Ok(true));
        for name in ["codex", "grok-build", "cursor", "bare-mcp"] {
            assert_eq!(wakes_on_background_exit(name), Ok(false), "{name}");
        }
    }

    #[test]
    fn paths_git_prints_are_compared_as_folders() {
        assert!(same_path("D:/crew/a", "D:\\crew\\a/"));
        assert_eq!(same_path("D:/crew/a", "d:/crew/a"), cfg!(windows));
        assert!(!same_path("D:/crew/a", "D:/crew/b"));
    }
}
