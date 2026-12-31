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

use serde_json::Value;
use shuyi_crew::tickets::Ticket;

use crate::ticket_lint;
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
/// harness shows. A change of anything else in one is wiring, or a
/// release's `version`.
const SHOWN: [&str; 10] = [
    "name",
    "displayName",
    "description",
    "shortDescription",
    "longDescription",
    "category",
    "keywords",
    "icon",
    "logo",
    "statusMessage",
];

/// Whether `path` is one of Studio's files that the user sees something of.
fn draws(path: &str) -> bool {
    path.starts_with("studio/")
        && !NO_LOOKS
            .iter()
            .any(|n| path == *n || (n.ends_with('/') && path.starts_with(n)))
}

/// What a harness shows of `value`: each [`SHOWN`] key and its value, at
/// any depth.
fn shown<'a>(value: &'a Value, found: &mut Vec<(&'a str, &'a Value)>) {
    match value {
        Value::Object(fields) => {
            for (key, value) in fields {
                if SHOWN.contains(&key.as_str()) {
                    found.push((key, value));
                } else {
                    shown(value, found);
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|item| shown(item, found)),
        _ => {}
    }
}

/// Whether a harness shows the JSON file `new` as it showed `old`. One that
/// can't be read is told apart.
fn shows_the_same(old: &str, new: &str) -> bool {
    let read = |text: &str| serde_json::from_str::<Value>(text).ok();
    let (Some(old), Some(new)) = (read(old), read(new)) else {
        return false;
    };
    let (mut was, mut is) = (Vec::new(), Vec::new());
    shown(&old, &mut was);
    shown(&new, &mut is);
    was == is
}

/// The files of `paths`, changed at `root` since `from`, that change how
/// Studio looks.
fn changed(root: &Path, from: &str, paths: &[String]) -> Vec<String> {
    let same = |path: &str| {
        if Path::new(path).extension().is_none_or(|e| e != "json") {
            return false;
        }
        // A file new or gone reads as nothing shown.
        let old = touched::git(root, &["show", &format!("{from}:{path}")]);
        let new = std::fs::read_to_string(root.join(path));
        let nothing = || "{}".to_owned();
        shows_the_same(
            &old.unwrap_or_else(|_| nothing()),
            &new.unwrap_or_else(|_| nothing()),
        )
    };
    let looks = paths.iter().filter(|p| draws(p) && !same(p));
    looks.cloned().collect()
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
    let looks = changed(root, from.trim(), &paths);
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
        let file = |version: u8, keyword: &str, message: &str| {
            format!(
                "{{\"version\": {version}, \"keywords\": [\n\"a\",\n\"{keyword}\"\n], \
                 \"hooks\": [{{\"timeout\": {version}, \"statusMessage\": \"{message}\"}}]}}"
            )
        };
        let old = file(1, "b", "Checking");
        assert!(shows_the_same(&old, &file(2, "b", "Checking")));
        assert!(!shows_the_same(&old, &file(1, "c", "Checking")));
        assert!(!shows_the_same(&old, &file(1, "b", "Reading")));
        assert!(!shows_the_same("{}", &old));
        assert!(!shows_the_same(&old, "not json"));
    }
}
