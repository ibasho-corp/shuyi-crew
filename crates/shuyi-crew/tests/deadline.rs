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

/// Kills `child`, a `shuyi-crew`, as a crash would (ticket 0069): the
/// process itself first, so it finishes nothing, and only then every
/// process it started, which it never sees end. (`deadline::stop` kills
/// the deepest first, right for a timeout, but a `shuyi-crew` that
/// outlives its `git push` reads the push's death as a failed push and
/// finishes its step.)
fn crash(child: &mut Child) {
    use sysinfo::{Pid, ProcessesToUpdate, System};
    let root = Pid::from_u32(child.id());
    let mut system = System::new().unwrap_or_else(|e| panic!("{e}"));
    // Its tree as it runs, before a kill can orphan any of it.
    let mut tree = vec![root];
    let grow = |system: &System, tree: &mut Vec<Pid>| {
        let mut i = 0;
        while i < tree.len() {
            let parent = tree[i];
            let new: Vec<Pid> = system
                .processes()
                .iter()
                .filter(|(pid, p)| p.parent() == Some(parent) && !tree.contains(pid))
                .map(|(pid, _)| *pid)
                .collect();
            tree.extend(new);
            i += 1;
        }
    };
    system.refresh_processes(ProcessesToUpdate::All, true);
    grow(&system, &mut tree);
    child.kill().unwrap_or_else(|e| panic!("{e}"));
    child.wait().unwrap_or_else(|e| panic!("{e}"));
    // What it started, again until none is left: one may have started
    // another since.
    for _ in 0..10 {
        system.refresh_processes(ProcessesToUpdate::All, true);
        grow(&system, &mut tree);
        let alive: Vec<Pid> = tree
            .iter()
            .skip(1)
            .rev()
            .copied()
            .filter(|pid| system.process(*pid).is_some())
            .collect();
        if alive.is_empty() {
            return;
        }
        for pid in alive {
            if let Some(p) = system.process(pid) {
                p.kill();
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

// Guard of ticket 0069: a test simulates a crash with `crash`, never with
// `deadline::stop`, whose deepest-first order lets the `shuyi-crew`
// finish the step it was to be killed in.
#[test]
fn no_test_simulates_a_crash_with_deadline_stop() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap_or_else(|| panic!("crates/"));
    let needle = ["deadline", "::stop("].concat();
    let mut found = Vec::new();
    for krate in fs::read_dir(crates).unwrap_or_else(|e| panic!("{e}")) {
        let tests = krate.unwrap_or_else(|e| panic!("{e}")).path().join("tests");
        let Ok(files) = fs::read_dir(&tests) else {
            continue;
        };
        for file in files {
            let path = file.unwrap_or_else(|e| panic!("{e}")).path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
            for (n, line) in text.lines().enumerate() {
                if line.contains(&needle) {
                    found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
                }
            }
        }
    }
    assert!(
        found.is_empty(),
        "a test stops a `shuyi-crew` with `deadline::stop`, which kills it last: simulate a \
         crash with `crash` (ticket 0069): {found:#?}"
    );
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

/// Waits until `a`'s claim, spawned as `claim`, has written its pending
/// claim: its first step under the lock is done, and its push runs
/// (ticket 0059). Returns `claims.ron` then.
fn pending_in(main: &Path, claim: &mut Child) -> String {
    let path = store(main).join("claims.ron");
    let end = Instant::now() + Duration::from_secs(60);
    loop {
        let claims = fs::read_to_string(&path).unwrap_or_default();
        if claims.contains("pending: Some(") {
            return claims;
        }
        assert!(
            claim.try_wait().ok().flatten().is_none(),
            "the claim ended before it wrote a pending claim: {claims}"
        );
        assert!(Instant::now() < end, "no pending claim: {claims}");
        std::thread::sleep(Duration::from_millis(20));
    }
}

// Ticket 0059: a claim's push runs outside the store's lock, so another
// worktree's journal call never waits on it; its pending claim holds.
#[test]
fn a_journal_call_while_a_claims_push_stalls_succeeds_at_once() {
    let (_listener, url) = stalled_origin();
    let main = folder("stalled-lock/repo");
    repo(
        &main,
        &Project {
            deadlines: "(network_git_secs: 8, lock_wait_secs: 1)",
            ..Project::default()
        },
    );
    git(&main, &["remote", "add", "origin", &url]);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    stage_rules(&a, "two, by a");

    let mut claim = crew_command(&a, &["claim", "--staged"])
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    let claims = pending_in(&main, &mut claim);
    assert!(claims.contains("version: 2"), "{claims}");
    assert!(claims.contains("op: Claim"), "{claims}");
    assert!(claims.contains(&format!("pid: {}", claim.id())), "{claims}");

    // The lock is free while the push stalls: the journal, which waits 1s
    // at most for it, succeeds at once.
    let asked = Instant::now();
    let out = crew_within(
        &b,
        &["journal", "rework", "0001", "--caused-by", "0002"],
        30,
    );
    assert!(out.status.success(), "{out:?}");
    assert!(
        asked.elapsed() < Duration::from_secs(10),
        "{:?}",
        asked.elapsed()
    );

    // The pending claim holds: `b`'s claim of `rules` is refused, naming it.
    stage_rules(&b, "two, by b");
    let out = crew_within(&b, &["claim", "--staged"], 30);
    // A refusal (ticket 0029).
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let err = stderr(&out);
    assert!(
        err.contains("rules (rules.txt) is being claimed by branch `a`"),
        "{err}"
    );
    assert!(err.contains("its push to origin in flight"), "{err}");

    // The push times out: the claim is refused, and nothing is held, pending or not.
    let out = ended_within(claim, 60, &["claim", "--staged"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stderr(&out).contains("timed out after 8s"), "{out:?}");
    let claims = fs::read_to_string(store(&main).join("claims.ron")).unwrap_or_default();
    assert!(!claims.contains("rules"), "{claims}");
    assert!(!claims.contains("pending"), "{claims}");
    assert_eq!(of_kind(&events(&main), "claim").len(), 0);
}

// Ticket 0024: a wait for the lock is bounded and names the holder (since
// 0059 no claim holds it through a push: the test holds it itself).
#[test]
fn a_journal_call_while_another_process_holds_the_lock_gives_up_naming_it() {
    let main = folder("held-lock/repo");
    repo(
        &main,
        &Project {
            deadlines: "(lock_wait_secs: 1)",
            ..Project::default()
        },
    );
    let a = worktree(&main, "a");
    ok(&a, &["journal", "rework", "0001", "--caused-by", "0002"]);
    let lock = fs::OpenOptions::new()
        .write(true)
        .open(store(&main).join("lock"))
        .unwrap_or_else(|e| panic!("{e}"));
    lock.try_lock().unwrap_or_else(|e| panic!("{e}"));
    fs::write(store(&main).join("lock.holder"), "pid 4242 at 1765843200\n")
        .unwrap_or_else(|e| panic!("{e}"));

    let out = crew_within(
        &a,
        &["journal", "rework", "0001", "--caused-by", "0003"],
        30,
    );
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("waited 1s for the store's lock"), "{err}");
    assert!(
        err.contains("process 4242 holds it, since 1765843200"),
        "the error names the holder's pid and lock time: {err}"
    );
    drop(lock);
    assert_eq!(of_kind(&events(&main), "rework").len(), 1);
}

// Ticket 0059: a claim killed between its steps leaves its pending claim,
// which holds while its process runs; once it is gone, the sweep lets go
// of it with a `release` event.
#[test]
fn a_claim_killed_between_its_steps_is_let_go_of_once_its_process_is_gone() {
    let (_listener, url) = stalled_origin();
    let main = folder("killed-claim/repo");
    repo(
        &main,
        &Project {
            deadlines: "(network_git_secs: 120)",
            ..Project::default()
        },
    );
    git(&main, &["remote", "add", "origin", &url]);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    stage_rules(&a, "two, by a");

    let mut claim = crew_command(&a, &["claim", "--staged"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    pending_in(&main, &mut claim);
    crash(&mut claim);

    // Its ref's delete reaches an `origin` that answers.
    let bare = main.with_file_name("origin.git");
    let _ = fs::remove_dir_all(&bare);
    git(
        &main,
        &["init", "--quiet", "--bare", &bare.to_string_lossy()],
    );
    git(
        &main,
        &["remote", "set-url", "origin", &bare.to_string_lossy()],
    );
    let claims = fs::read_to_string(store(&main).join("claims.ron")).unwrap_or_default();
    assert!(claims.contains("op: Claim"), "still pending: {claims}");

    let out = crew_within(&main, &["watch", "--once", "--base", "main"], 60);
    assert!(out.status.success(), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("pending for `a`"), "{err}");
    let journal = events(&main);
    let released = of_kind(&journal, "release");
    assert_eq!(released.len(), 1, "{journal:?}");
    assert_eq!(released[0]["holder"], "a", "{journal:?}");
    assert!(
        released[0]["why"]
            .as_str()
            .is_some_and(|w| w.contains("its process ended before its claim or release was done")),
        "{journal:?}"
    );
    // The run itself lives: no start of it is closed.
    assert_eq!(of_kind(&journal, "outcome-unknown").len(), 0, "{journal:?}");
    let claims = fs::read_to_string(store(&main).join("claims.ron")).unwrap_or_default();
    assert!(!claims.contains("rules"), "{claims}");

    // `b` claims it now.
    stage_rules(&b, "two, by b");
    assert!(ok(&b, &["claim", "--staged"]).contains("claimed  rules"));
}

/// A bare `origin` beside `main` whose every push takes a while: its
/// `pre-receive` hook sleeps.
fn slow_origin(main: &Path) -> PathBuf {
    let bare = main.with_file_name("origin.git");
    let _ = fs::remove_dir_all(&bare);
    git(
        main,
        &["init", "--quiet", "--bare", &bare.to_string_lossy()],
    );
    let hook = bare.join("hooks").join("pre-receive");
    fs::write(&hook, "#!/bin/sh\nsleep 0.3\n").unwrap_or_else(|e| panic!("{e}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("{e}"));
    }
    git(main, &["remote", "add", "origin", &bare.to_string_lossy()]);
    bare
}

// Ticket 0059: with the pushes outside the lock, the pending claim still
// keeps two worktrees of one clone from both claiming one resource.
#[test]
fn two_claims_of_one_resource_started_together_hold_it_once_over_20_runs() {
    let main = folder("claim-race/repo");
    repo(&main, &Project::default());
    let bare = slow_origin(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    stage_rules(&a, "two, by a");
    stage_rules(&b, "two, by b");
    let claim_refs = || git(&bare, &["for-each-ref", "refs/shuyi-crew/claims/"]);

    for run in 0..20 {
        let spawn = |dir: &Path| {
            crew_command(dir, &["claim", "--staged"])
                .stdout(Stdio::piped())
                .stderr(Stdio::piped())
                .spawn()
                .unwrap_or_else(|e| panic!("{e}"))
        };
        let (one, two) = (spawn(&a), spawn(&b));
        let outs = [
            ("a", &a, ended_within(one, 120, &["claim", "--staged"])),
            ("b", &b, ended_within(two, 120, &["claim", "--staged"])),
        ];
        let won: Vec<_> = outs.iter().filter(|(_, _, o)| o.status.success()).collect();
        assert_eq!(won.len(), 1, "run {run}: one claim holds: {outs:?}");
        let (winner, dir, _) = won[0];
        let (_, _, lost) = outs
            .iter()
            .find(|(_, _, o)| !o.status.success())
            .unwrap_or_else(|| panic!("run {run}: no claim was refused"));
        assert_eq!(
            lost.status.code(),
            Some(3),
            "run {run}: a refusal: {lost:?}"
        );
        let err = stderr(lost);
        assert!(
            err.contains("refused: this write needs what another run holds")
                && (err.contains(&format!(
                    "rules (rules.txt) is being claimed by branch `{winner}`"
                )) || err.contains(&format!(
                    "rules (rules.txt) is held exclusively by branch `{winner}`"
                ))),
            "run {run}: the refusal names `{winner}`: {err}"
        );
        assert_eq!(claim_refs().lines().count(), 1, "run {run}");
        let claims = fs::read_to_string(store(&main).join("claims.ron")).unwrap_or_default();
        assert!(!claims.contains("pending"), "run {run}: {claims}");
        ok(dir, &["release"]);
        assert_eq!(claim_refs(), "", "run {run}");
    }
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

/// A command stopped at its deadline keeps what it wrote to stderr, and
/// its error carries it (ticket 0026): it is written straight into the
/// store, never held in a pipe the stop drops.
#[test]
fn a_command_stopped_at_its_deadline_keeps_its_stderr() {
    let main = folder("items-sleeps-noisy/repo");
    let items = format!("echo waiting on the lock 1>&2 && {}", sleeper());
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
    assert!(err.contains("\nits stderr (all of it in "), "{err}");
    assert!(err.contains("\n  waiting on the lock"), "{err}");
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
