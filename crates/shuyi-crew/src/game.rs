//! A game's work items and decisions, one file per entry (ticket 3709,
//! [`docs/game-items.md`]): `work/W-NNNN.md` and `decisions/D-NNNN.ron` at
//! the project's root. They are Shuyi Crew's own formats, which it reads
//! as it reads its own `shuyi-crew.ron`: no game's or engine's file is
//! parsed (`AGENTS.md`, rule 4).
//!
//! One file per entry, so parallel work adds files instead of editing a
//! list. A work item's file holds no status but `done:`, which only its
//! own landing writes: claimed, running, held and the rest are live state
//! in the journal, the claims and the refs, never in a tracked file.
//!
//! [`read`] reads both folders, [`lint`] says what is wrong with them
//! (`shuyi-crew check`), [`ready`] which items can start. New ids are
//! reserved as every project's are ([`crate::ids`]), of the [`kinds`] this
//! module names, whose paths [`id_of`] reads.
//!
//! [`docs/game-items.md`]: https://github.com/ibasho-corp/shuyi-crew/blob/main/docs/game-items.md

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::path::Path;

use serde::{Deserialize, Serialize};
use shuyi_crew_plan::{DecisionId, Graph, Item, ItemId};

use crate::answers::{Conflicts, Footprint, MAX_PERMILLE, PathEntry, Row};
use crate::ids;

/// The folder of the work items, at the project's root.
pub const WORK: &str = "work";
/// The folder of the decisions, at the project's root.
pub const DECISIONS: &str = "decisions";
/// The digits an entry's number is written with: `W-0032`.
pub const DIGITS: usize = 4;
/// The efforts a work item may ask for; empty is none.
pub const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

/// The two kinds of entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Entry {
    /// A work item, `work/W-NNNN.md`.
    Work,
    /// A decision, `decisions/D-NNNN.ron`.
    Decision,
}

impl Entry {
    /// Its kind's name, the folder of its reservations' refs.
    pub fn kind(self) -> &'static str {
        match self {
            Self::Work => "work",
            Self::Decision => "decision",
        }
    }

    /// The letter its ids start with.
    pub fn letter(self) -> char {
        match self {
            Self::Work => 'W',
            Self::Decision => 'D',
        }
    }

    /// Its folder.
    pub fn folder(self) -> &'static str {
        match self {
            Self::Work => WORK,
            Self::Decision => DECISIONS,
        }
    }

    /// Its files' extension.
    pub fn extension(self) -> &'static str {
        match self {
            Self::Work => "md",
            Self::Decision => "ron",
        }
    }

    /// Its id of `number`: `W-0032`.
    pub fn id(self, number: u32) -> String {
        format!("{}-{number:0DIGITS$}", self.letter())
    }

    /// The path of its entry `number`: `work/W-0032.md`.
    pub fn path(self, number: u32) -> String {
        format!("{}/{}.{}", self.folder(), self.id(number), self.extension())
    }

    /// The number of `id`, one of its ids written with [`DIGITS`] digits.
    pub fn number(self, id: &str) -> Option<u32> {
        let digits = id
            .strip_prefix(self.letter())
            .and_then(|r| r.strip_prefix('-'))?;
        (digits.len() == DIGITS && digits.bytes().all(|b| b.is_ascii_digit()))
            .then(|| digits.parse().ok())
            .flatten()
    }

    /// The entry a kind's name is.
    pub fn of_kind(name: &str) -> Option<Self> {
        [Self::Work, Self::Decision]
            .into_iter()
            .find(|e| e.kind() == name)
    }
}

/// The kinds of id a game's entries are, for [`crate::ids`].
pub fn kinds() -> [ids::Kind; 2] {
    let digits = u32::try_from(DIGITS).unwrap_or(4);
    [
        ids::Kind::new(Entry::Work.kind(), digits, 1, None),
        ids::Kind::new(Entry::Decision.kind(), digits, 1, None),
    ]
}

/// The kind and number of `path` when it is an entry's file:
/// `work/W-0032.md` is `("work", 32)`. Any other path is none.
pub fn id_of(path: &str) -> Option<(String, u32)> {
    let (folder, file) = path.split_once('/')?;
    let entry = [Entry::Work, Entry::Decision]
        .into_iter()
        .find(|e| e.folder() == folder)?;
    let id = file.strip_suffix(entry.extension())?.strip_suffix('.')?;
    entry
        .number(id)
        .map(|number| (entry.kind().to_owned(), number))
}

/// A work item, `work/W-NNNN.md`: its frontmatter and its body.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Work {
    /// `W-0032`.
    pub id: String,
    /// What it does, one line.
    pub title: String,
    /// The items it waits for.
    pub blocked_by: Vec<String>,
    /// The paths and globs it is expected to change.
    pub touches: Vec<String>,
    /// The decisions it builds on.
    pub assumes: Vec<String>,
    /// Lower starts first.
    pub rank: u16,
    /// The model it asks for; empty is any.
    pub model: String,
    /// The effort it asks for, one of [`EFFORTS`]; empty is any.
    pub effort: String,
    /// How many agents it runs with.
    pub agents: u32,
    /// The day it landed, `YYYY-MM-DD`: written by its landing alone.
    pub done: Option<String>,
    /// Why, and the steps.
    pub body: String,
}

/// The frontmatter's fields, in the order a new item is written with.
const FIELDS: [&str; 10] = [
    "id",
    "title",
    "blocked_by",
    "touches",
    "assumes",
    "rank",
    "model",
    "effort",
    "agents",
    "done",
];

impl Work {
    /// A new item: no blocker, no path, no decision, rank 0, one agent.
    pub fn new(id: &str, title: &str) -> Self {
        Self {
            id: id.to_owned(),
            title: title.to_owned(),
            blocked_by: Vec::new(),
            touches: Vec::new(),
            assumes: Vec::new(),
            rank: 0,
            model: String::new(),
            effort: String::new(),
            agents: 1,
            done: None,
            body: "\n## Why\n\n## Steps\n".to_owned(),
        }
    }

    /// Its file's text.
    pub fn text(&self) -> String {
        let list = |items: &[String]| {
            let quoted: Vec<String> = items.iter().map(|i| quote(i)).collect();
            format!("[{}]", quoted.join(", "))
        };
        format!(
            "---\nid: {}\ntitle: {}\nblocked_by: {}\ntouches: {}\nassumes: {}\nrank: {}\n\
             model: {}\neffort: {}\nagents: {}\ndone:{}\n---\n{}",
            quote(&self.id),
            quote(&self.title),
            list(&self.blocked_by),
            list(&self.touches),
            list(&self.assumes),
            self.rank,
            quote(&self.model),
            quote(&self.effort),
            self.agents,
            self.done.as_ref().map_or_default(|d| format!(" {d}")),
            self.body
        )
    }

    /// Reads a work item's file; an error says which line or field is
    /// wrong.
    pub fn parse(text: &str) -> Result<Self, String> {
        let (fields, body) = frontmatter(text)?;
        let field = |key: &str| {
            fields
                .get(key)
                .map(String::as_str)
                .ok_or_else(|| format!("the field `{key}` is missing"))
        };
        let string = |key: &str| scalar(key, field(key)?);
        let ids = |key: &str, entry: Entry| -> Result<Vec<String>, String> {
            let items = list(key, field(key)?)?;
            if let Some(bad) = items.iter().find(|i| entry.number(i).is_none()) {
                return Err(format!(
                    "`{key}` holds `{bad}`, which isn't an id written `{}`",
                    entry.id(1)
                ));
            }
            Ok(items)
        };
        let number = |key: &str| -> Result<u64, String> {
            let value = string(key)?;
            value
                .parse::<u64>()
                .map_err(|_| format!("`{key}: {value}` isn't a whole number"))
        };
        let rank = number("rank")?;
        let rank =
            u16::try_from(rank).map_err(|_| format!("`rank: {rank}` is over {}", u16::MAX))?;
        let agents = number("agents")?;
        let agents = u32::try_from(agents)
            .map_err(|_| format!("`agents: {agents}` is over {}", u32::MAX))?;
        let effort = string("effort")?;
        if !effort.is_empty() && !EFFORTS.contains(&effort.as_str()) {
            return Err(format!(
                "`effort: {effort}` isn't empty or one of {}",
                EFFORTS.join(", ")
            ));
        }
        let done = string("done")?;
        if !done.is_empty() && !is_date(&done) {
            return Err(format!("`done: {done}` isn't empty or YYYY-MM-DD"));
        }
        let touches = list("touches", field("touches")?)?;
        if touches.iter().any(String::is_empty) {
            return Err("`touches` holds an empty path".to_owned());
        }
        Ok(Self {
            id: string("id")?,
            title: string("title")?,
            blocked_by: ids("blocked_by", Entry::Work)?,
            touches,
            assumes: ids("assumes", Entry::Decision)?,
            rank,
            model: string("model")?,
            effort,
            agents,
            done: (!done.is_empty()).then_some(done),
            body,
        })
    }
}

/// A decision, `decisions/D-NNNN.ron`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Decision {
    /// `D-0007`.
    pub id: String,
    /// The words it was given in, verbatim.
    pub words: String,
    /// Who gave them.
    pub by: String,
    /// The rule they make, as the agents follow it.
    pub rule: String,
    /// The paths and globs it governs; empty is the whole game.
    pub scope: Vec<String>,
    /// The decisions it replaces, each no longer standing.
    pub supersedes: Vec<String>,
    /// Whether it holds now: false once another supersedes it.
    pub standing: bool,
    /// Whether it holds until someone confirms it.
    pub provisional: bool,
}

impl Decision {
    /// A new decision: standing, not provisional, the whole game in scope.
    pub fn new(id: &str, rule: &str, by: &str, words: &str) -> Self {
        Self {
            id: id.to_owned(),
            words: words.to_owned(),
            by: by.to_owned(),
            rule: rule.to_owned(),
            scope: Vec::new(),
            supersedes: Vec::new(),
            standing: true,
            provisional: false,
        }
    }

    /// Its file's text.
    pub fn text(&self) -> Result<String, String> {
        ron::ser::to_string_pretty(self, ron::ser::PrettyConfig::default())
            .map(|text| text + "\n")
            .map_err(|e| e.to_string())
    }

    /// Reads a decision's file.
    pub fn parse(text: &str) -> Result<Self, String> {
        let decision: Self = ron::from_str(text).map_err(|e| e.to_string())?;
        if let Some(bad) = decision
            .supersedes
            .iter()
            .find(|i| Entry::Decision.number(i).is_none())
        {
            return Err(format!(
                "`supersedes` holds `{bad}`, which isn't an id written `{}`",
                Entry::Decision.id(1)
            ));
        }
        if decision.scope.iter().any(String::is_empty) {
            return Err("`scope` holds an empty path".to_owned());
        }
        Ok(decision)
    }
}

/// `text` as a quoted scalar.
fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

/// The frontmatter's fields and the body after it.
fn frontmatter(text: &str) -> Result<(BTreeMap<String, String>, String), String> {
    let mut lines = text.split_inclusive('\n');
    let line = |l: &str| l.trim_end_matches(['\n', '\r']).to_owned();
    if lines.next().map(line).as_deref() != Some("---") {
        return Err("it doesn't start with a `---` frontmatter".to_owned());
    }
    let mut fields = BTreeMap::new();
    let mut closed = false;
    for raw in lines.by_ref() {
        let l = line(raw);
        if l == "---" {
            closed = true;
            break;
        }
        if l.trim().is_empty() || l.trim_start().starts_with('#') {
            continue;
        }
        let Some((key, value)) = l.split_once(':') else {
            return Err(format!("the frontmatter line `{l}` isn't `key: value`"));
        };
        let key = key.trim();
        if !FIELDS.contains(&key) {
            return Err(format!(
                "the field `{key}` is none of {}",
                FIELDS.join(", ")
            ));
        }
        if fields
            .insert(key.to_owned(), value.trim().to_owned())
            .is_some()
        {
            return Err(format!("the field `{key}` is given twice"));
        }
    }
    if !closed {
        return Err("its frontmatter has no closing `---`".to_owned());
    }
    Ok((fields, lines.collect()))
}

/// A scalar: quoted, `\"` and `\\` read, or bare as written.
fn scalar(key: &str, value: &str) -> Result<String, String> {
    let Some(rest) = value.strip_prefix('"') else {
        return Ok(value.to_owned());
    };
    let (text, after) = quoted(rest).ok_or_else(|| format!("`{key}`'s quote isn't closed"))?;
    if after.trim().is_empty() {
        Ok(text)
    } else {
        Err(format!("`{key}` has `{}` after its quote", after.trim()))
    }
}

/// The quoted text that starts `rest` (after its opening quote), and what
/// follows its closing quote; `None` when it isn't closed.
fn quoted(rest: &str) -> Option<(String, &str)> {
    let mut text = String::new();
    let mut chars = rest.char_indices();
    while let Some((i, c)) = chars.next() {
        match c {
            '"' => return Some((text, &rest[i + 1..])),
            '\\' => text.push(chars.next()?.1),
            c => text.push(c),
        }
    }
    None
}

/// A flow list, `["W-0001", "W-0002"]`: each entry quoted, or bare without
/// a comma or a bracket.
fn list(key: &str, value: &str) -> Result<Vec<String>, String> {
    let bad = || format!("`{key}: {value}` isn't a list, as `[\"a\", \"b\"]`");
    let mut rest = value.strip_prefix('[').ok_or_else(bad)?.trim_start();
    let mut items = Vec::new();
    loop {
        if let Some(after) = rest.strip_prefix(']') {
            return if after.trim().is_empty() {
                Ok(items)
            } else {
                Err(bad())
            };
        }
        if !items.is_empty() {
            rest = rest.strip_prefix(',').ok_or_else(bad)?.trim_start();
        }
        let (item, after) = if let Some(open) = rest.strip_prefix('"') {
            quoted(open).ok_or_else(bad)?
        } else {
            let end = rest.find([',', ']']).ok_or_else(bad)?;
            (rest[..end].trim().to_owned(), &rest[end..])
        };
        items.push(item);
        rest = after.trim_start();
    }
}

/// Whether `s` is a day written `YYYY-MM-DD`.
fn is_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            _ => c.is_ascii_digit(),
        })
}

/// What [`lint`] or [`read`] found wrong.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Problem {
    /// Its code, for a person to search: `cycle`, `unreadable`.
    pub code: String,
    /// What is wrong, naming the paths or ids.
    pub what: String,
}

impl Problem {
    fn new(code: &str, what: String) -> Self {
        Self {
            code: code.to_owned(),
            what,
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}  {}", self.code, self.what)
    }
}

/// A game's entries, each with its path, and the files that didn't read.
#[derive(Debug, Default)]
pub struct Game {
    /// The work items, by path.
    pub work: Vec<(String, Work)>,
    /// The decisions, by path.
    pub decisions: Vec<(String, Decision)>,
    /// Each file that is no entry it could read: `unreadable` or
    /// `bad-name`.
    pub unread: Vec<Problem>,
}

impl Game {
    /// The ids of the items that are done.
    pub fn done(&self) -> BTreeSet<&str> {
        self.work
            .iter()
            .filter(|(_, w)| w.done.is_some())
            .map(|(_, w)| w.id.as_str())
            .collect()
    }
}

/// Reads `work/` and `decisions/` at `root`; a folder that isn't there
/// holds nothing. A file whose name starts with an entry's letter and a
/// `-` is that entry's, and a problem when it isn't `W-NNNN.md` or
/// `D-NNNN.ron` or doesn't read; any other file (a README) is left alone.
/// An error only when a folder or a file can't be read at all.
pub fn read(root: &Path) -> Result<Game, String> {
    let mut game = Game::default();
    for entry in [Entry::Work, Entry::Decision] {
        for (path, text) in files(root, entry, &mut game.unread)? {
            let parsed = match entry {
                Entry::Work => Work::parse(&text).map(|w| game.work.push((path.clone(), w))),
                Entry::Decision => {
                    Decision::parse(&text).map(|d| game.decisions.push((path.clone(), d)))
                }
            };
            if let Err(e) = parsed {
                game.unread
                    .push(Problem::new("unreadable", format!("{path}: {e}")));
            }
        }
    }
    Ok(game)
}

/// The text of each of `entry`'s files at `root`, sorted by path; a
/// misnamed one goes to `unread`.
fn files(
    root: &Path,
    entry: Entry,
    unread: &mut Vec<Problem>,
) -> Result<Vec<(String, String)>, String> {
    let dir = root.join(entry.folder());
    let listing = match std::fs::read_dir(&dir) {
        Ok(listing) => listing,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}/ can't be read: {e}", entry.folder())),
    };
    let prefix = format!("{}-", entry.letter());
    let mut found = Vec::new();
    for file in listing {
        let file = file.map_err(|e| format!("{}/ can't be read: {e}", entry.folder()))?;
        let name = file.file_name().to_string_lossy().into_owned();
        if !name.starts_with(&prefix) || file.path().is_dir() {
            continue;
        }
        let path = format!("{}/{name}", entry.folder());
        if id_of(&path).is_none() {
            unread.push(Problem::new(
                "bad-name",
                format!(
                    "{path}: an entry's file is named `{}`",
                    entry.path(1).rsplit('/').next().unwrap_or_default()
                ),
            ));
            continue;
        }
        let text = std::fs::read_to_string(file.path())
            .map_err(|e| format!("{path} can't be read: {e}"))?;
        found.push((path, text));
    }
    found.sort();
    Ok(found)
}

/// Every problem of `game`, sorted: the files that didn't read, an id
/// that isn't its file's, two entries with one id, an empty title, rule,
/// `words` or `by`, the planner's ([`shuyi_crew_plan::check`]: a cycle, a
/// blocker that is no item, an `assumes` that is no decision, an item with
/// no agent), a `supersedes` that is no decision, and a superseded
/// decision still standing.
pub fn lint(game: &Game) -> Vec<Problem> {
    let mut problems: BTreeSet<Problem> = game.unread.iter().cloned().collect();
    let mut seen: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for (path, id, entry) in game
        .work
        .iter()
        .map(|(p, w)| (p, &w.id, Entry::Work))
        .chain(
            game.decisions
                .iter()
                .map(|(p, d)| (p, &d.id, Entry::Decision)),
        )
    {
        if id_of(path).map(|(_, n)| entry.id(n)).as_ref() != Some(id) {
            problems.insert(Problem::new(
                "id-mismatch",
                format!("{path}: its `id` is `{id}`, not its file's"),
            ));
        }
        seen.entry(id).or_default().push(path);
    }
    for (id, paths) in seen.iter().filter(|(_, p)| p.len() > 1) {
        problems.insert(Problem::new(
            "duplicate-id",
            format!("{id} is the id of {}", paths.join(" and ")),
        ));
    }
    for (path, work) in &game.work {
        if work.title.trim().is_empty() {
            problems.insert(Problem::new("empty", format!("{path}: `title` is empty")));
        }
    }
    for (path, d) in &game.decisions {
        for (key, value) in [("words", &d.words), ("by", &d.by), ("rule", &d.rule)] {
            if value.trim().is_empty() {
                problems.insert(Problem::new("empty", format!("{path}: `{key}` is empty")));
            }
        }
    }
    for p in shuyi_crew_plan::check(&graph(game)) {
        // Two items with one id are `duplicate-id`, done ones included.
        if p.code() != "duplicate-item" {
            problems.insert(Problem::new(p.code(), p.to_string()));
        }
    }
    let decisions: BTreeMap<&str, &Decision> = game
        .decisions
        .iter()
        .map(|(_, d)| (d.id.as_str(), d))
        .collect();
    for (path, d) in &game.decisions {
        for old in &d.supersedes {
            match decisions.get(old.as_str()) {
                None => problems.insert(Problem::new(
                    "dangling-supersedes",
                    format!("{path}: {} supersedes {old}, which is no decision", d.id),
                )),
                Some(o) if o.standing => problems.insert(Problem::new(
                    "superseded-standing",
                    format!(
                        "{old} is superseded by {} and still standing: set its `standing: false`",
                        d.id
                    ),
                )),
                Some(_) => false,
            };
        }
    }
    problems.into_iter().collect()
}

/// `game` as the planner's graph: its open items, its done ones, its
/// decisions.
pub fn graph(game: &Game) -> Graph {
    let items = game
        .work
        .iter()
        .filter(|(_, w)| w.done.is_none())
        .map(|(_, w)| {
            Item::new(w.id.as_str())
                .with_blocked_by(
                    w.blocked_by
                        .iter()
                        .map(|b| ItemId::new(b.as_str()))
                        .collect(),
                )
                .with_assumes(
                    w.assumes
                        .iter()
                        .map(|a| DecisionId::new(a.as_str()))
                        .collect(),
                )
                .with_rank(w.rank)
                .with_agents(w.agents)
        })
        .collect();
    let mut graph = Graph::new(items);
    graph.done = game.done().into_iter().map(ItemId::new).collect();
    graph.decisions = game
        .decisions
        .iter()
        .map(|(_, d)| DecisionId::new(d.id.as_str()))
        .collect();
    graph
}

/// The items that can start: not done, every blocker done; by rank, then
/// id.
pub fn ready(game: &Game) -> Vec<&Work> {
    let done = game.done();
    let mut ready: Vec<&Work> = game
        .work
        .iter()
        .map(|(_, w)| w)
        .filter(|w| w.done.is_none() && w.blocked_by.iter().all(|b| done.contains(b.as_str())))
        .collect();
    ready.sort_by(|a, b| (a.rank, &a.id).cmp(&(b.rank, &b.id)));
    ready
}

/// The paths `work` writes: its own file, then its `touches`, each once
/// (ticket 0111).
fn written(work: &Work) -> Vec<String> {
    let own = Entry::Work
        .number(&work.id)
        .map_or_else(|| format!("work/{}.md", work.id), |n| Entry::Work.path(n));
    let mut paths = vec![own];
    for path in &work.touches {
        if !paths.contains(path) {
            paths.push(path.clone());
        }
    }
    paths
}

/// `work`'s footprint, footprint v1 (`docs/shuyi-crew-ron.md`): its own
/// file and its `touches`, and no resource (ticket 0111). A file path
/// `exists` says isn't there is `planned`; a folder or a glob never is.
pub fn footprint(work: &Work, exists: impl Fn(&str) -> bool) -> Footprint {
    let paths = written(work)
        .into_iter()
        .enumerate()
        .map(|(at, path)| {
            let file = !path.ends_with('/') && !path.contains('*');
            PathEntry {
                planned: file && !exists(&path),
                reasons: vec![if at == 0 { "its work item" } else { "touches" }.to_owned()],
                path,
            }
        })
        .collect();
    Footprint {
        paths,
        resources: Vec::new(),
    }
}

/// Which of `items` may run together, conflicts v1: a row for each pair,
/// in the order given, apart (`together: false`, trusted) when a path one
/// writes and a path the other writes can name one file (the planner's
/// glob match, [`shuyi_crew_plan::paths_overlap`]), else together
/// (ticket 0111).
pub fn conflicts(items: &[&Work]) -> Conflicts {
    let written: Vec<Vec<String>> = items.iter().map(|w| written(w)).collect();
    let mut pairs = Vec::new();
    for (i, a) in items.iter().enumerate() {
        for (j, b) in items.iter().enumerate().skip(i + 1) {
            let reasons: Vec<String> = written[i]
                .iter()
                .flat_map(|x| written[j].iter().map(move |y| (x, y)))
                .filter(|(x, y)| shuyi_crew_plan::paths_overlap(x, y))
                .map(|(x, y)| {
                    if x == y {
                        format!("both touch {x}")
                    } else {
                        format!("{} touches {x}, {} touches {y}", a.id, b.id)
                    }
                })
                .collect();
            pairs.push(Row {
                a: a.id.clone(),
                b: b.id.clone(),
                together: reasons.is_empty(),
                score_permille: if reasons.is_empty() { 0 } else { MAX_PERMILLE },
                reasons,
                trusted: true,
            });
        }
    }
    Conflicts { pairs }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn work(id: &str) -> Work {
        Work::new(id, &format!("item {id}"))
    }

    fn game(work: Vec<Work>, decisions: Vec<Decision>) -> Game {
        Game {
            work: work
                .into_iter()
                .map(|w| {
                    let n = Entry::Work.number(&w.id).unwrap_or(0);
                    (Entry::Work.path(n), w)
                })
                .collect(),
            decisions: decisions
                .into_iter()
                .map(|d| {
                    let n = Entry::Decision.number(&d.id).unwrap_or(0);
                    (Entry::Decision.path(n), d)
                })
                .collect(),
            unread: Vec::new(),
        }
    }

    fn codes(problems: &[Problem]) -> Vec<&str> {
        problems.iter().map(|p| p.code.as_str()).collect()
    }

    #[test]
    fn ids_and_paths_are_read_and_written_with_four_digits() {
        assert_eq!(Entry::Work.id(32), "W-0032");
        assert_eq!(Entry::Decision.path(7), "decisions/D-0007.ron");
        assert_eq!(id_of("work/W-0032.md"), Some(("work".to_owned(), 32)));
        assert_eq!(
            id_of("decisions/D-0007.ron"),
            Some(("decision".to_owned(), 7))
        );
        for path in [
            "work/W-32.md",
            "work/W-00032.md",
            "work/W-0032.ron",
            "work/D-0032.md",
            "work/README.md",
            "decisions/D-0007.md",
            "game/work/W-0001.md",
            "W-0001.md",
        ] {
            assert_eq!(id_of(path), None, "{path}");
        }
        assert_eq!(Entry::of_kind("decision"), Some(Entry::Decision));
        assert_eq!(kinds()[0].ref_name(3), "refs/shuyi-crew/ids/work/0003");
    }

    #[test]
    fn a_work_item_reads_back_as_written() {
        let mut w = Work::new("W-0003", "The \"jump\": higher \\ floatier");
        w.blocked_by = vec!["W-0001".to_owned(), "W-0002".to_owned()];
        w.touches = vec![
            "src/player/{jump,fall}.rs".to_owned(),
            "assets/**".to_owned(),
        ];
        w.assumes = vec!["D-0001".to_owned()];
        w.rank = 3;
        w.model = "opus-5.5".to_owned();
        w.effort = "high".to_owned();
        w.agents = 2;
        w.done = Some("2026-12-19".to_owned());
        let text = w.text();
        assert_eq!(Work::parse(&text), Ok(w));
        let new = Work::new("W-0001", "A");
        assert_eq!(Work::parse(&new.text()), Ok(new));
    }

    #[test]
    fn a_work_item_reads_bare_values_crlf_and_comments() {
        let text = "---\r\nid: W-0001\r\ntitle: Jump\r\n# a note\r\nblocked_by: [W-0002, \"W-0003\"]\r\n\
                    touches: []\r\nassumes: []\r\nrank: 1\r\nmodel:\r\neffort:\r\nagents: 1\r\n\
                    done:\r\n---\r\nbody\r\n";
        let w = Work::parse(text).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(w.blocked_by, ["W-0002", "W-0003"]);
        assert_eq!(w.title, "Jump");
        assert_eq!(w.done, None);
        assert_eq!(w.body, "body\r\n");
    }

    #[test]
    fn a_wrong_work_item_says_what_is_wrong() {
        let good = Work::new("W-0001", "A").text();
        for (from, to, said) in [
            ("id: \"W-0001\"\n", "", "`id` is missing"),
            ("rank: 0", "rank: -1", "whole number"),
            ("rank: 0", "rank: 70000", "over"),
            ("effort: \"\"", "effort: huge", "`effort: huge`"),
            ("done:", "done: soon", "`done: soon`"),
            ("blocked_by: []", "blocked_by: [\"0002\"]", "`0002`"),
            ("assumes: []", "assumes: [\"W-0001\"]", "`W-0001`"),
            ("touches: []", "touches: src", "isn't a list"),
            ("touches: []", "touches: [\"a\" \"b\"]", "isn't a list"),
            ("touches: []", "touches: [\"\"]", "empty path"),
            ("title: \"A\"", "title: \"A", "isn't closed"),
            ("title: \"A\"", "title: \"A\" B", "after its quote"),
            ("agents: 1", "agents: 1\nstatus: todo", "`status` is none"),
            ("agents: 1", "agents: 1\nagents: 2", "given twice"),
            ("agents: 1", "agents 1", "isn't `key: value`"),
            ("---\n\n", "\n\n", "no closing"),
        ] {
            let text = good.replacen(from, to, 1);
            assert_ne!(text, good, "{from}");
            let e = Work::parse(&text).err().unwrap_or_default();
            assert!(e.contains(said), "{from} → {to}: {e}");
        }
        let e = Work::parse("id: W-0001\n").err().unwrap_or_default();
        assert!(e.contains("`---`"), "{e}");
    }

    #[test]
    fn a_decision_reads_back_as_written_and_refuses_an_unknown_field() {
        let mut d = Decision::new("D-0002", "Jumps hang 0.25 s", "Nick", "make it floatier");
        d.supersedes = vec!["D-0001".to_owned()];
        d.scope = vec!["src/player/**".to_owned()];
        let text = d.text().unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(Decision::parse(&text), Ok(d));
        let e = Decision::parse(&text.replacen("provisional", "status", 1));
        assert!(e.is_err());
        let e = Decision::parse(&text.replacen("\"D-0001\"", "\"7\"", 1))
            .err()
            .unwrap_or_default();
        assert!(e.contains("`7`"), "{e}");
    }

    #[test]
    fn a_cycle_between_two_items_names_both() {
        let mut a = work("W-0001");
        a.blocked_by = vec!["W-0002".to_owned()];
        let mut b = work("W-0002");
        b.blocked_by = vec!["W-0001".to_owned()];
        let problems = lint(&game(vec![a, b, work("W-0003")], Vec::new()));
        assert_eq!(codes(&problems), ["cycle"]);
        assert!(problems[0].what.contains("W-0001 W-0002"), "{problems:?}");
    }

    #[test]
    fn a_clean_game_has_no_problem() {
        let mut b = work("W-0002");
        b.blocked_by = vec!["W-0001".to_owned()];
        b.assumes = vec!["D-0001".to_owned()];
        let d = Decision::new("D-0001", "r", "Nick", "w");
        assert_eq!(lint(&game(vec![work("W-0001"), b], vec![d])), []);
    }

    #[test]
    fn each_lint_finds_its_problem() {
        let mut dangling = work("W-0001");
        dangling.assumes = vec!["D-0009".to_owned()];
        dangling.blocked_by = vec!["W-0008".to_owned()];
        dangling.agents = 0;
        let mut untitled = work("W-0002");
        untitled.title = " ".to_owned();
        let old = Decision::new("D-0001", "r", "Nick", "w");
        let mut new = Decision::new("D-0002", "r2", "", "w2");
        new.supersedes = vec!["D-0001".to_owned(), "D-0005".to_owned()];
        let mut g = game(vec![dangling, untitled], vec![old, new]);
        // A file that says another's id.
        let mut twin = work("W-0001");
        twin.title = "twin".to_owned();
        g.work.push(("work/W-0003.md".to_owned(), twin));
        let problems = lint(&g);
        let mut got = codes(&problems);
        got.sort_unstable();
        assert_eq!(
            got,
            [
                "dangling-assumes",
                "dangling-supersedes",
                "duplicate-id",
                "empty",
                "empty",
                "id-mismatch",
                "no-agents",
                "superseded-standing",
                "unknown-blocker",
            ],
            "{problems:#?}"
        );
        let said: Vec<String> = problems.iter().map(ToString::to_string).collect();
        let said = said.join("\n");
        for text in [
            "W-0001 assumes D-0009",
            "D-0001 is superseded by D-0002",
            "D-0002 supersedes D-0005",
            "W-0001 is the id of work/W-0001.md and work/W-0003.md",
            "decisions/D-0002.ron: `by` is empty",
        ] {
            assert!(said.contains(text), "{text}\n{said}");
        }
        // Superseded and no longer standing: no problem.
        let mut old = Decision::new("D-0001", "r", "Nick", "w");
        old.standing = false;
        let mut new = Decision::new("D-0002", "r2", "Nick", "w2");
        new.supersedes = vec!["D-0001".to_owned()];
        assert_eq!(lint(&game(Vec::new(), vec![old, new])), []);
    }

    #[test]
    fn a_blocker_that_is_done_is_known_and_ready_follows_rank_then_id() {
        let mut done = work("W-0001");
        done.done = Some("2026-12-01".to_owned());
        let mut late = work("W-0002");
        late.blocked_by = vec!["W-0001".to_owned()];
        late.rank = 5;
        let mut waits = work("W-0003");
        waits.blocked_by = vec!["W-0002".to_owned()];
        let first = work("W-0004");
        let g = game(vec![done, late, waits, first], Vec::new());
        assert_eq!(lint(&g), []);
        let ids: Vec<&str> = ready(&g).iter().map(|w| w.id.as_str()).collect();
        assert_eq!(ids, ["W-0004", "W-0002"]);
    }

    #[test]
    fn the_folders_are_read_a_readme_left_alone_and_a_misnamed_file_found() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-game-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let write = |path: &str, text: &str| {
            let path = dir.join(path);
            if let Some(parent) = path.parent() {
                std::fs::create_dir_all(parent).unwrap_or_else(|e| panic!("{e}"));
            }
            std::fs::write(path, text).unwrap_or_else(|e| panic!("{e}"));
        };
        write("work/README.md", "# Work items\n");
        write("work/W-0001.md", &work("W-0001").text());
        write("work/W-2.md", &work("W-0002").text());
        write("work/W-0003.md", "not an item");
        let d = Decision::new("D-0001", "r", "Nick", "w");
        write("decisions/D-0001.ron", &d.text().unwrap_or_default());
        let g = read(&dir).unwrap_or_else(|e| panic!("{e}"));
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(g.work.len(), 1);
        assert_eq!(g.decisions.len(), 1);
        let got: Vec<String> = lint(&g).iter().map(ToString::to_string).collect();
        assert_eq!(got.len(), 2, "{got:#?}");
        assert!(got[0].starts_with("bad-name  work/W-2.md"), "{got:#?}");
        assert!(got[1].starts_with("unreadable  work/W-0003.md"), "{got:#?}");
        assert!(read(&dir).is_ok_and(|g| g.work.is_empty()));
    }

    #[test]
    fn an_items_footprint_is_its_own_file_and_its_touches() {
        let mut w = work("W-0003");
        w.touches = vec![
            "src/jump.rs".to_owned(),
            "src/new.rs".to_owned(),
            "assets/**".to_owned(),
            "levels/".to_owned(),
            "src/jump.rs".to_owned(),
        ];
        let fp = footprint(&w, |p| p != "src/new.rs");
        let got: Vec<(&str, bool, &str)> = fp
            .paths
            .iter()
            .map(|p| (p.path.as_str(), p.planned, p.reasons[0].as_str()))
            .collect();
        assert_eq!(
            got,
            [
                ("work/W-0003.md", false, "its work item"),
                ("src/jump.rs", false, "touches"),
                ("src/new.rs", true, "touches"),
                ("assets/**", false, "touches"),
                ("levels/", false, "touches"),
            ]
        );
        assert_eq!(fp.resources.len(), 0);
        // It reads as footprint v1.
        let json = serde_json::to_string(&fp).unwrap_or_default();
        assert!(serde_json::from_str::<Footprint>(&json).is_ok(), "{json}");
    }

    #[test]
    fn two_items_conflict_when_their_touches_can_name_one_file() {
        let mut a = work("W-0001");
        a.touches = vec!["src/player/**".to_owned()];
        let mut b = work("W-0002");
        b.touches = vec!["src/player/jump.rs".to_owned()];
        let mut c = work("W-0003");
        c.touches = vec!["src/enemy/*.rs".to_owned(), "README.md".to_owned()];
        let got = conflicts(&[&a, &b, &c]);
        let rows: Vec<(&str, &str, bool, u16)> = got
            .pairs
            .iter()
            .map(|r| (r.a.as_str(), r.b.as_str(), r.together, r.score_permille))
            .collect();
        assert_eq!(
            rows,
            [
                ("W-0001", "W-0002", false, 1000),
                ("W-0001", "W-0003", true, 0),
                ("W-0002", "W-0003", true, 0),
            ]
        );
        assert!(got.pairs.iter().all(|r| r.trusted));
        assert_eq!(
            got.pairs[0].reasons,
            ["W-0001 touches src/player/**, W-0002 touches src/player/jump.rs"]
        );
        // One file both touch says so once; an item's own file is its own.
        c.touches = vec!["src/player/jump.rs".to_owned()];
        assert_eq!(
            conflicts(&[&b, &c]).pairs[0].reasons,
            ["both touch src/player/jump.rs"]
        );
        assert!(conflicts(&[&work("W-0004"), &work("W-0005")]).pairs[0].together);
        assert_eq!(conflicts(&[&a]).pairs.len(), 0);
    }
}
