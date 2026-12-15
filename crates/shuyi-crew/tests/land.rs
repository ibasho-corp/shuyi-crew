//! `shuyi-crew land` on fixture projects (ticket 3704): git repositories in
//! temporary folders with a version file, a golden, a replay and a
//! `shuyi-crew.ron` of their own, never Shuyi Engine's.
//!
//! The fixture's commands (`renumber`, `bless`, `mechanical`, the checks)
//! are this test binary itself, run with `--ignored --exact fixture_<step>`:
//! the `fixture_*` tests below are its steps, which do nothing unless
//! `SHUYI_CREW_FIXTURE` is set, so they run the same on every platform with
//! no shell script.
//!
//! The fixture project:
//!
//! - `VERSION`, a number: an item that bumps it gets `main`'s plus one
//!   (`renumber`);
//! - `code/*.txt`, its code;
//! - `golden.txt`, a mechanical golden: every line of the code on one line,
//!   which two items changing the code both conflict in; `mechanical`
//!   takes it from `main`, and `bless` writes it again;
//! - `replay.txt`, a semantic set's replay: how many lines the code has.
//!   `bless` checks it and fails with the diff when it moved.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

const FIXTURE: &str = "SHUYI_CREW_FIXTURE";
/// A file the fixture's checks wait for, when set: the test writes it once
/// the other lander is seen waiting.
const GO: &str = "SHUYI_CREW_FIXTURE_GO";
/// When set, the fixture's checks fail, after doing to `origin` what it
/// says (ticket 0038): `fail`, nothing; `push`, pushes to it fail (its push
/// URL a missing path); `offline`, it can't be reached at all; `moved:<commit>`,
/// its land ref is moved to `<commit>`, as another landing would.
const ORIGIN: &str = "SHUYI_CREW_FIXTURE_ORIGIN";

// ---- The fixture's steps ------------------------------------------------

/// Whether a `fixture_*` test runs as a step of a landing.
fn as_step() -> bool {
    std::env::var_os(FIXTURE).is_some()
}

/// The arguments after `name` on the command line.
fn step_args(name: &str) -> Vec<String> {
    let args: Vec<String> = std::env::args().collect();
    let at = args
        .iter()
        .position(|a| a == name)
        .unwrap_or_else(|| panic!("no {name} in {args:?}"));
    args[at + 1..].to_vec()
}

/// The code's lines, its files in name order.
fn code_lines(dir: &Path) -> Vec<String> {
    let mut files: Vec<PathBuf> = fs::read_dir(dir.join("code"))
        .unwrap_or_else(|e| panic!("{e}"))
        .map(|e| e.unwrap_or_else(|e| panic!("{e}")).path())
        .collect();
    files.sort();
    files
        .iter()
        .flat_map(|f| {
            fs::read_to_string(f)
                .unwrap_or_else(|e| panic!("{e}"))
                .lines()
                .map(str::to_owned)
                .collect::<Vec<_>>()
        })
        .collect()
}

fn golden_of(dir: &Path) -> String {
    format!("{}\n", code_lines(dir).join("|"))
}

fn replay_of(dir: &Path) -> String {
    format!("lines: {}\n", code_lines(dir).len())
}

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .replace("\r\n", "\n")
}

/// `VERSION` at `rev`.
fn version_at(rev: &str) -> u32 {
    let out = Command::new("git")
        .args(["show", &format!("{rev}:VERSION")])
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(out.status.success(), "{out:?}");
    String::from_utf8_lossy(&out.stdout)
        .trim()
        .parse()
        .unwrap_or_else(|e| panic!("{e}"))
}

/// `land.renumber {fork} {before} {onto}`: an item whose `VERSION` its
/// branch changed gets `main`'s plus one; one that didn't keeps `main`'s.
#[test]
#[ignore = "a step of the fixture project, run by `land`"]
fn fixture_renumber() {
    if !as_step() {
        return;
    }
    let args = step_args("fixture_renumber");
    let [fork, before, onto] = &args[..] else {
        panic!("renumber takes {{fork}} {{before}} {{onto}}: {args:?}");
    };
    if version_at(before) != version_at(fork) {
        let next = version_at(onto) + 1;
        fs::write("VERSION", format!("{next}\n")).unwrap_or_else(|e| panic!("{e}"));
    }
}

/// `land.bless`: writes the golden again, then checks the replay, failing
/// with its diff when it moved.
#[test]
#[ignore = "a step of the fixture project, run by `land`"]
fn fixture_bless() {
    if !as_step() {
        return;
    }
    let here = Path::new(".");
    // The goldens there are: a project that dropped its golden has none.
    if here.join("golden.txt").exists() {
        fs::write("golden.txt", golden_of(here)).unwrap_or_else(|e| panic!("{e}"));
    }
    let pinned = read(here, "replay.txt");
    let now = replay_of(here);
    assert!(
        pinned == now,
        "the replay moved:\n--- replay.txt (pinned)\n+++ replay (now)\n-{pinned}+{now}"
    );
}

/// `land.mechanical`: of the conflicted paths on its input, the golden and
/// the version.
#[test]
#[ignore = "a step of the fixture project, run by `land`"]
fn fixture_mechanical() {
    if !as_step() {
        return;
    }
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .unwrap_or_else(|e| panic!("{e}"));
    // libtest has written `test fixture_mechanical ... ` with no newline:
    // the paths start on a line of their own.
    println!();
    for path in input.lines().map(str::trim) {
        if path == "golden.txt" || path == "VERSION" {
            println!("{path}");
        }
    }
}

/// `commands.checks`: the golden and the replay are the code's, and the
/// version is a number. With [`GO`] set, it first waits (two minutes at
/// most) for that file, so a landing is still running when the next
/// starts.
#[test]
#[ignore = "a step of the fixture project, run by `land`"]
fn fixture_checks() {
    if !as_step() {
        return;
    }
    let here = Path::new(".");
    if let Ok(how) = std::env::var(ORIGIN) {
        let missing = std::env::current_dir()
            .unwrap_or_else(|e| panic!("{e}"))
            .with_file_name("no-origin.git");
        let missing = missing.to_string_lossy();
        match how.split_once(':') {
            None if how == "fail" => {}
            None if how == "push" => {
                git(here, &["config", "remote.origin.pushurl", &missing]);
            }
            None if how == "offline" => {
                git(here, &["remote", "set-url", "origin", &missing]);
            }
            Some(("moved", commit)) => {
                git(
                    here,
                    &[
                        "push",
                        "--quiet",
                        "--force",
                        "origin",
                        &format!("{commit}:refs/shuyi-crew/land"),
                    ],
                );
            }
            _ => panic!("{ORIGIN}: {how}"),
        }
        panic!("the checks failed, as {ORIGIN} asks");
    }
    if let Some(go) = std::env::var_os(GO) {
        let end = Instant::now() + Duration::from_secs(120);
        while !Path::new(&go).exists() {
            assert!(Instant::now() < end, "no go file: {}", go.display());
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    if here.join("golden.txt").exists() {
        assert_eq!(read(here, "golden.txt"), golden_of(here), "golden.txt");
    }
    assert_eq!(read(here, "replay.txt"), replay_of(here), "replay.txt");
    let version = read(here, "VERSION");
    assert!(version.trim().parse::<u32>().is_ok(), "VERSION: {version}");
}

// ---- Running things -------------------------------------------------------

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

/// `args`, and when they are a state-changing call (`land <item>`), a
/// fresh read id of `dir`'s worker: `charter` run first (ticket 3705).
fn acked(dir: &Path, args: &[&str]) -> Vec<String> {
    let mut all: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    if args.first() == Some(&"land") && args.len() > 1 && !args.contains(&"--break") {
        let out = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
            .arg("charter")
            .current_dir(dir)
            .output()
            .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
        assert!(out.status.success(), "shuyi-crew charter: {out:?}");
        let text = String::from_utf8_lossy(&out.stdout);
        let read = text
            .lines()
            .find_map(|l| l.strip_prefix("read     "))
            .and_then(|l| l.split_whitespace().next())
            .unwrap_or_else(|| panic!("no read id: {text}"));
        all.extend(["--ack".to_owned(), read.to_owned()]);
    }
    all
}

fn crew_command(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
    command
        .args(acked(dir, args))
        .current_dir(dir)
        .env(FIXTURE, "1");
    command
}

fn crew(dir: &Path, args: &[&str]) -> Output {
    crew_command(dir, args)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn spawn(dir: &Path, args: &[&str], go: Option<&Path>) -> Child {
    let mut command = crew_command(dir, args);
    if let Some(go) = go {
        command.env(GO, go);
    }
    command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = crew(dir, args);
    assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n")
}

fn events(dir: &Path) -> Vec<Value> {
    ok(dir, &["journal"])
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect()
}

/// The index of the first event matching `f`.
fn find(events: &[Value], f: impl Fn(&Value) -> bool) -> usize {
    events
        .iter()
        .position(f)
        .unwrap_or_else(|| panic!("no such event in {events:#?}"))
}

fn is(e: &Value, kind: &str, item: &str, field: &str, value: &str) -> bool {
    e["kind"] == kind && e["item"] == item && e[field] == value
}

/// Waits until `dir`'s journal has an event matching `f`.
fn wait_for(dir: &Path, f: impl Fn(&Value) -> bool) {
    let end = Instant::now() + Duration::from_secs(120);
    while !events(dir).iter().any(&f) {
        assert!(Instant::now() < end, "no such event: {:#?}", events(dir));
        std::thread::sleep(Duration::from_millis(100));
    }
}

fn finish(child: Child) -> Output {
    child.wait_with_output().unwrap_or_else(|e| panic!("{e}"))
}

// ---- The fixture project --------------------------------------------------

/// A fresh folder for `name`.
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("land")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    dir
}

fn identity(dir: &Path) {
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    git(dir, &["config", "core.autocrlf", "false"]);
}

/// The command running the fixture's step `name`, then `args`.
fn step(name: &str, args: &str) -> String {
    let exe = std::env::current_exe().unwrap_or_else(|e| panic!("{e}"));
    format!(
        "\"{}\" --ignored --exact --nocapture --test-threads=1 fixture_{name}{args}",
        exe.display()
    )
}

/// The fixture's `shuyi-crew.ron`, landing `to`.
fn ron(to: &str) -> String {
    format!(
        "(\n    version: 1,\n    commands: (\n        items: \"exit 0\",\n        \
         footprint: \"x {{id}}\",\n        conflicts: \"x {{ids}}\",\n        \
         checks: [{checks:?}],\n    ),\n    land: (\n        to: {to},\n        \
         renumber: Some({renumber:?}),\n        bless: Some({bless:?}),\n        \
         mechanical: Some({mechanical:?}),\n    ),\n)\n",
        checks = step("checks", ""),
        renumber = step("renumber", " {fork} {before} {onto}"),
        bless = step("bless", ""),
        mechanical = step("mechanical", ""),
    )
}

/// A repository on `main`: version 1, two code files, their golden and
/// replay, landing `to`.
fn repo(dir: &Path, to: &str) {
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    identity(dir);
    fs::write(dir.join("shuyi-crew.ron"), ron(to)).unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join("VERSION"), "1\n").unwrap_or_else(|e| panic!("{e}"));
    fs::create_dir_all(dir.join("code")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join("code/a.txt"), "a1\na2\n").unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join("code/b.txt"), "b1\nb2\n").unwrap_or_else(|e| panic!("{e}"));
    bless(dir);
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
}

/// Writes the golden and the replay of `dir`'s code.
fn bless(dir: &Path) {
    fs::write(dir.join("golden.txt"), golden_of(dir)).unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join("replay.txt"), replay_of(dir)).unwrap_or_else(|e| panic!("{e}"));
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

/// What an item changes.
#[derive(Default)]
struct Change<'a> {
    /// Bumps `VERSION`, as each item that does bumps it: to its fork's
    /// plus one.
    bump: bool,
    /// A file of its own under `notes/`.
    note: Option<&'a str>,
    /// Code files, written whole; the golden and the replay are blessed
    /// with them, unless `stale_replay`.
    code: &'a [(&'a str, &'a str)],
    /// Leaves `replay.txt` as it was.
    stale_replay: bool,
}

/// Commits `change` in `dir`, on its branch.
fn commit(dir: &Path, change: &Change<'_>) {
    if change.bump {
        let v: u32 = read(dir, "VERSION")
            .trim()
            .parse()
            .unwrap_or_else(|e| panic!("{e}"));
        fs::write(dir.join("VERSION"), format!("{}\n", v + 1)).unwrap_or_else(|e| panic!("{e}"));
    }
    if let Some(note) = change.note {
        fs::create_dir_all(dir.join("notes")).unwrap_or_else(|e| panic!("{e}"));
        fs::write(dir.join("notes").join(note), "note\n").unwrap_or_else(|e| panic!("{e}"));
    }
    for (path, text) in change.code {
        fs::write(dir.join("code").join(path), text).unwrap_or_else(|e| panic!("{e}"));
    }
    if change.stale_replay {
        fs::write(dir.join("golden.txt"), golden_of(dir)).unwrap_or_else(|e| panic!("{e}"));
    } else {
        bless(dir);
    }
    git(dir, &["add", "--all"]);
    git(dir, &["commit", "--quiet", "-m", "item"]);
}

/// An item: a worktree of `main_dir` on `branch` with `change` committed.
fn item(main_dir: &Path, branch: &str, change: &Change<'_>) -> PathBuf {
    let dir = worktree(main_dir, branch);
    commit(&dir, change);
    dir
}

fn version_on(dir: &Path, rev: &str) -> String {
    git(dir, &["show", &format!("{rev}:VERSION")])
}

fn landed(dir: &Path, item: &str) {
    let out = ok(dir, &["land", item]);
    assert!(out.starts_with(&format!("landed {item} on main")), "{out}");
}

// ---- A project landing on its local `main` --------------------------------

#[test]
fn versions_renumber_one_after_another_and_an_item_without_a_bump_keeps_it() {
    let main = folder("versions/repo");
    repo(&main, "LocalMain");
    let bump = |note| Change {
        bump: true,
        note: Some(note),
        ..Change::default()
    };
    let a = item(&main, "a", &bump("a"));
    let b = item(&main, "b", &bump("b"));
    let c = item(
        &main,
        "c",
        &Change {
            note: Some("c"),
            ..Change::default()
        },
    );
    landed(&a, "0001");
    assert_eq!(version_on(&main, "main"), "2");
    landed(&b, "0002");
    assert_eq!(version_on(&main, "main"), "3");
    landed(&c, "0003");
    assert_eq!(version_on(&main, "main"), "3");
    // The main worktree followed, and has every item.
    assert_eq!(read(&main, "VERSION"), "3\n");
    for note in ["a", "b", "c"] {
        assert!(main.join("notes").join(note).exists(), "{note}");
    }

    let journal = events(&main);
    for item in ["0001", "0002", "0003"] {
        let checks = find(&journal, |e| is(e, "land-step", item, "step", "checks"));
        assert_eq!(journal[checks]["ok"], true, "{item}");
        let log = journal[checks]["log"].as_str().unwrap_or_default();
        assert!(Path::new(log).exists(), "{log}");
        find(&journal, |e| is(e, "land-step", item, "step", "merge"));
        find(&journal, |e| is(e, "land-lock", item, "why", "landed"));
    }
    // 0002's renumber committed VERSION 3; 0003's had nothing to commit.
    let renumber = find(&journal, |e| is(e, "land-step", "0002", "step", "renumber"));
    assert!(journal[renumber]["commit"].is_string(), "{journal:#?}");
    let renumber = find(&journal, |e| is(e, "land-step", "0003", "step", "renumber"));
    assert!(journal[renumber]["commit"].is_null(), "{journal:#?}");
}

#[test]
fn a_golden_that_conflicts_is_taken_from_main_reblessed_and_committed() {
    let main = folder("golden/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            code: &[("a.txt", "a1, by a\na2\n")],
            ..Change::default()
        },
    );
    let b = item(
        &main,
        "b",
        &Change {
            code: &[("b.txt", "b1, by b\nb2\n")],
            ..Change::default()
        },
    );
    landed(&a, "0001");
    landed(&b, "0002");
    assert_eq!(read(&main, "golden.txt"), "a1, by a|a2|b1, by b|b2\n");

    let journal = events(&main);
    let rebase = find(&journal, |e| is(e, "land-step", "0002", "step", "rebase"));
    assert_eq!(
        journal[rebase]["paths"],
        serde_json::json!(["golden.txt"]),
        "{journal:#?}"
    );
    let bless = find(&journal, |e| is(e, "land-step", "0002", "step", "bless"));
    let commit = journal[bless]["commit"].as_str().unwrap_or_default();
    assert!(!commit.is_empty(), "{journal:#?}");
    assert_eq!(
        git(&main, &["show", "--name-only", "--format=%s", commit]),
        "shuyi-crew land 0002: bless\n\ngolden.txt"
    );
}

#[test]
fn a_moved_replay_fails_with_its_diff_lets_go_and_the_next_item_lands() {
    let main = folder("replay/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            code: &[("a.txt", "a1\na2\na3\n")],
            ..Change::default()
        },
    );
    let b = item(
        &main,
        "b",
        &Change {
            code: &[("b.txt", "b1\nb2\nb3\n")],
            ..Change::default()
        },
    );
    let c = item(
        &main,
        "c",
        &Change {
            note: Some("c"),
            ..Change::default()
        },
    );
    let b_before = git(&b, &["rev-parse", "HEAD"]);
    landed(&a, "0001");

    // Alone, each passes; together, the code has 6 lines, not the 5 each
    // pinned.
    let out = crew(&b, &["land", "0002"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let e = stderr(&out);
    assert!(e.contains("landing 0002 failed at bless"), "{e}");
    assert!(e.contains("-lines: 5\n+lines: 6"), "{e}");
    assert!(e.contains("the land lock is let go of"), "{e}");
    assert_eq!(git(&b, &["rev-parse", "HEAD"]), b_before);
    assert_eq!(git(&b, &["status", "--porcelain"]), "");

    let journal = events(&main);
    let bless = find(&journal, |e| is(e, "land-step", "0002", "step", "bless"));
    assert_eq!(journal[bless]["ok"], false);
    let log = journal[bless]["log"].as_str().unwrap_or_default();
    let kept = fs::read_to_string(log).unwrap_or_else(|e| panic!("{log}: {e}"));
    assert!(kept.contains("the replay moved"), "{kept}");
    find(&journal, |e| {
        is(e, "land-lock", "0002", "why", "failed at bless")
    });

    landed(&c, "0003");
    assert!(main.join("notes/c").exists());
    assert_eq!(read(&main, "code/b.txt"), "b1\nb2\n");
}

#[test]
fn two_landers_in_one_clone_take_turns() {
    let main = folder("turns/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            bump: true,
            note: Some("a"),
            ..Change::default()
        },
    );
    let b = item(
        &main,
        "b",
        &Change {
            bump: true,
            note: Some("b"),
            ..Change::default()
        },
    );
    // The first landing's checks wait for `go`, written only once the
    // second is seen waiting for the lock.
    let go = main.with_file_name("turns-go");
    let _ = fs::remove_file(&go);
    let first = spawn(&a, &["land", "0001"], Some(&go));
    wait_for(&main, |e| is(e, "land-lock", "0001", "action", "take"));
    let second = spawn(&b, &["land", "0002", "--every", "1"], None);
    wait_for(&main, |e| is(e, "land-lock", "0002", "action", "wait"));
    fs::write(&go, "").unwrap_or_else(|e| panic!("{e}"));
    let (first, second) = (finish(first), finish(second));
    assert!(first.status.success(), "{first:?}");
    assert!(second.status.success(), "{second:?}");

    let journal = events(&main);
    let waited = find(&journal, |e| is(e, "land-lock", "0002", "action", "wait"));
    assert_eq!(journal[waited]["why"], "0001 on a", "{journal:#?}");
    let merged = find(&journal, |e| is(e, "land-step", "0001", "step", "merge"));
    let took = find(&journal, |e| is(e, "land-lock", "0002", "action", "take"));
    let rebased = find(&journal, |e| is(e, "land-step", "0002", "step", "rebase"));
    assert!(merged < took && took < rebased, "{journal:#?}");
    assert_eq!(version_on(&main, "main"), "3");
}

#[test]
fn a_game_pushes_main_only_after_a_floor_answer_and_a_failed_push_stops_nothing() {
    let root = folder("game");
    let main = root.join("repo");
    fs::create_dir_all(&main).unwrap_or_else(|e| panic!("{e}"));
    repo(&main, "LocalMain");
    let nowhere = root.join("no-such-origin.git");
    git(
        &main,
        &["remote", "add", "origin", &nowhere.to_string_lossy()],
    );
    let bump = |note| Change {
        bump: true,
        note: Some(note),
        ..Change::default()
    };
    let a = item(&main, "a", &bump("a"));
    let b = item(&main, "b", &bump("b"));
    landed(&a, "0001");

    let out = crew(&main, &["push-main"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        stderr(&out).contains("waits for the user's floor answer"),
        "{out:?}"
    );
    ok(&main, &["floor", "push-main", "yes"]);
    let out = crew(&main, &["push-main"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        stderr(&out).contains("the local main is as it was"),
        "{out:?}"
    );
    let journal = events(&main);
    let pushes: Vec<&Value> = journal
        .iter()
        .filter(|e| e["kind"] == "push-main")
        .collect();
    assert_eq!(pushes.len(), 2, "{journal:#?}");
    assert_eq!(pushes[0]["state"], "started");
    assert_eq!(pushes[1]["state"], "failed");
    assert_eq!(pushes[0]["commit"], git(&main, &["rev-parse", "main"]));

    // The queue goes on from the local main.
    landed(&b, "0002");
    assert_eq!(version_on(&main, "main"), "3");

    // With an origin there, a yes pushes once; the next push asks again.
    let origin = root.join("origin.git");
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
    git(
        &main,
        &["remote", "set-url", "origin", &origin.to_string_lossy()],
    );
    assert_eq!(crew(&main, &["push-main"]).status.code(), Some(1));
    ok(&main, &["floor", "push-main", "yes"]);
    assert!(ok(&main, &["push-main"]).starts_with("pushed main at "));
    assert_eq!(
        git(&origin, &["rev-parse", "main"]),
        git(&main, &["rev-parse", "main"])
    );
    assert_eq!(crew(&main, &["push-main"]).status.code(), Some(1));
    ok(&main, &["floor", "push-main", "no"]);
    let out = crew(&main, &["push-main"]);
    assert!(stderr(&out).contains("is no"), "{out:?}");
}

#[test]
fn a_push_of_one_branch_uses_only_that_branchs_answers() {
    let root = folder("answers");
    let main = root.join("repo");
    fs::create_dir_all(&main).unwrap_or_else(|e| panic!("{e}"));
    repo(&main, "LocalMain");
    let origin = root.join("origin.git");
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
    git(
        &main,
        &["remote", "add", "origin", &origin.to_string_lossy()],
    );
    // A worktree whose profile lands on `trunk`.
    let trunk = worktree(&main, "trunk");
    let ron = read(&trunk, "shuyi-crew.ron")
        .replace("to: LocalMain,", "to: LocalMain,\n        main: \"trunk\",");
    fs::write(trunk.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));

    ok(&main, &["floor", "push-main", "yes"]);
    ok(&trunk, &["floor", "push-main", "yes"]);
    assert!(ok(&trunk, &["push-main"]).starts_with("pushed trunk at "));
    // Pushing trunk used trunk's yes only: main's is still there, once.
    assert!(ok(&main, &["push-main"]).starts_with("pushed main at "));
    let out = crew(&main, &["push-main"]);
    assert!(
        stderr(&out).contains("waits for the user's floor answer"),
        "{out:?}"
    );
    let out = crew(&trunk, &["push-main"]);
    assert!(
        stderr(&out).contains("waits for the user's floor answer"),
        "{out:?}"
    );
    let journal = events(&main);
    let targets: Vec<&Value> = journal
        .iter()
        .filter(|e| e["kind"] == "push-main" && e["state"] == "pushed")
        .map(|e| &e["target"])
        .collect();
    assert_eq!(targets, [&Value::from("trunk"), &Value::from("main")]);
}

// ---- A project landing by pull request ------------------------------------

/// A bare `origin` and two clones of it, `one` and `two`, landing by pull
/// request.
fn clones(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    clones_with(name, None)
}

/// [`clones`], their `land.pr_state` `pr_state` when given.
fn clones_with(name: &str, pr_state: Option<&str>) -> (PathBuf, PathBuf, PathBuf) {
    let root = folder(name);
    let origin = root.join("origin.git");
    let one = root.join("one");
    fs::create_dir_all(&one).unwrap_or_else(|e| panic!("{e}"));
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
    repo(&one, "PullRequest");
    if let Some(line) = pr_state {
        let ron = read(&one, "shuyi-crew.ron").replacen(
            "    land: (\n",
            &format!("    land: (\n        pr_state: Some({line:?}),\n"),
            1,
        );
        fs::write(one.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
        git(
            &one,
            &["commit", "--quiet", "--all", "--amend", "--no-edit"],
        );
    }
    git(
        &one,
        &["remote", "add", "origin", &origin.to_string_lossy()],
    );
    git(&one, &["push", "--quiet", "origin", "main"]);
    git(
        &root,
        &["clone", "--quiet", &origin.to_string_lossy(), "two"],
    );
    let two = root.join("two");
    identity(&two);
    (origin, one, two)
}

/// `branch` in `clone`, from `origin/main`, with `change` committed.
fn branch(clone: &Path, branch: &str, change: &Change<'_>) {
    git(clone, &["fetch", "--quiet", "origin"]);
    git(clone, &["switch", "--quiet", "-c", branch, "origin/main"]);
    commit(clone, change);
}

/// Merges the pull request of `branch`, as pushed: `origin`'s `main` moves
/// to it.
fn merge_pr(clone: &Path, branch: &str) {
    git(clone, &["fetch", "--quiet", "origin"]);
    git(
        clone,
        &[
            "push",
            "--quiet",
            "origin",
            &format!("refs/remotes/origin/{branch}:refs/heads/main"),
        ],
    );
}

/// The message of the land ref's commit on origin.
fn land_message(clone: &Path) -> String {
    git(
        clone,
        &["fetch", "--quiet", "origin", "refs/shuyi-crew/land"],
    );
    git(clone, &["log", "-1", "--format=%B", "FETCH_HEAD"])
}

/// Rewrites the land ref on origin as taken over by a landing on another
/// machine, which is gone.
fn adopted_elsewhere(clone: &Path) {
    let message = format!(
        "{}\nAdopter-Host: a-machine-that-is-gone\nAdopter-Pid: 1\nAdopter-Started: 1\n",
        land_message(clone)
    );
    let tree = git(clone, &["rev-parse", "FETCH_HEAD^{tree}"]);
    let commit = git(clone, &["commit-tree", &tree, "-m", &message]);
    git(
        clone,
        &[
            "push",
            "--quiet",
            "--force",
            "origin",
            &format!("{commit}:refs/shuyi-crew/land"),
        ],
    );
}

fn land_ref(clone: &Path) -> String {
    git(clone, &["ls-remote", "origin", "refs/shuyi-crew/land"])
}

#[test]
fn two_landers_in_two_clones_wait_for_the_first_pull_request_to_merge() {
    let (origin, one, two) = clones("prs");
    branch(
        &one,
        "a",
        &Change {
            bump: true,
            note: Some("a"),
            ..Change::default()
        },
    );
    branch(
        &two,
        "b",
        &Change {
            bump: true,
            note: Some("b"),
            ..Change::default()
        },
    );
    let out = ok(&one, &["land", "0001"]);
    assert!(out.contains("held until it merges or closes"), "{out}");
    assert_eq!(git(&origin, &["show", "a:VERSION"]), "2");
    assert!(land_ref(&one).contains("refs/shuyi-crew/land"));

    let second = spawn(&two, &["land", "0002", "--every", "1"], None);
    wait_for(&two, |e| is(e, "land-lock", "0002", "action", "wait"));
    merge_pr(&one, "a");
    let second = finish(second);
    assert!(second.status.success(), "{second:?}");

    let journal = events(&two);
    let freed = find(&journal, |e| is(e, "land-lock", "0001", "why", "merged"));
    let took = find(&journal, |e| is(e, "land-lock", "0002", "action", "take"));
    assert!(freed < took, "{journal:#?}");
    // 0002 rebased on a main that has 0001, and renumbered after it.
    assert_eq!(git(&origin, &["show", "b:VERSION"]), "3");
    assert_eq!(git(&origin, &["show", "b:notes/a"]), "note");
    assert!(land_ref(&two).contains("refs/shuyi-crew/land"));
}

#[test]
fn a_pushed_landing_keeps_the_lock_until_its_pull_request_closes() {
    let (_origin, one, two) = clones("kept");
    branch(
        &one,
        "a",
        &Change {
            bump: true,
            note: Some("a"),
            ..Change::default()
        },
    );
    branch(
        &two,
        "c",
        &Change {
            note: Some("c"),
            ..Change::default()
        },
    );
    ok(&one, &["land", "0001"]);

    // Its lander is gone and its checks may be red on the pull request:
    // the lock holds, for any clone.
    let out = crew(&two, &["land", "0003", "--every", "1", "--wait", "2"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stderr(&out).contains("gave up waiting"), "{out:?}");
    assert!(stderr(&out).contains("0001 on `a` (pushed"), "{out:?}");
    let out = crew(&two, &["land", "--break"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(land_ref(&two).contains("refs/shuyi-crew/land"));

    // Its own item lands again (a fix), keeping the lock.
    commit(
        &one,
        &Change {
            note: Some("fix"),
            ..Change::default()
        },
    );
    ok(&one, &["land", "0001"]);
    let journal = events(&one);
    find(&journal, |e| is(e, "land-lock", "0001", "why", "adopted"));

    // A landing on another machine took it over and was lost: its item
    // can't take it over again until a person clears that landing, which
    // leaves the push holding the lock.
    adopted_elsewhere(&one);
    let out = crew(&one, &["land", "0001", "--every", "1", "--wait", "1"]);
    assert!(stderr(&out).contains("gave up waiting"), "{out:?}");
    // Its pull request closes (its branch gone) while that landing may
    // still run: the lock holds all the same.
    git(&one, &["push", "--quiet", "origin", "--delete", "a"]);
    let out = crew(&two, &["land", "0003", "--every", "1", "--wait", "1"]);
    assert!(stderr(&out).contains("gave up waiting"), "{out:?}");
    assert!(land_message(&two).contains("Adopter-Host"));
    // A pull request's project never pushes main itself.
    let out = crew(&two, &["push-main"]);
    assert!(stderr(&out).contains("lands by pull request"), "{out:?}");

    // Cleared by a person, the push's own rule applies: closed, freed.
    let out = ok(&two, &["land", "--break"]);
    assert!(out.contains("its push still holds it"), "{out}");
    assert!(!land_message(&two).contains("Adopter-Host"));
    ok(&two, &["land", "0003"]);
    let journal = events(&two);
    find(&journal, |e| {
        is(e, "land-lock", "0001", "why", "adopter broken")
    });
    find(&journal, |e| is(e, "land-lock", "0001", "why", "closed"));

    // A landing that fails before its push lets go at once.
    merge_pr(&two, "c");
    git(&one, &["fetch", "--quiet", "origin"]);
    git(&one, &["switch", "--quiet", "-c", "d", "origin/main"]);
    commit(
        &one,
        &Change {
            code: &[("a.txt", "a1\na2\na3\n")],
            stale_replay: true,
            ..Change::default()
        },
    );
    let out = crew(&one, &["land", "0004"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stderr(&out).contains("failed at bless"), "{out:?}");
    assert_eq!(land_ref(&one), "");
}

/// The commit `origin`'s land ref is at, if any.
fn land_commit(clone: &Path) -> Option<String> {
    land_ref(clone).split_whitespace().next().map(str::to_owned)
}

/// `land 0001` in `clone`, its checks failing after doing `how` to
/// `origin` ([`ORIGIN`]): its standard error.
fn failed_landing(clone: &Path, how: &str) -> String {
    let out = crew_command(clone, &["land", "0001"])
        .env(ORIGIN, how)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("failed at "), "{err}");
    err
}

/// Runs the git command the message `err` gives, between backticks.
fn given_command(clone: &Path, err: &str) {
    let command = err
        .split('`')
        .find(|s| s.starts_with("git push "))
        .unwrap_or_else(|| panic!("no command in {err}"));
    let args: Vec<&str> = command.split_whitespace().skip(1).collect();
    git(clone, &args);
}

#[test]
fn a_failed_adopted_landing_says_whether_the_earlier_record_is_back() {
    let (origin, one, _two) = clones("adopted-restore");
    branch(
        &one,
        "a",
        &Change {
            bump: true,
            note: Some("a"),
            ..Change::default()
        },
    );
    ok(&one, &["land", "0001"]);
    let earlier = land_commit(&one).unwrap_or_else(|| panic!("no land ref"));
    commit(
        &one,
        &Change {
            note: Some("fix"),
            ..Change::default()
        },
    );

    // `origin` reachable: the earlier push's record is back.
    let err = failed_landing(&one, "fail");
    assert!(err.contains("the earlier push's record is back"), "{err}");
    assert!(!err.contains("git push"), "{err}");
    assert_eq!(land_commit(&one).as_deref(), Some(earlier.as_str()));

    // Pushes refused, the ref still read: it names this landing as its
    // adopter, and the command leased on that takeover puts it back.
    let err = failed_landing(&one, "push");
    let adopting = land_commit(&one).unwrap_or_else(|| panic!("no land ref"));
    assert_ne!(adopting, earlier);
    assert!(land_message(&one).contains("Adopter-Host"));
    assert!(err.contains("could NOT be put back"), "{err}");
    assert!(err.contains(&format!("at {adopting}")), "{err}");
    let lease = format!("--force-with-lease=refs/shuyi-crew/land:{adopting} origin {earlier}:");
    assert!(err.contains(&lease), "{err}");
    git(&one, &["config", "--unset", "remote.origin.pushurl"]);
    given_command(&one, &err);
    assert_eq!(land_commit(&one).as_deref(), Some(earlier.as_str()));

    // `origin` out of reach: the ref can't be read, and the message says
    // what to compare it with.
    let err = failed_landing(&one, "offline");
    assert!(err.contains("can't be read"), "{err}");
    git(
        &one,
        &["remote", "set-url", "origin", &origin.to_string_lossy()],
    );
    let adopting = land_commit(&one).unwrap_or_else(|| panic!("no land ref"));
    assert_ne!(adopting, earlier);
    assert!(err.contains(&format!("still at {adopting}")), "{err}");
    given_command(&one, &err);
    assert_eq!(land_commit(&one).as_deref(), Some(earlier.as_str()));

    // Another landing took the lock meanwhile: it is named, and no command
    // replaces its record.
    let tree = git(&one, &["rev-parse", &format!("{earlier}^{{tree}}")]);
    let other = git(
        &one,
        &[
            "commit-tree",
            &tree,
            "-m",
            "Land refs/shuyi-crew/land\n\nItem: 0009\nBranch: z\nMain: main\nHost: elsewhere\nPid: 7\nStarted: 7\nState: taken\n",
        ],
    );
    let err = failed_landing(&one, &format!("moved:{other}"));
    assert!(err.contains("held by 0009 on `z`"), "{err}");
    assert!(err.contains(&format!("at {other}")), "{err}");
    assert!(err.contains("isn't this landing's to replace"), "{err}");
    assert!(!err.contains("git push"), "{err}");
    assert_eq!(land_commit(&one).as_deref(), Some(other.as_str()));
}

/// The answers of the fixture's `land.pr_state` (ticket 0011): a git
/// config file the test writes, `pr.<branch> = <state>`, read by git
/// itself, so the command prints the one word on every platform.
struct PrAnswers(PathBuf);

impl PrAnswers {
    fn new(root: &Path) -> Self {
        Self(root.join("pr-state"))
    }

    /// The fixture's `land.pr_state`.
    fn command(&self) -> String {
        format!(
            "git config --file \"{}\" pr.{{branch}}",
            self.0.to_string_lossy().replace('\\', "/")
        )
    }

    /// The pull request of `branch` answers `state`; nothing answers for
    /// the others (the command fails).
    fn set(&self, branch: &str, state: &str) {
        fs::write(&self.0, format!("[pr]\n\t{branch} = {state}\n"))
            .unwrap_or_else(|e| panic!("{e}"));
    }
}

/// How many times `what` is in `out`'s standard error.
fn said(out: &Output, what: &str) -> usize {
    stderr(out).matches(what).count()
}

/// A `--wait`, in seconds, room for several looks at a pushed lock (the
/// land ref read, `main` fetched, then `land.pr_state`) on an idle machine.
const READ_WAIT: &str = "5";

/// [`READ_WAIT`] and `land`'s 5-second grace for a command's output: for a
/// look whose command ends at once but leaves its output held, which is
/// read until the grace ends.
const GRACE_READ_WAIT: &str = "10";

/// [`kept`], until a look read the answer and said `what`: a run whose
/// every look was stopped by its time (a loaded machine's slow git) never
/// read it, and is run again, five runs at most (ticket 0037).
fn kept_saying(clone: &Path, item: &str, wait: &str, what: &str) -> Output {
    for _ in 0..5 {
        let out = kept(clone, item, wait);
        let cut = said(&out, "took too long") + said(&out, "answered after its time was up");
        if said(&out, what) > 0 || cut == 0 {
            return out;
        }
    }
    panic!("in five runs, no look said {what:?} before its time was up");
}

/// `land` of `item` in `clone`, looking every second for at most `wait`
/// seconds, gives up: the lock is kept.
fn kept(clone: &Path, item: &str, wait: &str) -> Output {
    let out = crew(clone, &["land", item, "--every", "1", "--wait", wait]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stderr(&out).contains("gave up waiting"), "{out:?}");
    assert!(land_ref(clone).contains("refs/shuyi-crew/land"));
    out
}

#[test]
fn a_projects_pr_state_says_whether_a_pushed_lock_is_merged_or_closed() {
    let root = folder("pr-state");
    let answers = PrAnswers::new(&root);
    let (_origin, one, two) = clones_with("pr-state", Some(&answers.command()));
    branch(
        &one,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    branch(
        &two,
        "c",
        &Change {
            note: Some("c"),
            ..Change::default()
        },
    );
    ok(&one, &["land", "0001"]);

    // An answer it can't read keeps the lock, the error said once however
    // many times it looks.
    fs::write(&answers.0, "").unwrap_or_else(|e| panic!("{e}"));
    let out = kept_saying(&two, "0003", READ_WAIT, "exited with 1");
    // (A look begun just before `--wait` ends is stopped at it, and says
    // so: another error.)
    assert_eq!(said(&out, "exited with 1"), 1, "{out:?}");
    answers.set("a", "draft");
    let out = kept_saying(&two, "0003", READ_WAIT, "printed `draft`");
    assert_eq!(said(&out, "printed `draft`"), 1, "{out:?}");

    // Merged, but `main` hasn't its push: an earlier push merged. Kept,
    // and said why, once.
    answers.set("a", "MERGED");
    let what = "doesn't have its recorded push";
    let out = kept_saying(&two, "0003", READ_WAIT, what);
    assert_eq!(said(&out, what), 1, "{out:?}");

    // Closed, its branch still on origin: freed, and the next item lands.
    answers.set("a", "closed");
    assert!(git(&one, &["ls-remote", "origin", "refs/heads/a"]).contains("refs/heads/a"));
    ok(&two, &["land", "0003"]);
    let journal = events(&two);
    let freed = find(&journal, |e| is(e, "land-lock", "0001", "why", "closed"));
    let took = find(&journal, |e| is(e, "land-lock", "0003", "action", "take"));
    assert!(freed < took, "{journal:#?}");

    // Open keeps it, even with its branch gone from origin.
    git(&one, &["fetch", "--quiet", "origin"]);
    git(&one, &["switch", "--quiet", "-c", "d", "origin/main"]);
    commit(
        &one,
        &Change {
            note: Some("d"),
            ..Change::default()
        },
    );
    git(&two, &["push", "--quiet", "origin", "--delete", "c"]);
    answers.set("c", "open");
    kept(&one, "0004", "2");

    // Merged, `main` having its push: freed as merged.
    git(&two, &["push", "--quiet", "origin", "c:refs/heads/main"]);
    answers.set("c", "merged");
    ok(&one, &["land", "0004"]);
    let journal = events(&one);
    find(&journal, |e| is(e, "land-lock", "0003", "why", "merged"));
    find(&journal, |e| is(e, "land-lock", "0004", "action", "take"));
}

/// A `land.pr_state` running the shell script at `script`, by git's own
/// shell (an alias), so it runs the same on every platform.
fn pr_script(script: &Path) -> String {
    format!(
        "git -c \"alias.pr-state=!sh '{}'\" pr-state {{branch}}",
        script.to_string_lossy().replace('\\', "/")
    )
}

/// `land` in `clone`, its `--wait` (2 seconds) shorter than the 5-second
/// grace, whose `land.pr_state` (`script`) ends at once while something it
/// started holds its output: the look ends at `--wait`, not after the grace.
///
/// Timed from the script's end (the time of a file it writes last) to the
/// program's exit, never by the whole run, whose start and git calls take
/// what a loaded machine makes them take (ticket 0037). No look starts
/// after `--wait`, so the exit follows the look that was cut, whichever
/// look it was. A look that waited the grace out ends more than 5 seconds
/// after the script; one cut at `--wait` ends at most 2 seconds after it
/// began, which leaves 3 seconds for the program to exit. A run whose script
/// didn't end before `--wait` never reached the grace: it is run again.
fn look_ends_at_wait_not_after_the_grace(root: &Path, script: &Path, clone: &Path) {
    let ended = root.join("script-ended");
    let log = root.join("short-wait.log");
    fs::write(
        script,
        format!(
            "(sleep 8; echo more) &\n: > '{}'\necho closed\n",
            ended.to_string_lossy().replace('\\', "/")
        ),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    for _ in 0..5 {
        let _ = fs::remove_file(&ended);
        let mut child = crew_command(clone, &["land", "0003", "--every", "1", "--wait", "2"])
            .stdout(Stdio::null())
            .stderr(fs::File::create(&log).unwrap_or_else(|e| panic!("{e}")))
            .spawn()
            .unwrap_or_else(|e| panic!("{e}"));
        // Read by the process's exit, not its pipes, which what the script
        // left may hold.
        let (status, exited) = loop {
            if let Some(status) = child.try_wait().unwrap_or_else(|e| panic!("{e}")) {
                break (status, SystemTime::now());
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        let said = fs::read_to_string(&log).unwrap_or_default();
        assert_eq!(status.code(), Some(1), "{said}");
        assert!(said.contains("gave up waiting"), "{said}");
        assert!(land_ref(clone).contains("refs/shuyi-crew/land"));
        // Its answer was cut by the end of `--wait`, in the grace: anything
        // else (stopped while running) never reached it.
        if !said.contains("answered after its time was up") {
            continue;
        }
        let ended = fs::metadata(&ended)
            .and_then(|m| m.modified())
            .unwrap_or_else(|e| panic!("the script ended, but: {e}: {said}"));
        let took = exited.duration_since(ended).unwrap_or_default();
        assert!(took < Duration::from_secs(5), "{took:?}: {said}");
        return;
    }
    panic!("in five runs, no look's script ended before `--wait`");
}

#[test]
fn a_pr_state_too_slow_or_cut_short_keeps_the_lock() {
    let root = folder("pr-slow");
    let script = root.join("pr-state.sh");
    let (_origin, one, two) = clones_with("pr-slow", Some(&pr_script(&script)));
    branch(
        &one,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    branch(
        &two,
        "c",
        &Change {
            note: Some("c"),
            ..Change::default()
        },
    );
    // A branch `pr_state` can't be given (all digits, which `gh pr view`
    // reads as a number) is refused before the lock, never pushed.
    git(&two, &["switch", "--quiet", "-c", "123"]);
    let out = crew(&two, &["land", "0005"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        stderr(&out).contains("can't be given to `land.pr_state`"),
        "{out:?}"
    );
    assert_eq!(land_ref(&two), "");
    git(&two, &["switch", "--quiet", "c"]);

    ok(&one, &["land", "0001"]);
    let before = land_message(&one);

    // Its own item, a fix, whose answer (open) comes after `--wait`: it
    // never takes its lock over, and the lookup is stopped.
    commit(
        &one,
        &Change {
            note: Some("fix"),
            ..Change::default()
        },
    );
    fs::write(&script, "sleep 4; echo open\n").unwrap_or_else(|e| panic!("{e}"));
    let out = kept(&one, "0001", "1");
    assert!(stderr(&out).contains("took too long"), "{out:?}");
    assert_eq!(land_message(&one), before);

    // `closed`, but something it started still holds its output past the
    // grace: the answer may go on, and is unread.
    fs::write(&script, "(sleep 8; echo more) &\necho closed\n").unwrap_or_else(|e| panic!("{e}"));
    // (Its `--wait` leaves room for the 5-second grace: an answer read
    // after the limit is unread for that alone.)
    let what = "still held its output";
    let out = kept_saying(&two, "0003", GRACE_READ_WAIT, what);
    assert!(stderr(&out).contains(what), "{out:?}");

    // The same, `--wait` shorter than the grace: the look ends at it, not
    // after the whole grace.
    look_ends_at_wait_not_after_the_grace(&root, &script, &two);

    // `closed`, then more than a lookup's answer may be: unread, and not
    // kept (a waiter's memory is never the command's).
    fs::write(&script, "printf 'closed%5000s\\n' ''\n").unwrap_or_else(|e| panic!("{e}"));
    let what = "printed more than 4096 bytes";
    let out = kept_saying(&two, "0003", READ_WAIT, what);
    assert!(stderr(&out).contains(what), "{out:?}");

    // `closed`, whole: freed.
    fs::write(&script, "echo closed\n").unwrap_or_else(|e| panic!("{e}"));
    ok(&two, &["land", "0003"]);
    find(&events(&two), |e| {
        is(e, "land-lock", "0001", "why", "closed")
    });
}

#[test]
fn a_waiter_past_its_deadline_never_lands_nor_touches_the_worktree() {
    let main = folder("deadline/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    let go = main.with_file_name("deadline-go");
    let _ = fs::remove_file(&go);
    let first = spawn(&a, &["land", "0001"], Some(&go));
    wait_for(&main, |e| is(e, "land-lock", "0001", "action", "take"));
    // A second landing of the same worktree: it waits, gives up, and
    // leaves the first one's work alone.
    let out = crew(&a, &["land", "0001", "--every", "1", "--wait", "1"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let e = stderr(&out);
    assert!(e.contains("gave up waiting"), "{e}");
    assert!(e.contains("nothing was changed"), "{e}");
    fs::write(&go, "").unwrap_or_else(|e| panic!("{e}"));
    let first = finish(first);
    assert!(first.status.success(), "{first:?}");
    assert!(main.join("notes/a").exists());
    let journal = events(&main);
    let takes = journal
        .iter()
        .filter(|e| is(e, "land-lock", "0001", "action", "take"))
        .count();
    assert_eq!(takes, 1, "{journal:#?}");
}

#[test]
fn a_commit_made_while_waiting_stops_the_landing_and_is_kept() {
    let main = folder("moved/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    let b = item(
        &main,
        "b",
        &Change {
            note: Some("b"),
            ..Change::default()
        },
    );
    let go = main.with_file_name("moved-go");
    let _ = fs::remove_file(&go);
    let first = spawn(&a, &["land", "0001"], Some(&go));
    wait_for(&main, |e| is(e, "land-lock", "0001", "action", "take"));
    let second = spawn(&b, &["land", "0002", "--every", "1"], None);
    wait_for(&main, |e| is(e, "land-lock", "0002", "action", "wait"));
    // The user commits on the waiting item's branch.
    commit(
        &b,
        &Change {
            note: Some("b2"),
            ..Change::default()
        },
    );
    let committed = git(&b, &["rev-parse", "HEAD"]);
    fs::write(&go, "").unwrap_or_else(|e| panic!("{e}"));
    let (first, second) = (finish(first), finish(second));
    assert!(first.status.success(), "{first:?}");
    assert_eq!(second.status.code(), Some(1), "{second:?}");
    let e = stderr(&second);
    assert!(
        e.contains("the branch moved while the landing waited"),
        "{e}"
    );
    assert!(e.contains("nothing was changed"), "{e}");
    assert_eq!(git(&b, &["rev-parse", "HEAD"]), committed);
    assert_eq!(git(&b, &["symbolic-ref", "--short", "HEAD"]), "b");
    let journal = events(&main);
    assert!(
        !journal
            .iter()
            .any(|e| is(e, "land-step", "0002", "step", "rebase")),
        "{journal:#?}"
    );
}

#[test]
fn only_main_moves_whatever_branch_a_worktree_is_on() {
    let main = folder("only-main/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    // The worktree that had `main` checked out is on `side` now.
    git(&main, &["switch", "--quiet", "-c", "side"]);
    let side = git(&main, &["rev-parse", "side"]);
    landed(&a, "0001");
    assert_eq!(
        git(&main, &["rev-parse", "main"]),
        git(&a, &["rev-parse", "HEAD"])
    );
    assert_eq!(git(&main, &["rev-parse", "side"]), side);
    assert!(
        !main.join("notes/a").exists(),
        "side's files are left alone"
    );
}

#[test]
fn a_main_worktree_busy_with_another_git_command_refuses_the_move() {
    let main = folder("busy/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    let before = git(&a, &["rev-parse", "HEAD"]);
    let on_main = git(&main, &["rev-parse", "main"]);
    // Git's own lock on the main worktree's index, as a running checkout
    // holds it: no branch can switch there, and the landing waits for none.
    let lock = main.join(".git/index.lock");
    fs::write(&lock, "").unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&a, &["land", "0001"]);
    fs::remove_file(&lock).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let e = stderr(&out);
    assert!(e.contains("another git command runs there"), "{e}");
    assert!(e.contains("`main` is left as it was"), "{e}");
    assert_eq!(git(&main, &["rev-parse", "main"]), on_main);
    assert_eq!(git(&a, &["rev-parse", "HEAD"]), before);
    assert!(!main.join("notes/a").exists());
    // Once it is done, the item lands.
    landed(&a, "0001");
    assert!(main.join("notes/a").exists());
}

#[test]
fn a_move_of_main_that_fails_after_the_files_puts_them_back() {
    let main = folder("restore/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    let on_main = git(&main, &["rev-parse", "main"]);
    // Git's lock on `main` itself: the compare-and-swap fails after the
    // worktree took the item's files, which go back.
    let lock = main.join(".git/refs/heads/main.lock");
    fs::write(&lock, "").unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&a, &["land", "0001"]);
    fs::remove_file(&lock).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let e = stderr(&out);
    assert!(e.contains("`main` is left as it was"), "{e}");
    assert!(!e.contains("could NOT be put back"), "{e}");
    assert_eq!(git(&main, &["rev-parse", "main"]), on_main);
    assert!(!main.join("notes/a").exists(), "the files went back");
    assert_eq!(git(&main, &["status", "--porcelain"]), "");
    assert!(!main.join(".git/index.lock").exists());
    landed(&a, "0001");
    assert!(main.join("notes/a").exists());
}

#[test]
fn a_mechanical_file_main_deleted_is_left_deleted() {
    let main = folder("deleted/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    // `a` drops the golden, which `b` changes.
    fs::remove_file(a.join("golden.txt")).unwrap_or_else(|e| panic!("{e}"));
    git(&a, &["add", "--all"]);
    git(&a, &["commit", "--quiet", "-m", "no golden"]);
    let b = item(
        &main,
        "b",
        &Change {
            code: &[("b.txt", "b1, by b\nb2\n")],
            ..Change::default()
        },
    );
    landed(&a, "0001");
    // `b`'s change to it conflicts with the deletion, which is kept.
    landed(&b, "0002");
    let journal = events(&main);
    let rebase = find(&journal, |e| is(e, "land-step", "0002", "step", "rebase"));
    assert_eq!(journal[rebase]["paths"], serde_json::json!(["golden.txt"]));
    assert!(!main.join("golden.txt").exists());
    assert_eq!(read(&main, "code/b.txt"), "b1, by b\nb2\n");
}

#[test]
fn bad_landings_are_refused_before_the_lock() {
    let main = folder("refused/repo");
    repo(&main, "LocalMain");
    let out = crew(&main, &["land", "0001"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stderr(&out).contains("this is `main`"), "{out:?}");
    let a = worktree(&main, "a");
    fs::write(a.join("loose.txt"), "x").unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&a, &["land", "0001"]);
    assert!(stderr(&out).contains("the worktree has changes"), "{out:?}");
    // Seen even when the user's git hides untracked files: a failure's
    // cleanup would remove it.
    git(&a, &["config", "status.showUntrackedFiles", "no"]);
    let out = crew(&a, &["land", "0001"]);
    assert!(stderr(&out).contains("the worktree has changes"), "{out:?}");
    assert_eq!(crew(&a, &["land", "a b"]).status.code(), Some(2));
    let out = crew(&a, &["land", "--break"]);
    assert!(stderr(&out).contains("nothing to break"), "{out:?}");
    // Only the read ids each `land` quoted (ticket 3705): no landing event.
    let landing: Vec<Value> = events(&main)
        .into_iter()
        .filter(|e| e["kind"] != "charter-read" && e["kind"] != "ack")
        .collect();
    assert_eq!(landing, Vec::<Value>::new());
}
