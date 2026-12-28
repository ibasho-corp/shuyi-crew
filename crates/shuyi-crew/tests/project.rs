//! Each subcommand on a fake project in a temporary folder, whose commands
//! are `echo`s and `exit`s that both `sh` and `cmd` run.

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};

/// A fresh, empty folder named `name`, with `ron` as its `shuyi-crew.ron`.
fn project(name: &str, ron: Option<&str>) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    if let Some(ron) = ron {
        fs::write(dir.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    }
    dir
}

/// A command printing `text` and a newline: `echo`, quoted for `sh`.
fn echo(text: &str) -> String {
    if cfg!(windows) {
        format!("echo {text}")
    } else {
        format!("echo '{text}'")
    }
}

/// A `shuyi-crew.ron` with these commands.
fn ron(items: &str, footprint: &str, conflicts: &str, checks: &[&str]) -> String {
    format!(
        "(\n    version: 1,\n    commands: (\n        items: {items:?},\n        \
         footprint: {footprint:?},\n        conflicts: {conflicts:?},\n        \
         checks: {checks:?},\n    ),\n)\n"
    )
}

/// A project whose commands all work.
fn good(name: &str) -> PathBuf {
    project(
        name,
        Some(&ron(
            "echo 3701 MVP first&& echo 3702 second",
            &echo(r#"{"id": "{id}", "paths": ["a/b"]}"#),
            &echo(r#"{"ids": "{ids}"}"#),
            &["exit 0"],
        )),
    )
}

fn crew(dir: &PathBuf, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

const EVERY_SUBCOMMAND: [&[&str]; 4] = [
    &["items"],
    &["footprint", "42"],
    &["conflicts", "1", "2"],
    &["checks"],
];

#[test]
fn a_project_without_the_file_exits_zero_and_does_nothing() {
    let dir = project("no-config", None);
    for args in EVERY_SUBCOMMAND {
        let out = crew(&dir, args);
        assert_eq!(out.status.code(), Some(0), "{args:?}: {out:?}");
        assert_eq!(stdout(&out), "", "{args:?}");
        assert!(stderr(&out).contains("no `shuyi-crew.ron` here"), "{out:?}");
    }
    assert_eq!(
        fs::read_dir(&dir).unwrap_or_else(|e| panic!("{e}")).count(),
        0,
        "it wrote nothing"
    );
}

#[test]
fn a_bad_file_names_the_field_for_every_subcommand() {
    let bad = ron("x", "y {id}", "z {ids}", &[]).replace("\"y {id}\"", "3");
    let dir = project("bad-config", Some(&bad));
    for args in EVERY_SUBCOMMAND {
        let out = crew(&dir, args);
        assert_eq!(out.status.code(), Some(1), "{args:?}: {out:?}");
        assert!(
            stderr(&out).starts_with("shuyi-crew: shuyi-crew.ron: commands.footprint: "),
            "{out:?}"
        );
    }
}

#[test]
fn items_prints_each_item_its_id_first() {
    let out = crew(&good("items"), &["items"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(stdout(&out), "3701  MVP first\n3702  second\n");
}

#[test]
fn items_prints_nothing_when_the_output_is_the_items_none_line() {
    let none = "No ticket is ready.";
    let with_none = ron(&echo(none), "y {id}", "z {ids}", &[]).replace(
        "        footprint:",
        &format!("        items_none: Some({none:?}),\n        footprint:"),
    );
    let out = crew(&project("items-none", Some(&with_none)), &["items"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(stdout(&out), "");

    // Without the field, the line is an item, as before.
    let without = ron(&echo(none), "y {id}", "z {ids}", &[]);
    let out = crew(&project("items-none-left-out", Some(&without)), &["items"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert_eq!(stdout(&out), "No  ticket is ready.\n");
}

#[test]
fn footprint_replaces_id_and_prints_the_json() {
    let out = crew(&good("footprint"), &["footprint", "42"]);
    assert!(out.status.success(), "{out:?}");
    let json: serde_json::Value =
        serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(json, serde_json::json!({"id": "42", "paths": ["a/b"]}));
}

#[test]
fn conflicts_replaces_ids_with_the_ids_and_prints_the_json() {
    let out = crew(&good("conflicts"), &["conflicts", "3701", "3702", "x-1"]);
    assert!(out.status.success(), "{out:?}");
    let json: serde_json::Value =
        serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(json, serde_json::json!({"ids": "3701 3702 x-1"}));
}

#[test]
fn output_that_isnt_json_is_an_error_naming_the_command() {
    let dir = project(
        "not-json",
        Some(&ron("x", &echo("not json {id}"), &echo("[{ids}"), &[])),
    );
    let out = crew(&dir, &["footprint", "7"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("`commands.footprint`"), "{err}");
    assert!(err.contains("not json 7"), "{err}");
    assert!(err.contains("isn't JSON"), "{err}");
    assert_eq!(stdout(&out), "");

    let out = crew(&dir, &["conflicts", "7", "8"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stderr(&out).contains("`commands.conflicts`"), "{out:?}");
}

#[test]
fn a_command_that_fails_is_an_error_naming_it_and_its_exit() {
    let dir = project(
        "failing",
        Some(&ron("exit 3", "exit 4 {id}", "exit 5 {ids}", &[])),
    );
    let out = crew(&dir, &["items"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("`commands.items` (`exit 3`)"), "{err}");
    assert!(err.contains("exited with 3"), "{err}");
}

#[test]
fn checks_runs_every_check_and_fails_when_one_fails() {
    let out = crew(&good("checks-pass"), &["checks"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(stdout(&out), "pass  exit 0\n");

    let dir = project(
        "checks-fail",
        Some(&ron("x", "y {id}", "z {ids}", &["exit 1", "exit 0"])),
    );
    let out = crew(&dir, &["checks"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(
        stdout(&out),
        "fail  exit 1  (exited with 1)\npass  exit 0\n"
    );
}

#[test]
fn an_id_that_needs_quoting_is_bad_usage_and_runs_nothing() {
    let dir = good("bad-id");
    for args in [
        &["footprint", "a;b"][..],
        &["conflicts", "1", "$(x)"],
        &["conflicts"],
        &["footprint"],
        &["footprint", "1", "2"],
    ] {
        let out = crew(&dir, args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
        assert_eq!(stdout(&out), "", "{args:?}");
    }
}

#[test]
fn a_check_with_jobs_gets_a_whole_number_from_one() {
    let dir = project(
        "checks-jobs",
        Some(&ron("x", "y {id}", "z {ids}", &[&echo("jobs={jobs}")])),
    );
    let out = crew(&dir, &["checks"]);
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&out);
    let jobs = text
        .lines()
        .find_map(|l| l.trim().strip_prefix("jobs="))
        .unwrap_or_else(|| panic!("no `jobs=` line in:\n{text}"));
    let n: u32 = jobs.parse().unwrap_or_else(|e| panic!("`{jobs}`: {e}"));
    assert!(n >= 1, "{n}");
    assert!(
        text.contains(&format!("pass  {}", echo(&format!("jobs={n}")))),
        "{text}"
    );
}

/// A `shuyi-crew.ron` whose commands are never run, with `session`.
fn with_session(session: &str) -> String {
    ron("x", "y {id}", "z {ids}", &[]).replacen("\n)", &format!("\n    session: {session},\n)"), 1)
}

#[test]
fn cap_uses_the_projects_session_need_and_says_whose() {
    let out = crew(&project("cap-default", None), &["cap"]);
    let text = stdout(&out);
    assert!(
        text.contains("(the default; no shuyi-crew.ron here)"),
        "{text}"
    );
    assert!(text.contains(" / 2 a session = "), "{text}");
    assert!(
        text.contains("memory:   4096 MiB, the default; 0 of the 5 runs"),
        "{text}"
    );

    let out = crew(&good("cap-file-without-session"), &["cap"]);
    let text = stdout(&out);
    assert!(
        text.contains("(the default; shuyi-crew.ron sets none)"),
        "{text}"
    );

    let dir = project(
        "cap-session",
        Some(&with_session(
            "Some((cores: 1, memory_mib: 1, disk_mib: 1))",
        )),
    );
    let out = crew(&dir, &["cap"]);
    let text = stdout(&out);
    assert!(
        text.contains(
            "session:  1 cores, 1 MiB disk (shuyi-crew.ron's `session`)\n\
             memory:   1 MiB, shuyi-crew.ron's; 0 of the 5 runs to learn it from are in\n"
        ),
        "{text}"
    );
    assert!(text.contains(" / 1 a session = "), "{text}");
    assert!(text.contains(" / 1 MiB a session = "), "{text}");
    assert!(!text.contains(" / 2 a session = "), "{text}");
}

#[test]
fn cap_refuses_a_zero_in_session_by_name() {
    let dir = project("cap-session-zero", Some(&with_session("Some((cores: 0))")));
    let out = crew(&dir, &["cap"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(
        stderr(&out).starts_with("shuyi-crew: shuyi-crew.ron: session.cores: is 0"),
        "{out:?}"
    );
    assert_eq!(stdout(&out), "");
}

/// Now, in seconds since the Unix epoch.
fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// `shuyi-crew <args>` in `dir`, `input` on its stdin.
fn crew_in(dir: &PathBuf, args: &[&str], input: &str) -> Output {
    use std::io::Write as _;
    use std::process::Stdio;
    let mut child = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    if let Some(mut stdin) = child.stdin.take() {
        // A refused input may close stdin before all of it is written.
        let _ = stdin.write_all(input.as_bytes());
    }
    child
        .wait_with_output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't finish: {e}"))
}

/// A project of one core, one MiB of memory and of disk a session, in a
/// git repository of its own, so its usage reading is its own.
fn usage_project(name: &str) -> PathBuf {
    let dir = project(
        name,
        Some(&with_session(
            "Some((cores: 1, memory_mib: 1, disk_mib: 1))",
        )),
    );
    let out = Command::new("git")
        .args(["init", "--quiet"])
        .current_dir(&dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "{out:?}");
    dir
}

/// Claude Code's status line input, its seven-day window at `used`, its
/// five-hour window at 10%.
fn status_line(used: &str) -> String {
    let (five, seven) = (now() + 3_600, now() + 2 * 86_400 + 3_600);
    format!(
        r#"{{"session_id":"abc","model":{{"id":"claude-opus-5-5"}},"rate_limits":{{"five_hour":{{"used_percentage":10,"resets_at":{five}}},"seven_day":{{"used_percentage":{used},"resets_at":{seven}}}}}}}"#
    )
}

#[test]
fn usage_record_keeps_claude_codes_window_and_cap_slows_down() {
    let dir = usage_project("usage-record");
    let before = stdout(&crew(&dir, &["cap"]));
    assert!(!before.contains("usage:"), "{before}");

    // Input with no window records nothing and exits 0.
    let out = crew_in(
        &dir,
        &["usage", "record", "--harness", "claude-code"],
        r#"{"session_id":"abc"}"#,
    );
    assert!(out.status.success(), "{out:?}");
    assert!(!stdout(&crew(&dir, &["cap"])).contains("usage:"));

    let out = crew_in(
        &dir,
        &["usage", "record", "--harness", "claude-code"],
        &status_line("79.2"),
    );
    assert!(out.status.success(), "{out:?}");
    let text = stdout(&crew(&dir, &["cap"]));
    assert!(
        text.contains("usage:    80% of this week's usage used, resets in 2 days (read "),
        "{text}"
    );
    assert!(
        text.contains("usage:    10% of the five-hour usage used, resets in "),
        "{text}"
    );
    assert!(
        text.contains(": slowing down: 80% of this week's usage used, resets in 2 days\n"),
        "{text}"
    );

    // Codex's hook input carries no window: nothing is recorded.
    let out = crew_in(
        &dir,
        &["usage", "record", "--harness", "codex"],
        r#"{"hook_event_name":"PostModelRequest","token_usage":{"input_tokens":5}}"#,
    );
    assert!(out.status.success(), "{out:?}");
    assert!(stdout(&crew(&dir, &["cap"])).contains("slowing down"));

    // A paused window.
    let out = crew_in(
        &dir,
        &["usage", "record", "--harness", "claude-code"],
        &status_line("100"),
    );
    assert!(out.status.success(), "{out:?}");
    let out = crew(&dir, &["cap"]);
    assert!(
        stdout(&out)
            .contains("cap:      0: paused: this week's usage is used up, resets in 2 days"),
        "{out:?}"
    );
}

#[test]
fn usage_record_refuses_input_over_64_kib_and_a_harness_it_doesnt_read() {
    let dir = usage_project("usage-refused");
    let big = format!(r#"{{"pad":"{}"}}"#, "x".repeat(64 * 1024));
    let out = crew_in(&dir, &["usage", "record", "--harness", "claude-code"], &big);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stderr(&out).contains("over 64 KiB"), "{out:?}");
    let out = crew_in(&dir, &["usage", "record", "--harness", "vim"], "{}");
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(!stdout(&crew(&dir, &["cap"])).contains("usage:"));
}

#[test]
fn a_stale_reading_under_100_keeps_todays_cap() {
    let dir = usage_project("usage-stale");
    let file = dir.join("stale.json");
    let write = |used: u32, age: u64| {
        let text = format!(
            r#"{{"schema":"shuyi-crew/usage-window/v1","harness":"claude-code","recorded_at":{},"windows":[{{"window":"seven_day","used":{used},"resets_at":{}}}]}}"#,
            now() - age,
            now() + 4 * 3_600,
        );
        fs::write(&file, text).unwrap_or_else(|e| panic!("{e}"));
    };
    let usage = file.to_string_lossy().into_owned();
    write(60, 31 * 60);
    let text = stdout(&crew(&dir, &["cap", "--usage", &usage]));
    assert!(
        !text.contains("usage:") && !text.contains("slowing"),
        "{text}"
    );
    // At 100%, 31 minutes old, four hours before its reset: paused.
    write(100, 31 * 60);
    let text = stdout(&crew(&dir, &["cap", "--usage", &usage]));
    assert!(text.contains("cap:      0: paused: "), "{text}");
    // A file named that isn't there is an error.
    let out = crew(&dir, &["cap", "--usage", "missing.json"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
}
