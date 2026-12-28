//! The memory a worker needs is learned from the checks a project runs
//! (ticket 0189): with real processes that hold a known amount, landed and
//! read back by the cap.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::Duration;

use serde_json::Value;

/// Set for `shuyi-crew`, so the fixture runs only when it runs it.
const FIXTURE: &str = "SHUYI_CREW_NEED_FIXTURE";

/// The MiB the check holds.
const HOLDS: usize = 300;

/// The project's check: it holds [`HOLDS`] MiB for a few seconds, then
/// fails when its worktree has a file `fail`.
#[test]
#[ignore = "a fixture command, run by `shuyi-crew`"]
fn fixture_holds_memory() {
    if std::env::var_os(FIXTURE).is_none() {
        return;
    }
    // Written, each byte: untouched pages aren't resident.
    let held = vec![1u8; HOLDS * 1024 * 1024];
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(std::hint::black_box(&held)[held.len() / 2], 1);
    println!("held");
    assert!(!Path::new("fail").exists(), "told to fail");
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

fn crew(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(args)
        .current_dir(dir)
        .env(FIXTURE, "1")
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).replace("\r\n", "\n")
}

/// A project's file whose one check is the fixture, with `session`.
fn ron(session: &str) -> String {
    let exe = std::env::current_exe().unwrap_or_else(|e| panic!("{e}"));
    let check = format!(
        "\"{}\" --ignored --exact fixture_holds_memory",
        exe.display()
    );
    format!(
        "(version: 1, commands: (items: \"exit 0\", footprint: \"x {{id}}\", \
         conflicts: \"x {{ids}}\", checks: [{check:?}]), land: (to: LocalMain), {session})\n"
    )
}

/// A repository on `main` with [`ron`], in a new folder `name`.
fn repo(name: &str) -> PathBuf {
    let under = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("need")
        .join(name);
    let _ = fs::remove_dir_all(&under);
    let dir = under.join("repo");
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    for (key, value) in [
        ("user.name", "test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
        ("core.autocrlf", "false"),
        ("core.hooksPath", "no-hooks"),
    ] {
        git(&dir, &["config", key, value]);
    }
    fs::write(dir.join("shuyi-crew.ron"), ron("")).unwrap_or_else(|e| panic!("{e}"));
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "start"]);
    dir
}

/// A worktree beside `main` on a new branch `item`, with a commit.
fn worktree(main: &Path, item: &str) -> PathBuf {
    let dir = main.with_file_name(item);
    let path = dir.to_string_lossy().into_owned();
    git(main, &["worktree", "add", "--quiet", "-b", item, &path]);
    fs::write(dir.join(item), item).unwrap_or_else(|e| panic!("{e}"));
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", item]);
    dir
}

fn land(dir: &Path, item: &str) -> Output {
    let charter = text(&crew(dir, &["charter"]).stdout);
    let ack = charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no read id: {charter}"));
    crew(dir, &["land", item, "--ack", ack])
}

/// `cap`'s line on the memory a session needs.
fn memory_line(dir: &Path) -> String {
    let out = text(&crew(dir, &["cap"]).stdout);
    out.lines()
        .find_map(|l| l.strip_prefix("memory:   "))
        .unwrap_or_else(|| panic!("no memory line: {out}"))
        .to_owned()
}

/// What `status` says of it, with an item ready: with none it reads no cap.
fn status_memory(dir: &Path) -> Value {
    let (file, footprint) = (dir.join("shuyi-crew.ron"), dir.join("footprint.json"));
    let was = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}"));
    let print = if cfg!(windows) {
        "type footprint.json & rem {id}"
    } else {
        "cat footprint.json # {id}"
    };
    let ready = was
        .replace("items: \"exit 0\"", "items: \"echo 9999\"")
        .replace("x {id}", print);
    assert_ne!(ready, was);
    let write = |path: &Path, text: &str| {
        fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
    };
    write(&footprint, r#"{"paths": [], "resources": []}"#);
    write(&file, &ready);
    let memory = cap_in(dir, &["status", "--json"])["memory"].clone();
    write(&file, &was);
    fs::remove_file(&footprint).unwrap_or_else(|e| panic!("{e}"));
    memory
}

/// The cap in the JSON answer of `args`.
fn cap_in(dir: &Path, args: &[&str]) -> Value {
    let out = crew(dir, args);
    let answer: Value =
        serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e} {out:?}"));
    assert!(answer["cap"].is_object(), "{answer}");
    answer["cap"].clone()
}

fn kept(main: &Path) -> PathBuf {
    main.join(".git/shuyi-crew/session-need.json")
}

#[test]
fn five_landings_teach_the_need_and_the_projects_own_number_still_wins() {
    let main = repo("landings");
    for n in 1..=5u32 {
        let line = memory_line(&main);
        assert!(
            line.starts_with(&format!("4096 MiB, the default; {} of the 5 runs", n - 1)),
            "{line}"
        );
        assert_eq!(status_memory(&main)["from"], "default");
        let item = format!("000{n}");
        let dir = worktree(&main, &item);
        let out = land(&dir, &item);
        assert!(out.status.success(), "{out:?}");
        assert!(text(&out.stdout).starts_with("landed"), "{out:?}");
    }
    let line = memory_line(&main);
    let mib: usize = line
        .strip_suffix(" MiB, learned from 5 runs here")
        .and_then(|n| n.parse().ok())
        .unwrap_or_else(|| panic!("{line}"));
    // The check's own, a quarter and at most a step, with room for the few
    // small programs beside it.
    assert!((HOLDS * 5 / 4..=1024).contains(&mib), "{line}");
    let status = status_memory(&main);
    assert_eq!(status["mib"], mib, "{status}");
    assert_eq!(
        (&status["from"], &status["runs"]),
        (&"learned".into(), &5.into())
    );
    // The studio's line says nothing of it, so the pane's answer doesn't.
    let pane = cap_in(&main, &["status", "--pane", "--json"]);
    assert_eq!(pane.get("memory"), None, "{pane}");

    // A project in a folder of this one has learned nothing.
    let inside = main.join("inside");
    fs::create_dir_all(&inside).unwrap_or_else(|e| panic!("{e}"));
    fs::write(inside.join("shuyi-crew.ron"), ron("")).unwrap_or_else(|e| panic!("{e}"));
    assert!(memory_line(&inside).starts_with("4096 MiB, the default; 0 of the 5"));

    // The project's own memory wins; other fields let the learned through.
    let file = main.join("shuyi-crew.ron");
    let set = |session: &str| {
        fs::write(&file, ron(session)).unwrap_or_else(|e| panic!("{e}"));
        memory_line(&main)
    };
    assert_eq!(
        set("session: Some((memory_mib: 777))"),
        format!("777 MiB, shuyi-crew.ron's; {mib} MiB learned from 5 runs here")
    );
    assert_eq!(status_memory(&main)["from"], "file");
    assert_eq!(set("session: Some((cores: 1))"), line);

    // Damaged, from another machine, or gone: the default, and no error.
    let good = fs::read_to_string(kept(&main)).unwrap_or_else(|e| panic!("{e}"));
    let mut other: Value = serde_json::from_str(&good).unwrap_or_else(|e| panic!("{e}"));
    other["machine"]["memory_mib"] = 1.into();
    for bad in [Some("{".to_owned()), Some(other.to_string()), None] {
        match &bad {
            Some(bad) => fs::write(kept(&main), bad),
            None => fs::remove_file(kept(&main)),
        }
        .unwrap_or_else(|e| panic!("{e}"));
        let out = crew(&main, &["cap"]);
        assert!(
            text(&out.stdout).contains("memory:   4096 MiB, the default; 0 of the 5 runs"),
            "{bad:?}: {out:?}"
        );
        assert_eq!(text(&out.stderr), "", "{bad:?}");
    }
}

#[test]
fn only_a_runs_passed_checks_count_and_a_folder_that_cant_be_written_changes_nothing() {
    let main = repo("checks");
    let dir = worktree(&main, "0001");
    let started = crew(&dir, &["journal", "start", "0001"]);
    assert!(started.status.success(), "{started:?}");

    fs::write(dir.join("fail"), "").unwrap_or_else(|e| panic!("{e}"));
    let failed = crew(&dir, &["checks"]);
    assert_eq!(failed.status.code(), Some(1), "{failed:?}");
    assert!(memory_line(&main).contains("; 0 of the 5 runs"));

    fs::remove_file(dir.join("fail")).unwrap_or_else(|e| panic!("{e}"));
    // A project in a folder of the worktree is not the run's.
    let inside = dir.join("inside");
    fs::create_dir_all(&inside).unwrap_or_else(|e| panic!("{e}"));
    fs::write(inside.join("shuyi-crew.ron"), ron("")).unwrap_or_else(|e| panic!("{e}"));
    let other = crew(&inside, &["checks"]);
    assert!(other.status.success(), "{other:?}");
    assert!(memory_line(&main).contains("; 0 of the 5 runs"));

    let passed = crew(&dir, &["checks"]);
    assert!(passed.status.success(), "{passed:?}");
    assert!(memory_line(&main).contains("; 1 of the 5 runs"));
    // The same run again is still one.
    let again = crew(&dir, &["checks"]);
    assert!(again.status.success(), "{again:?}");
    assert!(memory_line(&main).contains("; 1 of the 5 runs"));

    // A folder where the file goes: nothing can be kept, and the checks
    // say and return what they did.
    fs::remove_file(kept(&main)).unwrap_or_else(|e| panic!("{e}"));
    fs::create_dir_all(kept(&main).join("x")).unwrap_or_else(|e| panic!("{e}"));
    let unkept = crew(&dir, &["checks"]);
    assert_eq!(unkept.status.code(), passed.status.code());
    let last = |out: &Output| text(&out.stdout).lines().last().map(str::to_owned);
    assert_eq!(last(&unkept), last(&passed));
    // Its stderr names the file it is kept in, by the call.
    let lines = |out: &Output| text(&out.stderr).lines().count();
    assert_eq!(lines(&unkept), lines(&passed), "{unkept:?} {passed:?}");
    assert!(memory_line(&main).contains("; 0 of the 5 runs"));
}
