//! `shuyi-crew hook` and `claim --check` on real repositories (ticket
//! 0044): a bare `origin`, two worktrees of one clone, each harness's
//! input, and a hook with `git` off `PATH`.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};

mod trace;
use trace::Trace;

/// The `resources` command's script, a git alias run by git's own `sh`
/// on every platform: each held path (`rules.txt`, `new.rs`, `ignored.rs`)
/// and `gen/held.rs`) is its own exclusive resource `own:<path>`; any other path needs none.
const RESOURCES: &str = "!f() { out=; sep=; while IFS= read -r p; do p=$(printf '%s' \"$p\" | tr -d '\\r'); case \"$p\" in rules.txt|new.rs|ignored.rs|gen/held.rs) out=\"$out$sep{\\\"id\\\":\\\"own:$p\\\",\\\"exclusive\\\":true,\\\"paths\\\":[\\\"$p\\\"]}\"; sep=,;; esac; done; printf '{\"resources\":[%s]}\\n' \"$out\"; }; f";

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

/// `shuyi-crew args` in `dir`, `input` on its standard input, `path` its
/// `PATH` when given.
fn crew_with(dir: &Path, args: &[&str], input: &[u8], path: Option<&str>) -> Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
    command
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(path) = path {
        command.env("PATH", path);
    }
    let mut child = command
        .spawn()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    let mut stdin = child.stdin.take().unwrap_or_else(|| panic!("no stdin"));
    let input = input.to_vec();
    // A hook may stop reading at its cap: a write it refuses is fine.
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(&input);
    });
    let out = child.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
    let _ = writer.join();
    out
}

fn crew(dir: &Path, args: &[&str]) -> Output {
    crew_with(dir, args, b"", None)
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// Runs `hook <harness> <event>` in `dir` with `input`; what it printed,
/// after checking it exited 0 and printed JSON or nothing.
fn hook(dir: &Path, harness: &str, event: &str, input: &Value) -> String {
    hook_bytes(dir, harness, event, input.to_string().as_bytes(), None)
}

fn hook_bytes(dir: &Path, harness: &str, event: &str, input: &[u8], path: Option<&str>) -> String {
    let out = crew_with(dir, &["hook", harness, event], input, path);
    assert!(out.status.success(), "hook {harness} {event}: {out:?}");
    let said = stdout(&out);
    if !said.is_empty() {
        let v: Value = serde_json::from_str(&said).unwrap_or_else(|e| panic!("{e}: {said}"));
        assert!(v.is_object(), "{said}");
        for banned in ["\"allow\"", "\"ask\"", "updatedPermissions", "setMode"] {
            assert!(!said.contains(banned), "{banned}: {said}");
        }
    }
    said
}

/// A fresh folder for `name` outside every repository and every
/// `shuyi-crew.ron` (the target folder is inside this one's).
fn outside(name: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("shuyi-crew-hook-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    dir
}

/// A fresh folder for `name`.
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("hook")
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

/// A Crew project on `main` in `dir`, its `resources` command
/// [`RESOURCES`], `ignored.rs` ignored; with a bare `origin` beside it,
/// pushed.
fn project(dir: &Path) -> PathBuf {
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
    fs::write(dir.join(".gitignore"), "ignored.rs\ngen/\n").unwrap_or_else(|e| panic!("{e}"));
    fs::create_dir_all(dir.join("sub")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join("sub/keep.txt"), "k\n").unwrap_or_else(|e| panic!("{e}"));
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
    let bare = dir.with_file_name(format!(
        "{}-origin.git",
        dir.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    ));
    let _ = fs::remove_dir_all(&bare);
    git(dir, &["init", "--quiet", "--bare", &bare.to_string_lossy()]);
    git(dir, &["remote", "add", "origin", &bare.to_string_lossy()]);
    git(dir, &["push", "--quiet", "origin", "main"]);
    bare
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

/// `a` holds `rules.txt`, `new.rs` and `ignored.rs` exclusively: staged
/// there and claimed by `claim --staged`, as its pre-commit hook would.
fn hold_all(a: &Path) {
    fs::write(a.join("rules.txt"), "one, by a\n").unwrap_or_else(|e| panic!("{e}"));
    fs::write(a.join("new.rs"), "// a\n").unwrap_or_else(|e| panic!("{e}"));
    fs::write(a.join("ignored.rs"), "// a\n").unwrap_or_else(|e| panic!("{e}"));
    fs::create_dir_all(a.join("gen")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(a.join("gen/held.rs"), "// a\n").unwrap_or_else(|e| panic!("{e}"));
    git(
        a,
        &[
            "add",
            "-f",
            "rules.txt",
            "new.rs",
            "ignored.rs",
            "gen/held.rs",
        ],
    );
    let out = crew(a, &["claim", "--staged"]);
    assert!(out.status.success(), "{out:?}");
    assert!(stdout(&out).contains("claimed  own:rules.txt"), "{out:?}");
}

/// Whether `said` lets the commit go ahead and says the branch now waits
/// for the run that holds `held` (ticket 0151). It is said once, so the
/// wait is then taken out of `dir`'s journal, for the next command to say
/// it again.
fn waits_on(dir: &Path, harness: &str, said: &str, held: &str) -> bool {
    let journal = store(dir).join("journal.jsonl");
    let text = fs::read_to_string(&journal).unwrap_or_default();
    let kept: Vec<&str> = text
        .lines()
        .filter(|l| !l.contains(r#""kind":"refused""#))
        .collect();
    assert_eq!(
        text.lines().count(),
        kept.len() + 1,
        "one wait journaled: {said}: {text}"
    );
    fs::write(&journal, kept.join("\n") + "\n").unwrap_or_else(|e| panic!("{e}"));
    !is_deny(harness, said)
        && !is_grok_deny(said)
        && said.contains("the commit goes ahead, and this branch now waits")
        && said.contains(held)
}

/// The user's text of a deny asks nothing of them and names no path,
/// resource, branch or journal ref.
fn tells_the_user_plainly(said: &str) {
    let v: Value = serde_json::from_str(said).unwrap_or(Value::Null);
    let user = v["systemMessage"].as_str().unwrap_or_default();
    assert!(user.ends_with("Nothing for you to do."), "{user}");
    for leak in ["rules.txt", "own:", "`a`", "E1", "R1"] {
        assert!(!user.contains(leak), "{leak} in {user}");
    }
}

fn store(dir: &Path) -> PathBuf {
    PathBuf::from(git(
        dir,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    ))
    .join("shuyi-crew")
}

/// The input of an edit of `path` in each harness, from `cwd`.
fn edit_input(harness: &str, cwd: &Path, path: &str) -> (&'static str, Value) {
    let cwd = cwd.to_string_lossy();
    match harness {
        "claude-code" => (
            "PreToolUse",
            json!({
                "session_id": "s1",
                "hook_event_name": "PreToolUse",
                "cwd": cwd,
                "tool_name": "Edit",
                "tool_input": {"file_path": path, "old_string": "a", "new_string": "b"},
            }),
        ),
        "codex" => (
            "PreToolUse",
            json!({
                "session_id": "s1",
                "hook_event_name": "PreToolUse",
                "cwd": cwd,
                "tool_name": "apply_patch",
                "tool_input": {"command": ["apply_patch", format!("*** Begin Patch\n*** Update File: {path}\n@@\n-a\n+b\n*** End Patch\n")]},
            }),
        ),
        _ => (
            "preToolUse",
            json!({
                "conversation_id": "s1",
                "hook_event_name": "preToolUse",
                "cwd": cwd,
                "tool_name": "Write",
                "tool_input": {"file_path": path},
            }),
        ),
    }
}

/// Whether `said` is `harness`'s deny.
fn is_deny(harness: &str, said: &str) -> bool {
    let v: Value = serde_json::from_str(said).unwrap_or(Value::Null);
    if harness == "grok-build" {
        v["permission"] == "deny" && v["agent_message"].is_string() && v["user_message"].is_string()
    } else {
        v["hookSpecificOutput"]["permissionDecision"] == "deny"
            && v["hookSpecificOutput"]["permissionDecisionReason"].is_string()
            && v["systemMessage"].is_string()
    }
}

const HARNESSES: [&str; 3] = ["claude-code", "codex", "grok-build"];

/// Every event of every harness `hook` takes (tickets 0044, 0042).
const EVERY_EVENT: [(&str, &str); 18] = [
    ("claude-code", "PreToolUse"),
    ("claude-code", "Stop"),
    ("claude-code", "PreCompact"),
    ("claude-code", "SessionStart"),
    ("claude-code", "SubagentStart"),
    ("claude-code", "SubagentStop"),
    ("claude-code", "PermissionRequest"),
    ("claude-code", "UserPromptSubmit"),
    ("codex", "PreToolUse"),
    ("codex", "Stop"),
    ("codex", "SessionStart"),
    ("codex", "SubagentStop"),
    ("grok-build", "preToolUse"),
    ("grok-build", "beforeShellExecution"),
    ("grok-build", "preCompact"),
    ("grok-build", "postToolUse"),
    ("grok-build", "subagentStart"),
    ("grok-build", "subagentStop"),
];

#[test]
fn without_a_ron_every_hook_prints_nothing_whatever_its_input() {
    let plain = folder("no-ron/repo");
    git(&plain, &["init", "--quiet"]);
    let outside = outside("no-ron");
    let big = vec![b'x'; 8 * 1024 * 1024 + 1];
    for dir in [&plain, &outside] {
        for (harness, event) in EVERY_EVENT {
            let valid = json!({"cwd": dir.to_string_lossy(), "tool_name": "Bash", "tool_input": {"command": "git commit"}, "command": "git commit", "source": "compact"});
            let spawn = json!({"cwd": dir.to_string_lossy(), "tool_name": "Agent", "tool_input": {"prompt": "x"}, "agent_id": "a1"});
            for input in [
                valid.to_string().as_bytes(),
                spawn.to_string().as_bytes(),
                b"{not json",
                &big[..],
            ] {
                assert_eq!(
                    hook_bytes(dir, harness, event, input, None),
                    "",
                    "{harness} {event}"
                );
            }
        }
    }
}

#[test]
fn an_edit_of_a_held_path_is_denied_in_each_harness_and_a_free_one_says_nothing() {
    let main = folder("edit/repo");
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    hold_all(&a);
    for harness in HARNESSES {
        let (event, input) = edit_input(harness, &b, "rules.txt");
        let said = hook(&b, harness, event, &input);
        assert!(is_deny(harness, &said), "{harness}: {said}");
        assert!(said.contains("own:rules.txt"), "{said}");
        let (event, input) = edit_input(harness, &b, "free.txt");
        assert_eq!(hook(&b, harness, event, &input), "", "{harness}");
    }
    // Claude Code's absolute path, and Grok Build's output parses.
    let abs = b.join("rules.txt").to_string_lossy().into_owned();
    let (event, input) = edit_input("claude-code", &b, &abs);
    assert!(is_deny(
        "claude-code",
        &hook(&b, "claude-code", event, &input)
    ));
}

#[test]
fn a_hook_finds_the_root_of_the_worktree_its_cwd_names() {
    let main = folder("root/repo");
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    hold_all(&a);
    // From a subfolder of `b`, no cwd in the input: `b`'s root.
    let input = json!({"session_id": "s", "tool_name": "Edit", "tool_input": {"file_path": "../rules.txt"}});
    let said = hook(&b.join("sub"), "claude-code", "PreToolUse", &input);
    assert!(is_deny("claude-code", &said), "{said}");
    // Standing in `b`, the input's cwd names `a`'s subfolder: `a`'s root,
    // whose own claim refuses nothing.
    let (event, input) = edit_input("claude-code", &a.join("sub"), "../rules.txt");
    assert_eq!(hook(&b, "claude-code", event, &input), "");
    // And the other way about.
    let (event, input) = edit_input("claude-code", &b.join("sub"), "../rules.txt");
    assert!(is_deny(
        "claude-code",
        &hook(&a, "claude-code", event, &input)
    ));
}

#[test]
fn every_commit_over_a_held_path_goes_ahead_and_waits_and_what_isnt_a_commit_says_nothing() {
    let main = folder("commit/repo");
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    hold_all(&a);
    let bash = |command: &str| {
        json!({
            "session_id": "s",
            "hook_event_name": "PreToolUse",
            "cwd": b.to_string_lossy(),
            "tool_name": "Bash",
            "tool_input": {"command": command},
        })
    };
    let waits = |command: &str| {
        let said = hook(&b, "claude-code", "PreToolUse", &bash(command));
        assert!(
            waits_on(&b, "claude-code", &said, "own:"),
            "{command}: {said}"
        );
        // Grok Build's shell hook, the same command.
        let grok = json!({"conversation_id": "s", "cwd": b.to_string_lossy(), "command": command});
        let said = hook(&b, "grok-build", "beforeShellExecution", &grok);
        assert!(
            waits_on(&b, "grok-build", &said, "own:"),
            "{command}: {said}"
        );
    };
    // What isn't a commit, before anything is changed.
    for command in ["git status", "echo git commit", "git push origin b"] {
        assert_eq!(
            hook(&b, "claude-code", "PreToolUse", &bash(command)),
            "",
            "{command}"
        );
    }
    // A staged held path.
    fs::write(b.join("rules.txt"), "one, by b\n").unwrap_or_else(|e| panic!("{e}"));
    git(&b, &["add", "rules.txt"]);
    waits("git commit -m x");
    // A modified tracked one, not staged: `git commit -a`.
    git(&b, &["restore", "--staged", "rules.txt"]);
    waits("git commit -a -m x");
    git(&b, &["checkout", "--", "rules.txt"]);
    // An untracked one the command adds first.
    fs::write(b.join("new.rs"), "// b\n").unwrap_or_else(|e| panic!("{e}"));
    waits("git add new.rs && git commit -m x");
    fs::remove_file(b.join("new.rs")).unwrap_or_else(|e| panic!("{e}"));
    // An ignored one a forced add stages.
    fs::write(b.join("ignored.rs"), "// b\n").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        git(&b, &["status", "--porcelain"]),
        "",
        "ignored.rs is ignored"
    );
    waits("git add -f ignored.rs && git commit -m x");
    fs::remove_file(b.join("ignored.rs")).unwrap_or_else(|e| panic!("{e}"));
    // A forced add of an ignored folder, whose held file the status
    // doesn't list.
    fs::create_dir_all(b.join("gen")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(b.join("gen/held.rs"), "// b\n").unwrap_or_else(|e| panic!("{e}"));
    waits("git add -f gen && git commit -m x");
    // A forced glob, quoted as a shell passes it to git.
    waits("git add -f 'gen/*' && git commit -m x");
    fs::remove_dir_all(b.join("gen")).unwrap_or_else(|e| panic!("{e}"));
    // A forced add of the whole tree, from its root.
    fs::write(b.join("ignored.rs"), "// b\n").unwrap_or_else(|e| panic!("{e}"));
    waits("git add -f . && git commit -m x");
    waits("git add -fA && git commit -m x");
    fs::remove_file(b.join("ignored.rs")).unwrap_or_else(|e| panic!("{e}"));
    // A commit whose `-C` names `b`, from `a`, whose own claims refuse
    // nothing: `b`'s status is what is checked.
    fs::write(b.join("rules.txt"), "one, by b\n").unwrap_or_else(|e| panic!("{e}"));
    git(&b, &["add", "rules.txt"]);
    let from_a = json!({
        "session_id": "s",
        "cwd": a.to_string_lossy(),
        "tool_name": "Bash",
        "tool_input": {"command": format!("git -C {} commit -m x", b.to_string_lossy().replace('\\', "/"))},
    });
    let said = hook(&a, "claude-code", "PreToolUse", &from_a);
    assert!(
        waits_on(&b, "claude-code", &said, "own:rules.txt"),
        "{said}"
    );
    git(&b, &["restore", "--staged", "rules.txt"]);
    git(&b, &["checkout", "--", "rules.txt"]);
    // A commit of a free path claims it and passes.
    fs::write(b.join("free.txt"), "free, by b\n").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        hook(
            &b,
            "claude-code",
            "PreToolUse",
            &bash("git commit -am free")
        ),
        ""
    );
}

/// A commit through Claude Code's `PowerShell` tool is read with
/// PowerShell's quoting, claimed when free and a wait when held, as one
/// through `Bash` is (ticket 0105).
#[test]
fn a_commit_through_the_powershell_tool_is_claimed_or_waits_as_through_bash() {
    let main = folder("powershell/repo");
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    let ps = |cwd: &Path, command: &str| {
        json!({
            "session_id": "s",
            "hook_event_name": "PreToolUse",
            "cwd": cwd.to_string_lossy(),
            "tool_name": "PowerShell",
            "tool_input": {"command": command, "description": "commit"},
        })
    };
    // A PowerShell path: `\` between its parts on Windows, where git takes
    // it so; `/` elsewhere.
    let sep = if cfg!(windows) { "\\" } else { "/" };
    // `a` commits `new.rs`, added from `sub` with a here-string message:
    // it is free, so the hook claims it, for `a`'s branch, and passes.
    fs::write(a.join("new.rs"), "// a\n").unwrap_or_else(|e| panic!("{e}"));
    let command =
        format!("Set-Location sub; git add ..{sep}new.rs; git commit -m @'\nit's new\n'@");
    assert_eq!(hook(&a, "claude-code", "PreToolUse", &ps(&a, &command)), "");
    let claims = fs::read_to_string(store(&a).join("claims.ron")).unwrap_or_default();
    assert!(claims.contains("own:new.rs"), "{claims}");
    assert!(
        claims.contains("branch: \"a\""),
        "for `a`'s branch: {claims}"
    );
    // `b`'s commit of the same path, through PowerShell, waits, with no
    // line for the user.
    fs::write(b.join("new.rs"), "// b\n").unwrap_or_else(|e| panic!("{e}"));
    let said = hook(
        &b,
        "claude-code",
        "PreToolUse",
        &ps(
            &b,
            &format!("git add .{sep}new.rs; git commit -m \"b's `\"new`\"\""),
        ),
    );
    assert!(waits_on(&b, "claude-code", &said, "own:new.rs"), "{said}");
    assert!(!said.contains("systemMessage"), "{said}");
    // What isn't a commit passes.
    for command in ["git status", "Write-Output 'git commit'"] {
        assert_eq!(
            hook(&b, "claude-code", "PreToolUse", &ps(&b, command)),
            "",
            "{command}"
        );
    }
}

/// A word of a `git add` that holds a shell expansion is never claimed as
/// a path: the commit claims what the worktree stages (ticket 0128), in a
/// POSIX shell, in PowerShell and in cmd's form.
#[test]
fn a_git_add_of_a_shell_expansion_claims_the_staged_file_never_the_word() {
    let main = folder("expansion/repo");
    project(&main);
    let a = worktree(&main, "a");
    let tool = |name: &str, command: &str| {
        json!({
            "session_id": "s",
            "hook_event_name": "PreToolUse",
            "cwd": a.to_string_lossy(),
            "tool_name": name,
            "tool_input": {"command": command},
        })
    };
    fs::create_dir_all(a.join("tickets/open")).unwrap_or_else(|e| panic!("{e}"));
    for (n, (name, command)) in [
        (
            "Bash",
            "t=0001; git add \"tickets/open/$t.md\" && git commit -m x",
        ),
        (
            "PowerShell",
            "git add \"tickets/open/$env:t.md\"; git commit -m x",
        ),
        ("Bash", "git add tickets/open/%t%.md && git commit -m x"),
        (
            "Bash",
            "git add tickets/open/`cat id`.md && git commit -m x",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let file = format!("tickets/open/000{n}.md");
        fs::write(a.join(&file), "t\n").unwrap_or_else(|e| panic!("{e}"));
        git(&a, &["add", &file]);
        assert_eq!(
            hook(&a, "claude-code", "PreToolUse", &tool(name, command)),
            "",
            "{command}"
        );
        let claims = fs::read_to_string(store(&a).join("claims.ron")).unwrap_or_default();
        assert!(
            claims.contains(&format!("path:{file}")),
            "{command}: {claims}"
        );
        for bad in ["$", "%", "`"] {
            assert!(!claims.contains(bad), "{command}: {claims}");
        }
    }
}

/// `claim` refuses a path holding a shell expansion, naming it, and writes
/// nothing; a claim an older version wrote with one is let go of by its
/// run's next claim, and journaled (ticket 0128).
#[test]
fn claim_refuses_a_path_with_a_shell_expansion_and_lets_go_of_a_stored_one() {
    let main = folder("expansion-claim/repo");
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    // Each is staged under its name, as only a file so named can be.
    let staged = |dir: &Path, path: &str| {
        fs::create_dir_all(dir.join("a")).unwrap_or_else(|e| panic!("{e}"));
        fs::write(dir.join(path), "x\n").unwrap_or_else(|e| panic!("{e}"));
        git(dir, &["add", path]);
        crew(dir, &["claim", "--staged"])
    };
    for path in ["a/$x.md", "a/`x`.md", "a/%x%.md"] {
        // No file is named so (one that is: the next test).
        let out = crew(&a, &["claim", path, "--ack", &read_id(&a)]);
        assert_eq!(out.status.code(), Some(3), "{path}: {out:?}");
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(said.contains(&format!("the path `{path}` holds")), "{said}");
        assert!(!store(&a).join("claims.ron").exists(), "{path}");
    }
    // A `%` alone is a name's own character.
    let out = staged(&a, "a/100%.md");
    assert!(out.status.success(), "{out:?}");

    // What an older version stored for `a`.
    let file = store(&a).join("claims.ron");
    let claims = fs::read_to_string(&file).unwrap_or_default();
    assert!(claims.contains("\"path:a/100%.md\""), "{claims}");
    let stored = claims.replace("\"path:a/100%.md\"", "\"path:t/$t.md\"");
    fs::write(&file, stored).unwrap_or_else(|e| panic!("{e}"));
    // `b`'s claim leaves `a`'s alone; `a`'s next claim lets go of it.
    let out = staged(&b, "a/b.md");
    assert!(out.status.success(), "{out:?}");
    let claims = fs::read_to_string(&file).unwrap_or_default();
    assert!(claims.contains("path:t/$t.md"), "{claims}");
    let out = staged(&a, "a/next.md");
    assert!(out.status.success(), "{out:?}");
    let claims = fs::read_to_string(&file).unwrap_or_default();
    assert!(!claims.contains('$'), "{claims}");
    assert!(claims.contains("path:a/100%.md"), "{claims}");
    assert!(claims.contains("path:a/next.md"), "{claims}");
    let released = events_of(&a, "release");
    assert!(
        released
            .iter()
            .any(|e| e.to_string().contains("path:t/$t.md")),
        "{released:?}"
    );
}

/// A fresh read id for the run of the worktree `dir`.
fn read_id(dir: &Path) -> String {
    let out = crew(dir, &["charter"]);
    let charter = stdout(&out);
    charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no read id: {out:?}"))
        .to_owned()
}

/// A file really named with a shell's character is claimed under its name
/// and its commit passes (ticket 0154): staged, not staged yet, ignored,
/// and with its deletion staged. Its claim is kept by the run's later
/// claims, its own commit of the deletion included.
#[test]
fn a_real_file_named_with_a_shell_character_is_claimed_and_kept() {
    let main = folder("expansion-real/repo");
    project(&main);
    let a = worktree(&main, "a");
    let commit = |command: &str| {
        json!({
            "session_id": "s",
            "hook_event_name": "PreToolUse",
            "cwd": a.to_string_lossy(),
            "tool_name": "Bash",
            "tool_input": {"command": command},
        })
    };
    let write = |path: &str| {
        let file = a.join(path);
        fs::create_dir_all(file.parent().unwrap_or(&a)).unwrap_or_else(|e| panic!("{e}"));
        fs::write(file, "x\n").unwrap_or_else(|e| panic!("{e}"));
    };
    let claims = || fs::read_to_string(store(&a).join("claims.ron")).unwrap_or_default();
    let route = "routes/posts.$slug.tsx";
    // Staged, then not staged yet, each through the hook.
    write(route);
    git(&a, &["add", route]);
    let said = hook(&a, "claude-code", "PreToolUse", &commit("git commit -m x"));
    assert_eq!(said, "");
    assert!(
        claims().contains(&format!("\"path:{route}\"")),
        "{}",
        claims()
    );
    for path in ["50%off%.md", "a/`x`.md"] {
        write(path);
        let said = hook(
            &a,
            "claude-code",
            "PreToolUse",
            &commit("git add . && git commit -m x"),
        );
        assert_eq!(said, "", "{path}");
        assert!(
            claims().contains(&format!("\"path:{path}\"")),
            "{}",
            claims()
        );
    }
    // An ignored one, by its path.
    write("gen/A$B.class");
    let out = crew(&a, &["claim", "gen/A$B.class", "--ack", &read_id(&a)]);
    assert!(out.status.success(), "{out:?}");
    // A folder so named is no file, nor is a name beside a real one.
    write("$d/a.md");
    for path in ["$d", "routes/posts.$id.tsx"] {
        let out = crew(&a, &["claim", path, "--ack", &read_id(&a)]);
        assert_eq!(out.status.code(), Some(3), "{path}: {out:?}");
    }

    // Its deletion is claimed too, by a run that holds nothing of it.
    git(&a, &["add", "."]);
    git(&a, &["commit", "--quiet", "-m", "add"]);
    let out = crew(&a, &["release"]);
    assert!(out.status.success(), "{out:?}");
    git(&a, &["rm", "--quiet", route]);
    let said = hook(&a, "claude-code", "PreToolUse", &commit("git commit -m x"));
    assert_eq!(said, "");
    assert!(
        claims().contains(&format!("\"path:{route}\"")),
        "{}",
        claims()
    );
    // Committed, the file is in no tree: the run's next claim keeps it.
    git(&a, &["commit", "--quiet", "-m", "delete"]);
    write("next.md");
    git(&a, &["add", "next.md"]);
    let out = crew(&a, &["claim", "--staged"]);
    assert!(out.status.success(), "{out:?}");
    assert!(claims().contains("path:next.md"), "{}", claims());
    assert!(
        claims().contains(&format!("\"path:{route}\"")),
        "{}",
        claims()
    );
}

/// The journal's events of `kind`, read from `dir`'s store.
fn events_of(dir: &Path, kind: &str) -> Vec<Value> {
    fs::read_to_string(store(dir).join("journal.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|e| e["kind"] == kind)
        .collect()
}

/// A conductor's project in `name`: the main checkout, `.worktrees/`
/// ignored, a worker's worktree `.worktrees/a` on `ta`, and a sibling
/// worktree `b` holding `rules.txt`. Returns the main checkout and `a`.
fn conducted(name: &str) -> (PathBuf, PathBuf) {
    let main = folder(name);
    project(&main);
    // `.worktrees/` ignored, as a conductor's project has it.
    fs::write(main.join(".gitignore"), "ignored.rs\ngen/\n.worktrees/\n")
        .unwrap_or_else(|e| panic!("{e}"));
    git(&main, &["commit", "--quiet", "-am", "ignore the worktrees"]);
    git(&main, &["push", "--quiet", "origin", "main"]);
    let a = main.join(".worktrees").join("a");
    git(
        &main,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "ta",
            &a.to_string_lossy(),
        ],
    );
    // `b`, a sibling worktree, holds `rules.txt`.
    let b = worktree(&main, "b");
    fs::write(b.join("rules.txt"), "one, by b\n").unwrap_or_else(|e| panic!("{e}"));
    git(&b, &["add", "rules.txt"]);
    let out = crew(&b, &["claim", "--staged"]);
    assert!(out.status.success(), "{out:?}");
    (main, a)
}

/// Claude Code's input for the Bash `command`, its `cwd` `main`.
fn bash_in(main: &Path, command: &str) -> Value {
    json!({
        "session_id": "s",
        "hook_event_name": "PreToolUse",
        "cwd": main.to_string_lossy(),
        "tool_name": "Bash",
        "tool_input": {"command": command},
    })
}

/// Ticket 0101: a conductor's worker in `.worktrees/a`, its hooks fed the
/// conductor's `cwd` (the main checkout), claims and checks for its own
/// branch, never `main`, and a landing on the local `main` leaves no run
/// there.
#[test]
fn a_workers_edit_and_commit_from_the_main_checkout_are_its_worktrees_never_main() {
    let (main, a) = conducted("worker/repo");
    let b = main.with_file_name("repo-b");

    // An edit of a file in `a`, from the main checkout: checked as `a`'s
    // `rules.txt` (held by `b`), not as `main`'s `.worktrees/a/rules.txt`.
    for harness in HARNESSES {
        for path in [
            a.join("rules.txt").to_string_lossy().into_owned(),
            ".worktrees/a/rules.txt".to_owned(),
        ] {
            let (event, input) = edit_input(harness, &main, &path);
            let said = hook(&main, harness, event, &input);
            assert!(is_deny(harness, &said), "{harness} {path}: {said}");
            assert!(said.contains("own:rules.txt"), "{said}");
        }
        let (event, input) = edit_input(harness, &main, ".worktrees/a/free.txt");
        assert_eq!(hook(&main, harness, event, &input), "", "{harness}");
    }
    // And one in `b` from `a`'s folder is `b`'s own: nothing to say.
    let (event, input) = edit_input("claude-code", &a, &b.join("rules.txt").to_string_lossy());
    assert_eq!(hook(&a, "claude-code", event, &input), "");

    let bash = |command: &str| bash_in(&main, command);
    // A commit in `a` run from the main checkout, with a `cd`: claimed for
    // `ta`, and the commit made as the command would make it.
    fs::write(a.join("new.rs"), "// a\n").unwrap_or_else(|e| panic!("{e}"));
    let command = "cd .worktrees/a && git add new.rs && git commit -m new";
    assert_eq!(hook(&main, "claude-code", "PreToolUse", &bash(command)), "");
    git(&a, &["add", "new.rs"]);
    git(&a, &["commit", "--quiet", "-m", "new"]);
    // And with `-C`, a forced add of an ignored file.
    fs::write(a.join("ignored.rs"), "// a\n").unwrap_or_else(|e| panic!("{e}"));
    let command = "git -C .worktrees/a add -f ignored.rs && git -C .worktrees/a commit -m ign";
    assert_eq!(hook(&main, "claude-code", "PreToolUse", &bash(command)), "");
    git(&a, &["add", "-f", "ignored.rs"]);
    git(&a, &["commit", "--quiet", "-m", "ign"]);
    let claims = events_of(&main, "claim");
    let of = |res: &str| {
        claims
            .iter()
            .filter(|e| {
                e["resources"]
                    .as_array()
                    .is_some_and(|r| r.contains(&json!(res)))
            })
            .map(|e| e["branch"].as_str().unwrap_or_default().to_owned())
            .collect::<Vec<_>>()
    };
    assert_eq!(of("own:new.rs"), ["ta"], "{claims:#?}");
    assert_eq!(of("own:ignored.rs"), ["ta"], "{claims:#?}");
    assert!(claims.iter().all(|e| e["branch"] != "main"), "{claims:#?}");

    // `a` lands on the local `main`: no run is left on `main`. A landing
    // acks a fresh read of the charter (ticket 3705).
    let charter = stdout(&crew(&a, &["charter"]));
    let read = charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no read id: {charter}"))
        .to_owned();
    let out = crew(&a, &["land", "0001", "--ack", &read]);
    assert!(out.status.success(), "{out:?}");
    let out = crew(&main, &["status"]);
    let said = stdout(&out);
    assert!(
        !said
            .lines()
            .any(|l| l.starts_with("running") && l.contains("on main")),
        "{said}"
    );
}

/// From the main checkout, a `cd` the reader can't follow, or one the
/// commit may run without, claims for no checkout; and one worktree whose
/// check fails never hides another's refusal (the review of PR #102).
#[test]
fn an_unsure_cd_claims_nothing_and_a_failed_check_hides_no_refusal() {
    let (main, a) = conducted("unsure/repo");
    let before = events_of(&main, "claim").len();
    fs::write(a.join("more.rs"), "// a\n").unwrap_or_else(|e| panic!("{e}"));
    for command in [
        "cd - && git add more.rs && git commit -m x",
        "false && cd .worktrees/a; git add more.rs && git commit -m x",
        "true || cd .worktrees/a && git add more.rs && git commit -m x",
    ] {
        assert_eq!(
            hook(&main, "claude-code", "PreToolUse", &bash_in(&main, command)),
            "",
            "{command}"
        );
    }
    assert_eq!(events_of(&main, "claim").len(), before);

    // A Codex patch over `a`'s file (its `shuyi-crew.ron` broken) and the
    // main checkout's `rules.txt`, which `b` holds: denied.
    fs::write(a.join("shuyi-crew.ron"), "(not ron").unwrap_or_else(|e| panic!("{e}"));
    let patch = json!({
        "session_id": "s",
        "hook_event_name": "PreToolUse",
        "cwd": main.to_string_lossy(),
        "tool_name": "apply_patch",
        "tool_input": {"command": ["apply_patch", "*** Begin Patch\n*** Update File: .worktrees/a/free.txt\n@@\n-a\n+b\n*** Update File: rules.txt\n@@\n-a\n+b\n*** End Patch\n"]},
    });
    let said = hook(&main, "codex", "PreToolUse", &patch);
    assert!(is_deny("codex", &said), "{said}");
    assert!(said.contains("own:rules.txt"), "{said}");
}

// Guard of ticket 0139: only a command's first commit was checked.
#[test]
fn every_commit_of_a_command_is_checked_in_its_own_worktree() {
    let main = folder("two-commits/repo");
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    let c = worktree(&main, "c");
    hold_all(&a);
    let claimed = |branch: &str, path: &str| {
        events_of(&main, "claim").iter().any(|e| {
            e["branch"] == branch
                && e["resources"].as_array().is_some_and(|r| {
                    r.iter()
                        .any(|r| r.as_str().is_some_and(|r| r.ends_with(&format!(":{path}"))))
                })
        })
    };
    // Each harness's hook, fed `command` from the main checkout.
    let said = |harness: &str, command: &str| match harness {
        "claude-code" => hook(&main, harness, "PreToolUse", &bash_in(&main, command)),
        "codex" => {
            let input = codex_input(&main, "Bash", command);
            hook(&main, harness, "PreToolUse", &input)
        }
        _ => {
            let input = json!({
                "conversation_id": "s",
                "cwd": main.to_string_lossy(),
                "command": command,
            });
            hook(&main, harness, "beforeShellExecution", &input)
        }
    };
    let two = "git -C ../repo-b commit -am x && git -C ../repo-c commit -am y";

    // Both free: it passes, and each worktree's claim is made.
    fs::write(b.join("free.txt"), "by b\n").unwrap_or_else(|e| panic!("{e}"));
    fs::write(c.join("sub/keep.txt"), "by c\n").unwrap_or_else(|e| panic!("{e}"));
    for harness in HARNESSES {
        assert_eq!(said(harness, two), "", "{harness}");
    }
    assert!(claimed("b", "free.txt"));
    assert!(claimed("c", "sub/keep.txt"));

    // The second on a path `a` holds: a wait, the first's claim standing.
    fs::write(b.join("first.rs"), "// b\n").unwrap_or_else(|e| panic!("{e}"));
    fs::write(c.join("rules.txt"), "one, by c\n").unwrap_or_else(|e| panic!("{e}"));
    // The first in the main checkout, or passed over: its folder unknown,
    // missing, or its check impossible.
    let broken = worktree(&main, "broken");
    fs::write(broken.join("shuyi-crew.ron"), "(not ron").unwrap_or_else(|e| panic!("{e}"));
    for command in [
        two,
        "git commit -am x; cd ../repo-c && git commit -am y",
        "cd - && git commit -am x; cd ABS && git commit -am y",
        "git -C ../nowhere commit -am x; git -C ../repo-c commit -am y",
        "git -C ../repo-broken commit -am x; git -C ../repo-c commit -am y",
    ] {
        let command = command.replace("ABS", &c.to_string_lossy().replace('\\', "/"));
        // The harnesses share the reader: each is fed the first command.
        let harnesses = if command == two {
            &HARNESSES[..]
        } else {
            &HARNESSES[..1]
        };
        for harness in harnesses {
            let said = said(harness, &command);
            assert!(
                waits_on(&main, harness, &said, "own:rules.txt"),
                "{harness} {command}: {said}"
            );
        }
    }
    assert!(claimed("b", "first.rs"));
}

// Guard of ticket 0207: a commit whose absolute `-C` says where it runs was
// passed over after a `cd` the reader can't follow.
#[test]
fn an_absolute_c_after_an_unread_cd_is_checked_in_its_worktree() {
    let main = folder("lost-cd/repo");
    project(&main);
    let a = worktree(&main, "a");
    let c = worktree(&main, "c");
    hold_all(&a);
    fs::write(c.join("rules.txt"), "one, by c\n").unwrap_or_else(|e| panic!("{e}"));
    let abs = c.to_string_lossy().replace('\\', "/");
    let said = |command: &str| hook(&main, "claude-code", "PreToolUse", &bash_in(&main, command));
    for command in [
        format!("cd - && true; git -C {abs} commit -am x"),
        format!("cd \"$W\" && cargo fmt; git -C {abs} commit -am x"),
        format!("cd -; git -C {abs} add rules.txt; git -C {abs} commit -m x"),
    ] {
        let said = said(&command);
        assert!(
            waits_on(&main, "claude-code", &said, "own:rules.txt"),
            "{command}: {said}"
        );
    }
    // A relative one is taken from the unknown folder: passed over.
    assert_eq!(said("cd - && true; git -C ../repo-c commit -am x"), "");

    // An ignored file `a` holds, which only the `git add` names.
    git(&c, &["checkout", "--quiet", "--", "rules.txt"]);
    fs::write(c.join("ignored.rs"), "// c\n").unwrap_or_else(|e| panic!("{e}"));
    let said = said(&format!(
        "cd -; git -C {abs} add -f ignored.rs; git -C {abs} commit -m x"
    ));
    assert!(
        waits_on(&main, "claude-code", &said, "own:ignored.rs"),
        "{said}"
    );
}

// Guard of ticket 0213: Git Bash's `/d/repo` was read as `D:/d/repo`, no
// folder, and the commit passed over.
#[cfg(windows)]
#[test]
fn a_commit_in_a_folder_written_as_git_bash_does_is_checked_there() {
    let main = folder("git-bash/repo");
    project(&main);
    let a = worktree(&main, "a");
    let c = worktree(&main, "c");
    hold_all(&a);
    fs::write(c.join("rules.txt"), "one, by c\n").unwrap_or_else(|e| panic!("{e}"));
    let abs = c.to_string_lossy().replace('\\', "/");
    let (drive, rest) = abs
        .split_once(":/")
        .unwrap_or_else(|| panic!("no drive: {abs}"));
    let bash = format!("/{}/{rest}", drive.to_ascii_lowercase());
    let waits = |command: &str, held: &str| {
        let said = hook(&main, "claude-code", "PreToolUse", &bash_in(&main, command));
        assert!(
            waits_on(&main, "claude-code", &said, held),
            "{command}: {said}"
        );
    };
    waits(&format!("git -C {bash} commit -am x"), "own:rules.txt");
    waits(&format!("cd {bash} && git commit -am x"), "own:rules.txt");

    // An ignored file `a` holds, which only the `git add` names.
    git(&c, &["checkout", "--quiet", "--", "rules.txt"]);
    fs::write(c.join("ignored.rs"), "// c\n").unwrap_or_else(|e| panic!("{e}"));
    waits(
        &format!("cd {bash} && git add -f {bash}/ignored.rs && git commit -m x"),
        "own:ignored.rs",
    );
}

/// A checkout of another clone is never checked from this one: its
/// `shuyi-crew.ron`'s commands don't run for an edit or a commit there
/// (the review of PR #102).
#[test]
fn another_clones_checkout_runs_none_of_its_commands_from_this_one() {
    let main = folder("other-clone/repo");
    project(&main);
    let other = folder("other-clone/theirs");
    project(&other);
    let marker = other.join("ran.txt");
    // Its `resources` command leaves a mark when it runs.
    git(
        &other,
        &[
            "config",
            "alias.res",
            "!f() { cat >/dev/null; : > ran.txt; printf '{\"resources\":[]}\\n'; }; f",
        ],
    );
    let path = other.join("free.txt").to_string_lossy().into_owned();
    for harness in HARNESSES {
        let (event, input) = edit_input(harness, &main, &path);
        assert_eq!(hook(&main, harness, event, &input), "", "{harness}");
    }
    fs::write(other.join("free.txt"), "theirs\n").unwrap_or_else(|e| panic!("{e}"));
    let command = format!(
        "git -C {} commit -am x",
        other.to_string_lossy().replace('\\', "/")
    );
    let bash = json!({
        "session_id": "s",
        "cwd": main.to_string_lossy(),
        "tool_name": "Bash",
        "tool_input": {"command": command},
    });
    assert_eq!(hook(&main, "claude-code", "PreToolUse", &bash), "");
    assert!(!marker.exists(), "the other clone's command ran");
    // From its own checkout, it runs.
    let mut own = bash.clone();
    own["cwd"] = json!(other.to_string_lossy());
    assert_eq!(hook(&other, "claude-code", "PreToolUse", &own), "");
    assert!(marker.exists(), "its own command didn't run");
}

/// The journal's lines, the claims, and the claim refs on `origin`: what
/// a check never changes.
fn state(dir: &Path) -> (String, String, String) {
    let store = store(dir);
    (
        fs::read_to_string(store.join("journal.jsonl")).unwrap_or_default(),
        fs::read_to_string(store.join("claims.ron")).unwrap_or_default(),
        git(dir, &["ls-remote", "origin", "refs/shuyi-crew/*"]),
    )
}

#[test]
fn a_check_claims_nothing_refused_or_not_and_says_unknown_when_origin_is_gone() {
    let main = folder("check/repo");
    let bare = project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    hold_all(&a);
    let before = state(&b);
    assert!(
        before.2.contains("refs/shuyi-crew/claims/res/"),
        "{before:?}"
    );

    let out = crew(&b, &["claim", "--check", "rules.txt", "--json"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let v: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert_eq!(v["ok"], false);
    assert_eq!(v["unknown"], false);
    assert_eq!(v["refused"][0]["resource"], "own:rules.txt");
    assert_eq!(v["refused"][0]["holder"], "a");
    assert_eq!(v["refused"][0]["exclusive"], true);
    assert!(
        v["agent"]
            .as_str()
            .unwrap_or_default()
            .contains("not a question for the user")
    );
    assert!(
        v["user"]
            .as_str()
            .unwrap_or_default()
            .ends_with("Nothing for you to do.")
    );
    assert!(v["last_fetch_secs"].is_u64(), "{v}");

    let out = crew(&b, &["claim", "--check", "free.txt", "--json"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    let v: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v["ok"], true);
    // An `--ack` is bad usage: a check uses no read id.
    assert_eq!(
        crew(&b, &["claim", "--check", "free.txt", "--ack", "R1"])
            .status
            .code(),
        Some(2)
    );
    assert_eq!(state(&b), before);

    // `origin` is gone: unknown, never clear, with the last fetch's age.
    fs::remove_dir_all(&bare).unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&b, &["claim", "--check", "free.txt", "--json"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let v: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        (v["ok"].clone(), v["unknown"].clone()),
        (json!(false), json!(true))
    );
    assert!(v["last_fetch_secs"].is_u64(), "{v}");
    // The edit hook lets the edit go, saying the check couldn't be made.
    let (event, input) = edit_input("claude-code", &b, "free.txt");
    let said = hook(&b, "claude-code", event, &input);
    let v: Value = serde_json::from_str(&said).unwrap_or_else(|e| panic!("{e}: {said}"));
    assert!(
        v["hookSpecificOutput"]["permissionDecision"].is_null(),
        "{said}"
    );
    let context = v["hookSpecificOutput"]["additionalContext"]
        .as_str()
        .unwrap_or_default();
    assert!(context.contains("unknown"), "{said}");
    assert!(context.contains("last fetched"), "{said}");
}

#[test]
fn the_staged_claims_json_has_the_checks_shape() {
    let main = folder("staged-json/repo");
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    hold_all(&a);
    fs::write(b.join("rules.txt"), "one, by b\n").unwrap_or_else(|e| panic!("{e}"));
    git(&b, &["add", "rules.txt"]);
    let out = crew(&b, &["claim", "--staged", "--json"]);
    // The commit is made, and what it waits for is listed (ticket 0151).
    assert!(out.status.success(), "{out:?}");
    let v: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    for key in [
        "ok",
        "unknown",
        "last_fetch_secs",
        "refused",
        "agent",
        "user",
    ] {
        assert!(v.get(key).is_some(), "{key}: {v}");
    }
    assert_eq!(v["ok"], true);
    assert_eq!(v["refused"][0]["holder"], "a");
}

#[test]
fn with_git_off_path_a_crew_folder_gets_the_failure_line_and_another_nothing() {
    let crew_dir = folder("no-git/project");
    fs::write(crew_dir.join("shuyi-crew.ron"), "(version: 1)\n").unwrap_or_else(|e| panic!("{e}"));
    fs::create_dir_all(crew_dir.join("deep/er")).unwrap_or_else(|e| panic!("{e}"));
    let other = outside("no-git");
    let empty = folder("no-git/bin");
    let path = empty.to_string_lossy().into_owned();
    for harness in HARNESSES {
        let (event, input) = edit_input(harness, &crew_dir.join("deep/er"), "a.rs");
        let said = hook_bytes(
            &crew_dir,
            harness,
            event,
            input.to_string().as_bytes(),
            Some(&path),
        );
        assert!(said.contains("checks are off"), "{harness}: {said}");
        let (event, input) = edit_input(harness, &other, "a.rs");
        let said = hook_bytes(
            &other,
            harness,
            event,
            input.to_string().as_bytes(),
            Some(&path),
        );
        assert_eq!(said, "", "{harness}");
    }
}

#[test]
fn an_unreadable_store_gives_the_failure_line_once_a_session() {
    let main = folder("bad-store/repo");
    project(&main);
    let b = worktree(&main, "b");
    let store = store(&b);
    fs::create_dir_all(&store).unwrap_or_else(|e| panic!("{e}"));
    fs::write(store.join("journal.jsonl"), "not json\n").unwrap_or_else(|e| panic!("{e}"));
    let (event, input) = edit_input("claude-code", &b, "rules.txt");
    let said = hook(&b, "claude-code", event, &input);
    assert!(said.contains("checks are off"), "{said}");
    assert!(said.contains("systemMessage"), "{said}");
    // Once for this session.
    assert_eq!(hook(&b, "claude-code", event, &input), "");
    // Another session hears it once too.
    let mut other = input.clone();
    other["session_id"] = json!("s2");
    assert!(hook(&b, "claude-code", event, &other).contains("checks are off"));
    // A commit whose claim fails on the store fails open too: the line,
    // never a deny.
    fs::write(b.join("free.txt"), "free, by b\n").unwrap_or_else(|e| panic!("{e}"));
    let commit = json!({
        "session_id": "s3",
        "cwd": b.to_string_lossy(),
        "tool_name": "Bash",
        "tool_input": {"command": "git commit -am x"},
    });
    let said = hook(&b, "claude-code", "PreToolUse", &commit);
    assert!(said.contains("checks are off"), "{said}");
    assert!(!is_deny("claude-code", &said), "{said}");
}

#[test]
fn input_past_the_cap_or_unreadable_in_a_crew_repository_denies_a_refusing_hook() {
    let main = folder("bad-input/repo");
    project(&main);
    let big = vec![b' '; 8 * 1024 * 1024 + 1];
    for input in [&big[..], b"{not json"] {
        let said = hook_bytes(&main, "claude-code", "PreToolUse", input, None);
        assert!(is_deny("claude-code", &said), "{said}");
        let said = hook_bytes(&main, "grok-build", "beforeShellExecution", input, None);
        assert!(is_deny("grok-build", &said), "{said}");
        // A context hook adds nothing.
        assert_eq!(hook_bytes(&main, "claude-code", "Stop", input, None), "");
    }
}

#[test]
fn studio_install_prints_a_line_per_harness_on_path_and_runs_nothing() {
    let dir = folder("studio/bin");
    let name = |p: &str| {
        if cfg!(windows) {
            format!("{p}.exe")
        } else {
            p.to_owned()
        }
    };
    // A "harness" that would leave a mark if it ran: an empty file, which
    // can't run anyway.
    fs::write(dir.join(name("claude")), "").unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join(name("grok")), "").unwrap_or_else(|e| panic!("{e}"));
    let path = dir.to_string_lossy().into_owned();
    let out = crew_with(&dir, &["studio", "install"], b"", Some(&path));
    assert!(out.status.success(), "{out:?}");
    let said = stdout(&out);
    let lines: Vec<&str> = said.lines().collect();
    assert_eq!(lines.len(), 2, "{said}");
    assert!(
        lines[0].starts_with("claude plugin install shuyi-studio"),
        "{said}"
    );
    assert!(lines[1].starts_with("grok "), "{said}");
}

#[test]
fn harness_json_is_the_matrix_and_cursor_names_grok_build() {
    let dir = folder("harness-json");
    let out = crew(&dir, &["harness", "--json"]);
    assert!(out.status.success(), "{out:?}");
    let v: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"));
    let names: Vec<&str> = v["harnesses"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|h| h["name"].as_str())
        .collect();
    assert!(
        names.contains(&"grok-build") && !names.contains(&"cursor"),
        "{names:?}"
    );
    let out = crew(&dir, &["harness", "cursor", "--json"]);
    let v: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert_eq!(v["harnesses"][0]["name"], "grok-build");
    assert_eq!(v["harnesses"].as_array().map(Vec::len), Some(1));
}

#[test]
fn origins_exclusive_ref_refuses_a_write_that_wants_it_shared() {
    let main = folder("shared-want/repo");
    let bare = project(&main);
    // Another clone, whose resources command says `own:rules.txt` is
    // exclusive, claims it: its ref is on `origin`.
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
    fs::write(two.join("rules.txt"), "one, by c\n").unwrap_or_else(|e| panic!("{e}"));
    git(&two, &["add", "rules.txt"]);
    assert!(crew(&two, &["claim", "--staged"]).status.success());
    // Here the same resource is wanted shared.
    git(
        &main,
        &["config", "alias.res", &RESOURCES.replace("true", "false")],
    );
    let b = worktree(&main, "b");
    let out = crew(&b, &["claim", "--check", "rules.txt", "--json"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let v: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(v["refused"][0]["holder"], "c", "{v}");
}

#[test]
fn a_claim_pending_whose_process_is_gone_refuses_no_check() {
    let main = folder("dead-pending/repo");
    project(&main);
    // No `origin`: nothing of the claim was published.
    git(&main, &["remote", "remove", "origin"]);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    hold_all(&a);
    assert_eq!(
        crew(&b, &["claim", "--check", "rules.txt"]).status.code(),
        Some(1)
    );
    // Its claims pending, as a claim that died before its push left them.
    let path = store(&b).join("claims.ron");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    let text = text.replace("version: 1", "version: 2").replace(
        "event: \"",
        "pending: Some((op: Claim, pid: 4000000, started: 1)), event: \"",
    );
    fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&b, &["claim", "--check", "rules.txt"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
}

/// An `origin` that never answers: a listener, kept open while the test
/// runs, that never accepts. Returns it and its URL.
fn stalled_origin() -> (std::net::TcpListener, String) {
    let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap_or_else(|e| panic!("{e}"));
    let port = listener
        .local_addr()
        .unwrap_or_else(|e| panic!("{e}"))
        .port();
    (listener, format!("git://127.0.0.1:{port}/stalled.git"))
}

#[test]
fn a_commit_whose_claim_times_out_is_denied_and_its_json_says_so() {
    let main = folder("stalled-commit/repo");
    project(&main);
    // A short network deadline, on `main`, so the worktrees have it.
    let ron = fs::read_to_string(main.join("shuyi-crew.ron")).unwrap_or_else(|e| panic!("{e}"));
    let ron = ron.replacen(
        "    land:",
        "    deadlines: (network_git_secs: 2),\n    land:",
        1,
    );
    fs::write(main.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    git(&main, &["commit", "--quiet", "-am", "deadline"]);
    let (_listener, url) = stalled_origin();
    git(&main, &["remote", "set-url", "origin", &url]);
    let b = worktree(&main, "b");
    fs::write(b.join("rules.txt"), "one, by b\n").unwrap_or_else(|e| panic!("{e}"));
    git(&b, &["add", "rules.txt"]);

    let commit = json!({
        "session_id": "s",
        "cwd": b.to_string_lossy(),
        "tool_name": "Bash",
        "tool_input": {"command": "git commit -m x"},
    });
    let said = hook(&b, "claude-code", "PreToolUse", &commit);
    assert!(is_deny("claude-code", &said), "{said}");
    let v: Value = serde_json::from_str(&said).unwrap_or_else(|e| panic!("{e}"));
    let reason = v["hookSpecificOutput"]["permissionDecisionReason"]
        .as_str()
        .unwrap_or_default();
    assert!(reason.contains("didn't answer in time"), "{said}");
    assert!(
        v["systemMessage"]
            .as_str()
            .unwrap_or_default()
            .contains("held the commit back"),
        "{said}"
    );

    let out = crew(&b, &["claim", "--staged", "--json"]);
    // A timeout is an error, not a refusal (ticket 0062).
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let v: Value = serde_json::from_str(&stdout(&out)).unwrap_or_else(|e| panic!("{e}: {out:?}"));
    assert_eq!(v["ok"], false, "{v}");
    assert_eq!(v["refused"], json!([]), "{v}");
    assert!(
        v["agent"]
            .as_str()
            .unwrap_or_default()
            .contains("Try again"),
        "{v}"
    );
}

// Shuyi Studio's Claude Code plugin (ticket 0046): its hooks file, each
// entry run as Claude Code runs it, fed Claude Code's documented input.

/// A file of the repository, read.
fn repo_file(path: &str) -> String {
    let at = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(path);
    fs::read_to_string(&at).unwrap_or_else(|e| panic!("{}: {e}", at.display()))
}

/// One hook of the plugin's hooks file: `(event, matcher, if, args, timeout)`,
/// `args` the rail's own, after git's alias: the event.
type PluginHook = (String, String, Option<String>, Vec<String>, u64);

/// The alias each hook names: git runs the plugin's `hooks/rail.sh`, which
/// runs `shuyi-crew hook claude-code <event>` or, with no `shuyi-crew`,
/// nothing (ticket 0115).
const RAIL: &str = "alias.shuyi-studio-rail=!sh \"$CLAUDE_PLUGIN_ROOT/hooks/rail.sh\"";

/// The plugin's hooks file, a hook at a time.
fn plugin_hooks() -> Vec<PluginHook> {
    let file: Value = serde_json::from_str(&repo_file("studio/hooks/claude-code.json"))
        .unwrap_or_else(|e| panic!("{e}"));
    let mut found = Vec::new();
    let events = file["hooks"]
        .as_object()
        .unwrap_or_else(|| panic!("no hooks"));
    for (event, entries) in events {
        for entry in entries.as_array().unwrap_or_else(|| panic!("{event}")) {
            let matcher = entry["matcher"].as_str().unwrap_or("").to_owned();
            for hook in entry["hooks"]
                .as_array()
                .unwrap_or_else(|| panic!("{event}"))
            {
                assert_eq!(hook["type"], "command", "{hook}");
                assert_eq!(hook["command"], "git", "exec form, through git: {hook}");
                let args: Vec<String> = hook["args"]
                    .as_array()
                    .unwrap_or_else(|| panic!("exec form: {hook}"))
                    .iter()
                    .map(|a| a.as_str().unwrap_or_default().to_owned())
                    .collect();
                assert_eq!(
                    args.get(..3),
                    Some(
                        &[
                            "-c".to_owned(),
                            RAIL.to_owned(),
                            "shuyi-studio-rail".to_owned()
                        ][..]
                    ),
                    "{hook}"
                );
                let timeout = hook["timeout"]
                    .as_u64()
                    .unwrap_or_else(|| panic!("a timeout: {hook}"));
                let condition = hook["if"].as_str().map(str::to_owned);
                found.push((
                    event.clone(),
                    matcher.clone(),
                    condition,
                    args[3..].to_vec(),
                    timeout,
                ));
            }
        }
    }
    found
}

/// `PATH` with `first` ahead of this process's own.
fn path_with(first: &Path) -> std::ffi::OsString {
    let mut dirs = vec![first.to_path_buf()];
    dirs.extend(std::env::split_paths(
        &std::env::var_os("PATH").unwrap_or_default(),
    ));
    std::env::join_paths(dirs).unwrap_or_else(|e| panic!("{e}"))
}

/// Runs one of the plugin's hooks as Claude Code would: git, its alias and
/// the plugin's rail, `path` its `PATH`; what it printed, after checking
/// it exited 0 and printed JSON or nothing.
fn rail(dir: &Path, args: &[String], input: &Value, path: &std::ffi::OsStr) -> String {
    let studio = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../studio");
    let mut child = Command::new("git")
        .args(["-c", RAIL, "shuyi-studio-rail"])
        .args(args)
        .current_dir(dir)
        .env("CLAUDE_PLUGIN_ROOT", &studio)
        .env("PATH", path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    let mut stdin = child.stdin.take().unwrap_or_else(|| panic!("no stdin"));
    let text = input.to_string();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(text.as_bytes());
    });
    let out = child.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
    let _ = writer.join();
    assert!(out.status.success(), "rail {args:?}: {out:?}");
    let said = stdout(&out);
    if !said.is_empty() {
        let v: Value = serde_json::from_str(&said).unwrap_or_else(|e| panic!("{e}: {said}"));
        assert!(v.is_object(), "{said}");
        for banned in ["\"allow\"", "\"ask\"", "updatedPermissions", "setMode"] {
            assert!(!said.contains(banned), "{banned}: {said}");
        }
    }
    said
}

/// Runs one of the plugin's hooks with this build's `shuyi-crew` first on
/// `PATH`.
fn plugin_hook(dir: &Path, args: &[String], input: &Value) -> String {
    let bin = Path::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .parent()
        .unwrap_or_else(|| panic!("no bin folder"))
        .to_path_buf();
    rail(dir, args, input, &path_with(&bin))
}

/// The folders of this process's `PATH` that hold no `shuyi-crew`.
fn path_without_crew() -> std::ffi::OsString {
    let program = format!("shuyi-crew{}", std::env::consts::EXE_SUFFIX);
    let dirs = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .filter(|d| !d.join(&program).exists())
        .collect::<Vec<_>>();
    std::env::join_paths(dirs).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn with_no_shuyi_crew_installed_every_plugin_hook_exits_0_and_says_nothing() {
    let main = folder("plugin/uninstalled");
    project(&main);
    let input = json!({
        "session_id": "s1",
        "transcript_path": "t.jsonl",
        "hook_event_name": "PreToolUse",
        "cwd": main.to_string_lossy(),
        "tool_name": "Bash",
        "tool_input": {"command": "git commit -m x"},
    });
    let path = path_without_crew();
    for (event, matcher, _, args, _) in plugin_hooks() {
        assert_eq!(rail(&main, &args, &input, &path), "", "{event} {matcher}");
    }
}

/// The rail's `PreToolUse` with a `shuyi-crew` that is the script `body`.
fn rail_with(name: &str, body: &str) -> String {
    let dir = folder(name);
    let bin = dir.join("bin");
    fs::create_dir_all(&bin).unwrap_or_else(|e| panic!("{e}"));
    let program = bin.join("shuyi-crew");
    fs::write(&program, format!("#!/bin/sh\n{body}\n")).unwrap_or_else(|e| panic!("{e}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&program, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("{e}"));
    }
    // `rail` checks the exit code: 0.
    rail(
        &dir,
        &["PreToolUse".to_owned()],
        &json!({}),
        &path_with(&bin),
    )
}

#[test]
fn a_shuyi_crew_that_exits_2_fails_no_hook_of_the_plugin() {
    let ran = std::env::temp_dir().join(format!("shuyi-crew-rail-{}", std::process::id()));
    let at = ran.to_string_lossy().replace('\\', "/");
    assert_eq!(
        rail_with("plugin/exits-2", &format!(": > '{at}'; exit 2")),
        ""
    );
    assert!(ran.is_file(), "the fake shuyi-crew didn't run");
    let _ = fs::remove_file(&ran);
}

#[test]
fn a_refusals_json_passes_the_rail_as_it_is() {
    let refusal = r#"{"hookSpecificOutput":{"permissionDecision":"deny"}}"#;
    assert_eq!(
        rail_with("plugin/refuses", &format!("echo '{refusal}'")),
        refusal
    );
}

#[test]
fn the_rail_never_hands_its_exit_code_to_shuyi_crew() {
    assert!(!repo_file("studio/hooks/rail.sh").contains("exec shuyi-crew"));
}

#[test]
fn the_plugins_hooks_file_calls_one_command_with_short_timeouts_and_never_loosens() {
    let text = repo_file("studio/hooks/claude-code.json");
    for banned in [
        "PermissionRequest",
        "\"allow\"",
        "setMode",
        "updatedPermissions",
    ] {
        assert!(!text.contains(banned), "{banned}");
    }
    let hooks = plugin_hooks();
    let find = |event: &str, matcher: &str| {
        hooks
            .iter()
            .find(|h| h.0 == event && h.1 == matcher)
            .unwrap_or_else(|| panic!("no {event} {matcher}"))
    };
    let commit = find("PreToolUse", "Bash");
    assert_eq!(commit.2.as_deref(), Some("Bash(git *)"));
    assert_eq!(commit.4, 30, "a commit's claim is pushed");
    assert_eq!(commit.3, ["PreToolUse"]);
    // Claude Code's PowerShell tool, the Bash hook's twin (ticket 0105).
    let ps = find("PreToolUse", "PowerShell");
    assert_eq!(ps.2.as_deref(), Some("PowerShell(git *)"));
    assert_eq!((&ps.3, ps.4), (&commit.3, commit.4));
    let edit = find("PreToolUse", "Edit|Write|MultiEdit|NotebookEdit");
    assert_eq!(edit.4, 5);
    assert_eq!(edit.3, ["PreToolUse"]);
    let stop = find("Stop", "");
    assert_eq!(stop.3, ["Stop"]);
    let file: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(file["modules"], json!(["./register.tsx"]));
}

#[test]
fn each_plugin_hook_fed_its_input_denies_a_held_path_records_a_free_claim_and_says_nothing_without_a_ron()
 {
    let hooks = plugin_hooks();
    let edit = |cwd: &Path, tool: &str, path: &str| {
        let input = if tool == "NotebookEdit" {
            json!({"notebook_path": path, "new_source": "x"})
        } else {
            json!({"file_path": path, "old_string": "a", "new_string": "b", "content": "b"})
        };
        json!({
            "session_id": "s1",
            "transcript_path": "t.jsonl",
            "hook_event_name": "PreToolUse",
            "permission_mode": "default",
            "cwd": cwd.to_string_lossy(),
            "tool_name": tool,
            "tool_input": input,
            "tool_use_id": "toolu_1",
        })
    };
    let shell = |tool: &str, cwd: &Path, command: &str| {
        json!({
            "session_id": "s1",
            "transcript_path": "t.jsonl",
            "hook_event_name": "PreToolUse",
            "permission_mode": "default",
            "cwd": cwd.to_string_lossy(),
            "tool_name": tool,
            "tool_input": {"command": command, "description": "commit"},
            "tool_use_id": "toolu_2",
        })
    };
    let bash = |cwd: &Path, command: &str| shell("Bash", cwd, command);
    let stop = |cwd: &Path| {
        json!({
            "session_id": "s1",
            "transcript_path": "t.jsonl",
            "hook_event_name": "Stop",
            "cwd": cwd.to_string_lossy(),
            "stop_hook_active": false,
        })
    };
    let input_for = |cwd: &Path, event: &str, matcher: &str| match (event, matcher) {
        ("PreToolUse", "Bash") => vec![bash(cwd, "git commit -m x")],
        ("PreToolUse", "PowerShell") => vec![shell(
            "PowerShell",
            cwd,
            "Set-Location .; git commit -m @'\nit's x\n'@",
        )],
        ("PreToolUse", _) => matcher
            .split('|')
            .map(|tool| edit(cwd, tool, "rules.txt"))
            .collect(),
        _ => vec![stop(cwd)],
    };

    // No shuyi-crew.ron: every hook, every input, prints nothing.
    let plain = folder("plugin/no-ron");
    git(&plain, &["init", "--quiet"]);
    for (event, matcher, _, args, _) in &hooks {
        for input in input_for(&plain, event, matcher) {
            assert_eq!(plugin_hook(&plain, args, &input), "", "{event} {matcher}");
        }
    }

    // A Crew project: `a` commits `rules.txt` through the commit hook,
    // which claims it; `b`'s edit of it is denied with the CLI's two
    // texts, and `b`'s commit of it waits (ticket 0151).
    let main = folder("plugin/repo");
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    let (.., commit, _) = hooks
        .iter()
        .find(|h| h.0 == "PreToolUse" && h.1 == "Bash")
        .unwrap_or_else(|| panic!("no commit hook"));
    fs::write(a.join("rules.txt"), "one, by a\n").unwrap_or_else(|e| panic!("{e}"));
    git(&a, &["add", "rules.txt"]);
    assert_eq!(plugin_hook(&a, commit, &bash(&a, "git commit -m x")), "");
    let claims = fs::read_to_string(store(&a).join("claims.ron")).unwrap_or_default();
    assert!(claims.contains("own:rules.txt"), "{claims}");
    for (event, matcher, _, args, _) in &hooks {
        // The sub-agent ceiling's hook checks no path: its own test
        // (ticket 0042).
        if event != "PreToolUse" || matcher == "Agent|Task" {
            continue;
        }
        let commits = matcher == "Bash" || matcher == "PowerShell";
        if commits {
            fs::write(b.join("rules.txt"), "one, by b\n").unwrap_or_else(|e| panic!("{e}"));
            git(&b, &["add", "rules.txt"]);
        }
        for input in input_for(&b, event, matcher) {
            let said = plugin_hook(&b, args, &input);
            if commits {
                assert!(
                    waits_on(&b, "claude-code", &said, "own:rules.txt"),
                    "{matcher}: {said}"
                );
                continue;
            }
            assert!(is_deny("claude-code", &said), "{matcher}: {said}");
            tells_the_user_plainly(&said);
        }
    }
    // The Stop hook on a chat with no course says nothing.
    assert_eq!(plugin_hook(&b, &["Stop".into()], &stop(&b)), "");
}

/// The plugin as it ships: its skill and its manifest. The skill's text
/// lives only under `studio/skills/conduct/` (ticket 0085), so there is no
/// copy to compare here; `conduct.rs` checks this repository's pointer.
#[test]
fn the_plugin_ships_the_conduct_skill_and_its_version_is_the_crates() {
    let skill = repo_file("studio/skills/conduct/SKILL.md").replace("\r\n", "\n");
    let front = skill
        .strip_prefix("---\n")
        .and_then(|rest| rest.split_once("\n---\n"))
        .map_or_else(
            || panic!("studio/skills/conduct/SKILL.md has no frontmatter"),
            |(front, _)| front,
        );
    assert!(
        front.lines().any(|l| l == "name: conduct"),
        "the plugin's skill is named conduct: {front}"
    );
    assert!(
        front.lines().any(|l| l
            .strip_prefix("description: ")
            .is_some_and(|d| !d.trim().is_empty())),
        "the plugin's skill has a description: {front}"
    );

    let manifest: Value = serde_json::from_str(&repo_file("studio/.claude-plugin/plugin.json"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(manifest["name"], "shuyi-studio");
    assert_eq!(manifest["license"], "MIT OR Apache-2.0");
    assert_eq!(
        manifest["version"],
        env!("CARGO_PKG_VERSION"),
        "the plugin's version moves with shuyi-crew's"
    );
    assert_eq!(manifest["network"], json!({"hosts": []}));
    assert_eq!(manifest["hooks"], "./hooks/claude-code.json");
    assert!(
        manifest["engines"]["claude-code"]
            .as_str()
            .is_some_and(|v| v.starts_with(">="))
    );
    let market: Value = serde_json::from_str(&repo_file(".claude-plugin/marketplace.json"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(market["plugins"][0]["name"], "shuyi-studio");
    // A released tag, never this checkout's folder (ticket 0117). Which
    // tag is the ticket lint's to say: it lags the crate's version between
    // a version's pull request and its tag.
    let source = &market["plugins"][0]["source"];
    assert_eq!(source["source"], "git-subdir");
    assert_eq!(source["path"], "studio");
    assert!(source["ref"].as_str().is_some_and(|r| r.starts_with('v')));
}

/// Shuyi Studio's mod registers every hook at the top of `register`
/// (ticket 0108): a hook registered in another hook's body declares `$`,
/// `e` and `next` again, which Claude Code's checker refuses on some of its
/// builds (2.1.291) and not on CI's pin. A registration is a line that
/// starts `on(`; the body of `register` is indented two spaces, so one
/// indented deeper is inside a hook.
#[test]
fn the_studio_mod_registers_every_hook_at_the_top_of_register() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../studio/hooks");
    let mut registrations = 0;
    for entry in fs::read_dir(&dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        let is_script = path
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| ext.eq_ignore_ascii_case("ts") || ext.eq_ignore_ascii_case("tsx"));
        if !is_script {
            continue;
        }
        let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{name}: {e}"));
        for (n, line) in text.lines().enumerate() {
            let code = line.trim_start();
            if !code.starts_with("on(") {
                continue;
            }
            registrations += 1;
            assert_eq!(
                name,
                "register.tsx",
                "{name}:{}: a hook is registered outside register.tsx",
                n + 1
            );
            assert_eq!(
                line.len() - code.len(),
                2,
                "{name}:{}: a hook is registered inside another hook, not at the top of `register`: {line}",
                n + 1
            );
        }
    }
    assert!(
        registrations >= 8,
        "the mod's hooks weren't found: {registrations}"
    );
}

/// Codex's `PreToolUse` input as its schema has it (`rust-v0.177.4`,
/// `pre-tool-use.command.input.schema.json`; read 2026-12-19): `Bash` and
/// `apply_patch` each put a string in `tool_input.command` (ticket 0048).
fn codex_input(cwd: &Path, tool: &str, command: &str) -> Value {
    json!({
        "session_id": "s",
        "turn_id": "t",
        "tool_use_id": "u",
        "transcript_path": null,
        "hook_event_name": "PreToolUse",
        "cwd": cwd.to_string_lossy(),
        "model": "gpt",
        "permission_mode": "default",
        "tool_name": tool,
        "tool_input": {"command": command},
    })
}

/// A patch that updates `path`, as Codex's `apply_patch` writes one.
fn codex_patch(path: &str) -> String {
    format!("*** Begin Patch\n*** Update File: {path}\n@@\n-one\n+two\n*** End Patch\n")
}

/// Ticket 0048: Codex's own input, claimed and unclaimed, through `hook
/// codex PreToolUse`: a held path's patch is denied with the CLI's words
/// and its commit waits (ticket 0151), a free one's say nothing, and without a `shuyi-crew.ron`
/// every one prints nothing; each exits 0 (`hook` checks).
#[test]
fn codexs_patch_is_denied_and_its_commit_waits_on_a_held_path_and_both_pass_on_a_free_one() {
    let main = folder("codex/repo");
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    hold_all(&a);
    let held = hook(
        &b,
        "codex",
        "PreToolUse",
        &codex_input(&b, "apply_patch", &codex_patch("rules.txt")),
    );
    assert!(is_deny("codex", &held), "{held}");
    assert!(held.contains("own:rules.txt"), "{held}");
    let free = codex_input(&b, "apply_patch", &codex_patch("free.txt"));
    assert_eq!(hook(&b, "codex", "PreToolUse", &free), "");

    fs::write(b.join("rules.txt"), "one, by b\n").unwrap_or_else(|e| panic!("{e}"));
    git(&b, &["add", "rules.txt"]);
    let commit = codex_input(&b, "Bash", "git commit -m x");
    let said = hook(&b, "codex", "PreToolUse", &commit);
    assert!(waits_on(&b, "codex", &said, "own:rules.txt"), "{said}");
    git(&b, &["restore", "--staged", "rules.txt"]);
    git(&b, &["checkout", "--", "rules.txt"]);
    fs::write(b.join("free.txt"), "free, by b\n").unwrap_or_else(|e| panic!("{e}"));
    git(&b, &["add", "free.txt"]);
    assert_eq!(hook(&b, "codex", "PreToolUse", &commit), "");
    // A Bash command that isn't a commit prints nothing.
    let status = codex_input(&b, "Bash", "git status");
    assert_eq!(hook(&b, "codex", "PreToolUse", &status), "");

    let plain = folder("codex/no-ron");
    git(&plain, &["init", "--quiet"]);
    for input in [
        codex_input(&plain, "apply_patch", &codex_patch("rules.txt")),
        codex_input(&plain, "Bash", "git commit -m x"),
    ] {
        assert_eq!(hook(&plain, "codex", "PreToolUse", &input), "");
    }
}

/// Ticket 0048: every hook in Codex's hooks file is the one line `shuyi-crew
/// hook codex <event>`, its event the one it is filed under, with a short
/// timeout, so updating `shuyi-crew` never changes the file Codex hashes for
/// its trust; none answers `allow` or `ask`.
#[test]
fn codexs_hooks_file_is_one_line_per_hook() {
    let text = repo_file("studio/hooks/codex.json");
    for banned in [
        "PermissionRequest",
        "\"allow\"",
        "\"ask\"",
        "updatedPermissions",
    ] {
        assert!(!text.contains(banned), "{banned}");
    }
    let file: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    let events = file["hooks"]
        .as_object()
        .unwrap_or_else(|| panic!("no hooks"));
    let mut matchers = Vec::new();
    for (event, entries) in events {
        for entry in entries.as_array().unwrap_or_else(|| panic!("{event}")) {
            matchers.push(entry["matcher"].as_str().unwrap_or("").to_owned());
            for hook in entry["hooks"]
                .as_array()
                .unwrap_or_else(|| panic!("{event}"))
            {
                assert_eq!(hook["type"], "command", "{hook}");
                assert_eq!(
                    hook["command"],
                    format!("shuyi-crew hook codex {event}"),
                    "the one-line form: {hook}"
                );
                assert!(
                    hook["timeout"]
                        .as_u64()
                        .is_some_and(|t| (1..=60).contains(&t)),
                    "a short timeout: {hook}"
                );
            }
        }
    }
    for needed in ["^apply_patch$", "^Bash$"] {
        assert!(
            matchers.iter().any(|m| m == needed),
            "{needed}: {matchers:?}"
        );
    }
}

/// Ticket 0048: Codex's manifest, the root `plugin.json` in the Agent
/// Plugins format, names Codex's hooks file and moves with `shuyi-crew`'s
/// version; its `mcp.json` starts `shuyi-crew mcp`.
#[test]
fn codexs_manifest_names_its_hooks_and_its_server() {
    let manifest: Value =
        serde_json::from_str(&repo_file("studio/plugin.json")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(manifest["name"], "shuyi-studio");
    assert_eq!(manifest["license"], "MIT OR Apache-2.0");
    assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(
        manifest["extensions"]["com.openai"]["hooks"],
        "./hooks/codex.json"
    );
    let claude: Value = serde_json::from_str(&repo_file("studio/.claude-plugin/plugin.json"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(manifest["version"], claude["version"]);
    let mcp: Value =
        serde_json::from_str(&repo_file("studio/mcp.json")).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        mcp["mcpServers"]["shuyi-studio"],
        json!({"type": "stdio", "command": "shuyi-crew", "args": ["mcp"]})
    );
}

/// A worker's start of `item` in `dir`'s worktree, its session `session`
/// and, when given, the `agents` its conductor's `step` records (ticket
/// 0042), as `step` would journal it.
fn start_with_agents(dir: &Path, item: &str, session: &str, agents: Option<u32>) {
    let out = crew(dir, &["journal", "start", item, "--session", session]);
    assert!(out.status.success(), "{out:?}");
    let Some(n) = agents else { return };
    let path = store(dir).join("journal.jsonl");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    let lines: Vec<String> = text
        .lines()
        .map(|l| {
            let mut v: Value = serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}"));
            if v["kind"] == "start" && v["item"] == item {
                v["agents"] = json!(n);
            }
            v.to_string()
        })
        .collect();
    fs::write(&path, lines.join("\n") + "\n").unwrap_or_else(|e| panic!("{e}"));
}

/// The agent's text of a hook's answer in any harness: a refusal's, or
/// the context it adds.
fn agent_text(said: &str) -> String {
    let v: Value = serde_json::from_str(said).unwrap_or_else(|e| panic!("{e}: {said}"));
    [
        &v["hookSpecificOutput"]["permissionDecisionReason"],
        &v["hookSpecificOutput"]["additionalContext"],
        &v["agent_message"],
        &v["additional_context"],
    ]
    .iter()
    .find_map(|t| t.as_str())
    .unwrap_or_default()
    .to_owned()
}

/// Ticket 0042: `journal --handoff` is written from the journal and the
/// claims, and kept beside the store.
#[test]
fn journal_handoff_names_the_workers_item_claims_and_next_step_from_the_store() {
    let (main, a) = conducted("handoff/repo");
    start_with_agents(&a, "0001", "agent-a", Some(1));
    fs::write(a.join("new.rs"), "// a\n").unwrap_or_else(|e| panic!("{e}"));
    git(&a, &["add", "new.rs"]);
    let out = crew(&a, &["claim", "--staged"]);
    assert!(out.status.success(), "{out:?}");
    let out = crew(&a, &["journal", "--handoff"]);
    assert!(out.status.success(), "{out:?}");
    let block = stdout(&out);
    for want in [
        "not from the chat",
        "item     0001, start E",
        "on ta",
        "agents   This item reserved one slot, yours: run no sub-agent.",
        "claims   own:new.rs",
        "last     E",
        "shuyi-crew context 0001",
    ] {
        assert!(block.contains(want), "{want}: {block}");
    }
    let kept: Vec<_> = fs::read_dir(store(&a).join("hooks"))
        .unwrap_or_else(|e| panic!("{e}"))
        .filter_map(Result::ok)
        .filter(|e| e.file_name().to_string_lossy().starts_with("handoff-"))
        .collect();
    assert_eq!(kept.len(), 1);
    // The main checkout works no item: it names the runs.
    let out = crew(&main, &["journal", "--handoff", "--as", "main"]);
    assert!(stdout(&out).contains("runs     0001 on ta"), "{out:?}");
}

/// Ticket 0042: after a compaction, Claude Code's and Codex's
/// `SessionStart` on `compact` journal it, which expires the read id, and
/// re-inject the handoff; the next gated call is refused once, then passes
/// with a fresh read. No figure of budget or usage is injected.
#[test]
fn a_compactions_session_start_reinjects_the_handoff_and_expires_the_read_id() {
    let (main, a) = conducted("compact/repo");
    start_with_agents(&a, "0001", "agent-a", Some(2));
    for harness in ["claude-code", "codex"] {
        let read = |dir: &Path| {
            let out = crew(dir, &["charter"]);
            let text = stdout(&out);
            let at = text.find("read     R").unwrap_or_else(|| panic!("{text}"));
            text[at + 9..]
                .split_whitespace()
                .next()
                .unwrap_or_default()
                .to_owned()
        };
        let r = read(&a);
        let input = |source: &str| {
            json!({
                "session_id": "s",
                "hook_event_name": "SessionStart",
                "cwd": a.to_string_lossy(),
                "source": source,
            })
        };
        assert_eq!(hook(&a, harness, "SessionStart", &input("startup")), "");
        let pre = json!({"session_id": "s", "cwd": a.to_string_lossy(), "trigger": "manual"});
        if harness == "claude-code" {
            assert_eq!(hook(&a, harness, "PreCompact", &pre), "");
        }
        let said = hook(&a, harness, "SessionStart", &input("compact"));
        let v: Value = serde_json::from_str(&said).unwrap_or_else(|e| panic!("{e}: {said}"));
        assert_eq!(v["hookSpecificOutput"]["hookEventName"], "SessionStart");
        let text = agent_text(&said);
        assert!(text.contains("was compacted (E"), "{text}");
        assert!(text.contains("item     0001"), "{text}");
        assert!(text.contains("up to 1 sub-agent at once"), "{text}");
        for banned in ["budget", "usage", "token", "%", "window"] {
            assert!(!text.to_lowercase().contains(banned), "{banned}: {text}");
        }
        // The read id from before is expired: refused once.
        let out = crew(&a, &["claim", "free.txt", "--ack", &r]);
        assert_eq!(out.status.code(), Some(3), "{harness}: {out:?}");
        let fresh = read(&a);
        let out = crew(&a, &["claim", "free.txt", "--ack", &fresh]);
        assert!(out.status.success(), "{harness}: {out:?}");
        let out = crew(&a, &["release"]);
        assert!(out.status.success(), "{out:?}");
    }
    assert_eq!(events_of(&main, "compacted").len(), 2);
}

/// Ticket 0136: the compaction's answer has the open owed lines of its own
/// checkout's branch, within a bound; a worker's has none of the
/// conductor's, whether it hooks from its worktree or, as a sub-agent, from
/// the conductor's checkout; and with nothing owed it is as it was.
#[test]
fn a_compactions_answer_says_what_its_own_chat_owes_and_no_other() {
    let (main, a) = conducted("owed/repo");
    start_with_agents(&a, "0001", "agent-a", None);
    let compact = |cwd: &Path, agent: Option<&str>| {
        let mut input = json!({
            "session_id": "s",
            "hook_event_name": "SessionStart",
            "cwd": cwd.to_string_lossy(),
            "source": "compact",
        });
        if let Some(agent) = agent {
            input["agent_id"] = json!(agent);
        }
        agent_text(&hook(cwd, "claude-code", "SessionStart", &input))
    };
    let owe = |dir: &Path, what: &str| {
        let args = ["--what", what, "--to", "user", "--due", "after-compaction"];
        let out = crew(dir, &[&["journal", "owe"][..], &args].concat());
        assert!(out.status.success(), "{out:?}");
        stdout(&out)
    };
    assert!(!compact(&main, None).contains("owe"), "nothing is owed");

    let mine = owe(&main, "the conductor's report");
    let theirs = owe(&a, "the worker's note");
    let worker = compact(&a, None);
    assert!(worker.contains("the worker's note"), "{worker}");
    assert!(!worker.contains("the conductor's report"), "{worker}");
    let worker = compact(&main, Some("agent-a"));
    assert!(worker.contains("the worker's note"), "{worker}");
    assert!(!worker.contains("the conductor's report"), "{worker}");
    // That was the worker's compaction: the conductor's line isn't due.
    let status = stdout(&crew(&main, &["status"]));
    assert!(
        status.contains(&format!("{theirs} to user, due now")),
        "{status}"
    );
    assert!(
        status.contains(&format!("{mine} to user, after-compaction")),
        "{status}"
    );

    // Nor is it for a sub-agent whose handle nobody recorded: its compaction
    // isn't the conductor's, and it is told nothing of what that owes.
    let marks = events_of(&main, "compacted").len();
    let stranger = compact(&main, Some("agent-z"));
    assert!(!stranger.contains("the conductor's report"), "{stranger}");
    assert_eq!(events_of(&main, "compacted").len(), marks);

    for n in 0..40 {
        owe(&main, &format!("promise {n}: {}", "x".repeat(100)));
    }
    let said = compact(&main, None);
    assert!(
        said.contains("due now, to the user: the conductor's report"),
        "{said}"
    );
    let at = said.find("This chat still owes").unwrap_or(0);
    assert!(at > 0 && said[at..].len() <= 2048, "{}", said[at..].len());
    let shown = said[at..].matches("owe --kept E").count();
    assert!(
        said.contains(&format!("and {} more: `shuyi-crew status`", 41 - shown)),
        "{said}"
    );

    // A store it can't read: exit 0 and nothing of what is owed, only the
    // word, once a session, that the checks are off. A folder of no
    // project: nothing.
    let journal = store(&main).join("journal.jsonl");
    fs::write(&journal, "not a journal\n{}\n").unwrap_or_else(|e| panic!("{e}"));
    let input =
        |cwd: &Path| json!({"session_id": "t", "cwd": cwd.to_string_lossy(), "source": "compact"});
    let said = hook(&main, "claude-code", "SessionStart", &input(&main));
    assert!(
        said.contains("checks are off") && !said.contains("owes"),
        "{said}"
    );
    assert_eq!(
        hook(&main, "claude-code", "SessionStart", &input(&main)),
        ""
    );
    let bare = outside("owed");
    assert_eq!(
        hook(&bare, "claude-code", "SessionStart", &input(&bare)),
        ""
    );
}

/// A Crew project whose every command writes `ran` and fails, so a hook
/// that ran one shows it.
fn trap_project(dir: &Path) {
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    identity(dir);
    let trap = "echo x > ran && exit 1";
    let one = "echo {id} > ran && exit 1";
    let ids = "echo {ids} > ran && exit 1";
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: {trap:?},\n        \
         footprint: {one:?},\n        conflicts: {ids:?},\n        \
         resources: Some({trap:?}),\n        brief: Some({trap:?}),\n        \
         charter: Some({trap:?}),\n        checks: [{trap:?}],\n    ),\n    \
         land: (to: LocalMain),\n)\n"
    );
    fs::write(dir.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join(".gitignore"), "ran\n").unwrap_or_else(|e| panic!("{e}"));
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
}

/// Ticket 0042, Grok Build's form: `preCompact` records the compaction,
/// the next `postToolUse` re-injects once and the one after says nothing;
/// a `postToolUse` with nothing recorded runs no project command.
#[test]
fn grok_builds_post_tool_use_reinjects_once_after_a_pre_compact_and_runs_no_command() {
    let dir = folder("grok-compact/repo");
    trap_project(&dir);
    git(&dir, &["switch", "--quiet", "-c", "tw"]);
    let out = crew(&dir, &["journal", "start", "0001"]);
    assert!(out.status.success(), "{out:?}");
    let _ = fs::remove_file(dir.join("ran"));
    let input = json!({
        "conversation_id": "c1",
        "hook_event_name": "postToolUse",
        "workspace_roots": [dir.to_string_lossy()],
        "tool_name": "Shell",
    });
    assert_eq!(hook(&dir, "grok-build", "postToolUse", &input), "");
    assert!(!dir.join("ran").exists(), "a postToolUse ran a command");
    assert_eq!(hook(&dir, "grok-build", "preCompact", &input), "");
    let said = hook(&dir, "grok-build", "postToolUse", &input);
    let v: Value = serde_json::from_str(&said).unwrap_or_else(|e| panic!("{e}: {said}"));
    let text = v["additional_context"].as_str().unwrap_or_default();
    assert!(text.contains("was compacted (E"), "{said}");
    assert!(text.contains("item     0001, start E"), "{said}");
    assert_eq!(hook(&dir, "grok-build", "postToolUse", &input), "");
    // Another conversation's record is its own.
    let other = json!({"conversation_id": "c2", "workspace_roots": [dir.to_string_lossy()]});
    assert_eq!(hook(&dir, "grok-build", "postToolUse", &other), "");
    assert!(!dir.join("ran").exists(), "a compaction hook ran a command");
    assert_eq!(events_of(&dir, "compacted").len(), 1);
}

/// Ticket 0042: with `agents: 1` the sub-agent hook refuses a worker's
/// spawn with the brief's sentence, in each harness's form; with 2, one
/// sub-agent runs, a second is refused until the first stops. A conductor's
/// worker is found by its session handle when its hooks' `cwd` is the main
/// checkout.
#[test]
fn the_sub_agent_hook_refuses_a_spawn_past_the_items_agents_less_one() {
    let (main, a) = conducted("ceiling/repo");
    start_with_agents(&a, "0001", "agent-a", Some(1));
    let spawn = |harness: &str, cwd: &Path, agent: Option<&str>, id: &str| {
        let (event, tool) = match harness {
            "claude-code" => ("PreToolUse", "Agent"),
            "codex" => ("PreToolUse", "spawn_agent"),
            _ => ("subagentStart", ""),
        };
        let mut input = json!({
            "session_id": "s",
            "conversation_id": "s",
            "hook_event_name": event,
            "cwd": cwd.to_string_lossy(),
            "tool_name": tool,
            "tool_use_id": id,
            "tool_input": {"prompt": "x", "subagent_type": "general-purpose"},
            "subagent_id": id,
        });
        if let Some(agent) = agent {
            input["agent_id"] = json!(agent);
        }
        hook(cwd, harness, event, &input)
    };
    for harness in ["claude-code", "codex", "grok-build"] {
        let said = spawn(harness, &a, None, "t1");
        assert!(is_deny(harness, &said), "{harness}: {said}");
        let text = agent_text(&said);
        assert!(
            text.starts_with("This item reserved one slot, yours: run no sub-agent."),
            "{text}"
        );
    }
    // From the conductor's checkout, by the worker's handle.
    let said = spawn("claude-code", &main, Some("agent-a"), "t2");
    assert!(is_deny("claude-code", &said), "{said}");
    // The conductor itself, or a session with no start, has no ceiling.
    assert_eq!(spawn("claude-code", &main, None, "t3"), "");

    // agents: 2 on another worker: one at a time.
    let c = worktree(&main, "tc");
    start_with_agents(&c, "0002", "agent-c", Some(2));
    assert_eq!(spawn("claude-code", &c, None, "u1"), "");
    let started = json!({"session_id": "s", "cwd": c.to_string_lossy(), "agent_id": "child-1", "agent_type": "general-purpose"});
    assert_eq!(hook(&c, "claude-code", "SubagentStart", &started), "");
    let said = spawn("claude-code", &c, None, "u2");
    assert!(is_deny("claude-code", &said), "{said}");
    assert!(agent_text(&said).contains("1 runs now"), "{said}");
    assert_eq!(hook(&c, "claude-code", "SubagentStop", &started), "");
    assert_eq!(spawn("claude-code", &c, None, "u3"), "");
    // Grok Build's own start and stop, keyed by the sub-agent's id.
    let said = spawn("grok-build", &c, None, "g1");
    assert!(is_deny("grok-build", &said), "{said}");
    let stop = json!({"conversation_id": "s", "cwd": c.to_string_lossy(), "subagent_id": "u3"});
    assert_eq!(hook(&c, "claude-code", "SubagentStop", &stop), "");
    assert_eq!(spawn("grok-build", &c, None, "g2"), "");
    let stop = json!({"conversation_id": "s", "cwd": c.to_string_lossy(), "subagent_id": "g2"});
    assert_eq!(hook(&c, "grok-build", "subagentStop", &stop), "");
    assert_eq!(spawn("codex", &c, None, "x1"), "");
}

/// Ticket 0042: the plugin's hooks file has the compaction and ceiling
/// hooks, and the Codex and Grok Build files each call `shuyi-crew hook
/// <harness> <event>` for an event that command takes.
#[test]
fn the_compaction_and_ceiling_hooks_are_in_each_harnesss_file() {
    let hooks = plugin_hooks();
    let find = |event: &str, matcher: &str| {
        hooks
            .iter()
            .find(|h| h.0 == event && h.1 == matcher)
            .unwrap_or_else(|| panic!("no {event} {matcher}"))
    };
    assert_eq!(find("PreToolUse", "Agent|Task").3, ["PreToolUse"]);
    assert_eq!(find("SessionStart", "compact").3, ["SessionStart"]);
    assert_eq!(find("PreCompact", "").3, ["PreCompact"]);
    assert_eq!(find("SubagentStart", "").3, ["SubagentStart"]);
    assert_eq!(find("SubagentStop", "").3, ["SubagentStop"]);
    for (file, harness) in [
        ("studio/hooks/codex.json", "codex"),
        ("studio/hooks/grok-build.json", "grok-build"),
    ] {
        let v: Value = serde_json::from_str(&repo_file(file)).unwrap_or_else(|e| panic!("{e}"));
        let events = v["hooks"].as_object().unwrap_or_else(|| panic!("{file}"));
        assert!(!events.is_empty(), "{file}");
        for (event, entries) in events {
            assert!(
                EVERY_EVENT.contains(&(harness, event.as_str())),
                "{file}: {event}"
            );
            for entry in entries.as_array().unwrap_or_else(|| panic!("{file}")) {
                let commands: Vec<&Value> = match entry["hooks"].as_array() {
                    Some(inner) => inner.iter().map(|h| &h["command"]).collect(),
                    None => vec![&entry["command"]],
                };
                for command in commands {
                    assert_eq!(
                        command.as_str(),
                        Some(format!("shuyi-crew hook {harness} {event}").as_str()),
                        "{file}"
                    );
                }
            }
        }
    }
}

// Shuyi Studio for Grok Build (ticket 0049): its manifest and hooks file,
// and each claim hook fed the input its docs state (2026-12-20), in the
// Agents Window's and the editor's form and in `grok`'s.

/// Runs `hook <harness> <event>` in `dir` with `input` and `env` set; what
/// it printed, after checking it exited 0 and printed JSON or nothing.
fn hook_env(dir: &Path, harness: &str, event: &str, input: &Value, env: &[(&str, &str)]) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
    command
        .args(["hook", harness, event])
        .current_dir(dir)
        .env_remove("GROK_HOOK_EVENT")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    for (k, v) in env {
        command.env(k, v);
    }
    let mut child = command
        .spawn()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    let mut stdin = child.stdin.take().unwrap_or_else(|| panic!("no stdin"));
    let text = input.to_string();
    let writer = std::thread::spawn(move || {
        let _ = stdin.write_all(text.as_bytes());
    });
    let out = child.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
    let _ = writer.join();
    assert!(out.status.success(), "hook {harness} {event}: {out:?}");
    let said = stdout(&out);
    if !said.is_empty() {
        let v: Value = serde_json::from_str(&said).unwrap_or_else(|e| panic!("{e}: {said}"));
        assert!(v.is_object(), "{said}");
        for banned in [
            "\"allow\"",
            "\"ask\"",
            "updated_input",
            "updatedPermissions",
        ] {
            assert!(!said.contains(banned), "{banned}: {said}");
        }
    }
    said
}

/// Grok Build's refusal in both its forms: `permission` for the Agents
/// Window and the editor, `decision` for `grok`, each with the CLI's text.
fn is_grok_deny(said: &str) -> bool {
    let v: Value = serde_json::from_str(said).unwrap_or(Value::Null);
    v["permission"] == "deny"
        && v["decision"] == "deny"
        && v["user_message"].as_str().is_some_and(|s| !s.is_empty())
        && v["agent_message"].as_str().is_some_and(|s| !s.is_empty())
        && v["reason"] == v["agent_message"]
}

/// The Agents Window's input of `event` (its hooks docs, 2026-12-20): the
/// fields every hook gets, then the event's own.
fn grok_input(event: &str, cwd: &Path, own: &Value) -> Value {
    let cwd = cwd.to_string_lossy();
    let mut v = json!({
        "conversation_id": "c-0049",
        "generation_id": "g-1",
        "model": "grok-4.7",
        "hook_event_name": event,
        "cursor_version": "3.34.0",
        "workspace_roots": [cwd],
        "user_email": null,
        "transcript_path": null,
        "cwd": cwd,
    });
    for (k, x) in own.as_object().into_iter().flatten() {
        v[k] = x.clone();
    }
    v
}

/// `grok`'s input of a tool event (its Terminal UI hooks docs,
/// 2026-12-20): camelCase, with no `conversation_id`.
fn grok_tui_input(cwd: &Path, tool: &str, tool_input: &Value) -> Value {
    json!({
        "hookEventName": "PreToolUse",
        "sessionId": "t-0049",
        "cwd": cwd.to_string_lossy(),
        "workspaceRoot": cwd.to_string_lossy(),
        "toolName": tool,
        "toolInput": tool_input,
    })
}

#[test]
fn grok_builds_claim_hooks_refuse_a_held_write_and_pass_the_rest_a_held_commit_a_wait() {
    let main = folder("grok/repo");
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    hold_all(&a);
    let shell = |command: &str| {
        grok_input(
            "beforeShellExecution",
            &b,
            &json!({"command": command, "sandbox": false}),
        )
    };
    let write = |path: &str| {
        grok_input(
            "preToolUse",
            &b,
            &json!({"tool_name": "Write", "tool_use_id": "tu-1", "tool_input": {"file_path": path, "contents": "x"}}),
        )
    };
    // Another command, and a commit of nothing held: untouched.
    for command in ["git status", "cargo test", "echo git commit"] {
        assert_eq!(
            hook_env(
                &b,
                "grok-build",
                "beforeShellExecution",
                &shell(command),
                &[]
            ),
            "",
            "{command}"
        );
    }
    // A write: the held path refused with the CLI's words, the free one
    // passes; in `grok`'s camelCase too.
    let said = hook_env(&b, "grok-build", "preToolUse", &write("rules.txt"), &[]);
    assert!(is_grok_deny(&said), "{said}");
    assert!(said.contains("own:rules.txt"), "{said}");
    assert_eq!(
        hook_env(&b, "grok-build", "preToolUse", &write("free.txt"), &[]),
        ""
    );
    let tui = grok_tui_input(&b, "Write", &json!({"file_path": "rules.txt"}));
    let env = [("GROK_HOOK_EVENT", "PreToolUse")];
    assert!(is_grok_deny(&hook_env(
        &b,
        "grok-build",
        "preToolUse",
        &tui,
        &env
    )));
    let tui = grok_tui_input(&b, "Write", &json!({"file_path": "free.txt"}));
    assert_eq!(hook_env(&b, "grok-build", "preToolUse", &tui, &env), "");
    // A commit staging the held path: it waits.
    fs::write(b.join("rules.txt"), "one, by b\n").unwrap_or_else(|e| panic!("{e}"));
    git(&b, &["add", "rules.txt"]);
    let said = hook_env(
        &b,
        "grok-build",
        "beforeShellExecution",
        &shell("git commit -m x"),
        &[],
    );
    assert!(waits_on(&b, "grok-build", &said, "own:rules.txt"), "{said}");
    // The same in a repository without a `shuyi-crew.ron`: nothing at all.
    let plain = folder("grok/plain");
    git(&plain, &["init", "--quiet"]);
    fs::write(plain.join("rules.txt"), "x\n").unwrap_or_else(|e| panic!("{e}"));
    git(&plain, &["add", "rules.txt"]);
    for (event, input) in [
        (
            "beforeShellExecution",
            grok_input(
                "beforeShellExecution",
                &plain,
                &json!({"command": "git commit -m x"}),
            ),
        ),
        (
            "preToolUse",
            grok_input(
                "preToolUse",
                &plain,
                &json!({"tool_name": "Write", "tool_input": {"file_path": "rules.txt"}}),
            ),
        ),
        (
            "preToolUse",
            grok_tui_input(&plain, "Write", &json!({"file_path": "rules.txt"})),
        ),
    ] {
        assert_eq!(
            hook_env(&plain, "grok-build", event, &input, &[]),
            "",
            "{event}"
        );
    }
}

/// `grok` runs Claude Code's plugins too (its docs, 2026-12-20): there the
/// Claude Code plugin's hook says nothing, so one call gets one refusal,
/// the Grok Build plugin's.
#[test]
fn under_grok_the_claude_code_hook_says_nothing_so_a_held_write_is_refused_once() {
    let main = folder("grok-twice/repo");
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    hold_all(&a);
    let (event, claude) = edit_input("claude-code", &b, "rules.txt");
    // Claude Code's own call is refused, as ever.
    assert!(is_deny(
        "claude-code",
        &hook_env(&b, "claude-code", event, &claude, &[])
    ));
    // Run by `grok`: its environment, or its camelCase input, says so.
    let env = [("GROK_HOOK_EVENT", "PreToolUse")];
    assert_eq!(hook_env(&b, "claude-code", event, &claude, &env), "");
    let tui = grok_tui_input(&b, "Edit", &json!({"file_path": "rules.txt"}));
    assert_eq!(hook_env(&b, "claude-code", event, &tui, &[]), "");
    let tui = grok_tui_input(&b, "Write", &json!({"file_path": "rules.txt"}));
    let grok = hook_env(&b, "grok-build", "preToolUse", &tui, &env);
    assert!(is_grok_deny(&grok), "{grok}");
}

/// Ticket 0049: Grok Build's manifest names its own hooks file and no MCP
/// server; each harness's hooks file is named by its own manifest alone,
/// and each command names its own harness; the claim rail is there, each
/// hook with a short timeout; no file the plugin runs names a project's
/// `.claude/settings.json`.
#[test]
fn grok_builds_manifest_names_its_hooks_alone_and_the_claim_rail_is_in_it() {
    let manifest: Value = serde_json::from_str(&repo_file("studio/.cursor-plugin/plugin.json"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(manifest["name"], "shuyi-studio");
    assert_eq!(manifest["license"], "MIT OR Apache-2.0");
    assert_eq!(manifest["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(manifest["hooks"], "./hooks/grok-build.json");
    // Present, so Grok Build doesn't find Codex's `mcp.json` (its plugins
    // reference: a manifest's field replaces discovery), and empty.
    assert_eq!(manifest["mcpServers"], json!([]));
    // Each hooks file, named by its own manifest only.
    let manifests = [
        ("studio/.claude-plugin/plugin.json", "claude-code.json"),
        ("studio/plugin.json", "codex.json"),
        ("studio/.cursor-plugin/plugin.json", "grok-build.json"),
    ];
    for (file, own) in manifests {
        let text = repo_file(file);
        for (_, other) in manifests {
            assert_eq!(text.contains(other), other == own, "{file} and {other}");
        }
    }
    let text = repo_file("studio/hooks/grok-build.json");
    let file: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(file["version"], 1);
    for banned in ["\"allow\"", "\"ask\"", "failClosed", "grok-build.json"] {
        assert!(!text.contains(banned), "{banned}");
    }
    let mut rail = Vec::new();
    for (event, entries) in file["hooks"].as_object().into_iter().flatten() {
        for entry in entries.as_array().into_iter().flatten() {
            assert_eq!(
                entry["command"],
                format!("shuyi-crew hook grok-build {event}"),
                "{entry}"
            );
            assert!(
                entry["timeout"]
                    .as_u64()
                    .is_some_and(|t| (1..=30).contains(&t)),
                "a short timeout: {entry}"
            );
            rail.push((event.clone(), entry["matcher"].as_str().map(str::to_owned)));
        }
    }
    assert!(
        rail.contains(&("beforeShellExecution".to_owned(), None)),
        "{rail:?}"
    );
    assert!(
        rail.contains(&("preToolUse".to_owned(), Some("Write".to_owned()))),
        "{rail:?}"
    );
    // What the plugin runs or reads names no project settings file.
    let studio = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../studio");
    let mut stack = vec![studio];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap_or_else(|e| panic!("{e}")) {
            let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
            if path.is_dir() {
                if path.file_name().is_some_and(|n| n != "node_modules") {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|x| x != "md") {
                let text = fs::read_to_string(&path).unwrap_or_default();
                assert!(!text.contains(".claude/settings"), "{}", path.display());
            }
        }
    }
}

/// Ticket 0049: `harness grok-build --json` has the row's cells as the
/// report and the docs read on the day give them, each dated.
#[test]
fn grok_builds_row_has_its_title_and_dated_cells() {
    let dir = outside("grok-row");
    let out = crew(&dir, &["harness", "grok-build", "--json"]);
    assert!(out.status.success(), "{out:?}");
    let all: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| panic!("{e}"));
    let row = &all["harnesses"][0];
    assert_eq!(row["title"], "Grok Build (Cursor)", "{all}");
    let cell = |name: &str| {
        row["rows"]
            .as_array()
            .into_iter()
            .flatten()
            .find(|r| r["row"] == name)
            .map_or_else(|| panic!("no {name}"), |r| r["cell"].clone())
    };
    let spawn = cell("RefuseSubagentSpawn");
    assert!(
        spawn["Known"]
            .as_str()
            .is_some_and(|s| s.contains("`subagentStart`") && s.contains("2026-12-20")),
        "{spawn}"
    );
    // Not seen in a real surface yet: still to verify, and dated.
    for name in [
        "ClaimOnWrite",
        "RehydrateAfterCompaction",
        "UnansweredPermissionPrompt",
        "ReportsWaitingForInput",
        "ListAndStopSessions",
    ] {
        let c = cell(name);
        assert!(c["ToVerify"].is_string(), "{name}: {c}");
    }
    for name in [
        "ClaimOnWrite",
        "UnansweredPermissionPrompt",
        "ReportsWaitingForInput",
        "ListAndStopSessions",
    ] {
        let c = cell(name);
        assert!(
            c["ToVerify"]
                .as_str()
                .is_some_and(|s| s.contains("2026-12-")),
            "{name}: {c}"
        );
    }
}

// ---- How many git processes a hook starts (ticket 0196) -------------------

/// Runs `harness`'s hook of `event` in `dir` with `input`, traced.
fn traced(dir: &Path, name: &str, harness: &str, event: &str, input: &Value) -> Trace {
    let trace = Trace::new(&dir.with_file_name(format!("trace-{name}")));
    let mut child = trace
        .on(&mut Command::new(env!("CARGO_BIN_EXE_shuyi-crew")))
        .args(["hook", harness, event])
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    let mut stdin = child.stdin.take().unwrap_or_else(|| panic!("no stdin"));
    stdin
        .write_all(input.to_string().as_bytes())
        .unwrap_or_else(|e| panic!("{e}"));
    drop(stdin);
    let out = child.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
    assert!(out.status.success(), "{out:?}");
    assert_eq!(stdout(&out), "", "{out:?}");
    trace
}

// Guard of ticket 0196: a user pays for these at every edit and commit.
#[test]
fn an_edits_and_a_commits_hook_start_no_more_git_processes_than_their_limits() {
    let main = folder("count/repo");
    project(&main);
    // The fixture's `resources` command runs git itself.
    without_resources(&main);
    // No `origin`: with one, each check also fetches its claims.
    git(&main, &["remote", "remove", "origin"]);
    let a = worktree(&main, "a");

    let (event, input) = edit_input("claude-code", &a, &a.join("free.txt").to_string_lossy());
    traced(&a, "edit", "claude-code", event, &input).assert_own("an edit's hook", 2);

    let command = |line: &str| {
        json!({
            "session_id": "s1",
            "hook_event_name": "PreToolUse",
            "cwd": a.to_string_lossy(),
            "tool_name": "Bash",
            "tool_input": {"command": line},
        })
    };
    traced(&a, "shell", "claude-code", "PreToolUse", &command("ls"))
        .assert_own("a shell call's hook", 1);

    fs::write(a.join("free.txt"), "changed\n").unwrap_or_else(|e| panic!("{e}"));
    let commit = command("git commit -am x");
    traced(&a, "commit", "claude-code", "PreToolUse", &commit).assert_own("a commit's hook", 5);
}

/// `dir`'s `shuyi-crew.ron` without its `resources` command, committed.
fn without_resources(dir: &Path) {
    let ron = fs::read_to_string(dir.join("shuyi-crew.ron")).unwrap_or_else(|e| panic!("{e}"));
    let ron = ron.replace("resources: Some(\"git res\"),", "");
    fs::write(dir.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    git(dir, &["commit", "--quiet", "--all", "-m", "no resources"]);
}

// Ticket 0196: `git status` runs the user's `core.fsmonitor` command, which
// may switch branch, so the commit's hook claims for the branch after it
// (CodeRabbit on PR #148).
#[test]
fn a_commits_claim_is_the_branchs_that_git_status_left_checked_out() {
    let main = folder("status-moves/repo");
    project(&main);
    without_resources(&main);
    let a = worktree(&main, "before");
    git(&a, &["branch", "after"]);
    fs::write(a.join("free.txt"), "changed\n").unwrap_or_else(|e| panic!("{e}"));
    git(
        &main,
        &[
            "config",
            "core.fsmonitor",
            "git symbolic-ref HEAD refs/heads/after; false",
        ],
    );
    let bash = bash_in(&a, "git commit -am x");
    assert_eq!(hook(&a, "claude-code", "PreToolUse", &bash), "");
    git(&main, &["config", "--unset", "core.fsmonitor"]);
    assert_eq!(git(&a, &["symbolic-ref", "--short", "HEAD"]), "after");
    let claims = events_of(&main, "claim");
    assert_ne!(claims, [] as [Value; 0]);
    assert!(claims.iter().all(|e| e["branch"] == "after"), "{claims:#?}");
}

// Ticket 0196: one edit of two worktrees asks for the second's branch after
// the first's `resources` command, which may have moved it (CodeRabbit on
// PR #148).
#[test]
fn an_edit_of_two_worktrees_reads_the_seconds_branch_after_the_firsts_command() {
    let main = folder("two-roots/repo");
    project(&main);
    let b = worktree(&main, "b");
    without_resources(&b);
    let patch = format!(
        "*** Begin Patch\n*** Update File: free.txt\n@@\n-a\n+b\n*** Update File: {}\n@@\n-a\n+b\n*** End Patch\n",
        b.join("free.txt").to_string_lossy()
    );
    let input = json!({
        "session_id": "s",
        "hook_event_name": "PreToolUse",
        "cwd": main.to_string_lossy(),
        "tool_name": "apply_patch",
        "tool_input": {"command": ["apply_patch", patch]},
    });
    let own = traced(&main, "two-roots", "codex", "PreToolUse", &input).own();
    let command = own
        .iter()
        .rposition(|l| l == "res")
        .unwrap_or_else(|| panic!("the command didn't run: {own:#?}"));
    let after = own[command..]
        .iter()
        .filter(|l| *l == "rev-parse HEAD --abbrev-ref=loose HEAD")
        .count();
    assert_eq!(after, 2, "each worktree's own: {own:#?}");
}

// ---- A merge claims only the branch's own paths (ticket 0145) -------------

/// A merge of `main` stopped in the worktree of `b`, on a conflict in
/// `free.txt`, the one path `b` changed. `main` also changed `rules.txt`,
/// added `new.rs` and `plain.txt`, and deleted `sub/keep.txt`; the run `a`
/// holds the first two. Returns the main checkout and `b`.
fn stopped_merge(name: &str) -> (PathBuf, PathBuf) {
    let main = folder(&format!("merge-{name}/repo"));
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    hold_all(&a);
    for (file, text) in [
        ("rules.txt", "one, by main\n"),
        ("new.rs", "// main\n"),
        ("plain.txt", "main\n"),
        ("free.txt", "free, by main\n"),
    ] {
        fs::write(main.join(file), text).unwrap_or_else(|e| panic!("{e}"));
    }
    fs::remove_file(main.join("sub/keep.txt")).unwrap_or_else(|e| panic!("{e}"));
    git(&main, &["add", "--all"]);
    git(&main, &["commit", "--quiet", "-m", "main's own"]);
    fs::write(b.join("free.txt"), "free, by b\n").unwrap_or_else(|e| panic!("{e}"));
    git(&b, &["commit", "--quiet", "-am", "b's own"]);
    let out = Command::new("git")
        .args(["merge", "--quiet", "main"])
        .current_dir(&b)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert_eq!(out.status.code(), Some(1), "a conflict: {out:?}");
    (main, b)
}

/// Resolves the conflict on `free.txt` in `b` to `text`, staged.
fn resolve(b: &Path, text: &str) {
    fs::write(b.join("free.txt"), text).unwrap_or_else(|e| panic!("{e}"));
    git(b, &["add", "free.txt"]);
}

/// What the hook says to the Bash `command` in `dir`.
fn said_to(dir: &Path, command: &str) -> String {
    hook(dir, "claude-code", "PreToolUse", &bash_in(dir, command))
}

/// The journal's events of branch `b`.
fn journaled_of_b(main: &Path) -> Vec<Value> {
    fs::read_to_string(store(main).join("journal.jsonl"))
        .unwrap_or_default()
        .lines()
        .filter_map(|l| serde_json::from_str::<Value>(l).ok())
        .filter(|e| e["branch"] == "b")
        .collect()
}

#[test]
fn a_merges_commit_claims_the_resolved_path_and_none_the_merge_brought() {
    for (name, command) in [
        ("hook", Some("git commit --no-edit")),
        // It commits the same index (ticket 0200).
        ("continue", Some("git merge --continue")),
        ("staged", None),
    ] {
        let (main, b) = stopped_merge(name);
        resolve(&b, "free, by both\n");
        if let Some(command) = command {
            assert_eq!(said_to(&b, command), "");
        } else {
            let out = crew(&b, &["claim", "--staged"]);
            assert!(out.status.success(), "{out:?}");
        }
        let own = journaled_of_b(&main);
        assert_eq!(own.len(), 1, "{own:#?}");
        assert_eq!(own[0]["kind"], "claim", "{own:#?}");
        assert_eq!(own[0]["resources"], json!(["path:free.txt"]), "{own:#?}");
        git(&b, &["commit", "--quiet", "--no-edit"]);
    }
}

#[test]
fn a_conflict_resolved_to_the_merged_branchs_version_claims_nothing() {
    let (main, b) = stopped_merge("theirs");
    // Unresolved, it is still the branch's.
    let out = crew(&b, &["claim", "--check", "free.txt"]);
    assert!(out.status.success(), "{out:?}");
    resolve(&b, "free, by main\n");
    assert_eq!(said_to(&b, "git commit --no-edit"), "");
    let out = crew(&b, &["claim", "--staged"]);
    assert!(out.status.success(), "{out:?}");
    assert!(stdout(&out).contains("nothing to claim"), "{out:?}");
    let own = journaled_of_b(&main);
    assert_eq!(own, [] as [Value; 0], "{own:#?}");
}

#[test]
fn a_path_staged_with_the_merged_content_and_another_mode_is_claimed() {
    for (name, direct) in [("mode-hook", false), ("mode-staged", true)] {
        let (main, b) = stopped_merge(name);
        resolve(&b, "free, by main\n");
        // The index alone holds the mode, on every platform.
        git(&b, &["config", "core.fileMode", "false"]);
        git(&b, &["update-index", "--chmod=+x", "plain.txt"]);
        if direct {
            let out = crew(&b, &["claim", "--staged"]);
            assert!(out.status.success(), "{out:?}");
        } else {
            assert_eq!(said_to(&b, "git commit --no-edit"), "");
        }
        let own = journaled_of_b(&main);
        assert_eq!(own.len(), 1, "{own:#?}");
        assert_eq!(own[0]["resources"], json!(["path:plain.txt"]), "{own:#?}");
    }
}

#[test]
fn a_merge_still_waits_on_the_branchs_own_change_to_a_held_path() {
    let (_, b) = stopped_merge("held");
    resolve(&b, "free, by both\n");
    // Changed on top of what the merge staged: `git commit -a` takes it.
    fs::write(b.join("rules.txt"), "one, by b\n").unwrap_or_else(|e| panic!("{e}"));
    let said = said_to(&b, "git commit -a --no-edit");
    assert!(
        waits_on(&b, "claude-code", &said, "own:rules.txt"),
        "{said}"
    );
    // Staged.
    git(&b, &["add", "rules.txt"]);
    let said = said_to(&b, "git commit --no-edit");
    assert!(
        waits_on(&b, "claude-code", &said, "own:rules.txt"),
        "{said}"
    );
    let out = crew(&b, &["claim", "--staged"]);
    assert!(out.status.success(), "{out:?}");
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(
        waits_on(&b, "claude-code", &said, "own:rules.txt"),
        "{said}"
    );
}

/// `git merge --continue` commits the index as `git commit` does; an
/// abort and a merge of a branch claim nothing (ticket 0200).
#[test]
fn a_merge_continued_over_a_held_path_waits_and_an_abort_claims_nothing() {
    let main = folder("merge-continue-held/repo");
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    hold_all(&a);
    // Both sides change `rules.txt`, which `a` holds: the conflict is in it.
    fs::write(main.join("rules.txt"), "one, by main\n").unwrap_or_else(|e| panic!("{e}"));
    git(&main, &["commit", "--quiet", "-am", "main's own"]);
    fs::write(b.join("rules.txt"), "one, by b\n").unwrap_or_else(|e| panic!("{e}"));
    git(&b, &["commit", "--quiet", "-am", "b's own"]);
    let out = Command::new("git")
        .args(["merge", "--quiet", "main"])
        .current_dir(&b)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert_eq!(out.status.code(), Some(1), "a conflict: {out:?}");
    fs::write(b.join("rules.txt"), "one, by both\n").unwrap_or_else(|e| panic!("{e}"));
    git(&b, &["add", "rules.txt"]);
    for command in ["git merge --abort", "git merge main"] {
        assert_eq!(said_to(&b, command), "", "{command}");
    }
    for command in [
        "git merge --continue",
        "git add rules.txt && GIT_EDITOR=true git merge --continue",
    ] {
        let said = said_to(&b, command);
        assert!(
            waits_on(&b, "claude-code", &said, "own:rules.txt"),
            "{command}: {said}"
        );
    }
    let own = journaled_of_b(&main);
    assert!(
        own.iter()
            .all(|e| !e["resources"].to_string().contains("own:rules.txt")),
        "what `a` holds is never `b`'s: {own:#?}"
    );
}

#[test]
fn a_path_the_command_adds_during_a_merge_is_still_checked() {
    let (_, b) = stopped_merge("added");
    resolve(&b, "free, by both\n");
    fs::write(b.join("ignored.rs"), "// b\n").unwrap_or_else(|e| panic!("{e}"));
    let said = said_to(&b, "git add -f ignored.rs && git commit --no-edit");
    assert!(
        waits_on(&b, "claude-code", &said, "own:ignored.rs"),
        "{said}"
    );
    assert_eq!(said_to(&b, "git commit --no-edit"), "");
}

#[test]
fn a_merge_that_commits_at_once_claims_nothing() {
    let (main, b) = stopped_merge("at-once");
    git(&b, &["merge", "--abort"]);
    git(&b, &["reset", "--quiet", "--hard", "HEAD~1"]);
    fs::write(b.join("mine.txt"), "b\n").unwrap_or_else(|e| panic!("{e}"));
    git(&b, &["add", "mine.txt"]);
    git(&b, &["commit", "--quiet", "-m", "b's own"]);
    assert_eq!(said_to(&b, "git merge --no-edit main"), "");
    git(&b, &["merge", "--quiet", "--no-edit", "main"]);
    // Nothing of it is left for the next commit's claim either.
    assert_eq!(said_to(&b, "git commit --allow-empty -m x"), "");
    let own = journaled_of_b(&main);
    assert_eq!(own, [] as [Value; 0], "{own:#?}");
}

// ---- A pull request's size (ticket 0273) ----------------------------------

/// A project whose `pr_size` warns past 100 lines and has a limit of 200,
/// and its worktree on `a`.
fn sized(name: &str) -> (PathBuf, PathBuf) {
    let main = folder(&format!("{name}/repo"));
    project(&main);
    let path = main.join("shuyi-crew.ron");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    let section = "version: 1,\n    pr_size: Some((warn: Some(100), limit: Some(200))),";
    let text = text.replace("version: 1,", section);
    fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
    git(&main, &["commit", "--quiet", "-am", "a limit"]);
    git(&main, &["push", "--quiet", "origin", "main"]);
    let a = worktree(&main, "a");
    (main, a)
}

/// `n` lines in `path` of `dir`.
fn big(dir: &Path, path: &str, n: usize) {
    fs::write(dir.join(path), "line\n".repeat(n)).unwrap_or_else(|e| panic!("{e}"));
}

#[test]
fn a_size_is_said_at_the_commit_that_crosses_a_number_and_never_refuses() {
    let (main, a) = sized("size");
    let steps = [
        (100, ""),
        (
            101,
            "this commit takes the branch to 101 counted lines, past 100",
        ),
        (150, ""),
        (201, "past the limit of 200"),
        (300, ""),
    ];
    for (n, want) in steps {
        big(&a, "new.txt", n);
        git(&a, &["add", "new.txt"]);
        // Seen from the main checkout, as a worker's hook is.
        for command in [
            format!(
                "git -C {} commit -m x",
                a.to_string_lossy().replace('\\', "/")
            ),
            format!(
                "cd {} && git commit -m x",
                a.to_string_lossy().replace('\\', "/")
            ),
        ] {
            let said = hook(
                &main,
                "claude-code",
                "PreToolUse",
                &bash_in(&main, &command),
            );
            assert_eq!(said.is_empty(), want.is_empty(), "{n}: {said}");
            assert!(said.contains(want), "{n}: {said}");
            if !want.is_empty() {
                let v: Value = serde_json::from_str(&said).unwrap_or(Value::Null);
                let answer = v["hookSpecificOutput"].as_object();
                let answer = answer.unwrap_or_else(|| panic!("{said}"));
                assert!(answer["additionalContext"].is_string(), "{said}");
                assert_eq!(answer.len(), 2, "only context: {said}");
                assert_eq!(v.as_object().map(serde_json::Map::len), Some(1), "{said}");
            }
        }
        git(&a, &["commit", "--quiet", "-m", "x"]);
    }
    // The push is the first to take the branch past a number on origin.
    let said = said_to(&a, "git push -u origin a");
    assert!(said.contains("this push takes the branch to 300"), "{said}");
    assert_eq!(said_to(&a, "git push origin other"), "");
    for quiet in ["--dry-run", "-n", "--tags"] {
        assert_eq!(said_to(&a, &format!("git push {quiet}")), "", "{quiet}");
    }
    let review = said_to(&a, "git push origin HEAD:review");
    assert_eq!(review, "", "another name there");
    git(&a, &["branch", "other", "main"]);
    assert_eq!(said_to(&a, "git push origin other:a"), "", "what it takes");
    for (key, value, silent) in [
        ("remote.origin.push", "other:a", true),
        ("remote.fork.push", "other:a", false),
        ("push.default", "matching", true),
        ("push.default", "upstream", true),
        ("push.default", "current", false),
    ] {
        git(&a, &["config", key, value]);
        let said = said_to(&a, "git push origin");
        assert_eq!(said.is_empty(), silent, "{key} {value}: {said}");
        git(&a, &["config", "--unset", key]);
    }
    git(&a, &["push", "--quiet", "origin", "a"]);
    big(&a, "more.txt", 5);
    assert_eq!(
        said_to(&a, "git add more.txt && git commit -m x && git push"),
        ""
    );
    // The project's own branch is no pull request.
    big(&main, "new.txt", 300);
    assert_eq!(said_to(&main, "git add new.txt && git commit -m x"), "");
    let switched = "git switch -c b && git add new.txt && git commit -m x";
    assert_eq!(said_to(&main, switched), "", "left to the push");

    // A worktree's own section counts, whatever the checkout the call is from.
    let ron = main.join("shuyi-crew.ron");
    let text = fs::read_to_string(&ron).unwrap_or_else(|e| panic!("{e}"));
    let none = text.replace("warn: Some(100), limit: Some(200)", "");
    let none = none.replace("pr_size: Some(()),", "");
    assert!(!none.contains("pr_size"), "{none}");
    fs::write(&ron, none).unwrap_or_else(|e| panic!("{e}"));
    let b = worktree(&main, "c");
    big(&b, "new.txt", 150);
    let b = b.to_string_lossy().replace('\\', "/");
    let command = format!("cd {b} && git add new.txt && git commit -m x");
    let said = hook(
        &main,
        "claude-code",
        "PreToolUse",
        &bash_in(&main, &command),
    );
    assert!(said.contains("to 150 counted"), "{said}");
}

#[test]
fn a_size_is_of_what_the_commit_takes_alone() {
    let (_, a) = sized("size-takes");
    big(&a, "new.txt", 150);
    big(&a, "free.txt", 120);
    // `free.txt` takes one line out.
    let index = git(&a, &["ls-files", "--stage"]);
    for (command, want) in [
        ("git commit --allow-empty -m x", 0),
        ("git commit -am x", 121),
        ("git commit -m x free.txt", 121),
        ("git add new.txt && git commit -m x", 150),
        ("git add . && git commit -m x", 271),
        ("git add new.txt; git commit -m x -- free.txt", 121),
        ("git add new.txt; git commit -im x -- free.txt", 271),
        ("git commit -m x && git add new.txt", 0),
        ("git commit --dry-run -am x", 0),
        ("git add new.txt && git commit --only --amend -m x", 0),
        ("git add . && git reset && git commit -am x", 0),
        ("git rm free.txt && git commit -m x", 0),
        (
            "git add new.txt && git commit -m x -- free.txt && git commit -m y",
            0,
        ),
        ("git commit -am x && git switch main", 121),
        ("git add \"$f\" && git commit -m x", 0),
        ("git add gone.txt && git commit -m x", 0),
    ] {
        let said = said_to(&a, command);
        if want == 0 {
            assert_eq!(said, "", "{command}");
        } else {
            let want = format!("takes the branch to {want} counted");
            assert!(said.contains(&want), "{command}: {said}");
        }
    }
    assert_eq!(git(&a, &["ls-files", "--stage"]), index, "its index stays");
}

#[test]
fn a_size_that_cant_be_counted_says_nothing_and_the_commit_is_claimed() {
    let (main, a) = sized("size-fails");
    let b = worktree(&main, "b");
    hold_all(&a);
    // No `main` of origin's to count from.
    git(&main, &["update-ref", "-d", "refs/remotes/origin/main"]);
    big(&b, "new.txt", 300);
    assert_eq!(said_to(&b, "git add new.txt && git commit -m x"), "");
    assert!(
        fs::read_to_string(store(&main).join("journal.jsonl"))
            .unwrap_or_default()
            .contains("path:new.txt"),
        "claimed"
    );
    big(&b, "rules.txt", 300);
    let said = said_to(&b, "git commit -am x");
    assert!(
        said.contains("this branch now waits") && !said.contains("counted lines"),
        "{said}"
    );
}

#[test]
fn without_a_section_a_commit_and_a_push_are_answered_as_before() {
    let main = folder("size-none/repo");
    project(&main);
    let a = worktree(&main, "a");
    big(&a, "new.txt", 5000);
    assert_eq!(said_to(&a, "git add new.txt && git commit -m x"), "");
    assert_eq!(said_to(&a, "git push origin a"), "");
}

// The hook has 30 seconds. The size starts as many git processes for a
// thousand files as for one, so its time doesn't grow with them; on a machine
// too busy for its 10 seconds it says nothing.
#[test]
fn a_branch_of_a_thousand_files_is_measured_as_fast_as_one_of_a_few() {
    let (main, a) = sized("size-many");
    // The fixture's own `resources` command takes a process a path.
    without_resources(&main);
    git(&main, &["push", "--quiet", "origin", "main"]);
    git(&a, &["reset", "--quiet", "--hard", "main"]);
    let commit = |name: &str| {
        let folder = a.with_file_name(format!("trace-{name}"));
        let trace = Trace::new(&folder);
        let input = bash_in(&a, "git add . && git commit -m x");
        let env = [("GIT_TRACE2_EVENT", &*folder.to_string_lossy())];
        let began = std::time::Instant::now();
        let said = hook_env(&a, "claude-code", "PreToolUse", &input, &env);
        let took = began.elapsed();
        assert!(!said.is_empty() || took.as_secs() >= 8, "{took:?}");
        let size = ["add ", "diff ", "merge-base "];
        let own = trace.own().into_iter();
        let own = own.filter(|line| size.iter().any(|sub| line.starts_with(sub)));
        (said, own.count())
    };
    big(&a, "one.txt", 300);
    let (few, processes) = commit("few");
    assert!(few.is_empty() || few.contains("to 300 counted"), "{few}");
    fs::create_dir_all(a.join("many")).unwrap_or_else(|e| panic!("{e}"));
    for n in 0..1000 {
        big(&a, &format!("many/{n}.txt"), 3);
    }
    let (many, more) = commit("many");
    if !few.is_empty() && !many.is_empty() {
        assert!(many.contains("to 3,300 counted"), "{many}");
        assert_eq!(more, processes);
    }
}
