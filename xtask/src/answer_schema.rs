//! `cargo xtask answer-schema`: checks a JSON answer of a project's
//! command against the schema version it names (ticket 0006).
//!
//! Shuyi Engine's ticket commands answer with a first field
//! `"schema": "shuyi-tickets/<command>/v<N>"`, whose JSON Schema is
//! `tools/ticket-commands/<command>.v<N>.schema.json` in the engine
//! (`engine#3770`). The nightly run of the engine's commands
//! (`engine-profile.yml`, ticket 0002) saves each answer and checks it
//! here, so an answer that drifts from the version it claims shows as a
//! red job in Shuyi Crew's CI. Nothing here reads the engine but the
//! files the run hands it.

use std::path::{Path, PathBuf};

use serde_json::Value;

/// The schema file `schema` names, in `dir`: `<prefix>/<command>/v<N>` is
/// `<dir>/<command>.v<N>.schema.json`.
pub fn schema_file(dir: &Path, schema: &str) -> Result<PathBuf, String> {
    let shape = || format!("`schema` is `{schema}`, not `<prefix>/<command>/v<N>`");
    let mut parts = schema.split('/');
    let (Some(prefix), Some(command), Some(version), None) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(shape());
    };
    let word = |w: &str| {
        !w.is_empty()
            && w.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_'))
    };
    let numbered = version
        .strip_prefix('v')
        .is_some_and(|n| !n.is_empty() && n.chars().all(|c| c.is_ascii_digit()));
    if !word(prefix) || !word(command) || !numbered {
        return Err(shape());
    }
    Ok(dir.join(format!("{command}.{version}.schema.json")))
}

/// Checks `answer`, a command's JSON, against the schema it names, read
/// from `dir`. Returns the schema's name, or each reason it fails.
pub fn check(dir: &Path, answer: &str) -> Result<String, Vec<String>> {
    let one = |e: String| vec![e];
    let value: Value = serde_json::from_str(answer).map_err(|e| one(format!("not JSON: {e}")))?;
    let schema = value
        .get("schema")
        .and_then(Value::as_str)
        .ok_or_else(|| one("names no `schema` (a string field)".to_owned()))?;
    let file = schema_file(dir, schema).map_err(one)?;
    let text = std::fs::read_to_string(&file).map_err(|e| {
        one(format!(
            "names `{schema}`, but {} can't be read: {e}",
            file.display()
        ))
    })?;
    let schema_json: Value = serde_json::from_str(&text)
        .map_err(|e| one(format!("{} isn't JSON: {e}", file.display())))?;
    let validator = jsonschema::validator_for(&schema_json)
        .map_err(|e| one(format!("{} isn't a JSON Schema: {e}", file.display())))?;
    let errors: Vec<String> = validator
        .iter_errors(&value)
        .map(|e| format!("at `{}`: {e}", e.instance_path()))
        .collect();
    if errors.is_empty() {
        Ok(schema.to_owned())
    } else {
        Err(errors)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCHEMA: &str = r#"{
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "type": "object",
        "required": ["schema", "paths"],
        "properties": {
            "schema": { "const": "shuyi-tickets/footprint/v1" },
            "paths": { "type": "array", "items": { "type": "string" } }
        }
    }"#;

    /// A folder of its own for test `name`, holding the footprint schema.
    fn dir(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("xtask-answer-schema-{}-{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        std::fs::write(dir.join("footprint.v1.schema.json"), SCHEMA)
            .unwrap_or_else(|e| panic!("{e}"));
        dir
    }

    #[test]
    fn the_schema_names_its_file() {
        let d = Path::new("t");
        assert_eq!(
            schema_file(d, "shuyi-tickets/footprint/v1"),
            Ok(d.join("footprint.v1.schema.json"))
        );
        assert_eq!(
            schema_file(d, "shuyi-tickets/ready/v12"),
            Ok(d.join("ready.v12.schema.json"))
        );
        for bad in [
            "footprint/v1",
            "a/b/c/v1",
            "shuyi-tickets/footprint/1",
            "shuyi-tickets/footprint/v",
            "shuyi-tickets/../v1",
            "shuyi-tickets/foot print/v1",
        ] {
            assert!(schema_file(d, bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn an_answer_that_matches_its_schema_passes() {
        let r = check(
            &dir("passes"),
            r#"{"schema": "shuyi-tickets/footprint/v1", "paths": ["a"]}"#,
        );
        assert_eq!(r, Ok("shuyi-tickets/footprint/v1".to_owned()));
    }

    #[test]
    fn an_answer_that_drifts_names_where() {
        let r = check(
            &dir("drifts"),
            r#"{"schema": "shuyi-tickets/footprint/v1", "paths": [1]}"#,
        );
        let errors = r.err().unwrap_or_default();
        assert_eq!(errors.len(), 1, "{errors:?}");
        assert!(errors[0].contains("/paths/0"), "{errors:?}");
    }

    #[test]
    fn a_missing_schema_field_or_file_fails() {
        let d = dir("missing");
        let r = check(&d, r#"{"paths": []}"#);
        assert!(r.is_err_and(|e| e[0].contains("names no `schema`")));
        let r = check(
            &d,
            r#"{"schema": "shuyi-tickets/footprint/v2", "paths": []}"#,
        );
        assert!(r.is_err_and(|e| e[0].contains("footprint.v2.schema.json")));
        assert!(check(&d, "not json").is_err());
    }
}
