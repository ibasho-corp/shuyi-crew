//! `shuyi-crew context <item>`: what one item needs in one pack within a
//! byte budget (ticket 3706, `docs/context.md`).
//!
//! Each section comes from a command the project's `shuyi-crew.ron` names
//! (`context.item`, `context.decisions`, `context.outlines`,
//! `context.docs`), its output taken as given; the standing rules from
//! `commands.charter`; the journal from the store. A section whose command
//! is left out gets the item's paths only. The planner's
//! [`pack`](shuyi_crew_plan::pack) lays the pack out and cuts it to the
//! budget; this module gathers, digests, issues the read id and prints.

use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

use serde_json::Value;
use shuyi_crew::answers::{self, Footprint, ItemV1};
use shuyi_crew_plan::{
    JOURNAL_EVENTS, PACK_BUDGET, PATH, PackInput, Part, ReadId, Section, item_text, pack_digest,
    paths_overlap, read_since, short,
};

use crate::charter;
use crate::config::Config;
use crate::git;
use crate::report;
use crate::run::{ProjectCommand, check_id};
use crate::store::{Event, Kind, Store, open_starts};
use shuyi_crew::conduct;

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew context <item> [--budget <bytes>] [--since <digest>] [--as <worker>] [--json]
                                  what <item> needs, in one pack of at
                                  most <bytes> (24576): the item and its
                                  acceptance, the standing rules and a
                                  read id, the decisions, outlines, docs
                                  and journal on its paths, and what was
                                  cut; --since: only the sections changed
  shuyi-crew context <item> --section <name>
                                  one section, whole: item, decisions,
                                  outlines, docs or journal
";

/// The tag of `context --json`'s answer.
pub const SCHEMA: &str = "shuyi-crew/context/v1";

/// `context`'s arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Args {
    /// The item.
    pub item: String,
    /// The budget, in bytes.
    pub budget: usize,
    /// The digest of an earlier pack.
    pub since: Option<String>,
    /// The worker the read id is issued to.
    pub worker: Option<String>,
    /// Print the pack as JSON.
    pub json: bool,
    /// Print this section alone, whole.
    pub section: Option<Section>,
}

/// `words`, after `context`, as its arguments.
pub fn parse(words: &[&str]) -> Result<Args, String> {
    let [item, rest @ ..] = words else {
        return Err("`context` takes an item: `context <item>`".to_owned());
    };
    if item.starts_with('-') {
        return Err(format!(
            "`context` takes an item first, not `{item}`: `context <item>`"
        ));
    }
    check_id(item)?;
    let mut args = Args {
        item: (*item).to_owned(),
        budget: PACK_BUDGET,
        since: None,
        worker: None,
        json: false,
        section: None,
    };
    let mut flags = 0;
    let mut words = rest;
    loop {
        words = match words {
            [] => break,
            ["--json", rest @ ..] => {
                args.json = true;
                flags += 1;
                rest
            }
            ["--budget", n, rest @ ..] => {
                args.budget = n.parse().ok().filter(|&n| n > 0).ok_or_else(|| {
                    format!("`--budget` takes a whole number of bytes from 1, not `{n}`")
                })?;
                flags += 1;
                rest
            }
            ["--since", d, rest @ ..] => {
                if read_since(d).is_none() {
                    return Err(format!(
                        "`--since` takes a pack's digest, `pack:` and six short digests, \
                         not `{d}`"
                    ));
                }
                args.since = Some((*d).to_owned());
                flags += 1;
                rest
            }
            ["--as", worker, rest @ ..] => {
                args.worker = Some((*worker).to_owned());
                flags += 1;
                rest
            }
            ["--section", name, rest @ ..] => {
                args.section = Some(match Section::named(name) {
                    Some(Section::Rules) => {
                        return Err(
                            "the rules are read with `shuyi-crew charter`, which gives a read id"
                                .to_owned(),
                        );
                    }
                    Some(section) => section,
                    None => {
                        return Err(format!(
                            "`--section` takes item, decisions, outlines, docs or journal, \
                             not `{name}`"
                        ));
                    }
                });
                rest
            }
            [other, ..] => return Err(format!("`context` doesn't take `{other}`")),
        };
    }
    if args.section.is_some() && flags > 0 {
        return Err("`--section` prints one section whole: it takes no other flag".to_owned());
    }
    Ok(args)
}

/// Runs `context` in the project's root `root`.
pub fn run(root: &Path, config: &Config, args: &Args) -> Result<ExitCode, String> {
    let item = args.item.as_str();
    let footprint = footprint(root, config, item)?;
    if let Some(section) = args.section {
        let text = match section {
            Section::Item => read_item(root, item, config)?.printed(item),
            Section::Journal => journal(root, item, &footprint, None)?,
            _ => gathered(root, config, item, &footprint, section)?,
        };
        print!("{text}");
        return Ok(ExitCode::SUCCESS);
    }

    let read = read_item(root, item, config)?;
    let now = charter::read(root, &config.commands)?;
    let mut parts = Vec::new();
    for section in Section::ORDER {
        let text = match section {
            Section::Item => read.printed(item),
            Section::Rules => rules_text(&now),
            Section::Journal => journal(root, item, &footprint, Some(JOURNAL_EVENTS))?,
            _ => gathered(root, config, item, &footprint, section)?,
        };
        // The item's digest is of the item as gathered, not as printed:
        // nesting its headings is printing only (ticket 0072).
        let digest = match section {
            Section::Item => charter::digest(&read.section(item)),
            _ => charter::digest(&text),
        };
        parts.push(Part {
            section,
            digest,
            text,
            reference: reference(item, section),
        });
    }
    let digest = pack_digest(
        &parts
            .iter()
            .map(|p| (p.section, p.digest.as_str()))
            .collect::<Vec<_>>(),
    );
    let left_out = match args.since.as_deref().and_then(read_since) {
        Some(old) => unchanged(&mut parts, &old),
        None => Vec::new(),
    };
    if parts.is_empty() {
        if args.json {
            let value = serde_json::json!({
                "schema": SCHEMA,
                "item": item,
                "digest": digest,
                "unchanged": true,
            });
            println!("{value}");
        } else {
            println!("unchanged    {digest}: nothing changed since that pack");
        }
        return Ok(ExitCode::SUCCESS);
    }
    // The pack prints the rules verbatim, so it issues a read id: never
    // when `--since` left them out.
    let read_id = if parts.iter().any(|p| p.section == Section::Rules) {
        let worker = charter::worker(root, args.worker.as_deref())?;
        let id = charter::issue(root, &worker, &now.digest)?;
        Some(ReadId { read: id, worker })
    } else {
        None
    };
    let input = PackInput {
        item: item.to_owned(),
        goal: read.goal,
        acceptance: read.acceptance,
        parts,
        left_out,
        rules: charter::rule_ids(&now.text),
        charter: now.digest,
        read: read_id,
        digest,
    };
    print_pack(&input, args)?;
    Ok(ExitCode::SUCCESS)
}

/// Leaves out of `parts` each section whose digest is the one `old` has,
/// and returns those.
fn unchanged(parts: &mut Vec<Part>, old: &[(Section, String)]) -> Vec<Section> {
    let mut left_out = Vec::new();
    parts.retain(|p| {
        let same = old
            .iter()
            .any(|(s, d)| *s == p.section && d == short(&p.digest));
        if same {
            left_out.push(p.section);
        }
        !same
    });
    left_out
}

/// Packs `input` to the budget and prints it: its byte count and warnings
/// on standard error, the pack (or its JSON) on standard output.
fn print_pack(input: &PackInput, args: &Args) -> Result<(), String> {
    let pack = shuyi_crew_plan::pack(input, args.budget);
    // The byte count is the conductor's and the evals', never the
    // worker's: standard error and `--json`, not the pack's text.
    eprintln!(
        "shuyi-crew: the pack of {} is {} of {} bytes",
        input.item, pack.bytes, pack.budget
    );
    for warning in &pack.warnings {
        eprintln!("shuyi-crew: warning: {warning}");
    }
    if !args.json {
        print!("{}", pack.text);
        return Ok(());
    }
    let mut value = serde_json::to_value(&pack).map_err(|e| e.to_string())?;
    if let Value::Object(map) = &mut value {
        map.insert("schema".to_owned(), Value::from(SCHEMA));
        map.insert("item".to_owned(), Value::from(input.item.as_str()));
        map.insert("digest".to_owned(), Value::from(input.digest.as_str()));
        map.insert(
            "read".to_owned(),
            serde_json::to_value(&input.read).map_err(|e| e.to_string())?,
        );
        map.insert(
            "left_out".to_owned(),
            serde_json::to_value(&input.left_out).map_err(|e| e.to_string())?,
        );
    }
    println!("{value}");
    Ok(())
}

/// Where a section's whole is.
fn reference(item: &str, section: Section) -> String {
    match section {
        Section::Rules => "shuyi-crew charter".to_owned(),
        _ => format!("shuyi-crew context {item} --section {}", section.name()),
    }
}

/// `item`'s footprint, from `commands.footprint`.
fn footprint(root: &Path, config: &Config, item: &str) -> Result<Footprint, String> {
    let command = ProjectCommand::new(
        "commands.footprint",
        &config.commands.footprint,
        &[("{id}", item)],
    );
    answers::read(&command.json(root)?).map_err(|e| {
        format!(
            "{} printed a footprint of {item} that isn't footprint v1 \
             (docs/shuyi-crew-ron.md): {e}",
            command.name()
        )
    })
}

/// The item as the pack needs it.
struct Read {
    title: String,
    /// The goal the closing block restates.
    goal: String,
    /// Whether `context.item` printed it: only then is the goal shown in
    /// the item section.
    printed: bool,
    text: String,
    acceptance: Vec<String>,
}

impl Read {
    /// The item's section as gathered: what its digest is of.
    fn section(&self, item: &str) -> String {
        self.text_with(item, &self.text)
    }

    /// The item's section as printed: as gathered, its text's headings
    /// nested under the section ([`nest_headings`]).
    fn printed(&self, item: &str) -> String {
        self.text_with(item, &nest_headings(&self.text))
    }

    fn text_with(&self, item: &str, text: &str) -> String {
        let goal = if self.printed { self.goal.as_str() } else { "" };
        item_text(item, &self.title, goal, text, &self.acceptance)
    }
}

/// How many levels an item's own headings are pushed down: the pack's
/// sections are `##`, so the item's `##` prints as `####`.
const NEST: usize = 2;

/// `text` with each ATX heading line (`#` to `######` then a space,
/// outside a fenced code block) pushed down [`NEST`] levels, capped at
/// `######`, so an item's own headings can't read as the pack's sections
/// (ticket 0072). A line opening with three or more backticks or tildes
/// opens a fence; one opening with three or more of the same closes it.
/// Every other line is kept as it is.
fn nest_headings(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 16);
    let mut fence: Option<char> = None;
    for line in text.split_inclusive('\n') {
        let start = line.trim_start();
        let mark = start.chars().next().filter(|c| matches!(c, '`' | '~'));
        if let Some(c) = mark
            && start.chars().take_while(|&x| x == c).count() >= 3
            && fence.is_none_or(|f| f == c)
        {
            fence = if fence.is_some() { None } else { Some(c) };
            out.push_str(line);
            continue;
        }
        let hashes = line.bytes().take_while(|&b| b == b'#').count();
        let rest = &line[hashes..];
        if fence.is_none() && (1..=6).contains(&hashes) && rest.starts_with(' ') {
            out.push_str(&"#".repeat((hashes + NEST).min(6)));
            out.push_str(rest);
        } else {
            out.push_str(line);
        }
    }
    out
}

/// `item`, from `context.item` (without it, its id alone), and what its
/// open start was scored against after its text ([`speculative`]): in the
/// item section, which is never cut.
fn read_item(root: &Path, item: &str, config: &Config) -> Result<Read, String> {
    let mut read = given_item(root, config, item)?;
    let scored = speculative(root, item, config)?;
    if !scored.is_empty() {
        read.text = format!("{}\n\n{scored}", read.text.trim_end_matches('\n'));
    }
    // The user's scope change its worker hasn't answered (ticket 0158).
    let amended = match Store::open(root) {
        Ok(store) => crate::scope::open_block(&store.events()?, item),
        Err(_) => String::new(),
    };
    if !amended.is_empty() {
        read.text = format!("{}\n\n{amended}", read.text.trim_end_matches('\n'));
    }
    Ok(read)
}

/// What `item`'s open start was scored against (ticket 0125), from the
/// journal: the brief's line again, and for each of those items journaled
/// `finish … landed` whose landing this run's branch doesn't have yet
/// ([`has_landing`]), the shared files it changed (its report's paths)
/// and to merge main now. Empty for a clean item, or one with no open
/// start here.
fn speculative(root: &Path, item: &str, config: &Config) -> Result<String, String> {
    let Ok(store) = Store::open(root) else {
        return Ok(String::new());
    };
    let events = store.events()?;
    let Some(start) = open_starts(&events)
        .into_iter()
        .find(|s| matches!(&s.kind, Kind::Start { item: i, parent: None, .. } if i == item))
    else {
        return Ok(String::new());
    };
    let Kind::Start { scored_against, .. } = &start.kind else {
        return Ok(String::new());
    };
    let main = report::target(config);
    let Some(line) = conduct::scored_line(scored_against, &main) else {
        return Ok(String::new());
    };
    let mut out = line;
    let started = events.iter().position(|e| e.id == start.id).unwrap_or(0);
    for against in scored_against {
        let Some(landed) = last_landing(&events, &against.item) else {
            continue;
        };
        let has = match &start.branch {
            Some(branch) => has_landing(root, branch, &main, &landed),
            None => true,
        };
        // A landing with no commit to check is told only after the start.
        if has || (landed.commit.is_none() && landed.at < started) {
            continue;
        }
        let changed = match &landed.paths {
            None => "its report isn't in this journal, so which files it changed isn't known \
                     here"
                .to_owned(),
            Some(paths) => match fs::read_to_string(store.dir().join(paths)) {
                Err(_) => format!(
                    "its report's list of changed files ({paths}) can't be read, so which \
                     files it changed isn't known here"
                ),
                Ok(text) => {
                    let shared: Vec<String> =
                        text.lines()
                            .map(str::trim)
                            .filter(|p| {
                                against.resources.iter().any(|r| {
                                    r.strip_prefix(PATH).is_some_and(|r| paths_overlap(r, p))
                                })
                            })
                            .map(str::to_owned)
                            .collect();
                    if shared.is_empty() {
                        "it changed none of the files you share".to_owned()
                    } else {
                        format!(
                            "it changed {} of the files you share",
                            conduct::resources_list(&shared)
                        )
                    }
                }
            },
        };
        let _ = write!(
            out,
            "\n- **Landed first:** `{}` landed ({}); {changed}. Merge `{main}` now (`git merge \
             {main}`) and rerun the checks.",
            against.item, landed.id
        );
    }
    Ok(out)
}

/// An item's landing, as the journal has it.
struct Landed {
    /// Its `finish … landed` event.
    id: String,
    /// That event's place in the journal.
    at: usize,
    /// When it was written, seconds since the epoch.
    when: u64,
    /// The commit it landed: its landing's `merge` step's, else the
    /// commit its finish was written at.
    commit: Option<String>,
    /// Its run's report's paths, a store ref: the report of the start the
    /// finish names, else the item's last before the finish.
    paths: Option<String>,
}

/// The last `finish … landed` of `item` in `events`, with what it landed
/// and its report's paths, read from the whole journal before it.
fn last_landing(events: &[Event], item: &str) -> Option<Landed> {
    let at = events.iter().rposition(|e| {
        matches!(&e.kind, Kind::Finish { item: i, outcome, .. } if i == item && outcome == "landed")
    })?;
    let finish = &events[at];
    let run = match &finish.kind {
        Kind::Finish { start, .. } => start.clone(),
        _ => None,
    };
    let before = &events[..=at];
    let merged = before.iter().rev().find_map(|e| match &e.kind {
        Kind::LandStep {
            item: i,
            step,
            ok: true,
            commit: Some(c),
            ..
        } if i == item && step == "merge" => Some(c.clone()),
        _ => None,
    });
    let report = |of_run: bool| {
        before.iter().rev().find_map(|e| match &e.kind {
            Kind::Report {
                item: i,
                start,
                paths,
                ..
            } if i == item && (!of_run || run.as_ref() == Some(start)) => Some(paths.clone()),
            _ => None,
        })
    };
    Some(Landed {
        id: finish.id.clone(),
        at,
        when: finish.at,
        commit: merged.or_else(|| finish.head.clone()),
        paths: report(true).or_else(|| report(false)),
    })
}

/// Whether `branch` has `landed`: it contains its commit, or (a landing
/// by pull request, squashed or merged on the host, whose commit `main`
/// may not contain) its merge base with `main` was committed after the
/// landing was journaled. False when git can't say.
fn has_landing(root: &Path, branch: &str, main: &str, landed: &Landed) -> bool {
    if let Some(commit) = &landed.commit
        && git::run(root, &["merge-base", "--is-ancestor", commit, branch])
            .is_ok_and(|out| out.status.success())
    {
        return true;
    }
    let Ok(out) = git::run(root, &["merge-base", branch, main]) else {
        return false;
    };
    let base = String::from_utf8_lossy(&out.stdout).trim().to_owned();
    if !out.status.success() || base.is_empty() {
        return false;
    }
    git::run(root, &["show", "-s", "--format=%ct", &base])
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .trim()
                .parse::<u64>()
                .ok()
        })
        .is_some_and(|t| t > landed.when)
}

/// `item`, from `context.item`; without it, its id alone.
fn given_item(root: &Path, config: &Config, item: &str) -> Result<Read, String> {
    let Some(line) = config.context.as_ref().and_then(|c| c.item.as_ref()) else {
        return Ok(Read {
            title: String::new(),
            goal: format!("item {item} (read it yourself: no command prints it)"),
            printed: false,
            text: "shuyi-crew.ron names no `context.item`: read the item yourself.".to_owned(),
            acceptance: Vec::new(),
        });
    };
    let command = ProjectCommand::new("context.item", line, &[("{id}", item)]);
    let read: ItemV1 = answers::read(&command.json(root)?).map_err(|e| {
        format!(
            "{} printed an item that isn't item v1 (docs/context.md): {e}",
            command.name()
        )
    })?;
    let goal = read
        .goal
        .filter(|g| !g.trim().is_empty())
        .unwrap_or_else(|| read.title.clone());
    Ok(Read {
        title: read.title,
        goal,
        printed: true,
        text: charter::canonical(&read.text.unwrap_or_default()),
        acceptance: read.acceptance,
    })
}

/// The rules' section: the charter verbatim, or why there is none.
fn rules_text(now: &charter::Now) -> String {
    if !now.named {
        return "shuyi-crew.ron names no `commands.charter`: no standing rules, and a read \
                id still guards each state-changing call.\n"
            .to_owned();
    }
    if now.text.is_empty() {
        return "`commands.charter` printed no rule.\n".to_owned();
    }
    now.text.clone()
}

/// The paths of `footprint`, as it lists them.
fn paths(footprint: &Footprint) -> Vec<&str> {
    footprint.paths.iter().map(|p| p.path.as_str()).collect()
}

/// A path `{paths}` may hold, double-quoted: no character a shell reads
/// inside double quotes, and not read as a flag.
fn quotable(path: &str) -> bool {
    !path.is_empty()
        && !path.starts_with('-')
        && !path
            .chars()
            .any(|c| matches!(c, '"' | '%' | '$' | '`' | '!' | '^' | '\\') || c.is_control())
}

/// The section `section` (decisions, outlines or docs) from its command,
/// the paths on its standard input, one a line, and in `{paths}`; its
/// paths only when the project names none.
fn gathered(
    root: &Path,
    config: &Config,
    item: &str,
    footprint: &Footprint,
    section: Section,
) -> Result<String, String> {
    let context = config.context.clone().unwrap_or_default();
    let line = match section {
        Section::Decisions => context.decisions,
        Section::Outlines => context.outlines,
        Section::Docs => context.docs,
        Section::Item | Section::Rules | Section::Journal => None,
    };
    let field = format!("context.{}", section.name());
    let paths = paths(footprint);
    let Some(line) = line else {
        let mut out = format!("shuyi-crew.ron names no `{field}`: the paths only.\n");
        if paths.is_empty() {
            out.push_str("(its footprint has no path)\n");
        }
        for path in &paths {
            out.push_str(path);
            out.push('\n');
        }
        return Ok(out);
    };
    // The docs may answer from the item alone; the others need a path.
    if paths.is_empty() && section != Section::Docs {
        return Ok(format!(
            "its footprint has no path, so `{field}` wasn't run.\n"
        ));
    }
    let mut quoted = Vec::new();
    for path in &paths {
        if quotable(path) {
            quoted.push(format!("\"{path}\""));
        } else if line.contains("{paths}") {
            eprintln!(
                "shuyi-crew: warning: `{field}`'s `{{paths}}` leaves out `{path}`, which a \
                 shell would read: it is on the command's standard input only"
            );
        }
    }
    let joined = quoted.join(" ");
    let command = ProjectCommand::new(&field, &line, &[("{id}", item), ("{paths}", &joined)]);
    let mut input = paths.join("\n");
    input.push('\n');
    let out = charter::canonical(&command.output_with(root, Some(&input))?);
    if out.is_empty() {
        return Ok(format!("`{field}` printed nothing for its paths.\n"));
    }
    Ok(out)
}

/// The journal events on `item` and its resources, newest first: the last
/// `limit` of them, or all.
fn journal(
    root: &Path,
    item: &str,
    footprint: &Footprint,
    limit: Option<usize>,
) -> Result<String, String> {
    let events = Store::open(root)?.events()?;
    let on = On::new(item, footprint, &events);
    let mut lines: Vec<String> = events.iter().rev().filter_map(|e| on.line(e)).collect();
    let all = lines.len();
    if let Some(limit) = limit {
        lines.truncate(limit);
    }
    if lines.is_empty() {
        return Ok("no journal event on it or its resources yet.\n".to_owned());
    }
    let mut out = String::new();
    for line in &lines {
        out.push_str(line);
        out.push('\n');
    }
    if lines.len() < all {
        let _ = writeln!(out, "({} older events)", all - lines.len());
    }
    Ok(out)
}

/// What an event must be on to be in an item's journal section.
struct On<'a> {
    /// The item.
    item: &'a str,
    /// The branches it was started on.
    branches: BTreeSet<&'a str>,
    /// Its declared resources.
    resources: BTreeSet<&'a str>,
    /// Its paths.
    paths: Vec<&'a str>,
    /// The pairs that conflicted on its paths, each in order: their later
    /// `cleared` is on it too.
    pairs: BTreeSet<(&'a str, &'a str)>,
}

/// The pair `a`, `b`, in order, so either way round is one pair.
fn pair<'a>(a: &'a str, b: &'a str) -> (&'a str, &'a str) {
    if a <= b { (a, b) } else { (b, a) }
}

impl<'a> On<'a> {
    fn new(item: &'a str, footprint: &'a Footprint, events: &'a [Event]) -> Self {
        let branches = events
            .iter()
            .filter_map(|e| match &e.kind {
                Kind::Start { item: i, .. } if i == item => e.branch.as_deref(),
                _ => None,
            })
            .collect();
        let mut on = Self {
            item,
            branches,
            resources: footprint.resources.iter().map(|r| r.id.as_str()).collect(),
            paths: paths(footprint),
            pairs: BTreeSet::new(),
        };
        for e in events {
            if let Kind::Conflict { a, b, paths, .. } = &e.kind
                && paths.iter().any(|p| on.path(p))
            {
                on.pairs.insert(pair(a, b));
            }
        }
        on
    }

    /// Whether the path `p` is one of the item's: the same, or one in a
    /// folder of the other. A glob matches only as written.
    fn path(&self, p: &str) -> bool {
        self.paths.iter().any(|f| {
            *f == p
                || (f.ends_with('/') && p.starts_with(f))
                || (p.ends_with('/') && f.starts_with(p))
        })
    }

    /// Whether the resource `r` is one of the item's.
    fn resource(&self, r: &str) -> bool {
        match r.strip_prefix("path:") {
            Some(p) => self.path(p),
            None => self.resources.contains(r),
        }
    }

    /// `event`'s line, if it is on the item or its resources.
    fn line(&self, event: &Event) -> Option<String> {
        let id = &event.id;
        let branch = event.branch.as_deref().unwrap_or("no branch");
        let mine = |i: &str| i == self.item;
        let side = |b: &str| self.branches.contains(b);
        match &event.kind {
            Kind::Start { item, .. } if mine(item) => Some(format!("{id}  start on {branch}")),
            Kind::Finish { item, outcome, .. } if mine(item) => {
                Some(format!("{id}  finish on {branch}: {outcome}"))
            }
            Kind::OutcomeUnknown { item, start, why } if mine(item) => {
                Some(format!("{id}  outcome unknown of {start}: {why}"))
            }
            Kind::Rework { item, caused_by } if mine(item) || mine(caused_by) => {
                Some(format!("{id}  rework of {item}, caused by {caused_by}"))
            }
            Kind::LandLock {
                item, action, why, ..
            } if mine(item) => Some(format!("{id}  land lock: {action} ({why})")),
            Kind::LandQueued { item, behind, .. } if mine(item) => Some(format!(
                "{id}  land queued behind {}",
                behind
                    .as_deref()
                    .unwrap_or("a landing whose record can't be read")
            )),
            Kind::LandReleased { item, why, .. } if mine(item) => {
                Some(format!("{id}  land lock let go of, not landed ({why})"))
            }
            Kind::LandStep {
                item,
                step,
                ok,
                code,
                ..
            } if mine(item) => {
                let how = match (ok, code) {
                    (true, _) => "passed".to_owned(),
                    (false, Some(code)) => format!("failed (exit {code})"),
                    (false, None) => "failed".to_owned(),
                };
                Some(format!("{id}  land step {step} {how}"))
            }
            Kind::MergeHeld { item, why, .. } if mine(item) => {
                Some(format!("{id}  pull request not merged yet ({why})"))
            }
            Kind::MergeDone { item, .. } if mine(item) => {
                Some(format!("{id}  pull request merged by land"))
            }
            Kind::MergeRefused { item, why, .. } if mine(item) => {
                Some(format!("{id}  merge refused ({why})"))
            }
            Kind::MergeUnknown { item, why, .. } if mine(item) => {
                Some(format!("{id}  merge not known ({why})"))
            }
            Kind::Preview {
                item, action, why, ..
            } if mine(item) => Some(match why {
                Some(why) => format!("{id}  preview {action} ({why})"),
                None => format!("{id}  preview {action}"),
            }),
            Kind::Claim { resources } if resources.iter().any(|r| self.resource(r)) => {
                Some(format!("{id}  claim by {branch}: {}", resources.join(", ")))
            }
            Kind::Release {
                holder,
                resources,
                why,
            } if resources.iter().any(|r| self.resource(r)) => Some(format!(
                "{id}  release by {holder}: {} ({why})",
                resources.join(", ")
            )),
            Kind::Conflict { a, b, paths, .. }
                if side(a) || side(b) || paths.iter().any(|p| self.path(p)) =>
            {
                Some(format!("{id}  conflict {a} / {b}: {}", paths.join(", ")))
            }
            Kind::Cleared { a, b, why }
                if side(a) || side(b) || self.pairs.contains(&pair(a, b)) =>
            {
                Some(match why {
                    Some(why) => format!("{id}  cleared {a} / {b} ({why})"),
                    None => format!("{id}  cleared {a} / {b}"),
                })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_items_headings_nest_two_levels_outside_a_fence() {
        let text = "# One\n## Two\n### Three\n#### Four\n##### Five\n###### Six\n\
                    ####### Seven\n#hashtag\n#\nbody ## not\n\
                    ```md\n## not a heading\n~~~\n# still not\n```\n\
                    ~~~~\n# not either\n~~~~\n## Again";
        let want = "### One\n#### Two\n##### Three\n###### Four\n###### Five\n###### Six\n\
                    ####### Seven\n#hashtag\n#\nbody ## not\n\
                    ```md\n## not a heading\n~~~\n# still not\n```\n\
                    ~~~~\n# not either\n~~~~\n#### Again";
        assert_eq!(nest_headings(text), want);
        assert_eq!(nest_headings(""), "");
        assert_eq!(nest_headings("plain\n"), "plain\n");
    }

    #[test]
    fn the_arguments_are_checked() {
        let a = parse(&["0001", "--json", "--budget", "100", "--as", "w1"])
            .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            a,
            Args {
                item: "0001".to_owned(),
                budget: 100,
                since: None,
                worker: Some("w1".to_owned()),
                json: true,
                section: None,
            }
        );
        let s = parse(&["0001", "--section", "outlines"]).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(s.section, Some(Section::Outlines));
        for bad in [
            &["--json"][..],
            &[],
            &["0001", "--budget", "0"],
            &["0001", "--since", "sha256:x"],
            &["0001", "--section", "rules"],
            &["0001", "--section", "closing"],
            &["0001", "--section", "docs", "--json"],
            &["a;b"],
            &["0001", "--frob"],
        ] {
            assert!(parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn a_path_a_shell_would_read_is_not_quoted() {
        for good in [
            "src/a.rs",
            "a b/c.rs",
            "crates/*/src/",
            "docs/adr/0001-x.md",
        ] {
            assert!(quotable(good), "{good}");
        }
        for bad in [
            "", "-x", "a\"b", "a$b", "%PATH%", "a`b", "a!b", "a\\b", "a\nb",
        ] {
            assert!(!quotable(bad), "{bad:?}");
        }
    }

    fn event(n: u64, branch: &str, kind: Kind) -> Event {
        Event {
            v: 1,
            id: format!("E{n}"),
            at: n,
            branch: Some(branch.to_owned()),
            head: None,
            kind,
        }
    }

    /// A start of `item` in the worktree `w`, with nothing more.
    fn start(item: &str) -> Kind {
        Kind::Start {
            item: item.to_owned(),
            worktree: "w".to_owned(),
            session: None,
            parent: None,
            harness: None,
            effort: None,
            model: None,
            agents: None,
            scored_against: Vec::new(),
        }
    }

    #[test]
    fn the_journal_is_the_events_on_the_item_its_branches_and_its_resources() {
        let footprint: Footprint = answers::read(&serde_json::json!({
            "paths": [{"path": "src/", "planned": false, "reasons": []},
                      {"path": "a.rs", "planned": false, "reasons": []}],
            "resources": [{"id": "registry", "kind": "Exclusive", "reasons": []}],
        }))
        .unwrap_or_else(|e| panic!("{e}"));
        let events = [
            event(1, "t1", start("0001")),
            event(
                2,
                "t2",
                Kind::Claim {
                    resources: vec!["path:src/b.rs".to_owned()],
                },
            ),
            event(
                3,
                "t2",
                Kind::Claim {
                    resources: vec!["path:other.rs".to_owned()],
                },
            ),
            event(
                4,
                "t3",
                Kind::Claim {
                    resources: vec!["registry".to_owned()],
                },
            ),
            event(
                5,
                "main",
                Kind::Cleared {
                    a: "t1".to_owned(),
                    b: "main".to_owned(),
                    why: None,
                },
            ),
            event(6, "main", start("0002")),
            // Two other items' branches conflict on its path, then clear;
            // another pair clears that never conflicted on it.
            event(
                7,
                "main",
                Kind::Conflict {
                    a: "x".to_owned(),
                    b: "y".to_owned(),
                    paths: vec!["a.rs".to_owned()],
                    mechanical: vec![],
                    pr: None,
                },
            ),
            event(
                8,
                "main",
                Kind::Cleared {
                    a: "y".to_owned(),
                    b: "x".to_owned(),
                    why: None,
                },
            ),
            event(
                9,
                "main",
                Kind::Cleared {
                    a: "x".to_owned(),
                    b: "z".to_owned(),
                    why: None,
                },
            ),
        ];
        let on = On::new("0001", &footprint, &events);
        let lines: Vec<String> = events.iter().filter_map(|e| on.line(e)).collect();
        assert_eq!(
            lines,
            [
                "E1  start on t1",
                "E2  claim by t2: path:src/b.rs",
                "E4  claim by t3: registry",
                "E5  cleared t1 / main",
                "E7  conflict x / y: a.rs",
                "E8  cleared y / x",
            ]
        );
    }
}
