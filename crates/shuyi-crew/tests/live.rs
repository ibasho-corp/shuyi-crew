//! The live state on real repositories in temporary folders: two worktrees
//! of one clone, a second clone through a bare `origin`, a run that goes
//! away, and the watcher.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

mod trace;
use trace::Trace;

/// A refusal's exit code, apart from an error's 1 (ticket 0029).
const REFUSED: Option<i32> = Some(3);

/// A claim or release refusal's last line: the recovery.
const WAIT: &str = "  4. or wait for that run to land, then try again.";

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

/// `claim rules.txt` in `dir`, quoting a fresh read of the charter.
fn claim_rules(dir: &Path) -> Output {
    let charter = ok(dir, &["charter"]);
    let read = charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no read id: {charter}"));
    crew(dir, &["claim", "rules.txt", "--ack", read])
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
    // A claim of named paths is refused; a commit's never is (0151).
    let out = claim_rules(&b);
    assert_eq!(out.status.code(), REFUSED, "{out:?}");
    let e = stderr(&out);
    assert!(
        e.contains("rules (rules.txt) is held exclusively by branch `a`"),
        "{e}"
    );
    assert!(
        e.contains("a live run: its branch and its worktree exist"),
        "{e}"
    );
    for step in [
        "1. go on with what doesn't need it",
        "2. if the two edits can stand side by side",
        "3. if your item",
        "4. or wait",
    ] {
        assert!(e.contains(step), "{step}: {e}");
    }
    assert!(
        e.contains(
            "`shuyi-crew release --holder <branch>` is only for a run the user says is abandoned"
        ),
        "{e}"
    );
    // What the pre-commit hook shows a worker never offers the override.
    assert!(!e.contains("--force"), "{e}");
    // Its last line names the recovery (ticket 0029).
    assert_eq!(e.trim_end().lines().last(), Some(WAIT), "{e}");
    assert_eq!(
        of_kind(&events(&b), "claim").len(),
        1,
        "the refusal claimed nothing"
    );

    // `a` is live: its release is refused, naming it, and frees nothing.
    let out = crew(&b, &["release", "--holder", "a"]);
    assert_eq!(out.status.code(), REFUSED, "{out:?}");
    let e = stderr(&out);
    assert!(e.contains("`a` is a live run"), "{e}");
    assert!(
        e.contains("`--force` is the user's flag, never an agent's"),
        "{e}"
    );
    assert_eq!(e.trim_end().lines().last(), Some(WAIT), "{e}");
    assert_eq!(of_kind(&events(&main), "release").len(), 0);
    // `--force` without the user's reason is refused too.
    let out = crew(&b, &["release", "--holder", "a", "--force"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert_eq!(of_kind(&events(&main), "release").len(), 0);

    let out = ok(
        &b,
        &[
            "release",
            "--holder",
            "a",
            "--force",
            "--why",
            "its chat crashed",
        ],
    );
    assert_eq!(
        out.trim(),
        "released 2 claims of `a`; deleted 0 refs on origin"
    );
    assert!(ok(&b, &["claim", "--staged"]).contains("claimed  rules"));
    let journal = events(&main);
    let release = of_kind(&journal, "release");
    assert_eq!(release.len(), 1);
    assert_eq!(release[0]["holder"], "a");
    assert_eq!(release[0]["why"], "forced by the user: its chat crashed");
}

#[test]
fn a_release_of_nothing_says_so_and_lists_the_holders() {
    let main = folder("release-nothing/repo");
    repo(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    stage_rules(&a, "two, by a");
    ok(&a, &["claim", "--staged"]);
    let out = ok(&b, &["release", "--holder", "nosuch"]);
    assert_eq!(
        out.trim(),
        "`nosuch` holds no claim here or on origin; the holders are `a`"
    );
    assert!(ok(&b, &["release"]).contains("`b` holds no claim here"));
    assert_eq!(of_kind(&events(&main), "release").len(), 0);

    // A run whose worktree is gone is freed without `--force`.
    git(
        &main,
        &["worktree", "remove", "--force", &a.to_string_lossy()],
    );
    assert_eq!(
        ok(&b, &["release", "--holder", "a"]).trim(),
        "released 2 claims of `a`; deleted 0 refs on origin"
    );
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

/// A bare `origin` and two clones of it, `one` on branch `a` and `two` on
/// branch `b`, under `name`.
fn clones(name: &str) -> (PathBuf, PathBuf) {
    let root = folder(name);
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
    (one, two)
}

fn claim_refs(dir: &Path) -> String {
    git(
        dir,
        &["ls-remote", "origin", "refs/shuyi-crew/claims/res/*"],
    )
}

#[test]
fn an_exclusive_claim_is_a_ref_on_origin_so_another_clone_is_refused() {
    let (one, two) = clones("clones");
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
    let out = claim_rules(&two);
    assert_eq!(out.status.code(), REFUSED, "{out:?}");
    let e = stderr(&out);
    assert!(
        e.contains("held exclusively by branch `a` in another clone"),
        "{e}"
    );
    assert!(e.contains("its liveness can't be read here"), "{e}");
    assert!(!e.contains("--force"), "{e}");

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
    assert_eq!(claim_rules(&b).status.code(), REFUSED);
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
    // The conflict, and the overlap of their worktrees (ticket 0126).
    let printed = ok(&main, &["watch", "--once", "--base", "main"]);
    assert_eq!(printed.lines().count(), 2, "{printed}");
    assert!(printed.contains("\"kind\":\"overlap\""), "{printed}");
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
    let cleared = of_kind(&journal, "cleared");
    assert_eq!(cleared.len(), 1, "{journal:?}");
    // A pair that merges cleanly again says no why (ticket 0017).
    assert!(cleared[0].get("why").is_none(), "{journal:?}");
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
    assert_eq!(other.status.code(), REFUSED, "{other:?}");
    assert!(
        stderr(&other).contains("open start of `0001` (E1)"),
        "{other:?}"
    );
    // Its last line names the recovery (ticket 0029).
    let e = stderr(&other);
    let last = e.trim_end().lines().last().unwrap_or_default();
    assert!(last.starts_with("Finish it first"), "{e}");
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
    assert_eq!(out.status.code(), REFUSED, "{out:?}");
    assert!(stderr(&out).contains("--branch a"), "{out:?}");
    let out = crew(&a, &["journal", "finish", "0002", "landed"]);
    assert_eq!(out.status.code(), REFUSED, "{out:?}");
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

#[test]
fn a_sub_agents_branch_commits_what_its_parent_holds_exclusively() {
    let main = folder("parent/repo");
    repo(&main);
    let a = worktree(&main, "t1-a");
    let other = worktree(&main, "t2-b");
    ok(&a, &["journal", "start", "0001", "--session", "task-1"]);
    stage_rules(&a, "two, by the parent");
    assert!(ok(&a, &["claim", "--staged"]).contains("claimed  rules"));
    git(&a, &["commit", "--quiet", "-m", "parent"]);

    // The child's branch starts under the parent's run, from its commit.
    let child = worktree(&a, "t1-a-sub");
    let out = crew(&child, &["journal", "start", "0001", "--parent", "t2-b"]);
    assert!(!out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("no open start of `0001`"), "{out:?}");
    ok(&child, &["journal", "start", "0001", "--parent", "t1-a"]);
    stage_rules(&child, "two, by the child");
    let said = ok(&child, &["claim", "--staged"]);
    assert!(said.contains("holds them already"), "{said}");

    // Another run is still refused, whichever of the two holds it.
    stage_rules(&other, "two, by another");
    let out = claim_rules(&other);
    assert_eq!(out.status.code(), REFUSED, "{out:?}");

    // The child is no run of its own: one start takes a slot, and no claim
    // of its branch's name was written.
    let journal = events(&main);
    let starts = of_kind(&journal, "start");
    assert_eq!(starts[0]["session"], "task-1");
    assert_eq!(starts[1]["parent"], "t1-a");
    let claims = of_kind(&journal, "claim");
    assert!(
        claims
            .iter()
            .all(|c| c["branch"] != "t1-a-sub"
                || c["resources"].as_array().is_some_and(Vec::is_empty)),
        "{claims:?}"
    );
}

#[test]
fn a_finish_outside_the_set_is_refused_naming_it_and_a_session_end_keeps_the_start() {
    let main = folder("outcomes/repo");
    repo(&main);
    let a = worktree(&main, "a");
    ok(&a, &["journal", "start", "0001"]);
    let out = crew(&a, &["journal", "finish", "0001", "failed"]);
    assert_eq!(out.status.code(), Some(2), "{out:?}");
    assert!(stderr(&out).contains("ended-unfinished"), "{out:?}");
    ok(
        &a,
        &[
            "journal",
            "finish",
            "0001",
            "errored:api",
            "--why",
            "the API was down",
        ],
    );
    // The run's start is still open: a start again journals nothing.
    let out = crew(&a, &["journal", "start", "0001"]);
    assert!(stderr(&out).contains("already started"), "{out:?}");
    ok(&a, &["journal", "finish", "0001", "landed"]);
    let journal = events(&main);
    let finishes = of_kind(&journal, "finish");
    assert_eq!(finishes[0]["outcome"], "errored:api");
    assert_eq!(finishes[0]["why"], "the API was down");
    assert_eq!(finishes[1]["outcome"], "landed");
}

#[test]
fn each_session_has_one_usage_event_its_unreported_fields_absent() {
    let main = folder("usage/repo");
    repo(&main);
    let a = worktree(&main, "a");
    ok(&a, &["journal", "start", "0001"]);
    let file = main.join("usage.json");
    let path = file.to_string_lossy().into_owned();
    // What the fixture harness (claude-code's row: tokens, tool calls, time)
    // reported of the worker, then of its sub-agent.
    fs::write(
        &file,
        r#"{"tokens":{"input":1200,"output":300},"tool_calls":14,"wall_ms":90000}"#,
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let usage = |role: &'static str, extra: &[&'static str]| -> Output {
        let mut args = vec![
            "journal",
            "usage",
            "0001",
            "--harness",
            "claude-code",
            "--role",
            role,
            "--effort",
            "high",
            "--file",
            &path,
        ];
        args.extend_from_slice(extra);
        crew(&a, &args)
    };
    assert!(usage("worker", &[]).status.success());
    assert!(usage("sub-agent", &[]).status.success());
    // The finish is written whatever the usage does next.
    ok(&a, &["journal", "finish", "0001", "landed"]);
    fs::write(&file, r#"{"cost":"0.40 USD"}"#).unwrap_or_else(|e| panic!("{e}"));
    let out = usage("validator", &["--start", "E1"]);
    assert!(!out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("doesn't report"), "{out:?}");

    let journal = events(&main);
    let usages = of_kind(&journal, "usage");
    assert_eq!(usages.len(), 2);
    for u in &usages {
        assert_eq!(u["start"], "E1");
        assert_eq!(u["tool_calls"], 14);
        assert_eq!(u["tokens"]["output"], 300);
        assert!(u.get("cost").is_none() && u.get("turns").is_none(), "{u}");
        assert!(
            u["config"]
                .as_str()
                .is_some_and(|d| d.starts_with("sha256:"))
        );
    }
    assert_eq!(usages[1]["role"], "sub-agent");
    assert_eq!(of_kind(&journal, "finish")[0]["outcome"], "landed");
}

/// `watch --until-event --after <cursor> --every 1` in `dir`, running, its
/// stderr kept in `log` (ticket 0070: a watcher that doesn't end says why).
fn watcher(dir: &Path, cursor: &str, log: &Path) -> std::process::Child {
    let err = fs::File::create(log).unwrap_or_else(|e| panic!("{}: {e}", log.display()));
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args([
            "watch",
            "--until-event",
            "--after",
            cursor,
            "--every",
            "1",
            "--base",
            "main",
        ])
        .current_dir(dir)
        .stdout(std::process::Stdio::piped())
        .stderr(err)
        .spawn()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

/// How long [`ended`] waits for a watcher before calling it hung: a guard
/// against a hang, never a time the test checks. Each of its waits covers
/// the watcher's start and a pass or two, each pass some 30 git calls,
/// which a loaded machine made take longer than the 15 seconds it was
/// (ticket 0070).
const HANG_SECS: u64 = 120;

/// What `child` printed once it exited 0 within [`HANG_SECS`], or a panic
/// with its stderr, kept in `log`.
fn ended(mut child: std::process::Child, log: &Path) -> String {
    let said = || fs::read_to_string(log).unwrap_or_default();
    let secs = HANG_SECS;
    for _ in 0..secs * 10 {
        if let Some(status) = child.try_wait().unwrap_or_else(|e| panic!("{e}")) {
            assert!(status.success(), "{status:?}: {}", said());
            let out = child.wait_with_output().unwrap_or_else(|e| panic!("{e}"));
            return String::from_utf8_lossy(&out.stdout).into_owned();
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
    let _ = child.kill();
    let _ = child.wait();
    panic!(
        "the watcher didn't end within {secs}s; its stderr:\n{}",
        said()
    );
}

#[test]
fn the_watcher_ends_at_an_event_after_its_cursor_whoever_wrote_it() {
    let main = folder("until/repo");
    repo(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    ok(&a, &["journal", "start", "0001"]);
    ok(&b, &["journal", "start", "0002"]);
    let log = main.with_file_name("watcher.log");

    // Passes that write nothing don't end it.
    let mut child = watcher(&main, "E2", &log);
    std::thread::sleep(std::time::Duration::from_millis(2_500));
    assert!(
        child.try_wait().unwrap_or_else(|e| panic!("{e}")).is_none(),
        "it ended with nothing after E2"
    );
    // A conflict of two runs at work, written by a separate `watch --once`
    // or by its own next pass, whichever comes first, is their workers' to
    // settle (ticket 0263): the end of a session, written by its run, ends
    // it, and the conflict is said with it.
    for (dir, item) in [(&a, "0001"), (&b, "0002")] {
        stage_rules(dir, &format!("two, by {item}"));
        git(dir, &["commit", "--quiet", "-m", item]);
    }
    ok(&main, &["watch", "--once", "--base", "main"]);
    std::thread::sleep(std::time::Duration::from_millis(2_500));
    assert!(
        child.try_wait().unwrap_or_else(|e| panic!("{e}")).is_none(),
        "it ended on a conflict two workers settle"
    );
    let finish = ["journal", "finish", "0001", "ended-unfinished"];
    ok(&a, &[&finish[..], &["--why", "stuck"]].concat());
    let printed = ended(child, &log);
    assert!(printed.contains("\"kind\":\"finish\""), "{printed}");
    // Its own pass may first see the staged files' overlap (ticket 0126).
    assert!(
        printed.contains("\"kind\":\"conflict\"") || printed.contains("\"kind\":\"overlap\""),
        "{printed}"
    );
    let lines: Vec<&str> = printed.lines().collect();
    let unique: std::collections::BTreeSet<&str> = lines.iter().copied().collect();
    assert_eq!(lines.len(), unique.len(), "each printed once: {printed}");

    // An event already after the cursor ends it at its first pass.
    let printed = ended(watcher(&main, "E2", &log), &log);
    assert!(printed.contains("\"conflict\""), "{printed}");

    // Its own pass writing one ends it too: `b` goes back to main, and the
    // pass journals `cleared`, which `b`, paused, waited for.
    let charter = ok(&b, &["charter"]);
    let read = charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no read id in:\n{charter}"));
    ok(&b, &["journal", "pause", "0002", "--ack", read]);
    let last = events(&main)
        .last()
        .and_then(|e| e["id"].as_str().map(str::to_owned))
        .unwrap_or_else(|| panic!("no event"));
    git(&b, &["reset", "--quiet", "--hard", "main"]);
    let child = watcher(&main, &last, &log);
    let printed = ended(child, &log);
    assert!(printed.contains("\"kind\":\"cleared\""), "{printed}");
}

#[test]
fn a_holder_in_another_clone_is_freed_only_with_the_users_force() {
    let (one, two) = clones("other-clone");
    stage_rules(&one, "two, by a");
    ok(&one, &["claim", "--staged"]);
    let before = claim_refs(&one);
    assert_eq!(before.lines().count(), 1, "{before}");

    // `a` has no branch, worktree or claim in `two`: unreadable, so live.
    let out = crew(&two, &["release", "--holder", "a"]);
    assert_eq!(out.status.code(), REFUSED, "{out:?}");
    let e = stderr(&out);
    assert!(e.contains("a run in another clone"), "{e}");
    assert!(e.contains("liveness can't be read here"), "{e}");
    assert!(e.contains("are kept"), "{e}");
    assert_eq!(claim_refs(&two), before, "nothing deleted on origin");

    let out = ok(
        &two,
        &[
            "release",
            "--holder",
            "a",
            "--force",
            "--why",
            "the user says so",
        ],
    );
    assert_eq!(
        out.trim(),
        "released 0 claims of `a`; deleted 1 ref on origin"
    );
    assert_eq!(claim_refs(&two), "");
    let journal = events(&two);
    assert_eq!(
        of_kind(&journal, "release")[0]["why"],
        "forced by the user: the user says so"
    );
}

#[test]
fn a_push_whose_acknowledgement_was_lost_leaves_no_ref_after_release() {
    let (one, _two) = clones("lost-ack");
    stage_rules(&one, "two, by a");
    ok(&one, &["claim", "--staged"]);
    let found = claim_refs(&one);
    let (commit, name) = found.split_once('\t').unwrap_or_else(|| panic!("{found}"));
    // `origin` holds our own commit already: that is ours, not lost.
    assert_eq!(
        shuyi_crew::refs::create(&one, name.trim(), commit.trim()),
        Ok(())
    );

    // The push reached origin but reported failure: recorded as not pushed.
    let common = git(
        &one,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    );
    let path = Path::new(&common).join("shuyi-crew/claims.ron");
    let claims = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    assert!(claims.contains("pushed: true"), "{claims}");
    fs::write(&path, claims.replace("pushed: true", "pushed: false"))
        .unwrap_or_else(|e| panic!("{e}"));

    assert_eq!(
        ok(&one, &["release"]).trim(),
        "released 2 claims of `a`; deleted 1 ref on origin"
    );
    assert_eq!(claim_refs(&one), "");
}

#[test]
fn an_exclusive_claim_taken_without_origin_is_pushed_once_origin_exists() {
    let (one, _two) = clones("no-origin-then");
    let url = git(&one, &["remote", "get-url", "origin"]);
    git(&one, &["remote", "remove", "origin"]);
    stage_rules(&one, "two, by a");
    ok(&one, &["claim", "--staged"]);
    git(&one, &["remote", "add", "origin", &url]);
    assert_eq!(claim_refs(&one), "");

    fs::write(one.join("other.txt"), "x").unwrap_or_else(|e| panic!("{e}"));
    git(&one, &["add", "other.txt"]);
    let out = crew(&one, &["claim", "--staged"]);
    assert!(out.status.success(), "{out:?}");
    assert_eq!(claim_refs(&one).lines().count(), 1, "{out:?}");
    ok(&one, &["release"]);
    assert_eq!(claim_refs(&one), "");
}

// ---- Ticket 0013: a run whose liveness git can't read is kept ----------

/// Two worktrees `a` and `b` of a fresh repository under `name`; `a` has
/// started `0001` and claimed `rules` exclusively.
fn a_run_holding_rules(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let main = folder(&format!("{name}/repo"));
    repo(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    ok(&a, &["journal", "start", "0001"]);
    stage_rules(&a, "two, by a");
    ok(&a, &["claim", "--staged"]);
    (main, a, b)
}

/// Asserts the run on `a` is kept: no release, no `outcome-unknown`, and
/// `a` still holds `rules`, so `b`'s commit of it waits (every claim of
/// these projects wants `rules`). Returns that claim's standard error.
fn a_is_kept(main: &Path, out: &Output) -> String {
    let journal = events(main);
    assert_eq!(of_kind(&journal, "release").len(), 0, "{journal:?}");
    assert_eq!(of_kind(&journal, "outcome-unknown").len(), 0, "{journal:?}");
    assert!(out.status.success(), "a commit is never refused: {out:?}");
    let err = stderr(out);
    assert!(err.contains("this branch now waits"), "{out:?}");
    assert!(err.contains("held exclusively by branch `a`"), "{out:?}");
    assert!(!err.contains("let go of"), "{out:?}");
    err
}

// Guard of ticket 0013: a branch whose ref git can't read (a loose ref
// holding garbage) is not "gone": the sweep keeps its run, with a note.
#[test]
fn a_run_on_a_broken_branch_is_kept_with_a_note_never_let_go() {
    let (main, _a, b) = a_run_holding_rules("broken-branch");
    let common = PathBuf::from(git(
        &main,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    ));
    fs::write(common.join("refs/heads/a"), "garbage\n").unwrap_or_else(|e| panic!("{e}"));

    stage_rules(&b, "two, by b");
    let out = crew(&b, &["claim", "--staged"]);
    let err = a_is_kept(&main, &out);
    assert!(err.contains("kept the run on `a`"), "{out:?}");
    assert!(err.contains("show-ref"), "{out:?}");
}

// Ticket 0013: outside a repository, a run's writes report git's reason,
// never "HEAD is detached".
#[test]
fn outside_a_repository_start_and_claim_say_why_not_detached() {
    let dir = std::env::temp_dir().join(format!("shuyi-crew-live-norepo-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    let ron = "(\n    version: 1,\n    commands: (\n        items: \"exit 0\",\n        \
               footprint: \"x {id}\",\n        conflicts: \"x {ids}\",\n        \
               checks: [],\n    ),\n)\n";
    fs::write(dir.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    for args in [&["journal", "start", "0001"][..], &["claim", "rules.txt"]] {
        let out = crew(&dir, args);
        assert_ne!(out.status.code(), Some(0), "{args:?}: {out:?}");
        let err = stderr(&out);
        assert!(err.contains("not a git repository"), "{args:?}: {err}");
        assert!(!err.contains("detached"), "{args:?}: {err}");
    }
    let _ = fs::remove_dir_all(&dir);
}

/// A folder holding a `git` that fails with exit 128 when its first
/// argument is one of `fails`, and runs the real git otherwise.
#[cfg(unix)]
fn fake_git(name: &str, fails: &[&str]) -> PathBuf {
    use std::os::unix::fs::PermissionsExt;
    let real = Command::new("sh")
        .args(["-c", "command -v git"])
        .output()
        .unwrap_or_else(|e| panic!("{e}"));
    let real = String::from_utf8_lossy(&real.stdout).trim().to_owned();
    let dir = folder(&format!("{name}/bin"));
    let script = dir.join("git");
    let fails = fails.join("|");
    fs::write(
        &script,
        format!(
            "#!/bin/sh\ncase \"$1\" in {fails}) echo 'fatal: fake git refuses' >&2; exit 128;; esac\nexec {real} \"$@\"\n"
        ),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    fs::set_permissions(&script, fs::Permissions::from_mode(0o755))
        .unwrap_or_else(|e| panic!("{e}"));
    dir
}

/// `shuyi-crew args` in `dir`, with `bin` first on `PATH`.
#[cfg(unix)]
fn crew_with(bin: &Path, dir: &Path, args: &[&str]) -> Output {
    let path = format!(
        "{}:{}",
        bin.display(),
        std::env::var("PATH").unwrap_or_default()
    );
    Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(args)
        .current_dir(dir)
        .env("PATH", path)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"))
}

// Guard of ticket 0013: with a git that exits 128 on both ways to read a
// branch, `for-each-ref` for all and `show-ref` for one, the sweep releases
// nothing and closes nothing, and names the run it kept.
#[cfg(unix)]
#[test]
fn a_git_that_cant_answer_makes_the_sweep_keep_every_run() {
    let (main, _a, b) = a_run_holding_rules("fake-show-ref");
    let bin = fake_git("fake-show-ref", &["for-each-ref", "show-ref"]);
    stage_rules(&b, "two, by b");
    let out = crew_with(&bin, &b, &["claim", "--staged"]);
    let err = a_is_kept(&main, &out);
    assert!(err.contains("kept the run on `a`"), "{out:?}");
    assert!(err.contains("fake git refuses"), "{out:?}");
    // The watcher's pass keeps it too: its sweep keeps the run, and the
    // probe's failure is reported, a note or the pass's error.
    let out = crew_with(&bin, &b, &["watch", "--once", "--base", "main"]);
    assert!(stderr(&out).contains("fake git refuses"), "{out:?}");
    let journal = events(&main);
    assert_eq!(of_kind(&journal, "release").len(), 0, "{journal:?}");
    assert_eq!(of_kind(&journal, "outcome-unknown").len(), 0, "{journal:?}");
    // Where only the read of them all fails, each branch is asked for on its
    // own (ticket 0264): nothing is unread, and nothing is let go of.
    let bin = fake_git("fake-show-ref/one", &["for-each-ref"]);
    let out = crew_with(&bin, &b, &["watch", "--once", "--base", "main"]);
    let err = stderr(&out);
    assert!(out.status.success() && !err.contains("kept"), "{out:?}");
    assert!(!err.contains("let go of"), "{out:?}");
}

// Ticket 0013: a git that can't say whether `origin` exists makes `claim`
// fail with its reason, never skip the push in silence.
#[cfg(unix)]
#[test]
fn a_git_that_cant_read_the_remote_makes_claim_fail_with_its_reason() {
    let main = folder("fake-remote/repo");
    repo(&main);
    let a = worktree(&main, "a");
    stage_rules(&a, "two, by a");
    let bin = fake_git("fake-remote", &["remote"]);
    let out = crew_with(&bin, &a, &["claim", "--staged"]);
    // A broken git is an error, exit 1, never a refusal (ticket 0029).
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert!(stderr(&out).contains("fake git refuses"), "{out:?}");
    assert_eq!(of_kind(&events(&main), "claim").len(), 0);
}

// ---- Ticket 0017: the watcher survives a bad pair, clears gone runs ----

/// A fresh repository under `name` with a worktree per side, each side
/// committing its own `rules.txt` line (so every two conflict) and
/// starting an item.
fn conflicting(name: &str, sides: &[&str]) -> (PathBuf, Vec<PathBuf>) {
    let main = folder(&format!("{name}/repo"));
    repo(&main);
    let dirs = sides
        .iter()
        .enumerate()
        .map(|(i, side)| {
            let dir = worktree(&main, side);
            stage_rules(&dir, &format!("two, by {side}"));
            git(&dir, &["commit", "--quiet", "-m", side]);
            ok(&dir, &["journal", "start", &format!("000{}", i + 1)]);
            dir
        })
        .collect();
    (main, dirs)
}

/// The `cleared` events of `main`'s journal naming `side`.
fn cleared_of(main: &Path, side: &str) -> Vec<Value> {
    of_kind(&events(main), "cleared")
        .into_iter()
        .filter(|e| e["a"] == side || e["b"] == side)
        .cloned()
        .collect()
}

// Guard of ticket 0017: a pair whose branch git can't read is a note
// naming it and git's reason; the watcher still reports the other pairs,
// and exits 0.
#[test]
fn a_pass_with_a_pair_git_cant_merge_notes_it_and_reports_the_others() {
    let (main, _dirs) = conflicting("watch-bad-pair", &["a", "b", "c"]);
    let common = PathBuf::from(git(
        &main,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    ));
    fs::write(common.join("refs/heads/a"), "garbage\n").unwrap_or_else(|e| panic!("{e}"));
    let out = crew(&main, &["watch", "--once", "--base", "main"]);
    assert!(out.status.success(), "{out:?}");
    let err = stderr(&out);
    assert!(err.contains("the pair `a` / `b` isn't merged"), "{err}");
    assert!(err.contains("show-ref"), "{err}");
    let journal = events(&main);
    let conflicts = of_kind(&journal, "conflict");
    assert!(
        conflicts.iter().any(|e| e["a"] == "b" && e["b"] == "c"),
        "{journal:?}"
    );
    assert!(
        conflicts.iter().all(|e| e["a"] != "a" && e["b"] != "a"),
        "{journal:?}"
    );
}

// Ticket 0017: `conflict(a, b)`, then `b` deleted and swept: the pair's
// last state is `cleared`, with why, once.
#[test]
fn a_conflict_with_a_swept_branch_is_cleared_with_why() {
    let (main, dirs) = conflicting("watch-swept", &["a", "b"]);
    ok(&main, &["watch", "--once", "--base", "main"]);
    assert_eq!(of_kind(&events(&main), "conflict").len(), 1);
    git(
        &main,
        &["worktree", "remove", "--force", &dirs[1].to_string_lossy()],
    );
    git(&main, &["branch", "-D", "b"]);
    let out = crew(&main, &["watch", "--once", "--base", "main"]);
    assert!(out.status.success(), "{out:?}");
    assert!(
        stderr(&out).contains("cleared the conflict of `a` / `b`"),
        "{out:?}"
    );
    let cleared = cleared_of(&main, "b");
    assert_eq!(cleared.len(), 1, "{cleared:?}");
    assert_eq!(cleared[0]["a"], "a");
    assert!(
        cleared[0]["why"]
            .as_str()
            .is_some_and(|w| w.contains("`b` is gone")),
        "{cleared:?}"
    );
    ok(&main, &["watch", "--once", "--base", "main"]);
    assert_eq!(cleared_of(&main, "b").len(), 1);
}

// Ticket 0017, the class: a run that ends by `finish`, not by the sweep,
// has its conflicts cleared too, by the next pass.
#[test]
fn a_conflict_with_a_finished_run_is_cleared_with_why() {
    let (main, dirs) = conflicting("watch-finished", &["a", "b"]);
    ok(&main, &["watch", "--once", "--base", "main"]);
    ok(&dirs[1], &["journal", "finish", "0002", "landed"]);
    ok(&main, &["watch", "--once", "--base", "main"]);
    let cleared = cleared_of(&main, "b");
    assert_eq!(cleared.len(), 1, "{cleared:?}");
    assert_eq!(cleared[0]["why"], "`b` is no longer a live run");
}

// Ticket 0017: each pass is recorded, so `status` shows how long since
// the watcher's last one.
#[test]
fn status_shows_the_watchers_last_pass() {
    let main = folder("watch-status/repo");
    repo(&main);
    let none = ok(&main, &["status"]);
    assert!(none.contains("no watcher has passed here"), "{none}");
    ok(&main, &["watch", "--once", "--base", "main"]);
    let after = ok(&main, &["status"]);
    assert!(after.contains("the watcher's last pass was"), "{after}");
}

// Guard of ticket 0017: a git that can't read the remote while the sweep
// lets go of a gone run is a warning; the watcher still lets go of it,
// clears its conflicts and exits 0.
#[cfg(unix)]
#[test]
fn a_git_that_cant_read_the_remote_doesnt_stop_the_watcher() {
    let (main, dirs) = conflicting("watch-fake-remote", &["a", "b"]);
    ok(&main, &["watch", "--once", "--base", "main"]);
    stage_rules(&dirs[1], "two, by b again");
    ok(&dirs[1], &["claim", "--staged"]);
    git(
        &main,
        &["worktree", "remove", "--force", &dirs[1].to_string_lossy()],
    );
    let bin = fake_git("watch-fake-remote", &["remote"]);
    let out = crew_with(&bin, &main, &["watch", "--once", "--base", "main"]);
    assert!(out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("fake git refuses"), "{out:?}");
    assert!(stderr(&out).contains("let go of the run on `b`"), "{out:?}");
    assert_eq!(cleared_of(&main, "b").len(), 1);
}

/// A course of `items` in `dir`'s journal, as `course` journals one: the
/// pane shows a course's items only (ticket 0110).
fn course(dir: &Path, items: &[&str]) {
    let path = dir.join(".git").join("shuyi-crew").join("journal.jsonl");
    let have = fs::read_to_string(&path).unwrap_or_default();
    let id = format!("E{}", have.lines().count() + 1);
    let event = serde_json::json!({"v": 1, "id": id, "at": 1, "branch": "main", "head": null,
        "kind": "course", "goal": items.join(","), "items": items, "fill": false});
    fs::create_dir_all(path.parent().unwrap_or(dir)).unwrap_or_else(|e| panic!("{e}"));
    fs::write(&path, format!("{have}{event}\n")).unwrap_or_else(|e| panic!("{e}"));
}

/// The `session` the pane's snapshot gives `item`'s run (ticket 0086).
fn pane_session(dir: &Path, item: &str) -> Value {
    let snapshot: Value = serde_json::from_str(&ok(dir, &["status", "--pane", "--json"]))
        .unwrap_or_else(|e| panic!("{e}"));
    snapshot["runs"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|r| r["item"] == item)
        .unwrap_or_else(|| panic!("no run of {item}: {snapshot}"))["session"]
        .clone()
}

/// Ticket 0087: a session the user started records its own handle with
/// `--own`, on the start it makes and, once it went idle, as the next
/// chat's; the pane's snapshot carries it.
#[test]
fn a_session_the_user_started_records_its_own_handle_and_the_pane_carries_it() {
    let main = folder("own/repo");
    repo(&main);
    let a = worktree(&main, "t0001-a");
    assert_eq!(
        ok(&a, &["journal", "start", "0001", "--own", "local_u1"]).trim(),
        "E1"
    );
    let journal = events(&main);
    assert_eq!(of_kind(&journal, "start")[0].get("session"), None);
    let own = of_kind(&journal, "own-session");
    assert_eq!(own.len(), 1, "{journal:?}");
    assert_eq!(own[0]["start"], "E1");
    assert_eq!(own[0]["session"], "local_u1");
    course(&main, &["0001"]);
    assert_eq!(pane_session(&main, "0001"), "local_u1");

    // The same handle again journals nothing.
    let out = crew(&a, &["journal", "start", "0001", "--own", "local_u1"]);
    assert!(stderr(&out).contains("already started"), "{out:?}");

    // Its chat ended unfinished: idle, none; the next chat records its own.
    ok(&a, &["journal", "finish", "0001", "ended-unfinished"]);
    assert_eq!(pane_session(&main, "0001"), Value::Null);
    let out = crew(&a, &["journal", "start", "0001", "--own", "local_u2"]);
    assert!(stderr(&out).contains("resumes"), "{out:?}");
    assert_eq!(pane_session(&main, "0001"), "local_u2");

    // `--own` is no conductor's record, nor a sub-agent's.
    for bad in [
        &["journal", "start", "0001", "--own", "x", "--session", "y"][..],
        &[
            "journal", "start", "0001", "--own", "x", "--parent", "t0001-a",
        ],
    ] {
        let out = crew(&a, bad);
        assert_eq!(out.status.code(), Some(2), "{bad:?}: {out:?}");
        assert!(stderr(&out).contains("`--own`"), "{out:?}");
    }
}

/// Ticket 0087: a conductor's helper that records its own handle never
/// takes its conductor's place: on a fresh run and on an idle one its
/// conductor relaunches, the conductor's record first or the helper's.
#[test]
fn a_helpers_own_handle_never_takes_its_conductors_place_in_either_order() {
    let main = folder("own-helper/repo");
    repo(&main);
    course(&main, &["0001", "0002", "0003"]);
    let a = worktree(&main, "t0001-a");
    let b = worktree(&main, "t0002-b");
    let nothing = |out: &Output| {
        assert!(out.status.success(), "{out:?}");
        assert!(stderr(out).contains("`--own` journaled nothing"), "{out:?}");
    };

    // A fresh run: the conductor starts it before it launches its helper.
    // The helper's record first, then the conductor's.
    ok(&a, &["journal", "start", "0001"]);
    nothing(&crew(
        &a,
        &["journal", "start", "0001", "--own", "local_h1"],
    ));
    ok(&a, &["journal", "start", "0001", "--session", "a1"]);
    assert_eq!(pane_session(&main, "0001"), "a1");
    // The conductor's first, then the helper's.
    ok(&b, &["journal", "start", "0002"]);
    ok(&b, &["journal", "start", "0002", "--session", "b1"]);
    nothing(&crew(
        &b,
        &["journal", "start", "0002", "--own", "local_h2"],
    ));
    assert_eq!(pane_session(&main, "0002"), "b1");

    // An idle run the conductor relaunches: the helper's record first...
    ok(&a, &["journal", "finish", "0001", "ended-unfinished"]);
    nothing(&crew(
        &a,
        &["journal", "start", "0001", "--own", "local_h3"],
    ));
    let out = crew(&a, &["journal", "start", "0001", "--session", "a2"]);
    assert!(stderr(&out).contains("resumes"), "{out:?}");
    assert_eq!(pane_session(&main, "0001"), "a2");
    // ... and the conductor's first.
    ok(&a, &["journal", "finish", "0001", "ended-unfinished"]);
    ok(&a, &["journal", "start", "0001", "--session", "a3"]);
    nothing(&crew(
        &a,
        &["journal", "start", "0001", "--own", "local_h4"],
    ));
    assert_eq!(pane_session(&main, "0001"), "a3");

    // A run the user started that a conductor took over is the conductor's.
    let c = worktree(&main, "t0003-c");
    ok(&c, &["journal", "start", "0003", "--own", "local_u"]);
    ok(&c, &["journal", "finish", "0003", "ended-unfinished"]);
    ok(&c, &["journal", "start", "0003", "--session", "c1"]);
    nothing(&crew(
        &c,
        &["journal", "start", "0003", "--own", "local_h5"],
    ));
    assert_eq!(pane_session(&main, "0003"), "c1");

    // No helper's handle was journaled.
    let journal = events(&main);
    let own = of_kind(&journal, "own-session");
    assert_eq!(own.len(), 1, "{own:?}");
    assert_eq!(own[0]["session"], "local_u");
    for dir in [&a, &b, &c] {
        let _ = fs::remove_dir_all(dir);
    }
}

// ---- How many git processes a read starts (ticket 0196) -------------------

/// `shuyi-crew args` in `dir`, traced.
fn traced(dir: &Path, args: &[&str]) -> Trace {
    let trace = Trace::new(&dir.with_file_name(format!("trace-{}", args[0])));
    let out = trace
        .on(&mut Command::new(env!("CARGO_BIN_EXE_shuyi-crew")))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    assert!(out.status.success(), "{out:?}");
    trace
}

// Guard of ticket 0196: `journal`, which only reads, asks for the store's
// place alone, and `status` for it once.
#[test]
fn journal_and_status_ask_git_each_thing_once() {
    let main = folder("count/repo");
    repo(&main);
    let a = worktree(&main, "a");
    ok(&a, &["journal", "start", "0001"]);
    traced(&a, &["journal"]).assert_own("`journal`", 1);
    let status = traced(&a, &["status"]);
    status.assert_own("`status`", 3);
    let own = status.own();
    let common = own.iter().filter(|l| l.contains("--git-common-dir"));
    assert_eq!(common.count(), 1, "{own:#?}");
}

// Ticket 0196: a watcher runs for hours, so each pass reads who writes its
// events again; one that kept its first pass's would journal an old `head`.
#[test]
fn a_watchers_later_pass_journals_the_commit_its_worktree_is_at_then() {
    let (main, dirs) = conflicting("watch-head", &["a", "b"]);
    let log = main.with_file_name("watch-head.log");
    let err = fs::File::create(&log).unwrap_or_else(|e| panic!("{e}"));
    let mut child = Command::new(env!("CARGO_BIN_EXE_shuyi-crew"))
        .args(["watch", "--every", "1", "--base", "main"])
        .current_dir(&main)
        .stdout(std::process::Stdio::null())
        .stderr(err)
        .spawn()
        .unwrap_or_else(|e| panic!("shuyi-crew didn't run: {e}"));
    let said = || fs::read_to_string(&log).unwrap_or_default();
    // What `f` gives once it gives something, the watcher ended first on a
    // hang, so it never outlives the test.
    let mut wait = |what: &str, f: &dyn Fn() -> Option<String>| -> String {
        for _ in 0..HANG_SECS * 10 {
            if let Some(found) = f() {
                return found;
            }
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        let _ = child.kill();
        let _ = child.wait();
        panic!("no {what} within {HANG_SECS}s; its stderr:\n{}", said());
    };
    let head_of = |kind: &'static str| {
        let main = main.clone();
        move || {
            of_kind(&events(&main), kind)
                .first()
                .and_then(|e| e["head"].as_str().map(str::to_owned))
        }
    };
    let old = git(&main, &["rev-parse", "HEAD"]);
    let first = wait("conflict", &head_of("conflict"));

    // The watcher's own worktree moves on. A pass that ends after a pass
    // has ended since then began after the commit.
    git(
        &main,
        &["commit", "--quiet", "--allow-empty", "-m", "moved on"],
    );
    let new = git(&main, &["rev-parse", "HEAD"]);
    let common = git(
        &main,
        &["rev-parse", "--path-format=absolute", "--git-common-dir"],
    );
    let pass = Path::new(&common).join("shuyi-crew/watch.pass");
    let passed = || fs::read_to_string(&pass).ok();
    let at_commit = passed();
    wait("later pass", &|| {
        passed().filter(|p| Some(p) != at_commit.as_ref())
    });
    git(&dirs[1], &["reset", "--quiet", "--hard", "main"]);
    let later = wait("cleared", &head_of("cleared"));
    let _ = child.kill();
    let _ = child.wait();
    assert_eq!(first, old);
    assert_eq!(later, new, "the second pass's event has the new commit");
}

// Ticket 0196: a pass runs the project's `resources` command and merges
// before it writes (0127), so its writer is read again under the lock. The
// command commits here, and the event has the commit it made.
#[test]
fn a_commit_made_during_a_pass_is_the_head_of_the_events_it_writes() {
    let (main, _dirs) = conflicting("watch-mid-pass", &["a", "b"]);
    git(
        &main,
        &[
            "config",
            "alias.res",
            "!git commit --quiet --allow-empty -m by-resources && echo '{\"resources\":[]}'",
        ],
    );
    let ron = fs::read_to_string(main.join("shuyi-crew.ron")).unwrap_or_else(|e| panic!("{e}"));
    let ron: String = ron
        .lines()
        .map(|l| {
            if l.trim_start().starts_with("resources:") {
                "        resources: Some(\"git res\"),\n".to_owned()
            } else {
                format!("{l}\n")
            }
        })
        .collect();
    fs::write(main.join("shuyi-crew.ron"), ron).unwrap_or_else(|e| panic!("{e}"));
    let before = git(&main, &["rev-parse", "HEAD"]);
    ok(&main, &["watch", "--once", "--base", "main"]);
    let after = git(&main, &["rev-parse", "HEAD"]);
    assert_ne!(before, after, "the command ran during the pass");
    let journal = events(&main);
    let conflicts = of_kind(&journal, "conflict");
    assert!(!conflicts.is_empty(), "{journal:#?}");
    for e in conflicts {
        assert_eq!(e["head"], after.as_str(), "{e:#?}");
    }
}

/// Ticket 0136: `journal owe` writes one `owed` line and closes it once;
/// what is outside its sets is refused, naming them, and journals nothing.
#[test]
fn owe_journals_a_promise_and_only_a_line_closes_it() {
    let main = folder("owe").join("repo");
    fs::create_dir_all(&main).unwrap_or_else(|e| panic!("{e}"));
    repo(&main);
    let owe = |what: &str, to: &str, due: &str| {
        let args = ["--what", what, "--to", to, "--due", due];
        crew(&main, &[&["journal", "owe"][..], &args].concat())
    };
    let refused = |out: &Output, says: &str| {
        assert!(!out.status.success(), "{out:?}");
        assert!(stderr(out).contains(says), "{says}: {out:?}");
    };
    let set = "`after-compaction`, `after:<item>`, `course-end` or `next-message`";
    refused(&owe("a report", "user", "tomorrow"), set);
    refused(&owe("a report", "user", "after:0009"), set);
    refused(&owe(" ", "user", "course-end"), set);
    refused(&owe("a report", "0009", "course-end"), "`0009` is neither");
    assert_eq!(of_kind(&events(&main), "owed").len(), 0);

    let ids: Vec<String> = ["after-compaction", "next-message"]
        .iter()
        .map(|due| {
            let out = owe("a report", "user", due);
            assert!(out.status.success(), "{out:?}");
            String::from_utf8_lossy(&out.stdout).trim().to_owned()
        })
        .collect();
    let journal = events(&main);
    let owed = of_kind(&journal, "owed");
    assert_eq!(owed.len(), 2);
    assert_eq!(owed[0]["id"], ids[0].as_str());
    assert_eq!(owed[0]["what"], "a report");
    assert_eq!(owed[0]["branch"], "main");

    let close = |args: &[&str]| crew(&main, &[&["journal", "owe"][..], args].concat());
    refused(&close(&["--dropped", &ids[1]]), "needs `--why");
    refused(&close(&["--kept", "E99"]), "E99 is no open `owed` line");
    assert!(close(&["--kept", &ids[0]]).status.success());
    refused(
        &close(&["--kept", &ids[0]]),
        &format!("the open ones are {}", ids[1]),
    );
    let why = ["--dropped", &ids[1], "--why", "no longer wanted"];
    assert!(close(&why).status.success());
    refused(&close(&why), "nothing is owed");
}

/// Ticket 0262: `journal held` counts each kind of notice Shuyi Studio held
/// back since the course began, and one held ends no watcher.
#[test]
fn a_held_notice_is_counted_since_the_course_began_and_wakes_nobody() {
    let main = folder("held-notice").join("repo");
    fs::create_dir_all(&main).unwrap_or_else(|e| panic!("{e}"));
    repo(&main);
    let held = |args: &[&str]| crew(&main, &[&["journal", "held"][..], args].concat());
    for (args, says) in [
        (&["worker-waits"][..], "takes nothing, "),
        (
            &["finish", "--from", "a1"],
            "worker-waits, worker-reported, no-review",
        ),
        (&["worker-waits", "--from", ""], "the id of the agent"),
        (&["worker-waits", "--from", "a b"], "the id of the agent"),
        (&["no-review", "--from", "7"], "`#<number>`"),
        (&["no-review", "--from", "#x"], "`#<number>`"),
        (
            &["no-review", "--from", "#7", "--by", "soon"],
            "milliseconds",
        ),
        (&["--by", "1"], "takes nothing, "),
    ] {
        let out = held(args);
        assert_eq!(out.status.code(), Some(2), "{args:?}: {out:?}");
        assert!(stderr(&out).contains(says), "{args:?}: {out:?}");
    }
    assert_eq!(events(&main).len(), 0);

    // Past its caller's limit the notice got through: it isn't counted.
    let late = held(&["no-review", "--from", "#6", "--by", "1"]);
    assert!(!late.status.success(), "{late:?}");
    assert!(stderr(&late).contains("too late: "), "{late:?}");
    assert_eq!(events(&main).len(), 0);

    // With no course, the whole journal counts; a course starts over.
    let by = "99999999999999";
    ok(
        &main,
        &["journal", "held", "no-review", "--from", "#6", "--by", by],
    );
    let count = || ok(&main, &["journal", "held"]).trim().replace('\r', "");
    assert_eq!(count(), "worker-waits 0\nworker-reported 0\nno-review 1");
    course(&main, &["0001"]);
    assert_eq!(count(), "worker-waits 0\nworker-reported 0\nno-review 0");
    let last = events(&main)
        .last()
        .and_then(|e| e["id"].as_str().map(str::to_owned))
        .unwrap_or_else(|| panic!("no event"));

    let log = main.with_file_name("watcher.log");
    let mut child = watcher(&main, &last, &log);
    for args in [
        ["worker-waits", "--from", "a864b29536a904eaf"],
        ["worker-waits", "--from", "a864b29536a904eaf"],
        ["worker-reported", "--from", "a864b29536a904eaf"],
        ["no-review", "--from", "#7"],
    ] {
        assert!(held(&args).status.success());
    }
    assert_eq!(count(), "worker-waits 2\nworker-reported 1\nno-review 1");
    let journal = events(&main);
    let written = of_kind(&journal, "notice-held");
    assert_eq!(written.len(), 5);
    assert_eq!(written[4]["notice"], "no-review");
    assert_eq!(written[4]["from"], "#7");
    std::thread::sleep(std::time::Duration::from_millis(2_500));
    assert!(
        child.try_wait().unwrap_or_else(|e| panic!("{e}")).is_none(),
        "a held notice ended it"
    );
    // What it does end on is told without them.
    ok(&main, &["journal", "rework", "0001", "--caused-by", "0002"]);
    let printed = ended(child, &log);
    assert!(printed.contains("\"rework\""), "{printed}");
    assert!(!printed.contains("notice-held"), "{printed}");
}
