//! `shuyi-crew fix` against real git (ticket 0084): a bare `origin` and
//! two clones, `one` on the branch `t-a` and `two` on `t-b`, of a fixture
//! project, and a clone with no remote whose worktrees share local refs.
//!
//! The fixture's `land.pr_state` reads a git config file the test writes,
//! `pr.<branch> = <state>`, with git itself, so it prints one word on
//! every platform (as `land.rs`'s tests do).

use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use shuyi_crew::fix::{Claim, NotWritten, PREFIX, Refs, ref_name};

const CHECK: &str = "suite::the_copy_matches_its_original";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(
        out.status.success(),
        "git {args:?} in {}: {out:?}",
        dir.display()
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A test's scratch folder, removed when the test ends.
struct Scratch(PathBuf);

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn folder(name: &str) -> Scratch {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("fix-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    Scratch(dir)
}

fn identity(dir: &Path) {
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    git(dir, &["config", "core.autocrlf", "false"]);
}

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    fs::create_dir_all(path.parent().unwrap_or(dir)).unwrap_or_else(|e| panic!("{e}"));
    fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
}

fn commit(dir: &Path, message: &str) {
    git(dir, &["add", "--all"]);
    git(dir, &["commit", "--quiet", "-m", message]);
}

/// The fixture's pull requests: a git config file, `pr.<branch> = <state>`.
struct Prs(PathBuf);

impl Prs {
    fn command(&self) -> String {
        format!("git config --file \"{}\" pr.{{branch}}", self.path())
    }

    /// The fixture's `commands.footprint`: every item's footprint names
    /// nothing, read from the same file.
    fn footprint(&self) -> String {
        format!("git config --file \"{}\" fp.x{{id}}", self.path())
    }

    fn path(&self) -> String {
        self.0.to_string_lossy().replace('\\', "/")
    }

    /// Each branch's pull request's state.
    fn set(&self, states: &[(&str, &str)]) {
        let mut text = "[fp]\n\tx0001 = {\\\"paths\\\":[],\\\"resources\\\":[]}\n[pr]\n".to_owned();
        for (branch, state) in states {
            let _ = writeln!(text, "\t{branch} = {state}");
        }
        fs::write(&self.0, text).unwrap_or_else(|e| panic!("{e}"));
    }
}

/// The fixture's `shuyi-crew.ron`: a footprint naming nothing, and
/// `land.pr_state` reading `prs`.
fn ron(prs: &Prs) -> String {
    format!(
        "(\n    version: 1,\n    commands: (\n        items: \"exit 0\",\n        footprint: \
         {:?},\n        conflicts: \"x {{ids}}\",\n        checks: [\"exit 0\"],\n    ),\n    \
         land: (pr_state: Some({:?})),\n)\n",
        prs.footprint(),
        prs.command()
    )
}

/// The project at `dir`: `main` with the ron and one file.
fn seed(dir: &Path, prs: &Prs) {
    fs::create_dir_all(dir).unwrap_or_else(|e| panic!("{e}"));
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    identity(dir);
    write(dir, "shuyi-crew.ron", &ron(prs));
    write(dir, "a.txt", "a\n");
    commit(dir, "start");
}

/// A bare `origin`, and clones `one` on `t-a` and `two` on `t-b`, each
/// branch pushed. Every pull request is open.
struct World {
    _root: Scratch,
    origin: PathBuf,
    one: PathBuf,
    two: PathBuf,
    prs: Prs,
}

fn world(name: &str) -> World {
    let root = folder(name);
    let origin = root.join("origin.git");
    let prs = Prs(root.join("pr-state"));
    prs.set(&[("t-a", "open"), ("t-b", "open"), ("t-c", "open")]);
    git(
        &root,
        &[
            "init",
            "--quiet",
            "--bare",
            "--initial-branch=main",
            &origin.to_string_lossy(),
        ],
    );
    let seed_dir = root.join("seed");
    seed(&seed_dir, &prs);
    git(
        &seed_dir,
        &["remote", "add", "origin", &origin.to_string_lossy()],
    );
    git(&seed_dir, &["push", "--quiet", "origin", "main"]);
    let clone = |name: &str, branch: &str| {
        git(
            &root,
            &[
                "clone",
                "--quiet",
                "--config",
                "core.autocrlf=false",
                &origin.to_string_lossy(),
                name,
            ],
        );
        let dir = root.join(name);
        identity(&dir);
        git(&dir, &["switch", "--quiet", "-c", branch]);
        git(&dir, &["push", "--quiet", "origin", branch]);
        dir
    };
    let one = clone("one", "t-a");
    let two = clone("two", "t-b");
    World {
        _root: root,
        origin,
        one,
        two,
        prs,
    }
}

fn crew(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn main_of(dir: &Path) -> String {
    git(dir, &["rev-parse", "origin/main"])
}

/// `fix claim CHECK` from `dir`, seen on its `origin/main`.
fn claim(dir: &Path, extra: &[&str]) -> Output {
    let seen = main_of(dir);
    let mut args = vec![
        "fix",
        "claim",
        CHECK,
        "--seen",
        &seen,
        "--why",
        "the copy differs",
    ];
    args.extend(extra);
    crew(dir, &args)
}

fn code(out: &Output) -> Option<i32> {
    out.status.code()
}

#[test]
fn of_two_claims_one_wins_and_the_other_is_taken_naming_the_winner() {
    let w = world("race");
    let first = claim(&w.one, &["--pr", "7"]);
    assert_eq!(code(&first), Some(0), "{first:?}");
    assert!(stdout(&first).contains("claimed"), "{first:?}");
    assert!(stdout(&first).contains("[shuyi-fix]"), "{first:?}");
    let second = claim(&w.two, &[]);
    assert_eq!(code(&second), Some(3), "{second:?}");
    let err = stderr(&second);
    assert!(err.contains("is taken: t-a (#7)"), "{err}");
    assert!(err.contains("fix wait"), "{err}");
    assert!(err.contains("Waits on: #7 (fixes: "), "{err}");
    // The ref is the winner's, on origin.
    let refs = git(&w.origin, &["for-each-ref", "--format=%(refname)", PREFIX]);
    assert_eq!(refs, ref_name(CHECK).unwrap_or_default());
    // A second claim from the owner renews it.
    let again = claim(&w.one, &["--pr", "7"]);
    assert_eq!(code(&again), Some(0), "{again:?}");
    assert!(stdout(&again).contains("renewed"), "{again:?}");
}

#[test]
fn a_claim_from_a_branch_whose_pull_request_merged_is_refused() {
    let w = world("merged");
    w.prs.set(&[("t-a", "merged"), ("t-b", "open")]);
    let out = claim(&w.one, &[]);
    assert_eq!(code(&out), Some(3), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("t-a's pull request merged"), "{err}");
    assert!(err.contains("claim it from a new branch"), "{err}");
    let refs = git(&w.origin, &["for-each-ref", PREFIX]);
    assert!(refs.is_empty(), "{refs}");
}

/// Merges `w.one`'s branch `t-a` into `main` by a merge commit made at `at`
/// (git's date), as its pull request does, and pushes both.
fn merge_t_a(w: &World, at: &str) {
    git(&w.one, &["push", "--quiet", "origin", "t-a"]);
    git(&w.one, &["switch", "--quiet", "--detach", "origin/main"]);
    let out = Command::new("git")
        .args(["merge", "--quiet", "--no-ff", "-m", "merge", "t-a"])
        .current_dir(&w.one)
        .env("GIT_COMMITTER_DATE", at)
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(out.status.success(), "{out:?}");
    git(&w.one, &["push", "--quiet", "origin", "HEAD:main"]);
    git(&w.one, &["fetch", "--quiet", "origin"]);
    git(&w.one, &["switch", "--quiet", "t-a"]);
}

/// Ticket 0215: a run on a branch whose earlier pull request merged before
/// it started claims a fix, with work of its own or none, and the claim is
/// open; once its own pull request merged, it is refused.
#[test]
fn a_run_on_a_branch_merged_before_it_started_claims_until_its_own_merge() {
    let w = world("merged-before");
    write(&w.one, "ticket.md", "the ticket\n");
    commit(&w.one, "ticket");
    merge_t_a(&w, "2026-01-02T03:04:05Z");
    w.prs.set(&[("t-a", "merged"), ("t-b", "open")]);
    let started = crew(&w.one, &["journal", "start", "0001"]);
    assert_eq!(code(&started), Some(0), "{started:?}");

    assert_eq!(code(&claim(&w.one, &[])), Some(0));
    let open = |dir: &Path| {
        let who = stdout(&crew(dir, &["fix", "who", CHECK]));
        assert!(who.contains("open (no pull request yet"), "{who}");
    };
    open(&w.two);
    write(&w.one, "a.txt", "fixed\n");
    commit(&w.one, "fix");
    git(&w.one, &["push", "--quiet", "origin", "t-a"]);
    let renewed = claim(&w.one, &[]);
    assert_eq!(code(&renewed), Some(0), "{renewed:?}");
    open(&w.one);
    open(&w.two);

    merge_t_a(&w, "2099-01-02T03:04:05Z");
    let own = claim(&w.one, &[]);
    assert_eq!(code(&own), Some(3), "{own:?}");
    assert!(
        stderr(&own).contains("t-a's pull request merged"),
        "{own:?}"
    );
    let who = stdout(&crew(&w.two, &["fix", "who", CHECK]));
    assert!(who.contains("landed (its pull request merged)"), "{who}");
}

#[test]
fn who_lists_every_claim_names_one_owner_or_nobody_and_says_stale_and_why() {
    let w = world("who");
    assert_eq!(code(&claim(&w.one, &["--pr", "7"])), Some(0));
    let seen = main_of(&w.two);
    let other = crew(
        &w.two,
        &[
            "fix",
            "claim",
            "suite::another",
            "--seen",
            &seen,
            "--why",
            "flaky",
        ],
    );
    assert_eq!(code(&other), Some(0), "{other:?}");

    let all = crew(&w.two, &["fix", "who"]);
    let text = stdout(&all);
    assert_eq!(text.lines().count(), 2, "{text}");
    assert!(
        text.contains(&format!(
            "{CHECK}: open (its pull request is open); owner t-a (#7)"
        )),
        "{text}"
    );
    assert!(text.contains("suite::another: open"), "{text}");

    let one = crew(&w.two, &["fix", "who", CHECK, "--json"]);
    let json: serde_json::Value =
        serde_json::from_str(&stdout(&one)).unwrap_or_else(|e| panic!("{e}: {one:?}"));
    assert_eq!(json["schema"], "shuyi-crew/fix-who/v1");
    assert_eq!(json["claims"].as_array().map(Vec::len), Some(1));
    assert_eq!(json["claims"][0]["branch"], "t-a");
    assert_eq!(json["claims"][0]["pr"], 7);
    assert_eq!(json["claims"][0]["seen"], main_of(&w.one));
    assert_eq!(json["claims"][0]["standing"], "open");

    let nobody = crew(&w.two, &["fix", "who", "suite::nothing"]);
    assert_eq!(
        stdout(&nobody).trim(),
        "nobody: no session claims suite::nothing"
    );

    w.prs.set(&[("t-a", "closed"), ("t-b", "open")]);
    let stale = stdout(&crew(&w.two, &["fix", "who", CHECK]));
    assert!(
        stale.contains("stale (its pull request closed unmerged)"),
        "{stale}"
    );
}

#[test]
fn a_stale_claim_is_taken_over_and_an_open_one_is_not() {
    let w = world("takeover");
    assert_eq!(code(&claim(&w.one, &["--pr", "7"])), Some(0));
    w.prs.set(&[("t-a", "closed"), ("t-b", "open")]);
    let took = claim(&w.two, &["--pr", "8"]);
    assert_eq!(code(&took), Some(0), "{took:?}");
    assert!(
        stdout(&took).contains("took over suite::the_copy_matches_its_original from t-a (#7) (stale: its pull request closed unmerged) for t-b (#8)"),
        "{took:?}"
    );
    // t-b's claim is open: t-a, its branch's pull request closed, can't
    // take it back.
    let back = claim(&w.one, &[]);
    assert_eq!(code(&back), Some(3), "{back:?}");
    assert!(stderr(&back).contains("is taken: t-b (#8)"), "{back:?}");
}

#[test]
fn of_two_leased_takeovers_one_wins_and_a_renewal_first_makes_a_takeover_fail() {
    let w = world("lease");
    assert_eq!(code(&claim(&w.one, &[])), Some(0));
    let name = ref_name(CHECK).unwrap_or_default();
    let refs_of = |dir: &Path| Refs::new(dir).unwrap_or_else(|e| panic!("{e}"));
    let (a, b) = (refs_of(&w.one), refs_of(&w.two));
    let old = b
        .get(&name)
        .unwrap_or_else(|e| panic!("{e}"))
        .unwrap_or_default();
    let mine = |branch: &str| Claim {
        check: CHECK.to_owned(),
        branch: branch.to_owned(),
        item: None,
        pr: None,
        seen: main_of(&w.one),
        why: "w".to_owned(),
        gave_up: false,
    };
    // Two takers read the same old claim: one wins.
    let by_b = b.commit(&mine("t-b")).unwrap_or_else(|e| panic!("{e}"));
    let by_c = b.commit(&mine("t-c")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(b.replace(&name, &old, &by_b), Ok(()));
    assert_eq!(b.replace(&name, &old, &by_c), Err(NotWritten::Lost));
    // The owner renews before a taker that read the older claim: the
    // taker loses.
    let renewed = a.commit(&mine("t-a")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(a.replace(&name, &by_b, &renewed), Ok(()));
    let late = b.commit(&mine("t-b")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(b.replace(&name, &by_b, &late), Err(NotWritten::Lost));
    assert_eq!(b.delete(&name, &by_b), Err(NotWritten::Lost));
    let (claim, _) = b.read(&renewed).unwrap_or_else(|| panic!("unreadable"));
    assert_eq!(claim.branch, "t-a");
}

#[test]
fn release_is_the_owners_and_landed_needs_its_commit_on_main() {
    let w = world("release");
    assert_eq!(code(&claim(&w.one, &[])), Some(0));
    // Not the owner.
    let theirs = crew(&w.two, &["fix", "release", CHECK, "--gave-up"]);
    assert_eq!(code(&theirs), Some(3), "{theirs:?}");
    assert!(
        stderr(&theirs).contains("only its owner releases it"),
        "{theirs:?}"
    );
    // A commit of the branch, not on main.
    write(&w.one, "a.txt", "fixed\n");
    commit(&w.one, "fix");
    let head = git(&w.one, &["rev-parse", "HEAD"]);
    let early = crew(&w.one, &["fix", "release", CHECK, "--landed", &head]);
    assert_eq!(code(&early), Some(3), "{early:?}");
    assert!(
        stderr(&early).contains("is not on origin/main"),
        "{early:?}"
    );
    // Landed: the ref goes.
    git(&w.one, &["push", "--quiet", "origin", "HEAD:main"]);
    let landed = crew(&w.one, &["fix", "release", CHECK, "--landed", &head]);
    assert_eq!(code(&landed), Some(0), "{landed:?}");
    let refs = git(&w.origin, &["for-each-ref", PREFIX]);
    assert!(refs.is_empty(), "{refs}");
    let again = crew(&w.one, &["fix", "release", CHECK, "--gave-up"]);
    assert_eq!(code(&again), Some(3), "{again:?}");
}

#[test]
fn wait_returns_when_the_fix_lands_when_it_goes_stale_and_when_nobody_holds_it() {
    let w = world("wait");
    let wait = |dir: &Path| crew(dir, &["fix", "wait", CHECK, "--timeout", "1"]);

    // Nobody: claim it.
    let nobody = wait(&w.two);
    assert_eq!(code(&nobody), Some(5), "{nobody:?}");
    assert!(stdout(&nobody).contains("next: claim it"), "{nobody:?}");

    // Open: the timeout ends it.
    assert_eq!(code(&claim(&w.one, &["--pr", "7"])), Some(0));
    let open = wait(&w.two);
    assert_eq!(code(&open), Some(4), "{open:?}");

    // The owner gave up: stale, claim it.
    let gave_up = crew(&w.one, &["fix", "release", CHECK, "--gave-up"]);
    assert_eq!(code(&gave_up), Some(0), "{gave_up:?}");
    let stale = wait(&w.two);
    assert_eq!(code(&stale), Some(5), "{stale:?}");
    assert!(stdout(&stale).contains("its owner gave up"), "{stale:?}");

    // Claimed again, and its branch's fix reaches main: landed, exit 0.
    assert_eq!(code(&claim(&w.one, &["--pr", "7"])), Some(0));
    write(&w.one, "a.txt", "fixed\n");
    commit(&w.one, "fix");
    git(&w.one, &["push", "--quiet", "origin", "t-a"]);
    git(&w.one, &["push", "--quiet", "origin", "t-a:main"]);
    let landed = wait(&w.two);
    assert_eq!(code(&landed), Some(0), "{landed:?}");
    let text = stdout(&landed);
    assert!(text.contains("landed: "), "{text}");
    assert!(text.contains("its branch is on main"), "{text}");
    assert!(text.contains("git merge origin/main"), "{text}");
}

/// The guard for defect 1: a session that starts after a claim learns it
/// at its own announce, with no message.
#[test]
fn a_session_announcing_after_a_claim_lists_it_in_its_text_and_json() {
    let w = world("announce");
    assert_eq!(code(&claim(&w.one, &["--pr", "7"])), Some(0));
    let json = crew(&w.two, &["announce", "0001", "--json"]);
    assert_eq!(code(&json), Some(0), "{json:?}");
    let value: serde_json::Value =
        serde_json::from_str(&stdout(&json)).unwrap_or_else(|e| panic!("{e}: {json:?}"));
    assert_eq!(value["fixes"][0]["check"], CHECK);
    assert_eq!(value["fixes"][0]["branch"], "t-a");
    assert_eq!(value["fixes"][0]["pr"], 7);
    // The claim is a fact, not a peer's text: the message has no line for it.
    assert!(
        !value["message"]
            .as_str()
            .unwrap_or_default()
            .contains(CHECK)
    );
    let text = stdout(&crew(&w.two, &["announce", "0001"]));
    assert!(text.contains("fixes on main (1), each claimed"), "{text}");
    assert!(text.contains(&format!("  {CHECK}: open")), "{text}");
}

/// A worktree of `w.one`'s clone on a new branch, its run started for
/// `item`.
fn start_run(w: &World, branch: &str, item: &str) -> PathBuf {
    let dir = w.one.with_file_name(branch);
    let path = dir.to_string_lossy().into_owned();
    let args = ["worktree", "add", "--quiet", "-b", branch, &path, "main"];
    git(&w.one, &args);
    let started = crew(&dir, &["journal", "start", item]);
    assert_eq!(code(&started), Some(0), "{started:?}");
    dir
}

/// What `inbox` prints in `dir`, marking it read.
fn inbox(dir: &Path) -> String {
    let out = crew(dir, &["inbox"]);
    assert_eq!(code(&out), Some(0), "{out:?}");
    stdout(&out)
}

/// Ticket 0168: a run live when another claims a fix reads it, one that
/// starts while it is open too, and one that starts once it is released
/// doesn't.
#[test]
fn a_fix_claim_reaches_the_live_runs_and_those_that_start_while_it_is_open() {
    let w = world("inbox");
    let own = crew(&w.one, &["journal", "start", "0001"]);
    assert_eq!(code(&own), Some(0), "{own:?}");
    let live = start_run(&w, "t-live", "0002");
    assert_eq!(code(&claim(&w.one, &["--pr", "7"])), Some(0));
    let claimed = format!("fix claimed by 0001 (`t-a`): {CHECK}");
    let text = inbox(&live);
    assert!(text.contains(&claimed), "{text}");
    assert!(!inbox(&live).contains(CHECK), "read once");
    assert!(!inbox(&w.one).contains(CHECK), "never its own");

    let later = start_run(&w, "t-later", "0003");
    let status = stdout(&crew(&later, &["status", "--json"]));
    assert!(status.contains("\"unread\":1"), "{status}");
    let text = inbox(&later);
    assert!(text.contains(&claimed), "{text}");

    let head = main_of(&w.one);
    let released = crew(&w.one, &["fix", "release", CHECK, "--landed", &head]);
    assert_eq!(code(&released), Some(0), "{released:?}");
    let last = start_run(&w, "t-last", "0004");
    assert_eq!(inbox(&last).trim(), "nothing unread");
    for dir in [&live, &later] {
        let text = inbox(dir);
        let want = format!("fix released by 0001 (`t-a`), landed: {CHECK}");
        assert!(text.contains(&want), "{text}");
    }
}

/// Ticket 0168: a claim gone stale with no release, or given up, reaches
/// no run that starts afterwards.
#[test]
fn a_stale_fix_claim_reaches_no_run_that_starts_afterwards() {
    let w = world("inbox-stale");
    let live = start_run(&w, "t-live", "0002");
    assert_eq!(code(&claim(&w.one, &["--pr", "7"])), Some(0));
    w.prs.set(&[("t-a", "closed")]);
    let later = start_run(&w, "t-later", "0003");
    assert_eq!(inbox(&later).trim(), "nothing unread");
    // Its standing is read at each delivery: open again, it is heard.
    w.prs.set(&[("t-a", "open")]);
    let text = inbox(&later);
    assert!(text.contains("fix claimed by `t-a`"), "{text}");

    let gave_up = crew(&w.one, &["fix", "release", CHECK, "--gave-up"]);
    assert_eq!(code(&gave_up), Some(0), "{gave_up:?}");
    let last = start_run(&w, "t-last", "0004");
    assert_eq!(inbox(&last).trim(), "nothing unread");
    let text = inbox(&live);
    assert!(text.contains("fix given up by `t-a`"), "{text}");
}

#[test]
fn a_clone_without_a_remote_claims_with_local_refs_its_worktrees_share() {
    let root = folder("local");
    let prs = Prs(root.join("pr-state"));
    prs.set(&[("t-a", "open"), ("t-b", "open")]);
    let one = root.join("one");
    seed(&one, &prs);
    git(&one, &["switch", "--quiet", "-c", "t-a"]);
    let two = root.join("two");
    git(
        &one,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "t-b",
            &two.to_string_lossy(),
            "main",
        ],
    );
    let seen = git(&one, &["rev-parse", "main"]);
    let args = ["fix", "claim", CHECK, "--seen", &seen, "--why", "w"];
    let first = crew(&one, &args);
    assert_eq!(code(&first), Some(0), "{first:?}");
    let refs = git(&one, &["for-each-ref", "--format=%(refname)", PREFIX]);
    assert_eq!(refs, ref_name(CHECK).unwrap_or_default());
    let second = crew(&two, &args);
    assert_eq!(code(&second), Some(3), "{second:?}");
    assert!(stderr(&second).contains("is taken: t-a"), "{second:?}");
    let who = stdout(&crew(&two, &["fix", "who"]));
    assert!(who.contains("owner t-a"), "{who}");
}
