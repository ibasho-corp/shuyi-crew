//! The main chat's own pull requests join the course by themselves (ticket
//! 0295), from the rail's hook on `git` to what the watcher and the `Stop`
//! hook say. No test here runs `pr --add`: one that needed it would be the
//! bug again.
//!
//! The project is a temporary folder whose `origin` is on GitHub, which a
//! stand-in `gh` plays ([`on_github`]). Each command the chat is said to run
//! is given to the hook first and then run as it is, as Claude Code does.

use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

mod on_github;

use on_github::GH;

/// The variable with the calling chat's session.
const SESSION: &str = "CLAUDE_CODE_SESSION_ID";

/// The main chat's session, and another chat's.
const MAIN: &str = "main-chat";
const OTHER: &str = "another-chat";

/// How long what a test waits for may take on a loaded machine.
const HANG: Duration = Duration::from_secs(300);

/// What a line says of a commit told for the first time, and after that.
const TELL: &str = "ready: every check is green. Tell the user that it is theirs to merge.";
const TOLD: &str = "the user was told that it is theirs to merge";

const GREEN: &[(&str, Option<&str>)] = &[("lint", Some("SUCCESS"))];
const RUNNING: &[(&str, Option<&str>)] = &[("lint", None)];

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(dir).output();
    let out = out.unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn write(dir: &Path, file: &str, text: &str) {
    fs::write(dir.join(file), text).unwrap_or_else(|e| panic!("{file}: {e}"));
}

fn print_file(path: &str) -> String {
    if cfg!(windows) {
        format!("type {}", path.replace('/', "\\"))
    } else {
        format!("cat {path}")
    }
}

/// `path` as a shell command names it.
fn plain(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// A watcher at work, stopped when the test ends.
struct Watcher {
    child: Child,
    out: PathBuf,
}

impl Watcher {
    fn said(&self) -> String {
        let bytes = fs::read(&self.out).unwrap_or_default();
        String::from_utf8_lossy(&bytes).replace("\r\n", "\n")
    }

    fn at_work(&mut self) -> bool {
        let status = self.child.try_wait().unwrap_or_else(|e| panic!("{e}"));
        status.is_none()
    }

    /// What it printed, once it ended by itself.
    fn ended(mut self) -> String {
        let end = Instant::now() + HANG;
        while self.at_work() {
            assert!(Instant::now() < end, "it didn't end: {}", self.said());
            std::thread::sleep(Duration::from_millis(50));
        }
        self.said()
    }

    /// Waits until `done`, which this watcher does while it works.
    fn until(&mut self, what: &str, mut done: impl FnMut() -> bool) {
        let end = Instant::now() + HANG;
        loop {
            let works = self.at_work();
            if done() {
                return;
            }
            let on = works && Instant::now() < end;
            assert!(on, "never: {what}: {}", self.said());
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A project that lands by pull request.
struct Project {
    dir: PathBuf,
}

impl Project {
    /// One with the items 0001 and 0002, and no course.
    fn new(name: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("joined")
            .join(name);
        let _ = fs::remove_dir_all(&root);
        let (dir, origin) = (root.join("main"), root.join("r.git"));
        fs::create_dir_all(dir.join("fp")).unwrap_or_else(|e| panic!("{e}"));
        let item = |id: &str| {
            json!({"id": id, "title": format!("item {id}"), "branch": format!("t{id}-x"),
                   "model": "opus-5.6 / gpt-6.1-sol", "effort": "high"})
        };
        let graph = json!({"items": [item("0001"), item("0002")]});
        write(&dir, "graph.json", &graph.to_string());
        write(&dir, "items.txt", "0001\n0002\n");
        write(&dir, "pairs.json", r#"{"pairs":[]}"#);
        for id in ["0001", "0002"] {
            let paths = json!([{"path": format!("{id}.txt"), "planned": true, "reasons": []}]);
            let footprint = json!({"paths": paths, "resources": []});
            write(&dir, &format!("fp/{id}.json"), &footprint.to_string());
        }
        let no_ids = if cfg!(windows) { "& rem" } else { "#" };
        let ron = format!(
            "(version: 1, commands: (items: {:?}, footprint: {:?}, conflicts: {:?}, \
             graph: Some({:?}), checks: []), land: (to: PullRequest), \
             session: Some((cores: 1, memory_mib: 1, disk_mib: 1)))\n",
            print_file("items.txt"),
            print_file("fp/{id}.json"),
            format!("{} {no_ids} {{ids}}", print_file("pairs.json")),
            print_file("graph.json"),
        );
        write(&dir, "shuyi-crew.ron", &ron);
        git(&dir, &["init", "--quiet", "--initial-branch=main"]);
        for (key, value) in [
            ("user.name", "test"),
            ("user.email", "test@example.invalid"),
            ("commit.gpgsign", "false"),
            ("core.autocrlf", "false"),
        ] {
            git(&dir, &["config", key, value]);
        }
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", "start"]);
        on_github::gh(&dir);
        let bare = origin.to_string_lossy();
        git(&dir, &["init", "--quiet", "--bare", &bare]);
        on_github::origin(&dir, &origin);
        git(&dir, &["push", "--quiet", "origin", "main"]);
        Self { dir }
    }

    /// The same with a course of 0001, which is at work.
    fn on_a_course(name: &str) -> Self {
        let project = Self::new(name);
        project.course();
        project
    }

    fn course(&self) {
        self.acked(&[
            "course",
            "0001",
            "--harness",
            "claude-code",
            "--agents",
            "1",
        ]);
        // Who steps is the main chat.
        self.ok(&["step"]);
    }

    /// `args` with a fresh read id.
    fn acked(&self, args: &[&str]) {
        let charter = self.ok(&["charter"]);
        let read = charter.lines().find_map(|l| l.strip_prefix("read     "));
        let read = read.and_then(|l| l.split_whitespace().next());
        let read = read.unwrap_or_else(|| panic!("no read id in:\n{charter}"));
        self.ok(&[args, &["--ack", read]].concat());
    }

    fn crew(&self, args: &[&str]) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
        command
            .args(args)
            .current_dir(&self.dir)
            .env("SHUYI_CREW_GH", self.dir.join(GH))
            .env("SHUYI_CREW_LISTEN_RETRY", "3")
            .env(SESSION, MAIN);
        command
    }

    fn ok(&self, args: &[&str]) -> String {
        let out = self.crew(args).output().unwrap_or_else(|e| panic!("{e}"));
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
    }

    fn of_kind(&self, kind: &str) -> Vec<Value> {
        let journal = self.ok(&["journal"]);
        let events = journal.lines().map(|l| {
            serde_json::from_str::<Value>(l).unwrap_or_else(|e| panic!("not JSON: {e}: {l}"))
        });
        events.filter(|e| e["kind"] == kind).collect()
    }

    fn last(&self) -> String {
        let journal = self.ok(&["journal"]);
        let last: Value = journal
            .lines()
            .last()
            .and_then(|l| serde_json::from_str(l).ok())
            .unwrap_or_default();
        last["id"].as_str().unwrap_or("E0").to_owned()
    }

    /// Whether the pull request `number` joined the course.
    fn joined(&self, number: u32) -> bool {
        let added = self.of_kind("pull-request-added");
        added.iter().any(|e| e["number"] == number)
    }

    /// What `claude-code`'s hook `event` answers to `input`.
    fn hook(&self, event: &str, input: &Value) -> Output {
        let mut child = self
            .crew(&["hook", "claude-code", event])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("{e}"));
        let mut stdin = child.stdin.take().unwrap_or_else(|| panic!("no stdin"));
        stdin
            .write_all(input.to_string().as_bytes())
            .unwrap_or_else(|e| panic!("{e}"));
        drop(stdin);
        let out = child.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
        assert!(out.status.success(), "{out:?}");
        out
    }

    /// The chat `session`, or its sub-agent `agent`, runs `command` in `cwd`:
    /// the rail's hook first, then the command itself.
    fn bash(&self, session: &str, agent: Option<&str>, cwd: &Path, command: &str) {
        let mut input = json!({"session_id": session, "hook_event_name": "PreToolUse",
            "cwd": cwd.to_string_lossy(), "tool_name": "Bash",
            "tool_input": {"command": command}});
        if let Some(agent) = agent {
            input["agent_id"] = json!(agent);
            input["agent_type"] = json!("general-purpose");
        }
        let out = self.hook("PreToolUse", &input);
        let said = String::from_utf8_lossy(&out.stdout);
        assert!(!said.contains("\"deny\""), "{said}");
        let noted = String::from_utf8_lossy(&out.stderr);
        assert!(!noted.contains("wasn't noted"), "{noted}");
        // By git's own shell, which every system has.
        git(
            cwd,
            &["-c", &format!("alias.as-it-is=!{command}"), "as-it-is"],
        );
    }

    /// The main chat ends its turn: the `Stop` hook's answer.
    fn stop(&self) -> Value {
        let input = json!({"session_id": MAIN, "hook_event_name": "Stop",
            "cwd": self.dir.to_string_lossy(), "stop_hook_active": false,
            "last_assistant_message": "Done."});
        let out = self.hook("Stop", &input);
        serde_json::from_slice(&out.stdout).unwrap_or(Value::Null)
    }

    /// The folder of a worktree beside the main chat's.
    fn beside(&self, name: &str) -> PathBuf {
        self.dir.with_file_name(name)
    }

    /// A worktree on the new branch `name`, a ticket in it, made where the
    /// hook doesn't see it.
    fn worktree(&self, name: &str) -> PathBuf {
        let at = self.beside(name);
        let to = at.to_string_lossy();
        git(
            &self.dir,
            &["worktree", "add", "--quiet", "-b", name, &to, "main"],
        );
        write(&at, "ticket.md", name);
        at
    }

    /// The pull request `number` of `branch`, open at its tip.
    fn open(&self, number: u32, branch: &str, checks: &[(&str, Option<&str>)]) -> Value {
        let head = git(&self.dir, &["rev-parse", branch]);
        let base = git(&self.dir, &["rev-parse", "main"]);
        let mut pr = on_github::pr(number, branch, &head, &base);
        pr["commits"]["nodes"][0]["commit"] = on_github::commit(&head, checks);
        pr
    }

    /// GitHub has `rows` from now on, and says so to who listens.
    fn has(&self, rows: &[Value]) {
        on_github::has(&self.dir, rows);
        for row in rows {
            write(&self.dir, &format!("event.{}", row["number"]), "{}\n");
        }
    }

    fn watch(&self, every: &str) -> Watcher {
        let out = self.beside(&format!("watcher-{}", self.last()));
        let file = fs::File::create(&out).unwrap_or_else(|e| panic!("{e}"));
        let err = file.try_clone().unwrap_or_else(|e| panic!("{e}"));
        let last = self.last();
        let args = ["watch", "--until-event", "--prose", "--every", every];
        let child = self
            .crew(&[&args[..], &["--after", &last]].concat())
            .stdout(file)
            .stderr(err)
            .spawn()
            .unwrap_or_else(|e| panic!("{e}"));
        Watcher { child, out }
    }

    /// Nothing joins: neither what the `Stop` hook looks at, which holds no
    /// turn for it, nor what a watcher does.
    fn never_joins(&self, number: u32) {
        self.stop();
        self.ok(&["watch", "--now", "--prose"]);
        assert!(!self.joined(number), "#{number} joined");
    }

    fn notes(&self) -> usize {
        let dir = self.dir.join(".git/shuyi-crew/joined");
        fs::read_dir(dir).map_or(0, Iterator::count)
    }
}

const COMMIT: &str = "git add . && git commit --quiet -m 'a ticket'";

/// The guard: Nick, 2026-12-31, "this should be built in behavior of crew".
#[test]
fn a_sub_agents_pull_request_joins_by_itself_and_its_green_is_told_once() {
    let p = Project::on_a_course("sub-agent");
    let mut watcher = p.watch("5");
    let at = p.worktree("tickets");
    p.bash(MAIN, Some("writer"), &at, COMMIT);
    p.bash(
        MAIN,
        Some("writer"),
        &at,
        "git push --quiet -u origin tickets",
    );
    p.has(&[p.open(20, "tickets", RUNNING)]);
    watcher.until("it joined", || p.joined(20));
    p.has(&[p.open(20, "tickets", GREEN)]);
    let said = watcher.ended();
    assert_eq!(said.matches("#20 change 20: ").count(), 1, "{said}");
    assert!(said.contains(&format!("#20 change 20: {TELL}")), "{said}");

    // No look says it anew, and each says that it was said.
    for _ in 0..2 {
        let now = p.ok(&["watch", "--now", "--prose", "--after", &p.last()]);
        assert!(!now.contains(TELL), "{now}");
    }
    let status = p.ok(&["status"]);
    assert!(
        status.contains(&format!("#20 change 20: ready; {TOLD}")),
        "{status}"
    );

    // Another commit is another thing to tell, also where none saw it wait.
    write(&at, "ticket.md", "better\n");
    p.bash(
        MAIN,
        None,
        &at,
        &format!("{COMMIT} && git push --quiet 2>&1 | cat"),
    );
    let watcher = p.watch("5");
    p.has(&[p.open(20, "tickets", GREEN)]);
    let said = watcher.ended();
    assert!(said.contains(&format!("#20 change 20: {TELL}")), "{said}");
    assert_eq!(p.of_kind("pull-request-added").len(), 1);
}

#[test]
fn what_waits_on_the_host_after_it_was_told_is_told_no_more() {
    let p = Project::on_a_course("told-beside");
    let at = p.worktree("tickets");
    let all = format!("{COMMIT} && git push --quiet origin tickets");
    p.bash(MAIN, None, &at, &all);
    p.has(&[p.open(20, "tickets", GREEN)]);
    let said = p.watch("5").ended();
    assert!(said.contains(TELL), "{said}");
    // GitHub works it out again, as after each other merge.
    let green = p.open(20, "tickets", GREEN);
    let mut row = green.clone();
    row["mergeable"] = json!("UNKNOWN");
    p.has(&[row]);
    let waits = p.ok(&["status"]);
    let line = waits.lines().find(|l| l.contains("#20 change 20: "));
    let line = line.unwrap_or_else(|| panic!("no line of it: {waits}"));
    assert!(line.contains("waiting") && line.contains(TOLD), "{line}");
    let mut watcher = p.watch("5");
    std::thread::sleep(Duration::from_secs(7));
    p.has(&[green]);
    std::thread::sleep(Duration::from_secs(7));
    assert!(watcher.at_work(), "{}", watcher.said());
}

/// The branch and the worktree, the commit and the push in one command, as
/// the hook sees it before there is any of them; no watcher runs.
#[test]
fn what_one_command_makes_and_pushes_is_found_by_the_stop_hook() {
    let p = Project::on_a_course("one-command");
    let at = plain(&p.beside("one"));
    let command = format!(
        "W={at}; git worktree add --quiet -b one \"$W\" main && cd \"$W\" && echo x > ticket.md \
         && {COMMIT} && git push --quiet -u origin HEAD"
    );
    p.bash(MAIN, None, &p.dir, &command);
    p.has(&[p.open(20, "one", RUNNING)]);
    let held = p.stop();
    assert_eq!(held["decision"], "block", "{held}");
    let reason = held["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("#20"), "{reason}");
    assert!(p.joined(20));
}

/// Nothing in the command says the branch's name: the folder's own log does,
/// also once it is on another again.
#[test]
fn a_branch_the_command_doesnt_name_is_read_where_it_was_made() {
    let p = Project::on_a_course("unnamed");
    let at = p.worktree("start");
    let command = format!(
        "git switch --quiet -c \"$(echo un)named\" && {COMMIT} && git push --quiet origin HEAD \
         && git switch --quiet start"
    );
    p.bash(MAIN, Some("writer"), &at, &command);
    p.has(&[p.open(20, "unnamed", RUNNING)]);
    p.stop();
    assert!(p.joined(20));
}

#[test]
fn what_the_main_chat_opened_itself_is_heard_by_a_watcher_started_later() {
    let p = Project::on_a_course("by-itself");
    let at = p.worktree("mine");
    let all = format!("{COMMIT} && git push --quiet origin mine");
    p.bash(MAIN, None, &at, &all);
    p.has(&[p.open(20, "mine", GREEN)]);
    // Its first look alone: the next timed one is ten minutes away.
    let said = p.watch("600").ended();
    assert!(said.contains(&format!("#20 change 20: {TELL}")), "{said}");
}

#[test]
fn another_chats_pull_request_never_joins() {
    let p = Project::on_a_course("another-chat");
    let (theirs, ours) = (p.worktree("theirs"), p.worktree("ours"));
    let push = |name: &str| format!("{COMMIT} && git push --quiet origin {name}");
    p.bash(OTHER, None, &theirs, &push("theirs"));
    p.bash(
        OTHER,
        Some("writer"),
        &theirs,
        "git push --quiet origin theirs",
    );
    p.bash(MAIN, None, &ours, &push("ours"));
    let rows = [p.open(21, "ours", RUNNING), p.open(20, "theirs", RUNNING)];
    on_github::exact(&p.dir);
    p.has(&rows);
    p.never_joins(20);
    assert!(p.joined(21), "the look found neither");
}

#[test]
fn an_items_pull_request_never_joins_by_itself() {
    let p = Project::on_a_course("an-items");
    let at = p.dir.join(".worktrees/0001");
    write(&at, "0001.txt", "work\n");
    // A worker that is a sub-agent has the main chat's session.
    let all = format!("{COMMIT} && git push --quiet origin t0001-x");
    p.bash(MAIN, Some("worker-0001"), &at, &all);
    p.has(&[p.open(20, "t0001-x", RUNNING)]);
    p.never_joins(20);
    assert_eq!(p.notes(), 0, "an item's branch is noted");
}

#[test]
fn one_that_was_dropped_stays_off() {
    let p = Project::on_a_course("dropped");
    let at = p.worktree("tickets");
    let all = format!("{COMMIT} && git push --quiet origin tickets");
    p.bash(MAIN, None, &at, &all);
    p.has(&[p.open(20, "tickets", RUNNING)]);
    p.stop();
    assert!(p.joined(20));
    p.ok(&["pr", "--drop", "20"]);
    write(&at, "ticket.md", "better\n");
    p.bash(MAIN, None, &at, COMMIT);
    p.stop();
    p.ok(&["watch", "--now", "--prose"]);
    assert_eq!(p.of_kind("pull-request-added").len(), 1);
}

#[test]
fn with_no_course_nothing_is_noted_and_a_courses_end_forgets() {
    let p = Project::new("no-course");
    // The main chat is known, and no course is in force.
    p.course();
    p.acked(&["course", "--end"]);
    let at = p.worktree("tickets");
    let all = format!("{COMMIT} && git push --quiet origin tickets");
    p.bash(MAIN, None, &at, &all);
    p.has(&[p.open(20, "tickets", RUNNING)]);
    assert_eq!(p.notes(), 0);
    p.stop();
    assert!(!p.joined(20));
    // What one course noted is none of the next one's.
    p.course();
    write(&at, "ticket.md", "better\n");
    p.bash(MAIN, None, &at, COMMIT);
    assert_eq!(p.notes(), 1);
    p.acked(&["course", "--end"]);
    p.course();
    p.never_joins(20);
    assert_eq!(p.notes(), 0);
}

/// #246 of 2026-12-31: last told as not worked out yet.
#[test]
fn one_the_host_settles_late_is_told_as_ready_once_it_has() {
    let p = Project::on_a_course("late");
    let at = p.worktree("tickets");
    let all = format!("{COMMIT} && git push --quiet origin tickets");
    p.bash(MAIN, None, &at, &all);
    let mut row = p.open(20, "tickets", GREEN);
    row["mergeable"] = json!("UNKNOWN");
    p.has(&[row]);
    // One look says so, as beside a merge.
    write(&p.dir, "other.txt", "x");
    git(&p.dir, &["add", "other.txt"]);
    git(&p.dir, &["commit", "--quiet", "-m", "another"]);
    git(&p.dir, &["push", "--quiet", "origin", "main"]);
    p.ok(&["watch", "--now", "--prose"]);
    assert!(p.joined(20));
    let mut watcher = p.watch("5");
    std::thread::sleep(Duration::from_secs(7));
    assert!(watcher.at_work(), "{}", watcher.said());
    p.has(&[p.open(20, "tickets", GREEN)]);
    let said = watcher.ended();
    assert!(said.contains(&format!("#20 change 20: {TELL}")), "{said}");
}

#[test]
fn without_a_shuyi_crew_ron_the_hook_does_nothing() {
    let p = Project::on_a_course("no-ron");
    let at = p.worktree("tickets");
    fs::remove_file(at.join("shuyi-crew.ron")).unwrap_or_else(|e| panic!("{e}"));
    let input = json!({"session_id": MAIN, "hook_event_name": "PreToolUse",
        "cwd": at.to_string_lossy(), "tool_name": "Bash",
        "tool_input": {"command": COMMIT}});
    let out = p.hook("PreToolUse", &input);
    assert!(out.stdout.is_empty() && out.stderr.is_empty(), "{out:?}");
    assert_eq!(p.notes(), 0);
}
