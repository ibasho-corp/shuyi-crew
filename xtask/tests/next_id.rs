//! `next-id` over an in-memory origin ([`FakeOrigin`]), with this
//! repository's kind and ticket files (ticket 0032): the allocator itself
//! is Shuyi Crew's (`shuyi_crew::ids`, ticket 0034), whose own tests hold
//! every case by kind; these keep this repository's. No git, no `gh`.

use xtask::ids::{self, FakeOrigin, OpenChange, next, ref_name, reserve};

const OWNER: &str = "ibasho-corp/shuyi-crew:t0040-mine";

fn paths(list: &[&str]) -> Vec<String> {
    list.iter().map(|p| (*p).to_owned()).collect()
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
        of: Some(Box::new(ids::ticket_of())),
        ..FakeOrigin::default()
    }
}

#[test]
fn the_next_ticket_is_one_past_the_highest_below_3700() {
    let kind = ids::kind();
    let taken = [1, 2, 10, 3701, 3768].into();
    assert_eq!(kind.first_after(&taken), Ok(11));
    assert!(
        kind.first_after(&[3699].into()).is_err(),
        "3700 is never given"
    );
    let out = next(&origin(), 1, true, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0011"], "{out:?}");
}

#[test]
fn ids_are_read_from_ticket_files_only() {
    let all = paths(&[
        "tickets/open/0007-x.md",
        "tickets/done/0008-y.md",
        "tickets/open/0009-not-markdown.txt",
        "tickets/open/12-short.md",
        "tickets/other/0042-z.md",
        "docs/0050-w.md",
    ]);
    let found: Vec<u32> = all.iter().filter_map(|p| ids::file_id(p)).collect();
    assert_eq!(found, vec![7, 8]);
}

#[test]
fn next_id_takes_past_an_open_pr_and_reserves_under_its_kind() {
    let mut fake = origin();
    fake.open = Some(Ok(vec![OpenChange {
        head: "ibasho-corp/shuyi-crew:t3704-x".to_owned(),
        name: Some("open PR #15".to_owned()),
        paths: paths(&["tickets/open/0011-in-a-pr.md", "src/lib.rs"]),
        complete: true,
    }]));
    let out = next(&fake, 1, false, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0012"], "{out:?}");
    assert_eq!(
        fake.owners().into_keys().collect::<Vec<_>>(),
        vec!["refs/shuyi-crew/ids/ticket/0012".to_owned()]
    );
    let out = reserve(&fake, 11, OWNER);
    assert!(
        out.errors.iter().any(|e| e.contains("in open PR #15")),
        "{out:?}"
    );
}

#[test]
fn reserve_refuses_a_37xx_id_naming_this_repositorys_command() {
    let out = reserve(&origin(), 3769, OWNER);
    assert!(
        out.errors
            .iter()
            .any(|e| e.contains("0001 to 3699") && e.contains("`cargo xtask next-id ticket`")),
        "{out:?}"
    );
}

#[test]
fn a_refused_push_names_next_id_reserve() {
    let mut fake = origin();
    fake.refuse = Some("permission denied".to_owned());
    let out = next(&fake, 1, false, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0011"], "{out:?}");
    assert!(
        out.warnings
            .iter()
            .any(|w| w.contains("`cargo xtask next-id reserve ticket <number>`")),
        "{out:?}"
    );
}

#[test]
fn without_gh_it_says_to_check_by_hand_with_gh() {
    let open = ids::GhOpen {
        root: std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR")),
        gh: "no-such-gh-program-0034".to_owned(),
    };
    assert!(
        ids::Open::by_hand(&open).contains("--state open --limit 1000"),
        "{}",
        ids::Open::by_hand(&open)
    );
    assert!(ids::Open::open(&open).is_err());
}

#[test]
fn a_remotes_url_names_its_repository() {
    for url in [
        "https://github.com/ibasho-corp/shuyi-crew.git",
        "https://github.com/ibasho-corp/shuyi-crew",
        "git@github.com:ibasho-corp/shuyi-crew.git",
        "/srv/git/ibasho-corp/shuyi-crew.git",
        "ssh://git@ssh.github.com:443/ibasho-corp/shuyi-crew.git",
        "https://github.com:443/ibasho-corp/shuyi-crew.git/",
        r"D:\git\ibasho-corp\shuyi-crew.git",
    ] {
        assert_eq!(ids::repo_of(url), "ibasho-corp/shuyi-crew", "{url}");
    }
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
fn gh_pr_lists_answer_is_read_with_each_head_and_whether_it_listed_every_file() {
    let json = r#"[{"number":15,"title":"[3704] X","changedFiles":3,
        "files":[{"path":"tickets/open/0011-a.md"},{"path":"x.rs"}],
        "headRefName":"t3704-x","headRepository":{"name":"shuyi-crew"},
        "headRepositoryOwner":{"login":"ibasho-corp"}}]"#;
    let list = ids::open_prs(json).unwrap_or_else(|e| panic!("{e}"));
    assert!(list.complete);
    assert_eq!(
        list.changes,
        vec![OpenChange {
            head: "ibasho-corp/shuyi-crew:t3704-x".to_owned(),
            name: Some("open PR #15 \"[3704] X\"".to_owned()),
            paths: paths(&["tickets/open/0011-a.md", "x.rs"]),
            complete: false,
        }]
    );
    assert!(ids::open_prs("{}").is_err());
}

#[test]
fn a_pr_list_as_long_as_its_limit_is_not_whole() {
    let one = r#"{"number":1,"changedFiles":0,"files":[],"headRefName":"b",
        "headRepository":{"name":"r"},"headRepositoryOwner":{"login":"o"}}"#;
    let limit: usize = ids::PR_LIMIT.parse().unwrap_or_else(|e| panic!("{e}"));
    let full = format!("[{}]", vec![one; limit].join(","));
    let list = ids::open_prs(&full).unwrap_or_else(|e| panic!("{e}"));
    assert!(!list.complete, "as long as its limit: more may be open");
    assert_eq!(list.changes.len(), limit, "the PRs given are kept");
    let fewer = format!("[{}]", vec![one; limit - 1].join(","));
    assert!(
        ids::open_prs(&fewer)
            .unwrap_or_else(|e| panic!("{e}"))
            .complete
    );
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
fn an_id_has_one_spelling_of_four_digits() {
    assert_eq!(ids::ticket_number("00042-x.md"), None);
    assert_eq!(ids::ticket_number("99999999999-x.md"), None);
    assert_eq!(ids::file_id("tickets/open/00042-x.md"), None);
    assert_eq!(ids::file_id("tickets/open/0042-x.md"), Some(42));
}

#[test]
fn xtask_holds_no_allocator_of_its_own() {
    // Guard of ticket 0034: `next-id` and the lint's guard run on the
    // crate's code, so a fix there holds here.
    let source = include_str!("../src/ids.rs");
    for own in [
        "fn first_after",
        "fn recheck",
        "fn reserve_next",
        "fn prune",
        "fn judge",
    ] {
        assert!(
            !source.contains(own),
            "xtask/src/ids.rs has its own `{own}`"
        );
    }
    let lint = include_str!("../src/ticket_lint.rs");
    assert!(
        !lint.contains("fn judge"),
        "the ticket lint has its own guard"
    );
}

const THEIRS: &str = "ibasho-corp/shuyi-crew:t0011-a-timeout-is-an-error";

/// `main` has 0001 to 0010; 0011 is reserved by another branch, which has
/// no PR yet.
fn with_another_branchs_id() -> FakeOrigin {
    FakeOrigin {
        main: paths(&[
            "tickets/done/0001-a.md",
            "tickets/open/0010-c.md",
            "tickets/README.md",
        ])
        .into(),
        of: Some(Box::new(ids::ticket_of())),
        ..FakeOrigin::default()
    }
    .with_ref(&ref_name(11), Some(THEIRS))
}

#[test]
fn next_id_names_the_id_it_skipped_with_its_branch() {
    // Guard of ticket 0067: the ticket another branch reserved shows,
    // with that branch, so a session writing the same ticket finds it.
    let fake = with_another_branchs_id();
    let out = next(&fake, 1, true, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0012"], "standard output is the ids alone");
    let skipped = ids::skipped(&fake, &out.lines);
    assert_eq!(
        skipped,
        vec![format!("skipped 0011: reserved by {THEIRS}")],
        "{skipped:?}"
    );
}

#[test]
fn a_skipped_id_names_its_open_pr_with_its_title() {
    let mut fake = with_another_branchs_id();
    let json = r#"[{"number":53,"title":"[0011] A timeout is an error","changedFiles":1,
        "files":[{"path":"xtask/src/main.rs"}],
        "headRefName":"t0011-a-timeout-is-an-error","headRepository":{"name":"shuyi-crew"},
        "headRepositoryOwner":{"login":"ibasho-corp"}},
        {"number":54,"title":"[0012] Another","changedFiles":1,
        "files":[{"path":"tickets/open/0012-another.md"}],
        "headRefName":"t0012-another","headRepository":{"name":"shuyi-crew"},
        "headRepositoryOwner":{"login":"ibasho-corp"}}]"#;
    fake.open = Some(Ok(ids::open_prs(json)
        .unwrap_or_else(|e| panic!("{e}"))
        .changes));
    let out = next(&fake, 1, true, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0013"], "{out:?}");
    let skipped = ids::skipped(&fake, &out.lines);
    assert_eq!(
        skipped,
        vec![
            format!(
                "skipped 0011: reserved by {THEIRS}, open PR #53 \"[0011] A timeout is an error\""
            ),
            "skipped 0012: not reserved, open PR #54 \"[0012] Another\"".to_owned(),
        ],
        "{skipped:?}"
    );
}

#[test]
fn an_id_on_main_or_printed_is_not_skipped() {
    // 0011's reservation is left over: its ticket is on `main` now.
    let mut fake = with_another_branchs_id();
    fake.main
        .borrow_mut()
        .push("tickets/open/0011-landed.md".to_owned());
    fake.local = paths(&["tickets/open/0013-mine.md"]);
    let out = next(&fake, 2, true, Ok(OWNER.to_owned()));
    assert_eq!(out.lines, vec!["0014", "0015"], "{out:?}");
    assert_eq!(
        ids::skipped(&fake, &out.lines),
        vec!["skipped 0013: not reserved, in this checkout".to_owned()]
    );
    assert_eq!(ids::skipped(&fake, &[]), Vec::<String>::new());
}

#[test]
fn what_cant_be_read_is_said_and_the_rest_is_listed() {
    let mut fake = with_another_branchs_id();
    fake.open = Some(Err("gh is offline".to_owned()));
    let skipped = ids::skipped(&fake, &["0012".to_owned()]);
    assert_eq!(skipped[0], format!("skipped 0011: reserved by {THEIRS}"));
    assert!(
        skipped[1].starts_with("skipped ids: the open changes were not read (gh is offline)"),
        "{skipped:?}"
    );
}
