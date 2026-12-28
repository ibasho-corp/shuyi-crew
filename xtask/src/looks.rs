//! A change to how Shuyi Studio looks waits for Nick's yes (ticket 0132):
//! whatever its ticket says of itself, the files the pull request changes
//! decide. The ticket lint fails one whose ticket isn't `nick_input:
//! sign-off`, and `shuyi-crew land` holds a sign-off ticket until his yes
//! ([`crate::tickets::graph`] tells it, once the ticket is in
//! `tickets/done/` too).
//!
//! There is no way out for a change that is meant to look the same: Nick is
//! shown it like any other, and his yes is what says so.

use std::path::Path;

use crate::ticket_lint::{self, Ticket};
use crate::touched;

/// What of `studio/` draws nothing and says nothing to the user: the skills
/// its agents read, its tests and types, its docs, and the hook that only
/// passes an event on. Every other file there counts, a new one too.
const NO_LOOKS: [&str; 5] = [
    "studio/README.md",
    "studio/hooks/rail.sh",
    "studio/skills/",
    "studio/tests/",
    "studio/types/",
];

/// The keys of Studio's JSON files (its manifests, its hooks) whose text a
/// harness shows. A changed line with none of them is wiring, or a
/// release's `version`.
const SHOWN: [&str; 10] = [
    "\"name\"",
    "\"displayName\"",
    "\"description\"",
    "\"shortDescription\"",
    "\"longDescription\"",
    "\"category\"",
    "\"keywords\"",
    "\"icon\"",
    "\"logo\"",
    "\"statusMessage\"",
];

/// Whether `path` is one of Studio's files that the user sees something of.
fn draws(path: &str) -> bool {
    path.starts_with("studio/")
        && !NO_LOOKS
            .iter()
            .any(|n| path == *n || (n.ends_with('/') && path.starts_with(n)))
}

/// Whether `diff`, of one JSON file, changes a text a harness shows.
fn shows(diff: &str) -> bool {
    let mut in_hunk = false;
    diff.lines().any(|line| {
        in_hunk |= line.starts_with("@@ ");
        in_hunk && line.starts_with(['+', '-']) && SHOWN.iter().any(|key| line.contains(key))
    })
}

/// The files of `paths`, changed at `root` since `from`, that change how
/// Studio looks.
fn changed(root: &Path, from: &str, paths: &[String]) -> Result<Vec<String>, String> {
    let mut found = Vec::new();
    for path in paths.iter().filter(|p| draws(p)) {
        let is_json = Path::new(path).extension().is_some_and(|e| e == "json");
        if is_json {
            let args = [
                "diff",
                "--no-ext-diff",
                "--no-textconv",
                "--no-color",
                "--no-renames",
                "--unified=0",
                from,
                "--",
                path,
            ];
            let diff = touched::git(root, &args)?;
            // An empty one is a file git doesn't track yet.
            if !diff.is_empty() && !shows(&diff) {
                continue;
            }
        }
        found.push(path.clone());
    }
    Ok(found)
}

/// The error of a branch at `root` that changes how Studio looks since
/// `base` while a ticket it works isn't `sign-off`, or it works none;
/// `base_tree` is the base's paths.
///
/// # Errors
///
/// `git` failed, or a ticket can't be read: why.
pub fn check(root: &Path, base: &str, base_tree: &[String]) -> Result<Option<String>, String> {
    let from = touched::git(root, &["merge-base", "HEAD", base])?;
    let paths = touched::changed(root, base)?;
    let looks = changed(root, from.trim(), &paths)?;
    let Some(first) = looks.first() else {
        return Ok(None);
    };
    let what = match looks.len() {
        1 => first.clone(),
        n => format!("{first} and {} more", n - 1),
    };
    let tickets = ticket_lint::worked(&root.join("tickets"), base_tree, &paths)?;
    let not: Vec<&str> = tickets
        .iter()
        .filter(|t| t.fields.get("nick_input").is_none_or(|n| n != "sign-off"))
        .map(|t: &Ticket| t.name.as_str())
        .collect();
    let why = if tickets.is_empty() {
        "works no ticket: give it one with `nick_input: sign-off`".to_owned()
    } else if not.is_empty() {
        return Ok(None);
    } else {
        format!(
            "{} isn't `nick_input: sign-off`: set it, and `shuyi-crew land` shows Nick the \
             change before it merges",
            not.join(", ")
        )
    };
    Ok(Some(format!(
        "this branch changes how Shuyi Studio looks ({what}), which waits for Nick's yes even \
         when nothing should look different, and {why} (ticket 0132, tickets/README.md)"
    )))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_studio_draws_counts_and_a_new_file_does_too() {
        for path in [
            "studio/hooks/register.tsx",
            "studio/hooks/map.ts",
            "studio/hooks/model.ts",
            "studio/hooks/sprites.ts",
            "studio/hooks/knob.tsx",
            "studio/hooks/compact.ts",
            "studio/.claude-plugin/icon.png",
            "studio/new/pane.css",
        ] {
            assert!(draws(path), "{path}");
        }
        for path in [
            "studio/tests/pane.test.tsx",
            "studio/types/index.d.ts",
            "studio/skills/conduct/SKILL.md",
            "studio/README.md",
            "studio/hooks/rail.sh",
            "crates/shuyi-crew/src/status.rs",
        ] {
            assert!(!draws(path), "{path}");
        }
    }

    #[test]
    fn a_json_file_counts_by_the_texts_a_harness_shows() {
        let diff = |line: &str| format!("--- a/x\n+++ b/x\n@@ -3 +3 @@\n-{line}\n+{line}!\n");
        assert!(!shows(&diff("  \"version\": \"0.3.1\",")));
        assert!(!shows(&diff("  \"timeout\": 30")));
        assert!(shows(&diff("  \"statusMessage\": \"Checking\"")));
        assert!(shows(&diff("  \"description\": \"Studio\"")));
    }
}
