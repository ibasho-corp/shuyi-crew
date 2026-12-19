//! The project's half of 0065's cases (Shuyi Engine's 3754 and 3767),
//! ported with the rule: which ticket a branch, a pull request or a title
//! names, and when it is done. Then the 32 sessions the engine's harness
//! listed on 2026-12-03, through both halves, Shuyi Crew's
//! `announce::eligible` and this answer: the split tells the same ten.
//! The ids and slugs are the engine's: the rule knows no repository.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use shuyi_crew::announce::{self, Reason, Repository, Session, Verdicts};

use super::*;

/// A value the test needs, or a panic saying why there is none (the
/// workspace denies `unwrap`).
trait Must<T> {
    fn must(self) -> T;
}

impl<T, E: std::fmt::Display> Must<T> for Result<T, E> {
    fn must(self) -> T {
        self.unwrap_or_else(|e| panic!("{e}"))
    }
}

impl<T> Must<T> for Option<T> {
    fn must(self) -> T {
        self.unwrap_or_else(|| panic!("nothing there"))
    }
}

const ENGINE: &str = "ibasho-corp/shuyi-engine";

/// The 32 sessions `ListAgents` showed on 2026-12-03 while engine 3556
/// asked "all running sessions", written from that ticket's Context.
const FIXTURE: &str = include_str!("sessions-2026-12-03.json");

/// The engine's PRs, a row each: number, `open`, `closed` or `merged`,
/// branch, title.
const ENGINE_PRS: &str = "\
808 merged t3361-arena-ids [3361] Arena ids
810 merged claude/naming-f57f18 [3596] Naming
812 merged claude/doubt-blockers-9dab58 [3751] Doubts
800 closed t3740-pre-push [3740] Pre-push
824 open claude/t3598-js-coverage-762d17 [3598] JS
825 open claude/dag-6d1cfa [3701] DAG
826 open claude/orchestrator-ui-6d8214 [3708] Conductor
822 open claude/draw-order-d2ce0f [3760] Draw order";

const ENGINE_OPEN: &str = "3730 3731 3755 3701 3708 3711 3719 3721 3739 3760 3598 3740";
const ENGINE_DONE: &str = "3361 3568 3596 3751 3556";

/// `gh api`'s line for a row of `ENGINE_PRS`'s shape, from `repo`.
fn gh_line(row: &str, repo: &str) -> String {
    let mut parts = row.splitn(4, ' ');
    let mut next = || parts.next().must();
    let (number, state, branch, title) = (next(), next(), next(), next());
    serde_json::json!({
        "number": number.parse::<u32>().must(), "branch": branch, "repo": repo,
        "state": if state == "open" { "open" } else { "closed" },
        "merged": state == "merged", "title": title
    })
    .to_string()
}

/// `gh api`'s output for `rows`, all from `repo`.
fn gh_lines(rows: &str, repo: &str) -> String {
    rows.lines().map(|row| gh_line(row, repo) + "\n").collect()
}

/// `git ls-tree`'s output for the ids of `open` and `done`.
fn tree(open: &str, done: &str) -> String {
    let file = |folder: &str, id: &str| format!("tickets/{folder}/{id}-x.md\n");
    let open = open.split_whitespace().map(|id| file("open", id));
    open.chain(done.split_whitespace().map(|id| file("done", id)))
        .collect()
}

fn tickets() -> Tickets {
    Tickets::from_tree(&tree(ENGINE_OPEN, ENGINE_DONE))
}

fn prs() -> Vec<Pr> {
    parse_prs(&gh_lines(ENGINE_PRS, ENGINE), ENGINE).must()
}

fn pr(number: u32, branch: &str, state: PrState, title: &str) -> Pr {
    Pr {
        number,
        branch: branch.to_owned(),
        head: branch.to_owned(),
        state,
        title: title.to_owned(),
    }
}

fn query(branch: &str, title: &str) -> SessionQuery {
    SessionQuery {
        session: "a".to_owned(),
        branch: Some(branch.to_owned()),
        worktree_branch: false,
        title: Some(title.to_owned()),
        pr: None,
    }
}

/// `q`'s row among `tickets` and `prs`: its state, then why.
fn row_of(q: &SessionQuery, tickets: &Tickets, prs: Option<&[Pr]>) -> String {
    let answer = answer(std::slice::from_ref(q), tickets, prs);
    let row = &answer.sessions[0];
    let state = serde_json::to_value(row.state).must();
    format!("{}: {}", state.as_str().must(), row.why)
}

fn engine_row(q: &SessionQuery) -> String {
    row_of(q, &tickets(), Some(&prs()))
}

#[test]
fn a_branch_names_its_open_ticket() {
    assert_eq!(
        engine_row(&query("t3730-say", "Say")),
        "open: ticket 3730 is open, no PR yet"
    );
}

#[test]
fn a_session_naming_no_ticket_is_none() {
    assert_eq!(
        engine_row(&query("main", "ADR-0039, game#0265 and #1234")),
        "none: its branch, its pull requests and its title name no ticket of this repository"
    );
}

#[test]
fn a_ticket_in_done_is_done() {
    assert_eq!(
        engine_row(&query("claude/x", "Conflicts, 3568")),
        "done: ticket 3568 is in tickets/done/ on origin/main"
    );
}

#[test]
fn a_merged_pr_is_done_though_its_ticket_reads_open() {
    let mut tickets = tickets();
    tickets.done.remove("3361");
    tickets.open.insert("3361".into());
    let q = query("t3361-arena-ids", "Arena");
    assert_eq!(
        row_of(&q, &tickets, Some(&prs())),
        "done: its PR #808 is merged"
    );
}

#[test]
fn a_closed_pr_is_done() {
    assert_eq!(
        engine_row(&query("t3740-pre-push", "Pre-push")),
        "done: its PR #800 is closed"
    );
}

#[test]
fn an_open_pr_beside_a_closed_one_is_open() {
    let mut prs = prs();
    prs.push(pr(830, "t3740-pre-push", PrState::Open, "[3740] Again"));
    let q = query("t3740-pre-push", "Pre-push");
    assert_eq!(
        row_of(&q, &tickets(), Some(&prs)),
        "open: ticket 3740 is open, PR #830 open"
    );
}

#[test]
fn the_pr_title_names_the_ticket_of_an_unrenamed_branch() {
    let q = query("claude/draw-order-d2ce0f", "Draw order");
    let answer = answer(std::slice::from_ref(&q), &tickets(), Some(&prs()));
    assert_eq!(answer.sessions[0].item.as_deref(), Some("3760"));
    assert_eq!(answer.sessions[0].state, ItemState::Open);
}

#[test]
fn the_harness_pr_number_finds_the_pr_of_a_renamed_branch() {
    // The harness still says `claude/x`; the PR's head is `t3754-x`.
    let mut tickets = tickets();
    tickets.open.insert("3754".into());
    let mut prs = prs();
    prs.push(pr(827, "t3754-x", PrState::Merged, "[3754] Peers"));
    let mut q = query("claude/x", "Sessions repository visibility");
    assert!(row_of(&q, &tickets, Some(&prs)).starts_with("none: "));
    q.pr = Some(827);
    assert_eq!(
        row_of(&q, &tickets, Some(&prs)),
        "done: its PR #827 is merged"
    );
}

/// Engine 3767: Shuyi Crew asks about the worktree's own branch.
#[test]
fn the_worktrees_branch_finds_its_pr_with_no_pr_number() {
    let mut prs = prs();
    prs.push(pr(832, "t3739-x", PrState::Merged, "Something"));
    let q = SessionQuery {
        worktree_branch: true,
        ..query("t3739-x", "Something")
    };
    assert_eq!(
        row_of(&q, &tickets(), Some(&prs)),
        "done: its PR #832 is merged"
    );
}

/// The review of engine #862: a session that merged one ticket's PR and
/// went on to another in the same worktree is judged on the worktree's
/// branch alone. The harness's `prNumber` is the merged ticket's.
#[test]
fn a_merged_pr_of_the_harness_branch_never_marks_the_worktrees_ticket_done() {
    let mut prs = prs();
    prs.push(pr(833, "t3739-first", PrState::Merged, "[3739] First"));
    let q = SessionQuery {
        worktree_branch: true,
        pr: Some(833),
        ..query("t3731-next", "First")
    };
    assert_eq!(
        row_of(&q, &tickets(), Some(&prs)),
        "open: ticket 3731 is open, no PR yet"
    );
}

#[test]
fn a_forks_pr_matches_by_number_never_by_branch() {
    let fork = gh_line(
        "700 merged t3730-work-say [3730] Fork",
        "someone/shuyi-engine",
    );
    let prs = parse_prs(&fork, ENGINE).must();
    let expected = Pr {
        head: "t3730-work-say".into(),
        ..pr(700, "", PrState::Merged, "[3730] Fork")
    };
    assert_eq!(prs, [expected]);
    let mut q = query("t3730-work-say", "Say");
    assert_eq!(
        row_of(&q, &tickets(), Some(&prs)),
        "open: ticket 3730 is open, no PR yet"
    );
    q.pr = Some(700);
    assert_eq!(
        row_of(&q, &tickets(), Some(&prs)),
        "done: its PR #700 is merged"
    );
    // On its worktree's own branch, `prNumber` still finds the fork's PR
    // whose head has that branch's name, and not one whose head has
    // another's.
    q.worktree_branch = true;
    assert_eq!(
        row_of(&q, &tickets(), Some(&prs)),
        "done: its PR #700 is merged"
    );
    q.branch = Some("t3730-again".into());
    assert_eq!(
        row_of(&q, &tickets(), Some(&prs)),
        "open: ticket 3730 is open, no PR yet"
    );
}

#[test]
fn unread_prs_make_an_open_ticket_unknown_but_not_a_done_one() {
    let q = query("t3730-say", "Say");
    assert_eq!(
        row_of(&q, &tickets(), None),
        "unknown: ticket 3730 is open, and the pull requests were not read"
    );
    let q = query("t3361-arena-ids", "Arena");
    assert!(row_of(&q, &tickets(), None).starts_with("done: "));
    let q = query("main", "Nothing");
    assert!(row_of(&q, &tickets(), None).starts_with("unknown: no ticket"));
}

#[test]
fn branches_and_pr_titles_name_their_tickets() {
    assert_eq!(branch_ticket("t3754-peers").as_deref(), Some("3754"));
    assert_eq!(
        branch_ticket("claude/t3598-js-coverage-762d17").as_deref(),
        Some("3598")
    );
    assert_eq!(branch_ticket("claude/ticket-3596-naming"), None);
    assert_eq!(
        pr_title_ticket("[1142] Networking").as_deref(),
        Some("1142")
    );
    assert_eq!(
        pr_title_ticket("Ticket 3754: peers").as_deref(),
        Some("3754")
    );
    assert_eq!(
        pr_title_ticket("Tickets 3756, 3757 and 3758: Shuyi Work").as_deref(),
        Some("3756")
    );
    assert_eq!(pr_title_ticket("Game 0933: keys"), None);
    assert_eq!(pr_title_ticket("Post: a devlog"), None);
}

#[test]
fn title_ids_skip_game_ids_pr_numbers_and_longer_runs() {
    assert_eq!(title_ids("[3598] stacked on #8240"), ["3598"]);
    assert_eq!(
        title_ids("game#0265, Game 0334, 12345, a1234, 2001"),
        ["2001"]
    );
}

/// 2026-12-11, in the engine: "Fix the `serde_json` advisories
/// (RUSTSEC-2026-0649/0650/0659)" was left out as ticket 2026, done.
#[test]
fn title_ids_skip_identifiers_and_dates_but_read_ranges() {
    // An advisory's numbers after a `/` are its own too (CodeRabbit on
    // engine #862: `RUSTSEC-2026-0649/3905` read 3905, an open ticket).
    assert_eq!(
        title_ids("advisories (RUSTSEC-2026-0649/0650/3905)"),
        Vec::<String>::new()
    );
    assert_eq!(title_ids("Tickets 3717/3718"), ["3717", "3718"]);
    assert_eq!(
        title_ids("CVE-2026-1234 on 2026-12-05, t3754-peers, 3754-peers, 3754_x"),
        Vec::<String>::new()
    );
    assert_eq!(
        title_ids("Tickets 3717-3718 and 3758"),
        ["3717", "3718", "3758"]
    );
    // A range after the word `game` is the game's, both ends; a word that
    // only ends in `game` is no such word (CodeRabbit on engine #862).
    assert_eq!(
        title_ids("Game 0334-0335, game#0265-0266"),
        Vec::<String>::new()
    );
    assert_eq!(title_ids("Minigame 3730-3731"), ["3730", "3731"]);
    // A known id after the advisory's is still found.
    assert_eq!(
        engine_row(&query("claude/x", "RUSTSEC-2026-0649 for 3730")),
        "open: ticket 3730 is open, no PR yet"
    );
}

// -- Both halves: the engine's 32 sessions --

/// The engine as Shuyi Crew reads it: its worktrees, none its session's
/// own (each listed session's branch is the harness's).
fn engine_repository() -> Repository {
    Repository {
        name: ENGINE.to_owned(),
        worktrees: vec!["D:/shuyi-engine".to_owned(), "E:/wt/hooks".to_owned()],
        ..Repository::default()
    }
}

/// The verdicts on the fixture: Shuyi Crew's rule, this answer, `--me
/// local_3556`.
fn fixture_verdicts() -> Verdicts {
    let sessions: Vec<Session> = serde_json::from_str(FIXTURE).must();
    let repositories = [engine_repository()];
    let asked = announce::queries(&sessions, &repositories, Some("local_3556"));
    let answer = answer(&asked[0], &tickets(), Some(&prs()));
    let rows: BTreeMap<String, SessionItem> = answer
        .sessions
        .into_iter()
        .map(|r| (r.session.clone(), r))
        .collect();
    announce::eligible(&sessions, &repositories, Some("local_3556"), &[Ok(rows)])
}

/// The addresses under `reason` (`None`: told), sorted.
fn under(v: &Verdicts, reason: Option<Reason>) -> Vec<String> {
    let mut addresses: Vec<String> = match reason {
        None => v.tell.iter().map(|l| l.address.clone()).collect(),
        Some(reason) => v
            .left_out
            .iter()
            .filter(|l| l.reason == reason)
            .map(|l| l.line.address.clone())
            .collect(),
    };
    addresses.sort();
    addresses
}

#[test]
fn the_32_sessions_of_2026_12_03_tell_only_open_engine_tickets() {
    let v = fixture_verdicts();
    assert_eq!(v.tell.len() + v.left_out.len() + v.unknown.len(), 32);
    assert_eq!(
        under(&v, None),
        [
            "local_3598",
            "local_3701",
            "local_3708",
            "local_3719",
            "local_3721",
            "local_3730",
            "local_3731",
            "local_3739",
            "local_3752",
            "local_3755"
        ]
    );
    assert_eq!(
        under(&v, Some(Reason::Done)),
        [
            "local_3361",
            "local_3568",
            "local_3596",
            "local_3740",
            "local_3751"
        ]
    );
    let game = under(&v, Some(Reason::AnotherRepository));
    assert_eq!(game.len(), 10);
    assert!(game.iter().all(|a| a.starts_with("local_g")));
    assert_eq!(
        under(&v, Some(Reason::NoItem)),
        [
            "local_adr",
            "local_formal",
            "local_mvp",
            "local_overview",
            "local_research"
        ]
    );
    assert_eq!(under(&v, Some(Reason::Itself)), ["local_3556"]);
    assert_eq!(v.unknown.len(), 1);
    assert_eq!(v.unknown[0].why, "no cwd");
    // Every session told is told at its `local_` id, with its ticket.
    assert!(v.tell.iter().all(|l| l.item.is_some()));
}

// -- The command, over a fake `git` and `gh` --

/// A fake [`Runner`]: each command is written `<dir>: <program> <args>`, and
/// the first answer whose key starts it answers it; any other fails.
struct Fake {
    answers: Vec<(String, Ran)>,
    ran: RefCell<Vec<String>>,
}

fn ok(stdout: &str) -> Ran {
    Ran {
        ok: true,
        code: Some(0),
        stdout: stdout.to_owned(),
        stderr: String::new(),
    }
}

fn failed(stderr: &str) -> Ran {
    Ran {
        ok: false,
        code: Some(1),
        stdout: String::new(),
        stderr: stderr.to_owned(),
    }
}

impl Fake {
    /// The engine at `D:/shuyi-engine`, its PRs answered `prs`.
    fn engine(prs: Ran) -> Self {
        let answers = vec![
            (
                "D:/shuyi-engine: git ls-tree".to_owned(),
                ok(&tree(ENGINE_OPEN, ENGINE_DONE)),
            ),
            (
                "D:/shuyi-engine: git remote get-url origin".to_owned(),
                ok(&format!("https://github.com/{ENGINE}.git\n")),
            ),
            (
                format!("D:/shuyi-engine: gh api --paginate repos/{ENGINE}/pulls"),
                prs,
            ),
        ];
        Self {
            answers,
            ran: RefCell::new(Vec::new()),
        }
    }
}

impl Runner for Fake {
    fn run(&self, dir: &Path, program: &str, args: &[&str]) -> Result<Ran, String> {
        let command = format!("{}: {program} {}", dir.display(), args.join(" "));
        self.ran.borrow_mut().push(command.clone());
        Ok(self
            .answers
            .iter()
            .find(|(key, _)| command.starts_with(key.as_str()))
            .map_or_else(|| failed("not faked"), |(_, answer)| answer.clone()))
    }
}

fn root() -> PathBuf {
    PathBuf::from("D:/shuyi-engine")
}

/// What Shuyi Crew writes on the command's standard input for the
/// fixture's sessions.
fn input() -> String {
    let sessions: Vec<Session> = serde_json::from_str(FIXTURE).must();
    let asked = announce::queries(&sessions, &[engine_repository()], Some("local_3556"));
    serde_json::to_string(&SessionsV1 {
        schema: announce::SESSIONS_SCHEMA.to_owned(),
        sessions: asked[0].clone(),
    })
    .must()
}

/// Each `session: state` of the command's answer.
fn states(out: &str) -> BTreeMap<String, String> {
    let answer: serde_json::Value = serde_json::from_str(out).must();
    let rows = announce::read_answer(&answer).must();
    rows.into_iter()
        .map(|(session, row)| {
            let state = serde_json::to_value(row.state).must();
            (session, state.as_str().must().to_owned())
        })
        .collect()
}

#[test]
fn the_command_answers_each_session_over_git_and_gh() {
    let fork = gh_line(
        "700 merged t3730-work-say [3730] Fork",
        "someone/shuyi-engine",
    );
    let fake = Fake::engine(ok(&(gh_lines(ENGINE_PRS, ENGINE) + &fork + "\n")));
    let (out, warnings) = run(&root(), &input(), &fake).must();
    assert!(warnings.is_empty(), "{warnings:?}");
    let states = states(&out);
    // The 20 sessions in the engine's worktrees: itself and the one with
    // no folder are never asked, nor the game's.
    assert_eq!(states.len(), 20, "{out}");
    let count = |s: &str| states.values().filter(|v| *v == s).count();
    assert_eq!((count("open"), count("done"), count("none")), (10, 5, 5));
    // One paged call for the PRs, whatever the count of sessions.
    let gh = fake
        .ran
        .borrow()
        .iter()
        .filter(|c| c.contains(": gh "))
        .count();
    assert_eq!(gh, 1);
}

#[test]
fn gh_failing_makes_the_open_tickets_unknown_with_one_warning() {
    let fake = Fake::engine(failed("HTTP 401: Bad credentials"));
    let (out, warnings) = run(&root(), &input(), &fake).must();
    let states = states(&out);
    assert_eq!(states["local_3730"], "unknown");
    // A done ticket needs no PR to be done.
    assert_eq!(states["local_3568"], "done");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("Bad credentials"), "{warnings:?}");
}

#[test]
fn no_session_asks_nothing_and_stdin_that_isnt_sessions_v1_is_an_error() {
    let fake = Fake::engine(ok(""));
    let empty = format!(
        r#"{{"schema": "{}", "sessions": []}}"#,
        announce::SESSIONS_SCHEMA
    );
    let (out, _) = run(&root(), &empty, &fake).must();
    assert!(states(&out).is_empty());
    assert!(fake.ran.borrow().is_empty());
    let e = run(&root(), "[]", &fake).err().must();
    assert!(e.contains("shuyi-crew/sessions/v1"), "{e}");
}

/// The fake's porcelain, for a test that wants it: unused by the command,
/// which reads no worktree (Shuyi Crew does).
#[test]
fn the_command_reads_no_worktree() {
    let fake = Fake::engine(ok(&gh_lines(ENGINE_PRS, ENGINE)));
    run(&root(), &input(), &fake).must();
    let mut ran = String::new();
    for c in fake.ran.borrow().iter() {
        let _ = writeln!(ran, "{c}");
    }
    assert!(!ran.contains("worktree"), "{ran}");
}
