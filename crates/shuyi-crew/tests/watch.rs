//! `shuyi-crew watch`'s base and its mechanical conflicts (ticket 0019),
//! and other clones' runs (ticket 0020), on fixture projects in temporary
//! folders, never Shuyi Engine's.
//!
//! The fixture project:
//!
//! - `deps/*.txt`, one dependency a file;
//! - `lock.txt`, a lockfile: every dependency, sorted, one a line. Its
//!   resource `lock` is marked `regenerated`: `land.regenerate` writes it
//!   again, and `land.mechanical` prints it when a rebase conflicts in it;
//! - `log.txt`, an append-only file, its resource `log` not marked;
//! - `other.txt`, ordinary code, its resource `rules` exclusive, so a
//!   claim on it is pushed as a claim ref.
//!
//! Its `land` steps are this test binary itself, run with `--ignored
//! --exact fixture_<step>`, as in `tests/land.rs`; its `resources`
//! command echoes [`LISTING`]. The conductor is
//! [`shuyi_crew::conduct::pauses`], the conduct skill's rule.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use shuyi_crew::conduct::pauses;
use trace::Trace;

mod trace;

const FIXTURE: &str = "SHUYI_CREW_FIXTURE";

/// The fixture's `resources` answer, whatever the paths.
const LISTING: &str = r#"{"resources":[{"id":"lock","regenerated":true,"paths":["lock.txt"]},{"id":"log","paths":["log.txt"]},{"id":"rules","exclusive":true,"paths":["other.txt"]}]}"#;

/// The fixture's `footprint` answer: no paths, whatever the item.
const FOOTPRINT: &str = r#"{"paths":[],"resources":[]}"#;

// ---- The fixture's steps ------------------------------------------------

fn as_step() -> bool {
    std::env::var_os(FIXTURE).is_some()
}

/// `lock.txt` as `regenerate` writes it from `dir`'s `deps/`.
fn lock_of(dir: &Path) -> String {
    let mut deps: Vec<String> = fs::read_dir(dir.join("deps"))
        .unwrap_or_else(|e| panic!("{e}"))
        .map(|e| {
            let path = e.unwrap_or_else(|e| panic!("{e}")).path();
            fs::read_to_string(path)
                .unwrap_or_else(|e| panic!("{e}"))
                .trim()
                .to_owned()
        })
        .collect();
    deps.sort();
    deps.join("\n") + "\n"
}

/// `land.regenerate`: writes `lock.txt` again.
#[test]
#[ignore = "a step of the fixture project, run by `land`"]
fn fixture_regenerate() {
    if !as_step() {
        return;
    }
    fs::write("lock.txt", lock_of(Path::new("."))).unwrap_or_else(|e| panic!("{e}"));
}

/// `land.mechanical`: of the conflicted paths on its input, those of the
/// resources [`LISTING`] marks `regenerated`.
#[test]
#[ignore = "a step of the fixture project, run by `land`"]
fn fixture_mechanical() {
    if !as_step() {
        return;
    }
    let listing: Value = serde_json::from_str(LISTING).unwrap_or_else(|e| panic!("{e}"));
    let regenerated: Vec<&str> = listing["resources"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["regenerated"] == true)
        .flat_map(|r| r["paths"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
        .collect();
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .unwrap_or_else(|e| panic!("{e}"));
    // libtest has written `test fixture_mechanical ... ` with no newline.
    println!();
    for path in input.lines().map(str::trim) {
        if regenerated.contains(&path) {
            println!("{path}");
        }
    }
}

/// `commands.checks`: the lockfile is its dependencies'.
#[test]
#[ignore = "a step of the fixture project, run by `land`"]
fn fixture_checks() {
    if !as_step() {
        return;
    }
    let here = Path::new(".");
    assert_eq!(read(here, "lock.txt"), lock_of(here), "lock.txt");
}

// ---- Running things -------------------------------------------------------

fn git(dir: &Path, args: &[&str]) -> String {
    let out = git_output(dir, args);
    assert!(
        out.status.success(),
        "git {args:?} in {}: {out:?}",
        dir.display()
    );
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// `git args` in `dir`, local submodules allowed.
fn git_output(dir: &Path, args: &[&str]) -> Output {
    Command::new("git")
        .args(["-c", "protocol.file.allow=always"])
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"))
}

/// `args`, and for `land <item>` a fresh read id of `dir`'s worker.
fn acked(dir: &Path, args: &[&str]) -> Vec<String> {
    let mut all: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    if args.first() == Some(&"land") {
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

fn crew(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(acked(dir, args))
        .current_dir(dir)
        .env(FIXTURE, "1")
        // `gh` reads the repository from the clone's remotes, local paths
        // here, which no forge has: never from these.
        .env_remove("GH_REPO")
        .env_remove("GH_HOST")
        .output()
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

/// The journal's `conflict` events.
fn conflicts(dir: &Path) -> Vec<Value> {
    events(dir)
        .into_iter()
        .filter(|e| e["kind"] == "conflict")
        .collect()
}

/// The last `conflict` of the pair `a`, `b`.
fn last_conflict(dir: &Path, a: &str, b: &str) -> Value {
    conflicts(dir)
        .into_iter()
        .rfind(|e| e["a"] == a && e["b"] == b)
        .unwrap_or_else(|| panic!("no conflict of {a} / {b}: {:#?}", events(dir)))
}

fn read(dir: &Path, path: &str) -> String {
    fs::read_to_string(dir.join(path))
        .unwrap_or_else(|e| panic!("{path}: {e}"))
        .replace("\r\n", "\n")
}

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap_or_else(|e| panic!("{e}"));
    }
    fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
}

/// Commits everything in `dir` as `message`.
fn commit(dir: &Path, message: &str) {
    git(dir, &["add", "--all"]);
    git(dir, &["commit", "--quiet", "-m", message]);
}

// ---- The fixture project --------------------------------------------------

/// A fresh folder for `name`.
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("watch")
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

/// The command running the fixture's step `name`.
fn step(name: &str) -> String {
    let exe = std::env::current_exe().unwrap_or_else(|e| panic!("{e}"));
    format!(
        "\"{}\" --ignored --exact --nocapture --test-threads=1 fixture_{name}",
        exe.display()
    )
}

/// The fixture's `shuyi-crew.ron`, landing `to` on `main`.
fn ron(to: &str, main: &str) -> String {
    let listing = if cfg!(windows) {
        format!("echo {LISTING}")
    } else {
        format!("echo '{LISTING}'")
    };
    // `report` reads the item's footprint: none, whatever the item.
    let footprint = if cfg!(windows) {
        format!("echo {FOOTPRINT}& rem {{id}}")
    } else {
        format!("echo '{FOOTPRINT}' # {{id}}")
    };
    format!(
        "(\n    version: 1,\n    commands: (\n        items: \"exit 0\",\n        \
         footprint: {footprint:?},\n        conflicts: \"x {{ids}}\",\n        \
         resources: Some({listing:?}),\n        checks: [{checks:?}],\n    ),\n    \
         land: (\n        to: {to},\n        main: {main:?},\n        \
         regenerate: Some({regenerate:?}),\n        mechanical: Some({mechanical:?}),\n    ),\n)\n",
        checks = step("checks"),
        regenerate = step("regenerate"),
        mechanical = step("mechanical"),
    )
}

/// The fixture's files, landing `to` on `main`, committed in `dir` on the
/// branch `main`, a new repository.
fn repo(dir: &Path, to: &str, main: &str) {
    git(
        dir,
        &["init", "--quiet", &format!("--initial-branch={main}")],
    );
    identity(dir);
    write(dir, "shuyi-crew.ron", &ron(to, main));
    // First in the lockfile, so two items' entries meet below it.
    write(dir, "deps/0-base.txt", "0-base\n");
    write(dir, "lock.txt", "0-base\n");
    write(dir, "log.txt", "start\n");
    write(dir, "other.txt", "one\ntwo\nthree\n");
    commit(dir, "start");
}

/// Journals a worker's report on `item`, run in its worktree `dir`, which
/// `land` asks of a started item before it lands it (ticket 0107).
fn reported(dir: &Path, item: &str) {
    let report = json!({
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
    fs::write(&path, report.to_string()).unwrap_or_else(|e| panic!("{e}"));
    ok(dir, &["report", item, "--file", &path.to_string_lossy()]);
}

/// A worktree of `main_dir` beside it, on a new branch `branch`, its item
/// `item` started there.
fn run(main_dir: &Path, branch: &str, item: &str) -> PathBuf {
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
    ok(&path, &["journal", "start", item]);
    path
}

/// Adds the dependency `dep` in `dir` and writes the lockfile again, as an
/// item that adds a dependency does.
fn add_dep(dir: &Path, dep: &str) {
    write(dir, &format!("deps/{dep}.txt"), &format!("{dep}\n"));
    write(dir, "lock.txt", &lock_of(dir));
}

/// Watches `dir` once, with `flags`, and returns what it said.
fn watch(dir: &Path, flags: &[&str]) -> Output {
    let mut args = vec!["watch", "--once"];
    args.extend_from_slice(flags);
    let out = crew(dir, &args);
    assert!(out.status.success(), "watch: {out:?}");
    out
}

const RUNS: [&str; 2] = ["a", "b"];

/// Asserts that `watch --fetch`'s output has no note of a fetch or a read
/// of `origin` that failed: `origin/<main>`'s, or other clones' runs'.
fn fetched(out: &Output) {
    let said = stderr(out);
    assert!(!said.contains("as last fetched"), "{said}");
    assert!(!said.contains("aren't merged this pass"), "{said}");
}

// ---- The base, and --fetch ------------------------------------------------

/// A bare `origin` seeded with the fixture landing by pull request on
/// `main`, and two clones of it, each with its identity.
fn clones(name: &str, main: &str) -> (PathBuf, PathBuf, PathBuf) {
    let root = folder(name);
    let origin = root.join("origin.git");
    let seed = root.join("seed");
    fs::create_dir_all(&seed).unwrap_or_else(|e| panic!("{e}"));
    repo(&seed, "PullRequest", main);
    git(
        &root,
        &[
            "init",
            "--quiet",
            "--bare",
            &format!("--initial-branch={main}"),
            "origin.git",
        ],
    );
    git(
        &seed,
        &["remote", "add", "origin", &origin.to_string_lossy()],
    );
    git(&seed, &["push", "--quiet", "origin", main]);
    let mut made = Vec::new();
    for clone in ["one", "two"] {
        git(
            &root,
            &[
                "clone",
                "--quiet",
                "--config",
                "core.autocrlf=false",
                &origin.to_string_lossy(),
                clone,
            ],
        );
        identity(&root.join(clone));
        made.push(root.join(clone));
    }
    (origin, made.remove(0), made.remove(0))
}

/// In `clone`, changes `other.txt`'s second line to `line` on `main` and
/// pushes it.
fn advance(clone: &Path, main: &str, line: &str) -> String {
    write(clone, "other.txt", &format!("one\n{line}\nthree\n"));
    commit(clone, line);
    git(clone, &["push", "--quiet", "origin", main]);
    git(clone, &["rev-parse", "HEAD"])
}

#[test]
fn fetch_shows_a_landing_another_clone_made_and_without_it_the_base_is_as_last_fetched() {
    let (_, one, two) = clones("fetch", "main");
    let a = run(&one, "a", "0001");
    write(&a, "other.txt", "one\ntwo, by a\nthree\n");
    commit(&a, "a");
    let moved = advance(&two, "main", "two, landed elsewhere");

    // Without --fetch: `origin/main` as last fetched, which a merges with.
    watch(&one, &[]);
    assert!(conflicts(&one).is_empty(), "{:#?}", events(&one));

    watch(&one, &["--fetch"]);
    assert_eq!(git(&one, &["rev-parse", "origin/main"]), moved);
    let conflict = last_conflict(&one, "a", "origin/main");
    assert_eq!(conflict["paths"], json!(["other.txt"]));
    assert!(conflict.get("mechanical").is_none(), "{conflict}");
}

#[test]
fn fetch_moves_origin_main_though_the_refspec_doesnt_cover_it_and_makes_no_tag() {
    let (_, one, two) = clones("refspec", "main");
    git(
        &one,
        &[
            "config",
            "remote.origin.fetch",
            "+refs/heads/elsewhere:refs/remotes/origin/elsewhere",
        ],
    );
    let moved = advance(&two, "main", "two, tagged");
    git(&two, &["tag", "v2", &moved]);
    git(&two, &["push", "--quiet", "origin", "v2"]);

    watch(&one, &["--fetch"]);
    assert_eq!(git(&one, &["rev-parse", "origin/main"]), moved);
    assert_eq!(git(&one, &["tag", "--list"]), "");
}

#[test]
fn fetch_leaves_a_submodule_alone_whose_remote_is_gone() {
    let root = folder("submodule");
    // The submodule's own remote, a bare repository.
    let sub_seed = root.join("sub-seed");
    fs::create_dir_all(&sub_seed).unwrap_or_else(|e| panic!("{e}"));
    git(&sub_seed, &["init", "--quiet", "--initial-branch=main"]);
    identity(&sub_seed);
    write(&sub_seed, "s.txt", "s1\n");
    commit(&sub_seed, "s1");
    let sub = root.join("sub.git");
    git(
        &root,
        &[
            "clone",
            "--quiet",
            "--bare",
            &sub_seed.to_string_lossy(),
            "sub.git",
        ],
    );
    let (_, one, two) = clones("submodule/super", "main");
    git(
        &two,
        &["submodule", "add", "--quiet", &sub.to_string_lossy(), "sub"],
    );
    commit(&two, "add sub");
    git(&two, &["push", "--quiet", "origin", "main"]);
    git(&one, &["pull", "--quiet", "--ff-only", "origin", "main"]);
    git(&one, &["submodule", "update", "--quiet", "--init"]);
    assert!(one.join("sub/s.txt").exists(), "the submodule is populated");

    // Another clone moves the submodule, then its remote goes away.
    let two_sub = two.join("sub");
    identity(&two_sub);
    write(&two_sub, "s.txt", "s2\n");
    commit(&two_sub, "s2");
    git(&two_sub, &["push", "--quiet", "origin", "HEAD:main"]);
    let new_sub = git(&two_sub, &["rev-parse", "HEAD"]);
    commit(&two, "move sub");
    git(&two, &["push", "--quiet", "origin", "main"]);
    let moved = git(&two, &["rev-parse", "HEAD"]);
    fs::remove_dir_all(&sub).unwrap_or_else(|e| panic!("{e}"));

    let out = watch(&one, &["--fetch"]);
    fetched(&out);
    assert_eq!(git(&one, &["rev-parse", "origin/main"]), moved);
    let has = git_output(
        &one.join("sub"),
        &["cat-file", "-e", &format!("{new_sub}^{{commit}}")],
    );
    assert!(!has.status.success(), "the submodule's commit was fetched");
}

#[test]
fn a_pull_request_project_on_trunk_fetches_and_compares_with_origin_trunk() {
    let (_, one, two) = clones("trunk", "trunk");
    let a = run(&one, "a", "0001");
    write(&a, "other.txt", "one\ntwo, by a\nthree\n");
    commit(&a, "a");
    let moved = advance(&two, "trunk", "two, on trunk");

    let out = watch(&one, &["--fetch"]);
    fetched(&out);
    assert_eq!(git(&one, &["rev-parse", "origin/trunk"]), moved);
    let conflict = last_conflict(&one, "a", "origin/trunk");
    assert_eq!(conflict["paths"], json!(["other.txt"]));
}

#[test]
fn a_project_without_a_remote_is_watched_against_its_local_main() {
    let main = folder("local/repo");
    repo(&main, "LocalMain", "main");
    let a = run(&main, "a", "0001");
    write(&a, "other.txt", "one\ntwo, by a\nthree\n");
    commit(&a, "a");
    write(&main, "other.txt", "one\ntwo, on main\nthree\n");
    commit(&main, "main");

    let out = watch(&main, &[]);
    assert!(!stderr(&out).contains("no `"), "{}", stderr(&out));
    let conflict = last_conflict(&main, "a", "main");
    assert_eq!(conflict["paths"], json!(["other.txt"]));
    // --fetch with no origin: a note, and the pass still runs.
    let out = watch(&main, &["--fetch"]);
    assert!(
        stderr(&out).contains("no `origin` here"),
        "{}",
        stderr(&out)
    );
}

// ---- Mechanical conflicts -------------------------------------------------

#[test]
fn a_regenerated_lockfile_is_mechanical_pauses_nothing_and_lands_with_both_entries() {
    let main = folder("lock/repo");
    repo(&main, "LocalMain", "main");
    let a = run(&main, "a", "0001");
    let b = run(&main, "b", "0002");
    add_dep(&a, "alpha");
    commit(&a, "alpha");
    add_dep(&b, "beta");
    commit(&b, "beta");

    watch(&main, &[]);
    let conflict = last_conflict(&main, "a", "b");
    assert_eq!(conflict["paths"], json!(["lock.txt"]));
    assert_eq!(conflict["mechanical"], json!(["lock.txt"]));
    assert!(!pauses(&conflict, &RUNS), "{conflict}");

    reported(&a, "0001");
    reported(&b, "0002");
    let out = ok(&a, &["land", "0001"]);
    assert!(out.starts_with("landed 0001 on main"), "{out}");
    let out = ok(&b, &["land", "0002"]);
    assert!(out.starts_with("landed 0002 on main"), "{out}");
    assert_eq!(
        git(&main, &["show", "main:lock.txt"]),
        "0-base\nalpha\nbeta"
    );
    let journal = events(&main);
    let rebase = journal
        .iter()
        .find(|e| e["kind"] == "land-step" && e["item"] == "0002" && e["step"] == "rebase")
        .unwrap_or_else(|| panic!("no rebase: {journal:#?}"));
    assert_eq!(rebase["paths"], json!(["lock.txt"]), "{journal:#?}");
    let regenerate = journal
        .iter()
        .find(|e| e["kind"] == "land-step" && e["item"] == "0002" && e["step"] == "regenerate")
        .unwrap_or_else(|| panic!("no regenerate: {journal:#?}"));
    assert!(regenerate["commit"].is_string(), "{journal:#?}");
}

#[test]
fn a_rebase_stop_with_a_regenerated_and_another_path_fails_and_main_stays() {
    let main = folder("lock-and-other/repo");
    repo(&main, "LocalMain", "main");
    let a = run(&main, "a", "0001");
    let b = run(&main, "b", "0002");
    for (dir, dep) in [(&a, "alpha"), (&b, "beta")] {
        add_dep(dir, dep);
        write(dir, "other.txt", &format!("one\ntwo, by {dep}\nthree\n"));
        commit(dir, dep);
    }
    watch(&main, &[]);
    let conflict = last_conflict(&main, "a", "b");
    assert_eq!(conflict["mechanical"], json!(["lock.txt"]));
    assert!(pauses(&conflict, &RUNS), "{conflict}");

    reported(&a, "0001");
    reported(&b, "0002");
    let out = ok(&a, &["land", "0001"]);
    assert!(out.starts_with("landed 0001 on main"), "{out}");
    let main_at = git(&main, &["rev-parse", "main"]);
    let before = git(&b, &["rev-parse", "HEAD"]);
    let out = crew(&b, &["land", "0002"]);
    assert!(!out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("other.txt"), "{}", stderr(&out));
    assert_eq!(git(&main, &["rev-parse", "main"]), main_at);
    assert_eq!(git(&b, &["rev-parse", "HEAD"]), before);
}

#[test]
fn a_regenerated_file_one_side_deleted_is_not_mechanical() {
    let main = folder("deleted/repo");
    repo(&main, "LocalMain", "main");
    let a = run(&main, "a", "0001");
    let b = run(&main, "b", "0002");
    fs::remove_file(a.join("lock.txt")).unwrap_or_else(|e| panic!("{e}"));
    commit(&a, "drop the lockfile");
    add_dep(&b, "beta");
    commit(&b, "beta");

    watch(&main, &[]);
    let conflict = last_conflict(&main, "a", "b");
    assert_eq!(conflict["paths"], json!(["lock.txt"]));
    assert!(conflict.get("mechanical").is_none(), "{conflict}");
    assert!(pauses(&conflict, &RUNS));
}

#[test]
fn a_regenerated_file_a_commit_deleted_and_a_later_one_added_back_is_not_mechanical() {
    let main = folder("readded/repo");
    repo(&main, "LocalMain", "main");
    let a = run(&main, "a", "0001");
    fs::remove_file(a.join("lock.txt")).unwrap_or_else(|e| panic!("{e}"));
    commit(&a, "drop the lockfile");
    add_dep(&a, "alpha");
    commit(&a, "add it back");
    // The base changes it, and b, forked after, changes it further.
    add_dep(&main, "gamma");
    commit(&main, "gamma");
    let b = run(&main, "b", "0002");
    add_dep(&b, "beta");
    commit(&b, "beta");

    watch(&main, &[]);
    for other in ["b", "main"] {
        let conflict = last_conflict(&main, "a", other);
        assert_eq!(conflict["paths"], json!(["lock.txt"]), "{other}");
        assert!(conflict.get("mechanical").is_none(), "{conflict}");
    }
    assert!(pauses(&last_conflict(&main, "a", "b"), &RUNS));
}

#[test]
fn a_pair_whose_mark_changes_alone_is_journaled_again() {
    let main = folder("remarked/repo");
    repo(&main, "LocalMain", "main");
    let a = run(&main, "a", "0001");
    let b = run(&main, "b", "0002");
    add_dep(&a, "alpha");
    commit(&a, "alpha");
    add_dep(&b, "beta");
    commit(&b, "beta");
    watch(&main, &[]);
    let first = last_conflict(&main, "a", "b");
    assert_eq!(first["mechanical"], json!(["lock.txt"]));

    // The same path, still conflicting, now deleted by a commit of a's.
    fs::remove_file(a.join("lock.txt")).unwrap_or_else(|e| panic!("{e}"));
    commit(&a, "drop the lockfile");
    add_dep(&a, "alpha2");
    commit(&a, "add it back");
    watch(&main, &[]);
    let pair: Vec<Value> = conflicts(&main)
        .into_iter()
        .filter(|e| e["a"] == "a" && e["b"] == "b")
        .collect();
    assert_eq!(pair.len(), 2, "{pair:#?}");
    assert_eq!(pair[1]["paths"], json!(["lock.txt"]));
    assert!(pair[1].get("mechanical").is_none(), "{:?}", pair[1]);
    assert!(pauses(&pair[1], &RUNS));
    // Nothing changed: no third event.
    watch(&main, &[]);
    assert_eq!(
        conflicts(&main)
            .iter()
            .filter(|e| e["a"] == "a" && e["b"] == "b")
            .count(),
        2
    );
}

#[test]
fn two_appends_at_the_end_of_an_unmarked_resource_are_not_mechanical() {
    let main = folder("append/repo");
    repo(&main, "LocalMain", "main");
    let a = run(&main, "a", "0001");
    let b = run(&main, "b", "0002");
    for (dir, line) in [(&a, "by a"), (&b, "by b")] {
        write(dir, "log.txt", &format!("start\n{line}\n"));
        commit(dir, line);
    }
    watch(&main, &[]);
    let conflict = last_conflict(&main, "a", "b");
    assert_eq!(conflict["paths"], json!(["log.txt"]));
    assert!(conflict.get("mechanical").is_none(), "{conflict}");
    assert!(pauses(&conflict, &RUNS));
}

// ---- Other clones' runs ---------------------------------------------------

/// In `clone`, a run on `branch` that changes `other.txt`'s second line to
/// `line`, claims it (exclusive: its claim ref is pushed) and pushes the
/// branch to `origin`. Returns its worktree.
fn claimed_and_pushed(clone: &Path, branch: &str, item: &str, line: &str) -> PathBuf {
    let worktree = run(clone, branch, item);
    write(&worktree, "other.txt", &format!("one\n{line}\nthree\n"));
    git(&worktree, &["add", "other.txt"]);
    let claimed = ok(&worktree, &["claim", "--staged"]);
    assert!(claimed.contains("rules"), "{claimed}");
    commit(&worktree, line);
    git(&worktree, &["push", "--quiet", "origin", branch]);
    worktree
}

/// The claim refs on `origin`.
fn claim_refs(origin: &Path) -> String {
    git(origin, &["for-each-ref", "refs/shuyi-crew/"])
}

/// Two clones of one bare remote: clone `two`'s run `b`, pushed with an
/// exclusive claim ref, and clone `one`'s live run `a`, which conflicts
/// with it. Returns the remote, both clones and `b`'s worktree.
fn other_clones_run(name: &str) -> (PathBuf, PathBuf, PathBuf, PathBuf) {
    let (origin, one, two) = clones(name, "main");
    let b = claimed_and_pushed(&two, "b", "0002", "two, by b");
    assert!(
        !claim_refs(&origin).is_empty(),
        "b's claim ref is on origin"
    );
    let a = run(&one, "a", "0001");
    write(&a, "other.txt", "one\ntwo, by a\nthree\n");
    commit(&a, "a");
    (origin, one, two, b)
}

#[test]
fn a_pushed_run_with_a_claim_ref_in_another_clone_conflicts_by_its_branch() {
    let (_, one, _, _) = other_clones_run("others/conflict");

    // Without --fetch, nothing of the other clone is read.
    watch(&one, &[]);
    assert!(conflicts(&one).is_empty(), "{:#?}", events(&one));

    let out = watch(&one, &["--fetch"]);
    fetched(&out);
    let conflict = last_conflict(&one, "a", "origin/b");
    assert_eq!(conflict["paths"], json!(["other.txt"]));
    // A local path is on no forge: no pull request is known.
    assert!(conflict.get("pr").is_none(), "{conflict}");
    assert_eq!(git(&one, &["rev-parse", "origin/b"]).len(), 40);
    // `gh` can't list this remote's pull requests (absent, or no forge
    // here): a note, and the claim ref's branch is watched all the same.
    assert!(
        stderr(&out).contains("open pull requests weren't read"),
        "{}",
        stderr(&out)
    );
    // Another clone's run is never ours to pause.
    assert!(!pauses(&conflict, &RUNS));
    // Nothing is pushed: `origin` has `b`'s claim ref only.
    let refs = claim_refs(&one.join("../origin.git"));
    assert_eq!(refs.lines().count(), 1, "{refs}");

    // A second pass with nothing changed writes nothing new.
    let before = events(&one).len();
    watch(&one, &["--fetch"]);
    assert_eq!(events(&one).len(), before, "{:#?}", events(&one));
}

#[test]
fn this_clones_own_pushed_run_is_not_another_clones() {
    let (origin, one, _) = clones("others/own", "main");
    let a = claimed_and_pushed(&one, "a", "0001", "two, by a");
    assert_ne!(claim_refs(&origin), "");
    // Its tip rewritten here, so `a` and the `origin/a` it pushed conflict:
    // were it taken for another clone's run, they would be a pair.
    write(&a, "other.txt", "one\ntwo, by a again\nthree\n");
    git(
        &a,
        &["commit", "--quiet", "--all", "--amend", "-m", "a again"],
    );
    let out = watch(&a, &["--fetch"]);
    fetched(&out);
    assert!(conflicts(&one).is_empty(), "{:#?}", events(&one));
}

#[test]
fn a_remote_run_gone_from_origin_is_cleared_with_why() {
    let (origin, one, _, b) = other_clones_run("others/gone");
    watch(&one, &["--fetch"]);
    last_conflict(&one, "a", "origin/b");

    // `b` releases its claim, and its branch is deleted on `origin`.
    ok(&b, &["release"]);
    assert_eq!(claim_refs(&origin), "", "the claim ref is released");
    git(&b, &["push", "--quiet", "origin", "--delete", "b"]);

    watch(&one, &["--fetch"]);
    let cleared = events(&one)
        .into_iter()
        .rfind(|e| e["kind"] == "cleared")
        .unwrap_or_else(|| panic!("no cleared: {:#?}", events(&one)));
    assert_eq!(cleared["a"], "a");
    assert_eq!(cleared["b"], "origin/b");
    assert_eq!(cleared["why"], "remote run gone");
}

#[test]
fn a_remote_run_still_on_origin_without_its_claim_ref_isnt_cleared_while_prs_arent_read() {
    let (origin, one, _, b) = other_clones_run("others/unclaimed");
    watch(&one, &["--fetch"]);
    last_conflict(&one, "a", "origin/b");

    // The claim is released, but `b` is still on `origin`: it may be an
    // open pull request's head, which this pass can't read.
    ok(&b, &["release"]);
    assert_eq!(claim_refs(&origin), "");
    let out = watch(&one, &["--fetch"]);
    assert!(stderr(&out).contains("isn't cleared"), "{}", stderr(&out));
    assert_eq!(
        events(&one).last().map(|e| e["kind"].clone()),
        Some(json!("conflict"))
    );
}

// ---- A claim ref whose item is done (ticket 0147) -------------------------

/// Gives the clone `dir`'s `shuyi-crew.ron` the command `done`.
fn names_done(dir: &Path, done: &str) {
    let ron = ron("PullRequest", "main");
    let with = ron.replacen(
        "        checks:",
        &format!("        done: Some({done:?}),\n        checks:"),
        1,
    );
    assert_ne!(with, ron);
    write(dir, "shuyi-crew.ron", &with);
}

/// A stand-in `gh` in `root` that lists `open` as the open pull requests
/// and no other.
fn stand_in_gh(root: &Path, open: &Value) -> PathBuf {
    write(root, "open.json", &open.to_string());
    let list = root.join("open.json");
    let list = list.display();
    let (name, text) = if cfg!(windows) {
        (
            "gh.cmd",
            format!("@echo off\r\nif \"%~4\"==\"open\" (type \"{list}\") else (echo [])\r\n"),
        )
    } else {
        (
            "gh.sh",
            format!("#!/bin/sh\nif [ \"$4\" = open ]; then cat '{list}'; else echo '[]'; fi\n"),
        )
    };
    write(root, name, &text);
    let path = root.join(name);
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&path, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("{e}"));
    }
    path
}

/// `watch --once --fetch` in `dir`, the pull requests read by `gh`.
fn watch_with_gh(dir: &Path, gh: &Path) -> Output {
    let out = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["watch", "--once", "--fetch"])
        .current_dir(dir)
        .env(FIXTURE, "1")
        .env("SHUYI_CREW_GH", gh)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    assert!(out.status.success(), "watch: {out:?}");
    fetched(&out);
    out
}

#[test]
fn a_claim_refs_branch_whose_item_is_done_is_no_live_run() {
    let (origin, one, _, _) = other_clones_run("others/done");
    names_done(&one, "echo 0002");
    let out = watch(&one, &["--fetch"]);
    fetched(&out);
    assert!(conflicts(&one).is_empty(), "{:#?}", events(&one));
    // Only read: the claim ref and the branch stay on `origin`.
    assert_ne!(claim_refs(&origin), "");
    git(&origin, &["rev-parse", "--verify", "refs/heads/b"]);
}

#[test]
fn a_pair_with_a_run_whose_item_is_done_since_is_cleared() {
    let (_, one, _, _) = other_clones_run("others/done-since");
    let gh = stand_in_gh(&one.join(".."), &json!([]));
    // Without the command, the claim ref alone makes it a live run.
    watch_with_gh(&one, &gh);
    last_conflict(&one, "a", "origin/b");

    names_done(&one, "echo 0002");
    watch_with_gh(&one, &gh);
    let last = events(&one).pop().unwrap_or_default();
    assert_eq!(last["kind"], "cleared", "{last}");
    assert_eq!(last["b"], "origin/b");
    assert_eq!(last["why"], "remote run gone");
}

#[test]
fn a_done_items_branch_with_an_open_pull_request_is_a_live_run() {
    let (origin, one, _, _) = other_clones_run("others/done-open");
    let root = one.join("..");
    let folder = |path: &Path| {
        path.file_stem()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    };
    let owner = origin.parent().map_or_else(String::new, folder);
    let gh = stand_in_gh(
        &root,
        &json!([{
            "number": 7, "url": "#7", "state": "OPEN", "headRefName": "b",
            "headRepository": {"name": folder(&origin)},
            "headRepositoryOwner": {"login": owner},
        }]),
    );
    names_done(&one, "echo 0002");
    watch_with_gh(&one, &gh);
    assert_eq!(last_conflict(&one, "a", "origin/b")["pr"], "#7");
}

#[test]
fn a_done_command_that_names_another_item_or_fails_leaves_the_run() {
    for (name, done, note) in [
        ("others/done-other", "echo 0009", false),
        ("others/done-fails", "exit 3", true),
    ] {
        let (_, one, _, _) = other_clones_run(name);
        names_done(&one, done);
        let out = watch(&one, &["--fetch"]);
        last_conflict(&one, "a", "origin/b");
        assert_eq!(
            stderr(&out).contains("though its item may be done"),
            note,
            "{}",
            stderr(&out)
        );
    }
}

#[test]
fn an_unreachable_remote_clears_nothing_and_says_the_fetch_failed() {
    let (_, one, _, b) = other_clones_run("others/unreachable");
    watch(&one, &["--fetch"]);
    last_conflict(&one, "a", "origin/b");

    ok(&b, &["release"]);
    git(&b, &["push", "--quiet", "origin", "--delete", "b"]);
    let gone = one.with_file_name("nowhere.git");
    git(
        &one,
        &["remote", "set-url", "origin", &gone.to_string_lossy()],
    );

    let out = watch(&one, &["--fetch"]);
    let said = stderr(&out);
    assert!(said.contains("weren't read"), "{said}");
    assert!(said.contains("no pair with one is cleared"), "{said}");
    assert_eq!(
        events(&one).last().map(|e| e["kind"].clone()),
        Some(json!("conflict"))
    );
}

// ---- Overlaps before a commit (ticket 0126) -------------------------------

/// The journal's `overlap` and `overlap-cleared` events.
fn overlaps(dir: &Path) -> Vec<Value> {
    events(dir)
        .into_iter()
        .filter(|e| e["kind"] == "overlap" || e["kind"] == "overlap-cleared")
        .collect()
}

#[test]
fn two_runs_editing_one_file_uncommitted_overlap_once_and_clear_when_one_drops_it() {
    let main = folder("overlap-edit/repo");
    repo(&main, "LocalMain", "main");
    let a = run(&main, "a", "0001");
    let b = run(&main, "b", "0002");
    write(&a, "other.txt", "one\ntwo, by a\nthree\n");
    write(&b, "other.txt", "one\ntwo, by b\nthree\n");
    // A file only one side touches is no overlap.
    write(&a, "log.txt", "start\nby a\n");

    watch(&main, &[]);
    let seen = overlaps(&main);
    assert_eq!(seen.len(), 1, "{seen:#?}");
    let e = &seen[0];
    assert_eq!(
        (&e["kind"], &e["a"], &e["b"]),
        (&json!("overlap"), &json!("a"), &json!("b"))
    );
    // `rules` is `other.txt`'s listed resource; `log` is a's alone.
    assert_eq!(e["resources"], json!(["path:other.txt", "rules"]), "{e}");
    assert_eq!(e["uncommitted"], json!(["path:other.txt", "rules"]), "{e}");
    assert!(e.get("add_add").is_none(), "{e}");
    assert!(conflicts(&main).is_empty(), "nothing is committed");

    // A second pass writes nothing new.
    watch(&main, &[]);
    assert_eq!(overlaps(&main).len(), 1, "{:#?}", overlaps(&main));

    // b drops its edit: the next pass clears the pair.
    git(&b, &["checkout", "--", "other.txt"]);
    watch(&main, &[]);
    let seen = overlaps(&main);
    assert_eq!(seen.len(), 2, "{seen:#?}");
    assert_eq!(seen[1]["kind"], "overlap-cleared", "{seen:#?}");
    assert!(seen[1].get("why").is_none(), "{seen:#?}");
}

#[test]
fn two_runs_adding_one_untracked_file_is_add_add() {
    let main = folder("overlap-add/repo");
    repo(&main, "LocalMain", "main");
    let a = run(&main, "a", "0001");
    let b = run(&main, "b", "0002");
    write(&a, "new/hooks.json", "{\"by\": \"a\"}\n");
    write(&b, "new/hooks.json", "{\"by\": \"b\"}\n");
    // Each run's report, at its worktree's root, is no overlap.
    write(&a, "work-report.json", "{}\n");
    write(&b, "work-report.json", "{}\n");

    watch(&main, &[]);
    let seen = overlaps(&main);
    assert_eq!(seen.len(), 1, "{seen:#?}");
    assert_eq!(seen[0]["resources"], json!(["path:new/hooks.json"]));
    assert_eq!(seen[0]["add_add"], json!(["path:new/hooks.json"]));
    assert_eq!(seen[0]["uncommitted"], json!(["path:new/hooks.json"]));

    // Committed on one side: still add/add, and still uncommitted on b.
    commit(&a, "hooks");
    watch(&main, &[]);
    let seen = overlaps(&main);
    assert_eq!(seen.len(), 1, "the same state: {seen:#?}");
}

#[test]
fn an_overlap_is_said_when_watch_until_event_ends() {
    let main = folder("overlap-until/repo");
    repo(&main, "LocalMain", "main");
    let a = run(&main, "a", "0001");
    let b = run(&main, "b", "0002");
    write(&a, "other.txt", "by a\n");
    write(&b, "other.txt", "by b\n");
    let last = events(&main)
        .last()
        .and_then(|e| e["id"].as_str().map(str::to_owned))
        .unwrap_or_else(|| panic!("no event"));
    watch(&main, &[]);
    let finish = ["journal", "finish", "0001", "ended-unfinished"];
    let out = crew(&a, &[&finish[..], &["--why", "stuck"]].concat());
    assert!(out.status.success(), "{out:?}");
    let out = crew(
        &main,
        &["watch", "--until-event", "--after", &last, "--every", "1"],
    );
    assert!(out.status.success(), "{out:?}");
    let said = String::from_utf8_lossy(&out.stdout);
    assert!(said.contains("\"kind\":\"overlap\""), "{said}");
    let count = format!("Passed over since {last}: 1 overlap");
    assert!(said.contains(&count), "{said}");
}

#[test]
fn a_tracked_file_written_again_is_no_add_add_and_a_deleted_lockfile_no_mechanical() {
    let main = folder("overlap-recreated/repo");
    repo(&main, "LocalMain", "main");
    let a = run(&main, "a", "0001");
    let b = run(&main, "b", "0002");
    for dir in [&a, &b] {
        git(dir, &["rm", "--quiet", "other.txt"]);
        write(dir, "other.txt", "written again\n");
    }
    // One side deletes the lockfile, the other edits it.
    git(&a, &["rm", "--quiet", "lock.txt"]);
    add_dep(&b, "beta");

    watch(&main, &[]);
    let seen = overlaps(&main);
    assert_eq!(seen.len(), 1, "{seen:#?}");
    let e = &seen[0];
    assert!(
        e.get("add_add").is_none(),
        "other.txt was there at the fork: {e}"
    );
    assert!(e.get("mechanical").is_none(), "a deleted lock.txt: {e}");
    let resources = e["resources"].to_string();
    assert!(
        resources.contains("\"lock\"") && resources.contains("path:other.txt"),
        "{e}"
    );
}

#[test]
fn a_change_committed_then_reverted_is_still_committed() {
    let main = folder("overlap-reverted/repo");
    repo(&main, "LocalMain", "main");
    let a = run(&main, "a", "0001");
    let b = run(&main, "b", "0002");
    write(&a, "other.txt", "one\ntwo, by a\nthree\n");
    commit(&a, "a");
    write(&a, "other.txt", "one\ntwo\nthree\n");
    commit(&a, "revert a");
    write(&a, "other.txt", "one\ntwo, by a again\nthree\n");
    write(&b, "other.txt", "one\ntwo, by b\nthree\n");
    commit(&b, "b");

    watch(&main, &[]);
    let seen = overlaps(&main);
    assert_eq!(seen.len(), 1, "{seen:#?}");
    assert!(seen[0].get("uncommitted").is_none(), "{:#}", seen[0]);

    // a puts its edit back: committed and reverted, it changes nothing
    // now, and the pair clears.
    git(&a, &["checkout", "--", "other.txt"]);
    watch(&main, &[]);
    let seen = overlaps(&main);
    assert_eq!(seen.len(), 2, "{seen:#?}");
    assert_eq!(seen[1]["kind"], "overlap-cleared", "{seen:#?}");
}

#[test]
fn a_new_start_on_a_branch_hears_the_pair_anew() {
    let main = folder("overlap-successor/repo");
    repo(&main, "LocalMain", "main");
    let a = run(&main, "a", "0001");
    let b = run(&main, "b", "0002");
    write(&a, "other.txt", "by a\n");
    write(&b, "other.txt", "by b\n");
    watch(&main, &[]);
    assert_eq!(overlaps(&main).len(), 1);

    // b's run ends and a new one starts on its branch before a pass.
    // (`ended-unfinished` would keep its start open: the same run.)
    ok(
        &b,
        &["journal", "finish", "0002", "abandoned", "--why", "test"],
    );
    ok(&b, &["journal", "start", "0003"]);
    watch(&main, &[]);
    let seen = overlaps(&main);
    assert_eq!(seen.len(), 2, "{seen:#?}");
    assert_eq!(seen[1]["kind"], "overlap", "{seen:#?}");
    // And once only.
    watch(&main, &[]);
    assert_eq!(overlaps(&main).len(), 2);
}

/// A run `b` stopped in a merge of `main`, on a conflict in `log.txt`,
/// the one path it changed. `main` also changed `other.txt`, deleted
/// `lock.txt` and added `new.txt`; the run `a`, from before that, changes
/// all three. Returns the main checkout and `b`.
fn stopped_merge(name: &str) -> (PathBuf, PathBuf) {
    let main = folder(&format!("overlap-merge-{name}/repo"));
    repo(&main, "LocalMain", "main");
    let a = run(&main, "a", "0001");
    let b = run(&main, "b", "0002");
    write(&a, "other.txt", "one\ntwo, by a\nthree\n");
    write(&a, "lock.txt", "by a\n");
    write(&a, "new.txt", "by a\n");
    write(&main, "other.txt", "one\ntwo, by main\nthree\n");
    write(&main, "log.txt", "start\nby main\n");
    write(&main, "new.txt", "by main\n");
    git(&main, &["rm", "--quiet", "lock.txt"]);
    commit(&main, "main's own");
    write(&b, "log.txt", "start\nby b\n");
    commit(&b, "b's own");
    let out = git_output(&b, &["merge", "--quiet", "main"]);
    assert_eq!(out.status.code(), Some(1), "a conflict: {out:?}");
    let staged = git(
        &b,
        &["diff", "--cached", "--name-only", "--diff-filter=AMD"],
    );
    for path in ["lock.txt", "new.txt", "other.txt"] {
        assert!(staged.lines().any(|l| l == path), "{path}: {staged}");
    }
    (main, b)
}

#[test]
fn a_run_stopped_in_a_merge_overlaps_nobody_on_what_the_merge_brought() {
    let (main, b) = stopped_merge("brought");
    watch(&main, &[]);
    assert!(overlaps(&main).is_empty(), "{:#?}", overlaps(&main));

    // The conflict resolved and staged, not committed yet: the same.
    write(&b, "log.txt", "start\nby main\nby b\n");
    git(&b, &["add", "log.txt"]);
    watch(&main, &[]);
    assert!(overlaps(&main).is_empty(), "{:#?}", overlaps(&main));
}

#[test]
fn a_runs_own_change_on_top_of_a_merge_still_overlaps() {
    for staged in [false, true] {
        let (main, b) = stopped_merge(if staged { "staged" } else { "unstaged" });
        write(&b, "other.txt", "one\ntwo, by main and b\nthree\n");
        if staged {
            git(&b, &["add", "other.txt"]);
        }
        watch(&main, &[]);
        let seen = overlaps(&main);
        assert_eq!(seen.len(), 1, "staged {staged}: {seen:#?}");
        let e = &seen[0];
        assert_eq!(
            (&e["kind"], &e["a"], &e["b"]),
            (&json!("overlap"), &json!("a"), &json!("b"))
        );
        // Its own path alone, never the others the merge brought.
        assert_eq!(e["resources"], json!(["path:other.txt", "rules"]), "{e}");
    }
}

// ---- A pass's git processes (ticket 0264) ----------------------------------

/// One pass of a new watcher in `dir`: the git processes it started, but
/// those git started, and what it said.
fn traced(dir: &Path) -> (Vec<String>, String) {
    let trace = Trace::new(&dir.with_file_name("trace"));
    let out = trace
        .on(&mut Command::new(env!("CARGO_BIN_EXE_shuyi-crew")))
        .args(["watch", "--once"])
        .current_dir(dir)
        .env(FIXTURE, "1")
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    assert!(out.status.success(), "watch: {out:?}");
    (trace.own(), stderr(&out))
}

fn merges(started: &[String]) -> usize {
    started
        .iter()
        .filter(|l| l.starts_with("merge-tree"))
        .count()
}

/// Asserts that a pass over `runs` runs started at most `each` git
/// processes a run, and 12 more.
fn grows_with_the_runs(started: &[String], runs: usize, each: usize) {
    let limit = runs * each + 12;
    assert!(
        started.len() <= limit,
        "{} git processes, over {limit}, {each} for each of {runs} runs:\n{}",
        started.len(),
        started.join("\n")
    );
}

/// `count` runs, `r0` and up, each in a worktree of its own with a commit
/// of a file of its own; the first two also change one line of
/// `other.txt`. One git makes every commit, and every start but the first
/// is that one's line written again, so making them takes seconds.
fn many_runs(main: &Path, count: usize) {
    let mut import = Vec::new();
    for n in 0..count {
        import.push(format!(
            "commit refs/heads/r{n}\ncommitter t <t@example.invalid> {n} +0000\ndata 0\n\
             from refs/heads/main^0\nM 100644 inline own-{n}.txt\ndata 4\none\n\n"
        ));
        if n < 2 {
            let text = format!("one\ntwo, by {n}\nthree\n");
            import.push(format!(
                "M 100644 inline other.txt\ndata {}\n{text}\n",
                text.len()
            ));
        }
    }
    let file = main.with_file_name("import");
    fs::write(&file, import.concat()).unwrap_or_else(|e| panic!("{e}"));
    let input = fs::File::open(&file).unwrap_or_else(|e| panic!("{e}"));
    let made = Command::new("git")
        .args(["fast-import", "--quiet"])
        .current_dir(main)
        .stdin(input)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(made.status.success(), "{made:?}");

    let place = |n: usize| {
        let dir = main.with_file_name(format!("run-{n}"));
        dir.to_string_lossy().replace('\\', "/")
    };
    for n in 0..count {
        let branch = format!("r{n}");
        git(main, &["worktree", "add", "--quiet", &place(n), &branch]);
    }
    ok(Path::new(&place(0)), &["journal", "start", "0001"]);
    let started = events(main);
    let mut lines = Vec::new();
    for n in 1..count {
        let mut start = started
            .iter()
            .find(|e| e["kind"] == "start")
            .cloned()
            .unwrap_or_else(|| panic!("no start: {started:#?}"));
        start["id"] = json!(format!("E{}", started.len() + n));
        start["branch"] = json!(format!("r{n}"));
        start["item"] = json!(format!("{:04}", n + 1));
        start["worktree"] = json!(place(n));
        lines.push(format!("{start}\n"));
    }
    let journal = main.join(".git/shuyi-crew/journal.jsonl");
    let mut text = fs::read_to_string(&journal).unwrap_or_else(|e| panic!("{e}"));
    text += &lines.concat();
    fs::write(&journal, text).unwrap_or_else(|e| panic!("{e}"));
}

/// Guard of ticket 0264: 50 runs are 1,275 pairs, which took 13 minutes at
/// five processes a pair. A limit on the time would fail on a loaded
/// computer and pass on a fast one, so it is on the processes.
#[test]
fn a_pass_over_fifty_runs_starts_git_by_the_run_and_never_by_the_pair() {
    const RUNS: usize = 50;
    /// What one git merges at most (`TOGETHER` in `watch.rs`), so that a
    /// pass stopped midway keeps the rest (ticket 0291).
    const TOGETHER: usize = 64;
    let main = folder("fifty").join("repo");
    fs::create_dir_all(&main).unwrap_or_else(|e| panic!("{e}"));
    repo(&main, "LocalMain", "main");
    many_runs(&main, RUNS);

    let (first, said) = traced(&main);
    assert!(!said.contains("warning"), "{said}");
    let pairs = RUNS * (RUNS + 1) / 2;
    assert_eq!(merges(&first), pairs.div_ceil(TOGETHER), "{first:#?}");
    let others: Vec<String> = first
        .into_iter()
        .filter(|l| !l.starts_with("merge-tree"))
        .collect();
    grows_with_the_runs(&others, RUNS, 4);
    let found = conflicts(&main);
    assert_eq!(found.len(), 1, "{found:#?}");
    assert_eq!([&found[0]["a"], &found[0]["b"]], ["r0", "r1"]);

    // Nothing changed, and a new watcher.
    let (second, _) = traced(&main);
    assert_eq!(merges(&second), 0, "{second:#?}");
    grows_with_the_runs(&second, RUNS, 1);
    assert_eq!(conflicts(&main).len(), 1);
}

/// Each pair of the last pass, as the store keeps it, made one that
/// conflicts on `kept.txt`, so a pair not merged again shows.
fn mark_kept(main: &Path) {
    let file = main.join(".git/shuyi-crew/merges.json");
    let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}"));
    let mut kept: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    let pairs = kept["merges"].as_object_mut();
    for (_, merged) in pairs.unwrap_or_else(|| panic!("no pairs: {text}")) {
        *merged = json!({"paths": ["kept.txt"], "both": []});
    }
    fs::write(&file, kept.to_string()).unwrap_or_else(|e| panic!("{e}"));
}

/// The pairs whose last `conflict` is on `kept.txt`.
fn on_kept(main: &Path) -> Vec<String> {
    let mut pairs: Vec<String> = conflicts(main)
        .iter()
        .filter(|c| c["paths"] == json!(["kept.txt"]))
        .map(|c| format!("{} {}", c["a"], c["b"]).replace('"', ""))
        .collect();
    pairs.sort();
    pairs
}

#[test]
fn a_commit_that_moved_has_its_pairs_merged_again_and_no_other() {
    let (main, a, _) = two_runs("moved");
    run(&main, "c", "0003");
    watch(&main, &[]);
    mark_kept(&main);
    write(&a, "moved.txt", "a\n");
    commit(&a, "a moves");
    let (started, _) = traced(&main);
    assert_eq!(merges(&started), 1, "{started:#?}");
    assert_eq!(on_kept(&main), ["b c", "b main", "c main"]);
}

/// The kept answers are a cache: none that can't be read, that another
/// version wrote, or that other merge attributes gave.
#[test]
fn kept_merges_that_arent_this_versions_or_these_attributes_count_as_none() {
    let (main, _, _) = two_runs("not-kept");
    let file = main.join(".git/shuyi-crew/merges.json");
    watch(&main, &[]);
    for text in ["", "{\"v\":1", "{\"v\":2,\"merges\":{}}"] {
        fs::write(&file, text).unwrap_or_else(|e| panic!("{e}"));
        let (started, said) = traced(&main);
        assert_eq!(merges(&started), 1, "{text}: {started:#?}");
        assert!(!said.contains("warning"), "{said}");
    }
    mark_kept(&main);
    write(&main, ".git/info/attributes", "other.txt merge=union\n");
    let (started, _) = traced(&main);
    assert_eq!(merges(&started), 1, "{started:#?}");
    assert_eq!(on_kept(&main), Vec::<String>::new());
    // And with `union` the two edits no longer conflict.
    assert_eq!(pair_kinds(&main), ["conflict", "overlap", "cleared"]);
}

// ---- The store's lock during a pass (ticket 0127) -------------------------

/// Two runs, `a` and `b`, on a fresh fixture for `name`, each with a
/// commit on `other.txt` and an uncommitted change of `log.txt`: a
/// conflict and an overlap. A waiter for the store's lock gives up after
/// 5 seconds, so a pass holding it through its merges fails the test.
fn two_runs(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let main = folder(name).join("repo");
    fs::create_dir_all(&main).unwrap_or_else(|e| panic!("{e}"));
    repo(&main, "LocalMain", "main");
    let ron = read(&main, "shuyi-crew.ron").replacen(
        "version: 1,",
        "version: 1,\n    deadlines: (lock_wait_secs: 5),",
        1,
    );
    write(&main, "shuyi-crew.ron", &ron);
    commit(&main, "a short wait for the lock");
    let runs = [("a", "0001"), ("b", "0002")].map(|(branch, item)| {
        let dir = run(&main, branch, item);
        write(
            &dir,
            "other.txt",
            &format!("one\ntwo, by {branch}\nthree\n"),
        );
        commit(&dir, branch);
        write(&dir, "log.txt", &format!("start\nby {branch}\n"));
        dir
    });
    let [a, b] = runs;
    (main, a, b)
}

/// Makes each merge of `other.txt` in `main`'s repository wait: while the
/// file `hold` is in the `.git` folder, git's merge driver for it leaves a
/// file `merging.<pid>` there, then waits (three minutes at most) for `go`,
/// and says the two sides conflict.
fn slow_merges(main: &Path) {
    let git_dir = main.join(".git").to_string_lossy().replace('\\', "/");
    let driver = format!(
        "cd '{git_dir}'; if [ -e hold ]; then : > merging.$$; i=0; \
         while [ ! -e go ] && [ $i -lt 1800 ]; do sleep 0.1; i=$((i+1)); done; fi; exit 1"
    );
    git(main, &["config", "merge.slow.driver", &driver]);
    write(main, ".git/info/attributes", "other.txt merge=slow\n");
    write(main, ".git/hold", "");
}

/// A `watch --once` of `main`, running beside the test.
fn watching(main: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["watch", "--once"])
        .current_dir(main)
        .env(FIXTURE, "1")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

/// Waits until `count` passes are in a merge that [`slow_merges`] holds.
fn merging(main: &Path, count: usize) {
    let end = Instant::now() + Duration::from_secs(150);
    loop {
        let held = fs::read_dir(main.join(".git"))
            .unwrap_or_else(|e| panic!("{e}"))
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with("merging."))
            .count();
        if held >= count {
            return;
        }
        assert!(Instant::now() < end, "{held} of {count} passes are merging");
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Lets the held merges go, and waits for each of `passes` to end well.
fn let_go(main: &Path, passes: Vec<Child>) {
    write(main, ".git/go", "");
    for pass in passes {
        let out = pass.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
        assert!(out.status.success(), "watch: {out:?}");
    }
}

/// The journal's events of the pair `a`, `b`, their kinds.
fn pair_kinds(dir: &Path) -> Vec<String> {
    events(dir)
        .into_iter()
        .filter(|e| e["a"] == "a" && e["b"] == "b")
        .filter_map(|e| e["kind"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn the_store_lock_is_free_while_a_pass_merges() {
    let (main, a, _) = two_runs("lock-free");
    slow_merges(&main);
    let pass = watching(&main);
    merging(&main, 1);
    // A reader and a writer, neither waiting for the pass's end.
    ok(&main, &["journal"]);
    ok(&a, &["journal", "start", "0001"]);
    assert!(!main.join(".git/go").exists() && pair_kinds(&main).is_empty());
    let_go(&main, vec![pass]);
    assert_eq!(pair_kinds(&main), ["conflict", "overlap"]);
}

#[test]
fn two_passes_at_once_journal_each_pair_state_once() {
    let (main, _, _) = two_runs("two-passes");
    slow_merges(&main);
    let passes = vec![watching(&main), watching(&main)];
    // Both have read the journal, and neither has written.
    merging(&main, 2);
    let_go(&main, passes);
    assert_eq!(pair_kinds(&main), ["conflict", "overlap"]);
}

#[test]
fn a_pass_leaves_a_pair_journaled_since_it_read_to_the_newer_reading() {
    let (main, a, b) = two_runs("newer-reading");
    slow_merges(&main);
    let old = watching(&main);
    merging(&main, 1);
    // Both commit their `log.txt` too, and a second pass sees both paths.
    fs::remove_file(main.join(".git/hold")).unwrap_or_else(|e| panic!("{e}"));
    commit(&a, "a's log");
    commit(&b, "b's log");
    watch(&main, &[]);
    let newer = last_conflict(&main, "a", "b");
    assert_eq!(newer["paths"], json!(["log.txt", "other.txt"]), "{newer}");
    let count = events(&main).len();
    let_go(&main, vec![old]);
    assert_eq!(events(&main).len(), count, "{:#?}", events(&main));
}

#[test]
fn a_run_that_ends_during_the_merges_gets_no_event_after_its_end() {
    let (main, _, b) = two_runs("ended-meanwhile");
    slow_merges(&main);
    let pass = watching(&main);
    merging(&main, 1);
    ok(
        &b,
        &["journal", "finish", "0002", "abandoned", "--why", "test"],
    );
    let_go(&main, vec![pass]);
    assert_eq!(pair_kinds(&main), Vec::<String>::new());
}

/// A `finish` keeps the run's claims, so its branch still counts as live:
/// its start's end is what says the run ended.
#[test]
fn a_run_that_ends_during_the_merges_and_keeps_a_claim_gets_no_event_either() {
    let (main, _, b) = two_runs("ended-claiming");
    git(&b, &["add", "log.txt"]);
    ok(&b, &["claim", "--staged"]);
    slow_merges(&main);
    let pass = watching(&main);
    merging(&main, 1);
    ok(
        &b,
        &["journal", "finish", "0002", "abandoned", "--why", "test"],
    );
    let_go(&main, vec![pass]);
    assert_eq!(pair_kinds(&main), Vec::<String>::new());
}

#[test]
fn a_run_started_on_the_branch_during_the_merges_waits_for_the_next_pass() {
    let (main, _, b) = two_runs("restarted-meanwhile");
    slow_merges(&main);
    let pass = watching(&main);
    merging(&main, 1);
    ok(
        &b,
        &["journal", "finish", "0002", "abandoned", "--why", "test"],
    );
    ok(&b, &["journal", "start", "0003"]);
    let_go(&main, vec![pass]);
    assert_eq!(pair_kinds(&main), Vec::<String>::new());
    watch(&main, &[]);
    assert_eq!(pair_kinds(&main), ["conflict", "overlap"]);
}
