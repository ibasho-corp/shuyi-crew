//! `shuyi-crew gates` (ticket 0275) in scratch repositories, whose checks
//! are small commands that both platforms' shells know.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// Two fast checks around one for a push, then three that go by what changed.
const LIST: &str = r#"
    groups: Some("echo code"),
    list: [
        (name: "fmt", run: ["echo ran-fmt"], fast: true, job: Some("lint")),
        (name: "guard", run: ["echo ran-guard"], fast: true, on: Push),
        (name: "size", run: ["echo ran-size"], fast: true),
        (name: "tests", run: ["echo ran-tests", "echo ran-doctests"], when: Paths(["src/**"]), job: Some("test")),
        (name: "lint", run: ["echo ran-lint"], when: Groups(["code"])),
        (name: "sound", ci_only: Some("needs a sound device"), job: Some("sound")),
    ],
"#;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).unwrap_or_else(|e| panic!("{e}"));
    }
    fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
}

fn commit(dir: &Path) {
    git(dir, &["add", "--all"]);
    git(dir, &["commit", "--quiet", "-m", "work"]);
}

/// A project whose `shuyi-crew.ron` has `section`, on the branch `work` at
/// its `origin/main`, with a document and a source file.
fn project(name: &str, section: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("gates")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    for (key, value) in [
        ("user.name", "test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.autocrlf", "false"),
    ] {
        git(&dir, &["config", key, value]);
    }
    let ron = format!(
        "(version: 1, commands: (items: \"x\", footprint: \"x {{id}}\", conflicts: \"x {{ids}}\", \
         checks: [\"echo a-check\"]),{section})\n"
    );
    write(&dir, "shuyi-crew.ron", &ron);
    write(&dir, "docs/a.md", "a\n");
    write(&dir, "src/a.rs", "a\n");
    commit(&dir);
    git(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    git(&dir, &["switch", "--quiet", "-c", "work"]);
    dir
}

fn with(name: &str, gates: &str) -> PathBuf {
    project(name, &format!("gates: Some(({gates})),"))
}

/// `shuyi-crew <args>`, outside any share this test was given.
fn crew(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
    command
        .args(args)
        .current_dir(dir)
        .env_remove("SHUYI_CREW_JOBS")
        .env_remove("SHUYI_CREW_JUDGED_BY");
    command
}

fn output(command: &mut Command) -> Output {
    command
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

/// What one run did.
struct Ran {
    code: Option<i32>,
    /// Its table and what follows.
    said: String,
    /// What its checks printed.
    shown: String,
}

fn ran(mut command: Command) -> Ran {
    let out = output(&mut command);
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).replace("\r\n", "\n");
    Ran {
        code: out.status.code(),
        said: text(&out.stdout),
        shown: text(&out.stderr),
    }
}

fn gates(dir: &Path, args: &[&str]) -> Ran {
    ran(crew(dir, &[&["gates"], args].concat()))
}

impl Ran {
    /// The steps that ran, in order.
    fn steps(&self) -> Vec<&str> {
        self.shown
            .lines()
            .filter_map(|line| line.trim().strip_prefix("ran-"))
            .collect()
    }

    #[track_caller]
    fn says(&self, line: &str) {
        let has = self.said.lines().any(|l| l == line);
        assert!(has, "{line:?} isn't in:\n{}\n{}", self.said, self.shown);
    }
}

#[test]
fn it_stops_at_the_first_failure_and_names_what_is_left() {
    let dir = with(
        "stops",
        r#"list: [
            (name: "one", run: ["echo ran-one"]),
            (name: "two", run: ["echo ran-two", "exit 7", "echo ran-never"], hint: Some("mend two")),
            (name: "three", run: ["echo ran-three"]),
            (name: "four", run: ["echo ran-four"], job: Some("f")),
        ]"#,
    );
    let ran = gates(&dir, &[]);
    assert_eq!(ran.code, Some(1), "{}", ran.said);
    assert_eq!(ran.steps(), ["one", "two"]);
    ran.says("| one | passed |  |");
    ran.says("| two | **failed** |  |");
    ran.says("| three | not run |  |");
    ran.says("| four | not run | f |");
    ran.says("`two` failed: `exit 7` exited with 7");
    ran.says("What to do: mend two");
    ran.says("Not run: `three`, `four`");
    assert!(!ran.said.contains("ran-"), "{}", ran.said);
}

#[test]
fn a_document_alone_skips_the_checks_it_cant_affect_and_says_why() {
    // No group is printed for a document.
    let none = LIST.replace("echo code", "git --version >&2");
    let dir = with("document", &none);
    write(&dir, "docs/a.md", "b\n");
    for committed in [false, true] {
        if committed {
            commit(&dir);
        }
        let ran = gates(&dir, &[]);
        assert_eq!(ran.code, Some(0), "{}", ran.said);
        assert_eq!(ran.steps(), ["fmt", "size"]);
        ran.says("| fmt | passed | lint |");
        ran.says("| guard | skipped: only for a push |  |");
        ran.says("| tests | skipped: no change in `src/**` | test |");
        ran.says("| lint | skipped: no change in the groups `code` |  |");
        ran.says("| sound | only in CI: needs a sound device | sound |");
    }
    // A new file git doesn't track yet is a change too.
    write(&dir, "src/new.rs", "new\n");
    assert_eq!(
        gates(&dir, &[]).steps(),
        ["fmt", "size", "tests", "doctests"]
    );
}

#[test]
fn what_a_branch_changed_counts_though_the_worktree_undoes_it_or_moves_it() {
    let dir = with("undone", LIST);
    write(&dir, "src/a.rs", "b\n");
    commit(&dir);
    write(&dir, "src/a.rs", "a\n");
    assert!(gates(&dir, &[]).steps().contains(&"tests"));
    let dir = with("moved", LIST);
    git(&dir, &["mv", "src/a.rs", "docs/a.rs"]);
    commit(&dir);
    assert!(gates(&dir, &[]).steps().contains(&"tests"));
}

/// A project that is a folder of its repository has its paths from that
/// folder, and a submodule's new commit is a change whatever git is told.
#[test]
fn a_projects_own_folder_and_a_submodule_are_told_by_their_paths() {
    let list = LIST.replace("src/**", "src/**\", \"vendor/**");
    let dir = with("repository", &list);
    let inner = dir.join("inner");
    fs::create_dir_all(&inner).unwrap_or_else(|e| panic!("{e}"));
    fs::copy(dir.join("shuyi-crew.ron"), inner.join("shuyi-crew.ron"))
        .unwrap_or_else(|e| panic!("{e}"));
    git(&dir, &["config", "diff.ignoreSubmodules", "all"]);
    commit(&dir);
    git(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    assert_eq!(gates(&inner, &[]).steps(), ["fmt", "size"]);
    write(&dir, "inner/src/a.rs", "a\n");
    assert!(gates(&inner, &[]).steps().contains(&"tests"));
    commit(&dir);
    assert!(gates(&inner, &[]).steps().contains(&"tests"));

    git(&dir, &["update-ref", "refs/remotes/origin/main", "HEAD"]);
    let head = git(&dir, &["rev-parse", "HEAD"]);
    let entry = format!("160000,{head},vendor/module");
    git(&dir, &["update-index", "--add", "--cacheinfo", &entry]);
    git(&dir, &["commit", "--quiet", "-m", "a submodule"]);
    assert!(gates(&dir, &[]).steps().contains(&"tests"));
}

#[test]
fn in_doubt_nothing_is_skipped_and_the_output_says_why() {
    let every = ["fmt", "size", "tests", "doctests", "lint"];
    for (name, command, why) in [
        ("fails", "exit 3", "exited with 3"),
        // It prints the paths it was given, which are no groups.
        ("unknown", "sort", "`docs/a.md`, which no check knows"),
    ] {
        let dir = with(name, &LIST.replace("echo code", command));
        write(&dir, "docs/a.md", "b\n");
        let ran = gates(&dir, &[]);
        assert_eq!((ran.code, ran.steps()), (Some(0), every.to_vec()), "{name}");
        let first = ran.said.lines().next().unwrap_or_default();
        assert!(
            first.starts_with("No check is skipped for what changed"),
            "{first}"
        );
        assert!(first.contains(why), "{first}");
    }
    let dir = with("no-base", LIST);
    let ran = gates(&dir, &["--base", "nowhere"]);
    assert_eq!((ran.code, ran.steps()), (Some(0), every.to_vec()));
    assert!(ran.said.contains("nowhere"), "{}", ran.said);
    // Its own base is there.
    assert_eq!(gates(&dir, &["--base", "main"]).steps(), ["fmt", "size"]);
}

#[test]
fn each_way_to_ask_runs_what_it_says() {
    let dir = with("asked", LIST);
    write(&dir, "docs/a.md", "b\n");
    for (args, steps) in [
        (&["--fast"][..], &["fmt", "size"][..]),
        (&["--fast", "--push"], &["fmt", "guard", "size"]),
        (&["--push"], &["fmt", "guard", "size", "lint"]),
        (&["--all"], &["fmt", "size", "tests", "doctests", "lint"]),
        (&["tests"], &["tests", "doctests"]),
        (&["guard", "fmt"], &["fmt", "guard"]),
        (&["sound"], &[]),
        (&["--list"], &[]),
    ] {
        let ran = gates(&dir, args);
        assert_eq!(
            (ran.code, ran.steps()),
            (Some(0), steps.to_vec()),
            "{args:?}"
        );
    }
    let listed = gates(&dir, &["--list"]);
    assert_eq!(listed.shown, "");
    listed.says("| guard | `echo ran-guard` | every change | fast, push |  |");
    listed.says("| lint | `echo ran-lint` | the groups `code` |  |  |");
    listed.says("| sound | only in CI: needs a sound device | every change |  | sound |");
    let named = gates(&dir, &["test"]);
    assert_eq!((named.code, named.said.as_str()), (Some(1), ""));
    assert!(named.shown.contains("no check is called `test`"));
}

#[test]
fn a_step_has_its_folder_and_its_variables() {
    let show = if cfg!(windows) {
        "echo ran-%SHUYI_GATES_TEST%&& type a.rs"
    } else {
        "echo ran-$SHUYI_GATES_TEST && cat a.rs"
    };
    let list = format!(
        r#"list: [(name: "a", run: ["{show}"], dir: Some("src"), env: {{"SHUYI_GATES_TEST": "set"}})]"#
    );
    let ran = gates(&with("folder", &list), &[]);
    assert_eq!(
        (ran.code, ran.steps()),
        (Some(0), vec!["set"]),
        "{}",
        ran.shown
    );
}

/// The mark of a call that was handed off is no command's: a `shuyi-crew` a
/// project's line calls goes to the checkout's own build again.
#[test]
fn what_a_line_calls_may_be_handed_off_again() {
    const MARK: &str = "SHUYI_CREW_HANDED_OFF";
    let (show, unset) = if cfg!(windows) {
        (format!("echo ran-%{MARK}%"), format!("%{MARK}%"))
    } else {
        (format!("echo ran-${MARK}"), String::new())
    };
    let list = format!(r#"list: [(name: "a", run: ["{show}"])]"#);
    let dir = with("handed", &list);
    let ron = fs::read_to_string(dir.join("shuyi-crew.ron")).unwrap_or_else(|e| panic!("{e}"));
    write(&dir, "shuyi-crew.ron", &ron.replace("echo a-check", &show));
    let marked = |args: &[&str]| {
        let mut command = crew(&dir, args);
        command.env(MARK, "1");
        ran(command)
    };
    assert_eq!(marked(&["gates"]).steps(), [unset.as_str()]);
    marked(&["checks"]).says(&format!("ran-{unset}"));
}

/// The cores a `gates` was given, by the `shuyi-crew` it runs inside, are its
/// steps': it counts the runs at work no second time.
#[test]
fn inside_a_share_it_takes_no_other() {
    let dir = with("share", r#"list: [(name: "a", run: ["echo ran-{jobs}"])]"#);
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let own = gates(&dir, &[]);
    assert_eq!(own.steps(), [cores.to_string()]);
    let mut given = crew(&dir, &["gates"]);
    given.env("SHUYI_CREW_JOBS", "1");
    assert_eq!(ran(given).steps(), ["1"]);
    // `run` gives one, as every command that gets a share does.
    let program = env!("CARGO_BIN_EXE_shuyi-crew");
    let (shell, flag, var) = if cfg!(windows) {
        ("cmd", "/C", "echo %SHUYI_CREW_JOBS%")
    } else {
        ("sh", "-c", "echo $SHUYI_CREW_JOBS")
    };
    let gave = ran(crew(&dir, &["run", "--", shell, flag, var]));
    assert_eq!(gave.said.trim(), cores.to_string());
    let inside = ran(crew(&dir, &["run", "--", program, "gates"]));
    assert_eq!(inside.steps(), [cores.to_string()]);
}

/// Inside a share its steps have that one's priority, lowered no further.
#[cfg(not(windows))]
#[test]
fn inside_a_share_its_priority_is_lowered_once() {
    let step = "echo ran-$(ps -o nice= -p $$ | tr -d ' ')";
    let list = format!(r##"list: [(name: "a", run: [r#"{step}"#])]"##);
    let dir = with("priority", &list);
    let program = env!("CARGO_BIN_EXE_shuyi-crew");
    let own = gates(&dir, &[]);
    let inside = ran(crew(&dir, &["run", "--", program, "gates"]));
    assert_eq!(inside.steps(), own.steps());
}

#[test]
fn without_the_section_it_says_so_and_checks_answers_as_before() {
    let dir = project("none", "");
    let none = gates(&dir, &["--fast"]);
    assert_eq!((none.code, none.said.as_str()), (Some(0), ""));
    assert_eq!(none.shown.lines().count(), 1, "{}", none.shown);
    assert!(none.shown.contains("no `gates` section"), "{}", none.shown);
    for dir in [dir, with("checks", LIST)] {
        let checks = ran(crew(&dir, &["checks"]));
        assert_eq!(checks.code, Some(0), "{}", checks.shown);
        assert_eq!(checks.said, "a-check\npass  echo a-check\n");
    }
}

/// The lines of `docs/gates.md`'s hook, in a clone's `pre-push`, pushed from
/// a linked worktree, where git gives a hook its own variables.
#[test]
fn the_hook_of_the_docs_holds_a_push_and_lets_it_through_without_the_program() {
    let docs = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/gates.md");
    let docs = fs::read_to_string(&docs).unwrap_or_else(|e| panic!("{e}"));
    let docs = docs.replace("\r\n", "\n");
    let hook = docs
        .split_once("```sh\n#!/bin/sh\n")
        .and_then(|(_, rest)| rest.split_once("```"))
        .map_or_else(|| panic!("no hook in docs/gates.md"), |(hook, _)| hook);
    assert_eq!(hook.lines().count(), 2, "{hook}");

    let list = r#"list: [
        (name: "elsewhere", run: ["git init --quiet made", "git -C made rev-parse --verify --quiet HEAD && exit 1 || exit 0"], fast: true),
        (name: "push", run: ["exit 1"], fast: true, on: Push),
    ]"#;
    let dir = with("hook", list);
    let origin = dir.with_file_name("hook-origin.git");
    let linked = dir.with_file_name("hook-linked");
    for left in [&origin, &linked] {
        let _ = fs::remove_dir_all(left);
    }
    fs::create_dir_all(&origin).unwrap_or_else(|e| panic!("{e}"));
    git(&origin, &["init", "--quiet", "--bare"]);
    git(
        &dir,
        &["remote", "add", "origin", &origin.to_string_lossy()],
    );
    git(
        &dir,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "other",
            &linked.to_string_lossy(),
        ],
    );
    let path = dir.join(".git/hooks/pre-push");
    write(&dir, ".git/hooks/pre-push", &format!("#!/bin/sh\n{hook}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        let mode = fs::Permissions::from_mode(0o755);
        fs::set_permissions(&path, mode).unwrap_or_else(|e| panic!("{e}"));
    }
    let push = |program: &str| {
        // The hook finds the program this test built, or none.
        let text = format!("#!/bin/sh\n{hook}").replace("shuyi-crew", &format!("'{program}'"));
        fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
        let mut push = Command::new("git");
        push.args(["push", "--quiet", "origin", "other"])
            .current_dir(&linked)
            .env_remove("SHUYI_CREW_JOBS")
            .env_remove("SHUYI_CREW_JUDGED_BY");
        output(&mut push)
    };
    let built = env!("CARGO_BIN_EXE_shuyi-crew").replace('\\', "/");
    let held = push(&built);
    let said =
        String::from_utf8_lossy(&held.stderr).into_owned() + &String::from_utf8_lossy(&held.stdout);
    assert!(!held.status.success(), "{said}");
    assert!(said.contains("| elsewhere | passed |"), "{said}");
    assert!(said.contains("`push` failed"), "{said}");
    let through = push("shuyi-crew-that-is-not-installed");
    assert!(through.status.success(), "{through:?}");
}
