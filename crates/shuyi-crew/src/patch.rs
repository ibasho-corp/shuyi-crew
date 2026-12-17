//! A patch's identity (ticket 3732): what the user signed off, so `land`
//! lands a sign-off item only while its patch is the one they saw.
//!
//! It is the SHA-256 of `git diff --no-color --no-ext-diff -U0 --binary`
//! from the branch's merge base with the main it lands on to its head,
//! with each hunk header's line numbers dropped and each text file's
//! `index` line dropped (its blob ids change when the main changes other
//! lines of the file); a binary change keeps its whole content. Each hunk
//! is tagged with its place in the base file without a line number: how
//! many earlier places in that file hold the same text as its removed
//! lines, or, for a pure insertion, as the line above it. So:
//!
//! - a rebase that moves the change, or changes only the lines around it,
//!   keeps the identity (no context lines are in it);
//! - two patches making one change at two places that read alike differ;
//! - any change to the patch itself, whitespace included, makes another
//!   identity (`git patch-id` would ignore whitespace).

use std::path::Path;

use sha2::{Digest as _, Sha256};

use crate::charter::digest_hex;
use crate::git;

/// The identity of the patch from `base`'s merge base with `head` to
/// `head`, in the repository at `root`: `sha256:<hex>`.
pub fn identity(root: &Path, base: &str, head: &str) -> Result<String, String> {
    let fork = git::text(root, &["merge-base", base, head])?;
    let out = git::run(
        root,
        &[
            "diff",
            "--no-color",
            "--no-ext-diff",
            "-U0",
            "--binary",
            &fork,
            head,
        ],
    )?;
    if !out.status.success() {
        return Err(format!(
            "git diff {fork} {head} failed: {}",
            git::reason(&out)
        ));
    }
    let base_file = |path: &str| -> Option<Vec<u8>> {
        let shown = git::run(root, &["show", &format!("{fork}:{path}")]).ok()?;
        shown.status.success().then_some(shown.stdout)
    };
    Ok(of_diff(&out.stdout, base_file))
}

/// The identity of `diff` (as [`identity`] runs it), `base_file` giving a
/// path's content at the merge base (`None` for a file it doesn't have).
pub fn of_diff(diff: &[u8], base_file: impl Fn(&str) -> Option<Vec<u8>>) -> String {
    let text = normalized(diff, base_file);
    format!("sha256:{}", digest_hex(&Sha256::digest(&text)))
}

/// `diff` as its identity hashes it.
fn normalized(diff: &[u8], base_file: impl Fn(&str) -> Option<Vec<u8>>) -> Vec<u8> {
    let lines: Vec<&[u8]> = split_lines(diff);
    let mut out: Vec<u8> = Vec::new();
    let mut at = 0;
    while at < lines.len() {
        // One file: its header lines, then its hunks or its binary patch.
        let start = at;
        at += 1;
        while at < lines.len() && !lines[at].starts_with(b"diff --git ") {
            at += 1;
        }
        file(&lines[start..at], &base_file, &mut out);
    }
    out
}

/// One file's part of the diff, normalized onto `out`.
fn file(lines: &[&[u8]], base_file: &impl Fn(&str) -> Option<Vec<u8>>, out: &mut Vec<u8>) {
    let binary = lines
        .iter()
        .any(|l| l.starts_with(b"GIT binary patch") || l.starts_with(b"Binary files "));
    let path = base_path(lines);
    let base: Vec<Vec<u8>> = path
        .as_deref()
        .and_then(base_file)
        .map_or_else(Vec::new, |content| {
            split_lines(&content)
                .into_iter()
                .map(<[u8]>::to_vec)
                .collect()
        });
    let mut at = 0;
    while at < lines.len() {
        let line = lines[at];
        if line.starts_with(b"@@ ") && !binary {
            let mut end = at + 1;
            while end < lines.len() && !lines[end].starts_with(b"@@ ") {
                end += 1;
            }
            let body = &lines[at + 1..end];
            out.extend_from_slice(&hunk_header(line, body, &base));
            out.push(b'\n');
            for l in body {
                out.extend_from_slice(l);
                out.push(b'\n');
            }
            at = end;
            continue;
        }
        if binary || !line.starts_with(b"index ") {
            out.extend_from_slice(line);
            out.push(b'\n');
        }
        at += 1;
    }
}

/// The base side's path of a file's header: its `--- a/<path>` line, else
/// its `diff --git a/<path> b/...` line; `None` for a new file.
fn base_path(lines: &[&[u8]]) -> Option<String> {
    for line in lines {
        if let Some(rest) = line.strip_prefix(b"--- ") {
            return rest
                .strip_prefix(b"a/")
                .map(|p| String::from_utf8_lossy(p).into_owned());
        }
        if line.starts_with(b"@@ ") {
            break;
        }
    }
    let first = String::from_utf8_lossy(lines.first()?);
    let rest = first.strip_prefix("diff --git a/")?;
    if lines.iter().any(|l| l.starts_with(b"new file mode")) {
        return None;
    }
    rest.split_once(" b/").map(|(a, _)| a.to_owned())
}

/// A hunk's header without line numbers: `@@ -<n> @@` for one that removes
/// lines, `n` the earlier places in the base holding the same text; `@@
/// +<n> @@` for a pure insertion, `n` the earlier places holding the line
/// above it.
fn hunk_header(header: &[u8], body: &[&[u8]], base: &[Vec<u8>]) -> Vec<u8> {
    let (start, count) = old_range(header);
    let removed: Vec<&[u8]> = body.iter().filter_map(|l| l.strip_prefix(b"-")).collect();
    let tag = if count == 0 {
        // A pure insertion after base line `start` (0: at the top).
        match start.checked_sub(1).and_then(|above| base.get(above)) {
            Some(line) => base[..start - 1].iter().filter(|l| *l == line).count(),
            None => 0,
        }
    } else {
        let first = start.saturating_sub(1);
        (0..first)
            .filter(|&i| {
                removed.len() + i <= base.len()
                    && removed
                        .iter()
                        .enumerate()
                        .all(|(k, r)| base[i + k].as_slice() == *r)
            })
            .count()
    };
    let side = if count == 0 { '+' } else { '-' };
    format!("@@ {side}{tag} @@").into_bytes()
}

/// A hunk header's old side: its start line and its line count.
fn old_range(header: &[u8]) -> (usize, usize) {
    let text = String::from_utf8_lossy(header);
    let old = text
        .split(' ')
        .find_map(|word| word.strip_prefix('-'))
        .unwrap_or("0");
    let (start, count) = old.split_once(',').unwrap_or((old, "1"));
    (start.parse().unwrap_or(0), count.parse().unwrap_or(1))
}

/// `bytes` split at each `\n`, without it; a last empty piece dropped.
fn split_lines(bytes: &[u8]) -> Vec<&[u8]> {
    let mut lines: Vec<&[u8]> = bytes.split(|&b| b == b'\n').collect();
    if lines.last().is_some_and(|l| l.is_empty()) {
        lines.pop();
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn none(_: &str) -> Option<Vec<u8>> {
        None
    }

    fn with(base: &'static str) -> impl Fn(&str) -> Option<Vec<u8>> {
        move |_| Some(base.as_bytes().to_vec())
    }

    const DIFF: &str = "diff --git a/f.txt b/f.txt
index 1111111..2222222 100644
--- a/f.txt
+++ b/f.txt
@@ -3 +3 @@ fn x
-old
+new
";

    #[test]
    fn line_numbers_the_index_line_and_the_section_text_are_dropped() {
        let base = "a\nb\nold\nc\n";
        let moved = DIFF
            .replace("index 1111111..2222222", "index 3333333..4444444")
            .replace("@@ -3 +3 @@ fn x", "@@ -9 +9 @@ fn y");
        // The base moved too: `old` is now line 9, still its first place.
        let moved_base = "1\n2\n3\n4\n5\n6\n7\n8\nold\n";
        assert_eq!(
            of_diff(DIFF.as_bytes(), with(base)),
            of_diff(moved.as_bytes(), with(moved_base))
        );
        let text = String::from_utf8_lossy(&normalized(DIFF.as_bytes(), with(base))).into_owned();
        assert!(!text.contains("index "), "{text}");
        assert!(text.contains("@@ -0 @@\n-old\n+new\n"), "{text}");
    }

    #[test]
    fn the_same_change_at_another_place_that_reads_alike_differs() {
        // `old` twice in the base: the first and the second place differ.
        let base = "old\nx\nold\n";
        let first = DIFF.replace("@@ -3 +3 @@ fn x", "@@ -1 +1 @@");
        let second = DIFF;
        assert_ne!(
            of_diff(first.as_bytes(), with(base)),
            of_diff(second.as_bytes(), with(base))
        );
    }

    #[test]
    fn any_change_to_the_patch_whitespace_included_is_another_identity() {
        let base = "a\nb\nold\n";
        let spaced = DIFF.replace("+new", "+new ");
        assert_ne!(
            of_diff(DIFF.as_bytes(), with(base)),
            of_diff(spaced.as_bytes(), with(base))
        );
    }

    #[test]
    fn a_pure_insertion_is_tagged_by_the_line_above_it() {
        let insert = |at: &str| {
            format!(
                "diff --git a/f.txt b/f.txt\nindex 1..2 100644\n--- a/f.txt\n+++ b/f.txt\n@@ -{at},0 +{at} @@\n+added\n"
            )
        };
        // `x` above, once before: tag 1; the other `x`: tag 0.
        let base = "x\ny\nx\n";
        let text =
            String::from_utf8_lossy(&normalized(insert("3").as_bytes(), with(base))).into_owned();
        assert!(text.contains("@@ +1 @@\n+added\n"), "{text}");
        assert_ne!(
            of_diff(insert("3").as_bytes(), with(base)),
            of_diff(insert("1").as_bytes(), with(base))
        );
        // At the top of the file.
        let top =
            String::from_utf8_lossy(&normalized(insert("0").as_bytes(), with(base))).into_owned();
        assert!(top.contains("@@ +0 @@"), "{top}");
    }

    #[test]
    fn a_binary_change_keeps_its_whole_content() {
        let binary = "diff --git a/b.png b/b.png\nindex 1111111..2222222 100644\nGIT binary patch\nliteral 3\nKcmZ?wbN~Pa\n\nliteral 0\nKcmV+b0RR6000031\n";
        let text = String::from_utf8_lossy(&normalized(binary.as_bytes(), none)).into_owned();
        assert_eq!(text, binary);
        let other = binary.replace("KcmZ?wbN~Pa", "KcmZ?wbN~Pb");
        assert_ne!(
            of_diff(binary.as_bytes(), none),
            of_diff(other.as_bytes(), none)
        );
    }

    #[test]
    fn a_new_file_has_no_base() {
        let new = "diff --git a/n.txt b/n.txt\nnew file mode 100644\nindex 0000000..1111111\n--- /dev/null\n+++ b/n.txt\n@@ -0,0 +1 @@\n+hi\n";
        let text = String::from_utf8_lossy(&normalized(new.as_bytes(), with("x\n"))).into_owned();
        assert!(text.contains("@@ +0 @@\n+hi\n"), "{text}");
        assert!(!text.contains("index"), "{text}");
    }
}
