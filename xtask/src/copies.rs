//! `cargo xtask copies`: no tracked file is a copy of another (ticket
//! 0085).
//!
//! A check that compares two tracked files breaks `main` the first time
//! two pull requests each change one side: each is green on its own base,
//! git sees no conflict, and `main` is red once both merge (`AGENTS.md`
//! rule 14; `tickets/README.md`, *A check over two tracked files*). A copy
//! that doesn't exist can't drift, so this check refuses a new one: two
//! tracked files whose contents, line endings normalised, are equal and
//! longer than [`MIN_BYTES`]. A file kept equal on purpose is listed in
//! [`EXCEPTIONS`] with its reason.
//!
//! It catches a whole-file copy. A block of one file embedded in another
//! isn't detected: the docs section says not to write one.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::process::Command;

/// Files this long or shorter are never a copy: an empty `mod.rs`, a
/// one-line `.gitignore`, a short fixture.
pub const MIN_BYTES: usize = 64;

/// A set of tracked files that are equal on purpose: a group of equal
/// files passes when every path in it matches one exception's glob
/// (`shuyi_crew_plan::glob_matches`: `*` within a segment, `**` across
/// segments).
#[derive(Clone, Copy, Debug)]
pub struct Exception {
    /// The glob the equal files all match.
    pub glob: &'static str,
    /// Why they are equal, and why that can't drift unseen.
    pub why: &'static str,
}

/// This repository's files equal on purpose (a search on 2026-12-17).
/// None of them can drift in a way a test misses.
pub const EXCEPTIONS: &[Exception] = &[
    Exception {
        glob: "**/LICENSE-MIT",
        why: "`cargo package` includes a license only from the crate's own \
              folder, so each crate keeps the root's text; license texts \
              don't change",
    },
    Exception {
        glob: "**/LICENSE-APACHE",
        why: "`cargo package` includes a license only from the crate's own \
              folder, so each crate keeps the root's text; license texts \
              don't change",
    },
    Exception {
        glob: "crates/shuyi-crew/tests/golden/hook/*.json",
        why: "Claude Code's and Codex's answers are the same JSON on \
              purpose; each golden is read by its own test",
    },
    Exception {
        glob: "xtask/tests/fixtures/**",
        why: "ticket fixtures that differ only by the folder they sit in; \
              each is read by its own test",
    },
];

/// Equal tracked files no exception covers.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Duplicate {
    /// The paths, sorted, as `git ls-files` writes them.
    pub paths: Vec<String>,
    /// Their length, line endings normalised.
    pub bytes: usize,
}

impl std::fmt::Display for Duplicate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names = self
            .paths
            .iter()
            .map(|p| format!("`{p}`"))
            .collect::<Vec<_>>()
            .join(" and ");
        write!(
            f,
            "{names} are the same file ({} bytes): keep one and point at it from \
             the other's place (a link in a doc, a short skill that names the \
             file), so two pull requests can't each change one side; see \
             tickets/README.md, *A check over two tracked files*. A copy that \
             must stay is listed in xtask/src/copies.rs with its reason",
            self.bytes
        )
    }
}

/// Each group of equal tracked files in the repository at `root` that no
/// exception covers, by its first path.
///
/// # Errors
///
/// When `git ls-files` can't run or fails, or a tracked file can't be
/// read. A tracked path missing from the working tree (deleted, not yet
/// committed) or one that isn't a file (a submodule) is skipped.
pub fn find(root: &Path, exceptions: &[Exception]) -> Result<Vec<Duplicate>, String> {
    let out = Command::new("git")
        .args(["ls-files", "-z"])
        .current_dir(root)
        .output()
        .map_err(|e| format!("git ls-files didn't run: {e}"))?;
    if !out.status.success() {
        return Err(format!(
            "git ls-files failed in {}: {}",
            root.display(),
            String::from_utf8_lossy(&out.stderr).trim()
        ));
    }
    let listed = String::from_utf8(out.stdout)
        .map_err(|e| format!("git ls-files wrote a path that isn't UTF-8: {e}"))?;
    let mut by_content: BTreeMap<Vec<u8>, Vec<String>> = BTreeMap::new();
    for path in listed.split('\0').filter(|p| !p.is_empty()) {
        let at = root.join(path);
        if !at.is_file() {
            continue;
        }
        let bytes = fs::read(&at).map_err(|e| format!("{path}: {e}"))?;
        let text = normalised(&bytes);
        if text.len() > MIN_BYTES {
            by_content.entry(text).or_default().push(path.to_owned());
        }
    }
    let mut copies: Vec<Duplicate> = by_content
        .into_iter()
        .filter(|(_, paths)| paths.len() > 1)
        .filter(|(_, paths)| !covered(paths, exceptions))
        .map(|(text, mut paths)| {
            paths.sort();
            Duplicate {
                paths,
                bytes: text.len(),
            }
        })
        .collect();
    copies.sort_by(|a, b| a.paths.cmp(&b.paths));
    Ok(copies)
}

/// `bytes` with each `\r\n` as `\n`, so a checkout's line endings don't
/// hide a copy.
fn normalised(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut rest = bytes.iter().peekable();
    while let Some(&b) = rest.next() {
        if b == b'\r' && rest.peek() == Some(&&b'\n') {
            continue;
        }
        out.push(b);
    }
    out
}

/// Whether one exception's glob matches every path of the group.
fn covered(paths: &[String], exceptions: &[Exception]) -> bool {
    exceptions.iter().any(|e| {
        paths
            .iter()
            .all(|p| shuyi_crew_plan::glob_matches(e.glob, p))
    })
}
