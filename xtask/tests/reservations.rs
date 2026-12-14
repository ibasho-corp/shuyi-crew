//! The ticket lint's guard of reserved ids (ticket 0032), over a temporary
//! `tickets/` and an in-memory origin ([`FakeOrigin`]): a PR that adds a
//! ticket whose id isn't reserved for it fails, naming the command that
//! fixes it. The guard is Shuyi Crew's (`shuyi_crew::ids`, ticket 0034);
//! these are this repository's cases, PR #16 replayed among them.

use std::fs;
use std::path::{Path, PathBuf};

use xtask::ids::{self, FakeOrigin, MAIN, ref_name, reserve};
use xtask::ticket_lint::{NewId, Pr, new_ids, reservations};

const OWNER: &str = "ibasho-corp/shuyi-crew:t0033-new";
const BASE: &str = "base";

fn paths(list: &[&str]) -> Vec<String> {
    list.iter().map(|p| (*p).to_owned()).collect()
}

/// A temporary checkout whose `tickets/` holds `files`, listed as the
/// guard lists a checkout.
fn checkout(name: &str, files: &[&str]) -> Vec<String> {
    let root = PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join("reservations")
        .join(name);
    let _ = fs::remove_dir_all(&root);
    for file in files {
        let path = root.join(file);
        fs::create_dir_all(path.parent().unwrap_or(Path::new(".")))
            .unwrap_or_else(|e| panic!("{e}"));
        fs::write(&path, "---\n---\n").unwrap_or_else(|e| panic!("{e}"));
    }
    fs::write(root.join("tickets").join("README.md"), "").unwrap_or_else(|e| panic!("{e}"));
    ids::listed(&root).unwrap_or_else(|e| panic!("{e}"))
}

/// The base has 0001 (open) and 0002 (open).
fn base() -> Vec<String> {
    paths(&["tickets/open/0001-a.md", "tickets/open/0002-b.md"])
}

fn origin(local: Vec<String>, base: Vec<String>) -> FakeOrigin {
    FakeOrigin {
        local,
        revs: [(BASE.to_owned(), base.clone())].into(),
        main: base.into(),
        of: Some(Box::new(ids::ticket_of())),
        ..FakeOrigin::default()
    }
}

fn pr(owner: &str) -> Pr {
    Pr {
        base: Some(BASE.to_owned()),
        owner: Ok(owner.to_owned()),
    }
}

#[test]
fn a_new_unreserved_ticket_fails_naming_next_id_reserve() {
    let local = checkout(
        "unreserved",
        &[
            "tickets/open/0001-a.md",
            "tickets/open/0002-b.md",
            "tickets/open/0033-new.md",
        ],
    );
    let report = reservations(&origin(local, base()), &pr(OWNER));
    assert_eq!(report.errors.len(), 1, "{report:?}");
    let error = &report.errors[0];
    assert!(error.starts_with("tickets/open/0033-new.md: "), "{error}");
    assert!(
        error.contains("`cargo xtask next-id reserve ticket 0033`"),
        "{error}"
    );
}

#[test]
fn a_reserved_ticket_passes() {
    let local = checkout(
        "reserved",
        &["tickets/open/0001-a.md", "tickets/open/0033-new.md"],
    );
    let fake = origin(local, base()).with_ref(&ref_name(33), Some(OWNER));
    let report = reservations(&fake, &pr(OWNER));
    assert!(report.passes(), "{report:?}");
    assert!(report.warnings.is_empty(), "{report:?}");
}

#[test]
fn a_ref_naming_another_owner_fails_naming_it() {
    let local = checkout("other-owner", &["tickets/open/0033-new.md"]);
    let fake = origin(local, base()).with_ref(&ref_name(33), Some("ibasho-corp/shuyi-crew:other"));
    let report = reservations(&fake, &pr(OWNER));
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("reserved for ibasho-corp/shuyi-crew:other")),
        "{report:?}"
    );
}

#[test]
fn a_move_from_open_to_done_and_an_edit_pass_unreserved() {
    let local = checkout(
        "moved",
        &["tickets/done/0001-a.md", "tickets/open/0002-b.md"],
    );
    let report = reservations(&origin(local, base()), &pr(OWNER));
    assert!(report.passes(), "{report:?}");
    assert!(report.warnings.is_empty(), "{report:?}");
}

#[test]
fn a_rename_is_judged_by_its_new_id() {
    // A new slug keeps the base's id; a new id is new.
    let same = paths(&["tickets/open/0001-retitled.md", "tickets/open/0002-b.md"]);
    assert_eq!(new_ids(&same, &base()), Vec::<NewId>::new());
    let renumbered = paths(&["tickets/open/0001-a.md", "tickets/open/0030-b.md"]);
    assert_eq!(
        new_ids(&renumbered, &base()),
        vec![NewId {
            number: 30,
            path: "tickets/open/0030-b.md".to_owned(),
            on_base: None,
            given_before: None,
        }]
    );
}

#[test]
fn pr_16_before_its_renumber_fails() {
    // PR #15 merged its 0011; PR #16's branch still adds its own 0011.
    let base = paths(&[
        "tickets/open/0010-plan-says-what-can-run-now.md",
        "tickets/open/0011-land-reads-a-pull-requests-state.md",
    ]);
    let local = checkout(
        "pr-16",
        &[
            "tickets/open/0010-plan-says-what-can-run-now.md",
            "tickets/open/0011-land-reads-a-pull-requests-state.md",
            "tickets/open/0011-the-ticket-steps-are-a-plan-not-a-contract.md",
        ],
    );
    let owner = "ibasho-corp/shuyi-crew:claude/agent-harness-unhobbling-b7ca00";
    // Even a reservation of 0011 for it doesn't clear a collision.
    let fake = origin(local, base).with_ref(&ref_name(11), Some(owner));
    let report = reservations(&fake, &pr(owner));
    assert_eq!(report.errors.len(), 1, "{report:?}");
    let error = &report.errors[0];
    assert!(
        error.starts_with("tickets/open/0011-the-ticket-steps-are-a-plan-not-a-contract.md: "),
        "{error}"
    );
    assert!(
        error.contains("0011-land-reads-a-pull-requests-state.md"),
        "{error}"
    );
    assert!(error.contains("cargo xtask next-id ticket"), "{error}");
}

#[test]
fn pr_16_before_15_merged_fails_unreserved() {
    // At its first push the base had no 0011, and nothing reserved it.
    let base = paths(&["tickets/open/0010-plan-says-what-can-run-now.md"]);
    let local = checkout(
        "pr-16-first-push",
        &[
            "tickets/open/0010-plan-says-what-can-run-now.md",
            "tickets/open/0011-the-ticket-steps-are-a-plan-not-a-contract.md",
        ],
    );
    let owner = "ibasho-corp/shuyi-crew:claude/agent-harness-unhobbling-b7ca00";
    // PR #15 reserved 0011 first, as `next-id` would have.
    let fake = origin(local, base).with_ref(
        &ref_name(11),
        Some("ibasho-corp/shuyi-crew:t3704-local-merge-queue"),
    );
    let report = reservations(&fake, &pr(owner));
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("reserved for ibasho-corp/shuyi-crew:t3704-local-merge-queue")),
        "{report:?}"
    );
}

#[test]
fn a_forks_pr_reserved_only_on_the_fork_fails_until_a_maintainer_reserves_it_with_for() {
    let fork = "someone/shuyi-crew:fix-$USER";
    let local = checkout(
        "fork",
        &["tickets/open/0001-a.md", "tickets/open/0033-x.md"],
    );
    // The fork's own `origin` held its reservation: this repository has none.
    let fake = origin(local, base());
    let report = reservations(&fake, &pr(fork));
    assert!(
        report.errors.iter().any(|e| e.contains(
            "`cargo xtask next-id reserve ticket 0033 --for 'someone/shuyi-crew:fix-$USER'`"
        )),
        "{report:?}"
    );
    // A maintainer runs `next-id reserve ticket 0033 --for <head>` here.
    let out = reserve(&fake, 33, fork);
    assert!(out.errors.is_empty(), "{out:?}");
    let report = reservations(&fake, &pr(fork));
    assert!(report.passes(), "{report:?}");
}

#[test]
fn refs_that_cant_be_read_fail_with_base_and_warn_without() {
    let local = checkout("unreadable", &["tickets/open/0033-x.md"]);
    let mut fake = origin(local, base());
    fake.unreadable = Some("offline".to_owned());
    let report = reservations(&fake, &pr(OWNER));
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("can't be read (offline)")),
        "{report:?}"
    );
    // A local run: the base is where HEAD left origin/main.
    fake.revs.insert(MAIN.to_owned(), base());
    let local_run = Pr {
        base: None,
        owner: Ok(OWNER.to_owned()),
    };
    let report = reservations(&fake, &local_run);
    assert!(report.passes(), "{report:?}");
    assert_eq!(report.warnings.len(), 1, "{report:?}");
}

#[test]
fn a_head_that_cant_be_named_fails_the_new_tickets() {
    let local = checkout("no-owner", &["tickets/open/0033-x.md"]);
    let fake = origin(local, base()).with_ref(&ref_name(33), Some(OWNER));
    let report = reservations(
        &fake,
        &Pr {
            base: Some(BASE.to_owned()),
            owner: Err("HEAD is detached".to_owned()),
        },
    );
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("tickets/open/0033-x.md") && e.contains("HEAD is detached")),
        "{report:?}"
    );
}

#[test]
fn an_id_the_bases_history_gave_before_fails_even_reserved() {
    // 0003 merged, was reverted, and a later PR of the same head brings
    // another ticket under it while its ref survived.
    let local = checkout("given-before", &["tickets/open/0003-another.md"]);
    let mut fake = origin(local, base()).with_ref(&ref_name(3), Some(OWNER));
    fake.history = paths(&["tickets/open/0003-reverted.md"]);
    let report = reservations(&fake, &pr(OWNER));
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("given before") && e.contains("0003-reverted.md")),
        "{report:?}"
    );
}
