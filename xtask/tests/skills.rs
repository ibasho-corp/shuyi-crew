//! The skills' text that a ticket's fix rests on (`AGENTS.md` rule 14): a
//! test fails when the sentence goes.

use std::path::Path;

fn skill(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../.claude/skills")
        .join(name)
        .join("SKILL.md");
    std::fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("{} can't be read: {e}", path.display()))
        // One line per paragraph's words, whatever the wrapping.
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// The text of `step` (`1. **Search first**`) up to the next numbered step.
fn step<'a>(text: &'a str, start: &str) -> &'a str {
    let from = text
        .find(start)
        .unwrap_or_else(|| panic!("no step `{start}`"));
    let rest = &text[from + start.len()..];
    let end = (1..20)
        .filter_map(|n| rest.find(&format!(" {n}. **")))
        .min()
        .unwrap_or(rest.len());
    &rest[..end]
}

#[test]
fn write_ticket_searches_the_work_in_flight() {
    // Guard of ticket 0067: its first step reads the open PRs and the ids
    // `next-id` skipped, not only this checkout's `tickets/`.
    let text = skill("write-ticket");
    let search = step(&text, "1. **Search first**");
    for needed in [
        "grep -ril",
        "gh pr list --state open",
        "next-id ticket --dry-run",
        "skipped",
        "[shuyi-intent]",
    ] {
        assert!(
            search.contains(needed),
            "write-ticket's step 1 doesn't say `{needed}`: {search}"
        );
    }
}

#[test]
fn work_ticket_checks_the_work_in_flight_before_ticketing_mains_failure() {
    // Guard of ticket 0067: a failure `main` has too is checked against
    // the open PRs before it is ticketed.
    let text = skill("work-ticket");
    let verify = step(&text, "4. **Verify**");
    for needed in [
        "fails on `main` too",
        "gh run list --branch main",
        "gh pr list --state open",
        "next-id ticket --dry-run",
        "not ticketed again",
    ] {
        assert!(
            verify.contains(needed),
            "work-ticket's step 4 doesn't say `{needed}`: {verify}"
        );
    }
}
