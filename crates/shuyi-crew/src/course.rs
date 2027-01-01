//! A course and the autopilot (ticket 3732): `shuyi-crew course`, `mode`,
//! `retry`, `clear-failed` and `sign-off`, and what `plan` reads of them.
//!
//! - **A course** is a goal the user set, unfolded through the project's
//!   `graph` command into its items and every item they wait on
//!   (`shuyi_crew_plan::unfold`). `plan` takes its items first, and
//!   nothing off it without `--fill`.
//! - **The user's attention**: attended (the default), each item that
//!   needs the user is asked and held with code `human`; hands-off, it is
//!   held with code `hands-off` and nothing is asked.
//! - **The retry bound**: a failure is an item's failed landing step or
//!   refused `done`; failures count once per execution (its first run, and
//!   each `retry` the conductor hands out), and past `retry.bound` fix
//!   attempts `plan` holds the item with code `failed` until the user's
//!   `clear-failed`.
//! - **A sign-off** is the user's look at an item's result, recorded with
//!   its patch's identity ([`crate::patch`]): `land` refuses a sign-off item
//!   whose patch changed since.
//!
//! Each of these but the course's end report changes the plan, so it
//! quotes a fresh read id, as every state-changing call does (3705).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use shuyi_crew::answers::{self, GraphItem, GraphV1, HumanV1};
use shuyi_crew::secret;
use shuyi_crew_plan::{
    Attention, Course, Failed, Human, Item, ItemId, Open, Params, Target, unfold,
};

pub mod order;

use crate::config::Config;
use crate::git;
use crate::patch;
use crate::plan;
use crate::refusal;
use crate::run::{ProjectCommand, check_id};
use crate::store::{Event, GivenBranch, Group, Kind, Store, Writer, open_starts, start_item};

/// The help lines of these subcommands.
pub const HELP: &str = "\
\x20 shuyi-crew course <goal>... [--fill] [--title <words>]
            [--group <name>=<id>,<id>...]... [--harness <h>] [--agents <n>] [--chats] --ack R<n>
                                  set the course: <goal> is a milestone, an
                                  id, ids `a,b`, or a range `a-b` of the
                                  project's `graph` command, unfolded with
                                  every item it waits on; `plan` takes its
                                  items first and, without --fill, nothing
                                  off it. --title and --group are the
                                  conductor's words for it (never a secret
                                  value or a file's contents). Prints the
                                  course: each item's wave, or its hold;
                                  --harness: then runs `step` and prints its
                                  answer, the first launches, as the last
                                  line (ticket 0102). --agents: the most
                                  workers the user allows at once; the
                                  course keeps it, and every later call
                                  uses it untold (ticket 0193)
  shuyi-crew course --add <id>... [--group <name>=<id>,<id>...]...
            [--branch <item>=<branch>]... [--pr <item>=<n>]...
            [--harness <h>] [--agents <n>] --ack R<n>
                                  add items to the course in force, each
                                  with every open item it waits on, keeping
                                  its goal, title, groups and lines; a
                                  --group puts its ids in that group,
                                  beside the ones it has (a new name adds
                                  a group). --branch: the item
                                  already has a branch (its worktree is
                                  made there now, read for an item only
                                  that branch carries), and `step` starts
                                  it there, never on a new branch; --pr:
                                  that branch's open pull request, which
                                  the worker's brief names (ticket 0120).
                                  --branch and --pr go alone too.
                                  --agents changes the limit the course
                                  keeps
  shuyi-crew course [--add <id>...] [--order <group>]... [--next <id or group>]...
            [--not-next <id or group>]... [--harness <h>] --ack R<n>
                                  what gets the next free slot (ticket 0281):
                                  --order puts the named groups first, in the
                                  order given; --next marks a ticket or a
                                  group to go ahead of everything, with what
                                  it waits for on the course, until it landed,
                                  and --not-next takes the mark off. No run
                                  is stopped for it. With --add, in one call
  shuyi-crew course --end --ack R<n>
                                  end the course: every ready item again
  shuyi-crew course --report      the end report, for the user: what landed,
                                  what waits on them and why, then what was
                                  assumed and how to turn it off
  shuyi-crew mode hands-off|attended --ack R<n>
                                  hands-off: every item that needs the user
                                  is held, nothing asked; attended (the
                                  default): each is asked as it is ready
  shuyi-crew retry <item> --ack R<n>
                                  hand out the next fix attempt of <item>,
                                  after its last failure: prints the lines
                                  its brief carries; refused (exit 3) with
                                  no failure to answer, or past the bound
  shuyi-crew clear-failed <item> --ack R<n>
                                  the user's, once the cause is fixed: lets
                                  an item held `failed` run again
  shuyi-crew sign-off <item> [--branch <b>] --ack R<n>
                                  the user's sign-off on <item>'s result at
                                  its patch now (its open start's branch, or
                                  <b>): `land` lands it while its patch is
                                  unchanged
";

/// The arguments of these subcommands.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Args {
    /// Add items to the course in force, or give items their branch
    /// (ticket 0120).
    Add(Added),
    /// Set a course.
    Course {
        goal: Vec<String>,
        fill: bool,
        title: Option<String>,
        groups: Vec<Group>,
        /// The harness `step` launches the first workers in, when given.
        harness: Option<String>,
        /// The user's agent count, which the course keeps (ticket 0193).
        agents: Option<u32>,
        /// The conductor's prose in place of the step's JSON (ticket 0122).
        prose: bool,
        /// Its workers are chats of their own (ticket 0097).
        chats: bool,
    },
    /// End it.
    End,
    /// Print the end report.
    Report,
    /// Set the user's attention.
    Mode(Attention),
    /// Hand out a fix attempt.
    Retry(String),
    /// Clear a `failed` hold.
    ClearFailed(String),
    /// Sign an item's result off.
    SignOff {
        item: String,
        branch: Option<String>,
    },
}

impl Args {
    /// The call a read id's use names.
    pub fn call(&self) -> String {
        match self {
            Args::Course { goal, .. } => format!("course {}", goal.join(" ")),
            Args::Add(added) if added.ids.is_empty() && added.branches.is_empty() => {
                format!("course {}", added.ordered.call())
            }
            Args::Add(added) if added.ids.is_empty() => {
                let items: Vec<&str> = added.branches.iter().map(|b| b.item.as_str()).collect();
                format!("course --branch {}", items.join(" "))
            }
            Args::Add(added) => format!("course --add {}", added.ids.join(" ")),
            Args::End => "course --end".to_owned(),
            Args::Report => "course --report".to_owned(),
            Args::Mode(Attention::HandsOff) => "mode hands-off".to_owned(),
            Args::Mode(_) => "mode attended".to_owned(),
            Args::Retry(item) => format!("retry {item}"),
            Args::ClearFailed(item) => format!("clear-failed {item}"),
            Args::SignOff { item, .. } => format!("sign-off {item}"),
        }
    }

    /// Refuses a credential in the conductor's words (ticket 0028), and
    /// words the user can't read as theirs: an item id, a branch, a path
    /// or a hold code (ticket 0045's `plain::check`).
    pub fn no_credential(&self) -> Result<(), String> {
        let (title, groups) = match self {
            Args::Course { title, groups, .. } => (title.as_ref(), groups),
            Args::Add(added) => (None, &added.groups),
            _ => return Ok(()),
        };
        if let Args::Add(added) = self {
            for (flag, name) in added.ordered.names() {
                secret::refuse(&format!("`{flag}`"), name)?;
            }
        }
        if let Some(title) = title {
            secret::refuse("`--title`", title)?;
            plain("`--title`", title)?;
        }
        for group in groups {
            secret::refuse("`--group`", &group.name)?;
            plain("`--group`'s name", &group.name)?;
        }
        Ok(())
    }
}

/// `<field>`'s `text`, refused unless the user can read it as their words.
fn plain(field: &str, text: &str) -> Result<(), String> {
    shuyi_crew_plan::plain::check(text, shuyi_crew_plan::plain::Known::default()).map_err(|u| {
        format!(
            "{field} `{text}` names {}: the pane shows it to the user, so write it in their \
             words, with no item id, branch, file path or hold code; nothing is written",
            u.what()
        )
    })
}

/// Whether `words` (with the gate's flags) are a call of these that
/// changes the plan, so it quotes a read id: all but `course --report`.
pub fn gated(words: &[&str]) -> bool {
    match words {
        ["course", rest @ ..] => !rest.contains(&"--report"),
        ["mode" | "retry" | "clear-failed" | "sign-off", ..] => true,
        _ => false,
    }
}

/// `words` (the gate's flags taken out) as these subcommands' arguments:
/// `None` when they are another's.
pub fn parse(words: &[&str]) -> Option<Result<Args, String>> {
    Some(match words {
        ["course", "--end"] => Ok(Args::End),
        ["course", "--report"] => Ok(Args::Report),
        ["course", rest @ ..] => course_flags(rest),
        ["mode", "hands-off"] => Ok(Args::Mode(Attention::HandsOff)),
        ["mode", "attended"] => Ok(Args::Mode(Attention::Attended)),
        ["mode", ..] => Err("`mode` takes `hands-off` or `attended`".to_owned()),
        ["retry", item] => check_id(item).map(|()| Args::Retry((*item).to_owned())),
        ["clear-failed", item] => check_id(item).map(|()| Args::ClearFailed((*item).to_owned())),
        ["retry" | "clear-failed", ..] => Err(format!("`{}` takes one item", words[0])),
        ["sign-off", item] => check_id(item).map(|()| Args::SignOff {
            item: (*item).to_owned(),
            branch: None,
        }),
        ["sign-off", item, "--branch", branch] => check_id(item).map(|()| Args::SignOff {
            item: (*item).to_owned(),
            branch: Some((*branch).to_owned()),
        }),
        ["sign-off", ..] => Err("`sign-off` takes an item, and `--branch <b>`".to_owned()),
        _ => return None,
    })
}

fn course_flags(words: &[&str]) -> Result<Args, String> {
    let (ordered, words) = order::Ordered::of(words)?;
    let (prose, chats, kept) = word_flags(&words);
    let mut words = &kept[..];
    let (mut goal, mut fill, mut title, mut groups) = (Vec::new(), false, None, Vec::new());
    let (mut harness, mut agents) = (None, None);
    let (mut add, mut branches, mut prs) = (false, Vec::new(), Vec::new());
    loop {
        words = match words {
            [] => break,
            ["--add", rest @ ..] => {
                add = true;
                rest
            }
            ["--branch", pair, rest @ ..] => {
                branches.push(given_branch(pair)?);
                rest
            }
            ["--pr", pair, rest @ ..] => {
                prs.push(given_pr(pair)?);
                rest
            }
            ["--harness", h, rest @ ..] if harness.is_none() => {
                harness = Some((*h).to_owned());
                rest
            }
            ["--agents", n, rest @ ..] if agents.is_none() => {
                agents = Some(crate::step::count(n)?);
                rest
            }
            ["--fill", rest @ ..] => {
                fill = true;
                rest
            }
            ["--title", t, rest @ ..] => {
                if t.trim().is_empty() || t.len() > TITLE_BYTES {
                    return Err(format!(
                        "`--title` is a short line of words, 1 to {TITLE_BYTES} bytes"
                    ));
                }
                title = Some((*t).to_owned());
                rest
            }
            ["--group", g, rest @ ..] => {
                groups.push(group(g)?);
                rest
            }
            [flag, ..] if flag.starts_with('-') => {
                return Err(format!("`course` doesn't take `{flag}`"));
            }
            [word, rest @ ..] => {
                goal.push((*word).to_owned());
                rest
            }
        };
    }
    if prose && harness.is_none() {
        return Err("`--prose` goes with `--harness <h>`".to_owned());
    }
    with_prs(&mut branches, prs)?;
    if add || (!(branches.is_empty() && ordered.is_empty()) && goal.is_empty()) {
        if fill || title.is_some() || chats {
            return Err(
                "`--add` keeps the course's title, --fill and --chats: set a new course to \
                 change them"
                    .to_owned(),
            );
        }
        if add && goal.is_empty() {
            return Err("`--add` takes the ids to add".to_owned());
        }
        return Ok(Args::Add(Added {
            ids: added_ids(&goal)?,
            groups,
            branches,
            ordered,
            harness,
            agents,
            prose,
        }));
    }
    ordered.alone()?;
    if !branches.is_empty() {
        return Err("`--branch` and `--pr` go with `--add`, or alone".to_owned());
    }
    if goal.is_empty() {
        return Err("`course` takes a goal: a milestone, ids, or a range".to_owned());
    }
    Ok(Args::Course {
        goal,
        fill,
        title,
        groups,
        harness,
        agents,
        prose,
        chats,
    })
}

/// Gives each of `branches` its pull request of `prs`.
fn with_prs(branches: &mut [GivenBranch], prs: Vec<(String, u64)>) -> Result<(), String> {
    for (item, pr) in prs {
        let given = branches
            .iter_mut()
            .find(|b| b.item == item)
            .ok_or_else(|| format!("`--pr {item}={pr}` goes with `--branch {item}=<branch>`"))?;
        given.pr = Some(pr);
    }
    Ok(())
}

/// Refuses a group of `groups` that names an item not among `items`.
fn on_the_course(groups: &[Group], items: &[String]) -> Result<(), String> {
    for g in groups {
        if let Some(id) = g.items.iter().find(|id| !items.contains(id)) {
            return Err(format!(
                "group `{}` names {id}, which isn't on the course",
                g.name
            ));
        }
    }
    Ok(())
}

/// The word flags `course` takes anywhere, and `words` without them.
fn word_flags<'a>(words: &[&'a str]) -> (bool, bool, Vec<&'a str>) {
    let rest = words.iter().copied();
    let rest = rest.filter(|w| !["--prose", "--chats"].contains(w));
    (
        words.contains(&"--prose"),
        words.contains(&"--chats"),
        rest.collect(),
    )
}

/// A course's answer `text`, as the conductor's prose when `prose`
/// (ticket 0122): its lines when they fit what the prose bound leaves
/// beside the `step` prose printed after it, else its head line and a
/// count of the rest, which `shuyi-crew status` gives whole, and of its
/// `regroup:` lines (ticket 0152), so what is out of balance is never cut
/// unsaid.
fn bounded(text: String, prose: bool, step: Option<&str>) -> String {
    if !prose {
        return text;
    }
    let left = crate::prose::limit().saturating_sub(step.map_or(0, |s| s.len() + 1));
    let lines: Vec<String> = text.lines().map(str::to_owned).collect();
    let (head, rest) = (
        lines.first().cloned().unwrap_or_default(),
        lines.len().saturating_sub(1),
    );
    let regroup = lines
        .iter()
        .filter(|l| l.starts_with(crate::groups::REGROUP))
        .count();
    let mut said = crate::prose::bounded_in(lines, left, || {
        let mut over = vec![crate::prose::short(&head, 300)];
        if regroup > 0 {
            over.push(format!(
                "{}{regroup} to settle: `shuyi-crew status` lists them",
                crate::groups::REGROUP
            ));
        }
        over.push(format!(
            "and {rest} lines more, too many to print here: `shuyi-crew status` gives them whole"
        ));
        over
    })
    .join("\n");
    said.push('\n');
    said
}

/// The ids `course --add` names: each word, or each part of `a,b`.
fn added_ids(words: &[String]) -> Result<Vec<String>, String> {
    let ids: Vec<String> = words
        .iter()
        .flat_map(|w| w.split(','))
        .map(str::trim)
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect();
    for id in &ids {
        check_id(id)?;
    }
    Ok(ids)
}

/// `<item>=<branch>` as a given branch.
fn given_branch(text: &str) -> Result<GivenBranch, String> {
    let bad = || format!("`--branch` is `<item>=<branch>`, not `{text}`");
    let (item, branch) = text.split_once('=').ok_or_else(bad)?;
    check_id(item)?;
    let refused = branch.is_empty()
        || branch.starts_with('-')
        || branch.contains("..")
        || branch
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || "~^:?*[\\".contains(c));
    if refused {
        return Err(bad());
    }
    Ok(GivenBranch {
        item: item.to_owned(),
        branch: branch.to_owned(),
        pr: None,
    })
}

/// `<item>=<n>` as a pull request's number.
fn given_pr(text: &str) -> Result<(String, u64), String> {
    let bad = || format!("`--pr` is `<item>=<number>`, not `{text}`");
    let (item, n) = text.split_once('=').ok_or_else(bad)?;
    check_id(item)?;
    let n = n
        .trim_start_matches('#')
        .parse::<u64>()
        .ok()
        .filter(|&n| n > 0)
        .ok_or_else(bad)?;
    Ok((item.to_owned(), n))
}

/// The most bytes of a course's title.
const TITLE_BYTES: usize = 80;

/// `<name>=<id>,<id>` as a group.
fn group(text: &str) -> Result<Group, String> {
    let bad = || format!("`--group` is `<name>=<id>,<id>...`, not `{text}`");
    let (name, ids) = text.split_once('=').ok_or_else(bad)?;
    let items: Vec<String> = ids
        .split(',')
        .map(str::trim)
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect();
    if name.trim().is_empty() || name.len() > TITLE_BYTES || items.is_empty() {
        return Err(bad());
    }
    for id in &items {
        check_id(id)?;
    }
    Ok(Group {
        name: name.trim().to_owned(),
        items,
    })
}

/// [`crate::merged::say`], for the calls of `args` that run no step.
fn close_merged(root: &Path, config: &Config, args: &Args) -> Option<BTreeSet<String>> {
    matches!(
        args,
        Args::Course { harness: None, .. } | Args::Add(Added { harness: None, .. })
    )
    .then(|| crate::merged::say(root, config))
}

/// Runs `args` in the project's root `root`.
pub fn run(root: &Path, config: &Config, args: Args) -> Result<ExitCode, String> {
    let store = Store::open(root)?;
    let writer = Writer::here(root);
    // A run whose pull request merged takes no slot (ticket 0183): the
    // step closes it where one runs, else it is closed here.
    let over = close_merged(root, config, &args);
    match args {
        Args::Course {
            goal,
            fill,
            title,
            groups,
            harness,
            agents,
            prose,
            chats,
        } => {
            let listing = listing(root, config)?.ok_or_else(|| {
                format!(
                    "`course` needs `commands.graph` in `{}`: the command that lists every open item, ready or not (docs/course.md)",
                    crate::config::FILE
                )
            })?;
            let ids = goal_ids(&listing, &goal)?;
            let opens: Vec<Open> = listing.items.iter().map(open_of).collect();
            let unfolded = unfold(&opens, &ids).map_err(|e| format!("no course: {e}"))?;
            let items: Vec<String> = unfolded.items().iter().map(|i| i.0.clone()).collect();
            on_the_course(&groups, &items)?;
            let worktree = git::toplevel(root).ok();
            let event = store.lock()?.append(
                Kind::Course {
                    goal: goal.join(" "),
                    items,
                    fill,
                    title,
                    groups,
                    outside: unfolded.outside.iter().map(|i| i.0.clone()).collect(),
                    worktree,
                    agents,
                    harness: harness.as_deref().map(canonical),
                    chats,
                    milestones: Some(milestones(&listing, |id| {
                        ids.iter().any(|i| i.as_str() == id)
                    })),
                },
                &writer,
            )?;
            // Before the step, which says what isn't watched, and after it,
            // as its launches may be the first to watch for (ticket 0258).
            crate::beside::start(root, config, &store);
            // The start is one call and the launches (ticket 0102): the step
            // plans, and the course answers with its plan.
            let (step, planned) = match harness {
                Some(harness) => {
                    let (line, planned) =
                        crate::step::after_with(root, config, &harness, None, prose);
                    (Some(line), planned)
                }
                None => (None, None),
            };
            let planned = match planned {
                Some(planned) => planned,
                None => plan::wave(root, config, None, None, over.as_ref())?,
            };
            crate::beside::start(root, config, &store);
            let said = answer(&event, &unfolded.waves, &planned, &listing);
            print!("{}", bounded(said, prose, step.as_deref()));
            if let Some(line) = step {
                println!("{line}");
            }
        }
        Args::Add(added) => add(root, config, &store, &writer, &added, over.as_ref())?,
        Args::End => {
            let event = store.lock()?.append(Kind::CourseEnded {}, &writer)?;
            println!(
                "{}: the course is ended; `plan` offers every ready item",
                event.id
            );
        }
        Args::Report => {
            print!("{}", crate::endreport::run(root, config)?);
        }
        Args::Mode(attention) => {
            let word = attention_word(attention);
            let event = store.lock()?.append(
                Kind::Mode {
                    mode: word.to_owned(),
                },
                &writer,
            )?;
            match attention {
                Attention::HandsOff => println!(
                    "{}: hands-off: every item that needs the user is held (code hands-off), nothing is asked and nothing assumed; the end report lists them",
                    event.id
                ),
                _ => println!(
                    "{}: attended: ask the held items' questions now, three at a time (`shuyi-crew plan` lists them, code human)",
                    event.id
                ),
            }
        }
        Args::Retry(item) => return retry(&store, &writer, config, &item),
        Args::ClearFailed(item) => return clear_failed(&store, &writer, config, &item),
        Args::SignOff { item, branch } => sign_off(root, config, &store, &writer, &item, branch)?,
    }
    Ok(ExitCode::SUCCESS)
}

/// What `course --add` adds (ticket 0120).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Added {
    /// The ids to add: none when the call only gives branches.
    pub ids: Vec<String>,
    /// The groups it names, each with the ids that join it.
    pub groups: Vec<Group>,
    /// The branches given, each with its pull request, if one was named.
    pub branches: Vec<GivenBranch>,
    /// What it changes of the order of priority (ticket 0281).
    pub ordered: order::Ordered,
    /// The harness to run `step` for after it.
    pub harness: Option<String>,
    /// The user's agent count, which the course keeps (ticket 0193).
    pub agents: Option<u32>,
    /// The conductor's prose in place of the step's JSON (ticket 0122).
    pub prose: bool,
}

/// `course --add`: items joined to the course in force, each with every
/// open item it waits on that the course doesn't hold, and branches given
/// for items that already have one. Each given branch's worktree is made
/// first, so an item only that branch carries is read there; nothing is
/// written when any check fails. `over` as [`plan::wave`] takes it.
fn add(
    root: &Path,
    config: &Config,
    store: &Store,
    writer: &Writer,
    added: &Added,
    over: Option<&BTreeSet<String>>,
) -> Result<(), String> {
    let events = store.events()?;
    let course = now(&events).ok_or_else(|| {
        "no course is in force: set one with `course <goal>`; nothing is written".to_owned()
    })?;
    let branches = give(root, config, &course, added)?;
    let (listing, _) = listing_given(root, config, &branches)?;
    let listing = listing.ok_or_else(|| {
        format!(
            "`course` needs `commands.graph` in `{}`: the command that lists every open item, ready or not (docs/course.md)",
            crate::config::FILE
        )
    })?;
    let (new, waves, outside) = joining(&course, &listing, &added.ids)?;
    let on = |id: &String| course.items.contains(id) || new.contains(id);
    for g in &added.groups {
        if let Some(id) = g.items.iter().find(|id| !on(id)) {
            return Err(format!(
                "group `{}` names {id}, which isn't on the course; nothing is written",
                g.name
            ));
        }
    }
    for b in &added.branches {
        if !on(&b.item) {
            return Err(format!(
                "`--branch` names {}, which isn't on the course: add it with `--add {}`; \
                 nothing is written",
                b.item, b.item
            ));
        }
    }
    let relimited = added.agents.is_some() && added.agents != course.agents;
    let joins = !(new.is_empty() && added.branches.is_empty() && added.groups.is_empty());
    let joins = joins || relimited;
    if !joins && added.ordered.is_empty() {
        return Err(format!(
            "{} {} on the course already: nothing is written",
            added.ids.join(", "),
            if added.ids.len() == 1 { "is" } else { "are" }
        ));
    }
    let (event, said) = write_added(
        store,
        writer,
        added,
        joins.then_some((new, outside)),
        &listing,
    )?;
    let (step, planned) = match &added.harness {
        Some(harness) => {
            let (line, planned) = crate::step::after_with(root, config, harness, None, added.prose);
            (Some(line), planned)
        }
        None => (None, None),
    };
    let planned = match planned {
        Some(planned) => planned,
        None => plan::wave(root, config, None, None, over)?,
    };
    crate::beside::start(root, config, store);
    let events = store.events()?;
    let after = now(&events).unwrap_or(course);
    let groups = crate::groups::in_force(&events);
    let mut answer = match &event {
        Some(event) if joins => added_answer(event, (&after, &groups), &waves, &planned, &listing),
        _ => {
            let mut head = order::head(event.as_ref(), &after);
            groups_line(&mut head, &counts_of(&groups));
            head
        }
    };
    if !added.ordered.is_empty() {
        order::answer(&mut answer, &said, &planned, &listing);
    }
    print!("{}", bounded(answer, added.prose, step.as_deref()));
    if let Some(line) = step {
        println!("{line}");
    }
    Ok(())
}

/// Writes what `added` adds (`joins`: the new items and the ids outside the
/// listing, `None` when it adds nothing), then its order, under one lock and
/// only once both are checked: the event its answer names, and what the
/// order has to say.
fn write_added(
    store: &Store,
    writer: &Writer,
    added: &Added,
    joins: Option<(Vec<String>, Vec<String>)>,
    listing: &GraphV1,
) -> Result<(Option<Event>, Vec<String>), String> {
    // The groups are joined under the lock, so a `groups` call that came
    // meanwhile isn't undone.
    let lock = store.lock()?;
    let mut events = lock.events()?;
    let joining = joins.map(|(items, outside)| Kind::CourseAdded {
        items,
        groups: joined(&crate::groups::in_force(&events), &added.groups),
        outside,
        branches: added.branches.clone(),
        agents: added.agents,
        harness: added.harness.as_deref().map(canonical),
    });
    let mut said = Vec::new();
    let mut ordering = None;
    if !added.ordered.is_empty() {
        // The order is read as if the items had joined already.
        events.extend(joining.clone().map(|kind| Event {
            v: 1,
            id: String::new(),
            at: 0,
            branch: None,
            head: None,
            kind,
        }));
        (ordering, said) = order::event(&added.ordered, &events, listing)?;
    }
    let joined = joining.map(|kind| lock.append(kind, writer)).transpose()?;
    let ordered = ordering.map(|kind| lock.append(kind, writer)).transpose()?;
    Ok((joined.or(ordered), said))
}

/// Each group's name and how many items it holds.
fn counts_of(groups: &shuyi_crew_plan::Grouping) -> Vec<(&str, usize)> {
    let groups = groups.groups.iter();
    groups.map(|g| (g.name.as_str(), g.items.len())).collect()
}

/// Each branch `added` gives, its worktree made (so an item only that
/// branch carries can be read there), and the course's given branches with
/// them: the last given for an item stands. A branch for an item neither
/// on the course nor added is refused before any worktree is made.
fn give(
    root: &Path,
    config: &Config,
    course: &Now,
    added: &Added,
) -> Result<Vec<GivenBranch>, String> {
    for given in &added.branches {
        if !course.items.contains(&given.item) && !added.ids.contains(&given.item) {
            return Err(format!(
                "`--branch` names {}, which isn't on the course: add it with `--add {}`; \
                 nothing is written",
                given.item, given.item
            ));
        }
    }
    let mut branches = course.branches.clone();
    for given in &added.branches {
        crate::step::worktree(root, config, &given.item, &given.branch, true)?;
        branches.retain(|b| b.item != given.item);
        branches.push(given.clone());
    }
    Ok(branches)
}

/// What joins a course: the new items, each with its wave, and the new
/// ids outside the listing.
type Joining = (Vec<String>, Vec<(ItemId, u32)>, Vec<String>);

/// What `ids` add to `course`: each with every open item it waits on,
/// unfolded as a goal is, less what the course holds already. A follow-up
/// it took on a landing is added again, as an item the user named (ticket
/// 0055).
fn joining(course: &Now, listing: &GraphV1, ids: &[String]) -> Result<Joining, String> {
    if ids.is_empty() {
        return Ok((Vec::new(), Vec::new(), Vec::new()));
    }
    let ids = goal_ids(listing, ids)?;
    let opens: Vec<Open> = listing.items.iter().map(open_of).collect();
    let unfolded = unfold(&opens, &ids).map_err(|e| format!("nothing added: {e}"))?;
    let new: Vec<String> = unfolded
        .items()
        .iter()
        .map(|i| i.0.clone())
        .filter(|i| !course.items.contains(i) || course.generation(i) > 0)
        .collect();
    let waves: Vec<(ItemId, u32)> = unfolded
        .waves
        .iter()
        .filter(|(i, _)| new.contains(&i.0))
        .cloned()
        .collect();
    let outside: Vec<String> = unfolded
        .outside
        .iter()
        .map(|i| i.0.clone())
        .filter(|i| !course.outside.contains(i))
        .collect();
    Ok((new, waves, outside))
}

/// The groups `course --add` records for the ones it `named`: each with
/// the items it has in `force` and, after them, the ids named for it, so
/// adding to a group never drops what it holds. A `groups` event revises a
/// group whole; an addition only grows one (an item named moves to it).
fn joined(force: &shuyi_crew_plan::Grouping, named: &[Group]) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    for g in named {
        let at = groups.iter().position(|have| have.name == g.name);
        let at = at.unwrap_or_else(|| {
            let items = force
                .groups
                .iter()
                .find(|have| have.name == g.name)
                .map_or_else(Vec::new, |have| have.items.clone());
            groups.push(Group {
                name: g.name.clone(),
                items,
            });
            groups.len() - 1
        });
        for id in &g.items {
            if !groups[at].items.contains(id) {
                groups[at].items.push(id.clone());
            }
        }
    }
    groups
}

/// `course --add`'s answer: what it added to which course, the course's
/// groups now, each added item with its wave and what the plan does with
/// it, and each branch it gave.
fn added_answer(
    event: &Event,
    (course, groups): (&Now, &shuyi_crew_plan::Grouping),
    waves: &[(ItemId, u32)],
    planned: &plan::Planned,
    listing: &GraphV1,
) -> String {
    let mut out = String::new();
    let Kind::CourseAdded {
        items,
        outside,
        branches,
        ..
    } = &event.kind
    else {
        return out;
    };
    let named = course.title.as_deref().unwrap_or(&course.goal);
    let what = if items.is_empty() {
        "nothing added".to_owned()
    } else {
        format!("added {}", items.join(", "))
    };
    let _ = writeln!(
        out,
        "course {}: {what} to {named}: {} items now",
        event.id,
        course.items.len()
    );
    groups_line(&mut out, &counts_of(groups));
    crate::groups::regroup_lines(&mut out, &planned.events);
    item_lines(&mut out, waves, planned, listing);
    for b in branches {
        let pr =
            b.pr.map_or_else(String::new, |n| format!(" (pull request #{n})"));
        let _ = writeln!(
            out,
            "branch {}  `{}`{pr}: `step` starts it there, never on a new branch",
            b.item, b.branch
        );
    }
    if !outside.is_empty() {
        let _ = writeln!(
            out,
            "waits outside the listing (never planned here): {}",
            outside.join(", ")
        );
    }
    out
}

/// The `groups:` line of `groups`, each a name and how many items it
/// holds, when there are any.
fn groups_line(out: &mut String, groups: &[(&str, usize)]) {
    if !groups.is_empty() {
        let list: Vec<String> = groups
            .iter()
            .map(|(name, items)| format!("{name} ({items})"))
            .collect();
        let _ = writeln!(out, "groups: {}", list.join(", "));
    }
}

/// A line per item of `waves`: its wave, title and what the plan does with
/// it now (runs, or its hold and why), or that it landed.
fn item_lines(
    out: &mut String,
    waves: &[(ItemId, u32)],
    planned: &plan::Planned,
    listing: &GraphV1,
) {
    for (id, wave) in waves {
        let (title, state) = (title_in(listing, &id.0), state_of(&id.0, planned));
        let _ = writeln!(out, "wave {wave}  {id}  {title}  {state}");
    }
}

/// The title `listing` gives `id`, empty when it gives none.
fn title_in<'a>(listing: &'a GraphV1, id: &str) -> &'a str {
    let item = listing.items.iter().find(|i| i.id == id);
    item.and_then(|i| i.title.as_deref()).unwrap_or_default()
}

/// What the plan does with `id` now (runs, or its hold and why), or that it
/// landed.
fn state_of(id: &str, planned: &plan::Planned) -> String {
    let plan = &planned.plan;
    let item = ItemId::new(id);
    if let Some(at) = plan::landed_items(&planned.events).get(id) {
        format!("landed at {at}")
    } else if plan.run.contains(&item) {
        "runs now".to_owned()
    } else if plan.speculative.contains(&item) {
        "runs now, speculative".to_owned()
    } else if let Some(held) = plan.held.iter().find(|h| h.item == item) {
        let reason = held
            .why
            .line
            .split_once(" waits: ")
            .map_or(held.why.line.as_str(), |(_, r)| r);
        format!(
            "held ({}): {reason}",
            shuyi_crew_plan::code_word(held.why.code)
        )
    } else if let Some(w) = planned.waiting.iter().find(|w| w.item == id) {
        format!("waits for {}", w.text())
    } else {
        "running".to_owned()
    }
}

/// `sign-off <item>`: the user's sign-off on its result at its patch now.
fn sign_off(
    root: &Path,
    config: &Config,
    store: &Store,
    writer: &Writer,
    item: &str,
    branch: Option<String>,
) -> Result<(), String> {
    let lock = store.lock()?;
    let events = lock.events()?;
    let branch = match branch {
        Some(b) => b,
        None => open_branch(&events, item).ok_or_else(|| {
            format!("{item} has no open start: name its branch with `--branch <b>`")
        })?,
    };
    let main = target_main(config);
    let patch = patch::identity(root, &main, &format!("refs/heads/{branch}"))?;
    // The yes is to what was shown, never to a later commit (ticket 0166).
    if crate::preview::seen(store, item)?.is_some_and(|seen| seen != patch) {
        return Err(crate::refusal::text(&format!(
            "{item} changed since it was shown to the user: their yes was to another result.\nland it again, which shows it as it is now: `shuyi-crew land {item} --ack R<n>`"
        )));
    }
    let event = lock.append(
        Kind::SignOff {
            item: item.to_owned(),
            patch: patch.clone(),
        },
        writer,
    )?;
    println!(
        "{}: {item} signed off at {patch} (branch `{branch}` against `{main}`); `land` lands it while its patch is unchanged, and a change to it makes this sign-off stale",
        event.id
    );
    drop(lock);
    crate::preview::signed(root, store, item)
}

/// The main a patch is taken against: `origin/<main>` for a project that
/// lands by pull request, else the local `<main>`.
pub fn target_main(config: &Config) -> String {
    match config.land.to {
        Target::PullRequest => format!("{}/{}", crate::refs::REMOTE, config.land.main),
        Target::LocalMain => config.land.main.clone(),
    }
}

/// The branch of `item`'s open start, if one is open.
pub fn open_branch(events: &[Event], item: &str) -> Option<String> {
    open_starts(events)
        .into_iter()
        .rev()
        .find(|s| start_item(s).is_some_and(|i| i == item))
        .and_then(|s| s.branch.clone())
}

/// `attention`'s word.
pub const fn attention_word(attention: Attention) -> &'static str {
    match attention {
        Attention::HandsOff => "hands-off",
        _ => "attended",
    }
}

/// The project's `graph` answer, when its `shuyi-crew.ron` names one,
/// with each item of the course in force that only its given branch
/// carries (ticket 0120), read from that branch's worktree.
pub fn listing(root: &Path, config: &Config) -> Result<Option<GraphV1>, String> {
    Ok(listing_elsewhere(root, config)?.0)
}

/// [`listing`], and the worktree each item only its branch carries was
/// read in: `plan` reads its `items` and `footprint` there too.
pub fn listing_elsewhere(root: &Path, config: &Config) -> Result<Elsewhere, String> {
    let events = Store::open(root)?.events()?;
    let branches = now(&events).map_or_else(Vec::new, |c| c.branches);
    listing_given(root, config, &branches)
}

/// A listing, and the worktree each item only its given branch carries
/// was read in.
pub type Elsewhere = (Option<GraphV1>, BTreeMap<String, PathBuf>);

/// The project's `graph` in `root`, and each item of `branches` it doesn't
/// list read from `graph` in that item's worktree, when one is made: its
/// branch carries an item the checkout doesn't have yet. A worktree whose
/// `graph` fails, or doesn't list the item, is said on standard error and
/// passed over.
fn listing_given(
    root: &Path,
    config: &Config,
    branches: &[GivenBranch],
) -> Result<Elsewhere, String> {
    let mut elsewhere = BTreeMap::new();
    let Some(mut listing) = graph_in(root, config)? else {
        return Ok((None, elsewhere));
    };
    for given in branches {
        if listing.items.iter().any(|i| i.id == given.item) {
            continue;
        }
        let Ok(dir) = crate::step::worktree_path(root, &given.item) else {
            continue;
        };
        if !dir.is_dir() {
            continue;
        }
        let entry = graph_in(&dir, config).and_then(|l| {
            l.and_then(|l| l.items.into_iter().find(|i| i.id == given.item))
                .ok_or_else(|| format!("its `graph` there lists no {}", given.item))
        });
        match entry {
            Ok(entry) => {
                listing.items.push(entry);
                elsewhere.insert(given.item.clone(), dir);
            }
            Err(e) => eprintln!(
                "shuyi-crew: warning: {} isn't read from its branch `{}` ({}): {e}",
                given.item,
                given.branch,
                dir.display()
            ),
        }
    }
    Ok((Some(listing), elsewhere))
}

/// Whether the user signs `item` off, by the project's `graph` in `root`,
/// the item's own worktree. A finished item's branch may list it no more (a
/// ticket moved to its done folder), so then the worktree the course was set
/// in says it, or else the clone's first: the first of them that lists it
/// (ticket 0166). An error where none does and one can't be asked, as a
/// sign-off is never skipped on a guess.
pub fn signs_off(root: &Path, config: &Config, item: &str) -> Result<bool, String> {
    let says = |l: &GraphV1| {
        let found = l.items.iter().find(|i| i.id == item)?;
        Some(found.human == Some(HumanV1::SignOff))
    };
    let Some(own) = listing(root, config)? else {
        return Ok(false);
    };
    if let Some(is) = says(&own) {
        return Ok(is);
    }
    let conducts = now(&Store::open(root)?.events()?).and_then(|c| c.worktree);
    let trees = git::text(root, &["worktree", "list", "--porcelain"])?;
    let first = trees.lines().find_map(|l| l.strip_prefix("worktree "));
    let real = |p: &Path| std::fs::canonicalize(p).ok();
    let mut asked = vec![real(root)];
    let mut failed = None;
    for dir in conducts.iter().map(String::as_str).chain(first) {
        let dir = Path::new(dir);
        let at = real(dir);
        if at.is_none() || asked.contains(&at) {
            continue;
        }
        asked.push(at);
        match graph_in(dir, config) {
            Ok(l) => {
                if let Some(is) = l.as_ref().and_then(says) {
                    return Ok(is);
                }
            }
            Err(e) => failed = Some(format!("{}: {e}", dir.display())),
        }
    }
    failed.map_or(Ok(false), |e| {
        Err(format!(
            "whether the user signs {item} off can't be told, as its own branch lists it no more: {e}"
        ))
    })
}

/// The project's `graph` answer, run in `dir`.
fn graph_in(dir: &Path, config: &Config) -> Result<Option<GraphV1>, String> {
    let Some(template) = &config.commands.graph else {
        return Ok(None);
    };
    let command = ProjectCommand::new("commands.graph", template, &[]);
    let listing: GraphV1 = answers::read(&command.json(dir)?).map_err(|e| {
        format!(
            "{} printed a graph that isn't graph v1 (docs/shuyi-crew-ron.md): {e}",
            command.name()
        )
    })?;
    Ok(Some(listing))
}

fn open_of(item: &GraphItem) -> Open {
    Open::new(
        item.id.as_str(),
        item.waits_for
            .iter()
            .map(|w| ItemId::new(w.as_str()))
            .collect(),
    )
}

/// The ids `goal` names in `listing`: each word an id, ids `a,b`, a range
/// `a-b` of ids written in digits alike, or a milestone.
fn goal_ids(listing: &GraphV1, goal: &[String]) -> Result<Vec<ItemId>, String> {
    let open: BTreeSet<&str> = listing.items.iter().map(|i| i.id.as_str()).collect();
    let mut ids: Vec<ItemId> = Vec::new();
    for word in goal {
        for part in word.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            if open.contains(part) {
                ids.push(ItemId::new(part));
                continue;
            }
            if let Some((a, b)) = part.split_once('-')
                && is_number(a)
                && is_number(b)
                && a.len() == b.len()
            {
                let range: Vec<&str> = open
                    .iter()
                    .copied()
                    .filter(|id| is_number(id) && id.len() == a.len() && *id >= a && *id <= b)
                    .collect();
                if range.is_empty() {
                    return Err(format!("the range `{part}` holds no open item"));
                }
                ids.extend(range.into_iter().map(ItemId::new));
                continue;
            }
            let milestone: Vec<&str> = listing
                .items
                .iter()
                .filter(|i| {
                    i.milestone
                        .as_deref()
                        .is_some_and(|m| m.eq_ignore_ascii_case(part))
                })
                .map(|i| i.id.as_str())
                .collect();
            if milestone.is_empty() {
                return Err(format!(
                    "`{part}` is neither an open item, a range of them, nor the milestone of one"
                ));
            }
            ids.extend(milestone.into_iter().map(ItemId::new));
        }
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

/// The milestones `listing` gives the items `of` says yes to, each once,
/// any case.
pub fn milestones(listing: &GraphV1, of: impl Fn(&str) -> bool) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    for m in listing
        .items
        .iter()
        .filter(|i| of(&i.id))
        .filter_map(|i| i.milestone.as_ref())
    {
        if !found.iter().any(|f| f.eq_ignore_ascii_case(m)) {
            found.push(m.clone());
        }
    }
    found
}

fn is_number(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// The course `course` set, as the journal last says.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Now {
    /// Its event.
    pub id: String,
    /// The goal as given.
    pub goal: String,
    /// Its items.
    pub items: Vec<String>,
    /// Whether it fills idle slots.
    pub fill: bool,
    /// The conductor's title.
    pub title: Option<String>,
    /// The conductor's groups, as the course was set: the ones in force
    /// are `groups::in_force`'s.
    pub groups: Vec<Group>,
    /// The ids outside the listing its items wait on.
    pub outside: Vec<String>,
    /// The conductor's worktree.
    pub worktree: Option<String>,
    /// The items given a branch of their own as they joined (ticket 0120),
    /// the last given for an item standing.
    pub branches: Vec<GivenBranch>,
    /// The most workers the user allows at once: the last count given
    /// since the course was set (ticket 0193).
    pub agents: Option<u32>,
    /// The harness its workers are launched in, the last given (ticket
    /// 0134).
    pub harness: Option<String>,
    /// Its workers are chats of their own (ticket 0097).
    pub chats: bool,
    /// The generation of each item that joined it on a landing (ticket
    /// 0055), none once the user names it.
    pub generations: BTreeMap<String, u32>,
    /// The milestones of the items its goal names (ticket 0248); `None`
    /// for a course set before they were recorded.
    pub milestones: Option<Vec<String>>,
}

impl Now {
    /// The branch given for `item`, if one was.
    pub fn branch_of(&self, item: &str) -> Option<&GivenBranch> {
        self.branches.iter().find(|b| b.item == item)
    }

    /// How far `item` is from the goal: 0 for one the user's goal, or a
    /// call of theirs, put on the course.
    pub fn generation(&self, item: &str) -> u32 {
        self.generations.get(item).copied().unwrap_or(0)
    }
}

/// What `events` has since the last course ended: the course in force's own.
pub fn since_the_last(events: &[Event]) -> &[Event] {
    let ended = |e: &Event| matches!(e.kind, Kind::CourseEnded {});
    &events[events.iter().rposition(ended).map_or(0, |at| at + 1)..]
}

/// The course in force: the last `course`, unless a `course-ended` came
/// after it, with each `course-grown` (ticket 0055) and `course-added`
/// after it folded in (ticket 0120): its items, its `outside`, its branches and the user's limit. The groups in force are
/// `groups::in_force`'s, which reads the additions' groups too.
pub fn now(events: &[Event]) -> Option<Now> {
    let at = events
        .iter()
        .rposition(|e| matches!(e.kind, Kind::Course { .. } | Kind::CourseEnded {}))?;
    let mut now = set(&events[at])?;
    for e in &events[at + 1..] {
        if let Kind::CourseGrown {
            added,
            outside,
            left_out,
            ..
        } = &e.kind
        {
            for l in left_out {
                now.items.retain(|i| *i != l.item);
                now.generations.remove(&l.item);
            }
            for a in added {
                if !now.items.contains(&a.item) {
                    now.items.push(a.item.clone());
                    now.generations.insert(a.item.clone(), a.generation);
                } else if let Some(n) = now.generations.get_mut(&a.item) {
                    *n = a.generation.min(*n);
                }
            }
            for id in outside {
                if !now.outside.contains(id) {
                    now.outside.push(id.clone());
                }
            }
        }
        let Kind::CourseAdded {
            items,
            outside,
            branches,
            agents,
            harness,
            ..
        } = &e.kind
        else {
            continue;
        };
        now.agents = agents.or(now.agents);
        now.harness = harness.clone().or(now.harness);
        for id in items {
            now.generations.remove(id);
            if !now.items.contains(id) {
                now.items.push(id.clone());
            }
        }
        for id in outside {
            if !now.outside.contains(id) {
                now.outside.push(id.clone());
            }
        }
        for given in branches {
            now.branches.retain(|b| b.item != given.item);
            now.branches.push(given.clone());
        }
    }
    Some(now)
}

/// A pull request of the course that has no item (ticket 0256).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedPr {
    /// Its `pull-request-added` event.
    pub event: String,
    pub number: u64,
    pub title: String,
    /// Its branch on `origin`.
    pub branch: String,
}

impl AddedPr {
    /// What stands where an item's id would: `#<number>`.
    pub fn id(&self) -> String {
        format!("#{}", self.number)
    }
}

/// The pull requests with no item on the course in force. A course set anew
/// keeps them, and its end lets go of them.
pub fn added(events: &[Event]) -> Vec<AddedPr> {
    let mut all: Vec<AddedPr> = Vec::new();
    for e in events {
        match &e.kind {
            Kind::PullRequestAdded {
                number,
                title,
                pr_branch,
            } => {
                all.retain(|a| a.number != *number);
                all.push(AddedPr {
                    event: e.id.clone(),
                    number: *number,
                    title: title.clone(),
                    branch: pr_branch.clone(),
                });
            }
            Kind::PullRequestDropped { number, .. } => all.retain(|a| a.number != *number),
            Kind::CourseEnded {} => all.clear(),
            _ => {}
        }
    }
    all
}

/// The user's limit a call plans under (ticket 0193): the count `given`
/// to the call, else the one the course in force keeps.
pub fn limit(events: &[Event], given: Option<u32>) -> Option<u32> {
    given.or_else(|| now(events)?.agents)
}

/// Keeps `given`, the count of a call that starts work, as the limit of
/// the course in force (ticket 0193): a `course-added` with only `agents`.
/// Writes nothing with no count, no course, or the limit kept already.
pub fn keep_limit(root: &Path, store: &Store, given: Option<u32>) -> Result<(), String> {
    if given.is_none() {
        return Ok(());
    }
    let lock = store.lock()?;
    if now(&lock.events()?).is_none_or(|c| c.agents == given) {
        return Ok(());
    }
    lock.append(
        Kind::CourseAdded {
            items: Vec::new(),
            groups: Vec::new(),
            outside: Vec::new(),
            branches: Vec::new(),
            agents: given,
            harness: None,
        },
        &Writer::here(root),
    )?;
    Ok(())
}

/// `name` as the journal keeps a harness.
fn canonical(name: &str) -> String {
    shuyi_crew::harness::canonical(name).to_owned()
}

/// The harness a step launches in (ticket 0134): the one `given` to the
/// call, which the course in force keeps from then on, else the course's.
/// With neither, the refusal says both ways to give one.
pub fn harness(root: &Path, store: &Store, given: Option<&str>) -> Result<String, String> {
    let Some(given) = given.map(canonical) else {
        return now(&store.events()?)
            .and_then(|c| c.harness)
            .ok_or_else(|| {
                "`step` needs the harness the workers run in, and no course in force keeps one: \
                 give `--harness <h>`, here or to `course <goal>`, which keeps it"
                    .to_owned()
            });
    };
    shuyi_crew::harness::load()?.harness(&given)?;
    let lock = store.lock()?;
    if now(&lock.events()?).is_some_and(|c| c.harness.as_ref() != Some(&given)) {
        lock.append(
            Kind::CourseAdded {
                items: Vec::new(),
                groups: Vec::new(),
                outside: Vec::new(),
                branches: Vec::new(),
                agents: None,
                harness: Some(given.clone()),
            },
            &Writer::here(root),
        )?;
    }
    Ok(given)
}

/// The count a watcher's step is given of the one the watcher started
/// with (ticket 0193): none with a course in force, whose limit holds.
pub fn for_a_step(events: &[Event], given: Option<u32>) -> Option<u32> {
    given.filter(|_| now(events).is_none())
}

/// The course `last` sets, if it is a `course`.
fn set(last: &Event) -> Option<Now> {
    match &last.kind {
        Kind::Course {
            goal,
            items,
            fill,
            title,
            groups,
            outside,
            worktree,
            agents,
            harness,
            chats,
            milestones,
        } => Some(Now {
            id: last.id.clone(),
            goal: goal.clone(),
            items: items.clone(),
            fill: *fill,
            title: title.clone(),
            groups: groups.clone(),
            outside: outside.clone(),
            worktree: worktree.clone(),
            branches: Vec::new(),
            agents: *agents,
            harness: harness.clone(),
            chats: *chats,
            generations: BTreeMap::new(),
            milestones: milestones.clone(),
        }),
        _ => None,
    }
}

/// The user's attention, as the last `mode` says: attended by default.
pub fn attention(events: &[Event]) -> Attention {
    events
        .iter()
        .rev()
        .find_map(|e| match &e.kind {
            Kind::Mode { mode } if mode == "hands-off" => Some(Attention::HandsOff),
            Kind::Mode { .. } => Some(Attention::Attended),
            _ => None,
        })
        .unwrap_or_default()
}

/// The item a failure is of, if `kind` is one: a failed landing step, or a
/// refused `done` (3714). A `land-queued` (exit 3), a session's end
/// (`capped`, `errored`, `ended-unfinished`) and a `rework` are not.
pub fn failure_of(kind: &Kind) -> Option<&str> {
    match kind {
        Kind::LandStep {
            item, ok: false, ..
        }
        | Kind::DoneRefused { item, .. } => Some(item),
        _ => None,
    }
}

/// An item's attempts, counted from the journal.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attempts {
    /// The executions that failed since the last `failed-cleared`: its
    /// first run and each `retry`, each counted once however many failures
    /// it reported.
    pub failed: u32,
    /// The last failure's event.
    pub last: Option<String>,
    /// Whether the execution running now has failed (a `retry` answers it).
    pub open_failure: bool,
}

/// `item`'s attempts in `events`.
pub fn attempts(events: &[Event], item: &str) -> Attempts {
    let from = events
        .iter()
        .rposition(|e| matches!(&e.kind, Kind::FailedCleared { item: i, .. } if i == item))
        .map_or(0, |at| at + 1);
    let mut out = Attempts::default();
    for e in &events[from..] {
        match &e.kind {
            Kind::Retry { item: i, .. } if i == item => {
                if out.open_failure {
                    out.failed += 1;
                }
                out.open_failure = false;
            }
            kind if failure_of(kind) == Some(item) => {
                out.open_failure = true;
                out.last = Some(e.id.clone());
            }
            _ => {}
        }
    }
    if out.open_failure {
        out.failed += 1;
    }
    out
}

/// The items past `bound` fix attempts: more failed executions than
/// `bound + 1` (the first run and `bound` retries) allows.
pub fn failed(events: &[Event], bound: u32) -> Vec<Failed> {
    let items: BTreeSet<&str> = events.iter().filter_map(|e| failure_of(&e.kind)).collect();
    items
        .into_iter()
        .filter_map(|item| {
            let a = attempts(events, item);
            (a.failed > bound).then(|| Failed::new(item, a.last.unwrap_or_default(), a.failed))
        })
        .collect()
}

/// The items whose open run wrote its report: worked, not landed.
pub fn worked(events: &[Event]) -> Vec<String> {
    let reported: BTreeSet<&str> = events
        .iter()
        .filter_map(|e| match &e.kind {
            Kind::Report { start, .. } => Some(start.as_str()),
            _ => None,
        })
        .collect();
    let mut items: Vec<String> = open_starts(events)
        .into_iter()
        .filter(|s| reported.contains(s.id.as_str()))
        .filter_map(|s| start_item(s).cloned())
        .collect();
    items.sort();
    items.dedup();
    items
}

/// The patch `item` was last signed off at, if it was.
pub fn signed_off(events: &[Event], item: &str) -> Option<String> {
    events.iter().rev().find_map(|e| match &e.kind {
        Kind::SignOff { item: i, patch } if i == item => Some(patch.clone()),
        _ => None,
    })
}

/// What `plan` reads of the course, the user and the retries.
pub struct Planning {
    /// The project's graph, when it names a `graph` command.
    pub listing: Option<GraphV1>,
    /// The course in force.
    pub course: Option<Now>,
    /// The user's attention.
    pub attention: Attention,
    /// The items past their bound.
    pub failed: Vec<Failed>,
    /// Hands-off, the sign-off items worked and not signed off at their
    /// patch now: their slot is free, and they are held for the user.
    /// Attended, none (ticket 0089): the worker asks for the sign-off in
    /// its own session and keeps its slot until it lands.
    pub awaiting: Vec<String>,
    /// The sign-off items signed off at their patch now.
    pub signed: Vec<String>,
    /// The last generation of follow-ups that runs (ticket 0055).
    pub generations: u32,
    /// The course's order of priority (ticket 0281).
    pub order: Vec<shuyi_crew_plan::Place>,
}

impl Planning {
    /// What `events` and the project say, in `root`.
    pub fn read(root: &Path, config: &Config, listing: Option<GraphV1>, events: &[Event]) -> Self {
        let human = |id: &str| {
            listing
                .as_ref()
                .and_then(|l| l.items.iter().find(|i| i.id == id))
                .and_then(|i| i.human)
        };
        let attention = attention(events);
        let mut awaiting = Vec::new();
        let mut signed = Vec::new();
        let held = attention == Attention::HandsOff;
        for item in worked(events).into_iter().filter(|_| held) {
            if human(&item) != Some(HumanV1::SignOff) {
                continue;
            }
            let now = open_branch(events, &item).and_then(|branch| {
                patch::identity(root, &target_main(config), &format!("refs/heads/{branch}")).ok()
            });
            if now.is_some() && now == signed_off(events, &item) {
                signed.push(item);
            } else {
                awaiting.push(item);
            }
        }
        let order = order::places(events, listing.as_ref());
        Self {
            listing,
            course: now(events),
            attention,
            failed: failed(events, config.retry.bound),
            awaiting,
            signed,
            generations: config.course.follow_up_generations,
            order,
        }
    }

    /// `items` (the ready ones the graph has) with what each needs of the
    /// user, and the course's items that aren't ready added, each waiting
    /// for what the project says; the items the project says aren't ready
    /// for a reason the graph can't hold, with that reason.
    pub fn items(&self, mut items: Vec<Item>) -> (Vec<Item>, Vec<(ItemId, String)>) {
        let Some(listing) = &self.listing else {
            return (items, Vec::new());
        };
        let by_id: BTreeMap<&str, &GraphItem> =
            listing.items.iter().map(|i| (i.id.as_str(), i)).collect();
        for item in &mut items {
            if let Some(listed) = by_id.get(item.id.as_str()) {
                *item = item
                    .clone()
                    .with_human(listed.human.map(human))
                    .with_parked(listed.parked);
            }
        }
        // Each sign-off item held for the user is planned, its run idle.
        for id in &self.awaiting {
            if !items.iter().any(|i| i.id.as_str() == id) {
                let need = by_id.get(id.as_str()).and_then(|l| l.human).map(human);
                items.push(Item::new(id.as_str()).with_human(need));
            }
        }
        let mut not_ready = Vec::new();
        let Some(course) = &self.course else {
            return (items, not_ready);
        };
        let have: BTreeSet<String> = items.iter().map(|i| i.id.0.clone()).collect();
        let added: Vec<&GraphItem> = course
            .items
            .iter()
            .filter(|id| !have.contains(*id))
            .filter_map(|id| by_id.get(id.as_str()).copied())
            .collect();
        let known: BTreeSet<&str> = have
            .iter()
            .map(String::as_str)
            .chain(added.iter().map(|i| i.id.as_str()))
            .collect();
        for listed in added {
            let (inside, outside): (Vec<&String>, Vec<&String>) = listed
                .waits_for
                .iter()
                .partition(|w| known.contains(w.as_str()));
            if !outside.is_empty() {
                let names: Vec<&str> = outside.iter().map(|s| s.as_str()).collect();
                not_ready.push((
                    ItemId::new(listed.id.as_str()),
                    format!("waits for {} (not planned here)", names.join(", ")),
                ));
            } else if inside.is_empty()
                && !listed.parked
                && let Some(reason) = &listed.reason
            {
                not_ready.push((
                    ItemId::new(listed.id.as_str()),
                    format!("not ready: {reason}"),
                ));
            } else if inside.is_empty() && !listed.parked {
                not_ready.push((
                    ItemId::new(listed.id.as_str()),
                    "not ready, the project's `items` says".to_owned(),
                ));
            }
            items.push(
                Item::new(listed.id.as_str())
                    .with_blocked_by(
                        inside
                            .into_iter()
                            .map(|w| ItemId::new(w.as_str()))
                            .collect(),
                    )
                    .with_human(listed.human.map(human))
                    .with_parked(listed.parked),
            );
        }
        (items, not_ready)
    }

    /// `params` with the course, the attention, the failed items and the
    /// sign-offs.
    pub fn params(&self, params: Params, not_ready: Vec<(ItemId, String)>) -> Params {
        let ids = |list: &[String]| list.iter().map(|i| ItemId::new(i.as_str())).collect();
        params
            .with_course(self.course.as_ref().map(|c| {
                Course::new(c.items.iter().map(|i| ItemId::new(i.as_str())).collect())
                    .with_fill(c.fill)
                    .with_generations(
                        c.generations
                            .iter()
                            .map(|(i, n)| (ItemId::new(i.as_str()), *n))
                            .collect(),
                        self.generations,
                    )
                    .with_order(self.order.clone())
            }))
            .with_attention(self.attention)
            .with_failed(self.failed.clone())
            .with_worked(ids(&self.awaiting))
            .with_signed_off(ids(&self.signed))
            .with_not_ready(not_ready)
    }
}

/// The planner's [`Human`] of the project's word.
const fn human(word: HumanV1) -> Human {
    match word {
        HumanV1::Decision => Human::Decision,
        HumanV1::Setup => Human::Setup,
        HumanV1::SignOff => Human::SignOff,
    }
}

/// `course`'s answer: the course's head, its groups, then each item with
/// its wave and what the plan does with it now (runs, or its hold and
/// why), the ids outside the listing, and the parked items.
fn answer(
    event: &Event,
    waves: &[(ItemId, u32)],
    planned: &plan::Planned,
    listing: &GraphV1,
) -> String {
    let mut out = String::new();
    let Kind::Course {
        goal,
        fill,
        title,
        groups,
        outside,
        ..
    } = &event.kind
    else {
        return out;
    };
    let named = title.as_deref().unwrap_or(goal);
    let _ = writeln!(
        out,
        "course {}: {named} (goal `{goal}`): {} items, {}",
        event.id,
        waves.len(),
        if *fill {
            "idle slots take ready items off it (--fill)"
        } else {
            "nothing off it runs (no --fill)"
        }
    );
    let counts: Vec<(&str, usize)> = groups
        .iter()
        .map(|g| (g.name.as_str(), g.items.len()))
        .collect();
    groups_line(&mut out, &counts);
    crate::groups::regroup_lines(&mut out, &planned.events);
    item_lines(&mut out, waves, planned, listing);
    if !outside.is_empty() {
        let _ = writeln!(
            out,
            "waits outside the listing (never planned here): {}",
            outside.join(", ")
        );
    }
    let parked: Vec<&str> = waves
        .iter()
        .map(|(id, _)| id.as_str())
        .filter(|id| listing.items.iter().any(|i| i.id == *id && i.parked))
        .collect();
    if !parked.is_empty() {
        let _ = writeln!(
            out,
            "parked in it (a question to the user: only they unpark one): {}",
            parked.join(", ")
        );
    }
    out
}

/// `retry <item>`: the next fix attempt, after its last failure.
fn retry(store: &Store, writer: &Writer, config: &Config, item: &str) -> Result<ExitCode, String> {
    let bound = config.retry.bound;
    let lock = store.lock()?;
    let events = lock.events()?;
    let a = attempts(&events, item);
    let Some(last) = a.last.clone().filter(|_| a.open_failure) else {
        return Err(refusal::text(&format!(
            "{item} has no failure since its last attempt: nothing to retry\nland it, or run it again in its open start"
        )));
    };
    if a.failed > bound {
        return Err(refusal::text(&format!(
            "{item} failed {} times, past its bound of {bound} fix attempts: `plan` holds it (code failed)\nthe user fixes the cause, then `shuyi-crew clear-failed {item} --ack R<n>`",
            a.failed
        )));
    }
    let event = lock.append(
        Kind::Retry {
            item: item.to_owned(),
            attempt: a.failed,
            after: last.clone(),
        },
        writer,
    )?;
    let failure = events
        .iter()
        .find(|e| e.id == last)
        .map_or_else(String::new, describe);
    println!("{}: retry {item}, answering {last}", event.id);
    println!("{}", brief_line(a.failed, bound));
    println!("the failure it answers: {failure}");
    Ok(ExitCode::SUCCESS)
}

/// The line a retry brief carries, once: which attempt, of how many, and
/// what happens past the bound.
pub fn brief_line(attempt: u32, bound: u32) -> String {
    format!(
        "attempt {attempt} of {bound}; past {bound} the item is held with this failure and the rest of the course goes on"
    )
}

/// A failing event, in a line: what failed, and where its output is.
pub fn describe(event: &Event) -> String {
    match &event.kind {
        Kind::LandStep {
            step, code, log, ..
        } => {
            let exit = code.map_or_else(String::new, |c| format!(", exit {c}"));
            let log = log
                .as_deref()
                .map_or_else(String::new, |l| format!("; its output: {l}"));
            format!(
                "{}: the landing's `{step}` step failed{exit}{log}",
                event.id
            )
        }
        Kind::DoneRefused { why, .. } => format!(
            "{}: `done` was refused{}",
            event.id,
            why.as_deref()
                .map_or_else(String::new, |w| format!(": {w}"))
        ),
        _ => event.id.clone(),
    }
}

/// `clear-failed <item>`: the user's, once the cause is fixed.
fn clear_failed(
    store: &Store,
    writer: &Writer,
    config: &Config,
    item: &str,
) -> Result<ExitCode, String> {
    let lock = store.lock()?;
    let events = lock.events()?;
    let a = attempts(&events, item);
    let (Some(last), true) = (a.last, a.failed > config.retry.bound) else {
        return Err(refusal::text(&format!(
            "{item} isn't held `failed`: nothing to clear\n`shuyi-crew plan` says what holds it"
        )));
    };
    let event = lock.append(
        Kind::FailedCleared {
            item: item.to_owned(),
            after: last.clone(),
        },
        writer,
    )?;
    println!(
        "{}: {item} is ready again; its attempts count from after {last}, whose failures stay in the journal",
        event.id
    );
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event(n: u32, kind: Kind) -> Event {
        Event {
            v: 1,
            id: format!("E{n}"),
            at: 1,
            branch: Some("t".to_owned()),
            head: Some("h".to_owned()),
            kind,
        }
    }

    fn done_refused(n: u32, item: &str) -> Event {
        event(
            n,
            Kind::DoneRefused {
                item: item.to_owned(),
                why: None,
            },
        )
    }

    fn rework(n: u32, item: &str) -> Event {
        event(
            n,
            Kind::Rework {
                item: item.to_owned(),
                caused_by: "0009".to_owned(),
            },
        )
    }

    fn retry_of(n: u32, item: &str, attempt: u32, after: &str) -> Event {
        event(
            n,
            Kind::Retry {
                item: item.to_owned(),
                attempt,
                after: after.to_owned(),
            },
        )
    }

    fn land_failed(n: u32, item: &str) -> Event {
        event(
            n,
            Kind::LandStep {
                item: item.to_owned(),
                step: "checks".to_owned(),
                ok: false,
                code: Some(1),
                log: Some("land/0001/1/checks.log".to_owned()),
                commit: None,
                paths: Vec::new(),
                ms: None,
            },
        )
    }

    #[test]
    fn reworks_are_never_attempts_and_one_execution_counts_once() {
        // Two reworks and one refused done: one attempt.
        let events = [rework(1, "A"), rework(2, "A"), done_refused(3, "A")];
        let a = attempts(&events, "A");
        assert_eq!((a.failed, a.last.as_deref()), (1, Some("E3")));
        // Two refused dones in one execution (a resumed `done`, one result
        // read twice): one.
        let events = [done_refused(1, "A"), done_refused(2, "A")];
        assert_eq!(attempts(&events, "A").failed, 1);
    }

    #[test]
    fn three_failing_executions_at_one_head_hold_the_item_failed() {
        // Each event is at head `h`: the head never moved.
        let events = [
            done_refused(1, "A"),
            retry_of(2, "A", 1, "E1"),
            done_refused(3, "A"),
            retry_of(4, "A", 2, "E3"),
            done_refused(5, "A"),
            done_refused(6, "B"),
        ];
        assert_eq!(attempts(&events, "A").failed, 3);
        let held = failed(&events, 2);
        assert_eq!(held, vec![Failed::new("A", "E5", 3)]);
        // Two failing executions are within the bound.
        assert_eq!(failed(&events[..4], 2), Vec::<Failed>::new());
    }

    #[test]
    fn a_cleared_hold_counts_again_from_after_it_and_keeps_the_failures() {
        let mut events = vec![
            land_failed(1, "A"),
            retry_of(2, "A", 1, "E1"),
            land_failed(3, "A"),
            retry_of(4, "A", 2, "E3"),
            land_failed(5, "A"),
            event(
                6,
                Kind::FailedCleared {
                    item: "A".to_owned(),
                    after: "E5".to_owned(),
                },
            ),
        ];
        assert_eq!(failed(&events, 2), Vec::<Failed>::new());
        assert_eq!(
            events
                .iter()
                .filter(|e| failure_of(&e.kind) == Some("A"))
                .count(),
            3
        );
        events.push(land_failed(7, "A"));
        events.push(retry_of(8, "A", 1, "E7"));
        events.push(land_failed(9, "A"));
        assert_eq!(
            failed(&events, 2),
            Vec::<Failed>::new(),
            "two more failures don't hold it"
        );
        events.push(retry_of(10, "A", 2, "E9"));
        events.push(land_failed(11, "A"));
        assert_eq!(failed(&events, 2), vec![Failed::new("A", "E11", 3)]);
    }

    #[test]
    fn a_queued_landing_and_a_session_end_are_not_failures() {
        let queued = Kind::LandQueued {
            item: "A".to_owned(),
            behind: None,
            behind_branch: None,
            attempt: None,
        };
        let capped = Kind::Finish {
            item: "A".to_owned(),
            outcome: "capped:context".to_owned(),
            start: None,
            why: None,
            waits: None,
        };
        assert_eq!(failure_of(&queued), None);
        assert_eq!(failure_of(&capped), None);
        assert_eq!(failure_of(&land_failed(1, "A").kind), Some("A"));
    }

    #[test]
    fn a_retry_brief_says_which_attempt_of_how_many_and_what_comes_past_it() {
        assert_eq!(
            brief_line(1, 2),
            "attempt 1 of 2; past 2 the item is held with this failure and the rest of the course goes on"
        );
        let line = describe(&land_failed(4, "A"));
        assert_eq!(
            line,
            "E4: the landing's `checks` step failed, exit 1; its output: land/0001/1/checks.log"
        );
    }

    #[test]
    fn the_course_and_the_mode_are_the_journals_last_word() {
        let course = |n| {
            event(
                n,
                Kind::Course {
                    goal: "3D".to_owned(),
                    items: vec!["1".to_owned()],
                    fill: false,
                    title: Some("3D rendering".to_owned()),
                    groups: vec![Group {
                        name: "lighting".to_owned(),
                        items: vec!["1".to_owned()],
                    }],
                    outside: Vec::new(),
                    worktree: None,
                    agents: None,
                    harness: None,
                    chats: false,
                    milestones: None,
                },
            )
        };
        let events = [course(1)];
        let now = now(&events).unwrap_or_else(|| panic!("no course"));
        assert_eq!(now.title.as_deref(), Some("3D rendering"));
        assert_eq!(now.groups[0].name, "lighting");
        // An addition joins its items, groups and branches to the course in
        // force, keeping its title (ticket 0120).
        let added = event(
            3,
            Kind::CourseAdded {
                items: vec!["2".to_owned()],
                groups: vec![Group {
                    name: "shadows".to_owned(),
                    items: vec!["2".to_owned()],
                }],
                outside: Vec::new(),
                branches: vec![GivenBranch {
                    item: "2".to_owned(),
                    branch: "b".to_owned(),
                    pr: Some(7),
                }],
                agents: None,
                harness: None,
            },
        );
        let grown = super::now(&[course(1), added.clone()]).unwrap_or_else(|| panic!("none"));
        assert_eq!(grown.items, ["1", "2"]);
        assert_eq!(grown.title.as_deref(), Some("3D rendering"));
        let force = crate::groups::in_force(&[course(1), added.clone()]);
        let names: Vec<&str> = force.groups.iter().map(|g| g.name.as_str()).collect();
        assert_eq!(names, ["lighting", "shadows"]);
        // A group named on an addition keeps what it holds: the new ids
        // join it, and an id named twice is there once.
        let group_of = |name: &str, ids: &[&str]| Group {
            name: name.to_owned(),
            items: ids.iter().map(|i| (*i).to_owned()).collect(),
        };
        let groups = joined(
            &force,
            &[
                group_of("lighting", &["3"]),
                group_of("sky", &["4"]),
                group_of("lighting", &["3", "5"]),
            ],
        );
        assert_eq!(
            groups,
            [
                group_of("lighting", &["1", "3", "5"]),
                group_of("sky", &["4"])
            ]
        );
        assert_eq!(grown.branch_of("2").and_then(|b| b.pr), Some(7));
        // A new course starts anew.
        assert!(super::now(&[course(1), added, course(4)]).is_some_and(|c| c.branches.is_empty()));
        let ended = [course(1), event(2, Kind::CourseEnded {})];
        assert_eq!(super::now(&ended), None);
        assert_eq!(attention(&[]), Attention::Attended);
        let mode = |n, m: &str| event(n, Kind::Mode { mode: m.to_owned() });
        assert_eq!(attention(&[mode(1, "hands-off")]), Attention::HandsOff);
        assert_eq!(
            attention(&[mode(1, "hands-off"), mode(2, "attended")]),
            Attention::Attended
        );
    }

    /// Ticket 0193: the last count given since the course was set; none in
    /// a journal written before the field, and none on a new course.
    #[test]
    fn the_limit_in_force_is_the_last_given_since_the_course_was_set() {
        let read = |n: u32, kind: &str| -> Event {
            let text = format!(r#"{{"goal":"g","items":["1"],"fill":false,{kind}}}"#);
            event(
                n,
                serde_json::from_str(&text).unwrap_or_else(|e| panic!("{e}: {text}")),
            )
        };
        let old = read(1, r#""kind":"course""#);
        let old_added = read(2, r#""kind":"course-added""#);
        let set = read(3, r#""kind":"course","agents":3"#);
        let changed = read(4, r#""kind":"course-added","agents":2"#);
        let kept = |events: &[&Event]| {
            let events: Vec<Event> = events.iter().map(|&e| e.clone()).collect();
            limit(&events, None)
        };
        assert_eq!(kept(&[]), None);
        assert_eq!(kept(&[&old, &old_added]), None);
        assert_eq!(kept(&[&set, &old_added]), Some(3));
        assert_eq!(kept(&[&set, &changed, &old_added]), Some(2));
        assert_eq!(kept(&[&old, &changed]), Some(2));
        assert_eq!(kept(&[&set, &changed, &old]), None);
        let ended = event(5, Kind::CourseEnded {});
        assert_eq!(kept(&[&set, &ended]), None);
        // A call's own count comes first.
        assert_eq!(limit(&[set], Some(5)), Some(5));
    }

    /// Ticket 0152: prose too long to print whole still says there is
    /// something to regroup.
    #[test]
    fn prose_cut_short_still_says_what_to_regroup() {
        let long = "wave 1  0001  a title  runs now\n".repeat(2_000);
        let text = format!("course E1: 3D\nregroup: one\nregroup: two\n{long}");
        let said = bounded(text.clone(), true, None);
        assert!(said.contains("\nregroup: 2 to settle: "), "{said}");
        assert_eq!(bounded(text, false, None).matches("regroup: ").count(), 2);
        assert!(!bounded(long, true, None).contains("regroup"));
    }

    #[test]
    fn a_goal_is_ids_a_range_or_a_milestone() {
        let item = |id: &str, m: &str| GraphItem {
            id: id.to_owned(),
            title: None,
            milestone: Some(m.to_owned()),
            waits_for: Vec::new(),
            human: None,
            parked: false,
            reason: None,
            ..GraphItem::default()
        };
        let listing = GraphV1 {
            items: vec![
                item("0040", "3D"),
                item("0041", "3D"),
                item("0042", "audio"),
                item("0050", "audio"),
            ],
        };
        let words = |w: &[&str]| w.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>();
        let ids = |list: &[&str]| list.iter().map(|s| ItemId::new(*s)).collect::<Vec<_>>();
        assert_eq!(
            goal_ids(&listing, &words(&["3d"])),
            Ok(ids(&["0040", "0041"]))
        );
        assert_eq!(
            goal_ids(&listing, &words(&["0041-0050"])),
            Ok(ids(&["0041", "0042", "0050"]))
        );
        assert_eq!(
            goal_ids(&listing, &words(&["0050,0040"])),
            Ok(ids(&["0040", "0050"]))
        );
        assert!(goal_ids(&listing, &words(&["moon"])).is_err());
    }

    #[test]
    fn the_flags_parse_and_only_the_report_is_ungated() {
        let parsed = parse(&[
            "course",
            "0040,0041",
            "--fill",
            "--title",
            "3D rendering",
            "--group",
            "lighting=0040,0041",
        ]);
        assert_eq!(
            parsed,
            Some(Ok(Args::Course {
                goal: vec!["0040,0041".to_owned()],
                fill: true,
                title: Some("3D rendering".to_owned()),
                groups: vec![Group {
                    name: "lighting".to_owned(),
                    items: vec!["0040".to_owned(), "0041".to_owned()],
                }],
                harness: None,
                chats: false,
                agents: None,
                prose: false,
            }))
        );
        assert!(matches!(parse(&["course"]), Some(Err(_))));
        assert!(matches!(
            parse(&["course", "x", "--group", "bad"]),
            Some(Err(_))
        ));
        assert!(matches!(parse(&["mode", "away"]), Some(Err(_))));
        // Adding (ticket 0120): ids, groups, a branch and its pull request.
        assert_eq!(
            parse(&[
                "course",
                "--add",
                "0119,0120",
                "--group",
                "The pane's polish=0119",
                "--branch",
                "0119=review/120",
                "--pr",
                "0119=#120",
            ]),
            Some(Ok(Args::Add(Added {
                ordered: order::Ordered::default(),
                ids: vec!["0119".to_owned(), "0120".to_owned()],
                groups: vec![Group {
                    name: "The pane's polish".to_owned(),
                    items: vec!["0119".to_owned()],
                }],
                branches: vec![GivenBranch {
                    item: "0119".to_owned(),
                    branch: "review/120".to_owned(),
                    pr: Some(120),
                }],
                harness: None,
                agents: None,
                prose: false,
            })))
        );
        assert!(matches!(
            parse(&["course", "--branch", "0119=b"]),
            Some(Ok(Args::Add(added))) if added.ids.is_empty()
        ));
        for bad in [
            &["course", "--add"][..],
            &["course", "--add", "1", "--title", "t"],
            &["course", "--add", "1", "--fill"],
            &["course", "3D", "--branch", "1=b"],
            &["course", "--add", "1", "--pr", "1=2"],
            &["course", "--branch", "1=-b"],
            &["course", "--branch", "1=a b"],
            &["course", "--branch", "1=b", "--pr", "1=x"],
            &["course", "3D", "--agents", "0"],
            &["course", "3D", "--prose"],
        ] {
            assert!(matches!(parse(bad), Some(Err(_))), "{bad:?}");
        }
        assert!(gated(&["course", "--add", "1"]));
        assert_eq!(parse(&["plan"]), None);
        assert!(gated(&["course", "3D"]));
        assert!(gated(&["course", "--end"]));
        assert!(!gated(&["course", "--report"]));
        for w in ["mode", "retry", "clear-failed", "sign-off"] {
            assert!(gated(&[w, "x"]), "{w}");
        }
    }
}
