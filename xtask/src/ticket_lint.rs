//! The ticket lint: Shuyi Crew's own checker by the `tickets` section of
//! this repository's `shuyi-crew.ron` (ticket 0271, `docs/tickets.md`),
//! then the rules only this repository has.
//!
//! A ticket ships in a release of its kind of change (ticket 0164,
//! `check_release_kinds`): a fix in a patch, a feature in a minor, and
//! nothing breaking before 1.0 ([`ONE_POINT_ZERO_DECLARED`]).
//!
//! An open ticket's `**Touches:**` names its own `changelog/<NNNN>.md`,
//! never `CHANGELOG.md`, which a release alone writes (ticket 0206).
//!
//! [`reservations`] is the guard of ticket 0032: a PR that adds a ticket
//! whose id is new needs that id reserved for it by `cargo xtask next-id`.
//! [`landing`] is ticket 0079's: a ticket the PR adds that is ready only
//! because the PR finished its blockers says so, and the `Follow-ups:` of
//! a ticket the PR finishes name what they leave, each by the id of a
//! written ticket (ticket 0135).

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use shuyi_crew::tickets::lint::{Report, Siblings, read};
use shuyi_crew::tickets::{
    Folder, Rules, Ticket, file_number, is_number, list_items, notes_line, of_project, placeholder,
};

use crate::changelog;
use crate::ids::{self, Origin};

/// Shuyi Engine's repository, as `shuyi-crew.ron` names it for `engine#`.
pub const ENGINE: &str = "ibasho-corp/shuyi-engine";

/// The values of `change`, which is optional ([`Change::of`]).
const CHANGES: [&str; 3] = ["fix", "feature", "breaking"];

/// Whether Nick has declared 1.0. While it is `false`, no ticket names a
/// major release. It becomes `true` only in a pull request that cites
/// Nick's decision of 1.0 in `docs/decisions.md`.
pub const ONE_POINT_ZERO_DECLARED: bool = false;

/// The rules this repository's `shuyi-crew.ron` names, as this program was
/// built with them.
///
/// # Errors
///
/// The file can't be read, or has no `tickets` section.
pub fn rules() -> Result<Rules, String> {
    of_project(include_str!("../../shuyi-crew.ron"))?
        .ok_or_else(|| "shuyi-crew.ron: names no `tickets` section".to_owned())
}

/// Lints the tickets under `tickets` (the folder that holds `open/` and
/// `done/`): Shuyi Crew's checker, a sibling's numbers read from
/// `siblings`, then this repository's own rules.
pub fn lint(tickets: &Path, siblings: &dyn Siblings) -> Report {
    let named = rules().and_then(|rules| Ok((rules, Folder::at(tickets)?)));
    let (rules, tickets) = match named {
        Ok(named) => named,
        Err(e) => {
            return Report {
                errors: vec![e],
                ..Report::default()
            };
        }
    };
    let (mut report, read) = shuyi_crew::tickets::lint::lint(&tickets, &rules, siblings);
    check_changes(&read, &mut report.errors);
    check_release_kinds(&read, &mut report.errors);
    check_changelog_touches(&read, &mut report.errors);
    report
}

/// A `change` is one of [`CHANGES`].
fn check_changes(read: &[Ticket], errors: &mut Vec<String>) {
    for ticket in read {
        if let Some(change) = ticket.field("change")
            && !CHANGES.contains(&change)
        {
            errors.push(format!(
                "{}: `change: {change}` isn't one of {}",
                ticket.name,
                CHANGES.join(", ")
            ));
        }
    }
}

/// An open ticket whose `**Touches:**` names `CHANGELOG.md`: its entry is
/// a file of its own (ticket 0206). Only what empties `changelog/` into it,
/// a release, names both.
fn check_changelog_touches(read: &[Ticket], errors: &mut Vec<String>) {
    for ticket in read.iter().filter(|t| !t.done) {
        let paths = crate::tickets::touches(&ticket.body).unwrap_or_default();
        let has = |path: &str| paths.iter().any(|p| p == path);
        if has(changelog::FILE) && !has(&format!("{}/", changelog::DIR)) {
            let id = ticket.file_number.as_deref().unwrap_or("NNNN");
            errors.push(format!(
                "{}: its `**Touches:**` names `CHANGELOG.md`, which only a release writes: name \
                 `changelog/{id}.md`, the ticket's own entry, or, for a release, `changelog/` too",
                ticket.name
            ));
        }
    }
}

/// The kind of change a ticket makes, which names the kind of release it
/// ships in (ticket 0164).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    /// A bug, a polish, a doc or a process fix: a patch.
    Fix,
    /// New behaviour, a new command, a new option: a minor.
    Feature,
    /// An interface a user relies on, removed or changed: a major.
    Breaking,
}

impl Change {
    /// A ticket's `change`, or without one what its `type` says: a `bug`
    /// is a fix, everything else a feature. `None` for a value outside
    /// the list, which [`check_changes`] names.
    fn of(ticket: &Ticket) -> Option<Self> {
        match ticket.fields.get("change").map(String::as_str) {
            Some("fix") => Some(Self::Fix),
            Some("feature") => Some(Self::Feature),
            Some("breaking") => Some(Self::Breaking),
            Some(_) => None,
            None if ticket.fields.get("type").is_some_and(|t| t == "bug") => Some(Self::Fix),
            None => Some(Self::Feature),
        }
    }

    /// Its value in the frontmatter.
    fn word(self) -> &'static str {
        match self {
            Self::Fix => "fix",
            Self::Feature => "feature",
            Self::Breaking => "breaking",
        }
    }

    /// Whether it ships in the release `version`. A major takes any kind,
    /// once there is one.
    fn fits(self, version: Version) -> bool {
        match version {
            (_, _, 1..) => self == Self::Fix,
            (0, 0, 0) => false,
            (1.., 0, 0) => self != Self::Breaking || ONE_POINT_ZERO_DECLARED,
            (_, _, 0) => self == Self::Feature,
        }
    }

    /// The release it belongs in, seen from `version`, which it doesn't fit.
    fn belongs(self, (major, minor, _): Version) -> String {
        match self {
            Self::Fix => format!(
                "a patch release (X.Y.Z with Z above 0, such as {major}.{minor}.1), the next one \
                 not yet out"
            ),
            Self::Feature => format!("a minor release, such as {major}.{}.0", minor + 1),
            Self::Breaking if ONE_POINT_ZERO_DECLARED => {
                format!("a major release, such as {}.0.0", major + 1)
            }
            Self::Breaking => {
                "a major release, and there is none until Nick declares 1.0: give it \
                               the milestone `Later`"
                    .to_owned()
            }
        }
    }
}

/// A release's version, `X.Y.Z`.
type Version = (u64, u64, u64);

/// `X.Y.Z`, three numbers and nothing else.
fn version(text: &str) -> Option<Version> {
    let numbers: Vec<u64> = text
        .split('.')
        .map(|part| {
            part.bytes()
                .all(|b| b.is_ascii_digit())
                .then(|| part.parse().ok())?
        })
        .collect::<Option<_>>()?;
    match numbers[..] {
        [major, minor, patch] => Some((major, minor, patch)),
        _ => None,
    }
}

/// Ticket 0164: Nick's versioning rule (polish and fixes in a patch,
/// features in a minor, breaking changes in a major, no major before he
/// declares 1.0), over each open ticket:
///
/// 1. a `milestone` that is a version fits the ticket's [`Change`]; any
///    other milestone (`Later`, `Engine: studio`) isn't read;
/// 2. a breaking ticket has no version milestone and no `release` is a
///    major until [`ONE_POINT_ZERO_DECLARED`];
/// 3. each of this repository's tickets a release ticket waits on, open
///    or done, has the release as its milestone and a change that fits
///    it. A blocker of another repository, or not yet written, isn't read.
fn check_release_kinds(read: &[Ticket], errors: &mut Vec<String>) {
    let by_id: BTreeMap<&str, &Ticket> = read
        .iter()
        .filter_map(|ticket| Some((ticket.fields.get("id")?.as_str(), ticket)))
        .collect();
    for ticket in read.iter().filter(|ticket| !ticket.done) {
        let milestone = ticket.fields.get("milestone").map_or("", String::as_str);
        if let Some(change) = Change::of(ticket)
            && let Some(at) = version(milestone)
            && !change.fits(at)
        {
            let derived = if ticket.fields.contains_key("change") {
                ""
            } else {
                " (from its `type`, as it has no `change:`)"
            };
            errors.push(format!(
                "{}: its change is `{}`{derived}, and its milestone is {milestone}: it belongs \
                 in {}",
                ticket.name,
                change.word(),
                change.belongs(at)
            ));
        }
        if let Some(release) = ticket.fields.get("release") {
            check_release(ticket, release, &by_id, errors);
        }
    }
}

/// [`check_release_kinds`] of the ticket that publishes `release`.
fn check_release(
    ticket: &Ticket,
    release: &str,
    by_id: &BTreeMap<&str, &Ticket>,
    errors: &mut Vec<String>,
) {
    let name = &ticket.name;
    let Some(at) = version(release) else {
        errors.push(format!(
            "{name}: `release: {release}` isn't a version, X.Y.Z"
        ));
        return;
    };
    if at.0 > 0 && !ONE_POINT_ZERO_DECLARED {
        errors.push(format!(
            "{name}: it releases {release}, a major, and there is none until Nick declares 1.0 \
             (`ONE_POINT_ZERO_DECLARED`, xtask/src/ticket_lint.rs)"
        ));
        return;
    }
    let blocked_by = ticket.fields.get("blocked_by").map_or("", String::as_str);
    for blocker in list_items(blocked_by).unwrap_or_default() {
        let Some(waited) = by_id.get(blocker) else {
            continue;
        };
        let Some(change) = Change::of(waited) else {
            continue;
        };
        let theirs = waited.fields.get("milestone").map_or("", String::as_str);
        if !change.fits(at) {
            errors.push(format!(
                "{name}: the release {release} waits on {}, whose change is `{}`: that belongs in \
                 {}",
                waited.name,
                change.word(),
                change.belongs(at)
            ));
        } else if theirs != release {
            errors.push(format!(
                "{name}: the release {release} waits on {}, whose milestone is {theirs}: that \
                 belongs in the release of its milestone",
                waited.name
            ));
        }
    }
}

/// The PR the guard of reserved ids judges: its base (`--base`, set in
/// CI, where a failure is an error) and its head.
pub use shuyi_crew::ids::Change as Pr;
pub use shuyi_crew::ids::NewId;

/// The ticket files of `local` (a checkout's) whose id the base's files
/// (`base`) don't carry over: the crate's [`shuyi_crew::ids::new_ids`]
/// over this repository's ticket files.
pub fn new_ids(local: &[String], base: &[String]) -> Vec<NewId> {
    let by_id = |paths: &[String]| {
        let mut found: BTreeMap<u32, Vec<String>> = BTreeMap::new();
        for path in paths {
            if let Some(id) = ids::file_id(path) {
                found.entry(id).or_default().push(path.clone());
            }
        }
        found
    };
    shuyi_crew::ids::new_ids(&by_id(local), &by_id(base))
}

/// The guard of reserved ids (ticket 0032), Shuyi Crew's own since ticket
/// 0034 ([`shuyi_crew::ids::Ids::check`]): each ticket file the PR adds
/// whose id is new to the base needs the ref
/// `refs/shuyi-crew/ids/ticket/NNNN` on `origin`, whose commit names the
/// PR's head; an id the base already has, or its history gave, is a
/// collision no ref clears.
///
/// With `pr.base` (CI) each failure is an error; without it (a local run),
/// each is a warning.
pub fn reservations(origin: &dyn Origin, pr: &Pr) -> Report {
    let kinds = [ids::kind()];
    let found = ids::Ids::new(origin, &kinds, ids::says()).check(pr);
    Report {
        errors: found.errors,
        warnings: found.warnings,
    }
}

/// The line in a ticket's Context that says it may start the moment the
/// PR that adds it lands (ticket 0079).
pub const READY_ON_LANDING: &str = "**Ready on landing:**";

/// Ticket 0079's checks of a PR, against the paths of its base's tree
/// (`base`, each from the repository's root, `tickets/open/0074-….md`):
///
/// - **A split's leftovers.** An open `status: todo` ticket the PR adds
///   (its id in neither `tickets/open/` nor `tickets/done/` on the base),
///   not `Parked:`, whose `blocked_by` names at least one blocker and
///   whose every blocker is this repository's id done on the base or
///   moved to `done/` by the PR, is ready the moment the PR lands. That
///   fails unless its Context has a [`READY_ON_LANDING`] line saying why.
/// - **Follow-ups that name what they leave.** Each ticket in `done/`
///   that isn't done on the base (moved there, or added there, by the PR)
///   has a `Follow-ups:` line whose every item starts with an id
///   (`NNNN`, a ticket in `open/` or `done/`; `engine#NNNN`;
///   `game#NNNN`), or that says `none`. A [`placeholder`] is refused:
///   nothing reads a done ticket's notes again (ticket 0135). Done
///   tickets already on the base aren't read.
///
/// A file or folder that can't be read is [`lint`]'s error, not this one's.
pub fn landing(tickets: &Path, base: &[String]) -> Vec<String> {
    let mut unread = Vec::new();
    let read = Folder::at(tickets).map_or_else(|_| Vec::new(), |at| read(&at, &mut unread));
    let on_base = |folder: &str| -> BTreeSet<String> {
        let prefix = format!("tickets/{folder}/");
        base.iter()
            .filter_map(|path| path.strip_prefix(&prefix))
            .filter(|file| !file.contains('/'))
            .filter_map(|file| file_number(file).map(str::to_owned))
            .collect()
    };
    let (base_open, base_done) = (on_base("open"), on_base("done"));
    let id_of = |t: &Ticket| t.file_number.clone().unwrap_or_default();
    // Done here and not on the base: what this PR finishes.
    let finished: BTreeSet<String> = read
        .iter()
        .filter(|t| t.done && !base_done.contains(&id_of(t)))
        .map(id_of)
        .collect();
    let written: BTreeSet<String> = read.iter().map(id_of).collect();
    let mut errors = Vec::new();
    for ticket in &read {
        let id = id_of(ticket);
        if ticket.done {
            if finished.contains(&id) {
                check_follow_ups(ticket, &written, &mut errors);
            }
            continue;
        }
        let field = |key: &str| ticket.fields.get(key).map_or("", String::as_str);
        let added = !base_open.contains(&id) && !base_done.contains(&id);
        if !added || field("status") != "todo" || field("title").starts_with("Parked:") {
            continue;
        }
        let Some(blockers) = list_items(field("blocked_by")) else {
            continue;
        };
        let all_done = !blockers.is_empty()
            && blockers
                .iter()
                .all(|b| base_done.contains(*b) || finished.contains(*b));
        if all_done && !context_has(&ticket.body, READY_ON_LANDING) {
            errors.push(format!(
                "{}: this pull request adds it, and it is ready the moment it lands: its every \
                 blocker ({}) is done on the base or moved to done/ here. Name what it really \
                 waits on in `blocked_by` (a ticket's id, or `engine#?<slug>`, `game#?<slug>` \
                 or `?<slug>` for one not yet written), or say why it may start at once on a \
                 `{READY_ON_LANDING}` line in its Context",
                ticket.name,
                blockers.join(", ")
            ));
        }
    }
    errors
}

/// The tickets a branch works, against the paths of its base's tree
/// (`base`, as [`landing`]'s): those in `done/` here and not there, and
/// those in progress whose file is among `changed`, the paths it changes.
///
/// # Errors
///
/// A ticket can't be read: which.
pub(crate) fn worked(
    tickets: &Path,
    base: &[String],
    changed: &[String],
) -> Result<Vec<Ticket>, String> {
    let mut unread = Vec::new();
    let read = read(&Folder::at(tickets)?, &mut unread);
    if let Some(first) = unread.into_iter().next() {
        return Err(first);
    }
    let was_done = |id: &str| {
        base.iter()
            .filter_map(|p| p.strip_prefix("tickets/done/"))
            .any(|file| file_number(file) == Some(id))
    };
    Ok(read
        .into_iter()
        .filter(|t| {
            let id = t.file_number.as_deref().unwrap_or_default();
            if t.done {
                return !was_done(id);
            }
            t.fields.get("status").is_some_and(|s| s == "in-progress")
                && changed.iter().any(|p| *p == format!("tickets/{}", t.name))
        })
        .collect())
}

/// Whether the body's `## Context` section has a line starting `prefix`
/// (after any list marker).
fn context_has(body: &str, prefix: &str) -> bool {
    body.lines()
        .skip_while(|line| line.trim() != "## Context")
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .any(|line| {
            line.trim_start_matches([' ', '\t', '-'])
                .starts_with(prefix)
        })
}

/// A finished ticket's `Follow-ups:` line names what it leaves: `none`,
/// or items that each start with the id of a written ticket (`written`
/// holds this repository's; another's is taken by its form). The line
/// runs to a blank line; its list ends at its first sentence's end, so a
/// sentence after the list isn't read as items ([`follow_up_items`]).
fn check_follow_ups(ticket: &Ticket, written: &BTreeSet<String>, errors: &mut Vec<String>) {
    let Some(text) = notes_line(&ticket.body, "Follow-ups:") else {
        // [`lint`] asks for the line.
        return;
    };
    if text
        .trim_start_matches(['`', '*', '_', ' '])
        .to_ascii_lowercase()
        .starts_with("none")
    {
        return;
    }
    for item in follow_up_items(&text) {
        let head = item.trim_start_matches(['`', '*', '_', '[']);
        let token: &str = head
            .split(|c: char| !(c.is_ascii_alphanumeric() || matches!(c, '#' | '?' | '-')))
            .next()
            .unwrap_or_default();
        let token = token.trim_end_matches('-');
        let name = &ticket.name;
        if placeholder(token).is_some() {
            errors.push(format!(
                "{name}: the Follow-ups item \"{item}\" is a placeholder, and nothing reads a \
                 done ticket's notes again: write the ticket with `write-ticket` and start the \
                 item with its id (for one Shuyi Engine or the game has yet to write, a ticket \
                 here `blocked_by` the placeholder)"
            ));
        } else if is_number(token) {
            if !written.contains(token) {
                errors.push(format!(
                    "{name}: the Follow-ups item \"{item}\" names {token}, no ticket in open/ or \
                     done/: write the ticket with `write-ticket` and start the item with its id"
                ));
            }
        } else if !["engine#", "game#"]
            .iter()
            .any(|prefix| token.strip_prefix(prefix).is_some_and(is_number))
        {
            errors.push(format!(
                "{name}: the Follow-ups item \"{item}\" names no ticket: start each item with its \
                 id (NNNN, engine#NNNN, game#NNNN), or write `Follow-ups: none`"
            ));
        }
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
