//! The cases of engine ticket 3754, ported with its rule (ticket 0065): one a
//! reason, the order, Windows' paths, and the 32 sessions the engine's
//! harness listed on 2026-12-03, through the command over a fake `git` and
//! `gh`. The ids and slugs are the engine's: the rule knows no repository.

use std::cell::RefCell;
use std::path::{Path, PathBuf};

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
const GAME: &str = "ibasho-corp/visions-of-shuyi";

/// The 32 sessions `ListAgents` showed on 2026-12-03 while 3556 asked "all
/// running sessions", written from the ticket's Context.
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
const GAME_OPEN: &str = "0265 0334 0528 0537 0877 0935 1311 1333 1382";
const GAME_DONE: &str = "1278";
const GAME_PRS: &str = "90 merged t0528-sparks [0528] Sparks";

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

/// A repository as the command reads it.
fn repository(slug: &str, worktrees: &[&str], tickets: &str, prs: &str) -> Repository {
    let mut repository = Repository {
        slug: slug.to_string(),
        worktrees: worktrees.iter().map(|w| (*w).to_string()).collect(),
        prs: Some(parse_prs(&gh_lines(prs, slug), slug).must()),
        listed: slug != ENGINE,
        ..Repository::default()
    };
    add_tickets(&mut repository, tickets);
    repository
}

fn engine() -> Repository {
    let tickets = tree(ENGINE_OPEN, ENGINE_DONE);
    repository(
        ENGINE,
        &["D:/shuyi-engine", "E:/wt/hooks"],
        &tickets,
        ENGINE_PRS,
    )
}

fn game() -> Repository {
    let tickets = tree(GAME_OPEN, GAME_DONE);
    repository(GAME, &["D:/visions-of-shuyi"], &tickets, GAME_PRS)
}

fn pr(number: u32, branch: &str, state: PrState, title: &str) -> Pr {
    Pr {
        number,
        branch: branch.to_string(),
        head: branch.to_string(),
        state,
        title: title.to_string(),
    }
}

fn session(id: &str, cwd: Option<&str>, branch: &str, title: &str) -> Session {
    Session {
        id: Some(id.to_string()),
        cwd: cwd.map(str::to_string),
        branch: Some(branch.to_string()),
        title: Some(title.to_string()),
        ..Session::default()
    }
}

fn fixture() -> Vec<Session> {
    serde_json::from_str(FIXTURE).must()
}

/// The addresses under `reason` (`None`: told).
fn under(report: &Report, reason: Option<Reason>) -> Vec<String> {
    match reason {
        None => report.tell.iter().map(|l| l.address.clone()).collect(),
        Some(reason) => report
            .left_out
            .iter()
            .filter(|l| l.reason == reason)
            .map(|l| l.line.address.clone())
            .collect(),
    }
}

/// Session `a` in `cwd`.
fn at(cwd: &str, branch: &str, title: &str) -> Session {
    session("a", Some(cwd), branch, title)
}

const HERE: &str = "D:/shuyi-engine";

/// `s`'s verdict among `repositories`, `--me local_me`: `tell`, `unknown`
/// or its reason, then why.
fn verdict(s: &Session, repositories: &[Repository]) -> String {
    let report = eligible(
        std::slice::from_ref(s),
        repositories,
        Some("local_me"),
        false,
    );
    let (bucket, why) = match (report.tell.first(), report.unknown.first()) {
        (Some(l), _) => ("tell".to_string(), &l.why),
        (_, Some(l)) => ("unknown".to_string(), &l.why),
        _ => {
            let l = &report.left_out[0];
            (
                serde_json::to_value(l.reason)
                    .must()
                    .as_str()
                    .must()
                    .to_string(),
                &l.line.why,
            )
        }
    };
    format!("{bucket}: {why}")
}

#[test]
fn a_session_on_an_open_ticket_is_told() {
    let s = at(r"D:\shuyi-engine\.claude\worktrees\x", "t3730-say", "Say");
    assert_eq!(
        verdict(&s, &[engine()]),
        "tell: ticket 3730 is open, no PR yet"
    );
}

#[test]
fn a_session_of_another_repository_is_left_out() {
    let s = at(r"D:\visions-of-shuyi", "t0265-dark", "0265: Dark");
    assert!(verdict(&s, &[engine()]).starts_with("another-repository: "));
    // A folder beside the root is another one too.
    let s = at(r"D:\shuyi-engine-old", "t3730-say", "Say");
    assert!(verdict(&s, &[engine()]).starts_with("another-repository: "));
}

#[test]
fn a_session_naming_no_ticket_is_left_out() {
    let s = at(HERE, "main", "ADR-0039, game#0265 and #1234");
    assert!(verdict(&s, &[engine()]).starts_with("no-ticket: "));
}

#[test]
fn a_ticket_in_done_is_left_out() {
    let s = at(HERE, "claude/x", "Conflicts, 3568");
    let done = "done: ticket 3568 is in tickets/done/ on origin/main";
    assert_eq!(verdict(&s, &[engine()]), done);
}

#[test]
fn a_merged_pr_is_done_though_its_ticket_reads_open() {
    let mut repository = engine();
    repository.done.remove("3361");
    repository.open.insert("3361".into());
    let s = at(HERE, "t3361-arena-ids", "Arena");
    assert_eq!(verdict(&s, &[repository]), "done: its PR #808 is merged");
}

#[test]
fn a_closed_pr_is_done() {
    let s = at(HERE, "t3740-pre-push", "Pre-push");
    assert_eq!(verdict(&s, &[engine()]), "done: its PR #800 is closed");
}

#[test]
fn an_open_pr_beside_a_closed_one_is_told() {
    let mut repository = engine();
    let again = pr(830, "t3740-pre-push", PrState::Open, "[3740] Again");
    repository.prs.as_mut().must().push(again);
    let s = at(HERE, "t3740-pre-push", "Pre-push");
    assert_eq!(
        verdict(&s, &[repository]),
        "tell: ticket 3740 is open, PR #830 open"
    );
}

#[test]
fn the_pr_title_names_the_ticket_of_an_unrenamed_branch() {
    let s = at(HERE, "claude/draw-order-d2ce0f", "Draw order");
    let report = eligible(&[s], &[engine()], None, false);
    assert_eq!(report.tell[0].ticket.as_deref(), Some("3760"));
}

#[test]
fn the_harness_pr_number_finds_the_pr_of_a_renamed_branch() {
    // The harness still says `claude/x`; the PR's head is `t3754-x`.
    let mut repository = engine();
    repository.open.insert("3754".into());
    let peers = pr(827, "t3754-x", PrState::Merged, "[3754] Peers");
    repository.prs.as_mut().must().push(peers);
    let mut s = at(HERE, "claude/x", "Sessions repository visibility");
    let repositories = [repository];
    assert!(verdict(&s, &repositories).starts_with("no-ticket: "));
    s.pr = Some(827);
    assert_eq!(verdict(&s, &repositories), "done: its PR #827 is merged");
}

// -- 3767: the worktree's own branch, not the harness's first name --

const OWN: &str = r"D:\shuyi-engine\.claude\worktrees\hooks-1a2b3c";

/// The engine with a worktree at [`OWN`] on `branch`.
fn engine_with_worktree(branch: &str) -> Repository {
    let mut repository = engine();
    repository.worktrees.push(OWN.into());
    repository.branches.insert(normalize(OWN), branch.into());
    repository
}

/// 2026-12-05: five sessions ran at once, each listed on its first
/// `claude/…` name with an app-made title, and each found no peers.
#[test]
fn a_session_alone_in_its_worktree_is_read_on_the_worktrees_branch() {
    let s = at(OWN, "claude/hooks-1a2b3c", "Hooks deliver session messages");
    assert_eq!(
        verdict(&s, &[engine_with_worktree("t3731-hooks")]),
        "tell: ticket 3731 is open, no PR yet"
    );
    // Without the worktree's branch, the same session names no ticket.
    assert!(verdict(&s, &[engine()]).starts_with("no-ticket: "));
}

#[test]
fn a_shared_worktrees_branch_is_no_sessions_own() {
    let repositories = [engine_with_worktree("t3731-hooks")];
    let sessions = [
        session("a", Some(OWN), "claude/hooks-1a2b3c", "Hooks"),
        session("b", Some(OWN), "claude/other-4d5e6f", "Other"),
    ];
    let report = eligible(&sessions, &repositories, None, false);
    assert_eq!(under(&report, Some(Reason::NoTicket)), ["a", "b"]);
    // A session's own `t<NNNN>-` still names its ticket there.
    let sessions = [
        session("a", Some(OWN), "t3755-owner", "Owner"),
        session("b", Some(OWN), "claude/other-4d5e6f", "Other"),
    ];
    let report = eligible(&sessions, &repositories, None, false);
    assert_eq!(under(&report, None), ["a"]);
}

#[test]
fn the_worktrees_branch_finds_its_pr_with_no_pr_number() {
    let mut repository = engine_with_worktree("t3739-x");
    let merged = pr(832, "t3739-x", PrState::Merged, "Something");
    repository.prs.as_mut().must().push(merged);
    let s = at(OWN, "claude/x-1a2b3c", "Something");
    assert_eq!(verdict(&s, &[repository]), "done: its PR #832 is merged");
}

/// The review of #862: a session that merged one ticket's PR and went on to
/// another in the same worktree is judged on the worktree's branch alone.
/// The harness's first branch name, and the `prNumber` it keeps, are the
/// merged ticket's.
#[test]
fn a_merged_pr_of_the_harness_branch_never_marks_the_worktrees_ticket_done() {
    let mut repository = engine_with_worktree("t3731-next");
    let merged = pr(833, "t3739-first", PrState::Merged, "[3739] First");
    repository.prs.as_mut().must().push(merged);
    let mut s = at(OWN, "t3739-first", "First");
    s.pr = Some(833);
    assert_eq!(
        verdict(&s, &[repository]),
        "tell: ticket 3731 is open, no PR yet"
    );
}

#[test]
fn the_porcelain_gives_each_worktree_its_branch() {
    let porcelain = "worktree D:/shuyi-engine\nHEAD 01\nbranch refs/heads/main\n\n\
                     worktree D:/shuyi-engine/.claude/worktrees/a\nHEAD 02\nbranch refs/heads/t3767-x\n\n\
                     worktree E:/b\nHEAD 03\ndetached\n\n";
    let (worktrees, branches) = parse_worktrees(porcelain);
    assert_eq!(
        worktrees,
        [
            "D:/shuyi-engine",
            "D:/shuyi-engine/.claude/worktrees/a",
            "E:/b"
        ]
    );
    assert_eq!(
        branches.get("d:/shuyi-engine").map(String::as_str),
        Some("main")
    );
    assert_eq!(
        branches
            .get("d:/shuyi-engine/.claude/worktrees/a")
            .map(String::as_str),
        Some("t3767-x")
    );
    assert_eq!(branches.get("e:/b"), None);
}

#[test]
fn the_command_reads_a_stale_harness_branch_from_its_worktree() {
    // The harness lists the hooks session on its first name; its worktree,
    // its alone, is on `t3731-hooks`.
    let input = r#"[
        {"sessionId": "local_hooks", "title": "Hooks deliver session messages",
         "cwd": "E:\\wt\\hooks", "branch": "claude/hooks-1a2b3c"}
    ]"#;
    let (out, _) = run(&root(), input, &options(true), &engine_fake()).must();
    let report: serde_json::Value = serde_json::from_str(&out).must();
    assert_eq!(report["tell"][0]["address"], "local_hooks", "{out}");
    assert_eq!(report["tell"][0]["ticket"], "3731");
}

/// 2026-12-04, 2231 → 3598: `SendMessage` refused `ListAgents`' `[a8215c]`.
/// The address is the `sessionId` whenever there is one, even beside a
/// `name`; with neither, the session is `unknown`, never told.
#[test]
fn the_address_is_the_session_id_and_never_empty() {
    let input = r#"[
        {"sessionId": "local_6a527b27", "name": "t3598-js-coverage", "cwd": "D:/shuyi-engine", "branch": "t3598-x"},
        {"name": "t3730-say", "cwd": "D:/shuyi-engine", "branch": "t3730-say"},
        {"title": "No address", "cwd": "D:/shuyi-engine", "branch": "t3731-hooks"}
    ]"#;
    let sessions: Vec<Session> = serde_json::from_str(input).must();
    let report = eligible(&sessions, &[engine()], None, false);
    let told: Vec<&str> = report.tell.iter().map(|l| l.address.as_str()).collect();
    assert_eq!(told, ["local_6a527b27", "t3730-say"]);
    assert!(report.tell.iter().all(|l| !l.address.is_empty()));
    assert_eq!(report.unknown[0].name, "No address");
    assert_eq!(
        report.unknown[0].why,
        "no sessionId or name to message it at"
    );
    // Over the fixture too: every session told is told at its `local_` id.
    let report = eligible(&fixture(), &[engine()], Some("local_3556"), false);
    assert!(report.tell.iter().all(|l| l.address.starts_with("local_")));
}

#[test]
fn itself_is_left_out() {
    let s = session("local_me", Some(HERE), "t3730-say", "Say");
    assert_eq!(verdict(&s, &[engine()]), "itself: this session (--me)");
}

#[test]
fn no_cwd_is_unknown() {
    let mut s = session("a", None, "t3730-say", "Say");
    assert_eq!(verdict(&s, &[engine()]), "unknown: no cwd");
    s.cwd = Some("  ".into());
    assert_eq!(verdict(&s, &[engine()]), "unknown: no cwd");
}

#[test]
fn unread_prs_make_an_open_ticket_unknown() {
    let mut repository = engine();
    repository.prs = None;
    let repositories = [repository];
    let s = at(HERE, "t3730-say", "Say");
    assert!(verdict(&s, &repositories).starts_with("unknown: "));
    // A done ticket needs no PR to be left out.
    let s = at(HERE, "t3361-arena-ids", "Arena");
    assert!(verdict(&s, &repositories).starts_with("done: "));
}

#[test]
fn a_listed_repository_tells_its_open_ticket_not_its_done_ones() {
    let repositories = [engine(), game()];
    let open = at(
        r"D:\visions-of-shuyi\.claude\worktrees\x",
        "t0265-dark",
        "Dark",
    );
    let merged = at("D:/visions-of-shuyi", "t0528-sparks", "Sparks");
    let done = at("D:/visions-of-shuyi", "main", "1278: Chapter acts");
    assert!(verdict(&open, &repositories).starts_with("tell: "));
    assert!(verdict(&merged, &repositories).starts_with("done: "));
    assert!(verdict(&done, &repositories).starts_with("done: "));
    // Its ids are its own: 0265 is no ticket of the engine.
    let crossed = at(HERE, "main", "0265 again");
    assert!(verdict(&crossed, &repositories).starts_with("no-ticket: "));
}

#[test]
fn all_repositories_tells_a_session_of_any_repository() {
    let s = session("a", Some("D:/elsewhere"), "main", "Anything");
    let report = eligible(&[s], &[engine()], None, true);
    assert_eq!(under(&report, None), ["a"]);
    assert!(render(&report).starts_with("other repositories: all, for this run"));
}

#[test]
fn the_output_is_ordered_by_name_then_address() {
    let sessions = [
        session("z", Some("D:/shuyi-engine"), "t3730-a", "B"),
        session("y", Some("D:/shuyi-engine"), "t3731-a", "A"),
        session("x", Some("D:/shuyi-engine"), "t3755-a", "B"),
    ];
    let report = eligible(&sessions, &[engine()], None, false);
    assert_eq!(under(&report, None), ["y", "x", "z"]);
    let mut reversed = sessions.to_vec();
    reversed.reverse();
    assert_eq!(eligible(&reversed, &[engine()], None, false), report);
}

#[test]
fn windows_paths_compare_without_case_or_slashes() {
    assert_eq!(normalize(r"D:\a\b"), normalize("d:/a/b"));
    assert_eq!(normalize(r"\\?\D:\a\b\"), "d:/a/b");
    // Not a drive path: case kept.
    assert_ne!(normalize("/home/A"), normalize("/home/a"));
    let repository = Repository {
        worktrees: vec![r"D:\A\B".into()],
        ..engine()
    };
    assert!(repository_of("d:/a/b/c", std::slice::from_ref(&repository)).is_some());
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

/// 2026-12-11: "Fix the `serde_json` advisories
/// (RUSTSEC-2026-0649/0650/0659)" was left out as ticket 2026, done.
#[test]
fn title_ids_skip_identifiers_and_dates_but_read_ranges() {
    // An advisory's numbers after a `/` are its own too (CodeRabbit on
    // #862: `RUSTSEC-2026-0649/3905` read 3905, an open ticket).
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
    // only ends in `game` is no such word (CodeRabbit on #862).
    assert_eq!(
        title_ids("Game 0334-0335, game#0265-0266"),
        Vec::<String>::new()
    );
    assert_eq!(title_ids("Minigame 3730-3731"), ["3730", "3731"]);
    // A known id after the advisory's is still found.
    let s = at(HERE, "claude/x", "RUSTSEC-2026-0649 for 3730");
    assert_eq!(
        verdict(&s, &[engine()]),
        "tell: ticket 3730 is open, no PR yet"
    );
}

#[test]
fn the_32_sessions_of_2026_12_03_tell_only_open_engine_tickets() {
    let report = eligible(&fixture(), &[engine()], Some("local_3556"), false);
    assert_eq!(
        report.tell.len() + report.left_out.len() + report.unknown.len(),
        32
    );
    let mut told = under(&report, None);
    told.sort();
    assert_eq!(
        told,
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
    let mut done = under(&report, Some(Reason::Done));
    done.sort();
    assert_eq!(
        done,
        [
            "local_3361",
            "local_3568",
            "local_3596",
            "local_3740",
            "local_3751"
        ]
    );
    let game = under(&report, Some(Reason::AnotherRepository));
    assert_eq!(game.len(), 10);
    assert!(game.iter().all(|a| a.starts_with("local_g")));
    assert_eq!(under(&report, Some(Reason::NoTicket)).len(), 5);
    assert_eq!(under(&report, Some(Reason::Itself)), ["local_3556"]);
    assert_eq!(report.unknown.len(), 1);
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
        stdout: stdout.to_string(),
        stderr: String::new(),
    }
}

fn failed(stderr: &str) -> Ran {
    Ran {
        ok: false,
        stdout: String::new(),
        stderr: stderr.to_string(),
    }
}

impl Fake {
    fn new() -> Self {
        Self {
            answers: Vec::new(),
            ran: RefCell::new(Vec::new()),
        }
    }

    fn answer(mut self, key: &str, answer: Ran) -> Self {
        self.answers.push((key.to_string(), answer));
        self
    }

    /// A repository at `root` named `slug`, with `worktrees` (each a root
    /// and the branch it is on), its tickets on `origin/main`, and `prs`
    /// (`gh api`'s lines).
    fn repository(
        self,
        root: &str,
        slug: &str,
        worktrees: &[(&str, &str)],
        tickets: &str,
        prs: Ran,
    ) -> Self {
        let mut list = String::new();
        for (w, branch) in worktrees {
            let _ = write!(
                list,
                "worktree {w}\nHEAD 0123\nbranch refs/heads/{branch}\n\n"
            );
        }
        self.answer(&format!("{root}: git worktree list"), ok(&list))
            .answer(&format!("{root}: git ls-tree"), ok(tickets))
            .answer(
                &format!("{root}: git remote get-url origin"),
                ok(&format!("https://github.com/{slug}.git\n")),
            )
            .answer(
                &format!("{}: gh api --paginate repos/{slug}/pulls", worktrees[0].0),
                prs,
            )
    }

    fn ran(&self) -> Vec<String> {
        self.ran.borrow().clone()
    }
}

impl Runner for Fake {
    fn run(&self, dir: &Path, program: &str, args: &[&str]) -> Result<Ran, String> {
        let command = format!("{}: {program} {}", dir.display(), args.join(" "));
        self.ran.borrow_mut().push(command.clone());
        self.answers
            .iter()
            .find(|(key, _)| command.starts_with(key.as_str()))
            .map_or_else(|| Ok(failed("not faked")), |(_, answer)| Ok(answer.clone()))
    }
}

fn engine_prs() -> Ran {
    // A fork's branch of the same name, merged: not this repository's.
    let fork = gh_line(
        "700 merged t3730-work-say [3730] Fork",
        "someone/shuyi-engine",
    );
    ok(&(gh_lines(ENGINE_PRS, ENGINE) + &fork + "\n"))
}

/// The engine's worktrees in the fake, each on its own branch.
const ENGINE_WORKTREES: &[(&str, &str)] =
    &[("D:/shuyi-engine", "main"), ("E:/wt/hooks", "t3731-hooks")];

fn engine_fake() -> Fake {
    Fake::new().repository(
        "D:/shuyi-engine",
        ENGINE,
        ENGINE_WORKTREES,
        &tree(ENGINE_OPEN, ENGINE_DONE),
        engine_prs(),
    )
}

fn options(json: bool) -> Options {
    Options {
        me: Some("local_3556".to_string()),
        json,
        all_repositories: false,
    }
}

fn root() -> PathBuf {
    PathBuf::from("D:/shuyi-engine")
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
    let mut repository = engine();
    repository.prs = Some(prs.clone());
    let mut s = at(HERE, "t3730-work-say", "Say");
    let repositories = [repository];
    assert_eq!(
        verdict(&s, &repositories),
        "tell: ticket 3730 is open, no PR yet"
    );
    s.pr = Some(700);
    assert_eq!(verdict(&s, &repositories), "done: its PR #700 is merged");
    // In a worktree of its own, `prNumber` still finds the fork's PR whose
    // head has the worktree branch's name (the review of #862), and not one
    // whose head has another's.
    let mut repository = engine_with_worktree("t3730-work-say");
    repository.prs = Some(prs);
    let mut s = at(OWN, "claude/x-1a2b3c", "Say");
    s.pr = Some(700);
    assert_eq!(
        verdict(&s, std::slice::from_ref(&repository)),
        "done: its PR #700 is merged"
    );
    repository
        .branches
        .insert(normalize(OWN), "t3730-again".into());
    assert_eq!(
        verdict(&s, &[repository]),
        "tell: ticket 3730 is open, no PR yet"
    );
}

#[test]
fn the_command_tells_the_32_sessions_apart() {
    let fake = engine_fake();
    let (out, warnings) = run(&root(), FIXTURE, &options(true), &fake).must();
    let report: serde_json::Value = serde_json::from_str(&out).must();
    let told: Vec<&str> = report["tell"]
        .as_array()
        .must()
        .iter()
        .map(|l| l["address"].as_str().must())
        .collect();
    assert_eq!(told.len(), 10, "{out}");
    assert!(!told.contains(&"local_3556"));
    let reasons = |reason: &str| -> Vec<String> {
        report["left_out"]
            .as_array()
            .must()
            .iter()
            .filter(|l| l["reason"] == reason)
            .map(|l| l["address"].as_str().must().to_string())
            .collect()
    };
    let mut done = reasons("done");
    done.sort();
    assert_eq!(
        done,
        [
            "local_3361",
            "local_3568",
            "local_3596",
            "local_3740",
            "local_3751"
        ]
    );
    assert_eq!(reasons("another-repository").len(), 10);
    assert_eq!(report["unknown"].as_array().must().len(), 1);
    // One warning, for the one without a cwd.
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("unknown"));
    // The game's PRs are never asked: it isn't listed.
    assert!(!fake.ran().iter().any(|c| c.contains(GAME)));
}

#[test]
fn the_text_lists_the_told_then_each_reason() {
    let (out, _) = run(&root(), FIXTURE, &options(false), &engine_fake()).must();
    let at = |s: &str| out.find(s).unwrap_or_else(|| panic!("{s} not in\n{out}"));
    assert!(out.starts_with("other repositories: off"));
    assert!(at("tell (10):") < at("left out (21):"));
    assert!(at("another repository (10):") < at("no ticket (5):"));
    assert!(at("no ticket (5):") < at("done (5):"));
    assert!(at("done (5):") < at("itself (1):"));
    assert!(at("itself (1):") < at("unknown (1), not told:"));
    assert!(out.contains("local_3598  3598: web shell JS coverage in CI (stacked on #824): ticket 3598 is open, PR #824 open"));
}

#[test]
fn a_listed_repository_tells_its_open_tickets_and_not_its_merged_ones() {
    let fake = engine_fake()
        .answer(
            "D:/shuyi-engine: git config --local --get-all shuyi-crew.peers.repository",
            ok("D:/visions-of-shuyi\n"),
        )
        .repository(
            "D:/visions-of-shuyi",
            GAME,
            &[("D:/visions-of-shuyi", "main")],
            &tree(GAME_OPEN, GAME_DONE),
            ok(&gh_lines(GAME_PRS, GAME)),
        );
    let (out, warnings) = run(&root(), FIXTURE, &options(false), &fake).must();
    assert!(out.starts_with(&format!(
        "other repositories: {GAME} (shuyi-crew.peers.repository)"
    )));
    assert!(out.contains("local_g0265  0265: Dark floors"), "{out}");
    assert!(out.contains("local_g0334  Enemies close in instead of waiting (game#0334): ticket 0334 is open, no PR yet"), "{out}");
    let left = &out[out.find("left out").must()..];
    assert!(
        left.contains("local_g0528  0528: Hits throw sparks, dust, embers: its PR #90 is merged")
    );
    assert!(
        left.contains(
            "local_g1278  1278: Chapter act requirements: ticket 1278 is in tickets/done/"
        )
    );
    assert_eq!(warnings.len(), 1, "{warnings:?}");
}

#[test]
fn gh_failing_makes_the_open_tickets_unknown_with_one_warning() {
    let fake = Fake::new().repository(
        "D:/shuyi-engine",
        ENGINE,
        ENGINE_WORKTREES,
        &tree(ENGINE_OPEN, ENGINE_DONE),
        failed("HTTP 401: Bad credentials"),
    );
    let (out, warnings) = run(&root(), FIXTURE, &options(true), &fake).must();
    let report: serde_json::Value = serde_json::from_str(&out).must();
    assert!(report["tell"].as_array().must().is_empty(), "{out}");
    assert!(report["unknown"].as_array().must().len() > 1);
    // The PRs' failure, and the unknown ones: each said once.
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(warnings[0].contains("Bad credentials"));
}

#[test]
fn all_repositories_is_said_in_the_json() {
    let mut options = options(true);
    options.all_repositories = true;
    let (out, _) = run(&root(), FIXTURE, &options, &engine_fake()).must();
    let report: serde_json::Value = serde_json::from_str(&out).must();
    assert_eq!(report["all_repositories"], true);
    assert_eq!(report["tell"].as_array().must().len(), 20);
}

#[test]
fn stdin_that_is_no_session_list_is_an_error() {
    let e = run(&root(), "{}", &options(false), &engine_fake())
        .err()
        .must();
    assert!(e.contains("JSON array of sessions"), "{e}");
}

#[test]
fn options_parse() {
    let args = |a: &[&str]| a.iter().map(|s| (*s).to_string()).collect::<Vec<_>>();
    assert_eq!(
        Options::parse(&args(&["--me", "local_x", "--json", "--all-repositories"])),
        Some(Options {
            me: Some("local_x".into()),
            json: true,
            all_repositories: true
        })
    );
    assert_eq!(Options::parse(&args(&["--me"])), None);
    assert_eq!(Options::parse(&args(&["3754"])), None);
}
