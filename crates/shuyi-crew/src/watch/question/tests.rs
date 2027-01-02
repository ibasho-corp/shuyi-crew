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

fn line(item: &str, branch: &str, verdict: &str, why: &str) -> PrLine {
    serde_json::from_value(pr(item, branch, verdict, why)).unwrap_or_else(|e| panic!("{e}"))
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
        base: "main".to_owned(),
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
fn a_pair_holds_something_only_where_no_worker_settles_it() {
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
            false,
        ),
        (
            "one at work",
            one_waits.to_vec(),
            pair(9, "conflict", A, B),
            false,
        ),
        ("both wait", both_wait(), pair(9, "conflict", A, B), false),
        (
            "with the base",
            both_wait(),
            pair(9, "conflict", A, "main"),
            true,
        ),
        (
            "with the base, at work",
            runs(),
            pair(9, "conflict", A, "main"),
            false,
        ),
        (
            "with another clone's run",
            both_wait(),
            pair(9, "conflict", A, "origin/c"),
            false,
        ),
        (
            "an overlap, one at work",
            one_waits.to_vec(),
            pair(9, "overlap", A, B),
            false,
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
    note(&mut asked.told.lines, &line("0001", A, "ready", ""));
    asked.told.through = 4;
    let events = [both_wait(), vec![ready(5)]].concat();
    assert!(!ask(&events, &asked, None).any());
    asked.told.through = 5;
    assert!(ask(&events, &asked, None).any());
}

/// A verdict the `Stop` hook told, which `told.json` doesn't have, is newer
/// than what it has: a pull request ready again is said.
#[test]
fn a_newer_verdict_of_the_journal_wins_over_an_older_remembered_one() {
    let dir = std::env::temp_dir().join(format!("shuyi-crew-told-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    let store = Store::at(dir.clone()).unwrap_or_else(|e| panic!("{e}"));
    let mut events = both_wait();
    events.push(verdicts(5, &[pr("0001", A, "ready", "")]));
    let printed = |n, events: &[Event], prs: &[PrLine]| {
        Told::read(&store)
            .printed(&store, n, events, prs)
            .unwrap_or_else(|e| panic!("{e}"));
    };
    let any = |after, events: &[Event]| {
        let mut asked = asking(after);
        asked.told = Told::read(&store);
        ask(events, &asked, None).any()
    };
    printed(4, &events, &[]);
    events.push(verdicts(6, &[pr("0001", A, "needs a fix", "lint")]));
    // The hook told of E6, and the cursor moved there.
    events.push(verdicts(7, &[pr("0001", A, "ready", "")]));
    assert!(any(6, &events), "ready again");
    // Nor does printing something else forget E6.
    let other = verdicts(7, &[pr("0002", B, "ready", "")]);
    let mut others = events[..6].to_vec();
    others.push(other);
    printed(6, &others, &[]);
    others.push(verdicts(8, &[pr("0001", A, "ready", "")]));
    assert!(any(7, &others), "ready again, after another was told");
    // A step's own line, printed after the events, stands at its cursor.
    printed(7, &others[..7], &[line("0001", A, "ready", "")]);
    assert!(!any(7, &others), "the step said it");
    // One of the step's that couldn't be read is no verdict.
    let mut unread = line("0001", A, "waiting", "couldn't read it (x)");
    unread.unread = true;
    printed(7, &others[..7], &[unread]);
    assert!(!any(7, &others), "still ready");
    let _ = fs::remove_dir_all(&dir);
}

/// Said once that it can't be read for long, a pull request keeps the
/// verdict told before; read in between, it is said once more.
#[test]
fn a_long_outage_is_said_once_each_and_its_end_only_where_it_tells_something() {
    let lost = |n| {
        let why = "couldn't be read for 10 minutes: x";
        verdicts(n, &[pr("0001", A, "waiting", why)])
    };
    let is = |n, verdict, why| verdicts(n, &[pr("0001", A, verdict, why)]);
    let fixed = [both_wait(), vec![is(5, "needs a fix", "lint"), lost(6)]].concat();
    assert!(!holds(&fixed, &[lost(7)]), "said already");
    assert!(!holds(&fixed, &[is(7, "needs a fix", "lint")]), "as told");
    assert!(holds(&fixed, &[is(7, "needs a fix", "conflict")]));
    assert!(holds(&fixed, &[is(7, "ready", "")]));
    assert!(
        holds(&fixed, &[is(7, "needs a fix", "lint"), lost(8)]),
        "a second one, the read between passed over"
    );
    let ready = [both_wait(), vec![is(5, "ready", ""), lost(6)]].concat();
    assert!(holds(&ready, &[is(7, "ready", "")]), "ready after all");
    // Read while the host works it out: no news, but a read all the same.
    let mut settling = pr("0001", A, "waiting", "the host");
    settling["settling"] = json!(true);
    let settling = verdicts(7, &[settling]);
    assert!(!holds(&ready, std::slice::from_ref(&settling)));
    assert!(holds(&ready, &[settling.clone(), lost(8)]), "a second one");
    assert!(holds(&ready, &[settling.clone(), is(8, "ready", "")]));
    let handled = [ready, vec![settling]].concat();
    assert!(holds(&handled, &[is(8, "ready", "")]), "ready is said");
}

/// What the host says of a pull request: a conflict is its worker's while
/// one is on it, and finished checks say nothing beside a verdict told.
#[test]
fn a_changed_pull_request_holds_something_only_where_it_is_news() {
    let changed = |n, change: &str, commit: &str| {
        event(
            n,
            A,
            json!({"kind": "pull-request-changed", "item": "0001", "start": "E1", "pr": "u",
                   "commit": commit, "change": change, "what": "x"}),
        )
    };
    let conflict = || changed(9, "conflict", "c");
    let finished = || changed(9, "checks-finished", "c");
    let told = |verdict, why| {
        let line = verdicts(5, &[pr("0001", A, verdict, why)]);
        [both_wait(), vec![line]].concat()
    };
    check(vec![
        ("a conflict, its worker on it", runs(), conflict(), false),
        ("a conflict, nobody on it", both_wait(), conflict(), true),
        (
            "a failed check",
            runs(),
            changed(9, "check-failed", "c"),
            true,
        ),
        ("checks, no verdict", both_wait(), finished(), true),
        ("checks, ready", told("ready", ""), finished(), false),
        ("checks, a fix", told("needs a fix", "x"), finished(), false),
        ("checks, a wait", told("waiting", "x"), finished(), true),
    ]);
    // A worker settled either conflict before it ended.
    let mut events = runs();
    events.push(changed(3, "conflict", "c"));
    events.push(pair(4, "conflict", A, "main"));
    events.push(pair(5, "cleared", A, "main"));
    events.push(changed(6, "checks-finished", "d"));
    events.push(hands_back(7, A, "0001", "E1"));
    let woke = ask(&events, &asking(2), None);
    assert_eq!(ids(&woke.wakes), ["E6"]);
    let count = "Passed over since E2: 1 pull request changed, 1 conflict, 1 cleared, \
                 1 session ended";
    assert_eq!(woke.passed_over(2).as_deref(), Some(count));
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
/// Holding a notice back must not wake the chat it was held from.
#[test]
fn a_held_notice_ends_nothing_and_hides_no_news() {
    let held = |n, notice: &str| {
        event(
            n,
            A,
            json!({"kind": "notice-held", "notice": notice, "from": "a1"}),
        )
    };
    let mut events = both_wait();
    let n = events.last().map_or(0, overlap::number);
    let kinds = ["worker-waits", "worker-reported", "no-review"];
    events.extend((n + 1..).zip(kinds).map(|(n, kind)| held(n, kind)));
    let alone = ask(&events, &asking(n), None);
    assert!(!alone.any());
    assert_eq!(alone.passed_over(n), None, "it is counted elsewhere");

    let news = json!({"kind": "rework", "item": "0001", "caused_by": "0002"});
    events.push(event(n + 4, A, news));
    events.push(held(n + 5, "worker-waits"));
    let beside = ask(&events, &asking(n), None);
    assert_eq!(ids(&beside.wakes), [format!("E{}", n + 4)]);
    assert_eq!(beside.passed_over(n), None);
}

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
        passed_over: None,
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
    let freed = Some(crate::output::Freed::new(["E1".to_owned()].into(), 2));
    let quiet = StepV1 {
        kept: vec![Kept {
            item: "0001".to_owned(),
            worktree: "w".to_owned(),
            branch: None,
            why: "busy".to_owned(),
        }],
        notes: vec!["a".to_owned()],
        freed,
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
}

/// What a step that ended nothing noted is said by the next, once.
#[test]
fn what_an_earlier_step_noted_or_freed_is_said_by_the_next() {
    let step = StepV1::default;
    let freed = |starts: &[&str], bytes| {
        let starts = starts.iter().map(|&s| s.to_owned()).collect();
        Some(crate::output::Freed::new(starts, bytes))
    };
    let later = StepV1 {
        notes: vec!["a".to_owned(), "b".to_owned()],
        freed: freed(&["E1", "E2"], 4),
        ..step()
    };
    let earlier = StepV1 {
        notes: vec!["c".to_owned(), "a".to_owned()],
        freed: freed(&["E1"], 2),
        ..step()
    };
    let alone = StepV1 {
        freed: freed(&["E1"], 2),
        ..step()
    };
    assert!(alone.did_any());
    let both = later.after(earlier);
    assert_eq!(both.notes, ["c", "a", "b"]);
    assert_eq!(both.freed, freed(&["E1", "E2"], 6), "a run counts once");
}

/// Ticket 0295: one with no item, at a commit, and whether the user was told
/// of it.
#[test]
fn each_commit_of_one_with_no_item_is_ready_once() {
    let at = |verdict: &str, head: &str, told: bool| {
        let mut pr = pr("#20", "tickets", verdict, "");
        pr["head"] = json!(head);
        if told {
            pr["told"] = json!(head);
        }
        vec![verdicts(50, &[pr])]
    };
    let old = || vec![verdicts(50, &[pr("#20", "tickets", "ready", "")])];
    for (before, now, holds_it) in [
        (at("waiting", "a", false), at("ready", "a", false), true),
        (at("ready", "a", false), at("ready", "a", true), false),
        // The host works it out again, and has.
        (at("ready", "a", false), at("waiting", "a", true), false),
        (at("waiting", "a", true), at("ready", "a", true), false),
        // Another commit.
        (at("ready", "a", false), at("ready", "b", false), true),
        (at("waiting", "a", true), at("ready", "b", false), true),
        (at("ready", "a", false), at("waiting", "b", false), true),
        // What needs a fix is always said, and its end.
        (at("ready", "a", false), at("needs a fix", "a", false), true),
        (at("needs a fix", "a", false), at("ready", "a", false), true),
        // Told before 0295.
        (old(), at("ready", "a", false), false),
    ] {
        let more: Vec<Event> = now
            .into_iter()
            .map(|e| Event {
                id: "E60".to_owned(),
                ..e
            })
            .collect();
        assert_eq!(holds(&before, &more), holds_it, "{before:?} {more:?}");
    }
}
