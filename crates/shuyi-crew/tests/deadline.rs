//! A call that never returns times out (ticket 0024): a network git call
//! to an `origin` that never answers, a project command that never ends,
//! and a wait for the store's lock while such a call holds it.
//!
//! The stalled `origin` is `git://` on a local port whose listener never
//! accepts: git connects (the system completes the handshake) and waits
//! for an answer that never comes, as on a stalled connection. (The
//! ticket's fake `git` on `PATH` can't be one on Windows, which starts
//! only an `.exe` named `git`; this stalls the real git where a network
//! does.) The command that never ends is this test binary's
//! [`fixture_sleeps_forever`].

use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

/// The resource every write of these projects needs: `rules`, exclusive.
const LISTING: &str = r#"{"resources":[{"id":"rules","exclusive":true,"paths":["rules.txt"]}]}"#;

/// Set for `shuyi-crew`, so the fixture runs only when it runs it.
const FIXTURE: &str = "SHUYI_CREW_DEADLINE_FIXTURE";

/// A command that never ends: it sleeps far past any deadline here.
#[test]
#[ignore = "a fixture command, run by `shuyi-crew`"]
fn fixture_sleeps_forever() {
    if std::env::var_os(FIXTURE).is_none() {
        return;
    }
    std::thread::sleep(Duration::from_secs(300));
}

/// The command line that runs [`fixture_sleeps_forever`].
fn sleeper() -> String {
    let exe = std::env::current_exe().unwrap_or_else(|e| panic!("{e}"));
    format!(
        "\"{}\" --ignored --exact fixture_sleeps_forever",
        exe.display()
    )
}

/// `command`, then `placeholder` in a comment, so the command names it and
/// ignores its value.
fn ignoring(command: &str, placeholder: &str) -> String {
    if cfg!(windows) {
        format!("{command} & rem {placeholder}")
    } else {
        format!("{command} # {placeholder}")
    }
}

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

fn crew_command(dir: &Path, args: &[&str]) -> Command {
    let mut c = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
    c.args(args)
        .current_dir(dir)
        .env(FIXTURE, "1")
        .stdin(Stdio::null());
    c
}

/// Runs `shuyi-crew args` in `dir`, failing the test if it hasn't ended
/// within `secs` seconds: nothing here may hang.
fn crew_within(dir: &Path, args: &[&str], secs: u64) -> Output {
    let child = crew_command(dir, args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    ended_within(child, secs, args)
}

/// `child`'s output once it ends, or a failed test, it stopped, when it
/// hasn't ended within `secs` seconds.
fn ended_within(mut child: Child, secs: u64, what: &[&str]) -> Output {
    let end = Instant::now() + Duration::from_secs(secs);
    while child.try_wait().ok().flatten().is_none() {
        if Instant::now() >= end {
            let _ = child.kill();
            let _ = child.wait();
            panic!("shuyi-crew {what:?} still ran after {secs}s: it hangs");
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    child.wait_with_output().unwrap_or_else(|e| panic!("{e}"))
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = crew_within(dir, args, 120);
    assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// A fresh folder for `name`.
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("deadline")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    dir
}

/// What a project's file sets beside its commands.
struct Project<'a> {
    items: &'a str,
    footprint: &'a str,
    checks: &'a [&'a str],
    deadlines: &'a str,
}

impl Default for Project<'_> {
    fn default() -> Self {
        Self {
            items: "exit 0",
            footprint: "x {id}",
            checks: &[],
            deadlines: "()",
        }
    }
}

/// A repository on `main` in `dir` with `project`'s `shuyi-crew.ron`, a
/// `resources` command that lists [`LISTING`], and a `rules.txt`.
fn repo(dir: &Path, project: &Project<'_>) {
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    let listing = if cfg!(windows) {
        format!("echo {LISTING}")
    } else {
        format!("echo '{LISTING}'")
    };
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: {:?},\n        \
         footprint: {:?},\n        conflicts: \"x {{ids}}\",\n        \
         resources: Some({listing:?}),\n        checks: {:?},\n    ),\n    \
         session: Some((cores: 1, memory_mib: 1, disk_mib: 1)),\n    \
         deadlines: {},\n)\n",
        project.items, project.footprint, project.checks, project.deadlines,
    );
    fs::write(dir.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join("rules.txt"), "one\ntwo\nthree\n").unwrap_or_else(|e| panic!("{e}"));
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
}

/// A worktree of `main_dir` beside it, on a new branch `branch`.
fn worktree(main_dir: &Path, branch: &str) -> PathBuf {
    let path = main_dir.with_file_name(format!(
        "{}-{branch}",
        main_dir
            .file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    ));
    let _ = fs::remove_dir_all(&path);
    git(
        main_dir,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            branch,
            &path.to_string_lossy(),
        ],
    );
    path
}

/// Writes `line` as `rules.txt`'s second line, and stages it.
fn stage_rules(dir: &Path, line: &str) {
    fs::write(dir.join("rules.txt"), format!("one\n{line}\nthree\n"))
        .unwrap_or_else(|e| panic!("{e}"));
    git(dir, &["add", "rules.txt"]);
}

fn events(dir: &Path) -> Vec<Value> {
    ok(dir, &["journal"])
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect()
}

fn of_kind<'a>(events: &'a [Value], kind: &str) -> Vec<&'a Value> {
    events.iter().filter(|e| e["kind"] == kind).collect()
}

/// An `origin` that never answers: a listener, kept open while the test
/// runs, that never accepts. Returns it and its URL.
fn stalled_origin() -> (TcpListener, String) {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("{e}"));
    let port = listener
        .local_addr()
        .unwrap_or_else(|e| panic!("{e}"))
        .port();
    (listener, format!("git://127.0.0.1:{port}/stalled.git"))
}

/// The store's folder of the clone `main` is the main worktree of.
fn store(main: &Path) -> PathBuf {
    main.join(".git").join("shuyi-crew")
}

#[test]
fn a_claim_whose_push_stalls_times_out_and_refuses_the_commit() {
    let (_listener, url) = stalled_origin();
    let main = folder("stalled-claim/repo");
    repo(
        &main,
        &Project {
            deadlines: "(network_git_secs: 2)",
            ..Project::default()
        },
    );
    git(&main, &["remote", "add", "origin", &url]);
    let a = worktree(&main, "a");
    stage_rules(&a, "two, by a");

    let out = crew_within(&a, &["claim", "--staged"], 60);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("timed out after 2s: `git push"), "{err}");
    assert!(err.contains("the commit is refused"), "{err}");
    // Nothing is claimed: no claim event, and no claim held.
    assert_eq!(of_kind(&events(&main), "claim").len(), 0);
    let claims = fs::read_to_string(store(&main).join("claims.ron")).unwrap_or_default();
    assert!(!claims.contains("rules"), "{claims}");
}

#[test]
fn a_journal_call_while_a_stalled_claim_holds_the_lock_never_hangs() {
    let (_listener, url) = stalled_origin();
    let main = folder("stalled-lock/repo");
    repo(
        &main,
        &Project {
            deadlines: "(network_git_secs: 6, lock_wait_secs: 1)",
            ..Project::default()
        },
    );
    git(&main, &["remote", "add", "origin", &url]);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    stage_rules(&a, "two, by a");

    let claim = crew_command(&a, &["claim", "--staged"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    let claimer = claim.id();
    // Once it holds the lock, its record names it.
    let holder = store(&main).join("lock.holder");
    let end = Instant::now() + Duration::from_secs(30);
    while !fs::read_to_string(&holder).is_ok_and(|t| t.starts_with("pid ")) {
        assert!(Instant::now() < end, "the claim never took the lock");
        std::thread::sleep(Duration::from_millis(20));
    }

    // The claim holds the lock for its push's 6 seconds; the journal waits
    // 1 and gives up, naming it (the ticket allows a success too, which
    // these timings rule out).
    let out = crew_within(
        &b,
        &["journal", "rework", "0001", "--caused-by", "0002"],
        30,
    );
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("waited 1s for the store's lock"), "{err}");
    assert!(
        err.contains(&format!("process {claimer} holds it, since ")),
        "the error names the holder's pid and lock time: {err}"
    );

    let out = ended_within(claim, 60, &["claim", "--staged"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stderr(&out).contains("timed out after 6s"), "{out:?}");
    // Let go of: the record is empty again.
    assert_eq!(fs::read_to_string(&holder).unwrap_or_default(), "");
}

#[test]
fn a_sweep_whose_release_stalls_releases_nothing_and_closes_no_start() {
    let main = folder("stalled-sweep/repo");
    repo(
        &main,
        &Project {
            deadlines: "(network_git_secs: 2)",
            ..Project::default()
        },
    );
    // A real `origin` first, so `a`'s claim is a ref there.
    let bare = main.with_file_name("origin.git");
    let _ = fs::remove_dir_all(&bare);
    git(
        &main,
        &["init", "--quiet", "--bare", &bare.to_string_lossy()],
    );
    git(&main, &["remote", "add", "origin", &bare.to_string_lossy()]);
    let a = worktree(&main, "a");
    ok(&a, &["journal", "start", "0001"]);
    stage_rules(&a, "two, by a");
    assert!(ok(&a, &["claim", "--staged"]).contains("claimed  rules"));

    // The run goes away, and `origin` stops answering.
    let (_listener, url) = stalled_origin();
    git(&main, &["remote", "set-url", "origin", &url]);
    git(
        &main,
        &["worktree", "remove", "--force", &a.to_string_lossy()],
    );
    git(&main, &["branch", "--quiet", "-D", "a"]);

    let out = crew_within(&main, &["watch", "--once", "--base", "main"], 60);
    assert!(out.status.success(), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("kept the run on `a`"), "{err}");
    assert!(err.contains("timed out after 2s: `git push"), "{err}");
    let journal = events(&main);
    assert_eq!(of_kind(&journal, "release").len(), 0, "{journal:?}");
    assert_eq!(of_kind(&journal, "outcome-unknown").len(), 0, "{journal:?}");
    let claims = fs::read_to_string(store(&main).join("claims.ron")).unwrap_or_default();
    assert!(claims.contains("rules"), "still held: {claims}");
}

#[test]
fn an_items_command_that_never_ends_fails_the_plan_naming_it() {
    let main = folder("items-sleeps/repo");
    let items = sleeper();
    repo(
        &main,
        &Project {
            items: &items,
            deadlines: "(command_secs: 1)",
            ..Project::default()
        },
    );
    let out = crew_within(&main, &["plan"], 60);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(
        err.contains("timed out after 1s: `commands.items`"),
        "{err}"
    );
}

// Until ticket 0018 holds such an item (`no-footprint`), a footprint
// command that times out fails the plan.
#[test]
fn a_footprint_command_that_never_ends_fails_the_plan_naming_it() {
    let main = folder("footprint-sleeps/repo");
    let footprint = ignoring(&sleeper(), "{id}");
    repo(
        &main,
        &Project {
            items: "echo 0001",
            footprint: &footprint,
            deadlines: "(command_secs: 1)",
            ..Project::default()
        },
    );
    let out = crew_within(&main, &["plan"], 60);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(
        err.contains("timed out after 1s: `commands.footprint`"),
        "{err}"
    );
}

// A check builds: it runs under `checks_secs`, not `command_secs`.
#[test]
fn a_check_that_never_ends_times_out_under_the_checks_deadline() {
    let main = folder("check-sleeps/repo");
    let check = sleeper();
    repo(
        &main,
        &Project {
            checks: &[&check],
            deadlines: "(command_secs: 300, checks_secs: 1)",
            ..Project::default()
        },
    );
    let out = crew_within(&main, &["checks"], 60);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(
        err.contains("timed out after 1s: `commands.checks[0]`"),
        "{err}"
    );
}
