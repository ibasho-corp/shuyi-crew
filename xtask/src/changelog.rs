//! A released changelog section stays as it was released (ticket 0071),
//! run by `cargo xtask ticket-lint`.
//!
//! Each tag `vX.Y.Z` freezes the section `## X.Y.Z` of `CHANGELOG.md` as
//! it read at that tag: the working copy's section must read the same,
//! line for line (line endings aside). A line added under a released
//! version would claim that the published crates hold a change they
//! don't; it goes under `## Unreleased`, which must be the first section
//! while the newest version section is tagged.
//!
//! The newest version section may have no tag yet: that is a release
//! being prepared (`docs/releasing.md`, step 1). An older one with no tag
//! means the tags can't be read here (a shallow clone without tags), and
//! fails, as the ticket lint's other git reads do.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use shuyi_crew::git;

/// The changelog's file, at the repository's root.
pub const FILE: &str = "CHANGELOG.md";
/// The heading of the section new lines go under.
pub const UNRELEASED: &str = "## Unreleased";

/// Where the release tags and the changelog at each are read.
pub trait Tags {
    /// The versions `X.Y.Z` tagged `vX.Y.Z`.
    fn versions(&self) -> Result<BTreeSet<String>, String>;
    /// `CHANGELOG.md` at the tag `tag`; `None` when the tag has no such
    /// file.
    fn changelog_at(&self, tag: &str) -> Result<Option<String>, String>;
}

/// The tags of the git repository at a folder.
pub struct GitTags {
    root: PathBuf,
}

impl GitTags {
    /// The tags of the repository at `root`.
    pub fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
        }
    }
}

impl Tags for GitTags {
    fn versions(&self) -> Result<BTreeSet<String>, String> {
        let list = git::text(&self.root, &["tag", "--list", "v*"])?;
        Ok(list
            .lines()
            .filter_map(|tag| tag.trim().strip_prefix('v'))
            .filter(|version| is_version(version))
            .map(str::to_owned)
            .collect())
    }

    fn changelog_at(&self, tag: &str) -> Result<Option<String>, String> {
        let tree = format!("{tag}^{{tree}}");
        let listed = git::text(&self.root, &["ls-tree", "--name-only", &tree, "--", FILE])?;
        if listed.is_empty() {
            return Ok(None);
        }
        git::text(&self.root, &["show", &format!("{tag}:{FILE}")]).map(Some)
    }
}

/// Reads `CHANGELOG.md` at `root` and checks it against the tags there.
pub fn check_repository(root: &Path) -> Vec<String> {
    let path = root.join(FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => check(&text, &GitTags::new(root)),
        Err(e) => vec![format!("{FILE} can't be read: {e}")],
    }
}

/// The errors of the changelog `text` against `tags`; none when it
/// passes.
pub fn check(text: &str, tags: &impl Tags) -> Vec<String> {
    let versions = match tags.versions() {
        Ok(versions) => versions,
        Err(e) => return vec![format!("{FILE}: the release tags can't be read: {e}")],
    };
    let current = sections(text);
    let mut errors = Vec::new();

    // Each tagged section reads as it did at its tag.
    for version in &versions {
        let tag = format!("v{version}");
        let released = match tags.changelog_at(&tag) {
            Ok(Some(released)) => released,
            // A tag older than the changelog freezes nothing.
            Ok(None) => continue,
            Err(e) => {
                errors.push(format!("{FILE} at tag `{tag}` can't be read: {e}"));
                continue;
            }
        };
        let Some(was) = sections(&released)
            .into_iter()
            .find(|s| s.version.as_deref() == Some(version.as_str()))
        else {
            continue;
        };
        let now = current
            .iter()
            .find(|s| s.version.as_deref() == Some(version));
        match now {
            None => errors.push(format!(
                "{FILE}: the section `## {version}` released as tag `{tag}` is gone; a \
                 released section stays as it was released"
            )),
            Some(now) if now.lines != was.lines => errors.push(format!(
                "{FILE}: the section `## {version}` differs from tag `{tag}`'s ({}); a \
                 released section stays as it was released, and new lines go under \
                 `{UNRELEASED}`",
                first_difference(&was.lines, &now.lines)
            )),
            Some(_) => {}
        }
    }

    // Only the newest version section may be untagged; an older one means
    // the tags aren't all here.
    let mut numbered = current.iter().filter_map(|s| s.version.as_deref());
    let newest = numbered.next();
    for version in numbered.filter(|v| !versions.contains(*v)) {
        errors.push(format!(
            "{FILE}: the section `## {version}` has no tag `v{version}` here, so it can't be \
             checked; fetch the tags (`git fetch --tags`; a shallow clone has none)"
        ));
    }

    // While the newest section is released, `## Unreleased` comes first.
    if let Some(newest) = newest.filter(|v| versions.contains(*v))
        && current.first().is_none_or(|s| s.heading != UNRELEASED)
    {
        errors.push(format!(
            "{FILE}: the newest section, `## {newest}`, is released as tag `v{newest}`, so \
             the first section must be `{UNRELEASED}`, where new lines go"
        ));
    }
    errors
}

/// One `## ` section of a changelog.
#[derive(Debug)]
struct Section {
    /// Its heading line, trailing spaces trimmed.
    heading: String,
    /// `X.Y.Z` when its heading's first word is one.
    version: Option<String>,
    /// Its lines, the heading first, without trailing blank lines.
    lines: Vec<String>,
}

/// The `## ` sections of `text`, in order; what comes before the first is
/// no section.
fn sections(text: &str) -> Vec<Section> {
    let mut sections: Vec<Section> = Vec::new();
    for line in text.lines() {
        if line.starts_with("## ") {
            let heading = line.trim_end().to_owned();
            let version = heading
                .split_whitespace()
                .nth(1)
                .filter(|word| is_version(word))
                .map(str::to_owned);
            sections.push(Section {
                heading,
                version,
                lines: Vec::new(),
            });
        }
        if let Some(section) = sections.last_mut() {
            section.lines.push(line.to_owned());
        }
    }
    for section in &mut sections {
        while section.lines.last().is_some_and(|l| l.trim().is_empty()) {
            section.lines.pop();
        }
    }
    sections
}

/// `X.Y.Z`: three numbers of digits.
fn is_version(word: &str) -> bool {
    let parts: Vec<&str> = word.split('.').collect();
    parts.len() == 3
        && parts
            .iter()
            .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
}

/// Where two sections first differ, for the error: the section's line
/// number (its heading is line 1) and what the working copy has there.
fn first_difference(was: &[String], now: &[String]) -> String {
    let at = was
        .iter()
        .zip(now)
        .position(|(a, b)| a != b)
        .unwrap_or_else(|| was.len().min(now.len()));
    match now.get(at) {
        Some(line) => format!("its line {} now reads `{}`", at + 1, line.trim()),
        None => format!("its line {} is gone", at + 1),
    }
}
