//! The glob match the score reads, copied from Shuyi Engine's
//! `crates/xtask/src/docs_rules.rs` (`matches`, as of 2026-12-12), with
//! `std::iter::once` read from `core`.

use alloc::vec::Vec;

/// Whether `path` matches `glob`: segments split at `/`, a `*` in one
/// matching any characters but `/`, and a `**` segment any number of
/// segments, none included.
pub fn matches(glob: &str, path: &str) -> bool {
    let glob: Vec<&str> = glob.split('/').collect();
    let path: Vec<&str> = path.split('/').collect();
    segments_match(&glob, &path)
}

fn segments_match(glob: &[&str], path: &[&str]) -> bool {
    match glob.split_first() {
        None => path.is_empty(),
        Some((&"**", rest)) => (0..=path.len()).any(|skip| segments_match(rest, &path[skip..])),
        Some((first, rest)) => path.split_first().is_some_and(|(segment, others)| {
            segment_matches(first, segment) && segments_match(rest, others)
        }),
    }
}

fn segment_matches(glob: &str, segment: &str) -> bool {
    match glob.split_once('*') {
        None => glob == segment,
        Some((before, after)) => {
            let Some(rest) = segment.strip_prefix(before) else {
                return false;
            };
            rest.char_indices()
                .map(|(at, _)| at)
                .chain(core::iter::once(rest.len()))
                .any(|at| segment_matches(after, &rest[at..]))
        }
    }
}
