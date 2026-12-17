//! `cargo xtask tickets` (ticket 0022): this repository's answers to
//! Shuyi Crew, over the fixture folder `fixtures/crew-tickets`. Shuyi
//! Engine's done tickets are a fixed list here, never the network.

use std::collections::BTreeSet;
use std::path::PathBuf;

use serde_json::json;
use xtask::tickets::{
    EngineDone, NONE_READY, RESOURCES, footprint, overlap, overlaps, ready, resources, touches,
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
    let answer = ready(&fixture(), &Engine(&["3757"])).unwrap_or_else(|e| panic!("{e}"));
    // 0003's blocker 0004 is done; 0006's 0001 is open; 0007 is parked;
    // 0009 is in progress; 0010's game# can't be checked here.
    assert_eq!(ids(&answer.value), ["0001", "0002", "0003", "0005", "0008"]);
    assert_eq!(answer.value[0].1, "Add a journal kind");
    assert!(
        answer
            .warnings
            .iter()
            .any(|w| w.contains("0010") && w.contains("game#0001")),
        "{answer:?}"
    );
}

#[test]
fn an_engine_blocker_not_done_or_unreadable_is_not_ready() {
    let answer = ready(&fixture(), &Engine(&[])).unwrap_or_else(|e| panic!("{e}"));
    assert!(!ids(&answer.value).contains(&"0008"));
    let answer = ready(&fixture(), &Unreachable).unwrap_or_else(|e| panic!("{e}"));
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
