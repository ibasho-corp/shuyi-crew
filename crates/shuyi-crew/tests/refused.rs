//! A refused claim is recorded and planned (ticket 0016): two worktrees of
//! one clone, and two clones through a bare `origin`, one whose hook
//! refuses the rollback's delete.
//!
//! Each worktree or clone lists its own resources: the project's
//! `resources` command prints `res.json`, an untracked file each writes,
//! so one run claims `x`, another `y`, and a third both.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::{Value, json};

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

/// A fresh read id of the charter.
fn read_id(dir: &Path) -> String {
    let charter = ok(dir, &["charter"]);
    charter
        .lines()
        .find_map(|l| l.strip_prefix("read     "))
        .and_then(|l| l.split_whitespace().next())
        .unwrap_or_else(|| panic!("no read id: {charter}"))
        .to_owned()
}

/// What the commit guard says in `dir`, on standard error: no commit is
/// refused for another run's claim (ticket 0151).
fn guard(dir: &Path) -> String {
    let out = crew(dir, &["claim", "--staged"]);
    assert!(out.status.success(), "{out:?}");
    String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n")
}

/// Gives `dir` the footprints of the runs' items, so no claim says one
/// can't be read.
fn footprints(dir: &Path) {
    for item in ["0001", "0002", "0003", "0004"] {
        let footprint = json!({
            "schema": "shuyi-tickets/footprint/v1", "ticket": item,
            "paths": [{"path": "x.txt", "planned": false, "reasons": []}],
            "resources": [], "lift_words": [],
        });
        write(dir, &format!("fp/{item}.json"), &footprint.to_string());
    }
}

/// `claim --share <resource> --with <item>` in `dir`.
fn share(dir: &Path, resource: &str, item: &str) -> Output {
    let read = read_id(dir);
    let args = ["claim", "--share", resource, "--with", item, "--ack", &read];
    crew(dir, &args)
}

/// The refusal of an agent's claim of `x.txt` in `dir` (and of all its
/// `res.json` lists): its standard error.
fn refused(dir: &Path) -> String {
    let out = crew(dir, &["claim", "x.txt", "--ack", &read_id(dir)]);
    // A refusal exits 3 (ticket 0029).
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    String::from_utf8_lossy(&out.stderr).replace("\r\n", "\n")
}

/// A fresh folder for `name`.
fn folder(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("refused")
        .join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    dir
}

/// The command printing the file `path`.
fn print_file(path: &str) -> String {
    if cfg!(windows) {
        format!("type {}", path.replace('/', "\\"))
    } else {
        format!("cat {path}")
    }
}

/// `command`, then `placeholder` in a comment, so the command names it and
/// ignores its value.
fn ignoring(command: &str, placeholder: &str) -> String {
    if cfg!(windows) {
        format!("{command} & rem {placeholder}")
    } else {
        format!("{command} # {placeholder}")
    }
}

fn identity(dir: &Path) {
    git(dir, &["config", "user.name", "test"]);
    git(dir, &["config", "user.email", "test@example.invalid"]);
    git(dir, &["config", "commit.gpgsign", "false"]);
}

fn write(dir: &Path, file: &str, text: &str) {
    if let Some(parent) = dir.join(file).parent() {
        fs::create_dir_all(parent).unwrap_or_else(|e| panic!("{e}"));
    }
    fs::write(dir.join(file), text).unwrap_or_else(|e| panic!("{e}"));
}

/// A repository on `main` in `dir`: `items` lists `0009` alone (the runs'
/// items are in progress, so not listed), `footprint` prints
/// `fp/<id>.json`, `conflicts` none, and `resources` prints `res.json`.
fn project(dir: &Path) {
    let ron = format!(
        "(\n    version: 1,\n    commands: (\n        items: {:?},\n        \
         footprint: {:?},\n        conflicts: {:?},\n        resources: Some({:?}),\n        \
         checks: [],\n    ),\n    session: Some((cores: 1, memory_mib: 1, disk_mib: 1)),\n)\n",
        print_file("items.txt"),
        print_file("fp/{id}.json"),
        ignoring(&print_file("conflicts.json"), "{ids}"),
        print_file("res.json"),
    );
    write(dir, "shuyi-crew.ron", &ron);
    write(dir, "items.txt", "0009\n");
    write(dir, "conflicts.json", &json!({"pairs": []}).to_string());
    write(
        dir,
        "fp/0009.json",
        &json!({
            "schema": "shuyi-tickets/footprint/v1", "ticket": "0009",
            "paths": [{"path": "z.txt", "planned": false, "reasons": []}],
            "resources": [], "lift_words": [],
        })
        .to_string(),
    );
    write(dir, "x.txt", "x\n");
    write(dir, "y.txt", "y\n");
    write(dir, ".gitignore", "res.json\n");
    git(dir, &["init", "--quiet", "--initial-branch=main"]);
    identity(dir);
    git(dir, &["add", "."]);
    git(dir, &["commit", "--quiet", "-m", "start"]);
}

/// Has `dir`'s claims need `resources`, each exclusive, then stages a
/// change to each one's file.
fn wants(dir: &Path, resources: &[&str]) {
    let listed: Vec<Value> = resources
        .iter()
        .map(|r| json!({"id": r, "exclusive": true, "paths": [format!("{r}.txt")]}))
        .collect();
    write(dir, "res.json", &json!({"resources": listed}).to_string());
    for r in resources {
        write(
            dir,
            &format!("{r}.txt"),
            &format!("{r}, by {}\n", dir.display()),
        );
        git(dir, &["add", &format!("{r}.txt")]);
    }
}

/// A worktree of `main_dir` beside it, on a new branch `branch`.
fn worktree(main_dir: &Path, branch: &str) -> PathBuf {
    let path = main_dir.with_file_name(format!("wt-{branch}"));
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

fn events(dir: &Path) -> Vec<Value> {
    ok(dir, &["journal"])
        .lines()
        .map(|l| serde_json::from_str(l).unwrap_or_else(|e| panic!("{e}: {l}")))
        .collect()
}

fn of_kind(events: &[Value], kind: &str) -> Vec<Value> {
    events
        .iter()
        .filter(|e| e["kind"] == kind)
        .cloned()
        .collect()
}

/// `plan --json`, checked against `docs/schemas/plan.v1.json`.
fn plan_json(dir: &Path) -> Value {
    let out = ok(dir, &["plan", "--json", "--agents", "4"]);
    let value: Value = serde_json::from_str(&out).unwrap_or_else(|e| panic!("{e}: {out}"));
    let schema_path =
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/schemas/plan.v1.json");
    let schema: Value =
        serde_json::from_str(&fs::read_to_string(&schema_path).unwrap_or_else(|e| panic!("{e}")))
            .unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    let errors: Vec<String> = validator
        .iter_errors(&value)
        .map(|e| e.to_string())
        .collect();
    assert!(errors.is_empty(), "{errors:?} in {value}");
    value
}

/// The discovered edges of `dir`'s plan, `from → to`, each checked to be
/// coded `discovered`.
fn discovered(dir: &Path) -> Vec<String> {
    let plan = plan_json(dir);
    plan["edges"]
        .as_array()
        .unwrap_or_else(|| panic!("no edges: {plan}"))
        .iter()
        .filter(|e| e["kind"] == "Discovered")
        .map(|e| {
            assert_eq!(e["why"]["code"], "discovered", "{e}");
            format!(
                "{} → {}",
                e["from"].as_str().unwrap_or_default(),
                e["to"].as_str().unwrap_or_default()
            )
        })
        .collect()
}

#[test]
fn a_refusal_is_one_event_and_an_edge_until_its_holder_releases() {
    let main = folder("worktrees/repo");
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    ok(&a, &["journal", "start", "0001"]);
    ok(&b, &["journal", "start", "0002"]);
    footprints(&b);
    wants(&a, &["x"]);
    assert!(ok(&a, &["claim", "--staged"]).contains("claimed  x"));

    wants(&b, &["x"]);
    let e = guard(&b);
    assert!(
        e.contains("x (x.txt) is held exclusively by branch `a`"),
        "{e}"
    );
    assert!(
        e.contains("Recorded: journaled E4: `plan` has the edge 0001 → 0002"),
        "{e}"
    );
    let journal = events(&main);
    let refusals = of_kind(&journal, "refused");
    assert_eq!(refusals.len(), 1, "{journal:?}");
    assert_eq!(refusals[0]["branch"], "b");
    assert_eq!(refusals[0]["holder_branch"], "a");
    assert_eq!(refusals[0]["holder_item"], "0001");
    assert_eq!(refusals[0]["resources"], json!(["x"]));
    let claims = of_kind(&journal, "claim");
    assert_eq!(claims.len(), 2, "{claims:?}");
    assert_eq!(
        claims[1]["resources"],
        json!(["path:x.txt"]),
        "all but what `a` holds"
    );
    // From the holder's item to the refused run's: 0002 waits.
    assert_eq!(discovered(&main), ["0001 → 0002"]);
    let plan = plan_json(&main);
    let edge = plan["edges"]
        .as_array()
        .and_then(|e| e.iter().find(|e| e["kind"] == "Discovered"))
        .unwrap_or_else(|| panic!("no discovered edge: {plan}"));
    assert_eq!(
        edge["why"]["line"], "0002 waits: x held exclusively by 0001",
        "its why names the resource and its holder"
    );

    // Again: no new event, and nothing said. A claim of its own is
    // refused, and names the event there.
    assert_eq!(guard(&b), "");
    let e = refused(&b);
    assert!(e.contains("Recorded: already journaled as E4: "), "{e}");
    assert_eq!(of_kind(&events(&main), "refused").len(), 1);

    ok(&a, &["release"]);
    assert_eq!(discovered(&main), Vec::<String>::new());
    assert!(ok(&b, &["claim", "--staged"]).contains("claimed  x"));
}

#[test]
fn two_holders_are_two_events_and_two_edges_each_gone_with_its_holder() {
    let main = folder("two-holders/repo");
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    let c = worktree(&main, "c");
    for (dir, item) in [(&a, "0001"), (&b, "0002"), (&c, "0003")] {
        ok(dir, &["journal", "start", item]);
    }
    wants(&a, &["x"]);
    ok(&a, &["claim", "--staged"]);
    wants(&c, &["y"]);
    ok(&c, &["claim", "--staged"]);

    wants(&b, &["x", "y"]);
    let e = refused(&b);
    assert!(e.contains("held exclusively by branch `a`"), "{e}");
    assert!(e.contains("held exclusively by branch `c`"), "{e}");
    let refusals = of_kind(&events(&main), "refused");
    let holders: Vec<&str> = refusals
        .iter()
        .filter_map(|r| r["holder_branch"].as_str())
        .collect();
    assert_eq!(holders, ["a", "c"]);
    assert_eq!(discovered(&main), ["0001 → 0002", "0003 → 0002"]);

    ok(&a, &["release"]);
    assert_eq!(discovered(&main), ["0003 → 0002"]);
    ok(&c, &["release"]);
    assert_eq!(discovered(&main), Vec::<String>::new());
}

/// A bare `origin` in `root` and two clones of it, `one` on branch `a` and
/// `two` on branch `b`.
fn clones(root: &Path) -> (PathBuf, PathBuf, PathBuf) {
    let origin = root.join("origin.git");
    let one = root.join("one");
    fs::create_dir_all(&one).unwrap_or_else(|e| panic!("{e}"));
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
    project(&one);
    git(
        &one,
        &["remote", "add", "origin", &origin.to_string_lossy()],
    );
    git(&one, &["push", "--quiet", "origin", "main"]);
    git(
        root,
        &["clone", "--quiet", &origin.to_string_lossy(), "two"],
    );
    let two = root.join("two");
    identity(&two);
    git(&one, &["switch", "--quiet", "-c", "a"]);
    git(&two, &["switch", "--quiet", "-c", "b"]);
    (origin, one, two)
}

fn claim_refs(dir: &Path) -> Vec<String> {
    git(
        dir,
        &["ls-remote", "origin", "refs/shuyi-crew/claims/res/*"],
    )
    .lines()
    .filter_map(|l| l.split('\t').nth(1).map(str::to_owned))
    .collect()
}

#[test]
fn another_clones_holder_item_is_read_from_its_ref() {
    let root = folder("clones-item");
    let (_, one, two) = clones(&root);
    ok(&one, &["journal", "start", "0001"]);
    wants(&one, &["x"]);
    ok(&one, &["claim", "--staged"]);

    ok(&two, &["journal", "start", "0002"]);
    wants(&two, &["x"]);
    let e = refused(&two);
    assert!(
        e.contains("held exclusively by branch `a` in another clone"),
        "{e}"
    );
    let refusals = of_kind(&events(&two), "refused");
    assert_eq!(refusals.len(), 1);
    assert_eq!(refusals[0]["holder_item"], "0001");
    assert_eq!(refusals[0]["refs"][0]["name"], claim_refs(&two)[0]);
    assert_eq!(discovered(&two), ["0001 → 0002"]);
    // A second refusal on the same ref journals nothing.
    refused(&two);
    assert_eq!(of_kind(&events(&two), "refused").len(), 1);

    // Its ref gone from origin, the refusal is closed.
    ok(&one, &["release"]);
    assert_eq!(discovered(&two), Vec::<String>::new());
}

#[test]
fn a_ref_with_no_item_line_draws_no_edge_and_names_its_branch() {
    let root = folder("clones-no-item");
    let (_, one, two) = clones(&root);
    // A run with no start: its ref has no `Item:` line, as an older
    // version's.
    wants(&one, &["x"]);
    ok(&one, &["claim", "--staged"]);

    write(&two, "items.txt", "0002\n0009\n");
    write(
        &two,
        "fp/0002.json",
        &json!({
            "schema": "shuyi-tickets/footprint/v1", "ticket": "0002",
            "paths": [{"path": "x.txt", "planned": false, "reasons": []}],
            "resources": [], "lift_words": [],
        })
        .to_string(),
    );
    ok(&two, &["journal", "start", "0002"]);
    wants(&two, &["x"]);
    let e = refused(&two);
    assert!(e.contains("branch `a`'s item isn't known here"), "{e}");
    let refusals = of_kind(&events(&two), "refused");
    assert_eq!(refusals.len(), 1);
    assert_eq!(refusals[0].get("holder_item"), None, "{refusals:?}");

    // Its session over, 0002 is offered again, and held naming `a`.
    ok(
        &two,
        &[
            "journal",
            "finish",
            "0002",
            "ended-unfinished",
            "--why",
            "refused",
        ],
    );
    assert_eq!(discovered(&two), Vec::<String>::new());
    let plan = plan_json(&two);
    let held = plan["held"]
        .as_array()
        .and_then(|h| h.iter().find(|h| h["item"] == "0002"))
        .unwrap_or_else(|| panic!("0002 isn't held: {plan}"));
    assert_eq!(held["why"]["code"], "discovered");
    assert_eq!(
        held["why"]["line"],
        "0002 waits: blocked on branch `a` (its item unknown here)"
    );
}

/// Has `origin` refuse every deletion of a claim ref.
fn refuse_deletes(origin: &Path) {
    let hook = origin.join("hooks/update");
    fs::write(
        &hook,
        "#!/bin/sh\n\
         case \"$1\" in refs/shuyi-crew/claims/*)\n  \
         case \"$3\" in *[!0]*) ;; *) echo 'no deleting claims here' >&2; exit 1;; esac;;\n\
         esac\nexit 0\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt as _;
        fs::set_permissions(&hook, fs::Permissions::from_mode(0o755))
            .unwrap_or_else(|e| panic!("{e}"));
    }
}

/// `b`, in `two`, pushes a ref for `x`, is refused `y` by `a`'s ref, and
/// can't take `x`'s back: the refusal names it. Returns `x`'s ref.
fn left_on_origin(root: &Path) -> (PathBuf, PathBuf, PathBuf, String) {
    let (origin, one, two) = clones(root);
    ok(&one, &["journal", "start", "0001"]);
    wants(&one, &["y"]);
    ok(&one, &["claim", "--staged"]);
    let y = claim_refs(&one);
    assert_eq!(y.len(), 1);

    refuse_deletes(&origin);
    ok(&two, &["journal", "start", "0002"]);
    wants(&two, &["x", "y"]);
    let e = refused(&two);
    let x: Vec<String> = claim_refs(&two)
        .into_iter()
        .filter(|r| *r != y[0])
        .collect();
    assert_eq!(x.len(), 1, "x's ref is left on origin");
    let x = x[0].clone();
    assert!(e.contains(&format!("Left on origin: {x} (x)")), "{e}");
    assert!(
        e.contains(
            "this branch's next claim of x takes it as its claim, and its release deletes it"
        ),
        "{e}"
    );
    assert!(e.contains("needs the user's release of branch `b`"), "{e}");
    assert!(!e.contains("--force"), "{e}");
    assert!(
        e.contains("held exclusively by branch `a` in another clone"),
        "{e}"
    );
    fs::remove_file(origin.join("hooks/update")).unwrap_or_else(|e| panic!("{e}"));
    (origin, one, two, x)
}

#[test]
fn a_ref_the_rollback_left_is_named_and_the_next_claim_of_it_adopts_it() {
    let root = folder("left-adopted");
    let (_, _, two, x) = left_on_origin(&root);
    git(&two, &["reset", "--quiet"]);
    wants(&two, &["x"]);
    assert!(ok(&two, &["claim", "--staged"]).contains("claimed  x"));
    assert!(claim_refs(&two).contains(&x));
    ok(&two, &["release"]);
    assert!(!claim_refs(&two).contains(&x), "its release deletes it");
}

#[test]
fn a_ref_the_rollback_left_outlives_its_run_until_the_users_release() {
    let root = folder("left-released");
    let (_, one, two, x) = left_on_origin(&root);
    // Its own release frees only what this clone stored.
    ok(&two, &["release"]);
    assert!(claim_refs(&two).contains(&x));
    // With 0015, a branch with refs on origin and no claim here is a run
    // whose liveness can't be read: the plain release keeps the ref.
    let out = crew(&one, &["release", "--holder", "b"]);
    // A refusal exits 3 (ticket 0029).
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    let e = String::from_utf8_lossy(&out.stderr);
    assert!(e.contains("liveness can't be read here"), "{e}");
    assert!(claim_refs(&one).contains(&x));
    // The user's forced release, with its reason, deletes it.
    ok(
        &one,
        &["release", "--holder", "b", "--force", "--why", "b is over"],
    );
    assert!(!claim_refs(&one).contains(&x));
}

// ---- A claim holds a landing, not a commit (ticket 0151) ------------------

/// `a` (0001) holds `x`, and `b` (0002) has a commit that wrote it, made
/// with no guard, as one made before `a`'s claim. Returns the main
/// checkout, `a` and `b`.
fn holder_and_writer(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let main = folder(&format!("{name}/repo"));
    project(&main);
    let a = worktree(&main, "a");
    let b = worktree(&main, "b");
    ok(&a, &["journal", "start", "0001"]);
    ok(&b, &["journal", "start", "0002"]);
    footprints(&a);
    footprints(&b);
    wants(&b, &["x"]);
    git(&b, &["commit", "--quiet", "-m", "x, before the claim"]);
    wants(&a, &["x"]);
    ok(&a, &["claim", "--staged"]);
    (main, a, b)
}

#[test]
fn a_branch_that_wrote_a_held_resource_commits_other_paths_and_it_and_waits_once() {
    let (main, _a, b) = holder_and_writer("commits");
    // Another path, `res.json` naming no resource for it: made, unsaid.
    write(&b, "res.json", &json!({"resources": []}).to_string());
    write(&b, "y.txt", "y, by b\n");
    git(&b, &["add", "y.txt"]);
    assert_eq!(guard(&b), "");
    git(&b, &["commit", "--quiet", "-m", "y"]);
    assert_eq!(of_kind(&events(&main), "refused").len(), 0);

    // The held resource itself, with a free one: made, the free one
    // claimed, the wait said and journaled.
    wants(&b, &["x", "y"]);
    write(&b, "x.txt", "x, by b again\n");
    git(&b, &["add", "x.txt"]);
    let said = guard(&b);
    assert!(said.contains("this branch now waits"), "{said}");
    assert!(
        said.contains("it can't land before that run does"),
        "{said}"
    );
    assert!(said.contains("claim --share <resource>"), "{said}");
    assert!(!said.contains("--force"), "{said}");
    git(&b, &["commit", "--quiet", "-m", "x and y"]);
    let claims = fs::read_to_string(main.join(".git/shuyi-crew/claims.ron"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(claims.matches("resource: \"x\"").count(), 1, "{claims}");
    assert!(claims.contains("resource: \"y\""), "{claims}");

    // Once per resource and holder.
    write(&b, "x.txt", "x, by b, a third time\n");
    git(&b, &["add", "x.txt"]);
    assert_eq!(guard(&b), "");
    let refusals = of_kind(&events(&main), "refused");
    assert_eq!(refusals.len(), 1, "{refusals:?}");
    assert_eq!(refusals[0]["resources"], json!(["x"]));
    assert_eq!(refusals[0]["branch"], "b");
}

#[test]
fn a_shared_resource_refuses_neither_run_until_one_lets_go() {
    let (main, a, b) = holder_and_writer("shares");
    write(&b, "x.txt", "x, by b again\n");
    git(&b, &["add", "x.txt"]);
    assert!(guard(&b).contains("this branch now waits"));
    assert_eq!(discovered(&main), ["0001 → 0002"]);

    let out = share(&a, "x", "0002");
    assert!(out.status.success(), "{out:?}");
    let shares = of_kind(&events(&main), "share");
    assert_eq!(shares.len(), 1);
    assert_eq!(shares[0]["resources"], json!(["x"]));
    assert_eq!(shares[0]["holder"], "a");
    assert_eq!(shares[0]["with"], "b");
    assert_eq!(shares[0]["with_item"], "0002");
    // The wait is over, `b` hears of it, and a second share says nothing
    // new.
    assert_eq!(discovered(&main), Vec::<String>::new());
    let inbox = ok(&b, &["inbox"]);
    assert!(inbox.contains("share by 0001"), "{inbox}");
    assert!(inbox.contains("on x"), "{inbox}");
    let out = share(&a, "x", "0002");
    assert!(out.status.success(), "{out:?}");
    assert_eq!(of_kind(&events(&main), "share").len(), 1);

    // Both hold it: neither's claim or check is refused, a third run's is.
    for dir in [&a, &b] {
        assert_eq!(guard(dir), "");
        ok(dir, &["claim", "x.txt", "--ack", &read_id(dir)]);
        ok(dir, &["claim", "--check", "x.txt"]);
    }
    let c = worktree(&main, "c");
    ok(&c, &["journal", "start", "0003"]);
    wants(&c, &["x"]);
    let e = refused(&c);
    assert!(e.contains("held exclusively by branch `a`"), "{e}");
    assert!(e.contains("held exclusively by branch `b`"), "{e}");

    // `a` lets go: `b` still holds it, against `a` too.
    ok(&a, &["release"]);
    let e = refused(&a);
    assert!(e.contains("held exclusively by branch `b`"), "{e}");
    assert_eq!(guard(&b), "");
}

#[test]
fn only_a_holder_shares_and_only_with_another_open_run() {
    let (main, a, b) = holder_and_writer("no-share");
    let refused = |dir: &Path, resource: &str, item: &str, why: &str| {
        let out = share(dir, resource, item);
        assert_eq!(out.status.code(), Some(3), "{out:?}");
        let e = String::from_utf8_lossy(&out.stderr);
        assert!(e.contains(why), "{e}");
    };
    refused(&b, "x", "0001", "`b` doesn't hold x");
    refused(&a, "y", "0002", "`a` doesn't hold y");
    refused(&a, "x", "0007", "0007 has no open run in this clone");
    refused(&a, "x", "0001", "this branch's own item");
    assert_eq!(of_kind(&events(&main), "share").len(), 0);
    // It is an agent's choice, so it quotes a read id.
    let out = crew(&a, &["claim", "--share", "x", "--with", "0002"]);
    assert!(!out.status.success(), "{out:?}");
    assert_eq!(of_kind(&events(&main), "share").len(), 0);
}

#[test]
fn a_shared_resources_ref_is_the_sharers_and_the_others_once_it_lets_go() {
    let root = folder("share-origin");
    let (_, one, two) = clones(&root);
    ok(&one, &["journal", "start", "0001"]);
    wants(&one, &["x"]);
    ok(&one, &["claim", "--staged"]);
    let d = worktree(&one, "d");
    ok(&d, &["journal", "start", "0004"]);
    assert!(share(&one, "x", "0004").status.success());
    footprints(&d);
    footprints(&two);
    wants(&d, &["x"]);
    // One ref, and no warning that another clone took it.
    assert_eq!(guard(&d), "");
    assert_eq!(claim_refs(&one).len(), 1);
    ok(&one, &["release"]);
    assert_eq!(claim_refs(&one).len(), 0);
    assert_eq!(guard(&d), "");
    assert_eq!(claim_refs(&one).len(), 1);
    // Another clone's run waits for it, and is said so once.
    ok(&two, &["journal", "start", "0002"]);
    wants(&two, &["x", "y"]);
    let said = guard(&two);
    assert!(
        said.contains("held exclusively by branch `d` in another clone"),
        "{said}"
    );
    assert_eq!(guard(&two), "");
    assert_eq!(of_kind(&events(&two), "refused").len(), 1);
    assert_eq!(claim_refs(&two).len(), 2, "`y` is its own");
}
