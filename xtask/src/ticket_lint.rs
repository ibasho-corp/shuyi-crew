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
//! [`landing`] and [`pull_request`] are Shuyi Crew's checks of what a PR
//! does to its tickets (ticket 0272), by the same section.

use std::collections::BTreeMap;
use std::path::Path;

use shuyi_crew::tickets::lint::{Report, Siblings, read};
use shuyi_crew::tickets::pull_request::{self, Base, Change as Changed, Named};
use shuyi_crew::tickets::{Folder, Rules, Ticket, file_number, list_items, of_project};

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

pub use shuyi_crew::tickets::pull_request::READY_ON_LANDING;

/// What a pull request adds and finishes, against the paths of its base's
/// tree (`base`, each from the repository's root): Shuyi Crew's
/// `ready_on_landing` (ticket 0079) and `written_follow_ups` (ticket 0135),
/// by this repository's rules.
///
/// A file or folder that can't be read is [`lint`]'s error, not this one's.
pub fn landing(tickets: &Path, base: &[String]) -> Vec<String> {
    let Ok((rules, read)) = ruled(tickets) else {
        return Vec::new();
    };
    pull_request::landing(&read, &rules, &Base::of(base, &rules.folder))
}

/// Whether the pull request `named`, of the repository `root` against the
/// revision `base`, does with its tickets what its title and branch say
/// (ticket 0272).
pub fn pull_request(root: &Path, tickets: &Path, base: &str, named: Named<'_>) -> Report {
    let checked = ruled(tickets).and_then(|(rules, read)| {
        let change = Changed::since(root, base, &rules)?;
        Ok(pull_request::check(&read, &rules, &change, named))
    });
    checked.unwrap_or_else(|e| Report {
        errors: vec![format!("what the pull request does can't be told: {e}")],
        ..Report::default()
    })
}

/// This repository's rules, and the tickets that can be read.
fn ruled(tickets: &Path) -> Result<(Rules, Vec<Ticket>), String> {
    let read = read(&Folder::at(tickets)?, &mut Vec::new());
    Ok((rules()?, read))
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
