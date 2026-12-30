//! The preview of a sign-off item (ticket 0166, `docs/land.md`, *The
//! user's look*): `land` shows the change itself once its pull request is
//! green, one item at a time, and the user's yes or no takes it down.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use serde_json::Value;

use super::*;

/// Shuyi Studio's folder on `main`, by path.
const MAINS: [(&str, &str); 3] = [
    (".claude-plugin/plugin.json", r#"{"name":"shuyi-studio"}"#),
    ("hooks/pane.txt", "main's\n"),
    ("hooks/old.txt", "old\n"),
];

/// A file of the mod folder that is the harness's, not git's.
const HARNESS: (&str, &str) = ("tsconfig.json", "{}\n");

fn write(path: &Path, text: &str) {
    let dir = path.parent().unwrap_or(path);
    fs::create_dir_all(dir).unwrap_or_else(|e| panic!("{e}"));
    fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
}

/// [`merging`]'s clone and host, in a project landing `to` whose items 0001
/// (branch `a`, started and reported) and 0003 the user signs off, and the
/// folder a chat loads Shuyi Studio from, `main`'s copy of it.
/// `land_preview` is the project's `land.preview`.
fn project(name: &str, to: &str, land_preview: Option<&str>) -> (PathBuf, Host, PathBuf) {
    let (one, host) = merging(name, to, true);
    git(&one, &["switch", "--quiet", "main"]);
    let print = if cfg!(windows) { "type" } else { "cat" };
    let mut ron = read(&one, "shuyi-crew.ron").replacen(
        "        checks:",
        &format!("        graph: Some(\"{print} graph.json\"),\n        checks:"),
        1,
    );
    if let Some(line) = land_preview {
        ron = ron.replacen(
            "    land: (\n",
            &format!("    land: (\n        preview: Some({line:?}),\n"),
            1,
        );
    }
    write(
        &one.join("graph.json"),
        r#"{"items":[{"id":"0001","human":"sign-off"},{"id":"0003","human":"sign-off"}]}"#,
    );
    let live = one.with_file_name("live-mod");
    for (path, text) in MAINS {
        write(&one.join("studio").join(path), text);
        write(&live.join(path), text);
    }
    write(&live.join(HARNESS.0), HARNESS.1);
    git(&one, &["add", "."]);
    commit_file(&one, "shuyi-crew.ron", &ron);
    git(&one, &["push", "--quiet", "origin", "main"]);
    git(&one, &["switch", "--quiet", "a"]);
    git(&one, &["rebase", "--quiet", "origin/main"]);
    ok(&one, &["preview", "--mod", &live.to_string_lossy()]);
    // The pane shows a course's items only: one of both, as `course`
    // journals it.
    let journal = one.join(".git/shuyi-crew/journal.jsonl");
    let have = fs::read_to_string(&journal).unwrap_or_else(|e| panic!("{e}"));
    let course = serde_json::json!({"v": 1, "id": format!("E{}", have.lines().count() + 1),
        "at": 1, "branch": "main", "head": null, "kind": "course", "goal": "both",
        "items": ["0001", "0003"], "fill": false});
    write(&journal, &format!("{have}{course}\n"));
    (one, host, live)
}

/// The studio change of `branch`: a file changed, one added, one removed.
fn change_studio(clone: &Path, branch: &str) {
    write(
        &clone.join("studio/hooks/pane.txt"),
        &format!("{branch}'s\n"),
    );
    write(&clone.join(format!("studio/hooks/{branch}.txt")), branch);
    let old = clone.join("studio/hooks/old.txt");
    if old.exists() {
        fs::remove_file(old).unwrap_or_else(|e| panic!("{e}"));
    }
    git(clone, &["add", "--all"]);
    git(clone, &["commit", "--quiet", "-m", branch]);
}

/// A second item, 0003 on branch `b`, that adds the studio file `b.txt`.
fn second(clone: &Path) {
    git(clone, &["switch", "--quiet", "-c", "b", "origin/main"]);
    write(&clone.join("studio/hooks/b.txt"), "b");
    git(clone, &["add", "--all"]);
    git(clone, &["commit", "--quiet", "-m", "b"]);
    started(clone, "0003");
}

/// Every file of the mod folder, with its text.
fn files(live: &Path) -> Vec<(String, String)> {
    fn walk(root: &Path, dir: &Path, all: &mut Vec<(String, String)>) {
        for entry in fs::read_dir(dir).unwrap_or_else(|e| panic!("{e}")) {
            let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
            if path.is_dir() {
                walk(root, &path, all);
            } else {
                let name = path.strip_prefix(root).unwrap_or(&path);
                let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
                all.push((name.to_string_lossy().replace('\\', "/"), text));
            }
        }
    }
    let mut all = Vec::new();
    walk(live, live, &mut all);
    all.sort();
    all
}

/// Asserts the mod folder is `main`'s, as it was before any preview.
fn is_mains(live: &Path) {
    let mut all: Vec<(String, String)> = MAINS
        .iter()
        .chain([&HARNESS])
        .map(|(p, t)| ((*p).to_owned(), (*t).to_owned()))
        .collect();
    all.sort();
    assert_eq!(files(live), all);
}

fn has(live: &Path, path: &str) -> bool {
    live.join("hooks").join(path).exists()
}

/// `land <item>` in `clone`, on `branch`, is held for the user: what it says.
fn held(clone: &Path, branch: &str, item: &str) -> String {
    git(clone, &["switch", "--quiet", branch]);
    let out = crew(clone, &["land", item]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    stderr(&out)
}

/// Pushes `item`, green at once in the fixture.
fn pushed(clone: &Path, branch: &str, item: &str) {
    git(clone, &["switch", "--quiet", branch]);
    ok(clone, &["land", item]);
}

/// The item's previews in the journal: each one's action and `why`.
fn previews(clone: &Path, item: &str) -> Vec<(String, String)> {
    let text = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    of_kind(clone, "preview", item)
        .iter()
        .map(|e| (text(&e["action"]), text(&e["why"])))
        .collect()
}

fn actions(clone: &Path, item: &str) -> Vec<String> {
    previews(clone, item).into_iter().map(|(a, _)| a).collect()
}

/// The item's run in the pane's snapshot: its state and its preview.
fn in_the_pane(clone: &Path, item: &str) -> (Value, Value) {
    let snapshot: Value = serde_json::from_str(&ok(clone, &["status", "--pane", "--json"]))
        .unwrap_or_else(|e| panic!("{e}"));
    let runs = snapshot["runs"].as_array().cloned().unwrap_or_default();
    let run = runs
        .iter()
        .find(|r| r["item"] == item)
        .unwrap_or_else(|| panic!("no run of {item}: {snapshot:#}"));
    (run["state"].clone(), run["preview"].clone())
}

/// Green and in its turn, a studio change is in the mod folder, merged with
/// what landed since its fork, and the pane says to look; the yes puts
/// `main`'s back, and the item lands with nobody asked to merge it.
#[test]
fn a_studio_change_is_loaded_and_the_users_yes_puts_mains_back_and_lands_it() {
    for (name, to) in [("preview/yes", SIDE_BY_SIDE), ("preview/yes-turn", IN_TURN)] {
        let (one, host, live) = project(name, to, None);
        change_studio(&one, "a");
        main_moves(&one, "studio/hooks/since.txt", "since");
        pushed(&one, "a", "0001");
        is_mains(&live);
        let said = held(&one, "a", "0001");
        assert!(
            said.contains("0001 needs the user: its change is in the studio pane"),
            "{said}"
        );
        assert!(said.contains("no list to check"), "{said}");
        assert_eq!(read(&live, "hooks/pane.txt"), "a's\n");
        assert!(has(&live, "a.txt") && has(&live, "since.txt") && !has(&live, "old.txt"));
        assert_eq!(read(&live, HARNESS.0), HARNESS.1);
        let (state, preview) = in_the_pane(&one, "0001");
        assert_eq!(state, "needs-you");
        assert_eq!(preview, serde_json::json!({"state": "loaded", "url": null}));
        // Asked again, it stays as it is.
        held(&one, "a", "0001");
        assert_eq!(actions(&one, "0001"), ["loaded"]);

        ok(&one, &["sign-off", "0001", "--branch", "a"]);
        is_mains(&live);
        assert_eq!(actions(&one, "0001"), ["loaded", "restored"]);
        assert!(ok(&one, &["land", "0001"]).contains("merged"));
        assert_eq!(host.merges(), 1);
    }
}

/// Ticket 0262: a studio change that changes Shuyi Crew too is shown with
/// the studio alone, and the hold says that the chat's Crew is the old one.
#[test]
fn a_studio_change_that_needs_a_new_crew_says_the_chat_runs_the_old_one() {
    let (one, _host, _live) = project("preview/crew", SIDE_BY_SIDE, None);
    git(&one, &["switch", "--quiet", "main"]);
    let ron = read(&one, "shuyi-crew.ron");
    let end = ron.rfind(')').unwrap_or_else(|| panic!("{ron}"));
    let crew =
        "    crew: Some((path: \"none/crew\", sources: [\"crates\"], build: \"make crew\")),\n";
    commit_file(
        &one,
        "shuyi-crew.ron",
        &format!("{}{crew}{}", &ron[..end], &ron[end..]),
    );
    git(&one, &["push", "--quiet", "origin", "main"]);
    git(&one, &["switch", "--quiet", "a"]);
    git(&one, &["rebase", "--quiet", "origin/main"]);
    change_studio(&one, "a");
    pushed(&one, "a", "0001");
    let said = held(&one, "a", "0001");
    assert!(said.contains("in the studio pane"), "{said}");
    assert!(!said.contains("changes Shuyi Crew too"), "{said}");

    write(&one.join("crates/new.rs"), "// new\n");
    git(&one, &["add", "--all"]);
    git(&one, &["commit", "--quiet", "-m", "a new call"]);
    pushed(&one, "a", "0001");
    let said = held(&one, "a", "0001");
    assert!(
        said.contains("0001 changes Shuyi Crew too") && said.contains("`make crew`"),
        "{said}"
    );
}

/// An item whose own branch lists it no more, as one that moved its ticket
/// to done, is still the user's to sign off: the clone's other tree says so.
#[test]
fn an_item_its_own_branch_lists_as_done_is_still_signed_off_by_the_user() {
    let (one, host, live) = project("preview/moved", SIDE_BY_SIDE, None);
    git(&one, &["switch", "--quiet", "main"]);
    let tree = one.with_file_name("tree-a");
    git(
        &one,
        &["worktree", "add", "--quiet", &tree.to_string_lossy(), "a"],
    );
    change_studio(&tree, "a");
    commit_file(&tree, "graph.json", r#"{"items":[{"id":"0003"}]}"#);
    let out = crew(&tree, &["land", "0001"]);
    assert_eq!(out.status.code(), Some(0), "{out:?}");
    assert!(
        stderr(&out).contains("waits for the user's sign-off"),
        "{out:?}"
    );
    assert_eq!(host.merges(), 0);
    let out = crew(&tree, &["land", "0001"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(has(&live, "a.txt"));
}

/// Two green items: the first is loaded, the second waits and is loaded by
/// the next `plan` once the first merged, with the first's change in it.
#[test]
fn the_second_green_item_waits_until_the_first_merged() {
    let (one, host, live) = project("preview/two", SIDE_BY_SIDE, None);
    change_studio(&one, "a");
    second(&one);
    pushed(&one, "a", "0001");
    pushed(&one, "b", "0003");
    held(&one, "a", "0001");
    let said = held(&one, "b", "0003");
    assert!(said.contains("0001 is shown before it"), "{said}");
    crew(&one, &["plan"]);
    assert!(has(&live, "a.txt") && !has(&live, "b.txt"));
    let (state, preview) = in_the_pane(&one, "0003");
    assert_eq!(state, "waiting");
    assert_eq!(preview["state"], "waiting");

    // Signed off, it keeps its turn until it merged.
    ok(&one, &["sign-off", "0001", "--branch", "a"]);
    crew(&one, &["plan"]);
    is_mains(&live);
    git(&one, &["switch", "--quiet", "a"]);
    assert!(ok(&one, &["land", "0001"]).contains("merged"));
    host.set("state", "open");
    crew(&one, &["plan"]);
    assert!(has(&live, "a.txt") && has(&live, "b.txt"), "{live:?}");
    assert_eq!(actions(&one, "0003"), ["waiting", "loaded"]);
    assert_eq!(in_the_pane(&one, "0003").0, "needs-you");
}

/// The user's no puts `main`'s back, holds the item with their reason, and
/// gives the next its turn; a new patch of the item is shown again.
#[test]
fn a_no_puts_mains_back_and_holds_the_item_until_it_changes() {
    let (one, host, live) = project("preview/no", SIDE_BY_SIDE, None);
    change_studio(&one, "a");
    second(&one);
    pushed(&one, "a", "0001");
    pushed(&one, "b", "0003");
    held(&one, "a", "0001");
    held(&one, "b", "0003");
    ok(&one, &["preview", "--decline", "0001", "--why", "too dark"]);
    assert_eq!(actions(&one, "0001"), ["loaded", "declined", "restored"]);
    assert!(!has(&live, "a.txt") && has(&live, "b.txt"));
    let said = held(&one, "a", "0001");
    assert!(said.contains("said no: too dark"), "{said}");
    assert!(!has(&live, "a.txt"));

    ok(&one, &["preview", "--decline", "0003", "--why", "no"]);
    is_mains(&live);
    git(&one, &["switch", "--quiet", "a"]);
    commit_file(&one, "studio/hooks/pane.txt", "lighter\n");
    pushed(&one, "a", "0001");
    held(&one, "a", "0001");
    assert_eq!(read(&live, "hooks/pane.txt"), "lighter\n");

    // A yes to what was shown is no yes to a later commit.
    commit_file(&one, "studio/hooks/pane.txt", "darker\n");
    let out = crew(&one, &["sign-off", "0001", "--branch", "a"]);
    assert_eq!(out.status.code(), Some(3), "{out:?}");
    assert!(
        stderr(&out).contains("changed since it was shown"),
        "{out:?}"
    );
    assert_eq!(host.merges(), 0);
}

/// Ended while it loads, with the mod folder half changed, a preview is
/// taken down by the next `plan`.
#[cfg(debug_assertions)]
#[test]
fn a_crash_while_loading_is_put_back_by_the_next_plan() {
    let (one, _host, live) = project("preview/crash", SIDE_BY_SIDE, None);
    change_studio(&one, "a");
    pushed(&one, "a", "0001");
    let kill = [("SHUYI_CREW_PREVIEW_KILL", "loading")];
    let out = crew_env(&one, &["land", "0001"], &kill);
    assert_eq!(out.status.code(), Some(KILLED), "{out:?}");
    assert!(has(&live, "a.txt"), "it crashed before it changed anything");
    crew(&one, &["plan"]);
    is_mains(&live);
    assert_eq!(actions(&one, "0001"), ["restored"]);
    held(&one, "a", "0001");
    assert!(has(&live, "a.txt"));
}

/// A preview that conflicts with `main` is a snag, and the mod folder isn't
/// touched, whatever the host says of it.
#[test]
fn a_change_that_conflicts_with_main_is_a_snag_and_nothing_is_loaded() {
    let (one, host, live) = project("preview/conflict", SIDE_BY_SIDE, None);
    change_studio(&one, "a");
    pushed(&one, "a", "0001");
    git(&one, &["switch", "--quiet", "main"]);
    commit_file(&one, "studio/hooks/pane.txt", "another's\n");
    git(&one, &["push", "--quiet", "origin", "main"]);
    host.set("ready", "fix it conflicts");
    let said = held(&one, "a", "0001");
    assert!(
        said.contains("conflicts with the main branch in studio/hooks/pane.txt"),
        "{said}"
    );
    is_mains(&live);
    let (state, preview) = in_the_pane(&one, "0001");
    assert_eq!(state, "snag");
    assert_eq!(preview["state"], "conflict");
}

/// Where items land one after the other, only the land lock's holder is
/// shown; and only an item the user signs off, once it is green.
#[test]
fn an_item_out_of_its_turn_or_not_green_is_refused() {
    let (one, host, live) = project("preview/refused", IN_TURN, None);
    change_studio(&one, "a");
    git(&one, &["push", "--quiet", "origin", "a"]);
    lock_of_another(&one);
    let refused = |why: &str| {
        let out = crew(&one, &["preview", "0001"]);
        assert_eq!(out.status.code(), Some(3), "{out:?}");
        assert!(stderr(&out).contains(why), "{out:?}");
        is_mains(&live);
    };
    refused("it doesn't hold the land lock");
    git(
        &one,
        &["push", "--quiet", "origin", ":refs/shuyi-crew/land"],
    );
    pushed(&one, "a", "0001");
    host.set("ready", "pending its checks run");
    refused("its pull request isn't green");
    assert_eq!(actions(&one, "0001"), Vec::<String>::new());
}

/// `land.preview` as a script of the fixture `name`, which holds `text`.
fn script(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("land")
        .join(name)
        .join("preview.sh");
    format!(
        "git -c \"alias.show=!sh '{}'\" show-it",
        path.to_string_lossy().replace('\\', "/")
    )
    .replace("alias.show=", "alias.show-it=")
}

/// Whether `f` holds within ten seconds.
fn soon(f: impl Fn() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(10);
    while Instant::now() < end {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

/// Another visible change is served from the merged tree at a localhost
/// address, and its server ends with the preview; one that ends by itself
/// is taken down and said.
#[test]
fn another_change_is_served_on_localhost_until_the_user_answers() {
    let name = "preview/served";
    let (one, _host, live) = project(name, SIDE_BY_SIDE, Some(&script(name)));
    let beat = one.with_file_name("beat");
    let stop = one.with_file_name("stop");
    let dir = one.with_file_name("").to_string_lossy().replace('\\', "/");
    // At most a minute, whatever the test does.
    write(
        &one.with_file_name("preview.sh"),
        &format!(
            "cat notes/a > '{dir}/saw'\necho starting\necho http://localhost:8123/a\ni=0\n\
             while [ $i -lt 300 ] && [ ! -e '{dir}/stop' ]; do\n\
             echo x >> '{dir}/beat'; i=$((i+1)); sleep 0.2\ndone\n"
        ),
    );
    pushed(&one, "a", "0001");
    let said = held(&one, "a", "0001");
    assert!(said.contains("http://localhost:8123/a"), "{said}");
    is_mains(&live);
    assert_eq!(read(&one.with_file_name(""), "saw"), "note\n");
    let (state, preview) = in_the_pane(&one, "0001");
    assert_eq!(state, "needs-you");
    assert_eq!(preview["url"], "http://localhost:8123/a");
    assert!(soon(|| beat.exists()));
    crew(&one, &["plan"]);
    assert_eq!(actions(&one, "0001"), ["loaded"]);

    // It ends by itself: the link is dead, and the next `plan` says so.
    write(&stop, "");
    assert!(
        soon(|| {
            crew(&one, &["plan"]);
            actions(&one, "0001").len() == 3
        }),
        "{:?}",
        previews(&one, "0001")
    );
    let (last, why) = previews(&one, "0001").remove(2);
    assert_eq!(last, "none");
    assert!(why.contains("command ended"), "{why}");
    assert_eq!(in_the_pane(&one, "0001").1, Value::Null);

    // Shown anew, and stopped by the user's no.
    fs::remove_file(&stop).unwrap_or_else(|e| panic!("{e}"));
    held(&one, "a", "0001");
    ok(&one, &["preview", "--decline", "0001", "--why", "no"]);
    let size = || fs::metadata(&beat).map_or(0, |m| m.len());
    let before = size();
    std::thread::sleep(Duration::from_secs(2));
    assert_eq!(before, size(), "the preview's server still runs");
}

/// An address others could open is refused, and nothing is left running.
#[test]
fn a_public_address_is_never_shown() {
    let name = "preview/public";
    let (one, _host, _live) = project(name, SIDE_BY_SIDE, Some(&script(name)));
    write(
        &one.with_file_name("preview.sh"),
        "echo https://claude.ai/code/artifact/1\nsleep 20\n",
    );
    pushed(&one, "a", "0001");
    git(&one, &["switch", "--quiet", "a"]);
    let out = crew(&one, &["land", "0001"]);
    assert!(!out.status.success(), "{out:?}");
    assert!(stderr(&out).contains("others may open"), "{out:?}");
    assert_eq!(actions(&one, "0001"), Vec::<String>::new());
    let store = one.join(".git/shuyi-crew/preview");
    assert!(!store.join("state.json").exists() && !store.join("server").exists());
}
