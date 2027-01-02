//! Finished work frees its build folders (ticket 0274): the step that moves
//! them out of the worktrees, the process that deletes them, and what stays.
//! Each test makes a repository of its own, its worktrees and their build
//! folders in it, a few small files each.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

const HOUR: u64 = 3600;

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(dir).output();
    let out = out.unwrap_or_else(|e| panic!("git didn't run: {e}"));
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn write(path: &Path, text: &str) {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).unwrap_or_else(|e| panic!("{e}"));
    }
    fs::write(path, text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn print_file(path: &str) -> String {
    if cfg!(windows) {
        format!("type {}", path.replace('/', "\\"))
    } else {
        format!("cat {path}")
    }
}

fn names(dir: &Path) -> Vec<String> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect()
}

/// A project with a course of the items `0001`..., a worker's handle on
/// each, and a build folder in each worktree.
struct Project {
    dir: PathBuf,
    /// Held back: the deletion waits while this file is there.
    held: PathBuf,
}

impl Project {
    fn new(name: &str, items: usize) -> Self {
        Self::with(name, items, "build_folders: [\"target\"], ")
    }

    fn with(name: &str, items: usize, folders: &str) -> Self {
        let top = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("output")
            .join(name);
        let _ = fs::remove_dir_all(&top);
        let dir = top.join("repo");
        let ids: Vec<String> = (1..=items).map(|n| format!("{n:04}")).collect();
        let (items_cmd, graph) = (print_file("items.txt"), print_file("graph.json"));
        let (fp, pairs) = (print_file("fp/{id}.json"), print_file("conflicts.json"));
        let pairs = if cfg!(windows) {
            format!("{pairs} & rem {{ids}}")
        } else {
            format!("{pairs} # {{ids}}")
        };
        write(
            &dir.join("shuyi-crew.ron"),
            &format!(
                "(version: 1, commands: (items: {items_cmd:?}, footprint: {fp:?}, conflicts: \
                 {pairs:?}, graph: Some({graph:?}), checks: []), session: Some(({folders}cores: \
                 1, memory_mib: 1, disk_mib: 1)))\n"
            ),
        );
        let graph: Vec<Value> = ids
            .iter()
            .map(|id| {
                json!({"id": id, "title": id, "branch": format!("t{id}-x"),
                       "model": "opus-5.5 / gpt-6.1-sol", "effort": "high"})
            })
            .collect();
        write(
            &dir.join("graph.json"),
            &json!({ "items": graph }).to_string(),
        );
        write(&dir.join("conflicts.json"), "{\"pairs\": []}");
        write(&dir.join("items.txt"), &(ids.join("\n") + "\n"));
        for id in &ids {
            let fp = json!({"paths": [{"path": format!("src/{id}.rs"), "planned": false,
                "reasons": []}], "resources": []});
            write(&dir.join(format!("fp/{id}.json")), &fp.to_string());
        }
        write(&dir.join(".gitignore"), "/target\n/ignored.txt\n");
        git(&dir, &["init", "--quiet", "--initial-branch=main"]);
        git(&dir, &["config", "user.name", "test"]);
        git(&dir, &["config", "user.email", "test@example.invalid"]);
        git(&dir, &["config", "commit.gpgsign", "false"]);
        git(&dir, &["add", "."]);
        git(&dir, &["commit", "--quiet", "-m", "start"]);

        let it = Self {
            dir,
            held: top.join("held"),
        };
        let charter = it.ok(&["charter"]);
        let id = charter.lines().find_map(|l| l.strip_prefix("read     "));
        let id = id.and_then(|l| l.split_whitespace().next());
        let id = id.unwrap_or_else(|| panic!("no read id in:\n{charter}"));
        let agents = items.to_string();
        let all = format!("0001-{items:04}");
        it.ok(&[
            "course",
            &all,
            "--harness",
            "claude-code",
            "--agents",
            &agents,
            "--ack",
            id,
        ]);
        for id in &ids {
            it.ok(&["journal", "sessions", "--handle", &format!("{id}=a{id}")]);
            let tree = it.tree(id);
            write(&tree.join(format!("src/{id}.rs")), "// work\n");
            git(&tree, &["add", "."]);
            git(&tree, &["commit", "--quiet", "-m", "work"]);
            it.builds(id);
        }
        it
    }

    fn crew_in(&self, dir: &Path, args: &[&str]) -> Output {
        let out = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
            .args(args)
            .current_dir(dir)
            .env("SHUYI_CREW_REMOVING_HELD", &self.held)
            .output();
        let out = out.unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
        assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
        out
    }

    fn ok(&self, args: &[&str]) -> String {
        let out = self.crew_in(&self.dir, args);
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
    }

    /// A step's answer, checked against its schema.
    fn step(&self) -> Value {
        let said = self.ok(&["step"]);
        let answer: Value =
            serde_json::from_str(said.trim_end()).unwrap_or_else(|e| panic!("{e}: {said}"));
        let schema = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("schemas/step.v1.json");
        let schema = serde_json::from_str(&read(&schema)).unwrap_or_else(|e| panic!("{e}"));
        let schema = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
        let errors: Vec<String> = schema.iter_errors(&answer).map(|e| e.to_string()).collect();
        assert!(errors.is_empty(), "{errors:?} in {answer}");
        answer
    }

    fn tree(&self, item: &str) -> PathBuf {
        self.dir.join(".worktrees").join(item)
    }

    fn builds(&self, item: &str) {
        let target = self.tree(item).join("target");
        write(&target.join("debug/deps/a.o"), "built");
        write(&target.join("debug/a.exe"), "linked");
    }

    fn has_build(&self, item: &str) -> bool {
        self.tree(item).join("target/debug/deps/a.o").is_file()
    }

    fn ends(&self, item: &str, outcome: &[&str]) {
        let args = [&["journal", "finish", item][..], outcome].concat();
        self.crew_in(&self.tree(item), &args);
    }

    fn store(&self) -> PathBuf {
        self.dir.join(".git/shuyi-crew")
    }

    fn events(&self) -> Vec<Value> {
        read(&self.store().join("journal.jsonl"))
            .lines()
            .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
            .collect()
    }

    /// Journals `kind` now, on `branch`.
    fn journals(&self, branch: &str, kind: &Value) {
        let events = self.events();
        let at = SystemTime::now().duration_since(UNIX_EPOCH);
        let at = at.map_or(0, |d| d.as_secs());
        let mut event = json!({"v": 1, "id": format!("E{}", events.len() + 1), "at": at,
            "branch": branch, "head": null});
        if let (Some(event), Some(kind)) = (event.as_object_mut(), kind.as_object()) {
            event.extend(kind.clone());
        }
        let mut file = fs::OpenOptions::new()
            .append(true)
            .open(self.store().join("journal.jsonl"))
            .unwrap_or_else(|e| panic!("{e}"));
        writeln!(file, "{event}").unwrap_or_else(|e| panic!("{e}"));
    }

    /// The watcher's word on `item`'s pull request.
    fn pr_is(&self, item: &str, verdict: &str) {
        let line = json!({"item": item, "branch": format!("t{item}-x"), "verdict": verdict,
            "line": verdict});
        let event = json!({"kind": "pull-requests", "moved": false, "prs": [line]});
        self.journals("main", &event);
    }

    /// Has all that was journaled be `secs` older.
    fn ages(&self, secs: u64) {
        let mut text = String::new();
        for mut e in self.events() {
            e["at"] = json!(e["at"].as_u64().unwrap_or_default().saturating_sub(secs));
            text.push_str(&e.to_string());
            text.push('\n');
        }
        write(&self.store().join("journal.jsonl"), &text);
    }

    /// `item` landed, closed by Shuyi Crew itself at its merge.
    fn lands(&self, item: &str) {
        let start = self
            .events()
            .into_iter()
            .find(|e| e["kind"] == "start" && e["item"] == item);
        let start = start.unwrap_or_else(|| panic!("{item} has no start"));
        let why = "pull request #7 merged, seen at the branch's tip a1; closed by `shuyi-crew`";
        self.journals(
            &format!("t{item}-x"),
            &json!({"kind": "finish", "item": item, "outcome": "landed", "start": start["id"],
                "why": why}),
        );
        self.ready(&[]);
    }

    /// `items` are the ready ones from now on.
    fn ready(&self, items: &[&str]) {
        write(&self.dir.join("items.txt"), &(items.join("\n") + "\n"));
    }

    /// Waits until nothing is left to delete and it is noted.
    fn deleted(&self) {
        let end = Instant::now() + Duration::from_secs(60);
        let (removing, freed) = (self.store().join("removing"), self.store().join("freed"));
        while !(names(&removing).is_empty() && freed.is_file()) {
            assert!(Instant::now() < end, "{:?} is left", names(&removing));
            std::thread::sleep(Duration::from_millis(50));
        }
    }
}

/// A test that failed leaves no deletion waiting.
impl Drop for Project {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.held);
    }
}

/// A process that runs in `dir` until it is dropped.
struct Runs(Child);

impl Runs {
    fn in_folder(dir: &Path) -> Self {
        let (program, args) = if cfg!(windows) {
            ("ping", ["-n", "300", "127.0.0.1"].as_slice())
        } else {
            ("sleep", ["300"].as_slice())
        };
        let child = Command::new(program)
            .args(args)
            .current_dir(dir)
            .stdout(Stdio::null())
            .spawn();
        Self(child.unwrap_or_else(|e| panic!("{e}")))
    }
}

impl Drop for Runs {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

const WAITS: [&str; 3] = ["ended-unfinished", "--waits", "merge"];

#[test]
fn a_run_that_waits_for_its_merge_loses_its_build_and_nothing_else() {
    let p = Project::new("ready", 1);
    let tree = p.tree("0001");
    write(&tree.join("ignored.txt"), "mine");
    let charter = p.crew_in(&tree, &["charter"]);
    let charter = String::from_utf8_lossy(&charter.stdout).into_owned();
    let id = charter.split_whitespace().skip_while(|w| *w != "read");
    let id = id.skip(1).find(|w| w.starts_with('R'));
    let id = id.unwrap_or_else(|| panic!("no read id in:\n{charter}"));
    p.crew_in(&tree, &["claim", "src/0001.rs", "--ack", id]);
    p.ends("0001", &WAITS);
    let state = || {
        let mut all = BTreeMap::new();
        all.insert("head", git(&tree, &["rev-parse", "HEAD"]));
        all.insert("branch", git(&tree, &["branch", "--show-current"]));
        all.insert("status", git(&tree, &["status", "--porcelain"]));
        all.insert("ignored", read(&tree.join("ignored.txt")));
        all.insert("claims", read(&p.store().join("claims.ron")));
        all
    };
    let before = state();
    assert!(before["claims"].contains("src/0001.rs"), "{before:?}");

    for verdict in ["waiting", "needs a fix"] {
        p.pr_is("0001", verdict);
        p.step();
        assert!(p.has_build("0001"), "{verdict}");
    }
    p.pr_is("0001", "ready");
    p.step();
    assert!(!tree.join("target").exists());
    assert_eq!(state(), before);
    p.deleted();
    assert_eq!(read(&p.store().join("freed")).lines().count(), 1);
    // It comes back: its next build is its own, and stays while it works.
    p.ok(&["journal", "sessions", "--handle", "0001=b1"]);
    p.builds("0001");
    p.step();
    assert!(p.has_build("0001"));
}

#[test]
fn a_process_in_the_worktree_or_a_change_in_it_keeps_the_build() {
    let p = Project::new("busy", 2);
    for item in ["0001", "0002"] {
        p.ends(item, &WAITS);
        p.pr_is(item, "ready");
    }
    let change = p.tree("0002").join("new.txt");
    write(&change, "not committed");
    let runs = Runs::in_folder(&p.tree("0001").join("src"));
    p.step();
    assert!(p.has_build("0001"), "a process runs in it");
    assert!(p.has_build("0002"), "it has a change");
    drop(runs);
    p.step();
    assert!(!p.has_build("0001"));
    assert!(p.has_build("0002"));
    // A change has the six hours, and stays whatever happens.
    p.ages(6 * HOUR);
    p.step();
    assert!(!p.has_build("0002"));
    assert_eq!(read(&change), "not committed");
}

#[test]
fn an_abandoned_run_frees_at_once_and_a_capped_one_after_six_hours_if_not_resumed() {
    let p = Project::new("left", 2);
    p.ends("0001", &["abandoned"]);
    p.ends("0002", &["capped:context"]);
    p.ready(&["0002"]);
    p.step();
    assert!(!p.has_build("0001"));
    p.ages(6 * HOUR + 1);
    // This very step offers to resume it.
    let resumed = p.step();
    assert_eq!(resumed["resume"][0]["item"], "0002", "{resumed}");
    assert!(p.has_build("0002"));
    p.ready(&[]);
    p.journals(
        "t0002-x",
        &json!({"kind": "compacted", "worker": "t0002-x"}),
    );
    p.ages(6 * HOUR - 60);
    p.step();
    assert!(p.has_build("0002"), "a sign starts the six hours again");
    p.ages(61);
    let answer = p.step();
    assert!(!p.has_build("0002"), "{answer}");
}

#[test]
fn the_main_checkout_and_a_folder_no_step_made_keep_their_build() {
    let p = Project::new("others", 1);
    // An abandoned run a person started in the main checkout, and one there
    // that even says a step made it.
    write(&p.dir.join("target/a.o"), "the user's");
    for (branch, harness) in [("main", None), ("other", Some("claude-code"))] {
        let n = p.events().len() + 1;
        let mut start = json!({"kind": "start", "item": "--help",
            "worktree": p.dir.to_string_lossy().replace('\\', "/")});
        if let Some(harness) = harness {
            start["harness"] = json!(harness);
        }
        p.journals(branch, &start);
        let finish = json!({"kind": "finish", "item": "--help", "outcome": "abandoned",
            "start": format!("E{n}")});
        p.journals(branch, &finish);
        p.ages(7 * HOUR);
        p.step();
        assert!(p.dir.join("target/a.o").is_file(), "{harness:?}");
    }
    // The open run with no finish, as long as it has been.
    assert!(p.has_build("0001"));
}

#[cfg(windows)]
#[test]
fn a_file_open_in_the_build_leaves_all_of_it_until_it_is_closed() {
    let p = Project::new("open", 1);
    p.ends("0001", &["abandoned"]);
    p.ready(&[]);
    let target = p.tree("0001").join("target");
    let open = fs::File::open(target.join("debug/a.exe")).unwrap_or_else(|e| panic!("{e}"));
    let answer = p.step();
    assert_eq!(answer["notes"], json!([]), "no line on it");
    assert!(p.has_build("0001") && target.join("debug/a.exe").is_file());
    assert_eq!(names(&p.store().join("removing")), Vec::<String>::new());
    drop(open);
    p.step();
    assert!(!target.exists());
    p.deleted();
}

#[test]
fn a_step_waits_for_no_deletion_starts_one_alone_and_ends_one_cut_off() {
    let p = Project::new("deletes", 2);
    write(&p.held, "");
    p.ready(&[]);
    p.ends("0001", &["abandoned"]);
    p.step();
    let removing = p.store().join("removing");
    assert_eq!(names(&removing).len(), 1, "moved, and not deleted yet");
    // Its process has come up, and has the lock.
    let lock = || fs::File::open(p.store().join("removing.lock"));
    let is_held = || lock().is_ok_and(|f| f.try_lock().is_err());
    let end = Instant::now() + Duration::from_secs(60);
    while !is_held() {
        assert!(Instant::now() < end, "no deletion started");
        std::thread::sleep(Duration::from_millis(50));
    }
    // Another step returns too, and its folder waits for the same process.
    p.ends("0002", &["abandoned"]);
    p.step();
    assert_eq!(names(&removing).len(), 2);
    fs::remove_file(&p.held).unwrap_or_else(|e| panic!("{e}"));
    p.deleted();
    let noted = || read(&p.store().join("freed")).lines().count();
    let end = Instant::now() + Duration::from_secs(60);
    while noted() < 2 {
        assert!(Instant::now() < end, "{}", noted());
        std::thread::sleep(Duration::from_millis(50));
    }
    // What one killed halfway leaves: half a folder, and nobody's lock.
    while is_held() {
        std::thread::sleep(Duration::from_millis(50));
    }
    write(&removing.join("E3-1-1-0/debug/b.o"), "half");
    p.step();
    p.deleted();
}

#[test]
fn a_landed_runs_worktree_goes_six_hours_after_its_last_sign_with_its_build() {
    let p = Project::new("landed", 1);
    let tree = p.tree("0001");
    p.lands("0001");
    p.ages(6 * HOUR - 60);
    let kept = p.step();
    assert_eq!(kept["kept"][0]["item"], "0001", "{kept}");
    assert!(p.has_build("0001"), "whole while it may be at work");
    p.ages(60);
    let change = tree.join("new.txt");
    write(&change, "not committed");
    let kept = p.step();
    assert!(
        kept["kept"][0]["why"].to_string().contains("new.txt"),
        "{kept}"
    );
    assert!(p.has_build("0001"), "whole with a change in it");
    fs::remove_file(&change).unwrap_or_else(|e| panic!("{e}"));
    let runs = Runs::in_folder(&tree);
    let kept = p.step();
    assert!(
        kept["kept"][0]["why"].to_string().contains("runs in it"),
        "{kept}"
    );
    assert!(p.has_build("0001"), "whole with a process in it");
    drop(runs);
    write(&p.held, "");
    let gone = p.step();
    assert_eq!(gone["removed"][0]["item"], "0001", "{gone}");
    assert!(!tree.exists());
    // Its build is deleted after the step, not by it.
    assert_eq!(names(&p.store().join("removing")).len(), 1);
    fs::remove_file(&p.held).unwrap_or_else(|e| panic!("{e}"));
    p.deleted();
}

#[test]
fn what_was_freed_is_one_line_once_and_asks_for_nothing() {
    let p = Project::new("line", 1);
    let freed = p.store().join("freed");
    write(&freed, "E1 9663676416\n");
    assert_eq!(p.step()["freed"], Value::Null, "9 GiB wait");
    write(&freed, "E1 9663676416\nE2 2147483648\n");
    let said = p.ok(&["step", "--prose"]);
    let line = "Freed 11 GiB: the build folders of 2 finished items.";
    assert!(said.lines().any(|l| l == line), "{said}");
    assert!(!p.ok(&["step", "--prose"]).contains("Freed"));
    write(&freed, "E1 10737418240\n");
    assert_eq!(
        p.step()["freed"],
        json!({"runs": 1, "bytes": 10_737_418_240_u64})
    );
}

#[test]
fn a_project_that_names_no_build_folder_keeps_them_all() {
    let p = Project::with("unnamed", 2, "");
    p.ends("0001", &WAITS);
    p.pr_is("0001", "ready");
    p.ends("0002", &["abandoned"]);
    p.ready(&[]);
    p.ages(7 * HOUR);
    let answer = p.step();
    assert!(p.has_build("0001") && p.has_build("0002"));
    assert!(answer.get("freed").is_none(), "{answer}");
    assert!(!p.store().join("removing").exists());
}
