//! A released changelog section stays as it was released (ticket 0071),
//! run by `cargo xtask ticket-lint`.
//!
//! Each tag `vX.Y.Z` freezes the section `## X.Y.Z` of `CHANGELOG.md` as
//! it read at that tag: the working copy's section must read the same,
//! line for line (line endings aside). A line added under a released
//! version would claim that the published crates hold a change they
//! don't. `## Unreleased` must be the first section while the newest
//! version section is tagged.
//!
//! The newest version section may have no tag yet: that is a release
//! being prepared (`docs/releasing.md`, step 1). An older one with no tag
//! means the tags can't be read here (a shallow clone without tags), and
//! fails, as the ticket lint's other git reads do.
//!
//! A ticket's entry is a file of its own, `changelog/<NNNN>.md`, so two
//! tickets' entries never conflict (ticket 0206): `## Unreleased` stays
//! empty, and `cargo xtask changelog collect <version>` ([`collect`])
//! turns the files into the version's section at its release.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use shuyi_crew::git;

use crate::ticket_lint::{file_number, names};

/// The changelog's file, at the repository's root.
pub const FILE: &str = "CHANGELOG.md";
/// The heading of the section a release's is written under, itself empty.
pub const UNRELEASED: &str = "## Unreleased";
/// The folder of the entries no release has collected, one file a ticket.
pub const DIR: &str = "changelog";
/// The headings an entry goes under, in the order a section has them.
pub const HEADINGS: [&str; 3] = [
    "### `shuyi-crew`",
    "### `shuyi-crew-plan`",
    "### Shuyi Studio",
];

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

/// Reads `CHANGELOG.md` at `root` and checks it against the tags there,
/// and the entries of `changelog/`.
pub fn check_repository(root: &Path) -> Vec<String> {
    let mut errors = match std::fs::read_to_string(root.join(FILE)) {
        Ok(text) => check(&text, &GitTags::new(root)),
        Err(e) => vec![format!("{FILE} can't be read: {e}")],
    };
    if let Err(found) = entries(root) {
        errors.extend(found);
    }
    errors
}

/// One ticket's file in `changelog/`.
#[derive(Debug)]
struct Entry {
    /// The file.
    path: PathBuf,
    /// Its parts: a heading of [`HEADINGS`], and the lines under it.
    parts: Vec<(&'static str, Vec<String>)>,
}

/// The entries of `changelog/` at `root`, by id; else every error found.
/// No such folder is no entry: git keeps no empty one.
fn entries(root: &Path) -> Result<Vec<Entry>, Vec<String>> {
    let dir = root.join(DIR);
    let unreadable = |e: std::io::Error| vec![format!("{DIR}/ can't be read: {e}")];
    let listing = match std::fs::read_dir(&dir) {
        Ok(listing) => listing,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(unreadable(e)),
    };
    let mut paths = Vec::new();
    for entry in listing {
        paths.push(entry.map_err(unreadable)?.path());
    }
    paths.sort();
    if paths.is_empty() {
        return Ok(Vec::new());
    }
    let tickets = ticket_ids(root).map_err(|e| vec![e])?;

    let mut entries = Vec::new();
    let mut errors = Vec::new();
    for path in paths {
        let file = path
            .file_name()
            .map_or_default(|f| f.to_string_lossy().into_owned());
        let Some(id) = file.strip_suffix(".md").filter(|id| tickets.contains(*id)) else {
            errors.push(format!(
                "{DIR}/{file}: its name isn't a ticket's id; name it `<NNNN>.md`, the id of the \
                 ticket whose entry it holds"
            ));
            continue;
        };
        match std::fs::read_to_string(&path) {
            Ok(text) => match parts(id, &text) {
                Ok(parts) => entries.push(Entry { path, parts }),
                Err(found) => {
                    errors.extend(found.into_iter().map(|e| format!("{DIR}/{file}: {e}")));
                }
            },
            Err(e) => errors.push(format!("{DIR}/{file} can't be read: {e}")),
        }
    }
    if errors.is_empty() {
        Ok(entries)
    } else {
        Err(errors)
    }
}

/// The ids of the tickets at `root`, open and done.
fn ticket_ids(root: &Path) -> Result<BTreeSet<String>, String> {
    let mut ids = BTreeSet::new();
    for folder in ["open", "done"] {
        let unreadable = |e: std::io::Error| format!("tickets/{folder}/ can't be read: {e}");
        let listing = match std::fs::read_dir(root.join("tickets").join(folder)) {
            Ok(listing) => listing,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(unreadable(e)),
        };
        for entry in listing {
            let name = entry.map_err(unreadable)?.file_name();
            ids.extend(file_number(&name.to_string_lossy()).map(str::to_owned));
        }
    }
    Ok(ids)
}

/// The parts of ticket `id`'s file, `text`; else what is wrong with it.
fn parts(id: &str, text: &str) -> Result<Vec<(&'static str, Vec<String>)>, Vec<String>> {
    let known = HEADINGS.map(|h| format!("`{h}`")).join(", ");
    if text.trim().is_empty() {
        return Err(vec![format!(
            "it is empty; write the ticket's entry, under one of {known}, or delete the file"
        )]);
    }
    let mut parts: Vec<(&'static str, Vec<String>)> = Vec::new();
    let mut errors = Vec::new();
    for (at, whole) in text.lines().enumerate() {
        let line = whole.trim_end();
        let number = at + 1;
        if line.starts_with('#') {
            let Some(heading) = HEADINGS.into_iter().find(|h| *h == line) else {
                // What follows it has no part to go to.
                errors.push(format!("its line {number}, `{line}`, is none of {known}"));
                return Err(errors);
            };
            if parts.iter().any(|(h, _)| *h == heading) {
                errors.push(format!(
                    "its line {number} repeats `{heading}`; put its entries under one"
                ));
            }
            parts.push((heading, Vec::new()));
            continue;
        }
        let Some((_, lines)) = parts.last_mut() else {
            if line.is_empty() {
                continue;
            }
            errors.push(format!(
                "its line {number}, `{line}`, comes before a heading; start with one of {known}"
            ));
            return Err(errors);
        };
        // An entry is a `- ` item and the indented lines that go on with it.
        let goes_on = !lines.is_empty() && (line.is_empty() || line.starts_with("  "));
        if line.starts_with("- ") || goes_on {
            // Word for word: two spaces at a line's end are a line break.
            lines.push(if line.is_empty() { line } else { whole }.to_owned());
        } else if !line.is_empty() {
            errors.push(format!(
                "its line {number}, `{line}`, is in no entry; start an entry with `- ` and \
                 indent the lines that go on with it by two spaces"
            ));
        }
    }
    for (heading, lines) in &mut parts {
        while lines.last().is_some_and(String::is_empty) {
            lines.pop();
        }
        if lines.is_empty() {
            errors.push(format!(
                "`{heading}` has no entry; write one, a `- ` item, or delete the heading"
            ));
        }
        let mut items: Vec<String> = Vec::new();
        for line in lines.iter() {
            match items.last_mut() {
                Some(item) if !line.starts_with("- ") => {
                    item.push('\n');
                    item.push_str(line);
                }
                _ => items.push(line.clone()),
            }
        }
        for item in items.iter().filter(|item| !names(item, id)) {
            errors.push(format!(
                "the entry `{}` doesn't name its ticket; end it with `({id})`",
                item.lines().next().unwrap_or_default()
            ));
        }
    }
    if errors.is_empty() {
        Ok(parts)
    } else {
        Err(errors)
    }
}

/// Writes the section `## <version>` of `CHANGELOG.md` at `root`, under an
/// empty `## Unreleased`, from every file of `changelog/`: the entries
/// grouped by heading, by id under each. Removes the files, and returns
/// how many. An error it finds before it writes changes nothing.
pub fn collect(root: &Path, version: &str) -> Result<usize, Vec<String>> {
    if !is_version(version) {
        return Err(vec![format!("`{version}` isn't a version, X.Y.Z")]);
    }
    let path = root.join(FILE);
    let text =
        std::fs::read_to_string(&path).map_err(|e| vec![format!("{FILE} can't be read: {e}")])?;
    let sections = sections(&text);
    let mut errors = Vec::new();
    if sections
        .iter()
        .any(|s| s.version.as_deref() == Some(version))
    {
        errors.push(format!("{FILE} already has a section `## {version}`"));
    }
    match sections.first() {
        Some(first) if first.heading == UNRELEASED => errors.extend(unreleased_entry(first)),
        _ => errors.push(format!("{FILE}: its first section isn't `{UNRELEASED}`")),
    }
    let entries = match entries(root) {
        Ok(entries) => {
            if entries.is_empty() {
                errors.push(format!("{DIR}/ holds no entry to collect"));
            }
            entries
        }
        Err(found) => {
            errors.extend(found);
            Vec::new()
        }
    };
    if !errors.is_empty() {
        return Err(errors);
    }

    let mut section = vec![String::new(), format!("## {version}")];
    for heading in HEADINGS {
        let mut under = entries
            .iter()
            .flat_map(|entry| &entry.parts)
            .filter(|(h, _)| *h == heading)
            .flat_map(|(_, lines)| lines.iter().cloned())
            .peekable();
        if under.peek().is_some() {
            section.extend([String::new(), heading.to_owned(), String::new()]);
            section.extend(under);
        }
    }
    let mut written = Vec::new();
    let mut placed = false;
    for line in text.lines() {
        written.push(line.to_owned());
        if !placed && line.trim_end() == UNRELEASED {
            written.append(&mut section);
            placed = true;
        }
    }
    let ending = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let written = written.join(ending) + ending;
    // Whole or not at all: a write that fails midway leaves the changelog.
    let new = root.join(format!("{FILE}.new"));
    if let Err(e) = std::fs::write(&new, written).and_then(|()| std::fs::rename(&new, &path)) {
        // The error to report is the write's.
        let _ = std::fs::remove_file(&new);
        return Err(vec![format!("{FILE} can't be written: {e}")]);
    }

    let left: Vec<String> = entries
        .iter()
        .filter_map(|entry| {
            let e = std::fs::remove_file(&entry.path).err()?;
            Some(format!(
                "{} is in {FILE} now but can't be removed, so delete it: {e}",
                entry.path.display()
            ))
        })
        .collect();
    if left.is_empty() {
        Ok(entries.len())
    } else {
        Err(left)
    }
}

/// The error of an `## Unreleased` section that isn't empty.
fn unreleased_entry(section: &Section) -> Option<String> {
    let line = section.lines[1..].iter().find(|l| !l.trim().is_empty())?;
    Some(format!(
        "{FILE}: `{UNRELEASED}` holds `{}`; move each entry there, under its `### ` heading, to \
         its ticket's own file, `{DIR}/<NNNN>.md` (ticket 0206)",
        line.trim()
    ))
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
                 released section stays as it was released, and a new entry goes in its \
                 ticket's own file, `{DIR}/<NNNN>.md`",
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
             the first section must be `{UNRELEASED}`, where the next release's goes"
        ));
    }

    // Two entries written there conflict; each has a file of its own.
    errors.extend(
        current
            .iter()
            .filter(|s| s.heading == UNRELEASED)
            .find_map(unreleased_entry),
    );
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
