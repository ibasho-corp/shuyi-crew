//! The conductor's rule for a `conflict` event, as the conduct skill's
//! journal-event table states it (`.claude/skills/conduct/references/
//! journal-events.md`, tickets 3708 and 0019), for a conductor and the
//! tests that stand in for one.

use serde_json::Value;

/// Whether the journal event `event` pauses a run: a `conflict` between
/// two live runs (`runs`, their branches) with a path its `mechanical`
/// doesn't name. A path only mechanical (a `regenerated` resource, which
/// `land` rewrites) pauses nothing, nor does a conflict with the base.
pub fn pauses(event: &Value, runs: &[&str]) -> bool {
    let run = |side: &str| event[side].as_str().is_some_and(|b| runs.contains(&b));
    let strings = |field: &str| -> Vec<&str> {
        event[field]
            .as_array()
            .map_or_else(Vec::new, |a| a.iter().filter_map(Value::as_str).collect())
    };
    let mechanical = strings("mechanical");
    event["kind"] == "conflict"
        && run("a")
        && run("b")
        && strings("paths").iter().any(|p| !mechanical.contains(p))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_a_non_mechanical_path_between_two_runs_pauses() {
        let runs = ["a", "b"];
        let conflict = |b: &str, paths: Value, mechanical: Option<Value>| {
            let mut e = json!({"kind": "conflict", "a": "a", "b": b, "paths": paths});
            if let Some(m) = mechanical {
                e["mechanical"] = m;
            }
            e
        };
        assert!(pauses(&conflict("b", json!(["x"]), None), &runs));
        assert!(!pauses(
            &conflict("b", json!(["lock"]), Some(json!(["lock"]))),
            &runs
        ));
        assert!(pauses(
            &conflict("b", json!(["lock", "x"]), Some(json!(["lock"]))),
            &runs
        ));
        // With the base: its worker rebases, nothing is paused.
        assert!(!pauses(&conflict("main", json!(["x"]), None), &runs));
        assert!(!pauses(
            &json!({"kind": "cleared", "a": "a", "b": "b"}),
            &runs
        ));
    }
}
