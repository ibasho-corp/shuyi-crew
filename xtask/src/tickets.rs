//! This repository's answers to Shuyi Crew (ticket 0022): the commands
//! its `shuyi-crew.ron` names, so `shuyi-crew plan` plans its own tickets.
//!
//! - [`ready`]: the ready tickets, by `tickets/README.md`'s *Blockers*.
//! - [`graph`]: every open ticket, ready or not, as `graph` v1 (ticket
//!   0075): what it waits for, what it needs of Nick, whether it is parked.
//! - [`footprint`]: a ticket's `**Touches:**` paths, each mapped through
//!   [`RESOURCES`].
//! - [`item`]: a ticket's text and its acceptance boxes, as `item` v1
//!   (ticket 0150), for `shuyi-crew context`.
//! - [`done`]: the tickets done on `origin/main`, for `shuyi-crew watch
//!   --fetch` (ticket 0147).
//! - [`resources`]: which of [`RESOURCES`] some paths write.
//! - [`sessions`]: which ticket each of the harness's sessions works, and
//!   whether it is done, for `shuyi-crew announce` (ticket 0066).
//! - [`wait`]: `wait-landed`, which returns when named tickets land or
//!   are dropped, for a session that waits on an overlap (ticket 0076),
//!   and `watch-own`, a session's watch on its own pull request (0113).
//! - [`mod@ready`]: `pr-ready`, whether a branch's pull request can be
//!   merged now, for `shuyi-crew pr` (ticket 0185).
//! - [`hosted`]: `pr-state`, `pr-wait` and `landed`, for the course's
//!   watcher and `step` (ticket 0134).
//!
//! A ticket's footprint is its writer's estimate, read from the
//! `**Touches:**` line of its Scope: the files, folders or globs it
//! expects to change, each in backticks. A ticket without the line has
//! an empty footprint, with a warning.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use serde_json::{Value, json};

use crate::ticket::Hold;
use crate::ticket_lint::{self, Ticket};

pub mod feedback;
pub mod hosted;
pub mod ready;
pub mod sessions;
mod shipping;
pub mod wait;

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

/// The tickets in `tickets/done/` on `origin/main`, as last fetched, by id:
/// never the worktree's, where a branch has moved its own already.
///
/// # Errors
///
/// `git` failed: why.
pub fn done(root: &Path, runner: &dyn sessions::Runner) -> Result<Vec<String>, String> {
    let args = [
        "ls-tree",
        "-r",
        "--name-only",
        "origin/main",
        "--",
        "tickets/done",
    ];
    let tree = wait::git(runner, root, &args)?;
    Ok(sessions::Tickets::from_tree(&tree)
        .done
        .into_iter()
        .collect())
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

/// Shuyi Engine's done tickets, read once and only when a blocker asks.
struct EngineCache<'a> {
    engine: &'a dyn EngineDone,
    done: Option<Result<BTreeSet<String>, String>>,
}

impl<'a> EngineCache<'a> {
    fn new(engine: &'a dyn EngineDone) -> Self {
        Self { engine, done: None }
    }

    /// Whether `blocker` of ticket `id` is done, by `tickets/README.md`'s
    /// *Blockers*: this repository's id in `done/`, an `engine#` in Shuyi
    /// Engine's `tickets/done/`. A blocker not yet a ticket
    /// ([`ticket_lint::placeholder`]) is never done. A blocker that can't
    /// be checked (Shuyi Engine unreadable, a private `game#`) isn't done,
    /// with a warning.
    fn is_done(
        &mut self,
        all: &BTreeMap<String, Ticket>,
        id: &str,
        blocker: &str,
        warnings: &mut Vec<String>,
    ) -> bool {
        if ticket_lint::placeholder(blocker).is_some() {
            false
        } else if let Some(number) = blocker.strip_prefix("engine#") {
            let engine = self.engine;
            match self.done.get_or_insert_with(|| engine.done()) {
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
        }
    }
}

/// A ticket's title as it reads, its frontmatter's `\"` unescaped.
fn title_of(ticket: &Ticket) -> String {
    ticket
        .fields
        .get("title")
        .map_or("", String::as_str)
        .replace("\\\"", "\"")
}

/// The ready tickets under `tickets`, each `(id, title)`, by id: `status:
/// todo`, not `Parked:`, and every blocker done (this repository's in
/// `done/`, an `engine#` in Shuyi Engine's `tickets/done/`, read from
/// `engine` only when a ticket otherwise ready names one; one not yet a
/// ticket, `engine#?<slug>`, never). A blocker that
/// can't be checked (Shuyi Engine unreadable, a private `game#`) leaves
/// its ticket not ready, with a warning. A ticket in `held` (another
/// session has taken it: [`crate::ticket::holds`]) isn't ready either.
pub fn ready(
    tickets: &Path,
    engine: &dyn EngineDone,
    held: &BTreeMap<String, Hold>,
) -> Result<Answer<Vec<(String, String)>>, String> {
    let all = read_all(tickets)?;
    let mut warnings = Vec::new();
    let mut engine = EngineCache::new(engine);
    let mut value = Vec::new();
    for (id, ticket) in &all {
        let field = |key: &str| ticket.fields.get(key).map_or("", String::as_str);
        if ticket.done
            || field("status") != "todo"
            || field("title").starts_with("Parked:")
            || held.contains_key(id)
        {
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
            is_ready &= engine.is_done(&all, id, blocker, &mut warnings);
        }
        if is_ready {
            value.push((id.clone(), title_of(ticket)));
        }
    }
    Ok(Answer { value, warnings })
}

/// Every open ticket under `tickets`, ready or not, as `graph` v1
/// (`docs/shuyi-crew-ron.md`, *The graph JSON*), by id: its `title` and
/// `milestone`; `waits_for`, its `blocked_by` ids not done (as [`ready`]
/// reads them: an `engine#` id is checked on Shuyi Engine, one that can't
/// be checked waits, with a warning); `human`, its `nick_input` when not
/// `none`; `parked`, a `Parked:` title; and `reason` for a ticket not
/// parked that another session has taken (in `held`: `taken:
/// origin/<branch>` or `in review: #<n>`), else one `in progress` or
/// `status: blocked`, else one that waits on a ticket not yet written,
/// `waits on <slug>, not yet a ticket` (ticket 0079; the placeholder is in
/// `waits_for` too).
pub fn graph(
    tickets: &Path,
    engine: &dyn EngineDone,
    held: &BTreeMap<String, Hold>,
    on_main: &Result<Vec<String>, String>,
) -> Result<Answer<Value>, String> {
    let all = read_all(tickets)?;
    let mut finished = BTreeSet::new();
    for (id, _) in all
        .iter()
        .filter(|(_, t)| t.done && t.fields.get("nick_input").is_some_and(|n| n == "sign-off"))
    {
        // Never told by a guess: a sign-off would be skipped.
        let on_main = on_main.as_ref().map_err(|e| {
            format!("whether {id}, a sign-off ticket, is on `main` can't be read: {e}")
        })?;
        if !on_main.contains(id) {
            finished.insert(id);
        }
    }
    let mut warnings = Vec::new();
    let mut engine = EngineCache::new(engine);
    let mut items = Vec::new();
    for (id, ticket) in all
        .iter()
        .filter(|(id, t)| !t.done || finished.contains(id))
    {
        let field = |key: &str| ticket.fields.get(key).map_or("", String::as_str);
        let title = title_of(ticket);
        let mut item = serde_json::Map::new();
        item.insert("id".into(), json!(id));
        item.insert("title".into(), json!(title));
        if !field("milestone").is_empty() {
            item.insert("milestone".into(), json!(field("milestone")));
        }
        let waits_for: Vec<&str> =
            if let Some(blockers) = ticket_lint::list_items(field("blocked_by")) {
                blockers
                    .into_iter()
                    .filter(|b| !engine.is_done(&all, id, b, &mut warnings))
                    .collect()
            } else {
                warnings.push(format!(
                    "{}: `blocked_by` isn't a list: it waits for nothing here",
                    ticket.name
                ));
                Vec::new()
            };
        if !waits_for.is_empty() {
            item.insert("waits_for".into(), json!(waits_for));
        }
        match field("nick_input") {
            "" | "none" => {}
            need @ ("decision" | "setup" | "sign-off") => {
                item.insert("human".into(), json!(need));
            }
            other => warnings.push(format!(
                "{}: `nick_input: {other}` isn't none, decision, setup or sign-off: \
                 read as none",
                ticket.name
            )),
        }
        let parked = title.starts_with("Parked:");
        if parked {
            item.insert("parked".into(), json!(true));
        }
        let unwritten = waits_for
            .iter()
            .find_map(|b| ticket_lint::placeholder(b))
            .map(|slug| format!("waits on {slug}, not yet a ticket"));
        let reason = match (held.get(id), field("status")) {
            _ if ticket.done => Some("done here, not on `main` yet".to_owned()),
            (Some(taken), _) if !parked => Some(taken.reason()),
            (_, "in-progress") => Some("in progress".to_owned()),
            (_, "blocked") if !parked => Some("status: blocked".to_owned()),
            _ if !parked => unwritten,
            _ => None,
        };
        if let Some(reason) = reason {
            item.insert("reason".into(), json!(reason));
        }
        // How `shuyi-crew step` starts it (ticket 0102): the branch `ticket
        // start` names, and the launch's model, effort and slots.
        if let Some(branch) = branch_of(ticket, id) {
            item.insert("branch".into(), json!(branch));
        }
        for key in ["model", "effort"] {
            if !field(key).is_empty() {
                item.insert(key.into(), json!(field(key)));
            }
        }
        if let Ok(agents) = field("agents").parse::<u32>()
            && agents > 0
        {
            item.insert("agents".into(), json!(agents));
        }
        items.push(Value::Object(item));
    }
    Ok(Answer {
        value: json!({ "items": items }),
        warnings,
    })
}

/// The branch `cargo xtask ticket start` names for ticket `id`:
/// `t<NNNN>-<slug>`, the slug its file's name after `NNNN-` (ticket 0102).
fn branch_of(ticket: &Ticket, id: &str) -> Option<String> {
    let file = ticket.name.rsplit(['/', '\\']).next()?;
    let slug = file.strip_suffix(".md")?.strip_prefix(&format!("{id}-"))?;
    (!slug.is_empty()).then(|| format!("t{id}-{slug}"))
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

/// The sections of a ticket's body that [`item`] gives as its text.
const ITEM_SECTIONS: &[&str] = &["Context", "Scope", "Implementation steps", "Tests required"];

/// The section whose boxes are a ticket's acceptance.
const ACCEPTANCE: &str = "Acceptance criteria";

/// Ticket `id` under `tickets` as `shuyi-crew/item/v1`
/// (`docs/schemas/item.v1.json`), this repository's `context.item`: its
/// title, its [`ITEM_SECTIONS`] as the text, and each box of its
/// acceptance criteria as one line, its mark left out. What that section
/// says outside its boxes stays in the text. A ticket its branch has
/// already moved to `done/` answers too: a run resumed to land it still
/// asks for its pack.
pub fn item(tickets: &Path, id: &str) -> Result<Answer<Value>, String> {
    let all = read_all(tickets)?;
    let ticket = all
        .get(id)
        .ok_or_else(|| format!("no ticket {id} in {}", tickets.display()))?;
    let mut text = Vec::new();
    let mut acceptance = Vec::new();
    for (heading, lines) in sections(&ticket.body) {
        let kept = if heading == ACCEPTANCE {
            let (boxes, rest) = boxes(&lines);
            acceptance.extend(boxes);
            if rest.iter().all(|l| l.trim().is_empty()) {
                continue;
            }
            rest
        } else if ITEM_SECTIONS.contains(&heading) {
            lines
        } else {
            continue;
        };
        text.push(format!("## {heading}\n\n{}", kept.join("\n").trim()));
    }
    let mut warnings = Vec::new();
    if acceptance.is_empty() {
        warnings.push(format!(
            "{} has no box under `## {ACCEPTANCE}`: its acceptance is empty",
            ticket.name
        ));
    }
    Ok(Answer {
        value: json!({
            "title": title_of(ticket),
            "text": text.join("\n\n"),
            "acceptance": acceptance,
        }),
        warnings,
    })
}

/// Writes the user's `words` of the journaled scope change `event` into
/// ticket `id`'s Scope (this repository's `context.amend`, ticket 0158):
/// an `**Amended (E<n>):**` line and the words as a quote, so no line of
/// theirs reads as a heading or a label, at the section's end. A ticket
/// that has the line already is left as it is.
pub fn amend(tickets: &Path, id: &str, event: &str, words: &str) -> Result<String, String> {
    let all = read_all(tickets)?;
    let ticket = all
        .get(id)
        .ok_or_else(|| format!("no ticket {id} in {}", tickets.display()))?;
    let path = tickets.join(&ticket.name);
    let given = std::fs::read_to_string(&path)
        .map_err(|e| format!("{}: can't be read: {e}", ticket.name))?;
    let text = given.replace("\r\n", "\n");
    let label = format!("**Amended ({event}):**");
    let mut at = 0;
    let mut end = None;
    let mut inside = false;
    let mut fence: Option<&str> = None;
    for line in text.split_inclusive('\n') {
        if let Some(open) = fence {
            if closes(line, open) {
                fence = None;
            }
        } else if line.starts_with("## ") {
            if inside {
                end = Some(at);
                break;
            }
            inside = line.trim_end() == "## Scope";
        } else if inside && line.trim_end() == label {
            return Ok(format!("{} has {event} already", ticket.name));
        } else {
            fence = fence_of(line);
        }
        at += line.len();
    }
    if !inside {
        return Err(format!("{} has no `## Scope`", ticket.name));
    }
    let (scope, rest) = text.split_at(end.unwrap_or(text.len()));
    let quote: Vec<String> = words
        .trim()
        .lines()
        .map(|l| format!("> {l}").trim_end().to_owned())
        .collect();
    let mut out = format!("{}\n\n{label}\n\n{}\n", scope.trim_end(), quote.join("\n"));
    if !rest.is_empty() {
        out.push('\n');
        out.push_str(rest);
    }
    if given.contains("\r\n") {
        out = out.replace('\n', "\r\n");
    }
    std::fs::write(&path, out).map_err(|e| format!("{}: can't be written: {e}", ticket.name))?;
    Ok(format!("{}: {event} is in its Scope", ticket.name))
}

/// The code fence `line` opens: its run of three or more backticks or
/// tildes. One backtick later in the line makes it inline code.
fn fence_of(line: &str) -> Option<&str> {
    let line = line.trim_start();
    ['`', '~'].into_iter().find_map(|mark| {
        let rest = line.trim_start_matches(mark);
        let run = &line[..line.len() - rest.len()];
        (run.len() >= 3 && !(mark == '`' && rest.contains('`'))).then_some(run)
    })
}

/// Whether `line` closes the fence `open`: nothing but its mark, at least
/// as many times.
fn closes(line: &str, open: &str) -> bool {
    let line = line.trim();
    line.starts_with(open) && line.trim_matches(|c| open.starts_with(c)).is_empty()
}

/// The `## ` sections of a ticket's body, in order, each its heading and
/// its lines. A `## ` line inside a fenced code block is no heading.
fn sections(body: &str) -> Vec<(&str, Vec<&str>)> {
    let mut found: Vec<(&str, Vec<&str>)> = Vec::new();
    let mut fence: Option<&str> = None;
    for line in body.lines() {
        if let Some(open) = fence {
            if closes(line, open) {
                fence = None;
            }
        } else if let Some(heading) = line.strip_prefix("## ") {
            found.push((heading.trim(), Vec::new()));
            continue;
        } else {
            fence = fence_of(line);
        }
        if let Some((_, lines)) = found.last_mut() {
            lines.push(line);
        }
    }
    found
}

/// The boxes (`- [ ]`, `- [x]`) at the left margin of `lines`, each
/// joined into one line with the indented lines that continue it, and the
/// lines that are part of none.
fn boxes<'a>(lines: &[&'a str]) -> (Vec<String>, Vec<&'a str>) {
    let mut boxes: Vec<String> = Vec::new();
    let mut rest = Vec::new();
    let mut in_box = false;
    for &line in lines {
        let opened = ["- [ ] ", "- [x] ", "- [X] "]
            .iter()
            .find_map(|mark| line.strip_prefix(mark));
        if let Some(first) = opened {
            boxes.push(first.trim().to_owned());
            in_box = true;
        } else if line.trim().is_empty() {
            // A blank line ends no box: an indented one may continue it.
            if !in_box {
                rest.push(line);
            }
        } else if let Some(last) = boxes
            .last_mut()
            .filter(|_| in_box && line.starts_with([' ', '\t']))
        {
            last.push(' ');
            last.push_str(line.trim());
        } else {
            in_box = false;
            rest.push(line);
        }
    }
    (boxes, rest)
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
