//! What a pull request does to its tickets, `shuyi-crew tickets lint
//! --base` (ticket 0272, `docs/tickets.md`): its kind, read from its title
//! and its branch by the forms the project names ([`PullRequests`]), what
//! each kind must do ([`check`]), and two rules of what it adds and
//! finishes ([`landing`]).
//!
//! Of the base and of the change only the names of files are read, from
//! git, never what is in one: Nick's limits hold here too
//! (`docs/decisions.md`, 2026-12-30).

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;

use super::lint::Report;
use super::{Rules, Ticket, file_number, is_number, list_items, notes_line, placeholder, section};
use crate::git;

/// Where a form has one ticket's id.
const ID: &str = "{id}";
/// Where a form has a list of ids.
const IDS: &str = "{ids}";

/// `pull_requests`: how a project writes its pull requests. A title form is
/// the start of a title, `{id}` one id in it and `{ids}` a list of them,
/// with commas or `and`; all else is literal.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct PullRequests {
    /// The titles of one that works a ticket, each with an `{id}`.
    pub works: Vec<String>,
    /// The titles of one that only writes tickets.
    #[serde(default)]
    pub writes: Vec<String>,
    /// One that has no ticket.
    #[serde(default)]
    pub none: NoTicket,
    /// How the branch of one that works a ticket starts, with an `{id}`.
    #[serde(default)]
    pub branch: Option<String>,
    /// The paths one that only writes tickets may change.
    #[serde(default)]
    pub ticket_paths: Vec<String>,
}

/// `none`: the pull requests that have no ticket.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields, default)]
pub struct NoTicket {
    /// Their titles' forms.
    pub titles: Vec<String>,
    /// Their branches, as globs: `dependabot/**`.
    pub branches: Vec<String>,
}

impl PullRequests {
    /// What is wrong with the settings: the field, and why.
    pub(super) fn check(&self) -> Result<(), (&'static str, String)> {
        let holes = |form: &str| form.matches(ID).count() + form.matches(IDS).count();
        let one_id = |form: &str| holes(form) == 1 && form.contains(ID);
        if self.works.is_empty() {
            return Err((
                "works",
                "is empty: name the title of a pull request that works a ticket, such as \
                 `[{id}] `"
                    .to_owned(),
            ));
        }
        if let Some(form) = self.works.iter().find(|f| !one_id(f)) {
            return Err(("works", format!("`{form}` doesn't have one `{ID}`")));
        }
        if let Some(form) = self.branch.as_ref().filter(|f| !one_id(f)) {
            return Err(("branch", format!("`{form}` doesn't have one `{ID}`")));
        }
        for (field, forms, most) in [
            ("writes", &self.writes, 1),
            ("none.titles", &self.none.titles, 0),
        ] {
            for form in forms {
                if form.trim().is_empty() {
                    return Err((field, "has an empty form, which is any title".to_owned()));
                }
                if holes(form) > most {
                    return Err((
                        field,
                        format!("`{form}` has more than {most} of `{ID}` and `{IDS}`"),
                    ));
                }
            }
        }
        for (field, globs) in [
            ("none.branches", &self.none.branches),
            ("ticket_paths", &self.ticket_paths),
        ] {
            if globs.iter().any(|glob| glob.trim().is_empty()) {
                return Err((field, "has an empty glob, which names nothing".to_owned()));
            }
        }
        if !self.writes.is_empty() && self.ticket_paths.is_empty() {
            return Err((
                "ticket_paths",
                "is empty, so a pull request that only writes tickets could change nothing: name \
                 its paths, such as `tickets/**`"
                    .to_owned(),
            ));
        }
        Ok(())
    }

    /// The kind of the pull request titled `title` from `branch`. Without a
    /// title its branch alone says it, and with one a branch says only that
    /// it has no ticket. `None` when neither has one of the forms.
    pub fn kind(&self, title: Option<&str>, branch: Option<&str>) -> Option<Kind> {
        let by_branch = branch.and_then(|branch| self.by_branch(branch));
        match title {
            Some(title) => self
                .by_title(title)
                .or_else(|| by_branch.filter(|kind| *kind == Kind::NoTicket)),
            None => by_branch,
        }
    }

    /// Whether `path` is one that a pull request that only writes tickets may
    /// change.
    pub fn is_ticket_path(&self, path: &str) -> bool {
        self.ticket_paths
            .iter()
            .any(|glob| shuyi_crew_plan::glob_matches(glob, path))
    }

    /// The kind `title` says, `None` when it has none of the forms.
    fn by_title(&self, title: &str) -> Option<Kind> {
        let any = |forms: &[String]| forms.iter().find_map(|form| ids(form, title));
        if let Some(id) = any(&self.works).and_then(|ids| ids.first().copied()) {
            return Some(Kind::Works(id.to_owned()));
        }
        if any(&self.writes).is_some() {
            return Some(Kind::Writes);
        }
        any(&self.none.titles).map(|_| Kind::NoTicket)
    }

    /// The kind `branch` says, `None` when it says none.
    fn by_branch(&self, branch: &str) -> Option<Kind> {
        if self.has_no_ticket(branch) {
            return Some(Kind::NoTicket);
        }
        self.branch_id(branch).map(|id| Kind::Works(id.to_owned()))
    }

    /// Whether `branch` is one of a pull request with no ticket.
    fn has_no_ticket(&self, branch: &str) -> bool {
        let globs = &self.none.branches;
        globs
            .iter()
            .any(|glob| shuyi_crew_plan::glob_matches(glob, branch))
    }

    /// The id in `branch`, where it has the form of one that works a ticket.
    fn branch_id<'b>(&self, branch: &'b str) -> Option<&'b str> {
        ids(self.branch.as_deref()?, branch)?.first().copied()
    }

    /// Every form there is, for a person to pick one.
    fn forms(&self) -> String {
        let quoted = |forms: &[String]| {
            let quoted: Vec<String> = forms.iter().map(|form| format!("`{form}`")).collect();
            quoted.join(" or ")
        };
        let mut said = vec![format!("{} to work a ticket", quoted(&self.works))];
        if !self.writes.is_empty() {
            said.push(format!("{} to only write tickets", quoted(&self.writes)));
        }
        if !self.none.titles.is_empty() {
            said.push(format!("{} for one with none", quoted(&self.none.titles)));
        }
        if !self.none.branches.is_empty() {
            said.push(format!(
                "any title from a branch {}",
                quoted(&self.none.branches)
            ));
        }
        said.join("; ")
    }
}

/// What a pull request does with tickets.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Kind {
    /// It works the ticket of this id.
    Works(String),
    /// It only writes tickets.
    Writes,
    /// It has none.
    NoTicket,
}

/// The ids `text` has where `form`, its start, has its `{id}` or `{ids}`;
/// none for a form without either. `None` when `text` doesn't start so.
fn ids<'t>(form: &str, text: &'t str) -> Option<Vec<&'t str>> {
    let (before, after, list) = if let Some((before, after)) = form.split_once(IDS) {
        (before, after, true)
    } else if let Some((before, after)) = form.split_once(ID) {
        (before, after, false)
    } else {
        return text.starts_with(form).then(Vec::new);
    };
    let (first, mut rest) = id_at(text.strip_prefix(before)?)?;
    let mut found = vec![first];
    while list
        && let Some((id, next)) = [", and ", ", ", ",", " and "]
            .iter()
            .find_map(|separator| id_at(rest.strip_prefix(separator)?))
    {
        found.push(id);
        rest = next;
    }
    rest.starts_with(after).then_some(found)
}

/// The id `text` starts with, and what follows it.
fn id_at(text: &str) -> Option<(&str, &str)> {
    let (id, rest) = text.split_at_checked(4)?;
    (is_number(id) && !rest.starts_with(|c: char| c.is_ascii_digit())).then_some((id, rest))
}

/// The ticket ids of a pull request's base, by the names of its files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Base {
    open: BTreeSet<String>,
    done: BTreeSet<String>,
}

impl Base {
    /// The ids in `tree`, the paths of the base's files from the project's
    /// root, whose tickets are in `folder`.
    pub fn of(tree: &[String], folder: &str) -> Self {
        let ids = |name: &str| {
            let prefix = format!("{folder}/{name}/");
            tree.iter()
                .filter_map(|path| file_number(path.strip_prefix(&prefix)?))
                .map(str::to_owned)
                .collect()
        };
        Self {
            open: ids("open"),
            done: ids("done"),
        }
    }

    /// The tickets of the commit `from`, in the checkout `root`.
    ///
    /// # Errors
    ///
    /// Git can't tell: why.
    pub fn at(root: &Path, from: &str, rules: &Rules) -> Result<Self, String> {
        let args = [
            "ls-tree",
            "-z",
            "-r",
            "--full-tree",
            "--name-only",
            from,
            "--",
            &rules.folder,
        ];
        Ok(Self::of(&names(root, &args)?, &rules.folder))
    }
}

/// What a pull request changes since it left its base.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Change {
    /// The tickets where it left the base.
    pub base: Base,
    /// The paths it changes, a renamed file's both.
    pub paths: Vec<String>,
}

impl Change {
    /// The change of the checkout `root` since it left `rev`: what is
    /// committed, and what isn't yet, as the tickets are read from the
    /// checkout too.
    ///
    /// # Errors
    ///
    /// Git can't tell: why.
    pub fn since(root: &Path, rev: &str, rules: &Rules) -> Result<Self, String> {
        let from = git::text(root, &["merge-base", "HEAD", rev])?;
        let diff = ["diff", "--name-only", "--no-renames", "-z", &from];
        let mut paths: BTreeSet<String> = names(root, &diff)?.into_iter().collect();
        // What a commit changed counts even where the checkout undoes it.
        paths.extend(names(root, &[&diff[..], &["HEAD"]].concat())?);
        let untracked = [
            "ls-files",
            "--others",
            "--exclude-standard",
            "--full-name",
            "-z",
        ];
        paths.extend(names(root, &untracked)?);
        Ok(Self {
            base: Base::at(root, &from, rules)?,
            paths: paths.into_iter().collect(),
        })
    }
}

/// The names `git args` prints in `root`, each ended by a NUL.
fn names(root: &Path, args: &[&str]) -> Result<Vec<String>, String> {
    let out = git::text(root, args)?;
    let names = out.split('\0').filter(|name| !name.is_empty());
    Ok(names.map(str::to_owned).collect())
}

/// How a pull request is named.
#[derive(Debug, Clone, Copy, Default)]
pub struct Named<'a> {
    /// Its title, when it is known.
    pub title: Option<&'a str>,
    /// Its branch, when there is one.
    pub branch: Option<&'a str>,
    /// Whether it is a draft, whose ticket may not be done yet.
    pub wip: bool,
}

/// Whether the pull request `named` does with its tickets, of which `read`
/// are those of its checkout, what its kind must. Nothing is said without
/// a `pull_requests` section.
pub fn check(read: &[Ticket], rules: &Rules, change: &Change, named: Named<'_>) -> Report {
    let mut report = Report::default();
    let Some(forms) = &rules.pull_requests else {
        return report;
    };
    let kind = forms.kind(named.title, named.branch);
    if let Some(title) = named.title {
        if kind.is_none() {
            report.errors.push(format!(
                "the pull request's title {title:?} starts with no form of this project's: write \
                 {} (`{ID}` is a ticket's id, `{IDS}` a list of them)",
                forms.forms()
            ));
        }
    } else {
        let what = match &kind {
            Some(Kind::Works(id)) => format!("it works {id}"),
            Some(_) => "it has no ticket".to_owned(),
            None => "that names none, so what it must do isn't checked".to_owned(),
        };
        let branch = named
            .branch
            .map_or("no branch".to_owned(), |branch| format!("{branch:?}"));
        report.warnings.push(format!(
            "no `--title` was given, so the pull request's kind comes from its branch alone, \
             {branch}: {what}"
        ));
    }
    match kind {
        Some(Kind::Works(id)) => {
            if let Some(branch) = named.branch
                && let Some(other) = forms.branch_id(branch)
                && other != id
            {
                report.errors.push(format!(
                    "the pull request's title names {id}, and its branch {branch:?} names \
                     {other}: give both the one ticket it works"
                ));
            }
            works(read, &change.base, &id, named.wip, &mut report);
        }
        Some(Kind::Writes) => writes(read, forms, change, &mut report.errors),
        Some(Kind::NoTicket) | None => {}
    }
    report
}

/// A pull request that works the ticket `id` leaves it in `done/`, where it
/// wasn't before.
fn works(read: &[Ticket], base: &Base, id: &str, wip: bool, report: &mut Report) {
    let of_id = |ticket: &&Ticket| ticket.file_number.as_deref() == Some(id);
    let mut mine = read.iter().filter(of_id);
    let Some(ticket) = mine.clone().find(|t| !t.done).or_else(|| mine.next()) else {
        report.errors.push(format!(
            "the pull request works {id}, which is no ticket in open/ or done/: name the ticket \
             it works"
        ));
        return;
    };
    let name = &ticket.name;
    if !ticket.done {
        let found = format!(
            "{name}: the pull request works it, and it isn't in `done/` yet: move it there, with \
             `status: done` and its `completed` date"
        );
        if wip {
            report.warnings.push(found);
        } else {
            report
                .errors
                .push(format!("{found}, or pass `--wip` while it is a draft"));
        }
    } else if base.done.contains(id) {
        report.errors.push(format!(
            "{name}: the pull request works it, and it was done before, on the base: name the \
             ticket it finishes"
        ));
    }
}

/// How many paths an error names.
const NAMED_PATHS: usize = 5;

/// A pull request that only writes tickets changes nothing else, and
/// finishes none.
fn writes(read: &[Ticket], forms: &PullRequests, change: &Change, errors: &mut Vec<String>) {
    let other: Vec<&str> = change
        .paths
        .iter()
        .map(String::as_str)
        .filter(|path| !forms.is_ticket_path(path))
        .collect();
    if !other.is_empty() {
        let more = match other.len().saturating_sub(NAMED_PATHS) {
            0 => String::new(),
            n => format!(" and {n} more"),
        };
        errors.push(format!(
            "the pull request only writes tickets, by its title, and it changes {}{more}: change \
             only {}, or give it the title of one that works a ticket",
            other[..other.len().min(NAMED_PATHS)].join(", "),
            forms.ticket_paths.join(", ")
        ));
    }
    for ticket in finished(read, &change.base) {
        errors.push(format!(
            "{}: the pull request only writes tickets, by its title, and it finishes this one: \
             leave it in open/, or give the pull request the title of one that works it",
            ticket.name
        ));
    }
}

/// The tickets done in the checkout and not on the base: those a pull
/// request finishes.
pub fn finished<'a>(read: &'a [Ticket], base: &Base) -> impl Iterator<Item = &'a Ticket> {
    read.iter().filter(|ticket| {
        let id = ticket.file_number.as_deref().unwrap_or_default();
        ticket.done && !base.done.contains(id)
    })
}

/// The line in a ticket's Context that says it may start the moment the
/// pull request that adds it lands (`ready_on_landing`, ticket 0079).
pub const READY_ON_LANDING: &str = "**Ready on landing:**";

/// The two rules of what a pull request adds and finishes, each where the
/// project turns it on:
///
/// - `ready_on_landing` (ticket 0079): a ticket it adds, `status: todo` and
///   not parked, whose blockers, at least one, are each done on the base or
///   finished by it, is ready the moment it lands, so its Context says why
///   on a [`READY_ON_LANDING`] line.
/// - `written_follow_ups` (ticket 0135): the `Follow-ups:` of a ticket it
///   finishes is `none`, or items that each start with the id of a written
///   ticket; a sibling's is taken by its form. A done ticket's notes aren't
///   read again, so those of one done on the base aren't checked.
pub fn landing(read: &[Ticket], rules: &Rules, base: &Base) -> Vec<String> {
    let mut errors = Vec::new();
    if rules.ready_on_landing {
        ready_on_landing(read, rules, base, &mut errors);
    }
    if rules.written_follow_ups {
        let written = read.iter().filter_map(|t| t.file_number.as_deref());
        let written: BTreeSet<&str> = written.collect();
        for ticket in finished(read, base) {
            follow_ups(ticket, rules, &written, &mut errors);
        }
    }
    errors
}

/// [`landing`]'s `ready_on_landing`.
fn ready_on_landing(read: &[Ticket], rules: &Rules, base: &Base, errors: &mut Vec<String>) {
    let finished: BTreeSet<&str> = finished(read, base)
        .filter_map(|t| t.file_number.as_deref())
        .collect();
    for ticket in read.iter().filter(|t| !t.done) {
        let id = ticket.file_number.as_deref().unwrap_or_default();
        if base.open.contains(id)
            || base.done.contains(id)
            || ticket.field("status") != Some("todo")
            || ticket.is_parked()
        {
            continue;
        }
        let blockers = ticket.field("blocked_by").and_then(list_items);
        let blockers = blockers.unwrap_or_default();
        let is_done = |b: &&str| base.done.contains(*b) || finished.contains(b);
        if blockers.is_empty() || !blockers.iter().all(is_done) || says_ready(&ticket.body) {
            continue;
        }
        let unwritten = if rules.placeholders {
            let words = rules
                .siblings
                .keys()
                .map(|word| format!("`{word}#?<slug>`"));
            let forms: Vec<String> = words.chain(["`?<slug>`".to_owned()]).collect();
            format!(", or {} for one not yet written", forms.join(" or "))
        } else {
            String::new()
        };
        errors.push(format!(
            "{}: this pull request adds it, and it is ready the moment it lands: its every \
             blocker ({}) is done on the base or moved to done/ here. Name what it really waits \
             on in `blocked_by` (a ticket's id{unwritten}), or say why it may start at once on a \
             `{READY_ON_LANDING}` line in its Context",
            ticket.name,
            blockers.join(", ")
        ));
    }
}

/// Whether the Context of `body` has a [`READY_ON_LANDING`] line, after any
/// list marker.
fn says_ready(body: &str) -> bool {
    section(body, |line| line == "## Context").any(|(_, line)| {
        line.trim_start_matches([' ', '\t', '-'])
            .starts_with(READY_ON_LANDING)
    })
}

/// [`landing`]'s `written_follow_ups`, of one ticket: `written` are the ids
/// of this project's tickets. The line runs to a blank line, and its list
/// ends at its first sentence's end ([`follow_up_items`]). That there is a
/// line at all is the setting `notes`' to ask.
fn follow_ups(ticket: &Ticket, rules: &Rules, written: &BTreeSet<&str>, errors: &mut Vec<String>) {
    let Some(text) = notes_line(&ticket.body, "Follow-ups:") else {
        return;
    };
    if text
        .trim_start_matches(['`', '*', '_', ' '])
        .to_ascii_lowercase()
        .starts_with("none")
    {
        return;
    }
    let name = &ticket.name;
    for item in follow_up_items(&text) {
        let head = item.trim_start_matches(['`', '*', '_', '[']);
        let token: &str = head
            .split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '#' | '?' | '-')))
            .next()
            .unwrap_or_default();
        let token = token.trim_end_matches('-');
        let is_siblings = token
            .split_once('#')
            .is_some_and(|(word, id)| rules.siblings.contains_key(word) && is_number(id));
        if is_siblings || written.contains(token) {
            continue;
        }
        let why = if placeholder(token).is_some() {
            "is a placeholder, and nothing reads a done ticket's notes again: write the ticket \
             and start the item with its id (for one another project has yet to write, a ticket \
             here that waits on it)"
                .to_owned()
        } else if is_number(token) {
            format!(
                "names {token}, no ticket in open/ or done/: write the ticket and start the item \
                 with its id"
            )
        } else {
            let words = rules.siblings.keys().map(|word| format!("{word}#NNNN"));
            let forms: Vec<String> = std::iter::once("NNNN".to_owned()).chain(words).collect();
            format!(
                "names no ticket: start each item with its id ({}), or write `Follow-ups: none`",
                forms.join(", ")
            )
        };
        errors.push(format!("{name}: the Follow-ups item \"{item}\" {why}"));
    }
}

/// The items of a `Follow-ups:` list: its text up to the first sentence's
/// end outside parentheses, split outside them at semicolons when it has
/// one (an item may then hold a comma), else at commas and at ` and `.
fn follow_up_items(text: &str) -> Vec<String> {
    let mut depth = 0usize;
    let semicolons = text.chars().any(|c| {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        c == ';' && depth == 0
    });
    let mut items = Vec::new();
    let mut current = String::new();
    let mut depth = 0usize;
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '.' if depth == 0 && chars.peek().is_none_or(|n| n.is_whitespace()) => break,
            ';' if depth == 0 => {
                items.push(std::mem::take(&mut current));
                continue;
            }
            ',' if depth == 0 && !semicolons => {
                items.push(std::mem::take(&mut current));
                continue;
            }
            _ => {}
        }
        current.push(c);
        if depth == 0 && !semicolons && current.ends_with(" and ") {
            current.truncate(current.len() - " and ".len());
            items.push(std::mem::take(&mut current));
        }
    }
    items.push(current);
    items
        .into_iter()
        .map(|item| {
            let item = item.trim();
            item.strip_prefix("and ").unwrap_or(item).trim().to_owned()
        })
        .filter(|item| !item.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The title forms of Shuyi Engine, the game and this repository.
    fn forms(works: &str, writes: &[&str], none: &[&str]) -> PullRequests {
        let all = |list: &[&str]| list.iter().map(|f| (*f).to_owned()).collect();
        PullRequests {
            works: vec![works.to_owned()],
            writes: all(writes),
            none: NoTicket {
                titles: all(none),
                branches: all(&["dependabot/**"]),
            },
            branch: Some("t{id}-".to_owned()),
            ticket_paths: all(&["tickets/**"]),
        }
    }

    #[test]
    fn a_title_has_the_kind_of_its_form_in_each_project() {
        let engine = forms(
            "[{id}] ",
            &["Ticket {ids}: ", "Tickets {ids}: "],
            &["Crew pin: ", "Post: "],
        );
        let game = forms(
            "[{id}] ",
            &["[ticket] {ids}: ", "[tickets] "],
            &["Engine pin: "],
        );
        let crew = forms(
            "[{id}] ",
            &["Ticket {ids}: ", "Tickets {ids}: "],
            &["Release "],
        );
        let works = |id: &str| Some(Kind::Works(id.to_owned()));
        for (project, title, kind) in [
            (&engine, "[3574] A fixed problem stays fixed", works("3574")),
            (&engine, "Ticket 3574: a fixed problem", Some(Kind::Writes)),
            (
                &engine,
                "Tickets 3574, 3575 and 3576: x",
                Some(Kind::Writes),
            ),
            (&engine, "Crew pin: v0.4.1", Some(Kind::NoTicket)),
            (&engine, "Post: the week", Some(Kind::NoTicket)),
            (&engine, "[ticket] 3574: x", None),
            (&game, "[0143] The title forms", works("0143")),
            (&game, "[ticket] 0143: x", Some(Kind::Writes)),
            (&game, "[ticket] 0143, and 0144: x", Some(Kind::Writes)),
            (&game, "[tickets] the next chapter", Some(Kind::Writes)),
            (&game, "Engine pin: 54df538", Some(Kind::NoTicket)),
            (&game, "Ticket 0143: x", None),
            (&crew, "[0272] The checker", works("0272")),
            (&crew, "Tickets 0245,0268 and 0269: x", Some(Kind::Writes)),
            (&crew, "Release 0.5.0: the versions", Some(Kind::NoTicket)),
            (&crew, "Tickets 0296 to 0304: x", None),
            (&crew, "Tickets: x", None),
            (&crew, "[0272]The checker", None),
            (&crew, "[02721] The checker", None),
            (&crew, "[027\u{e9}] The checker", None),
            (&crew, " [0272] The checker", None),
            (&crew, "", None),
        ] {
            assert_eq!(project.by_title(title), kind, "{title}");
        }
    }

    #[test]
    fn a_branch_has_an_id_or_no_ticket() {
        let forms = forms("[{id}] ", &[], &[]);
        for (branch, kind) in [
            ("t0272-x", Some(Kind::Works("0272".to_owned()))),
            ("dependabot/cargo/serde-1", Some(Kind::NoTicket)),
            ("t02721-x", None),
            ("t0272", None),
            ("claude/t0272-x", None),
        ] {
            assert_eq!(forms.by_branch(branch), kind, "{branch}");
        }
    }

    #[test]
    fn a_list_gives_each_of_its_ids() {
        assert_eq!(
            ids("T {ids}: ", "T 0001, 0002, and 0003: x"),
            Some(vec!["0001", "0002", "0003"])
        );
        assert_eq!(ids("T {ids}: ", "T 0001, x: y"), None);
        assert_eq!(ids("T {id}: ", "T 0001, 0002: y"), None);
    }
}
