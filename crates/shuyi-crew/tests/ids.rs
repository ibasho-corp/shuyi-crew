//! The allocator, the re-check and the guard over an in-memory origin
//! ([`FakeOrigin`]), by kind (ticket 0034; the cases of ticket 0032's
//! tests, which ran them on this repository's tickets alone). No git, no
//! project command: the fake's `of` says which paths are ids.

use std::cell::Cell;

use shuyi_crew::ids::{
    ByPath, Change, FakeOrigin, Found, Held, Ids, Kind, MAIN, NotCreated, OpenChange, OpenList,
    Origin, Outcome, Report, Says,
};

const OWNER: &str = "ibasho-corp/project:t0040-mine";

fn paths(list: &[&str]) -> Vec<String> {
    list.iter().map(|p| (*p).to_owned()).collect()
}

/// The fixture project's ids: `tickets/{open,done}/NNNN-slug.md` are
/// tickets, `docs/adr/NNNN-slug.md` ADRs.
fn of(path: &str) -> Option<(String, u32)> {
    let (dir, file) = path.rsplit_once('/')?;
    let kind = match dir {
        "tickets/open" | "tickets/done" => "ticket",
        "docs/adr" => "adr",
        _ => return None,
    };
    let (number, slug) = file.strip_suffix(".md")?.split_once('-')?;
    (number.len() == 4 && !slug.is_empty())
        .then(|| number.parse().ok())
        .flatten()
        .map(|n| (kind.to_owned(), n))
}

fn kinds() -> [Kind; 2] {
    [
        Kind::new("ticket", 4, 1, Some(3700)),
        Kind::new("adr", 4, 100, None),
    ]
}

fn change(head: &str, files: &[&str]) -> OpenChange {
    OpenChange {
        head: head.to_owned(),
        name: None,
        paths: paths(files),
        complete: true,
    }
}

/// `main` has tickets 0001, 0002, 0010 (a gap before it), the 37xx outside
/// the range, and ADR 0100.
fn origin() -> FakeOrigin {
    FakeOrigin {
        main: paths(&[
            "tickets/done/0001-a.md",
            "tickets/open/0002-b.md",
            "tickets/open/0010-c.md",
            "tickets/open/3705-moved.md",
            "tickets/done/3768-moved.md",
            "tickets/README.md",
            "docs/adr/0100-first.md",
        ])
        .into(),
        of: Some(Box::new(ByPath(of))),
        ..FakeOrigin::default()
    }
}

fn ticket() -> Kind {
    kinds()[0].clone()
}

fn next(origin: &dyn Origin, kind: &Kind, count: u32, dry_run: bool) -> Outcome {
    let all = kinds();
    Ids::new(origin, &all, Says::default()).next(kind, count, dry_run, Ok(OWNER.to_owned()))
}

fn reserve(origin: &dyn Origin, kind: &Kind, number: u32, owner: &str) -> Outcome {
    let all = kinds();
    Ids::new(origin, &all, Says::default()).reserve(kind, number, owner)
}

fn check(origin: &dyn Origin, owner: &str) -> Report {
    let all = kinds();
    Ids::new(origin, &all, Says::default()).check(&Change {
        base: Some(MAIN.to_owned()),
        owner: Ok(owner.to_owned()),
    })
}

// ---- The allocator -------------------------------------------------------

#[test]
fn it_skips_what_main_its_history_an_open_change_and_a_reservation_hold() {
    let mut fake = origin();
    fake.local = paths(&["tickets/open/0011-mine-unpushed.md"]);
    fake.history = paths(&["tickets/open/0012-reverted.md"]);
    fake.open = Some(Ok(vec![change(
        "ibasho-corp/project:t3704-x",
        &["tickets/open/0013-in-a-change.md", "src/lib.rs"],
    )]));
    let fake = fake.with_ref(&ticket().ref_name(14), Some("ibasho-corp/project:other"));
    let out = next(&fake, &ticket(), 1, true);
    assert_eq!(out.lines, vec!["0015"], "{out:?}");
    assert!(out.warnings.is_empty() && out.errors.is_empty(), "{out:?}");
}

#[test]
fn it_never_fills_a_gap_or_gives_an_id_outside_its_range() {
    // 0003 to 0009 are free, 3705 and 3768 are past `below`: 0011 is next.
    let out = next(&origin(), &ticket(), 1, true);
    assert_eq!(out.lines, vec!["0011"], "{out:?}");
    // The ADRs start at 0100 and are their own: ticket 0011 doesn't count.
    let adr = kinds()[1].clone();
    let out = next(&origin(), &adr, 1, true);
    assert_eq!(out.lines, vec!["0101"], "{out:?}");
    // A full range is an error, never an id past it.
    let fake = origin();
    fake.main
        .borrow_mut()
        .push("tickets/open/3699-last.md".to_owned());
    let out = next(&fake, &ticket(), 1, true);
    assert!(out.lines.is_empty(), "{out:?}");
    assert!(
        out.errors
            .iter()
            .any(|e| e.contains("no ticket id is left")),
        "{out:?}"
    );
}

#[test]
fn count_gives_that_many_in_order_and_reserves_each() {
    let fake = origin();
    let out = next(&fake, &ticket(), 3, false);
    assert_eq!(out.lines, vec!["0011", "0012", "0013"], "{out:?}");
    let owners = fake.owners();
    for id in [11, 12, 13] {
        assert_eq!(
            owners.get(&ticket().ref_name(id)),
            Some(&Some(OWNER.to_owned()))
        );
    }
    assert_eq!(owners.len(), 3);
}

#[test]
fn dry_run_creates_no_ref() {
    let fake = origin();
    let out = next(&fake, &ticket(), 2, true);
    assert_eq!(out.lines, vec!["0011", "0012"]);
    assert!(fake.owners().is_empty());
}

#[test]
fn a_lost_race_takes_the_next_id() {
    let fake = origin();
    fake.races.borrow_mut().insert(ticket().ref_name(11));
    let out = next(&fake, &ticket(), 1, false);
    assert_eq!(out.lines, vec!["0012"], "{out:?}");
    let owners = fake.owners();
    assert_eq!(
        owners.get(&ticket().ref_name(11)),
        Some(&Some("other/repo:racer".to_owned()))
    );
    assert_eq!(
        owners.get(&ticket().ref_name(12)),
        Some(&Some(OWNER.to_owned()))
    );
}

#[test]
fn more_lost_races_than_retries_fail() {
    let fake = origin();
    for id in 11..=20 {
        fake.races.borrow_mut().insert(ticket().ref_name(id));
    }
    let out = next(&fake, &ticket(), 1, false);
    assert!(out.lines.is_empty(), "{out:?}");
    assert!(
        out.errors.iter().any(|e| e.contains("lost 6 ids in a row")),
        "{out:?}"
    );
}

#[test]
fn a_won_ref_whose_id_then_shows_on_main_is_let_go_and_the_next_taken() {
    let mut fake = origin();
    // 0011 merges between the first read and the re-check.
    fake.later_main = paths(&["tickets/open/0011-merged-meanwhile.md"]);
    let out = next(&fake, &ticket(), 1, false);
    assert_eq!(out.lines, vec!["0012"], "{out:?}");
    let owners = fake.owners();
    assert!(!owners.contains_key(&ticket().ref_name(11)), "{owners:?}");
    assert!(owners.contains_key(&ticket().ref_name(12)), "{owners:?}");
}

#[test]
fn the_recheck_reads_mains_history_too() {
    // 0011 merges and is reverted between the first read and the re-check.
    let mut fake = origin();
    fake.later_history = paths(&["tickets/open/0011-merged-then-reverted.md"]);
    let out = next(&fake, &ticket(), 1, false);
    assert_eq!(out.lines, vec!["0012"], "{out:?}");
    assert!(!fake.owners().contains_key(&ticket().ref_name(11)));
}

#[test]
fn the_recheck_finds_an_id_an_open_change_took_meanwhile() {
    let fake = FakeOrigin {
        open: Some(Ok(Vec::new())),
        ..origin()
    };
    // The first read lists no change; the re-check one with 0011.
    let later = Later {
        inner: fake,
        calls: Cell::new(0),
        then: Ok(vec![change(
            "someone/project:theirs",
            &["tickets/open/0011-theirs.md"],
        )]),
    };
    let out = next(&later, &ticket(), 1, false);
    assert_eq!(out.lines, vec!["0012"], "{out:?}");
    assert!(!later.inner.owners().contains_key(&ticket().ref_name(11)));
}

#[test]
fn a_refused_push_prints_the_ids_not_reserved_and_does_not_fail() {
    let mut fake = origin();
    fake.refuse = Some("permission denied".to_owned());
    let out = next(&fake, &ticket(), 2, false);
    assert_eq!(out.lines, vec!["0011", "0012"], "{out:?}");
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(
        out.warnings
            .iter()
            .any(|w| w.starts_with("not reserved: permission denied")
                && w.contains("`shuyi-crew id reserve ticket <number>`")),
        "{out:?}"
    );
    assert!(fake.owners().is_empty());
}

#[test]
fn a_detached_head_prints_the_ids_not_reserved() {
    let fake = origin();
    let all = kinds();
    let out = Ids::new(&fake, &all, Says::default()).next(
        &all[0],
        1,
        false,
        Err("HEAD is detached".to_owned()),
    );
    assert_eq!(out.lines, vec!["0011"]);
    assert!(out.warnings.iter().any(|w| w.contains("not reserved")));
    assert!(fake.owners().is_empty());
}

#[test]
fn open_changes_that_cant_be_read_or_arent_named_are_a_warning() {
    let mut fake = origin();
    fake.open = Some(Err("offline".to_owned()));
    let out = next(&fake, &ticket(), 1, true);
    assert_eq!(out.lines, vec!["0011"]);
    assert!(
        out.warnings
            .iter()
            .any(|w| w.contains("offline") && w.contains("check them by hand")),
        "{out:?}"
    );
    let fake = FakeOrigin {
        no_open: true,
        ..origin()
    };
    let out = next(&fake, &ticket(), 1, true);
    assert_eq!(out.lines, vec!["0011"]);
    assert!(
        out.warnings.iter().any(|w| w.contains("no `ids.open`")),
        "{out:?}"
    );
}

#[test]
fn a_reserving_run_prunes_the_refs_whose_id_is_on_main_and_keeps_the_rest() {
    let fake = origin()
        .with_ref(&ticket().ref_name(2), Some("o/r:merged"))
        .with_ref(&ticket().ref_name(9), Some("o/r:never-used"));
    let out = next(&fake, &ticket(), 1, false);
    assert_eq!(out.lines, vec!["0011"], "{out:?}");
    let owners = fake.owners();
    assert!(!owners.contains_key(&ticket().ref_name(2)), "{owners:?}");
    assert!(owners.contains_key(&ticket().ref_name(9)), "{owners:?}");
}

#[test]
fn an_of_that_names_an_unknown_kind_is_an_error() {
    let fake = FakeOrigin {
        of: Some(Box::new(ByPath(|_: &str| Some(("tikcet".to_owned(), 5))))),
        ..origin()
    };
    let out = next(&fake, &ticket(), 1, true);
    assert!(out.errors.iter().any(|e| e.contains("`tikcet`")), "{out:?}");
}

// ---- Reserving a chosen id -----------------------------------------------

#[test]
fn reserve_fails_naming_main_and_its_history() {
    let out = reserve(&origin(), &ticket(), 10, OWNER);
    assert!(
        out.errors
            .iter()
            .any(|e| e.contains("on origin/main (tickets/open/0010-c.md)")),
        "{out:?}"
    );
    let mut fake = origin();
    fake.history = paths(&["tickets/open/0042-reverted.md"]);
    let out = reserve(&fake, &ticket(), 42, OWNER);
    assert!(
        out.errors
            .iter()
            .any(|e| e.contains("given before") && e.contains("0042-reverted.md")),
        "{out:?}"
    );
}

#[test]
fn reserve_fails_naming_another_open_change_but_not_the_owners_own() {
    let mut fake = origin();
    fake.open = Some(Ok(vec![
        OpenChange {
            name: Some("PR #16".to_owned()),
            ..change("ibasho-corp/project:other", &["tickets/open/0011-x.md"])
        },
        change(OWNER, &["tickets/open/0012-mine.md"]),
    ]));
    let out = reserve(&fake, &ticket(), 11, OWNER);
    assert!(
        out.errors.iter().any(|e| e.contains("in PR #16")),
        "{out:?}"
    );
    let out = reserve(&fake, &ticket(), 12, OWNER);
    assert!(out.errors.is_empty(), "{out:?}");
    assert_eq!(
        out.lines,
        vec![format!("reserved {} for {OWNER}", ticket().ref_name(12))]
    );
}

#[test]
fn reserve_fails_naming_another_owners_ref_and_accepts_its_own() {
    let fake = origin().with_ref(&ticket().ref_name(11), Some("someone/project:theirs"));
    let out = reserve(&fake, &ticket(), 11, OWNER);
    assert!(
        out.errors
            .iter()
            .any(|e| e.contains("reserved for someone/project:theirs")),
        "{out:?}"
    );
    let out = reserve(&fake, &ticket(), 11, "SOMEONE/Project:theirs");
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(out.lines[0].contains("already reserved"), "{out:?}");
}

#[test]
fn reserve_refuses_an_id_outside_its_kinds_range() {
    for number in [0, 3700, 3769] {
        let out = reserve(&origin(), &ticket(), number, OWNER);
        assert!(
            out.errors
                .iter()
                .any(|e| e.contains("they run 0001 to 3699")),
            "{number}: {out:?}"
        );
    }
}

#[test]
fn a_reserve_that_loses_to_its_own_owner_checks_main_again() {
    let mut fake = origin();
    fake.own_races.borrow_mut().insert(ticket().ref_name(11));
    // 0011 merges after the first read: the race's winner left its ref.
    fake.later_main = paths(&["tickets/open/0011-merged.md"]);
    let out = reserve(&fake, &ticket(), 11, OWNER);
    assert!(
        out.errors.iter().any(|e| e.contains("on origin/main")),
        "{out:?}"
    );
    // Taken over before the re-check, the ref was this run's to let go.
    assert!(!fake.owners().contains_key(&ticket().ref_name(11)));
    // Without the merge, the same race is a success.
    let fake = origin();
    fake.own_races.borrow_mut().insert(ticket().ref_name(11));
    let out = reserve(&fake, &ticket(), 11, OWNER);
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(out.lines[0].contains("already reserved"), "{out:?}");
}

#[test]
fn a_ref_written_in_other_digits_still_holds_its_number() {
    // Made while the kind was written with two digits.
    let fake = origin().with_ref("refs/shuyi-crew/ids/ticket/11", Some("o/r:old"));
    let out = next(&fake, &ticket(), 1, true);
    assert_eq!(out.lines, vec!["0012"], "{out:?}");
    let out = reserve(&fake, &ticket(), 11, OWNER);
    assert!(
        out.errors
            .iter()
            .any(|e| e.contains("refs/shuyi-crew/ids/ticket/11") && e.contains("other digits")),
        "{out:?}"
    );
    assert!(!fake.owners().contains_key(&ticket().ref_name(11)));
}

#[test]
fn a_confirming_reserve_takes_its_owners_ref_over() {
    let fake = origin().with_ref(&ticket().ref_name(11), Some(OWNER));
    let name = ticket().ref_name(11);
    let before = fake.refs.borrow()[&name].0.clone();
    let out = reserve(&fake, &ticket(), 11, OWNER);
    assert!(out.errors.is_empty(), "{out:?}");
    let after = fake.refs.borrow()[&name].clone();
    assert_ne!(
        after.0, before,
        "the earlier run's commit no longer holds it"
    );
    assert_eq!(after.1.as_deref(), Some(OWNER));
    // The run that made it can't delete it with its own commit any more.
    assert!(fake.delete(&name, &before).is_err());
}

#[test]
fn a_confirming_reserve_checks_after_it_takes_the_ref_over() {
    // 0011 merges after the first read: the re-check, run after the
    // take-over, sees it, and the ref (now this run's) is let go.
    let name = ticket().ref_name(11);
    let mut fake = origin().with_ref(&name, Some(OWNER));
    let before = fake.refs.borrow()[&name].0.clone();
    fake.later_main = paths(&["tickets/open/0011-merged-meanwhile.md"]);
    let out = reserve(&fake, &ticket(), 11, OWNER);
    assert!(
        out.errors.iter().any(|e| e.contains("on origin/main")),
        "{out:?}"
    );
    assert!(!fake.owners().contains_key(&name), "let go");
    assert!(fake.delete(&name, &before).is_err());
}

#[test]
fn a_reservation_the_recheck_couldnt_verify_says_so() {
    let fake = FakeOrigin {
        open: Some(Ok(Vec::new())),
        ..origin()
    };
    // The open changes are read the first time and fail the re-check.
    let flaky = Later {
        inner: fake,
        calls: Cell::new(0),
        then: Err("offline".to_owned()),
    };
    let out = reserve(&flaky, &ticket(), 11, OWNER);
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(out.lines[0].contains("NOT VERIFIED"), "{out:?}");
}

#[test]
fn an_id_new_the_recheck_couldnt_verify_says_so() {
    let fake = FakeOrigin {
        open: Some(Ok(Vec::new())),
        ..origin()
    };
    let flaky = Later {
        inner: fake,
        calls: Cell::new(0),
        then: Err("offline".to_owned()),
    };
    let out = next(&flaky, &ticket(), 1, false);
    assert_eq!(out.lines, vec!["0011"], "one id a line: {out:?}");
    assert!(
        out.warnings
            .iter()
            .any(|w| w.contains("NOT VERIFIED") && w.contains("offline")),
        "{out:?}"
    );
}

#[test]
fn a_cut_open_list_still_refuses_a_conflict_it_shows_and_leaves_the_rest_unverified() {
    let mut fake = origin();
    fake.open = Some(Ok(vec![change(
        "ibasho-corp/project:other",
        &["tickets/open/0042-x.md"],
    )]));
    fake.open_cut = true;
    let out = reserve(&fake, &ticket(), 42, OWNER);
    assert!(
        out.errors
            .iter()
            .any(|e| e.contains("in the open change from ibasho-corp/project:other")),
        "{out:?}"
    );
    let out = next(&fake, &ticket(), 1, true);
    assert_eq!(out.lines, vec!["0043"], "past the change it shows: {out:?}");
    assert!(
        out.warnings.iter().any(|w| w.contains("more may be open")),
        "{out:?}"
    );
    let out = reserve(&fake, &ticket(), 50, OWNER);
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(out.lines[0].contains("NOT VERIFIED"), "{out:?}");
    // A change whose paths weren't all listed is the same.
    let mut fake = origin();
    fake.open = Some(Ok(vec![OpenChange {
        complete: false,
        ..change("ibasho-corp/project:other", &[])
    }]));
    let out = reserve(&fake, &ticket(), 50, OWNER);
    assert!(out.lines[0].contains("NOT VERIFIED"), "{out:?}");
}

#[test]
fn every_ref_written_is_under_refs_shuyi_crew_ids_kind() {
    let fake = origin();
    let _ = next(&fake, &ticket(), 3, false);
    let _ = reserve(&fake, &ticket(), 20, OWNER);
    let _ = next(&fake, &kinds()[1], 1, false);
    let names: Vec<String> = fake.owners().into_keys().collect();
    assert_eq!(names.len(), 5, "{names:?}");
    for name in &names {
        assert!(
            name.starts_with("refs/shuyi-crew/ids/ticket/")
                || name.starts_with("refs/shuyi-crew/ids/adr/"),
            "{name}"
        );
    }
    assert!(names.contains(&"refs/shuyi-crew/ids/adr/0101".to_owned()));
}

// ---- The guard -----------------------------------------------------------

/// A guard's origin: `base` is `main`, the checkout `local`.
fn guarded(local: &[&str], base: &[&str]) -> FakeOrigin {
    FakeOrigin {
        local: paths(local),
        main: paths(base).into(),
        ..origin()
    }
}

#[test]
fn a_new_unreserved_id_fails_naming_id_reserve() {
    let fake = guarded(
        &["tickets/open/0001-a.md", "tickets/open/0033-new.md"],
        &["tickets/open/0001-a.md"],
    );
    let report = check(&fake, OWNER);
    assert_eq!(report.errors.len(), 1, "{report:?}");
    let error = &report.errors[0];
    assert!(error.starts_with("tickets/open/0033-new.md: "), "{error}");
    assert!(
        error.contains("`shuyi-crew id reserve ticket 0033`"),
        "{error}"
    );
}

#[test]
fn a_reserved_id_passes_and_each_kind_is_judged() {
    let fake = guarded(&["tickets/open/0033-new.md", "docs/adr/0101-new.md"], &[])
        .with_ref(&ticket().ref_name(33), Some(OWNER));
    let report = check(&fake, OWNER);
    assert_eq!(report.errors.len(), 1, "{report:?}");
    assert!(report.errors[0].contains("adr 0101"), "{report:?}");
    let fake = fake.with_ref(&kinds()[1].ref_name(101), Some(OWNER));
    let report = check(&fake, OWNER);
    assert!(report.passes(), "{report:?}");
    assert!(report.warnings.is_empty(), "{report:?}");
    assert_eq!(
        report.held,
        vec![ticket().ref_name(33), kinds()[1].ref_name(101)],
        "the reservations it passed on"
    );
}

// Guard of ticket 0036: what the guard passed on is read again, and a
// reservation gone or another's since fails.
#[test]
fn a_reservation_gone_or_taken_since_the_guard_is_no_longer_held() {
    let all = kinds();
    let ticket_ref = ticket().ref_name(33);
    let adr_ref = all[1].ref_name(101);
    let held = vec![ticket_ref.clone(), adr_ref.clone()];
    let fake = guarded(&["tickets/open/0033-new.md", "docs/adr/0101-new.md"], &[])
        .with_ref(&ticket_ref, Some(OWNER))
        .with_ref(&adr_ref, Some(OWNER));
    let ids = Ids::new(&fake, &all, Says::default());
    assert_eq!(ids.still_held(&held, OWNER), Ok(()));
    // The same head under another case of the repository is the same.
    assert_eq!(
        ids.still_held(&held, &OWNER.replace("ibasho-corp", "Ibasho-Corp")),
        Ok(())
    );
    assert_eq!(ids.still_held(&[], OWNER), Ok(()));

    // The ticket's reservation goes; the ADR's is another head's now.
    fake.refs.borrow_mut().remove(&ticket_ref);
    fake.refs.borrow_mut().insert(
        adr_ref.clone(),
        ("c9".to_owned(), Some("someone/project:theirs".to_owned())),
    );
    let errors = ids
        .still_held(&held, OWNER)
        .err()
        .unwrap_or_else(|| panic!("passed"));
    assert_eq!(errors.len(), 2, "{errors:?}");
    assert!(errors[0].contains(&ticket_ref), "{errors:?}");
    assert!(errors[0].contains("is gone now"), "{errors:?}");
    assert!(
        errors[0].contains("`shuyi-crew id reserve ticket 0033`"),
        "{errors:?}"
    );
    assert!(errors[1].contains(&adr_ref), "{errors:?}");
    assert!(
        errors[1].contains("reserved for someone/project:theirs now"),
        "{errors:?}"
    );
}

#[test]
fn two_new_paths_with_one_id_collide_even_reserved() {
    let fake = guarded(
        &["tickets/open/0033-first.md", "tickets/open/0033-second.md"],
        &[],
    )
    .with_ref(&ticket().ref_name(33), Some(OWNER));
    let report = check(&fake, OWNER);
    assert_eq!(report.errors.len(), 1, "{report:?}");
    let error = &report.errors[0];
    assert!(
        error.starts_with("tickets/open/0033-second.md: "),
        "{error}"
    );
    assert!(
        error.contains("new in tickets/open/0033-first.md too"),
        "{error}"
    );
}

#[test]
fn an_id_reserved_for_another_head_fails_naming_it() {
    let fake = guarded(&["tickets/open/0033-new.md"], &[])
        .with_ref(&ticket().ref_name(33), Some("ibasho-corp/project:other"));
    let report = check(&fake, OWNER);
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("reserved for ibasho-corp/project:other")),
        "{report:?}"
    );
}

#[test]
fn moves_and_renames_keep_their_id() {
    // 0001 moved to done/ and 0002 renamed: no id is new.
    let fake = guarded(
        &["tickets/done/0001-a.md", "tickets/open/0002-retitled.md"],
        &["tickets/open/0001-a.md", "tickets/open/0002-b.md"],
    );
    let report = check(&fake, OWNER);
    assert!(report.passes() && report.warnings.is_empty(), "{report:?}");
    // A renumbered one is judged by its new id.
    let fake = guarded(
        &["tickets/open/0001-a.md", "tickets/open/0030-b.md"],
        &["tickets/open/0001-a.md", "tickets/open/0002-b.md"],
    );
    let report = check(&fake, OWNER);
    assert!(
        report.errors.iter().any(|e| e.contains("ticket 0030")),
        "{report:?}"
    );
}

#[test]
fn a_second_path_with_an_id_the_base_has_collides_reserved_or_not() {
    // Ticket 0032's PR #16: its branch adds a second 0011 after #15 merged.
    let fake = guarded(
        &[
            "tickets/open/0011-land-reads-a-pull-requests-state.md",
            "tickets/open/0011-the-ticket-steps-are-a-plan-not-a-contract.md",
        ],
        &["tickets/open/0011-land-reads-a-pull-requests-state.md"],
    )
    .with_ref(&ticket().ref_name(11), Some(OWNER));
    let report = check(&fake, OWNER);
    assert_eq!(report.errors.len(), 1, "{report:?}");
    let error = &report.errors[0];
    assert!(
        error.starts_with("tickets/open/0011-the-ticket-steps-are-a-plan-not-a-contract.md: "),
        "{error}"
    );
    assert!(error.contains("already the base's"), "{error}");
    assert!(error.contains("`shuyi-crew id new ticket`"), "{error}");
}

#[test]
fn an_id_the_bases_history_gave_before_fails_even_reserved() {
    let mut fake = guarded(&["tickets/open/0003-another.md"], &[])
        .with_ref(&ticket().ref_name(3), Some(OWNER));
    fake.history = paths(&["tickets/open/0003-reverted.md"]);
    let report = check(&fake, OWNER);
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("given before") && e.contains("0003-reverted.md")),
        "{report:?}"
    );
}

#[test]
fn a_new_id_outside_the_range_fails_naming_the_range() {
    let fake = guarded(&["tickets/open/3769-x.md"], &[]);
    let report = check(&fake, OWNER);
    assert!(
        report.errors.iter().any(|e| e.contains("0001 to 3699")),
        "{report:?}"
    );
}

#[test]
fn a_forks_change_fails_until_a_maintainer_reserves_it_with_for() {
    let fork = "someone/project:fix-$USER";
    let fake = guarded(&["tickets/open/0033-x.md"], &[]);
    let report = check(&fake, fork);
    assert!(
        report
            .errors
            .iter()
            .any(|e| e
                .contains("`shuyi-crew id reserve ticket 0033 --for 'someone/project:fix-$USER'`")),
        "{report:?}"
    );
    let out = reserve(&fake, &ticket(), 33, fork);
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(check(&fake, fork).passes());
}

#[test]
fn refs_that_cant_be_read_fail_with_a_base_and_warn_without() {
    let mut fake = guarded(&["tickets/open/0033-x.md"], &[]);
    fake.unreadable = Some("offline".to_owned());
    let report = check(&fake, OWNER);
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("can't be read (offline)")),
        "{report:?}"
    );
    let all = kinds();
    let report = Ids::new(&fake, &all, Says::default()).check(&Change {
        base: None,
        owner: Ok(OWNER.to_owned()),
    });
    assert!(report.passes(), "{report:?}");
    assert_eq!(report.warnings.len(), 1, "{report:?}");
}

#[test]
fn a_head_that_cant_be_named_fails_the_new_ids() {
    let fake =
        guarded(&["tickets/open/0033-x.md"], &[]).with_ref(&ticket().ref_name(33), Some(OWNER));
    let all = kinds();
    let report = Ids::new(&fake, &all, Says::default()).check(&Change {
        base: Some(MAIN.to_owned()),
        owner: Err("HEAD is detached".to_owned()),
    });
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("tickets/open/0033-x.md") && e.contains("HEAD is detached")),
        "{report:?}"
    );
}

#[test]
fn messages_name_the_projects_own_commands_when_it_wraps_them() {
    let fake = guarded(&["tickets/open/0033-new.md"], &[]);
    let all = kinds();
    let says = Says {
        new: "cargo xtask next-id".to_owned(),
        reserve: "cargo xtask next-id reserve".to_owned(),
    };
    let report = Ids::new(&fake, &all, says).check(&Change {
        base: Some(MAIN.to_owned()),
        owner: Ok(OWNER.to_owned()),
    });
    assert!(
        report.errors[0].contains("`cargo xtask next-id reserve ticket 0033`"),
        "{report:?}"
    );
}

// ---- An origin whose open changes change after the first read -------------

/// An origin whose open changes are `then` from their second read on.
struct Later {
    inner: FakeOrigin,
    calls: Cell<u32>,
    then: Result<Vec<OpenChange>, String>,
}

impl Origin for Later {
    fn main_rev(&self) -> String {
        self.inner.main_rev()
    }
    fn main_name(&self) -> String {
        self.inner.main_name()
    }
    fn fetch_main(&self) -> Result<(), String> {
        self.inner.fetch_main()
    }
    fn tree(&self, rev: &str) -> Result<Vec<String>, String> {
        self.inner.tree(rev)
    }
    fn merge_base(&self) -> Result<String, String> {
        self.inner.merge_base()
    }
    fn local(&self) -> Result<Vec<String>, String> {
        self.inner.local()
    }
    fn history(&self, rev: &str) -> Result<Vec<String>, String> {
        self.inner.history(rev)
    }
    fn open(&self) -> Option<Result<OpenList, String>> {
        self.calls.set(self.calls.get() + 1);
        if self.calls.get() > 1 {
            return Some(self.then.clone().map(|changes| OpenList {
                changes,
                complete: true,
            }));
        }
        self.inner.open()
    }
    fn by_hand(&self) -> String {
        self.inner.by_hand()
    }
    fn of(&self, paths: &[String]) -> Result<Vec<Found>, String> {
        self.inner.of(paths)
    }
    fn reserved(&self, prefix: &str) -> Result<Vec<Held>, String> {
        self.inner.reserved(prefix)
    }
    fn owner(&self, held: &Held) -> Result<Option<String>, String> {
        self.inner.owner(held)
    }
    fn create(&self, name: &str, owner: &str) -> Result<String, NotCreated> {
        self.inner.create(name, owner)
    }
    fn replace(&self, name: &str, old: &str, owner: &str) -> Result<String, String> {
        self.inner.replace(name, old, owner)
    }
    fn delete(&self, name: &str, commit: &str) -> Result<(), String> {
        self.inner.delete(name, commit)
    }
}
