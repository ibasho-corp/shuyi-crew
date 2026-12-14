//! `next-id` over an in-memory origin ([`FakeOrigin`]): the ids it takes
//! and skips, the reservation, a lost race, the re-check, a refused push,
//! pruning, and `next-id reserve` (ticket 0032). No git, no `gh`.

use std::collections::BTreeSet;

use xtask::ids::{
    self, FakeOrigin, MAIN, OpenPr, Origin, first_after, next, next_ids, ref_name, reserve,
};

const OWNER: &str = "ibasho-corp/shuyi-crew:t0040-mine";

fn paths(list: &[&str]) -> Vec<String> {
    list.iter().map(|p| (*p).to_owned()).collect()
}

fn pr(number: u64, head: &str, files: &[&str]) -> OpenPr {
    OpenPr {
        number,
        head: head.to_owned(),
        paths: paths(files),
        unlisted: 0,
    }
}

/// `main` has 0001, 0002, 0010 (a gap before it) and the moved 37xx.
fn origin() -> FakeOrigin {
    FakeOrigin {
        main: paths(&[
            "tickets/done/0001-a.md",
            "tickets/open/0002-b.md",
            "tickets/open/0010-c.md",
            "tickets/open/3705-moved.md",
            "tickets/done/3768-moved.md",
            "tickets/README.md",
            "tickets/TEMPLATE.md",
        ])
        .into(),
        ..FakeOrigin::default()
    }
}

#[test]
fn the_next_id_is_one_past_the_highest_below_3700_and_fills_no_gap() {
    let taken: BTreeSet<u32> = [1, 2, 10, 3701, 3768].into();
    assert_eq!(first_after(&taken), Ok(11));
    assert_eq!(next_ids(&taken, 3), Ok(vec![11, 12, 13]));
    assert_eq!(first_after(&BTreeSet::new()), Ok(1));
    assert_eq!(first_after(&[3701].into()), Ok(1), "37xx is never extended");
    assert!(first_after(&[3699].into()).is_err(), "3700 is never given");
}

#[test]
fn ids_are_read_from_ticket_files_only() {
    let found = ids::ids(&paths(&[
        "tickets/open/0007-x.md",
        "tickets/done/0008-y.md",
        "tickets/open/0009-not-markdown.txt",
        "tickets/open/12-short.md",
        "tickets/other/0042-z.md",
        "docs/0050-w.md",
    ]));
    assert_eq!(found.into_keys().collect::<Vec<_>>(), vec![7, 8]);
}

#[test]
fn it_skips_what_main_an_open_pr_and_a_reservation_hold() {
    let mut fake = origin();
    fake.local = paths(&["tickets/open/0011-mine-unpushed.md"]);
    fake.prs = Some(Ok(vec![pr(
        15,
        "ibasho-corp/shuyi-crew:t3704-x",
        &["tickets/open/0012-in-a-pr.md", "src/lib.rs"],
    )]));
    let fake = fake.with_ref(&ref_name(13), Some("ibasho-corp/shuyi-crew:other"));
    let out = next(&fake, 1, true, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0014"], "{out:?}");
    assert!(out.warnings.is_empty() && out.errors.is_empty(), "{out:?}");
}

#[test]
fn count_gives_that_many_in_order_and_reserves_each() {
    let fake = origin();
    let out = next(&fake, 3, false, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0011", "0012", "0013"], "{out:?}");
    let owners = fake.owners();
    for id in [11, 12, 13] {
        assert_eq!(owners.get(&ref_name(id)), Some(&Some(OWNER.to_owned())));
    }
    assert_eq!(owners.len(), 3);
}

#[test]
fn dry_run_creates_no_ref() {
    let fake = origin();
    let out = next(&fake, 2, true, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0011", "0012"]);
    assert!(fake.owners().is_empty());
}

#[test]
fn a_lost_race_takes_the_next_id() {
    let fake = origin();
    fake.races.borrow_mut().insert(ref_name(11));
    let out = next(&fake, 1, false, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0012"], "{out:?}");
    let owners = fake.owners();
    assert_eq!(
        owners.get(&ref_name(11)),
        Some(&Some("other/repo:racer".to_owned()))
    );
    assert_eq!(owners.get(&ref_name(12)), Some(&Some(OWNER.to_owned())));
}

#[test]
fn a_won_ref_whose_id_then_shows_on_main_is_deleted_and_counts_as_lost() {
    let mut fake = origin();
    // 0011 merges between the first read and the re-check.
    fake.later_main = paths(&["tickets/open/0011-merged-meanwhile.md"]);
    let out = next(&fake, 1, false, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0012"], "{out:?}");
    let owners = fake.owners();
    assert!(!owners.contains_key(&ref_name(11)), "{owners:?}");
    assert!(owners.contains_key(&ref_name(12)), "{owners:?}");
}

#[test]
fn more_lost_races_than_retries_fail() {
    let fake = origin();
    for id in 11..=20 {
        fake.races.borrow_mut().insert(ref_name(id));
    }
    let out = next(&fake, 1, false, Ok(OWNER.to_owned()));
    assert!(out.lines.is_empty(), "{out:?}");
    assert!(
        out.errors.iter().any(|e| e.contains("lost 6 ids in a row")),
        "{out:?}"
    );
}

#[test]
fn a_refused_push_prints_the_ids_not_reserved_and_does_not_fail() {
    let mut fake = origin();
    fake.refuse = Some("permission denied".to_owned());
    let out = next(&fake, 2, false, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0011", "0012"], "{out:?}");
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(
        out.warnings
            .iter()
            .any(|w| w.starts_with("not reserved: permission denied")),
        "{out:?}"
    );
    assert!(fake.owners().is_empty());
}

#[test]
fn a_detached_head_prints_the_ids_not_reserved() {
    let fake = origin();
    let out = next(&fake, 1, false, Err("HEAD is detached".to_owned()));
    assert_eq!(out.lines, vec!["0011"]);
    assert!(out.warnings.iter().any(|w| w.contains("not reserved")));
    assert!(fake.owners().is_empty());
}

#[test]
fn without_gh_it_warns_and_says_to_check_by_hand() {
    let mut fake = origin();
    fake.prs = Some(Err("`gh` didn't run".to_owned()));
    let out = next(&fake, 1, true, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0011"]);
    assert!(
        out.warnings
            .iter()
            .any(|w| w.contains("--state open --limit 1000")),
        "{out:?}"
    );
}

#[test]
fn a_reserving_run_prunes_the_refs_whose_id_is_on_main_and_keeps_the_rest() {
    let fake = origin()
        .with_ref(&ref_name(2), Some("o/r:merged"))
        .with_ref(&ref_name(9), Some("o/r:never-used"));
    let out = next(&fake, 1, false, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0011"], "{out:?}");
    let owners = fake.owners();
    assert!(!owners.contains_key(&ref_name(2)), "pruned: {owners:?}");
    assert!(owners.contains_key(&ref_name(9)), "kept: {owners:?}");
}

#[test]
fn reserve_fails_naming_main() {
    let out = reserve(&origin(), 10, OWNER);
    assert!(
        out.errors
            .iter()
            .any(|e| e.contains("on origin/main (tickets/open/0010-c.md)")),
        "{out:?}"
    );
}

#[test]
fn reserve_fails_naming_another_open_pr_but_not_the_owners_own() {
    let mut fake = origin();
    fake.prs = Some(Ok(vec![
        pr(
            16,
            "ibasho-corp/shuyi-crew:other",
            &["tickets/open/0011-x.md"],
        ),
        pr(17, OWNER, &["tickets/open/0012-mine.md"]),
    ]));
    let out = reserve(&fake, 11, OWNER);
    assert!(
        out.errors.iter().any(|e| e.contains("open PR #16")),
        "{out:?}"
    );
    let out = reserve(&fake, 12, OWNER);
    assert!(out.errors.is_empty(), "{out:?}");
    assert_eq!(
        out.lines,
        vec![format!("reserved {} for {OWNER}", ref_name(12))]
    );
}

#[test]
fn reserve_fails_naming_another_owners_ref_and_accepts_its_own() {
    let fake = origin().with_ref(&ref_name(11), Some("someone/shuyi-crew:theirs"));
    let out = reserve(&fake, 11, OWNER);
    assert!(
        out.errors
            .iter()
            .any(|e| e.contains("reserved for someone/shuyi-crew:theirs")),
        "{out:?}"
    );
    let out = reserve(&fake, 11, "SOMEONE/Shuyi-Crew:theirs");
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(out.lines[0].contains("already reserved"), "{out:?}");
}

#[test]
fn reserve_refuses_a_37xx_id() {
    let out = reserve(&origin(), 3769, OWNER);
    assert!(
        out.errors.iter().any(|e| e.contains("never extended")),
        "{out:?}"
    );
}

#[test]
fn every_ref_written_is_under_refs_shuyi_crew() {
    let fake = origin();
    let _ = next(&fake, 3, false, Ok(OWNER.to_owned()));
    let _ = reserve(&fake, 20, OWNER);
    assert!(!fake.owners().is_empty());
    for name in fake.owners().keys() {
        assert!(name.starts_with("refs/shuyi-crew/ids/ticket/"), "{name}");
    }
    assert!(ref_name(1).starts_with("refs/shuyi-crew/"));
    assert!(fake.tree(MAIN).is_ok());
}

#[test]
fn owners_compare_the_repository_without_case_and_the_branch_exactly() {
    assert!(ids::same_owner("O/R:b", "o/r:b"));
    assert!(!ids::same_owner("o/r:B", "o/r:b"));
    assert!(!ids::same_owner("fork/r:b", "o/r:b"));
    assert!(ids::is_owner("o/r:feature/x"));
    assert!(!ids::is_owner("o:b"));
    assert!(!ids::is_owner("o/r:"));
    assert!(!ids::is_owner("o/r/x:b"));
}

#[test]
fn a_remotes_url_names_its_repository() {
    for url in [
        "https://github.com/ibasho-corp/shuyi-crew.git",
        "https://github.com/ibasho-corp/shuyi-crew",
        "git@github.com:ibasho-corp/shuyi-crew.git",
        "/srv/git/ibasho-corp/shuyi-crew.git",
    ] {
        assert_eq!(ids::repo_of(url), "ibasho-corp/shuyi-crew", "{url}");
    }
}

#[test]
fn gh_pr_lists_answer_is_read_with_each_head_and_the_files_it_left_out() {
    let json = r#"[{"number":15,"changedFiles":3,
        "files":[{"path":"tickets/open/0011-a.md"},{"path":"x.rs"}],
        "headRefName":"t3704-x","headRepository":{"name":"shuyi-crew"},
        "headRepositoryOwner":{"login":"ibasho-corp"}}]"#;
    let list = ids::open_prs(json).unwrap_or_else(|e| panic!("{e}"));
    assert!(!list.cut);
    assert_eq!(
        list.prs,
        vec![OpenPr {
            number: 15,
            head: "ibasho-corp/shuyi-crew:t3704-x".to_owned(),
            paths: paths(&["tickets/open/0011-a.md", "x.rs"]),
            unlisted: 1,
        }]
    );
    assert!(ids::open_prs("{}").is_err());
}

#[test]
fn a_reservations_message_names_its_owner() {
    let message = ids::reservation_message(&ref_name(32), OWNER);
    assert!(message.contains("refs/shuyi-crew/ids/ticket/0032"));
    assert_eq!(ids::owner_in(&message).as_deref(), Some(OWNER));
    assert_eq!(ids::owner_in("Reserve x\n\nNonce: 1"), None);
}

#[test]
fn the_lint_and_the_guard_read_one_file_name_rule() {
    assert_eq!(ids::ticket_number("0042-x.md"), Some("0042"));
    assert_eq!(ids::ticket_number("0042-.md"), None, "an empty slug");
    assert_eq!(
        ids::ticket_number("0042-x.MD"),
        None,
        "the lint reads `.md`"
    );
    assert_eq!(ids::ticket_number("042-x.md"), None);
    assert_eq!(ids::file_id("tickets/open/0042-.md"), None);
    assert_eq!(ids::file_id("tickets/open/0042-x.MD"), None);
    // The lint rejects the empty slug outright, so it is never skipped.
    let dir = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join("empty-slug");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("open")).unwrap_or_else(|e| panic!("{e}"));
    std::fs::write(
        dir.join("open/0042-.md"),
        "---\nid: \"0042\"\ntitle: t\ntype: bug\nmilestone: m\nmodel: m\neffort: low\n\
         status: todo\nblocked_by: []\nnick_input: none\ncompleted:\n---\n",
    )
    .unwrap_or_else(|e| panic!("{e}"));
    let report = xtask::ticket_lint::lint(&dir, &xtask::ticket_lint::GhEngineTickets::default());
    assert!(
        report
            .errors
            .iter()
            .any(|e| e.contains("open/0042-.md") && e.contains("NNNN-slug.md")),
        "{report:?}"
    );
}

#[test]
fn a_remotes_port_and_host_are_never_its_repository() {
    for url in [
        "ssh://git@ssh.github.com:443/ibasho-corp/shuyi-crew.git",
        "ssh://git@github.com/ibasho-corp/shuyi-crew",
        "https://github.com:443/ibasho-corp/shuyi-crew.git/",
        "git@github.com:ibasho-corp/shuyi-crew.git",
        r"D:\git\ibasho-corp\shuyi-crew.git",
    ] {
        assert_eq!(ids::repo_of(url), "ibasho-corp/shuyi-crew", "{url}");
    }
}

#[test]
fn an_id_given_before_and_since_removed_from_main_is_never_given_again() {
    let mut fake = origin();
    // 0042 merged, its ref was pruned, and a revert removed its file.
    fake.history = paths(&["tickets/open/0042-reverted.md"]);
    let out = next(&fake, 1, true, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0043"], "{out:?}");
    let out = reserve(&fake, 42, OWNER);
    assert!(
        out.errors
            .iter()
            .any(|e| e.contains("given before") && e.contains("0042-reverted.md")),
        "{out:?}"
    );
}

#[test]
fn a_reserve_that_loses_to_its_own_owner_checks_main_again() {
    let mut fake = origin();
    fake.own_races.borrow_mut().insert(ref_name(11));
    // 0011 merges after the first read: the race's winner left its ref.
    fake.later_main = paths(&["tickets/open/0011-merged.md"]);
    let out = reserve(&fake, 11, OWNER);
    assert!(
        out.errors.iter().any(|e| e.contains("on origin/main")),
        "{out:?}"
    );
    // Taken over before the re-check, the ref was this run's to let go.
    assert!(!fake.owners().contains_key(&ref_name(11)));
    // Without the merge, the same race is a success.
    let fake = origin();
    fake.own_races.borrow_mut().insert(ref_name(11));
    let out = reserve(&fake, 11, OWNER);
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(out.lines[0].contains("already reserved"), "{out:?}");
}

#[test]
fn an_id_has_one_spelling_of_four_digits() {
    assert_eq!(ids::ticket_number("00042-x.md"), None);
    assert_eq!(ids::ticket_number("99999999999-x.md"), None);
    assert_eq!(ids::file_id("tickets/open/00042-x.md"), None);
    assert_eq!(ids::file_id("tickets/open/0042-x.md"), Some(42));
}

#[test]
fn a_confirming_reserve_takes_its_owners_ref_over() {
    let fake = origin().with_ref(&ref_name(11), Some(OWNER));
    let before = fake.refs.borrow()[&ref_name(11)].0.clone();
    let out = reserve(&fake, 11, OWNER);
    assert!(out.errors.is_empty(), "{out:?}");
    let after = fake.refs.borrow()[&ref_name(11)].clone();
    assert_ne!(
        after.0, before,
        "the earlier run's commit no longer holds it"
    );
    assert_eq!(after.1.as_deref(), Some(OWNER));
    // The run that made it can't delete it with its own commit any more.
    assert!(fake.delete(&ref_name(11), &before).is_err());
}

#[test]
fn a_reservation_the_recheck_couldnt_verify_says_so() {
    let fake = FakeOrigin {
        prs: Some(Ok(Vec::new())),
        ..origin()
    };
    // `gh` answers the first read and fails the re-check.
    let flaky = Flaky {
        inner: fake,
        calls: std::cell::Cell::new(0),
    };
    let out = reserve(&flaky, 11, OWNER);
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(out.lines[0].contains("NOT VERIFIED"), "{out:?}");
}

/// An origin whose `gh` fails from its second call on.
struct Flaky {
    inner: FakeOrigin,
    calls: std::cell::Cell<u32>,
}

impl Origin for Flaky {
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
    fn open_prs(&self) -> Result<ids::PrList, String> {
        self.calls.set(self.calls.get() + 1);
        if self.calls.get() > 1 {
            return Err("offline".to_owned());
        }
        self.inner.open_prs()
    }
    fn repo(&self) -> Result<String, String> {
        self.inner.repo()
    }
    fn history(&self, rev: &str) -> Result<Vec<String>, String> {
        self.inner.history(rev)
    }
    fn replace(&self, name: &str, old: &str, owner: &str) -> Result<String, String> {
        self.inner.replace(name, old, owner)
    }
    fn reserved(&self) -> Result<Vec<ids::Held>, String> {
        self.inner.reserved()
    }
    fn owner(&self, held: &ids::Held) -> Result<Option<String>, String> {
        self.inner.owner(held)
    }
    fn create(&self, name: &str, owner: &str) -> Result<String, ids::NotCreated> {
        self.inner.create(name, owner)
    }
    fn delete(&self, name: &str, commit: &str) -> Result<(), String> {
        self.inner.delete(name, commit)
    }
}

#[test]
fn a_pr_list_as_long_as_its_limit_is_not_a_whole_read() {
    let one = r#"{"number":1,"changedFiles":0,"files":[],"headRefName":"b",
        "headRepository":{"name":"r"},"headRepositoryOwner":{"login":"o"}}"#;
    let limit: usize = ids::PR_LIMIT.parse().unwrap_or_else(|e| panic!("{e}"));
    let full = format!("[{}]", vec![one; limit].join(","));
    let list = ids::open_prs(&full).unwrap_or_else(|e| panic!("{e}"));
    assert!(list.cut, "as long as its limit: more may be open");
    assert_eq!(list.prs.len(), limit, "the PRs given are kept");
    let fewer = format!("[{}]", vec![one; limit - 1].join(","));
    assert!(!ids::open_prs(&fewer).unwrap_or_else(|e| panic!("{e}")).cut);
}

#[test]
fn a_cut_pr_list_still_refuses_a_conflict_it_shows_and_leaves_the_rest_unverified() {
    let mut fake = origin();
    fake.prs = Some(Ok(vec![pr(
        16,
        "ibasho-corp/shuyi-crew:other",
        &["tickets/open/0042-x.md"],
    )]));
    fake.prs_cut = true;
    let out = reserve(&fake, 42, OWNER);
    assert!(
        out.errors.iter().any(|e| e.contains("open PR #16")),
        "{out:?}"
    );
    let out = next(&fake, 1, true, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0043"], "past the PR it shows: {out:?}");
    assert!(
        out.warnings.iter().any(|w| w.contains("more may be open")),
        "{out:?}"
    );
    let out = reserve(&fake, 50, OWNER);
    assert!(out.errors.is_empty(), "{out:?}");
    assert!(out.lines[0].contains("NOT VERIFIED"), "{out:?}");
}

#[test]
fn the_recheck_reads_mains_history_too() {
    // 0011 merges and is reverted between the first read and the re-check.
    let mut fake = origin();
    fake.later_history = paths(&["tickets/open/0011-merged-then-reverted.md"]);
    let out = next(&fake, 1, false, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0012"], "{out:?}");
    assert!(!fake.owners().contains_key(&ref_name(11)));
}

#[test]
fn a_confirming_reserve_checks_after_it_takes_the_ref_over() {
    // A PR opens with 0011 after the first read: the re-check, run after the
    // take-over, sees it, and the ref (now this run's) is let go.
    let mut fake = origin().with_ref(&ref_name(11), Some(OWNER));
    let before = fake.refs.borrow()[&ref_name(11)].0.clone();
    fake.later_main = paths(&["tickets/open/0011-merged-meanwhile.md"]);
    let out = reserve(&fake, 11, OWNER);
    assert!(
        out.errors.iter().any(|e| e.contains("on origin/main")),
        "{out:?}"
    );
    assert!(!fake.owners().contains_key(&ref_name(11)), "let go");
    // The earlier run's commit holds nothing any more.
    assert!(fake.delete(&ref_name(11), &before).is_err());
}
