//! Whether a run's pull request can be merged (ticket 0185), on fixture
//! projects in temporary folders: `shuyi-crew pr`, the watcher that answers
//! for every open pull request of the course at a merge or a close, and the
//! lines `step` and `status` say again.
//!
//! The project's `land.pr_ready` reads `prs.cfg` with git itself, so it
//! prints the same on every platform; the host's lists come from a stand-in
//! `gh` (`SHUYI_CREW_GH`) that prints `open.json` and `ended.json`. The
//! host settling, on a fake clock, is tested in `src/ready.rs`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::slice::from_ref;

use serde_json::{Value, json};

mod on_github;

use on_github::Broken;

const RUNS: [(&str, u32); 2] = [("0001", 159), ("0002", 161)];

/// The project's `land.pr_ready`.
const FROM_FILE: &str = "git config --file prs.cfg ready.{branch}";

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
    fs::write(dir.join(path), text).unwrap_or_else(|e| panic!("{path}: {e}"));
}

/// The clone of a project: its folder, and its stand-in `gh`.
struct Project {
    dir: PathBuf,
    gh: PathBuf,
}

impl Project {
    fn crew(&self, dir: &Path, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
            .args(args)
            .current_dir(dir)
            .env("SHUYI_CREW_GH", &self.gh)
            .output()
            .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
    }

    fn ok(&self, args: &[&str]) -> String {
        let out = self.crew(&self.dir, args);
        assert!(out.status.success(), "{args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
    }

    fn pr(&self, item: &str) -> String {
        self.ok(&["pr", item]).trim_end().to_owned()
    }

    /// The project's command says `out` of `item`'s pull request.
    fn says(&self, item: &str, out: &str) {
        let key = format!("ready.{}", branch(item));
        git(&self.dir, &["config", "--file", "prs.cfg", &key, out]);
    }

    /// The host lists the pull requests of `items` as open.
    fn open(&self, items: &[&str]) {
        let repo = format!("{}-origin", name_of(&self.dir));
        let list: Vec<Value> = RUNS
            .iter()
            .filter(|(item, _)| items.contains(item))
            .map(|(item, n)| {
                json!({"number": n, "url": format!("https://github.com/ready/{repo}/pull/{n}"),
                       "state": "OPEN", "headRefName": branch(item), "headRefOid": "0",
                       "headRepository": {"name": repo}, "headRepositoryOwner": {"login": "ready"}})
            })
            .collect();
        write(&self.dir, "open.json", &json!(list).to_string());
    }

    /// The host lists these as ended: number, merged, hour.
    fn ended(&self, ended: &[(u32, bool, u32)]) {
        let list: Vec<Value> = ended
            .iter()
            .map(|(n, merged, hour)| {
                let at = format!("2026-12-23T{hour:02}:00:00Z");
                json!({"number": n, "closed_at": at, "merged_at": merged.then_some(&at)})
            })
            .collect();
        write(&self.dir, "ended.json", &json!(list).to_string());
    }

    /// The base moves on `origin`, as a merge there moves it.
    fn move_base(&self) {
        git(
            &self.dir,
            &["commit", "--quiet", "--allow-empty", "-m", "x"],
        );
        git(&self.dir, &["push", "--quiet", "origin", "main"]);
    }

    fn events(&self) -> Vec<Value> {
        let journal = self.ok(&["journal"]);
        let line = |l: &str| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}"));
        journal.lines().map(line).collect()
    }

    fn last(&self) -> String {
        let last = self.events().pop().unwrap_or_default();
        last["id"].as_str().unwrap_or("E0").to_owned()
    }

    /// What a watcher started at `after` prints before it ends by itself,
    /// without its line for the next one.
    fn watch(&self, after: &str) -> Vec<String> {
        let out = self.ok(&[
            "watch",
            "--until-event",
            "--every",
            "1",
            "--prose",
            "--after",
            after,
        ]);
        let mut lines: Vec<String> = out.lines().map(str::to_owned).collect();
        let next = lines.pop().unwrap_or_default();
        assert!(next.starts_with("Handled through E"), "{out}");
        lines
    }

    /// The worker of `item` hands it back: only the merge to come.
    fn hand_back(&self, item: &str) {
        let out = self.crew(
            &worktree(&self.dir, item),
            &[
                "journal",
                "finish",
                item,
                "ended-unfinished",
                "--waits",
                "merge",
                "--why",
                "pushed",
            ],
        );
        assert!(out.status.success(), "{out:?}");
    }
}

fn name_of(dir: &Path) -> String {
    dir.file_name()
        .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
}

fn branch(item: &str) -> String {
    format!("t{item}-x")
}

fn worktree(dir: &Path, item: &str) -> PathBuf {
    dir.with_file_name(format!("{}-{item}", name_of(dir)))
}

/// A project named `name`, its `land` fields `land`, with an `origin` and
/// the two runs of [`RUNS`] at work, their pull requests open and ready.
fn project(name: &str, land: &str) -> Project {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("ready");
    fs::create_dir_all(&root).unwrap_or_else(|e| panic!("{e}"));
    let dir = root.join(name);
    let origin = root.join(format!("{name}-origin.git"));
    for old in [
        &dir,
        &origin,
        &worktree(&dir, "0001"),
        &worktree(&dir, "0002"),
    ] {
        let _ = fs::remove_dir_all(old);
    }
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
    let none = if cfg!(windows) {
        "echo {\"pairs\":[]}& rem {ids}"
    } else {
        "echo '{\"pairs\":[]}' # {ids}"
    };
    write(
        &dir,
        "shuyi-crew.ron",
        &format!(
            "(\n    version: 1,\n    commands: (items: \"echo none\", items_none: Some(\"none\"), \
             footprint: \"x {{id}}\", conflicts: {none:?}, checks: []),\n    \
             land: (to: PullRequest, {land}),\n    deadlines: (command_secs: 20),\n)\n"
        ),
    );
    git(&dir, &["add", "."]);
    git(&dir, &["commit", "--quiet", "-m", "start"]);
    let at = origin.to_string_lossy().into_owned();
    git(
        &root,
        &["init", "--quiet", "--bare", "--initial-branch=main", &at],
    );
    git(&dir, &["remote", "add", "origin", &at]);
    git(&dir, &["push", "--quiet", "origin", "main"]);

    let gh = if cfg!(windows) {
        write(
            &dir,
            "gh.cmd",
            "@echo off\r\nif \"%~1\"==\"api\" (type ended.json) else if \"%~4\"==\"open\" \
             (type open.json) else (echo [])\r\n",
        );
        dir.join("gh.cmd")
    } else {
        write(
            &dir,
            "gh.sh",
            "#!/bin/sh\nif [ \"$1\" = api ]; then cat ended.json; elif [ \"$4\" = open ]; \
             then cat open.json; else echo '[]'; fi\n",
        );
        dir.join("gh.sh")
    };
    executable(&gh);
    let project = Project { dir, gh };
    for (item, _) in RUNS {
        let at = worktree(&project.dir, item).to_string_lossy().into_owned();
        let branch = branch(item);
        git(
            &project.dir,
            &["worktree", "add", "--quiet", "-b", &branch, &at],
        );
        let out = project.crew(Path::new(&at), &["journal", "start", item]);
        assert!(out.status.success(), "{out:?}");
        project.says(item, "ready");
    }
    project.open(&["0001", "0002"]);
    project.ended(&[(150, true, 1)]);
    project
}

#[cfg(unix)]
fn executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap_or_else(|e| panic!("{e}"));
}

#[cfg(not(unix))]
fn executable(_: &Path) {}

/// [`project`] asking [`FROM_FILE`], both runs handed back.
fn handed_back(name: &str) -> Project {
    let project = project(name, &format!("pr_ready: Some({FROM_FILE:?})"));
    for (item, _) in RUNS {
        project.hand_back(item);
    }
    project
}

#[test]
fn a_run_is_ready_only_once_its_worker_handed_it_back() {
    let p = project("worker", &format!("pr_ready: Some({FROM_FILE:?})"));
    assert_eq!(p.pr("0001"), "0001: waiting: its worker is still at work");
    let ended = [
        "journal",
        "finish",
        "0001",
        "ended-unfinished",
        "--why",
        "x",
    ];
    let out = p.crew(&worktree(&p.dir, "0001"), &ended);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(
        p.pr("0001"),
        "0001: waiting: its worker ended without handing it back"
    );
    p.hand_back("0002");
    assert_eq!(p.pr("0002"), "0002 #161: ready");
    // Resumed, it is at work again.
    let again = ["journal", "start", "0002", "--session", "s-2"];
    let out = p.crew(&worktree(&p.dir, "0002"), &again);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(p.pr("0002"), "0002: waiting: its worker is still at work");
    let out = p.crew(&p.dir, &["pr", "0009"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
}

#[test]
fn an_answer_that_is_missing_late_or_unreadable_is_never_ready() {
    let p = handed_back("answers");
    for (says, want) in [
        ("pending a review", "0001 #159: waiting: a review"),
        ("not-ready lint", "0001 #159: needs a fix: lint"),
        ("ready old checks", "0001 #159: ready, old checks"),
        (
            "maybe",
            "0001 #159: waiting: `land.pr_ready` printed `maybe`, not `ready`, `pending` or \
             `not-ready`",
        ),
    ] {
        p.says("0001", says);
        assert_eq!(p.pr("0001"), want);
    }
    p.says("0001", &format!("not-ready {}", "long ".repeat(200)));
    assert!(p.pr("0001").len() <= 300);
    git(
        &p.dir,
        &["config", "--file", "prs.cfg", "--unset", "ready.t0001-x"],
    );
    let failed = p.pr("0001");
    assert!(
        failed.starts_with("0001 #159: waiting: couldn't read it (`land.pr_ready` failed"),
        "{failed}"
    );

    let none = project("no-command", "main: \"main\"");
    none.hand_back("0001");
    assert_eq!(
        none.pr("0001"),
        "0001: waiting: shuyi-crew.ron names no `land.pr_ready` to ask"
    );

    let slow = "git -c alias.wait=\"!sleep 30 #\" wait {branch}";
    let late = project("late", &format!("pr_ready: Some({slow:?})"));
    late.hand_back("0001");
    let ron = fs::read_to_string(late.dir.join("shuyi-crew.ron")).unwrap_or_default();
    let ron = ron.replace("command_secs: 20", "command_secs: 3");
    write(&late.dir, "shuyi-crew.ron", &ron);
    let said = late.pr("0001");
    assert!(
        said.contains("waiting: ") && said.contains("timed out"),
        "{said}"
    );
}

/// 2026-12-21: a green pull request handed back, a review asked for with
/// no status showing yet, then its status pending.
#[test]
fn a_review_asked_for_turns_it_back_and_the_watcher_says_so_once() {
    let p = handed_back("review");
    p.open(&["0001"]);
    assert_eq!(p.watch(&p.last()), ["0001 #159: ready"]);
    assert_eq!(p.pr("0001"), "0001 #159: ready");
    p.says("0001", "pending a review was asked for");
    let after = p.last();
    let turned = ["0001 #159: waiting: a review was asked for"];
    assert_eq!(p.pr("0001"), turned[0]);
    assert_eq!(p.watch(&after), turned);
    let count = p.events().len();
    p.says("0001", "pending checks still running: CodeRabbit");
    assert!(p.pr("0001").contains("waiting: checks"));
    // Another turn is the next thing heard: the change between said nothing.
    p.says("0001", "ready");
    assert_eq!(p.watch(&p.last()), ["0001 #159: ready"]);
    assert_eq!(p.events().len(), count + 1);
}

/// Ticket 0263: a watcher goes on through a read that failed and the same
/// verdict after it, and ends on each verdict that differs.
#[test]
fn a_failed_read_between_two_readies_ends_no_watcher() {
    let p = handed_back("failed-read");
    p.open(&["0001"]);
    assert_eq!(p.watch(&p.last()), ["0001 #159: ready"]);
    let (after, count) = (p.last(), p.events().len());
    let args = ["watch", "--until-event", "--every", "1", "--after", &after];
    let mut watcher = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(args)
        .current_dir(&p.dir)
        .env("SHUYI_CREW_GH", &p.gh)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    let wait = || std::thread::sleep(std::time::Duration::from_secs(4));
    let key = "ready.t0001-x";
    git(&p.dir, &["config", "--file", "prs.cfg", "--unset", key]);
    wait();
    p.says("0001", "ready");
    wait();
    let ended = watcher.try_wait();
    let _ = watcher.kill();
    let _ = watcher.wait();
    assert!(matches!(ended, Ok(None)), "{ended:?}");
    assert_eq!(
        p.events().len(),
        count,
        "a failed read is journaled nowhere"
    );
    p.says("0001", "not-ready lint");
    assert_eq!(p.watch(&after), ["0001 #159: needs a fix: lint"]);
    p.says("0001", "ready");
    assert_eq!(p.watch(&p.last()), ["0001 #159: ready"]);
}

/// Ticket 0263: a worker that hands back is told once, with its verdict,
/// and not again when it ends once more with nothing changed.
#[test]
fn a_hand_back_and_its_verdict_are_one_end() {
    let p = project("one-end", &format!("pr_ready: Some({FROM_FILE:?})"));
    p.open(&["0001"]);
    let after = p.last();
    p.hand_back("0001");
    let said = p.watch(&after);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].starts_with("0001's session ended"), "{said:?}");
    assert_eq!(said[1], "0001 #159: ready");
    let after = p.last();
    p.hand_back("0001");
    assert_eq!(
        p.ok(&["watch", "--now", "--after", &after, "--prose"]),
        format!("Nothing to do. Passed over since {after}: 1 session ended.\n")
    );
}

/// 2026-12-23: one of two ready pull requests merges, the other stays
/// ready, and the watcher says so by itself.
#[test]
fn a_merge_ends_the_watcher_with_a_line_for_the_other_pull_request() {
    let p = handed_back("still-ready");
    let both = ["0001 #159: ready", "0002 #161: ready"];
    assert_eq!(p.watch(&p.last()), both);
    let after = p.last();
    p.open(&["0001"]);
    p.ended(&[(161, true, 2), (150, true, 1)]);
    p.move_base();
    assert_eq!(p.watch(&after), ["#161 merged", "0001 #159: ready"]);
    // Off the course, and closed unmerged.
    let after = p.last();
    p.ended(&[(7, false, 3), (161, true, 2)]);
    assert_eq!(p.watch(&after), ["#7 closed", "0001 #159: ready"]);
}

/// The watcher is stopped after the merge, before it printed.
#[test]
fn a_restart_between_the_merge_and_the_report_loses_nothing() {
    let p = handed_back("restart");
    p.watch(&p.last());
    let after = p.last();
    p.open(&["0001"]);
    p.ended(&[(161, true, 2)]);
    p.move_base();
    p.says("0001", "ready no conflict");
    let want = "0001 #159: ready, no conflict";

    let status = p.ok(&["status"]);
    assert!(
        status.contains(&format!("pr           {want}\n")),
        "{status}"
    );
    let json: Value =
        serde_json::from_str(&p.ok(&["status", "--json"])).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        json["prs"],
        json!([{"item": "0001", "verdict": "ready", "line": want}])
    );
    valid("status", &json);
    // Again with nothing changed since, and under the smallest budget.
    let digest = json["digest"].as_str().unwrap_or_default().to_owned();
    let same: Value = serde_json::from_str(&p.ok(&["status", "--json", "--since", &digest]))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(same["unchanged"], true, "{same}");
    assert_eq!(same["prs"][0]["line"], want, "{same}");
    valid("status", &same);
    let tight = p.ok(&["status", "--budget", "1024"]);
    assert!(tight.contains(want), "{tight}");

    let step = p.ok(&["step", "--harness", "claude-code"]);
    let step: Value = serde_json::from_str(&step).unwrap_or_else(|e| panic!("{e}: {step}"));
    assert_eq!(step["prs"][0]["line"], want, "{step}");
    valid("step", &step);
    let prose = p.ok(&["step", "--harness", "claude-code", "--prose"]);
    assert!(prose.trim_end().ends_with(want), "{prose}");

    // A new watcher reports at once; and one that is asked for the same
    // events again, the report journaled but never read, prints it again.
    let report = ["#161 merged", want];
    assert_eq!(p.watch(&after), report);
    let count = p.events().len();
    assert_eq!(p.watch(&after), report);
    assert_eq!(p.events().len(), count);
}

/// On a merge's wake the lines are printed once, not again by the step the
/// watcher runs.
#[test]
fn the_watchers_step_doesnt_say_the_lines_again() {
    let p = handed_back("once");
    let after = p.last();
    let args = ["watch", "--until-event", "--every", "1", "--after", &after];
    let prose = p.ok(&[&args[..], &["--harness", "claude-code", "--prose"]].concat());
    assert_eq!(prose.matches("0001 #159: ready").count(), 1, "{prose}");
}

/// Without a host that lists pull requests, the project's `land.pr_state`
/// says which are open, and a moved base has no name.
#[test]
fn a_host_that_cant_be_listed_still_answers_for_a_moved_base() {
    let land = format!(
        "pr_ready: Some({FROM_FILE:?}), \
         pr_state: Some(\"git config --file prs.cfg state.{{branch}}\")"
    );
    let mut p = project("unlisted", &land);
    p.gh = p.dir.join("no-such-gh");
    for (item, state) in [("0001", "open"), ("0002", "open")] {
        p.hand_back(item);
        let key = format!("state.{}", branch(item));
        git(&p.dir, &["config", "--file", "prs.cfg", &key, state]);
    }
    assert_eq!(p.watch(&p.last()), ["0001: ready", "0002: ready"]);
    let after = p.last();
    git(
        &p.dir,
        &["config", "--file", "prs.cfg", "state.t0002-x", "closed"],
    );
    p.move_base();
    // The closed one is the conductor's to settle (ticket 0134).
    let said = p.watch(&after);
    assert!(
        said[0].starts_with("0002's pull request was closed unmerged"),
        "{said:?}"
    );
    // The other's verdict didn't change (ticket 0263).
    assert_eq!(
        said[1..],
        [
            format!("Passed over since {after}: 1 unchanged verdict"),
            "the base moved".to_owned(),
            "0001: ready".to_owned()
        ]
    );
}

/// `answer` is what its schema file says.
fn valid(command: &str, answer: &Value) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("schemas")
        .join(format!("{command}.v1.json"));
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    let schema: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    let errors: Vec<String> = validator
        .iter_errors(answer)
        .map(|e| e.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:#?}\n{answer}");
}

/// The item's branch pushed with `file`, as its pull request's head.
fn push_item(p: &Project, item: &str, file: &str) {
    let at = worktree(&p.dir, item);
    write(&at, file, "mine\n");
    git(&at, &["add", "."]);
    git(&at, &["commit", "--quiet", "-m", item]);
    git(&at, &["push", "--quiet", "origin", &branch(item)]);
}

/// The base changes `file` on `origin`, by a squash of `subject`.
fn merge_on_base(p: &Project, file: &str, subject: &str) {
    write(&p.dir, file, "mine\n");
    git(&p.dir, &["add", file]);
    git(&p.dir, &["commit", "--quiet", "-m", subject]);
    git(&p.dir, &["push", "--quiet", "origin", "main"]);
}

/// Ticket 0212: of two green pull requests, a merge sends round again the
/// one it shares a file with, and leaves the other its old checks, its line
/// the project's word for word; a path of `land.rerun_on` sends both.
#[test]
fn a_merge_sends_round_again_only_what_its_checks_depend_on() {
    let note = "no conflict; its checks ran before #170 merged and did not run again";
    let start = |name: &str, more: &str| {
        let land = format!("host_checks: true, {more}pr_ready: Some({FROM_FILE:?})");
        let p = project(name, &land);
        for (item, file) in [("0001", "shared"), ("0002", "own")] {
            push_item(&p, item, file);
            p.hand_back(item);
            p.says(item, &format!("ready {note}"));
        }
        p
    };
    let ready = |n: &str| format!("{n}: ready, {note}");
    let p = start("rerun", "rerun_on: [\"lock\", \"ci/*\"], ");
    assert_eq!(p.pr("0001"), ready("0001 #159"));
    merge_on_base(&p, "shared", "Theirs (#170)");
    let again = "needs a fix: take in the base: #170 changed shared, which its checks depend on";
    assert_eq!(p.pr("0001"), format!("0001 #159: {again}"));
    assert_eq!(p.pr("0002"), ready("0002 #161"));

    // Taken in, it no longer names that merge.
    let at = worktree(&p.dir, "0001");
    git(&at, &["merge", "--quiet", "--no-edit", "main"]);
    git(&at, &["push", "--quiet", "origin", &branch("0001")]);
    assert_eq!(p.pr("0001"), ready("0001 #159"));

    merge_on_base(&p, "lock", "Bump (#171)");
    for (item, n) in RUNS {
        let want = format!(
            "{item} #{n}: needs a fix: take in the base: #171 changed lock, which its checks depend on"
        );
        assert_eq!(p.pr(item), want);
    }
    // One that isn't ready keeps the project's own words.
    p.says("0002", "pending 2 checks run");
    assert_eq!(p.pr("0002"), "0002 #161: waiting: 2 checks run");

    // No list, no such rule.
    let p = start("rerun-no-list", "");
    merge_on_base(&p, "lock", "Bump (#171)");
    assert_eq!(p.pr("0001"), ready("0001 #159"));
}

/// Ticket 0212: a branch or a base that can't be read is never `ready`.
#[test]
fn what_merged_that_cant_be_read_waits() {
    let land = format!("host_checks: true, pr_ready: Some({FROM_FILE:?})");
    let p = project("rerun-unread", &land);
    p.hand_back("0001");
    let said = p.pr("0001");
    assert!(
        said.starts_with("0001 #159: waiting: whether its checks depend on what merged since"),
        "{said}"
    );
    assert!(
        said.contains("origin has no `refs/heads/t0001-x`"),
        "{said}"
    );
}

// ---- Read by Shuyi Crew itself, on GitHub (ticket 0254) -------------------

/// [`project`] with `land`, on GitHub, both runs pushed (a file of its own
/// each) and handed back, their pull requests open and green.
fn on_github(name: &str, land: &str) -> Project {
    let mut p = project(name, land);
    on_github::origin(&p.dir, &p.dir.with_file_name(format!("{name}-origin.git")));
    p.gh = on_github::gh(&p.dir);
    for (item, file) in [("0001", "one"), ("0002", "two")] {
        push_item(&p, item, file);
        p.hand_back(item);
    }
    p.github(&[p.pull("0001"), p.pull("0002")]);
    p
}

impl Project {
    fn github(&self, rows: &[Value]) {
        on_github::has(&self.dir, rows);
    }

    fn head(&self, item: &str) -> String {
        git(&worktree(&self.dir, item), &["rev-parse", "HEAD"])
    }

    /// `item`'s pull request, green, tested against the base as it is.
    fn pull(&self, item: &str) -> Value {
        let base = git(&self.dir, &["rev-parse", "main"]);
        let number = RUNS.iter().find(|(i, _)| *i == item).map_or(0, |r| r.1);
        on_github::pr(number, &branch(item), &self.head(item), &base)
    }

    /// `pr 0001`, its pull request changed by `change`.
    fn pr_with(&self, change: &dyn Fn(&mut Value)) -> String {
        let mut row = self.pull("0001");
        change(&mut row);
        self.github(&[row]);
        self.pr("0001")
    }

    /// GitHub's last push of 0001 was at `at`.
    fn pushed_at(&self, at: &str) {
        let last = json!([{"after": self.head("0001"), "timestamp": at}]);
        write(&self.dir, "activity.json", &last.to_string());
    }
}

/// With no `land.pr_*` named: each verdict with its reason.
#[test]
fn a_project_on_github_that_names_nothing_is_read_by_crew_itself() {
    let p = on_github("own", "main: \"main\"");
    assert_eq!(p.pr("0001"), "0001 #159: ready");
    let checks = |row: &mut Value, checks: &[(&str, Option<&str>)]| {
        let head = row["headRefOid"].as_str().unwrap_or_default().to_owned();
        row["commits"]["nodes"][0]["commit"] = on_github::commit(&head, checks);
    };
    let is = |change: &dyn Fn(&mut Value), want: &str| {
        assert_eq!(p.pr_with(change), format!("0001 #159: {want}"));
    };
    is(&|r| r["isDraft"] = json!(true), "waiting: it is a draft");
    is(
        &|r| checks(r, &[("lint", Some("SUCCESS")), ("test", None)]),
        "waiting: test still running",
    );
    is(
        &|r| checks(r, &[("lint", Some("FAILURE")), ("test", None)]),
        "needs a fix: lint failed",
    );
    is(
        &|r| r["reviewDecision"] = json!("REVIEW_REQUIRED"),
        "waiting: it needs a review",
    );
    is(
        &|r| r["mergeStateStatus"] = json!("BLOCKED"),
        "waiting: GitHub's rules for the branch hold it back",
    );
    // No check: too soon, long after the push, and at a time not known.
    p.pushed_at("2099-01-01T00:00:00Z");
    is(&|r| checks(r, &[]), "waiting: no check has reported yet");
    p.pushed_at("2026-01-01T00:00:00Z");
    is(&|r| checks(r, &[]), "ready, no check ran on it");
    write(&p.dir, "activity.json", "[]");
    assert!(p.pr_with(&|r| checks(r, &[])).contains("waiting: no check"));

    // GitHub still answers for the base before: git says.
    let old = |r: &mut Value| {
        r["potentialMergeCommit"]["parents"]["nodes"][0]["oid"] = json!("0");
    };
    is(
        &old,
        "waiting: the host hasn't worked out yet whether it merges",
    );
    write(&p.dir, "one", "theirs\n");
    git(&p.dir, &["add", "one"]);
    git(&p.dir, &["commit", "--quiet", "-m", "theirs"]);
    git(&p.dir, &["push", "--quiet", "origin", "main"]);
    is(&old, "needs a fix: it conflicts with `main`");
}

/// What can't be read is no `open` and no `ready`, and says why.
#[test]
fn an_unread_answer_of_githubs_waits_and_says_why() {
    let mut p = on_github("own-unread", "main: \"main\"");
    write(&p.dir, "github.json", "{\"data\": {\"repository\": null}}");
    let unread = p.pr("0001");
    assert!(
        unread.starts_with("0001: waiting: couldn't read it (GitHub shows no repository"),
        "{unread}"
    );
    let status = p.ok(&["status"]);
    assert!(status.contains("pr           0001: waiting: couldn't read it"));
    assert!(!status.contains(": ready"), "{status}");
    p.gh = p.dir.join("no-such-gh");
    assert!(p.pr("0001").contains("waiting: couldn't read it ("));
    // A fork's of the same name is none of ours.
    p.gh = p.dir.join(on_github::GH);
    let fork = p.pr_with(&|r| r["headRepositoryOwner"]["login"] = json!("fork"));
    assert_eq!(fork, "0001: waiting: its branch has no pull request");
}

/// One whose checks can't be read is open all the same, and neither ready
/// nor failed (ticket 0294).
#[test]
fn a_pull_request_whose_checks_werent_read_is_never_ready() {
    let p = on_github("own-no-checks", "main: \"main\"");
    on_github::exact(&p.dir);
    let mut row = p.pull("0001");
    p.github(from_ref(&row));
    assert_eq!(p.pr("0001"), "0001 #159: ready");
    let checks = ["pullRequest(number:159){...p}"];
    for how in [Broken::TimedOut, Broken::CutShort] {
        on_github::breaks(&p.dir, how, &checks);
        let said = p.pr("0001");
        let want = "0001 #159: waiting: couldn't read it (its checks weren't read: ";
        assert!(said.starts_with(want), "{said}");
        assert!(!p.ok(&["status"]).contains(": ready"));
    }
    // Nor is a check that failed made up, or kept from before.
    let head = p.head("0001");
    row["commits"]["nodes"][0]["commit"] = on_github::commit(&head, &[("lint", Some("FAILURE"))]);
    p.github(&[row]);
    assert!(p.pr("0001").contains("couldn't read it"));
    on_github::breaks(&p.dir, Broken::CutShort, &[]);
    assert_eq!(p.pr("0001"), "0001 #159: needs a fix: lint failed");
}

/// The 2026-12-28 report: merged pull requests were offered as ready.
#[test]
fn one_that_merged_since_is_never_offered_again() {
    let p = on_github("own-merged", "main: \"main\"");
    let step = |p: &Project| p.ok(&["step", "--harness", "claude-code", "--prose"]);
    let ready = "0001 #159: ready";
    assert_eq!(p.watch(&p.last()), [ready, "0002 #161: ready"]);
    assert!(p.ok(&["status"]).contains(ready));
    assert!(step(&p).contains(ready));
    // Merged at an earlier push, so the run stays one and is asked about.
    let earlier = |mut row: Value| {
        row["headRefOid"] = json!("0");
        on_github::merged(row, "2099-01-01T00:00:00Z", "0123456789abcdef")
    };
    p.github(&[earlier(p.pull("0001")), p.pull("0002")]);
    assert_eq!(p.pr("0001"), "0001 #159: merged as 0123456789ab");
    for said in [p.ok(&["status"]), step(&p)] {
        assert!(!said.contains(ready), "{said}");
        assert!(said.contains("0002 #161: ready"), "{said}");
    }
    let closed = on_github::closed(p.pull("0001"), "2099-01-01T00:00:00Z");
    p.github(&[closed]);
    assert_eq!(p.pr("0001"), "0001 #159: closed without merging");
    // One from before the run started is an earlier run's.
    let old = on_github::merged(p.pull("0001"), "2020-01-01T00:00:00Z", "0");
    p.github(&[old]);
    assert_eq!(
        p.pr("0001"),
        "0001: waiting: its branch has no pull request"
    );
}

/// With the verdict the project's own, the state is still read first: by
/// GitHub, and by the project's `land.pr_state`.
#[test]
fn a_merged_one_is_never_asked_of_the_projects_verdict() {
    let ready = format!("pr_ready: Some({FROM_FILE:?})");
    let p = on_github("own-state", &ready);
    p.says("0001", "ready its own words");
    assert_eq!(p.pr("0001"), "0001 #159: ready, its own words");
    let row = p.pull("0001");
    p.github(&[on_github::merged(row, "2099-01-01T00:00:00Z", "abc")]);
    assert_eq!(p.pr("0001"), "0001 #159: merged as abc");

    let state = "git config --file prs.cfg state.{branch}";
    let p = project(
        "named-state",
        &format!("{ready}, pr_state: Some({state:?})"),
    );
    p.hand_back("0001");
    let says = |word: &str| {
        let key = format!("state.{}", branch("0001"));
        git(&p.dir, &["config", "--file", "prs.cfg", &key, word]);
        p.pr("0001")
    };
    assert_eq!(says("open"), "0001 #159: ready");
    assert_eq!(says("merged"), "0001 #159: merged");
    assert_eq!(says("closed"), "0001 #159: closed without merging");
    assert!(says("maybe").contains("waiting: couldn't read it (`land.pr_state` printed `maybe`"));
}

/// Naming `land.pr_state` alone leaves the verdict to Shuyi Crew.
#[test]
fn a_named_state_alone_leaves_the_verdict_to_github() {
    let state = "git config --file prs.cfg state.{branch}";
    let p = on_github("own-verdict", &format!("pr_state: Some({state:?})"));
    let open = json!([{"number": 159, "url": "#159", "state": "OPEN", "headRefName": branch("0001"),
        "headRepository": {"name": "r"}, "headRepositoryOwner": {"login": "o"}}]);
    write(&p.dir, "open.json", &open.to_string());
    let key = format!("state.{}", branch("0001"));
    git(&p.dir, &["config", "--file", "prs.cfg", &key, "open"]);
    assert_eq!(p.pr("0001"), "0001 #159: ready");
    assert!(p.ok(&["status"]).contains("0001 #159: ready"));
    let draft = p.pr_with(&|r| r["isDraft"] = json!(true));
    assert_eq!(draft, "0001 #159: waiting: it is a draft");
    // The host's list still has it open and green: the command wins.
    p.github(&[p.pull("0001")]);
    let says = |word: &str| {
        git(&p.dir, &["config", "--file", "prs.cfg", &key, word]);
        (p.pr("0001"), p.ok(&["status"]))
    };
    let (pr, status) = says("merged");
    assert_eq!(pr, "0001 #159: merged");
    assert!(!status.contains("0001 #159"), "{status}");
    let (pr, status) = says("maybe");
    assert!(pr.contains("waiting: couldn't read it"), "{pr}");
    assert!(
        status.contains("0001 #159: waiting: couldn't read it"),
        "{status}"
    );
    git(&p.dir, &["config", "--file", "prs.cfg", "--unset", &key]);
    let status = p.ok(&["status"]);
    assert!(
        status.contains("0001 #159: waiting: couldn't read it"),
        "{status}"
    );
}

/// `land.pr_state` gives no time, so with a worker at work `merged` may be
/// an earlier run's of the branch.
#[test]
fn a_merged_answer_is_not_the_run_of_a_worker_at_work() {
    let state = "git config --file prs.cfg state.{branch}";
    let p = project("at-work-state", &format!("pr_state: Some({state:?})"));
    let key = format!("state.{}", branch("0001"));
    git(&p.dir, &["config", "--file", "prs.cfg", &key, "merged"]);
    assert_eq!(p.pr("0001"), "0001: waiting: its worker is still at work");
    p.hand_back("0001");
    assert!(p.pr("0001").contains(": merged"));
}

/// A pull request into another branch is judged by what merged into that
/// one, and not by what merged into the project's own.
#[test]
fn what_merged_since_is_read_on_the_pull_requests_own_base() {
    let p = on_github("own-base", "host_checks: true");
    let into = |base: &str, tip: &str| {
        p.pr_with(&|r| {
            r["baseRefName"] = json!(base);
            r["potentialMergeCommit"]["parents"]["nodes"][0]["oid"] = json!(tip);
        })
    };
    let main = git(&p.dir, &["rev-parse", "main"]);
    git(&p.dir, &["push", "--quiet", "origin", "main:release"]);
    assert_eq!(into("release", &main), "0001 #159: ready");
    // `main` changes the file 0001 changes: nothing to `release`.
    write(&p.dir, "one", "theirs\n");
    git(&p.dir, &["add", "one"]);
    git(&p.dir, &["commit", "--quiet", "-m", "theirs"]);
    git(&p.dir, &["push", "--quiet", "origin", "main"]);
    assert_eq!(into("release", &main), "0001 #159: ready");
    git(&p.dir, &["push", "--quiet", "origin", "main:release"]);
    let said = into("release", &git(&p.dir, &["rev-parse", "main"]));
    assert!(said.contains("needs a fix: take in the base: "), "{said}");
}

/// A push: the old head's green checks are never the new one's.
#[test]
fn a_push_between_two_readings_never_shows_the_old_heads_checks() {
    let p = on_github("own-push", "main: \"main\"");
    assert_eq!(p.pr("0001"), "0001 #159: ready");
    let old = p.pull("0001");
    push_item(&p, "0001", "more");
    // GitHub's answer is still all of the old head.
    p.github(std::slice::from_ref(&old));
    assert!(p.pr("0001").contains(": waiting: "));
    // Nor do the old head's failures become the new one's.
    let mut failed = old.clone();
    let head = old["headRefOid"].as_str().unwrap_or_default();
    failed["commits"]["nodes"][0]["commit"] = on_github::commit(head, &[("lint", Some("FAILURE"))]);
    p.github(&[failed]);
    assert!(p.pr("0001").contains(": waiting: "));
    // Then the new head, with the old one's checks beside it.
    let mut half = p.pull("0001");
    half["commits"] = old["commits"].clone();
    p.github(&[half]);
    assert!(p.pr("0001").contains(": waiting: "));
    // Then the new head, its checks not begun.
    p.pushed_at("2099-01-01T00:00:00Z");
    let said = p.pr_with(&|r| {
        let head = r["headRefOid"].as_str().unwrap_or_default().to_owned();
        r["commits"]["nodes"][0]["commit"] = on_github::commit(&head, &[]);
    });
    assert_eq!(said, "0001 #159: waiting: no check has reported yet");
}

/// A few pull requests are asked for together, never in a call each.
#[test]
fn a_few_pull_requests_are_read_together() {
    let p = on_github("own-once", "main: \"main\"");
    let asked = || fs::read_to_string(p.dir.join("asked")).map_or(0, |t| t.lines().count());
    let lines = |out: String| out.lines().filter(|l| l.starts_with("pr  ")).count();
    let before = asked();
    assert_eq!(lines(p.ok(&["status"])), 2);
    // One for what merged; for the lines, one that finds them and one for
    // the checks of the open ones (ticket 0294).
    assert_eq!(asked(), before + 3);
}

/// Ticket 0256: one by its number, read afresh, whoever's it is.
#[test]
fn a_pull_request_is_answered_for_by_its_number() {
    let p = on_github("own-number", "main: \"main\"");
    assert_eq!(p.pr("#161"), "#161 change 161: ready");
    assert_eq!(p.pr("161"), "#161 change 161: ready");
    assert_eq!(
        p.pr("https://github.com/o/r/pull/161"),
        "#161 change 161: ready"
    );
    // An item's id stays the item's.
    assert_eq!(p.pr("0002"), "0002 #161: ready");
    let merged = on_github::merged(p.pull("0002"), "2099-01-01T00:00:00Z", "0123456789abcdef");
    p.github(&[merged]);
    assert_eq!(p.pr("#161"), "#161 change 161: merged as 0123456789ab");
    let out = p.crew(&p.dir, &["pr", "#99"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
}

/// A fork's branch may have the name of one here: neither that one's run nor
/// the project's verdict of it is the fork's.
#[test]
fn a_forks_pull_request_takes_no_verdict_from_a_branch_of_its_name_here() {
    let p = on_github(
        "own-fork",
        &format!("main: \"main\", pr_ready: Some({FROM_FILE:?})"),
    );
    assert_eq!(p.pr("#161"), "#161 change 161: ready");
    let mut fork = p.pull("0002");
    fork["headRepositoryOwner"]["login"] = json!("someone");
    p.github(&[fork]);
    assert_eq!(
        p.pr("#161"),
        "#161 change 161: waiting: its branch is in a fork, which isn't read here"
    );
}

/// An item the project lists is never taken for a pull request, though it
/// has no run and is on no course.
#[test]
fn a_listed_items_number_is_never_a_pull_requests() {
    let p = on_github("own-listed", "main: \"main\"");
    assert_eq!(p.pr("161"), "#161 change 161: ready");
    let ron = fs::read_to_string(p.dir.join("shuyi-crew.ron")).unwrap_or_else(|e| panic!("{e}"));
    write(
        &p.dir,
        "shuyi-crew.ron",
        &ron.replace("echo none", "echo 161"),
    );
    let out = p.crew(&p.dir, &["pr", "161"]);
    let said = String::from_utf8_lossy(&out.stderr);
    assert!(said.contains("no run of `161`"), "{out:?}");
    assert_eq!(p.pr("#161"), "#161 change 161: ready");
}
