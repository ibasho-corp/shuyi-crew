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
use std::time::{Duration, Instant};

use serde_json::Value;

mod on_github;
#[path = "land/preview.rs"]
mod preview;
mod trace;
use trace::Trace;

const FIXTURE: &str = "SHUYI_CREW_FIXTURE";
/// A file the fixture's checks wait for, when set: the test writes it once
/// the other lander is seen waiting.
const GO: &str = "SHUYI_CREW_FIXTURE_GO";
/// When set, the fixture's checks fail, after doing to `origin` what it
/// says (ticket 0038): `fail`, nothing; `push`, pushes to it fail (its push
/// URL a missing path); `offline`, it can't be reached at all; `moved:<commit>`,
/// its land ref is moved to `<commit>`, as another landing would. With
/// [`GO`] set too, they wait for it first.
const ORIGIN: &str = "SHUYI_CREW_FIXTURE_ORIGIN";
/// `land`'s hook (ticket 0031, debug builds only): the point it exits at,
/// as a crash would.
const KILL: &str = "SHUYI_CREW_LAND_KILL";
/// `land`'s hook (ticket 0031, debug builds only): its attempt's log
/// folder's name.
const ATTEMPT: &str = "SHUYI_CREW_LAND_ATTEMPT";
/// The exit code of a lander killed by [`KILL`].
const KILLED: i32 = 86;
/// A file whose presence the fixture's checks fail on: the test an item
/// breaks, which only the checks see.
const BROKEN: &str = "BROKEN";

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
    if let Some(go) = std::env::var_os(GO) {
        let end = Instant::now() + Duration::from_secs(120);
        while !Path::new(&go).exists() {
            assert!(Instant::now() < end, "no go file: {}", go.display());
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    assert!(!here.join(BROKEN).exists(), "the item broke a test");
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
                        // Another landing's lock push, which skips the
                        // hooks: it carries no code.
                        "--no-verify",
                        "origin",
                        &format!("{commit}:refs/shuyi-crew/land"),
                    ],
                );
            }
            _ => panic!("{ORIGIN}: {how}"),
        }
        panic!("the checks failed, as {ORIGIN} asks");
    }
    if here.join("golden.txt").exists() {
        assert_eq!(read(here, "golden.txt"), golden_of(here), "golden.txt");
    }
    assert_eq!(read(here, "replay.txt"), replay_of(here), "replay.txt");
    let version = read(here, "VERSION");
    assert!(version.trim().parse::<u32>().is_ok(), "VERSION: {version}");
}

/// The build the `built` project's `crew.path` names, and its name in the
/// build folder, as cargo's two: one file.
fn builds(dir: &Path) -> (PathBuf, PathBuf) {
    let name = format!("shuyi-crew{}", std::env::consts::EXE_SUFFIX);
    let build = dir.join("build");
    (build.join(&name), build.join("deps").join(&name))
}

/// Writes a new build in `dir`, replacing the one there as cargo does: the
/// build folder's name first, then the one `crew.path` names.
fn build(dir: &Path) {
    let (named, inner) = builds(dir);
    let remove = |path: &Path| {
        if path.exists() {
            fs::remove_file(path)
                .unwrap_or_else(|e| panic!("failed to remove file {}: {e}", path.display()));
        }
    };
    remove(&inner);
    fs::copy(env!("CARGO_BIN_EXE_shuyi-crew"), &inner).unwrap_or_else(|e| panic!("{e}"));
    remove(&named);
    fs::hard_link(&inner, &named).unwrap_or_else(|e| panic!("{e}"));
}

/// The `built` project's check: it rebuilds the program the landing runs.
#[test]
#[ignore = "a step of the fixture project"]
fn fixture_rebuild() {
    if as_step() {
        build(Path::new("."));
    }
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

/// `args`, and when they are a state-changing call (`land <item>`, `claim
/// --share`), a
/// fresh read id of `dir`'s worker: `charter` run first (ticket 3705).
fn acked(dir: &Path, args: &[&str]) -> Vec<String> {
    let mut all: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    let gated = (args.first() == Some(&"land")
        && args.len() > 1
        && !args.contains(&"--break")
        && !args.contains(&"--detached"))
        || args.first() == Some(&"sign-off")
        || args.starts_with(&["claim", "--share"])
        || args.starts_with(&["journal", "pause"])
        || args.starts_with(&["journal", "resume"]);
    if gated {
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
    // The stand-in `gh` of a project on GitHub, beside its clones.
    let gh = dir.with_file_name(on_github::GH);
    if gh.exists() {
        command.env("SHUYI_CREW_GH", gh);
    }
    command
}

fn crew(dir: &Path, args: &[&str]) -> Output {
    crew_command(dir, args)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn spawn(dir: &Path, args: &[&str], go: Option<&Path>) -> Child {
    spawn_with(dir, args, go, &[])
}

/// [`spawn`], with `env` set too.
fn spawn_with(dir: &Path, args: &[&str], go: Option<&Path>, env: &[(&str, &str)]) -> Child {
    let mut command = crew_command(dir, args);
    if let Some(go) = go {
        command.env(GO, go);
    }
    command.envs(env.iter().copied());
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

/// `shuyi-crew args` in `dir`, `env` set: its output.
fn crew_env(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    crew_command(dir, args)
        .envs(env.iter().copied())
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

/// `land item` in `dir` is queued (ticket 0031): it returns at once, exit
/// 3, saying what frees the lock, the way to take it it names only the
/// stale-lock rule. Its standard error.
fn queued(dir: &Path, item: &str, flags: &[&str]) -> String {
    let mut args = vec!["land", item];
    args.extend_from_slice(flags);
    let out = crew(dir, &args);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains(&format!("{item} is queued")), "{err}");
    assert!(err.contains("what frees it"), "{err}");
    assert!(!err.contains("--break"), "{err}");
    let last = err.trim_end().lines().last().unwrap_or_default();
    assert!(
        last.contains(&format!("run `shuyi-crew land {item}` again")),
        "{err}"
    );
    // Without `--wait`, it never waits: a `land` that waits for the lock
    // says so, and its refusal names its `--wait`. Read from what it says,
    // not a clock, which a loaded machine's slow git fails (ticket 0070).
    // On a pull request, it names the field that ends the queue (0212).
    let by_pull_request = read(dir, "shuyi-crew.ron").contains("to: PullRequest");
    if err.contains("the land lock is held by") {
        assert_eq!(err.contains("`land.host_checks: true`"), by_pull_request);
    }
    if !flags.contains(&"--wait") {
        assert!(!err.contains("waiting for the land lock"), "{err}");
        assert!(!err.contains("its `--wait`"), "{err}");
    }
    err
}

/// The `land-queued` events of `item` in `dir`'s journal.
fn queued_events(dir: &Path, item: &str) -> Vec<Value> {
    events(dir)
        .into_iter()
        .filter(|e| e["kind"] == "land-queued" && e["item"] == item)
        .collect()
}

/// The attempt of `item`'s last `take` in `dir`'s journal.
fn take_attempt(dir: &Path, item: &str) -> String {
    events(dir)
        .iter()
        .rev()
        .find(|e| is(e, "land-lock", item, "action", "take"))
        .and_then(|e| e["attempt"].as_str().map(str::to_owned))
        .unwrap_or_else(|| panic!("no take of {item}"))
}

/// Whether `dir`'s journal has a `land-released` of `item`.
fn has_released(dir: &Path, item: &str) -> bool {
    events(dir)
        .iter()
        .any(|e| e["kind"] == "land-released" && e["item"] == item)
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
    refuse_force(dir);
}

/// The words the fixture's pre-push hook refuses an update with.
const NEEDS_FORCE: &str = "a push never needs force";
/// A file in a clone's git folder that makes its pre-push hook refuse
/// every push: a push refused for another reason than force.
const REFUSE_PUSH: &str = "refuse-push";

/// Installs in `dir` a pre-push hook that refuses any update of a ref
/// whose old commit isn't an ancestor of the new one (ticket 0181): a
/// project's rule (Shuyi Engine's pre-push hook has one), written here.
/// A new ref and a deleted one pass; with [`REFUSE_PUSH`] in the git
/// folder, nothing does. Every landing of these tests pushes through it,
/// so a `land` that needs force fails them all: the guard.
fn refuse_force(dir: &Path) {
    // The repository's own folder, set as its hooks': the path git gives
    // for `hooks` is the user's shared one when their config names one,
    // and a test never writes there.
    let own = git(
        dir,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    );
    let hooks = PathBuf::from(own).join("hooks");
    git(dir, &["config", "core.hooksPath", &hooks.to_string_lossy()]);
    fs::create_dir_all(&hooks).unwrap_or_else(|e| panic!("{e}"));
    let hook = hooks.join("pre-push");
    let script = format!(
        "#!/bin/sh\n\
         none() {{ case \"$1\" in *[!0]*) return 1 ;; *) return 0 ;; esac; }}\n\
         if [ -f \"$(git rev-parse --git-common-dir)/{REFUSE_PUSH}\" ]; then\n\
         \techo \"pre-push: refused, as the test asks\" >&2\n\
         \texit 1\n\
         fi\n\
         while read -r local_ref local_sha remote_ref remote_sha; do\n\
         \tnone \"$local_sha\" && continue\n\
         \tnone \"$remote_sha\" && continue\n\
         \tif ! git merge-base --is-ancestor \"$remote_sha\" \"$local_sha\" 2>/dev/null; then\n\
         \t\techo \"pre-push: $remote_ref: {NEEDS_FORCE}\" >&2\n\
         \t\texit 1\n\
         \tfi\n\
         done\n\
         exit 0\n"
    );
    fs::write(&hook, script).unwrap_or_else(|e| panic!("{e}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("{e}"));
    }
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

// ---- The user's sign-off (ticket 3732) ------------------------------------

/// `repo`, its `shuyi-crew.ron` naming a `graph` command that prints
/// `graph.json`, which says item 0003 needs the user's sign-off.
fn repo_with_sign_off(dir: &Path) {
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    identity(dir);
    let print = if cfg!(windows) {
        "type graph.json"
    } else {
        "cat graph.json"
    };
    let ron = ron("LocalMain").replacen(
        "        checks:",
        &format!("        graph: Some({print:?}),\n        checks:"),
        1,
    );
    fs::write(dir.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    fs::write(
        dir.join("graph.json"),
        r#"{"items":[{"id":"0003","human":"sign-off"},{"id":"0004"}]}"#,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join("VERSION"), "1\n").unwrap_or_else(|e| panic!("{e}"));
    fs::create_dir_all(dir.join("code")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join("code/a.txt"), "a1\na2\n").unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join("code/b.txt"), "b1\nb2\n").unwrap_or_else(|e| panic!("{e}"));
    bless(dir);
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
}

#[test]
fn a_sign_off_item_lands_only_at_the_patch_the_user_signed_off_rebased_or_not() {
    let main = folder("sign-off/repo");
    repo_with_sign_off(&main);
    let c = item(
        &main,
        "c",
        &Change {
            note: Some("c"),
            ..Change::default()
        },
    );
    // No sign-off: held, exit 3, nothing landed.
    let out = crew(&c, &["land", "0003"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let err = stderr(&out);
    assert!(
        err.contains("the user signs off its result before it lands"),
        "{err}"
    );
    assert!(
        err.trim_end()
            .ends_with("then `shuyi-crew sign-off 0003 --ack R<n>`; land it again then"),
        "{err}"
    );
    // Signed off, then changed: stale, refused.
    ok(&c, &["sign-off", "0003", "--branch", "c"]);
    commit(
        &c,
        &Change {
            note: Some("c2"),
            ..Change::default()
        },
    );
    let out = crew(&c, &["land", "0003"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(
        stderr(&out).contains("Its sign-off was for another patch"),
        "{out:?}"
    );
    // Signed off again, then `main` moves and the branch is rebased onto
    // it: the patch is unchanged, so it lands.
    ok(&c, &["sign-off", "0003", "--branch", "c"]);
    let d = item(
        &main,
        "d",
        &Change {
            note: Some("d"),
            ..Change::default()
        },
    );
    landed(&d, "0004");
    git(&c, &["rebase", "--quiet", "main"]);
    landed(&c, "0003");
    assert!(main.join("notes/c2").exists());
}

// ---- A started item lands after its report (ticket 0107) -----------------

/// A `work-report/v1` of `item`, written in `dir`.
fn work_report(dir: &Path, item: &str) -> PathBuf {
    let value = serde_json::json!({
        "schema": "shuyi-crew/work-report/v1",
        "item": item,
        "failed": [],
        "skipped": [],
        "unverified": [],
        "outside_scope": [],
        "changed": [],
        "acceptance": [{"line": "it works", "result": "pass", "ref": "test a"}],
        "questions": [],
        "proposed": [],
        "subagents": {"total": 0, "most_at_once": 0},
        "problems": [],
    });
    let path = dir.with_extension("report.json");
    fs::write(&path, value.to_string()).unwrap_or_else(|e| panic!("{e}"));
    path
}

#[test]
fn a_started_item_with_no_report_is_held_and_lands_after_its_report() {
    let main = folder("report/repo");
    repo(&main, "LocalMain");
    // `report` reads the item's footprint: a command that prints one.
    let print = if cfg!(windows) {
        "type {id}.json"
    } else {
        "cat {id}.json"
    };
    let ron = read(&main, "shuyi-crew.ron").replacen("\"x {id}\"", &format!("{print:?}"), 1);
    fs::write(main.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    fs::write(
        main.join("0001.json"),
        r#"{"paths":[{"path":"notes/a","planned":false,"reasons":[]}],"resources":[]}"#,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    git(&main, &["add", "."]);
    git(&main, &["commit", "--quiet", "-m", "footprint"]);
    let a = item(
        &main,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    ok(&a, &["journal", "start", "0001"]);
    let main_before = git(&main, &["rev-parse", "main"]);
    // No report: held, exit 3, `main` unchanged, no retry counted.
    let out = crew(&a, &["land", "0001"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("journaled no report"), "{err}");
    assert!(
        err.trim_end()
            .ends_with("run `shuyi-crew report 0001 --file <json>` first; land it again then"),
        "{err}"
    );
    assert_eq!(git(&main, &["rev-parse", "main"]), main_before);
    assert!(!main.join("notes/a").exists());
    let all = events(&main);
    assert!(
        !all.iter()
            .any(|e| e["kind"] == "land-lock" || e["kind"] == "land-step"),
        "{all:?}"
    );
    // After the report, the same call lands.
    let file = work_report(&a, "0001");
    ok(&a, &["report", "0001", "--file", &file.to_string_lossy()]);
    landed(&a, "0001");
    assert!(main.join("notes/a").exists());
}

/// The backquoted text after `before` in `text`.
fn quoted<'a>(text: &'a str, before: &str) -> &'a str {
    text.split_once(&format!("{before}`"))
        .and_then(|(_, rest)| rest.split_once('`'))
        .map_or_else(|| panic!("no {before}`...` in:\n{text}"), |(q, _)| q)
}

/// The words after `shuyi-crew` of the call `text` prints that starts with
/// `start`; `file`, a path in it, is one word whatever is in it.
fn call_words(text: &str, start: &str, file: &str) -> Vec<String> {
    let at = text
        .find(&format!("`{start}"))
        .unwrap_or_else(|| panic!("no `{start}` in:\n{text}"));
    quoted(&text[at..], "")
        .replace(file, "{file}")
        .split_whitespace()
        .skip(1)
        .map(|w| w.replace("{file}", file))
        .collect()
}

/// Ticket 0137: a worker that does to the letter what the brief `step`
/// wrote it says about files (its report written where the brief says,
/// then the brief's `report` and `land` calls) lands, its worktree
/// without a change after its report.
#[test]
fn a_worker_that_follows_its_brief_to_the_letter_lands() {
    let main = folder("brief/repo");
    repo(&main, "LocalMain");
    let print = |file: &str| {
        if cfg!(windows) {
            format!("type {file}")
        } else {
            format!("cat {file}")
        }
    };
    let ron = ron("LocalMain")
        .replacen("\"exit 0\"", "\"echo 0001\"", 1)
        .replacen("\"x {id}\"", &format!("{:?}", print("{id}.json")), 1)
        .replacen(
            "        checks:",
            &format!(
                "        graph: Some({:?}),\n        checks:",
                print("graph.json")
            ),
            1,
        );
    fs::write(main.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    fs::write(
        main.join("0001.json"),
        r#"{"paths":[{"path":"notes/a","planned":false,"reasons":[]}],"resources":[]}"#,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    fs::write(
        main.join("graph.json"),
        r#"{"items":[{"id":"0001","title":"one","branch":"t0001-x","model":"opus-5.5 / gpt-6.1-sol","effort":"high"}]}"#,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    git(&main, &["add", "."]);
    git(&main, &["commit", "--quiet", "-m", "commands"]);

    let step = ok(&main, &["step", "--harness", "claude-code"]);
    let step: Value = serde_json::from_str(&step).unwrap_or_else(|e| panic!("{e}: {step}"));
    let launch = &step["launches"][0];
    assert_eq!(launch["item"], "0001", "{step}");
    let field = |name: &str| launch[name].as_str().unwrap_or_else(|| panic!("{step}"));
    let brief = fs::read_to_string(field("brief")).unwrap_or_else(|e| panic!("{e}"));
    let worktree = PathBuf::from(field("worktree"));
    commit(
        &worktree,
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );

    let file = quoted(&brief, "Write it to ");
    fs::rename(work_report(&main, "0001"), file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let run = |words: &[String]| {
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        crew(&worktree, &words)
    };
    let report = call_words(&brief, "shuyi-crew report 0001", file);
    let out = run(&report);
    assert!(out.status.success(), "{report:?}: {out:?}");
    let changes = git(
        &worktree,
        &["status", "--porcelain", "--untracked-files=all"],
    );
    let land = call_words(&brief, "shuyi-crew land 0001", file);
    assert_eq!(land, ["land", "0001", "--ack", "R<n>"]);
    let out = run(&land[..2]);
    assert!(out.status.success(), "{out:?}");
    assert!(main.join("notes/a").exists());
    assert_eq!(changes, "", "the worktree after the brief's `report`");
}

#[test]
fn an_item_with_no_start_lands_with_no_report() {
    let main = folder("report-none/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    landed(&a, "0001");
    assert!(main.join("notes/a").exists());
}

#[test]
fn on_a_local_main_the_users_sign_off_unlocks_an_item_changing_the_config() {
    let main = folder("config-signed/repo");
    repo(&main, "LocalMain");
    let a = worktree(&main, "a");
    let ron = read(&a, "shuyi-crew.ron").replace("    land: (\n", "    land: (\n        // a\n");
    fs::write(a.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    commit(
        &a,
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    assert_eq!(crew(&a, &["land", "0001"]).status.code(), Some(3));
    ok(&a, &["sign-off", "0001", "--branch", "a"]);
    landed(&a, "0001");
    assert!(main.join("notes/a").exists());
}

/// Ticket 0275: a landing's `shuyi-crew gates` runs the list of the main it
/// lands on, so an item can't drop the check that would stop it.
#[test]
fn an_item_cant_loosen_the_gates_its_landing_runs() {
    let main = folder("gates-judged/repo");
    repo(&main, "LocalMain");
    let gates = format!("\"{}\" gates --fast", env!("CARGO_BIN_EXE_shuyi-crew"));
    let check = "(name: \"held\", run: [\"exit 9\"], fast: true)";
    let land = format!(
        "    gates: Some((list: [{check}])),\n    land: (\n        checks: Some({gates:?}),\n"
    );
    let ron = read(&main, "shuyi-crew.ron").replace("    land: (\n", &land);
    fs::write(main.join("shuyi-crew.ron"), &ron).unwrap_or_else(|e| panic!("{e}"));
    git(&main, &["commit", "--quiet", "--all", "-m", "a list"]);
    let a = worktree(&main, "a");
    let loose = ron.replace(check, "");
    assert_ne!(loose, ron);
    fs::write(a.join("shuyi-crew.ron"), loose).unwrap_or_else(|e| panic!("{e}"));
    commit(&a, &Change::default());
    ok(&a, &["sign-off", "0001", "--branch", "a"]);
    let out = crew(&a, &["land", "0001"]);
    let said = stderr(&out);
    assert_eq!(out.status.code(), Some(1), "{said}");
    assert!(said.contains("`exit 9` exited with 9"), "{said}");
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
        let merge = find(&journal, |e| is(e, "land-step", item, "step", "merge"));
        find(&journal, |e| is(e, "land-lock", item, "why", "landed"));
        // The runs that wait on it are told by one event (ticket 3752).
        let told = find(&journal, |e| is(e, "landed", item, "item", item));
        assert_eq!(journal[told]["commit"], journal[merge]["commit"]);
        assert!(journal[told]["base"].is_string(), "{journal:#?}");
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
    let released = find(&journal, |e| {
        is(e, "land-released", "0002", "why", "failed at bless")
    });
    assert_eq!(journal[released]["item_branch"], "b", "{journal:#?}");
    assert!(
        e.trim_end()
            .ends_with("run `shuyi-crew land 0002` again once what failed is fixed"),
        "{e}"
    );

    landed(&c, "0003");
    assert!(main.join("notes/c").exists());
    assert_eq!(read(&main, "code/b.txt"), "b1\nb2\n");
}

#[test]
fn a_second_lander_in_one_clone_is_queued_at_once_or_waits_with_wait() {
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
    let holder = take_attempt(&main, "0001");

    // Without `--wait`: queued at once, behind 0001 on `a`, this clone's.
    let err = queued(&b, "0002", &[]);
    assert!(err.contains("held by 0001 on `a` (landing)"), "{err}");
    assert!(
        err.contains(&format!("attempt {holder}, this clone's")),
        "{err}"
    );
    assert!(
        err.contains("merged into `main`, or failed or stopped"),
        "{err}"
    );
    let queued_0002 = queued_events(&main, "0002");
    assert_eq!(queued_0002.len(), 1, "{queued_0002:#?}");
    assert_eq!(queued_0002[0]["behind"], "0001");
    assert_eq!(queued_0002[0]["behind_branch"], "a");
    assert_eq!(queued_0002[0]["attempt"], holder.as_str());
    // Nothing was taken, nor touched.
    assert_eq!(git(&b, &["status", "--porcelain"]), "");
    // With a `--wait` that ends first: queued too, never a failure.
    let err = queued(&b, "0002", &["--every", "1", "--wait", "1"]);
    assert!(err.contains("waited 1s"), "{err}");

    // With a `--wait` long enough, it waits, as before ticket 0031.
    let second = spawn(&b, &["land", "0002", "--every", "1", "--wait", "120"], None);
    let end = Instant::now() + Duration::from_secs(120);
    while queued_events(&main, "0002").len() < 3 {
        assert!(Instant::now() < end, "{:#?}", events(&main));
        std::thread::sleep(Duration::from_millis(100));
    }
    fs::write(&go, "").unwrap_or_else(|e| panic!("{e}"));
    let (first, second) = (finish(first), finish(second));
    assert!(first.status.success(), "{first:?}");
    assert!(second.status.success(), "{second:?}");

    let journal = events(&main);
    let merged = find(&journal, |e| is(e, "land-step", "0001", "step", "merge"));
    let took = find(&journal, |e| is(e, "land-lock", "0002", "action", "take"));
    let rebased = find(&journal, |e| is(e, "land-step", "0002", "step", "rebase"));
    assert!(merged < took && took < rebased, "{journal:#?}");
    assert_eq!(version_on(&main, "main"), "3");
}

#[test]
fn a_holder_that_fails_lets_go_and_the_queued_item_lands_when_run_again() {
    let main = folder("fails/repo");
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
    let go = main.with_file_name("fails-go");
    let _ = fs::remove_file(&go);
    let first = spawn_with(&a, &["land", "0001"], Some(&go), &[(ORIGIN, "fail")]);
    wait_for(&main, |e| is(e, "land-lock", "0001", "action", "take"));
    queued(&b, "0002", &[]);
    fs::write(&go, "").unwrap_or_else(|e| panic!("{e}"));
    let first = finish(first);
    assert_eq!(first.status.code(), Some(1), "{first:?}");
    let journal = events(&main);
    let released = find(&journal, |e| {
        is(e, "land-released", "0001", "why", "failed at checks")
    });
    assert_eq!(journal[released]["item_branch"], "a");
    assert_eq!(
        journal[released]["attempt"],
        take_attempt(&main, "0001").as_str()
    );
    // The `land-lock` `release` is a landing's that ended on `main`: none.
    assert!(
        !journal
            .iter()
            .any(|e| is(e, "land-lock", "0001", "action", "release")),
        "{journal:#?}"
    );
    landed(&b, "0002");
}

/// `push-main`, held: exit 3, naming no command that records an answer.
/// Its standard error.
fn push_held(dir: &Path, main: &str) -> String {
    let out = crew(dir, &["push-main"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("needs the user"), "{err}");
    assert!(err.contains("carry on with the next item"), "{err}");
    let commit = git(dir, &["rev-parse", main]);
    assert!(
        err.trim_end()
            .ends_with(&format!("`git push origin {commit}:{main}`")),
        "{err}"
    );
    assert!(!err.contains("floor"), "{err}");
    err
}

#[test]
fn push_main_holds_on_every_recorded_answer_and_the_queue_goes_on() {
    let root = folder("game");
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
    let bump = |note| Change {
        bump: true,
        note: Some(note),
        ..Change::default()
    };
    let a = item(&main, "a", &bump("a"));
    let b = item(&main, "b", &bump("b"));
    landed(&a, "0001");

    // No answer: held, saying the user pushes by hand.
    push_held(&main, "main");
    // An answer the `floor` command records, which any session can run,
    // unlocks nothing; the command says so.
    let out = crew(&main, &["floor", "push-main", "yes"]);
    assert!(out.status.success(), "{out:?}");
    assert!(
        stderr(&out).contains("it doesn't unlock a push yet"),
        "{out:?}"
    );
    push_held(&main, "main");
    // The queue goes on from the local main.
    landed(&b, "0002");
    assert_eq!(version_on(&main, "main"), "3");
    push_held(&main, "main");

    // A profile landing on `trunk` (its `shuyi-crew.ron` on `trunk` says
    // so): held the same, its own branch named.
    let trunk = worktree(&main, "trunk");
    let ron = read(&trunk, "shuyi-crew.ron")
        .replace("to: LocalMain,", "to: LocalMain,\n        main: \"trunk\",");
    fs::write(trunk.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    git(&trunk, &["commit", "--quiet", "--all", "-m", "trunk"]);
    ok(&trunk, &["floor", "push-main", "yes"]);
    push_held(&trunk, "trunk");

    // Nothing was pushed, nor reserved.
    let journal = events(&main);
    assert!(
        !journal.iter().any(|e| e["kind"] == "push-main"),
        "{journal:#?}"
    );
    assert_eq!(git(&origin, &["branch", "--list"]), "");
}

// ---- A project landing by pull request ------------------------------------

/// A bare `origin` and two clones of it, `one` and `two`, landing by pull
/// request.
fn clones(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    clones_with(name, None)
}

/// [`clones`], their `land.pr_state` `pr_state` when given.
fn clones_with(name: &str, pr_state: Option<&str>) -> (PathBuf, PathBuf, PathBuf) {
    clones_to(name, "PullRequest", pr_state)
}

/// [`clones_with`], their `land.to` `to`, and what follows it there.
fn clones_to(name: &str, to: &str, pr_state: Option<&str>) -> (PathBuf, PathBuf, PathBuf) {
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
    repo(&one, to);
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
    // Checked out as committed, whatever the user's `core.autocrlf`: a
    // `shuyi-crew.ron` written back with other line ends is a change of it.
    git(
        &root,
        &[
            "clone",
            "--quiet",
            "--branch",
            "main",
            "--config",
            "core.autocrlf=false",
            &origin.to_string_lossy(),
            "two",
        ],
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
            // That landing's lock push, which skips the hooks.
            "--no-verify",
            "origin",
            &format!("{commit}:refs/shuyi-crew/land"),
        ],
    );
}

fn land_ref(clone: &Path) -> String {
    git(clone, &["ls-remote", "origin", "refs/shuyi-crew/land"])
}

#[test]
fn a_lander_in_another_clone_is_queued_until_the_first_pull_request_merges() {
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

    // Queued at once, behind 0001's push, another clone's: its merge is
    // seen after a fetch, and no release of that clone's reaches this one.
    let err = queued(&two, "0002", &[]);
    assert!(err.contains("0001 on `a` (pushed"), "{err}");
    assert!(err.contains("another clone's"), "{err}");
    assert!(err.contains("only after a fetch"), "{err}");
    assert!(
        err.contains("the course's watcher frees it at a merge alone"),
        "{err}"
    );
    assert!(err.contains("no notification reaches this run"), "{err}");
    assert!(
        err.trim_end()
            .ends_with("again once 0001's pull request merges or closes"),
        "{err}"
    );
    let queued_0002 = queued_events(&two, "0002");
    assert_eq!(queued_0002[0]["behind"], "0001");
    assert_eq!(queued_0002[0]["behind_branch"], "a");
    assert_eq!(
        queued_0002[0]["attempt"],
        take_attempt(&one, "0001").as_str()
    );
    // Run again once the first is merged, it lands.
    merge_pr(&one, "a");
    ok(&two, &["land", "0002"]);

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
    let err = queued(&two, "0003", &["--every", "1", "--wait", "2"]);
    assert!(err.contains("waited 2s"), "{err}");
    assert!(err.contains("0001 on `a` (pushed"), "{err}");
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
    queued(&one, "0001", &["--every", "1", "--wait", "1"]);
    // Its pull request closes (its branch gone) while that landing may
    // still run: the lock holds all the same.
    git(&one, &["push", "--quiet", "origin", "--delete", "a"]);
    queued(&two, "0003", &["--every", "1", "--wait", "1"]);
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
    // Let go of with its item not on main: a `land-released`.
    let closed = find(&journal, |e| {
        is(e, "land-released", "0001", "why", "closed")
    });
    assert_eq!(journal[closed]["item_branch"], "a");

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
    find(&events(&one), |e| {
        is(e, "land-released", "0004", "why", "failed at bless")
    });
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

/// [`clones`] whose `deadlines` are `deadlines`, on `origin`'s `main`, and
/// whose first clone's pre-push hook is `hook`, a shell script, in a folder
/// only `core.hooksPath` names (ticket 0198). In it, `beat <file>` writes
/// to a file five times a second for two minutes, as long as it runs.
fn hooked_clone(name: &str, deadlines: &str, hook: &str) -> (PathBuf, PathBuf) {
    let (origin, one, _two) = clones(name);
    let ron = read(&one, "shuyi-crew.ron").replacen(
        "    land: (\n",
        &format!("    deadlines: {deadlines},\n    land: (\n"),
        1,
    );
    fs::write(one.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    git(&one, &["commit", "--quiet", "--all", "-m", "deadlines"]);
    git(&one, &["push", "--quiet", "origin", "main"]);
    let hooks = one.with_file_name("their-hooks");
    fs::create_dir_all(&hooks).unwrap_or_else(|e| panic!("{e}"));
    let script = format!(
        "#!/bin/sh\n\
         beat() {{ i=0; while [ $i -lt 600 ]; do echo x >>\"$1\"; sleep 0.2; i=$((i+1)); done; }}\n\
         cd \"{}\" || exit 1\n\
         {hook}\n",
        hooks.to_string_lossy().replace('\\', "/")
    );
    let file = hooks.join("pre-push");
    fs::write(&file, script).unwrap_or_else(|e| panic!("{e}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("{e}"));
    }
    git(
        &one,
        &["config", "core.hooksPath", &hooks.to_string_lossy()],
    );
    branch(
        &one,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    (origin, one)
}

/// Asserts that no process of the hook that writes one of `files` still
/// runs: none of the files grows, or appears. Whether all of them are
/// there: one that isn't names a process the push's limit stopped before it
/// wrote anything.
fn beats_no_more(one: &Path, files: &[&str]) -> bool {
    let sizes = || -> Vec<Option<u64>> {
        files
            .iter()
            .map(
                |f| match fs::metadata(one.with_file_name("their-hooks").join(f)) {
                    Ok(file) => Some(file.len()),
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
                    Err(e) => panic!("{f}: {e}"),
                },
            )
            .collect()
    };
    let before = sizes();
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(before, sizes(), "a process of the hook still runs");
    before.iter().all(Option::is_some)
}

/// Runs `landing` on a fresh [`hooked_clone`], given its `origin`, its
/// clone and its `push_secs`, until it says the hook got as far as the test
/// needs: first with `secs`, then with twice the last, five runs at most.
/// `push_secs` counts from the push's start, and a loaded machine can take
/// all of a short one to start the hook (ticket 0219). The `push_secs` that
/// was enough.
fn until_the_hook_ran(
    name: &str,
    secs: u64,
    hook: &str,
    landing: impl Fn(&Path, &Path, u64) -> bool,
) -> u64 {
    let mut limit = secs;
    for _ in 0..5 {
        let (origin, one) = hooked_clone(
            &format!("{name}-{limit}"),
            &format!("(push_secs: {limit})"),
            hook,
        );
        if landing(&origin, &one, limit) {
            return limit;
        }
        limit *= 2;
    }
    panic!(
        "in five runs, the last with a push_secs of {}s, the hook never got far enough",
        limit / 2
    );
}

// Ticket 0198: the hook takes longer than a network call may, and the
// landing says what it waits for.
#[test]
fn a_landing_waits_for_a_pre_push_hook_slower_than_a_network_call() {
    let (origin, one) = hooked_clone("slow-hook", "(network_git_secs: 30)", "sleep 35");
    let out = crew(&one, &["land", "0001"]);
    assert!(out.status.success(), "{out:?}");
    let err = stderr(&out);
    assert_eq!(
        err.matches("the project's pre-push hook may still be running")
            .count(),
        1,
        "{err}"
    );
    assert!(
        err.contains("(`deadlines.push_secs`, 1200s in all)"),
        "{err}"
    );
    let head = git(&one, &["rev-parse", "HEAD"]);
    assert_eq!(git(&origin, &["rev-parse", "refs/heads/a"]), head);
}

/// A landing whose hook, after `first`, never ends by itself: the push is
/// stopped at its limit, `secs` or the wider one the hook needed to start,
/// which is returned. Nothing the hook started outlives the push, not even a
/// process whose parent has ended, and the landing is undone (ticket 0198).
fn stopped_with_its_hook(name: &str, secs: u64, first: &str) -> u64 {
    let hook = format!("{first}(beat orphan >/dev/null 2>&1 &)\nbeat hook");
    until_the_hook_ran(name, secs, &hook, |origin, one, limit| {
        let before = git(one, &["rev-parse", "HEAD"]);
        let out = crew(one, &["land", "0001"]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let err = stderr(&out);
        for said in [
            &*format!("the push of a failed: timed out after {limit}s: `git push"),
            "`deadlines.push_secs`",
            "pre-push hook",
        ] {
            assert!(err.contains(said), "no {said} in {err}");
        }
        assert!(!err.contains("couldn't be"), "{err}");
        let ran = beats_no_more(one, &["orphan", "hook"]);
        assert_eq!(git(origin, &["branch", "--list", "a"]), "");
        // As after any failed push: the branch back, the lock let go of.
        assert_eq!(git(one, &["rev-parse", "HEAD"]), before);
        assert_eq!(land_commit(one), None);
        ran
    })
}

#[test]
fn a_landing_whose_hook_outlasts_push_secs_stops_all_of_it_and_pushes_nothing() {
    stopped_with_its_hook("stopped-hook", 10, "");
}

/// A landing whose hook, after `first`, leaves a process behind that holds
/// the push's output: git has ended, its push done, so the process is
/// stopped at the limit, and the push counts (ticket 0198). The limit is
/// `secs`, or the wider one the push needed to arrive, which is returned.
fn arrived_despite_its_hook(name: &str, secs: u64, first: &str) -> u64 {
    let hook = format!("{first}beat left &");
    until_the_hook_ran(name, secs, &hook, |origin, one, limit| {
        let out = crew(one, &["land", "0001"]);
        let err = stderr(&out);
        let ran = beats_no_more(one, &["left"]);
        let late = format!("the push of a failed: timed out after {limit}s: `git push");
        if err.contains(&late) {
            return false;
        }
        assert!(out.status.success(), "{out:?}");
        assert!(err.contains("the push of a reached origin"), "{err}");
        let head = git(one, &["rev-parse", "HEAD"]);
        assert_eq!(git(origin, &["rev-parse", "refs/heads/a"]), head);
        ran
    })
}

#[test]
fn a_process_the_hook_leaves_behind_is_stopped_and_the_push_that_arrived_counts() {
    arrived_despite_its_hook("left-behind", 15, "");
}

// Ticket 0219: a hook that gets going only after the first limit, as on a
// loaded machine, fails neither test.
#[test]
fn a_hook_slower_to_start_than_push_secs_is_given_a_wider_one() {
    let limit = stopped_with_its_hook("stopped-late-hook", 3, "sleep 5\n");
    assert!(limit > 3, "{limit}");
    let limit = arrived_despite_its_hook("left-behind-late", 3, "sleep 5\n");
    assert!(limit > 3, "{limit}");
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
const READ_WAIT: u64 = 5;

/// [`READ_WAIT`] and `land`'s 5-second grace for a command's output: for a
/// look whose command ends at once but leaves its output held, which is
/// read until the grace ends.
const GRACE_READ_WAIT: u64 = 10;

/// [`kept`], until a look read the answer and said `what`: a run whose
/// every look was stopped by its time (a loaded machine's slow git) never
/// read it, and is run again with twice the `--wait`, from `wait` seconds,
/// five runs at most. A rerun with the same window loses to the same slow
/// git each time (ticket 0057, whose fix of ticket 0037's reruns this is).
fn kept_saying(clone: &Path, item: &str, wait: u64, what: &str) -> Output {
    let mut wait = wait;
    for _ in 0..5 {
        let out = kept(clone, item, &wait.to_string());
        let cut = said(&out, "took too long") + said(&out, "answered after its time was up");
        if said(&out, what) > 0 || cut == 0 {
            return out;
        }
        wait *= 2;
    }
    panic!(
        "in five runs, the last with a --wait of {}s, no look said {what:?} before its time was up",
        wait / 2
    );
}

/// `land` of `item` in `clone`, looking every second for at most `wait`
/// seconds, is queued past it: the lock is kept.
fn kept(clone: &Path, item: &str, wait: &str) -> Output {
    let out = crew(clone, &["land", item, "--every", "1", "--wait", wait]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(
        stderr(&out).contains(&format!("{item} is queued")),
        "{out:?}"
    );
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
    answers.set("a", "waiting");
    let out = kept_saying(&two, "0003", READ_WAIT, "printed `waiting`");
    assert_eq!(said(&out, "printed `waiting`"), 1, "{out:?}");

    // A draft is an open pull request (ticket 0131).
    answers.set("a", "draft");
    let out = crew(&two, &["land", "0003"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert_eq!(said(&out, "printed `draft`"), 0, "{out:?}");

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
    let freed = find(&journal, |e| {
        is(e, "land-released", "0001", "why", "closed")
    });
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

/// `one` landed 0001 on `a`, whose push the lock records, then pushed again
/// with git, which writes no record; `two` has 0003 on `c` to land. The
/// recorded push and the later one (ticket 0252).
fn pushed_again(name: &str, pr_state: Option<&str>) -> (PathBuf, PathBuf, String, String) {
    let (_origin, one, two) = clones_with(name, pr_state);
    let note = |note| Change {
        note: Some(note),
        ..Change::default()
    };
    branch(&one, "a", &note("a"));
    branch(&two, "c", &note("c"));
    ok(&one, &["land", "0001"]);
    let recorded = git(&one, &["rev-parse", "HEAD"]);
    commit(&one, &note("fix"));
    git(&one, &["push", "--quiet", "origin", "a"]);
    let later = git(&one, &["rev-parse", "HEAD"]);
    (one, two, recorded, later)
}

/// The host squash-merges the commit `head` into `main` on `origin`.
fn squash(clone: &Path, head: &str) {
    git(clone, &["fetch", "--quiet", "origin"]);
    let tree = git(clone, &["merge-tree", "--write-tree", "origin/main", head]);
    let args = ["commit-tree", &tree, "-p", "origin/main", "-m", "squashed"];
    let merge = git(clone, &args);
    let to = format!("{merge}:refs/heads/main");
    git(clone, &["push", "--quiet", "--no-verify", "origin", &to]);
}

/// The [`PrAnswers`] state of a pull request merged at `head`: two lines.
fn merged_at(head: &str) -> String {
    format!("\"merged\\nhead {head}\"")
}

/// `clone`'s journal says 0001's lock was let go of, `why`.
fn let_go_as(clone: &Path, why: &str) {
    find(&events(clone), |e| {
        (e["kind"] == "land-lock" || e["kind"] == "land-released")
            && e["item"] == "0001"
            && e["why"] == why
    });
}

/// The guard of 2026-12-28: 0198's lock recorded a push, later pushes
/// followed, and the last was squash-merged. `main` has moved, the branch is
/// deleted, and the clone that looks has neither commit.
#[test]
fn a_squash_of_a_later_push_the_host_names_frees_the_lock() {
    let answers = PrAnswers::new(&folder("later-named"));
    let command = answers.command();
    let (one, two, recorded, later) = pushed_again("later-named", Some(&command));
    git(&one, &["switch", "--quiet", "-c", "other", "origin/main"]);
    commit_file(&one, "other.txt", "other\n");
    git(&one, &["push", "--quiet", "origin", "other:main"]);
    squash(&one, &later);
    git(&one, &["push", "--quiet", "origin", "--delete", "a"]);
    answers.set("a", &merged_at(&later));
    let has = |commit: &str| {
        Command::new("git")
            .args(["cat-file", "-e", commit])
            .current_dir(&two)
            .output()
            .is_ok_and(|o| o.status.success())
    };
    assert!(!has(&recorded) && !has(&later));
    ok(&two, &["land", "0003"]);
    let_go_as(&two, "merged");
}

/// With no commit named, `origin`'s branch shows the later push that `main`
/// has squashed: by the word alone, and with no `land.pr_state`.
#[test]
fn a_squash_of_a_later_push_origin_shows_frees_the_lock() {
    let answers = PrAnswers::new(&folder("later-word"));
    let command = answers.command();
    for (name, pr_state) in [("later-word", Some(command.as_str())), ("later-git", None)] {
        let (one, two, _, later) = pushed_again(name, pr_state);
        answers.set("a", "merged");
        // Not merged yet, whatever the word says: kept.
        kept(&two, "0003", "1");
        squash(&one, &later);
        ok(&two, &["land", "0003"]);
        let_go_as(&two, "merged");
    }
}

/// 0252's cases on Shuyi Crew's own reading, with no `land.pr_state` (ticket
/// 0254): the merge of an earlier push keeps the lock, one of the last push
/// frees it, and so does a close.
#[test]
fn on_github_a_later_push_that_merged_or_closed_frees_the_lock() {
    for (name, why) in [("later-own", "merged"), ("closed-own", "closed")] {
        let (one, two, _, later) = pushed_again(name, None);
        let root = one.parent().unwrap_or_else(|| panic!("no parent"));
        let bare = git(&one, &["remote", "get-url", "origin"]);
        for clone in [&one, &two] {
            on_github::origin(clone, Path::new(&bare));
        }
        on_github::gh(root);
        let pr = |head: &str| on_github::pr(7, "a", head, "0");
        let at = "2099-01-01T00:00:00Z";
        on_github::has(root, &[pr(&later)]);
        kept(&two, "0003", "1");
        if why == "closed" {
            on_github::has(root, &[on_github::closed(pr(&later), at)]);
        } else {
            // A commit `main` has, but not the recorded push.
            let on_main = git(&one, &["rev-parse", "origin/main"]);
            on_github::has(root, &[on_github::merged(pr(&on_main), at, "0")]);
            kept(&two, "0003", "1");
            squash(&one, &later);
            git(&one, &["push", "--quiet", "origin", "--delete", "a"]);
            on_github::has(root, &[on_github::merged(pr(&later), at, "0")]);
        }
        ok(&two, &["land", "0003"]);
        let_go_as(&two, why);
    }
}

/// A later push that takes the branch back to an earlier one's tree isn't
/// what merged when `main` has that tree: the earlier push is (ticket 0252).
#[test]
fn a_later_push_back_to_an_earlier_ones_tree_doesnt_free_the_lock() {
    let (one, two, earlier, _) = pushed_again("later-back", None);
    ok(&one, &["land", "0001"]);
    squash(&one, &earlier);
    git(&one, &["revert", "--no-edit", "HEAD"]);
    git(&one, &["push", "--quiet", "origin", "a"]);
    let tree = |rev: &str| git(&one, &["rev-parse", &format!("{rev}^{{tree}}")]);
    assert_eq!(tree("HEAD"), tree(&earlier));
    kept(&two, "0003", "1");
}

/// What can't be told, or is a real earlier push, keeps the lock, and says
/// what frees it.
#[test]
fn a_merge_that_doesnt_show_the_recorded_push_keeps_the_lock_and_says_what_to_do() {
    let answers = PrAnswers::new(&folder("earlier"));
    let command = answers.command();
    let (one, two, earlier, _) = pushed_again("earlier", Some(&command));
    // The later push is the recorded one now; the earlier one merged.
    answers.set("a", "open");
    ok(&one, &["land", "0001"]);
    squash(&one, &earlier);
    let says = |head: &str, what: &str| {
        answers.set("a", &merged_at(head));
        let out = kept_saying(&two, "0003", READ_WAIT, what);
        assert_eq!(said(&out, what), 1, "{out:?}");
        assert!(
            stderr(&out).contains("What frees it: `shuyi-crew land 0001` from `a`"),
            "{out:?}"
        );
    };
    says(&earlier, "an earlier push than the recorded one");
    let elsewhere = git(&two, &["rev-parse", "c"]);
    says(&elsewhere, "doesn't have the recorded push");
    says(&"1".repeat(40), "can't be read");
    // Its branch gone changes nothing.
    git(&one, &["push", "--quiet", "origin", "--delete", "a"]);
    says(&earlier, "an earlier push than the recorded one");
}

/// Ticket 0265: git words one refused fetch in two ways, and `land` says it
/// once. Which way a refusal goes is a race on `origin`'s side; here each
/// look speaks the other of git's two protocols, whose words for a commit
/// `origin` lacks differ on every system.
#[test]
fn a_fetch_refused_in_two_wordings_is_said_once() {
    let root = folder("two-wordings");
    let missing = "1".repeat(40);
    let script = root.join("pr-state.sh");
    let looks = root.join("looks");
    let text = format!(
        "echo look >> '{}'\nif [ \"$(git config protocol.version)\" = 0 ]\n\
         then git config protocol.version 2\nelse git config protocol.version 0\nfi\n\
         echo merged\necho 'head {missing}'\n",
        looks.to_string_lossy().replace('\\', "/")
    );
    let (_one, two, _, _) = pushed_again("two-wordings", Some(&pr_script(&script)));
    fs::write(&script, text).unwrap_or_else(|e| panic!("{e}"));

    // The recorded push is here, so only the merged commit is fetched.
    git(&two, &["fetch", "--quiet", "origin", "a"]);
    let refusal = |version: &str| {
        let version = format!("protocol.version={version}");
        let out = Command::new("git")
            .args(["-c", &version, "fetch", "--quiet", "origin", &missing])
            .current_dir(&two)
            .output()
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(!out.status.success(), "{out:?}");
        stderr(&out)
    };
    assert_ne!(refusal("0"), refusal("2"));

    let mut wait = READ_WAIT;
    for _ in 0..5 {
        let _ = fs::remove_file(&looks);
        let out = kept(&two, "0003", &wait.to_string());
        let what = "can't be read: `git fetch";
        assert!(said(&out, what) <= 1, "{out:?}");
        // Only the last look may be cut short by `--wait`: of three, two
        // were refused, one in each wording.
        if fs::read_to_string(&looks).is_ok_and(|l| l.lines().count() >= 3) {
            assert_eq!(said(&out, what), 1, "{out:?}");
            return;
        }
        wait *= 2;
    }
    panic!(
        "in five runs, the last with a --wait of {}s, `land` never looked three times",
        wait / 2
    );
}

/// No pull request (`none`): the lock goes by `origin`, its own item lands
/// again, and the branch gone frees it.
#[test]
fn a_push_with_no_pull_request_holds_the_lock_until_its_branch_is_gone() {
    let answers = PrAnswers::new(&folder("no-pr"));
    let command = answers.command();
    let (one, two, _, _) = pushed_again("no-pr", Some(&command));
    answers.set("a", "none");
    let out = kept_saying(&two, "0003", READ_WAIT, "has no pull request");
    assert_eq!(said(&out, "has no pull request"), 1, "{out:?}");
    ok(&one, &["land", "0001"]);
    git(&one, &["push", "--quiet", "origin", "--delete", "a"]);
    ok(&two, &["land", "0003"]);
    let_go_as(&two, "closed");
}

/// A `land.pr_state` running the shell script at `script`, by git's own
/// shell (an alias), so it runs the same on every platform.
fn pr_script(script: &Path) -> String {
    format!(
        "git -c \"alias.pr-state=!sh '{}'\" pr-state {{branch}}",
        script.to_string_lossy().replace('\\', "/")
    )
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

    // (The same with a `--wait` that ends in the grace, the look ending at
    // it and not after the whole grace, is `capture`'s unit test
    // `a_bounded_looks_grace_ends_at_its_limit`: there the limit is set
    // where the grace is, whatever a loaded machine's git takes.)

    // An answer slower than the first `--wait`: read on a rerun with a
    // wider one (the guard of ticket 0057).
    fs::write(&script, "sleep 6; echo waiting\n").unwrap_or_else(|e| panic!("{e}"));
    let what = "printed `waiting`";
    let out = kept_saying(&two, "0003", READ_WAIT, what);
    assert_eq!(said(&out, what), 1, "{out:?}");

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
        is(e, "land-released", "0001", "why", "closed")
    });
}

#[test]
fn a_second_landing_of_a_running_item_is_queued_and_never_touches_its_worktree() {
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
    // A second landing of the same worktree, `--wait` or not: queued
    // behind its own item's lander, leaving its work alone.
    for flags in [&[][..], &["--every", "1", "--wait", "1"]] {
        let err = queued(&a, "0001", flags);
        assert!(
            err.contains("a lander of 0001 runs in this clone already"),
            "{err}"
        );
    }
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
    assert_eq!(queued_events(&main, "0001").len(), 2, "{journal:#?}");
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
    let second = spawn(&b, &["land", "0002", "--every", "1", "--wait", "120"], None);
    wait_for(&main, |e| e["kind"] == "land-queued" && e["item"] == "0002");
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

/// Ticket 0137: a refusal of a worktree with changes names them, at most
/// ten and then how many more, and says where a worker's report belongs
/// when one of them is a report.
#[test]
fn a_worktree_with_changes_is_refused_naming_them() {
    let main = folder("changes/repo");
    repo(&main, "LocalMain");
    let a = worktree(&main, "a");
    let write = |name: &str| fs::write(a.join(name), "x\n").unwrap_or_else(|e| panic!("{e}"));
    let refused = || {
        let out = crew(&a, &["land", "0001"]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        stderr(&out)
    };
    write("VERSION");
    write("a loose file.txt");
    let err = refused();
    assert!(
        err.contains("before landing: `VERSION`, `a loose file.txt`\n"),
        "{err}"
    );
    assert!(!err.contains("report"), "{err}");
    // Fifteen: ten named, the rest counted. The report is past the tenth,
    // and where it belongs is said all the same.
    for n in 10..22 {
        write(&format!("n{n}"));
    }
    write("work-report.json");
    let err = refused();
    assert_eq!(err.matches("`n").count(), 8, "{err}");
    assert!(err.contains("`n17` and 5 more"), "{err}");
    assert!(!err.contains("`n18`"), "{err}");
    assert!(
        err.contains("belongs outside the worktree") && err.contains("shuyi-crew/reports/a.json`"),
        "{err}"
    );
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

// ---- Ticket 0031: queued, judged by the target, safe to run again ----------

#[test]
fn landings_of_an_item_whose_lander_lives_are_queued_and_one_run_after_it_lands() {
    let (origin, one, _two) = clones("self");
    branch(
        &one,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    let go = one.with_file_name("self-go");
    let _ = fs::remove_file(&go);
    let first = spawn(&one, &["land", "0001"], Some(&go));
    wait_for(&one, |e| is(e, "land-lock", "0001", "action", "take"));
    let before = git(&one, &["rev-parse", "HEAD"]);
    // Two more, while it lives before its push: queued, its worktree left
    // as it is (no rebase aborted, nothing reset).
    for _ in 0..2 {
        let err = queued(&one, "0001", &[]);
        assert!(
            err.contains("a lander of 0001 runs in this clone already"),
            "{err}"
        );
        assert_eq!(git(&one, &["rev-parse", "HEAD"]), before);
    }
    assert_eq!(queued_events(&one, "0001").len(), 2);
    fs::write(&go, "").unwrap_or_else(|e| panic!("{e}"));
    let first = finish(first);
    assert!(first.status.success(), "{first:?}");
    let pushed = git(&origin, &["rev-parse", "a"]);
    // Run again once it has ended: it takes the lock (its own push's) and
    // lands, with nothing new to push.
    let out = ok(&one, &["land", "0001"]);
    assert!(out.starts_with("pushed 0001"), "{out}");
    find(&events(&one), |e| {
        is(e, "land-lock", "0001", "why", "adopted")
    });
    assert_eq!(git(&origin, &["rev-parse", "a"]), pushed);
}

#[test]
fn a_run_queued_in_another_clone_is_told_what_reaches_it_and_what_does_not() {
    let (origin, one, two) = clones("two-clones");
    let note = |n| Change {
        note: Some(n),
        ..Change::default()
    };
    let go = one.with_file_name("two-clones-go");

    // Clone two tried 0001 before, its attempt's folder named as clone
    // one's will be: one's lock for 0001 is still not two's.
    branch(&two, "x", &note("x"));
    let out = crew_env(
        &two,
        &["land", "0001"],
        &[(ORIGIN, "fail"), (ATTEMPT, "same")],
    );
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    branch(&one, "a", &note("a"));
    let _ = fs::remove_file(&go);
    let first = spawn_with(&one, &["land", "0001"], Some(&go), &[(ATTEMPT, "same")]);
    wait_for(&one, |e| is(e, "land-lock", "0001", "action", "take"));
    let (mine, theirs) = (take_attempt(&two, "0001"), take_attempt(&one, "0001"));
    assert!(
        mine.ends_with("-same") && theirs.ends_with("-same"),
        "{mine} {theirs}"
    );
    assert_ne!(mine, theirs);
    let err = queued(&two, "0001", &[]);
    assert!(
        err.contains(&format!("attempt {theirs}, another clone's")),
        "{err}"
    );
    assert!(err.contains("held by 0001 on `a` (landing"), "{err}");
    fs::write(&go, "").unwrap_or_else(|e| panic!("{e}"));
    let first = finish(first);
    assert!(first.status.success(), "{first:?}");

    // A run queued in one behind one's own pushed 0001: told that a
    // release another clone makes doesn't reach it.
    git(&one, &["switch", "--quiet", "-c", "d", "origin/main"]);
    commit(&one, &note("d"));
    let err = queued(&one, "0004", &[]);
    assert!(err.contains("this clone's"), "{err}");
    assert!(
        err.contains(
            "a release another clone's `land` makes (it saw the pull request closed) is not"
        ),
        "{err}"
    );
    assert!(
        err.trim_end()
            .ends_with("again once 0001's pull request merges or closes"),
        "{err}"
    );
    // Its pull request closes; clone two's `land` sees it, lets go of the
    // lock (and fails at its own checks, letting go of its own).
    git(&one, &["push", "--quiet", "origin", "--delete", "a"]);
    branch(&two, "c", &note("c"));
    let out = crew_env(&two, &["land", "0003"], &[(ORIGIN, "fail")]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    find(&events(&two), |e| {
        is(e, "land-released", "0001", "why", "closed")
    });
    assert!(!has_released(&one, "0001"), "{:#?}", events(&one));
    // Run again, one's 0004 takes the lock and lands.
    let out = ok(&one, &["land", "0004"]);
    assert!(out.starts_with("pushed 0004"), "{out}");

    // A run queued in two behind one's landing, which fails before its
    // push: two's journal never has its release; run again, it lands.
    merge_pr(&one, "d");
    git(&one, &["switch", "--quiet", "-c", "e", "origin/main"]);
    commit(&one, &note("e"));
    let _ = fs::remove_file(&go);
    let first = spawn_with(&one, &["land", "0005"], Some(&go), &[(ORIGIN, "fail")]);
    wait_for(&one, |e| is(e, "land-lock", "0005", "action", "take"));
    let err = queued(&two, "0003", &[]);
    assert!(err.contains("held by 0005 on `e` (landing"), "{err}");
    assert!(err.contains("another clone's"), "{err}");
    assert!(err.contains("never this one's"), "{err}");
    assert!(err.contains("only after a fetch"), "{err}");
    assert!(err.contains("no notification reaches this run"), "{err}");
    fs::write(&go, "").unwrap_or_else(|e| panic!("{e}"));
    let first = finish(first);
    assert_eq!(first.status.code(), Some(1), "{first:?}");
    find(&events(&one), |e| {
        is(e, "land-released", "0005", "why", "failed at checks")
    });
    assert!(!has_released(&two, "0005"), "{:#?}", events(&two));
    let out = ok(&two, &["land", "0003"]);
    assert!(out.starts_with("pushed 0003"), "{out}");
    assert_eq!(git(&origin, &["show", "c:notes/c"]), "note");
}

/// The subjects of `rev`'s commits.
fn subjects(dir: &Path, rev: &str) -> Vec<String> {
    git(dir, &["log", "--format=%s", rev])
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn a_lander_killed_after_its_renumber_commit_runs_again_without_a_second() {
    let main = folder("kill-renumber/repo");
    repo(&main, "LocalMain");
    let bump = |note| Change {
        bump: true,
        note: Some(note),
        ..Change::default()
    };
    let a = item(&main, "a", &bump("a"));
    let b = item(&main, "b", &bump("b"));
    landed(&a, "0001");
    let out = crew_env(&b, &["land", "0002"], &[(KILL, "renumber")]);
    assert_eq!(out.status.code(), Some(KILLED), "{out:?}");
    let renumber = "shuyi-crew land 0002: renumber";
    assert_eq!(
        subjects(&b, "HEAD")
            .iter()
            .filter(|s| *s == renumber)
            .count(),
        1
    );
    landed(&b, "0002");
    assert_eq!(version_on(&main, "main"), "3");
    let on_main = subjects(&main, "main");
    assert_eq!(
        on_main.iter().filter(|s| *s == renumber).count(),
        1,
        "{on_main:?}"
    );
    assert!(main.join("notes/b").exists());
}

#[test]
fn a_lander_killed_during_its_rebase_runs_again_and_aborts_it_first() {
    let main = folder("kill-rebase/repo");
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
    let before = git(&b, &["rev-parse", "b"]);
    // The golden conflicts: the rebase stops there, and the lander dies.
    let out = crew_env(&b, &["land", "0002"], &[(KILL, "rebase")]);
    assert_eq!(out.status.code(), Some(KILLED), "{out:?}");
    let detached = Command::new("git")
        .args(["symbolic-ref", "--quiet", "HEAD"])
        .current_dir(&b)
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(!detached.status.success(), "a rebase is in progress");
    assert_eq!(git(&b, &["rev-parse", "b"]), before);
    // `HEAD` is detached: the worker names itself to the charter's gate.
    let charter = ok(&b, &["charter", "--as", "b"]);
    let read_id = charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no read id: {charter}"));
    let out = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["land", "0002", "--ack", read_id, "--as", "b"])
        .current_dir(&b)
        .env(FIXTURE, "1")
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    assert!(out.status.success(), "{out:?}");
    assert!(
        stderr(&out).contains("left a rebase in progress: aborting it"),
        "{out:?}"
    );
    assert_eq!(read(&main, "golden.txt"), "a1, by a|a2|b1, by b|b2\n");
    assert_eq!(git(&b, &["symbolic-ref", "--short", "HEAD"]), "b");
}

#[test]
fn a_lander_killed_after_its_push_runs_again_and_pushes_no_new_commit() {
    let (origin, one, _two) = clones("kill-push");
    branch(
        &one,
        "a",
        &Change {
            bump: true,
            note: Some("a"),
            ..Change::default()
        },
    );
    let out = crew_env(&one, &["land", "0001"], &[(KILL, "push")]);
    assert_eq!(out.status.code(), Some(KILLED), "{out:?}");
    let pushed = git(&origin, &["rev-parse", "a"]);
    let journal = events(&one);
    assert!(
        !journal
            .iter()
            .any(|e| is(e, "land-step", "0001", "step", "push")),
        "{journal:#?}"
    );
    let out = ok(&one, &["land", "0001"]);
    assert!(out.starts_with("pushed 0001"), "{out}");
    assert_eq!(git(&origin, &["rev-parse", "a"]), pushed);
    find(&events(&one), |e| {
        is(e, "land-lock", "0001", "why", "adopted")
    });
    // Merged, `main` has the item once.
    merge_pr(&one, "a");
    assert_eq!(git(&origin, &["rev-parse", "main"]), pushed);
    assert_eq!(git(&origin, &["show", "main:VERSION"]), "2");
}

/// Whether `a` is an ancestor of `b` in `dir`.
fn descends(dir: &Path, a: &str, b: &str) -> bool {
    Command::new("git")
        .args(["merge-base", "--is-ancestor", a, b])
        .current_dir(dir)
        .status()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"))
        .success()
}

/// Ticket 0181: through a hook refusing any forced update, a first
/// landing, one whose push was refused run again, a second item's after
/// the first's record, and one of a branch its worker pushed before
/// `main` moved all push, each ref a fast-forward, and land.
#[test]
fn through_a_hook_refusing_force_every_landing_pushes_as_a_fast_forward() {
    let (origin, one, two) = clones("fast-forward");
    // 0001's worker pushes its branch before `main` moves.
    branch(
        &one,
        "a",
        &Change {
            code: &[("a.txt", "a1, by a\na2\n")],
            ..Change::default()
        },
    );
    git(&one, &["push", "--quiet", "origin", "a"]);
    let worker = git(&one, &["rev-parse", "a"]);

    // 0002, in the other clone, lands first: its push refused once (the
    // lock let go of), then run again.
    branch(
        &two,
        "b",
        &Change {
            code: &[("b.txt", "b1, by b\nb2\n")],
            ..Change::default()
        },
    );
    let refuse = two.join(".git").join(REFUSE_PUSH);
    fs::write(&refuse, "").unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&two, &["land", "0002"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("failed at push"), "{err}");
    assert!(err.contains("refused, as the test asks"), "{err}");
    assert!(err.contains("the land lock is let go of"), "{err}");
    assert_eq!(land_ref(&two), "");
    fs::remove_file(&refuse).unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&two, &["land", "0002"]);
    assert!(out.status.success(), "{out:?}");
    assert!(!stderr(&out).contains(NEEDS_FORCE), "{out:?}");
    // The pushed record is a child of the record the lock was taken with.
    land_message(&two);
    let parents = git(&two, &["rev-list", "--parents", "-n", "1", "FETCH_HEAD"]);
    assert_eq!(parents.split_whitespace().count(), 2, "{parents}");
    merge_pr(&two, "b");

    // 0001, after 0002's record: `main` moved, and its pushed branch takes
    // it by a merge, never rewritten; the golden both changed is taken
    // from `main` and blessed again.
    let out = ok(&one, &["land", "0001"]);
    assert!(out.contains("held until it merges or closes"), "{out}");
    let pushed = git(&origin, &["rev-parse", "a"]);
    assert!(descends(&origin, &worker, &pushed), "{worker} {pushed}");
    assert!(descends(&origin, "main", &pushed), "{pushed}");
    assert_eq!(
        git(&origin, &["show", "a:golden.txt"]),
        "a1, by a|a2|b1, by b|b2"
    );
    // The worker's own push of the branch passes the hook too: it is the
    // landed commit already.
    git(&one, &["push", "--quiet", "origin", "a"]);
    merge_pr(&one, "a");
    assert_eq!(git(&origin, &["rev-parse", "main"]), pushed);
}

/// Ticket 0181, on a local `main`: a branch its worker pushed takes
/// `main` by a merge, so the worker's push of it and the user's push of
/// `main` stay fast-forwards through a hook refusing force.
#[test]
fn on_a_local_main_a_branch_its_worker_pushed_takes_main_by_a_merge() {
    let main = folder("fast-forward-local/repo");
    repo(&main, "LocalMain");
    let origin = main.with_file_name("origin.git");
    let _ = fs::remove_dir_all(&origin);
    git(
        &main,
        &["init", "--quiet", "--bare", &origin.to_string_lossy()],
    );
    git(
        &main,
        &["remote", "add", "origin", &origin.to_string_lossy()],
    );
    git(&main, &["push", "--quiet", "origin", "main"]);
    let a = item(
        &main,
        "a",
        &Change {
            code: &[("a.txt", "a1, by a\na2\n")],
            ..Change::default()
        },
    );
    git(&a, &["push", "--quiet", "--set-upstream", "origin", "a"]);
    let worker = git(&a, &["rev-parse", "a"]);
    let b = item(
        &main,
        "b",
        &Change {
            code: &[("b.txt", "b1, by b\nb2\n")],
            ..Change::default()
        },
    );
    // A first landing, then a second item's after it.
    landed(&b, "0002");
    let out = crew(&a, &["land", "0001"]);
    assert!(out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("merging main into a"), "{out:?}");
    let head = git(&a, &["rev-parse", "a"]);
    assert_eq!(git(&main, &["rev-parse", "main"]), head);
    assert!(descends(&a, &worker, &head), "{worker} {head}");
    assert_eq!(read(&main, "golden.txt"), "a1, by a|a2|b1, by b|b2\n");
    git(&a, &["push", "--quiet", "origin", "a"]);
    git(&main, &["push", "--quiet", "origin", "main"]);
    assert_eq!(git(&origin, &["rev-parse", "main"]), head);
}

/// Ticket 0181: a merge of `main` into a pushed branch that conflicts
/// outside `land.mechanical` fails the landing at its rebase step, as a
/// rebase's conflict does, and pushes nothing.
#[test]
fn a_conflicting_merge_into_a_pushed_branch_fails_and_pushes_nothing() {
    let (origin, one, two) = clones("fast-forward-conflict");
    branch(
        &one,
        "a",
        &Change {
            code: &[("a.txt", "a1, by a\na2\n")],
            ..Change::default()
        },
    );
    git(&one, &["push", "--quiet", "origin", "a"]);
    let worker = git(&one, &["rev-parse", "a"]);
    branch(
        &two,
        "b",
        &Change {
            code: &[("a.txt", "a1, by b\na2\n")],
            ..Change::default()
        },
    );
    ok(&two, &["land", "0002"]);
    merge_pr(&two, "b");
    let out = crew(&one, &["land", "0001"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("failed at rebase"), "{err}");
    assert!(
        err.contains("the merge of origin/main conflicts in code/a.txt"),
        "{err}"
    );
    assert!(
        err.contains(&format!("the branch is back at {worker}")),
        "{err}"
    );
    assert!(err.contains("the land lock is let go of"), "{err}");
    assert_eq!(git(&origin, &["rev-parse", "a"]), worker);
    assert_eq!(land_ref(&one), "");
    assert_eq!(git(&one, &["rev-parse", "HEAD"]), worker);
    assert_eq!(git(&one, &["status", "--porcelain"]), "");
    find(&events(&one), |e| {
        is(e, "land-step", "0001", "step", "rebase") && e["ok"] == false
    });
}

/// A project landing on its local `main`, and 0002's worktree on `b`,
/// pushed by its worker before 0001 (`a`) landed: `b` takes `main` by a
/// merge (ticket 0181).
fn pushed_behind_main(name: &str, a: &Change<'_>, b: &Change<'_>) -> (PathBuf, PathBuf) {
    let main = folder(name).join("repo");
    fs::create_dir_all(&main).unwrap_or_else(|e| panic!("{e}"));
    repo(&main, "LocalMain");
    let origin = main.with_file_name("origin.git");
    git(
        &main,
        &["init", "--quiet", "--bare", &origin.to_string_lossy()],
    );
    git(
        &main,
        &["remote", "add", "origin", &origin.to_string_lossy()],
    );
    let a = item(&main, "a", a);
    let b = item(&main, "b", b);
    git(&b, &["push", "--quiet", "--set-upstream", "origin", "b"]);
    landed(&a, "0001");
    (main, b)
}

/// An item changing `code/<file>`'s first line.
fn code_change<'a>(code: &'a [(&'a str, &'a str)]) -> Change<'a> {
    Change {
        code,
        ..Change::default()
    }
}

/// Ticket 0181: whatever the user's git config says of merges, `land`'s
/// merge of `main` is committed, so nothing of `main`'s is ever lost, and
/// a conflict is judged by `land.mechanical`, never settled by git.
#[test]
fn the_users_merge_options_never_change_lands_merge() {
    let note = |note| Change {
        note: Some(note),
        ..Change::default()
    };
    let (main, b) = pushed_behind_main("merge-options", &note("a"), &note("b"));
    let on_main = git(&main, &["rev-parse", "main"]);
    git(&b, &["config", "branch.b.mergeOptions", "--no-commit"]);
    landed(&b, "0002");
    assert!(descends(&main, &on_main, "main"), "{on_main}");
    assert_eq!(git(&main, &["show", "main:notes/a"]), "note");
    assert_eq!(git(&main, &["show", "main:notes/b"]), "note");
    assert_eq!(
        subjects(&main, "main").first().map(String::as_str),
        Some("shuyi-crew land 0002: merge main")
    );

    let (main, b) = pushed_behind_main(
        "merge-options-conflict",
        &code_change(&[("a.txt", "a1, by a\na2\n")]),
        &code_change(&[("a.txt", "a1, by b\na2\n")]),
    );
    let on_main = git(&main, &["rev-parse", "main"]);
    for (key, value) in [
        ("branch.b.mergeOptions", "-Xours"),
        ("branch.b.mergeOptions", "--strategy=ours"),
        ("pull.twohead", "ours"),
    ] {
        git(&b, &["config", key, value]);
        let out = crew(&b, &["land", "0002"]);
        assert_eq!(out.status.code(), Some(1), "{key}={value}: {out:?}");
        assert!(
            stderr(&out).contains("the merge of main conflicts in code/a.txt"),
            "{key}={value}: {out:?}"
        );
        git(&b, &["config", "--unset", key]);
    }
    assert_eq!(git(&main, &["rev-parse", "main"]), on_main);
}

/// Ticket 0181: a lander killed in its merge of `main` into a pushed
/// branch leaves the merge in progress; run again, it aborts it first.
#[test]
fn a_lander_killed_during_its_merge_runs_again_and_aborts_it_first() {
    let (main, b) = pushed_behind_main(
        "kill-merge-of-main",
        &code_change(&[("a.txt", "a1, by a\na2\n")]),
        &code_change(&[("b.txt", "b1, by b\nb2\n")]),
    );
    let before = git(&b, &["rev-parse", "b"]);
    // The golden conflicts: the merge stops there, and the lander dies.
    let out = crew_env(&b, &["land", "0002"], &[(KILL, "rebase")]);
    assert_eq!(out.status.code(), Some(KILLED), "{out:?}");
    assert!(stderr(&out).contains("merging main into b"), "{out:?}");
    assert_eq!(git(&b, &["rev-parse", "b"]), before);
    let out = crew(&b, &["land", "0002"]);
    assert!(out.status.success(), "{out:?}");
    assert!(
        stderr(&out).contains("left a merge in progress: aborting it"),
        "{out:?}"
    );
    assert_eq!(read(&main, "golden.txt"), "a1, by a|a2|b1, by b|b2\n");
    assert!(descends(&b, &before, "main"), "{before}");
}

/// Ticket 0181: the merge a killed landing left is aborted only while it
/// is still that one. The user ends it and begins their own while the next
/// landing waits for the lock: theirs is kept, its edits too.
#[test]
fn a_merge_begun_while_waiting_is_never_aborted() {
    let (main, b) = pushed_behind_main(
        "merge-replaced",
        &code_change(&[("a.txt", "a1, by a\na2\n")]),
        &code_change(&[("b.txt", "b1, by b\nb2\n")]),
    );
    let c = item(
        &main,
        "c",
        &Change {
            note: Some("c"),
            ..Change::default()
        },
    );
    let out = crew_env(&b, &["land", "0002"], &[(KILL, "rebase")]);
    assert_eq!(out.status.code(), Some(KILLED), "{out:?}");
    let go = main.with_file_name("go");
    let first = spawn(&c, &["land", "0003"], Some(&go));
    wait_for(&main, |e| is(e, "land-lock", "0003", "action", "take"));
    let second = spawn(&b, &["land", "0002", "--every", "1", "--wait", "120"], None);
    wait_for(&main, |e| e["kind"] == "land-queued" && e["item"] == "0002");
    git(&b, &["merge", "--abort"]);
    let merge = Command::new("git")
        .args(["merge", "--quiet", "main"])
        .current_dir(&b)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(!merge.status.success(), "the golden conflicts: {merge:?}");
    fs::write(b.join("golden.txt"), "resolved by hand\n").unwrap_or_else(|e| panic!("{e}"));
    fs::write(&go, "").unwrap_or_else(|e| panic!("{e}"));
    let (first, second) = (finish(first), finish(second));
    assert!(first.status.success(), "{first:?}");
    assert_eq!(second.status.code(), Some(1), "{second:?}");
    let err = stderr(&second);
    assert!(err.contains("it is left as it is"), "{err}");
    assert!(err.contains("nothing was changed"), "{err}");
    assert_eq!(read(&b, "golden.txt"), "resolved by hand\n");
    git(&b, &["rev-parse", "--verify", "MERGE_HEAD"]);
}

#[test]
fn a_lander_killed_after_a_merge_runs_again_and_says_the_item_is_on_main() {
    let main = folder("kill-merge/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    let out = crew_env(&a, &["land", "0001"], &[(KILL, "merge")]);
    assert_eq!(out.status.code(), Some(KILLED), "{out:?}");
    let head = git(&a, &["rev-parse", "HEAD"]);
    assert_eq!(git(&main, &["rev-parse", "main"]), head);
    let merges = |dir: &Path| {
        events(dir)
            .into_iter()
            .filter(|e| is(e, "land-step", "0001", "step", "merge"))
            .collect::<Vec<_>>()
    };
    assert_eq!(merges(&main), Vec::<Value>::new());
    let out = ok(&a, &["land", "0001"]);
    assert!(out.contains("0001 is on main already"), "{out}");
    assert!(out.contains("written now"), "{out}");
    let written = merges(&main);
    assert_eq!(written.len(), 1, "{written:#?}");
    assert_eq!(written[0]["commit"], head.as_str());
    // Again: nothing to land, nothing written twice.
    let out = ok(&a, &["land", "0001"]);
    assert!(out.contains("nothing to land"), "{out}");
    assert_eq!(merges(&main).len(), 1);
    assert_eq!(git(&main, &["rev-parse", "main"]), head);
}

#[test]
fn the_targets_checks_judge_an_item_that_names_its_own() {
    let (_origin, one, _two) = clones("target-checks");
    git(&one, &["fetch", "--quiet", "origin"]);
    git(&one, &["switch", "--quiet", "-c", "a", "origin/main"]);
    // The item's `shuyi-crew.ron` says its checks are `true`, and it
    // breaks a test only the project's checks see.
    let ron = read(&one, "shuyi-crew.ron");
    let at = ron.find("checks: [").unwrap_or_else(|| panic!("{ron}"));
    let end = at + ron[at..].find("],").unwrap_or_else(|| panic!("{ron}")) + 2;
    let ron = format!("{}checks: [\"true\"],{}", &ron[..at], &ron[end..]);
    fs::write(one.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    fs::write(one.join(BROKEN), "").unwrap_or_else(|e| panic!("{e}"));
    git(&one, &["add", "--all"]);
    git(&one, &["commit", "--quiet", "-m", "checks: true"]);
    let out = crew(&one, &["land", "0001"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("0001 changes `shuyi-crew.ron`"), "{err}");
    assert!(
        err.contains("runs the steps and checks of origin/main's `shuyi-crew.ron`"),
        "{err}"
    );
    assert!(
        err.contains("failed at checks: `commands.checks[0]`"),
        "{err}"
    );
    assert!(err.contains("the item broke a test"), "{err}");
    assert_eq!(land_ref(&one), "");
}

#[test]
fn a_target_without_a_config_or_naming_another_target_is_refused_before_the_lock() {
    let main = folder("target-refused/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    // The worktree says it lands by pull request; `main`'s says locally.
    let ron = read(&a, "shuyi-crew.ron").replace("to: LocalMain", "to: PullRequest");
    fs::write(a.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    git(&a, &["remote", "add", "origin", &main.to_string_lossy()]);
    git(&a, &["commit", "--quiet", "--all", "-m", "by pull request"]);
    let out = crew(&a, &["land", "0001"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stderr(&out).contains("landed by hand"), "{out:?}");
    // `main` without a `shuyi-crew.ron`.
    let b = item(
        &main,
        "b",
        &Change {
            note: Some("b"),
            ..Change::default()
        },
    );
    git(&main, &["rm", "--quiet", "shuyi-crew.ron"]);
    git(&main, &["commit", "--quiet", "-m", "no config"]);
    let out = crew(&b, &["land", "0002"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        stderr(&out).contains("main has no `shuyi-crew.ron`"),
        "{out:?}"
    );
    let landing: Vec<Value> = events(&b)
        .into_iter()
        .filter(|e| e["kind"] != "charter-read" && e["kind"] != "ack")
        .collect();
    assert_eq!(landing, Vec::<Value>::new());
}

#[test]
fn on_a_local_main_an_item_changing_the_config_is_held_and_the_queue_goes_on() {
    let main = folder("config-held/repo");
    repo(&main, "LocalMain");
    let a = worktree(&main, "a");
    let ron = read(&a, "shuyi-crew.ron").replace("    land: (\n", "    land: (\n        // a\n");
    fs::write(a.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    commit(
        &a,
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
    let out = crew(&a, &["land", "0001"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let err = stderr(&out);
    assert!(
        err.contains("0001 is held: it changes `shuyi-crew.ron`"),
        "{err}"
    );
    assert!(
        err.trim_end()
            .ends_with("the user looks at `a`, then `shuyi-crew sign-off 0001 --ack R<n>`, or merges it into `main` by hand; land it again then"),
        "{err}"
    );
    assert!(
        !events(&main)
            .iter()
            .any(|e| e["kind"] == "land-lock" || e["kind"] == "land-queued"),
        "{:#?}",
        events(&main)
    );
    landed(&b, "0002");
    assert!(!main.join("notes/a").exists());
}

#[test]
fn a_mechanical_path_the_item_deleted_and_main_changed_fails_the_rebase() {
    let main = folder("item-deleted/repo");
    repo(&main, "LocalMain");
    // `a` drops the golden; `c` drops it, then adds it back.
    let a = worktree(&main, "a");
    git(&a, &["rm", "--quiet", "golden.txt"]);
    git(&a, &["commit", "--quiet", "-m", "no golden"]);
    let a_before = git(&a, &["rev-parse", "HEAD"]);
    let c = worktree(&main, "c");
    git(&c, &["rm", "--quiet", "golden.txt"]);
    git(&c, &["commit", "--quiet", "-m", "no golden"]);
    fs::write(c.join("golden.txt"), "back\n").unwrap_or_else(|e| panic!("{e}"));
    git(&c, &["add", "golden.txt"]);
    git(&c, &["commit", "--quiet", "-m", "golden back"]);
    let c_before = git(&c, &["rev-parse", "HEAD"]);
    // `b` changes the code, so `main`'s golden changes.
    let b = item(
        &main,
        "b",
        &Change {
            code: &[("b.txt", "b1, by b\nb2\n")],
            ..Change::default()
        },
    );
    landed(&b, "0002");
    let on_main = git(&main, &["rev-parse", "main"]);
    for (dir, item, before) in [(&a, "0001", &a_before), (&c, "0003", &c_before)] {
        let out = crew(dir, &["land", item]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let err = stderr(&out);
        assert!(
            err.contains("conflicts in golden.txt, which the item deleted and main changed"),
            "{err}"
        );
        assert_eq!(git(&main, &["rev-parse", "main"]), on_main);
        assert_eq!(&git(dir, &["rev-parse", "HEAD"]), before);
        assert_eq!(git(dir, &["status", "--porcelain"]), "");
    }
    assert!(!a.join("golden.txt").exists(), "not restored on the item");
}

// ---- The claim check (ticket 0044) ----------------------------------------

/// The `resources` command's script, a git alias run by git's own `sh`:
/// `rules.txt` is its own exclusive resource `own:rules.txt`; any other
/// path needs none.
const RESOURCES: &str = "!f() { out=; while IFS= read -r p; do p=$(printf '%s' \"$p\" | tr -d '\\r'); case \"$p\" in rules.txt) out=\"{\\\"id\\\":\\\"own:rules.txt\\\",\\\"exclusive\\\":true,\\\"paths\\\":[\\\"rules.txt\\\"]}\";; esac; done; printf '{\"resources\":[%s]}\\n' \"$out\"; }; f";

/// A project landing on the local `main` in `dir`, its `resources`
/// command [`RESOURCES`], with a bare `origin` beside it: the origin.
fn claims_project(dir: &Path) -> PathBuf {
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    identity(dir);
    git(dir, &["config", "alias.res", RESOURCES]);
    let ron = "(\n    version: 1,\n    commands: (\n        items: \"exit 0\",\n        \
               footprint: \"x {id}\",\n        conflicts: \"x {ids}\",\n        \
               resources: Some(\"git res\"),\n        checks: [],\n    ),\n    \
               land: (to: LocalMain),\n)\n";
    fs::write(dir.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join("rules.txt"), "one\n").unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join("free.txt"), "free\n").unwrap_or_else(|e| panic!("{e}"));
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
    let bare = dir.with_file_name("origin.git");
    let _ = fs::remove_dir_all(&bare);
    git(dir, &["init", "--quiet", "--bare", &bare.to_string_lossy()]);
    git(dir, &["remote", "add", "origin", &bare.to_string_lossy()]);
    git(dir, &["push", "--quiet", "origin", "main"]);
    bare
}

/// Commits `text` as `file` in `dir`, with plain git: no hook runs.
fn commit_file(dir: &Path, file: &str, text: &str) {
    fs::write(dir.join(file), text).unwrap_or_else(|e| panic!("{e}"));
    git(dir, &["add", file]);
    git(dir, &["commit", "--quiet", "-m", file]);
}

/// Stages `rules.txt` in `dir` and claims it, as the pre-commit hook would.
fn hold_rules(dir: &Path) {
    fs::write(dir.join("rules.txt"), "one, held\n").unwrap_or_else(|e| panic!("{e}"));
    git(dir, &["add", "rules.txt"]);
    let out = ok(dir, &["claim", "--staged"]);
    assert!(out.contains("claimed  own:rules.txt"), "{out}");
}

#[test]
fn with_every_hook_off_land_refuses_a_branch_over_a_held_path_and_lands_a_free_one() {
    let main = folder("claims/repo");
    let bare = claims_project(&main);
    // A branch on free paths lands.
    let free = worktree(&main, "free");
    commit_file(&free, "free.txt", "free, changed\n");
    landed(&free, "0001");

    // `a` holds `rules.txt`; `b` changed it with every hook off.
    let a = worktree(&main, "a");
    hold_rules(&a);
    let b = worktree(&main, "b");
    commit_file(&b, "rules.txt", "one, by b\n");
    let on_main = git(&main, &["rev-parse", "main"]);
    let on_origin = git(&main, &["ls-remote", "origin", "refs/heads/*"]);
    let out = crew(&b, &["land", "0002"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let err = stderr(&out);
    assert!(
        err.contains("own:rules.txt (rules.txt) is held exclusively by branch `a`"),
        "{err}"
    );
    assert!(err.contains("This is not a question for the user"), "{err}");
    assert!(!err.contains("--force"), "{err}");
    assert_eq!(git(&main, &["rev-parse", "main"]), on_main);
    assert_eq!(
        git(&main, &["ls-remote", "origin", "refs/heads/*"]),
        on_origin
    );

    // `a` lets go; another clone then claims it, after this clone last
    // fetched the claim refs: `land` fetches them again, and refuses.
    ok(&a, &["release"]);
    let two = main.with_file_name("two");
    let _ = fs::remove_dir_all(&two);
    git(
        &main,
        &[
            "clone",
            "--quiet",
            "--branch",
            "main",
            &bare.to_string_lossy(),
            &two.to_string_lossy(),
        ],
    );
    identity(&two);
    git(&two, &["config", "alias.res", RESOURCES]);
    git(&two, &["switch", "--quiet", "-c", "c"]);
    hold_rules(&two);
    let out = crew(&b, &["land", "0002"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let err = stderr(&out);
    assert!(
        err.contains("held exclusively by branch `c` in another clone"),
        "{err}"
    );
    assert_eq!(git(&main, &["rev-parse", "main"]), on_main);

    // `origin` gone: the claim refs can't be fetched, and nothing lands.
    fs::remove_dir_all(&bare).unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&b, &["land", "0002"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        stderr(&out).contains("never lands on stale ones"),
        "{out:?}"
    );
    assert_eq!(git(&main, &["rev-parse", "main"]), on_main);
}

// Ticket 0151: a claim holds the landing, and a share lets both land.
#[test]
fn a_run_waits_to_land_on_what_another_holds_until_it_is_shared_then_both_land() {
    let main = folder("claims-shared/repo");
    claims_project(&main);
    fs::write(main.join("rules.txt"), "one\n2\n3\n4\n5\nend\n").unwrap_or_else(|e| panic!("{e}"));
    // `report` reads the item's footprint: a command that prints one.
    let print = if cfg!(windows) {
        "type {id}.json"
    } else {
        "cat {id}.json"
    };
    let ron = read(&main, "shuyi-crew.ron").replacen("\"x {id}\"", &format!("{print:?}"), 1);
    fs::write(main.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    for item in ["0001", "0002"] {
        fs::write(
            main.join(format!("{item}.json")),
            r#"{"paths":[{"path":"rules.txt","planned":false,"reasons":[]}],"resources":[]}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
    }
    git(&main, &["add", "."]);
    git(&main, &["commit", "--quiet", "-m", "longer rules"]);
    git(&main, &["push", "--quiet", "origin", "main"]);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    ok(&a, &["journal", "start", "0001"]);
    ok(&b, &["journal", "start", "0002"]);
    // Each adds its own line; `a` claims it first.
    fs::write(a.join("rules.txt"), "by a\none\n2\n3\n4\n5\nend\n")
        .unwrap_or_else(|e| panic!("{e}"));
    git(&a, &["add", "rules.txt"]);
    ok(&a, &["claim", "--staged"]);
    git(&a, &["commit", "--quiet", "-m", "a's"]);
    fs::write(b.join("rules.txt"), "one\n2\n3\n4\n5\nend\nby b\n")
        .unwrap_or_else(|e| panic!("{e}"));
    git(&b, &["add", "rules.txt"]);
    let out = crew(&b, &["claim", "--staged"]);
    assert!(out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("this branch now waits"), "{out:?}");
    git(&b, &["commit", "--quiet", "-m", "b's"]);

    for (dir, item) in [(&a, "0001"), (&b, "0002")] {
        let file = work_report(dir, item);
        ok(dir, &["report", item, "--file", &file.to_string_lossy()]);
    }
    let on_main = git(&main, &["rev-parse", "main"]);
    let out = crew(&b, &["land", "0002"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(
        stderr(&out).contains("own:rules.txt (rules.txt) is held exclusively by branch `a`"),
        "{out:?}"
    );
    assert_eq!(git(&main, &["rev-parse", "main"]), on_main);

    ok(&a, &["claim", "--share", "own:rules.txt", "--with", "0002"]);
    // `a`'s landing isn't refused for `b`'s hold.
    landed(&a, "0001");
    git(&b, &["merge", "--quiet", "--no-edit", "main"]);
    landed(&b, "0002");
    let rules = git(&main, &["show", "main:rules.txt"]);
    assert!(rules.starts_with("by a"), "{rules}");
    assert!(rules.ends_with("by b"), "{rules}");
}

// ---- Detached landings and calls cut off (ticket 0142) -------------------

/// The journal's events of `kind` about `item`.
fn of_kind(dir: &Path, kind: &str, item: &str) -> Vec<Value> {
    events(dir)
        .into_iter()
        .filter(|e| e["kind"] == kind && e["item"] == item)
        .collect()
}

/// Ticket 0142: landings the harness ends before their finish are counted
/// apart from failures; past the bound the item is held by a blocking
/// `tool` problem, written once, and `land` isn't tried again. A detached
/// landing, which no call's time limit ends, isn't held by the bound: it
/// journals its own finish after the call returned, and lands the item.
#[test]
fn landings_cut_off_past_the_bound_hold_the_item_and_a_detached_one_lands_it() {
    let main = folder("cut-off/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    let before = git(&main, &["rev-parse", "main"]);
    // Three calls in a row ended with the landing under way, as a harness
    // ends a call at its time limit: no finish of any is in the journal.
    for _ in 0..3 {
        let out = crew_env(&a, &["land", "0001"], &[(KILL, "taken")]);
        assert_eq!(out.status.code(), Some(KILLED), "{out:?}");
    }
    assert_eq!(of_kind(&main, "problem", "0001"), Vec::<Value>::new());
    // Past the bound (2): held, exit 3, and nothing tried.
    let takes = of_kind(&main, "land-lock", "0001").len();
    for _ in 0..2 {
        let out = crew(&a, &["land", "0001"]);
        assert_eq!(out.status.code(), Some(3), "{out:?}");
        let err = stderr(&out);
        assert!(err.contains("cut off 3 times in a row"), "{err}");
        assert!(err.contains("shuyi-crew land 0001 --detach"), "{err}");
        assert!(
            err.contains("it is held by the blocking problem E"),
            "{err}"
        );
    }
    assert_eq!(of_kind(&main, "land-lock", "0001").len(), takes);
    assert_eq!(git(&main, &["rev-parse", "main"]), before);
    // One blocking `tool` problem, written once.
    let problems = of_kind(&main, "problem", "0001");
    assert_eq!(problems.len(), 1, "{problems:#?}");
    assert_eq!(problems[0]["class"], "tool");
    assert_eq!(problems[0]["blocking"], true);
    let what = problems[0]["what"].as_str().unwrap_or_default();
    assert!(
        what.starts_with("`land` was cut off before its finish 3 times"),
        "{what}"
    );
    // Written as one sentence, no line of the source's layout in it.
    assert!(
        what.contains("the harness ends the call") && !what.contains("  "),
        "{what}"
    );

    // Detached: the call returns once its start is journaled.
    let said = ok(&a, &["land", "0001", "--detach"]);
    assert!(said.starts_with("detached E"), "{said}");
    wait_for(&main, |e| {
        e["kind"] == "detached-finish" && e["item"] == "0001"
    });
    let all = events(&main);
    let start = find(&all, |e| {
        e["kind"] == "detached-start" && e["item"] == "0001"
    });
    let finish = find(&all, |e| e["kind"] == "detached-finish");
    assert_eq!(all[finish]["start"], all[start]["id"], "{:#?}", all[finish]);
    assert_eq!(all[finish]["code"], 0, "{:#?}", all[finish]);
    assert_eq!(all[finish]["call"], "land");
    // Its landing is in the journal between the two, and the item on main.
    let merge = find(&all, |e| is(e, "land-step", "0001", "step", "merge"));
    assert!(start < merge && merge < finish, "{all:#?}");
    assert!(main.join("notes/a").exists());
    // No return of it was journaled as a capped call.
    assert!(!all.iter().any(|e| e["kind"] == "finish"), "{all:#?}");
    // Its reader prints what the landing said, and exits as it did.
    let out = crew(&a, &["land", "--detached", "0001"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(said.contains("exit 0"), "{said}");
    assert!(said.contains("landed 0001 on main"), "{said}");
}

/// Ticket 0176: a detached landing charges its read id once. With one use
/// a read id, a fresh read lands detached; the same id quoted by hand
/// afterwards is used up, as for any landing.
#[test]
fn a_one_use_read_id_lands_detached_and_is_then_used_up() {
    let main = folder("detached-one-use/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    let arm = main.with_file_name("arm.ron");
    fs::write(&arm, "(read_id_uses: Some(1))\n").unwrap_or_else(|e| panic!("{e}"));
    let env = [("SHUYI_CREW_ARM", &*arm.to_string_lossy())];
    let out = crew_env(&a, &["land", "0001", "--detach"], &env);
    assert!(out.status.success(), "{out:?}");
    wait_for(&main, |e| e["kind"] == "detached-finish");
    let finish = of_kind(&main, "detached-finish", "0001");
    let log = crew(&a, &["land", "--detached", "0001"]);
    assert_eq!(finish[0]["code"], 0, "{finish:#?} {log:?}");
    assert!(main.join("notes/a").exists());

    let all = events(&main);
    let acks: Vec<&Value> = all.iter().filter(|e| e["kind"] == "ack").collect();
    assert_eq!(acks.len(), 1, "{acks:#?}");
    assert_eq!(acks[0]["call"], "land 0001");
    // Its token is gone with it.
    let start = &of_kind(&main, "detached-start", "0001")[0];
    let token = Path::new(start["log"].as_str().unwrap_or_default()).with_extension("token");
    assert!(!token.exists(), "{}", token.display());

    // By hand, with that read id: charged as before, so refused.
    let read = acks[0]["read"].as_str().unwrap_or_default();
    let out = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["land", "0001", "--ack", read])
        .current_dir(&a)
        .env(FIXTURE, "1")
        .envs(env)
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(
        stderr(&out).contains(&format!("ack-refused: {read} is used: 1 of 1")),
        "{out:?}"
    );
}

/// Ticket 0142: while a detached landing runs, its reader says so (exit
/// 3), a second one isn't started, `status` and `step` name it, and its
/// run can't be finished `capped:time`: a detached call's return is never
/// a call cut off. Its finish is its own.
#[test]
fn a_detached_landing_that_still_runs_is_named_and_never_journaled_capped() {
    let main = folder("detached-open/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    let go = main.with_file_name("go");
    let _ = fs::remove_file(&go);
    // The checks wait for the go file: the landing is under way.
    let out = crew_env(
        &a,
        &["land", "0001", "--detach"],
        &[(GO, &go.to_string_lossy())],
    );
    assert!(out.status.success(), "{out:?}");
    wait_for(&main, |e| is(e, "land-lock", "0001", "action", "take"));

    let out = crew(&a, &["land", "--detached", "0001"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(stderr(&out).contains("still runs"), "{out:?}");
    let out = crew(&a, &["land", "0001", "--detach"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(stderr(&out).contains("nothing started"), "{out:?}");
    assert_eq!(of_kind(&main, "detached-start", "0001").len(), 1);
    let status = ok(&a, &["status"]);
    assert!(
        status.contains("clock        detached land 0001: running for "),
        "{status}"
    );

    fs::write(&go, "").unwrap_or_else(|e| panic!("{e}"));
    wait_for(&main, |e| e["kind"] == "detached-finish");
    let finish = of_kind(&main, "detached-finish", "0001");
    assert_eq!(finish[0]["code"], 0, "{finish:#?}");
    assert!(main.join("notes/a").exists());
    let status = ok(&a, &["status"]);
    assert!(!status.contains("clock        detached"), "{status}");
}

/// Ticket 0175: two `land --detach` of one item at once start one landing.
/// Admission and the `detached-start` are one step under the store lock,
/// so the other reads the first's start (starting or running) and is
/// refused naming it, and the first's finish is what `land --detached`
/// prints.
#[test]
fn two_detached_landings_of_one_item_at_once_start_one_and_read_its_finish() {
    let main = folder("detached-twice/repo");
    repo(&main, "LocalMain");
    let a = item(
        &main,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    let go = main.with_file_name("go");
    let _ = fs::remove_file(&go);
    // Both at once, the checks of whichever starts waiting for the go file.
    let both: Vec<Child> = (0..2)
        .map(|_| spawn(&a, &["land", "0001", "--detach"], Some(&go)))
        .collect();
    let outs: Vec<Output> = both.into_iter().map(finish).collect();
    let started: Vec<&Output> = outs.iter().filter(|o| o.status.success()).collect();
    let refused: Vec<&Output> = outs.iter().filter(|o| o.status.code() == Some(3)).collect();
    assert_eq!((started.len(), refused.len()), (1, 1), "{outs:#?}");
    let starts = of_kind(&main, "detached-start", "0001");
    assert_eq!(starts.len(), 1, "{starts:#?}");
    let id = starts[0]["id"].as_str().unwrap_or_default().to_owned();
    let said = String::from_utf8_lossy(&started[0].stdout).into_owned();
    assert!(said.starts_with(&format!("detached {id}:")), "{said}");
    let err = stderr(refused[0]);
    assert!(err.contains("nothing started"), "{err}");
    assert!(err.contains(&format!("({id})")), "{err}");

    fs::write(&go, "").unwrap_or_else(|e| panic!("{e}"));
    wait_for(&main, |e| e["kind"] == "detached-finish");
    let finishes = of_kind(&main, "detached-finish", "0001");
    assert_eq!(finishes.len(), 1, "{finishes:#?}");
    assert_eq!(finishes[0]["start"], id.as_str());
    let out = crew(&a, &["land", "--detached", "0001"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let said = String::from_utf8_lossy(&out.stdout).into_owned();
    assert!(
        said.starts_with(&format!("detached {id}: `land 0001` finished")),
        "{said}"
    );
    assert!(said.contains("landed 0001 on main"), "{said}");
}

// ---- A landing run from the project's own build (ticket 0209) -------------

/// What `crew.build` is in the `built` project.
const BUILD: &str = "make the build";

/// An item's worktree, `check` its project's one check, holding a build of
/// `shuyi-crew` of its own, which `crew` names if `named`.
fn built(name: &str, check: &str, named: bool) -> PathBuf {
    let crew = format!("    crew: Some((path: \"build/shuyi-crew\", build: {BUILD:?})),\n");
    let a = simple_item_with(name, check, if named { &crew } else { "" });
    let (_, inner) = builds(&a);
    fs::create_dir_all(inner.parent().unwrap_or(&a)).unwrap_or_else(|e| panic!("{e}"));
    build(&a);
    a
}

/// `args` run by `dir`'s own build, `env` set.
fn by_build(dir: &Path, args: &[&str], env: &[(&str, &str)]) -> Output {
    Command::new(builds(dir).0)
        .args(acked(dir, args))
        .current_dir(dir)
        .env(FIXTURE, "1")
        .envs(env.iter().copied())
        .output()
        .unwrap_or_else(|e| panic!("the build didn't run: {e}"))
}

/// The names beside `dir`'s build that aren't the build's.
fn beside(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir.join("build"))
        .unwrap_or_else(|e| panic!("{e}"))
        .map(|e| e.unwrap_or_else(|e| panic!("{e}")).file_name())
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|n| n != "deps" && *n != format!("shuyi-crew{}", std::env::consts::EXE_SUFFIX))
        .collect();
    names.sort();
    names
}

/// How many names a landing leaves beside the build: Windows alone needs one.
const LEFT: usize = if cfg!(windows) { 1 } else { 0 };

// Guard of ticket 0209: a landing without a second name for its own program
// fails here on Windows, as its check can't remove the build's last name.
// The next landing removes the name this one left, and only that.
#[test]
fn a_landing_whose_check_replaces_its_own_program_lands_and_leaves_one_name() {
    let a = built("own-build", &step("rebuild", ""), true);
    let out = by_build(&a, &["land", "0001"], &[]);
    assert!(out.status.success(), "{out:?}");
    assert!(!stderr(&out).contains("second name"), "{out:?}");
    let first = beside(&a);
    assert_eq!(first.len(), LEFT, "{first:?}");

    let own = "shuyi-crew.exe.land-notes.txt";
    fs::write(a.join("build").join(own), "mine").unwrap_or_else(|e| panic!("{e}"));
    commit_file(&a, "b.txt", "b\n");
    let out = by_build(&a, &["land", "0002"], &[]);
    assert!(out.status.success(), "{out:?}");
    let mut second = beside(&a);
    assert!(second.contains(&own.to_owned()), "{second:?}");
    second.retain(|n| n != own);
    assert_eq!(second.len(), LEFT, "{second:?}");
    assert!(second.iter().all(|n| !first.contains(n)), "{second:?}");
}

#[test]
fn a_detached_landing_whose_check_replaces_its_own_program_finishes_with_0() {
    let a = built("own-build-detached", &step("rebuild", ""), true);
    let out = by_build(&a, &["land", "0001", "--detach"], &[]);
    assert!(out.status.success(), "{out:?}");
    // Read from `main`'s worktree, which has no build: the one here is
    // being replaced.
    let main = a.with_file_name("repo");
    wait_for(&main, |e| e["kind"] == "detached-finish");
    let finish = of_kind(&main, "detached-finish", "0001");
    let log = crew(&main, &["land", "--detached", "0001"]);
    assert_eq!(finish[0]["code"], 0, "{finish:#?} {log:?}");
    assert_eq!(beside(&a).len(), LEFT, "{:?}", beside(&a));
}

#[test]
fn a_second_name_that_cant_be_made_is_said_and_the_landing_goes_on() {
    let a = built("own-build-no-link", "exit 0", true);
    // The attempt's name is taken by a folder, which nothing here removes.
    let taken = a.join("build/shuyi-crew.exe.land-1-1");
    fs::create_dir(&taken).unwrap_or_else(|e| panic!("{e}"));
    let out = by_build(&a, &["land", "0001"], &[(ATTEMPT, "1-1")]);
    assert!(out.status.success(), "{out:?}");
    let err = stderr(&out);
    let said: Vec<&str> = err.lines().filter(|l| l.contains("second name")).collect();
    assert_eq!(said.len(), LEFT, "{err}");
    for line in said {
        assert!(line.contains("os error"), "{line}");
        assert!(line.contains(&format!("`{BUILD}`")), "{line}");
    }
}

#[test]
fn a_landing_in_a_project_without_crew_makes_no_second_name() {
    let a = built("own-build-unnamed", "exit 0", false);
    let out = by_build(&a, &["land", "0001"], &[]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(beside(&a), Vec::<String>::new());
}

// ---- How many git processes a landing starts (ticket 0196) ----------------

/// A project landing on its local `main`, its one check `check`, and an
/// item of it adding one file: the item's worktree.
fn simple_item(name: &str, check: &str) -> PathBuf {
    simple_item_with(name, check, "")
}

/// [`simple_item`], `fields` added to its `shuyi-crew.ron`; git ignores
/// its `build/`.
fn simple_item_with(name: &str, check: &str, fields: &str) -> PathBuf {
    let main = folder(&format!("{name}/repo"));
    git(&main, &["init", "--quiet", "--initial-branch=main"]);
    identity(&main);
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: \"exit 0\",\n        \
         footprint: \"x {{id}}\",\n        conflicts: \"x {{ids}}\",\n        \
         checks: [{check:?}],\n    ),\n    land: (to: LocalMain),\n{fields})\n"
    );
    fs::write(main.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    fs::write(main.join(".gitignore"), "/build/\n").unwrap_or_else(|e| panic!("{e}"));
    git(&main, &["add", "."]);
    git(&main, &["commit", "--quiet", "-m", "start"]);
    let a = worktree(&main, "a");
    commit_file(&a, "a.txt", "a\n");
    a
}

/// The most git processes of its own a simple landing starts: the number
/// it reaches (48 before ticket 0196).
const SIMPLE_LANDING: usize = 35;

// Guard of ticket 0196: a landing that asks git again what it already
// knows, or asks in two processes what one answers, goes past the limit.
#[test]
fn a_simple_landing_starts_no_more_git_processes_than_its_limit() {
    let a = simple_item("count", "exit 0");
    let trace = Trace::new(&a.with_file_name("trace"));
    let out = trace
        .on(&mut crew_command(&a, &["land", "0001"]))
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    assert!(out.status.success(), "{out:?}");
    trace.assert_own("a simple landing", SIMPLE_LANDING);
}

// Ticket 0196: no commit read before a check is used after it. The check
// commits, and what is journaled and published next is the new commit.
#[test]
fn a_check_that_commits_is_seen_by_the_next_event_and_by_the_merge() {
    let a = simple_item(
        "check-commits",
        "git commit --quiet --allow-empty -m by-check",
    );
    let before = git(&a, &["rev-parse", "HEAD"]);
    landed(&a, "0001");
    let after = git(&a, &["rev-parse", "HEAD"]);
    assert_eq!(git(&a, &["log", "-1", "--format=%s"]), "by-check");
    assert_eq!(git(&a, &["rev-parse", "HEAD~1"]), before);
    let journal = events(&a);
    let head_of = |step: &str| {
        let at = find(&journal, |e| is(e, "land-step", "0001", "step", step));
        journal[at]["head"].as_str().map(str::to_owned)
    };
    assert_eq!(head_of("rebase"), Some(before), "{journal:#?}");
    assert_eq!(head_of("checks"), Some(after.clone()), "{journal:#?}");
    assert_eq!(head_of("merge"), Some(after.clone()), "{journal:#?}");
    assert_eq!(git(&a, &["rev-parse", "main"]), after);
}

// Ticket 0196: the branch is read again once the lock is held, never kept
// from before the wait. (The commit made meanwhile:
// `a_commit_made_while_waiting_stops_the_landing_and_is_kept`.)
#[test]
fn a_branch_switched_while_waiting_stops_the_landing_and_is_kept() {
    let main = folder("switched/repo");
    repo(&main, "LocalMain");
    let note = |note| Change {
        note: Some(note),
        ..Change::default()
    };
    let a = item(&main, "a", &note("a"));
    let b = item(&main, "b", &note("b"));
    let go = main.with_file_name("switched-go");
    let _ = fs::remove_file(&go);
    let first = spawn(&a, &["land", "0001"], Some(&go));
    wait_for(&main, |e| is(e, "land-lock", "0001", "action", "take"));
    let second = spawn(&b, &["land", "0002", "--every", "1", "--wait", "120"], None);
    wait_for(&main, |e| e["kind"] == "land-queued" && e["item"] == "0002");
    // At the same commit: only the branch's name tells.
    git(&b, &["switch", "--quiet", "-c", "other"]);
    fs::write(&go, "").unwrap_or_else(|e| panic!("{e}"));
    let (first, second) = (finish(first), finish(second));
    assert!(first.status.success(), "{first:?}");
    assert_eq!(second.status.code(), Some(1), "{second:?}");
    let e = stderr(&second);
    assert!(
        e.contains("the branch moved while the landing waited for the lock (now `other`"),
        "{e}"
    );
    assert_eq!(git(&b, &["symbolic-ref", "--short", "HEAD"]), "other");
    assert!(!main.join("notes/b").exists());
}

// Guard of ticket 0196: git's own `maintenance run`, started by each
// commit, fetch and push of the fixtures, is off for every test nextest
// runs (`.config/nextest.toml`), a bare `origin` included. Under a plain
// `cargo test` no script has run, and there is nothing to check.
#[test]
fn under_nextest_a_landing_by_pull_request_starts_no_maintenance() {
    if std::env::var_os("NEXTEST").is_none() {
        return;
    }
    let (_origin, one, _two) = clones("maintenance");
    branch(
        &one,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    let trace = Trace::new(&one.with_file_name("trace"));
    let out = trace
        .on(&mut crew_command(&one, &["land", "0001"]))
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    assert!(out.status.success(), "{out:?}");
    let all = trace.all();
    assert!(
        all.iter().any(|s| s.line.contains("receive-pack")),
        "the trace holds origin's side: {all:#?}"
    );
    let ran: Vec<_> = all
        .iter()
        .filter(|s| s.line.starts_with("maintenance") || s.line.starts_with("gc"))
        .collect();
    assert!(ran.is_empty(), "{ran:#?}");
}

// ---- Items landing side by side (ticket 0211) -----------------------------

/// `land.to` of a project whose host runs its checks.
const SIDE_BY_SIDE: &str = "PullRequest, host_checks: true";

/// The land lock, held on `origin` by another item's pushed landing, as an
/// older session's `land` left it: its commit.
fn lock_of_another(clone: &Path) -> String {
    let rev = |rev: &str| git(clone, &["rev-parse", rev]);
    let message = format!(
        "Land refs/shuyi-crew/land\n\nItem: 0009\nBranch: other\nMain: main\nHost: h\nPid: 1\n\
         Started: 1\nState: pushed\nBase: {}\nHead: {}\nTree: {}\n",
        rev("HEAD"),
        rev("HEAD"),
        rev("HEAD^{tree}"),
    );
    let commit = git(clone, &["commit-tree", "HEAD^{tree}", "-m", &message]);
    let refspec = format!("{commit}:refs/shuyi-crew/land");
    git(clone, &["push", "--quiet", "origin", &refspec]);
    commit
}

/// The guard of 2026-12-23: three finished items land one after the other
/// with no pull request merged, and the lock another item's landing holds.
/// Each is on `origin` at once; none is queued, and the lock isn't touched.
#[test]
fn finished_items_are_all_pushed_with_no_pull_request_merged() {
    let (origin, one, _two) = clones_to("side/three", SIDE_BY_SIDE, None);
    let lock = lock_of_another(&one);
    for (item, name) in [("0001", "a"), ("0002", "b"), ("0003", "c")] {
        branch(
            &one,
            name,
            &Change {
                note: Some(name),
                ..Change::default()
            },
        );
        let out = crew(&one, &["land", item]);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        let said = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            said.starts_with(&format!("pushed {item} ({name}) at ")),
            "{said}"
        );
        assert!(!said.contains("lock"), "{said}");
    }
    for name in ["a", "b", "c"] {
        assert_eq!(
            git(&origin, &["rev-parse", name]),
            git(&one, &["rev-parse", name])
        );
    }
    let all = events(&one);
    for kind in ["land-queued", "land-lock", "land-released"] {
        assert!(!all.iter().any(|e| e["kind"] == kind), "{kind}: {all:#?}");
    }
    assert_eq!(land_commit(&one).as_deref(), Some(lock.as_str()));
}

/// Two landings at once, both past their rebase and in `land.checks`
/// before either pushes: both push.
#[test]
fn two_landings_at_once_both_push() {
    let to = format!("{SIDE_BY_SIDE}, checks: Some({:?})", step("checks", ""));
    let (origin, one, two) = clones_to("side/two", &to, None);
    let go = one.with_file_name("go");
    let mut landings = Vec::new();
    for (clone, item, name) in [(&one, "0001", "a"), (&two, "0002", "b")] {
        branch(
            clone,
            name,
            &Change {
                note: Some(name),
                ..Change::default()
            },
        );
        landings.push(spawn(clone, &["land", item], Some(&go)));
    }
    for (clone, item) in [(&one, "0001"), (&two, "0002")] {
        wait_for(clone, |e| is(e, "land-step", item, "step", "rebase"));
    }
    fs::write(&go, "").unwrap_or_else(|e| panic!("{e}"));
    for landing in landings {
        let out = finish(landing);
        assert!(out.status.success(), "{out:?}");
    }
    for (clone, name) in [(&one, "a"), (&two, "b")] {
        assert_eq!(
            git(&origin, &["rev-parse", name]),
            git(clone, &["rev-parse", name])
        );
    }
}

/// `commands.checks` are the host's: a branch they fail on is pushed.
/// `land.checks`, named, run, and their failure pushes nothing and puts
/// the branch back.
#[test]
fn where_the_host_checks_only_lands_own_checks_run_here() {
    let broken = |name: &str, to: &str| {
        let (origin, one, _two) = clones_to(name, to, None);
        git(&one, &["switch", "--quiet", "-c", "a"]);
        commit_file(&one, BROKEN, "x\n");
        let out = crew(&one, &["land", "0001"]);
        (origin, one, out)
    };
    let (origin, one, out) = broken("side/no-checks", SIDE_BY_SIDE);
    assert!(out.status.success(), "{out:?}");
    let head = git(&one, &["rev-parse", "HEAD"]);
    assert_eq!(git(&origin, &["rev-parse", "a"]), head);
    assert!(
        !events(&one)
            .iter()
            .any(|e| is(e, "land-step", "0001", "step", "checks"))
    );

    let to = format!("{SIDE_BY_SIDE}, checks: Some({:?})", step("checks", ""));
    let (origin, one, out) = broken("side/checks", &to);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("landing 0001 failed at checks: "), "{err}");
    assert!(
        err.contains("run `shuyi-crew land 0001` again once"),
        "{err}"
    );
    assert_eq!(git(&origin, &["branch", "--list", "a"]), "");
    assert_eq!(git(&one, &["log", "-1", "--format=%s"]), BROKEN);
}

/// An item pushed under the land lock, before `main` moved and named
/// `host_checks`: it lands again by a merge, its pushed commit never
/// rewritten, and lets go of the lock it left. Killed right after that
/// push, it runs again and pushes nothing new.
#[test]
fn an_item_pushed_before_main_moved_lands_again_by_a_merge() {
    let (origin, one, two) = clones("side/again");
    branch(
        &one,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    ok(&one, &["land", "0001"]);
    let first = git(&origin, &["rev-parse", "a"]);
    assert_ne!(land_ref(&one), "");
    fs::write(two.join("shuyi-crew.ron"), ron(SIDE_BY_SIDE)).unwrap_or_else(|e| panic!("{e}"));
    git(&two, &["commit", "--quiet", "--all", "-m", "side by side"]);
    git(&two, &["push", "--quiet", "origin", "main"]);

    let out = crew_env(&one, &["land", "0001"], &[(KILL, "push")]);
    assert_eq!(out.status.code(), Some(KILLED), "{out:?}");
    let pushed = git(&origin, &["rev-parse", "a"]);
    assert_ne!(pushed, first);
    assert!(descends(&origin, &first, &pushed), "{first} {pushed}");
    assert!(descends(&origin, "main", &pushed), "{pushed}");

    let said = ok(&one, &["land", "0001"]);
    assert!(said.contains("nothing new to push"), "{said}");
    assert_eq!(git(&origin, &["rev-parse", "a"]), pushed);
    assert_eq!(land_ref(&one), "");
    let all = events(&one);
    find(&all, |e| {
        is(e, "land-released", "0001", "why", "side by side")
    });
    let journaled =
        |e: &&Value| is(e, "land-step", "0001", "step", "push") && e["commit"] == *pushed;
    assert_eq!(all.iter().filter(journaled).count(), 1, "{all:#?}");
}

/// Side by side, an item is held as it is under the lock: for its report,
/// the user's sign-off, and a path another run holds. Nothing is pushed.
#[test]
fn an_item_landing_side_by_side_is_held_for_its_report_sign_off_and_claims() {
    let (origin, one, two) = clones_to("side/holds", SIDE_BY_SIDE, None);
    let print = |file: &str| {
        if cfg!(windows) {
            format!("type {file}")
        } else {
            format!("cat {file}")
        }
    };
    let ron = read(&one, "shuyi-crew.ron").replacen(
        "        checks:",
        &format!(
            "        graph: Some({:?}),\n        resources: Some(\"git res\"),\n        checks:",
            print("graph.json")
        ),
        1,
    );
    fs::write(one.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    let graph = r#"{"items":[{"id":"0002","human":"sign-off"},{"id":"0001"},{"id":"0003"}]}"#;
    fs::write(one.join("graph.json"), graph).unwrap_or_else(|e| panic!("{e}"));
    fs::write(one.join("rules.txt"), "one\n").unwrap_or_else(|e| panic!("{e}"));
    git(&one, &["add", "."]);
    git(&one, &["commit", "--quiet", "-m", "holds"]);
    git(&one, &["push", "--quiet", "origin", "main"]);
    git(&two, &["pull", "--quiet", "--ff-only", "origin", "main"]);
    for clone in [&one, &two] {
        git(clone, &["config", "alias.res", RESOURCES]);
    }
    let held = |item: &str, name: &str, why: &str| {
        let out = crew(&one, &["land", item]);
        assert_eq!(out.status.code(), Some(3), "{out:?}");
        let err = stderr(&out);
        assert!(err.contains(why), "{err}");
        assert_eq!(git(&origin, &["branch", "--list", name]), "");
    };
    let note = |name: &'static str| Change {
        note: Some(name),
        ..Change::default()
    };

    branch(&one, "a", &note("a"));
    ok(&one, &["journal", "start", "0001"]);
    held("0001", "a", "journaled no report");

    branch(&one, "b", &note("b"));
    held("0002", "b", "the user signs off its result before it lands");
    ok(&one, &["sign-off", "0002", "--branch", "b"]);
    assert!(ok(&one, &["land", "0002"]).starts_with("pushed 0002"));

    git(&two, &["switch", "--quiet", "-c", "holder"]);
    hold_rules(&two);
    git(&one, &["switch", "--quiet", "-c", "c", "origin/main"]);
    commit_file(&one, "rules.txt", "one, by c\n");
    held("0003", "c", "own:rules.txt (rules.txt) is held exclusively");
}

// ---- `land` merges the pull request (ticket 0131) -------------------------

/// `land.to` of a project whose items land one after the other.
const IN_TURN: &str = "PullRequest";

/// A project's host, as the commands its `shuyi-crew.ron` names see it:
/// one folder with what `land.pr_state` and `land.pr_ready` print, what
/// `land.merge` does, and a line for each time it ran.
struct Host(PathBuf);

impl Host {
    /// The `land` of a project landing `to` whose clones are in the
    /// fixture folder `name`, with `merge` its `land.merge` named or not.
    fn land(name: &str, to: &str, merge: bool) -> String {
        let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("land")
            .join(name);
        let command = |script: &str| {
            format!(
                "git -c \"alias.host=!sh '{}'\" host {{branch}}",
                dir.join(script).to_string_lossy().replace('\\', "/")
            )
        };
        let mut land = format!(
            "{to}, pr_state: Some({:?}), pr_ready: Some({:?})",
            command("state.sh"),
            command("ready.sh")
        );
        if merge {
            let merge = format!("{} {{head}}", command("merge.sh"));
            land = format!("{land}, merge: Some({merge:?})");
        }
        land
    }

    /// The host of the clones in `root`: an open pull request, ready, which
    /// its merge command merges.
    fn new(root: &Path) -> Self {
        let host = Self(root.to_owned());
        let dir = root.to_string_lossy().replace('\\', "/");
        for (script, text) in [
            ("state.sh", format!("cat '{dir}/state'\n")),
            ("ready.sh", format!("cat '{dir}/ready'\n")),
            (
                "merge.sh",
                format!(
                    "how=$(cat '{dir}/how')\n\
                     echo \"$1 $2\" >> '{dir}/marker'\n\
                     if [ $how = moved ]; then\n\
                     late=$(git commit-tree \"$1^{{tree}}\" -p \"$1\" -m late) &&\n\
                     git push --quiet --no-verify origin \"$late:refs/heads/$1\"\n\
                     fi\n\
                     case $(git ls-remote origin \"refs/heads/$1\") in\n\
                     \"$2\"*) ;;\n\
                     *) echo 'the branch moved'; exit 1 ;;\n\
                     esac\n\
                     case $how in\n\
                     merge|late|lost)\n\
                     new=$(git commit-tree \"$1^{{tree}}\" -p origin/main -m squashed) &&\n\
                     git push --quiet --no-verify origin \"$new:refs/heads/main\" &&\n\
                     echo merged > '{dir}/state'\n\
                     if [ -f '{dir}/merged.json' ]; then \
                     cp '{dir}/merged.json' '{dir}/github.json'; fi\n\
                     if [ $how = lost ]; then rm '{dir}/state'; fi\n\
                     if [ $how != merge ]; then echo 'cut off'; exit 1; fi ;;\n\
                     arm) ;;\n\
                     *) echo 'the host says no'; exit 1 ;;\n\
                     esac\n"
                ),
            ),
        ] {
            fs::write(root.join(script), text).unwrap_or_else(|e| panic!("{e}"));
        }
        host.set("state", "open");
        host.set("ready", "ready");
        host.set("how", "merge");
        host
    }

    fn set(&self, what: &str, says: &str) {
        fs::write(self.0.join(what), format!("{says}\n")).unwrap_or_else(|e| panic!("{e}"));
    }

    /// How many times the merge command ran.
    fn merges(&self) -> usize {
        fs::read_to_string(self.0.join("marker")).map_or(0, |t| t.lines().count())
    }
}

/// A clone on branch `a`, a started and reported run of 0001 with a note
/// of its own, in a project landing `to` that names `land.merge` or not,
/// and its host.
fn merging(name: &str, to: &str, merge: bool) -> (PathBuf, Host) {
    merging_as(name, &Host::land(name, to, merge))
}

/// [`merging`], the project's `land` the text `land`.
fn merging_as(name: &str, land: &str) -> (PathBuf, Host) {
    let (_origin, one, _two) = clones_to(name, land, None);
    let host = Host::new(one.parent().unwrap_or_else(|| panic!("no parent")));
    // `report` reads the item's footprint: a command that prints one.
    let print = if cfg!(windows) { "type" } else { "cat" };
    let print = format!("\"{print} footprint-{{id}}.json\",\n");
    let ron = read(&one, "shuyi-crew.ron")
        .replacen("\"x {id}\",\n", &print, 1)
        .replacen(
            "        checks:",
            "        done: Some(\"git show origin/main:done.txt\"),\n        checks:",
            1,
        );
    fs::write(one.join("done.txt"), "").unwrap_or_else(|e| panic!("{e}"));
    for item in ["0001", "0003"] {
        fs::write(
            one.join(format!("footprint-{item}.json")),
            r#"{"paths":[{"path":"notes/a","planned":false,"reasons":[]}],"resources":[]}"#,
        )
        .unwrap_or_else(|e| panic!("{e}"));
    }
    git(&one, &["add", "."]);
    commit_file(&one, "shuyi-crew.ron", &ron);
    git(&one, &["push", "--quiet", "origin", "main"]);
    branch(
        &one,
        "a",
        &Change {
            note: Some("a"),
            ..Change::default()
        },
    );
    started(&one, "0001");
    (one, host)
}

/// Starts and reports a run of `item` in `clone`.
fn started(clone: &Path, item: &str) {
    ok(clone, &["journal", "start", item]);
    let file = work_report(clone, item);
    ok(clone, &["report", item, "--file", &file.to_string_lossy()]);
}

/// A merge command that fails while the pull request is merged at an earlier
/// push merged nothing of this one (ticket 0252).
#[test]
fn a_merge_at_an_earlier_push_seen_after_the_merge_command_is_refused() {
    for (name, named, kind, what) in [
        ("merge/now", true, "merge-refused", "an earlier push"),
        (
            "merge/now-word",
            false,
            "merge-unknown",
            "names no merged commit",
        ),
    ] {
        let (one, host) = merging(name, SIDE_BY_SIDE, true);
        let earlier = git(&one, &["rev-parse", "HEAD"]);
        commit_file(&one, "notes/a", "fix\n");
        let dir = host.0.to_string_lossy().replace('\\', "/");
        let head = if named {
            format!("head {earlier}")
        } else {
            String::new()
        };
        let script = format!("printf 'merged\\n{head}\\n' > '{dir}/state'\nexit 1\n");
        fs::write(host.0.join("merge.sh"), script).unwrap_or_else(|e| panic!("{e}"));
        let out = crew(&one, &["land", "0001"]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let events = merge_events(&one);
        let (was, why) = events.last().unwrap_or_else(|| panic!("no merge event"));
        assert_eq!(was, kind);
        assert!(why.contains(what), "{why}");
    }
}

/// `land.merge` with no `land.pr_state` (ticket 0254): on GitHub, Shuyi Crew
/// reads the state itself, and merges no draft; on another host nobody can
/// tell a draft, so `checks` and `land` refuse it.
#[test]
fn land_merge_needs_no_pr_state_on_github_and_is_refused_elsewhere() {
    let name = "merge/own";
    let all = Host::land(name, SIDE_BY_SIDE, true);
    let from = all.find("pr_state: ").unwrap_or_else(|| panic!("{all}"));
    let to = all.find("pr_ready: ").unwrap_or_else(|| panic!("{all}"));
    let land = format!("{}{}", &all[..from], &all[to..]);
    let (one, host) = merging_as(name, &land);
    for args in [&["land", "0001"][..], &["checks"]] {
        let out = crew(&one, args);
        assert!(!out.status.success(), "{args:?}: {out:?}");
        let why = "land.merge: needs `land.pr_state` here";
        assert!(stderr(&out).contains(why), "{args:?}: {out:?}");
    }
    assert_eq!(host.merges(), 0);

    let bare = git(&one, &["remote", "get-url", "origin"]);
    on_github::origin(&one, Path::new(&bare));
    on_github::gh(&host.0);
    let head = git(&one, &["rev-parse", "HEAD"]);
    let pr = on_github::pr(7, "a", &head, "0");
    let mut draft = pr.clone();
    draft["isDraft"] = Value::Bool(true);
    on_github::has(&host.0, &[draft]);
    merge_held(&one, &host, "0001", 0, "is a draft");
    // What can't be read is no open pull request either.
    fs::write(host.0.join("github.json"), "{}").unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&one, &["land", "0001"]);
    assert_eq!(host.merges(), 0, "{out:?}");

    let merged = on_github::merged(pr.clone(), "2099-01-01T00:00:00Z", "0");
    on_github::has(&host.0, &[merged]);
    fs::copy(host.0.join("github.json"), host.0.join("merged.json"))
        .unwrap_or_else(|e| panic!("{e}"));
    on_github::has(&host.0, &[pr]);
    let said = ok(&one, &["land", "0001"]);
    assert!(said.contains("merged 0001 (a) into main at "), "{said}");
    assert_eq!(host.merges(), 1);
}

/// The merge events of `clone`'s journal: each one's kind and `why`.
fn merge_events(clone: &Path) -> Vec<(String, String)> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    events(clone)
        .iter()
        .filter(|e| text(&e["kind"]).starts_with("merge-"))
        .map(|e| (text(&e["kind"]), text(&e["why"])))
        .collect()
}

/// `land <item>` in `clone` ends with `code`, its pull request held with a
/// why that says `why`, and no merge command run.
fn merge_held(clone: &Path, host: &Host, item: &str, code: i32, why: &str) -> Output {
    let ran = host.merges();
    let out = crew(clone, &["land", item]);
    assert_eq!(out.status.code(), Some(code), "{out:?}");
    assert_eq!(host.merges(), ran, "{out:?}");
    let all = merge_events(clone);
    let (kind, said) = all.last().unwrap_or_else(|| panic!("no merge event"));
    assert_eq!(kind, "merge-held");
    assert!(said.contains(why), "{said}");
    out
}

#[test]
fn without_land_merge_a_landing_pushes_and_merges_nothing() {
    for (name, to, tail) in [
        (
            "merge/off",
            IN_TURN,
            "for its pull request; the land lock is held until it merges or closes\n",
        ),
        (
            "merge/off-beside",
            SIDE_BY_SIDE,
            "for its pull request; its checks run on the host, beside the other items'\n",
        ),
    ] {
        let (one, host) = merging(name, to, false);
        let out = crew(&one, &["land", "0001"]);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        let head = git(&one, &["rev-parse", "HEAD"]);
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n"),
            format!("pushed 0001 (a) at {head} {tail}")
        );
        assert!(!stderr(&out).contains("merge"), "{out:?}");
        assert_eq!(host.merges(), 0);
        assert_eq!(merge_events(&one), []);
        assert_eq!(land_commit(&one).is_some(), to == IN_TURN);
    }
}

#[test]
fn a_ready_pull_request_is_merged_once_and_the_lock_let_go_of() {
    for (name, to) in [("merge/on", IN_TURN), ("merge/on-beside", SIDE_BY_SIDE)] {
        let (one, host) = merging(name, to, true);
        let said = ok(&one, &["land", "0001"]);
        git(&one, &["fetch", "--quiet", "origin"]);
        let on_main = git(&one, &["rev-parse", "origin/main"]);
        assert!(
            said.ends_with(&format!("merged 0001 (a) into main at {on_main}\n")),
            "{said}"
        );
        // Once, given the commit that was judged.
        let head = git(&one, &["rev-parse", "HEAD"]);
        assert_eq!(read(&host.0, "marker"), format!("a {head}\n"));
        assert_eq!(git(&one, &["show", "origin/main:notes/a"]), "note");
        assert_eq!(land_commit(&one), None);
        let all = events(&one);
        let done = find(&all, |e| {
            is(e, "merge-done", "0001", "commit", &on_main) && e["item_branch"] == "a"
        });
        let freed = find(&all, |e| {
            is(e, "land-lock", "0001", "action", "release") && e["why"] == "merged"
        });
        assert!(done < freed, "{all:#?}");
    }
}

#[test]
fn a_pull_request_whose_checks_run_is_merged_by_a_later_land() {
    for (name, to) in [
        ("merge/pending", IN_TURN),
        ("merge/pending-beside", SIDE_BY_SIDE),
    ] {
        let (one, host) = merging(name, to, true);
        host.set("ready", "pending 2 checks run");
        let out = merge_held(&one, &host, "0001", 3, "2 checks run");
        let last = "run `shuyi-crew land 0001` again when its pull request's checks have ended";
        assert!(stderr(&out).trim_end().ends_with(last), "{out:?}");
        // In turn, the pushed lock is held; side by side, nobody waits.
        assert_eq!(land_commit(&one).is_some(), to == IN_TURN);
        host.set("ready", "ready");
        ok(&one, &["land", "0001"]);
        assert_eq!(host.merges(), 1);
        assert_eq!(land_commit(&one), None);
    }
}

#[test]
fn a_pull_request_that_is_not_ready_waits_and_the_landing_ends_well() {
    let (one, host) = merging("merge/not-ready", IN_TURN, true);
    host.set("ready", "not-ready the build failed");
    merge_held(&one, &host, "0001", 0, "the build failed");
    // An answer that is none of the three is no yes.
    host.set("ready", "sure");
    merge_held(&one, &host, "0001", 0, "printed `sure`");
    assert!(land_commit(&one).is_some());
    host.set("ready", "ready");
    ok(&one, &["land", "0001"]);
    assert_eq!(host.merges(), 1);
}

#[test]
fn a_draft_or_no_pull_request_is_never_merged() {
    let (one, host) = merging("merge/draft", IN_TURN, true);
    host.set("state", "none");
    merge_held(&one, &host, "0001", 0, "no open pull request");
    host.set("state", "draft");
    merge_held(&one, &host, "0001", 0, "is a draft");
    // The lock reads as held by the draft: another item's landing queues.
    let two = one.with_file_name("two");
    branch(
        &two,
        "b",
        &Change {
            note: Some("b"),
            ..Change::default()
        },
    );
    queued(&two, "0002", &[]);
    assert!(land_commit(&one).is_some());
}

#[test]
fn a_merge_command_that_fails_or_merges_nothing_is_refused() {
    let refused = |clone: &Path, why: &str| {
        let out = crew(clone, &["land", "0001"]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let all = merge_events(clone);
        let (kind, said) = all.last().unwrap_or_else(|| panic!("no merge event"));
        assert_eq!(kind, "merge-refused");
        assert!(said.contains(why), "{said}");
        out
    };
    let (one, host) = merging("merge/refused", IN_TURN, true);
    host.set("how", "fail");
    let out = refused(&one, "exited with 1");
    assert!(stderr(&out).contains("the host says no"), "{out:?}");
    assert_eq!(host.merges(), 1, "never tried twice in one call");
    // As a merge armed for later would: exit 0, still open.
    host.set("how", "arm");
    refused(&one, "the merge command returned without merging");
    assert_eq!(host.merges(), 2);
    assert!(land_commit(&one).is_some());

    let (one, host) = merging("merge/refused-beside", SIDE_BY_SIDE, true);
    host.set("how", "fail");
    refused(&one, "exited with 1");
    assert_eq!(land_commit(&one), None);
    find(&events(&one), |e| {
        is(e, "land-released", "0001", "why", "merge refused")
    });
}

/// The branch moves between `land`'s check and the host's merge: the
/// command was given the commit that was judged, so nothing merges.
#[test]
fn a_branch_that_moves_before_the_merge_is_not_merged() {
    let (one, host) = merging("merge/moved", SIDE_BY_SIDE, true);
    git(&one, &["fetch", "--quiet", "origin"]);
    let on_main = git(&one, &["rev-parse", "origin/main"]);
    host.set("how", "moved");
    let out = crew(&one, &["land", "0001"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stderr(&out).contains("the branch moved"), "{out:?}");
    assert_eq!(merge_events(&one)[0].0, "merge-refused");
    git(&one, &["fetch", "--quiet", "origin"]);
    assert_eq!(git(&one, &["rev-parse", "origin/main"]), on_main);
}

/// A command that fails after the host merged is a merge, by the state
/// read back; where that can't be read, it is unknown, never refused, and
/// the next `land` that finds it merged says so and lands nothing again.
#[test]
fn a_merge_command_that_fails_after_it_merged_is_a_merge() {
    let (one, host) = merging("merge/late", IN_TURN, true);
    host.set("how", "late");
    let out = crew(&one, &["land", "0001"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(merge_events(&one)[0].0, "merge-done");
    assert_eq!(land_commit(&one), None);

    for (name, to) in [("merge/lost", IN_TURN), ("merge/lost-beside", SIDE_BY_SIDE)] {
        let (one, host) = merging(name, to, true);
        host.set("how", "lost");
        let out = crew(&one, &["land", "0001"]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let last = |dir: &Path| merge_events(dir).pop().map(|(kind, _)| kind);
        assert_eq!(last(&one).as_deref(), Some("merge-unknown"));
        let head = git(&one, &["rev-parse", "HEAD"]);
        host.set("state", "merged");
        let said = ok(&one, &["land", "0001"]);
        assert!(said.starts_with("merged 0001 (a) into main at "), "{said}");
        assert_eq!(last(&one).as_deref(), Some("merge-done"));
        assert_eq!(host.merges(), 1);
        assert_eq!(git(&one, &["rev-parse", "HEAD"]), head);
        assert_eq!(land_commit(&one), None);
    }
}

/// A pull request merged at an earlier push isn't the merge of the last
/// one, which `land` looks for after a merge that failed (ticket 0252).
#[test]
fn a_merge_of_an_earlier_push_is_no_merge_of_the_last() {
    for (name, named) in [("merge/earlier", true), ("merge/earlier-word", false)] {
        let (one, host) = merging(name, SIDE_BY_SIDE, true);
        host.set("how", "no");
        let refused = || {
            let out = crew(&one, &["land", "0001"]);
            assert_eq!(out.status.code(), Some(1), "{out:?}");
            git(&one, &["rev-parse", "HEAD"])
        };
        let earlier = refused();
        commit_file(&one, "notes/a", "fix\n");
        assert_ne!(earlier, refused());
        let said = if named {
            format!("merged\nhead {earlier}")
        } else {
            "merged".to_owned()
        };
        host.set("state", &said);
        let out = crew(&one, &["land", "0001"]);
        assert_eq!(out.status.code(), Some(0), "{out:?}");
        let events = merge_events(&one);
        let (_, why) = events.last().unwrap_or_else(|| panic!("no merge event"));
        assert!(why.contains("merged already"), "{events:?}");
        assert!(
            events.iter().all(|(kind, _)| kind != "merge-done"),
            "{events:?}"
        );
    }
}

/// A run that waits on an item hears it landed from the `land` that merges
/// it, and from the one that finds an earlier merge done and lands nothing
/// again (tickets 0131 and 3752): one `landed` event, never a second.
#[test]
fn a_run_that_waits_hears_a_merge_land_made_or_found() {
    for (name, how) in [("merge/heard", "merge"), ("merge/heard-late", "lost")] {
        let (one, host) = merging(name, SIDE_BY_SIDE, true);
        commit_file(&one, "done.txt", "0001\n");
        git(&one, &["switch", "--quiet", "-c", "w", "origin/main"]);
        ok(&one, &["journal", "start", "0003"]);
        ok(&one, &["wait-for", "0001", "--why", "it needs its note"]);
        git(&one, &["switch", "--quiet", "a"]);
        host.set("how", how);
        let landed = || -> Vec<Value> {
            let all = events(&one);
            all.into_iter().filter(|e| e["kind"] == "landed").collect()
        };
        if how == "lost" {
            let out = crew(&one, &["land", "0001"]);
            assert_eq!(out.status.code(), Some(1), "{out:?}");
            assert_eq!(landed(), Vec::<Value>::new());
            host.set("state", "merged");
        }
        let said = ok(&one, &["land", "0001"]);
        assert!(said.contains("merged 0001 (a) into main at "), "{said}");
        assert_eq!(host.merges(), 1);
        let told = landed();
        assert_eq!(told.len(), 1, "{told:#?}");
        assert_eq!(told[0]["item"], "0001");
        assert_eq!(told[0]["to"][0]["run"], "w", "{told:#?}");
        git(&one, &["switch", "--quiet", "w"]);
        assert!(ok(&one, &["inbox"]).contains("landed 0001"));
        assert_eq!(landed().len(), 1);
    }
}

/// An item the user paused (ticket 0130) is pushed and not merged, until it
/// is resumed.
#[test]
fn a_paused_item_is_not_merged() {
    let (one, host) = merging("merge/paused", SIDE_BY_SIDE, true);
    ok(&one, &["journal", "pause", "0001"]);
    merge_held(&one, &host, "0001", 0, "it is paused");
    ok(&one, &["journal", "resume", "0001"]);
    ok(&one, &["land", "0001"]);
    assert_eq!(host.merges(), 1);
}

#[test]
fn only_a_runs_item_that_leaves_the_profile_alone_is_merged() {
    let (one, host) = merging("merge/whose", SIDE_BY_SIDE, true);
    let new = |name: &'static str| {
        branch(
            &one,
            name,
            &Change {
                note: Some(name),
                ..Change::default()
            },
        );
    };
    // A branch no run of Shuyi Crew's started, and 0001 on another branch
    // than its run's.
    new("b");
    merge_held(&one, &host, "0002", 0, "no run of Shuyi Crew's");
    merge_held(&one, &host, "0001", 0, "no run of Shuyi Crew's");
    // A change to what every landing runs is the user's to merge.
    new("c");
    let ron = format!("{}// c\n", read(&one, "shuyi-crew.ron"));
    commit_file(&one, "shuyi-crew.ron", &ron);
    started(&one, "0003");
    merge_held(&one, &host, "0003", 0, "changes `shuyi-crew.ron`");
    assert!(git(&one, &["ls-remote", "origin", "refs/heads/c"]).contains("refs/heads/c"));
}

/// The target's profile decides: a branch can't opt itself in.
#[test]
fn a_branch_that_names_land_merge_itself_is_not_merged() {
    let name = "merge/itself";
    let (one, host) = merging(name, SIDE_BY_SIDE, false);
    commit_file(
        &one,
        "shuyi-crew.ron",
        &ron(&Host::land(name, SIDE_BY_SIDE, true)),
    );
    ok(&one, &["land", "0001"]);
    assert_eq!(host.merges(), 0);
    assert_eq!(merge_events(&one), []);
}

/// Until the user signs it off it is pushed for its checks and never merged;
/// signed off, `land` merges it, and nobody asks the user to (ticket 0166).
#[test]
fn a_sign_off_item_is_merged_only_once_the_user_signed_it_off() {
    let (one, host) = merging("merge/sign-off", SIDE_BY_SIDE, true);
    let print = if cfg!(windows) { "type" } else { "cat" };
    git(&one, &["switch", "--quiet", "main"]);
    let ron = read(&one, "shuyi-crew.ron").replacen(
        "        checks:",
        &format!("        graph: Some(\"{print} graph.json\"),\n        checks:"),
        1,
    );
    fs::write(
        one.join("graph.json"),
        r#"{"items":[{"id":"0001","human":"sign-off"}]}"#,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    git(&one, &["add", "graph.json"]);
    commit_file(&one, "shuyi-crew.ron", &ron);
    git(&one, &["push", "--quiet", "origin", "main"]);
    git(&one, &["switch", "--quiet", "a"]);
    git(&one, &["rebase", "--quiet", "origin/main"]);
    merge_held(
        &one,
        &host,
        "0001",
        0,
        "the user signs off its result first",
    );
    // Green, and still theirs to say yes to.
    let out = crew(&one, &["land", "0001"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert_eq!(host.merges(), 0);
    ok(&one, &["sign-off", "0001", "--branch", "a"]);
    let said = ok(&one, &["land", "0001"]);
    assert_eq!(host.merges(), 1, "{said}");
    assert!(said.contains("merged"), "{said}");
}

/// Side by side, two landings never merge at once: the second is queued
/// for the lock the first's merge holds.
#[test]
fn a_merge_side_by_side_waits_for_another_that_holds_the_lock() {
    let (one, host) = merging("merge/queued", SIDE_BY_SIDE, true);
    let lock = lock_of_another(&one);
    host.set("state", "open");
    let out = crew(&one, &["land", "0001"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(stderr(&out).contains("0001 is queued"), "{out:?}");
    assert_eq!(host.merges(), 0);
    assert_eq!(land_commit(&one).as_deref(), Some(lock.as_str()));
}

// ---- After a merge, and the slot for local work (ticket 0212) --------------

/// `main` moves on `origin` by a commit named `subject` that writes `file`,
/// with the branch's own text when it has one, so git merges the two, as a
/// merge there moves it; `clone` stays on its branch.
fn main_moves(clone: &Path, file: &str, subject: &str) {
    let branch = git(clone, &["branch", "--show-current"]);
    let text = fs::read_to_string(clone.join(file)).unwrap_or_else(|_| "a\n".to_owned());
    git(clone, &["fetch", "--quiet", "origin"]);
    git(clone, &["switch", "--quiet", "--detach", "origin/main"]);
    let path = clone.join(file);
    let folder = path.parent().unwrap_or(clone);
    fs::create_dir_all(folder).unwrap_or_else(|e| panic!("{e}"));
    commit_file(clone, file, &text);
    git(
        clone,
        &["commit", "--quiet", "--amend", "--message", subject],
    );
    git(
        clone,
        &["push", "--quiet", "origin", "HEAD:refs/heads/main"],
    );
    git(clone, &["switch", "--quiet", &branch]);
}

/// Guard of ticket 0212: `land` run again on a green pull request after
/// `main` moved leaves it as pushed, its checks kept, where they depend on
/// nothing that changed; it takes `main` in, for new checks, in any doubt.
#[test]
fn a_green_pull_request_is_pushed_again_only_where_its_checks_depend_on_the_merge() {
    let (one, host) = merging("rerun/again", SIDE_BY_SIDE, false);
    let pushed = || {
        let out = crew(&one, &["land", "0001"]);
        assert!(out.status.success(), "{out:?}");
        git(&one, &["fetch", "--quiet", "origin"]);
        let head = git(&one, &["rev-parse", "origin/a"]);
        assert_eq!(head, git(&one, &["rev-parse", "HEAD"]));
        (head, stderr(&out))
    };
    let (first, _) = pushed();
    main_moves(&one, "apart.txt", "apart (#7)");
    let (head, said) = pushed();
    assert_eq!(head, first, "{said}");
    assert!(said.contains("it stays as pushed"), "{said}");

    // Its checks still run, failed, or can't be read: `main` comes in.
    for (n, says) in ["pending x", "not-ready x", "sure"].into_iter().enumerate() {
        host.set("ready", says);
        let before = git(&one, &["rev-parse", "HEAD"]);
        main_moves(&one, &format!("apart-{n}.txt"), "apart");
        let (head, said) = pushed();
        assert_ne!(head, before, "{says}: {said}");
        assert!(descends(&one, "origin/main", &head), "{says}");
    }

    // A file both changed, though git merges it.
    host.set("ready", "ready");
    let before = git(&one, &["rev-parse", "HEAD"]);
    main_moves(&one, "notes/a", "theirs (#8)");
    let (head, said) = pushed();
    assert_ne!(head, before, "{said}");
    assert!(descends(&one, "origin/main", &head));
}

/// A merge between `land`'s push and its own merge that changed a file the
/// item changed: it isn't merged on those checks, and `land` run again
/// takes it in and merges.
#[test]
fn land_never_merges_on_checks_a_merge_made_too_old() {
    let (one, host) = merging("rerun/behind", SIDE_BY_SIDE, true);
    let dir = host.0.to_string_lossy().replace('\\', "/");
    let script = format!(
        "if [ ! -e '{dir}/once' ]; then\n\
         touch '{dir}/once'\n\
         new=$(git commit-tree \"$1^{{tree}}\" -p origin/main -m 'theirs (#9)') &&\n\
         git push --quiet --no-verify origin \"$new:refs/heads/main\"\n\
         fi\n\
         cat '{dir}/ready'\n"
    );
    fs::write(host.0.join("ready.sh"), script).unwrap_or_else(|e| panic!("{e}"));
    let why = "take in the base: #9 changed notes/a, which its checks depend on";
    let out = merge_held(&one, &host, "0001", 3, why);
    let last = "run `shuyi-crew land 0001` again: it takes the base in, and its checks run again";
    assert!(stderr(&out).trim_end().ends_with(last), "{out:?}");
    assert_eq!(land_commit(&one), None);
    ok(&one, &["land", "0001"]);
    assert_eq!(host.merges(), 1);
}

/// A clone whose landings run `land.checks` alone, `slots` at once, with
/// item 0001 on its branch `a`, and a worktree of it with 0002 on `b`.
fn two_in_one_clone(name: &str, slots: &str) -> (PathBuf, PathBuf, PathBuf) {
    let to = format!(
        "{SIDE_BY_SIDE}{slots}, checks: Some({:?})",
        step("checks", "")
    );
    let (origin, one, _two) = clones_to(name, &to, None);
    let kept: Vec<String> = read(&one, "shuyi-crew.ron")
        .lines()
        .filter(|l| !l.contains("renumber: ") && !l.contains("bless: "))
        .map(str::to_owned)
        .collect();
    commit_file(&one, "shuyi-crew.ron", &(kept.join("\n") + "\n"));
    git(&one, &["push", "--quiet", "origin", "main"]);
    let b = worktree(&one, "b");
    commit_file(&b, "b.txt", "b\n");
    git(&one, &["switch", "--quiet", "-c", "a"]);
    commit_file(&one, "a.txt", "a\n");
    (origin, one, b)
}

/// Waits until `item` has the first slot of `clone`: its checks run.
fn has_slot(clone: &Path, item: &str) {
    let holder = clone.join(".git/shuyi-crew/land-slot-1.holder");
    let end = Instant::now() + Duration::from_secs(120);
    while !fs::read_to_string(&holder).is_ok_and(|t| t.contains(item)) {
        assert!(Instant::now() < end, "{item} got no slot");
        std::thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn landings_of_one_clone_run_its_commands_one_at_a_time() {
    let (origin, one, b) = two_in_one_clone("slot/one", "");
    let go = one.with_file_name("go");
    let first = spawn(&one, &["land", "0001"], Some(&go));
    has_slot(&one, "0001");

    // Past its wait it is queued, and the branch is as it was.
    let before = git(&b, &["rev-parse", "HEAD"]);
    let out = crew(&b, &["land", "0002", "--wait", "1"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("0002 is queued at checks"), "{err}");
    assert!(err.contains("0001 (`a`)"), "{err}");
    let last = err.trim_end().lines().last().unwrap_or_default();
    assert!(last.contains("`shuyi-crew land 0002 --detach`"), "{err}");
    assert_eq!(git(&b, &["rev-parse", "HEAD"]), before);
    assert_eq!(git(&b, &["status", "--porcelain"]), "");
    assert_eq!(git(&origin, &["branch", "--list", "b"]), "");

    // Detached, it waits for its turn, and pushes.
    let said = ok(&b, &["land", "0002", "--every", "1", "--detach"]);
    assert!(said.starts_with("detached E"), "{said}");
    wait_for(&one, |e| {
        is(e, "land-step", "0002", "step", "rebase") && e["ok"] == true
    });
    assert_eq!(of_kind(&one, "detached-finish", "0002").len(), 0);
    fs::write(&go, "").unwrap_or_else(|e| panic!("{e}"));
    let out = finish(first);
    assert!(out.status.success(), "{out:?}");
    wait_for(&one, |e| e["kind"] == "detached-finish");
    let finished = of_kind(&one, "detached-finish", "0002");
    assert_eq!(finished[0]["code"], 0, "{finished:#?}");
    for name in ["a", "b"] {
        assert_ne!(git(&origin, &["branch", "--list", name]), "", "{name}");
    }
}

#[test]
fn two_slots_let_two_landings_work_and_a_killed_one_frees_its_own() {
    let (origin, one, b) = two_in_one_clone("slot/two", ", local_at_once: 2");
    let never = one.with_file_name("never");
    let first = spawn(&one, &["land", "0001"], Some(&never));
    has_slot(&one, "0001");
    ok(&b, &["land", "0002", "--wait", "1"]);
    assert_ne!(git(&origin, &["branch", "--list", "b"]), "");
    fs::write(&never, "").unwrap_or_else(|e| panic!("{e}"));
    assert!(finish(first).status.success());

    let (origin, one, b) = two_in_one_clone("slot/killed", "");
    let never = one.with_file_name("never");
    let mut first = spawn(&one, &["land", "0001"], Some(&never));
    has_slot(&one, "0001");
    first.kill().unwrap_or_else(|e| panic!("{e}"));
    first.wait().unwrap_or_else(|e| panic!("{e}"));
    ok(&b, &["land", "0002", "--wait", "1"]);
    assert_ne!(git(&origin, &["branch", "--list", "b"]), "");
    // The step it left behind ends too.
    fs::write(&never, "").unwrap_or_else(|e| panic!("{e}"));
}
