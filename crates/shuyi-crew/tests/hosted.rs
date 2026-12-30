//! The course hears a merge by itself (ticket 0134), on fixture projects in
//! temporary folders: the watcher listens for each open pull request of the
//! course, and on a merge does the whole of a landing's bookkeeping, with no
//! command typed.
//!
//! The host is played by files at the project's root: `land.pr_state` and
//! `land.pr_ready` read `prs.cfg` with git itself, `land.pr_wait` blocks
//! until `wake.<branch>` is there, and a stand-in `gh` ([`on_github`]) has the ended ones
//! and can't list the open ones, so `land.pr_state` says which are.
//! A pull request is squash-merged on `origin` without touching the
//! conductor's checkout, as a host does it.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::slice::from_mut;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use serde_json::{Value, json};

mod on_github;

use on_github::GH;

/// The project's `land.pr_state`.
const STATE: &str = "git config --file prs.cfg --default none pr.{branch}";

/// Its `land.pr_wait`, by git, so one line runs it on every platform: a
/// line for `sh` itself would have its `$` read by the shell around it.
const WAIT: &str = "git -c alias.hear=\"!sh wait.sh\" hear {branch}";

/// What [`WAIT`] runs: it says it listens, then blocks until it is woken, or
/// for about a minute, should its watcher be killed.
const WAIT_SH: &str = "echo x >> \"on.$1\"\nn=0\n\
                       until rm \"wake.$1\" 2>/dev/null || [ $n -ge 400 ]; do\n\
                       n=$((n+1))\nsleep 0.1\ndone\n";

/// A `land.pr_ready` a test can hold, by git as [`WAIT`] is.
const READY: &str = "git -c alias.verdict=\"!sh ready.sh\" verdict {branch}";

/// What [`READY`] runs: it waits while `hold` is there, about 40 s at most,
/// reads the verdict, and says so in `read` before it answers: what changes
/// after that line, this look can't have seen.
const READY_SH: &str = "n=0\nwhile [ -e hold ] && [ $n -lt 400 ]; do\n\
                        n=$((n+1))\nsleep 0.1\ndone\n\
                        said=$(git config --file prs.cfg \"ready.$1\")\n\
                        echo x >> read\necho \"$said\"\n";

/// Its `land.landed`: each call kept.
const LANDED: &str = "git config --file landed.cfg --add landed.item {item}";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"));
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

fn ignoring(command: &str, placeholder: &str) -> String {
    if cfg!(windows) {
        format!("{command} & rem {placeholder}")
    } else {
        format!("{command} # {placeholder}")
    }
}

fn branch(item: &str) -> String {
    format!("t{item}-x")
}

#[cfg(unix)]
fn executable(path: &Path) {
    use std::os::unix::fs::PermissionsExt as _;
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap_or_else(|e| panic!("{e}"));
}

#[cfg(not(unix))]
fn executable(_: &Path) {}

/// How long what a test waits for may take on a loaded machine.
const HANG: Duration = Duration::from_secs(300);

/// A watcher at work, stopped when the test ends.
struct Watcher {
    child: Child,
    /// The files its standard output and error go to: read while it works,
    /// and held open by nothing it started.
    out: PathBuf,
    err: PathBuf,
}

impl Watcher {
    /// What it printed, once it ended by itself.
    fn ended(mut self) -> (String, String) {
        let end = Instant::now() + HANG;
        while self.at_work() {
            assert!(
                Instant::now() < end,
                "the watcher didn't end: {}",
                self.said()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
        let status = self.child.wait().unwrap_or_else(|e| panic!("{e}"));
        assert!(status.success(), "{}", self.said());
        (text(&self.out), text(&self.err))
    }

    fn at_work(&mut self) -> bool {
        self.child
            .try_wait()
            .unwrap_or_else(|e| panic!("{e}"))
            .is_none()
    }

    /// Waits until `done`, which this watcher does while it works.
    fn until(&mut self, what: &str, mut done: impl FnMut() -> bool) {
        let end = Instant::now() + HANG;
        loop {
            let works = self.at_work();
            if done() {
                return;
            }
            assert!(
                works && Instant::now() < end,
                "never: {what}: {}",
                self.said()
            );
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Whether it works, and all it printed so far.
    fn said(&mut self) -> String {
        let status = match self.child.try_wait() {
            Ok(None) => "at work".to_owned(),
            Ok(Some(status)) => format!("ended, {status}"),
            Err(e) => e.to_string(),
        };
        format!(
            "a watcher {status}, which printed:\n{}{}",
            text(&self.out),
            text(&self.err)
        )
    }
}

fn text(path: &Path) -> String {
    let bytes = fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    String::from_utf8_lossy(&bytes).replace("\r\n", "\n")
}

impl Drop for Watcher {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Waits until `done`.
fn until(what: &str, mut done: impl FnMut() -> bool) {
    let end = Instant::now() + HANG;
    while !done() {
        assert!(Instant::now() < end, "never: {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// A project that lands by pull request, a course of its items in force.
struct Course {
    dir: PathBuf,
}

impl Course {
    /// `ready` items `0001`.., a course of them all with `agents` slots, the
    /// project's `land` fields beside `to` being `land`. The first step has
    /// started what fits.
    fn new(name: &str, ready: u32, agents: &str, land: &str) -> Self {
        let course = Self::project(name, ready, land);
        course.acked(&[
            "course",
            &format!("0001-{ready:04}"),
            "--harness",
            "claude-code",
            "--agents",
            agents,
        ]);
        course.handles();
        course
    }

    /// [`Course::new`]'s project, no course set.
    fn project(name: &str, ready: u32, land: &str) -> Self {
        let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
            .join("hosted")
            .join(name);
        let _ = fs::remove_dir_all(&root);
        // `origin` is on GitHub, so `gh` is asked.
        let dir = root.join("main");
        let origin = root.join("r.git");
        fs::create_dir_all(dir.join("fp")).unwrap_or_else(|e| panic!("{e}"));
        let ids: Vec<String> = (1..=ready).map(|i| format!("{i:04}")).collect();
        let items: Vec<Value> = ids
            .iter()
            .map(|id| {
                json!({"id": id, "title": format!("item {id}"), "branch": branch(id),
                       "model": "opus-5.5 / gpt-6.1-sol", "effort": "high"})
            })
            .collect();
        // One exclusive resource, which every item but the first writes too
        // where a test says so.
        let resources = r#"{"resources":[{"id":"rules","exclusive":true,"paths":["rules.txt"]}]}"#;
        write(&dir, "resources.json", resources);
        write(&dir, "wait.sh", WAIT_SH);
        write(&dir, "ready.sh", READY_SH);
        write(
            &dir,
            "shuyi-crew.ron",
            &format!(
                "(version: 1, commands: (items: {:?}, footprint: {:?}, conflicts: {:?}, \
                 graph: Some({:?}), resources: Some({:?}), checks: []), \
                 land: (to: PullRequest, {land}), \
                 session: Some((cores: 1, memory_mib: 1, disk_mib: 1)))\n",
                print_file("items.txt"),
                print_file("fp/{id}.json"),
                ignoring(&print_file("conflicts.json"), "{ids}"),
                print_file("graph.json"),
                print_file("resources.json"),
            ),
        );
        write(&dir, "graph.json", &json!({ "items": items }).to_string());
        write(&dir, "conflicts.json", r#"{"pairs":[]}"#);
        write(&dir, "items.txt", &(ids.join("\n") + "\n"));
        for id in &ids {
            let fp = json!({"paths": [{"path": format!("{id}.txt"), "planned": true,
                                       "reasons": []}], "resources": []});
            write(&dir, &format!("fp/{id}.json"), &fp.to_string());
        }
        on_github::gh(&dir);
        // The open ones can't be listed.
        for file in ["open.json", "pulls.json", "github.json"] {
            fs::remove_file(dir.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
        }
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
        // The host's side, which no commit holds.
        on_github::has(&dir, &[]);
        write(&dir, "prs.cfg", "");
        git(
            &dir,
            &["init", "--quiet", "--bare", &origin.to_string_lossy()],
        );
        on_github::origin(&dir, &origin);
        git(&dir, &["push", "--quiet", "origin", "main"]);
        Self { dir }
    }

    fn crew_in(&self, dir: &Path, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
            .args(args)
            .current_dir(dir)
            .env("SHUYI_CREW_GH", self.dir.join(GH))
            .output()
            .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
    }

    fn ok_in(&self, dir: &Path, args: &[&str]) -> String {
        let out = self.crew_in(dir, args);
        assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
        String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
    }

    fn ok(&self, args: &[&str]) -> String {
        self.ok_in(&self.dir, args)
    }

    /// `args` with a fresh read id, in `dir`.
    fn acked_in(&self, dir: &Path, args: &[&str]) -> String {
        let charter = self.ok_in(dir, &["charter"]);
        let read = charter
            .lines()
            .find_map(|l| l.strip_prefix("read     "))
            .and_then(|l| l.split_whitespace().next())
            .unwrap_or_else(|| panic!("no read id in:\n{charter}"));
        self.ok_in(dir, &[args, &["--ack", read]].concat())
    }

    fn acked(&self, args: &[&str]) -> String {
        self.acked_in(&self.dir, args)
    }

    /// Has `origin` be its folder, on no host.
    fn elsewhere(&self) {
        let url = self.dir.with_file_name("r.git");
        let url = url.to_string_lossy().replace('\\', "/");
        git(&self.dir, &["config", "remote.origin.url", &url]);
    }

    fn step(&self, args: &[&str]) -> Value {
        answer(self.ok(&[&["step"], args].concat()).trim_end())
    }

    fn events(&self) -> Vec<Value> {
        self.ok(&["journal"])
            .lines()
            .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
            .collect()
    }

    fn of_kind(&self, kind: &str) -> Vec<Value> {
        let mut events = self.events();
        events.retain(|e| e["kind"] == kind);
        events
    }

    /// The `finish landed` events of `item`.
    fn landings(&self, item: &str) -> Vec<Value> {
        let mut found = self.of_kind("finish");
        found.retain(|e| e["outcome"] == "landed" && e["item"] == item);
        found
    }

    fn started(&self, item: &str) -> bool {
        self.of_kind("start").iter().any(|e| e["item"] == item)
    }

    fn last(&self) -> String {
        let last = self.events().pop().unwrap_or_default();
        last["id"].as_str().unwrap_or("E0").to_owned()
    }

    /// A handle for each start that has none, as the conductor records them.
    fn handles(&self) {
        let events = self.events();
        for start in events.iter().filter(|e| e["kind"] == "start") {
            let has = events
                .iter()
                .any(|e| e["kind"] == "session" && e["start"] == start["id"]);
            if !has {
                let item = start["item"].as_str().unwrap_or_default();
                let handle = format!("{item}=worker-{item}");
                self.ok(&["journal", "sessions", "--handle", &handle]);
            }
        }
    }

    fn worktree(&self, item: &str) -> PathBuf {
        self.dir.join(".worktrees").join(item)
    }

    /// The worker of `item` commits its file and the exclusive one, claims
    /// both, and pushes; its pull request opens.
    fn work(&self, item: &str) {
        let at = self.worktree(item);
        write(&at, &format!("{item}.txt"), "work\n");
        write(&at, "rules.txt", item);
        self.acked_in(&at, &["claim", &format!("{item}.txt"), "rules.txt"]);
        git(&at, &["add", "."]);
        git(&at, &["commit", "--quiet", "-m", "work"]);
        git(&at, &["push", "--quiet", "origin", &branch(item)]);
        assert!(self.held(item) >= 2, "{}", self.claims());
        assert!(!self.claim_refs().is_empty(), "no claim ref on origin");
        self.pr(item, "open");
    }

    /// The worker hands `item` back: only the merge to come.
    fn hand_back(&self, item: &str) {
        let args = [
            "journal",
            "finish",
            item,
            "ended-unfinished",
            "--waits",
            "merge",
            "--why",
            "pushed",
        ];
        self.ok_in(&self.worktree(item), &args);
    }

    /// `land.pr_state` says `state` of `item`'s pull request from now on.
    fn pr(&self, item: &str, state: &str) {
        let key = format!("pr.{}", branch(item));
        git(&self.dir, &["config", "--file", "prs.cfg", &key, state]);
    }

    fn wake(&self, item: &str) {
        write(&self.dir, &format!("wake.{}", branch(item)), "");
    }

    /// How many times a listener has started for `item`.
    fn listeners(&self, item: &str) -> usize {
        fs::read_to_string(self.dir.join(format!("on.{}", branch(item))))
            .map_or(0, |t| t.lines().count())
    }

    /// Waits until exactly `count` listeners have started for `item`.
    fn until_listeners(&self, item: &str, count: usize, watchers: &mut [Watcher]) {
        self.listened(item, count, watchers)
            .unwrap_or_else(|why| panic!("{why}"));
    }

    /// [`Course::until_listeners`], the error saying the count and what
    /// `watchers` printed: at once when the count is passed, which it never
    /// comes back from, or when one of them ended short of it.
    fn listened(&self, item: &str, count: usize, watchers: &mut [Watcher]) -> Result<(), String> {
        let end = Instant::now() + HANG;
        loop {
            // Before the count, so what one that ended did is counted.
            let ended = watchers.iter_mut().any(|w| !w.at_work());
            let now = self.listeners(item);
            if now == count {
                return Ok(());
            }
            if ended || now > count || Instant::now() > end {
                let said: Vec<String> = watchers.iter_mut().map(Watcher::said).collect();
                return Err(format!(
                    "{now} listeners started for {item}, not {count}: {}",
                    said.join("\n")
                ));
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// The host squash-merges `item`'s pull request and deletes its branch;
    /// `land.pr_state` doesn't say so yet. Returns the merge's commit.
    fn squash(&self, item: &str) -> String {
        let branch = branch(item);
        let tip = git(&self.dir, &["rev-parse", &branch]);
        let base = git(&self.dir, &["ls-remote", "origin", "refs/heads/main"]);
        let base = base.split_whitespace().next().unwrap_or_default();
        git(&self.dir, &["fetch", "--quiet", "origin", "main"]);
        let tree = git(
            &self.dir,
            &["merge-tree", "--write-tree", base, tip.as_str()],
        );
        let merge = git(
            &self.dir,
            &["commit-tree", &tree, "-p", base, "-m", "squash"],
        );
        git(
            &self.dir,
            &[
                "push",
                "--quiet",
                "origin",
                &format!("{merge}:refs/heads/main"),
            ],
        );
        git(
            &self.dir,
            &["push", "--quiet", "origin", "--delete", &branch],
        );
        let pr = on_github::pr(7, &branch, &tip, base);
        let pr = on_github::merged(pr, "2099-01-01T00:00:00Z", &merge);
        on_github::has(&self.dir, &[pr]);
        merge
    }

    /// The host merges `item`'s pull request, and tells of it.
    fn merge(&self, item: &str) -> String {
        let merge = self.squash(item);
        self.pr(item, "merged");
        self.wake(item);
        merge
    }

    fn claims(&self) -> String {
        fs::read_to_string(self.dir.join(".git/shuyi-crew/claims.ron")).unwrap_or_default()
    }

    /// How many claims `item`'s branch holds here.
    fn held(&self, item: &str) -> usize {
        self.claims()
            .matches(&format!("\"{}\"", branch(item)))
            .count()
    }

    fn claim_refs(&self) -> String {
        git(
            &self.dir,
            &["ls-remote", "origin", "refs/shuyi-crew/claims/*"],
        )
    }

    fn has_branch(&self, item: &str) -> bool {
        !git(&self.dir, &["branch", "--list", &branch(item)]).is_empty()
    }

    /// The items `land.landed` ran for.
    fn told(&self) -> Vec<String> {
        fs::read_to_string(self.dir.join("landed.cfg"))
            .unwrap_or_default()
            .lines()
            .filter_map(|l| l.trim().strip_prefix("item = ").map(str::to_owned))
            .collect()
    }

    /// A watcher past the journal's last event, a timed pass every `every`
    /// seconds, given no harness: the course keeps it.
    fn watch(&self, every: &str) -> Watcher {
        self.watch_with(every, &self.last(), &[])
    }

    fn watch_with(&self, every: &str, after: &str, flags: &[&str]) -> Watcher {
        let args = ["watch", "--until-event", "--every", every, "--after", after];
        self.at_work(&self.dir, &[&args, flags].concat())
    }

    /// `args` at work in `dir`, as a background command is.
    fn at_work(&self, dir: &Path, args: &[&str]) -> Watcher {
        static WATCHERS: AtomicUsize = AtomicUsize::new(0);
        let n = WATCHERS.fetch_add(1, Ordering::Relaxed);
        let file = |what: &str| self.dir.with_file_name(format!("watcher-{n}.{what}"));
        let (out, err) = (file("out"), file("err"));
        let to = |path: &Path| fs::File::create(path).unwrap_or_else(|e| panic!("{e}"));
        let child = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
            .args(args)
            .current_dir(dir)
            .env("SHUYI_CREW_GH", self.dir.join(GH))
            .stdout(to(&out))
            .stderr(to(&err))
            .spawn()
            .unwrap_or_else(|e| panic!("{e}"));
        Watcher { child, out, err }
    }

    /// Nothing of `item`'s run is left but its journal.
    fn let_go(&self, item: &str) {
        assert_eq!(self.landings(item).len(), 1, "{:#?}", self.events());
        assert_eq!(self.held(item), 0, "{}", self.claims());
        assert_eq!(self.claim_refs(), "", "a claim ref is left on origin");
    }
}

/// `line`, a step's answer, checked against its schema.
fn answer(line: &str) -> Value {
    let value: Value = serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}"));
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("schemas/step.v1.json");
    let text = fs::read_to_string(path).unwrap_or_else(|e| panic!("{e}"));
    let schema: Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    let errors: Vec<String> = validator
        .iter_errors(&value)
        .map(|e| format!("at `{}`: {e}", e.instance_path()))
        .collect();
    assert!(errors.is_empty(), "{errors:?} in {value}");
    value
}

/// The items of `rows`.
fn items(rows: &Value) -> Vec<&str> {
    rows.as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["item"].as_str())
        .collect()
}

fn hears() -> String {
    format!("pr_state: Some({STATE:?}), pr_wait: Some({WAIT:?})")
}

/// 2026-12-20's second incident: a worker hands back, its pull request is
/// squash-merged on the host, and nobody types a thing. `--every 600`: only
/// the listener can have heard it.
#[test]
fn a_merge_on_the_host_is_a_whole_landing_with_no_command_typed() {
    let land = format!("{}, landed: Some({LANDED:?})", hears());
    let c = Course::new("incident", 2, "1", &land);
    assert!(c.started("0001") && !c.started("0002"));
    c.work("0001");
    c.hand_back("0001");
    // The waiting run takes no slot, but its exclusive claim holds 0002.
    let fp = json!({"paths": [], "resources": [{"id": "rules", "kind": "Exclusive",
                                                "reasons": []}]});
    write(&c.dir, "fp/0002.json", &fp.to_string());
    let mut watcher = c.watch("600");
    c.until_listeners("0001", 1, from_mut(&mut watcher));
    assert!(!c.started("0002"), "{:#?}", c.events());
    let commit = c.merge("0001");
    let (out, err) = watcher.ended();

    c.let_go("0001");
    let why = c.landings("0001")[0]["why"].clone();
    let why = why.as_str().unwrap_or_default();
    assert!(
        why.contains("pull/7") && why.contains(&commit[..12]),
        "{why}"
    );
    assert!(!c.worktree("0001").exists(), "{out}\n{err}");
    assert!(!c.has_branch("0001"), "{out}\n{err}");
    assert_eq!(c.told(), ["0001"], "{out}\n{err}");
    // One line, of the step's answer, and no event line beside it.
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 1, "{out}");
    let step = answer(lines[0]);
    assert_eq!(items(&step["launches"]), ["0002"], "{step}");
    assert_eq!(items(&step["landed"]), ["0001"], "{step}");
    assert_eq!(step["branches"], json!(["t0001-x"]), "{step}");
    let line = step["landed"][0]["line"].as_str().unwrap_or_default();
    assert!(line.len() <= 300, "{line}");
    assert!(
        line.starts_with("0001 landed: pull request https://github.com/o/r/pull/7 merged as ")
            && line.contains(&commit[..12])
            && line.ends_with("; started next: 0002"),
        "{line}"
    );
    // Still listed by the project, it isn't started again.
    let starts = c.of_kind("start");
    assert_eq!(starts.iter().filter(|e| e["item"] == "0001").count(), 1);
    // The next steps do none of it again.
    c.handles();
    for _ in 0..2 {
        let again = c.step(&[]);
        assert!(again["landed"].is_null(), "{again}");
        assert_eq!(again["launches"], json!([]), "{again}");
    }
    assert_eq!(c.told(), ["0001"]);
}

/// A course whose workers are chats of their own has no watcher (ticket
/// 0097): the worker's own chat waits for the merge, and its ended turn
/// brings the conductor to `watch --now`, which does the landing whole.
#[test]
fn a_chat_waits_for_its_merge_and_the_conductors_next_look_lands_it() {
    let land = format!("{}, landed: Some({LANDED:?})", hears());
    let c = Course::new("chat-merge", 2, "1", &land);
    c.ok(&["journal", "sessions", "--handle", "0001=local_a"]);
    c.work("0001");
    let now = || c.ok(&["watch", "--now", "--prose"]);
    let quiet = now();
    assert!(quiet.starts_with("Nothing new since E"), "{quiet}");
    assert_eq!(c.listeners("0001"), 0, "one look keeps no listener");
    // Green, and only the merge to come: its slot is free at once.
    c.hand_back("0001");
    let handed = now();
    assert!(handed.contains("launch 0002 with model"), "{handed}");
    c.ok(&["journal", "sessions", "--handle", "0002=local_b"]);
    let mut waiting = c.at_work(&c.dir, &["pr", "0001", "--wait"]);
    c.until_listeners("0001", 1, from_mut(&mut waiting));
    let events = c.events().len();
    c.merge("0001");
    let (out, err) = waiting.ended();
    assert_eq!(out.trim(), "merged", "{err}");
    assert_eq!(c.events().len(), events, "the wait journals nothing");
    let told = now();
    c.let_go("0001");
    assert!(told.contains("0001 landed: pull request"), "{told}");
    assert!(!c.worktree("0001").exists(), "{told}");
    assert_eq!(c.told(), ["0001"]);
    let quiet = now();
    assert_eq!(quiet.lines().count(), 1, "{quiet}");
    // One the user closes says so too, and one never opened is an error.
    c.pr("0002", "closed");
    let out = c.crew_in(&c.dir, &["pr", "0002", "--wait"]);
    let said = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    assert_eq!(said, "closed without merging", "{out:?}");
    c.pr("0002", "none");
    let out = c.crew_in(&c.dir, &["pr", "0002", "--wait"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
}

/// The host may say `merged` before its merge can be proven. Where the
/// workers are chats nothing looks again by itself, so the one look goes on
/// a little (ticket 0097).
#[test]
fn one_look_waits_a_little_for_a_merges_proof() {
    let c = Course::new("chat-proof", 1, "1", &hears());
    c.ok(&["journal", "sessions", "--handle", "0001=local_a"]);
    c.work("0001");
    c.hand_back("0001");
    c.ok(&["watch", "--now", "--prose"]);
    c.pr("0001", "merged");
    let looking = c.at_work(&c.dir, &["watch", "--now", "--prose"]);
    std::thread::sleep(Duration::from_secs(2));
    c.merge("0001");
    let (out, err) = looking.ended();
    assert!(out.contains("0001 landed: pull request"), "{out}\n{err}");
}

/// Journal problem E2797: the host tells of the merge and still answers
/// `open`. The state is read again until it says so, long before the next
/// timed pass, and a new listener is already beside it.
#[test]
fn a_merge_the_host_still_calls_open_is_heard_soon_after() {
    let c = Course::new("stale", 2, "1", &hears());
    c.work("0001");
    c.hand_back("0001");
    let mut watcher = c.watch("600");
    c.until_listeners("0001", 1, from_mut(&mut watcher));
    c.squash("0001");
    c.wake("0001");
    c.until_listeners("0001", 2, from_mut(&mut watcher));
    assert_eq!(c.landings("0001").len(), 0);
    c.pr("0001", "merged");
    // `--every 600`: no timed pass can have read it.
    watcher.ended();
    c.let_go("0001");
}

/// Whatever became of the session: still at work, or its start closed by
/// hand with another outcome. A worker that may be at work keeps its
/// worktree.
#[test]
fn a_merge_lands_a_run_at_work_and_one_closed_by_hand() {
    let c = Course::new("at-work", 1, "1", &hears());
    c.work("0001");
    let mut watcher = c.watch("600");
    c.until_listeners("0001", 1, from_mut(&mut watcher));
    c.merge("0001");
    let (out, _) = watcher.ended();
    c.let_go("0001");
    let step = answer(out.lines().last().unwrap_or_default());
    assert_eq!(items(&step["kept"]), ["0001"], "{step}");
    assert!(c.worktree("0001").exists() && c.has_branch("0001"));

    let c = Course::new("by-hand", 1, "1", &hears());
    c.work("0001");
    c.ok(&[
        "journal",
        "finish",
        "0001",
        "abandoned",
        "--branch",
        "t0001-x",
    ]);
    let mut watcher = c.watch("600");
    c.until_listeners("0001", 1, from_mut(&mut watcher));
    c.merge("0001");
    watcher.ended();
    c.let_go("0001");
}

/// The land lock that item's push holds goes at the merge too, so the next
/// in its queue lands with nobody looking first.
#[test]
fn a_merge_frees_the_land_lock_its_push_held() {
    let c = Course::new("lock", 1, "1", &hears());
    c.work("0001");
    let at = c.worktree("0001");
    let report = json!({
        "schema": "shuyi-crew/work-report/v1", "item": "0001", "failed": [], "skipped": [],
        "unverified": [], "outside_scope": [], "changed": [],
        "acceptance": [{"line": "it works", "result": "pass", "ref": "test a"}],
        "questions": [], "proposed": [], "subagents": {"total": 0, "most_at_once": 0},
        "problems": [],
    });
    write(&c.dir, "report.json", &report.to_string());
    let file = c.dir.join("report.json");
    c.ok_in(&at, &["report", "0001", "--file", &file.to_string_lossy()]);
    c.acked_in(&at, &["land", "0001"]);
    let lock = || git(&c.dir, &["ls-remote", "origin", "refs/shuyi-crew/land"]);
    assert_ne!(lock(), "");
    c.hand_back("0001");
    let mut watcher = c.watch("600");
    c.until_listeners("0001", 1, from_mut(&mut watcher));
    assert_ne!(lock(), "");
    c.merge("0001");
    watcher.ended();
    assert_eq!(lock(), "");
    let freed = c.of_kind("land-lock");
    let freed: Vec<_> = freed.iter().filter(|e| e["why"] == "merged").collect();
    assert_eq!(freed.len(), 1, "{freed:?}");
    c.let_go("0001");
}

/// Side by side too, where a landing takes the lock only to merge: one a push
/// has held since before the project named `land.host_checks` goes when its
/// item lands (ticket 0252).
#[test]
fn a_merge_side_by_side_frees_the_lock_an_old_push_held() {
    let c = Course::new(
        "lock-old",
        1,
        "1",
        &format!("host_checks: true, {}", hears()),
    );
    c.work("0001");
    let name = branch("0001");
    let rev = |rev: &str| git(&c.dir, &["rev-parse", rev]);
    let message = format!(
        "Land refs/shuyi-crew/land\n\nItem: 0001\nBranch: {name}\nMain: main\nHost: h\nPid: 1\n\
         Started: 1\nState: pushed\nBase: {}\nHead: {}\nTree: {}\n",
        rev("origin/main"),
        rev(&name),
        rev(&format!("{name}^{{tree}}")),
    );
    let commit = git(&c.dir, &["commit-tree", "HEAD^{tree}", "-m", &message]);
    let to = format!("{commit}:refs/shuyi-crew/land");
    git(&c.dir, &["push", "--quiet", "origin", &to]);
    c.hand_back("0001");
    c.squash("0001");
    c.pr("0001", "merged");
    c.watch("600").ended();
    let lock = git(&c.dir, &["ls-remote", "origin", "refs/shuyi-crew/land"]);
    assert_eq!(lock, "");
    c.let_go("0001");
}

/// Merged while no watcher ran: seen by the first look, no event needed.
#[test]
fn a_merge_before_the_watcher_started_is_handled_at_its_start() {
    let c = Course::new("before", 2, "1", &hears());
    c.work("0001");
    c.hand_back("0001");
    c.squash("0001");
    c.pr("0001", "merged");
    c.watch("600").ended();
    c.let_go("0001");
    assert_eq!(c.listeners("0001"), 0);
}

#[test]
fn two_watchers_write_one_landing_and_release_once() {
    let c = Course::new("two", 1, "1", &hears());
    c.work("0001");
    c.hand_back("0001");
    let mut both = [c.watch("600"), c.watch("600")];
    c.until_listeners("0001", 2, &mut both);
    c.squash("0001");
    c.pr("0001", "merged");
    // One is woken; the other reads it on time or is woken next.
    c.wake("0001");
    until("the first took it", || !c.dir.join("wake.t0001-x").exists());
    c.wake("0001");
    for watcher in both {
        watcher.ended();
    }
    c.let_go("0001");
    let released = c.of_kind("release");
    assert_eq!(released.len(), 1, "{released:#?}");
}

/// A `finish landed` written by hand, the claims and the worktree still
/// there: the next step plans what they held, with no `release --holder`,
/// which has nothing left to do and says so.
#[test]
fn a_landing_by_hand_frees_its_claims_at_the_next_step() {
    let c = Course::new("hand", 2, "1", &hears());
    c.work("0001");
    let fp = json!({"paths": [], "resources": [{"id": "rules", "kind": "Exclusive",
                                                "reasons": []}]});
    write(&c.dir, "fp/0002.json", &fp.to_string());
    c.ok(&["journal", "finish", "0001", "landed", "--branch", "t0001-x"]);
    assert!(c.held("0001") >= 2);
    let step = c.step(&[]);
    assert_eq!(items(&step["launches"]), ["0002"], "{step}");
    c.let_go("0001");
    let again = c.ok(&["release", "--holder", "t0001-x"]);
    assert!(again.contains("holds no claim"), "{again}");
}

/// `release --holder` of a landed branch, its worktree still there.
#[test]
fn a_landed_branch_is_no_live_run_to_release() {
    let c = Course::new("holder", 1, "1", &hears());
    c.work("0001");
    let live = c.crew_in(&c.dir, &["release", "--holder", "t0001-x"]);
    assert_eq!(live.status.code(), Some(3), "{live:?}");
    c.ok(&["journal", "finish", "0001", "landed", "--branch", "t0001-x"]);
    assert!(c.worktree("0001").exists());
    c.ok(&["release", "--holder", "t0001-x"]);
    c.let_go("0001");
}

/// `journal finish` takes the start and the branch of one run, refuses
/// those of two, and a second `finish landed` writes nothing.
#[test]
fn a_finish_takes_what_agrees_and_a_second_landing_writes_nothing() {
    let c = Course::new("flags", 2, "2", &hears());
    let start = |item: &str| {
        let starts = c.of_kind("start");
        let start = starts.iter().find(|e| e["item"] == item);
        start.map_or_default(|e| e["id"].as_str().unwrap_or_default().to_owned())
    };
    let finish = |branch: &str, start: &str| {
        c.crew_in(
            &c.dir,
            &[
                "journal", "finish", "0001", "landed", "--branch", branch, "--start", start,
            ],
        )
    };
    for (branch, start) in [("t0002-x", start("0001")), ("t0001-x", start("0002"))] {
        let out = finish(branch, &start);
        let said = String::from_utf8_lossy(&out.stderr).into_owned();
        assert_eq!(out.status.code(), Some(3), "{out:?}");
        assert!(said.contains(&start) && said.contains(branch), "{said}");
    }
    assert_eq!(c.landings("0001").len(), 0);
    for _ in 0..2 {
        let out = finish("t0001-x", &start("0001"));
        assert!(out.status.success(), "{out:?}");
    }
    c.ok(&["journal", "finish", "0001", "landed", "--branch", "t0001-x"]);
    assert_eq!(c.landings("0001").len(), 1);
}

/// An event that leaves the pull request open (a push, a draft made ready)
/// releases nothing, however often, and the watcher listens again.
#[test]
fn an_open_pull_request_keeps_its_claims_and_the_store_is_free_meanwhile() {
    let c = Course::new("open", 1, "1", &hears());
    c.work("0001");
    c.hand_back("0001");
    let mut watcher = c.watch("600");
    for n in 1..=3 {
        c.until_listeners("0001", n, from_mut(&mut watcher));
        // Sooner, three times in a row, it would wait for a timed pass.
        std::thread::sleep(Duration::from_millis(2500));
        c.wake("0001");
    }
    c.until_listeners("0001", 4, from_mut(&mut watcher));
    // With a listener blocked, the store answers at once.
    let began = Instant::now();
    c.ok(&["journal", "sessions", "--handle", "0001=worker-0001"]);
    c.acked(&["mode", "attended"]);
    assert!(began.elapsed() < Duration::from_secs(60));
    assert!(watcher.at_work());
    assert!(c.held("0001") >= 2, "{}", c.claims());
    assert_eq!(c.of_kind("release").len(), 0);
    assert_eq!(c.landings("0001").len(), 0);
    c.merge("0001");
    watcher.ended();
    c.let_go("0001");
}

/// Closed unmerged: one line, nothing landed, nothing released; and a
/// watcher that starts later doesn't say it again.
#[test]
fn a_pull_request_closed_unmerged_wakes_with_one_line_and_releases_nothing() {
    let c = Course::new("closed", 1, "1", &hears());
    c.work("0001");
    let after = c.last();
    let mut watcher = c.watch_with("600", &after, &["--prose"]);
    c.until_listeners("0001", 1, from_mut(&mut watcher));
    c.pr("0001", "closed");
    c.wake("0001");
    let (out, _) = watcher.ended();
    let said: Vec<&str> = out.lines().filter(|l| l.contains("unmerged")).collect();
    assert_eq!(said.len(), 1, "{out}");
    assert!(
        said[0].starts_with("0001's pull request was closed unmerged"),
        "{out}"
    );
    assert_eq!(c.landings("0001").len(), 0);
    assert_eq!(c.of_kind("release").len(), 0);
    assert!(c.held("0001") >= 2);
    let mut later = c.watch("1");
    std::thread::sleep(Duration::from_secs(5));
    assert!(later.at_work(), "it said the same close again");
    assert_eq!(c.of_kind("pull-request-closed").len(), 1);
}

/// A merge that starts nothing, another run still at work, wakes the
/// conductor all the same: that run may wait for its `[shuyi-landed]`.
#[test]
fn a_merge_that_starts_nothing_is_told_in_one_line() {
    let c = Course::new("told", 2, "2", &hears());
    assert!(c.started("0002"));
    c.work("0001");
    c.hand_back("0001");
    let mut watcher = c.watch_with("600", &c.last(), &["--prose"]);
    c.until_listeners("0001", 1, from_mut(&mut watcher));
    c.merge("0001");
    let (out, _) = watcher.ended();
    c.let_go("0001");
    assert!(!c.worktree("0001").exists() && !c.has_branch("0001"));
    let said: Vec<&str> = out.lines().filter(|l| l.contains("landed")).collect();
    assert_eq!(said.len(), 1, "{out}");
    assert!(said[0].starts_with("0001 landed: pull request "), "{out}");
    assert!(!said[0].contains("started next"), "{out}");
}

/// With no `land.pr_wait`, or one that fails, the timed read hears it.
#[test]
fn without_a_listener_the_merge_is_heard_at_the_next_timed_pass() {
    // Says it was started, then fails.
    let fails = "git -c alias.hear=\"!sh fail.sh\" hear {branch}";
    let failing = format!("pr_state: Some({STATE:?}), pr_wait: Some({fails:?})");
    for (name, land, notes) in [
        ("timed", format!("pr_state: Some({STATE:?})"), 0),
        ("failing", failing, 1),
    ] {
        let c = Course::new(name, 2, "1", &land);
        c.work("0001");
        c.hand_back("0001");
        write(&c.dir, "fail.sh", "echo x >> \"on.$1\"\nexit 1\n");
        let mut watcher = c.watch("1");
        // Each failure is tried again at the next timed pass alone.
        c.until_listeners("0001", 3 * notes, from_mut(&mut watcher));
        std::thread::sleep(Duration::from_secs(3));
        c.squash("0001");
        c.pr("0001", "merged");
        let (_, err) = watcher.ended();
        c.let_go("0001");
        let said = err.matches("`land.pr_wait` failed 3 times").count();
        assert_eq!(said, notes, "{name}: {err}");
    }
}

/// A project on another host that names neither command: one note, and
/// nothing listens.
#[test]
fn a_project_without_the_commands_is_told_once_and_listens_for_nothing() {
    let c = Course::new("neither", 1, "1", "");
    c.elsewhere();
    c.work("0001");
    c.hand_back("0001");
    let before = c.events().len();
    let watcher = c.watch("1");
    std::thread::sleep(Duration::from_secs(4));
    c.merge("0001");
    std::thread::sleep(Duration::from_secs(4));
    assert_eq!(c.events().len(), before, "{:#?}", c.events());
    c.ok(&["journal", "finish", "0001", "landed", "--branch", "t0001-x"]);
    let (out, err) = watcher.ended();
    assert_eq!(err.matches("names no `land.pr_state`").count(), 1, "{err}");
    // With no `--harness`, the event alone, as before.
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 1, "{out}");
    assert!(lines[0].contains("\"kind\":\"finish\""), "{out}");
}

/// Of two runs `land.pr_state` says merged by a squash, GitHub's answer for
/// one can't be read: it stays a run and is said, and the other is closed.
#[test]
fn one_unread_pull_request_keeps_no_other_from_its_proof() {
    let c = Course::new("one-unread", 2, "2", &hears());
    for item in ["0001", "0002"] {
        let at = c.worktree(item);
        write(&at, &format!("{item}.txt"), "work\n");
        git(&at, &["add", "."]);
        git(&at, &["commit", "--quiet", "-m", "work"]);
        git(&at, &["push", "--quiet", "origin", &branch(item)]);
        c.pr(item, "merged");
    }
    let row = |item: &str| {
        let tip = git(&c.worktree(item), &["rev-parse", "HEAD"]);
        let pr = on_github::pr(7, &branch(item), &tip, "0");
        on_github::merged(pr, "2099-01-01T00:00:00Z", "0")
    };
    let mut unread = row("0002");
    unread["state"] = json!("NEW_WORD");
    on_github::has(&c.dir, &[row("0001"), unread]);
    let out = c.crew_in(&c.dir, &["status"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(c.landings("0001").len(), 1, "{out:?}");
    assert_eq!(c.landings("0002").len(), 0, "{out:?}");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("GitHub's answer can't be read"), "{err}");
}

/// Ticket 0254: on GitHub, one that names neither has its merge proven and
/// its run closed all the same, by Shuyi Crew's own reading, and the watcher
/// says nothing of a missing command.
#[test]
fn a_project_on_github_that_names_nothing_has_its_merge_heard_and_its_run_closed() {
    let c = Course::new("own-merge", 1, "1", "");
    c.work("0001");
    c.hand_back("0001");
    let commit = c.squash("0001");
    let (out, err) = c.watch("1").ended();
    c.let_go("0001");
    let why = c.landings("0001")[0]["why"].to_string();
    assert!(
        why.contains("pull/7") && why.contains(&commit[..12]),
        "{why}"
    );
    assert!(!err.contains("land.pr_state"), "{err}");
    assert!(out.contains("0001"), "{out}");
}

/// Moved here from 0185: a listener's exit has the verdicts read at once,
/// and a change no listener tells of is heard at the next timed read.
///
/// Each verdict changes only once the watcher's first look has read the one
/// before (ticket 0224), whether that look comes before the test has seen
/// the listener or long after: a change it found by itself would end the
/// watcher with the listener's wake not taken, left for the next one's.
#[test]
fn a_listeners_exit_reads_the_verdicts_at_once_and_time_does_the_rest() {
    for (name, late) in [("verdicts", false), ("verdicts-late", true)] {
        verdicts(name, late);
    }
}

/// The test above, the first look at the verdict held back when `late`.
fn verdicts(name: &str, late: bool) {
    let land = format!("{}, pr_ready: Some({READY:?})", hears());
    let c = Course::new(name, 1, "1", &land);
    c.work("0001");
    c.hand_back("0001");
    let says = |what: &str| {
        git(
            &c.dir,
            &["config", "--file", "prs.cfg", "ready.t0001-x", what],
        )
    };
    let hold = || write(&c.dir, "hold", "");
    let let_go = || fs::remove_file(c.dir.join("hold")).unwrap_or_else(|e| panic!("{e}"));
    let reads = || fs::read_to_string(c.dir.join("read")).map_or(0, |t| t.lines().count());
    says("pending checks");
    if late {
        hold();
    }
    // The first look at the base is journaled, and wakes nobody.
    let looks = c.of_kind("pull-requests").len();
    let mut watcher = c.watch_with("600", &c.last(), &["--prose"]);
    c.until_listeners("0001", 1, from_mut(&mut watcher));
    if late {
        std::thread::sleep(Duration::from_secs(1));
        assert_eq!(c.of_kind("pull-requests").len(), looks);
        let_go();
    }
    watcher.until("its first look", || {
        c.of_kind("pull-requests").len() > looks
    });
    says("ready");
    // The look the wake brings is held until the next listener is up, so
    // it is stopped with its watcher and adds no line after it.
    hold();
    c.wake("0001");
    c.until_listeners("0001", 2, from_mut(&mut watcher));
    let_go();
    let (out, _) = watcher.ended();
    assert!(out.contains("0001: ready"), "{out}");
    assert!(!c.dir.join("wake.t0001-x").exists(), "a wake is left");
    // No event for a commit status.
    let before = reads();
    let mut watcher = c.watch_with("1", &c.last(), &["--prose"]);
    c.until_listeners("0001", 3, from_mut(&mut watcher));
    watcher.until("its first look", || reads() > before);
    says("pending a status");
    let (out, _) = watcher.ended();
    assert!(out.contains("0001: waiting: a status"), "{out}");
    assert_eq!(c.listeners("0001"), 3, "one listener a pull request");
}

/// The hang of ticket 0224: a wait for a listener count that is passed, or
/// whose watcher ended, fails at once, with the count and what was printed.
#[test]
fn a_wait_for_listeners_that_cant_come_fails_at_once_and_says_what_it_saw() {
    let land = format!("{}, pr_ready: Some({READY:?})", hears());
    let c = Course::new("no-wait", 1, "1", &land);
    c.work("0001");
    c.hand_back("0001");
    let says = |what: &str| {
        let key = ["config", "--file", "prs.cfg", "ready.t0001-x", what];
        git(&c.dir, &key);
    };
    says("ready");
    let fails = |count: usize, watcher: &mut Watcher| {
        let began = Instant::now();
        let why = c.listened("0001", count, from_mut(watcher));
        assert!(began.elapsed() < HANG / 10, "{why:?}");
        why.err().unwrap_or_else(|| panic!("the count came"))
    };
    // It ends at its first look, held until its one listener is up.
    write(&c.dir, "hold", "");
    let mut ended = c.watch_with("600", &c.last(), &["--prose"]);
    c.until_listeners("0001", 1, from_mut(&mut ended));
    fs::remove_file(c.dir.join("hold")).unwrap_or_else(|e| panic!("{e}"));
    let end = Instant::now() + HANG;
    while ended.at_work() {
        assert!(Instant::now() < end, "{}", ended.said());
        std::thread::sleep(Duration::from_millis(50));
    }
    let why = fails(9, &mut ended);
    assert!(why.contains("not 9: a watcher ended"), "{why}");
    assert!(why.contains("0001: ready"), "{why}");
    // One still at work, the count passed.
    let mut works = c.watch("600");
    c.until_listeners("0001", 2, from_mut(&mut works));
    let why = fails(1, &mut works);
    let saw = "2 listeners started for 0001, not 1: a watcher at work";
    assert!(why.contains(saw), "{why}");
    // It ends by itself, so no listener is left holding this test's output.
    says("pending checks");
    c.wake("0001");
    works.ended();
}

/// The branch goes only when its tip is out: one with a commit never pushed
/// is kept, and named.
#[test]
fn a_branch_with_a_commit_never_pushed_is_kept_and_named() {
    let c = Course::new("unpushed", 1, "1", &hears());
    c.work("0001");
    let at = c.worktree("0001");
    write(&at, "0001.txt", "more\n");
    git(&at, &["commit", "--quiet", "-am", "never pushed"]);
    c.ok(&["journal", "finish", "0001", "landed", "--branch", "t0001-x"]);
    let step = c.step(&[]);
    assert_eq!(items(&step["removed"]), ["0001"], "{step}");
    assert!(step["branches"].is_null(), "{step}");
    let kept = &step["kept"][0];
    assert_eq!(kept["branch"], "t0001-x", "{step}");
    let why = kept["why"].as_str().unwrap_or_default();
    assert!(why.contains("was never pushed"), "{why}");
    assert!(c.has_branch("0001"));
}

/// `land.landed` that fails is a note, never a refusal, and isn't run again.
#[test]
fn a_failed_landed_command_is_a_note_and_the_step_goes_on() {
    let landed = format!("{LANDED} && exit 1");
    let land = format!("{}, landed: Some({landed:?})", hears());
    let c = Course::new("landed-fails", 2, "1", &land);
    c.ok(&["journal", "finish", "0001", "landed", "--branch", "t0001-x"]);
    let step = c.step(&[]);
    assert_eq!(items(&step["launches"]), ["0002"], "{step}");
    let notes = step["notes"].to_string();
    assert!(
        notes.contains("after 0001 landed: `land.landed`"),
        "{notes}"
    );
    c.step(&[]);
    assert_eq!(c.told(), ["0001"]);
}

/// The course keeps its harness, as it keeps its limit.
#[test]
fn a_step_runs_in_the_courses_harness_until_another_is_given() {
    let c = Course::project("harness", 3, &hears());
    let out = c.crew_in(&c.dir, &["step"]);
    let said = String::from_utf8_lossy(&out.stderr).into_owned();
    assert!(!out.status.success(), "{out:?}");
    assert!(
        said.contains("give `--harness <h>`, here or to `course <goal>`"),
        "{said}"
    );
    c.acked(&[
        "course",
        "0001-0003",
        "--harness",
        "claude-code",
        "--agents",
        "1",
    ]);
    c.handles();
    let bare = c.step(&["--agents", "2"]);
    c.handles();
    assert_eq!(bare["launches"][0]["harness"], "claude-code", "{bare}");
    // No model of these items runs in Codex, which the refusal names.
    let codex = |args: &[&str]| {
        let step = c.step(args);
        let why = step["not_started"][0]["why"].as_str().unwrap_or_default();
        assert!(why.contains("for `codex`"), "{args:?}: {step}");
    };
    codex(&["--agents", "3", "--harness", "codex"]);
    codex(&[]);
    let course: Vec<Value> = c.of_kind("course-added");
    let kept = course.iter().rev().find_map(|e| e["harness"].as_str());
    assert_eq!(kept, Some("codex"));
    let count = c.events().len();
    c.step(&["--harness", "codex"]);
    c.step(&[]);
    assert_eq!(c.events().len(), count, "{:#?}", c.events());
}

// ---- The review of the first version ---------------------------------------

/// Closed while no watcher ran, its worker never handed it back: the pull
/// request that closed at a tip the run made is its own.
#[test]
fn a_close_between_two_watchers_is_heard_by_the_next() {
    let c = Course::new("closed-between", 1, "1", &hears());
    c.work("0001");
    let tip = git(&c.dir, &["rev-parse", "t0001-x"]);
    let pr = on_github::pr(7, "t0001-x", &tip, "0");
    on_github::has(&c.dir, &[on_github::closed(pr, "2099-01-01T00:00:00Z")]);
    c.pr("0001", "closed");
    let (out, _) = c.watch_with("600", &c.last(), &["--prose"]).ended();
    assert!(
        out.contains("0001's pull request https://github.com/o/r/pull/7 was closed unmerged"),
        "{out}"
    );
}

/// A claim whose ref `origin` won't delete is kept, and let go of by the
/// first step after it can.
#[test]
fn a_ref_origin_refuses_to_delete_is_tried_again() {
    let c = Course::new("refused-delete", 1, "1", &hears());
    c.work("0001");
    // Its hook refuses every deletion.
    let hooks = c.dir.with_file_name("r.git").join("hooks");
    fs::create_dir_all(&hooks).unwrap_or_else(|e| panic!("{e}"));
    write(
        &hooks,
        "update",
        "#!/bin/sh\ncase \"$3\" in 0000000000*) exit 1;; esac\n",
    );
    executable(&hooks.join("update"));
    c.ok(&["journal", "finish", "0001", "landed", "--branch", "t0001-x"]);
    let step = c.step(&[]);
    assert!(step["notes"].to_string().contains("are kept"), "{step}");
    assert!(c.held("0001") >= 2 && !c.claim_refs().is_empty());
    fs::remove_file(hooks.join("update")).unwrap_or_else(|e| panic!("{e}"));
    c.step(&[]);
    c.let_go("0001");
}

/// With no course, a landing journaled between two steps is still done with.
#[test]
fn a_landing_between_two_steps_with_no_course_runs_the_projects_command() {
    let land = format!("{}, landed: Some({LANDED:?})", hears());
    let c = Course::project("no-course", 1, &land);
    c.step(&["--harness", "claude-code"]);
    c.handles();
    c.ok(&["journal", "finish", "0001", "landed", "--branch", "t0001-x"]);
    for _ in 0..2 {
        c.step(&["--harness", "claude-code"]);
    }
    assert_eq!(c.told(), ["0001"]);
}

/// A worktree no step made, closed at its merge: told of while its session
/// may be in it or it has changes, and removed by a later step.
#[test]
fn a_sessions_own_worktree_goes_once_it_can() {
    let c = Course::new("own", 2, "1", &hears());
    let at = c.worktree("0002");
    let path = at.to_string_lossy().into_owned();
    git(
        &c.dir,
        &["worktree", "add", "--quiet", "-b", "t0002-x", &path],
    );
    c.ok_in(&at, &["journal", "start", "0002", "--own", "session-2"]);
    c.work("0002");
    c.squash("0002");
    c.pr("0002", "merged");
    let step = c.step(&[]);
    assert_eq!(items(&step["kept"]), ["0002"], "{step}");
    assert_eq!(c.landings("0002").len(), 1);
    // Told of once.
    assert_eq!(items(&c.step(&[])["kept"]), Vec::<&str>::new());
    write(&at, "left.txt", "not committed");
    let usage = [
        "journal",
        "sessions",
        "--harness",
        "claude-code",
        "--handle",
        "0001=worker-0001",
    ];
    c.ok(&usage);
    let ended = json!({"v": 1, "id": next_id(&c), "at": 4_000_000_000_u64, "branch": "main",
        "head": "h", "kind": "usage", "item": "0002", "start": start_of(&c, "0002"),
        "role": "worker", "harness": "claude-code", "effort": "high", "session": "session-2",
        "crew": "0", "config": "c", "harnesses": "h", "reported": {}});
    append(&c, &ended);
    let step = c.step(&[]);
    assert_eq!(items(&step["kept"]), ["0002"], "changes in it: {step}");
    fs::remove_file(at.join("left.txt")).unwrap_or_else(|e| panic!("{e}"));
    let step = c.step(&[]);
    assert_eq!(items(&step["removed"]), ["0002"], "{step}");
    assert!(!at.exists() && !c.has_branch("0002"), "{step}");
}

/// An old journal's `finish landed` that names no start, written on another
/// branch, leaves the start open: the finish that names it still closes it.
#[test]
fn a_landing_an_old_journal_left_open_is_closed_by_its_finish() {
    let c = Course::new("old-finish", 1, "1", &hears());
    let old = json!({"v": 1, "id": next_id(&c), "at": 1, "branch": "main", "head": "h",
        "kind": "finish", "item": "0001", "outcome": "landed"});
    append(&c, &old);
    c.ok(&["journal", "finish", "0001", "landed", "--branch", "t0001-x"]);
    let landings = c.landings("0001");
    assert_eq!(landings.len(), 2, "{landings:#?}");
    assert_eq!(landings[1]["start"], start_of(&c, "0001").as_str());
}

fn next_id(c: &Course) -> String {
    let last: u32 = c.last().trim_start_matches('E').parse().unwrap_or(0);
    format!("E{}", last + 1)
}

fn start_of(c: &Course, item: &str) -> String {
    let starts = c.of_kind("start");
    let start = starts.iter().find(|e| e["item"] == item);
    start.map_or_default(|e| e["id"].as_str().unwrap_or_default().to_owned())
}

/// Appends `event` to the journal as it is.
fn append(c: &Course, event: &Value) {
    let path = c.dir.join(".git/shuyi-crew/journal.jsonl");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    fs::write(&path, format!("{text}{event}\n")).unwrap_or_else(|e| panic!("{e}"));
}

/// `release --holder` of a landed branch reads `origin` for a while: a run
/// started on that branch meanwhile keeps what it claims.
#[test]
fn a_run_started_while_a_landed_branch_is_released_keeps_its_claims() {
    let c = Course::new("restarted", 1, "1", &hears());
    c.elsewhere();
    c.ok(&["journal", "finish", "0001", "landed", "--branch", "t0001-x"]);
    // The first read of `origin` waits, once, until it is told to go on.
    write(
        &c.dir,
        "slow.sh",
        "if mkdir asked 2>/dev/null; then n=0\nuntil [ -e go ] || [ $n -ge 500 ]; do\n\
         n=$((n+1))\nsleep 0.1\ndone; fi\nexec git-upload-pack \"$@\"\n",
    );
    let slow = c.dir.join("slow.sh").to_string_lossy().replace('\\', "/");
    git(
        &c.dir,
        &[
            "config",
            "remote.origin.uploadpack",
            &format!("sh '{slow}'"),
        ],
    );
    let release = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["release", "--holder", "t0001-x"])
        .current_dir(&c.dir)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    until("origin asked", || c.dir.join("asked").exists());
    let at = c.worktree("0001");
    // Nothing exclusive: no ref on `origin` says somebody is at work.
    write(&at, "resources.json", r#"{"resources":[]}"#);
    c.ok_in(&at, &["journal", "start", "0001", "--session", "again"]);
    c.acked_in(&at, &["claim", "0001.txt"]);
    let held = c.held("0001");
    assert!(held >= 1, "{}", c.claims());
    write(&c.dir, "go", "");
    let out = release.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(c.held("0001"), held, "{out:?}");
    assert_eq!(c.of_kind("release").len(), 0, "{out:?}");
}
