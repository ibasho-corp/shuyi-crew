//! `shuyi-crew plan` on a fixture repository whose `shuyi-crew.ron` names
//! this repository's `cargo xtask tickets` commands (ticket 0022): two
//! ready tickets touching the journal's schema are held apart on it, and
//! a ticket with no `**Touches:**` line is planned with a note.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn run(dir: &Path, program: &Path, args: &[&str]) -> std::process::Output {
    Command::new(program)
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("{} didn't run: {e}", program.display()))
}

fn git(dir: &Path, args: &[&str]) {
    let out = run(dir, Path::new("git"), args);
    assert!(out.status.success(), "git {args:?}: {out:?}");
}

/// The `shuyi-crew` binary built beside this xtask (a workspace build,
/// as `cargo nextest run --workspace` makes), built here when it isn't.
fn shuyi_crew() -> PathBuf {
    let xtask = PathBuf::from(env!("CARGO_BIN_EXE_xtask"));
    let exe = xtask
        .with_file_name("shuyi-crew")
        .with_extension(std::env::consts::EXE_EXTENSION);
    if !exe.is_file() {
        let cargo = std::env::var("CARGO").unwrap_or_else(|_| "cargo".to_owned());
        let out = Command::new(cargo)
            .args([
                "build",
                "--quiet",
                "--package",
                "shuyi-crew",
                "--bin",
                "shuyi-crew",
            ])
            .output()
            .unwrap_or_else(|e| panic!("cargo didn't run: {e}"));
        assert!(out.status.success(), "building shuyi-crew: {out:?}");
    }
    assert!(exe.is_file(), "no shuyi-crew at {}", exe.display());
    exe
}

/// A ticket of this repository's form, `todo` with no blocker.
fn ticket(dir: &Path, id: &str, touches: Option<&str>) {
    let touches = touches.map_or_else(String::new, |t| format!("**Touches:** {t}\n\n"));
    let text = format!(
        "---\nid: \"{id}\"\ntitle: \"Ticket {id}\"\ntype: feature\nmilestone: \"0.2.0\"\n\
         model: opus-5.5 / gpt-6.1-sol\neffort: medium\nstatus: todo\nblocked_by: []\n\
         nick_input: none\ncompleted:\n---\n\n# {id}\n\n## Scope\n\n{touches}**In:**\n- it.\n"
    );
    fs::write(dir.join(format!("tickets/open/{id}-ticket.md")), text)
        .unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn plan_holds_two_tickets_apart_on_the_journal_schema() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tickets-plan");
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("tickets/open")).unwrap_or_else(|e| panic!("{e}"));
    fs::create_dir_all(dir.join("tickets/done")).unwrap_or_else(|e| panic!("{e}"));
    ticket(&dir, "0001", Some("`crates/shuyi-crew/src/store.rs`"));
    ticket(
        &dir,
        "0002",
        Some("`crates/shuyi-crew/schemas/journal-event.v1.json`, `docs/b.md`"),
    );
    ticket(&dir, "0003", None);

    let xtask = env!("CARGO_BIN_EXE_xtask").replace('\\', "/");
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        \
         items: \"{xtask} tickets ready --dir tickets\",\n        \
         items_none: Some(\"No ticket is ready.\"),\n        \
         footprint: \"{xtask} tickets footprint {{id}} --dir tickets\",\n        \
         conflicts: \"{xtask} tickets conflicts {{ids}}\",\n        \
         resources: Some(\"{xtask} tickets resources\"),\n        \
         checks: [],\n    ),\n    \
         session: Some((cores: 1, memory_mib: 1, disk_mib: 1)),\n)\n"
    );
    fs::write(dir.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    git(&dir, &["config", "user.name", "test"]);
    git(&dir, &["config", "user.email", "test@example.invalid"]);
    git(&dir, &["config", "commit.gpgsign", "false"]);
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "start"]);

    let out = run(&dir, &shuyi_crew(), &["plan", "--agents", "3", "--json"]);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stdout}\n{stderr}");
    let plan: Value = serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("{e}: {stdout}"));

    // 0001 runs; 0002 is held apart from it on journal-schema, or planned
    // speculative, landing after it, with that reason.
    let run_ids: Vec<&str> = plan["run"]
        .as_array()
        .map_or_else(Vec::new, |r| r.iter().filter_map(Value::as_str).collect());
    assert!(run_ids.contains(&"0001"), "{plan}");
    assert!(!run_ids.contains(&"0002"), "{plan}");
    let held = plan["held"]
        .as_array()
        .and_then(|h| h.iter().find(|h| h["item"] == "0002"));
    let speculative = plan["speculative"].to_string();
    match held {
        Some(held) => {
            assert_eq!(held["why"]["code"], "exclusive", "{plan}");
            assert!(
                held["why"]["line"]
                    .as_str()
                    .is_some_and(|l| l.contains("0001") && l.contains("journal-schema")),
                "{plan}"
            );
        }
        None => assert!(
            speculative.contains("0002") && speculative.contains("journal-schema"),
            "{plan}"
        ),
    }
    // The ticket with no line runs, writing nothing, with a note.
    assert!(run_ids.contains(&"0003"), "{plan}");
    assert!(
        stderr.contains("0003's footprint names no path and no resource"),
        "{stderr}"
    );
}
