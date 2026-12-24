//! The hand-off (ticket 0115): an installed `shuyi-crew` in a project whose
//! `shuyi-crew.ron` names `crew` runs the checkout's own build. The build
//! here is `git`, so what runs shows which program answered: `shuyi-crew
//! status` handed to git prints git's own `status`.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, SystemTime};

/// A fresh folder for `name`, outside this repository's `shuyi-crew.ron`.
fn folder(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("shuyi-crew-handoff-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
    dir
}

/// Where `git` is: the first `git` on `PATH`.
fn git_path() -> PathBuf {
    let finder = if cfg!(windows) { "where" } else { "which" };
    let out = Command::new(finder)
        .arg("git")
        .output()
        .unwrap_or_else(|e| panic!("{finder}: {e}"));
    let text = String::from_utf8_lossy(&out.stdout);
    PathBuf::from(
        text.lines()
            .next()
            .unwrap_or_else(|| panic!("no git"))
            .trim(),
    )
}

/// A project at `dir` whose `crew` names `build` (from the root), made
/// from `sources`.
fn project(dir: &Path, build: &str, sources: &[&str]) {
    let sources = sources
        .iter()
        .map(|s| format!("\"{s}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: \"echo\",\n        footprint: \"echo {{id}}\",\n        \
         conflicts: \"echo {{ids}}\",\n        checks: [],\n    ),\n    crew: Some((\n        path: \"{}\",\n        \
         sources: [{sources}],\n        build: \"make the build\",\n    )),\n)\n",
        build.replace('\\', "/")
    );
    fs::write(dir.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
}

/// The installed `shuyi-crew` with `args`, in `dir`.
fn crew(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(args)
        .current_dir(dir)
        .env_remove("SHUYI_CREW_HANDED_OFF")
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn a_project_that_names_its_build_runs_it_from_any_folder_below_its_root() {
    let dir = folder("named");
    let git = git_path();
    project(&dir, &git.to_string_lossy(), &[]);
    fs::create_dir_all(dir.join("below")).unwrap_or_else(|e| panic!("{e}"));
    for cwd in [dir.clone(), dir.join("below")] {
        // git's `status` outside a repository: git answered, not Crew.
        let out = crew(&cwd, &["status"]);
        let said = text(&out.stderr) + &text(&out.stdout);
        assert!(said.contains("not a git repository"), "{said}");
        assert_eq!(out.status.code(), Some(128), "git's code is passed on");
    }
}

#[test]
fn the_version_and_studio_install_answer_for_the_installed_shuyi_crew() {
    let dir = folder("own");
    project(&dir, &git_path().to_string_lossy(), &[]);
    let out = crew(&dir, &["--version"]);
    assert_eq!(
        text(&out.stdout).trim(),
        format!("shuyi-crew {}", env!("CARGO_PKG_VERSION"))
    );
    let out = crew(&dir, &["studio", "install", "--harness", "claude-code"]);
    assert!(text(&out.stdout).contains("plugin install shuyi-studio"));
}

#[test]
fn a_missing_build_says_how_to_make_it_and_the_installed_one_answers() {
    let dir = folder("missing");
    project(&dir, "target/debug/no-such-build", &[]);
    let init = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(&dir)
        .status()
        .unwrap_or_else(|e| panic!("git: {e}"));
    assert!(init.success());
    let out = crew(&dir, &["status", "--pane", "--json"]);
    let err = text(&out.stderr);
    assert!(err.contains("own build isn't there"), "{err}");
    assert!(err.contains("`make the build`"), "{err}");
    // The installed one read the project itself: its pane's JSON.
    assert!(
        text(&out.stdout).contains("shuyi-crew/status-pane/v1"),
        "{out:?}"
    );
}

#[test]
fn a_source_newer_than_the_build_is_said_and_the_build_still_runs() {
    let dir = folder("stale");
    // The build: a file of our own, older than the source written after
    // it. What is said comes before it runs, so it needn't run; a copy of
    // a program keeps its read-only mode on macOS, and can't be dated.
    let build = dir.join(format!("build{}", std::env::consts::EXE_SUFFIX));
    fs::write(&build, "").unwrap_or_else(|e| panic!("{e}"));
    let old = SystemTime::now() - Duration::from_secs(3600);
    fs::File::options()
        .write(true)
        .open(&build)
        .and_then(|f| f.set_modified(old))
        .unwrap_or_else(|e| panic!("{e}"));
    fs::create_dir_all(dir.join("src")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join("src/lib.rs"), "").unwrap_or_else(|e| panic!("{e}"));
    project(&dir, "build", &["src"]);
    let out = crew(&dir, &["--git-dir=."]);
    let err = text(&out.stderr);
    assert!(err.contains("older than its sources"), "{err}");
    assert!(err.contains("`make the build`"), "{err}");
    // A fresh build: nothing said.
    fs::File::options()
        .write(true)
        .open(&build)
        .and_then(|f| f.set_modified(SystemTime::now() + Duration::from_secs(60)))
        .unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&dir, &["status"]);
    assert!(
        !text(&out.stderr).contains("older than its sources"),
        "{out:?}"
    );
}

// Hooks (ticket 0138): the input's folder picks the build, and no build's
// end blocks a call.

/// A project at `dir` whose build is a script: it leaves a file `ran`
/// beside itself, keeps its input in `received`, then runs `body`.
fn scripted(dir: &Path, body: &str) {
    let at = dir.to_string_lossy().replace('\\', "/");
    let script = dir.join("build.sh");
    fs::write(
        &script,
        format!("#!/bin/sh\n: > '{at}/ran'\ncat > '{at}/received'\n{body}\n"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("{e}"));
    }
    // Windows starts no script: a batch file has git's shell run it.
    let build = if cfg!(windows) {
        fs::write(
            dir.join("build.cmd"),
            format!("@git -c \"alias.fake=!sh '{at}/build.sh'\" fake %*\r\n"),
        )
        .unwrap_or_else(|e| panic!("{e}"));
        "build.cmd"
    } else {
        "build.sh"
    };
    project(dir, build, &["src"]);
}

/// A Claude Code `PreToolUse` hook started in `dir`, `input` on its
/// standard input.
fn hook_in(dir: &Path, input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["hook", "claude-code", "PreToolUse"])
        .current_dir(dir)
        .env_remove("SHUYI_CREW_HANDED_OFF")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    let mut stdin = child.stdin.take().unwrap_or_else(|| panic!("no stdin"));
    stdin.write_all(input).unwrap_or_else(|e| panic!("{e}"));
    drop(stdin);
    child.wait_with_output().unwrap_or_else(|e| panic!("{e}"))
}

/// The input of a tool call in `cwd`.
fn call_in(cwd: &Path) -> Vec<u8> {
    serde_json::json!({"cwd": cwd.to_string_lossy(), "tool_name": "Read", "tool_input": {}})
        .to_string()
        .into_bytes()
}

/// Two checkouts, each build answering with its own name.
fn two_checkouts(name: &str) -> (PathBuf, PathBuf) {
    let dir = folder(name);
    let (first, second) = (dir.join("first"), dir.join("second"));
    for (at, name) in [(&first, "first"), (&second, "second")] {
        fs::create_dir_all(at.join("below")).unwrap_or_else(|e| panic!("{e}"));
        scripted(at, &format!("echo '{{\"build\":\"{name}\"}}'"));
    }
    (first, second)
}

#[test]
fn a_hook_runs_the_build_of_the_checkout_its_input_names_on_the_same_input() {
    let (first, second) = two_checkouts("hook-cwd");
    let input = call_in(&second.join("below"));
    let out = hook_in(&first, &input);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(
        text(&out.stdout).trim(),
        "{\"build\":\"second\"}",
        "{out:?}"
    );
    assert_eq!(text(&out.stderr), "");
    assert!(
        !first.join("ran").exists(),
        "the process's folder's build ran"
    );
    let received = fs::read(second.join("received")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(received, input);
}

/// A hook on `input`, which names no folder, goes by the process's.
fn goes_by_the_process(name: &str, input: &[u8]) {
    let (first, second) = two_checkouts(name);
    let out = hook_in(&first, input);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(text(&out.stdout).trim(), "{\"build\":\"first\"}", "{out:?}");
    assert!(!second.join("ran").exists());
    let received = fs::read(first.join("received")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(received, input);
}

#[test]
fn a_hook_with_no_input_goes_by_the_processs_folder() {
    goes_by_the_process("hook-empty", b"");
}

#[test]
fn a_hook_whose_input_isnt_json_goes_by_the_processs_folder() {
    goes_by_the_process("hook-not-json", b"not json");
}

#[test]
fn a_hook_whose_input_names_no_folder_goes_by_the_processs_folder() {
    goes_by_the_process("hook-no-folder", b"{\"tool_name\":\"Read\"}");
}

/// A hook in `dir`, whose build fails, exits 0, prints nothing, and names
/// the build and the command that rebuilds it; what it said.
fn fails_open(dir: &Path) -> String {
    let out = hook_in(dir, &call_in(dir));
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(text(&out.stdout), "", "{out:?}");
    let err = text(&out.stderr);
    let own = err
        .lines()
        .filter(|l| l.starts_with("shuyi-crew: "))
        .collect::<Vec<_>>();
    assert_eq!(own.len(), 1, "one line: {err}");
    assert!(own[0].contains("build."), "the build: {err}");
    assert!(own[0].contains("`make the build`"), "{err}");
    own[0].to_owned()
}

#[test]
fn a_hooks_build_that_exits_2_blocks_nothing() {
    let dir = folder("hook-exit-2");
    scripted(&dir, "echo 'usage: ...'; exit 2");
    let said = fails_open(&dir);
    assert!(said.contains('2'), "{said}");
}

#[test]
fn a_hooks_build_that_panics_blocks_nothing() {
    let dir = folder("hook-exit-101");
    scripted(&dir, "exit 101");
    let said = fails_open(&dir);
    assert!(said.contains("101"), "{said}");
}

#[test]
fn a_hooks_build_that_doesnt_start_blocks_nothing() {
    let dir = folder("hook-no-start");
    // A file that is no program.
    let build = format!("build.{}", if cfg!(windows) { "exe" } else { "bin" });
    fs::write(dir.join(&build), "").unwrap_or_else(|e| panic!("{e}"));
    project(&dir, &build, &[]);
    let said = fails_open(&dir);
    assert!(said.contains("didn't run"), "{said}");
}

#[test]
fn a_hooks_build_that_dies_in_its_answer_prints_none_of_it() {
    let dir = folder("hook-half");
    scripted(&dir, "printf '{\"hookSpecificOutput\":{'; exit 3");
    fails_open(&dir);
    // Nor when it says all went well.
    let dir = folder("hook-half-ok");
    scripted(&dir, "printf '{\"hookSpecificOutput\":{'");
    fails_open(&dir);
}

#[test]
fn another_calls_exit_code_is_passed_on() {
    let dir = folder("status-exit-2");
    scripted(&dir, "exit 2");
    let out = crew(&dir, &["status"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
}

#[test]
fn a_stale_build_answers_no_hook_and_still_runs_another_call() {
    let dir = folder("hook-stale");
    scripted(&dir, "exit 0");
    fs::create_dir_all(dir.join("src")).unwrap_or_else(|e| panic!("{e}"));
    let source = fs::File::create(dir.join("src/lib.rs")).unwrap_or_else(|e| panic!("{e}"));
    source
        .set_modified(SystemTime::now() + Duration::from_secs(60))
        .unwrap_or_else(|e| panic!("{e}"));
    let said = fails_open(&dir);
    assert!(said.contains("older than its sources"), "{said}");
    assert!(!dir.join("ran").exists(), "the stale build ran");

    let out = crew(&dir, &["status"]);
    assert!(
        text(&out.stderr).contains("the older build runs"),
        "{out:?}"
    );
    assert!(dir.join("ran").exists(), "the stale build didn't run");
}

#[test]
fn each_call_the_mod_makes_names_its_folder() {
    let hooks = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../studio/hooks");
    let mut calls = 0;
    for entry in fs::read_dir(&hooks).unwrap_or_else(|e| panic!("{e}")) {
        let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
        if path.extension().is_none_or(|e| e != "ts" && e != "tsx") {
            continue;
        }
        let source = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
        for call in source.split("$.process.run(").skip(1) {
            calls += 1;
            // Its options are the first `{...}` of the call.
            let options = call
                .split_once('{')
                .and_then(|(_, rest)| rest.split_once('}'))
                .map_or("", |(options, _)| options);
            assert!(
                options.contains("cwd"),
                "{}: a process started without its folder: {}",
                path.display(),
                call.lines().next().unwrap_or_default()
            );
        }
    }
    assert!(calls > 3, "only {calls} calls found");
}
