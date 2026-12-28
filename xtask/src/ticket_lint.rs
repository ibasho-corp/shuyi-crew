//! The ticket lint: every ticket in `tickets/open/` and `tickets/done/`
//! has the frontmatter `tickets/README.md` lists, with a value from each
//! field's list, an `id` that is its file name's number and no other
//! file's, and `blocked_by` ids that exist. A `Parked:` title is
//! `status: blocked`, a done ticket's completion notes have a
//! `Follow-ups:` line, and a done bug's a `Guard:` line (`AGENTS.md`
//! rule 14; `Guard: none, <why>` passes, as the lint doesn't read what
//! the line says). An open ticket's "Either order with B" clause has
//! its other half: an open B names it (ticket 0025).
//!
//! An `engine#NNNN` blocker is checked against Shuyi Engine's open and
//! done tickets on GitHub ([`EngineTickets`]); when they can't be read
//! the run warns, naming the ids it couldn't check, and doesn't fail.
//! A `game#NNNN` is accepted by its form: the game is private. A
//! blocker not yet a ticket is written `engine#?<slug>`, `game#?<slug>`
//! or `?<slug>` (ticket 0079, [`placeholder`]): accepted by its form,
//! and never done.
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
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

use crate::changelog;
use crate::ids::{self, Origin};

/// The fields every ticket's frontmatter has (`tickets/README.md`).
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

/// Whether Nick has declared 1.0. While it is `false`, no ticket names a
/// major release. It becomes `true` only in a pull request that cites
/// Nick's decision of 1.0 in `docs/decisions.md`.
pub const ONE_POINT_ZERO_DECLARED: bool = false;

/// The fields whose value is one of a list, and that list. `change` is
/// optional ([`Change::of`]).
const LISTS: [(&str, &[&str]); 5] = [
    ("type", &["feature", "infra", "decision", "bug", "research"]),
    // `shuyi-crew`'s own list, so every effort the lint accepts parses.
    ("effort", &shuyi_crew::roles::EFFORTS),
    ("status", &["todo", "in-progress", "blocked", "done"]),
    ("nick_input", &["none", "decision", "setup", "sign-off"]),
    ("change", &["fix", "feature", "breaking"]),
];

/// The ticket folders the lint reads, under the tickets directory.
const FOLDERS: [&str; 2] = ["open", "done"];

/// Where Shuyi Engine's ticket numbers come from.
pub trait EngineTickets {
    /// The numbers of Shuyi Engine's open and done tickets, or why they
    /// couldn't be read.
    fn numbers(&self) -> Result<BTreeSet<String>, String>;
}

/// Shuyi Engine's tickets on GitHub, read with the `gh` program from the
/// `main` branch of `ibasho-corp/shuyi-engine`.
///
/// It reads the git trees of `tickets/open` and `tickets/done`, not the
/// contents API, which lists at most 1000 files a folder.
pub struct GhEngineTickets {
    /// The program to run: `gh`, or another name in a test.
    pub program: String,
}

impl Default for GhEngineTickets {
    fn default() -> Self {
        Self {
            program: "gh".to_owned(),
        }
    }
}

impl EngineTickets for GhEngineTickets {
    fn numbers(&self) -> Result<BTreeSet<String>, String> {
        self.numbers_in(&FOLDERS)
    }
}

impl GhEngineTickets {
    /// The numbers of Shuyi Engine's tickets in `folders` of `tickets/`
    /// on its `main`.
    pub fn numbers_in(&self, folders: &[&str]) -> Result<BTreeSet<String>, String> {
        let mut numbers = BTreeSet::new();
        for folder in folders {
            let endpoint =
                format!("repos/ibasho-corp/shuyi-engine/git/trees/main:tickets/{folder}");
            let out = Command::new(&self.program)
                .args(["api", &endpoint, "--jq", ".truncated, (.tree[].path)"])
                .output()
                .map_err(|e| format!("`{}` didn't run: {e}", self.program))?;
            if !out.status.success() {
                return Err(format!(
                    "`{} api {endpoint}` failed: {}",
                    self.program,
                    String::from_utf8_lossy(&out.stderr).trim()
                ));
            }
            let stdout = String::from_utf8_lossy(&out.stdout);
            let mut lines = stdout.lines();
            match lines.next() {
                Some("false") => {}
                Some("true") => return Err(format!("the listing of {endpoint} was truncated")),
                _ => return Err(format!("`{endpoint}` answered no tree")),
            }
            numbers.extend(lines.filter_map(|name| file_number(name).map(str::to_owned)));
        }
        Ok(numbers)
    }
}

/// What the lint found: errors fail the run, warnings don't.
#[derive(Debug, Default)]
pub struct Report {
    /// Each problem, one line, naming its file.
    pub errors: Vec<String>,
    /// What couldn't be checked, and why.
    pub warnings: Vec<String>,
}

impl Report {
    /// Whether the run passes: no errors.
    pub fn passes(&self) -> bool {
        self.errors.is_empty()
    }
}

/// One ticket file, read.
pub(crate) struct Ticket {
    /// Its path, from the tickets directory (`open/0001-….md`).
    pub(crate) name: String,
    /// The number its file name starts with, if it starts with one.
    pub(crate) file_number: Option<String>,
    /// Whether it is in `done/`.
    pub(crate) done: bool,
    /// Its frontmatter's fields.
    pub(crate) fields: BTreeMap<String, String>,
    /// The text after the frontmatter.
    pub(crate) body: String,
}

/// Lints the tickets under `tickets` (the folder that holds `open/` and
/// `done/`), checking `engine#` blockers against `engine`, which is read
/// only when a ticket names one.
pub fn lint(tickets: &Path, engine: &dyn EngineTickets) -> Report {
    let mut report = Report::default();
    if !tickets.is_dir() {
        report
            .errors
            .push(format!("{}: no tickets folder there", tickets.display()));
        return report;
    }
    let read = read_tickets(tickets, &mut report.errors);
    lint_read(&read, engine, &mut report);
    report
}

/// The ticket files of `tickets/open/` and `tickets/done/`, read; each
/// file that can't be read or parsed is an error.
fn read_tickets(tickets: &Path, errors: &mut Vec<String>) -> Vec<Ticket> {
    let mut read = Vec::new();
    for folder in FOLDERS {
        let dir = tickets.join(folder);
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            // A folder git keeps no file in is an empty one.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                errors.push(format!("{}: can't be read: {e}", dir.display()));
                continue;
            }
        };
        let mut paths: Vec<PathBuf> = entries
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
            .collect();
        paths.sort();
        for path in paths {
            let file = path
                .file_name()
                .map_or_default(|f| f.to_string_lossy().into_owned());
            let name = format!("{folder}/{file}");
            match std::fs::read_to_string(&path) {
                Ok(text) => match parse(&name, &file, folder == "done", &text) {
                    Ok(ticket) => read.push(ticket),
                    Err(e) => errors.push(e),
                },
                Err(e) => errors.push(format!("{name}: can't be read: {e}")),
            }
        }
    }
    read
}

/// Finishes [`lint`] over the tickets read.
fn lint_read(read: &[Ticket], engine: &dyn EngineTickets, report: &mut Report) {
    let mut by_id: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for ticket in read {
        if let Some(id) = ticket.fields.get("id") {
            by_id.entry(id).or_default().push(&ticket.name);
        }
    }
    for (id, names) in &by_id {
        if names.len() > 1 {
            report
                .errors
                .push(format!("id \"{id}\" is held by {}", names.join(", ")));
        }
    }

    // engine# id -> the tickets it blocks.
    let mut engine_ids: BTreeMap<String, Vec<&str>> = BTreeMap::new();
    for ticket in read {
        check_ticket(ticket, &by_id, &mut engine_ids, &mut report.errors);
    }
    check_engine_ids(&engine_ids, engine, report);
    check_either_order(read, &mut report.errors);
    check_release_kinds(read, &mut report.errors);
    check_changelog_touches(read, &mut report.errors);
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
    /// the list, which [`check_ticket`] names.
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

/// The words that open a hand-off between two tickets, lower-cased.
const EITHER_ORDER: &str = "either order with ";

/// Ticket 0025: each open ticket's "Either order with B" clause has its
/// other half. Every id B of this repository that such a clause lists
/// and that is an open ticket must name the clause's ticket below its
/// frontmatter, so whichever of the two lands second knows what to do.
/// A done B, an unknown B and an `engine#` or `game#` id aren't checked.
/// What the two halves say isn't checked either: only that B names A.
fn check_either_order(read: &[Ticket], errors: &mut Vec<String>) {
    let by_id: BTreeMap<&str, &Ticket> = read
        .iter()
        .filter_map(|ticket| Some((ticket.fields.get("id")?.as_str(), ticket)))
        .collect();
    for ticket in read.iter().filter(|ticket| !ticket.done) {
        let Some(id) = ticket.fields.get("id") else {
            continue;
        };
        for other in either_order_ids(&ticket.body) {
            if other == *id {
                continue;
            }
            let Some(half) = by_id.get(other.as_str()) else {
                continue;
            };
            if !half.done && !names(&half.body, id) {
                errors.push(format!(
                    "{}: its \"Either order with {other}\" has no other half: {} doesn't \
                     name {id} below its frontmatter",
                    ticket.name, half.name
                ));
            }
        }
    }
}

/// This repository's ids that the "Either order with …" clauses of
/// `body` list, each once. The clause is found in any case, with each
/// run of whitespace, line breaks included, read as one space, since a
/// clause wraps; its list is `B`, `B and C` or `B, C and D`, each id
/// maybe in backticks or emphasis.
fn either_order_ids(body: &str) -> BTreeSet<String> {
    let text = body
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_ascii_lowercase();
    let mut found = BTreeSet::new();
    for (at, _) in text.match_indices(EITHER_ORDER) {
        let mut rest = &text[at + EITHER_ORDER.len()..];
        loop {
            let item = rest.trim_start_matches(['`', '*', '_']);
            let len = item
                .find(|c: char| !(c.is_ascii_alphanumeric() || c == '#'))
                .unwrap_or(item.len());
            let token = &item[..len];
            let foreign = ["engine#", "game#"]
                .iter()
                .any(|prefix| token.strip_prefix(prefix).is_some_and(is_number));
            if is_number(token) {
                found.insert(token.to_owned());
            } else if !foreign {
                break;
            }
            let after = item[len..].trim_start_matches(['`', '*', '_']);
            let Some(next) = [", and ", ", ", " and "]
                .iter()
                .find_map(|separator| after.strip_prefix(separator))
            else {
                break;
            };
            rest = next;
        }
    }
    found
}

/// Whether `text` names this repository's ticket `id`: the id with no
/// digit on either side, and not the number of an `engine#` or `game#`
/// id.
pub(crate) fn names(text: &str, id: &str) -> bool {
    text.match_indices(id).any(|(at, _)| {
        let before = &text[..at];
        let after = &text[at + id.len()..];
        !before.ends_with(|c: char| c.is_ascii_digit())
            && !after.starts_with(|c: char| c.is_ascii_digit())
            && !before.ends_with("engine#")
            && !before.ends_with("game#")
    })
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
/// A file that can't be read is [`lint`]'s error, not this one's.
pub fn landing(tickets: &Path, base: &[String]) -> Vec<String> {
    let mut unread = Vec::new();
    let read = read_tickets(tickets, &mut unread);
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
    let read = read_tickets(tickets, &mut unread);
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

/// The text of the completion notes' line starting `prefix`, after it,
/// with the lines that continue it up to a blank line, joined by spaces.
fn notes_line(body: &str, prefix: &str) -> Option<String> {
    let mut lines = body
        .lines()
        .skip_while(|line| line.trim() != "## Completion notes")
        .skip(1)
        .take_while(|line| !line.starts_with("## "));
    let first = lines.by_ref().find_map(|line| {
        line.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '*' | '_'))
            .strip_prefix(prefix)
            .map(str::to_owned)
    })?;
    let mut text = first;
    for line in lines.take_while(|line| !line.trim().is_empty()) {
        text.push(' ');
        text.push_str(line.trim());
    }
    Some(text.trim().to_owned())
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

/// Splits a ticket file into its frontmatter's fields and its body.
pub(crate) fn parse(name: &str, file: &str, done: bool, text: &str) -> Result<Ticket, String> {
    let mut lines = text.lines();
    if lines.next().map(str::trim_end) != Some("---") {
        return Err(format!("{name}: doesn't start with a `---` frontmatter"));
    }
    let mut fields = BTreeMap::new();
    let mut closed = false;
    for line in lines.by_ref() {
        if line.trim_end() == "---" {
            closed = true;
            break;
        }
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            return Err(format!(
                "{name}: frontmatter line `{line}` isn't `key: value`"
            ));
        };
        let key = key.trim();
        if fields
            .insert(key.to_owned(), unquote(value.trim()).to_owned())
            .is_some()
        {
            return Err(format!("{name}: field `{key}` is given twice"));
        }
    }
    if !closed {
        return Err(format!("{name}: its frontmatter has no closing `---`"));
    }
    Ok(Ticket {
        name: name.to_owned(),
        file_number: file_number(file).map(str::to_owned),
        done,
        fields,
        body: lines.collect::<Vec<_>>().join("\n"),
    })
}

/// A YAML scalar without its quotes.
fn unquote(value: &str) -> &str {
    for quote in ['"', '\''] {
        if let Some(inner) = value
            .strip_prefix(quote)
            .and_then(|v| v.strip_suffix(quote))
        {
            return inner;
        }
    }
    value
}

/// The number a ticket file name starts with: `0001` of `0001-….md`.
pub(crate) fn file_number(file: &str) -> Option<&str> {
    ids::ticket_number(file)
}

/// A ticket number: four digits or more.
pub(crate) fn is_number(s: &str) -> bool {
    s.len() >= 4 && s.bytes().all(|b| b.is_ascii_digit())
}

/// The items of a flow list, `["0002", "engine#3758"]`, unquoted.
pub(crate) fn list_items(value: &str) -> Option<Vec<&str>> {
    let inner = value.strip_prefix('[')?.strip_suffix(']')?.trim();
    if inner.is_empty() {
        return Some(Vec::new());
    }
    Some(inner.split(',').map(|item| unquote(item.trim())).collect())
}

/// Whether `s` is a date written `YYYY-MM-DD`.
fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        })
}

/// One ticket's own checks; collects its `engine#` blockers.
fn check_ticket<'a>(
    ticket: &'a Ticket,
    by_id: &BTreeMap<&str, Vec<&str>>,
    engine_ids: &mut BTreeMap<String, Vec<&'a str>>,
    errors: &mut Vec<String>,
) {
    let name = &ticket.name;
    let field = |key: &str| ticket.fields.get(key).map(String::as_str);

    for key in FIELDS {
        if field(key).is_none() {
            errors.push(format!("{name}: frontmatter field `{key}` is missing"));
        }
    }
    for (key, list) in LISTS {
        if let Some(value) = field(key)
            && !list.contains(&value)
        {
            errors.push(format!(
                "{name}: `{key}: {value}` isn't one of {}",
                list.join(", ")
            ));
        }
    }
    for key in ["title", "milestone", "model"] {
        if field(key) == Some("") {
            errors.push(format!("{name}: `{key}` is empty"));
        }
    }
    if let Some(completed) = field("completed")
        && !completed.is_empty()
        && !is_date(completed)
    {
        errors.push(format!(
            "{name}: `completed: {completed}` isn't empty or YYYY-MM-DD"
        ));
    }

    match (&ticket.file_number, field("id")) {
        (None, _) => errors.push(format!(
            "{name}: the file name doesn't start with a ticket number (`NNNN-slug.md`)"
        )),
        (Some(number), Some(id)) if id != number => errors.push(format!(
            "{name}: `id: \"{id}\"` isn't its file name's number, {number}"
        )),
        _ => {}
    }

    if let Some(title) = field("title")
        && title.starts_with("Parked:")
        && field("status") != Some("blocked")
    {
        errors.push(format!(
            "{name}: a `Parked:` title needs `status: blocked`, not `status: {}`",
            field("status").unwrap_or("")
        ));
    }

    if let Some(blocked_by) = field("blocked_by") {
        check_blockers(name, blocked_by, by_id, engine_ids, errors);
    }

    if ticket.done && !has_notes_line(&ticket.body, "Follow-ups:") {
        errors.push(format!(
            "{name}: a done ticket's completion notes need a `Follow-ups:` line"
        ));
    }
    // `AGENTS.md` rule 14: a fixed bug names its guard (ticket 0023).
    if ticket.done && field("type") == Some("bug") && !has_notes_line(&ticket.body, "Guard:") {
        errors.push(format!(
            "{name}: a done bug's completion notes need a `Guard:` line \
             (`Guard: none, <why>` when there is none)"
        ));
    }
}

/// A ticket's `blocked_by` ids: this repository's, `engine#` or `game#`.
fn check_blockers<'a>(
    name: &'a str,
    blocked_by: &str,
    by_id: &BTreeMap<&str, Vec<&str>>,
    engine_ids: &mut BTreeMap<String, Vec<&'a str>>,
    errors: &mut Vec<String>,
) {
    let Some(items) = list_items(blocked_by) else {
        errors.push(format!(
            "{name}: `blocked_by: {blocked_by}` isn't a list like `[\"0002\", \"engine#3758\"]`"
        ));
        return;
    };
    for item in items {
        if item.contains('?') {
            if placeholder(item).is_none() {
                errors.push(format!(
                    "{name}: blocked_by \"{item}\" isn't a blocker not yet a ticket: write \
                     `engine#?<slug>`, `game#?<slug>` or `?<slug>`, the slug lowercase words \
                     joined by hyphens"
                ));
            }
        } else if let Some(number) = item.strip_prefix("engine#")
            && is_number(number)
        {
            engine_ids.entry(number.to_owned()).or_default().push(name);
        } else if item.strip_prefix("game#").is_some_and(is_number) {
            // The game is private: its ids are accepted by form.
        } else if is_number(item) {
            if !by_id.contains_key(item) {
                errors.push(format!(
                    "{name}: blocked_by \"{item}\" is no ticket in open/ or done/"
                ));
            }
        } else {
            errors.push(format!(
                "{name}: blocked_by \"{item}\" is neither this repository's NNNN, \
                 engine#NNNN, game#NNNN nor a ticket not yet written (`engine#?<slug>`, \
                 `game#?<slug>`, `?<slug>`)"
            ));
        }
    }
}

/// The slug of a blocker not yet a ticket (ticket 0079): `graph-command`
/// of `engine#?graph-command`, `game#?<slug>` or `?<slug>`, the slug
/// lowercase words (letters and digits) joined by hyphens. `None` for
/// anything else. Such a blocker is never done: when its ticket is
/// written, its id replaces it.
pub fn placeholder(item: &str) -> Option<&str> {
    let rest = ["engine#", "game#"]
        .iter()
        .find_map(|prefix| item.strip_prefix(prefix))
        .unwrap_or(item);
    let slug = rest.strip_prefix('?')?;
    let word = |w: &str| {
        !w.is_empty()
            && w.bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit())
    };
    slug.split('-').all(word).then_some(slug)
}

/// Whether the body's `## Completion notes` section has a line starting
/// `prefix`, such as `Follow-ups:` (after any list marker or emphasis).
fn has_notes_line(body: &str, prefix: &str) -> bool {
    body.lines()
        .skip_while(|line| line.trim() != "## Completion notes")
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .any(|line| {
            line.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '*' | '_'))
                .starts_with(prefix)
        })
}

/// Checks the `engine#` blockers against Shuyi Engine's tickets: an
/// unknown id is an error; tickets that can't be read are a warning.
fn check_engine_ids(
    engine_ids: &BTreeMap<String, Vec<&str>>,
    engine: &dyn EngineTickets,
    report: &mut Report,
) {
    if engine_ids.is_empty() {
        return;
    }
    match engine.numbers() {
        Ok(known) => {
            for (id, names) in engine_ids {
                if !known.contains(id) {
                    report.errors.push(format!(
                        "{}: blocked_by \"engine#{id}\" is no ticket of Shuyi Engine",
                        names.join(", ")
                    ));
                }
            }
        }
        Err(why) => {
            let mut warning =
                format!("Shuyi Engine's tickets couldn't be read ({why}); unchecked:");
            for id in engine_ids.keys() {
                let _ = write!(warning, " engine#{id}");
            }
            report.warnings.push(warning);
        }
    }
}
