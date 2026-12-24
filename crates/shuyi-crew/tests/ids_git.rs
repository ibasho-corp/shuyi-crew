//! The ids against real git (ticket 0034): [`GitOrigin`] over a local
//! bare repository as `origin` and over a clone with no remote, then
//! `shuyi-crew id new`, `id reserve`, `id check` and `land`'s guard on
//! fixture projects whose `shuyi-crew.ron` has an `ids` section.
//!
//! The fixture's `ids.of` is this test binary itself, run with `--ignored
//! --exact fixture_ids_of` (as `land.rs`'s fixture steps are), so it runs
//! the same on every platform with no shell script: it names
//! `tickets/{open,done}/NNNN-slug.md` a ticket. Its `ids.open` is an
//! `echo` of JSON, which both `sh` and `cmd` run.

use std::fs;
use std::io::Read as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::time::{Duration, SystemTime};

use shuyi_crew::ids::{ByPath, GitOrigin, Ids, Kind, NotCreated, Origin, Says};

const FIXTURE: &str = "SHUYI_CREW_FIXTURE";
/// A file [`fixture_holds_output`] writes as it exits, when set: the time
/// the grace for its output starts.
const ENDED: &str = "SHUYI_CREW_FIXTURE_ENDED";
const TICKETS: &str = "refs/shuyi-crew/ids/ticket/";

/// The fixture's tickets: `tickets/{open,done}/NNNN-slug.md`.
fn of(path: &str) -> Option<(String, u32)> {
    let (dir, file) = path.rsplit_once('/')?;
    if dir != "tickets/open" && dir != "tickets/done" {
        return None;
    }
    let (number, slug) = file.strip_suffix(".md")?.split_once('-')?;
    (number.len() == 4 && !slug.is_empty())
        .then(|| number.parse().ok())
        .flatten()
        .map(|n| ("ticket".to_owned(), n))
}

/// `ids.of` of the fixture project: the paths on standard input, a ticket
/// line for each that is one.
#[test]
#[ignore = "the fixture project's `ids.of`, run by `shuyi-crew`"]
fn fixture_ids_of() {
    if std::env::var_os(FIXTURE).is_none() {
        return;
    }
    let mut input = String::new();
    std::io::stdin()
        .read_to_string(&mut input)
        .unwrap_or_else(|e| panic!("{e}"));
    // libtest has written `test fixture_ids_of ... ` with no newline.
    println!();
    for path in input.lines() {
        if let Some((kind, number)) = of(path) {
            println!("{kind} {number} {path}");
        }
    }
}

/// A command that exits at once while a child it started holds its
/// output open (for longer than `land`'s grace of five seconds): its
/// answer is never whole.
#[test]
#[ignore = "a fixture command, run by `shuyi-crew`"]
fn fixture_holds_output() {
    if std::env::var_os(FIXTURE).is_none() {
        return;
    }
    let exe = std::env::current_exe().unwrap_or_else(|e| panic!("{e}"));
    // Its standard output is inherited: the child holds the pipe. It is
    // never waited for: this fixture's point is to exit before it.
    #[allow(clippy::zombie_processes)]
    let _child = Command::new(exe)
        .args(["--ignored", "--exact", "--test-threads=1", "fixture_sleeps"])
        .spawn()
        .unwrap_or_else(|e| panic!("{e}"));
    if let Some(ended) = std::env::var_os(ENDED) {
        fs::write(ended, "").unwrap_or_else(|e| panic!("{e}"));
    }
}

/// The child of [`fixture_holds_output`].
#[test]
#[ignore = "a fixture command, run by `fixture_holds_output`"]
fn fixture_sleeps() {
    if std::env::var_os(FIXTURE).is_none() {
        return;
    }
    std::thread::sleep(Duration::from_secs(12));
}

/// A check that commits ticket 0009, reserved for no one, on the branch
/// it runs on: after `land`'s guard, before its publication.
#[test]
#[ignore = "a fixture check, run by `shuyi-crew land`"]
fn fixture_commits_a_ticket() {
    if std::env::var_os(FIXTURE).is_none() {
        return;
    }
    let here = std::env::current_dir().unwrap_or_else(|e| panic!("{e}"));
    ticket(&here, "tickets/open/0009-late.md");
    commit(&here, "a check's ticket");
}

/// A check that deletes every reservation, once: while its marker,
/// [`DROP_ONCE`] in the git common dir, is there. As another `id reserve`
/// for the same head would, after taking a ref over, when its re-check
/// finds a conflict.
#[test]
#[ignore = "a fixture check, run by `shuyi-crew land`"]
fn fixture_drops_reservations() {
    if std::env::var_os(FIXTURE).is_none() {
        return;
    }
    let here = std::env::current_dir().unwrap_or_else(|e| panic!("{e}"));
    let marker = Path::new(&git(&here, &["rev-parse", "--git-common-dir"])).join(DROP_ONCE);
    let marker = if marker.is_absolute() {
        marker
    } else {
        here.join(marker)
    };
    if fs::remove_file(&marker).is_err() {
        return;
    }
    if git(&here, &["remote"]).lines().any(|r| r == "origin") {
        let listed = git(&here, &["ls-remote", "origin", &format!("{TICKETS}*")]);
        for name in listed.lines().filter_map(|l| l.split('\t').nth(1)) {
            git(&here, &["push", "--quiet", "origin", &format!(":{name}")]);
        }
    } else {
        let listed = git(&here, &["for-each-ref", "--format=%(refname)", TICKETS]);
        for name in listed.lines() {
            git(&here, &["update-ref", "-d", name]);
        }
    }
}

/// The marker of [`fixture_drops_reservations`].
const DROP_ONCE: &str = "shuyi-crew-test-drop-reservations";

/// A check that arms [`head_mover`]: the next read of `origin` after it,
/// which is `land`'s re-read of the reservations, after its `HEAD` check,
/// moves `HEAD`.
#[test]
#[ignore = "a fixture check, run by `shuyi-crew land`"]
fn fixture_arms_head_move() {
    if std::env::var_os(FIXTURE).is_none() {
        return;
    }
    let here = std::env::current_dir().unwrap_or_else(|e| panic!("{e}"));
    fs::write(common_dir(&here).join(MOVE_ONCE), "").unwrap_or_else(|e| panic!("{e}"));
}

/// The marker of [`fixture_arms_head_move`].
const MOVE_ONCE: &str = "shuyi-crew-test-move-head";

/// The git common dir of the checkout at `dir`, absolute.
fn common_dir(dir: &Path) -> PathBuf {
    let common = PathBuf::from(git(dir, &["rev-parse", "--git-common-dir"]));
    if common.is_absolute() {
        common
    } else {
        dir.join(common)
    }
}

/// Makes `one`'s reads of `origin` (`ls-remote`, `fetch`: `upload-pack`)
/// go through a script that, once [`MOVE_ONCE`] is there, first removes it
/// and commits ticket 0009, reserved for no one, on `one`'s branch: a
/// writer moving `HEAD` while `land` re-reads the reservations, after it
/// compared `HEAD` with the commit its guard checked. `upload-pack`'s
/// standard output is the protocol: the commit says nothing on it.
fn head_mover(root: &Path, one: &Path) {
    let slashed = |p: &Path| p.to_string_lossy().replace('\\', "/");
    let marker = slashed(&common_dir(one).join(MOVE_ONCE));
    let ticket_path = slashed(&one.join("tickets/open/0009-late.md"));
    let one_dir = slashed(one);
    let script = root.join("upload-pack.sh");
    write(
        root,
        "upload-pack.sh",
        &format!(
            "if [ -f '{marker}' ]; then\n  rm -f '{marker}'\n  \
             unset GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE\n  \
             printf -- '---\\n---\\n' > '{ticket_path}'\n  \
             git -C '{one_dir}' add --all >/dev/null 2>&1\n  \
             git -C '{one_dir}' commit --quiet -m late >/dev/null 2>&1\n\
             fi\nexec git upload-pack \"$@\"\n"
        ),
    );
    git(
        one,
        &[
            "config",
            "remote.origin.uploadpack",
            &format!("sh '{}'", slashed(&script)),
        ],
    );
}

fn kinds() -> [Kind; 1] {
    [Kind::new("ticket", 4, 1, Some(3700))]
}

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

/// A test's scratch folder: its own to this test process (another run
/// sharing the target folder never removes it) and to its name within
/// the run, removed when the test ends.
struct Scratch(PathBuf);

impl std::ops::Deref for Scratch {
    type Target = Path;
    fn deref(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        // A child a fixture left running may hold a file there a while
        // (on Windows): what can't be removed now is left.
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn folder(name: &str) -> Scratch {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("ids-git-{}", std::process::id()))
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    Scratch(dir)
}

fn identity(dir: &Path) {
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
    git(dir, &["config", "core.autocrlf", "false"]);
}

fn write(dir: &Path, path: &str, text: &str) {
    let path = dir.join(path);
    fs::create_dir_all(path.parent().unwrap_or(dir)).unwrap_or_else(|e| panic!("{e}"));
    fs::write(&path, text).unwrap_or_else(|e| panic!("{e}"));
}

fn ticket(dir: &Path, path: &str) {
    write(dir, path, "---\n---\n");
}

fn commit(dir: &Path, message: &str) {
    git(dir, &["add", "--all"]);
    git(dir, &["commit", "--quiet", "-m", message]);
}

fn file_url(dir: &Path) -> String {
    format!(
        "file:///{}",
        dir.to_string_lossy()
            .replace('\\', "/")
            .trim_start_matches('/')
    )
}

/// A repository at `dir` on `main` with ticket 0001 and `ron`, if any.
fn seed(dir: &Path, ron: Option<&str>) {
    fs::create_dir_all(dir).unwrap_or_else(|e| panic!("{e}"));
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    identity(dir);
    if let Some(ron) = ron {
        write(dir, "shuyi-crew.ron", ron);
    }
    ticket(dir, "tickets/open/0001-a.md");
    commit(dir, "start");
}

/// A bare `origin` whose `main` is `root/seed`'s, and a clone of it,
/// `root/one`, on the branch `t-x`.
fn with_origin(root: &Path, ron: Option<&str>) -> (PathBuf, PathBuf) {
    let origin = root.join("origin.git");
    let seed_dir = root.join("seed");
    git(
        root,
        &[
            "init",
            "--quiet",
            "--bare",
            "--initial-branch=main",
            &origin.to_string_lossy(),
        ],
    );
    seed(&seed_dir, ron);
    git(
        &seed_dir,
        &["remote", "add", "origin", &origin.to_string_lossy()],
    );
    git(&seed_dir, &["push", "--quiet", "origin", "main"]);
    // Checked out as committed, whatever the user's `core.autocrlf`: a
    // `shuyi-crew.ron` written back with other line ends is a change of
    // it, which `land` holds on a local main (ticket 0031).
    git(
        root,
        &[
            "clone",
            "--quiet",
            "--config",
            "core.autocrlf=false",
            &origin.to_string_lossy(),
            "one",
        ],
    );
    let one = root.join("one");
    identity(&one);
    git(&one, &["switch", "--quiet", "-c", "t-x"]);
    (seed_dir, one)
}

fn git_origin(root: &Path) -> GitOrigin {
    GitOrigin::new(root, "main", Box::new(ByPath(of)), None).unwrap_or_else(|e| panic!("{e}"))
}

// ---- The git origin -------------------------------------------------------

#[test]
fn a_ref_another_run_holds_is_lost_and_deleted_only_with_its_own_commit() {
    let root = folder("race");
    let (_seed, one) = with_origin(&root, None);
    let repo = git_origin(&one);
    let name = kinds()[0].ref_name(5);
    let first = repo
        .create(&name, "o/r:one")
        .unwrap_or_else(|e| panic!("{e:?}"));
    assert_eq!(repo.create(&name, "o/r:two"), Err(NotCreated::Lost));
    assert!(
        repo.delete(&name, "0000000000000000000000000000000000000000")
            .is_err()
    );
    assert_eq!(repo.delete(&name, &first), Ok(()));
    assert_eq!(repo.reserved(TICKETS), Ok(Vec::new()));
}

#[test]
fn a_push_refused_prints_not_reserved_and_exits_clean() {
    let root = folder("refused");
    let (_seed, one) = with_origin(&root, None);
    let repo = git_origin(&one);
    git(&one, &["fetch", "--quiet", "origin"]);
    git(
        &one,
        &["remote", "set-url", "origin", "no-such-origin-0034.git"],
    );
    let kinds = kinds();
    let out =
        Ids::new(&repo, &kinds, Says::default()).next(&kinds[0], 1, false, Ok("o/r:b".to_owned()));
    assert_eq!(out.lines, vec!["0002"], "{out:?}");
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(
        out.warnings.iter().any(|w| w.starts_with("not reserved: ")),
        "{out:?}"
    );
}

#[test]
fn history_counts_merges_odd_names_and_a_shallow_clones_past() {
    let root = folder("history");
    let (seed_dir, _one) = with_origin(&root, None);
    // 0002 is added by a merge commit alone, 0003 has a non-ASCII name;
    // both are then removed from main.
    git(&seed_dir, &["switch", "--quiet", "-c", "side"]);
    ticket(&seed_dir, "side.txt");
    commit(&seed_dir, "side");
    git(&seed_dir, &["switch", "--quiet", "main"]);
    git(
        &seed_dir,
        &["merge", "--quiet", "--no-ff", "--no-commit", "side"],
    );
    ticket(&seed_dir, "tickets/open/0002-in-the-merge.md");
    ticket(&seed_dir, "tickets/open/0003-café.md");
    commit(&seed_dir, "merge");
    git(
        &seed_dir,
        &["rm", "--quiet", "tickets/open/0002-in-the-merge.md"],
    );
    git(&seed_dir, &["rm", "--quiet", "tickets/open/0003-café.md"]);
    git(&seed_dir, &["commit", "--quiet", "-m", "revert"]);
    git(&seed_dir, &["push", "--quiet", "origin", "main"]);

    // A shallow clone sees only the last commit until its history is fetched.
    let url = file_url(&root.join("origin.git"));
    git(
        &root,
        &["clone", "--quiet", "--depth", "1", &url, "shallow"],
    );
    let shallow = root.join("shallow");
    identity(&shallow);
    git(&shallow, &["switch", "--quiet", "-c", "t-x"]);
    let repo = git_origin(&shallow);
    let kinds = kinds();
    let ids = Ids::new(&repo, &kinds, Says::default());
    let history = repo
        .history(&repo.main_rev())
        .unwrap_or_else(|e| panic!("{e}"));
    let found = ids
        .of(&history, &kinds[0])
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(found.keys().copied().collect::<Vec<_>>(), vec![1, 2, 3]);
    let out = ids.next(&kinds[0], 1, true, Ok("o/r:t-x".to_owned()));
    assert_eq!(out.lines, vec!["0004"], "{out:?}");
    let out = ids.reserve(&kinds[0], 2, "o/r:t-x");
    assert!(
        out.errors.iter().any(|e| e.contains("given before")),
        "{out:?}"
    );
}

#[test]
fn a_clone_still_shallow_because_origin_is_shallow_is_an_error() {
    let root = folder("shallow-origin");
    let (seed_dir, _one) = with_origin(&root, None);
    for i in 2..=4 {
        ticket(&seed_dir, &format!("notes/{i}.txt"));
        commit(&seed_dir, &format!("commit {i}"));
    }
    // `origin` itself holds only the last two commits.
    git(
        &root,
        &[
            "clone",
            "--quiet",
            "--bare",
            "--depth",
            "2",
            &file_url(&seed_dir),
            "cut.git",
        ],
    );
    git(
        &root,
        &[
            "clone",
            "--quiet",
            "--depth",
            "1",
            &file_url(&root.join("cut.git")),
            "client",
        ],
    );
    let repo = git_origin(&root.join("client"));
    let Err(err) = repo.history(&repo.main_rev()) else {
        panic!("a history cut short is an error, never a shorter list");
    };
    assert!(err.contains("still shallow"), "{err}");
    let kinds = kinds();
    let out =
        Ids::new(&repo, &kinds, Says::default()).next(&kinds[0], 1, true, Ok("o/r:b".to_owned()));
    assert!(out.lines.is_empty(), "{out:?}");
    assert!(
        out.errors.iter().any(|e| e.contains("still shallow")),
        "{out:?}"
    );
}

#[test]
fn history_walks_every_parent_and_takes_merges_whatever_log_diff_merges_says() {
    let root = folder("full-history");
    let (seed_dir, one) = with_origin(&root, None);
    // `side` leaves before 0002 is added on main; a merge of `side` then
    // drops 0002, so main's files match `side`'s and a simplified walk
    // would follow `side` alone.
    git(&seed_dir, &["switch", "--quiet", "-c", "side"]);
    ticket(&seed_dir, "side.txt");
    commit(&seed_dir, "side");
    git(&seed_dir, &["switch", "--quiet", "main"]);
    ticket(&seed_dir, "tickets/open/0002-dropped-by-a-merge.md");
    commit(&seed_dir, "0002");
    git(
        &seed_dir,
        &["merge", "--quiet", "--no-ff", "--no-commit", "side"],
    );
    git(
        &seed_dir,
        &["rm", "--quiet", "tickets/open/0002-dropped-by-a-merge.md"],
    );
    git(
        &seed_dir,
        &["commit", "--quiet", "-m", "merge side, dropping 0002"],
    );
    // 0003 is added by a merge alone.
    git(&seed_dir, &["switch", "--quiet", "-c", "side2"]);
    ticket(&seed_dir, "side2.txt");
    commit(&seed_dir, "side2");
    git(&seed_dir, &["switch", "--quiet", "main"]);
    git(
        &seed_dir,
        &["merge", "--quiet", "--no-ff", "--no-commit", "side2"],
    );
    ticket(&seed_dir, "tickets/open/0003-in-a-merge.md");
    commit(&seed_dir, "merge side2");
    git(
        &seed_dir,
        &["rm", "--quiet", "tickets/open/0003-in-a-merge.md"],
    );
    git(&seed_dir, &["commit", "--quiet", "-m", "drop 0003"]);
    git(&seed_dir, &["push", "--quiet", "origin", "main"]);

    git(&one, &["config", "log.diffMerges", "off"]);
    let repo = git_origin(&one);
    repo.fetch_main().unwrap_or_else(|e| panic!("{e}"));
    let kinds = kinds();
    let ids = Ids::new(&repo, &kinds, Says::default());
    let history = repo
        .history(&repo.main_rev())
        .unwrap_or_else(|e| panic!("{e}"));
    let found = ids
        .of(&history, &kinds[0])
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(found.keys().copied().collect::<Vec<_>>(), vec![1, 2, 3]);
    let out = ids.next(&kinds[0], 1, true, Ok("o/r:b".to_owned()));
    assert_eq!(out.lines, vec!["0004"], "{out:?}");
}

#[test]
fn a_clone_without_a_remote_reserves_with_local_refs_every_worktree_shares() {
    let root = folder("no-remote");
    let main_dir = root.join("repo");
    seed(&main_dir, None);
    let wt = root.join("repo-t-x");
    git(
        &main_dir,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "t-x",
            &wt.to_string_lossy(),
        ],
    );
    let repo = git_origin(&wt);
    assert!(!repo.remote);
    assert_eq!(repo.main_rev(), "refs/heads/main");
    let owner = repo.checkout_owner().unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(owner, "local/clone:t-x");
    let by_hand = repo.delete_by_hand("refs/shuyi-crew/ids/ticket/0009", "abc");
    assert!(
        by_hand.contains("git update-ref -d refs/shuyi-crew/ids/ticket/0009 abc"),
        "a local ref is deleted locally: {by_hand}"
    );
    let kinds = kinds();
    let ids = Ids::new(&repo, &kinds, Says::default());
    let out = ids.next(&kinds[0], 2, false, Ok(owner.clone()));
    assert_eq!(out.lines, vec!["0002", "0003"], "{out:?}");
    // The main worktree sees them: they are the clone's refs.
    let listed = git(
        &main_dir,
        &["for-each-ref", "--format=%(refname)", "refs/shuyi-crew/"],
    );
    assert_eq!(
        listed.lines().collect::<Vec<_>>(),
        vec![
            "refs/shuyi-crew/ids/ticket/0002",
            "refs/shuyi-crew/ids/ticket/0003"
        ]
    );
    let other = git_origin(&main_dir);
    let ids_there = Ids::new(&other, &kinds, Says::default());
    let out = ids_there.next(&kinds[0], 1, true, Ok("local/clone:main".to_owned()));
    assert_eq!(out.lines, vec!["0004"], "{out:?}");
    // Another branch can't take 0002; its owner may confirm it.
    let out = ids_there.reserve(&kinds[0], 2, "local/clone:other");
    assert!(
        out.errors
            .iter()
            .any(|e| e.contains("reserved for local/clone:t-x")),
        "{out:?}"
    );
    let out = ids.reserve(&kinds[0], 2, &owner);
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(out.lines[0].contains("already reserved"), "{out:?}");
    // 0002 lands on main: the next reserving run prunes its ref.
    ticket(&main_dir, "tickets/open/0002-x.md");
    commit(&main_dir, "0002");
    let out = ids.next(&kinds[0], 1, false, Ok(owner.clone()));
    assert_eq!(out.lines, vec!["0004"], "{out:?}");
    let names: Vec<String> = repo
        .reserved(TICKETS)
        .unwrap_or_else(|e| panic!("{e}"))
        .into_iter()
        .map(|h| h.name)
        .collect();
    assert_eq!(
        names,
        vec![kinds[0].ref_name(3), kinds[0].ref_name(4)],
        "0002 pruned"
    );
}

// ---- The command line -----------------------------------------------------

/// A command printing `text`: `echo`, quoted for `sh`.
fn echo(text: &str) -> String {
    if cfg!(windows) {
        format!("echo {text}")
    } else {
        format!("echo '{text}'")
    }
}

/// The command running this binary's `fixture_ids_of`.
fn ids_of() -> String {
    fixture("ids_of")
}

/// The command running this binary's `fixture_<name>`.
fn fixture(name: &str) -> String {
    let exe = std::env::current_exe().unwrap_or_else(|e| panic!("{e}"));
    format!(
        "\"{}\" --ignored --exact --nocapture --test-threads=1 fixture_{name}",
        exe.display()
    )
}

/// The fixture's `shuyi-crew.ron`: landing `to`, its open changes `open`
/// (JSON) if any, and `ids` unless `ids` is false.
fn ron(to: &str, open: Option<&str>, ids: bool, new_id: Option<&str>) -> String {
    let open = open.map_or_else(String::new, |json| {
        format!("        open: Some({:?}),\n", echo(json))
    });
    let ids = if ids {
        format!(
            "    ids: Some((\n        of: {:?},\n        kinds: [(name: \"ticket\", digits: 4, \
             from: 1, below: Some(3700))],\n{open}    )),\n",
            ids_of()
        )
    } else {
        String::new()
    };
    let new_id = new_id.map_or_else(String::new, |line| {
        format!("        new_id: Some({line:?}),\n")
    });
    format!(
        "(\n    version: 1,\n    commands: (\n        items: \"exit 0\",\n        \
         footprint: \"x {{id}}\",\n        conflicts: \"x {{ids}}\",\n{new_id}        \
         checks: [\"exit 0\"],\n    ),\n    land: (to: {to}),\n{ids})\n"
    )
}

/// `args`, and when they are a state-changing call (`land <item>`), a
/// fresh read id of `dir`'s worker: `charter` run first (ticket 3705).
fn acked(dir: &Path, args: &[&str]) -> Vec<String> {
    let mut all: Vec<String> = args.iter().map(|a| (*a).to_owned()).collect();
    if args.first() == Some(&"land") && args.len() > 1 && !args.contains(&"--break") {
        let out = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
            .arg("charter")
            .current_dir(dir)
            .output()
            .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
        assert!(out.status.success(), "shuyi-crew charter: {out:?}");
        let text = String::from_utf8_lossy(&out.stdout);
        let read = text
            .lines()
            .find_map(|l| l.strip_prefix("read     "))
            .and_then(|l| l.split_whitespace().next())
            .unwrap_or_else(|| panic!("no read id: {text}"));
        all.extend(["--ack".to_owned(), read.to_owned()]);
    }
    all
}

fn crew(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(acked(dir, args))
        .current_dir(dir)
        .env(FIXTURE, "1")
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

/// Runs `shuyi-crew args` in `dir` until it exits, its output in files:
/// its exit code and standard error.
fn exits(dir: &Path, args: &[&str]) -> (Option<i32>, String) {
    let (code, err, _) = exits_at(dir, args, None);
    (code, err)
}

/// [`exits`], [`ENDED`] set to `ended` when given; also when it exited.
fn exits_at(dir: &Path, args: &[&str], ended: Option<&Path>) -> (Option<i32>, String, SystemTime) {
    let err_path = dir.with_extension(format!("{}.stderr", args.join("-")));
    let err_file = fs::File::create(&err_path).unwrap_or_else(|e| panic!("{e}"));
    let mut command = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"));
    command
        .args(acked(dir, args))
        .current_dir(dir)
        .env(FIXTURE, "1")
        .stdout(std::process::Stdio::null())
        .stderr(err_file);
    if let Some(ended) = ended {
        command.env(ENDED, ended);
    }
    let status = command
        .status()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    let exited = SystemTime::now();
    let err = fs::read_to_string(&err_path)
        .unwrap_or_else(|e| panic!("{e}"))
        .replace("\r\n", "\n");
    (status.code(), err, exited)
}

fn stdout(out: &Output) -> String {
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n")
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = crew(dir, args);
    assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
    stdout(&out)
}

/// Ticket 0211: where the host runs the checks and `land` names none of its
/// own, the guard of reserved ids still runs, and refuses before the push.
#[test]
fn an_item_landing_side_by_side_with_an_unreserved_id_isnt_pushed() {
    let root = folder("side-by-side");
    let to = "PullRequest, host_checks: true";
    let (_seed, one) = with_origin(&root, Some(&ron(to, None, true, None)));
    ticket(&one, "tickets/open/0007-y.md");
    commit(&one, "a ticket");
    let out = crew(&one, &["land", "t-x"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("landing t-x failed at ids"), "{err}");
    assert!(err.contains("ticket 0007"), "{err}");
    let branch = ["ls-remote", "origin", "refs/heads/t-x"];
    assert_eq!(git(&one, &branch), "");
    ok(&one, &["id", "reserve", "ticket", "0007"]);
    assert!(ok(&one, &["land", "t-x"]).starts_with("pushed t-x"));
    assert_ne!(git(&one, &branch), "");
}

#[test]
fn id_new_reserve_check_and_land_by_pull_request_against_a_bare_origin() {
    let root = folder("cli-origin");
    // An open change from another head holds 0003.
    let open = r#"[{"head": "someone/project:theirs", "paths": ["tickets/open/0003-theirs.md"]}]"#;
    let (_seed, one) = with_origin(&root, Some(&ron("PullRequest", Some(open), true, None)));
    // One past the highest: the open change's 0003, so 0004.
    assert_eq!(ok(&one, &["id", "new", "ticket"]), "0004\n");
    let remote = git(&one, &["ls-remote", "origin", "refs/shuyi-crew/*"]);
    assert!(
        remote.ends_with("refs/shuyi-crew/ids/ticket/0004"),
        "{remote}"
    );
    assert_eq!(
        ok(&one, &["id", "new", "ticket", "--dry-run", "--count", "2"]),
        "0005\n0006\n"
    );
    let out = crew(&one, &["id", "reserve", "ticket", "0003"]);
    assert!(!out.status.success(), "{out:?}");
    assert!(
        stderr(&out).contains("in the open change from someone/project:theirs"),
        "{out:?}"
    );

    // The branch adds 0004, reserved, and 0007, not: the guard and `land`
    // refuse 0007, naming `id reserve`.
    ticket(&one, "tickets/open/0004-x.md");
    ticket(&one, "tickets/open/0007-y.md");
    commit(&one, "two tickets");
    let base = "refs/remotes/origin/main";
    let out = crew(&one, &["id", "check", "--base", base]);
    assert!(!out.status.success(), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("tickets/open/0007-y.md: ticket 0007"), "{err}");
    assert!(err.contains("`shuyi-crew id reserve ticket 0007`"), "{err}");
    assert!(!err.contains("0004-x.md"), "{err}");
    let out = crew(&one, &["land", "t-x"]);
    assert!(!out.status.success(), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("`shuyi-crew id reserve`"), "{err}");
    assert!(err.contains("ticket 0007"), "{err}");
    assert!(
        git(&one, &["ls-remote", "origin", "refs/heads/t-x"]).is_empty(),
        "nothing was pushed"
    );

    // Reserved, it lands: pushed for its pull request.
    let said = ok(&one, &["id", "reserve", "ticket", "0007"]);
    assert!(
        said.starts_with("reserved refs/shuyi-crew/ids/ticket/0007 for "),
        "{said}"
    );
    assert!(ok(&one, &["id", "check", "--base", base]).contains("passes"));
    let out = ok(&one, &["land", "t-x"]);
    assert!(out.starts_with("pushed t-x"), "{out}");
    // Every ref on origin is a branch or Shuyi Crew's.
    for line in git(&one, &["ls-remote", "origin"]).lines() {
        let name = line.split('\t').nth(1).unwrap_or_default();
        assert!(
            name == "HEAD"
                || name.starts_with("refs/heads/")
                || name.starts_with("refs/shuyi-crew/"),
            "{name}"
        );
    }
}

#[test]
fn land_on_a_local_main_without_a_remote_guards_with_local_refs() {
    let root = folder("cli-local");
    let main_dir = root.join("repo");
    seed(&main_dir, Some(&ron("LocalMain", None, true, None)));
    let worktree = |branch: &str| {
        let dir = root.join(format!("repo-{branch}"));
        git(
            &main_dir,
            &[
                "worktree",
                "add",
                "--quiet",
                "-b",
                branch,
                &dir.to_string_lossy(),
            ],
        );
        dir
    };
    let a = worktree("a");
    let out = crew(&a, &["id", "new", "ticket"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(stdout(&out), "0002\n");
    assert!(
        stderr(&out).contains("no `ids.open`"),
        "a project without `ids.open` is warned: {out:?}"
    );
    ticket(&a, "tickets/open/0002-a.md");
    commit(&a, "0002");
    let out = ok(&a, &["land", "a"]);
    assert!(out.starts_with("landed a on main"), "{out}");

    // Another branch takes 0003 by hand: its landing fails, naming the fix.
    let b = worktree("b");
    ticket(&b, "tickets/open/0003-b.md");
    commit(&b, "0003");
    let out = crew(&b, &["land", "b"]);
    assert!(!out.status.success(), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("`shuyi-crew id reserve ticket 0003`"), "{err}");
    assert!(err.contains("local/clone:b"), "{err}");
    ok(&b, &["id", "reserve", "ticket", "0003"]);
    let out = ok(&b, &["land", "b"]);
    assert!(out.starts_with("landed b on main"), "{out}");
    // Only branches and Shuyi Crew's refs.
    for name in git(&main_dir, &["for-each-ref", "--format=%(refname)"]).lines() {
        assert!(
            name.starts_with("refs/heads/") || name.starts_with("refs/shuyi-crew/"),
            "{name}"
        );
    }
}

#[test]
fn a_project_with_new_id_gets_its_own_command() {
    let root = folder("cli-new-id");
    let dir = root.join("repo");
    seed(
        &dir,
        Some(&ron("LocalMain", None, true, Some(&echo("next {block}")))),
    );
    assert_eq!(ok(&dir, &["id", "new", "35"]).trim(), "next 35");
    assert_eq!(
        ok(&dir, &["id", "new", "35", "--count", "2", "--dry-run"]).trim(),
        "next 35 --count 2 --dry-run"
    );
    // Without an `ids` section too.
    let bare = root.join("bare");
    seed(
        &bare,
        Some(&ron("LocalMain", None, false, Some(&echo("next {block}")))),
    );
    assert_eq!(ok(&bare, &["id", "new", "ticket"]).trim(), "next ticket");
}

#[test]
fn a_project_without_ids_checks_nothing_and_has_no_allocator() {
    let root = folder("cli-no-ids");
    let dir = root.join("repo");
    seed(&dir, Some(&ron("LocalMain", None, false, None)));
    let out = crew(&dir, &["id", "check"]);
    assert!(out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("names no `ids`"), "{out:?}");
    let out = crew(&dir, &["id", "new", "ticket"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stderr(&out).contains("names no `ids`"), "{out:?}");
    let out = crew(&dir, &["id", "new", "a;b"]);
    assert_eq!(out.status.code(), Some(2), "bad usage: {out:?}");
}

// Guard of PR 21's review: `ids.of` and `ids.open` run as `land`'s steps
// do, so one that exits while what it started holds its output open is an
// error after the grace, never a wait that holds the land lock.
#[test]
fn an_ids_command_that_leaves_its_output_open_is_an_error_after_the_grace() {
    let root = folder("cli-held-output");
    let dir = root.join("repo");
    let holder = fixture("holds_output");
    let base = ron("LocalMain", None, true, None);
    let held_of = base.replacen(&format!("{:?}", ids_of()), &format!("{holder:?}"), 1);
    assert_ne!(held_of, base);
    seed(&dir, Some(&held_of));

    // `ids.of`: `id new` fails, well before the child lets go. Timed by
    // the program's own exit: its output goes to files, which the child
    // (on Windows, every inheritable handle) may hold too. Timed from the
    // fixture's exit, not the program's start, which a loaded machine may
    // make late (ticket 0037): the 5-second grace and 5 seconds of margin
    // to exit, where waiting for the child takes its 12 seconds.
    let ended = root.join("fixture-ended");
    let (code, err, exited) = exits_at(&dir, &["id", "new", "ticket", "--dry-run"], Some(&ended));
    let ended = fs::metadata(&ended)
        .and_then(|m| m.modified())
        .unwrap_or_else(|e| panic!("the fixture ended, but: {e}: {err}"));
    let took = exited.duration_since(ended).unwrap_or_default();
    // timed: the exit after the fixture's, against the child's 12 seconds.
    assert!(
        took < Duration::from_secs(10),
        "it waited for the child: {took:?}"
    );
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains("kept its output open"), "{err}");

    // `land`'s guard fails the same way, and lets go of the lock: the next
    // landing fails at the guard again, not waiting for the lock.
    git(&dir, &["switch", "--quiet", "-c", "a"]);
    ticket(&dir, "tickets/open/0002-a.md");
    commit(&dir, "0002");
    for _ in 0..2 {
        let (code, err) = exits(&dir, &["land", "a", "--wait", "1"]);
        assert_eq!(code, Some(1), "{err}");
        assert!(err.contains("kept its output open"), "{err}");
        assert!(!err.contains("gave up waiting"), "the lock was kept: {err}");
    }
    assert!(
        git(&dir, &["status", "--porcelain"]).is_empty(),
        "the landing cleaned up"
    );

    // `ids.open`: a warning that the open changes weren't read.
    let open_dir = root.join("open");
    let held_open = base.replacen(
        "    )),\n",
        &format!("        open: Some({holder:?}),\n    )),\n"),
        1,
    );
    assert_ne!(held_open, base);
    seed(&open_dir, Some(&held_open));
    let (code, err) = exits(&open_dir, &["id", "new", "ticket", "--dry-run"]);
    assert_eq!(code, Some(0), "{err}");
    assert!(
        err.contains("the open changes were not read") && err.contains("kept its output open"),
        "{err}"
    );
}

/// `ron` with its one check `check`, the fixture command of that name.
fn with_check(ron: &str, check: &str) -> String {
    let with = ron.replacen(
        "checks: [\"exit 0\"]",
        &format!("checks: [{:?}]", fixture(check)),
        1,
    );
    assert_ne!(with, ron);
    with
}

// Guard of ticket 0036: a check that commits on the branch after the guard
// makes `land` refuse, never move `main` to a commit the guard didn't
// check.
#[test]
fn land_refuses_a_head_a_check_moved_after_the_guard() {
    let root = folder("cli-moved-head");
    let main_dir = root.join("repo");
    seed(
        &main_dir,
        Some(&with_check(
            &ron("LocalMain", None, true, None),
            "commits_a_ticket",
        )),
    );
    let a = root.join("repo-a");
    git(
        &main_dir,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "a",
            &a.to_string_lossy(),
        ],
    );
    assert_eq!(ok(&a, &["id", "new", "ticket"]), "0002\n");
    ticket(&a, "tickets/open/0002-a.md");
    commit(&a, "0002");
    let main_before = git(&main_dir, &["rev-parse", "refs/heads/main"]);
    let before = git(&a, &["rev-parse", "HEAD"]);

    let (code, err) = exits(&a, &["land", "a", "--wait", "1"]);
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains("failed at merge"), "{err}");
    assert!(err.contains("HEAD moved after the guard"), "{err}");
    assert!(err.contains("the branch is back at"), "{err}");
    assert!(err.contains("the land lock is let go of"), "{err}");
    assert_eq!(
        git(&main_dir, &["rev-parse", "refs/heads/main"]),
        main_before,
        "main didn't move"
    );
    assert_eq!(
        git(&a, &["rev-parse", "HEAD"]),
        before,
        "the branch is back"
    );
    assert_eq!(
        git(&a, &["status", "--porcelain"]),
        "",
        "the worktree is clean"
    );
}

// Guard of ticket 0036: a reservation the guard passed on, deleted before
// the publication, makes `land` refuse; reserved again, it lands.
#[test]
fn land_refuses_a_reservation_gone_before_the_push_and_lands_once_it_is_back() {
    let root = folder("cli-gone-reservation");
    let (_seed, one) = with_origin(
        &root,
        Some(&with_check(
            &ron("PullRequest", None, true, None),
            "drops_reservations",
        )),
    );
    assert_eq!(ok(&one, &["id", "new", "ticket"]), "0002\n");
    ticket(&one, "tickets/open/0002-x.md");
    commit(&one, "0002");
    let before = git(&one, &["rev-parse", "HEAD"]);
    let common = PathBuf::from(git(&one, &["rev-parse", "--git-common-dir"]));
    let common = if common.is_absolute() {
        common
    } else {
        one.join(common)
    };
    fs::write(common.join(DROP_ONCE), "").unwrap_or_else(|e| panic!("{e}"));

    let (code, err) = exits(&one, &["land", "t-x", "--wait", "1"]);
    assert_eq!(code, Some(1), "{err}");
    assert!(err.contains("failed at push"), "{err}");
    assert!(err.contains("no longer this branch's"), "{err}");
    assert!(err.contains("refs/shuyi-crew/ids/ticket/0002"), "{err}");
    assert!(err.contains("is gone now"), "{err}");
    assert!(err.contains("the land lock is let go of"), "{err}");
    assert!(
        git(&one, &["ls-remote", "origin", "refs/heads/t-x"]).is_empty(),
        "nothing was pushed"
    );
    assert!(
        git(&one, &["ls-remote", "origin", "refs/shuyi-crew/land"]).is_empty(),
        "the lock is free"
    );
    assert!(
        !common.join(DROP_ONCE).exists(),
        "the check ran, and dropped the reservations"
    );
    assert_eq!(git(&one, &["rev-parse", "HEAD"]), before);

    // Reserved again, the normal path lands: pushed for its pull request.
    ok(&one, &["id", "reserve", "ticket", "0002"]);
    let out = ok(&one, &["land", "t-x"]);
    assert!(out.starts_with("pushed t-x"), "{out}");
    assert_eq!(
        git(&one, &["ls-remote", "origin", "refs/heads/t-x"])
            .split('\t')
            .next(),
        Some(before.as_str())
    );
}

/// Lands `one`'s ticket 0002, reserved, by `to`, while [`head_mover`]
/// commits B on the branch during the re-read of the reservations: gives
/// the commit the guard checked (A), B, and what `land` printed.
fn land_while_head_moves(name: &str, to: &str) -> (Scratch, PathBuf, String, String, String) {
    let root = folder(name);
    let (_seed, one) = with_origin(
        &root,
        Some(&with_check(&ron(to, None, true, None), "arms_head_move")),
    );
    head_mover(&root, &one);
    assert_eq!(ok(&one, &["id", "new", "ticket"]), "0002\n");
    ticket(&one, "tickets/open/0002-x.md");
    commit(&one, "0002");
    let checked = git(&one, &["rev-parse", "HEAD"]);
    let out = ok(&one, &["land", "t-x"]);
    let moved = git(&one, &["rev-parse", "HEAD"]);
    assert!(
        !common_dir(&one).join(MOVE_ONCE).exists(),
        "the check armed the move, and the re-read made it"
    );
    assert_ne!(moved, checked, "HEAD moved during the re-read");
    (root, one, checked, moved, out)
}

// Guard of PR 23's review (ticket 0036): `HEAD` moved after `land` compared
// it with the guard's commit, while it re-read the reservations. The push
// sends the checked commit, and its lock record names that commit's tree,
// never `HEAD` read again.
#[test]
fn a_head_moved_during_the_recheck_never_reaches_the_push() {
    let (root, one, checked, moved, out) = land_while_head_moves("cli-moving-push", "PullRequest");
    assert!(out.contains(&format!("at {checked}")), "{out}");
    let pushed = git(&one, &["ls-remote", "origin", "refs/heads/t-x"]);
    assert_eq!(pushed.split('\t').next(), Some(checked.as_str()), "{moved}");
    let origin = root.join("origin.git");
    let record = git(
        &origin,
        &["log", "-1", "--format=%B", "refs/shuyi-crew/land"],
    );
    let tree = git(&one, &["rev-parse", &format!("{checked}^{{tree}}")]);
    assert!(record.contains(&format!("Head: {checked}")), "{record}");
    assert!(record.contains(&format!("Tree: {tree}")), "{record}");
}

// The same guard for the merge: `main` moves to the checked commit.
#[test]
fn a_head_moved_during_the_recheck_never_reaches_main() {
    let (_root, one, checked, moved, out) = land_while_head_moves("cli-moving-merge", "LocalMain");
    assert!(out.starts_with("landed t-x on main"), "{out}");
    assert!(out.contains(&format!("at {checked}")), "{out}");
    assert_eq!(
        git(&one, &["rev-parse", "refs/heads/main"]),
        checked,
        "main is the checked commit, not {moved}"
    );
}
