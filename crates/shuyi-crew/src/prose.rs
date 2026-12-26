//! The conductor's prose (ticket 0122): what a command prints into the
//! conductor's wake turn is a few lines of prose, never JSON, a journal
//! line, a diff, a log or help text, and at most [`limit`] bytes. Past
//! it, a command prints a count per kind and where the whole is, so a long
//! course never floods the conductor's context. `step`, `watch
//! --until-event`, `course` and `journal sessions` (each with `--prose`
//! where they have a JSON form) and `status --pane` share the bound;
//! `status --pane --json`, the mod's snapshot, has its own,
//! [`PANE_JSON_BYTES`].

use std::collections::BTreeMap;

/// The most bytes one command's prose prints into the conductor's turn.
pub const PROSE_BYTES: usize = 1536;

/// The most bytes `status --pane --json` prints, past which it prints its
/// counts and the file the whole snapshot is in (`--whole` prints it all,
/// for the mod).
pub const PANE_JSON_BYTES: usize = 64 * 1024;

/// The variable a test lowers the prose bound with, to reach it on a
/// small fixture; nothing else sets it.
pub const LIMIT_VAR: &str = "SHUYI_CREW_PROSE_BYTES";

/// The prose bound in force: [`PROSE_BYTES`], or a test's lower one.
pub fn limit() -> usize {
    std::env::var(LIMIT_VAR)
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(PROSE_BYTES)
}

/// The variable a test lowers [`PANE_JSON_BYTES`] with; nothing else
/// sets it.
pub const PANE_LIMIT_VAR: &str = "SHUYI_CREW_PANE_JSON_BYTES";

/// The `status --pane --json` bound in force: [`PANE_JSON_BYTES`], or a
/// test's lower one.
pub fn pane_json_limit() -> usize {
    std::env::var(PANE_LIMIT_VAR)
        .ok()
        .and_then(|v| v.parse::<usize>().ok())
        .filter(|&n| n > 0)
        .unwrap_or(PANE_JSON_BYTES)
}

/// What a command prints when even its counts don't fit (a deep
/// checkout's long path): no path cut short, which would name no file.
pub const TOO_LONG: &str = "Too much to print here: the same command without `--prose` has its \
     whole answer, read off the thread.";

/// `lines`, when they fit in [`limit`]; else `over`'s lines, which count
/// what didn't fit and say where the whole is; else [`TOO_LONG`].
pub fn bounded(lines: Vec<String>, over: impl FnOnce() -> Vec<String>) -> Vec<String> {
    bounded_in(lines, limit(), over)
}

/// [`bounded`] within `bytes`: what is left of the bound once a part
/// printed with these lines has taken its share.
pub fn bounded_in(
    lines: Vec<String>,
    bytes: usize,
    over: impl FnOnce() -> Vec<String>,
) -> Vec<String> {
    if fits(&lines, bytes) {
        return lines;
    }
    let over = over();
    if fits(&over, bytes) {
        over
    } else {
        vec![TOO_LONG.to_owned()]
    }
}

/// Whether `lines`, one a line, fit in `bytes`.
pub fn fits(lines: &[String], bytes: usize) -> bool {
    lines.iter().map(|l| l.len() + 1).sum::<usize>() <= bytes
}

/// `counts` as `kind n, kind n`, in the kinds' order.
pub fn counted(counts: &BTreeMap<String, usize>) -> String {
    counts
        .iter()
        .map(|(k, n)| format!("{k} {n}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// `text` cut to `bytes` at a character boundary, with `…` when cut, and
/// on one line.
pub fn short(text: &str, bytes: usize) -> String {
    let one = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if one.len() <= bytes {
        return one;
    }
    let mut end = bytes;
    while !one.is_char_boundary(end) {
        end -= 1;
    }
    format!("{}…", &one[..end])
}

/// Whether `text` holds what the conductor's prose never does (ticket
/// 0122): a line that parses as JSON, a journal record's line (`E<n>`
/// first), a diff hunk, or a command's help text. Each reason found, in a
/// line. The tests' check; `tests/wake.rs` holds the same.
#[cfg(test)]
pub fn leaks(text: &str) -> Vec<String> {
    let mut found = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if (trimmed.starts_with('{') || trimmed.starts_with('['))
            && serde_json::from_str::<serde_json::Value>(trimmed).is_ok()
        {
            found.push(format!("JSON: {}", short(trimmed, 60)));
        }
        let first = trimmed.split_whitespace().next().unwrap_or_default();
        if first.len() > 1
            && first.starts_with('E')
            && first[1..].chars().all(|c| c.is_ascii_digit())
        {
            found.push(format!("a journal line: {}", short(trimmed, 60)));
        }
        if trimmed.starts_with("@@ ") || trimmed.starts_with("diff --git") {
            found.push(format!("a diff: {}", short(trimmed, 60)));
        }
        if trimmed.starts_with("usage:") || trimmed.starts_with("Usage:") {
            found.push(format!("help text: {}", short(trimmed, 60)));
        }
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_past_the_bound_are_the_counts() {
        let lines: Vec<String> = (0..200).map(|i| format!("line {i}")).collect();
        let out = bounded(lines, || vec!["200 lines".to_owned()]);
        assert_eq!(out, ["200 lines"]);
        let few = bounded(vec!["one".to_owned()], || vec!["never".to_owned()]);
        assert_eq!(few, ["one"]);
        // Counts that don't fit either: no path cut short.
        let long = bounded_in(vec!["x".repeat(50)], 40, || vec!["y".repeat(45)]);
        assert_eq!(long, [TOO_LONG]);
    }

    #[test]
    fn a_leak_is_json_a_journal_line_a_diff_or_help() {
        assert_eq!(
            leaks("The step started 0001.\nNext: watch --after E12."),
            Vec::<String>::new()
        );
        assert_eq!(leaks("{\"kind\":\"finish\"}").len(), 1);
        assert_eq!(leaks("E12  finish 0001 landed").len(), 1);
        assert_eq!(leaks("@@ -1,2 +1,2 @@").len(), 1);
        assert_eq!(leaks("usage:\n  shuyi-crew step").len(), 1);
    }

    #[test]
    fn short_cuts_at_a_character_and_says_so() {
        assert_eq!(short("a  b\nc", 10), "a b c");
        assert_eq!(short("ééééé", 3), "é…");
    }
}
