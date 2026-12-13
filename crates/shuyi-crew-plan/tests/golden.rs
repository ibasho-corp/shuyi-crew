//! The golden table (`tests/golden/plans.ron`): a graph, the running items
//! and the params in, the plan and its whys out, byte for byte.
//!
//! A case whose `plan` is missing, or that plans otherwise, fails with the
//! plan it got, written as the table writes it, to read and paste once it
//! is right.

use std::fs;
use std::path::Path;

use serde::Deserialize;
use shuyi_crew_plan::{Graph, Params, Plan, Running, WHY_BYTES, check, plan};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    graph: Graph,
    #[serde(default)]
    running: Vec<Running>,
    params: Params,
    plan: Option<Plan>,
}

fn cases() -> Vec<Case> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/golden/plans.ron");
    let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
    ron::from_str(&text).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn pretty(plan: &Plan) -> String {
    let config = ron::ser::PrettyConfig::new().indentor("    ".to_string());
    ron::ser::to_string_pretty(plan, config).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn each_case_plans_as_the_table_says() {
    let cases = cases();
    let mut failed = Vec::new();
    for case in &cases {
        let got = plan(&case.graph, &case.running, &case.params);
        if case.plan.as_ref() != Some(&got) {
            failed.push(format!("{}: got\n{}", case.name, pretty(&got)));
        }
    }
    assert!(failed.is_empty(), "{}", failed.join("\n\n"));
}

#[test]
fn the_table_holds_the_cases_the_ticket_names() {
    let cases = cases();
    let names: Vec<&str> = cases.iter().map(|c| c.name.as_str()).collect();
    assert!(names.len() >= 12, "{names:?}");
    for wanted in [
        "an exclusive clash",
        "a shared high-lift word",
        "a soft hold",
        "a speculative pick",
        "the cap",
        "a cycle",
        "a blocking question",
        "rank order",
        "critical-path order",
        "a done blocker releases its item",
        "an open blocker holds its item",
        "given verdicts in place of the score",
    ] {
        assert!(names.contains(&wanted), "no case {wanted:?} in {names:?}");
    }
}

#[test]
fn every_held_item_in_the_table_has_one_short_why() {
    for case in cases() {
        let got = plan(&case.graph, &case.running, &case.params);
        for held in &got.held {
            assert!(!held.why.line.is_empty(), "{}: {:?}", case.name, held);
            assert!(
                held.why.line.len() <= WHY_BYTES,
                "{}: {:?}",
                case.name,
                held
            );
            assert!(
                held.why.line.starts_with(&format!("{} waits: ", held.item)),
                "{}: {:?}",
                case.name,
                held
            );
        }
    }
}

#[test]
fn a_why_in_json_carries_its_code_and_its_line() {
    let case = cases()
        .into_iter()
        .find(|c| c.name == "an exclusive clash")
        .unwrap_or_else(|| panic!("no case"));
    let got = plan(&case.graph, &case.running, &case.params);
    let json = serde_json::to_string(&got.held[0]).unwrap_or_else(|e| panic!("{e}"));
    assert_eq!(
        json,
        r#"{"item":"2","why":{"code":"exclusive","line":"2 waits: apart from 1: both write registry:keymap"}}"#
    );
}

#[test]
fn the_cycle_case_is_one_check_reports() {
    let case = cases()
        .into_iter()
        .find(|c| c.name == "a cycle")
        .unwrap_or_else(|| panic!("no case"));
    let problems = check(&case.graph);
    assert_eq!(
        problems.iter().map(ToString::to_string).collect::<Vec<_>>(),
        ["in a cycle: 1 2 3"]
    );
    assert_eq!(problems[0].code(), "cycle");
}
