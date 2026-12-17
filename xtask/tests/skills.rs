//! Shuyi Crew's own skills keep the rules tickets rest on:
//!
//! - the merge-order rule (ticket 0056): merge order matters only when one
//!   PR fixes another's failure, and a PR that waits on another is a draft
//!   until it lands;
//! - the in-flight search (ticket 0067): `write-ticket` searches the open
//!   PRs and the ids `next-id` skipped, not only this checkout, and
//!   `work-ticket` checks a failure `main` has too against them before it
//!   is ticketed.
//!
//! A sentence in a skill is not a guard (`AGENTS.md`, rule 14), so this
//! test is: it fails, naming the file, the phrase and the ticket, when a
//! skill loses one.

use std::fs;
use std::path::Path;

const WORK_TICKET: &str = ".claude/skills/work-ticket/SKILL.md";
const CONDUCT: &str = ".claude/skills/conduct/SKILL.md";
const WRITE_TICKET: &str = ".claude/skills/write-ticket/SKILL.md";

/// The rule, word for word in both skills.
const RULE: &str = "Merge order matters only when one PR fixes another's failure.";

/// Why a merge-order phrase is kept.
const MERGE_ORDER: &str = "the merge-order rule of ticket 0056";
/// Why an in-flight phrase is kept.
const IN_FLIGHT: &str = "the in-flight search of ticket 0067";

/// Each `(file, phrase, why)` the skills must carry. A phrase matches
/// across line breaks: runs of whitespace compare as one space.
const PHRASES: &[(&str, &str, &str)] = &[
    (WORK_TICKET, RULE, MERGE_ORDER),
    (WORK_TICKET, "gh pr create --draft", MERGE_ORDER),
    (WORK_TICKET, "Waits on: #N (builds-on)", MERGE_ORDER),
    (WORK_TICKET, "(fixes: ", MERGE_ORDER),
    (WORK_TICKET, "git merge origin/main", MERGE_ORDER),
    (WORK_TICKET, "gh pr ready", MERGE_ORDER),
    (CONDUCT, RULE, MERGE_ORDER),
    (CONDUCT, "Waits on", MERGE_ORDER),
    (
        WRITE_TICKET,
        "**Search first**, this checkout and the work in flight",
        IN_FLIGHT,
    ),
    (
        WRITE_TICKET,
        "gh pr list --state open --json number,title,headRefName,files",
        IN_FLIGHT,
    ),
    (
        WRITE_TICKET,
        "`cargo xtask next-id ticket --dry-run` names on standard error each id it skipped",
        IN_FLIGHT,
    ),
    (
        WRITE_TICKET,
        "the `[shuyi-intent]` messages this session received",
        IN_FLIGHT,
    ),
    (
        WORK_TICKET,
        "A check that fails on `main` too isn't this ticket's",
        IN_FLIGHT,
    ),
    (WORK_TICKET, "`gh run list --branch main`", IN_FLIGHT),
    (
        WORK_TICKET,
        "One already being fixed is named in the completion notes, not ticketed again",
        IN_FLIGHT,
    ),
];

/// Collapses every run of whitespace to one space, so a phrase matches a
/// wrapped paragraph.
fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One message per `(phrase, why)` of `phrases` that `text` lacks, each
/// naming the file, the phrase and the ticket that keeps it.
fn missing(file: &str, text: &str, phrases: &[(&str, &str)]) -> Vec<String> {
    let text = squash(text);
    phrases
        .iter()
        .filter(|(phrase, _)| !text.contains(&squash(phrase)))
        .map(|(phrase, why)| {
            format!(
                "{file} no longer says \"{phrase}\": {why} keeps it there (xtask/tests/skills.rs)"
            )
        })
        .collect()
}

#[test]
fn the_skills_keep_the_rules_tickets_rest_on() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut failures = Vec::new();
    for file in [WORK_TICKET, CONDUCT, WRITE_TICKET] {
        let text = fs::read_to_string(root.join(file))
            .unwrap_or_else(|e| panic!("{file} can't be read: {e}"));
        let phrases: Vec<(&str, &str)> = PHRASES
            .iter()
            .filter(|(f, _, _)| *f == file)
            .map(|(_, p, why)| (*p, *why))
            .collect();
        failures.extend(missing(file, &text, &phrases));
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn a_missing_phrase_is_named_with_its_file_and_the_ticket() {
    let text = "Merge order matters only when one PR\n   fixes another's failure.\n\
                Open it with `gh pr create --draft`.";
    let found = missing(
        "skill.md",
        text,
        &[
            (RULE, MERGE_ORDER),
            ("gh pr create --draft", MERGE_ORDER),
            ("gh pr ready", MERGE_ORDER),
        ],
    );
    assert_eq!(
        found,
        vec![
            "skill.md no longer says \"gh pr ready\": the merge-order rule of ticket 0056 \
             keeps it there (xtask/tests/skills.rs)"
                .to_owned()
        ]
    );
}
