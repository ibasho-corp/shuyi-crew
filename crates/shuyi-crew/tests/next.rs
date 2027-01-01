//! `shuyi-crew next` (ticket 0238), on fixture projects: git repositories
//! in temporary folders whose commands print files the test writes. A chat
//! that handed in takes the course's next item itself, once, and only for a
//! place no fresh chat would fill.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};

use serde_json::{Value, json};

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn command(dir: &Path, args: &[&str]) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
    command.args(args).current_dir(dir);
    command
}

fn crew(dir: &Path, args: &[&str]) -> Output {
    let out = command(dir, args).output();
    out.unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn said(args: &[&str], out: &Output) -> String {
    assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn ok(dir: &Path, args: &[&str]) -> String {
    said(args, &crew(dir, args))
}

/// A fresh read id of `dir`'s branch.
fn read_id(dir: &Path) -> String {
    let charter = ok(dir, &["charter"]);
    let read = charter.lines().find_map(|l| l.strip_prefix("read     "));
    let read = read.and_then(|l| l.split_whitespace().next());
    read.unwrap_or_else(|| panic!("no read id in:\n{charter}"))
        .to_owned()
}

fn print_file(path: &str) -> String {
    if cfg!(windows) {
        format!("type {}", path.replace('/', "\\"))
    } else {
        format!("cat {path}")
    }
}

fn write(dir: &Path, file: &str, text: &str) {
    fs::write(dir.join(file), text).unwrap_or_else(|e| panic!("{file}: {e}"));
}

/// The ready items now.
fn ready(dir: &Path, ids: &[&str]) {
    let text = if ids.is_empty() {
        "No ticket is ready.\n".to_owned()
    } else {
        ids.join("\n") + "\n"
    };
    write(dir, "items.txt", &text);
}

/// A course of chats over `items` (id, effort), at most `agents` at once,
/// the first `agents` of them each in its chat's own worktree, named by its
/// id and with the handle `local_<id>`.
fn course(name: &str, items: &[(&str, &str)], agents: usize) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("next")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("fp")).unwrap_or_else(|e| panic!("{e}"));
    let (skip, rem) = if cfg!(windows) {
        ("&", "rem")
    } else {
        ("#", "")
    };
    let ron = format!(
        "(version: 1, commands: (items: {:?}, items_none: Some(\"No ticket is ready.\"), \
         footprint: {:?}, conflicts: {:?}, graph: Some({:?}), checks: []), \
         session: Some((cores: 1, memory_mib: 1, disk_mib: 1)))",
        print_file("items.txt"),
        print_file("fp/{id}.json"),
        format!("{} {skip} {rem} {{ids}}", print_file("conflicts.json")),
        print_file("graph.json"),
    );
    write(&dir, "shuyi-crew.ron", &ron);
    let graph: Vec<Value> = items
        .iter()
        .map(|(id, effort)| {
            let effort = (!effort.is_empty()).then_some(effort);
            json!({"id": id, "title": format!("item {id}"), "branch": format!("t{id}-x"),
                   "model": "opus-5.5 / gpt-6.1-sol", "effort": effort})
        })
        .collect();
    write(&dir, "graph.json", &json!({ "items": graph }).to_string());
    write(&dir, "conflicts.json", &json!({"pairs": []}).to_string());
    for (id, _) in items {
        let paths = json!([{"path": format!("src/{id}.rs"), "planned": false, "reasons": []}]);
        let fp = json!({"paths": paths, "resources": []}).to_string();
        write(&dir, &format!("fp/{id}.json"), &fp);
    }
    let ids: Vec<&str> = items.iter().map(|(id, _)| *id).collect();
    ready(&dir, &ids);
    git(&dir, &["init", "--quiet", "--initial-branch=main"]);
    for (key, value) in [
        ("user.name", "test"),
        ("user.email", "test@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        git(&dir, &["config", key, value]);
    }
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "start"]);
    let read = read_id(&dir);
    let mut args = vec!["course"];
    args.extend(&ids);
    let count = agents.to_string();
    args.extend(["--harness", "claude-code", "--agents", &count, "--chats"]);
    args.extend(["--ack", &read]);
    ok(&dir, &args);
    for id in &ids[..agents] {
        let chat = dir.join(".claude/worktrees").join(id);
        let branch = format!("claude/{id}");
        let path = chat.to_string_lossy();
        git(&dir, &["worktree", "add", "--quiet", "-b", &branch, &path]);
        ok(&chat, &["journal", "start", id]);
        let handle = format!("{id}=local_{id}");
        ok(&dir, &["journal", "sessions", "--handle", &handle]);
    }
    ready(&dir, &ids[agents..]);
    dir
}

fn chat(dir: &Path, id: &str) -> PathBuf {
    dir.join(".claude/worktrees").join(id)
}

fn events(dir: &Path) -> Vec<Value> {
    ok(dir, &["journal"])
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect()
}

fn starts(dir: &Path, id: &str) -> Vec<Value> {
    let of = |e: &Value| e["kind"] == "start" && e["item"] == id;
    events(dir).into_iter().filter(of).collect()
}

/// The chat in `at` hands `id` in: pushed, its pull request green.
fn hand_in(at: &Path, id: &str) {
    ok(
        at,
        &[
            "journal",
            "finish",
            id,
            "ended-unfinished",
            "--waits",
            "merge",
            "--why",
            "checks green",
        ],
    );
}

fn go_on(at: &Path, id: &str) -> Option<Value> {
    let text = ok(at, &["next", id, "--go-on"]);
    (!text.trim().is_empty())
        .then(|| serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}")))
}

/// One chat works three items one after another beside a long one, each in
/// a worktree and on a branch of its own, and the conductor starts none.
#[test]
fn a_chat_takes_one_item_after_another_beside_a_chat_at_work() {
    let items = [
        ("0001", "high"),
        ("0002", "high"),
        ("0003", "high"),
        ("0004", "high"),
    ];
    let dir = course("chain", &items, 2);
    let mut at = chat(&dir, "0002");
    // Its first item's brief says when to ask, and never beside a question.
    let first = starts(&dir, "0002")[0]["id"].clone();
    let first = format!("{}.md", first.as_str().unwrap_or_default());
    let first = fs::read_to_string(dir.join(".git/shuyi-crew/briefs").join(first));
    let first = first.unwrap_or_else(|e| panic!("{e}"));
    assert!(first.contains("`shuyi-crew next 0002`"), "{first}");
    assert!(
        first.contains("Never ask with a question to the user open"),
        "{first}"
    );
    let not_yet = ok(&at, &["next", "0002"]);
    assert!(not_yet.contains("isn't handed in yet"), "{not_yet}");
    for (old, new) in [("0002", "0003"), ("0003", "0004")] {
        hand_in(&at, old);
        let given = ok(&at, &["next", old]);
        assert!(given.starts_with(&format!("`{new}` (E")), "{given}");
        assert!(given.contains("end the turn now"), "{given}");
        // Asked again, it is the same one.
        assert_eq!(ok(&at, &["next", old]), given);
        let made = starts(&dir, new);
        assert_eq!(made.len(), 1, "{made:?}");
        let folder = chat(&dir, &format!("crew-{new}"));
        assert_eq!(made[0]["session"], "local_0002");
        assert_eq!(made[0]["branch"], format!("t{new}-x"));
        assert_eq!(
            git(&folder, &["branch", "--show-current"]),
            format!("t{new}-x")
        );

        // A compaction between the two hands nothing off.
        let block = ok(&at, &["journal", "--handoff"]);
        assert!(block.contains("compacted between two items"), "{block}");
        assert!(!block.contains("capped:context"), "{block}");

        // What the hook passes on, once.
        let on = go_on(&at, old).unwrap_or_else(|| panic!("nothing to go on with"));
        let start = made[0]["id"].as_str().unwrap_or_default();
        let prompt = on["prompt"].as_str().unwrap_or_default();
        assert!(
            prompt.starts_with("This is Shuyi Studio, the plugin, not the user."),
            "{prompt}"
        );
        for text in [prompt, on["compact"].as_str().unwrap_or_default()] {
            assert!(text.contains(&format!("crew-{new}")), "{text}");
            assert!(text.contains(&format!("briefs/{start}.md")), "{text}");
            assert!(text.contains("waits for its merge"), "{text}");
        }
        assert_eq!(go_on(&at, old), None, "given twice");

        // The conductor's look starts nothing of it again.
        let woke = ok(&dir, &["watch", "--now", "--prose"]);
        assert!(!woke.contains(&format!("launch {new}")), "{woke}");
        assert_eq!(starts(&dir, new).len(), 1);

        // The third works to its brief like the first.
        let pack = ok(&folder, &["context", new]);
        assert!(pack.contains(&format!("for worker t{new}-x")), "{pack}");
        let read = pack.split("Read id: ").nth(1);
        let read = read.and_then(|r| r.split_whitespace().next());
        let read = read.unwrap_or_else(|| panic!("no read id in:\n{pack}"));
        let block = ok(&at, &["journal", "--handoff"]);
        assert!(!block.contains("between two items"), "it went on: {block}");
        let file = format!("src/{new}.rs");
        ok(&folder, &["claim", &file, "--ack", read]);
        let claim = events(&dir).pop().unwrap_or_default();
        assert_eq!(claim["branch"], format!("t{new}-x"), "{claim}");
        let brief = dir
            .join(".git/shuyi-crew/briefs")
            .join(format!("{start}.md"));
        let brief = fs::read_to_string(brief).unwrap_or_else(|e| panic!("{e}"));
        assert!(
            brief.contains(&format!("your branch `t{new}-x`")),
            "{brief}"
        );
        assert!(
            brief.contains(&format!("`shuyi-crew next {new}`")),
            "{brief}"
        );
        assert!(!brief.contains("{{"), "{brief}");
        let left: Vec<&str> = if new == "0003" { vec!["0004"] } else { vec![] };
        ready(&dir, &left);
        at = folder;
    }
    the_third_item_asks_reports_and_lands(&dir, &at);
    folders_go_once_no_chat_sits_in_them(&dir);
}

/// The rest of the brief on a chat's third item, `0004` in `at`: its question
/// to the user is that item's and holds the chat, and its report and its
/// landing are from that item's own worktree and branch.
fn the_third_item_asks_reports_and_lands(dir: &Path, at: &Path) {
    let start = starts(dir, "0004")[0]["id"].clone();
    ok(at, &["journal", "ask", "0004"]);
    let ask = events(dir).pop().unwrap_or_default();
    assert_eq!(ask["kind"], "ask", "{ask}");
    assert_eq!(ask["start"], start, "{ask}");
    let none = ok(at, &["next", "0004"]);
    assert!(
        none.contains("`0004` waits for the user's answer in this chat"),
        "{none}"
    );
    ok(at, &["journal", "answered", "0004"]);

    fs::create_dir_all(at.join("src")).unwrap_or_else(|e| panic!("{e}"));
    write(at, "src/0004.rs", "// the third\n");
    git(at, &["add", "src/0004.rs"]);
    git(at, &["commit", "--quiet", "-m", "the third"]);
    let report = json!({
        "schema": "shuyi-crew/work-report/v1", "item": "0004", "failed": [], "skipped": [],
        "unverified": [], "outside_scope": [], "changed": ["src/0004.rs"], "acceptance": [],
        "questions": [], "proposed": [], "subagents": {"total": 0, "most_at_once": 0},
        "problems": [],
    });
    let file = dir.join(".git/shuyi-crew/reports/third.json");
    fs::create_dir_all(file.with_file_name("")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(&file, report.to_string()).unwrap_or_else(|e| panic!("{e}"));
    ok(at, &["report", "0004", "--file", &file.to_string_lossy()]);
    git(dir, &["commit", "--quiet", "--all", "-m", "the items left"]);
    ok(at, &["land", "0004", "--ack", &read_id(at)]);
    ok(at, &["journal", "finish", "0004", "landed"]);
    assert!(dir.join("src/0004.rs").is_file(), "not on main");
    let all = events(dir);
    let of = |kind: &str| {
        let mut of = all.iter().filter(|e| e["kind"] == kind);
        of.next_back().cloned().unwrap_or_default()
    };
    for event in [of("report"), of("finish")] {
        assert_eq!(event["start"], start, "{event}");
        assert_eq!(event["branch"], "t0004-x", "{event}");
    }
    assert_eq!(of("finish")["outcome"], "landed");
    let none = ok(at, &["next", "0004"]);
    assert!(none.starts_with("None: no item is ready"), "{none}");
    assert_eq!(go_on(at, "0004"), None);
}

/// Crew removes each folder it made for a chat: once its item landed and the
/// chat took another, and its last one once the course is over.
fn folders_go_once_no_chat_sits_in_them(dir: &Path) {
    ok(
        &chat(dir, "crew-0003"),
        &["journal", "finish", "0003", "landed"],
    );
    let (third, last) = (chat(dir, "crew-0003"), chat(dir, "crew-0004"));
    ok(dir, &["watch", "--now", "--prose"]);
    assert!(!third.exists(), "left behind: {}", third.display());
    assert!(last.is_dir(), "the chat still sits there");
    ok(dir, &["course", "--end", "--ack", &read_id(dir)]);
    ok(dir, &["step", "--harness", "claude-code"]);
    assert!(!last.exists(), "left behind: {}", last.display());
}

/// A hand-over that doesn't happen is a line of the conductor's look: soon
/// when Studio never asked for it (its hook runs as the turn ends), and only
/// after a compaction's time once it did.
#[test]
fn a_hand_over_that_doesnt_happen_is_said() {
    let items = [("0001", "high"), ("0002", "high"), ("0003", "high")];
    let dir = course("untaken", &items, 2);
    let at = chat(&dir, "0002");
    hand_in(&at, "0002");
    ok(&at, &["next", "0002"]);
    let look = || ok(&dir, &["watch", "--now", "--prose"]);
    assert!(!look().contains("hasn't gone on"));
    // The start as of a minute ago.
    let journal = dir.join(".git/shuyi-crew/journal.jsonl");
    let text = fs::read_to_string(&journal).unwrap_or_else(|e| panic!("{e}"));
    let start = starts(&dir, "0003")[0].clone();
    let taken = start["at"].as_u64().unwrap_or_default();
    let line = |at: u64| format!("\"id\":{},\"at\":{at},", start["id"]);
    let old = text.replace(&line(taken), &line(taken - 60));
    assert_ne!(old, text);
    fs::write(&journal, old).unwrap_or_else(|e| panic!("{e}"));
    let said = look();
    assert!(
        said.contains("The chat local_0002 took 0003 and hasn't gone on"),
        "{said}"
    );
    assert!(said.contains("Studio isn't at work in that chat"), "{said}");
    // Taken by the hook, its compaction has its time.
    assert!(go_on(&at, "0002").is_some());
    let said = look();
    assert!(!said.contains("hasn't gone on"), "{said}");
}

/// With no other chat at work the app wakes the conductor, who starts a
/// fresh chat: so the chat takes none. A chat that waits for its answer is
/// at no work.
#[test]
fn a_place_a_fresh_chat_can_fill_is_left_to_it() {
    let items = [("0001", "high"), ("0002", "high"), ("0003", "high")];
    let dir = course("fresh", &items, 2);
    ok(&chat(&dir, "0001"), &["journal", "ask", "0001"]);
    let at = chat(&dir, "0002");
    hand_in(&at, "0002");
    let none = ok(&at, &["next", "0002"]);
    assert!(none.contains("start fresh ones"), "{none}");
    assert_eq!(starts(&dir, "0003").len(), 0);
    let woke = ok(&dir, &["watch", "--now", "--prose"]);
    assert!(woke.contains("launch 0003"), "{woke}");
}

/// A chat that waits for another item to land is at no work either (ticket
/// 3752), and is at work again once it has landed.
#[test]
fn a_chat_that_waits_for_a_landing_is_not_at_work() {
    let items = [("0001", "high"), ("0002", "high"), ("0003", "high")];
    let dir = course("waits", &items, 2);
    let wait = ["wait-for", "0002", "--why", "it needs its type"];
    ok(&chat(&dir, "0001"), &wait);
    let at = chat(&dir, "0002");
    hand_in(&at, "0002");
    let none = ok(&at, &["next", "0002"]);
    assert!(none.contains("start fresh ones"), "{none}");
    assert_eq!(starts(&dir, "0003").len(), 0);
    ok(&at, &["journal", "finish", "0002", "landed"]);
    ok(&dir, &["status"]);
    let landed = |e: &Value| e["kind"] == "landed" && e["item"] == "0002";
    assert!(events(&dir).iter().any(landed), "no `landed` event");
    let given = ok(&at, &["next", "0002"]);
    assert!(given.starts_with("`0003` ("), "{given}");
}

/// A pull request that needs the base taken in is work again (ticket 0212):
/// its own chat does that first, and it takes the place another chat would
/// fill, so the user's count holds.
#[test]
fn a_pull_request_that_needs_the_base_comes_before_a_next_item() {
    let items = [
        ("0001", "high"),
        ("0002", "high"),
        ("0003", "high"),
        ("0004", "high"),
        ("0005", "high"),
    ];
    let dir = course("base", &items, 3);
    let ron = fs::read_to_string(dir.join("shuyi-crew.ron")).unwrap_or_default();
    let land = "land: (to: PullRequest, host_checks: true, rerun_on: [\"lock\"], \
                pr_ready: Some(\"git config --file prs.cfg pr.{branch}.ready\")), session:";
    write(&dir, "shuyi-crew.ron", &ron.replacen("session:", land, 1));
    let origin = dir.with_file_name("base-origin.git");
    let _ = fs::remove_dir_all(&origin);
    let origin = origin.to_string_lossy();
    git(
        &dir,
        &[
            "init",
            "--quiet",
            "--bare",
            "--initial-branch=main",
            &origin,
        ],
    );
    git(&dir, &["remote", "add", "origin", &origin]);
    let commit = |at: &Path, file: &str, text: &str| {
        write(at, file, text);
        git(at, &["add", file]);
        git(at, &["commit", "--quiet", "-m", "change"]);
        git(at, &["push", "--quiet", "origin", "HEAD"]);
    };
    commit(&dir, "shuyi-crew.ron.txt", "x\n");
    for id in ["0002", "0003"] {
        commit(&chat(&dir, id), &format!("{id}.txt"), "mine\n");
        let key = format!("pr.claude/{id}.ready");
        git(&dir, &["config", "--file", "prs.cfg", &key, "ready"]);
    }
    let two = chat(&dir, "0002");
    hand_in(&two, "0002");
    let given = ok(&two, &["next", "0002"]);
    assert!(given.starts_with("`0004` ("), "{given}");
    // Those in flight are still ready on `main`, as a project's tickets are.
    ready(&dir, &["0001", "0002", "0003", "0004", "0005"]);

    // 0001 and 0004 at work, and now 0002's base to take in: three of three.
    commit(&dir, "0002.txt", "theirs\n");
    let three = chat(&dir, "0003");
    hand_in(&three, "0003");
    let none = ok(&three, &["next", "0003"]);
    assert!(none.starts_with("None: no item is ready"), "{none}");
    assert_eq!(starts(&dir, "0005").len(), 0);

    // The chat of 0002 is done with 0004 too: its own comes first.
    let four = chat(&dir, "crew-0004");
    hand_in(&four, "0004");
    let own = ok(&four, &["next", "0004"]);
    assert!(own.starts_with("None yet: "), "{own}");
    assert!(own.contains("`shuyi-crew land 0002`"), "{own}");
    assert_eq!(go_on(&four, "0004"), None);

    ok(&two, &["journal", "finish", "0002", "landed"]);
    let given = ok(&three, &["next", "0003"]);
    assert!(given.starts_with("`0005` ("), "{given}");
}

/// A chat whose question waits takes nothing, nor one that handed its item
/// back undone, nor a worker that is no chat.
#[test]
fn a_chat_with_something_left_takes_nothing() {
    let items = [("0001", "high"), ("0002", "high"), ("0003", "high")];
    let dir = course("held", &items, 2);
    let at = chat(&dir, "0002");
    ok(&at, &["journal", "ask", "0002"]);
    let none = ok(&at, &["next", "0002"]);
    assert!(none.contains("waits for the user's answer"), "{none}");
    ok(&at, &["journal", "answered", "0002"]);
    ok(
        &at,
        &[
            "journal",
            "finish",
            "0002",
            "ended-unfinished",
            "--why",
            "red",
        ],
    );
    let none = ok(&at, &["next", "0002"]);
    assert!(none.contains("isn't done"), "{none}");
    ok(&dir, &["journal", "sessions", "--handle", "0002=a1b2"]);
    hand_in(&at, "0002");
    let none = ok(&at, &["next", "0002"]);
    assert!(none.contains("only a worker's own chat"), "{none}");
    assert_eq!(starts(&dir, "0003").len(), 0);
}

/// An item of another effort stays for a fresh chat; the one after it is
/// taken.
#[test]
fn an_item_the_chat_cant_run_stays_for_a_fresh_one() {
    let items = [
        ("0001", "high"),
        ("0002", "high"),
        ("0003", "medium"),
        ("0004", "high"),
    ];
    let dir = course("effort", &items, 2);
    let at = chat(&dir, "0002");
    hand_in(&at, "0002");
    ready(&dir, &["0003"]);
    let none = ok(&at, &["next", "0002"]);
    assert!(
        none.contains("(0003) needs another model or effort"),
        "{none}"
    );
    ready(&dir, &["0003", "0004"]);
    let given = ok(&at, &["next", "0002"]);
    assert!(given.starts_with("`0004` ("), "{given}");
    assert_eq!(starts(&dir, "0003").len(), 0);
}

/// Two chats that ask at the same moment, with the conductor's look beside
/// them, never get one item twice.
#[test]
fn no_item_is_given_out_twice() {
    let items = [
        ("0001", "high"),
        ("0002", "high"),
        ("0003", "high"),
        ("0004", "high"),
        ("0005", "high"),
    ];
    let dir = course("race", &items, 3);
    ready(&dir, &["0004"]);
    for id in ["0002", "0003"] {
        hand_in(&chat(&dir, id), id);
    }
    let spawn = |at: &Path, args: &[&str]| -> Child {
        command(at, args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("{e}"))
    };
    let calls = [
        spawn(&chat(&dir, "0002"), &["next", "0002"]),
        spawn(&chat(&dir, "0003"), &["next", "0003"]),
        spawn(&dir, &["watch", "--now", "--prose"]),
    ];
    let all: Vec<String> = calls
        .into_iter()
        .map(|c| c.wait_with_output().unwrap_or_else(|e| panic!("{e}")))
        .map(|out| said(&["at once"], &out))
        .collect();
    assert_eq!(starts(&dir, "0004").len(), 1, "{all:?}");
    let given = all.iter().filter(|s| s.starts_with("`0004`")).count();
    let launched = usize::from(all[2].contains("launch 0004"));
    assert_eq!(given + launched, 1, "{all:?}");
}

/// A ticket a course item's worker wrote (ticket 0055) joins the course as
/// that item lands, and the chat that landed it may take it, not before.
#[test]
fn a_follow_up_that_joined_the_course_is_given_out() {
    let items = [("0001", "high"), ("0002", "high"), ("0003", "high")];
    let dir = course("grown", &items, 2);
    let read = read_id(&dir);
    let only = ["course", "0001", "0002", "--harness", "claude-code"];
    let rest = ["--agents", "2", "--chats", "--ack", &read];
    ok(&dir, &[&only[..], &rest[..]].concat());
    let at = chat(&dir, "0002");
    let report = json!({
        "schema": "shuyi-crew/work-report/v1", "item": "0002", "failed": [], "skipped": [],
        "unverified": [], "outside_scope": [], "changed": [], "acceptance": [],
        "questions": [], "proposed": ["0003: what it left"],
        "subagents": {"total": 0, "most_at_once": 0}, "problems": [],
    });
    let file = dir.join(".git/shuyi-crew/reports/grown.json");
    fs::create_dir_all(file.with_file_name("")).unwrap_or_else(|e| panic!("{e}"));
    fs::write(&file, report.to_string()).unwrap_or_else(|e| panic!("{e}"));
    ok(&at, &["report", "0002", "--file", &file.to_string_lossy()]);
    hand_in(&at, "0002");
    let none = ok(&at, &["next", "0002"]);
    assert!(none.starts_with("None: no item is ready"), "{none}");

    ok(&at, &["journal", "finish", "0002", "landed"]);
    let graph = fs::read_to_string(dir.join("graph.json")).unwrap_or_else(|e| panic!("{e}"));
    let mut graph: Value = serde_json::from_str(&graph).unwrap_or_else(|e| panic!("{e}"));
    if let Some(open) = graph["items"].as_array_mut() {
        open.retain(|i| i["id"] != "0002");
    }
    write(&dir, "graph.json", &graph.to_string());
    let given = ok(&at, &["next", "0002"]);
    assert!(given.starts_with("`0003` ("), "{given}");
    assert_eq!(starts(&dir, "0003").len(), 1);
}

/// A paused item is given to no other chat, nor one the plan holds.
#[test]
fn a_paused_or_held_item_is_given_to_no_chat() {
    let items = [
        ("0001", "high"),
        ("0002", "high"),
        ("0003", "high"),
        ("0004", "high"),
    ];
    let dir = course("paused", &items, 3);
    let graph = fs::read_to_string(dir.join("graph.json")).unwrap_or_else(|e| panic!("{e}"));
    let mut graph: Value = serde_json::from_str(&graph).unwrap_or_else(|e| panic!("{e}"));
    graph["items"][3]["waits_for"] = json!(["0003"]);
    write(&dir, "graph.json", &graph.to_string());
    let read = read_id(&dir);
    let pause = ["journal", "pause", "0003", "--why", "later", "--ack", &read];
    ok(&dir, &pause);
    let at = chat(&dir, "0002");
    hand_in(&at, "0002");
    ready(&dir, &["0003"]);
    let none = ok(&at, &["next", "0002"]);
    assert!(none.starts_with("None: no item is ready"), "{none}");
    assert_eq!(starts(&dir, "0003").len(), 1);
    assert_eq!(starts(&dir, "0004").len(), 0);
}

/// An item whose change the user looks at (ticket 0166) holds no chat: they
/// answer in the conductor's, and the chat is told to go back to it then.
#[test]
fn a_chat_whose_change_the_user_looks_at_takes_the_next() {
    let items = [("0001", "high"), ("0002", "high"), ("0003", "high")];
    let dir = course("look", &items, 2);
    let at = chat(&dir, "0002");
    let finish = ["journal", "finish", "0002", "ended-unfinished"];
    let why = "checks green: the user looks at its change";
    let waits = ["--waits", "merge", "--why", why];
    ok(&at, &[&finish[..], &waits[..]].concat());
    let given = ok(&at, &["next", "0002"]);
    assert!(given.starts_with("`0003` ("), "{given}");
    let on = go_on(&at, "0002").unwrap_or_else(|| panic!("nothing to go on with"));
    for key in ["prompt", "compact"] {
        let text = on[key].as_str().unwrap_or_default();
        assert!(
            text.contains("the user's yes or no to its change"),
            "{text}"
        );
    }
}

/// Ticket 0281: a chat takes its next item by the course's order, and its
/// answer says why when an item ahead stays for a chat of another effort.
#[test]
fn a_chat_takes_its_next_item_by_the_courses_order() {
    let items = [
        ("0001", "high"),
        ("0002", "high"),
        ("0003", "high"),
        ("0004", "medium"),
        ("0005", "high"),
    ];
    let other = "needs another model or effort";
    passes_over("order", &items, other);
    // One the project gives no effort isn't called another's.
    let mut unsaid = items;
    unsaid[3].1 = "";
    passes_over("order-unsaid", &unsaid, "couldn't be launched");
}

/// The chat's next item is 0005, past 0004 of an earlier group, which `why`.
fn passes_over(name: &str, items: &[(&str, &str)], why: &str) {
    let dir = course(name, items, 2);
    let read = read_id(&dir);
    let set = "course --add 0003 --group docs=0003 --group art=0004 --group sound=0005 \
               --order art --order sound --ack";
    let mut args: Vec<&str> = set.split_whitespace().collect();
    args.push(&read);
    ok(&dir, &args);
    let at = chat(&dir, "0002");
    hand_in(&at, "0002");
    let given = ok(&at, &["next", "0002"]);
    assert!(given.starts_with("`0005` (E"), "{given}");
    assert!(
        given.contains(&format!("0005 started: everything in the art group {why}")),
        "{given}"
    );
}
