use serde_json::{Value, json};
#[cfg(windows)]
use shuyi_crew::process;

use super::*;

const ITEM: &str = "0001";
const BRANCH: &str = "t0001-x";
const TREE: &str = "/r/.worktrees/0001";

/// A journal: each event's time, its branch (`""` for the conductor's own)
/// and its fields, `E1` the first.
fn journal(rows: &[(u64, &str, Value)]) -> Vec<Event> {
    rows.iter()
        .enumerate()
        .map(|(n, (at, branch, kind))| {
            let mut event = json!({"v": 1, "id": format!("E{}", n + 1), "at": at,
                "branch": if branch.is_empty() { "main" } else { branch }, "head": null});
            let fields = event.as_object_mut().unwrap_or_else(|| panic!("no object"));
            fields.extend(kind.as_object().cloned().unwrap_or_default());
            serde_json::from_value(event).unwrap_or_else(|e| panic!("{e}: {kind}"))
        })
        .collect()
}

/// A start a step made at 0 in `tree`, its worker's handle on it.
fn start_in(tree: &str) -> Value {
    json!({"kind": "start", "item": ITEM, "worktree": tree, "session": "a1",
        "harness": "claude-code"})
}

fn finish(outcome: &str) -> Value {
    json!({"kind": "finish", "item": ITEM, "outcome": outcome, "start": "E1"})
}

fn merge_wait() -> Value {
    json!({"kind": "finish", "item": ITEM, "outcome": "ended-unfinished", "start": "E1",
        "waits": "merge"})
}

fn of_the_run(kind: &str) -> Value {
    json!({"kind": kind, "item": ITEM, "start": "E1", "session": "a1"})
}

fn claim() -> Value {
    json!({"kind": "claim", "resources": ["path:a"]})
}

fn said(verdict: &str) -> Value {
    json!({"kind": "pull-requests", "moved": false, "prs": [
        {"item": ITEM, "branch": BRANCH, "verdict": verdict, "line": "x"}]})
}

/// Whether the one run of `events` goes at `now`, and if so whether only
/// with no change in its worktree.
fn goes(events: &[Event], now: u64) -> Option<bool> {
    goes_with(events, now, &[], &BTreeSet::new())
}

fn goes_with(events: &[Event], now: u64, read: &[PrLine], busy: &BTreeSet<String>) -> Option<bool> {
    let runs = {
        let read = Read {
            prs: read.to_vec(),
            after: events.len(),
        };
        may_go(events, &verdicts(events, &read), busy, now, |_| true)
    };
    assert!(runs.len() <= 1, "{runs:?}");
    runs.first().map(|r| r.if_clean)
}

/// A start and then `rows`, on its branch.
fn run(rows: &[(u64, Value)]) -> Vec<Event> {
    let mut all = vec![(0, BRANCH, start_in(TREE))];
    all.extend(rows.iter().map(|(at, kind)| (*at, BRANCH, kind.clone())));
    journal(&all)
}

const AT_ONCE: Option<bool> = Some(true);
const QUIETLY: Option<bool> = Some(false);

#[test]
fn a_wait_for_a_ready_pull_request_frees_at_once_and_any_other_wait_after_six_hours() {
    for (verdict, soon) in [
        (Some(READY), AT_ONCE),
        (Some(crate::ready::WAITING), None),
        (Some(crate::ready::FIX), None),
        (None, None),
    ] {
        let mut rows = vec![(100, merge_wait())];
        rows.extend(verdict.map(|v| (100, said(v))));
        // The verdicts are the watcher's, written on the conductor's branch.
        let mut events = run(&rows);
        for e in events.iter_mut().skip(2) {
            e.branch = Some("main".to_owned());
        }
        assert_eq!(goes(&events, 101), soon, "{verdict:?}");
        assert_eq!(goes(&events, 99 + QUIET), soon, "{verdict:?}");
        assert_eq!(goes(&events, 100 + QUIET), QUIETLY, "{verdict:?}");
    }
}

#[test]
fn the_verdict_the_step_read_stands_before_the_journals() {
    let events = journal(&[
        (0, BRANCH, start_in(TREE)),
        (100, BRANCH, merge_wait()),
        (100, "", said(READY)),
    ]);
    let line = |verdict: &str, unread: bool| PrLine {
        item: ITEM.to_owned(),
        branch: BRANCH.to_owned(),
        pr: None,
        verdict: verdict.to_owned(),
        line: String::new(),
        settling: false,
        again: false,
        unread,
        head: None,
        told: None,
    };
    let with = |line: PrLine| goes_with(&events, 101, &[line], &BTreeSet::new());
    assert_eq!(with(line(READY, false)), AT_ONCE);
    assert_eq!(with(line(crate::ready::FIX, false)), None);
    // One that couldn't be read is no verdict.
    assert_eq!(with(line(READY, true)), None);
    // The watcher's since is newer.
    let waits = journal(&[
        (0, BRANCH, start_in(TREE)),
        (100, BRANCH, merge_wait()),
        (100, "", said(crate::ready::WAITING)),
    ]);
    for (after, want) in [(2, "waiting"), (3, READY)] {
        let prs = vec![line(READY, false)];
        assert_eq!(verdicts(&waits, &Read { prs, after })[BRANCH], want);
    }
}

#[test]
fn an_abandoned_run_frees_at_once_and_one_left_after_six_hours() {
    assert_eq!(goes(&run(&[(100, finish("abandoned"))]), 100), AT_ONCE);
    for outcome in ["capped:context", "errored:api", "ended-unfinished"] {
        let events = run(&[(100, finish(outcome))]);
        assert_eq!(goes(&events, 99 + QUIET), None, "{outcome}");
        assert_eq!(goes(&events, 100 + QUIET), QUIETLY, "{outcome}");
    }
    // A clock set back is no time that passed.
    assert_eq!(goes(&run(&[(100, finish("capped:context"))]), 0), None);
}

#[test]
fn a_sign_after_the_end_starts_the_six_hours_again_or_says_it_is_at_work() {
    for (first, second) in [
        (finish("abandoned"), claim()),
        (finish("abandoned"), of_the_run("session")),
        (finish("capped:context"), finish("errored:api")),
    ] {
        let events = run(&[(100, first), (500, second)]);
        assert_eq!(goes(&events, 499 + QUIET), None, "{events:?}");
        assert_eq!(goes(&events, 500 + QUIET), QUIETLY, "{events:?}");
    }
    // An open run with a handle, a question or a claim since is at work.
    for sign in [of_the_run("session"), of_the_run("ask"), claim()] {
        let mut events = run(&[(100, merge_wait()), (500, sign)]);
        events.extend(journal(&[(600, "", said(READY))]));
        assert_eq!(goes(&events, 700), None, "{events:?}");
        assert_eq!(goes(&events, 600 + 10 * QUIET), None, "{events:?}");
    }
    // What the watcher hears of its pull request is none.
    let heard = json!({"kind": "pull-request-changed", "item": ITEM, "start": "E1", "pr": "u",
        "commit": "a1", "change": "checks-finished", "what": "x"});
    let events = journal(&[
        (0, BRANCH, start_in(TREE)),
        (100, BRANCH, merge_wait()),
        (100, "", said(READY)),
        (500, BRANCH, heard),
    ]);
    assert_eq!(goes(&events, 501), AT_ONCE);
    // Another event of its branch is a sign, its session still ended.
    let ack = json!({"kind": "compacted", "worker": BRANCH});
    let events = journal(&[
        (0, BRANCH, start_in(TREE)),
        (100, BRANCH, merge_wait()),
        (100, "", said(READY)),
        (500, BRANCH, ack),
    ]);
    assert_eq!(goes(&events, 501), None);
    assert_eq!(goes(&events, 500 + QUIET), QUIETLY);
}

#[test]
fn an_open_run_with_no_end_a_landed_one_and_a_busy_one_stay() {
    let late = 100 * QUIET;
    assert_eq!(goes(&run(&[]), late), None);
    assert_eq!(goes(&run(&[(100, claim())]), late), None);
    assert_eq!(goes(&run(&[(100, finish("landed"))]), late), None);
    let events = run(&[(100, finish("capped:context"))]);
    let busy = BTreeSet::from(["E1".to_owned()]);
    assert_eq!(goes_with(&events, late, &[], &busy), None);
    assert_eq!(goes(&events, late), QUIETLY);
}

#[test]
fn a_persons_folder_the_apps_and_one_a_chat_sits_in_stay() {
    let late = 100 * QUIET;
    // No step made it: the main checkout of a run started by hand, say.
    let mut by_hand = start_in("/r");
    if let Some(start) = by_hand.as_object_mut() {
        start.remove("harness");
    }
    let events = journal(&[
        (0, BRANCH, by_hand.clone()),
        (1, BRANCH, finish("abandoned")),
    ]);
    assert_eq!(goes(&events, late), None);
    // A person took the folder a step made.
    by_hand["worktree"] = json!(TREE);
    let events = journal(&[
        (0, BRANCH, start_in(TREE)),
        (1, BRANCH, finish("abandoned")),
        (2, "other", by_hand),
    ]);
    assert_eq!(goes(&events, late), None);

    let adopted = json!({"kind": "adopted", "start": "E1", "worktree": TREE});
    let events = run(&[(1, adopted), (2, finish("abandoned"))]);
    assert_eq!(goes(&events, late), None);

    // `next`'s: the chat's last of its course, until it is over.
    let mut taken = start_in(TREE);
    taken["session"] = json!("local_1");
    let course = json!({"kind": "course", "goal": ITEM, "items": [ITEM], "fill": false,
        "chats": true});
    let mut rows = vec![
        (0, BRANCH, taken),
        (1, "", course),
        (2, BRANCH, finish("abandoned")),
    ];
    assert_eq!(goes(&journal(&rows), late), None);
    rows.push((3, "", json!({"kind": "course-ended"})));
    assert_eq!(goes(&journal(&rows), late), QUIETLY);
}

#[test]
fn a_run_that_was_taken_over_or_shares_its_folder_stays() {
    let late = 100 * QUIET;
    let other = |tree: &str| {
        let mut start = start_in(tree);
        start["item"] = json!("0002");
        start
    };
    // Its branch's next run, in another folder.
    let events = journal(&[
        (0, BRANCH, start_in(TREE)),
        (1, BRANCH, finish("capped:context")),
        (2, BRANCH, start_in("/r/.worktrees/again")),
    ]);
    assert_eq!(goes(&events, late), None);
    // Another open run in the same folder, its path written otherwise.
    let events = journal(&[
        (0, BRANCH, start_in(TREE)),
        (1, "t0002-x", other(&format!("{TREE}/"))),
        (2, BRANCH, finish("abandoned")),
    ]);
    assert_eq!(goes(&events, late), None);
}

#[test]
fn a_worktree_without_a_build_folder_is_passed_over() {
    let events = run(&[(1, finish("abandoned"))]);
    let none = may_go(&events, &BTreeMap::new(), &BTreeSet::new(), 2, |_| false);
    assert_eq!(none, []);
}

#[test]
fn what_was_freed_is_one_line() {
    let freed =
        |runs: u32, bytes| Freed::new((0..runs).map(|n| format!("E{n}")).collect(), bytes).line();
    assert_eq!(
        freed(17, 412 << 30),
        "Freed 412 GiB: the build folders of 17 finished items."
    );
    assert_eq!(
        freed(1, 10 << 30),
        "Freed 10 GiB: the build folders of 1 finished item."
    );
}

// ---- The look at a folder, on the disk ------------------------------------

/// A repository of its own in a temporary folder, `target/` ignored, with the
/// linked worktree `wt`, and a build folder in it.
struct Scratch {
    top: PathBuf,
    root: PathBuf,
    tree: PathBuf,
}

fn write(path: &Path, text: &str) {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).unwrap_or_else(|e| panic!("{e}"));
    }
    fs::write(path, text).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
}

/// A link to the folder `to` at `at`: on Windows a junction, which needs no
/// right of its own.
fn link(to: &Path, at: &Path) {
    #[cfg(windows)]
    {
        let native = |p: &Path| p.to_string_lossy().replace('/', "\\");
        let mut command = process::command("cmd");
        command.args(["/C", "mklink", "/J", &native(at), &native(to)]);
        let out = shuyi_crew::deadline::output(&mut command, 60, "`mklink`");
        let out = out.unwrap_or_else(|e| panic!("{e}"));
        assert!(out.status.success(), "{out:?}");
    }
    #[cfg(not(windows))]
    std::os::unix::fs::symlink(to, at).unwrap_or_else(|e| panic!("{e}"));
}

impl Scratch {
    fn new(name: &str) -> Self {
        let name = format!("shuyi-crew-output-{name}-{}", std::process::id());
        let top = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&top);
        let (root, tree) = (top.join("repo"), top.join("wt"));
        write(&root.join(".gitignore"), "target/\n/linked\n");
        let it = Self { top, root, tree };
        it.git(&["init", "--quiet", "--initial-branch=main"]);
        it.git(&["config", "user.name", "test"]);
        it.git(&["config", "user.email", "test@example.invalid"]);
        it.git(&["config", "commit.gpgsign", "false"]);
        it.git(&["add", "."]);
        it.git(&["commit", "--quiet", "-m", "start"]);
        let at = it.tree.to_string_lossy().into_owned();
        it.git(&["worktree", "add", "--quiet", "-b", "t", &at]);
        write(&it.tree.join("target/a.o"), "built");
        it
    }

    fn git(&self, args: &[&str]) {
        git::text(&self.root, args).unwrap_or_else(|e| panic!("{e}"));
    }

    fn trees(&self) -> Trees {
        Trees::of(&self.root).unwrap_or_else(|e| panic!("{e}"))
    }

    fn store(&self) -> Store {
        Store::open(&self.root).unwrap_or_else(|e| panic!("{e}"))
    }

    /// Why `folder` of the worktree stays.
    fn stays(&self, folder: &str) -> String {
        match self.trees().fit(&self.tree, folder) {
            Ok(path) => panic!("{} may go", path.display()),
            Err(why) => why,
        }
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.top);
    }
}

#[test]
fn only_a_linked_worktree_of_the_clone_that_the_call_isnt_in_is_looked_at() {
    let it = Scratch::new("linked");
    assert_eq!(it.trees().linked(&it.tree), Some(false));
    assert!(it.trees().fit(&it.tree, "target").is_ok());
    // The main checkout, from wherever it is asked.
    assert_eq!(it.trees().linked(&it.root), None);
    let inside = Trees::of(&it.tree).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(inside.linked(&it.root), None);
    assert_eq!(inside.linked(&it.tree), None, "the one the call runs in");
    // A folder in the main checkout that is no worktree, and one that is gone.
    write(&it.root.join("other/target/a.o"), "x");
    assert_eq!(it.trees().linked(&it.root.join("other")), None);
    assert_eq!(it.trees().linked(&it.top.join("gone")), None);
    // A link to the main checkout is the main checkout.
    link(&it.root, &it.top.join("alias"));
    assert_eq!(it.trees().linked(&it.top.join("alias")), None);
    let at = it.tree.to_string_lossy().into_owned();
    it.git(&["worktree", "lock", &at]);
    assert_eq!(it.trees().linked(&it.tree), Some(true));
}

#[test]
fn an_open_run_that_reached_the_folder_by_a_link_keeps_it() {
    let it = Scratch::new("alias");
    let alias = it.top.join("alias");
    link(&it.tree, &alias);
    let abandoned = [
        (0, BRANCH, start_in(&it.tree.to_string_lossy())),
        (1, BRANCH, finish("abandoned")),
    ];
    assert_eq!(goes(&journal(&abandoned), 2), AT_ONCE);
    let mut other = start_in(&alias.to_string_lossy());
    other["item"] = json!("0002");
    let [start, end] = abandoned;
    for events in [
        journal(&[start.clone(), end.clone(), (2, "t0002-x", other.clone())]),
        journal(&[start, (1, "t0002-x", other), end]),
    ] {
        assert_eq!(goes(&events, 100 * QUIET), None, "{events:?}");
    }
}

#[test]
fn a_build_folder_that_is_a_link_or_lies_behind_one_stays() {
    let it = Scratch::new("link");
    let outside = it.top.join("outside");
    write(&outside.join("target/kept.txt"), "kept");
    link(&outside.join("target"), &it.tree.join("linked"));
    assert!(it.stays("linked").contains("is a link"));
    fs::create_dir(it.tree.join("web")).unwrap_or_else(|e| panic!("{e}"));
    link(&outside, &it.tree.join("web/out"));
    assert!(it.stays("web/out/target").contains("is a link"));
    // The move looks itself, too.
    let folders = ["linked".to_owned(), "web/out/target".to_owned()];
    assert_eq!(move_all(&it.store(), &it.tree, "E1", &folders), Ok(false));
    assert!(outside.join("target/kept.txt").is_file());
}

#[test]
fn a_build_folder_git_doesnt_ignore_or_tracks_a_file_in_stays() {
    let it = Scratch::new("tracked");
    write(&it.tree.join("notes/a.txt"), "mine");
    assert!(it.stays("notes").contains("doesn't ignore"));
    assert!(it.stays("gone").contains("gone"));
    // Ignored, and a file in it is tracked all the same.
    write(&it.tree.join("target/deep/golden.txt"), "tracked");
    let add = ["add", "--force", "target/deep/golden.txt"];
    git::text(&it.tree, &add).unwrap_or_else(|e| panic!("{e}"));
    let why = it.stays("target");
    assert!(
        why.contains("tracks a file") || why.contains("doesn't ignore"),
        "{why}"
    );
    // Its name in another case, on a disk that knows none.
    if it.tree.join("TARGET").exists() {
        it.stays("TARGET");
    }
}

#[test]
fn a_build_folder_with_a_worktree_in_it_stays() {
    let it = Scratch::new("nested");
    let nested = it.tree.join("target/nested").to_string_lossy().into_owned();
    it.git(&["worktree", "add", "--quiet", "-b", "nested", &nested]);
    assert!(it.stays("target").contains("has a worktree in it"));
    // One git lists and that is gone says the same: git may know better.
    fs::remove_dir_all(&nested).unwrap_or_else(|e| panic!("{e}"));
    assert!(it.stays("target").contains("has a worktree in it"));
}

/// One git doesn't list, as its repository is another: its work would be gone.
#[test]
fn a_build_folder_with_another_clones_worktree_in_it_stays() {
    let it = Scratch::new("foreign");
    let other = it.top.join("other");
    let clones = |from: &Path, to: &Path| {
        let (from, to) = (from.to_string_lossy(), to.to_string_lossy());
        it.git(&["clone", "--quiet", &from, &to]);
    };
    let adds = |clone: &Path, at: &Path| {
        let add = [
            "worktree",
            "add",
            "--quiet",
            "--detach",
            &at.to_string_lossy(),
        ];
        git::text(clone, &add).unwrap_or_else(|e| panic!("{e}"));
    };
    // A build's own repository, and its worktree: both are the build's.
    let inner = it.tree.join("target/tmp/repo");
    clones(&it.root, &inner);
    adds(&inner, &it.tree.join("target/tmp/wt"));
    assert!(it.trees().fit(&it.tree, "target").is_ok());
    fs::remove_dir_all(&inner).unwrap_or_else(|e| panic!("{e}"));
    assert!(it.trees().fit(&it.tree, "target").is_ok(), "left behind");

    clones(&it.root, &other);
    let nested = it.tree.join("target/deep/nested");
    adds(&other, &nested);
    assert!(it.stays("target").contains("another's worktree"));
    // Its repository is gone, its files are not.
    fs::remove_dir_all(&other).unwrap_or_else(|e| panic!("{e}"));
    assert!(it.stays("target").contains("another's worktree"));
    for text in ["gitdir: ../../../out/.git/worktrees/x", "?"] {
        write(&nested.join(".git"), text);
        assert!(it.stays("target").contains("another's worktree"), "{text}");
    }
}

#[test]
fn a_deletion_follows_no_link_and_counts_the_bytes_it_freed() {
    let it = Scratch::new("delete");
    let store = it.store();
    let outside = it.top.join("outside");
    write(&outside.join("kept.txt"), "kept");
    write(&it.tree.join("target/deep/er/b.o"), "12345");
    link(&outside, &it.tree.join("target/deep/link"));
    let marked = it.tree.join("target/marked.o");
    write(&marked, "123");
    let mut mark = fs::metadata(&marked)
        .unwrap_or_else(|e| panic!("{e}"))
        .permissions();
    mark.set_readonly(true);
    fs::set_permissions(&marked, mark).unwrap_or_else(|e| panic!("{e}"));

    let folders = ["target".to_owned()];
    assert_eq!(move_all(&store, &it.tree, "E7", &folders), Ok(true));
    assert!(!it.tree.join("target").exists());
    // Beside it in the store, nothing is its to delete.
    write(&store.dir().join("beside.txt"), "x");
    delete_all(&store).unwrap_or_else(|e| panic!("{e}"));
    let left = fs::read_dir(store.dir().join(REMOVING)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(left.count(), 0);
    assert!(outside.join("kept.txt").is_file());
    assert!(store.dir().join("beside.txt").is_file());
    let noted = fs::read_to_string(store.dir().join(FREED)).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(noted, "E7 13\n", "built, 12345 and 123");
}

#[test]
fn a_folder_of_the_store_that_is_a_link_is_never_deleted_from() {
    let it = Scratch::new("store");
    let store = it.store();
    let outside = it.top.join("outside");
    write(&outside.join("kept.txt"), "kept");
    link(&outside, &store.dir().join(REMOVING));
    assert!(delete_all(&store).is_err());
    assert!(move_all(&store, &it.tree, "E1", &["target".to_owned()]).is_err());
    assert!(outside.join("kept.txt").is_file());
    assert!(it.tree.join("target/a.o").is_file());
}

#[test]
fn what_was_freed_is_said_once_from_ten_gibibytes_on_and_with_no_deletion() {
    let it = Scratch::new("said");
    let store = it.store();
    let freed = || freed(&store).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(freed(), None);
    note(&store, "E1", 6 << 30).unwrap_or_else(|e| panic!("{e}"));
    note(&store, "E1", (4 << 30) - 1).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(freed(), None, "a byte short");
    note(&store, "E2", 1).unwrap_or_else(|e| panic!("{e}"));
    let running = take(&store);
    assert!(running.is_some());
    assert_eq!(freed(), None, "one still deletes");
    drop(running);
    let all = Freed::new(["E1".to_owned(), "E2".to_owned()].into(), 10 << 30);
    assert_eq!(freed(), Some(all));
    assert_eq!(freed(), None);
}
