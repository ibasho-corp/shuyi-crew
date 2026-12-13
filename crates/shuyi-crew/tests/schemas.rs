//! The schemas under `docs/schemas/` are generated from the Rust types of
//! Shuyi Crew's JSON contracts: this test fails when a type changes
//! without its schema. To write them again after a change, run it with
//! `SHUYI_CREW_BLESS=1`, and review the diff.

use std::fs;
use std::path::PathBuf;

use schemars::{JsonSchema, schema_for};
use shuyi_crew::answers::{Conflicts, Footprint};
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
fn the_footprint_schema_is_its_types() {
    same_as_file::<Footprint>("footprint.v1.json");
}

#[test]
fn the_conflicts_schema_is_its_types() {
    same_as_file::<Conflicts>("conflicts.v1.json");
}

#[test]
fn the_plan_schema_is_its_types() {
    same_as_file::<PlanV1>("plan.v1.json");
}
