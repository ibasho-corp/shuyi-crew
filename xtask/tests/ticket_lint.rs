//! The ticket lint over fixture folders: one fixture per failure, and a
//! clean one that passes. Shuyi Engine's tickets are a fixed list here,
//! or a failure injected in place of `gh`, never the network.

use std::collections::BTreeSet;
use std::path::PathBuf;

use xtask::ticket_lint::{EngineTickets, GhEngineTickets, Report, lint};

/// Shuyi Engine with these ticket numbers.
struct Engine(&'static [&'static str]);

impl EngineTickets for Engine {
    fn numbers(&self) -> Result<BTreeSet<String>, String> {
        Ok(self.0.iter().map(|n| (*n).to_owned()).collect())
    }
}

/// Shuyi Engine's tickets can't be read.
struct Unreachable;

impl EngineTickets for Unreachable {
    fn numbers(&self) -> Result<BTreeSet<String>, String> {
        Err("injected failure".to_owned())
    }
}

/// Shuyi Engine with the one ticket the clean fixture names.
const ENGINE: Engine = Engine(&["3757", "3758"]);

fn fixture(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}

/// Lints a fixture that must fail with an error containing `expected`.
fn fails_with(name: &str, expected: &str) -> Report {
    let report = lint(&fixture(name), &ENGINE);
    assert!(!report.passes(), "{name} passed: {report:?}");
    assert!(
        report.errors.iter().any(|e| e.contains(expected)),
        "{name}: no error containing {expected:?} in {:?}",
        report.errors
    );
    report
}

#[test]
fn the_clean_fixture_passes() {
    let report = lint(&fixture("clean"), &ENGINE);
    assert!(report.passes(), "{report:?}");
    assert!(report.warnings.is_empty(), "{report:?}");
}

#[test]
fn a_missing_field_fails() {
    fails_with("missing-field", "field `effort` is missing");
}

#[test]
fn a_value_outside_its_list_fails() {
    fails_with("bad-value", "`status: doing` isn't one of");
}

#[test]
fn an_id_that_isnt_the_file_names_number_fails() {
    fails_with("id-mismatch", "isn't its file name's number, 0001");
}

#[test]
fn two_files_with_one_id_fail() {
    fails_with(
        "duplicate-id",
        "id \"0001\" is held by open/0001-first.md, done/0002-second.md",
    );
}

#[test]
fn a_blocker_that_is_no_ticket_here_fails() {
    fails_with("unknown-blocker", "blocked_by \"0009\" is no ticket");
}

#[test]
fn a_blocker_of_no_known_form_fails() {
    fails_with("bad-blocker", "blocked_by \"crew#0002\" is neither");
}

#[test]
fn a_parked_title_without_status_blocked_fails() {
    fails_with(
        "parked-not-blocked",
        "a `Parked:` title needs `status: blocked`",
    );
}

#[test]
fn a_done_ticket_without_follow_ups_fails() {
    fails_with("done-without-follow-ups", "need a `Follow-ups:` line");
}

/// `AGENTS.md` rule 14 (ticket 0023). The clean fixture holds the two
/// that pass: a done bug with `Guard: none, <why>` (0004) and a done
/// feature with no `Guard:` line (0003).
#[test]
fn a_done_bug_without_a_guard_fails() {
    let report = fails_with("done-bug-without-guard", "need a `Guard:` line");
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.starts_with("done/0001-first.md:")),
        "{:?}",
        report.errors
    );
}

#[test]
fn an_engine_id_that_doesnt_exist_fails() {
    let report = lint(&fixture("clean"), &Engine(&["3757"]));
    assert!(!report.passes(), "{report:?}");
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("\"engine#3758\" is no ticket of Shuyi Engine")),
        "{report:?}"
    );
}

#[test]
fn unreadable_engine_tickets_warn_and_pass() {
    let report = lint(&fixture("clean"), &Unreachable);
    assert!(report.passes(), "{report:?}");
    assert_eq!(report.warnings.len(), 1, "{report:?}");
    assert!(
        report.warnings[0].contains("injected failure"),
        "{report:?}"
    );
    assert!(report.warnings[0].contains("engine#3758"), "{report:?}");
}

#[test]
fn a_gh_that_cant_run_warns_and_passes() {
    let gh = GhEngineTickets {
        program: "shuyi-crew-no-such-gh-program".to_owned(),
    };
    let report = lint(&fixture("clean"), &gh);
    assert!(report.passes(), "{report:?}");
    assert_eq!(report.warnings.len(), 1, "{report:?}");
    assert!(report.warnings[0].contains("engine#3758"), "{report:?}");
}

/// Lints a fixture that must fail with exactly `expected`, one error each.
fn fails_with_only(name: &str, expected: &[&str]) {
    let report = lint(&fixture(name), &ENGINE);
    assert_eq!(report.errors, expected, "{name}");
}

/// The error of an either-order clause of `a` whose half `b` lacks.
fn no_other_half(a: &str, b: &str) -> String {
    format!(
        "open/{a}-t.md: its \"Either order with {b}\" has no other half: \
         open/{b}-t.md doesn't name {a} below its frontmatter"
    )
}

#[test]
fn an_either_order_clause_whose_other_ticket_doesnt_name_it_fails() {
    fails_with_only("either-order-missing", &[&no_other_half("0001", "0002")]);
}

#[test]
fn an_either_order_clause_named_back_passes() {
    let report = lint(&fixture("either-order-both"), &ENGINE);
    assert!(report.passes(), "{report:?}");
}

#[test]
fn an_either_order_clause_whose_other_ticket_is_done_passes() {
    let report = lint(&fixture("either-order-done"), &ENGINE);
    assert!(report.passes(), "{report:?}");
}

#[test]
fn an_either_order_clause_split_across_lines_is_found() {
    fails_with_only("either-order-split", &[&no_other_half("0001", "0002")]);
}

#[test]
fn a_three_id_either_order_clause_names_only_the_missing_half() {
    fails_with_only("either-order-three", &[&no_other_half("0001", "0004")]);
}

#[test]
fn a_lower_case_either_order_clause_is_found() {
    fails_with_only("either-order-lower-case", &[&no_other_half("0001", "0002")]);
}

#[test]
fn a_blocked_by_entry_is_no_other_half() {
    fails_with_only(
        "either-order-frontmatter",
        &[&no_other_half("0001", "0002")],
    );
}

#[test]
fn a_folder_with_no_tickets_folder_fails() {
    fails_with("no-such-fixture", "no tickets folder there");
}
