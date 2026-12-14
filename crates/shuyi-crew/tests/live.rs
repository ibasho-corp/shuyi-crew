//! The live state on real repositories in temporary folders: two worktrees
//! of one clone, a second clone through a bare `origin`, a run that goes
//! away, and the watcher.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

/// The resource every write of these projects needs: `rules`, exclusive.
const LISTING: &str = r#"{"resources":[{"id":"rules","exclusive":true,"paths":["rules.txt"]}]}"#;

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

fn crew(dir: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

fn ok(dir: &Path, args: &[&str]) -> String {
    let out = crew(dir, args);
    assert!(out.status.success(), "shuyi-crew {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).replace("\r\n", "\n")
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

/// A fresh folder for `name`.
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("live")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    dir
}

fn identity(dir: &Path) {
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
}

/// A repository on `main` with a `shuyi-crew.ron` whose `resources`
/// command lists [`LISTING`], and a `rules.txt`.
fn repo(dir: &Path) {
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    identity(dir);
    let listing = if cfg!(windows) {
        format!("echo {LISTING}")
    } else {
        format!("echo '{LISTING}'")
    };
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: \"exit 0\",\n        \
         footprint: \"x {{id}}\",\n        conflicts: \"x {{ids}}\",\n        \
         resources: Some({listing:?}),\n        checks: [],\n    ),\n)\n"
    );
    fs::write(dir.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    fs::write(dir.join("rules.txt"), "one\ntwo\nthree\n").unwrap_or_else(|e| panic!("{e}"));
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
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

/// Writes `line` as `rules.txt`'s second line, and stages it.
fn stage_rules(dir: &Path, line: &str) {
    fs::write(dir.join("rules.txt"), format!("one\n{line}\nthree\n"))
        .unwrap_or_else(|e| panic!("{e}"));
    git(dir, &["add", "rules.txt"]);
}

fn events(dir: &Path) -> Vec<Value> {
    ok(dir, &["journal"])
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect()
}

fn of_kind<'a>(events: &'a [Value], kind: &str) -> Vec<&'a Value> {
    events.iter().filter(|e| e["kind"] == kind).collect()
}

#[test]
fn two_worktrees_see_one_journal_and_one_set_of_claims() {
    let main = folder("shared/repo");
    repo(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    assert_eq!(ok(&a, &["journal", "start", "0001"]).trim(), "E1");
    assert_eq!(ok(&b, &["journal", "start", "0002"]).trim(), "E2");
    let seen = events(&main);
    assert_eq!(seen, events(&a));
    assert_eq!(seen, events(&b));
    assert_eq!(seen[0]["branch"], "a");
    assert_eq!(seen[0]["item"], "0001");
    assert_eq!(seen[0]["head"], git(&a, &["rev-parse", "HEAD"]));

    stage_rules(&a, "two, by a");
    assert!(ok(&a, &["claim", "--staged"]).contains("claimed  rules"));
    let common = git(
        &b,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    );
    let claims = fs::read_to_string(Path::new(&common).join("shuyi-crew/claims.ron"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(claims.contains("resource: \"rules\""), "{claims}");
    assert!(claims.contains("branch: \"a\""), "{claims}");
    assert!(!git(&a, &["status", "--porcelain", "--ignored"]).contains("shuyi-crew"));
}

#[test]
fn a_claim_on_what_another_branch_holds_exclusively_is_refused_naming_it() {
    let main = folder("refused/repo");
    repo(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    stage_rules(&a, "two, by a");
    let out = ok(&a, &["claim", "--staged"]);
    assert_eq!(out, "claimed  rules\nclaimed  path:rules.txt\n");
    // Claiming again adds nothing.
    assert!(ok(&a, &["claim", "--staged"]).contains("holds them already"));

    stage_rules(&b, "two, by b");
    let out = crew(&b, &["claim", "--staged"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let e = stderr(&out);
    assert!(
        e.contains("rules (rules.txt) is held exclusively by branch `a`"),
        "{e}"
    );
    assert!(e.contains("shuyi-crew release --holder <branch>"), "{e}");
    assert_eq!(
        of_kind(&events(&b), "claim").len(),
        1,
        "the refusal claimed nothing"
    );

    ok(&b, &["release", "--holder", "a"]);
    assert!(ok(&b, &["claim", "--staged"]).contains("claimed  rules"));
    let journal = events(&main);
    let release = of_kind(&journal, "release");
    assert_eq!(release.len(), 1);
    assert_eq!(release[0]["holder"], "a");
}

#[test]
fn nothing_staged_claims_nothing_and_without_the_file_it_does_nothing() {
    let main = folder("nothing/repo");
    repo(&main);
    let a = worktree(&main, "a");
    assert!(ok(&a, &["claim", "--staged"]).contains("nothing to claim"));
    fs::remove_file(a.join("shuyi-crew.ron")).unwrap_or_else(|e| panic!("{e}"));
    stage_rules(&a, "two");
    let out = crew(&a, &["claim", "--staged"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(stderr(&out).contains("no `shuyi-crew.ron` here"));
    assert_eq!(events(&main), Vec::<Value>::new());
}

#[test]
fn an_exclusive_claim_is_a_ref_on_origin_so_another_clone_is_refused() {
    let root = folder("clones");
    let origin = root.join("origin.git");
    let one = root.join("one");
    fs::create_dir_all(&one).unwrap_or_else(|e| panic!("{e}"));
    git(
        &root,
        &[
            "init",
            "--quiet",
            "--bare",
            "--initial-branch=main",
            &origin.to_string_lossy(),
        ],
    );
    repo(&one);
    git(
        &one,
        &["remote", "add", "origin", &origin.to_string_lossy()],
    );
    git(&one, &["push", "--quiet", "origin", "main"]);
    git(
        &root,
        &["clone", "--quiet", &origin.to_string_lossy(), "two"],
    );
    let two = root.join("two");
    identity(&two);
    git(&one, &["switch", "--quiet", "-c", "a"]);
    git(&two, &["switch", "--quiet", "-c", "b"]);

    stage_rules(&one, "two, by a");
    let out = crew(&one, &["claim", "--staged"]);
    assert!(out.status.success(), "{out:?}");
    assert!(!stderr(&out).contains("warning"), "{out:?}");
    let refs = git(
        &one,
        &["ls-remote", "origin", "refs/shuyi-crew/claims/res/*"],
    );
    assert_eq!(refs.lines().count(), 1, "{refs}");

    stage_rules(&two, "two, by b");
    let out = crew(&two, &["claim", "--staged"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let e = stderr(&out);
    assert!(
        e.contains("held exclusively by branch `a` in another clone"),
        "{e}"
    );

    ok(&one, &["release"]);
    assert_eq!(git(&one, &["ls-remote", "origin", "refs/shuyi-crew/*"]), "");
    assert!(ok(&two, &["claim", "--staged"]).contains("claimed  rules"));
}

#[test]
fn offline_an_exclusive_claim_is_local_only_with_a_warning() {
    let main = folder("offline/repo");
    repo(&main);
    let gone = main.with_file_name("no-such-origin.git");
    git(&main, &["remote", "add", "origin", &gone.to_string_lossy()]);
    let a = worktree(&main, "a");
    stage_rules(&a, "two, by a");
    let out = crew(&a, &["claim", "--staged"]);
    assert!(out.status.success(), "{out:?}");
    assert!(
        stderr(&out).contains("is claimed in this clone only"),
        "{out:?}"
    );
    let b = worktree(&main, "b");
    stage_rules(&b, "two, by b");
    assert_eq!(crew(&b, &["claim", "--staged"]).status.code(), Some(1));
}

#[test]
fn a_run_whose_worktree_is_gone_is_let_go_and_its_start_closed() {
    let main = folder("stale/repo");
    repo(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    ok(&a, &["journal", "start", "0001"]);
    stage_rules(&a, "two, by a");
    ok(&a, &["claim", "--staged"]);
    git(
        &main,
        &["worktree", "remove", "--force", &a.to_string_lossy()],
    );

    stage_rules(&b, "two, by b");
    let out = crew(&b, &["claim", "--staged"]);
    assert!(out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("let go of the run on `a`"), "{out:?}");
    let journal = events(&main);
    let unknown = of_kind(&journal, "outcome-unknown");
    assert_eq!(unknown.len(), 1, "{journal:?}");
    assert_eq!(unknown[0]["item"], "0001");
    assert_eq!(unknown[0]["start"], "E1");
    assert!(
        unknown[0]["why"]
            .as_str()
            .is_some_and(|w| w.contains("is gone"))
    );
    assert_eq!(of_kind(&journal, "release")[0]["holder"], "a");
    // Once closed, it isn't closed again.
    ok(&b, &["watch", "--once", "--base", "main"]);
    assert_eq!(of_kind(&events(&main), "outcome-unknown").len(), 1);
}

#[test]
fn two_branches_editing_one_line_are_one_conflict_event_until_cleared() {
    let main = folder("watch/repo");
    repo(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    for (dir, item) in [(&a, "0001"), (&b, "0002")] {
        stage_rules(dir, &format!("two, by {item}"));
        git(dir, &["commit", "--quiet", "-m", item]);
        ok(dir, &["journal", "start", item]);
    }
    let printed = ok(&main, &["watch", "--once", "--base", "main"]);
    assert_eq!(printed.lines().count(), 1, "{printed}");
    ok(&a, &["watch", "--once", "--base", "main"]);
    let journal = events(&main);
    let conflicts = of_kind(&journal, "conflict");
    assert_eq!(conflicts.len(), 1, "{journal:?}");
    assert_eq!(conflicts[0]["a"], "a");
    assert_eq!(conflicts[0]["b"], "b");
    assert_eq!(conflicts[0]["paths"], serde_json::json!(["rules.txt"]));

    git(&b, &["reset", "--quiet", "--hard", "main"]);
    ok(&main, &["watch", "--once", "--base", "main"]);
    let journal = events(&main);
    assert_eq!(of_kind(&journal, "cleared").len(), 1, "{journal:?}");
    assert_eq!(of_kind(&journal, "conflict").len(), 1);
}

#[test]
fn rework_and_finish_are_journaled_and_bad_ones_refused() {
    let main = folder("rework/repo");
    repo(&main);
    let a = worktree(&main, "a");
    ok(&a, &["journal", "start", "0001"]);
    ok(&a, &["journal", "rework", "0001", "--caused-by", "D-0042"]);
    ok(&a, &["journal", "finish", "0001", "landed"]);
    let journal = events(&main);
    let rework = of_kind(&journal, "rework");
    assert_eq!(rework[0]["caused_by"], "D-0042");
    assert_eq!(of_kind(&journal, "finish")[0]["outcome"], "landed");
    for bad in [
        &["journal", "rework", "0001"][..],
        &["journal", "start", "a b"],
        &["journal", "finish", "0001", "landed", "--branch"],
        &["journal", "finish", "0001", "landed", "--start", "7"],
        &["journal", "finish", "0001", "landed", "--start", "E07"],
        &["journal", "finish", "0001", "landed", "--wat", "a"],
        &["claim"],
        &["watch", "--every", "0"],
        &["release", "a"],
    ] {
        assert_eq!(crew(&a, bad).status.code(), Some(2), "{bad:?}");
    }
}

#[test]
fn a_start_again_journals_nothing_and_another_items_is_refused() {
    let main = folder("start-again/repo");
    repo(&main);
    let a = worktree(&main, "a");
    assert_eq!(ok(&a, &["journal", "start", "0001"]).trim(), "E1");
    let again = crew(&a, &["journal", "start", "0001"]);
    assert!(again.status.success(), "{again:?}");
    assert_eq!(String::from_utf8_lossy(&again.stdout).trim(), "E1");
    assert!(stderr(&again).contains("already started"), "{again:?}");
    let other = crew(&a, &["journal", "start", "0002"]);
    assert_eq!(other.status.code(), Some(1), "{other:?}");
    assert!(
        stderr(&other).contains("open start of `0001` (E1)"),
        "{other:?}"
    );
    assert_eq!(events(&main).len(), 1);
}

#[test]
fn a_finish_from_another_branch_needs_its_flag_and_then_no_sweep_calls_it_lost() {
    let main = folder("finish-elsewhere/repo");
    repo(&main);
    let a = worktree(&main, "a");
    ok(&a, &["journal", "start", "0001"]);

    // From `main`, the conductor's worktree after a landing: refused.
    let out = crew(&main, &["journal", "finish", "0001", "landed"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stderr(&out).contains("--branch a"), "{out:?}");
    let out = crew(&a, &["journal", "finish", "0002", "landed"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(of_kind(&events(&main), "finish").len(), 0);

    // With the flag, it closes a's start.
    assert_eq!(
        ok(
            &main,
            &["journal", "finish", "0001", "landed", "--branch", "a"]
        )
        .trim(),
        "E2"
    );
    let journal = events(&main);
    let finish = of_kind(&journal, "finish");
    assert_eq!(finish[0]["start"], "E1");
    assert_eq!(finish[0]["branch"], "main");

    // The landed branch goes: the sweep finds no open start of it.
    git(
        &main,
        &["worktree", "remove", "--force", &a.to_string_lossy()],
    );
    git(&main, &["branch", "-D", "a"]);
    ok(&main, &["watch", "--once", "--base", "main"]);
    let journal = events(&main);
    assert_eq!(of_kind(&journal, "outcome-unknown").len(), 0, "{journal:?}");
}
