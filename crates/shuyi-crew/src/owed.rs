//! What the conductor owes (ticket 0136, `docs/live-state.md`): a promise
//! made for later is an `owed` line of the journal, never a note in a chat
//! or in an agent's memory, which a compaction loses.
//!
//! A line is open until an `owed-kept` or an `owed-dropped` names it.
//! Whether an open one is due is computed from the journal each time, by
//! [`rows`]: nothing has to remember it.

use std::fmt::Write as _;
use std::path::Path;

use shuyi_crew::secret;
use shuyi_crew_plan::{OwedRow, Plan};

use crate::store::{Event, Kind, Store, Writer, open_starts, start_item};

/// The most bytes of what is owed.
pub const WHAT_BYTES: usize = 300;

/// The most bytes the compaction hook adds of the owed lines.
pub const HOOK_BYTES: usize = 2048;

/// The moments a line may be due at, as a refusal names them.
const DUES: &str = "`after-compaction`, `after:<item>`, `course-end` or `next-message`";

/// `journal owe`'s arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Owe {
    /// Something is owed.
    New {
        /// What, in a sentence.
        what: String,
        /// `user`, or an item's id for its worker.
        to: String,
        /// When: one of the set [`DUES`] names.
        due: String,
    },
    /// It was done.
    Kept(String),
    /// The user no longer wants it, and why.
    Dropped(String, String),
}

/// Reads `journal owe`'s flags.
pub fn parse(mut flags: &[&str]) -> Result<Owe, String> {
    let event = |id: &str| {
        id.strip_prefix('E')
            .and_then(|n| n.parse::<u64>().ok())
            .filter(|&n| n > 0)
            .map(|n| format!("E{n}"))
            .ok_or_else(|| format!("`journal owe` closes an `owed` line, E<n>, not `{id}`"))
    };
    match flags {
        ["--kept", id] => return event(id).map(Owe::Kept),
        ["--dropped", id, "--why", why] if !why.trim().is_empty() => {
            return event(id).map(|id| Owe::Dropped(id, (*why).to_owned()));
        }
        ["--dropped", ..] => {
            return Err(
                "`journal owe --dropped E<n>` needs `--why <text>`: what the user said, as only \
                 they drop what they are owed"
                    .to_owned(),
            );
        }
        _ => {}
    }
    let (mut what, mut to, mut due) = (None, None, None);
    while let [flag, value, rest @ ..] = flags {
        let slot = match *flag {
            "--what" => &mut what,
            "--to" => &mut to,
            "--due" => &mut due,
            _ => break,
        };
        if slot.replace((*value).to_owned()).is_some() {
            return Err(format!("`{flag}` is given twice"));
        }
        flags = rest;
    }
    match (flags, what, to, due) {
        ([], Some(what), Some(to), Some(due)) => {
            checked_what(&what)?;
            checked_due(&due)?;
            Ok(Owe::New { what, to, due })
        }
        _ => Err(format!(
            "`journal owe` takes `--what <text> --to <user or an item> --due <when>`, <when> \
             one of {DUES}; or `--kept E<n>`; or `--dropped E<n> --why <text>`"
        )),
    }
}

/// Refuses a `what` that is empty, over [`WHAT_BYTES`] or several lines.
fn checked_what(what: &str) -> Result<(), String> {
    if what.trim().is_empty() {
        return Err(format!(
            "`--what` is empty: say in a sentence what is owed, due at one of {DUES}"
        ));
    }
    if what.len() > WHAT_BYTES || what.contains(['\n', '\r']) {
        return Err(format!(
            "`--what` is one line of at most {WHAT_BYTES} bytes; this one is {}: say it \
             shorter, nothing is cut",
            what.len()
        ));
    }
    Ok(())
}

/// Refuses a `due` outside the set.
fn checked_due(due: &str) -> Result<(), String> {
    let known = matches!(due, "after-compaction" | "course-end" | "next-message")
        || due.strip_prefix("after:").is_some_and(|i| !i.is_empty());
    if known {
        Ok(())
    } else {
        Err(format!("`--due` is one of {DUES}, not `{due}`"))
    }
}

impl Owe {
    /// Refuses a credential in its text, before anything is written.
    pub fn no_credential(&self) -> Result<(), String> {
        match self {
            Owe::New { what, .. } => secret::refuse("`--what`", what),
            Owe::Dropped(_, why) => secret::refuse("`--why`", why),
            Owe::Kept(_) => Ok(()),
        }
    }
}

/// Journals `owe` in the project `root`.
pub fn journal(root: &Path, store: &Store, owe: Owe) -> Result<Event, String> {
    let lock = store.lock()?;
    let writer = Writer::here(root);
    let events = lock.events()?;
    let kind = match owe {
        Owe::New { what, to, due } => {
            if to != "user" && !known(&events, &to) {
                return Err(crate::refusal::text(&format!(
                    "`--to` is `user`, or an item of the journal or the course: `{to}` is \
                     neither"
                )));
            }
            if let Some(item) = due.strip_prefix("after:")
                && !known(&events, item)
            {
                return Err(crate::refusal::text(&format!(
                    "`--due {due}`: no item `{item}` is in the journal or the course. A due is \
                     one of {DUES}"
                )));
            }
            if due == "after-compaction" && writer.read_branch()?.is_none() {
                return Err(crate::refusal::text(
                    "HEAD is detached: a compaction is known by its checkout's branch, so \
                     nothing here could come due after one",
                ));
            }
            Kind::Owed { what, to, due }
        }
        Owe::Kept(owed) => {
            is_open(&events, &owed)?;
            Kind::OwedKept { owed }
        }
        Owe::Dropped(owed, why) => {
            crate::store::within_why(Some(&why))?;
            is_open(&events, &owed)?;
            Kind::OwedDropped { owed, why }
        }
    };
    lock.append(kind, &writer)
}

/// Refuses to close `id` when it is no open `owed` line, naming those.
fn is_open(events: &[Event], id: &str) -> Result<(), String> {
    let open: Vec<&str> = open(events).map(|(_, e)| e.id.as_str()).collect();
    if open.contains(&id) {
        return Ok(());
    }
    Err(crate::refusal::text(&format!(
        "{id} is no open `owed` line: {}",
        if open.is_empty() {
            "nothing is owed".to_owned()
        } else {
            format!("the open ones are {}", open.join(", "))
        }
    )))
}

/// Whether `item` is one of the course in force or of any event.
fn known(events: &[Event], item: &str) -> bool {
    crate::course::now(events).is_some_and(|c| c.items.iter().any(|i| i == item))
        || events
            .iter()
            .any(|e| serde_json::to_value(&e.kind).is_ok_and(|v| v["item"].as_str() == Some(item)))
}

/// The open `owed` lines, oldest first, each with its place in `events`.
fn open(events: &[Event]) -> impl Iterator<Item = (usize, &Event)> {
    events.iter().enumerate().filter(|(at, e)| {
        matches!(e.kind, Kind::Owed { .. })
            && !events[*at..].iter().any(|c| {
                matches!(&c.kind, Kind::OwedKept { owed } | Kind::OwedDropped { owed, .. }
                    if *owed == e.id)
            })
    })
}

/// The open `owed` lines, the due ones first, else oldest first. `over`:
/// nothing is left to run ([`nothing_left`]), which only a reader that
/// planned knows; another passes `false`, and a `course-end` line is due
/// for it once the course is ended.
pub fn rows(events: &[Event], over: bool) -> Vec<OwedRow> {
    let mut rows: Vec<OwedRow> = open(events)
        .filter_map(|(at, e)| {
            let Kind::Owed { what, to, due } = &e.kind else {
                return None;
            };
            Some(OwedRow {
                id: e.id.clone(),
                what: what.clone(),
                to: to.clone(),
                due: due.clone(),
                is_due: is_due(events, at, due, over),
            })
        })
        .collect();
    rows.sort_by_key(|r| !r.is_due);
    rows
}

/// Whether the line at `at`, due at `due`, has come due.
fn is_due(events: &[Event], at: usize, due: &str, over: bool) -> bool {
    let since = &events[at + 1..];
    match due {
        "next-message" => true,
        "course-end" => over || (at + 1..events.len()).any(|i| ends_a_course(events, i)),
        "after-compaction" => since.iter().any(|e| compacts(e, &events[at])),
        _ => due.strip_prefix("after:").is_some_and(|item| {
            has_landed(&events[..at], item) || since.iter().any(|e| lands(e, item))
        }),
    }
}

/// Whether the event at `at` ended a course: the user's `course --end`, or
/// another course set in its place, whatever its items had come to.
fn ends_a_course(events: &[Event], at: usize) -> bool {
    match events[at].kind {
        Kind::CourseEnded {} => true,
        Kind::Course { .. } => crate::course::now(&events[..at]).is_some(),
        _ => false,
    }
}

/// Whether `event` is a compaction of the checkout `other`, an `owed` line
/// or a start, was written in.
fn compacts(event: &Event, other: &Event) -> bool {
    matches!(&event.kind, Kind::Compacted { worker } if other.branch.as_ref() == Some(worker))
}

/// Whether `event` is `item`'s `finish landed`.
fn lands(event: &Event, item: &str) -> bool {
    matches!(&event.kind, Kind::Finish { item: i, outcome, .. }
        if i == item && outcome == "landed")
}

/// Whether `item` had landed by the end of `events`, and wasn't started
/// again since.
fn has_landed(events: &[Event], item: &str) -> bool {
    events
        .iter()
        .rev()
        .find(|e| lands(e, item) || start_item(e).is_some_and(|i| i == item))
        .is_some_and(|e| lands(e, item))
}

/// Whether `event`, a compaction, made an open line of a conductor's due:
/// the watcher wakes on that one, once, and never on a worker's or a
/// compaction nothing was owed after.
pub fn comes_due_at(events: &[Event], event: &Event) -> bool {
    let Some(at) = events.iter().position(|e| e.id == event.id) else {
        return false;
    };
    // As it was then: a worker that has landed since was one all the same.
    !open_starts(&events[..at])
        .iter()
        .any(|s| compacts(event, s))
        && open(events).any(|(i, owed)| {
            i < at
                && matches!(&owed.kind, Kind::Owed { due, .. } if due == "after-compaction")
                && compacts(event, owed)
                && !events[i..at].iter().any(|e| compacts(e, owed))
        })
}

/// Whether nothing is left to run: the plan starts nothing, no run is open
/// (one that waits for its merge is), and no landed item's follow-ups are
/// still to join the course ([`crate::grown::pending`]).
pub fn nothing_left(root: &Path, plan: &Plan, events: &[Event]) -> bool {
    plan.run.is_empty()
        && plan.speculative.is_empty()
        && open_starts(events).is_empty()
        && crate::grown::pending(root, events).is_empty()
}

/// Whom `row` is owed to, in words.
pub fn whom(row: &OwedRow) -> String {
    if row.to == "user" {
        "the user".to_owned()
    } else {
        format!("{}'s worker", row.to)
    }
}

/// `row` as the step's prose has it.
pub fn line(row: &OwedRow) -> String {
    let when = match (row.is_due, row.due.as_str()) {
        (true, "next-message") => "due in your next message to them",
        (true, _) => "due now",
        (false, _) => "not due yet, but nothing is left to run",
    };
    format!(
        "owed to {}, {when}: {} (then `shuyi-crew journal owe --kept {}`)",
        whom(row),
        row.what,
        row.id
    )
}

/// What the compaction hook adds after the handoff: the open lines written
/// on `branch`, at most [`HOOK_BYTES`]; `None` with none.
pub fn after_compaction(events: &[Event], branch: &str) -> Option<String> {
    let mine: Vec<OwedRow> = rows(events, false)
        .into_iter()
        .filter(|r| {
            events
                .iter()
                .any(|e| e.id == r.id && e.branch.as_deref() == Some(branch))
        })
        .collect();
    if mine.is_empty() {
        return None;
    }
    let mut out = "This chat still owes what follows, from the journal. Do what is due now, then \
                   close it with its command; close one the user no longer wants with \
                   `shuyi-crew journal owe --dropped E<n> --why <what they said>`.\n"
        .to_owned();
    // Room for the last line, which says how many are left out.
    let room = HOOK_BYTES - 80;
    for (n, row) in mine.iter().enumerate() {
        let when = if row.is_due {
            "due now"
        } else {
            row.due.as_str()
        };
        let line = format!(
            "- {when}, to {}: {} (`shuyi-crew journal owe --kept {}`)\n",
            whom(row),
            row.what,
            row.id
        );
        if out.len() + line.len() > room {
            let _ = writeln!(
                out,
                "- and {} more: `shuyi-crew status` shows them",
                mine.len() - n
            );
            break;
        }
        out.push_str(&line);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A journal of `kinds`, each on the branch `main`.
    fn journal(kinds: Vec<Kind>) -> Vec<Event> {
        kinds
            .into_iter()
            .enumerate()
            .map(|(n, kind)| Event {
                v: 1,
                id: format!("E{}", n + 1),
                at: 0,
                branch: Some("main".to_owned()),
                head: None,
                kind,
            })
            .collect()
    }

    fn owed(due: &str) -> Kind {
        Kind::Owed {
            what: "a report".to_owned(),
            to: "user".to_owned(),
            due: due.to_owned(),
        }
    }

    fn compacted(worker: &str) -> Kind {
        Kind::Compacted {
            worker: worker.to_owned(),
        }
    }

    fn finish(item: &str, outcome: &str) -> Kind {
        serde_json::from_value(serde_json::json!({
            "kind": "finish", "item": item, "start": "E1", "outcome": outcome,
        }))
        .unwrap_or_else(|e| panic!("{e}"))
    }

    fn start(item: &str) -> Kind {
        serde_json::from_value(serde_json::json!({
            "kind": "start", "item": item, "worktree": "/w",
        }))
        .unwrap_or_else(|e| panic!("{e}"))
    }

    /// Whether each open line is due.
    fn due(kinds: Vec<Kind>, over: bool) -> Vec<bool> {
        rows(&journal(kinds), over)
            .iter()
            .map(|r| r.is_due)
            .collect()
    }

    #[test]
    fn a_line_is_due_at_its_moment_and_until_it_is_closed() {
        let after = || owed("after-compaction");
        assert_eq!(due(vec![after()], true), [false]);
        assert_eq!(due(vec![compacted("main"), after()], false), [false]);
        assert_eq!(due(vec![after(), compacted("t1")], false), [false]);
        assert_eq!(due(vec![after(), compacted("main")], false), [true]);

        let item = || owed("after:0001");
        assert_eq!(due(vec![item(), finish("0002", "landed")], false), [false]);
        assert_eq!(
            due(vec![item(), finish("0001", "abandoned")], false),
            [false]
        );
        assert_eq!(due(vec![item(), finish("0001", "landed")], false), [true]);
        assert_eq!(due(vec![finish("0001", "landed"), item()], false), [true]);
        assert_eq!(
            due(vec![finish("0001", "landed"), start("0001"), item()], false),
            [false],
            "started again: the promise is about this run"
        );

        assert_eq!(due(vec![owed("course-end")], false), [false]);
        assert_eq!(due(vec![owed("course-end")], true), [true]);
        assert_eq!(
            due(vec![owed("course-end"), Kind::CourseEnded {}], false),
            [true]
        );
        assert_eq!(due(vec![owed("next-message")], false), [true]);

        for closer in [
            Kind::OwedKept {
                owed: "E1".to_owned(),
            },
            Kind::OwedDropped {
                owed: "E1".to_owned(),
                why: "not wanted".to_owned(),
            },
        ] {
            assert_eq!(
                due(vec![after(), compacted("main"), closer], true),
                [false; 0]
            );
        }
    }

    /// A course another replaces is over, whatever its items came to (one
    /// may be parked, never landed), and a new course doesn't take that
    /// back. The first course set after a promise replaces none.
    #[test]
    fn a_course_replaced_is_over_and_its_line_stays_due() {
        let course = |item: &str| -> Kind {
            serde_json::from_value(serde_json::json!({
                "kind": "course", "goal": item, "items": [item], "fill": false,
            }))
            .unwrap_or_else(|e| panic!("{e}"))
        };
        let end = || owed("course-end");
        assert_eq!(due(vec![course("0001"), end()], false), [false]);
        assert_eq!(
            due(vec![course("0001"), end(), course("0002")], false),
            [true],
            "0001 never landed"
        );
        let landed = finish("0001", "landed");
        assert_eq!(
            due(
                vec![course("0001"), end(), landed, course("0002"), start("0002")],
                false
            ),
            [true]
        );
        assert_eq!(due(vec![end(), course("0001")], false), [false]);
    }

    #[test]
    fn the_due_ones_come_first() {
        let events = journal(vec![owed("course-end"), owed("next-message")]);
        let ids: Vec<String> = rows(&events, false).into_iter().map(|r| r.id).collect();
        assert_eq!(ids, ["E2", "E1"]);
    }

    /// The watcher wakes once for a compaction that made a line due, and
    /// for no other: a wake with nothing to say costs the user a message.
    #[test]
    fn only_the_compaction_that_made_a_line_due_wakes() {
        let wakes = |kinds: Vec<Kind>| -> Vec<String> {
            let events = journal(kinds);
            events
                .iter()
                .filter(|e| matches!(e.kind, Kind::Compacted { .. }) && comes_due_at(&events, e))
                .map(|e| e.id.clone())
                .collect()
        };
        let none: [String; 0] = [];
        assert_eq!(wakes(vec![compacted("main")]), none);
        assert_eq!(wakes(vec![owed("course-end"), compacted("main")]), none);
        assert_eq!(
            wakes(vec![
                owed("after-compaction"),
                compacted("main"),
                compacted("main")
            ]),
            ["E2"]
        );
        let kept = Kind::OwedKept {
            owed: "E1".to_owned(),
        };
        assert_eq!(
            wakes(vec![owed("after-compaction"), compacted("main"), kept]),
            none
        );
        assert_eq!(
            wakes(vec![
                start("0001"),
                owed("after-compaction"),
                compacted("main"),
                finish("0001", "landed")
            ]),
            none,
            "nor is it once the worker has landed"
        );
        assert_eq!(
            wakes(vec![
                start("0001"),
                owed("after-compaction"),
                compacted("main")
            ]),
            none,
            "a worker's own compaction is not the conductor's"
        );
    }

    #[test]
    fn the_hooks_text_keeps_to_its_bound_and_counts_the_rest() {
        let long = |n: usize| Kind::Owed {
            what: "é".repeat(n),
            to: "user".to_owned(),
            due: "course-end".to_owned(),
        };
        let events = journal((0..40).map(|_| long(WHAT_BYTES / 2)).collect());
        let text = after_compaction(&events, "main").unwrap_or_default();
        assert!(text.len() <= HOOK_BYTES, "{}", text.len());
        let shown = text.matches("--kept E").count();
        assert!(text.contains(&format!("and {} more", 40 - shown)), "{text}");
        assert_eq!(after_compaction(&events, "t1"), None);
        let few = after_compaction(&journal(vec![long(3)]), "main").unwrap_or_default();
        assert!(!few.contains("more"), "{few}");
    }

    #[test]
    fn parse_refuses_what_is_outside_the_set() {
        let new = |what, due| parse(&["--what", what, "--to", "user", "--due", due]);
        for due in [
            "after-compaction",
            "after:0001",
            "course-end",
            "next-message",
        ] {
            assert!(new("a report", due).is_ok(), "{due}");
        }
        for (what, due) in [
            ("a report", "tomorrow"),
            ("a report", "after:"),
            (" ", "course-end"),
        ] {
            let e = new(what, due).err().unwrap_or_default();
            assert!(e.contains(DUES), "{e}");
        }
        let long = "x".repeat(WHAT_BYTES + 1);
        assert!(new(&long, "course-end").is_err());
        assert!(new("two\nlines", "course-end").is_err());
        assert!(parse(&["--what", "x", "--to", "user"]).is_err());
        assert!(parse(&["--dropped", "E1"]).is_err());
        assert!(parse(&["--dropped", "E1", "--why", " "]).is_err());
        assert!(parse(&["--kept", "R1"]).is_err());
        assert_eq!(parse(&["--kept", "E7"]), Ok(Owe::Kept("E7".to_owned())));
    }
}
