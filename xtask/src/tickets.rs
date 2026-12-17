//! This repository's answers to Shuyi Crew (ticket 0022): the commands
//! its `shuyi-crew.ron` names, so `shuyi-crew plan` plans its own tickets.
//!
//! - [`ready`]: the ready tickets, by `tickets/README.md`'s *Blockers*.
//! - [`footprint`]: a ticket's `**Touches:**` paths, each mapped through
//!   [`RESOURCES`].
//! - [`resources`]: which of [`RESOURCES`] some paths write.
//! - [`peers`]: which other sessions a session tells what it starts on
//!   (ticket 0065), the interim copy of Shuyi Engine's that 0066 replaces.
//!
//! A ticket's footprint is its writer's estimate, read from the
//! `**Touches:**` line of its Scope: the files, folders or globs it
//! expects to change, each in backticks. A ticket without the line has
//! an empty footprint, with a warning.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};

use crate::ticket_lint::{self, Ticket};

pub mod peers;

/// The line `tickets ready` prints when no ticket is ready: the
/// `items_none` of this repository's `shuyi-crew.ron`.
pub const NONE_READY: &str = "No ticket is ready.";

/// One of this repository's shared resources: the paths two tickets can't
/// both change at once without a conflict a merge doesn't resolve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Resource {
    /// Its id, as a footprint and a claim name it.
    pub id: &'static str,
    /// Its plain name, for a refusal's text.
    pub label: &'static str,
    /// The paths that are it.
    pub paths: &'static [&'static str],
}

/// The exclusive resources: each a closed enum and the schema generated
/// from it, which two tickets adding a variant each both rewrite. Every
/// other path is its own resource, `Ordinary`.
pub const RESOURCES: [Resource; 2] = [
    Resource {
        id: "journal-schema",
        label: "the journal's event kinds and their schema",
        paths: &[
            "crates/shuyi-crew/src/store.rs",
            "crates/shuyi-crew/schemas/journal-event.v1.json",
        ],
    },
    Resource {
        id: "plan-schema",
        label: "the planner's why codes and the plan schema",
        paths: &[
            "crates/shuyi-crew-plan/src/model.rs",
            "docs/schemas/plan.v1.json",
        ],
    },
];

/// Where Shuyi Engine's done tickets come from.
pub trait EngineDone {
    /// The numbers of the tickets in Shuyi Engine's `tickets/done/` on its
    /// `main`, or why they couldn't be read.
    fn done(&self) -> Result<BTreeSet<String>, String>;
}

impl EngineDone for ticket_lint::GhEngineTickets {
    fn done(&self) -> Result<BTreeSet<String>, String> {
        self.numbers_in(&["done"])
    }
}

/// What a command found: its answer, and warnings for standard error.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Answer<T> {
    /// The answer.
    pub value: T,
    /// What it couldn't read or check, one line each.
    pub warnings: Vec<String>,
}

/// The tickets of `tickets/open/` and `tickets/done/`, by id.
fn read_all(tickets: &Path) -> Result<BTreeMap<String, Ticket>, String> {
    let mut all = BTreeMap::new();
    for folder in ["open", "done"] {
        let dir = tickets.join(folder);
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{}: can't be read: {e}", dir.display())),
        };
        for entry in entries {
            let path = entry
                .map_err(|e| format!("{}: can't be read: {e}", dir.display()))?
                .path();
            if path.extension().is_none_or(|ext| ext != "md") {
                continue;
            }
            let file = path
                .file_name()
                .map_or_default(|f| f.to_string_lossy().into_owned());
            let name = format!("{folder}/{file}");
            let text = std::fs::read_to_string(&path)
                .map_err(|e| format!("{name}: can't be read: {e}"))?;
            let ticket = ticket_lint::parse(&name, &file, folder == "done", &text)?;
            let Some(id) = ticket.file_number.clone() else {
                continue;
            };
            all.insert(id, ticket);
        }
    }
    Ok(all)
}

/// The ready tickets under `tickets`, each `(id, title)`, by id: `status:
/// todo`, not `Parked:`, and every blocker done (this repository's in
/// `done/`, an `engine#` in Shuyi Engine's `tickets/done/`, read from
/// `engine` only when a ticket otherwise ready names one). A blocker that
/// can't be checked (Shuyi Engine unreadable, a private `game#`) leaves
/// its ticket not ready, with a warning.
pub fn ready(
    tickets: &Path,
    engine: &dyn EngineDone,
) -> Result<Answer<Vec<(String, String)>>, String> {
    let all = read_all(tickets)?;
    let mut warnings = Vec::new();
    let mut engine_done: Option<Result<BTreeSet<String>, String>> = None;
    let mut value = Vec::new();
    for (id, ticket) in &all {
        let field = |key: &str| ticket.fields.get(key).map_or("", String::as_str);
        if ticket.done || field("status") != "todo" || field("title").starts_with("Parked:") {
            continue;
        }
        let Some(blockers) = ticket_lint::list_items(field("blocked_by")) else {
            warnings.push(format!(
                "{}: `blocked_by` isn't a list: not ready",
                ticket.name
            ));
            continue;
        };
        let mut is_ready = true;
        for blocker in blockers {
            let done = if let Some(number) = blocker.strip_prefix("engine#") {
                let known = engine_done.get_or_insert_with(|| engine.done());
                match known {
                    Ok(done) => done.contains(number),
                    Err(why) => {
                        warnings.push(format!(
                            "{id} isn't ready: its blocker {blocker} can't be checked \
                             (Shuyi Engine's tickets couldn't be read: {why})"
                        ));
                        false
                    }
                }
            } else if ticket_lint::is_number(blocker) {
                all.get(blocker).is_some_and(|b| b.done)
            } else {
                warnings.push(format!(
                    "{id} isn't ready: its blocker {blocker} can't be checked here"
                ));
                false
            };
            is_ready &= done;
        }
        if is_ready {
            value.push((id.clone(), field("title").replace("\\\"", "\"")));
        }
    }
    Ok(Answer { value, warnings })
}

/// The paths of a ticket body's `**Touches:**` line, each in backticks,
/// the line and the lines that continue it (up to a blank line, a list
/// item or another bold label); `None` when the body has no such line.
pub fn touches(body: &str) -> Option<Vec<String>> {
    let mut lines = body.lines();
    let first = lines.by_ref().find_map(|line| {
        line.trim_start()
            .trim_start_matches(['-', '*', ' '])
            .strip_prefix("Touches:**")
            .map(str::to_owned)
    })?;
    let mut text = first;
    for line in lines {
        let trimmed = line.trim();
        if trimmed.is_empty()
            || trimmed.starts_with("- ")
            || trimmed.starts_with("**")
            || trimmed.starts_with('#')
        {
            break;
        }
        text.push(' ');
        text.push_str(trimmed);
    }
    Some(
        text.split('`')
            .skip(1)
            .step_by(2)
            .map(str::trim)
            .filter(|p| !p.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}

/// Whether `path` (a file, a folder ending `/`, or a glob) and `other` (a
/// file) can be the same file.
fn covers(path: &str, other: &str) -> bool {
    if path.ends_with('/') {
        return other.starts_with(path);
    }
    path == other || shuyi_crew_plan::glob_matches(path, other)
}

/// Whether two paths of footprints (files, folders or globs) can name one
/// file: each one's literal start is a prefix of the other's, or one
/// matches the other. An estimate, as the paths are.
pub fn overlap(a: &str, b: &str) -> bool {
    let literal = |p: &str| -> String { p.split('*').next().unwrap_or_default().to_owned() };
    if !a.contains('*') && !b.contains('*') {
        return covers(a, b) || covers(b, a);
    }
    let (la, lb) = (literal(a), literal(b));
    covers(a, b) || covers(b, a) || la.starts_with(&lb) || lb.starts_with(&la)
}

/// The resources of [`RESOURCES`] one of `paths` writes: a path that is
/// one of a resource's paths, or a folder or glob that covers one.
fn resources_of<'a>(paths: impl IntoIterator<Item = &'a str>) -> Vec<(Resource, Vec<String>)> {
    let paths: Vec<&str> = paths.into_iter().collect();
    RESOURCES
        .iter()
        .filter_map(|r| {
            let hits: Vec<String> = paths
                .iter()
                .filter(|p| r.paths.iter().any(|rp| covers(p, rp)))
                .map(|p| (*p).to_owned())
                .collect();
            (!hits.is_empty()).then_some((*r, hits))
        })
        .collect()
}

/// The footprint of ticket `id` under `tickets` (footprint v1,
/// `docs/shuyi-crew-ron.md`): its `**Touches:**` paths, each `planned`
/// when no file or folder is there yet in `root` (a glob never is), and
/// the [`RESOURCES`] they write, `Exclusive`. A ticket with no line has an
/// empty footprint and a warning.
pub fn footprint(tickets: &Path, root: &Path, id: &str) -> Result<Answer<Value>, String> {
    let all = read_all(tickets)?;
    let ticket = all
        .get(id)
        .ok_or_else(|| format!("no ticket {id} in {}", tickets.display()))?;
    let mut warnings = Vec::new();
    let paths = touches(&ticket.body).unwrap_or_else(|| {
        warnings.push(format!(
            "{} has no `**Touches:**` line: its footprint is empty",
            ticket.name
        ));
        Vec::new()
    });
    let path_entries: Vec<Value> = paths
        .iter()
        .map(|p| {
            let planned = !p.contains('*') && !root.join(p.trim_end_matches('/')).exists();
            json!({"path": p, "planned": planned, "reasons": ["touches"]})
        })
        .collect();
    let resources: Vec<Value> = resources_of(paths.iter().map(String::as_str))
        .into_iter()
        .map(|(r, hits)| {
            json!({
                "id": r.id,
                "kind": "Exclusive",
                "reasons": hits.iter().map(|h| format!("touches {h}")).collect::<Vec<_>>(),
            })
        })
        .collect();
    Ok(Answer {
        value: json!({
            "schema": "shuyi-crew-tickets/footprint/v1",
            "ticket": id,
            "paths": path_entries,
            "resources": resources,
        }),
        warnings,
    })
}

/// The resources `paths` write, as `commands.resources` answers
/// (`docs/shuyi-crew-ron.md`): each of [`RESOURCES`] one of them is,
/// exclusive, with those paths. A path in none is its own resource, which
/// the answer leaves out.
pub fn resources(paths: &[String]) -> Value {
    let found: Vec<Value> = resources_of(paths.iter().map(String::as_str))
        .into_iter()
        .map(|(r, hits)| json!({"id": r.id, "exclusive": true, "paths": hits, "label": r.label}))
        .collect();
    json!({ "resources": found })
}

/// Which of `others` (the tickets of the `t<NNNN>-*` branches in
/// flight) ticket `id`'s `**Touches:**` overlap, each with why: two paths
/// that can name one file ([`overlap`]), or a resource of [`RESOURCES`]
/// both write. A ticket without the line overlaps nothing.
pub fn overlaps(
    tickets: &Path,
    id: &str,
    others: &[String],
) -> Result<Vec<(String, String)>, String> {
    let all = read_all(tickets)?;
    let touched = |id: &str| -> Vec<String> {
        all.get(id)
            .and_then(|t| touches(&t.body))
            .unwrap_or_default()
    };
    let ids_of = |paths: &[String]| -> BTreeSet<&'static str> {
        resources_of(paths.iter().map(String::as_str))
            .into_iter()
            .map(|(r, _)| r.id)
            .collect()
    };
    let mine = touched(id);
    let my_resources = ids_of(&mine);
    let mut found = Vec::new();
    for other in others.iter().filter(|o| o.as_str() != id) {
        let theirs = touched(other);
        let shared = mine
            .iter()
            .flat_map(|a| theirs.iter().map(move |b| (a, b)))
            .find(|(a, b)| overlap(a, b));
        if let Some((a, b)) = shared {
            let why = if a == b {
                format!("both touch {a}")
            } else {
                format!("{a} and {b} overlap")
            };
            found.push((other.clone(), why));
        } else if let Some(r) = ids_of(&theirs).intersection(&my_resources).next() {
            found.push((other.clone(), format!("both write {r} (exclusive)")));
        }
    }
    Ok(found)
}
