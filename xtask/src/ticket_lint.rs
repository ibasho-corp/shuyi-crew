//! The ticket lint: every ticket in `tickets/open/` and `tickets/done/`
//! has the frontmatter `tickets/README.md` lists, with a value from each
//! field's list, an `id` that is its file name's number and no other
//! file's, and `blocked_by` ids that exist. A `Parked:` title is
//! `status: blocked`, and a done ticket's completion notes have a
//! `Follow-ups:` line.
//!
//! An `engine#NNNN` blocker is checked against Shuyi Engine's open and
//! done tickets on GitHub ([`EngineTickets`]); when they can't be read
//! the run warns, naming the ids it couldn't check, and doesn't fail.
//! A `game#NNNN` is accepted by its form: the game is private.
//!
//! [`reservations`] is the guard of ticket 0032: a PR that adds a ticket
//! whose id is new needs that id reserved for it by `cargo xtask next-id`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::Command;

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

/// The fields whose value is one of a list, and that list.
const LISTS: [(&str, &[&str]); 4] = [
    ("type", &["feature", "infra", "decision", "bug", "research"]),
    ("effort", &["low", "medium", "high", "xhigh", "max"]),
    ("status", &["todo", "in-progress", "blocked", "done"]),
    ("nick_input", &["none", "decision", "setup", "sign-off"]),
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
        let mut numbers = BTreeSet::new();
        for folder in FOLDERS {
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
struct Ticket {
    /// Its path, from the tickets directory (`open/0001-….md`).
    name: String,
    /// The number its file name starts with, if it starts with one.
    file_number: Option<String>,
    /// Whether it is in `done/`.
    done: bool,
    /// Its frontmatter's fields.
    fields: BTreeMap<String, String>,
    /// The text after the frontmatter.
    body: String,
}

/// Lints the tickets under `tickets` (the folder that holds `open/` and
/// `done/`), checking `engine#` blockers against `engine`, which is read
/// only when a ticket names one.
pub fn lint(tickets: &Path, engine: &dyn EngineTickets) -> Report {
    let mut report = Report::default();
    let mut read = Vec::new();
    if !tickets.is_dir() {
        report
            .errors
            .push(format!("{}: no tickets folder there", tickets.display()));
        return report;
    }
    for folder in FOLDERS {
        let dir = tickets.join(folder);
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            // A folder git keeps no file in is an empty one.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                report
                    .errors
                    .push(format!("{}: can't be read: {e}", dir.display()));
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
                    Err(e) => report.errors.push(e),
                },
                Err(e) => report.errors.push(format!("{name}: can't be read: {e}")),
            }
        }
    }

    let mut by_id: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for ticket in &read {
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
    for ticket in &read {
        check_ticket(ticket, &by_id, &mut engine_ids, &mut report.errors);
    }
    check_engine_ids(&engine_ids, engine, &mut report);
    report
}

/// The PR the guard of reserved ids judges: its base and its head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pr {
    /// The base revision (`--base`): set in CI, where a failure is an
    /// error. Without it the base is where `HEAD` left `origin/main`, and
    /// each failure is a warning.
    pub base: Option<String>,
    /// The PR's head, `<owner>/<repo>:<branch>`, or why it can't be named.
    pub owner: Result<String, String>,
}

/// A ticket file whose id is new to the base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewId {
    /// Its id.
    pub id: u32,
    /// Its path, `tickets/open/0032-….md`.
    pub path: String,
    /// The base's file that already has this id, when one does: a
    /// collision no reservation clears.
    pub on_base: Option<String>,
    /// The file of the base's history that was given this id, since
    /// removed: an id is never reused, so no reservation clears it either.
    pub given_before: Option<String>,
}

/// The ticket files of `local` (a checkout's) whose id the base's files
/// (`base`) don't carry over. Ids are compared, not folders: a file of
/// the base's moved from `open/` to `done/` keeps its id, and a file
/// renamed within the PR (a new slug, the same id) is the base's file
/// still; a renamed file with a new id is checked by that new id. A
/// second file with an id the base has, beside the base's own, is new,
/// and collides with it.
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
    let file = |path: &str| path.rsplit_once('/').map_or(path, |(_, f)| f).to_owned();
    let on_base = by_id(base);
    let mut added = Vec::new();
    for (id, paths) in by_id(local) {
        let mut unmatched: Vec<String> = on_base
            .get(&id)
            .into_iter()
            .flatten()
            .map(|p| file(p))
            .collect();
        // First the files the base has by name, in either folder.
        let mut rest = Vec::new();
        for path in paths {
            match unmatched.iter().position(|f| *f == file(&path)) {
                Some(i) => {
                    unmatched.remove(i);
                }
                None => rest.push(path),
            }
        }
        // Then a base file of this id the PR renamed carries one of the rest.
        for path in rest {
            if unmatched.pop().is_some() {
                continue;
            }
            added.push(NewId {
                id,
                path,
                on_base: on_base.get(&id).and_then(|p| p.first()).cloned(),
                given_before: None,
            });
        }
    }
    added
}

/// The guard of reserved ids (ticket 0032): each ticket file the PR adds
/// whose id is new to the base needs the ref
/// `refs/shuyi-crew/ids/ticket/NNNN` on `origin`, whose commit names the
/// PR's head; an id the base already has is a collision no ref clears. So
/// an id picked by hand, or by a checkout that couldn't see another's open
/// PR, fails on the PR's first push, not as a conflict at its merge.
///
/// With `pr.base` (CI) each failure is an error, and refs that can't be
/// read fail the files they would have cleared; without it (a local run),
/// each is a warning.
pub fn reservations(origin: &dyn Origin, pr: &Pr) -> Report {
    let strict = pr.base.is_some();
    let mut problems = Vec::new();
    let mut report = Report::default();
    let rev = pr.base.clone().map_or_else(|| origin.merge_base(), Ok);
    let base = rev
        .as_ref()
        .map_err(Clone::clone)
        .and_then(|rev| origin.tree(rev));
    match (base, origin.local()) {
        (Ok(base), Ok(local)) => {
            let mut added = new_ids(&local, &base);
            if !added.is_empty() {
                // An id given before, since removed from the base (a
                // revert), is never given again, reserved or not.
                match rev.and_then(|rev| origin.history(&rev)) {
                    Ok(history) => {
                        let given = ids::ids(&history);
                        for n in added.iter_mut().filter(|n| n.on_base.is_none()) {
                            n.given_before = given.get(&n.id).cloned();
                        }
                    }
                    Err(e) => {
                        for n in added.iter().filter(|n| n.on_base.is_none()) {
                            problems.push(format!(
                                "{}: {} may have been given before: the base's history can't \
                                 be read ({e})",
                                n.path,
                                ids::label(n.id)
                            ));
                        }
                        added.retain(|n| n.on_base.is_some());
                    }
                }
                judge(origin, &pr.owner, &added, &mut problems);
            }
        }
        (Err(e), _) => problems.push(format!("reserved ids: the base can't be read ({e})")),
        (_, Err(e)) => problems.push(format!("reserved ids: the checkout can't be listed ({e})")),
    }
    if strict {
        report.errors = problems;
    } else {
        report.warnings = problems;
    }
    report
}

/// The guard over `added`, given the PR's head (`owner`): reads the refs
/// of the ids that need one.
fn judge(
    origin: &dyn Origin,
    owner: &Result<String, String>,
    added: &[NewId],
    problems: &mut Vec<String>,
) {
    let next_id = "take a new one with `cargo xtask next-id ticket` and renumber";
    let mut need = Vec::new();
    for n in added {
        match (&n.on_base, &n.given_before) {
            (Some(other), _) => problems.push(format!(
                "{}: {} is already the base's, {other}; {next_id}",
                n.path,
                ids::label(n.id)
            )),
            (None, Some(old)) => problems.push(format!(
                "{}: {} was given before ({old}, in the base's history), and an id is never \
                 reused; {next_id}",
                n.path,
                ids::label(n.id)
            )),
            (None, None) => need.push(n),
        }
    }
    if need.is_empty() {
        return;
    }
    let found = owner.as_ref().map_err(Clone::clone).and_then(|owner| {
        let refs = origin.reserved()?;
        let mut owners = BTreeMap::new();
        for n in &need {
            let name = ids::ref_name(n.id);
            if let Some(held) = refs.iter().find(|h| h.name == name) {
                owners.insert(name, origin.owner(held)?);
            }
        }
        Ok((owner.clone(), owners))
    });
    let (owner, owners) = match found {
        Ok(found) => found,
        Err(e) => {
            for n in need {
                problems.push(format!(
                    "{}: {} may not be reserved for this PR: the reservations can't be read \
                     ({e}); a re-run of the job retries",
                    n.path,
                    ids::label(n.id)
                ));
            }
            return;
        }
    };
    for n in need {
        let name = ids::ref_name(n.id);
        let label = ids::label(n.id);
        let path = &n.path;
        match owners.get(&name) {
            Some(Some(other)) if ids::same_owner(other, &owner) => {}
            Some(other) => problems.push(format!(
                "{path}: {label} is reserved for {} ({name}): it is another PR's id; {next_id}",
                other.as_deref().unwrap_or("no named owner")
            )),
            None => problems.push(format!(
                "{path}: {label} is new and not reserved for this PR ({owner}); run `cargo \
                 xtask next-id reserve ticket {:04}` from its branch, or, for a fork's PR, a \
                 maintainer runs `cargo xtask next-id reserve ticket {:04} --for {}` from a \
                 clone whose `origin` is this repository",
                n.id,
                n.id,
                ids::quoted(&owner)
            )),
        }
    }
}

/// Splits a ticket file into its frontmatter's fields and its body.
fn parse(name: &str, file: &str, done: bool, text: &str) -> Result<Ticket, String> {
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
fn file_number(file: &str) -> Option<&str> {
    ids::ticket_number(file)
}

/// A ticket number: four digits or more.
fn is_number(s: &str) -> bool {
    s.len() >= 4 && s.bytes().all(|b| b.is_ascii_digit())
}

/// The items of a flow list, `["0002", "engine#3758"]`, unquoted.
fn list_items(value: &str) -> Option<Vec<&str>> {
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

    if ticket.done && !has_follow_ups(&ticket.body) {
        errors.push(format!(
            "{name}: a done ticket's completion notes need a `Follow-ups:` line"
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
        if let Some(number) = item.strip_prefix("engine#")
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
                 engine#NNNN nor game#NNNN"
            ));
        }
    }
}

/// Whether the body's `## Completion notes` section has a line starting
/// `Follow-ups:` (after any list marker or emphasis).
fn has_follow_ups(body: &str) -> bool {
    body.lines()
        .skip_while(|line| line.trim() != "## Completion notes")
        .skip(1)
        .take_while(|line| !line.starts_with("## "))
        .any(|line| {
            line.trim_start_matches(|c: char| c.is_whitespace() || matches!(c, '-' | '*' | '_'))
                .starts_with("Follow-ups:")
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
