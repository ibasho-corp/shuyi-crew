//! A game's work items and decisions against real git (ticket 3709):
//! `shuyi-crew new`, `list`, `ready` and `check` in a temporary
//! repository with no remote, whose ids are reserved as local refs; and
//! `init game`, whose file plans them (ticket 0111), and the Claude Code
//! settings it and `init studio` write (ticket 0116).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A game's `shuyi-crew.ron`: its items are its own `work/` folder, read
/// by this build's `shuyi-crew ready`.
fn ron() -> String {
    let exe = env!("CARGO_BIN_EXE_shuyi-crew").replace('\\', "/");
    format!(
        r#"(
    version: 1,
    commands: (
        items: "\"{exe}\" ready",
        items_none: Some("No work item is ready."),
        footprint: "echo {{id}}",
        conflicts: "echo {{ids}}",
        checks: [],
    ),
)
"#
    )
}

/// A test's scratch folder, removed when the test ends.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn scratch(name: &str) -> Scratch {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("game-{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    Scratch(dir)
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn crew(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

/// A game on `main`, its `shuyi-crew.ron` committed, no remote.
fn game(name: &str) -> Scratch {
    let dir = scratch(name);
    git(&dir.0, &["init", "--quiet", "--initial-branch=main"]);
    git(&dir.0, &["config", "user.name", "Test"]);
    git(&dir.0, &["config", "user.email", "test@example.com"]);
    git(&dir.0, &["config", "core.autocrlf", "false"]);
    fs::write(dir.0.join("shuyi-crew.ron"), ron()).unwrap_or_else(|e| panic!("{e}"));
    git(&dir.0, &["add", "--all"]);
    git(&dir.0, &["commit", "--quiet", "-m", "start"]);
    dir
}

fn new_entry(dir: &Path, args: &[&str]) -> String {
    let out = crew(dir, args);
    assert!(out.status.success(), "{args:?}: {out:?}");
    stdout(&out).trim().to_owned()
}

/// Sets `blocked_by` of the item at `path`.
fn block(dir: &Path, path: &str, on: &str) {
    let file = dir.join(path);
    let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}"));
    let text = text.replacen("blocked_by: []", &format!("blocked_by: [\"{on}\"]"), 1);
    fs::write(&file, text).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn new_entries_are_reserved_and_pass_the_check_and_a_cycle_fails_it_naming_both() {
    let dir = game("cycle");
    let dir = &dir.0;
    assert_eq!(
        new_entry(dir, &["new", "work", "The player jumps"]),
        "work/W-0001.md"
    );
    assert_eq!(
        new_entry(dir, &["new", "work", "The player falls"]),
        "work/W-0002.md"
    );
    assert_eq!(
        new_entry(
            dir,
            &[
                "new",
                "decision",
                "Jumps hang 0.25 s",
                "--by",
                "Nick",
                "--words",
                "floatier"
            ]
        ),
        "decisions/D-0001.ron"
    );
    // Each id is reserved, as a local ref: the game has no remote.
    let refs = git(
        dir,
        &[
            "for-each-ref",
            "--format=%(refname)",
            "refs/shuyi-crew/ids/",
        ],
    );
    let refs: Vec<&str> = refs.lines().collect();
    assert_eq!(
        refs,
        [
            "refs/shuyi-crew/ids/decision/0001",
            "refs/shuyi-crew/ids/work/0001",
            "refs/shuyi-crew/ids/work/0002",
        ]
    );

    let check = crew(dir, &["check"]);
    assert!(check.status.success(), "{check:?}");
    assert!(stdout(&check).contains("check: passes"), "{check:?}");
    assert_eq!(
        stdout(&crew(dir, &["ready"])),
        "W-0001  The player jumps\nW-0002  The player falls\n"
    );
    let list = stdout(&crew(dir, &["list"]));
    assert!(list.contains("W-0001  open"), "{list}");
    assert!(
        list.contains("D-0001  standing         Jumps hang 0.25 s"),
        "{list}"
    );

    // The game's `items` command is `ready`.
    let items = crew(dir, &["items"]);
    assert!(items.status.success(), "{items:?}");
    assert!(stdout(&items).starts_with("W-0001"), "{items:?}");

    block(dir, "work/W-0001.md", "W-0002");
    block(dir, "work/W-0002.md", "W-0001");
    let check = crew(dir, &["check"]);
    assert_eq!(check.status.code(), Some(1), "{check:?}");
    let said = stdout(&check);
    assert!(said.contains("cycle  in a cycle: W-0001 W-0002"), "{said}");
    assert_eq!(stdout(&crew(dir, &["ready"])), "No work item is ready.\n");
}

#[test]
fn a_committed_entry_is_never_given_again_and_its_reservation_is_pruned() {
    let dir = game("taken");
    let dir = &dir.0;
    assert_eq!(new_entry(dir, &["new", "work", "A"]), "work/W-0001.md");
    git(dir, &["add", "--all"]);
    git(dir, &["commit", "--quiet", "-m", "W-0001"]);
    // On main, its reservation is let go by the next reserving run.
    assert_eq!(new_entry(dir, &["new", "work", "B"]), "work/W-0002.md");
    let refs = || {
        git(
            dir,
            &[
                "for-each-ref",
                "--format=%(refname)",
                "refs/shuyi-crew/ids/work/",
            ],
        )
    };
    assert_eq!(refs(), "refs/shuyi-crew/ids/work/0002");
    // Gone from main, it is still in main's history: never given again.
    git(dir, &["rm", "--quiet", "work/W-0001.md"]);
    git(dir, &["commit", "--quiet", "-m", "drop W-0001"]);
    fs::remove_file(dir.join("work/W-0002.md")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(new_entry(dir, &["new", "work", "C"]), "work/W-0003.md");
    assert_eq!(
        refs(),
        "refs/shuyi-crew/ids/work/0002\nrefs/shuyi-crew/ids/work/0003"
    );
}

#[test]
fn a_superseded_decision_still_standing_fails_the_check() {
    let dir = game("superseded");
    let dir = &dir.0;
    for rule in ["old", "new"] {
        new_entry(
            dir,
            &["new", "decision", rule, "--by", "Nick", "--words", rule],
        );
    }
    let file = dir.join("decisions/D-0002.ron");
    let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}"));
    let text = text.replacen("supersedes: []", "supersedes: [\"D-0001\"]", 1);
    assert!(text.contains("\"D-0001\""), "{text}");
    fs::write(&file, text).unwrap_or_else(|e| panic!("{e}"));
    let check = crew(dir, &["check"]);
    assert_eq!(check.status.code(), Some(1), "{check:?}");
    assert!(
        stdout(&check).contains("superseded-standing  D-0001 is superseded by D-0002"),
        "{check:?}"
    );
}

/// `shuyi-crew` run in `dir` with this build first on `PATH`, as a game
/// whose `shuyi-crew.ron` `init game` wrote runs it.
fn crew_on_path(dir: &Path, args: &[&str]) -> Output {
    let exe = PathBuf::from(env!("CARGO_BIN_EXE_shuyi-crew"));
    let bin = exe.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let path = std::env::var_os("PATH").unwrap_or_default();
    let paths = std::iter::once(bin).chain(std::env::split_paths(&path));
    let path = std::env::join_paths(paths).unwrap_or_else(|e| panic!("{e}"));
    Command::new(&exe)
        .args(args)
        .current_dir(dir)
        .env("PATH", path)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

/// A git repository on `main` with one commit and no `shuyi-crew.ron`.
fn bare_game(name: &str) -> Scratch {
    let dir = scratch(name);
    git(&dir.0, &["init", "--quiet", "--initial-branch=main"]);
    git(&dir.0, &["config", "user.name", "Test"]);
    git(&dir.0, &["config", "user.email", "test@example.com"]);
    git(&dir.0, &["config", "core.autocrlf", "false"]);
    fs::write(dir.0.join("README.md"), "a game\n").unwrap_or_else(|e| panic!("{e}"));
    git(&dir.0, &["add", "--all"]);
    git(&dir.0, &["commit", "--quiet", "-m", "start"]);
    dir
}

/// Sets `touches` of the item at `path`.
fn touch(dir: &Path, path: &str, touches: &str) {
    let file = dir.join(path);
    let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}"));
    let text = text.replacen("touches: []", &format!("touches: {touches}"), 1);
    assert!(text.contains(touches), "{text}");
    fs::write(&file, text).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn init_game_writes_a_file_whose_plan_holds_two_items_that_touch_one_file_apart() {
    let dir = bare_game("init");
    let dir = &dir.0;
    // With no shuyi-crew.ron, a game command does nothing.
    let none = crew(dir, &["ready"]);
    assert!(none.status.success(), "{none:?}");
    assert!(stdout(&none).is_empty(), "{none:?}");

    let init = crew(dir, &["init", "game"]);
    assert!(init.status.success(), "{init:?}");
    assert_eq!(
        stdout(&init),
        format!(
            "shuyi-crew.ron\nwork/\ndecisions/\n.claude/settings.json\n\
             name this game's build and tests in `checks`\n{COMMIT}\n"
        )
    );
    offers_studio(dir);
    assert!(dir.join("work").is_dir() && dir.join("decisions").is_dir());
    // A session needs 1 core and 1 MiB, as in `tests/plan.rs`, so the cap
    // is the two agents asked on any machine of two cores (a macOS runner
    // fits one session at the default need).
    let ron = dir.join("shuyi-crew.ron");
    let text = fs::read_to_string(&ron).unwrap_or_else(|e| panic!("{e}"));
    let (head, _) = text.rsplit_once(')').unwrap_or_else(|| panic!("{text}"));
    let text = format!("{head}    session: Some((cores: 1, memory_mib: 1, disk_mib: 1)),\n)\n");
    fs::write(&ron, text).unwrap_or_else(|e| panic!("{e}"));
    git(dir, &["add", "--all"]);
    git(dir, &["commit", "--quiet", "-m", "init game"]);

    assert_eq!(
        new_entry(dir, &["new", "work", "The player jumps"]),
        "work/W-0001.md"
    );
    assert_eq!(
        new_entry(dir, &["new", "work", "Springs"]),
        "work/W-0002.md"
    );
    touch(dir, "work/W-0001.md", r#"["src/player/**"]"#);
    touch(
        dir,
        "work/W-0002.md",
        r#"["src/player/jump.rs", "assets/spring/"]"#,
    );

    let footprint = crew_on_path(dir, &["footprint", "W-0002"]);
    assert!(footprint.status.success(), "{footprint:?}");
    let said = stdout(&footprint);
    for path in ["work/W-0002.md", "src/player/jump.rs", "assets/spring/"] {
        assert!(said.contains(&format!("\"path\": \"{path}\"")), "{said}");
    }
    let conflicts = crew_on_path(dir, &["conflicts", "W-0001", "W-0002"]);
    assert!(conflicts.status.success(), "{conflicts:?}");
    assert!(
        stdout(&conflicts).contains("\"together\": false"),
        "{conflicts:?}"
    );

    let plan = crew_on_path(dir, &["plan", "--agents", "2"]);
    assert!(plan.status.success(), "{plan:?}");
    let said = stdout(&plan);
    assert!(said.starts_with("run          W-0001\n"), "{said}");
    assert!(
        said.contains(
            "held         W-0002 waits: apart from W-0001: 1000‰ (W-0001 touches src/player/**, \
             W-0002 touches src/player/jump.rs)"
        ),
        "{said}"
    );

    // Apart once they touch nothing in common.
    let file = dir.join("work/W-0002.md");
    let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}"));
    fs::write(&file, text.replace("src/player/jump.rs", "src/spring.rs"))
        .unwrap_or_else(|e| panic!("{e}"));
    let said = stdout(&crew_on_path(dir, &["plan", "--agents", "2"]));
    assert!(
        said.starts_with("run          W-0001\nrun          W-0002\n"),
        "{said}"
    );
}

#[test]
fn a_second_init_game_refuses_and_leaves_the_file_as_it_was() {
    let dir = bare_game("init-again");
    let dir = &dir.0;
    assert!(crew(dir, &["init", "game"]).status.success());
    let ron = dir.join("shuyi-crew.ron");
    let text = fs::read_to_string(&ron).unwrap_or_else(|e| panic!("{e}"));
    let mine = text.replace("checks: [],", "checks: [\"cargo test\"],");
    assert_ne!(mine, text);
    fs::write(&ron, &mine).unwrap_or_else(|e| panic!("{e}"));
    fs::remove_dir(dir.join("decisions")).unwrap_or_else(|e| panic!("{e}"));

    let again = crew(dir, &["init", "game"]);
    assert_eq!(again.status.code(), Some(1), "{again:?}");
    assert!(stdout(&again).is_empty(), "{again:?}");
    let said = String::from_utf8_lossy(&again.stderr);
    assert!(
        said.contains("is here already: nothing is written"),
        "{said}"
    );
    assert_eq!(
        fs::read_to_string(&ron).ok().as_deref(),
        Some(mine.as_str())
    );
    // Nothing written: not even the folder that was missing.
    assert!(!dir.join("decisions").exists());

    // The settings it wrote the first time are as they were.
    let settings = dir.join(".claude/settings.json");
    let written = fs::read_to_string(&settings).unwrap_or_else(|e| panic!("{e}"));
    let again = crew(dir, &["init", "studio"]);
    assert!(again.status.success(), "{again:?}");
    assert_eq!(
        stdout(&again),
        ".claude/settings.json offers Shuyi Studio already: nothing to write\n"
    );
    assert_eq!(fs::read_to_string(&settings).ok(), Some(written));

    let bad = crew(dir, &["init", "engine"]);
    assert_eq!(bad.status.code(), Some(2), "{bad:?}");
}

/// What `init` says after writing the settings.
const COMMIT: &str = "commit .claude/settings.json: everyone who trusts the folder is offered \
                      Shuyi Studio, kept up to date";

/// The settings JSON at `dir`.
fn settings(dir: &Path) -> serde_json::Value {
    let text =
        fs::read_to_string(dir.join(".claude/settings.json")).unwrap_or_else(|e| panic!("{e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}"))
}

/// `dir`'s settings offer Studio, kept up to date.
fn offers_studio(dir: &Path) {
    let v = settings(dir);
    assert_eq!(
        v["extraKnownMarketplaces"]["shuyi-crew"],
        serde_json::json!({
            "source": { "source": "github", "repo": "ibasho-corp/shuyi-crew" },
            "autoUpdate": true
        }),
        "{v}"
    );
    assert_eq!(
        v["enabledPlugins"]["shuyi-studio@shuyi-crew"],
        serde_json::json!(true),
        "{v}"
    );
}

#[test]
fn init_game_keeps_every_other_setting_of_the_project() {
    let dir = bare_game("init-settings");
    let dir = &dir.0;
    let before = r#"{
  "permissions": { "allow": ["Bash(cargo test:*)"] },
  "enabledPlugins": { "other@elsewhere": true }
}
"#;
    fs::create_dir_all(dir.join(".claude")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join(".claude/settings.json"), before).unwrap_or_else(|e| panic!("{e}"));
    let init = crew(dir, &["init", "game"]);
    assert!(init.status.success(), "{init:?}");
    offers_studio(dir);
    let v = settings(dir);
    assert_eq!(
        v["permissions"],
        serde_json::json!({ "allow": ["Bash(cargo test:*)"] })
    );
    assert_eq!(
        v["enabledPlugins"]["other@elsewhere"],
        serde_json::json!(true)
    );
    assert_eq!(v.as_object().map(serde_json::Map::len), Some(3), "{v}");
}

#[test]
fn init_game_refuses_settings_it_cant_read_or_that_say_otherwise_and_writes_nothing() {
    for (name, bad, says) in [
        ("comment", "// mine\n{}\n", "isn't JSON Claude Code reads"),
        (
            "off",
            r#"{ "enabledPlugins": { "shuyi-studio@shuyi-crew": false } }"#,
            "already says otherwise",
        ),
    ] {
        let dir = bare_game(&format!("init-refused-{name}"));
        let dir = &dir.0;
        fs::create_dir_all(dir.join(".claude")).unwrap_or_else(|e| panic!("{e}"));
        let file = dir.join(".claude/settings.json");
        fs::write(&file, bad).unwrap_or_else(|e| panic!("{e}"));
        let refused = |args: &[&str]| {
            let out = crew(dir, args);
            assert_eq!(out.status.code(), Some(1), "{args:?}: {out:?}");
            assert!(stdout(&out).is_empty(), "{out:?}");
            let said = String::from_utf8_lossy(&out.stderr);
            assert!(
                said.contains(says) && said.contains("nothing is written"),
                "{said}"
            );
            assert_eq!(fs::read_to_string(&file).ok().as_deref(), Some(bad));
        };
        refused(&["init", "game"]);
        assert!(!dir.join("shuyi-crew.ron").exists() && !dir.join("work").exists());
        // `init studio`, in a project with its own shuyi-crew.ron.
        fs::write(dir.join("shuyi-crew.ron"), ron()).unwrap_or_else(|e| panic!("{e}"));
        refused(&["init", "studio"]);
    }
}

#[test]
fn init_studio_offers_it_in_a_project_with_its_own_shuyi_crew_ron() {
    // A project that isn't a game: no shuyi-crew.ron yet is refused.
    let dir = bare_game("init-studio");
    let dir = &dir.0;
    let none = crew(dir, &["init", "studio"]);
    assert_eq!(none.status.code(), Some(1), "{none:?}");
    assert!(!dir.join(".claude").exists());

    fs::write(dir.join("shuyi-crew.ron"), ron()).unwrap_or_else(|e| panic!("{e}"));
    let first = crew(dir, &["init", "studio"]);
    assert!(first.status.success(), "{first:?}");
    assert_eq!(stdout(&first), format!(".claude/settings.json\n{COMMIT}\n"));
    offers_studio(dir);
    let written = fs::read_to_string(dir.join(".claude/settings.json")).ok();
    let second = crew(dir, &["init", "studio"]);
    assert!(second.status.success(), "{second:?}");
    assert_eq!(
        fs::read_to_string(dir.join(".claude/settings.json")).ok(),
        written
    );
}
