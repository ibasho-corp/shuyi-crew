//! `shuyi-crew status`: a chat's working memory rebuilt in one budgeted
//! answer (ticket 3705, `docs/status.md`).
//!
//! It reads the brief and the charter through the project's commands, the
//! plan as `plan` makes it, and the journal and the claims from the store;
//! the planner's [`status`](shuyi_crew_plan::status) builds the answer and
//! [`fit`](shuyi_crew_plan::fit) keeps it to the budget. The digest is
//! SHA-256 of the answer's JSON without the clock, which goes beside it.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;
use std::process::ExitCode;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use serde_json::Value;
use shuyi_crew::cap::Bound;
use shuyi_crew_plan::{BUDGET, CapLine, CheckIn, RunningIn, Status, StatusInput};

use crate::charter;
use crate::config::Config;
use crate::plan;
use crate::run::ProjectCommand;
use crate::store::{Event, Kind, open_starts};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew status [--json] [--budget <bytes>] [--since <digest>] [--agents <n>]
                                  the work's state in one answer of at most
                                  <bytes> (6144): the brief, the charter's
                                  digest, the runs, the next wave with each
                                  why, the blocked items, the failing
                                  checks and the next action; --since: one
                                  line when the digest is that one still
";

/// The tag of `status --json`'s answer.
pub const SCHEMA: &str = "shuyi-crew/status/v1";

/// The JSON clock's widest time, for the budget's reserve.
const WIDEST: u64 = 99_999_999_999;

/// `status`'s arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    /// Print the answer as JSON.
    pub json: bool,
    /// The budget, in bytes.
    pub budget: usize,
    /// The digest of an earlier answer.
    pub since: Option<String>,
    /// The user's agent count.
    pub agents: Option<u32>,
}

/// `words`, after `status`, as its arguments.
pub fn parse(mut words: &[&str]) -> Result<Args, String> {
    let mut args = Args {
        json: false,
        budget: BUDGET,
        since: None,
        agents: None,
    };
    loop {
        words = match words {
            [] => return Ok(args),
            ["--json", rest @ ..] => {
                args.json = true;
                rest
            }
            ["--budget", n, rest @ ..] => {
                args.budget = n.parse().ok().filter(|&n| n > 0).ok_or_else(|| {
                    format!("`--budget` takes a whole number of bytes from 1, not `{n}`")
                })?;
                rest
            }
            ["--since", d, rest @ ..] => {
                args.since = Some((*d).to_owned());
                rest
            }
            ["--agents", n, rest @ ..] => {
                args.agents =
                    Some(n.parse().ok().filter(|&n| n > 0).ok_or_else(|| {
                        format!("`--agents` takes a whole number from 1, not `{n}`")
                    })?);
                rest
            }
            [other, ..] => return Err(format!("`status` doesn't take `{other}`")),
        };
    }
}

/// Runs `status` in the project's root `root`.
pub fn run(root: &Path, config: &Config, args: &Args) -> Result<ExitCode, String> {
    let brief = match &config.commands.brief {
        Some(line) => {
            let text = ProjectCommand::new("commands.brief", line, &[]).output(root)?;
            Some(charter::canonical(&text).trim_end().to_owned()).filter(|t| !t.is_empty())
        }
        None => None,
    };
    let now = charter::read(root, &config.commands)?;
    // One snapshot of the store: the plan, the running rows and the ages
    // all come from what `wave` read under one lock.
    let planned = plan::wave(root, config, args.agents)?;
    let (live, events) = (planned.live, planned.events);

    let mut by_item: BTreeMap<String, u64> = BTreeMap::new();
    let mut by_branch: BTreeMap<&str, u64> = BTreeMap::new();
    for e in &events {
        if let Some(item) = item_of(e) {
            by_item.insert(item.clone(), number(e));
        }
        if let Some(b) = &e.branch {
            by_branch.insert(b, number(e));
        }
    }
    let input = StatusInput {
        brief,
        rules: charter::rule_ids(&now.text),
        charter: now.digest,
        cap: planned.cap.map(|c| CapLine {
            cap: c.cap,
            agents: c.agents,
            sessions: c.fit.sessions,
            bound: match c.bound {
                Bound::Agents => "agents".to_owned(),
                Bound::Machine(_) => "machine".to_owned(),
            },
            sessions_bound: c.fit.bound.name().to_owned(),
        }),
        running: live
            .iter()
            .map(|r| RunningIn {
                item: r.item.clone(),
                branch: r.branch.clone(),
                claimed: r.claims.iter().map(|(c, _)| c.clone()).collect(),
                last: by_branch.get(r.branch.as_str()).copied(),
            })
            .collect(),
        plan: planned.plan,
        last: by_item,
        checks: failing_checks(&events),
        events: events.last().map_or(0, number),
    };

    let at: BTreeMap<u64, u64> = events.iter().map(|e| (number(e), e.at)).collect();
    let run_began = open_starts(&events).into_iter().map(number).min();
    let whole = shuyi_crew_plan::status(&input, args.budget);
    let measure = |s: &Status| {
        let widest = Clock::widest(s, run_began.is_some());
        render(s, &digest_of(s), &widest, args.json).len()
    };
    let status = shuyi_crew_plan::fit(whole, args.budget, measure);
    let digest = digest_of(&status);
    let now_s = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let clock = Clock::of(&status, &at, run_began, now_s);
    if args.since.as_deref() == Some(digest.as_str()) {
        if args.json {
            let value = serde_json::json!({
                "schema": SCHEMA,
                "digest": digest,
                "unchanged": true,
                "clock": clock,
            });
            println!("{value}");
        } else {
            println!("unchanged    {digest}: nothing changed since that answer");
            print!("{}", clock.text());
        }
        return Ok(ExitCode::SUCCESS);
    }
    print!("{}", render(&status, &digest, &clock, args.json));
    Ok(ExitCode::SUCCESS)
}

/// The answer as printed: text, or JSON and a newline.
fn render(status: &Status, digest: &str, clock: &Clock, json: bool) -> String {
    if json {
        let mut value = serde_json::to_value(status).unwrap_or(Value::Null);
        if let Value::Object(map) = &mut value {
            map.insert("schema".to_owned(), Value::from(SCHEMA));
            map.insert("digest".to_owned(), Value::from(digest));
            map.insert(
                "clock".to_owned(),
                serde_json::to_value(clock).unwrap_or(Value::Null),
            );
        }
        let mut text = serde_json::to_string(&value).unwrap_or_default();
        text.push('\n');
        text
    } else {
        shuyi_crew_plan::status_text(status, digest) + &clock.text()
    }
}

/// The digest of `status`: SHA-256 of its JSON as `--json` prints it, its
/// keys in order, without `schema`, `digest` and `clock`, so a client
/// recomputes it from the answer.
fn digest_of(status: &Status) -> String {
    let value = serde_json::to_value(status).unwrap_or(Value::Null);
    charter::digest(&serde_json::to_string(&value).unwrap_or_default())
}

/// The item an event is about, if one.
fn item_of(event: &Event) -> Option<&String> {
    match &event.kind {
        Kind::Start { item, .. }
        | Kind::Finish { item, .. }
        | Kind::OutcomeUnknown { item, .. }
        | Kind::Rework { item, .. }
        | Kind::LandLock { item, .. }
        | Kind::LandStep { item, .. } => Some(item),
        _ => None,
    }
}

/// An event's number, `E<n>`'s `n`.
fn number(event: &Event) -> u64 {
    event.id.trim_start_matches('E').parse().unwrap_or(0)
}

/// Each item's last `checks` landing step when it failed and the item
/// hasn't ended since, in the journal's order.
fn failing_checks(events: &[Event]) -> Vec<CheckIn> {
    let mut last: BTreeMap<&str, Option<CheckIn>> = BTreeMap::new();
    for e in events {
        match &e.kind {
            Kind::LandStep {
                item,
                step,
                ok,
                code,
                ..
            } if step == "checks" => {
                let failed = (!ok).then(|| CheckIn {
                    item: item.clone(),
                    step: step.clone(),
                    event: number(e),
                    code: *code,
                });
                last.insert(item, failed);
            }
            Kind::Finish { item, .. } | Kind::OutcomeUnknown { item, .. } => {
                last.insert(item, None);
            }
            _ => {}
        }
    }
    let mut checks: Vec<CheckIn> = last.into_values().flatten().collect();
    checks.sort_by_key(|c| c.event);
    checks
}

/// The wall clock beside the answer: outside its digest, its `--since`
/// and its byte-identical tests.
#[derive(Debug, Clone, Serialize)]
struct Clock {
    /// Now, UTC.
    now: String,
    /// The run: since its oldest open start.
    run: Option<Age>,
    /// Each row's time since its last event.
    rows: Vec<Row>,
}

/// A time since an event.
#[derive(Debug, Clone, Serialize)]
struct Age {
    /// The event, `journal:E<n>`.
    since: String,
    /// The seconds since it.
    seconds: u64,
    /// The same, for a reader: `1h02m`.
    span: String,
}

/// A row's wall-clock age.
#[derive(Debug, Clone, Serialize)]
struct Row {
    /// The row's item.
    item: String,
    /// Its age.
    #[serde(flatten)]
    age: Age,
}

impl Clock {
    /// The clock of `status`'s rows, the events' times `at`, `now` seconds
    /// since the epoch.
    fn of(status: &Status, at: &BTreeMap<u64, u64>, began: Option<u64>, now: u64) -> Self {
        let age = |n: u64| -> Option<Age> {
            let then = *at.get(&n)?;
            let seconds = now.saturating_sub(then);
            Some(Age {
                since: format!("journal:E{n}"),
                seconds,
                span: span(seconds),
            })
        };
        let rows = rows(status)
            .into_iter()
            .filter_map(|(item, last)| {
                Some(Row {
                    item,
                    age: age(last?)?,
                })
            })
            .collect();
        Self {
            now: utc(now),
            run: began.and_then(age),
            rows,
        }
    }

    /// A clock at least as long as any real one of `status`: every row's
    /// age at its widest, and the run's when one is open (`run_open`, an
    /// open start: a branch holding claims alone makes a running row but
    /// no run), for the budget's reserve.
    fn widest(status: &Status, run_open: bool) -> Self {
        let wide = |n: u64| Age {
            since: format!("journal:E{n}"),
            seconds: WIDEST,
            span: span(WIDEST),
        };
        Self {
            now: utc(WIDEST),
            run: run_open.then(|| wide(u64::MAX)),
            rows: rows(status)
                .into_iter()
                .filter_map(|(item, last)| {
                    Some(Row {
                        item,
                        age: wide(last?),
                    })
                })
                .collect(),
        }
    }

    /// The clock's lines, after the answer's.
    fn text(&self) -> String {
        let mut out = format!("clock        now {}, outside the digest\n", self.now);
        if let Some(run) = &self.run {
            let _ = writeln!(
                out,
                "clock        the run began {} ago ({})",
                run.span, run.since
            );
        }
        for row in &self.rows {
            let _ = writeln!(
                out,
                "clock        {}: {} since {}",
                row.item, row.age.span, row.age.since
            );
        }
        out
    }
}

/// Each row of `status` with an item, and its last event's number.
fn rows(status: &Status) -> Vec<(String, Option<u64>)> {
    let n = |r: &Option<String>| -> Option<u64> {
        r.as_deref()?.strip_prefix("journal:E")?.parse().ok()
    };
    let wave = &status.next_wave;
    status
        .running
        .iter()
        .map(|r| (r.item.clone(), n(&r.last)))
        .chain(wave.run.iter().map(|r| (r.item.clone(), n(&r.last))))
        .chain(
            wave.speculative
                .iter()
                .map(|r| (r.item.clone(), n(&r.last))),
        )
        .chain(wave.held.iter().map(|r| (r.item.clone(), n(&r.last))))
        .chain(status.blocked.iter().map(|r| (r.item.clone(), n(&r.last))))
        .collect()
}

/// `seconds` for a reader: `45s`, `5m03s`, `2h05m`, `3d04h`.
fn span(seconds: u64) -> String {
    let (d, h, m, s) = (
        seconds / 86_400,
        seconds / 3_600 % 24,
        seconds / 60 % 60,
        seconds % 60,
    );
    if d > 0 {
        format!("{d}d{h:02}h")
    } else if h > 0 {
        format!("{h}h{m:02}m")
    } else if m > 0 {
        format!("{m}m{s:02}s")
    } else {
        format!("{s}s")
    }
}

/// `seconds` since the Unix epoch as a UTC time, `2026-12-14T10:22:03Z`.
fn utc(seconds: u64) -> String {
    let days = i64::try_from(seconds / 86_400).unwrap_or(i64::MAX / 2);
    let rest = seconds % 86_400;
    // Howard Hinnant's days-to-civil.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
        rest / 3_600,
        rest / 60 % 60,
        rest % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A status with one running row: a branch's, open start or not.
    fn one_running_row() -> Status {
        let input = StatusInput {
            running: vec![RunningIn {
                item: "branch:b".to_owned(),
                branch: "b".to_owned(),
                claimed: vec!["path:a.rs".to_owned()],
                last: Some(2),
            }],
            events: 2,
            ..StatusInput::default()
        };
        shuyi_crew_plan::status(&input, BUDGET)
    }

    #[test]
    fn the_clocks_reserve_holds_a_run_line_only_for_an_open_run() {
        let s = one_running_row();
        // A branch holding claims alone: a running row, but no run.
        let claims_only = Clock::widest(&s, false);
        assert!(claims_only.run.is_none());
        assert!(!claims_only.text().contains("the run began"));
        assert_eq!(claims_only.rows.len(), 1);
        // An open start: the run line is reserved, and it is no shorter
        // than a real one.
        let open = Clock::widest(&s, true);
        assert!(open.text().contains("the run began"));
        let at = BTreeMap::from([(1, 0), (2, 10)]);
        let real = Clock::of(&s, &at, Some(1), 1_765_707_723);
        assert!(real.text().len() <= open.text().len());
        let real = Clock::of(&s, &at, None, 1_765_707_723);
        assert!(real.text().len() <= claims_only.text().len());
    }

    #[test]
    fn times_read_as_a_person_writes_them() {
        assert_eq!(utc(0), "1970-01-01T00:00:00Z");
        assert_eq!(utc(1_765_707_723), "2025-12-14T10:22:03Z");
        assert_eq!(utc(951_782_400), "2000-02-29T00:00:00Z");
        assert_eq!(span(45), "45s");
        assert_eq!(span(303), "5m03s");
        assert_eq!(span(7_500), "2h05m");
        assert_eq!(span(273_600), "3d04h");
    }

    #[test]
    fn the_arguments_are_checked() {
        let a = parse(&["--json", "--budget", "100", "--since", "sha256:x"])
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            a,
            Args {
                json: true,
                budget: 100,
                since: Some("sha256:x".to_owned()),
                agents: None
            }
        );
        assert!(parse(&["--budget", "0"]).is_err());
        assert!(parse(&["--frob"]).is_err());
    }

    fn step(id: u64, item: &str, ok: bool) -> Event {
        Event {
            v: 1,
            id: format!("E{id}"),
            at: id,
            branch: None,
            head: None,
            kind: Kind::LandStep {
                item: item.to_owned(),
                step: "checks".to_owned(),
                ok,
                code: (!ok).then_some(1),
                log: None,
                commit: None,
                paths: vec![],
            },
        }
    }

    #[test]
    fn a_failing_check_shows_until_it_passes_or_its_item_ends() {
        let finish = Event {
            kind: Kind::Finish {
                item: "b".to_owned(),
                outcome: "abandoned".to_owned(),
                start: None,
            },
            ..step(4, "b", true)
        };
        let events = [
            step(1, "a", false),
            step(2, "b", false),
            step(3, "c", false),
            finish,
            step(5, "c", true),
        ];
        let checks = failing_checks(&events);
        assert_eq!(checks.len(), 1);
        assert_eq!((checks[0].item.as_str(), checks[0].event), ("a", 1));
    }
}
