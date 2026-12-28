//! `cargo xtask tickets` (ticket 0022): this repository's answers to
//! Shuyi Crew, over the fixture folder `fixtures/crew-tickets`. Shuyi
//! Engine's done tickets are a fixed list here, never the network.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde_json::json;
use xtask::tickets::sessions::System;
use xtask::tickets::{
    EngineDone, NONE_READY, RESOURCES, amend, footprint, graph, item, overlap, overlaps, ready,
    resources, touches,
};

/// Shuyi Engine with these done tickets.
struct Engine(&'static [&'static str]);

impl EngineDone for Engine {
    fn done(&self) -> Result<BTreeSet<String>, String> {
        Ok(self.0.iter().map(|n| (*n).to_owned()).collect())
    }
}

/// Shuyi Engine's tickets can't be read.
struct Unreachable;

impl EngineDone for Unreachable {
    fn done(&self) -> Result<BTreeSet<String>, String> {
        Err("injected failure".to_owned())
    }
}

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/crew-tickets")
}

fn ids(answer: &[(String, String)]) -> Vec<&str> {
    answer.iter().map(|(id, _)| id.as_str()).collect()
}

#[test]
fn ready_is_todo_unparked_and_every_blocker_done() {
    let answer =
        ready(&fixture(), &Engine(&["3757"]), &BTreeMap::new()).unwrap_or_else(|e| panic!("{e}"));
    // 0003's blocker 0004 is done; 0006's 0001 is open; 0007 is parked;
    // 0009 is in progress; 0010's game# can't be checked here; 0011 needs
    // a decision, which `graph` says and `plan` holds; 0012 is blocked.
    assert_eq!(
        ids(&answer.value),
        ["0001", "0002", "0003", "0005", "0008", "0011"]
    );
    assert_eq!(answer.value[0].1, "Add a journal kind");
    assert!(
        answer
            .warnings
            .iter()
            .any(|w| w.contains("0010") && w.contains("game#0001")),
        "{answer:?}"
    );
}

/// Ticket 0079: a blocker not yet a ticket is never done, whatever Shuyi
/// Engine has, and isn't a warning: it is no blocker that can't be checked.
#[test]
fn a_blocker_not_yet_a_ticket_is_never_done() {
    for engine in [
        &Engine(&["3757"]) as &dyn EngineDone,
        &Engine(&["?graph-command"]),
        &Unreachable,
    ] {
        let answer = ready(&fixture(), engine, &BTreeMap::new()).unwrap_or_else(|e| panic!("{e}"));
        assert!(!ids(&answer.value).contains(&"0013"), "{answer:?}");
        assert!(
            !answer.warnings.iter().any(|w| w.contains("0013")),
            "{answer:?}"
        );
    }
}

/// Ticket 0079's own: 0074 waits on the engine's `graph` command by its
/// `blocked_by`, not by its prose: `engine#4063`, the ticket that took the
/// place of the placeholder it was written with.
#[test]
fn ticket_0074_waits_on_the_engines_graph_ticket() {
    let tickets = repository().join("tickets");
    let path = std::fs::read_dir(tickets.join("open"))
        .unwrap_or_else(|e| panic!("{e}"))
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .find(|p| {
            p.file_name()
                .is_some_and(|f| f.to_string_lossy().starts_with("0074-"))
        });
    // Once 0074 is done, its file is in done/ and this has nothing to say.
    let Some(path) = path else { return };
    let text = std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{e}"));
    assert!(
        text.lines()
            .any(|l| l.starts_with("blocked_by:") && l.contains("\"engine#4063\"")),
        "0074's blocked_by lost the engine's ticket"
    );
    let answer = ready(&tickets, &Engine(&[]), &BTreeMap::new()).unwrap_or_else(|e| panic!("{e}"));
    assert!(!ids(&answer.value).contains(&"0074"), "{answer:?}");
}

#[test]
fn an_engine_blocker_not_done_or_unreadable_is_not_ready() {
    let answer =
        ready(&fixture(), &Engine(&[]), &BTreeMap::new()).unwrap_or_else(|e| panic!("{e}"));
    assert!(!ids(&answer.value).contains(&"0008"));
    let answer =
        ready(&fixture(), &Unreachable, &BTreeMap::new()).unwrap_or_else(|e| panic!("{e}"));
    assert!(!ids(&answer.value).contains(&"0008"));
    assert!(
        answer
            .warnings
            .iter()
            .any(|w| w.contains("0008") && w.contains("engine#3757") && w.contains("injected")),
        "{answer:?}"
    );
}

#[test]
fn the_none_line_is_the_ron_files_items_none() {
    let ron = std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../shuyi-crew.ron"),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    assert!(ron.contains(&format!("items_none: Some({NONE_READY:?})")));
}

#[test]
fn touches_reads_the_backticked_paths_of_its_line_and_continuations() {
    let body = "## Scope\n\n**Touches:** `a/b.rs`, `c/`,\n  `d/*.rs`\n\n**In:**\n- `not/this`\n";
    assert_eq!(
        touches(body),
        Some(vec!["a/b.rs".into(), "c/".into(), "d/*.rs".into()])
    );
    assert_eq!(
        touches("- **Touches:** `x`\n- **In:**"),
        Some(vec!["x".into()])
    );
    assert_eq!(touches("**Touches:** none\n"), Some(vec![]));
    assert_eq!(touches("## Scope\n\n**In:**\n"), None);
}

#[test]
fn a_footprint_maps_its_paths_through_the_resources() {
    let root = fixture();
    let answer = footprint(&root, &root, "0001").unwrap_or_else(|e| panic!("{e}"));
    assert!(answer.warnings.is_empty(), "{answer:?}");
    assert_eq!(
        answer.value,
        json!({
            "schema": "shuyi-crew-tickets/footprint/v1",
            "ticket": "0001",
            "paths": [
                {"path": "crates/shuyi-crew/src/store.rs", "planned": true, "reasons": ["touches"]},
                {"path": "docs/live-state.md", "planned": true, "reasons": ["touches"]},
            ],
            "resources": [{
                "id": "journal-schema",
                "kind": "Exclusive",
                "reasons": ["touches crates/shuyi-crew/src/store.rs"],
            }],
        })
    );
    // A glob that covers a resource's path writes it; it is never planned.
    let answer = footprint(&root, &root, "0003").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(answer.value["resources"][0]["id"], "plan-schema");
    assert_eq!(answer.value["paths"][0]["planned"], false);
}

#[test]
fn a_ticket_with_no_touches_line_has_an_empty_footprint_and_a_warning() {
    let root = fixture();
    let answer = footprint(&root, &root, "0005").unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(answer.value["paths"], json!([]));
    assert_eq!(answer.value["resources"], json!([]));
    assert!(
        answer.warnings[0].contains("0005-no-touches.md has no `**Touches:**` line"),
        "{answer:?}"
    );
    assert!(footprint(&root, &root, "0042").is_err());
}

#[test]
fn resources_lists_the_exclusive_resources_the_paths_write() {
    let paths = [
        "crates/shuyi-crew/schemas/journal-event.v1.json",
        "README.md",
        "docs/schemas/plan.v1.json",
    ]
    .map(str::to_owned);
    assert_eq!(
        resources(&paths),
        json!({"resources": [
            {"id": "journal-schema", "exclusive": true, "label": RESOURCES[0].label,
             "paths": ["crates/shuyi-crew/schemas/journal-event.v1.json"]},
            {"id": "plan-schema", "exclusive": true, "label": RESOURCES[1].label,
             "paths": ["docs/schemas/plan.v1.json"]},
        ]})
    );
    assert_eq!(
        resources(&["README.md".to_owned()]),
        json!({"resources": []})
    );
}

#[test]
fn each_resources_paths_are_in_the_repository() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..");
    for r in RESOURCES {
        for p in r.paths {
            assert!(root.join(p).is_file(), "{}: {p} is no file", r.id);
        }
    }
}

#[test]
fn paths_overlap_when_they_can_name_one_file() {
    assert!(overlap("a/b.rs", "a/b.rs"));
    assert!(overlap("a/", "a/b.rs"));
    assert!(overlap("a/*.rs", "a/b.rs"));
    assert!(overlap("a/*.rs", "a/**"));
    assert!(!overlap("a/b.rs", "a/c.rs"));
    assert!(!overlap("a/*.rs", "b/*.rs"));
}

#[test]
fn overlaps_names_the_in_flight_tickets_and_why() {
    let root = fixture();
    let others = ["0002", "0006", "0008", "0009"].map(str::to_owned);
    let found = overlaps(&root, "0001", &others).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        found,
        [
            (
                "0002".to_owned(),
                "both write journal-schema (exclusive)".to_owned()
            ),
            (
                "0006".to_owned(),
                "docs/live-state.md and docs/ overlap".to_owned()
            ),
            (
                "0008".to_owned(),
                "both touch docs/live-state.md".to_owned()
            ),
        ]
    );
    // A ticket with no line overlaps nothing.
    let none = overlaps(&root, "0005", &others).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(none, Vec::<(String, String)>::new());
}

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("..")
}

/// `answer` checked against `docs/schemas/<name>.v1.json`.
fn assert_v1(name: &str, answer: &serde_json::Value) {
    let text = std::fs::read_to_string(repository().join(format!("docs/schemas/{name}.v1.json")))
        .unwrap_or_else(|e| panic!("{e}"));
    let schema: serde_json::Value = serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    let errors: Vec<String> = validator
        .iter_errors(answer)
        .map(|e| format!("at `{}`: {e}", e.instance_path()))
        .collect();
    assert!(errors.is_empty(), "{errors:?}\n{answer}");
}

#[test]
fn graph_is_every_open_ticket_with_its_waits_need_and_hold() {
    let answer = graph(&fixture(), &Engine(&[]), &BTreeMap::new(), &Ok(Vec::new()))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_v1("graph", &answer.value);
    // How `shuyi-crew step` starts each (ticket 0102): the branch `ticket
    // start` names, its model and effort, and its slots when given.
    let mut value = answer.value.clone();
    for item in value["items"].as_array_mut().into_iter().flatten() {
        let Some(item) = item.as_object_mut() else {
            continue;
        };
        let branch = item.remove("branch").unwrap_or_default();
        let id = item["id"].as_str().unwrap_or_default().to_owned();
        assert!(
            branch
                .as_str()
                .is_some_and(|b| b.starts_with(&format!("t{id}-")) && b.len() > id.len() + 2),
            "{id}: {branch}"
        );
        assert_eq!(item.remove("model"), Some(json!("opus-5.5 / gpt-6.1-sol")));
        assert_eq!(item.remove("effort"), Some(json!("medium")));
        let agents = item.remove("agents");
        assert_eq!(agents, (id == "0003").then(|| json!(2)), "{id}");
    }
    assert_eq!(answer.value["items"][0]["branch"], "t0001-journal-kind");
    assert_eq!(
        value,
        json!({"items": [
            {"id": "0001", "title": "Add a journal kind", "milestone": "0.2.0"},
            {"id": "0002", "title": "Change the journal schema", "milestone": "0.2.0"},
            // Its blocker 0004 is done: it waits for nothing.
            {"id": "0003", "title": "Add a planner code", "milestone": "0.2.0"},
            {"id": "0005", "title": "A ticket with no Touches line", "milestone": "0.2.0"},
            {"id": "0006", "title": "Blocked on an open ticket", "milestone": "0.2.0",
             "waits_for": ["0001"]},
            // Parked: held as parked, its `status: blocked` no reason of its own.
            {"id": "0007", "title": "Parked: Not yet", "milestone": "0.2.0", "parked": true},
            // An `engine#` id as written, not done on the engine.
            {"id": "0008", "title": "Waits on the engine", "milestone": "0.2.0",
             "waits_for": ["engine#3757"]},
            {"id": "0009", "title": "Already started", "milestone": "0.2.0",
             "reason": "in progress"},
            {"id": "0010", "title": "Waits on the game", "milestone": "0.2.0",
             "waits_for": ["game#0001"]},
            {"id": "0011", "title": "Needs a decision", "milestone": "0.3.0",
             "human": "decision"},
            // No milestone; one of its blockers done, one open.
            {"id": "0012", "title": "Blocked by its status", "waits_for": ["0001"],
             "human": "sign-off", "reason": "status: blocked"},
            // Ticket 0079: its done blocker dropped, the unwritten one kept,
            // and said.
            {"id": "0013", "title": "Waits on an unwritten ticket", "milestone": "0.3.0",
             "waits_for": ["engine#?graph-command"],
             "reason": "waits on graph-command, not yet a ticket"},
        ]})
    );
    assert!(
        answer.warnings.iter().any(|w| w.contains("game#0001")),
        "{answer:?}"
    );
}

#[test]
fn graph_drops_an_engine_blocker_done_and_keeps_one_it_cant_check() {
    let done = graph(
        &fixture(),
        &Engine(&["3757"]),
        &BTreeMap::new(),
        &Ok(Vec::new()),
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let item = |answer: &serde_json::Value| {
        answer["items"]
            .as_array()
            .and_then(|items| items.iter().find(|i| i["id"] == "0008").cloned())
            .unwrap_or_else(|| panic!("no 0008 in {answer}"))
    };
    assert_eq!(item(&done.value).get("waits_for"), None);
    let unreadable = graph(&fixture(), &Unreachable, &BTreeMap::new(), &Ok(Vec::new()))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_v1("graph", &unreadable.value);
    assert_eq!(item(&unreadable.value)["waits_for"], json!(["engine#3757"]));
    assert!(
        unreadable
            .warnings
            .iter()
            .any(|w| w.contains("engine#3757") && w.contains("injected")),
        "{unreadable:?}"
    );
}

/// Ticket 0132: `land` hears of a sign-off from the branch that finished
/// the ticket, though `main`'s copy says `none` still.
#[test]
fn graph_lists_a_sign_off_ticket_this_branch_finished_until_it_is_on_main() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("finished/tickets");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("done")).unwrap_or_else(|e| panic!("{e}"));
    for (id, need) in [("0001", "sign-off"), ("0002", "none")] {
        let text = format!(
            "---\nid: \"{id}\"\ntitle: A\nstatus: done\nblocked_by: []\nnick_input: {need}\n---\n"
        );
        std::fs::write(dir.join(format!("done/{id}-a.md")), text).unwrap_or_else(|e| panic!("{e}"));
    }
    let of = |main: &Result<Vec<String>, String>| graph(&dir, &Unreachable, &BTreeMap::new(), main);
    let here = of(&Ok(Vec::new())).unwrap_or_else(|e| panic!("{e}"));
    assert_v1("graph", &here.value);
    let items = here.value["items"].as_array().cloned().unwrap_or_default();
    assert_eq!(items.len(), 1, "{items:?}");
    assert_eq!(items[0]["id"], "0001");
    assert_eq!(items[0]["human"], "sign-off");
    // Nobody starts it again.
    assert_eq!(items[0]["reason"], "done here, not on `main` yet");
    let landed = of(&Ok(vec!["0001".to_owned()])).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(landed.value, json!({"items": []}));
    // Unknown is an error, never no sign-off.
    assert!(of(&Err("no origin".to_owned())).is_err());
}

#[test]
fn graph_answers_for_this_repositorys_own_tickets() {
    // Engine blockers read as not done: no network in a test.
    let tickets = repository().join("tickets");
    let done = std::fs::read_dir(tickets.join("done"))
        .unwrap_or_else(|e| panic!("{e}"))
        .flatten()
        .filter_map(|f| f.file_name().to_string_lossy().get(..4).map(str::to_owned))
        .collect();
    let answer = graph(&tickets, &Unreachable, &BTreeMap::new(), &Ok(done))
        .unwrap_or_else(|e| panic!("{e}"));
    assert_v1("graph", &answer.value);
    assert!(
        !answer.value["items"].as_array().is_none_or(Vec::is_empty),
        "{answer:?}"
    );
}

#[test]
fn the_ron_file_names_the_graph_command() {
    let ron = std::fs::read_to_string(repository().join("shuyi-crew.ron"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(ron.contains(r#"graph: Some("cargo xtask tickets graph")"#));
}

/// Ticket 0150: the text is its four sections, each box one line; prose
/// among the boxes stays in the text, and a fenced `## ` is no heading.
#[test]
fn item_is_the_tickets_text_and_each_acceptance_box() {
    let tickets = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/item-ticket");
    let answer = item(&tickets, "0014").unwrap_or_else(|e| panic!("{e}"));
    assert_v1("item", &answer.value);
    assert_eq!(answer.warnings, Vec::<String>::new());
    assert_eq!(
        answer.value,
        json!({
            "title": "Say \"hello\" twice",
            "text": "## Context\n\nWhy.\n\n````text\n```\n## Not a heading\n````\n\n\
                     ## Scope\n\n**Touches:** `docs/live-state.md`\n\n\
                     ## Implementation steps\n\n1. Do it.\n\n\
                     ## Acceptance criteria\n\nA line of its own.\n\n\
                     ## Tests required\n\n- One.",
            "acceptance": [
                "It says it once, and again on the next line.",
                "Done already: - a nested point",
            ],
        })
    );
}

/// Ticket 0150: a ticket its branch has archived still has its pack.
#[test]
fn item_answers_a_done_ticket_and_warns_of_no_box() {
    let answer = item(&fixture(), "0004").unwrap_or_else(|e| panic!("{e}"));
    assert_v1("item", &answer.value);
    assert_eq!(answer.value["acceptance"], json!([]));
    assert!(answer.warnings[0].contains("0004"), "{answer:?}");
}

#[test]
fn item_of_an_id_no_ticket_has_is_an_error() {
    let error = item(&fixture(), "0999").map(|a| a.value);
    assert!(
        error.as_ref().is_err_and(|e| e.contains("no ticket 0999")),
        "{error:?}"
    );
}

#[test]
fn item_answers_for_this_repositorys_own_open_tickets() {
    let tickets = repository().join("tickets");
    let open = std::fs::read_dir(tickets.join("open")).unwrap_or_else(|e| panic!("{e}"));
    for entry in open.filter_map(Result::ok) {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some((id, _)) = name
            .split_once('-')
            .filter(|_| path.extension().is_some_and(|ext| ext == "md"))
        else {
            continue;
        };
        let answer = item(&tickets, id).unwrap_or_else(|e| panic!("{e}"));
        assert_v1("item", &answer.value);
        assert_eq!(answer.warnings, Vec::<String>::new());
    }
}

#[test]
fn the_ron_file_names_the_item_command() {
    let ron = std::fs::read_to_string(repository().join("shuyi-crew.ron"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(ron.contains(r#"item: Some("cargo xtask tickets item {id}")"#));
}

/// `tickets amend` (ticket 0158): the user's words go in once, quoted, at
/// the end of the Scope, whatever its line endings.
#[test]
fn an_amendment_goes_into_the_scope_once_and_no_line_of_it_is_a_heading() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("amend/tickets");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("open")).unwrap_or_else(|e| panic!("{e}"));
    let from = fixture().join("open");
    let name = std::fs::read_dir(&from)
        .unwrap_or_else(|e| panic!("{e}"))
        .flatten()
        .map(|e| e.file_name())
        .find(|n| n.to_string_lossy().starts_with("0001-"))
        .unwrap_or_else(|| panic!("no 0001"));
    let text = "---\nid: \"0001\"\ntitle: A\nstatus: in-progress\n---\n\n## Context\n\nc\n\n\
                ## Scope\n\n**Touches:** `a.rs`\n\n````text\n~~~\n```\n## not a heading\n**Amended (E7):**\n````\n\n\
                ## Acceptance criteria\n\n- [ ] b\n";
    for crlf in [false, true] {
        let given = if crlf {
            text.replace('\n', "\r\n")
        } else {
            text.to_owned()
        };
        let path = dir.join("open").join(&name);
        std::fs::write(&path, given).unwrap_or_else(|e| panic!("{e}"));
        for _ in 0..2 {
            amend(&dir, "0001", "E7", "make it blue\n\n## Scope\n")
                .unwrap_or_else(|e| panic!("{e}"));
        }
        let now = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(now.contains("\r\n"), crlf);
        assert_eq!(
            now.replace("\r\n", "\n"),
            text.replace(
                "```\n\n## Acc",
                "```\n\n**Amended (E7):**\n\n> make it blue\n>\n> ## Scope\n\n## Acc"
            )
        );
    }
    assert!(amend(&dir, "0099", "E7", "x").is_err());
}

#[test]
fn done_is_the_tickets_done_on_origin_main_never_the_worktrees() {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("tickets-done");
    let _ = std::fs::remove_dir_all(&dir);
    for folder in ["open", "done"] {
        std::fs::create_dir_all(dir.join("tickets").join(folder)).unwrap_or_else(|e| panic!("{e}"));
    }
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(args)
            .current_dir(&dir)
            .output()
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(out.status.success(), "git {args:?}: {out:?}");
    };
    let write = |path: &str| {
        std::fs::write(dir.join(path), "x\n").unwrap_or_else(|e| panic!("{path}: {e}"));
    };
    git(&["init", "--quiet", "--initial-branch=main"]);
    // No `origin/main`: an error, never "none is done".
    assert!(xtask::tickets::done(&dir, &System).is_err());

    write("tickets/done/0001-a.md");
    write("tickets/done/0003-c.md");
    write("tickets/open/0002-b.md");
    git(&["add", "."]);
    git(&["commit", "--quiet", "-m", "start"]);
    git(&["update-ref", "refs/remotes/origin/main", "HEAD"]);
    // A branch that archives its own ticket: not on `origin/main` yet.
    git(&["mv", "tickets/open/0002-b.md", "tickets/done/0002-b.md"]);
    git(&["commit", "--quiet", "-m", "archive"]);
    assert_eq!(
        xtask::tickets::done(&dir, &System),
        Ok(vec!["0001".to_owned(), "0003".to_owned()])
    );
}

#[test]
fn the_ron_file_names_the_done_command() {
    let ron = std::fs::read_to_string(repository().join("shuyi-crew.ron"))
        .unwrap_or_else(|e| panic!("{e}"));
    assert!(ron.contains("done: Some(\"cargo xtask tickets done\")"));
}
