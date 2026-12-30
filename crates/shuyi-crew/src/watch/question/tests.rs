//! The question's table (ticket 0263): what ends the watcher, and what it
//! passes over.

use serde_json::{Value, json};

use super::*;
use crate::step::{Ask, Detached, Kept, LaunchRow, NotStarted};

fn event(n: u64, branch: &str, kind: Value) -> Event {
    let mut line = json!({
        "v": crate::store::VERSION, "id": format!("E{n}"), "at": 1000 + n,
        "branch": branch, "head": "h",
    });
    if let (Some(line), Value::Object(kind)) = (line.as_object_mut(), kind) {
        line.extend(kind);
    }
    serde_json::from_value(line).unwrap_or_else(|e| panic!("{e}"))
}

const A: &str = "t0001-a";
const B: &str = "t0002-b";

/// Two runs, each with a worker on it: E1 to E4.
fn runs() -> Vec<Event> {
    let start = |n, branch, item| {
        event(
            n,
            branch,
            json!({"kind": "start", "item": item, "worktree": "w", "session": "s",
                   "harness": "claude-code"}),
        )
    };
    vec![start(1, A, "0001"), start(2, B, "0002")]
}

/// The worker of `item` ended with only the merge to come.
fn hands_back(n: u64, branch: &str, item: &str, start: &str) -> Event {
    event(
        n,
        branch,
        json!({"kind": "finish", "item": item, "outcome": "ended-unfinished", "start": start,
               "waits": "merge"}),
    )
}

/// Both only wait for their merge: E3 and E4.
fn both_wait() -> Vec<Event> {
    let mut events = runs();
    events.push(hands_back(3, A, "0001", "E1"));
    events.push(hands_back(4, B, "0002", "E2"));
    events
}

fn pr(item: &str, branch: &str, verdict: &str, why: &str) -> Value {
    let why = if why.is_empty() {
        String::new()
    } else {
        format!(": {why}")
    };
    json!({"item": item, "branch": branch, "verdict": verdict,
           "line": format!("{item} #1: {verdict}{why}")})
}

fn verdicts(n: u64, prs: &[Value]) -> Event {
    event(
        n,
        "main",
        json!({"kind": "pull-requests", "ended": [], "moved": false, "prs": prs}),
    )
}

fn pair(n: u64, kind: &str, a: &str, b: &str) -> Event {
    let more = if kind == "overlap" {
        json!({"kind": kind, "a": a, "b": b, "resources": ["path:x"], "uncommitted": []})
    } else {
        json!({"kind": kind, "a": a, "b": b, "paths": ["x"], "mechanical": []})
    };
    event(n, "main", more)
}

fn asking(after: u64) -> Asking {
    Asking {
        after,
        now: 1100,
        verdicts: true,
        told: Told::default(),
    }
}

fn ids(events: &[&Event]) -> Vec<String> {
    events.iter().map(|e| e.id.clone()).collect()
}

/// `more` after `before`: whether it holds something.
fn holds(before: &[Event], more: &[Event]) -> bool {
    let after = before.last().map_or(0, overlap::number);
    let events = [before, more].concat();
    ask(&events, &asking(after), None).any()
}

/// A kind added to the journal is put in one of the two lists.
#[test]
fn every_kind_is_acted_on_or_quiet() {
    fn kinds(value: &Value, found: &mut Vec<String>) {
        match value {
            Value::Object(map) => {
                found.extend(
                    map.get("kind")
                        .and_then(|k| k["const"].as_str())
                        .map(str::to_owned),
                );
                map.values().for_each(|v| kinds(v, found));
            }
            Value::Array(all) => all.iter().for_each(|v| kinds(v, found)),
            _ => {}
        }
    }
    let schema = include_str!("../../../schemas/journal-event.v1.json");
    let schema: Value = serde_json::from_str(schema).unwrap_or_else(|e| panic!("{e}"));
    let mut found = Vec::new();
    kinds(&schema, &mut found);
    assert!(found.len() > 60, "{found:?}");
    for kind in &found {
        let kind = kind.as_str();
        assert_ne!(
            super::super::ACTS_ON.contains(&kind),
            super::super::QUIET.contains(&kind),
            "{kind}"
        );
    }
}

/// What a table row holds: its name, the journal before, the event, and
/// whether that one ends the wait.
type Row = (&'static str, Vec<Event>, Event, bool);

fn check(rows: Vec<Row>) {
    for (name, before, e, want) in rows {
        assert_eq!(holds(&before, &[e]), want, "{name}");
    }
}

#[test]
fn what_holds_something_for_the_conductor() {
    let unfinished = |waits: Value| {
        let mut e = json!({"kind": "finish", "item": "0001", "outcome": "ended-unfinished",
                           "start": "E1", "why": "stuck"});
        if !waits.is_null() {
            e["waits"] = waits;
        }
        event(9, A, e)
    };
    check(vec![
        (
            "a session ended with work left",
            runs(),
            unfinished(Value::Null),
            true,
        ),
        (
            "one that waits for the lock",
            runs(),
            unfinished(json!("lock")),
            true,
        ),
        (
            "a landing",
            both_wait(),
            event(
                9,
                A,
                json!({"kind": "finish", "item": "0001", "outcome": "landed", "start": "E1"}),
            ),
            true,
        ),
        (
            "a blocking problem",
            runs(),
            event(
                9,
                A,
                json!({"kind": "problem", "item": "0001", "class": "env",
                               "what": "no disk", "blocking": true}),
            ),
            true,
        ),
        (
            "a problem that holds nothing",
            runs(),
            event(
                9,
                A,
                json!({"kind": "problem", "item": "0001", "class": "env",
                               "what": "slow", "blocking": false}),
            ),
            false,
        ),
        (
            "a closed pull request",
            both_wait(),
            event(
                9,
                A,
                json!({"kind": "pull-request-closed", "item": "0001", "start": "E1", "tip": "c"}),
            ),
            true,
        ),
        (
            "a kind nobody knows",
            both_wait(),
            event(9, A, json!({"kind": "from-later"})),
            true,
        ),
    ]);
}

#[test]
fn a_pair_holds_something_only_where_a_run_is_there_to_tell() {
    let one_waits = &both_wait()[..3];
    let mut a_pause = both_wait();
    a_pause.push(event(
        5,
        A,
        json!({"kind": "paused", "item": "0001", "start": "E1"}),
    ));
    check(vec![
        (
            "a conflict, both at work",
            runs(),
            pair(9, "conflict", A, B),
            true,
        ),
        (
            "one at work",
            one_waits.to_vec(),
            pair(9, "conflict", A, B),
            true,
        ),
        ("both wait", both_wait(), pair(9, "conflict", A, B), false),
        (
            "with the base",
            both_wait(),
            pair(9, "conflict", A, "main"),
            false,
        ),
        (
            "with the base, at work",
            runs(),
            pair(9, "conflict", A, "main"),
            true,
        ),
        (
            "an overlap, one at work",
            one_waits.to_vec(),
            pair(9, "overlap", A, B),
            true,
        ),
        (
            "an overlap, both wait",
            both_wait(),
            pair(9, "overlap", A, B),
            false,
        ),
        (
            "cleared, nobody paused",
            runs(),
            pair(9, "cleared", A, B),
            false,
        ),
        (
            "cleared for a paused run",
            a_pause,
            pair(9, "cleared", A, B),
            true,
        ),
        (
            "a branch that only claims",
            vec![event(
                1,
                A,
                json!({"kind": "claim", "resources": ["path:x"]}),
            )],
            pair(9, "conflict", A, "main"),
            true,
        ),
    ]);
}

#[test]
fn a_first_verdict_holds_something_unless_it_only_waits() {
    check(vec![
        (
            "a first ready",
            both_wait(),
            verdicts(9, &[pr("0001", A, "ready", "")]),
            true,
        ),
        (
            "a first fix",
            both_wait(),
            verdicts(9, &[pr("0001", A, "needs a fix", "lint")]),
            true,
        ),
        (
            "a first wait",
            both_wait(),
            verdicts(9, &[pr("0001", A, "waiting", "checks")]),
            false,
        ),
        (
            "one unread for long",
            both_wait(),
            verdicts(
                9,
                &[pr(
                    "0001",
                    A,
                    "waiting",
                    "couldn't be read for 10 minutes: x",
                )],
            ),
            true,
        ),
    ]);
}

#[test]
fn a_verdict_holds_something_only_where_it_differs_from_the_last_one_told() {
    let ready = |n| verdicts(n, &[pr("0001", A, "ready", "")]);
    let fix = |n, why| verdicts(n, &[pr("0001", A, "needs a fix", why)]);
    let told = [both_wait(), vec![ready(5)]].concat();
    assert!(!holds(&told, &[ready(6)]), "said again");
    assert!(holds(&told, &[fix(6, "lint")]));
    let fixed = [told.clone(), vec![fix(6, "lint")]].concat();
    assert!(holds(&fixed, &[ready(7)]), "ready anew");
    assert!(holds(&fixed, &[fix(7, "conflict")]), "another fix");
    // 28 December, E5108 to E5110: a read that failed, and ready again.
    let failed = verdicts(
        6,
        &[pr("0001", A, "waiting", "land.pr_ready failed: No server")],
    );
    assert!(!holds(&told, &[failed, ready(7)]));
    // The base moved, and nothing changed; one merged is told.
    let base = |ended: &[&str]| {
        event(
            6,
            "main",
            json!({"kind": "pull-requests", "ended": ended, "moved": true,
                   "prs": [pr("0001", A, "ready", "")]}),
        )
    };
    assert!(!holds(&told, &[base(&[])]));
    assert!(holds(&told, &[base(&["#7 merged"])]));

    // One the step printed is told too, unless that was never read.
    let mut asked = asking(4);
    let line = serde_json::from_value(pr("0001", A, "ready", "")).unwrap_or_else(|e| panic!("{e}"));
    asked.told.lines = [(A.to_owned(), line)].into();
    asked.told.through = 4;
    let events = [both_wait(), vec![ready(5)]].concat();
    assert!(!ask(&events, &asked, None).any());
    asked.told.through = 5;
    assert!(ask(&events, &asked, None).any());
}

/// A run that only waits ends the wait once, with its verdict, or alone
/// once none came.
#[test]
fn a_run_that_only_waits_is_told_with_its_verdict_or_alone_in_two_minutes() {
    let mut events = runs();
    events.push(hands_back(3, A, "0001", "E1"));
    let mut asked = asking(2);
    let quiet = ask(&events, &asked, None);
    assert!(!quiet.any());
    assert_eq!(quiet.due, Some(1003 + 120));
    asked.now = 1003 + 120;
    assert!(ask(&events, &asked, None).any(), "no verdict came");
    asked.now = 1004;
    asked.verdicts = false;
    assert!(ask(&events, &asked, None).any(), "nobody says one");
    asked.verdicts = true;
    // An older journal's words for the same wait.
    let mut older = runs();
    older.push(event(
        3,
        A,
        json!({"kind": "finish", "item": "0001", "outcome": "ended-unfinished", "start": "E1",
               "why": format!("green: {WAITS_ON_MERGE}")}),
    ));
    assert!(!ask(&older, &asked, None).any());

    events.push(verdicts(4, &[pr("0001", A, "ready", "")]));
    let told = ask(&events, &asked, None);
    assert_eq!(ids(&told.wakes), ["E3", "E4"], "one end for both");
    // It ends again, and its pull request is still ready.
    events.push(hands_back(5, A, "0001", "E1"));
    asked.after = 4;
    asked.now = 9999;
    let again = ask(&events, &asked, None);
    assert!(!again.any());
    assert_eq!(
        (ids(&again.passed), again.due),
        (vec!["E5".to_owned()], None)
    );
}

/// 28 December 2026: what the watcher ended on with nothing to do is passed
/// over, then counted and said at the next end.
#[test]
fn what_was_passed_over_is_counted_and_said_at_the_next_end() {
    let mut events = both_wait();
    events.push(verdicts(5, &[pr("0001", A, "ready", "")]));
    events.extend((6..10).map(|n| pair(n, "overlap", A, B)));
    events.push(pair(10, "cleared", A, B));
    events.push(verdicts(11, &[pr("0001", A, "ready", "")]));
    let asked = asking(5);
    let quiet = ask(&events, &asked, None);
    assert!(!quiet.any());
    let count = "Passed over since E5: 4 overlaps, 1 cleared, 1 unchanged verdict";
    assert_eq!(quiet.passed_over(5).as_deref(), Some(count));

    // A launch of the step ends it.
    let launch = StepV1 {
        launches: vec![row()],
        ..StepV1::default()
    };
    let end = ask(&events, &asked, Some(&launch));
    assert!(end.any());
    let say = |bytes| {
        super::super::end_prose_in(
            &end,
            &std::collections::BTreeSet::new(),
            bytes,
            5,
            "next".to_owned(),
        )
    };
    let said = say(1536);
    assert_eq!(said[0], count);
    assert_eq!(said.len(), 8, "{said:?}");
    assert!(said[1].starts_with("An overlap: "), "{said:?}");
    assert_eq!(said[6..], ["0001 #1: ready", "next"]);
    assert_eq!(say(120), [count, "next"], "past the bound, the count");
}

/// A worker to launch.
fn row() -> LaunchRow {
    let text = String::new;
    LaunchRow {
        item: "0003".to_owned(),
        start: text(),
        branch: text(),
        worktree: text(),
        speculative: false,
        harness: text(),
        model: text(),
        model_word: text(),
        effort: "high",
        slots: 1,
        prompt: text(),
        brief: text(),
        chat: None,
        ended: None,
        before: None,
        note: None,
    }
}

#[test]
fn the_steps_answer_holds_something_only_to_do() {
    let step = StepV1::default;
    assert!(!step().asks());
    let ask = Ask {
        item: "0003".to_owned(),
        start: "E1".to_owned(),
        branch: "b".to_owned(),
        worktree: "w".to_owned(),
        why: "x".to_owned(),
    };
    let refused = NotStarted {
        item: "0003".to_owned(),
        why: "x".to_owned(),
    };
    let to_do: [(&str, StepV1); 5] = [
        (
            "a launch",
            StepV1 {
                launches: vec![row()],
                ..step()
            },
        ),
        (
            "a resume",
            StepV1 {
                resume: vec![row()],
                ..step()
            },
        ),
        (
            "an unlaunched start",
            StepV1 {
                unlaunched: vec![row()],
                ..step()
            },
        ),
        (
            "an ask",
            StepV1 {
                ask: vec![ask],
                ..step()
            },
        ),
        (
            "one not started",
            StepV1 {
                not_started: vec![refused],
                ..step()
            },
        ),
    ];
    for (name, answer) in to_do {
        assert!(answer.asks(), "{name}");
    }
    let quiet = StepV1 {
        kept: vec![Kept {
            item: "0001".to_owned(),
            worktree: "w".to_owned(),
            branch: None,
            why: "busy".to_owned(),
        }],
        notes: vec!["a".to_owned()],
        ..step()
    };
    assert!(!quiet.asks());
    let failed = StepV1 {
        error: Some("x".to_owned()),
        ..step()
    };
    assert!(failed.asks());
    for (state, want) in [
        ("starting", false),
        ("running", false),
        ("finished", true),
        ("gone", true),
    ] {
        let detached = StepV1 {
            detached: vec![Detached {
                item: "0001".to_owned(),
                call: "land".to_owned(),
                start: "E1".to_owned(),
                log: "l".to_owned(),
                state,
                code: None,
                next: String::new(),
            }],
            ..step()
        };
        assert_eq!(detached.asks(), want, "{state}");
    }
    // What a step that ended nothing noted is said by the next, once.
    let later = StepV1 {
        notes: vec!["a".to_owned(), "b".to_owned()],
        ..step()
    };
    let earlier = StepV1 {
        notes: vec!["c".to_owned(), "a".to_owned()],
        ..step()
    };
    assert_eq!(later.after(earlier).notes, ["c", "a", "b"]);
}
