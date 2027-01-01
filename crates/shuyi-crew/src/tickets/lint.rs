//! The ticket checker, `shuyi-crew tickets lint` (ticket 0271,
//! `docs/tickets.md`): the rules every project's tickets are held to, and
//! those its [`Rules`] turn on. It only reads.

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::path::PathBuf;
use std::process::Stdio;

use super::{
    Estimate, FIELDS, FOLDERS, Folder, Models, Rules, Sibling, Since, Ticket, file_number, is_date,
    is_number, is_slug, list_items, names, notes_line, parse, placeholder, raw_items, section,
    unfenced,
};
use crate::deadline;

/// The values of `status`.
const STATUSES: [&str; 4] = ["todo", "in-progress", "blocked", "done"];

/// The ticket numbers another project has.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Numbers {
    /// Those in its `tickets/open/`.
    pub open: BTreeSet<String>,
    /// Those in its `tickets/done/`.
    pub done: BTreeSet<String>,
}

/// Where another project's ticket numbers come from.
pub trait Siblings {
    /// The ticket numbers of `repository`, `<owner>/<repository>`, or why
    /// they can't be read.
    ///
    /// # Errors
    ///
    /// They can't be read: why.
    fn numbers(&self, repository: &str) -> Result<Numbers, String>;
}

/// Tickets on GitHub, read with the `gh` program from a repository's
/// `main`: the names of the files in its ticket folders, and nothing else.
///
/// It reads each folder's git tree, not the contents API, which lists at
/// most 1,000 files.
pub struct Gh {
    /// The program to run: `gh`, or a test's own.
    pub program: OsString,
}

impl Default for Gh {
    fn default() -> Self {
        Self {
            program: "gh".into(),
        }
    }
}

impl Gh {
    /// The ticket numbers in `folder` (`open` or `done`) of `repository`.
    ///
    /// # Errors
    ///
    /// The folder can't be read, or not whole: why.
    pub fn folder(&self, repository: &str, folder: &str) -> Result<BTreeSet<String>, String> {
        let endpoint = format!("repos/{repository}/git/trees/main:tickets/{folder}");
        let name = format!("`gh api {endpoint}`");
        let mut command = crate::process::command(&self.program);
        command
            .args(["api", &endpoint, "--jq", ".truncated, (.tree[].path)"])
            .stdin(Stdio::null());
        let out = deadline::output(&mut command, deadline::get().network_git, &name)?;
        if !out.status.success() {
            let said = String::from_utf8_lossy(&out.stderr);
            let said: Vec<&str> = said.split_whitespace().collect();
            return Err(format!("{name} failed: {}", said.join(" ")));
        }
        let stdout = String::from_utf8_lossy(&out.stdout);
        let mut lines = stdout.lines();
        match lines.next().map(str::trim) {
            Some("false") => {}
            Some("true") => return Err(format!("{name} answered only a part of the folder")),
            _ => return Err(format!("{name} answered no folder")),
        }
        Ok(lines
            .filter_map(|file| file_number(file.trim()).map(str::to_owned))
            .collect())
    }
}

impl Siblings for Gh {
    fn numbers(&self, repository: &str) -> Result<Numbers, String> {
        Ok(Numbers {
            open: self.folder(repository, "open")?,
            done: self.folder(repository, "done")?,
        })
    }
}

/// What the checker found: errors fail the run, warnings don't.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Each problem, one line: its file, what is wrong, what to write.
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

/// Checks the tickets of the folder `tickets` (which holds `open/` and
/// `done/`) by `rules`. A sibling is asked for its numbers once, and only
/// when a ticket names one of them. The tickets read come back with the
/// report, for the project's own rules.
pub fn lint(tickets: &Folder, rules: &Rules, siblings: &dyn Siblings) -> (Report, Vec<Ticket>) {
    let mut report = Report::default();
    if !tickets.path().is_dir() {
        report.errors.push(format!(
            "{}: no tickets folder there: make it, or name the right one",
            tickets.path().display()
        ));
        return (report, Vec::new());
    }
    let read = read(tickets, &mut report.errors);
    let run = Run::new(&read, rules, siblings, &mut report.warnings);
    let errors = &mut report.errors;
    run.unique_ids(errors);
    for ticket in &read {
        run.ticket(ticket, errors);
    }
    if rules.blocks {
        run.blocks(errors);
    }
    if rules.either_order {
        run.either_order(errors);
    }
    if let Some(estimate) = &rules.estimate {
        estimates(&read, estimate, &mut report);
    }
    (report, read)
}

/// The ticket files of `open/` and `done/` under `tickets`, by name; one
/// that can't be read is an error. A `README.md` there is no ticket.
pub fn read(tickets: &Folder, errors: &mut Vec<String>) -> Vec<Ticket> {
    let mut read = Vec::new();
    for folder in FOLDERS {
        let dir = tickets.path().join(folder);
        // A link may lead to a file that is no ticket, which is never read.
        if dir.is_symlink() {
            errors.push(format!(
                "{folder}/: is a link: put the folder itself there, as only ticket files are read"
            ));
            continue;
        }
        let entries = match std::fs::read_dir(&dir) {
            Ok(entries) => entries,
            // A folder git keeps no file in is an empty one.
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => {
                errors.push(format!("{}: can't be read: {e}", dir.display()));
                continue;
            }
        };
        let mut paths = whole(folder, entries.map(|e| e.map(|e| e.path())), errors);
        paths.retain(|path| path.extension().is_some_and(|ext| ext == "md"));
        paths.sort();
        for path in paths {
            let file = path
                .file_name()
                .map_or_default(|f| f.to_string_lossy().into_owned());
            if file == "README.md" {
                continue;
            }
            let name = format!("{folder}/{file}");
            if path.is_symlink() {
                errors.push(format!(
                    "{name}: is a link: put the ticket itself there, as only ticket files are read"
                ));
                continue;
            }
            let ticket = std::fs::read_to_string(&path)
                .map_err(|e| format!("{name}: can't be read: {e}"))
                .and_then(|text| parse(&name, &file, folder == "done", &text));
            match ticket {
                Ok(ticket) => read.push(ticket),
                Err(e) => errors.push(e),
            }
        }
    }
    read
}

/// The paths of a folder's `entries`; one that can't be read is an error, as
/// the tickets are then not all there.
fn whole(
    folder: &str,
    entries: impl Iterator<Item = std::io::Result<PathBuf>>,
    errors: &mut Vec<String>,
) -> Vec<PathBuf> {
    entries
        .filter_map(|entry| {
            entry
                .map_err(|e| errors.push(format!("{folder}/: can't be read whole: {e}")))
                .ok()
        })
        .collect()
}

/// What a blocker's id says.
enum Blocker<'a> {
    /// This project's ticket.
    Own(&'a str),
    /// The number of a sibling's, and the word before its `#`.
    Theirs(&'a str, &'a str),
    /// A ticket not yet written.
    Unwritten,
    /// None of them: why.
    Wrong(String),
}

/// One run over the tickets read.
struct Run<'a> {
    rules: &'a Rules,
    read: &'a [Ticket],
    by_id: BTreeMap<&'a str, Vec<&'a Ticket>>,
    /// The numbers of each sibling that is looked up, is named and could be
    /// read, by its word.
    known: BTreeMap<&'a str, Numbers>,
}

impl<'a> Run<'a> {
    fn new(
        read: &'a [Ticket],
        rules: &'a Rules,
        siblings: &dyn Siblings,
        warnings: &mut Vec<String>,
    ) -> Self {
        let mut by_id: BTreeMap<&str, Vec<&Ticket>> = BTreeMap::new();
        for ticket in read {
            if let Some(id) = ticket.field("id") {
                by_id.entry(id).or_default().push(ticket);
            }
        }
        let mut run = Self {
            rules,
            read,
            by_id,
            known: BTreeMap::new(),
        };
        let mut named: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for item in read.iter().flat_map(|t| run.named(t)) {
            if let Blocker::Theirs(word, number) = run.blocker(item) {
                named.entry(word).or_default().insert(number);
            }
        }
        for (word, sibling) in &rules.siblings {
            let (Sibling::LookUp(repository), Some(numbers)) = (sibling, named.get(word.as_str()))
            else {
                continue;
            };
            match siblings.numbers(repository) {
                Ok(known) => {
                    run.known.insert(word, known);
                }
                Err(why) => {
                    let ids: Vec<String> = numbers.iter().map(|n| format!("{word}#{n}")).collect();
                    warnings.push(format!(
                        "the tickets of {repository} couldn't be read ({why}); unchecked: {}",
                        ids.join(" ")
                    ));
                }
            }
        }
        run
    }

    /// Every id `ticket` names in `blocked_by`, and in `blocks` where that
    /// is a field.
    fn named(&self, ticket: &'a Ticket) -> Vec<&'a str> {
        let mut named = ticket.blockers();
        named.extend(self.blocked(ticket));
        named
    }

    /// The ids `ticket`'s `blocks` lists, where that is a field.
    fn blocked(&self, ticket: &'a Ticket) -> Vec<&'a str> {
        self.rules
            .blocks
            .then(|| ticket.field("blocks").and_then(list_items))
            .flatten()
            .unwrap_or_default()
    }

    /// What the id `item` names, by its form.
    fn blocker<'i>(&self, item: &'i str) -> Blocker<'i> {
        if is_number(item) {
            return Blocker::Own(item);
        }
        let sibling = item
            .split_once('#')
            .filter(|(word, _)| self.rules.siblings.contains_key(*word));
        if let Some((word, number)) = sibling
            && is_number(number)
        {
            return Blocker::Theirs(word, number);
        }
        if self.rules.placeholders && item.contains('?') {
            if placeholder(item).is_some() && (sibling.is_some() || !item.contains('#')) {
                return Blocker::Unwritten;
            }
            return Blocker::Wrong(format!(
                "isn't a blocker not yet a ticket: write {}, the slug lowercase words joined by \
                 hyphens",
                self.forms("?<slug>").join(" or ")
            ));
        }
        let mut forms = self.forms("NNNN");
        if self.rules.placeholders {
            forms.extend(self.forms("?<slug>"));
        }
        Blocker::Wrong(format!(
            "is neither a ticket's id nor another form allowed here: write {}",
            forms.join(" or ")
        ))
    }

    /// `form` of this project, and of each sibling.
    fn forms(&self, form: &str) -> Vec<String> {
        std::iter::once(format!("`{form}`"))
            .chain(
                self.rules
                    .siblings
                    .keys()
                    .map(|word| format!("`{word}#{form}`")),
            )
            .collect()
    }

    /// No two files have one id.
    fn unique_ids(&self, errors: &mut Vec<String>) {
        for (id, tickets) in &self.by_id {
            if tickets.len() > 1 {
                let files: Vec<&str> = tickets.iter().map(|t| t.name.as_str()).collect();
                errors.push(format!(
                    "{}: id \"{id}\" is held by each of them: give all but one an id of its own",
                    files.join(", ")
                ));
            }
        }
    }

    /// One ticket's own rules.
    fn ticket(&self, ticket: &Ticket, errors: &mut Vec<String>) {
        let mut found = Vec::new();
        self.fields(ticket, &mut found);
        file_name(ticket, &mut found);
        folder(ticket, &mut found);
        self.ids(ticket, "blocked_by", &mut found);
        if self.rules.blocks {
            self.ids(ticket, "blocks", &mut found);
        }
        self.blockers_state(ticket, &mut found);
        if ticket.is_parked() {
            parked(ticket, self.rules.parked_note, &mut found);
        }
        if self.rules.notes.as_ref().is_some_and(|s| s.holds(ticket)) {
            notes(ticket, &mut found);
        }
        if self.rules.boxes.as_ref().is_some_and(|s| s.holds(ticket)) {
            boxes(ticket, &mut found);
        }
        errors.extend(found.into_iter().map(|e| format!("{}: {e}", ticket.name)));
    }

    /// Each field is there, is known and has a value it may have.
    fn fields(&self, ticket: &Ticket, errors: &mut Vec<String>) {
        for key in FIELDS {
            match ticket.field(key) {
                None => errors.push(format!("frontmatter field `{key}` is missing: write it")),
                Some("") if matches!(key, "title" | "milestone" | "model") => {
                    errors.push(format!("`{key}` is empty: write its value"));
                }
                Some(_) => {}
            }
        }
        let known = self.rules.fields();
        for key in ticket.fields.keys() {
            if !known.contains(&key.as_str()) {
                errors.push(format!(
                    "`{key}` is no field of a ticket: take it away, or write one of {}",
                    known.join(", ")
                ));
            }
        }
        let types: Vec<&str> = self.rules.types.iter().map(String::as_str).collect();
        let nick_input: Vec<&str> = self.rules.nick_input.iter().map(String::as_str).collect();
        for (key, list) in [
            ("type", types.as_slice()),
            // The list the rest of Shuyi Crew reads an effort by.
            ("effort", &crate::roles::EFFORTS),
            ("status", &STATUSES),
            ("nick_input", &nick_input),
        ] {
            if let Some(value) = ticket.field(key)
                && !list.contains(&value)
            {
                errors.push(format!("`{key}: {value}` isn't one of {}", list.join(", ")));
            }
        }
        if let (Some(models), Some(model)) = (&self.rules.models, ticket.field("model")) {
            self::model(models, model, ticket.done, errors);
        }
    }

    /// The ids of the list `key` are written as one, and exist.
    fn ids(&self, ticket: &Ticket, key: &str, errors: &mut Vec<String>) {
        let Some(value) = ticket.field(key) else {
            return;
        };
        let Some(items) = raw_items(value) else {
            errors.push(format!(
                "`{key}: {value}` isn't a list: write it like `[\"0002\", \"0003\"]`, or `[]`"
            ));
            return;
        };
        for raw in items {
            let item = super::unquote(raw);
            if item == raw {
                errors.push(format!("{key} {raw} has no quotes: write \"{raw}\""));
            }
            match self.blocker(item) {
                Blocker::Own(id) => {
                    if !self.by_id.contains_key(id) {
                        errors.push(format!(
                            "{key} \"{item}\" is no ticket in open/ or done/: write the id of one"
                        ));
                    }
                }
                Blocker::Theirs(word, number) => {
                    if let Some(known) = self.known.get(word)
                        && !known.open.contains(number)
                        && !known.done.contains(number)
                        && let Some(Sibling::LookUp(repository)) = self.rules.siblings.get(word)
                    {
                        errors.push(format!(
                            "{key} \"{item}\" is no ticket of {repository}: write the id of one"
                        ));
                    }
                }
                Blocker::Unwritten => {}
                Blocker::Wrong(why) => errors.push(format!("{key} \"{item}\" {why}")),
            }
        }
    }

    /// Whether this project's ticket `id` is in `open/`; `None` when it is
    /// no ticket.
    fn is_open(&self, id: &str) -> Option<bool> {
        let tickets = self.by_id.get(id)?;
        Some(tickets.iter().any(|t| !t.done))
    }

    /// A done ticket waits on nothing; one that is `blocked`, and not
    /// parked, waits on something, or names nothing.
    fn blockers_state(&self, ticket: &Ticket, errors: &mut Vec<String>) {
        let blockers = ticket.blockers();
        if ticket.done {
            for item in blockers {
                if self.is_open(item) == Some(true) {
                    errors.push(format!(
                        "it is done, and its blocker {item} is still open: take {item} out of \
                         `blocked_by`, or finish it first"
                    ));
                }
            }
            return;
        }
        if ticket.is_parked() || ticket.field("status") != Some("blocked") || blockers.is_empty() {
            return;
        }
        // What can't be known, a sibling's by form or one not read, may be
        // open.
        let is_done = |item: &&str| match self.blocker(item) {
            Blocker::Own(id) => self.is_open(id) == Some(false),
            Blocker::Theirs(word, number) => self
                .known
                .get(word)
                .is_some_and(|k| k.done.contains(number) && !k.open.contains(number)),
            Blocker::Unwritten | Blocker::Wrong(_) => false,
        };
        if blockers.iter().all(is_done) {
            errors.push(format!(
                "it is `status: blocked`, and its every blocker is done ({}): write `status: \
                 todo`, or name what still blocks it in `blocked_by`",
                blockers.join(", ")
            ));
        }
    }

    /// `blocked_by` and `blocks` are two halves: each of this project's ids
    /// in one has its ticket name this one in the other.
    fn blocks(&self, errors: &mut Vec<String>) {
        for ticket in self.read {
            let Some(id) = ticket.field("id") else {
                continue;
            };
            let halves = [
                ("blocked_by", ticket.blockers(), "blocks"),
                ("blocks", self.blocked(ticket), "blocked_by"),
            ];
            for (mine, items, theirs) in halves {
                for other in items
                    .iter()
                    .filter_map(|item| self.by_id.get(item))
                    .flatten()
                {
                    let back = if theirs == "blocks" {
                        self.blocked(other)
                    } else {
                        other.blockers()
                    };
                    if !back.contains(&id) {
                        errors.push(format!(
                            "{}: its `{theirs}` doesn't name {id}, whose `{mine}` names it ({}): \
                             write \"{id}\" there, or take it out of the other",
                            other.name, ticket.name
                        ));
                    }
                }
            }
        }
    }

    /// Each open ticket's "Either order with B" clause has its other half
    /// (ticket 0025): an open B names the clause's ticket below its front
    /// matter, so whichever of the two lands second knows what to do. A done
    /// B, an unknown one and a sibling's aren't read, nor what the two say.
    fn either_order(&self, errors: &mut Vec<String>) {
        for ticket in self.read.iter().filter(|t| !t.done) {
            let Some(id) = ticket.field("id") else {
                continue;
            };
            for other in either_order_ids(&ticket.body) {
                if other == id {
                    continue;
                }
                let halves = self.by_id.get(other.as_str());
                for half in halves.into_iter().flatten() {
                    if !half.done && !names(&half.body, id) {
                        errors.push(format!(
                            "{}: its \"Either order with {other}\" has no other half: {} doesn't \
                             name {id} below its frontmatter: say there what it does if {id} \
                             lands first",
                            ticket.name, half.name
                        ));
                    }
                }
            }
        }
    }
}

/// The words that open a hand-off between two tickets, lower-cased.
const EITHER_ORDER: &str = "either order with ";

/// This project's ids that the "Either order with …" clauses of `body`
/// list, each once. The clause is found in any case, with each run of
/// whitespace, line breaks included, read as one space, since a clause
/// wraps; its list is `B`, `B and C` or `B, C and D`, each id maybe in
/// backticks or emphasis.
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
            let alnum = |s: &str| {
                s.find(|c: char| !c.is_ascii_alphanumeric())
                    .unwrap_or(s.len())
            };
            // A sibling's id, whose word may have hyphens: `a-b#0001`.
            let word = item.split_once('#').filter(|(word, _)| is_slug(word));
            let len = match word {
                Some((word, rest)) if is_number(&rest[..alnum(rest)]) => {
                    word.len() + 1 + alnum(rest)
                }
                _ => {
                    let token = &item[..alnum(item)];
                    if !is_number(token) {
                        break;
                    }
                    found.insert(token.to_owned());
                    token.len()
                }
            };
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

impl Since {
    /// Whether the rule holds for `ticket`: a done one, completed on its
    /// date or later.
    fn holds(&self, ticket: &Ticket) -> bool {
        ticket.done
            && self
                .since
                .as_deref()
                .is_none_or(|since| ticket.field("completed").is_some_and(|c| c >= since))
    }
}

/// A `model` is one of now, or, on a done ticket, a retired one.
fn model(models: &Models, model: &str, done: bool, errors: &mut Vec<String>) {
    let is_in = |list: &[String]| list.iter().any(|m| m == model);
    if is_in(&models.now) || (done && is_in(&models.retired)) {
        return;
    }
    let now = models.now.join(", ");
    errors.push(if is_in(&models.retired) {
        format!("`model: {model}` is retired, which only a done ticket keeps: write one of {now}")
    } else {
        format!("`model: {model}` isn't one of {now}")
    });
}

/// The file is named `NNNN-slug.md`, by the ticket's own id.
fn file_name(ticket: &Ticket, errors: &mut Vec<String>) {
    let Some(number) = &ticket.file_number else {
        errors.push(
            "the file name doesn't start with a ticket number: write it `NNNN-slug.md`".to_owned(),
        );
        return;
    };
    if let Some(id) = ticket.field("id")
        && id != number
    {
        errors.push(format!(
            "`id: \"{id}\"` isn't its file name's number, {number}: write the same in both"
        ));
    }
    let slug = ticket
        .name
        .rsplit('/')
        .next()
        .and_then(|file| file.strip_suffix(".md")?.split_once('-'));
    if let Some((_, slug)) = slug
        && !is_slug(slug)
    {
        errors.push(format!(
            "its file name's slug `{slug}` has other characters than lowercase letters, digits \
             and hyphens: write it in those"
        ));
    }
}

/// `status: done` and a `completed` date go with `done/`, and neither with
/// `open/`.
fn folder(ticket: &Ticket, errors: &mut Vec<String>) {
    let status = ticket.field("status");
    let completed = ticket.field("completed");
    if let Some(date) = completed
        && !date.is_empty()
        && !is_date(date)
    {
        errors.push(format!(
            "`completed: {date}` isn't empty or YYYY-MM-DD: write the day it was done, or nothing"
        ));
    }
    if ticket.done {
        if let Some(status) = status
            && status != "done"
        {
            errors.push(format!(
                "it is in done/ with `status: {status}`: write `status: done`"
            ));
        }
        if completed == Some("") {
            errors.push(
                "it is in done/ and `completed` is empty: write the day, YYYY-MM-DD".to_owned(),
            );
        }
        return;
    }
    if status == Some("done") {
        errors.push("it is in open/ with `status: done`: move it to done/".to_owned());
    }
    if let Some(date) = completed
        && !date.is_empty()
    {
        errors.push(format!(
            "it is in open/ with `completed: {date}`: move it to done/, or leave `completed:` \
             empty"
        ));
    }
}

/// A `Parked:` title goes with `status: blocked`, and with `note`, a
/// `> **Parked**` note first under the heading.
fn parked(ticket: &Ticket, note: bool, errors: &mut Vec<String>) {
    // In done/, `status` is `done`, which [`folder`] holds it to.
    if ticket.done {
        errors.push("a `Parked:` title is no done ticket's: take `Parked:` out of it".to_owned());
        return;
    }
    if ticket.field("status") != Some("blocked") {
        errors.push(format!(
            "a `Parked:` title needs `status: blocked`, not `status: {}`",
            ticket.field("status").unwrap_or_default()
        ));
    }
    if note {
        let mut lines = ticket.body.lines().skip_while(|l| !l.starts_with("# "));
        let has_heading = lines.next().is_some();
        let first = lines.find(|l| !l.trim().is_empty());
        if !has_heading || !first.is_some_and(|l| l.starts_with("> **Parked**")) {
            errors.push(
                "a `Parked:` title needs a note first under its `# ` heading: write `> \
                 **Parked** …`, saying when it may start"
                    .to_owned(),
            );
        }
    }
}

/// A done ticket's completion notes have a `Follow-ups:` line, and a done
/// bug's a `Guard:` line. What they say isn't read.
fn notes(ticket: &Ticket, errors: &mut Vec<String>) {
    if notes_line(&ticket.body, "Follow-ups:").is_none() {
        errors.push(
            "a done ticket's completion notes need a `Follow-ups:` line: write the ids of the \
             tickets it leaves, or `Follow-ups: none`"
                .to_owned(),
        );
    }
    if ticket.field("type") == Some("bug") && notes_line(&ticket.body, "Guard:").is_none() {
        errors.push(
            "a done bug's completion notes need a `Guard:` line: write what fails if it comes \
             back, or `Guard: none, <why>`"
                .to_owned(),
        );
    }
}

/// What an acceptance criterion that wasn't done says, its box unticked.
const NOT_DONE: &str = "(not done:";

/// One box of `## Acceptance criteria`.
struct Criterion {
    /// Its line, from the body's first, 0.
    line: usize,
    ticked: bool,
    /// Its words after the box, those of its more indented lines too.
    text: String,
}

/// The boxes under `## Acceptance criteria`, each with the more indented
/// lines that follow it.
fn criteria(body: &str) -> Vec<Criterion> {
    let mut found: Vec<Criterion> = Vec::new();
    // The indent of the box whose lines are read.
    let mut open: Option<usize> = None;
    for (line, text) in section(body, |line| {
        line.eq_ignore_ascii_case("## acceptance criteria")
    }) {
        let words = text.trim_start();
        let indent = text.len() - words.len();
        let is_box = [("- [ ]", false), ("- [x]", true), ("- [X]", true)]
            .into_iter()
            .find_map(|(mark, ticked)| Some((ticked, words.strip_prefix(mark)?)));
        if let Some((ticked, rest)) = is_box {
            found.push(Criterion {
                line,
                ticked,
                text: rest.trim().to_owned(),
            });
            open = Some(indent);
        } else if let (Some(at), Some(last)) = (open, found.last_mut())
            && !words.is_empty()
            && indent > at
            && !words.starts_with("- ")
        {
            last.text.push(' ');
            last.text.push_str(words);
        } else {
            open = None;
        }
    }
    found
}

/// A done ticket's box is ticked, or says `(not done: why)`, and never both.
fn boxes(ticket: &Ticket, errors: &mut Vec<String>) {
    for criterion in criteria(&ticket.body) {
        let line = ticket.body_line + criterion.line;
        let text = &criterion.text;
        // `(not done:` in code is quoted, and a why in code is a why.
        let said = code_as(text, "x");
        if !criterion.ticked && !says_why(&said) {
            errors.push(format!(
                "line {line}: a done ticket's unticked box says why: tick it, or write `- [ ] … \
                 {NOT_DONE} why)`"
            ));
        } else if criterion.ticked
            && (said.contains(NOT_DONE)
                || text.starts_with("~~")
                || text.starts_with("**Split off"))
        {
            errors.push(format!(
                "line {line}: what wasn't done keeps its box unticked: write `- [ ] … {NOT_DONE} \
                 why)`"
            ));
        }
    }
}

/// Whether `text` has `(not done: <why>)`, with a why and its closing
/// parenthesis.
fn says_why(text: &str) -> bool {
    text.split_once(NOT_DONE).is_some_and(|(_, rest)| {
        let mut depth = 0usize;
        let end = rest.find(|c: char| {
            match c {
                '(' => depth += 1,
                ')' if depth == 0 => return true,
                ')' => depth -= 1,
                _ => {}
            }
            false
        });
        end.is_some_and(|end| !rest[..end].trim().is_empty())
    })
}

/// `text` without its inline code: what is in backticks is quoted, not said.
fn without_code(text: &str) -> String {
    code_as(text, "")
}

/// `text` with `stand_in` in place of each span of inline code. A run of backticks opens a span that the next run of its length closes;
/// one that nothing closes, or that a backslash escapes, is text.
fn code_as(text: &str, stand_in: &str) -> String {
    let run = |at: usize| text[at..].bytes().take_while(|b| *b == b'`').count();
    let mut out = String::with_capacity(text.len());
    let mut at = 0;
    while let Some(found) = text[at..].find('`') {
        let open = at + found;
        let slashes = text[at..open].bytes().rev().take_while(|b| *b == b'\\');
        if slashes.count() % 2 == 1 {
            out.push_str(&text[at..=open]);
            at = open + 1;
            continue;
        }
        let len = run(open);
        out.push_str(&text[at..open]);
        let mut search = open + len;
        at = loop {
            let Some(next) = text[search..].find('`') else {
                out.push_str(&text[open..open + len]);
                break open + len;
            };
            let close = search + next;
            search = close + run(close);
            if search - close == len {
                out.push_str(stand_in);
                break search;
            }
        };
    }
    out.push_str(&text[at..]);
    out
}

/// The mark of an open ticket's estimate.
const ESTIMATE: &str = "**Estimated size:**";
/// The mark of where a large ticket splits.
const SPLIT: &str = "**Split:**";

/// The text after `mark` on the first line of `body` that has it, outside
/// code.
fn marked(body: &str, mark: &str) -> Option<String> {
    unfenced(body).find_map(|(_, line)| {
        let line = without_code(line);
        line.split_once(mark).map(|(_, rest)| rest.to_owned())
    })
}

/// The number at the start of `text`, after an `about` or a `~`, with commas
/// between its thousands or without.
fn count(text: &str) -> Option<u64> {
    let text = text.trim_start();
    let text = text
        .strip_prefix("about ")
        .or_else(|| text.strip_prefix('~'))
        .unwrap_or(text)
        .trim_start();
    if !text.starts_with(|c: char| c.is_ascii_digit()) {
        return None;
    }
    let digits: String = text
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == ',')
        .filter(char::is_ascii_digit)
        .collect();
    digits.parse().ok()
}

/// An open feature or infra ticket of high effort says about how many lines
/// it is, and past `estimate.split_over` where it splits. An id let off that
/// needs no letting off is a warning.
fn estimates(read: &[Ticket], estimate: &Estimate, report: &mut Report) {
    let over = estimate.split_over;
    let mut let_off = BTreeSet::new();
    for ticket in read.iter().filter(|t| !t.done) {
        let name = &ticket.name;
        let Some(size) = marked(&ticket.body, ESTIMATE) else {
            let is =
                |key: &str, list: &[&str]| ticket.field(key).is_some_and(|v| list.contains(&v));
            if ticket.is_parked()
                || !is("type", &["feature", "infra"])
                || !is("effort", &["high", "xhigh", "max"])
            {
                continue;
            }
            let id = ticket.field("id").unwrap_or_default();
            if estimate.let_off.iter().any(|l| l == id) {
                let_off.insert(id);
            } else {
                report.errors.push(format!(
                    "{name}: an open feature or infra ticket of high effort says its size: write \
                     `{ESTIMATE} about N lines`, and past {over} a `{SPLIT}` line"
                ));
            }
            continue;
        };
        let Some(lines) = count(&size) else {
            report.errors.push(format!(
                "{name}: its `{ESTIMATE}` starts with no number: write `{ESTIMATE} about N lines`"
            ));
            continue;
        };
        let has_point = || {
            marked(&ticket.body, SPLIT)
                .is_some_and(|s| s.split_whitespace().any(|w| count(w).is_some()))
        };
        if lines > over && !has_point() {
            report.errors.push(format!(
                "{name}: its estimate of {lines} lines is over {over}: write a `{SPLIT}` line \
                 with the number of lines past which it splits, and what splits off"
            ));
        }
    }
    for id in &estimate.let_off {
        if !let_off.contains(id.as_str()) {
            report.warnings.push(format!(
                "shuyi-crew.ron: tickets.estimate.let_off: {id} is no open ticket that needs an \
                 estimate and has none: take it off the list"
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_is_quoted_and_a_stray_backtick_is_text() {
        for (text, plain) in [
            ("a `b` c", "a  c"),
            ("a ``b ` c`` d", "a  d"),
            ("a ` b", "a ` b"),
            ("a \\`b` c", "a \\`b` c"),
        ] {
            assert_eq!(without_code(text), plain, "{text}");
        }
    }

    #[test]
    fn an_entry_that_cant_be_read_is_an_error_and_the_others_stay() {
        let mut errors = Vec::new();
        let entries = [Ok(PathBuf::from("a")), Err(std::io::Error::other("gone"))];
        let paths = whole("open", entries.into_iter(), &mut errors);
        assert_eq!(paths, [PathBuf::from("a")]);
        assert_eq!(errors, ["open/: can't be read whole: gone"]);
    }

    #[test]
    fn a_count_reads_about_and_commas() {
        for (text, n) in [
            (" about 650 lines", Some(650)),
            ("~1,200.", Some(1200)),
            ("900, then", Some(900)),
            ("lines", None),
            (",5", None),
        ] {
            assert_eq!(count(text), n, "{text}");
        }
    }
}
