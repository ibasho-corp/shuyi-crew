//! The schemas under `docs/schemas/` are generated from the Rust types of
//! Shuyi Crew's JSON contracts: this test fails when a type changes
//! without its schema. To write them again after a change, run it with
//! `SHUYI_CREW_BLESS=1`, and review the diff.

use std::fs;
use std::path::PathBuf;

use schemars::{JsonSchema, schema_for};
use shuyi_crew::announce::{AnnounceV1, SessionItemsV1, SessionsV1};
use shuyi_crew::answers::{Conflicts, Footprint, GraphV1, ItemV1};
use shuyi_crew::fix::FixWhoV1;
use shuyi_crew::wave::PlanV1;

fn schemas() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/schemas")
}

/// The schema of `T`, as the file holds it: pretty JSON and a newline.
fn generated<T: JsonSchema>() -> String {
    let schema = schema_for!(T);
    let mut text = serde_json::to_string_pretty(&schema).unwrap_or_else(|e| panic!("{e}"));
    text.push('\n');
    text
}

fn same_as_file<T: JsonSchema>(file: &str) {
    let path = schemas().join(file);
    let want = generated::<T>();
    if std::env::var_os("SHUYI_CREW_BLESS").is_some() {
        fs::create_dir_all(schemas()).unwrap_or_else(|e| panic!("{e}"));
        fs::write(&path, &want).unwrap_or_else(|e| panic!("{e}"));
        return;
    }
    let have = fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{}: {e}", path.display()))
        .replace("\r\n", "\n");
    assert!(
        have == want,
        "docs/schemas/{file} isn't the schema of its type: run this test with \
         SHUYI_CREW_BLESS=1 and review the diff.\nThe type's:\n{want}"
    );
}

#[test]
fn the_fix_who_schema_is_its_types() {
    same_as_file::<FixWhoV1>("fix-who.v1.json");
}

#[test]
fn the_graph_schema_is_its_types() {
    same_as_file::<GraphV1>("graph.v1.json");
}

#[test]
fn the_footprint_schema_is_its_types() {
    same_as_file::<Footprint>("footprint.v1.json");
}

/// The footprint schema refuses what reading a footprint refuses: a
/// resource whose id starts `path:`.
#[test]
fn the_footprint_schema_refuses_a_path_id_as_reading_does() {
    let schema = serde_json::to_value(schema_for!(Footprint)).unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    for (id, good) in [
        ("registry", true),
        ("path:registry", false),
        ("a/path:b", true),
    ] {
        let answer = serde_json::json!({
            "paths": [],
            "resources": [{"id": id, "kind": "Exclusive", "reasons": []}],
        });
        assert_eq!(validator.is_valid(&answer), good, "the schema on {id}");
        assert_eq!(
            shuyi_crew::answers::read::<Footprint>(&answer).is_ok(),
            good,
            "reading {id}"
        );
    }
}

/// Each kind, `Semantic` (v1.1) among them, passes the footprint schema,
/// reads, and writes back as it was; a footprint without `Semantic`, as
/// v1.0 wrote them, still reads.
#[test]
fn every_kind_round_trips_through_the_footprint_schema() {
    let schema = serde_json::to_value(schema_for!(Footprint)).unwrap_or_else(|e| panic!("{e}"));
    let validator = jsonschema::validator_for(&schema).unwrap_or_else(|e| panic!("{e}"));
    for kinds in [
        serde_json::json!(["Exclusive", "Append", {"Ordinary": 120}, {"Semantic": 300}]),
        serde_json::json!(["Exclusive", "Append", {"Ordinary": 120}]),
    ] {
        let resources: Vec<_> = kinds
            .as_array()
            .into_iter()
            .flatten()
            .enumerate()
            .map(
                |(i, kind)| serde_json::json!({"id": format!("r{i}"), "kind": kind, "reasons": []}),
            )
            .collect();
        let answer = serde_json::json!({"paths": [], "resources": resources});
        assert!(validator.is_valid(&answer), "the schema on {answer}");
        let read: Footprint = shuyi_crew::answers::read(&answer).unwrap_or_else(|e| panic!("{e}"));
        let back = serde_json::to_value(&read).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(back, answer);
    }
    for kind in [
        serde_json::json!({"Semantic": 1001}),
        serde_json::json!("Semantic"),
    ] {
        let answer = serde_json::json!({"paths": [],
            "resources": [{"id": "r", "kind": kind, "reasons": []}]});
        assert!(!validator.is_valid(&answer), "the schema on {answer}");
        assert!(shuyi_crew::answers::read::<Footprint>(&answer).is_err());
    }
}

#[test]
fn the_conflicts_schema_is_its_types() {
    same_as_file::<Conflicts>("conflicts.v1.json");
}

#[test]
fn the_plan_schema_is_its_types() {
    same_as_file::<PlanV1>("plan.v1.json");
}

#[test]
fn the_item_schema_is_its_types() {
    same_as_file::<ItemV1>("item.v1.json");
}

/// `announce --json` (ticket 0066).
#[test]
fn the_announce_schema_is_its_types() {
    same_as_file::<AnnounceV1>("announce.v1.json");
}

/// What `commands.sessions` reads on its standard input (ticket 0066).
#[test]
fn the_sessions_schema_is_its_types() {
    same_as_file::<SessionsV1>("sessions.v1.json");
}

/// What `commands.sessions` answers (ticket 0066).
#[test]
fn the_session_items_schema_is_its_types() {
    same_as_file::<SessionItemsV1>("session-items.v1.json");
}
