//! The ticket lint over fixture folders: one fixture per failure, and a
//! clean one that passes. Shuyi Engine's tickets are a fixed list here,
//! or a failure injected in place of `gh`, never the network.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use shuyi_crew::tickets::lint::{Gh, Numbers, Report, Siblings};
use xtask::ticket_lint::{
    ENGINE as REPOSITORY, ONE_POINT_ZERO_DECLARED, READY_ON_LANDING, landing, lint,
};

/// Shuyi Engine with these ticket numbers.
struct Engine(&'static [&'static str]);

impl Siblings for Engine {
    fn numbers(&self, repository: &str) -> Result<Numbers, String> {
        assert_eq!(repository, REPOSITORY);
        Ok(Numbers {
            open: self.0.iter().map(|n| (*n).to_owned()).collect(),
            done: BTreeSet::new(),
        })
    }
}

/// Shuyi Engine's tickets can't be read.
struct Unreachable;

impl Siblings for Unreachable {
    fn numbers(&self, _: &str) -> Result<Numbers, String> {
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
        "open/0001-first.md, done/0002-second.md: id \"0001\" is held by each of them",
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
            .any(|e| e.contains("\"engine#3758\" is no ticket of ibasho-corp/shuyi-engine")),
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
    let gh = Gh {
        program: "shuyi-crew-no-such-gh-program".into(),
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
         open/{b}-t.md doesn't name {a} below its frontmatter: say there what it does if {a} lands first"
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

/// Ticket 0206: only a release, which empties `changelog/`, names
/// `CHANGELOG.md`; any other ticket names its own file there.
#[test]
fn a_ticket_that_touches_the_shared_changelog_fails_naming_its_own_file() {
    fails_with_only(
        "changelog-touched",
        &[
            "open/0001-t.md: its `**Touches:**` names `CHANGELOG.md`, which only a release \
           writes: name `changelog/0001.md`, the ticket's own entry, or, for a release, \
           `changelog/` too",
        ],
    );
    for name in ["changelog-own-file", "changelog-release"] {
        let report = lint(&fixture(name), &ENGINE);
        assert!(report.passes(), "{name}: {report:?}");
    }
}

/// Ticket 0164: one fixture per way a change is in the wrong release,
/// each named with the release it belongs in.
#[test]
fn a_change_in_the_wrong_release_fails_naming_the_right_one() {
    fails_with_only(
        "release-fix-in-minor",
        &[
            "open/0001-t.md: its change is `fix` (from its `type`, as it has no `change:`), and \
           its milestone is 0.4.0: it belongs in a patch release (X.Y.Z with Z above 0, such as \
           0.4.1), the next one not yet out",
        ],
    );
    fails_with_only(
        "release-feature-in-patch",
        &[
            "open/0001-t.md: its change is `feature` (from its `type`, as it has no `change:`), \
           and its milestone is 0.3.1: it belongs in a minor release, such as 0.4.0",
        ],
    );
    fails_with_only(
        "release-breaking-with-version",
        &[
            "open/0001-t.md: its change is `breaking`, and its milestone is 1.0.0: it belongs in \
           a major release, and there is none until Nick declares 1.0: give it the milestone \
           `Later`",
        ],
    );
}

#[test]
fn a_release_that_waits_on_another_kind_fails_naming_both() {
    fails_with_only(
        "release-minor-waits-on-fix",
        &[
            "open/0001-t.md: the release 0.4.0 waits on open/0002-t.md, whose change is `fix`: \
           that belongs in a patch release (X.Y.Z with Z above 0, such as 0.4.1), the next one \
           not yet out",
        ],
    );
    fails_with_only(
        "release-patch-waits-on-feature",
        &[
            "open/0001-t.md: the release 0.3.1 waits on open/0002-t.md, whose change is \
           `feature`: that belongs in a minor release, such as 0.4.0",
        ],
    );
    fails_with_only(
        "release-other-milestone",
        &[
            "open/0001-t.md: the release 0.3.1 waits on open/0002-t.md, whose milestone is 0.3.2: \
           that belongs in the release of its milestone",
        ],
    );
}

/// The corrected twin of each fixture above, a `change` derived from the
/// type, and the milestones and blockers the check doesn't read.
#[test]
fn each_change_in_its_own_release_passes() {
    let report = lint(&fixture("release-kinds"), &ENGINE);
    assert!(report.passes(), "{report:?}");
}

#[test]
fn no_major_is_released_until_nick_declares_1_0() {
    const { assert!(!ONE_POINT_ZERO_DECLARED) };
    fails_with_only(
        "release-major",
        &[
            "open/0001-t.md: it releases 1.0.0, a major, and there is none until Nick declares \
           1.0 (`ONE_POINT_ZERO_DECLARED`, xtask/src/ticket_lint.rs)",
        ],
    );
}

/// The constant's own comment says what it takes to change it.
#[test]
fn the_1_0_constant_names_the_decisions_file() {
    let source = include_str!("../src/ticket_lint.rs");
    let Some((before, _)) = source.split_once("pub const ONE_POINT_ZERO_DECLARED") else {
        panic!("no `ONE_POINT_ZERO_DECLARED` in xtask/src/ticket_lint.rs");
    };
    assert!(
        before
            .lines()
            .rev()
            .take_while(|line| line.starts_with("///"))
            .any(|line| line.contains("`docs/decisions.md`")),
        "its comment no longer names `docs/decisions.md`"
    );
}

#[test]
fn a_folder_with_no_tickets_folder_fails() {
    fails_with("no-such-fixture", "no tickets folder there");
}

/// Ticket 0079: a blocker not yet a ticket is written by its form.
#[test]
fn a_blocker_not_yet_a_ticket_passes_by_its_form() {
    // `landing-split`'s 0076 waits on `engine#?graph-command`; ENGINE has
    // no such number, and the lint doesn't ask it.
    let report = lint(&fixture("landing-split"), &ENGINE);
    assert!(report.passes(), "{report:?}");
    assert!(report.warnings.is_empty(), "{report:?}");
}

#[test]
fn a_placeholder_of_no_known_form_fails() {
    fails_with(
        "bad-placeholder",
        "blocked_by \"engine#?Graph_Command\" isn't a blocker not yet a ticket",
    );
}

/// The base's tree: these paths, under `tickets/`.
fn base(paths: &[&str]) -> Vec<String> {
    let mut tree: Vec<String> = paths.iter().map(|p| format!("tickets/{p}")).collect();
    tree.push("README.md".to_owned());
    tree
}

/// The shape of #67: the PR moves 3732 to `done/` and adds 0074 blocked
/// only by it. 0075 says it is meant to start at once, 0076 waits on a
/// ticket not yet written, and 0077 is blocked by nothing: they pass.
#[test]
fn a_ticket_the_pr_adds_and_unblocks_alone_fails_naming_both_ways_out() {
    let errors = landing(&fixture("landing-split"), &base(&["open/3732-split.md"]));
    assert_eq!(errors.len(), 1, "{errors:?}");
    let error = &errors[0];
    assert!(
        error.starts_with("open/0074-leftover.md: this pull request adds it"),
        "{error}"
    );
    for way_out in ["engine#?<slug>", "?<slug>", READY_ON_LANDING, "(3732)"] {
        assert!(error.contains(way_out), "{way_out} not in {error}");
    }
}

#[test]
fn a_blocker_done_on_the_base_unblocks_a_ticket_the_pr_adds_too() {
    let errors = landing(&fixture("landing-split"), &base(&["done/3732-split.md"]));
    assert_eq!(errors.len(), 1, "{errors:?}");
    assert!(
        errors[0].starts_with("open/0074-leftover.md:"),
        "{errors:?}"
    );
}

#[test]
fn a_ticket_already_on_the_base_isnt_a_leftover() {
    let errors = landing(
        &fixture("landing-split"),
        &base(&[
            "open/3732-split.md",
            "open/0074-leftover.md",
            "open/0075-ready.md",
            "open/0076-placeholder.md",
            "open/0077-unblocked.md",
        ]),
    );
    assert_eq!(errors, Vec::<String>::new());
}

#[test]
fn a_follow_ups_item_that_names_no_ticket_fails() {
    let errors = landing(
        &fixture("landing-follow-ups"),
        &base(&[
            "open/3732-split.md",
            "open/0074-leftover.md",
            "open/0075-command.md",
        ]),
    );
    assert_eq!(
        errors.len(),
        2,
        "only 3732's and 0082's unnamed items: {errors:?}"
    );
    assert!(
        errors[0].starts_with("done/0082-unnamed.md: the Follow-ups item \"the rest of it\""),
        "{errors:?}"
    );
    assert!(
        errors[1].starts_with(
            "done/3732-split.md: the Follow-ups item \"the engine's ticket for its answer, \
             offered as a session of its own\" names no ticket"
        ),
        "{errors:?}"
    );
    assert!(errors[1].contains("Follow-ups: none"), "{errors:?}");
}

/// Ticket 0135: a follow-up is a written ticket. 0091's three forms of a
/// placeholder and 0092's id of no ticket fail; the items beside them
/// that name 0093, and 0093's own `none`, pass.
#[test]
fn a_follow_up_not_yet_written_fails() {
    let errors = landing(&fixture("landing-follow-ups-unwritten"), &base(&[]));
    let (placeholders, unknown) = errors.split_at(errors.len().min(3));
    for (error, item) in placeholders.iter().zip([
        "`?a-later-one` (later)",
        "engine#?the-engine-side",
        "`game#?the-game-side`",
    ]) {
        assert!(
            error.starts_with(&format!(
                "done/0091-placeholders.md: the Follow-ups item \"{item}\" is a placeholder"
            )),
            "{errors:?}"
        );
        assert!(
            error.contains("write the ticket with `write-ticket` and start the item with its id"),
            "{errors:?}"
        );
    }
    assert_eq!(unknown.len(), 1, "{errors:?}");
    assert!(
        unknown[0].starts_with(
            "done/0092-unknown.md: the Follow-ups item \"0099 (never written)\" names 0099, \
             no ticket in open/ or done/"
        ),
        "{errors:?}"
    );
}

#[test]
fn a_ticket_done_on_the_base_isnt_read_again() {
    let errors = landing(
        &fixture("landing-follow-ups"),
        &base(&[
            "done/3732-split.md",
            "done/0080-none.md",
            "done/0081-named.md",
            "done/0082-unnamed.md",
            "open/0074-leftover.md",
            "open/0075-command.md",
        ]),
    );
    assert_eq!(errors, Vec::<String>::new());
}

/// Links the folder `at` to the folder `to`: a junction on Windows, which
/// needs no right of its own.
fn link_folder(to: &Path, at: &Path) {
    #[cfg(unix)]
    std::os::unix::fs::symlink(to, at).unwrap_or_else(|e| panic!("{e}"));
    #[cfg(windows)]
    {
        // `mklink` reads a `/` as a switch.
        let own = |path: &Path| path.components().collect::<PathBuf>();
        let out = std::process::Command::new("cmd")
            .args(["/c", "mklink", "/J"])
            .args([own(at), own(to)])
            .output()
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(out.status.success(), "{out:?}");
    }
}

/// Ticket 0271: only this repository's ticket files are read, so a
/// `tickets/` that is itself a link is refused, though what it leads to
/// would pass.
#[test]
fn a_linked_tickets_folder_is_refused_and_never_read() {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("linked-tickets");
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap_or_else(|e| panic!("{e}"));
    let at = root.join("tickets");
    link_folder(&fixture("bad-value"), &at);
    let report = lint(&at, &ENGINE);
    let [error] = report.errors.as_slice() else {
        panic!("{report:?}");
    };
    assert!(error.contains("tickets: is a link"), "{error}");
    assert_eq!(landing(&at, &base(&[])), Vec::<String>::new());
    let read = xtask::tickets::footprint(&at, &root, "0001");
    assert!(read.is_err_and(|e| e.contains("is a link")));
}
