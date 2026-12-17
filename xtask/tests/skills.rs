//! Shuyi Crew's own skills keep the merge-order rule (ticket 0056): merge
//! order matters only when one PR fixes another's failure, and a PR that
//! waits on another is a draft until it lands.
//!
//! A sentence in a skill is not a guard (`AGENTS.md`, rule 14), so this
//! test is: it fails, naming the file, the phrase and the ticket, when a
//! skill loses the rule, the draft step or the ready step.

use std::fs;
use std::path::Path;

const WORK_TICKET: &str = ".claude/skills/work-ticket/SKILL.md";
const CONDUCT: &str = ".claude/skills/conduct/SKILL.md";

/// The rule, word for word in both skills.
const RULE: &str = "Merge order matters only when one PR fixes another's failure.";

/// Each `(file, phrase)` the skills must carry. A phrase matches across
/// line breaks: runs of whitespace compare as one space.
const PHRASES: &[(&str, &str)] = &[
    (WORK_TICKET, RULE),
    (WORK_TICKET, "gh pr create --draft"),
    (WORK_TICKET, "Waits on: #N (builds-on)"),
    (WORK_TICKET, "(fixes: "),
    (WORK_TICKET, "git merge origin/main"),
    (WORK_TICKET, "gh pr ready"),
    (CONDUCT, RULE),
    (CONDUCT, "Waits on"),
];

/// Collapses every run of whitespace to one space, so a phrase matches a
/// wrapped paragraph.
fn squash(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// One message per phrase of `phrases` that `text` lacks, each naming the
/// file, the phrase and this ticket.
fn missing(file: &str, text: &str, phrases: &[&str]) -> Vec<String> {
    let text = squash(text);
    phrases
        .iter()
        .filter(|phrase| !text.contains(&squash(phrase)))
        .map(|phrase| {
            format!(
                "{file} no longer says \"{phrase}\": the merge-order rule of ticket 0056 \
                 keeps it there (xtask/tests/skills.rs)"
            )
        })
        .collect()
}

#[test]
fn the_skills_say_when_merge_order_matters() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut failures = Vec::new();
    for file in [WORK_TICKET, CONDUCT] {
        let text = fs::read_to_string(root.join(file))
            .unwrap_or_else(|e| panic!("{file} can't be read: {e}"));
        let phrases: Vec<&str> = PHRASES
            .iter()
            .filter(|(f, _)| *f == file)
            .map(|(_, p)| *p)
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
        &[RULE, "gh pr create --draft", "gh pr ready"],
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
