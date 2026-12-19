//! The hand-off (ticket 0115): an installed `shuyi-crew` in a project whose
//! `shuyi-crew.ron` names `crew` runs the checkout's own build. The build
//! here is `git`, so what runs shows which program answered: `shuyi-crew
//! status` handed to git prints git's own `status`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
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
