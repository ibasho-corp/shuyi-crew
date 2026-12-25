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

/// How long a test waits for a `shuyi-crew` it started before calling it
/// hung: a guard against a hang, never a time the test means to check.
/// A deadline under test is the project's (`deadlines`), set only for the
/// call it bounds (ticket 0070), and the test reads its error.
const HANG_SECS: u64 = 120;

/// Runs `shuyi-crew args` in `dir`, failing the test if it hasn't ended
/// within [`HANG_SECS`]: nothing here may hang.
fn crew_within(dir: &Path, args: &[&str]) -> Output {
    let child = crew_command(dir, args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    ended_within(child, args)
}

/// `child`'s output once it ends, or a failed test, it stopped, when it
/// hasn't ended within [`HANG_SECS`].
fn ended_within(mut child: Child, what: &[&str]) -> Output {
    let secs = HANG_SECS;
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
    let needle = ["deadline", "::stop("].concat();
    let mut found = Vec::new();
    for (path, text) in test_files() {
        for (n, line) in text.lines().enumerate() {
            if line.contains(&needle) {
                found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
            }
        }
    }
    assert!(
        found.is_empty(),
        "a test stops a `shuyi-crew` with `deadline::stop`, which kills it last: simulate a \
         crash with `crash` (ticket 0069): {found:#?}"
    );
}

/// Every test file of the workspace (`crates/*/tests/*.rs`,
/// `xtask/tests/*.rs`), with its text.
fn test_files() -> Vec<(PathBuf, String)> {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap_or_else(|| panic!("crates/"));
    let mut dirs: Vec<PathBuf> = fs::read_dir(crates)
        .unwrap_or_else(|e| panic!("{e}"))
        .map(|k| k.unwrap_or_else(|e| panic!("{e}")).path().join("tests"))
        .collect();
    if let Some(root) = crates.parent() {
        dirs.push(root.join("xtask").join("tests"));
    }
    let mut all = Vec::new();
    for tests in dirs {
        let Ok(files) = fs::read_dir(&tests) else {
            continue;
        };
        for file in files {
            let path = file.unwrap_or_else(|e| panic!("{e}")).path();
            if path.extension().is_none_or(|e| e != "rs") {
                continue;
            }
            let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
            all.push((path, text));
        }
    }
    assert!(all.len() > 5, "the test files weren't found: {all:?}");
    all
}

/// The whole-number literal opening `rest` (`12`, `2_500`), `None` for a
/// name or an expression.
fn literal(rest: &str) -> Option<u64> {
    let end = rest.find(')')?;
    let arg = rest[..end].replace('_', "");
    arg.parse().ok()
}

// Guard of ticket 0070: a test's window on what it doesn't mean to time
// is a hang guard, not a short wait a loaded machine outlasts. A literal
// `Duration` under a minute that isn't a sleep is a time the test checks,
// and says so, on its line or one of the three above: `// timed: <what>`.
#[test]
fn every_short_window_in_a_test_says_what_it_times() {
    let (secs, millis) = (["from_", "secs("].concat(), ["from_", "millis("].concat());
    let marker = ["// ", "timed:"].concat();
    let mut found = Vec::new();
    for (path, text) in test_files() {
        let lines: Vec<&str> = text.lines().collect();
        for (n, line) in lines.iter().enumerate() {
            let short = |needle: &str, under: u64, from: u64| {
                line.match_indices(needle).any(|(i, _)| {
                    literal(&line[i + needle.len()..]).is_some_and(|v| v >= from && v < under)
                })
            };
            if !(short(&secs, 60, 0) || short(&millis, 60_000, 1_000)) {
                continue;
            }
            let said = lines[n.saturating_sub(3)..=n]
                .iter()
                .any(|l| l.contains(&marker));
            if line.contains("sleep(") || said {
                continue;
            }
            found.push(format!("{}:{}: {}", path.display(), n + 1, line.trim()));
        }
    }
    assert!(
        found.is_empty(),
        "a test bounds a wait by under a minute: wait as long as a hang takes (`HANG_SECS`), \
         read the outcome rather than the clock, or, for a time the test checks, say so with \
         `// timed: <what>` (ticket 0070): {found:#?}"
    );
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = crew_within(dir, args);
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

/// Sets `dir`'s `deadlines` to `deadlines`, committed: a test whose short
/// deadline is for one call sets it just before that call, so the setup
/// before it runs under the defaults (ticket 0070).
fn set_deadlines(dir: &Path, deadlines: &str) {
    let path = dir.join("shuyi-crew.ron");
    let ron = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    let line = ron
        .lines()
        .find(|l| l.trim_start().starts_with("deadlines:"))
        .unwrap_or_else(|| panic!("no deadlines in {ron}"));
    let ron = ron.replace(line, &format!("    deadlines: {deadlines},"));
    fs::write(&path, ron).unwrap_or_else(|e| panic!("{e}"));
    git(dir, &["commit", "--quiet", "-am", "deadlines"]);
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
    // A pre-push hook a claim's push skips, so it has no more time for it
    // (ticket 0198).
    let hooks = main.join(".git").join("own-hooks");
    fs::create_dir_all(&hooks).unwrap_or_else(|e| panic!("{e}"));
    fs::write(hooks.join("pre-push"), "#!/bin/sh\nexit 0\n").unwrap_or_else(|e| panic!("{e}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(hooks.join("pre-push"), fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("{e}"));
    }
    git(
        &main,
        &["config", "core.hooksPath", &hooks.to_string_lossy()],
    );
    let a = worktree(&main, "a");
    stage_rules(&a, "two, by a");

    let out = crew_within(&a, &["claim", "--staged"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("timed out after 2s: `git push"), "{err}");
    assert!(err.contains("`deadlines.network_git_secs`"), "{err}");
    assert!(!err.contains("push_secs"), "{err}");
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
    let end = Instant::now() + Duration::from_secs(HANG_SECS);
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

/// Waits until the store's lock is free, `claim` still running: it has let
/// go of the lock after its first step (ticket 0070).
fn lock_let_go(main: &Path, claim: &mut Child) {
    let lock = fs::OpenOptions::new()
        .write(true)
        .open(store(main).join("lock"))
        .unwrap_or_else(|e| panic!("{e}"));
    let end = Instant::now() + Duration::from_secs(HANG_SECS);
    while lock.try_lock().is_err() {
        assert!(
            claim.try_wait().ok().flatten().is_none(),
            "the claim ended holding the lock"
        );
        assert!(Instant::now() < end, "the claim kept the lock");
        std::thread::sleep(Duration::from_millis(20));
    }
    lock.unlock().unwrap_or_else(|e| panic!("{e}"));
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

    // The lock is free while the push stalls: once the claim has let go of
    // it after writing its pending claim, the journal, which waits 1s at
    // most for it, succeeds. (Its success is the proof: a lock held
    // through the 8-second push fails it at 1s. No clock is read, which a
    // loaded machine's slow start would fail, ticket 0070.)
    lock_let_go(&main, &mut claim);
    let out = crew_within(&b, &["journal", "rework", "0001", "--caused-by", "0002"]);
    assert!(out.status.success(), "{out:?}");

    // The pending claim holds: `b`'s commit of `rules` waits, naming it.
    stage_rules(&b, "two, by b");
    let out = crew_within(&b, &["claim", "--staged"]);
    // No commit is refused for it (ticket 0151).
    assert!(out.status.success(), "{out:?}");
    let err = stderr(&out);
    assert!(
        err.contains("rules (rules.txt) is being claimed by branch `a`"),
        "{err}"
    );
    assert!(err.contains("its push to origin in flight"), "{err}");

    // The push times out: the claim is refused, and holds nothing, pending
    // or not. `b`'s commit claimed its path, never `rules`.
    let out = ended_within(claim, &["claim", "--staged"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stderr(&out).contains("timed out after 8s"), "{out:?}");
    let claims = fs::read_to_string(store(&main).join("claims.ron")).unwrap_or_default();
    assert!(!claims.contains("resource: \"rules\""), "{claims}");
    assert!(!claims.contains("branch: \"a\""), "{claims}");
    assert!(!claims.contains("pending"), "{claims}");
    let journal = events(&main);
    let made = of_kind(&journal, "claim");
    assert_eq!(made.len(), 1, "{made:?}");
    assert_eq!(made[0]["branch"], "b");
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

    let out = crew_within(&a, &["journal", "rework", "0001", "--caused-by", "0003"]);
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

    let out = crew_within(&main, &["watch", "--once", "--base", "main"]);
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

/// A bare `origin` beside `main` whose every push takes `secs` seconds at
/// least: its `pre-receive` hook sleeps.
fn slow_origin(main: &Path, secs: &str) -> PathBuf {
    let bare = main.with_file_name("origin.git");
    let _ = fs::remove_dir_all(&bare);
    git(
        main,
        &["init", "--quiet", "--bare", &bare.to_string_lossy()],
    );
    let hook = bare.join("hooks").join("pre-receive");
    fs::write(&hook, format!("#!/bin/sh\nsleep {secs}\n")).unwrap_or_else(|e| panic!("{e}"));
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
    let bare = slow_origin(&main, "0.3");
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
            ("a", &a, ended_within(one, &["claim", "--staged"])),
            ("b", &b, ended_within(two, &["claim", "--staged"])),
        ];
        // The loser's commit is made too, and says it waits (ticket 0151),
        // once: its later runs find that wait journaled, until its holder
        // releases.
        let holds = |o: &Output| String::from_utf8_lossy(&o.stdout).contains("claimed  rules");
        assert!(
            outs.iter().all(|(_, _, o)| o.status.success()),
            "run {run}: {outs:?}"
        );
        let won: Vec<_> = outs.iter().filter(|(_, _, o)| holds(o)).collect();
        assert_eq!(won.len(), 1, "run {run}: one claim holds: {outs:?}");
        let (winner, dir, _) = won[0];
        let (_, _, lost) = outs
            .iter()
            .find(|(_, _, o)| !holds(o))
            .unwrap_or_else(|| panic!("run {run}: both claims held"));
        let err = stderr(lost);
        assert!(
            err.contains("this branch now waits")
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

// Its claim's push, to an `origin` that answers, runs under the default
// deadline: the 2 seconds are for the stalled release alone (ticket 0070,
// where a loaded machine's local push took longer). Guard: that `origin`
// takes 3 seconds to take a push, so a 2-second deadline set before the
// setup fails it every time, on an idle machine too.
#[test]
fn a_sweep_whose_release_stalls_releases_nothing_and_closes_no_start() {
    let main = folder("stalled-sweep/repo");
    repo(&main, &Project::default());
    // A real `origin` first, so `a`'s claim is a ref there.
    slow_origin(&main, "3");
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
    set_deadlines(&main, "(network_git_secs: 2)");

    let out = crew_within(&main, &["watch", "--once", "--base", "main"]);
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
    let out = crew_within(&main, &["plan"]);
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
    let out = crew_within(&main, &["plan"]);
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
// command that times out fails the plan. `command_secs` bounds the quick
// `items` before it too, so it leaves that a loaded machine's shell start
// (ticket 0070).
#[test]
fn a_footprint_command_that_never_ends_fails_the_plan_naming_it() {
    let main = folder("footprint-sleeps/repo");
    let footprint = ignoring(&sleeper(), "{id}");
    repo(
        &main,
        &Project {
            items: "echo 0001",
            footprint: &footprint,
            deadlines: "(command_secs: 15)",
            ..Project::default()
        },
    );
    let out = crew_within(&main, &["plan"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(
        err.contains("timed out after 15s: `commands.footprint`"),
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
    let out = crew_within(&main, &["checks"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(
        err.contains("timed out after 1s: `commands.checks[0]`"),
        "{err}"
    );
}
