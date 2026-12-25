//! Runs talking while they work (ticket 3730), on real repositories in
//! temporary folders: worktrees of one clone whose pre-commit hook runs
//! `claim --staged`, each a run with a footprint the project's command
//! prints from `fp/<id>.json`.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

/// An exclusive resource every write of `rules.txt` needs.
const LISTING: &str = r#"{"resources":[{"id":"rules","exclusive":true,"paths":["rules.txt"]}]}"#;

fn git_out(dir: &Path, args: &[&str]) -> Output {
    Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap_or_else(|e| panic!("git didn't run: {e}"))
}

fn git(dir: &Path, args: &[&str]) -> String {
    let out = git_out(dir, args);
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

fn ok_json(dir: &Path, args: &[&str]) -> Value {
    let out = ok(dir, args);
    serde_json::from_str(out.trim()).unwrap_or_else(|e| panic!("{e}: {out}"))
}

/// The id a `--json` answer names.
fn id_of(dir: &Path, args: &[&str]) -> String {
    ok_json(dir, args)["id"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

fn stderr(out: &Output) -> String {
    String::from_utf8_lossy(&out.stderr).into_owned()
}

fn print_file(path: &str) -> String {
    if cfg!(windows) {
        format!("type {}", path.replace('/', "\\"))
    } else {
        format!("cat {path}")
    }
}

fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("work")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("fp")).unwrap_or_else(|e| panic!("{e}"));
    dir
}

fn write(dir: &Path, file: &str, text: &str) {
    fs::write(dir.join(file), text).unwrap_or_else(|e| panic!("{e}"));
}

/// A footprint of `paths`.
fn footprint(paths: &[&str]) -> String {
    json!({
        "paths": paths.iter().map(|p| json!({"path": p, "planned": false, "reasons": []}))
            .collect::<Vec<_>>(),
        "resources": [],
    })
    .to_string()
}

fn identity(dir: &Path) {
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
}

/// A project: each item with a footprint of its paths, a graph naming
/// their titles, and a pre-commit hook that runs `claim --staged`.
fn project(dir: &Path, footprints: &[(&str, &[&str])]) {
    project_with(dir, footprints, false);
}

/// [`project`], with `exclusive`: every write needs `rules`, which no
/// footprint names, exclusively (the `resources` command prints it for
/// any path).
fn project_with(dir: &Path, footprints: &[(&str, &[&str])], exclusive: bool) {
    let listing = match (exclusive, cfg!(windows)) {
        (false, _) => String::new(),
        (true, true) => format!(
            "        resources: Some({:?}),\n",
            format!("echo {LISTING}")
        ),
        (true, false) => format!(
            "        resources: Some({:?}),\n",
            format!("echo '{LISTING}'")
        ),
    };
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: \"exit 0\",\n        \
         footprint: {:?},\n        conflicts: \"x {{ids}}\",\n{listing}        \
         graph: Some({:?}),\n        checks: [],\n    ),\n)\n",
        print_file("fp/{id}.json"),
        print_file("graph.json"),
    );
    write(dir, "shuyi-crew.ron", &ron);
    for (id, paths) in footprints {
        write(dir, &format!("fp/{id}.json"), &footprint(paths));
    }
    let items: Vec<Value> = footprints
        .iter()
        .map(|(id, _)| json!({"id": id, "title": format!("Title {id}")}))
        .collect();
    write(dir, "graph.json", &json!({ "items": items }).to_string());
    for f in ["a.rs", "shared.rs", "both.rs", "missed.rs", "rules.txt"] {
        write(dir, f, "one\n");
    }
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    identity(dir);
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
    hook(dir);
}

/// The pre-commit hook a project's own hooks would run.
fn hook(dir: &Path) {
    let bin = env!("CARGO_BIN_EXE_shuyi-crew").replace('\\', "/");
    let hooks = dir.join(".git").join("hooks");
    fs::create_dir_all(&hooks).unwrap_or_else(|e| panic!("{e}"));
    write(
        &hooks,
        "pre-commit",
        &format!("#!/bin/sh\nexec \"{bin}\" claim --staged\n"),
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(hooks.join("pre-commit"), fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("{e}"));
    }
}

/// A worktree of `main` beside it on branch `branch`, its run started on
/// `item`.
fn run(main: &Path, branch: &str, item: &str) -> PathBuf {
    let path = main.with_file_name(format!(
        "{}-{branch}",
        main.file_name()
            .map_or_else(String::new, |n| n.to_string_lossy().into_owned())
    ));
    let _ = fs::remove_dir_all(&path);
    git(
        main,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            branch,
            &path.to_string_lossy(),
        ],
    );
    ok(&path, &["journal", "start", item]);
    path
}

/// Writes `file` in `dir` and commits it: the hook's verdict.
fn commit(dir: &Path, file: &str, text: &str) -> Output {
    write(dir, file, text);
    git(dir, &["add", file]);
    git_out(dir, &["commit", "--quiet", "-m", file])
}

fn events(dir: &Path) -> Vec<Value> {
    ok(dir, &["journal"])
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect()
}

fn of_kind(dir: &Path, kind: &str) -> Vec<Value> {
    events(dir)
        .into_iter()
        .filter(|e| e["kind"] == kind)
        .collect()
}

fn read_id(dir: &Path) -> String {
    let charter = ok(dir, &["charter"]);
    charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no read id in:\n{charter}"))
        .to_owned()
}

/// Acceptance 1, 2, 8 and 9: an intent reaches the run whose footprint
/// names its file and no other; that run's concern holds the sayer's
/// commit until it acks; every answer carries the inbox; and an ack for
/// another worktree's run is refused, naming its worktree.
#[test]
fn an_intent_reaches_its_peer_and_a_concern_holds_the_commit_until_acked() {
    let main = folder("concern/repo");
    project(
        &main,
        &[
            ("0001", &["a.rs"]),
            ("0002", &["shared.rs"]),
            ("0003", &["missed.rs"]),
        ],
    );
    let a = run(&main, "t1", "0001");
    let b = run(&main, "t2", "0002");
    let c = run(&main, "t3", "0003");

    let said = ok_json(
        &a,
        &["say", "shared.rs", "--why", "rewrite its parser", "--json"],
    );
    let to = said["to"].as_array().cloned().unwrap_or_default();
    assert_eq!(to.len(), 1, "{said}");
    assert_eq!(to[0]["run"], "t2");
    assert_eq!(to[0]["why"], "shares path:shared.rs");
    assert!(said["inbox"]["unread"].is_u64(), "{said}");
    let intent = said["id"].as_str().unwrap_or_default().to_owned();

    let inbox = ok(&b, &["inbox"]);
    assert!(
        inbox.contains(&format!("{intent} [{intent}] intent by 0001")),
        "{inbox}"
    );
    assert!(
        inbox.contains("path:shared.rs: rewrite its parser"),
        "{inbox}"
    );
    assert_eq!(ok(&c, &["inbox"]), "nothing unread\n");

    let concern = ok_json(
        &b,
        &[
            "reply",
            &intent,
            "--kind",
            "concern",
            "--why",
            "keep parse() public",
            "--json",
        ],
    );
    assert!(concern["inbox"].is_object(), "{concern}");
    let concern = concern["id"].as_str().unwrap_or_default().to_owned();

    // Run c can't ack for run a.
    let out = crew(
        &c,
        &[
            "reply", &concern, "--kind", "ack", "--as", "t1", "--why", "fine",
        ],
    );
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(
        stderr(&out).contains("a run speaks only for itself"),
        "{out:?}"
    );
    assert!(stderr(&out).contains("-t1`"), "{out:?}");

    let held = commit(&a, "shared.rs", "two\n");
    assert!(!held.status.success(), "{held:?}");
    let why = stderr(&held);
    assert!(why.contains(&concern), "{why}");
    assert!(why.contains("0002 (`t2`)"), "{why}");
    assert!(
        why.contains(&format!("shuyi-crew reply {concern} --kind ack")),
        "{why}"
    );
    git(&a, &["reset", "--quiet"]);
    // A file the concern isn't about commits.
    assert!(commit(&a, "a.rs", "two\n").status.success());

    ok(
        &a,
        &["reply", &concern, "--kind", "ack", "--why", "parse() stays"],
    );
    assert!(commit(&a, "shared.rs", "two\n").status.success());
    // A tell-me holds nothing.
    let more = id_of(&a, &["say", "a.rs", "--why", "w", "--json"]);
    ok(&b, &["reply", &more, "--kind", "tell-me", "--why", "w"]);
    assert!(commit(&a, "a.rs", "three\n").status.success());
    // Each command's answer carries the inbox.
    for args in [
        &["post", "--tag", "progress", "half way", "--json"][..],
        &["choice", "registry:x", "--what", "w", "--json"],
        &["inbox", "--json"],
    ] {
        assert!(ok_json(&a, args)["inbox"].is_object(), "{args:?}");
    }
    let plain = ok(&a, &["post", "plain"]);
    assert!(
        plain
            .lines()
            .last()
            .unwrap_or_default()
            .starts_with("inbox: "),
        "{plain}"
    );
}

/// Acceptance 3, 4, 7, 15 and 20: a run that never said is heard at its
/// first commit, by its claim with its item's id and title (and no
/// intent); the second run to commit a file both footprints missed
/// reaches the first; each pair outside a footprint gets one `Overlap:`
/// line, a file both footprints name none; no overlap pauses a run, and
/// the conductor's pointer holds no peer's text.
#[test]
fn a_claim_is_the_start_signal_and_a_missed_pair_is_an_overlap_line() {
    let main = folder("claim/repo");
    project(
        &main,
        &[
            ("0001", &["a.rs", "both.rs"]),
            ("0002", &["shared.rs", "both.rs"]),
        ],
    );
    let a = run(&main, "t1", "0001");
    let b = run(&main, "t2", "0002");

    assert!(commit(&a, "shared.rs", "a\n").status.success());
    let inbox = ok(&b, &["inbox"]);
    assert!(inbox.contains("claim by `t1` (0001 Title 0001)"), "{inbox}");
    assert!(inbox.contains("path:shared.rs"), "{inbox}");
    assert_eq!(of_kind(&main, "intent"), Vec::<Value>::new());

    assert!(commit(&a, "missed.rs", "a\n").status.success());
    let inbox = ok(&b, &["inbox"]);
    assert!(!inbox.contains("missed.rs"), "{inbox}");
    assert!(commit(&b, "missed.rs", "b\n").status.success());
    let inbox = ok(&a, &["inbox"]);
    assert!(inbox.contains("claim by `t2`"), "{inbox}");
    assert!(inbox.contains("path:missed.rs"), "{inbox}");

    assert!(commit(&b, "shared.rs", "b\n").status.success());
    assert!(commit(&a, "both.rs", "a\n").status.success());
    assert!(commit(&b, "both.rs", "b\n").status.success());
    let lines_a = ok(&a, &["inbox", "--pr-lines"]);
    let lines_b = ok(&b, &["inbox", "--pr-lines"]);
    for (lines, other) in [(&lines_a, "0002"), (&lines_b, "0001")] {
        assert!(
            lines.contains(&format!("Overlap: {other} on path:missed.rs")),
            "{lines}"
        );
        assert!(
            lines.contains(&format!("Overlap: {other} on path:shared.rs")),
            "{lines}"
        );
        assert!(!lines.contains("both.rs"), "{lines}");
        assert_eq!(lines.lines().count(), 2, "{lines}");
    }
    // A typed overlap too: neither it nor a synthesized one pauses a run.
    let intent = id_of(&a, &["say", "a.rs", "--why", "TEXT-OF-A", "--json"]);
    ok(
        &b,
        &["reply", &intent, "--kind", "overlap", "--why", "TEXT-OF-B"],
    );
    let journal = events(&main);
    for e in &journal {
        assert!(!shuyi_crew::conduct::pauses(e, &["t1", "t2"]), "{e}");
    }
    let pointer = ok(&main, &["inbox", "--as", "t1", "--peek", "--pointer"]);
    assert!(
        pointer.contains("`shuyi-crew inbox` prints them"),
        "{pointer}"
    );
    assert!(!pointer.contains("TEXT-OF"), "{pointer}");
    for e in journal.iter().filter(|e| e["kind"] == "reply") {
        let why = e["why"].as_str().unwrap_or_default();
        assert!(!pointer.contains(why), "{pointer}");
    }
}

/// Acceptance 5 and 13: a note reaches the runs on its file and is found
/// by tag; a note of 2,048 bytes is kept whole and a longer one refused;
/// `--peek` answers the same twice within its budget, naming what it cut,
/// and plain reads then mark only what they print.
#[test]
fn notes_are_found_by_tag_and_the_inbox_keeps_its_budget() {
    let main = folder("notes/repo");
    project(&main, &[("0001", &["a.rs"]), ("0002", &["shared.rs"])]);
    let a = run(&main, "t1", "0001");
    let b = run(&main, "t2", "0002");

    let id = id_of(
        &a,
        &[
            "post",
            "--on",
            "shared.rs",
            "--tag",
            "progress",
            "parser half done",
            "--json",
        ],
    );
    let tagged = ok(&main, &["journal", "--tag", "progress", "--for", "t2"]);
    assert!(tagged.contains(&format!("\"id\":\"{id}\"")), "{tagged}");
    assert_eq!(ok(&main, &["journal", "--tag", "nothing"]), "");
    assert!(ok(&b, &["inbox", "--peek"]).contains("#progress: parser half done"));

    let whole = "x".repeat(2048);
    ok(&a, &["post", "--on", "shared.rs", &whole]);
    let long = crew(&a, &["post", "--on", "shared.rs", &"x".repeat(2049)]);
    assert!(!long.status.success());
    assert!(stderr(&long).contains("at most 2048 bytes"), "{long:?}");
    assert!(
        of_kind(&main, "note")
            .iter()
            .any(|n| n["text"] == whole.as_str())
    );
    for n in 0..3 {
        ok(&a, &["post", "--on", "shared.rs", &format!("short {n}")]);
    }
    let first = ok(&b, &["inbox", "--peek", "--budget", "1000"]);
    assert_eq!(first, ok(&b, &["inbox", "--peek", "--budget", "1000"]));
    let cut = first.lines().last().unwrap_or_default();
    assert!(cut.starts_with("4 more unread from E"), "{first}");
    assert!(first.len() <= 1000 + cut.len() + 1, "{first}");
    assert_eq!(ok(&b, &["inbox", "--budget", "1000"]), first);
    let rest = ok(&b, &["inbox"]);
    assert!(rest.contains("short 2"), "{rest}");
    assert!(!rest.contains("parser half done"), "{rest}");
    assert_eq!(ok(&b, &["inbox"]), "nothing unread\n");

    // A sub-agent's note is its parent run's: `journal --for` lists it as
    // the parent's own.
    let child = main.with_file_name("repo-t1-child");
    let _ = fs::remove_dir_all(&child);
    git(
        &main,
        &[
            "worktree",
            "add",
            "--quiet",
            "-b",
            "t1-child",
            &child.to_string_lossy(),
        ],
    );
    ok(&child, &["journal", "start", "0001", "--parent", "t1"]);
    let id = id_of(&child, &["post", "from the sub-agent", "--json"]);
    let notes = of_kind(&main, "note");
    let note = notes.iter().find(|n| n["id"] == id.as_str());
    assert_eq!(note.map(|n| n["run"].clone()), Some(json!("t1")));
    let mine = ok(&main, &["journal", "--for", "t1", "--kind", "note"]);
    assert!(mine.contains(&format!("\"id\":\"{id}\"")), "{mine}");
}

/// Acceptance 6, 10 and 11: an agreement writes no planner edge; when its
/// owner's claim goes stale before it lands, only the first live agreer
/// gets the build choice and the other's agreement moves to it; and a
/// landed owner closes its agreement, so its later release sends none.
#[test]
fn an_agreement_is_ownership_and_moves_to_the_first_agreer_when_its_owner_goes() {
    let main = folder("agree/repo");
    project(
        &main,
        &[
            ("0001", &["shared.rs"]),
            ("0002", &["shared.rs"]),
            ("0003", &["shared.rs"]),
            ("0004", &["shared.rs"]),
        ],
    );
    let o = run(&main, "t1", "0001");
    let b = run(&main, "t2", "0002");
    let c = run(&main, "t3", "0003");
    assert!(commit(&o, "shared.rs", "o\n").status.success());
    let intent = id_of(&o, &["say", "shared.rs", "--why", "a new trait", "--json"]);
    for side in [&b, &c] {
        let ack = read_id(side);
        ok(
            side,
            &[
                "agree",
                &intent,
                "--owner",
                "t1",
                "--shape",
                "trait Parse",
                "--ack",
                &ack,
            ],
        );
    }
    // No planner edge: the plan reads a `refused` event as one, and an
    // agreement writes none.
    assert_eq!(of_kind(&main, "refused"), Vec::<Value>::new());
    // The owner goes: its worktree removed, the watcher lets it go.
    git(
        &main,
        &["worktree", "remove", "--force", &o.to_string_lossy()],
    );
    ok(&main, &["watch", "--once"]);
    let inbox_b = ok(&b, &["inbox"]);
    let inbox_c = ok(&c, &["inbox"]);
    assert!(
        inbox_b.contains("`t2` now builds the shared piece"),
        "{inbox_b}"
    );
    assert!(!inbox_c.contains("now builds"), "{inbox_c}");
    assert!(inbox_c.contains("`t3`'s agreement on"), "{inbox_c}");
    let choices = of_kind(&main, "choice");
    assert_eq!(
        choices.iter().filter(|c| c["owner"] == "t2").count(),
        1,
        "{choices:?}"
    );
    // Settled once: another read writes no second hand-over.
    ok(&b, &["inbox"]);
    assert_eq!(of_kind(&main, "choice").len(), choices.len());

    // A landed owner closes its agreement.
    let d = run(&main, "t4", "0004");
    let intent = id_of(&b, &["say", "shared.rs", "--why", "again", "--json"]);
    let ack = read_id(&d);
    ok(
        &d,
        &[
            "agree", &intent, "--owner", "t2", "--shape", "w", "--ack", &ack,
        ],
    );
    ok(&b, &["journal", "finish", "0002", "landed"]);
    ok(&b, &["release"]);
    ok(&d, &["inbox"]);
    assert_eq!(of_kind(&main, "choice").len(), choices.len());
}

/// Acceptance 14: after `watch --once`, each run of a conflicting pair
/// reads it, naming the other's item and the paths; a third run nothing.
#[test]
fn a_conflict_reaches_its_two_runs() {
    let main = folder("conflict/repo");
    project(
        &main,
        &[
            ("0001", &["a.rs"]),
            ("0002", &["a.rs"]),
            ("0003", &["missed.rs"]),
        ],
    );
    let a = run(&main, "t1", "0001");
    let b = run(&main, "t2", "0002");
    let c = run(&main, "t3", "0003");
    assert!(commit(&a, "a.rs", "from a\n").status.success());
    assert!(commit(&b, "a.rs", "from b\n").status.success());
    ok(&main, &["watch", "--once"]);
    let inbox_a = ok(&a, &["inbox"]);
    assert!(
        inbox_a.contains("conflict of 0001 (`t1`) and 0002 (`t2`) on a.rs"),
        "{inbox_a}"
    );
    assert!(ok(&b, &["inbox"]).contains("conflict of"));
    assert!(!ok(&c, &["inbox"]).contains("conflict"));
}

/// Acceptance 16: a commit of an exclusive resource another run holds,
/// outside a footprint, is an overlap for both runs, once; and so is its
/// path, which both write (ticket 0151: the commit is made).
#[test]
fn a_refused_exclusive_claim_is_one_overlap_for_both() {
    let main = folder("refused/repo");
    project_with(
        &main,
        &[("0001", &["rules.txt"]), ("0002", &["a.rs"])],
        true,
    );
    let a = run(&main, "t1", "0001");
    let b = run(&main, "t2", "0002");
    assert!(commit(&a, "rules.txt", "a\n").status.success());
    for n in 0..2 {
        let waits = commit(&b, "rules.txt", &format!("b{n}\n"));
        assert!(waits.status.success(), "{waits:?}");
    }
    let replies = of_kind(&main, "reply");
    let on = |resource: &str| {
        replies
            .iter()
            .filter(|r| r["resources"] == serde_json::json!([resource]))
            .count()
    };
    assert_eq!(
        (on("rules"), on("path:rules.txt"), replies.len()),
        (1, 1, 2),
        "{replies:?}"
    );
    for (run, other) in [(&a, "0002"), (&b, "0001")] {
        assert_eq!(
            ok(run, &["inbox", "--pr-lines"]),
            format!("Overlap: {other} on path:rules.txt\nOverlap: {other} on rules\n")
        );
    }
    // A project's resource id needs no `:`: `--resource` names it, a reply's
    // `--on` matches it, and `journal --on` finds it.
    let said = id_of(&a, &["say", "--resource", "rules", "--why", "w", "--json"]);
    ok(
        &b,
        &[
            "reply", &said, "--kind", "overlap", "--on", "rules", "--why", "w",
        ],
    );
    let found = ok(&main, &["journal", "--on", "rules", "--kind", "reply"]);
    assert_eq!(found.lines().count(), 2, "{found}");
}

/// Acceptance 17: a claim refused by another clone's ref is an overlap
/// for the refused run alone, naming the holder's item; the other clone's
/// journal gets nothing.
#[test]
fn a_refusal_from_another_clone_is_the_refused_runs_overlap_alone() {
    let root = folder("clones");
    let origin = root.join("origin.git");
    let one = root.join("one");
    fs::create_dir_all(one.join("fp")).unwrap_or_else(|e| panic!("{e}"));
    project_with(&one, &[("0001", &["rules.txt"]), ("0002", &["a.rs"])], true);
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
    git(
        &one,
        &["remote", "add", "origin", &origin.to_string_lossy()],
    );
    git(&one, &["push", "--quiet", "origin", "main"]);
    let two = root.join("two");
    git(
        &root,
        &[
            "clone",
            "--quiet",
            &origin.to_string_lossy(),
            &two.to_string_lossy(),
        ],
    );
    identity(&two);
    hook(&two);
    let a = run(&one, "t1", "0001");
    let b = run(&two, "t2", "0002");
    assert!(commit(&a, "rules.txt", "a\n").status.success());
    let waits = commit(&b, "rules.txt", "b\n");
    assert!(waits.status.success(), "{waits:?}");
    assert_eq!(ok(&b, &["inbox", "--pr-lines"]), "Overlap: 0001 on rules\n");
    assert_eq!(of_kind(&one, "reply"), Vec::<Value>::new());
}

/// Acceptance 18: a credential in any free text is refused, naming the
/// field, never repeating the token, and nothing is journaled.
#[test]
fn a_credential_in_any_message_is_refused_and_nothing_written() {
    let main = folder("secret/repo");
    project(&main, &[("0001", &["a.rs"])]);
    let a = run(&main, "t1", "0001");
    let token = format!("ghp_{}", "a1".repeat(18));
    let ack = read_id(&a);
    let before = events(&main).len();
    for (args, field) in [
        (vec!["say", "a.rs", "--why", &token], "`say --why`"),
        (
            vec!["reply", "E1", "--kind", "ack", "--why", &token],
            "`reply --why`",
        ),
        (vec!["choice", "a.rs", "--what", &token], "`choice --what`"),
        (
            vec![
                "agree", "E1", "--owner", "t1", "--shape", &token, "--ack", &ack,
            ],
            "`agree --shape`",
        ),
        (vec!["post", &token], "`post`'s text"),
    ] {
        let out = crew(&a, &args);
        assert!(!out.status.success(), "{args:?}");
        let e = stderr(&out);
        assert!(e.contains(field), "{e}");
        assert!(!e.contains(&token), "{e}");
    }
    assert_eq!(events(&main).len(), before);
}

/// Two runs saying at once: both intents are journaled, each reaching the
/// other.
#[test]
fn two_writers_saying_at_once_both_reach_each_other() {
    let main = folder("threads/repo");
    project(&main, &[("0001", &["shared.rs"]), ("0002", &["shared.rs"])]);
    let a = run(&main, "t1", "0001");
    let b = run(&main, "t2", "0002");
    let handles: Vec<_> = [a.clone(), b.clone()]
        .into_iter()
        .map(|dir| std::thread::spawn(move || ok(&dir, &["say", "shared.rs", "--why", "same"])))
        .collect();
    for h in handles {
        h.join().unwrap_or_else(|_| panic!("a writer panicked"));
    }
    assert_eq!(of_kind(&main, "intent").len(), 2);
    assert!(ok(&a, &["inbox"]).contains("intent by 0002"));
    assert!(ok(&b, &["inbox"]).contains("intent by 0001"));
}

/// `value`, checked against the schema `file`.
fn checked(value: Value, file: &str) -> Value {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("schemas")
        .join(file);
    let schema = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
    let schema: Value = serde_json::from_str(&schema).unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    let errors: Vec<String> = validator
        .iter_errors(&value)
        .map(|e| e.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:?} in {value}");
    value
}

/// Ticket 0167: `status` names its run's unread count, the oldest ref and
/// each thread with the other run, and the pane's snapshot each pair with
/// its unread count both ways; both have none once the inbox is read.
#[test]
fn status_and_the_pane_show_the_unread_messages_until_they_are_read() {
    let main = folder("unread/repo");
    project(
        &main,
        &[
            ("0001", &["a.rs"]),
            ("0002", &["shared.rs"]),
            ("0003", &["missed.rs"]),
        ],
    );
    // The higher item says first: the pair is by its items all the same.
    let b = run(&main, "t2", "0002");
    let a = run(&main, "t1", "0001");
    let c = run(&main, "t3", "0003");
    let status = |dir: &Path| checked(ok_json(dir, &["status", "--json"]), "status.v1.json");
    let threads = || {
        let pane = ok_json(&main, &["status", "--pane", "--json"]);
        checked(pane, "status-pane.v1.json")["threads"].clone()
    };
    assert!(status(&b).get("inbox").is_none());
    assert_eq!(threads(), json!([]));

    // Two unread events, in one thread, from a: the intent reaches b by its
    // footprint alone. The pane runs no project command: its copy is the
    // one a's `say` kept.
    forget_footprints(&main);
    let intent = id_of(&a, &["say", "shared.rs", "--why", "w", "--json"]);
    ok(&a, &["post", "--re", &intent, "--to", "t2", "half way"]);
    assert_eq!(threads(), json!([{"runs": ["0001", "0002"], "unread": 2}]));
    let row = json!({"ref": format!("journal:{intent}"), "run": "t1", "item": "0001", "unread": 2});
    assert_eq!(
        status(&b)["inbox"],
        json!({"unread": 2, "oldest": format!("journal:{intent}"), "threads": [row]})
    );
    let text = ok(&b, &["status"]);
    for line in [
        format!("inbox        2 unread from journal:{intent}: `shuyi-crew inbox`\n"),
        format!("thread       journal:{intent} with 0001 on t1: 2 unread\n"),
    ] {
        assert!(text.contains(&line), "{line}{text}");
    }
    // The run that wrote them, and one they don't reach, have none.
    assert!(status(&a).get("inbox").is_none());
    assert!(status(&c).get("inbox").is_none());
    assert_eq!(threads(), json!([{"runs": ["0001", "0002"], "unread": 2}]));

    // Reading marks b's alone; its answer is then a's to read.
    ok(&b, &["reply", &intent, "--kind", "ack", "--why", "w"]);
    assert_eq!(threads(), json!([{"runs": ["0001", "0002"], "unread": 3}]));
    ok(&b, &["inbox"]);
    assert!(status(&b).get("inbox").is_none());
    assert!(!ok(&b, &["status"]).contains("\ninbox "));
    assert_eq!(status(&a)["inbox"]["threads"][0]["run"], "t2");
    assert_eq!(threads(), json!([{"runs": ["0001", "0002"], "unread": 1}]));
    ok(&a, &["inbox"]);
    assert_eq!(threads(), json!([]));
}

/// Removes the footprints kept for the pane.
fn forget_footprints(main: &Path) {
    let kept = main.join(".git/shuyi-crew/inbox/footprints");
    fs::remove_dir_all(&kept).unwrap_or_else(|e| panic!("{}: {e}", kept.display()));
}

/// Ticket 0167: a first claim is on the pane once the run it reaches has
/// announced itself, before that run reads or says anything: the claimer's
/// hook reads its own footprint alone.
#[test]
fn a_first_claim_is_on_the_pane_of_a_run_that_only_announced() {
    let main = folder("claimed/repo");
    project(&main, &[("0001", &["a.rs"]), ("0002", &["shared.rs"])]);
    let a = run(&main, "t1", "0001");
    let b = run(&main, "t2", "0002");
    ok(&b, &["announce", "0002", "--json"]);
    assert!(commit(&a, "shared.rs", "two\n").status.success());
    let pane = ok_json(&main, &["status", "--pane", "--json"]);
    assert_eq!(
        pane["threads"],
        json!([{"runs": ["0001", "0002"], "unread": 1}])
    );
}
