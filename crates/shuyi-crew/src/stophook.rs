//! `shuyi-crew stop-hook`: the conductor's `Stop` hook (ticket 3732),
//! which Shuyi Studio's mod registers on the harness (never a project's
//! tracked settings, ADR-0210). It reads the hook's JSON on its standard
//! input (Claude Code's and Codex's shape: `session_id`, `cwd`,
//! `stop_hook_active`) and continues the conductor's turn with its next
//! action only when there is one:
//!
//! - `plan` admits an item into a free slot now (ready items a full cap
//!   holds are no reason: the turn ends, and the harness's notification of
//!   a worker's end resumes the conductor);
//! - or the journal has an event the conduct skill's table acts on after
//!   the conductor's last handled one (the `--after E<n>` it gave `watch
//!   --until-event`).
//!
//! A user's interrupt runs no `Stop` hook, and `stop_hook_active` says only
//! that a stop hook already continued the turn, so the hook keeps, in the
//! store, every reason it continued for since it last ran without
//! `stop_hook_active` (which clears them), and with it set continues only
//! for a reason not among them: a reason the conductor doesn't act on then
//! ends the turn instead of looping, and two can't take turns. The
//! harness's own cap on continuations is a backstop, not the guard.
//!
//! It acts only on the chat of the conductor that set the course (its
//! worktree), and only while a course is set. It fails open (`AGENTS.md`
//! rule 6): without a `shuyi-crew.ron`, or on any error, it exits 0 and
//! prints nothing, and the turn ends.

use std::io::Read as _;
use std::path::PathBuf;
use std::process::ExitCode;

use serde::{Deserialize, Serialize};

use crate::config;
use crate::course;
use crate::git;
use crate::plan;
use crate::store::{Event, Store};
use crate::watch;

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew stop-hook             the conductor's `Stop` hook, for Shuyi
                                  Studio's mod: reads the hook's JSON on
                                  standard input and continues the turn
                                  only while a course is set and `plan`
                                  admits an item into a free slot or an
                                  event waits unhandled; exit 0 always
";

/// What the hook reads of its input.
#[derive(Debug, Default, Deserialize)]
struct Input {
    #[serde(default)]
    session_id: String,
    #[serde(default)]
    cwd: Option<PathBuf>,
    #[serde(default)]
    stop_hook_active: bool,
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

/// What the hook answers Claude Code and Codex to continue the turn.
#[derive(Serialize)]
struct Block<'a> {
    decision: &'static str,
    reason: &'a str,
}

/// Runs the hook: reads its input, and prints a decision to continue, or
/// nothing. Exit 0 always.
pub fn main() -> ExitCode {
    let mut text = String::new();
    let _ = std::io::stdin().read_to_string(&mut text);
    match answer(&text) {
        Ok(Some(reason)) => {
            let block = Block {
                decision: "block",
                reason: &reason,
            };
            if let Ok(json) = serde_json::to_string(&block) {
                println!("{json}");
            }
        }
        Ok(None) => {}
        Err(e) => eprintln!("shuyi-crew: stop hook: {e}; the turn ends (the hook fails open)"),
    }
    ExitCode::SUCCESS
}

/// The next action to continue with, if any, for the hook's input `text`.
fn answer(text: &str) -> Result<Option<String>, String> {
    let input: Input = if text.trim().is_empty() {
        Input::default()
    } else {
        serde_json::from_str(text).map_err(|e| format!("its input isn't the hook's JSON: {e}"))?
    };
    let root: PathBuf = input
        .cwd
        .clone()
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from("."));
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
    let mut reasons = unhandled(&events, after);
    let planned = plan::wave(&root, &config, None, None)?;
    reasons.extend(admitted(&planned.plan));
    let record: Record = serde_json::from_str(&store.stop_hook_record()).unwrap_or_default();
    let had = if record.session == input.session_id {
        record.continued
    } else {
        Vec::new()
    };
    let (pick, continued) = decide(&reasons, input.stop_hook_active, had);
    let record = Record {
        session: input.session_id,
        continued,
    };
    let text = serde_json::to_string(&record).map_err(|e| e.to_string())?;
    store.set_stop_hook_record(&text)?;
    Ok(pick.map(|i| reasons[i].action.clone()))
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

/// The events after `E<after>` the conduct skill's table acts on, each a
/// reason, oldest first.
fn unhandled(events: &[Event], after: u64) -> Vec<Reason> {
    watch::after(events, after)
        .into_iter()
        .map(|e| {
            let kind = serde_json::to_value(&e.kind)
                .ok()
                .and_then(|v| v["kind"].as_str().map(str::to_owned))
                .unwrap_or_default();
            Reason {
                key: format!("event:{}", e.id),
                action: format!(
                    "journal event {} ({kind}) isn't handled yet: act on it as the conduct skill's references/journal-events.md says, then go on with the loop (`shuyi-crew watch --until-event --after {}` records it handled)",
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
    fn paths_git_prints_are_compared_as_folders() {
        assert!(same_path("D:/crew/a", "D:\\crew\\a/"));
        assert_eq!(same_path("D:/crew/a", "d:/crew/a"), cfg!(windows));
        assert!(!same_path("D:/crew/a", "D:/crew/b"));
    }
}
