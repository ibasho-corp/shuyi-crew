//! A project's tickets, one Markdown file each in `open/` and `done/`, and
//! the settings their checker takes from the `tickets` section of
//! `shuyi-crew.ron` (ticket 0271, `docs/tickets.md`). [`lint`] is the
//! checker, and [`pull_request`] its checks of what a branch does to them.
//!
//! This is the second exception to `AGENTS.md` rule 4, within the limits
//! Nick set (`docs/decisions.md`, 2026-12-30): only the ticket files are
//! read, only in a project with a `tickets` section, and of another
//! project only its ticket numbers, on GitHub.

pub mod lint;
pub mod pull_request;

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde::Deserialize;

use pull_request::PullRequests;

/// The fields every ticket's front matter has.
pub const FIELDS: [&str; 10] = [
    "id",
    "title",
    "type",
    "milestone",
    "model",
    "effort",
    "status",
    "blocked_by",
    "nick_input",
    "completed",
];

/// The folders of tickets, under [`Rules::folder`].
pub const FOLDERS: [&str; 2] = ["open", "done"];

/// The `tickets` section of `shuyi-crew.ron`: what differs between the
/// projects. A setting left out is off, or the list its default names.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "each is a switch of its own that a project names in its file"
)]
pub struct Rules {
    /// The folder that holds `open/` and `done/`, from the project's root.
    pub folder: String,
    /// The values of `type`.
    pub types: Vec<String>,
    /// The values of `nick_input`.
    pub nick_input: Vec<String>,
    /// The values of `model`; any text when left out.
    pub models: Option<Models>,
    /// The fields a ticket may have beside [`FIELDS`].
    pub more_fields: Vec<String>,
    /// The projects whose tickets a `blocked_by` may name, by the word
    /// before the `#`: `engine` of `engine#0001`.
    pub siblings: BTreeMap<String, Sibling>,
    /// Whether a blocker may be a ticket not yet written, `?slug` or
    /// `engine#?slug` ([`placeholder`]).
    pub placeholders: bool,
    /// Whether a parked ticket has a `> **Parked**` note under its heading.
    pub parked_note: bool,
    /// Whether a ticket has a `blocks` field, the other half of
    /// `blocked_by`, kept in step with it.
    pub blocks: bool,
    /// Whether an open ticket's "Either order with B" is named back by B.
    pub either_order: bool,
    /// A done ticket's `Follow-ups:` line, and a done bug's `Guard:` line.
    pub notes: Option<Since>,
    /// An unticked acceptance box of a done ticket says why.
    pub boxes: Option<Since>,
    /// The size line of an open feature or infra ticket of high effort.
    pub estimate: Option<Estimate>,
    /// What a pull request must do, by its title and its branch.
    pub pull_requests: Option<PullRequests>,
    /// Whether a ticket a pull request adds, and that is ready the moment it
    /// lands, says so ([`pull_request::landing`]).
    pub ready_on_landing: bool,
    /// Whether the `Follow-ups:` of a ticket a pull request finishes name
    /// only written tickets ([`pull_request::landing`]).
    pub written_follow_ups: bool,
}

impl Default for Rules {
    fn default() -> Self {
        let words = |list: &[&str]| list.iter().map(|w| (*w).to_owned()).collect();
        Self {
            folder: "tickets".to_owned(),
            types: words(&["feature", "infra", "decision", "bug", "research"]),
            nick_input: words(&["none", "decision", "setup", "sign-off"]),
            models: None,
            more_fields: Vec::new(),
            siblings: BTreeMap::new(),
            placeholders: false,
            parked_note: false,
            blocks: false,
            either_order: false,
            notes: None,
            boxes: None,
            estimate: None,
            pull_requests: None,
            ready_on_landing: false,
            written_follow_ups: false,
        }
    }
}

/// `models`: what a ticket's `model` may be.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Models {
    /// What any ticket may name.
    pub now: Vec<String>,
    /// What only a done ticket may still name: what it was worked on.
    #[serde(default)]
    pub retired: Vec<String>,
}

/// How a blocker in another project is checked.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
pub enum Sibling {
    /// Looked up among the tickets on the `main` of this GitHub
    /// repository, `<owner>/<repository>`.
    LookUp(String),
    /// Only that it is written `<word>#NNNN`: its repository can't be read
    /// by everyone who runs the check.
    ByForm,
}

/// A rule over the done tickets, from a date on.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct Since {
    /// The first `completed` date it holds for, `YYYY-MM-DD`; every done
    /// ticket when left out.
    pub since: Option<String>,
}

/// `estimate`: the `**Estimated size:**` line.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Estimate {
    /// An estimate over this many lines names its `**Split:**` point.
    pub split_over: u64,
    /// The ids of the open tickets that may do without the line, as they
    /// were written before the rule.
    #[serde(default)]
    pub let_off: Vec<String>,
}

impl Rules {
    /// What is wrong with the settings: the field, from `tickets` on, and
    /// why.
    ///
    /// # Errors
    ///
    /// The first wrong field.
    pub fn check(&self) -> Result<(), (String, String)> {
        let wrong = |field: &str, why: String| Err((format!("tickets.{field}"), why));
        let folder = Path::new(&self.folder);
        if self.folder.trim().is_empty()
            || self.folder.contains('\\')
            || !folder
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
        {
            return wrong(
                "folder",
                format!(
                    "`{}` isn't a folder of the project, written from its root with `/`",
                    self.folder
                ),
            );
        }
        for (field, list) in [("types", &self.types), ("nick_input", &self.nick_input)] {
            if list.is_empty() {
                return wrong(field, "is empty: leave it out for the default".to_owned());
            }
        }
        if self.models.as_ref().is_some_and(|m| m.now.is_empty()) {
            return wrong(
                "models.now",
                "is empty: leave `models` out to take any text".to_owned(),
            );
        }
        if let Some(field) = self.more_fields.iter().find(|f| self.is_shared(f)) {
            return wrong(
                "more_fields",
                format!("`{field}` is a field of every ticket already: take it off"),
            );
        }
        for (word, sibling) in &self.siblings {
            let field = format!("siblings.{word}");
            if !is_slug(word) {
                return wrong(
                    &field,
                    "its name isn't lowercase letters, digits and hyphens".to_owned(),
                );
            }
            if let Sibling::LookUp(repository) = sibling
                && !is_repository(repository)
            {
                return wrong(
                    &field,
                    format!("`{repository}` isn't a GitHub repository, `<owner>/<repository>`"),
                );
            }
        }
        for (field, since) in [("notes", &self.notes), ("boxes", &self.boxes)] {
            if let Some(date) = since.as_ref().and_then(|s| s.since.as_deref())
                && !is_date(date)
            {
                return wrong(
                    &format!("{field}.since"),
                    format!("`{date}` isn't a date, YYYY-MM-DD"),
                );
            }
        }
        if let Some(estimate) = &self.estimate
            && let Some(id) = estimate.let_off.iter().find(|id| !is_number(id))
        {
            return wrong(
                "estimate.let_off",
                format!("`{id}` isn't a ticket's id, NNNN"),
            );
        }
        if let Some(Err((field, why))) = self.pull_requests.as_ref().map(PullRequests::check) {
            return wrong(&format!("pull_requests.{field}"), why);
        }
        Ok(())
    }

    /// [`Self::folder`] of the project at `root`.
    ///
    /// # Errors
    ///
    /// [`Folder::of`]'s, naming the setting.
    pub fn folder_in(&self, root: &Path) -> Result<Folder, String> {
        Folder::of(root, Path::new(&self.folder))
            .map_err(|e| format!("shuyi-crew.ron: tickets.folder: {e}"))
    }

    /// Whether every ticket has the field `name` by these rules.
    fn is_shared(&self, name: &str) -> bool {
        FIELDS.contains(&name) || (self.blocks && name == "blocks")
    }

    /// The fields a ticket may have, the shared ones first.
    fn fields(&self) -> Vec<&str> {
        FIELDS
            .into_iter()
            .chain(self.blocks.then_some("blocks"))
            .chain(self.more_fields.iter().map(String::as_str))
            .collect()
    }
}

/// A folder of tickets that is reached through no link, the only kind the
/// reader ([`lint::read`]) takes: so no caller can have it read what a link
/// leads to, which may be no ticket of the project (Nick's limit).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Folder(PathBuf);

impl Folder {
    /// The folder `folder`, written from the project's root `root`.
    ///
    /// # Errors
    ///
    /// A part of it below `root` is a link, a Windows junction too: which.
    pub fn of(root: &Path, folder: &Path) -> Result<Self, String> {
        let mut path = root.to_owned();
        for part in folder.components() {
            path.push(part);
            if path.is_symlink() {
                return Err(format!(
                    "{}: is a link: put the folder itself there, as only this project's ticket \
                     files are read",
                    path.display()
                ));
            }
        }
        Ok(Self(path))
    }

    /// The folder `path`, right under its project's root.
    ///
    /// # Errors
    ///
    /// It is a link, or no folder's name.
    pub fn at(path: &Path) -> Result<Self, String> {
        let name = path
            .file_name()
            .ok_or_else(|| format!("{}: isn't a folder's name", path.display()))?;
        Self::of(path.parent().unwrap_or(Path::new("")), Path::new(name))
    }

    /// Where it is.
    pub fn path(&self) -> &Path {
        &self.0
    }
}

/// The `tickets` section of the `shuyi-crew.ron` whose text is `text`, its
/// other sections unread; `None` when it has none.
///
/// # Errors
///
/// The section is wrong: the field, and why.
pub fn of_project(text: &str) -> Result<Option<Rules>, String> {
    #[derive(Deserialize)]
    struct Only {
        #[serde(default)]
        tickets: Option<Rules>,
    }
    let only: Only = ron::from_str(text).map_err(|e| format!("shuyi-crew.ron: {e}"))?;
    if let Some(rules) = &only.tickets {
        rules
            .check()
            .map_err(|(field, why)| format!("shuyi-crew.ron: {field}: {why}"))?;
    }
    Ok(only.tickets)
}

/// One ticket file, read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ticket {
    /// Its path, from the tickets folder: `open/0001-slug.md`.
    pub name: String,
    /// The number its file name starts with, if it starts with one.
    pub file_number: Option<String>,
    /// Whether it is in `done/`.
    pub done: bool,
    /// Its front matter's fields.
    pub fields: BTreeMap<String, String>,
    /// The text after the front matter.
    pub body: String,
    /// The line of the file `body` starts on, from 1.
    pub body_line: usize,
}

impl Ticket {
    /// The value of the field `key`.
    pub fn field(&self, key: &str) -> Option<&str> {
        self.fields.get(key).map(String::as_str)
    }

    /// Whether its title says it is parked.
    pub fn is_parked(&self) -> bool {
        self.field("title")
            .is_some_and(|t| t.starts_with("Parked:"))
    }

    /// The ids its `blocked_by` lists; none when that is no list.
    pub fn blockers(&self) -> Vec<&str> {
        self.field("blocked_by")
            .and_then(list_items)
            .unwrap_or_default()
    }
}

/// Splits the text of the ticket file `file` into its front matter's
/// fields, each one `key: value` on a line, and its body.
///
/// # Errors
///
/// The front matter isn't one: why, after `name`.
pub fn parse(name: &str, file: &str, done: bool, text: &str) -> Result<Ticket, String> {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return Err(format!(
            "{name}: doesn't start with a `---` frontmatter: write one, its fields between two \
             `---` lines"
        ));
    }
    let mut fields = BTreeMap::new();
    let mut read = 1;
    let mut closed = false;
    for line in lines.by_ref() {
        read += 1;
        if line.trim_end() == "---" {
            closed = true;
            break;
        }
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            return Err(format!(
                "{name}: frontmatter line `{line}` isn't `key: value`: write it so, on one line"
            ));
        };
        let key = key.trim();
        if fields
            .insert(key.to_owned(), unquote(value.trim()).to_owned())
            .is_some()
        {
            return Err(format!(
                "{name}: field `{key}` is given twice: take one of the two away"
            ));
        }
    }
    if !closed {
        return Err(format!(
            "{name}: its frontmatter has no closing `---`: write it after the last field"
        ));
    }
    Ok(Ticket {
        name: name.to_owned(),
        file_number: file_number(file).map(str::to_owned),
        done,
        fields,
        body: lines.collect::<Vec<_>>().join("\n"),
        body_line: read + 1,
    })
}

/// The number of a ticket file's name, `0032` of `0032-slug.md`: four
/// digits, a `-`, a slug that isn't empty, and `.md`.
pub fn file_number(file: &str) -> Option<&str> {
    let (number, slug) = file.strip_suffix(".md")?.split_once('-')?;
    (is_number(number) && !slug.is_empty()).then_some(number)
}

/// A YAML scalar without its quotes.
fn unquote(value: &str) -> &str {
    ['"', '\'']
        .iter()
        .find_map(|q| value.strip_prefix(*q)?.strip_suffix(*q))
        .unwrap_or(value)
}

/// A ticket's number: four digits.
pub fn is_number(s: &str) -> bool {
    s.len() == 4 && s.bytes().all(|b| b.is_ascii_digit())
}

/// Whether `s` is a date written `YYYY-MM-DD`.
pub fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        })
}

/// Lowercase letters, digits and hyphens, and at least one of them.
fn is_slug(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
}

/// `<owner>/<repository>`, in the characters GitHub's names have.
fn is_repository(s: &str) -> bool {
    let name = |part: &str| {
        !part.is_empty()
            && !part.starts_with('.')
            && part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
    };
    s.split_once('/')
        .is_some_and(|(owner, repository)| name(owner) && name(repository))
}

/// The items of a list on one line, `["0002", "engine#3758"]`, unquoted.
pub fn list_items(value: &str) -> Option<Vec<&str>> {
    Some(raw_items(value)?.into_iter().map(unquote).collect())
}

/// [`list_items`], each as it is written.
fn raw_items(value: &str) -> Option<Vec<&str>> {
    let inner = value.strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    Some(inner.split(',').map(str::trim).collect())
}

/// The slug of a blocker not yet a ticket: `graph-command` of
/// `engine#?graph-command` or `?graph-command`, lowercase words of letters
/// and digits joined by hyphens. `None` for anything else. Such a blocker is
/// never done: when its ticket is written, its id takes its place.
pub fn placeholder(item: &str) -> Option<&str> {
    let rest = match item.split_once('#') {
        Some((word, rest)) if is_slug(word) => rest,
        Some(_) => return None,
        None => item,
    };
    let slug = rest.strip_prefix('?')?;
    slug.split('-')
        .all(|word| !word.is_empty() && is_slug(word))
        .then_some(slug)
}

/// Whether `text` names this project's ticket `id`: the id with no digit
/// on either side, and not the number of another project's
/// (`engine#0001`).
pub fn names(text: &str, id: &str) -> bool {
    text.match_indices(id).any(|(at, _)| {
        let before = &text[..at];
        let after = &text[at + id.len()..];
        !before.ends_with(|c: char| c.is_ascii_digit())
            && !after.starts_with(|c: char| c.is_ascii_digit())
            && !before
                .strip_suffix('#')
                .is_some_and(|b| b.ends_with(|c: char| c.is_ascii_alphanumeric() || c == '-'))
    })
}

/// The lines of `body` outside its fenced code blocks, each with its place
/// in `body`, from 0. A block opens with three or more backticks or tildes,
/// and closes with as many or more of the same, alone on their line.
fn unfenced(body: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut open: Option<(char, usize)> = None;
    body.lines().enumerate().filter(move |(_, line)| {
        let line = line.trim();
        let mark = line.chars().next().filter(|c| matches!(c, '`' | '~'));
        let run = mark.map_or(0, |m| line.chars().take_while(|c| *c == m).count());
        let rest = line.get(run..).unwrap_or_default();
        match (open, mark) {
            (Some((m, n)), _) => {
                if mark == Some(m) && run >= n && rest.is_empty() {
                    open = None;
                }
                false
            }
            // Backticks after the run are inline code, no block.
            (None, Some(m)) if run >= 3 && !(m == '`' && rest.contains('`')) => {
                open = Some((m, run));
                false
            }
            _ => true,
        }
    })
}

/// The [`unfenced`] lines of `body` under the first line `is_heading` holds
/// for, up to the next `## ` one.
fn section(body: &str, is_heading: impl Fn(&str) -> bool) -> impl Iterator<Item = (usize, &str)> {
    unfenced(body)
        .skip_while(move |(_, line)| !is_heading(line.trim()))
        .skip(1)
        .take_while(|(_, line)| !line.starts_with("## "))
}

/// What the lines of the completion notes that are read start with.
const LABELS: [&str; 3] = ["Follow-ups:", "Guard:", "Size:"];

/// The text of the completion notes' line starting `prefix`, such as
/// `Follow-ups:` (after any list marker or emphasis), after it, with the
/// lines that continue it up to a blank line or another of [`LABELS`], joined
/// by spaces.
pub fn notes_line(body: &str, prefix: &str) -> Option<String> {
    let mut lines = section(body, |line| line == "## Completion notes").map(|(_, line)| line);
    let unmarked = |line: &'_ str| {
        let marks = |c: char| c.is_whitespace() || matches!(c, '-' | '*' | '_');
        line.trim_start_matches(marks).to_owned()
    };
    let first = lines
        .by_ref()
        .find_map(|line| unmarked(line).strip_prefix(prefix).map(str::to_owned))?;
    let ends = |line: &str| {
        let line = unmarked(line);
        line.is_empty() || LABELS.iter().any(|label| line.starts_with(label))
    };
    let mut text = first;
    for line in lines.take_while(|line| !ends(line)) {
        text.push(' ');
        text.push_str(line.trim());
    }
    Some(text.trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn section_of(tickets: &str) -> Result<Option<Rules>, String> {
        of_project(&format!(
            "(version: 1, commands: (items: \"a\", checks: [\"b\"]), land: (to: PullRequest), \
             crew: Some((path: \"x\")), {tickets})"
        ))
    }

    #[test]
    fn a_notes_line_ends_at_a_label_that_starts_a_line_and_not_at_one_inside() {
        let notes = "## Completion notes\n\n- **Size:** 9 lines, as the\n  Guard: of it, and \
                     Follow-ups: too\nFollow-ups: none\n- **Guard:** a test,\n  wrapped\n\nx\n";
        let inside = notes.replace("as the\n  Guard:", "as the Guard:");
        let line = |body: &str, prefix| notes_line(body, prefix).unwrap_or_default();
        assert_eq!(line(notes, "Size:"), "** 9 lines, as the");
        assert_eq!(
            line(&inside, "Size:"),
            "** 9 lines, as the Guard: of it, and Follow-ups: too"
        );
        assert_eq!(line(&inside, "Follow-ups:"), "none");
        assert_eq!(line(&inside, "Guard:"), "** a test, wrapped");
    }

    #[test]
    fn the_section_is_read_beside_any_other() {
        assert_eq!(section_of(""), Ok(None));
        assert_eq!(
            section_of("tickets: Some(())"),
            Ok(Some(Rules::default())),
            "every setting has a default"
        );
        let rules = section_of("tickets: Some((notes: Some(()), siblings: {\"game\": ByForm}))");
        let Ok(Some(rules)) = rules else {
            panic!("{rules:?}")
        };
        assert_eq!(rules.notes, Some(Since { since: None }));
        assert_eq!(rules.siblings["game"], Sibling::ByForm);
    }

    #[test]
    fn a_wrong_setting_is_refused_by_name() {
        for (setting, field) in [
            ("folder: \"../other\"", "tickets.folder"),
            ("folder: \"/etc\"", "tickets.folder"),
            ("folder: \"C:\\\\x\"", "tickets.folder"),
            ("folder: \"\"", "tickets.folder"),
            ("types: []", "tickets.types"),
            ("nick_input: []", "tickets.nick_input"),
            ("models: Some((now: []))", "tickets.models.now"),
            ("more_fields: [\"title\"]", "tickets.more_fields"),
            (
                "blocks: true, more_fields: [\"blocks\"]",
                "tickets.more_fields",
            ),
            ("siblings: {\"a b\": ByForm}", "tickets.siblings.a b"),
            (
                "siblings: {\"game\": LookUp(\"x\")}",
                "tickets.siblings.game",
            ),
            (
                "siblings: {\"game\": LookUp(\"a/b/c\")}",
                "tickets.siblings.game",
            ),
            (
                "notes: Some((since: Some(\"soon\")))",
                "tickets.notes.since",
            ),
            ("boxes: Some((since: Some(\"1\")))", "tickets.boxes.since"),
            (
                "estimate: Some((split_over: 1, let_off: [\"x\"]))",
                "tickets.estimate.let_off",
            ),
            (
                "pull_requests: Some((works: []))",
                "tickets.pull_requests.works",
            ),
            (
                "pull_requests: Some((works: [\"[{ids}] \"]))",
                "tickets.pull_requests.works",
            ),
            (
                "pull_requests: Some((works: [\"[{id}] \"], writes: [\"T \"]))",
                "tickets.pull_requests.ticket_paths",
            ),
            (
                "pull_requests: Some((works: [\"[{id}] \"], writes: [\"\"]))",
                "tickets.pull_requests.writes",
            ),
            (
                "pull_requests: Some((works: [\"[{id}] \"], none: (titles: [\"P {id}\"])))",
                "tickets.pull_requests.none.titles",
            ),
            (
                "pull_requests: Some((works: [\"[{id}] \"], none: (branches: [\"\"])))",
                "tickets.pull_requests.none.branches",
            ),
            (
                "pull_requests: Some((works: [\"[{id}] \"], branch: Some(\"t-\")))",
                "tickets.pull_requests.branch",
            ),
        ] {
            let error = section_of(&format!("tickets: Some(({setting}))")).err();
            assert!(
                error
                    .as_ref()
                    .is_some_and(|e| e.starts_with(&format!("shuyi-crew.ron: {field}: "))),
                "{setting}: {error:?}"
            );
        }
        assert!(section_of("tickets: Some((typo: true))").is_err());
    }

    #[test]
    fn a_placeholder_is_a_slug_after_a_question_mark() {
        assert_eq!(placeholder("?graph-command"), Some("graph-command"));
        assert_eq!(placeholder("engine#?graph-2"), Some("graph-2"));
        for not in ["0001", "engine#0001", "?", "?A", "?a--b", "e x#?a", "#?a"] {
            assert_eq!(placeholder(not), None, "{not}");
        }
    }

    #[test]
    fn a_name_is_the_whole_id_of_this_project() {
        assert!(names("see 0025.", "0025") && names("(#0025)", "0025"));
        for not in ["10025", "00251", "engine#0025", "crew#0025", "a-#0025"] {
            assert!(!names(not, "0025"), "{not}");
        }
    }

    #[test]
    fn a_fence_closes_only_with_its_own_mark() {
        let text = "a\n````md\nb\n```\nc\n````\nd\n~~~\n```\ne\n~~~\nf\n```g```\nh";
        let lines: Vec<&str> = unfenced(text).map(|(_, line)| line).collect();
        assert_eq!(lines, ["a", "d", "f", "```g```", "h"]);
    }

    #[test]
    fn the_body_knows_its_line() {
        let ticket = parse("open/a", "0001-a.md", false, "---\nid: \"0001\"\n---\nx\n");
        assert_eq!(ticket.map(|t| (t.body_line, t.body)), Ok((4, "x".into())));
    }
}
