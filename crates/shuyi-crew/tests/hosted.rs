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

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output, Stdio};
use std::slice::from_mut;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::{Value, json};

mod on_github;
mod trace;

use on_github::{Ask, Broken, GH};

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

/// What names the calling session, and the one that conducts here.
const SESSION: &str = "CLAUDE_CODE_SESSION_ID";
const MAIN: &str = "main-chat";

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

/// What a listener of Shuyi Crew's own listens for, in its one order.
const HEARD: &str = "com.github.pull_request.state.changed.v1,\
                     com.github.pull_request.head.changed.v1,\
                     com.github.pull_request.merge_conflict.v1,\
                     com.github.pull_request.check_suite.status.changed.v1";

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

impl Drop for Course {
    /// The watcher beside a course of chats is no child of the test's: it
    /// ends by itself, soon, once its project is gone.
    fn drop(&mut self) {
        if self.record()["course"].is_string() {
            let _ = fs::remove_file(self.dir.join("shuyi-crew.ron"));
        }
    }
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
            // The watcher beside a course of chats has what it hears live.
            .env("SHUYI_CREW_WATCH_EVERY", "600")
            .env(SESSION, MAIN)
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

    /// The host squash-merges `item`'s pull request and deletes its branch.
    /// Returns the merge's commit.
    ///
    /// `land.pr_state` says so first: a watcher at work that finds the base
    /// moved and the pull request still open steps for that alone, and ends
    /// with what it started before the merge is journaled
    /// ([`Course::squash_unsaid`]).
    fn squash(&self, item: &str) -> String {
        self.pr(item, "merged");
        self.squash_unsaid(item)
    }

    /// [`Course::squash`], `land.pr_state` still saying what it said.
    fn squash_unsaid(&self, item: &str) -> String {
        let (pr, merge) = self.merged(item, 7, true);
        on_github::has(&self.dir, &[pr]);
        merge
    }

    /// The host merges `item`'s pull request `number`, a squash or a merge
    /// commit, and deletes its branch, and tells nobody yet: its row from
    /// then on, and the merge's commit.
    fn merged(&self, item: &str, number: u32, squash: bool) -> (Value, String) {
        let branch = branch(item);
        let tip = git(&self.dir, &["rev-parse", &branch]);
        let base = git(&self.dir, &["ls-remote", "origin", "refs/heads/main"]);
        let base = base.split_whitespace().next().unwrap_or_default();
        git(&self.dir, &["fetch", "--quiet", "origin", "main"]);
        let tree = git(
            &self.dir,
            &["merge-tree", "--write-tree", base, tip.as_str()],
        );
        let mut commit = vec!["commit-tree", &tree, "-p", base, "-m", "merge"];
        if !squash {
            commit.extend(["-p", &tip]);
        }
        let merge = git(&self.dir, &commit);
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
        let pr = on_github::pr(number, &branch, &tip, base);
        let pr = on_github::merged(pr, "2099-01-01T00:00:00Z", &merge);
        (pr, merge)
    }

    /// The worker of `item` commits its own file, pushes with plain git and
    /// hands back. Its commit.
    fn push(&self, item: &str) -> String {
        let at = self.worktree(item);
        write(&at, &format!("{item}.txt"), "work\n");
        git(&at, &["add", "."]);
        git(&at, &["commit", "--quiet", "-m", "work"]);
        git(&at, &["push", "--quiet", "origin", &branch(item)]);
        self.hand_back(item);
        git(&at, &["rev-parse", "HEAD"])
    }

    /// `item`'s pull request `number`, open at its tip, its `checks` as they
    /// stand.
    fn open(&self, item: &str, number: u32, checks: &[(&str, Option<&str>)]) -> Value {
        let tip = git(&self.dir, &["rev-parse", &branch(item)]);
        let base = git(&self.dir, &["ls-remote", "origin", "refs/heads/main"]);
        let base = base.split_whitespace().next().unwrap_or_default();
        let mut pr = on_github::pr(number, &branch(item), &tip, base);
        pr["commits"]["nodes"][0]["commit"] = on_github::commit(&tip, checks);
        pr
    }

    /// GitHub's stream tells something of the pull request `number`.
    fn event(&self, number: u32) {
        write(&self.dir, &format!("event.{number}"), "{}\n");
    }

    /// How many lines the stand-in's `file` has.
    fn count(&self, file: &str) -> usize {
        fs::read_to_string(self.dir.join(file)).map_or(0, |t| t.lines().count())
    }

    /// What was journaled of changed pull requests: the change, and which.
    fn changes(&self) -> Vec<(String, String)> {
        let word = |e: &Value, key: &str| e[key].as_str().unwrap_or_default().to_owned();
        self.of_kind("pull-request-changed")
            .iter()
            .map(|e| (word(e, "change"), word(e, "what")))
            .collect()
    }

    /// The lines that live watching stopped or is back, whichever `live`.
    fn watching(&self, live: bool) -> Vec<Value> {
        let mut events = self.of_kind("watching");
        events.retain(|e| e["live"] == live);
        events
    }

    /// What the watcher says of itself.
    fn record(&self) -> Value {
        let text = fs::read_to_string(self.dir.join(".git/shuyi-crew/watcher.json"));
        serde_json::from_str(&text.unwrap_or_default()).unwrap_or_default()
    }

    /// The host merges `item`'s pull request, and tells of it.
    fn merge(&self, item: &str) -> String {
        let merge = self.squash(item);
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
        // Where a test says there is none, one that can't be started.
        let gone = self.dir.join("gone").exists();
        let gh = self.dir.join(if gone { "none.exe" } else { GH });
        let child = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
            .args(args)
            .current_dir(dir)
            .env("SHUYI_CREW_GH", gh)
            .env("SHUYI_CREW_LISTEN_RETRY", "3")
            .env(SESSION, MAIN)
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
    checked(line, "step")
}

/// `line`, an answer, checked against the schema of `what`.
fn checked(line: &str, what: &str) -> Value {
    let value: Value = serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}"));
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join(format!("schemas/{what}.v1.json"));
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
    // The watcher beside the course is started, and hears it.
    until("it is heard", || c.record()["prs"][0]["heard"] == "live");
    until("its listener is at work", || c.listeners("0001") == 1);
    // Green, and only the merge to come: its slot is free at once.
    c.hand_back("0001");
    let handed = now();
    assert!(handed.contains("launch 0002 with model"), "{handed}");
    c.ok(&["journal", "sessions", "--handle", "0002=local_b"]);
    let mut waiting = c.at_work(&c.dir, &["pr", "0001", "--wait"]);
    std::thread::sleep(Duration::from_secs(3));
    assert!(waiting.at_work(), "{}", waiting.said());
    assert_eq!(c.listeners("0001"), 1, "a second listener");
    c.merge("0001");
    let (out, err) = waiting.ended();
    assert_eq!(out.trim(), "merged", "{err}");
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
    c.wake("0001");
    c.until_listeners("0001", 2, from_mut(&mut watcher));
    assert_eq!(c.landings("0001").len(), 0);
    c.squash("0001");
    // `--every 600`: no timed pass can have read it.
    watcher.ended();
    c.let_go("0001");
}

/// The same, the base moved already: where the host's list of merges can't
/// be read, the watcher steps for the base alone, and ends with the item that
/// started. The merge isn't lost: the next watcher's first look lands it.
#[test]
fn a_merge_first_told_as_a_moved_base_is_landed_by_the_next_watcher() {
    let c = Course::new("moved-base", 2, "1", &hears());
    c.work("0001");
    c.hand_back("0001");
    let mut watcher = c.watch("600");
    c.until_listeners("0001", 1, from_mut(&mut watcher));
    // The base as it was is known: the next look can tell that it moved.
    watcher.until("its first verdicts", || {
        !c.of_kind("pull-requests").is_empty()
    });
    c.squash_unsaid("0001");
    c.wake("0001");
    let (out, err) = watcher.ended();
    assert!(c.started("0002"), "{out}\n{err}");
    assert_eq!(c.landings("0001").len(), 0);
    c.pr("0001", "merged");
    c.watch("600").ended();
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
    c.watch("600").ended();
    c.let_go("0001");
    assert_eq!(c.listeners("0001"), 0);
}

/// The watcher, and a look by hand beside it, as nothing keeps that out.
#[test]
fn two_watchers_write_one_landing_and_release_once() {
    let c = Course::new("two", 1, "1", &hears());
    c.work("0001");
    c.hand_back("0001");
    let mut watcher = c.watch("600");
    c.until_listeners("0001", 1, from_mut(&mut watcher));
    c.squash("0001");
    c.wake("0001");
    let look = c.at_work(&c.dir, &["watch", "--now"]);
    watcher.ended();
    look.ended();
    c.let_go("0001");
    // The project's own command listens, and never Shuyi Crew beside it.
    assert_eq!(c.count("on.7"), 0);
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

/// Ticket 0307: GitHub's *Update branch* added a merge of `main` to the
/// branch before it merged, squashed: the watcher hears it, fetches the
/// merged head, which the local branch is behind, and closes the run.
#[test]
fn the_watcher_closes_a_run_whose_branch_is_behind_what_merged() {
    let c = Course::new("behind", 1, "1", "");
    c.push("0001");
    let host = c.dir.with_file_name("github");
    let origin = c.dir.with_file_name("r.git");
    let (origin, at) = (origin.to_string_lossy(), host.to_string_lossy());
    git(&c.dir, &["clone", "--quiet", &origin, &at]);
    for (key, value) in [
        ("user.name", "GitHub"),
        ("user.email", "github@example.invalid"),
        ("commit.gpgsign", "false"),
    ] {
        git(&host, &["config", key, value]);
    }
    let name = branch("0001");
    git(&host, &["switch", "--quiet", "main"]);
    write(&host, "newer.txt", "another's work\n");
    git(&host, &["add", "newer.txt"]);
    git(&host, &["commit", "--quiet", "-m", "newer"]);
    git(&host, &["switch", "--quiet", &name]);
    let update = ["merge", "--quiet", "--no-ff", "-m", "update", "main"];
    git(&host, &update);
    let head = git(&host, &["rev-parse", "HEAD"]);
    git(&host, &["switch", "--quiet", "main"]);
    git(&host, &["merge", "--quiet", "--squash", &name]);
    git(&host, &["commit", "--quiet", "-m", "squashed"]);
    let merge = git(&host, &["rev-parse", "HEAD"]);
    let kept = format!("{name}:refs/pull/7/head");
    let gone = format!(":{name}");
    git(&host, &["push", "--quiet", "origin", "main", &kept, &gone]);
    let pr = on_github::pr(7, &name, &head, "0");
    let pr = on_github::merged(pr, "2099-01-01T00:00:00Z", &merge);
    on_github::has(&c.dir, &[pr]);

    let (out, err) = c.watch("1").ended();
    assert_eq!(c.landings("0001").len(), 1, "{out}{err}");
    assert!(!err.contains("without the branch's tip"), "{err}");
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

// ---- A course with many open pull requests (ticket 0294) -------------------

/// A project on GitHub with no course and `count` runs handed back, each on
/// a branch of its own with a commit of its own, pushed. Written straight to
/// git and the journal: started one by one they would take minutes. Their pull
/// requests too, open, numbered from 7, without a check.
fn many(name: &str, count: u32) -> (Course, Vec<Value>) {
    let c = Course::project(name, count, "");
    let main = git(&c.dir, &["rev-parse", "main"]);
    let (mut events, mut rows) = (Vec::new(), Vec::new());
    for n in 1..=count {
        let item = format!("{n:04}");
        let tree = format!("{main}^{{tree}}");
        let made = ["commit-tree", &tree, "-p", &main, "-m", &item];
        let tip = git(&c.dir, &made);
        git(&c.dir, &["branch", &branch(&item), &tip]);
        // One whose worktree is gone is let go of.
        fs::create_dir_all(c.worktree(&item)).unwrap_or_else(|e| panic!("{e}"));
        let mut row = on_github::pr(6 + n, &branch(&item), &tip, &main);
        row["commits"]["nodes"][0]["commit"] = on_github::commit(&tip, NONE);
        rows.push(row);
        events.push(
            json!({"v": 1, "id": format!("E{n}"), "at": 1_600_000_000, "branch": branch(&item),
            "head": main, "kind": "start", "item": item, "worktree": c.worktree(&item)}),
        );
    }
    git(&c.dir, &["push", "--quiet", "origin", "refs/heads/t*"]);
    // The store is made by its first writer.
    c.ok(&["journal"]);
    let store = c.dir.join(".git/shuyi-crew");
    fs::create_dir_all(&store).unwrap_or_else(|e| panic!("{e}"));
    let lines: Vec<String> = events.iter().map(|e| format!("{e}\n")).collect();
    write(&store, "journal.jsonl", &lines.concat());
    on_github::exact(&c.dir);
    (c, rows)
}

/// The runs of `items` are given up, their pull requests still heard: a
/// pass merges each pair of the runs still at work, and many take minutes.
fn end(c: &Course, items: std::ops::RangeInclusive<u32>) {
    let from: u32 = c.last().trim_start_matches('E').parse().unwrap_or(0);
    let journal = c.dir.join(".git/shuyi-crew/journal.jsonl");
    let mut lines = text(&journal);
    for (id, n) in (from + 1..).zip(items) {
        let item = format!("{n:04}");
        let event = json!({"v": 1, "id": format!("E{id}"), "at": 1_600_000_001, "branch": branch(&item),
            "head": "h", "kind": "finish", "item": item, "outcome": "abandoned",
            "start": format!("E{n}")});
        lines.push_str(&event.to_string());
        lines.push('\n');
    }
    fs::write(&journal, lines).unwrap_or_else(|e| panic!("{e}"));
}

/// No call asks for more than GitHub answers in time, nor for the checks of
/// one that isn't among `open`.
fn asked_for_a_few(asks: &[Ask], open: &[u32]) {
    for ask in asks {
        let light = ask.branches.len() + ask.tips.len();
        assert!(light + ask.numbers.len() <= 25, "{ask:?}");
        if ask.checks {
            assert!(light == 0 && ask.numbers.len() <= 15, "{ask:?}");
            assert!(ask.numbers.iter().all(|n| open.contains(n)), "{ask:?}");
        }
    }
}

/// 2026-12-31: with 53 open, each read of them all failed.
#[test]
fn no_call_asks_for_more_than_a_few_of_53_open_pull_requests() {
    let (c, mut rows) = many("many-open", 55);
    let open: Vec<u32> = (7..=59).collect();
    // One merged before its run, and one closed.
    let old = "2001-01-01T00:00:00Z";
    rows[53] = on_github::merged(rows[53].clone(), old, "0");
    rows[54] = on_github::closed(rows[54].clone(), old);
    on_github::has(&c.dir, &rows);
    let read = |args: &[&str]| -> Vec<Ask> {
        let out = c.crew_in(&c.dir, args);
        assert!(out.status.success(), "{args:?}: {out:?}");
        let asks = on_github::asks(&c.dir);
        assert!(!asks.is_empty(), "{args:?} asked nothing");
        asked_for_a_few(&asks, &open);
        asks
    };
    read(&["step", "--harness", "claude-code"]);
    read(&["pr", "0001"]);
    read(&["pr", "#61"]);
    end(&c, 1..=55);
    // Every open one's checks are read.
    let looked = read(&["watch", "--now"]);
    let checked = looked.iter().filter(|ask| ask.checks);
    let checked: BTreeSet<u32> = checked.flat_map(|ask| ask.numbers.clone()).collect();
    assert_eq!(checked, open.iter().copied().collect());
}

/// One of 26 can't be read, by a time out and then by an answer cut short:
/// the others are listened for, told of and landed.
#[test]
fn a_part_that_fails_keeps_no_other_from_being_heard() {
    let (c, mut rows) = many("one-part-fails", 26);
    let failing = branch("0001");
    // The others have none.
    rows.truncate(3);
    end(&c, 4..=26);
    on_github::has(&c.dir, &rows);
    let word = format!("={failing}");
    on_github::breaks(&c.dir, Broken::TimedOut, &[&word]);
    let mut watcher = c.watch_with("600", &c.last(), &["--prose"]);
    watcher.until("the listeners of the others", || {
        c.count("up.8") == 1 && c.count("up.9") == 1
    });
    // It is asked for by itself again, and nothing else is with it.
    watcher.until("its record", || {
        let prs = c.record()["prs"].as_array().cloned().unwrap_or_default();
        let how = |item: &str| {
            let its = prs.iter().find(|pr| pr["item"] == item);
            its.map_or_default(|pr| pr["heard"].clone())
        };
        how("0001") == "no" && how("0002") == "live" && how("0003") == "live"
    });
    std::thread::sleep(Duration::from_secs(3));
    on_github::asks(&c.dir);
    on_github::breaks(&c.dir, Broken::CutShort, &[&word]);
    let mut again = Vec::new();
    watcher.until("two more reads of it", || {
        again.extend(on_github::asks(&c.dir));
        again.len() >= 4
    });
    for ask in &again {
        assert_eq!(ask.branches, [&*failing], "{ask:?}");
        assert_eq!((ask.numbers.len(), ask.checks), (0, false), "{ask:?}");
    }
    assert_eq!(c.count("on.7"), 0, "nobody knows its number");
    // Another's failed check is told.
    rows[1] = c.open("0002", 8, &[("lint", Some("FAILURE"))]);
    on_github::has(&c.dir, &rows);
    c.event(8);
    let (out, err) = watcher.ended();
    assert!(out.contains("lint"), "{out}{err}");
    // And another's merge is a landing at the next step.
    rows[2] = c.merged("0003", 9, true).0;
    on_github::has(&c.dir, &rows);
    c.step(&["--harness", "claude-code"]);
    assert_eq!(c.landings("0003").len(), 1);
    assert_eq!(c.landings("0001").len(), 0);
}

/// GitHub gives the checks of an older commit than the head of one, and only
/// some of another's many: both are heard live, and nothing more is told. The
/// first is read again until GitHub caught up, the other never for that.
#[test]
fn checks_of_an_older_commit_are_read_again_and_too_many_arent() {
    let (c, mut rows) = live("older-commit", 2);
    on_github::exact(&c.dir);
    rows[0]["commits"]["nodes"][0]["commit"]["oid"] = json!("0");
    rows[1] = c.open("0002", 8, &[("lint", Some("SUCCESS"))]);
    let last = &mut rows[1]["commits"]["nodes"][0]["commit"];
    last["statusCheckRollup"]["contexts"]["totalCount"] = json!(1000);
    on_github::has(&c.dir, &rows);
    let mut watcher = c.watch_with("600", &c.last(), &["--prose"]);
    watcher.until("both listeners", || {
        c.count("up.7") == 1 && c.count("up.8") == 1
    });
    // Past the looks for the two listeners' own word.
    std::thread::sleep(Duration::from_secs(8));
    on_github::asks(&c.dir);
    let mut again = Vec::new();
    watcher.until("two more reads of the first", || {
        again.extend(on_github::asks(&c.dir));
        again.len() >= 2
    });
    for ask in &again {
        assert_eq!((&ask.numbers[..], ask.checks), (&[7][..], true), "{ask:?}");
    }
    // No event tells of it.
    rows[0] = c.open("0001", 7, &[("lint", Some("FAILURE"))]);
    on_github::has(&c.dir, &rows);
    let (out, err) = watcher.ended();
    assert!(out.contains("lint"), "{out}{err}");
}

/// A watcher whose very first read of a pull request fails hears it all the
/// same: the one before it wrote down which it is.
#[test]
fn one_never_read_is_live_by_the_record_of_the_watcher_before() {
    let (c, rows) = live("by-record", 1);
    on_github::exact(&c.dir);
    on_github::has(&c.dir, &rows);
    let mut before = listening(&c, 7);
    let is_live = || c.record()["prs"][0]["heard"] == "live";
    before.until("it is live", is_live);
    drop(before);
    let word = format!("={}", branch("0001"));
    on_github::breaks(&c.dir, Broken::TimedOut, &[&word, "number:7)"]);
    let mut watcher = listening(&c, 7);
    let process = watcher.child.id();
    watcher.until("it is live again", || {
        c.record()["process"] == process && is_live()
    });
    assert_eq!(
        c.record()["prs"][0]["pr"],
        "https://github.com/o/r/pull/7",
        "{}",
        c.record()
    );
    let (merged, _) = c.merged("0001", 7, true);
    on_github::has(&c.dir, &[merged]);
    on_github::breaks(&c.dir, Broken::TimedOut, &[]);
    c.event(7);
    watcher.ended();
    c.let_go("0001");
}

// ---- Shuyi Crew's own listeners (ticket 0255) ------------------------------

/// No check yet: nothing is to be told of the pull request, and nothing but
/// its listener has it read before the next timed pass.
const NONE: &[(&str, Option<&str>)] = &[];

/// A course on GitHub that names no `land.pr_*`, `count` items at work, each
/// pushed and its pull request open, numbered from 7.
fn live(name: &str, count: u32) -> (Course, Vec<Value>) {
    let c = Course::new(name, count, &count.to_string(), "");
    let rows: Vec<Value> = (0..count)
        .map(|n| {
            let item = format!("{:04}", n + 1);
            c.push(&item);
            c.open(&item, 7 + n, NONE)
        })
        .collect();
    on_github::has(&c.dir, &rows);
    (c, rows)
}

/// A watcher of `c` that listens for `number`.
fn listening(c: &Course, number: u32) -> Watcher {
    let up = c.count(&format!("up.{number}"));
    let mut watcher = c.watch_with("600", &c.last(), &["--prose"]);
    watcher.until("its listener attached", || {
        c.count(&format!("up.{number}")) > up
    });
    watcher
}

#[test]
fn a_project_with_no_land_pr_settings_still_gets_live_merges_on_github() {
    let (c, _) = live("live", 1);
    let watcher = listening(&c, 7);
    let (merged, commit) = c.merged("0001", 7, true);
    on_github::has(&c.dir, &[merged]);
    c.event(7);
    let told = Instant::now();
    let (out, err) = watcher.ended();
    assert!(told.elapsed() < Duration::from_secs(120), "a timed pass");
    c.let_go("0001");
    let why = c.landings("0001")[0]["why"].to_string();
    assert!(why.contains(&commit[..12]), "{why}");
    assert!(out.contains("0001"), "{out}");
    assert_eq!(text(&c.dir.join("on.7")).trim(), HEARD, "{err}");
    assert_eq!(c.of_kind("watching"), Vec::<Value>::new());
}

#[test]
fn a_pull_request_pushed_with_plain_git_is_watched() {
    let c = Course::new("plain", 2, "2", "");
    let first = c.push("0001");
    c.push("0002");
    // Under a name of its pusher's own, found by its commit.
    let to = format!("{first}:refs/heads/someone/else");
    git(&c.dir, &["push", "--quiet", "origin", &to]);
    let mut renamed = c.open("0001", 7, NONE);
    renamed["headRefName"] = json!("someone/else");
    on_github::has(&c.dir, std::slice::from_ref(&renamed));
    let mut watcher = c.watch_with("2", &c.last(), &["--prose"]);
    watcher.until("a listener for the first", || c.count("up.7") == 1);
    // One opened since gets its own, with nobody asking.
    let second = c.open("0002", 8, NONE);
    on_github::has(&c.dir, &[second, renamed.clone()]);
    watcher.until("a listener for the second", || c.count("up.8") == 1);
    assert_eq!(c.count("on.7"), 1);
    let (merged, _) = c.merged("0002", 8, true);
    on_github::has(&c.dir, &[merged, renamed]);
    c.event(8);
    watcher.ended();
    assert_eq!(c.landings("0002").len(), 1);
    assert_eq!(c.landings("0001").len(), 0);
    let (mut merged, _) = c.merged("0001", 7, true);
    merged["headRefName"] = json!("someone/else");
    on_github::has(&c.dir, &[merged]);
    c.watch("600").ended();
    c.let_go("0001");
}

#[test]
fn a_merge_before_the_listener_attaches_or_during_a_reconnect_is_still_reported() {
    let (c, _) = live("before-attach", 1);
    write(&c.dir, "late.7", "");
    let mut watcher = c.watch("600");
    watcher.until("its listener started", || c.count("on.7") == 1);
    on_github::has(&c.dir, &[c.merged("0001", 7, true).0]);
    fs::remove_file(c.dir.join("late.7")).unwrap_or_else(|e| panic!("{e}"));
    watcher.ended();
    c.let_go("0001");

    let (c, _) = live("reconnect", 1);
    let watcher = listening(&c, 7);
    // Past the look its attaching brought.
    std::thread::sleep(Duration::from_secs(3));
    on_github::has(&c.dir, &[c.merged("0001", 7, true).0]);
    write(&c.dir, "again.7", "");
    watcher.ended();
    c.let_go("0001");
}

/// The subscriptions deleted, in order.
fn deleted(c: &Course) -> Vec<String> {
    let text = fs::read_to_string(c.dir.join("deleted")).unwrap_or_default();
    let mut all: Vec<String> = text.lines().map(str::to_owned).collect();
    all.sort_unstable();
    all
}

#[test]
fn a_deletion_that_hangs_holds_up_no_merge() {
    let (c, _) = live("slow-delete", 1);
    subscribed(&c.dir, "sub_ended", 3);
    let watcher = listening(&c, 7);
    write(&c.dir, "slow-delete", "");
    // Not known at the watcher's start, it is left for this wake.
    on_github::has(&c.dir, &[c.merged("0001", 7, true).0, ended(3, 3600)]);
    c.event(7);
    let told = Instant::now();
    watcher.ended();
    // timed: a network call's own 60 s is what it must not wait out.
    assert!(told.elapsed() < Duration::from_secs(55), "it waited");
    c.let_go("0001");
}

/// The remote hangs once there is something to tell, as git is asked
/// whether another pull request conflicts.
#[test]
fn a_remote_that_hangs_holds_up_nothing_already_found() {
    let (c, mut rows) = live("slow-git", 2);
    let mut watcher = listening(&c, 7);
    rows[0] = c.open("0001", 7, &[("lint", Some("FAILURE"))]);
    on_github::has(&c.dir, &rows);
    c.event(7);
    until("the failed check is journaled", || !c.changes().is_empty());
    let told = Instant::now();
    let slow = c.dir.with_file_name("r.git-slow");
    fs::write(&slow, "").unwrap_or_else(|e| panic!("{e}"));
    rows[1]["mergeable"] = json!("CONFLICTING");
    rows[1]["mergeStateStatus"] = json!("DIRTY");
    on_github::has(&c.dir, &rows);
    c.event(8);
    watcher.until("a call hangs", || !slow.exists());
    let (out, _) = watcher.ended();
    // timed: a network call's own 60 s is what it must not wait out.
    assert!(told.elapsed() < Duration::from_secs(55), "it waited");
    assert!(out.contains("pull/7"), "{out}");
}

/// The account's list hangs as the merge is found.
#[test]
fn a_list_that_hangs_holds_up_no_merge() {
    let (c, _) = live("slow-list", 1);
    write(&c.dir, "late.7", "");
    let mut watcher = c.watch("600");
    watcher.until("its subscription", || c.dir.join("subs/sub_own7").exists());
    write(&c.dir, "slow-list", "");
    on_github::has(&c.dir, &[c.merged("0001", 7, true).0]);
    fs::remove_file(c.dir.join("late.7")).unwrap_or_else(|e| panic!("{e}"));
    let told = Instant::now();
    watcher.ended();
    // timed: a network call's own 60 s is what it must not wait out.
    assert!(told.elapsed() < Duration::from_secs(55), "it waited");
    c.let_go("0001");
}

/// The account's list hangs as a wake gathers: what comes meanwhile is still
/// in that wake. A failed check, as a second merge the wake's own step would
/// find too.
#[test]
fn a_list_that_hangs_hides_nothing_that_comes_meanwhile() {
    let (c, rows) = live("slow-list-two", 2);
    let watcher = listening(&c, 7);
    let merged = c.merged("0001", 7, true).0;
    let failed = c.open("0002", 8, &[("lint", Some("FAILURE")), ("test", None)]);
    write(&c.dir, "slow-list", "");
    on_github::has(&c.dir, &[rows[1].clone(), merged.clone()]);
    c.event(7);
    until("the merge is journaled", || c.landings("0001").len() == 1);
    on_github::has(&c.dir, &[failed, merged]);
    c.event(8);
    watcher.ended();
    let changes = c.changes();
    assert!(
        changes.iter().any(|(change, _)| change == "check-failed"),
        "{changes:?}"
    );
}

/// Its last run gone and a retry due, a watcher waits, and another can take
/// over: it doesn't look again and again.
#[test]
fn with_no_run_left_a_watcher_without_gh_stays_quiet() {
    let (c, _) = live("none-left", 1);
    write(&c.dir, "gone", "");
    let mut watcher = c.watch("600");
    watcher.until("it said so", || !c.watching(false).is_empty());
    // Its pass runs beside that, and would tell of a run that is gone.
    let passed = c.dir.join(".git/shuyi-crew/watch.pass");
    watcher.until("its pass is over", || passed.exists());
    let at = c.worktree("0001").to_string_lossy().into_owned();
    git(&c.dir, &["worktree", "remove", "--force", &at]);
    git(&c.dir, &["branch", "-D", &branch("0001")]);
    let record = || {
        let at = fs::metadata(c.dir.join(".git/shuyi-crew/watcher.json"));
        at.and_then(|m| m.modified()).ok()
    };
    // Past a retry, every 3 s here, that finds nothing left.
    std::thread::sleep(Duration::from_secs(8));
    let was = record();
    std::thread::sleep(Duration::from_secs(5));
    assert!(was.is_some());
    assert_eq!(record(), was, "it looked again");
    let second = c.watch("600");
    let (out, _) = watcher.ended();
    assert!(out.contains("took over"), "{out}");
    drop(second);
}

/// By git alone, a merge says nothing of a run that started at that very
/// commit and has made none of its own.
#[test]
fn without_gh_a_run_still_at_its_starting_commit_doesnt_land_with_another() {
    // Started there, or moved there since.
    for (name, anew) in [("same-tip", true), ("moved-to-tip", false)] {
        let c = Course::new(name, 2, "2", "");
        c.push("0001");
        let at = c.worktree("0002");
        if anew {
            c.ok_in(&at, &["journal", "finish", "0002", "abandoned"]);
        }
        git(&at, &["reset", "--hard", &branch("0001")]);
        if anew {
            c.ok_in(&at, &["journal", "start", "0002", "--session", "again"]);
            let starts = c.of_kind("start");
            let last = starts.last().map(|s| s["head"].clone());
            let tip = git(&at, &["rev-parse", "HEAD"]);
            assert_eq!(last, Some(json!(tip)), "{starts:#?}");
        }
        write(&c.dir, "gone", "");
        let watcher = c.watch("600");
        c.merged("0001", 7, false);
        watcher.ended();
        assert_eq!(c.landings("0001").len(), 1, "{:#?}", c.events());
        assert_eq!(c.landings("0002").len(), 0, "{:#?}", c.events());
    }
}

#[test]
fn a_killed_listener_is_restarted() {
    let (c, _) = live("killed", 1);
    let mut watcher = listening(&c, 7);
    write(&c.dir, "kill.7", "");
    watcher.until("it was killed", || !c.dir.join("kill.7").exists());
    let killed = Instant::now();
    watcher.until("a new one attached", || c.count("up.7") == 2);
    // timed: it is started again after 1 s, and the rest is this machine's.
    assert!(killed.elapsed() < Duration::from_secs(30));
    std::thread::sleep(Duration::from_secs(3));
    on_github::has(&c.dir, &[c.merged("0001", 7, true).0]);
    write(&c.dir, "kill.7", "");
    watcher.ended();
    c.let_go("0001");
}

/// However its watcher dies: here by the system, with no word.
#[test]
fn a_listener_ends_with_its_watcher() {
    let (c, _) = live("leash", 1);
    let watcher = listening(&c, 7);
    drop(watcher);
    std::thread::sleep(Duration::from_secs(3));
    c.event(7);
    std::thread::sleep(Duration::from_secs(3));
    assert!(c.dir.join("event.7").exists(), "a listener still listens");
}

/// A listener whose time ran out is started again at once, and nothing is
/// said of it.
#[test]
fn a_listener_whose_time_ran_out_starts_again() {
    let (c, _) = live("timeout", 1);
    let mut watcher = listening(&c, 7);
    for n in 2..=5 {
        write(&c.dir, "exit.7", "8");
        watcher.until("a new one attached", || c.count("up.7") == n);
    }
    assert_eq!(c.of_kind("watching"), Vec::<Value>::new());
    watcher.until("it is live", || c.record()["prs"][0]["heard"] == "live");
}

#[test]
fn a_conflict_wakes_once_and_names_the_pull_request() {
    let (c, mut rows) = live("conflict", 1);
    let watcher = listening(&c, 7);
    // Another change of the same file lands first.
    write(&c.dir, "0001.txt", "other\n");
    git(&c.dir, &["add", "0001.txt"]);
    git(&c.dir, &["commit", "--quiet", "-m", "other"]);
    git(&c.dir, &["push", "--quiet", "origin", "main"]);
    rows[0]["mergeable"] = json!("CONFLICTING");
    rows[0]["mergeStateStatus"] = json!("DIRTY");
    on_github::has(&c.dir, &rows);
    c.event(7);
    let (out, _) = watcher.ended();
    let line = "0001's pull request https://github.com/o/r/pull/7 conflicts with `main`.";
    assert!(out.contains(line), "{out}");
    let once = [("conflict".to_owned(), "main".to_owned())];
    assert_eq!(c.changes(), once);
    // What the branches merged here say of it is another event.
    c.ok(&["watch", "--once"]);
    // The same event twice more, to the next watcher.
    let mut watcher = listening(&c, 7);
    for _ in 0..2 {
        c.event(7);
        watcher.until("the event was read", || !c.dir.join("event.7").exists());
        std::thread::sleep(Duration::from_secs(3));
    }
    assert!(watcher.at_work(), "{}", watcher.said());
    assert_eq!(c.changes(), once);
}

#[test]
fn a_failed_check_wakes_once_and_names_the_pull_request() {
    let (c, _) = live("failed", 1);
    let watcher = listening(&c, 7);
    let checks = [("lint", Some("FAILURE")), ("test", None)];
    on_github::has(&c.dir, &[c.open("0001", 7, &checks)]);
    c.event(7);
    let (out, _) = watcher.ended();
    let line = "A check failed on 0001's pull request https://github.com/o/r/pull/7: lint.";
    assert!(out.contains(line), "{out}");
    let tip = git(&c.dir, &["rev-parse", "t0001-x"]);
    let event = &c.of_kind("pull-request-changed")[0];
    assert_eq!(event["commit"], tip.as_str(), "{event}");
    let mut watcher = listening(&c, 7);
    c.event(7);
    std::thread::sleep(Duration::from_secs(5));
    assert!(watcher.at_work(), "{}", watcher.said());
    assert_eq!(c.changes().len(), 1, "{:?}", c.changes());
}

/// GitHub tells of no check, only of a whole suite: while one runs it is
/// read every 15 s, so one that fails is told with no event.
#[test]
fn a_check_that_fails_while_others_run_is_told_with_no_event() {
    let (c, _) = live("no-event", 1);
    on_github::has(
        &c.dir,
        &[c.open("0001", 7, &[("lint", None), ("test", None)])],
    );
    let watcher = listening(&c, 7);
    std::thread::sleep(Duration::from_secs(3));
    let checks = [("lint", Some("FAILURE")), ("test", None)];
    on_github::has(&c.dir, &[c.open("0001", 7, &checks)]);
    let (out, _) = watcher.ended();
    assert!(out.contains("A check failed on 0001's"), "{out}");
}

#[test]
fn all_checks_finished_wakes_once_and_never_while_one_runs() {
    let (c, _) = live("finished", 1);
    let mut watcher = listening(&c, 7);
    // One suite is done, another runs.
    let checks = [("lint", Some("SUCCESS")), ("test", None)];
    on_github::has(&c.dir, &[c.open("0001", 7, &checks)]);
    c.event(7);
    std::thread::sleep(Duration::from_secs(18));
    assert!(watcher.at_work(), "{}", watcher.said());
    assert_eq!(c.changes(), []);
    let checks = [("lint", Some("SUCCESS")), ("test", Some("SUCCESS"))];
    on_github::has(&c.dir, &[c.open("0001", 7, &checks)]);
    c.event(7);
    let (out, _) = watcher.ended();
    let once = [(
        "checks-finished".to_owned(),
        "2 checks, none failed".to_owned(),
    )];
    assert_eq!(c.changes(), once);
    // The verdict comes in the same wake, and says it all.
    assert!(out.contains("0001 #7: ready"), "{out}");
    assert!(!out.contains("Every check"), "{out}");
    let mut watcher = listening(&c, 7);
    c.event(7);
    std::thread::sleep(Duration::from_secs(16));
    assert!(watcher.at_work(), "{}", watcher.said());
    assert_eq!(c.changes().len(), 1, "{:?}", c.changes());
}

/// GitHub's answer still has the old commit while its branch is at a new
/// one: nothing is told of the old.
#[test]
fn a_push_while_the_checks_are_read_tells_nothing_of_the_old_commit() {
    let (c, _) = live("pushed", 1);
    let mut watcher = listening(&c, 7);
    let old = c.open("0001", 7, &[("lint", Some("FAILURE"))]);
    let at = c.worktree("0001");
    git(&at, &["commit", "--quiet", "--allow-empty", "-m", "more"]);
    git(&at, &["push", "--quiet", "origin", "t0001-x"]);
    on_github::has(&c.dir, &[old]);
    c.event(7);
    std::thread::sleep(Duration::from_secs(16));
    assert!(watcher.at_work(), "{}", watcher.said());
    assert_eq!(c.changes(), []);
    let new = c.open("0001", 7, &[("lint", Some("FAILURE")), ("test", None)]);
    on_github::has(&c.dir, &[new]);
    c.event(7);
    watcher.ended();
    let events = c.of_kind("pull-request-changed");
    assert_eq!(events.len(), 1, "{events:?}");
    let tip = git(&at, &["rev-parse", "HEAD"]);
    assert_eq!(events[0]["commit"], tip.as_str());
}

#[test]
fn merges_close_together_make_one_wake() {
    let (c, mut rows) = live("three", 3);
    let mut watcher = listening(&c, 9);
    watcher.until("all are heard", || {
        c.count("up.7") > 0 && c.count("up.8") > 0
    });
    let merged: Vec<Value> = (0..3)
        .map(|n| c.merged(&format!("{:04}", n + 1), 7 + n, true).0)
        .collect();
    for (n, merged) in (0..).zip(merged) {
        rows[n] = merged;
        on_github::has(&c.dir, &rows);
        c.event(7 + u32::try_from(n).unwrap_or_default());
        std::thread::sleep(Duration::from_secs(2));
    }
    let (out, _) = watcher.ended();
    for item in ["0001", "0002", "0003"] {
        assert_eq!(c.landings(item).len(), 1, "{item}");
        assert!(out.contains(item), "{item}: {out}");
    }
}

/// The 90 s the host may take over another pull request delay no merge, and
/// that one is told of once it settled.
#[test]
fn a_merge_wakes_at_once_while_another_pull_request_is_unsettled() {
    let (c, mut rows) = live("unsettled", 2);
    let watcher = listening(&c, 7);
    rows[0] = c.merged("0001", 7, true).0;
    rows[1] = c.open("0002", 8, &[("lint", Some("SUCCESS"))]);
    let settled = rows[1].clone();
    rows[1]["mergeable"] = json!("UNKNOWN");
    rows[1]["potentialMergeCommit"] = json!(null);
    on_github::has(&c.dir, &rows);
    let told = Instant::now();
    c.event(7);
    let (out, _) = watcher.ended();
    assert!(told.elapsed() < Duration::from_secs(60), "it waited");
    assert_eq!(c.landings("0001").len(), 1);
    assert!(out.contains("hasn't worked out yet"), "{out}");
    let mut watcher = c.watch_with("600", &c.last(), &["--prose"]);
    watcher.until("a listener for the other", || c.count("up.8") > 1);
    rows[1] = settled;
    on_github::has(&c.dir, &rows);
    c.event(8);
    let (out, _) = watcher.ended();
    assert!(out.contains("0002 #8: ready"), "{out}");
}

/// Live watching can't work, as `broken` has it: said once, as `why` and
/// with `words`; back to live once `mended`, said once too; and while it
/// can't, a merge is heard all the same, by a squash unless only git is
/// left.
fn not_live(
    name: &str,
    why: &str,
    words: &str,
    by_git: bool,
    broken: &dyn Fn(&Path),
    mended: &dyn Fn(&Path),
) {
    let (c, _) = live(name, 1);
    broken(&c.dir);
    let mut watcher = c.watch("600");
    watcher.until("it said so", || !c.watching(false).is_empty());
    // Past a retry.
    std::thread::sleep(Duration::from_secs(6));
    assert_eq!(c.watching(false).len(), 1, "{:?}", c.watching(false));
    assert_eq!(c.watching(false)[0]["why"], why);
    let said = watcher.said();
    assert_eq!(said.matches(words).count(), 1, "{said}");
    // While it is tried again, the record says `starting`.
    watcher.until("its record says why", || {
        let pr = c.record()["prs"][0].clone();
        pr["heard"] == "polled" && pr["why"] == why
    });
    mended(&c.dir);
    if by_git && why == "no-gh" {
        // Which program is `gh` is told a watcher as it starts.
        watcher = c.watch("600");
    }
    watcher.until("it is live again", || !c.watching(true).is_empty());
    let said = watcher.said();
    assert_eq!(said.matches("atched live again").count(), 1, "{said}");
    drop(watcher);
    broken(&c.dir);
    let mut watcher = c.watch("600");
    watcher.until("it said so anew", || c.watching(false).len() == 2);
    let (merged, _) = c.merged("0001", 7, !by_git);
    on_github::has(&c.dir, &[merged]);
    watcher.ended();
    c.let_go("0001");
}

fn take(dir: &Path, file: &str) {
    fs::remove_file(dir.join(file)).unwrap_or_else(|e| panic!("{file}: {e}"));
}

#[test]
fn without_gh_it_says_so_once_and_git_hears_the_merge() {
    not_live(
        "no-gh",
        "no-gh",
        "`gh` can't be started here",
        true,
        &|dir| write(dir, "gone", ""),
        &|dir| take(dir, "gone"),
    );
}

#[test]
fn signed_out_it_says_so_once_and_git_hears_the_merge() {
    not_live(
        "signed-out",
        "signed-out",
        "`gh` isn't signed in",
        true,
        &|dir| write(dir, "signed-out", ""),
        &|dir| take(dir, "signed-out"),
    );
}

#[test]
fn with_an_old_gh_it_says_so_once_and_reads_the_host() {
    not_live(
        "old-gh",
        "too-old",
        "this `gh` 2.104.0 is too old to listen. Updating `gh`",
        false,
        &|dir| write(dir, "version", "gh version 2.104.0 (2026-11-01)\n"),
        &|dir| take(dir, "version"),
    );
}

#[test]
fn with_events_not_enabled_it_says_so_once_and_reads_the_host() {
    let refused = "1\nHTTP 403: Event subscriptions are not enabled for this account\n";
    not_live(
        "not-enabled",
        "not-enabled",
        "hasn't enabled its live events",
        false,
        &|dir| write(dir, "refuse", refused),
        &|dir| take(dir, "refuse"),
    );
}

#[test]
fn with_a_stream_that_fails_it_says_so_once_and_reads_the_host() {
    not_live(
        "stream",
        "stream",
        "failed 3 times in a row: the stream was reset",
        false,
        &|dir| write(dir, "refuse.7", "1\nthe stream was reset\n"),
        &|dir| take(dir, "refuse.7"),
    );
}

/// One subscription more than the account may have, all of them another's.
#[test]
fn at_the_limit_it_says_so_once_and_reads_the_host() {
    not_live(
        "limit",
        "limit",
        "Not watched live, but read every 15 s instead: #7.",
        false,
        &|dir| {
            let _ = fs::remove_dir_all(dir.join("subs"));
            fs::create_dir_all(dir.join("subs")).unwrap_or_else(|e| panic!("{e}"));
            subscribed(dir, "sub_other", 99);
            write(dir, "limit", "1");
            assert!(!dir.join("deleted").exists(), "another's was deleted");
        },
        &|dir| take(dir, "limit"),
    );
}

/// The account has the subscription `id` to the pull request `number`, of
/// the very types Shuyi Crew listens for.
fn subscribed(dir: &Path, id: &str, number: u32) {
    let types: Vec<&str> = HEARD.split(',').collect();
    subscribed_to(
        dir,
        id,
        &format!("https://github.com/o/r/pull/{number}"),
        &types,
    );
}

/// The account has the subscription `id` to `url`, of `types`.
fn subscribed_to(dir: &Path, id: &str, url: &str, types: &[&str]) {
    fs::create_dir_all(dir.join("subs")).unwrap_or_else(|e| panic!("{e}"));
    let row = json!({"id": id, "resourceUrl": url, "eventTypes": types});
    write(dir, &format!("subs/{id}"), &row.to_string());
}

/// `pr`, ended `ago` seconds ago.
fn ended_ago(mut pr: Value, ago: u64) -> Value {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    if pr["state"] == "OPEN" {
        pr = on_github::closed(pr, "");
    }
    if pr["state"] == "MERGED" {
        pr["mergedAt"] = json!(now - ago);
    }
    pr["closedAt"] = json!(now - ago);
    pr
}

/// A pull request `number` of no run here, merged `ago` seconds ago.
fn ended(number: u32, ago: u64) -> Value {
    let pr = on_github::pr(number, &format!("old-{number}"), "0", "0");
    ended_ago(on_github::merged(pr, "", "0"), ago)
}

/// Ticket 0276's guard: whatever a watcher left behind and whoever made it,
/// nothing of an ended pull request is left once the next one has started.
#[test]
fn no_subscription_of_an_ended_pull_request_outlives_the_next_watcher() {
    let (c, rows) = live("left-behind", 3);
    // One of the very types, which `gh` reuses, and a hint's two.
    subscribed(&c.dir, "sub_reused", 8);
    let two = [
        "com.github.pull_request.review.submitted.v1",
        "com.github.pull_request.state.changed.v1",
    ];
    // As GitHub writes the name, whatever `origin`'s URL has.
    subscribed_to(&c.dir, "sub_hint", "https://github.com/O/R/pull/9", &two);
    write(&c.dir, "late.7", "");
    let mut first = c.watch("600");
    first.until("its subscription", || c.dir.join("subs/sub_own7").exists());
    // Killed, right after its listener subscribed.
    drop(first);
    take(&c.dir, "late.7");

    let mut watcher = listening(&c, 7);
    watcher.until("the others' too", || {
        c.count("up.8") >= 1 && c.count("up.9") >= 1
    });
    assert_eq!(deleted(&c), Vec::<String>::new());
    let mut merged = Vec::new();
    for (n, row) in (1..).zip(&rows) {
        let number = 6 + n;
        assert_eq!(row["number"], number);
        merged.push(c.merged(&format!("{n:04}"), number, true).0);
    }
    on_github::has(&c.dir, &merged);
    c.event(7);
    watcher.ended();
    let merged: Vec<Value> = merged.into_iter().map(|pr| ended_ago(pr, 121)).collect();
    on_github::has(&c.dir, &merged);
    let mut next = c.watch("600");
    next.until("none is left", || {
        deleted(&c) == ["sub_hint", "sub_own7", "sub_own9", "sub_reused"]
    });
}

/// Where the project's own commands read and wait, what its `land.pr_wait`
/// leaves behind goes too.
#[test]
fn what_a_projects_own_wait_subscribed_to_is_deleted() {
    let c = Course::new("own-wait", 1, "1", &hears());
    let sub = json!({"id": "sub_wait", "resourceUrl": "https://github.com/o/r/pull/7",
        "eventTypes": ["com.github.pull_request.state.changed.v1"]});
    write(
        &c.dir,
        "wait.sh",
        &format!("mkdir -p subs\nprintf '%s' '{sub}' > subs/sub_wait\n{WAIT_SH}"),
    );
    c.work("0001");
    c.hand_back("0001");
    c.pr("0001", "open");
    let mut watcher = c.watch("600");
    c.until_listeners("0001", 1, from_mut(&mut watcher));
    c.merge("0001");
    watcher.ended();
    c.let_go("0001");
    on_github::has(&c.dir, &[ended(7, 121)]);
    let mut next = c.watch("600");
    next.until("none is left", || deleted(&c) == ["sub_wait"]);
}

/// A watcher at work deletes that of an ended pull request, and leaves the
/// one to `url` alone, `row` being what GitHub says of its pull request.
fn kept(name: &str, url: &str, row: Option<Value>) {
    let (c, mut rows) = live(name, 1);
    subscribed_to(&c.dir, "sub_a", url, &["any"]);
    // Listed last, so the other was passed over by then.
    subscribed(&c.dir, "sub_z", 3);
    rows.extend([ended(3, 3600)]);
    rows.extend(row);
    on_github::has(&c.dir, &rows);
    let mut watcher = c.watch("600");
    watcher.until("the ended one's is deleted", || {
        c.dir.join("deleted").exists()
    });
    // Past a retry.
    std::thread::sleep(Duration::from_secs(5));
    assert_eq!(deleted(&c), ["sub_z"], "{}", watcher.said());
}

#[test]
fn a_subscription_of_an_open_pull_request_is_kept() {
    let open = on_github::pr(5, "old-5", "0", "0");
    kept("kept-open", "https://github.com/o/r/pull/5", Some(open));
}

#[test]
fn a_subscription_of_another_repository_is_kept() {
    // Of the same number, which ended here.
    let url = "https://github.com/o/r2/pull/5";
    kept("kept-other", url, Some(ended(5, 3600)));
}

#[test]
fn a_subscription_of_a_pull_request_just_ended_is_kept() {
    let url = "https://github.com/o/r/pull/5";
    kept("kept-fresh", url, Some(ended(5, 60)));
}

#[test]
fn a_subscription_of_a_pull_request_github_didnt_answer_for_is_kept() {
    kept("kept-unread", "https://github.com/o/r/pull/5", None);
}

/// GitHub fails the whole call for one number it has no pull request for:
/// that one is kept, and the ended one's goes all the same.
#[test]
fn a_number_without_a_pull_request_keeps_no_other_from_its_deletion() {
    let (c, mut rows) = live("mixed", 1);
    subscribed(&c.dir, "sub_a", 5);
    subscribed(&c.dir, "sub_z", 3);
    write(&c.dir, "unresolved", "5");
    rows.push(ended(3, 3600));
    on_github::has(&c.dir, &rows);
    let mut watcher = c.watch("600");
    watcher.until("the ended one's is deleted", || {
        c.dir.join("deleted").exists()
    });
    assert_eq!(deleted(&c), ["sub_z"], "{}", watcher.said());
    assert!(c.dir.join("subs/sub_a").exists());
}

/// The same watcher deletes it once the 2 minutes are over, by itself.
#[test]
fn a_subscription_goes_once_the_two_minutes_are_over() {
    let (c, mut rows) = live("two-minutes", 1);
    subscribed(&c.dir, "sub_soon", 3);
    let began = Instant::now();
    rows.push(ended(3, 100));
    on_github::has(&c.dir, &rows);
    let mut watcher = c.watch("600");
    watcher.until("it is deleted", || c.dir.join("deleted").exists());
    let took = began.elapsed();
    // timed: 100 s over as it began, it is due 20 s later, never before.
    assert!(took > Duration::from_secs(18), "too soon: {took:?}");
    assert_eq!(deleted(&c), ["sub_soon"]);
}

/// A pull request that ends while a watcher goes on is looked at then.
#[test]
fn a_watcher_that_goes_on_deletes_what_ended_meanwhile() {
    let (c, _) = live("goes-on", 2);
    c.of_chats("0001-0002");
    c.beside(7);
    let second = c.beside(8);
    // Past what it looked at as it started.
    std::thread::sleep(Duration::from_secs(3));
    let merged = ended_ago(c.merged("0001", 7, true).0, 121);
    on_github::has(&c.dir, &[c.open("0002", 8, NONE), merged]);
    c.event(7);
    until("its subscription is deleted", || {
        deleted(&c) == ["sub_own7"]
    });
    assert_eq!(c.beside(8), second, "another one was started");
}

#[test]
fn a_pull_request_reopened_is_heard_live_again() {
    let (c, rows) = live("reopened", 1);
    let watcher = listening(&c, 7);
    on_github::has(&c.dir, &[ended_ago(rows[0].clone(), 121)]);
    c.event(7);
    watcher.ended();
    assert_eq!(c.of_kind("pull-request-closed").len(), 1);
    let mut next = c.watch("2");
    next.until("its subscription is deleted", || {
        c.dir.join("deleted").exists() && !c.dir.join("subs/sub_own7").exists()
    });
    let up = c.count("up.7");
    on_github::has(&c.dir, &rows);
    next.until("it is heard again", || {
        c.count("up.7") > up && c.record()["prs"][0]["heard"] == "live"
    });
    assert!(c.dir.join("subs/sub_own7").exists());
}

/// At the limit the subscriptions of ended pull requests go first, whoever
/// made them, and none of an open one.
#[test]
fn at_the_limit_anothers_ended_subscription_makes_room() {
    let (c, rows) = live("make-room", 1);
    subscribed(&c.dir, "sub_ended", 3);
    subscribed(&c.dir, "sub_open", 4);
    write(&c.dir, "limit", "2");
    let open = on_github::pr(4, "old-4", "0", "0");
    on_github::has(&c.dir, &[rows[0].clone(), open, ended(3, 3600)]);
    let watcher = listening(&c, 7);
    assert_eq!(deleted(&c), ["sub_ended"]);
    assert_eq!(c.of_kind("watching"), Vec::<Value>::new());
    drop(watcher);
}

#[test]
fn a_second_watcher_takes_over_and_the_first_says_so() {
    let (c, _) = live("take-over", 1);
    let first = listening(&c, 7);
    let mut second = c.watch("600");
    let (out, _) = first.ended();
    assert_eq!(out.lines().count(), 1, "{out}");
    assert!(out.contains("took over"), "{out}");
    assert!(out.contains("nothing to do"), "{out}");
    second.until("its own listener attached", || c.count("up.7") == 2);
    let process = second.child.id();
    second.until("its record", || {
        let record = c.record();
        record["process"] == process && record["prs"][0]["heard"] == "live"
    });
    on_github::has(&c.dir, &[c.merged("0001", 7, true).0]);
    c.event(7);
    second.ended();
    c.let_go("0001");
}

/// Ticket 0256. A course of 0001, still at work with no pull request, and
/// the pull request #20 of no item beside it, open.
fn no_item(name: &str) -> (Course, Value) {
    let c = Course::new(name, 1, "1", "");
    let at = c.worktree(OTHER);
    let to = at.to_string_lossy().into_owned();
    let new = branch(OTHER);
    git(&c.dir, &["worktree", "add", "--quiet", "-b", &new, &to]);
    write(&at, "ticket.md", "a ticket\n");
    git(&at, &["add", "."]);
    git(&at, &["commit", "--quiet", "-m", "a ticket"]);
    git(&at, &["push", "--quiet", "origin", &new]);
    let row = c.open(OTHER, 20, NONE);
    on_github::has(&c.dir, std::slice::from_ref(&row));
    (c, row)
}

/// Stands for the item in the name of a branch that has none.
const OTHER: &str = "tickets";

impl Course {
    /// `args` refused, and why.
    fn refused(&self, args: &[&str]) -> String {
        let out = self.crew_in(&self.dir, args);
        assert_eq!(out.status.code(), Some(3), "{args:?}: {out:?}");
        String::from_utf8_lossy(&out.stderr).into_owned()
    }

    /// Nothing is left of #20 but its journal, and no run was made of it.
    fn is_off(&self) {
        assert_eq!(self.of_kind("finish"), Vec::<Value>::new());
        assert_eq!(self.of_kind("start").len(), 1);
        assert!(!self.ok(&["status"]).contains("#20"));
        let on = self.count("on.20");
        let mut watcher = self.watch("600");
        let process = watcher.child.id();
        watcher.until("its record", || self.record()["process"] == process);
        std::thread::sleep(Duration::from_secs(3));
        assert!(watcher.at_work(), "{}", watcher.said());
        assert_eq!(self.record()["prs"], json!([]));
        assert_eq!(self.count("on.20"), on, "it is listened for still");
    }
}

/// What a watcher printed but for where the next one starts: with no step
/// run, nothing else.
fn only(out: &str) -> Vec<&str> {
    let mut said: Vec<&str> = out.lines().collect();
    let last = said.pop().unwrap_or_default();
    assert!(last.starts_with("Handled through E"), "{out}");
    said
}

#[test]
fn a_pull_request_with_no_item_added_meanwhile_is_heard_until_it_merges() {
    let (c, _) = no_item("no-item-merged");
    let mut watcher = c.watch_with("600", &c.last(), &["--prose"]);
    let process = watcher.child.id();
    watcher.until("its record", || c.record()["process"] == process);
    let said = c.ok(&["pr", "--add", "20"]);
    assert_eq!(said, "#20 change 20 is on the course.\n");
    let added = Instant::now();
    watcher.until("a listener for it", || c.count("up.20") == 1);
    // Nothing but the timed pass, minutes away, would have it else.
    assert!(added.elapsed() < Duration::from_secs(120));
    watcher.until("its record has it", || {
        c.record()["prs"][0]["heard"] == "live"
    });
    let seen = &c.record()["prs"][0];
    assert_eq!(seen["item"], "#20");
    assert_eq!(seen["branch"], branch(OTHER));
    on_github::has(&c.dir, &[c.merged(OTHER, 20, true).0]);
    c.event(20);
    let (out, _) = watcher.ended();
    assert_eq!(only(&out), ["#20 change 20 merged."]);
    let dropped = &c.of_kind("pull-request-dropped")[0];
    assert_eq!(dropped["ended"], "merged", "{dropped}");
    c.is_off();
}

#[test]
fn a_pull_request_with_no_item_that_closes_wakes_the_watcher() {
    let (c, row) = no_item("no-item-closed");
    c.ok(&["pr", "--add", "#20"]);
    let watcher = listening(&c, 20);
    on_github::has(&c.dir, &[on_github::closed(row, "2099-01-01T00:00:00Z")]);
    c.event(20);
    let (out, _) = watcher.ended();
    assert_eq!(only(&out), ["#20 change 20 was closed unmerged."]);
    assert_eq!(c.of_kind("pull-request-closed"), Vec::<Value>::new());
    c.is_off();
}

#[test]
fn a_failed_check_of_a_pull_request_with_no_item_wakes_the_watcher() {
    let (c, _) = no_item("no-item-failed");
    c.ok(&["pr", "--add", "https://github.com/O/r/pull/20/files"]);
    let watcher = listening(&c, 20);
    let checks = [("lint", Some("FAILURE")), ("test", None)];
    on_github::has(&c.dir, &[c.open(OTHER, 20, &checks)]);
    c.event(20);
    let (out, _) = watcher.ended();
    assert_eq!(only(&out), ["A check failed on #20 change 20: lint."]);
    let event = &c.of_kind("pull-request-changed")[0];
    assert_eq!(event["item"], "#20");
    assert_eq!(event["start"], c.of_kind("pull-request-added")[0]["id"]);
    // Dropped while a watcher runs, its listener ends too.
    let mut watcher = listening(&c, 20);
    c.ok(&["pr", "--drop", "20"]);
    watcher.until("it is let go of", || c.record()["prs"] == json!([]));
    c.event(20);
    std::thread::sleep(Duration::from_secs(3));
    assert!(c.dir.join("event.20").exists(), "its listener still runs");
    assert!(watcher.at_work(), "{}", watcher.said());
    drop(watcher);
    c.is_off();
}

#[test]
fn a_pull_request_with_no_item_that_merged_before_the_watcher_is_told_at_its_start() {
    let (c, _) = no_item("no-item-before");
    c.ok(&["pr", "--add", "20"]);
    let after = c.last();
    on_github::has(&c.dir, &[c.merged(OTHER, 20, true).0]);
    // A course set anew keeps it.
    c.acked(&["course", "0001", "--harness", "claude-code"]);
    let (out, _) = c.watch_with("600", &after, &["--prose"]).ended();
    assert_eq!(only(&out), ["#20 change 20 merged."]);
    c.is_off();
}

#[test]
fn adding_a_pull_request_is_refused_with_why_or_writes_nothing_twice() {
    let (c, row) = no_item("no-item-refused");
    let number = |mut row: Value, number: u32| {
        row["number"] = json!(number);
        row
    };
    let mut fork = number(row.clone(), 23);
    fork["headRepositoryOwner"]["login"] = json!("someone");
    let at = "2099-01-01T00:00:00Z";
    let tip = c.push("0001");
    let own = c.open("0001", 7, NONE);
    assert_eq!(own["headRefOid"], tip.as_str());
    let rows = [
        row.clone(),
        on_github::merged(number(row.clone(), 21), at, "0"),
        on_github::closed(number(row.clone(), 22), at),
        fork,
        own,
    ];
    on_github::has(&c.dir, &rows);
    for (pr, why) in [
        ("99", "o/r has no pull request #99"),
        ("https://github.com/o/other/pull/20", "on o/other"),
        ("https://example.org/o/r/pull/20", "on another host"),
        ("21", "#21 change 20 is merged"),
        ("22", "#22 change 20 is closed"),
        ("23", "a fork"),
    ] {
        let said = c.refused(&["pr", "--add", pr]);
        assert!(said.contains(why), "{pr}: {said}");
    }
    let says = |args: &[&str]| c.ok(args).trim_end().to_owned();
    // An item's own.
    let own = says(&["pr", "--add", "7"]);
    assert_eq!(own, "#7 change 7 is 0001's, which the course has already.");
    assert_eq!(c.of_kind("pull-request-added").len(), 0);
    c.ok(&["pr", "--add", "20"]);
    let again = says(&["pr", "--add", "20"]);
    assert_eq!(again, "#20 change 20 is on the course already.");
    assert_eq!(c.of_kind("pull-request-added").len(), 1);
    // Its line, with the items', for as long as the course lasts.
    let other = c.refused(&["pr", "--drop", "https://github.com/o/other/pull/20"]);
    assert!(other.contains("on o/other"), "{other}");
    assert_eq!(c.of_kind("pull-request-dropped").len(), 0);
    let line = "#20 change 20: waiting";
    assert!(c.ok(&["status"]).contains(line));
    let dropped = says(&["pr", "--drop", "21"]);
    assert_eq!(dropped, "#21 wasn't added to the course: nothing to drop.");
    c.acked(&["course", "--end"]);
    assert!(!c.ok(&["status"]).contains(line));
    let said = c.refused(&["pr", "--add", "20"]);
    assert!(said.contains("no course is in force"), "{said}");

    // Where a command reads a branch, and on another host.
    let c = Course::new("no-item-command", 1, "1", &hears());
    let said = c.refused(&["pr", "--add", "20"]);
    assert!(said.contains("`land.pr_state` takes a branch"), "{said}");
    let c = Course::new("no-item-elsewhere", 1, "1", "");
    c.elsewhere();
    let said = c.refused(&["pr", "--add", "20"]);
    assert!(said.contains("only on github.com"), "{said}");
}

/// Two pull requests of one branch, into two bases, and then an item on that
/// branch: it has the newer one, and the other stays watched.
#[test]
fn an_item_that_takes_up_a_branch_hides_only_its_own_pull_request() {
    let c = Course::new("no-item-shared", 1, "1", "");
    c.push("0001");
    let mut older = c.open("0001", 20, NONE);
    older["baseRefName"] = json!("release");
    let newer = c.open("0001", 21, NONE);
    on_github::has(&c.dir, &[newer.clone(), older.clone()]);
    let own = c.ok(&["pr", "--add", "21"]);
    assert!(own.contains("is 0001's"), "{own}");
    let other = c.ok(&["pr", "--add", "20"]);
    assert_eq!(other, "#20 change 20 is on the course.\n");
    // As one added before the item began would be.
    let mut event = c.of_kind("pull-request-added")[0].clone();
    event["id"] = json!(next_id(&c));
    event["number"] = json!(21);
    append(&c, &event);
    let status = c.ok(&["status"]);
    assert!(status.contains("0001 #21: "), "{status}");
    assert!(status.contains("#20 change 20: "), "{status}");
    assert!(!status.contains("#21 change 21"), "{status}");
    let watcher = listening(&c, 20);
    let on: Vec<Value> = c.record()["prs"].as_array().cloned().unwrap_or_default();
    let on: Vec<&str> = on.iter().filter_map(|p| p["item"].as_str()).collect();
    assert!(on.iter().all(|i| ["0001", "#20"].contains(i)), "{on:?}");
    let older = on_github::closed(older, "2099-01-01T00:00:00Z");
    on_github::has(&c.dir, &[newer, older]);
    c.event(20);
    let (out, _) = watcher.ended();
    assert!(out.contains("#20 change 20 was closed unmerged."), "{out}");
}

// ---- What isn't watched is named, and holds the turn (ticket 0257) ---------

impl Course {
    /// What `claude-code`'s `Stop` hook answers as the chat `session` ends a
    /// turn, `active` when a hook held it already; its `gh` is `gh`'s.
    fn stop_by(&self, input: &Value, gh: &Path, trace: Option<&trace::Trace>) -> Value {
        self.stop_on("claude-code", input, gh, trace)
    }

    /// The same of `harness`'s hook.
    fn stop_on(
        &self,
        harness: &str,
        input: &Value,
        gh: &Path,
        trace: Option<&trace::Trace>,
    ) -> Value {
        let mut command = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
        if let Some(trace) = trace {
            trace.on(&mut command);
        }
        let mut child = command
            .args(["hook", harness, "Stop"])
            .current_dir(&self.dir)
            .env("SHUYI_CREW_GH", gh)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap_or_else(|e| panic!("{e}"));
        let mut stdin = child.stdin.take().unwrap_or_else(|| panic!("no stdin"));
        std::io::Write::write_all(&mut stdin, input.to_string().as_bytes())
            .unwrap_or_else(|e| panic!("{e}"));
        drop(stdin);
        let out = child.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
        assert!(out.status.success(), "{out:?}");
        let said = String::from_utf8_lossy(&out.stdout);
        if said.trim().is_empty() {
            return Value::Null;
        }
        serde_json::from_str(&said).unwrap_or_else(|e| panic!("{e}: {said}"))
    }

    fn input(&self, session: &str, active: bool) -> Value {
        json!({"session_id": session, "hook_event_name": "Stop",
            "cwd": self.dir.to_string_lossy(), "stop_hook_active": active,
            "last_assistant_message": "Done."})
    }

    /// The main chat ends its turn.
    fn stop(&self, active: bool) -> Value {
        self.stop_by(&self.input(MAIN, active), &self.dir.join(GH), None)
    }

    /// `status`, `status --pane` and `step`, as prose.
    fn told_of(&self) -> [String; 3] {
        [
            self.ok(&["status"]),
            self.ok(&["status", "--pane"]),
            self.ok(&["step", "--prose"]),
        ]
    }

    /// The `unwatched` of the same three, as JSON.
    fn unwatched(&self) -> [Value; 3] {
        let status = checked(self.ok(&["status", "--json"]).trim_end(), "status");
        let pane = self.ok(&["status", "--pane", "--json"]);
        [
            status["clock"]["unwatched"].clone(),
            checked(pane.trim_end(), "status-pane")["unwatched"].clone(),
            self.step(&[])["unwatched"].clone(),
        ]
    }

    /// Waits until the watcher's record has `heard` of its first one.
    fn until_heard(&self, watcher: &mut Watcher, heard: &str, why: &Value) {
        watcher.until("its record says how", || {
            let pr = self.record()["prs"][0].clone();
            pr["heard"] == heard && pr["why"] == *why
        });
    }
}

/// The command a line or a reason ends with.
fn command_in(text: &str) -> Vec<String> {
    let command = text.trim_end().trim_end_matches('`').rsplit('`').next();
    let mut words = command.unwrap_or_default().split_whitespace();
    assert_eq!(words.next(), Some("shuyi-crew"), "{text}");
    words.map(str::to_owned).collect()
}

const UNWATCHED: &str = "Not watched live: #7, #8 (no watcher runs). Run in the background: \
                         `shuyi-crew watch --until-event --after E";

/// The second half of Nick's third test of 2026-12-28.
#[test]
fn a_killed_watcher_shows_up_in_status() {
    let (c, _) = live("killed-watcher", 2);
    let mut watcher = c.watch_with("600", &c.last(), &["--prose"]);
    watcher.until("both are heard", || {
        let record = c.record();
        let prs = record["prs"].as_array().cloned().unwrap_or_default();
        prs.len() == 2 && prs.iter().all(|pr| pr["heard"] == "live")
    });
    for said in c.told_of() {
        assert!(!said.contains("Not watched"), "{said}");
    }
    assert_eq!(c.unwatched(), [Value::Null, Value::Null, Value::Null]);
    drop(watcher);
    for said in c.told_of() {
        let line = said.lines().find(|l| l.contains("Not watched"));
        let line = line.unwrap_or_else(|| panic!("not named: {said}"));
        assert!(line.contains(UNWATCHED), "{line}");
        command_in(line);
    }
    for rows in c.unwatched() {
        assert_eq!(rows[0]["number"], 7, "{rows}");
        assert_eq!(rows[1]["number"], 8, "{rows}");
        assert_eq!(rows[1]["why"], "no watcher runs", "{rows}");
    }
}

/// Ticket 0260: the pane alone is told since when, which holds still while
/// nothing watches, and goes on through a watcher that never hears it.
#[test]
fn the_pane_is_told_since_when_across_watchers() {
    let (c, _) = live("since-when", 1);
    let since = || {
        let [status, pane, step] = c.unwatched();
        assert!(status[0].get("since").is_none(), "{status}");
        assert!(step[0].get("since").is_none(), "{step}");
        pane[0]["since"].as_u64()
    };
    let mut watcher = c.watch("600");
    c.until_heard(&mut watcher, "live", &Value::Null);
    drop(watcher);
    // A time no clock here can give, so it is the record's.
    let mut record = c.record();
    record["looked"] = json!(4_000_000_000_u64);
    write(&c.dir, ".git/shuyi-crew/watcher.json", &record.to_string());
    assert_eq!(since(), Some(4_000_000_000));
    assert_eq!(since(), Some(4_000_000_000));
    write(&c.dir, "signed-out", "");
    let mut watcher = c.watch("600");
    c.until_heard(&mut watcher, "polled", &json!("signed-out"));
    assert_eq!(since(), Some(4_000_000_000));
    drop(watcher);
    assert_eq!(since(), Some(4_000_000_000));
}

/// The pane reads the store alone: what is said there with no watcher comes
/// from its record and the journal.
#[test]
fn the_pane_names_the_unwatched_and_asks_nobody() {
    let (c, _) = live("pane-offline", 1);
    let gh = c.count("asked");
    let trace = trace::Trace::new(&c.dir.with_file_name("trace"));
    let out = trace
        .on(&mut Command::new(env!("CARGO_BIN_EXE_shuyi-crew")))
        .args(["status", "--pane", "--json"])
        .current_dir(&c.dir)
        .env("SHUYI_CREW_GH", c.dir.join(GH))
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    let said = String::from_utf8_lossy(&out.stdout);
    let pane = checked(said.trim_end(), "status-pane");
    // Its number was never read: only its worker's word that it is open.
    assert_eq!(pane["unwatched"][0]["number"], Value::Null, "{pane}");
    assert_eq!(pane["unwatched"][0]["why"], "no watcher runs", "{pane}");
    assert_eq!(c.count("asked"), gh, "GitHub was asked");
    no_network(&trace);
}

/// No git of `trace` reached a remote.
fn no_network(trace: &trace::Trace) {
    for git in trace.all() {
        let remote = ["fetch", "ls-remote", "push", "pull"];
        let reached = git.line.split_whitespace().any(|w| remote.contains(&w));
        assert!(!reached, "{}", git.line);
    }
}

/// Nick's test of 2026-12-28.
#[test]
fn the_stop_hook_refuses_to_end_a_turn_with_an_open_unwatched_pull_request() {
    let (c, _) = live("held", 1);
    let held = c.stop(false);
    assert_eq!(held["decision"], "block", "{held}");
    let reason = held["reason"].as_str().unwrap_or_default();
    assert!(
        reason.contains("#7") && reason.contains("in the background"),
        "{reason}"
    );
    let command = command_in(reason);
    let args: Vec<&str> = command.iter().map(String::as_str).collect();
    let mut watcher = c.at_work(&c.dir, &args);
    // At once: it has a few seconds to begin.
    assert_eq!(c.stop(true), Value::Null, "{}", watcher.said());
    c.until_heard(&mut watcher, "live", &Value::Null);

    // Answered from this computer alone, and soon.
    let other = c.dir.with_file_name("other-gh");
    fs::create_dir_all(&other).unwrap_or_else(|e| panic!("{e}"));
    let gh = on_github::gh(&other);
    let trace = trace::Trace::new(&c.dir.with_file_name("trace"));
    assert_eq!(
        c.stop_by(&c.input(MAIN, false), &gh, Some(&trace)),
        Value::Null
    );
    no_network(&trace);
    assert!(!other.join("asked").exists(), "GitHub was asked");
    let soonest = (0..10).map(|_| {
        let began = Instant::now();
        assert_eq!(c.stop(false), Value::Null);
        began.elapsed()
    });
    let soonest = soonest.min().unwrap_or_default();
    assert!(soonest < Duration::from_millis(300), "{soonest:?}");

    // Its watcher gone, the next turn is held.
    drop(watcher);
    assert_eq!(c.stop(false)["decision"], "block");
}

#[test]
fn a_turn_is_held_three_times_then_let_go_with_a_line_attended_or_not() {
    let (c, _) = live("let-go", 2);
    let line = "These pull requests aren't watched: #7, #8.";
    for mode in ["attended", "hands-off"] {
        c.acked(&["mode", mode]);
        for active in [false, true, true] {
            assert_eq!(c.stop(active)["decision"], "block", "{mode}");
        }
        assert_eq!(c.stop(true), json!({"systemMessage": line}), "{mode}");
    }
    // Said again, and journaled once.
    assert_eq!(c.watching(false).len(), 1, "{:?}", c.watching(false));
    let report = c.ok(&["course", "--report"]);
    assert_eq!(report.matches(line).count(), 1, "{report}");
    // The next course has it in its own report.
    c.acked(&["course", "--end"]);
    c.acked(&["course", "0001-0002", "--harness", "claude-code"]);
    for active in [false, true, true] {
        assert_eq!(c.stop(active)["decision"], "block");
    }
    assert_eq!(c.stop(true), json!({"systemMessage": line}));
    let report = c.ok(&["course", "--report"]);
    assert_eq!(report.matches(line).count(), 1, "{report}");
}

/// One with no number known is only counted, so a line is told apart by its
/// words: one more of them is journaled too.
#[test]
fn each_line_that_counts_pull_requests_with_no_number_is_in_the_report() {
    let c = Course::new("no-number", 2, "2", &hears());
    for (item, line) in [
        ("0001", "A pull request isn't watched."),
        ("0002", "2 pull requests aren't watched."),
    ] {
        c.push(item);
        c.pr(item, "open");
        for active in [false, true, true] {
            assert_eq!(c.stop(active)["decision"], "block", "{item}");
        }
        assert_eq!(c.stop(true), json!({"systemMessage": line}));
        let report = c.ok(&["course", "--report"]);
        assert_eq!(report.matches(line).count(), 1, "{report}");
    }
}

/// A watcher that starts takes over the rows of the one before, and may end
/// before it looks: what closed meanwhile isn't open by them.
#[test]
fn what_closed_isnt_open_by_a_watcher_that_never_looked() {
    let (c, rows) = live("closed-meanwhile", 1);
    let mut watcher = c.watch("600");
    c.until_heard(&mut watcher, "live", &Value::Null);
    drop(watcher);
    let mut record = c.record();
    on_github::has(
        &c.dir,
        &[on_github::closed(rows[0].clone(), "2099-01-01T00:00:00Z")],
    );
    c.ok(&["watch", "--now", "--prose"]);
    assert_eq!(c.of_kind("pull-request-closed").len(), 1);
    // As `begin` leaves it.
    record["looked"] = json!(record["looked"].as_u64().unwrap_or_default() + 600);
    record["prs"][0]["heard"] = json!("polled");
    record["prs"][0]["why"] = json!("starting");
    write(&c.dir, ".git/shuyi-crew/watcher.json", &record.to_string());
    let pane = c.ok(&["status", "--pane", "--json"]);
    let pane = checked(pane.trim_end(), "status-pane");
    assert_eq!(pane["unwatched"], Value::Null, "{pane}");
}

#[test]
fn the_stop_hook_holds_nobody_else_and_nothing_with_nothing_to_wait_for() {
    let (c, rows) = live("not-held", 1);
    let gh = c.dir.join(GH);
    // Another chat in the same folder, a worker's, and a sub-agent.
    for session in ["another-chat", "worker-0001"] {
        assert_eq!(c.stop_by(&c.input(session, false), &gh, None), Value::Null);
    }
    let mut worker = c.input("worker-0001", false);
    worker["cwd"] = json!(c.worktree("0001").to_string_lossy());
    assert_eq!(c.stop_by(&worker, &gh, None), Value::Null);
    let mut sub_agent = c.input(MAIN, false);
    sub_agent["agent_id"] = json!("a1");
    assert_eq!(c.stop_by(&sub_agent, &gh, None), Value::Null);

    // Merged on the host, with nothing here that knows it yet.
    let merged = on_github::merged(rows[0].clone(), "2099-01-01T00:00:00Z", "1");
    on_github::has(&c.dir, &[merged]);
    assert_eq!(c.stop(false), Value::Null);
    on_github::has(&c.dir, &rows);

    // The host doesn't answer: what was last known counts.
    take(&c.dir, "github.json");
    assert_eq!(c.stop(false)["decision"], "block");
    on_github::has(&c.dir, &rows);

    // Every open run paused by the user, and one resumed.
    c.acked(&["journal", "pause", "0001"]);
    assert_eq!(c.stop(false), Value::Null);
    c.acked(&["journal", "resume", "0001"]);
    assert_eq!(c.stop(false)["decision"], "block");

    // Its own check fails: said once, and the turn ends.
    let journal = c.dir.join(".git/shuyi-crew/journal.jsonl");
    let kept = text(&journal);
    write(&c.dir, ".git/shuyi-crew/journal.jsonl", "not a journal\n");
    let failed = c.stop(false);
    assert_eq!(failed["decision"], Value::Null, "{failed}");
    assert!(failed["systemMessage"].is_string(), "{failed}");
    assert_eq!(c.stop(false), Value::Null);
    fs::write(&journal, kept).unwrap_or_else(|e| panic!("{e}"));

    // No `shuyi-crew.ron`.
    let config = text(&c.dir.join("shuyi-crew.ron"));
    take(&c.dir, "shuyi-crew.ron");
    assert_eq!(c.stop(false), Value::Null);
    write(&c.dir, "shuyi-crew.ron", &config);
    assert_eq!(c.stop(false)["decision"], "block");

    // The course over.
    c.acked(&["course", "--end"]);
    assert_eq!(c.stop(false), Value::Null);
}

/// Where live watching can't work, the watcher is wanted, not the stream.
#[test]
fn a_watcher_that_only_polls_holds_no_turn_and_status_says_why() {
    let (c, _) = live("only-polls", 1);
    write(&c.dir, "signed-out", "");
    let mut watcher = c.watch("600");
    c.until_heard(&mut watcher, "polled", &json!("signed-out"));
    assert_eq!(c.stop(false), Value::Null);
    let said = c.ok(&["status", "--pane"]);
    let line = "(checked every 15 seconds: `gh` isn't signed in)";
    assert!(said.contains(line), "{said}");
    assert!(!said.contains("Run in the background"), "{said}");
}

/// A watcher wakes the chat that started it: once another conducts, it is
/// none to that one.
#[test]
fn a_watcher_of_another_chat_counts_as_none() {
    let (c, _) = live("other-chat", 1);
    let mut watcher = c.watch("600");
    c.until_heard(&mut watcher, "live", &Value::Null);
    assert_eq!(c.stop(false), Value::Null);
    write(&c.dir, ".git/shuyi-crew/conductor-session", "new-chat\n");
    let held = c.stop_by(&c.input("new-chat", false), &c.dir.join(GH), None);
    assert_eq!(held["decision"], "block", "{held}");
    let reason = held["reason"].as_str().unwrap_or_default();
    assert!(
        reason.contains("the watcher that runs is another chat's"),
        "{reason}"
    );
}

/// Ticket 0258. The course is told that nothing watches it, and its turn is
/// held for the call that starts the watcher, never for a background command.
#[test]
fn a_course_of_chats_is_held_for_a_call_in_the_foreground() {
    let (c, _) = live("of-chats", 1);
    c.ok(&["journal", "start", "0001", "--session", "local_worker"]);
    let said = c.ok(&["status"]);
    let line = "Not watched live: #7 (no watcher runs). Run: \
                `shuyi-crew watch --now --prose`";
    assert!(said.contains(line), "{said}");
    let held = c.stop(false);
    assert_eq!(held["decision"], "block", "{held}");
    let reason = held["reason"].as_str().unwrap_or_default();
    assert!(reason.contains("#7"), "{reason}");
    assert!(!reason.contains("background"), "{reason}");
    let command = command_in(reason);
    assert_eq!(command, ["watch", "--now", "--prose"], "{reason}");
    let args: Vec<&str> = command.iter().map(String::as_str).collect();
    c.ok(&args);
    assert_eq!(c.stop(true), Value::Null);
    assert_eq!(c.stop(false), Value::Null);
    let beside = c.beside(7);
    // Its session is nobody's: the course it names says whose it is.
    assert_eq!(c.record()["session"], Value::Null);
    let process = beside.to_string();
    kill(&process);
    until("it is gone", || c.stop(false)["decision"] == "block");
}

/// Ends the process `id`, at once.
fn kill(id: &str) {
    let mut command = if cfg!(windows) {
        let mut command = Command::new("taskkill");
        command.args(["/F", "/PID", id]);
        command
    } else {
        let mut command = Command::new("kill");
        command.args(["-9", id]);
        command
    };
    let out = command.output().unwrap_or_else(|e| panic!("{e}"));
    assert!(out.status.success(), "{out:?}");
}

impl Course {
    /// Waits until the watcher beside the course hears `number` live: its
    /// process.
    fn beside(&self, number: u32) -> u64 {
        let url = format!("/{number}");
        until("the watcher beside the course hears it", || {
            let record = self.record();
            let prs = record["prs"].as_array().cloned().unwrap_or_default();
            let its = |pr: &Value| {
                pr["pr"].as_str().is_some_and(|p| p.ends_with(&url)) && pr["heard"] == "live"
            };
            record["course"].is_string() && prs.iter().any(its)
        });
        self.record()["process"].as_u64().unwrap_or_default()
    }

    /// Sets the course to `items`, whose workers are chats.
    fn of_chats(&self, items: &str) -> String {
        self.acked(&[
            "course",
            items,
            "--harness",
            "claude-code",
            "--chats",
            "--prose",
        ])
    }

    /// Waits until the watcher beside the course ended by itself, for `why`.
    fn beside_ended(&self, why: &str) {
        let began = Instant::now();
        until("it ended", || {
            let ended = fs::read_to_string(self.dir.join(".git/shuyi-crew/watcher.ended"));
            ended.is_ok_and(|said| said.trim() == why)
        });
        assert!(began.elapsed() < Duration::from_secs(60), "{why}");
        // It counted as none before it was gone.
        assert_eq!(self.record()["looked"], 0, "{why}");
    }
}

/// Nobody calls anything, and no chat of the item's waits for its merge.
#[test]
fn a_course_of_chats_hears_a_merge_by_itself() {
    let (c, _) = live("chats-merge", 1);
    c.of_chats("0001");
    let process = c.beside(7);
    // Past a merge heard at a timed pass.
    std::thread::sleep(Duration::from_secs(2));
    on_github::has(&c.dir, &[c.merged("0001", 7, true).0]);
    c.event(7);
    // Heard live, or never: its next timed pass is ten minutes away.
    let merged = Instant::now();
    let journal = c.dir.join(".git/shuyi-crew/journal.jsonl");
    until("the merge is journaled", || {
        text(&journal).contains("\"landed\"")
    });
    println!("journaled in {:?}", merged.elapsed());
    until("its claims are let go", || c.held("0001") == 0);
    let told = c.ok(&["watch", "--now", "--prose"]);
    assert!(told.contains("0001 landed: pull request"), "{told}");
    c.let_go("0001");
    // With no run and no pull request left, it ends.
    c.beside_ended("nothing is open");
    assert_eq!(c.record()["process"], process, "another one was started");
}

#[test]
fn a_course_of_chats_hears_a_merge_with_no_item_by_itself() {
    let (c, _) = no_item("chats-no-item");
    c.of_chats("0001");
    c.ok(&["pr", "--add", "20"]);
    c.beside(20);
    on_github::has(&c.dir, &[c.merged(OTHER, 20, true).0]);
    c.event(20);
    // Heard live, or never: its next timed pass is ten minutes away.
    let merged = Instant::now();
    let journal = c.dir.join(".git/shuyi-crew/journal.jsonl");
    until("the merge is journaled", || {
        text(&journal).contains("pull-request-dropped")
    });
    println!("journaled in {:?}", merged.elapsed());
    let told = c.ok(&["watch", "--now", "--prose"]);
    assert!(told.contains("#20 change 20 merged."), "{told}");
}

#[test]
fn two_looks_at_once_leave_one_watcher_and_a_killed_one_is_started_again() {
    let (c, _) = live("chats-one", 1);
    c.ok(&["journal", "start", "0001", "--session", "local_worker"]);
    let look = || c.at_work(&c.dir, &["watch", "--now", "--prose"]);
    let (one, two) = (look(), look());
    one.ended();
    two.ended();
    c.beside(7);
    // The other left, or was taken over from: one goes on.
    std::thread::sleep(Duration::from_secs(3));
    let first = c.beside(7);
    c.ok(&["watch", "--now", "--prose"]);
    assert_eq!(c.beside(7), first, "a live one was replaced");
    assert!(!c.ok(&["status"]).contains("Not watched"));
    kill(&first.to_string());
    let said = c.ok(&["status"]);
    assert!(
        said.contains("Not watched live: #7 (no watcher runs)"),
        "{said}"
    );
    let said = c.ok(&["watch", "--now", "--prose"]);
    assert!(!said.contains("Not watched"), "{said}");
    until("another hears it", || c.beside(7) != first);
    assert!(!c.ok(&["status"]).contains("Not watched"));
}

#[test]
fn the_watcher_beside_a_course_ends_with_it() {
    let (c, _) = live("chats-over", 1);
    c.of_chats("0001");
    let first = c.beside(7);
    // Another course of chats has a watcher of its own.
    c.of_chats("0001");
    until("the next course's", || c.beside(7) != first);
    // What the first one said as it ended, for the same reason.
    take(&c.dir, ".git/shuyi-crew/watcher.ended");
    c.acked(&["course", "--end"]);
    c.beside_ended("its course is over");
}

/// It says why, counts as none from then on, and the next look starts
/// another.
#[test]
fn a_watcher_beside_a_course_that_fails_says_so_and_another_starts() {
    let (c, _) = live("chats-fails", 1);
    c.of_chats("0001");
    c.beside(7);
    let journal = c.dir.join(".git/shuyi-crew/journal.jsonl");
    let kept = text(&journal);
    write(&c.dir, ".git/shuyi-crew/journal.jsonl", "not a journal\n");
    c.event(7);
    let ended = c.dir.join(".git/shuyi-crew/watcher.ended");
    until("it failed", || {
        fs::read_to_string(&ended).is_ok_and(|said| said.starts_with("it failed: "))
    });
    assert_eq!(c.record()["looked"], 0);
    fs::write(&journal, kept).unwrap_or_else(|e| panic!("{e}"));

    c.ok(&["watch", "--now", "--prose"]);
    c.beside(7);
}

/// The first run of a course whose items weren't ready when it was set.
#[test]
fn a_look_that_only_starts_a_run_starts_the_watcher() {
    let c = Course::project("chats-launch", 1, "");
    write(&c.dir, "items.txt", "");
    c.of_chats("0001");
    assert!(!c.started("0001"));
    assert_eq!(c.record(), Value::Null, "nothing is to be watched yet");
    write(&c.dir, "items.txt", "0001\n");
    c.ok(&["watch", "--now", "--prose"]);
    assert!(c.started("0001"));
    until("the watcher runs", || c.record()["course"].is_string());
}

/// `pr <item> --wait` listens itself once no watcher does.
#[test]
fn a_chat_waits_on_when_the_watcher_is_killed() {
    let c = Course::new("chats-wait", 1, "1", &hears());
    c.ok(&["journal", "sessions", "--handle", "0001=local_a"]);
    c.work("0001");
    c.hand_back("0001");
    c.ok(&["watch", "--now", "--prose"]);
    until("it is heard", || c.record()["prs"][0]["heard"] == "live");
    let process = c.record()["process"].to_string();
    until("its listener is at work", || c.listeners("0001") == 1);
    let mut waiting = c.at_work(&c.dir, &["pr", "0001", "--wait"]);
    std::thread::sleep(Duration::from_secs(3));
    assert_eq!(c.listeners("0001"), 1, "{}", waiting.said());
    kill(&process);
    c.until_listeners("0001", 2, from_mut(&mut waiting));
    c.merge("0001");
    let (out, err) = waiting.ended();
    assert_eq!(out.trim(), "merged", "{err}");
}

/// Codex's hook has other reasons to go on: this one comes after them, as
/// often as on Claude Code.
#[test]
fn codex_is_held_for_it_beside_its_other_reasons() {
    let (c, _) = live("on-codex", 1);
    let gh = c.dir.join(GH);
    let mut held = Vec::new();
    let last = loop {
        let input = c.input(MAIN, !held.is_empty());
        let said = c.stop_on("codex", &input, &gh, None);
        let Some(reason) = said["reason"].as_str() else {
            break said;
        };
        held.push(reason.to_owned());
        assert!(held.len() < 20, "never let go: {held:?}");
    };
    let ours = |r: &String| r.contains("nothing would wake you for them: #7");
    let first = held.iter().position(ours).unwrap_or(held.len());
    assert_eq!(held[first..].iter().filter(|r| ours(r)).count(), 3);
    assert_eq!(held.len(), first + 3, "{held:?}");
    let line = last["systemMessage"].as_str().unwrap_or_default();
    assert_eq!(line, "This pull request isn't watched: #7.", "{last}");
}

// ---- What the watcher does between two looks (ticket 0291) -----------------

/// What git's merge driver runs here: while `hold` is there it writes to
/// `beats` until `go` is, ten minutes at most, which `gave-up` tells of.
const SLOW: &str = "if [ -e hold ]; then n=0; while [ ! -e go ] && [ $n -lt 6000 ]; do \
                    echo x >> beats; sleep 0.1; n=$((n+1)); done; \
                    [ -e go ] || : > gave-up; fi; exit 1";

/// What a held [`Course::slow_footprints`] is waited for with.
const FP_SH: &str = "[ -e hold ] && echo x >> held\nn=0\n\
                     while [ -e hold ] && [ $n -lt 6000 ]; do\n\
                     n=$((n+1))\nsleep 0.1\ndone\ncat \"fp/$1.json\"\n";

impl Course {
    /// Of three items, each pushed and its pull request open, #7 to #9: the
    /// last two work on one file, and a merge of the two is held open until
    /// it is let go.
    fn held_pass(name: &str) -> (Self, Vec<Value>) {
        let c = Self::new(name, 3, "3", "");
        let git_dir = c.dir.join(".git").to_string_lossy().replace('\\', "/");
        let driver = format!("cd '{git_dir}'; {SLOW}");
        git(&c.dir, &["config", "merge.slow.driver", &driver]);
        write(&c.dir, ".git/info/attributes", "both.txt merge=slow\n");
        write(&c.dir, ".git/hold", "");
        let rows: Vec<Value> = (7..)
            .zip(["0001", "0002", "0003"])
            .map(|(number, item)| {
                if item != "0001" {
                    write(&c.worktree(item), "both.txt", item);
                }
                c.push(item);
                c.open(item, number, NONE)
            })
            .collect();
        on_github::has(&c.dir, &rows);
        (c, rows)
    }

    /// Whether a pass merges, held open.
    fn merges(&self) -> bool {
        self.count(".git/beats") > 0
    }

    /// The pass was held all the while, and nothing of it is left at work.
    fn left_nothing(&self) {
        assert!(!self.dir.join(".git/gave-up").exists(), "the merge ended");
        let beats = self.count(".git/beats");
        std::thread::sleep(Duration::from_secs(2));
        assert_eq!(self.count(".git/beats"), beats, "a merge is still at work");
    }

    /// Has each footprint wait while `hold` is there.
    fn slow_footprints(&self) {
        let ron = text(&self.dir.join("shuyi-crew.ron"));
        let fast = format!("{:?}", print_file("fp/{id}.json"));
        let slow = format!("{:?}", "git -c alias.fp=\"!sh fp.sh\" fp {id}");
        assert!(ron.contains(&fast), "{ron}");
        write(&self.dir, "shuyi-crew.ron", &ron.replace(&fast, &slow));
        write(&self.dir, "fp.sh", FP_SH);
    }

    /// Changes what the watcher says of itself.
    fn rewrite(&self, change: impl Fn(&mut Value)) {
        let mut record = self.record();
        change(&mut record);
        write(
            &self.dir,
            ".git/shuyi-crew/watcher.json",
            &record.to_string(),
        );
    }
}

#[test]
fn a_merge_ends_the_wait_while_the_pass_is_held() {
    let (c, rows) = Course::held_pass("held-pass");
    let mut watcher = c.watch_with("600", &c.last(), &["--prose"]);
    watcher.until("its pass merges", || c.merges());
    c.until_heard(&mut watcher, "live", &Value::Null);
    let merged = c.merged("0001", 7, true).0;
    on_github::has(&c.dir, &[&[merged], &rows[1..]].concat());
    c.event(7);
    let (out, err) = watcher.ended();
    assert!(out.contains("0001"), "{out}{err}");
    assert_eq!(c.landings("0001").len(), 1, "{err}");
    assert_eq!(c.of_kind("conflict"), Vec::<Value>::new());
    c.left_nothing();
}

/// It goes on, and what its pass found is journaled once that is over.
#[test]
fn the_watcher_beside_a_course_hears_a_merge_while_its_pass_is_held() {
    let (c, rows) = Course::held_pass("chats-held-pass");
    c.of_chats("0001-0003");
    until("its pass merges", || c.merges());
    let process = c.beside(8);
    c.beside(7);
    let merged = c.merged("0001", 7, true).0;
    on_github::has(&c.dir, &[&[merged], &rows[1..]].concat());
    c.event(7);
    let journal = c.dir.join(".git/shuyi-crew/journal.jsonl");
    until("the merge is journaled", || {
        text(&journal).contains("\"landed\"")
    });
    assert!(!c.dir.join(".git/gave-up").exists(), "the merge ended");
    assert_eq!(c.record()["process"], process, "another one was started");
    write(&c.dir, ".git/go", "");
}

#[test]
fn a_second_watcher_takes_over_from_one_whose_pass_is_held() {
    let (c, _) = Course::held_pass("held-take-over");
    let mut first = c.watch("600");
    first.until("its pass merges", || c.merges());
    // The second one's own pass isn't held.
    fs::remove_file(c.dir.join(".git/hold")).unwrap_or_else(|e| panic!("{e}"));
    let mut second = c.watch("600");
    let (out, err) = first.ended();
    assert!(out.contains("took over"), "{out}{err}");
    c.left_nothing();
    let process = second.child.id();
    second.until("its record", || c.record()["process"] == process);
}

/// A step that asks the project for long is no stopped watcher, until the
/// one call it is in is past its own deadline.
#[test]
fn a_long_step_holds_no_turn_until_its_call_is_past_its_time() {
    let c = Course::new("long-step", 3, "2", "");
    let mut rows: Vec<Value> = (7..)
        .zip(["0001", "0002"])
        .map(|(number, item)| {
            c.push(item);
            c.open(item, number, NONE)
        })
        .collect();
    on_github::has(&c.dir, &rows);
    c.slow_footprints();
    let mut watcher = c.watch("600");
    c.until_heard(&mut watcher, "live", &Value::Null);
    write(&c.dir, "hold", "");
    rows[0] = c.merged("0001", 7, true).0;
    on_github::has(&c.dir, &rows);
    c.event(7);
    watcher.until("its step asks for a footprint", || {
        let what = c.record()["at"]["what"].to_string();
        what.contains("commands.footprint") && c.count("held") > 0
    });

    // It looked long ago, and writes nothing while it waits.
    c.rewrite(|record| record["looked"] = json!(1));
    assert_eq!(c.stop(false), Value::Null, "{}", watcher.said());
    let pane = || c.ok(&["status", "--pane"]);
    assert!(!pane().contains("Not watched"), "{}", pane());
    c.rewrite(|record| record["at"]["until"] = json!(2));
    let held = c.stop(false);
    assert_eq!(held["decision"], "block", "{held}");
    assert!(held["reason"].to_string().contains("#8"), "{held}");
    assert!(pane().contains("stopped looking"), "{}", pane());
    fs::remove_file(c.dir.join("hold")).unwrap_or_else(|e| panic!("{e}"));
    watcher.ended();
}
