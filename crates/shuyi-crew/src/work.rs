//! Runs talk while they work (ticket 3730): `say`, `reply`, `choice`,
//! `agree`, `post`, `journal`'s filters and `inbox`, the commit guard a
//! concern holds, and the overlaps a claim synthesizes. The messages are
//! journal events (`store::Kind::Intent` and the four after it); who reads
//! each is [`crate::address`]'s, computed, never chosen; and none leaves
//! the machine (`docs/messages.md`).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use serde_json::{Value, json};
use shuyi_crew::answers::{self, Footprint, GraphV1};
use shuyi_crew::secret;
use shuyi_crew_plan::{InboxLine, Thread, ThreadRow};

use crate::address::{self, MAIN, Predicted, Reader, number};
use crate::charter;
use crate::claim::{Held, Wanted};
use crate::config::{Commands, Config};
use crate::detach::now;
use crate::landed::{self, FIXES, Wake};
use crate::run::ProjectCommand;
use crate::store::{
    BUILDS_ON, Event, Kind, Store, WHY_BYTES, Writer, open_starts, parent_holder, start_item,
};

/// The help lines of these subcommands.
pub const HELP: &str = "\
\x20 shuyi-crew say <path|resource>... [--resource <id>]... --why <text>
            [--as <run>] [--json]
                                  this run starts on these (ticket 3730):
                                  every other live run whose claims,
                                  footprint or intents share one hears it;
                                  it prints who and why. No --ack: it
                                  changes no item; <text> says why, never
                                  a secret value or a file's contents
  shuyi-crew reply E<n> --kind overlap|tell-me|concern|ack [--on <resource>]...
            --why <text> [--as <run>] [--json]
                                  answer E<n>: me too, tell me your choice,
                                  a concern (it holds your peer's next
                                  commit of those resources until it acks
                                  or agrees), or an ack; --on: the part of
                                  E<n>'s resources it is about (all of
                                  them when not given); <text> says why,
                                  never a secret value or a file's contents
  shuyi-crew reply E<n> --kind waits [--reason fixes|builds-on] --why <text>
            [--as <run>] [--json]
                                  this run waits for the item of E<n>'s run
                                  to land, as `wait-for` says; <text> says
                                  why, never a secret value or a file's
                                  contents
  shuyi-crew wait-for <item|#PR> --why <text> [--reason fixes|builds-on]
            [--as <run>] [--json]
                                  this run waits for the item to land: its
                                  inbox says so once it has, however it
                                  lands, and what to do then. fixes: it
                                  fixes a failure of this run's; builds-on
                                  (the default): this run needs its code;
                                  <text> says why, never a secret value or
                                  a file's contents
  shuyi-crew woke [--json]        the runs that wait on an item that landed
                                  and haven't heard, each with its session
  shuyi-crew woke E<n> --to <run> [--sent | --failed]
                                  before you push to a waiter: takes the
                                  push and prints the message and the
                                  address (exit 3: another has it, or it was
                                  read). After it: --sent, or --failed,
                                  which leaves it to the next sender, as 60
                                  seconds with neither do
  shuyi-crew choice <resource>... [--resource <id>]... --what <text>
            [--thread E<n>] [--as <run>] [--json]
                                  this run's decision, for those who asked
                                  tell-me in the thread; <text> says what,
                                  never a secret value or a file's contents
  shuyi-crew agree E<n> --owner <run> --shape <text> --ack R<n> [--as <run>]
            [--json]
                                  <run> builds the shared piece of E<n>'s
                                  thread, its shape <text>: ownership,
                                  never an order or a planner edge; <text>
                                  never a secret value or a file's contents
  shuyi-crew post [--on <path|resource>]... [--resource <id>]... [--re E<n>]
            [--tag <word>]... [--to <run>]... <text> [--as <run>] [--json]
                                  a note for the runs that share its
                                  resources (none: --to's and the
                                  conductor's): progress, a hand-off, a
                                  problem that blocks nothing. It never
                                  assigns work; <text> is never a secret
                                  value or a file's contents
  shuyi-crew journal [--for <run>] [--since E<n>] [--on <resource>] [--kind <k>]
            [--tag <word>] [--json]
                                  the journal's events that match every
                                  filter given, one JSON line each
  shuyi-crew inbox [--as <run>] [--since E<n>] [--budget <bytes>] [--peek]
            [--pr-lines | --pointer] [--json]
                                  the unread events addressed to the run, by
                                  thread, oldest first, within <bytes>
                                  (8192): what it prints is marked read, and
                                  its last line counts what it cut; --peek
                                  marks nothing; --pr-lines: one `Overlap:`
                                  line per overlap thread, for the PR body;
                                  --pointer (with --peek): the conductor's
                                  one line for the worker, no peer's text.
                                  <run> is a run's branch or item, or `main`
                                  for the conductor; a run speaks only for
                                  itself, and only the conductor reads
                                  another run's inbox, with --peek. Each
                                  answer ends with the run's unread count;
                                  a word with `:` is a resource id, any
                                  other a path; --resource <id> names an id
                                  with no `:`
";

/// An inbox's default budget, in bytes.
pub const BUDGET: usize = 8192;

/// A reply's kinds, as the command takes them and as journaled.
const ANSWERS: [(&str, &str); 5] = [
    ("overlap", "overlap"),
    ("tell-me", "tell_me"),
    ("concern", "concern"),
    ("ack", "ack"),
    (WAITS, WAITS),
];

/// The reply that is a wait on the answered run's item (ticket 3752).
const WAITS: &str = "waits";

/// A `shuyi-crew` work subcommand, its arguments checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Work {
    Say {
        on: Vec<String>,
        ids: Vec<String>,
        why: String,
        common: Common,
    },
    Reply {
        to: String,
        answer: String,
        on: Vec<String>,
        why: String,
        common: Common,
    },
    /// `wait-for`, or `reply --kind waits`, whose `on` is the event it
    /// answers.
    WaitFor {
        on: String,
        reply: bool,
        reason: String,
        why: String,
        common: Common,
    },
    /// `woke`, with no event: the waiters to wake.
    Woke {
        push: Option<(String, String, &'static str)>,
        json: bool,
    },
    Choice {
        on: Vec<String>,
        ids: Vec<String>,
        what: String,
        thread: Option<String>,
        common: Common,
    },
    Agree {
        thread: String,
        owner: String,
        shape: String,
        common: Common,
    },
    Post {
        on: Vec<String>,
        ids: Vec<String>,
        re: Option<String>,
        tags: Vec<String>,
        to: Vec<String>,
        text: String,
        common: Common,
    },
    Journal(Filter),
    Inbox {
        since: Option<u64>,
        budget: usize,
        peek: bool,
        pr_lines: bool,
        pointer: bool,
        common: Common,
    },
}

/// The flags every work subcommand takes.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Common {
    /// `--as <run>`.
    pub as_run: Option<String>,
    /// `--json`.
    pub json: bool,
}

/// `journal`'s filters.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Filter {
    pub for_run: Option<String>,
    pub since: Option<u64>,
    pub on: Option<String>,
    pub kind: Option<String>,
    pub tag: Option<String>,
}

/// An event id's number, or why it isn't one.
fn event_id(flag: &str, e: &str) -> Result<u64, String> {
    match e.strip_prefix('E').and_then(|n| n.parse::<u64>().ok()) {
        Some(n) if n > 0 && !e[1..].starts_with('0') => Ok(n),
        _ => Err(format!("{flag} takes an event id E<n>, not `{e}`")),
    }
}

/// `words` as a work subcommand: `None` when they are another one.
pub fn parse(words: &[&str]) -> Option<Result<Work, String>> {
    let filters = ["--for", "--since", "--on", "--kind", "--tag", "--json"];
    Some(match words {
        ["say", rest @ ..] => say(rest),
        ["reply", rest @ ..] => reply(rest),
        ["wait-for", rest @ ..] => wait_for(rest),
        ["woke", rest @ ..] => woke(rest),
        ["choice", rest @ ..] => choice(rest),
        ["agree", rest @ ..] => agree(rest),
        ["post", rest @ ..] => post(rest),
        ["inbox", rest @ ..] => inbox(rest),
        ["journal", first, ..] if filters.contains(first) => journal(&words[1..]),
        _ => return None,
    })
}

/// Flags and positional words, `--json` and `--as` taken into `common`;
/// `flags` names each flag that takes a value, `repeated` those given
/// more than once.
struct Words<'a> {
    values: BTreeMap<&'a str, Vec<&'a str>>,
    switches: BTreeSet<&'a str>,
    plain: Vec<&'a str>,
    common: Common,
}

fn words<'a>(
    call: &str,
    words: &[&'a str],
    flags: &[&'a str],
    switches: &[&'a str],
) -> Result<Words<'a>, String> {
    let mut out = Words {
        values: BTreeMap::new(),
        switches: BTreeSet::new(),
        plain: Vec::new(),
        common: Common::default(),
    };
    let mut it = words.iter();
    while let Some(&w) = it.next() {
        if w == "--json" {
            out.common.json = true;
        } else if w == "--as" {
            let v = it.next().ok_or("`--as` takes a run")?;
            if out.common.as_run.replace((*v).to_owned()).is_some() {
                return Err("`--as` is given twice".to_owned());
            }
        } else if let Some(&f) = flags.iter().find(|f| **f == w) {
            let v = it.next().ok_or_else(|| format!("`{f}` takes a value"))?;
            out.values.entry(f).or_default().push(v);
        } else if let Some(&s) = switches.iter().find(|s| **s == w) {
            out.switches.insert(s);
        } else if w.starts_with("--") {
            return Err(format!("`{call}` doesn't take `{w}`"));
        } else {
            out.plain.push(w);
        }
    }
    Ok(out)
}

impl Words<'_> {
    fn one(&self, flag: &str) -> Result<Option<String>, String> {
        match self.values.get(flag).map(Vec::as_slice) {
            None | Some([]) => Ok(None),
            Some([v]) => Ok(Some((*v).to_owned())),
            Some(_) => Err(format!("`{flag}` is given twice")),
        }
    }

    fn all(&self, flag: &str) -> Vec<String> {
        self.values
            .get(flag)
            .map_or_else(Vec::new, |v| v.iter().map(|s| (*s).to_owned()).collect())
    }

    fn needs(&self, flag: &str, call: &str) -> Result<String, String> {
        self.one(flag)?
            .ok_or_else(|| format!("`{call}` needs `{flag} <text>`"))
    }
}

fn say(rest: &[&str]) -> Result<Work, String> {
    let w = words("say", rest, &["--why", "--resource"], &[])?;
    if w.plain.is_empty() && w.all("--resource").is_empty() {
        return Err("`say` takes the paths or resources the run starts on".to_owned());
    }
    Ok(Work::Say {
        on: w.plain.iter().map(|s| (*s).to_owned()).collect(),
        ids: w.all("--resource"),
        why: w.needs("--why", "say")?,
        common: w.common,
    })
}

/// `--reason`: `builds-on` when it isn't given.
fn reason_of(w: &Words<'_>) -> Result<String, String> {
    match w.one("--reason")? {
        None => Ok(BUILDS_ON.to_owned()),
        Some(r) if r == FIXES || r == BUILDS_ON => Ok(r),
        Some(r) => Err(format!("`--reason` takes fixes or builds-on, not `{r}`")),
    }
}

fn wait_for(rest: &[&str]) -> Result<Work, String> {
    let w = words("wait-for", rest, &["--why", "--reason"], &[])?;
    let [on] = w.plain[..] else {
        return Err(
            "`wait-for` takes the item it waits for, or its pull request `#<n>`".to_owned(),
        );
    };
    Ok(Work::WaitFor {
        on: on.to_owned(),
        reply: false,
        reason: reason_of(&w)?,
        why: w.needs("--why", "wait-for")?,
        common: w.common,
    })
}

fn woke(rest: &[&str]) -> Result<Work, String> {
    let w = words("woke", rest, &["--to"], &["--sent", "--failed"])?;
    if w.common.as_run.is_some() {
        return Err("`woke` names the waiter with `--to <run>`, not `--as`".to_owned());
    }
    let state = match (
        w.switches.contains("--sent"),
        w.switches.contains("--failed"),
    ) {
        (true, true) => return Err("`--sent` and `--failed` don't go together".to_owned()),
        (true, false) => "sent",
        (false, true) => "failed",
        (false, false) => "sending",
    };
    let to = w.one("--to")?;
    let push = match (&w.plain[..], to) {
        ([], None) if state == "sending" => None,
        ([line], Some(to)) => {
            event_id("`woke`", line)?;
            Some(((*line).to_owned(), to, state))
        }
        _ => return Err("`woke` takes a landed event and its waiter: E<n> --to <run>".to_owned()),
    };
    Ok(Work::Woke {
        push,
        json: w.common.json,
    })
}

fn reply(rest: &[&str]) -> Result<Work, String> {
    let w = words("reply", rest, &["--kind", "--on", "--why", "--reason"], &[])?;
    let [to] = w.plain[..] else {
        return Err("`reply` takes the event it answers, E<n>".to_owned());
    };
    event_id("`reply`", to)?;
    let kind = w.needs("--kind", "reply")?;
    let answer = ANSWERS
        .iter()
        .find(|(word, _)| *word == kind)
        .map(|(_, a)| (*a).to_owned())
        .ok_or_else(|| {
            format!("`--kind` takes overlap, tell-me, concern, ack or waits, not `{kind}`")
        })?;
    if answer == WAITS {
        if !w.all("--on").is_empty() {
            return Err("a `waits` is on the run's whole item: it takes no `--on`".to_owned());
        }
        return Ok(Work::WaitFor {
            on: to.to_owned(),
            reply: true,
            reason: reason_of(&w)?,
            why: w.needs("--why", "reply")?,
            common: w.common,
        });
    }
    if w.one("--reason")?.is_some() {
        return Err("`--reason` goes with `--kind waits`".to_owned());
    }
    Ok(Work::Reply {
        to: to.to_owned(),
        answer,
        on: w.all("--on"),
        why: w.needs("--why", "reply")?,
        common: w.common,
    })
}

fn choice(rest: &[&str]) -> Result<Work, String> {
    let w = words("choice", rest, &["--what", "--thread", "--resource"], &[])?;
    let thread = w.one("--thread")?;
    if let Some(t) = &thread {
        event_id("`--thread`", t)?;
    }
    Ok(Work::Choice {
        on: w.plain.iter().map(|s| (*s).to_owned()).collect(),
        ids: w.all("--resource"),
        what: w.needs("--what", "choice")?,
        thread,
        common: w.common,
    })
}

fn agree(rest: &[&str]) -> Result<Work, String> {
    let w = words("agree", rest, &["--owner", "--shape"], &[])?;
    let [thread] = w.plain[..] else {
        return Err("`agree` takes the thread's event, E<n>".to_owned());
    };
    event_id("`agree`", thread)?;
    Ok(Work::Agree {
        thread: thread.to_owned(),
        owner: w
            .one("--owner")?
            .ok_or("`agree` needs `--owner <run>`, who builds the shared piece")?,
        shape: w.needs("--shape", "agree")?,
        common: w.common,
    })
}

fn post(rest: &[&str]) -> Result<Work, String> {
    let w = words(
        "post",
        rest,
        &["--on", "--re", "--tag", "--to", "--resource"],
        &[],
    )?;
    let [text] = w.plain[..] else {
        return Err("`post` takes its text as one argument (quote it)".to_owned());
    };
    let re = w.one("--re")?;
    if let Some(e) = &re {
        event_id("`--re`", e)?;
    }
    Ok(Work::Post {
        on: w.all("--on"),
        ids: w.all("--resource"),
        re,
        tags: w.all("--tag"),
        to: w.all("--to"),
        text: text.to_owned(),
        common: w.common,
    })
}

fn journal(rest: &[&str]) -> Result<Work, String> {
    let w = words(
        "journal",
        rest,
        &["--for", "--since", "--on", "--kind", "--tag"],
        &[],
    )?;
    if let Some(p) = w.plain.first() {
        return Err(format!("`journal`'s filters take no `{p}`"));
    }
    if w.common.as_run.is_some() {
        return Err("`journal` reads for a run with `--for <run>`, not `--as`".to_owned());
    }
    let since = w
        .one("--since")?
        .map(|e| event_id("`--since`", &e))
        .transpose()?;
    Ok(Work::Journal(Filter {
        for_run: w.one("--for")?,
        since,
        on: w.one("--on")?,
        kind: w.one("--kind")?,
        tag: w.one("--tag")?,
    }))
}

fn inbox(rest: &[&str]) -> Result<Work, String> {
    let w = words(
        "inbox",
        rest,
        &["--since", "--budget"],
        &["--peek", "--pr-lines", "--pointer"],
    )?;
    if let Some(p) = w.plain.first() {
        return Err(format!("`inbox` takes no `{p}`"));
    }
    let since = w
        .one("--since")?
        .map(|e| event_id("`--since`", &e))
        .transpose()?;
    let budget = match w.one("--budget")? {
        None => BUDGET,
        Some(b) => b
            .parse()
            .ok()
            .filter(|&b| b > 0)
            .ok_or_else(|| format!("`--budget` takes bytes from 1, not `{b}`"))?,
    };
    let pointer = w.switches.contains("--pointer");
    let peek = w.switches.contains("--peek");
    if pointer && !peek {
        return Err("`--pointer` goes with `--peek`: it marks nothing read".to_owned());
    }
    Ok(Work::Inbox {
        since,
        budget,
        peek,
        pr_lines: w.switches.contains("--pr-lines"),
        pointer,
        common: w.common,
    })
}

/// A word a run gives as a resource: one with a `:` is a resource id
/// (`path:a.rs`, `registry:x`); anything else is a path, `path:<path>`.
fn resource_of(word: &str) -> String {
    if word.contains(':') {
        word.to_owned()
    } else {
        format!("path:{}", word.trim_start_matches("./"))
    }
}

/// A free text within [`WHY_BYTES`], never cut.
fn within(field: &str, text: &str) -> Result<(), String> {
    if text.trim().is_empty() {
        return Err(format!("{field} is empty: say what it is"));
    }
    if text.len() > WHY_BYTES {
        return Err(format!(
            "{field} is at most {WHY_BYTES} bytes; this one is {}: say it shorter, nothing \
             is cut",
            text.len()
        ));
    }
    Ok(())
}

impl Work {
    /// Refuses a credential in its free text (ticket 0028), and a text
    /// past its limit, before anything is written.
    pub fn no_credential(&self) -> Result<(), String> {
        let (field, text) = match self {
            Work::Say { why, .. } => ("`say --why`", why),
            Work::Reply { why, .. } => ("`reply --why`", why),
            Work::WaitFor { why, .. } => ("a wait's `--why`", why),
            Work::Choice { what, .. } => ("`choice --what`", what),
            Work::Agree { shape, .. } => ("`agree --shape`", shape),
            Work::Post { text, .. } => ("`post`'s text", text),
            Work::Journal(_) | Work::Inbox { .. } | Work::Woke { .. } => return Ok(()),
        };
        within(field, text)?;
        secret::refuse(field, text)
    }

    /// Its `--as` and `--json`, which a gated call's flags give (`agree`,
    /// whose `--ack` the charter checks).
    pub fn with_gate(mut self, as_run: Option<String>, json: bool) -> Self {
        if let Work::Agree { common, .. } = &mut self {
            if common.as_run.is_none() {
                common.as_run = as_run;
            }
            common.json |= json;
        }
        self
    }
}

/// What a work command knows of the project: the journal, the runs, the
/// footprints it read, the titles.
struct Here<'a> {
    root: &'a Path,
    commands: &'a Commands,
    store: Store,
    writer: Writer,
    footprints: std::cell::RefCell<BTreeMap<String, Predicted>>,
    graph: std::cell::OnceCell<Option<GraphV1>>,
    /// The configuration, for a call that reads an inbox: a fix claim's
    /// standing is read with it ([`Here::standing`]).
    config: Option<&'a Config>,
    /// Each earlier fix claim's standing, by its event, read once.
    stands: std::cell::RefCell<BTreeMap<String, bool>>,
}

/// No earlier fix claim's standing read.
static NONE_STAND: BTreeSet<String> = BTreeSet::new();

/// A run: its branch (or [`MAIN`]), its item and its start's number.
#[derive(Debug, Clone)]
struct Peer {
    run: String,
    item: Option<String>,
    since: u64,
    worktree: Option<String>,
}

impl<'a> Here<'a> {
    fn open(root: &'a Path, commands: &'a Commands) -> Result<Self, String> {
        Ok(Self {
            root,
            commands,
            store: Store::open(root)?,
            writer: Writer::here(root),
            footprints: std::cell::RefCell::default(),
            graph: std::cell::OnceCell::new(),
            config: None,
            stands: std::cell::RefCell::default(),
        })
    }

    /// [`Here::open`] for a call that reads an inbox.
    fn reading(root: &'a Path, config: &'a Config) -> Result<Self, String> {
        Ok(Self {
            config: Some(config),
            ..Self::open(root, &config.commands)?
        })
    }

    /// The fix claims made before `run` started that still stand (ticket
    /// 0168), by event, those in `read` left out. Reading where one stands
    /// asks the remote and the pull request's host, so it is done once a
    /// call, and only when there is such a claim. One that can't be read
    /// is left out with a warning: it stays unread for the next call.
    fn standing(&self, events: &[Event], run: &Peer, read: &BTreeSet<u64>) -> BTreeSet<String> {
        let claims: Vec<&Event> = address::earlier_claims(events, &run.run, run.since)
            .into_iter()
            .filter(|e| !read.contains(&number(&e.id)))
            .collect();
        let mut stands = self.stands.borrow_mut();
        let new: Vec<&Event> = claims
            .iter()
            .copied()
            .filter(|e| !stands.contains_key(&e.id))
            .collect();
        if let (false, Some(config)) = (new.is_empty(), self.config) {
            let stand = crate::fix_cmd::standing(self.root, config, &new).unwrap_or_else(|e| {
                eprintln!(
                    "shuyi-crew: warning: whether an earlier fix claim still stands can't be \
                     read, so the inbox leaves it out: {e}"
                );
                BTreeSet::new()
            });
            for e in new {
                stands.insert(e.id.clone(), stand.contains(&e.id));
            }
        }
        claims
            .into_iter()
            .filter(|e| stands.get(&e.id) == Some(&true))
            .map(|e| e.id.clone())
            .collect()
    }

    /// `item`'s predicted footprint, read once; an unreadable one is
    /// empty, with a note.
    fn predicted(&self, item: Option<&str>) -> Predicted {
        let Some(item) = item else {
            return Predicted::default();
        };
        if let Some(p) = self.footprints.borrow().get(item) {
            return p.clone();
        }
        let p = match crate::plan::footprint(self.root, &self.commands.footprint, item) {
            Ok(fp) => predicted_of(&fp),
            Err(e) => {
                eprintln!("shuyi-crew: {item}'s footprint is read as empty: {e}");
                Predicted::default()
            }
        };
        self.footprints
            .borrow_mut()
            .insert(item.to_owned(), p.clone());
        p
    }

    /// The `main` items land on, as this clone names it.
    fn main(&self) -> String {
        self.config
            .map_or_else(|| "main".to_owned(), crate::course::target_main)
    }

    /// The project's open items, when it names a `graph` command.
    fn graph(&self) -> Option<&GraphV1> {
        self.graph
            .get_or_init(|| {
                let template = self.commands.graph.as_ref()?;
                let command = ProjectCommand::new("commands.graph", template, &[]);
                command
                    .json(self.root)
                    .ok()
                    .and_then(|v| answers::read(&v).ok())
            })
            .as_ref()
    }

    /// `item`'s title, when the graph gives one.
    fn title(&self, item: &str) -> Option<String> {
        self.graph()?
            .items
            .iter()
            .find(|i| i.id == item)
            .and_then(|i| i.title.clone())
    }

    /// The live runs: each branch with an open start (a sub-agent's as its
    /// parent's) or a claim, with its item.
    fn runs(&self, events: &[Event]) -> Result<Vec<Peer>, String> {
        let mut runs = started(events);
        let claims = self.store.lock()?.claims()?;
        for c in claims.claims {
            runs.entry(c.branch.clone()).or_insert(Peer {
                run: c.branch,
                item: None,
                since: 0,
                worktree: Some(c.worktree),
            });
        }
        Ok(runs.into_values().collect())
    }

    /// This worktree's run: its branch's (a sub-agent's parent's), or
    /// [`MAIN`] when the branch has no run.
    fn here(&self, events: &[Event], runs: &[Peer]) -> Result<Peer, String> {
        let branch = self.writer.read_branch()?.map(str::to_owned);
        let branch = branch.map(|b| parent_holder(events, &b).map_or(b, |(p, _)| p));
        Ok(branch
            .and_then(|b| runs.iter().find(|r| r.run == b).cloned())
            .unwrap_or_else(main_run))
    }

    /// The run `given` names (a branch, an item or `main`), or this
    /// worktree's. Naming another run than this worktree's is refused,
    /// naming the worktree that holds it, but for the conductor reading a
    /// run's inbox with `peek`.
    fn run_as(
        &self,
        events: &[Event],
        runs: &[Peer],
        given: Option<&str>,
        peek: bool,
    ) -> Result<Peer, String> {
        let here = self.here(events, runs)?;
        let Some(given) = given else {
            return Ok(here);
        };
        let named = find_run(runs, given)?;
        if named.run == here.run || (peek && here.run == MAIN) {
            return Ok(named);
        }
        Err(crate::refusal::text(&format!(
            "`{given}` is the run of {}, and this worktree's run is `{}`: a run speaks only \
             for itself (only the conductor reads another run's inbox, with --peek).\nRun \
             it in that worktree, without `--as`.",
            named
                .worktree
                .as_deref()
                .map_or_else(|| "another worktree".to_owned(), |w| format!("`{w}`")),
            here.run
        )))
    }

    /// `run`'s unread events, oldest first, each with why: those reaching
    /// it that its read marks don't hold.
    fn unread<'e>(&self, events: &'e [Event], run: &Peer) -> Vec<(&'e Event, String)> {
        let predicted = self.predicted(run.item.as_deref());
        let read = read_marks(&self.store, &run.run);
        let standing = self.standing(events, run, &read);
        unread_of(&read, events, &reader_of(run, &predicted, &standing))
    }

    /// The piggyback (ticket 3730): `run`'s unread count and oldest ref.
    fn piggyback(&self, run: &Peer) -> Result<Value, String> {
        let events = self.store.events()?;
        let unread = self.unread(&events, run);
        Ok(json!({
            "unread": unread.len(),
            "oldest": unread.first().map(|(e, _)| e.id.clone()),
        }))
    }

    /// Marks `ids` read for `run`, under the store's lock.
    fn mark(&self, run: &str, ids: &[u64]) -> Result<(), String> {
        if ids.is_empty() {
            return Ok(());
        }
        let _lock = self.store.lock()?;
        let mut read = read_marks(&self.store, run);
        read.extend(ids);
        let file = marks_file(&self.store, run);
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        let text = json!({ "run": run, "read": read }).to_string();
        std::fs::write(&file, text).map_err(|e| format!("{}: {e}", file.display()))
    }

    /// Whether `branch`'s run is done: its item landed by the journal, or
    /// the project's graph no longer lists it open.
    fn done(&self, events: &[Event], branch: &str) -> bool {
        let Some(item) = item_of(events, branch) else {
            return false;
        };
        let landed = events.iter().any(|e| {
            matches!(&e.kind, Kind::Finish { item: i, outcome, .. } if i == item && outcome == "landed")
        });
        landed
            || self
                .graph()
                .is_some_and(|g| g.items.iter().all(|i| i.id != *item))
    }

    /// The hand-overs the journal calls for, written (ticket 3730): each
    /// a `choice` naming the new owner, and one for each other non-owner
    /// whose agreement moves to it.
    fn settle(&self, events: &[Event], runs: &[Peer]) -> Result<(), String> {
        let live: BTreeSet<String> = runs
            .iter()
            .filter(|r| r.item.is_some())
            .map(|r| r.run.clone())
            .collect();
        let due = address::hand_overs(events, &live, |o| self.done(events, o));
        if due.is_empty() {
            return Ok(());
        }
        let lock = self.store.lock()?;
        // Under the lock, only what is still due, among the runs live now.
        let now = lock.events()?;
        let live: BTreeSet<String> = open_starts(&now)
            .into_iter()
            .filter(|s| matches!(&s.kind, Kind::Start { parent: None, .. }))
            .filter_map(|s| s.branch.clone())
            .collect();
        for h in address::hand_overs(&now, &live, |o| self.done(&now, o)) {
            lock.append(
                Kind::Choice {
                    run: h.to.clone(),
                    resources: Vec::new(),
                    what: format!(
                        "`{}` now builds the shared piece of {}: its owner `{}` let go of its \
                         claims before its item was done, and `{}` agreed first",
                        h.to, h.thread, h.from, h.to
                    ),
                    thread: Some(h.thread.clone()),
                    owner: Some(h.to.clone()),
                    from: Some(h.from.clone()),
                },
                &self.writer,
            )?;
            for other in &h.others {
                lock.append(
                    Kind::Choice {
                        run: h.to.clone(),
                        resources: Vec::new(),
                        what: format!(
                            "`{other}`'s agreement on {} moves to `{}`, which builds the \
                             shared piece now",
                            h.thread, h.to
                        ),
                        thread: Some(h.thread.clone()),
                        owner: None,
                        from: Some(h.from.clone()),
                    },
                    &self.writer,
                )?;
            }
        }
        Ok(())
    }
}

/// The runs with an open start of their own (a sub-agent's is its
/// parent's), by branch: from the journal alone.
fn started(events: &[Event]) -> BTreeMap<String, Peer> {
    let mut runs = BTreeMap::new();
    for s in open_starts(events) {
        let (
            Some(branch),
            Kind::Start {
                item,
                parent: None,
                worktree,
                ..
            },
        ) = (&s.branch, &s.kind)
        else {
            continue;
        };
        runs.insert(
            branch.clone(),
            Peer {
                run: branch.clone(),
                item: Some(item.clone()),
                since: number(&s.id),
                worktree: Some(worktree.clone()),
            },
        );
    }
    runs
}

/// `name`'s file name in the store's `inbox/`: any branch or id has one.
fn file_name(name: &str) -> String {
    let digest = charter::digest(name);
    let hex = digest.trim_start_matches("sha256:");
    format!("{}.json", &hex[..hex.len().min(16)])
}

/// The read marks' file of `run`, under the store.
fn marks_file(store: &Store, run: &str) -> PathBuf {
    store.dir().join("inbox").join(file_name(run))
}

fn read_marks(store: &Store, run: &str) -> BTreeSet<u64> {
    std::fs::read_to_string(marks_file(store, run))
        .ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|v| {
            v["read"]
                .as_array()
                .map(|a| a.iter().filter_map(Value::as_u64).collect())
        })
        .unwrap_or_default()
}

/// `reader`'s unread events, oldest first, each with why: those reaching it
/// that its marks `read` don't hold. What `inbox`, `status` and the pane all
/// count (ticket 0167).
fn unread_of<'e>(
    read: &BTreeSet<u64>,
    events: &'e [Event],
    reader: &Reader<'_>,
) -> Vec<(&'e Event, String)> {
    address::addressed(events, reader)
        .into_iter()
        .filter(|(e, _)| !read.contains(&number(&e.id)))
        .collect()
}

/// What the footprint `fp` predicts, as addressing reads it.
fn predicted_of(fp: &Footprint) -> Predicted {
    Predicted {
        paths: fp.paths.iter().map(|p| p.path.clone()).collect(),
        resources: fp.resources.iter().map(|r| r.id.clone()).collect(),
    }
}

/// Keeps `item`'s footprint `fp`, just read in `root`, for the pane, which
/// runs no project command ([`talks`]). A copy that can't be written is a
/// warning: the pane reads an older one.
pub fn keep_footprint(root: &Path, item: &str, fp: &Footprint) {
    let p = predicted_of(fp);
    let write = || -> Result<(), String> {
        let store = Store::open(root)?;
        if kept_footprint(&store, item).as_ref() == Some(&p) {
            return Ok(());
        }
        let file = kept_file(&store, item);
        let new = file.with_extension(format!("{}.new", std::process::id()));
        let text = json!({ "item": item, "paths": p.paths, "resources": p.resources }).to_string();
        file.parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| std::fs::write(&new, text))
            .and_then(|()| std::fs::rename(&new, &file))
            .map_err(|e| {
                let _ = std::fs::remove_file(&new);
                format!("{}: {e}", file.display())
            })
    };
    if let Err(e) = write() {
        eprintln!("shuyi-crew: warning: the pane's copy of {item}'s footprint isn't written: {e}");
    }
}

/// The file of `item`'s kept footprint.
fn kept_file(store: &Store, item: &str) -> PathBuf {
    let dir = store.dir().join("inbox").join("footprints");
    dir.join(file_name(item))
}

/// `item`'s footprint as a command last read it here, if one did.
fn kept_footprint(store: &Store, item: &str) -> Option<Predicted> {
    let text = std::fs::read_to_string(kept_file(store, item)).ok()?;
    let v: Value = serde_json::from_str(&text).ok()?;
    let words = |v: &Value| -> Option<Vec<String>> {
        v.as_array()?
            .iter()
            .map(|w| w.as_str().map(str::to_owned))
            .collect()
    };
    Some(Predicted {
        paths: words(&v["paths"])?,
        resources: words(&v["resources"])?.into_iter().collect(),
    })
}

/// The unread messages of the run of the worktree `root` (ticket 0167),
/// as `inbox` counts them, for `status`; `None` when there is none.
pub fn mail(root: &Path, config: &Config, events: &[Event]) -> Result<Option<InboxLine>, String> {
    let here = Here::reading(root, config)?;
    let me = here.here(events, &here.runs(events)?)?;
    let unread = here.unread(events, &me);
    let Some((oldest, _)) = unread.first() else {
        return Ok(None);
    };
    let threads = address::Threads::of(events);
    let mut rows: BTreeMap<(u64, &str), u32> = BTreeMap::new();
    for (e, _) in &unread {
        let thread = number(threads.root_of(&e.id));
        *rows
            .entry((thread, address::other(e, &me.run)))
            .or_default() += 1;
    }
    Ok(Some(InboxLine {
        unread: u32::try_from(unread.len()).unwrap_or(u32::MAX),
        oldest: format!("journal:{}", oldest.id),
        threads: rows
            .into_iter()
            .map(|((thread, run), unread)| ThreadRow {
                reference: format!("journal:E{thread}"),
                run: run.to_owned(),
                item: item_of(events, run).cloned(),
                unread,
            })
            .collect(),
    }))
}

/// Each pair of live runs with unread messages between them, by their
/// items, for the pane (ticket 0167): from the store alone, each run's
/// footprint as a command last read it: `plan` and `announce` before it
/// starts, and each message's writer, to say whom it reaches. A fix claimed
/// before a run started isn't counted here: whether it still stands is on
/// the remote, which the pane never asks (ticket 0168).
pub fn talks(store: &Store, events: &[Event]) -> Vec<Thread> {
    let runs = started(events);
    let mut pairs: BTreeMap<[String; 2], u32> = BTreeMap::new();
    for run in runs.values() {
        let Some(mine) = &run.item else { continue };
        let predicted = kept_footprint(store, mine).unwrap_or_default();
        let read = read_marks(store, &run.run);
        for (e, _) in unread_of(&read, events, &reader_of(run, &predicted, &NONE_STAND)) {
            let other = runs.get(address::other(e, &run.run));
            let Some(theirs) = other.and_then(|o| o.item.as_ref()).filter(|i| *i != mine) else {
                continue;
            };
            let mut pair = [mine.clone(), theirs.clone()];
            pair.sort();
            *pairs.entry(pair).or_default() += 1;
        }
    }
    pairs
        .into_iter()
        .map(|(runs, unread)| Thread { runs, unread })
        .collect()
}

/// Which of `resources` the run on `run`, `item`'s, started at `since`,
/// works on (ticket 3752): its footprint as a command last read it.
pub fn shares(
    store: &Store,
    events: &[Event],
    run: &str,
    item: &str,
    since: u64,
    resources: &BTreeSet<String>,
) -> Vec<String> {
    let predicted = kept_footprint(store, item).unwrap_or_default();
    let reader = Reader {
        run,
        item: Some(item),
        since,
        predicted: &predicted,
        standing: &NONE_STAND,
    };
    address::shares(events, &reader, resources)
}

/// The waiters of a landing nobody woke yet, and that haven't read it
/// (ticket 3752).
pub fn wakes(store: &Store, events: &[Event]) -> Vec<Wake> {
    landed::pending(events, now(), |run, line| {
        read_marks(store, run).contains(&line)
    })
}

/// `woke`: the waiters to wake, or a push of one taken or settled. Under
/// the store's lock, so of senders at once one takes it.
fn woken(
    here: &Here<'_>,
    push: Option<(String, String, &'static str)>,
    json_out: bool,
) -> Result<ExitCode, String> {
    let Some((line, to, state)) = push else {
        let wakes = wakes(&here.store, &here.store.events()?);
        if json_out {
            println!("{}", json!({ "wakes": wakes }));
            return Ok(ExitCode::SUCCESS);
        }
        for w in &wakes {
            let head = format!("{} landed, {} (`{}`) waits on it", w.landed, w.item, w.run);
            match &w.address {
                Some(a) => println!(
                    "{head}: its session is {a}; `shuyi-crew woke {} --to {}`",
                    w.line, w.item
                ),
                None => println!("{head}: unreachable, it reads it at its next call"),
            }
        }
        if wakes.is_empty() {
            println!("nobody to wake");
        }
        return Ok(ExitCode::SUCCESS);
    };
    let lock = here.store.lock()?;
    let events = lock.events()?;
    let landing = events.iter().find_map(|e| match &e.kind {
        Kind::Landed {
            item, to, commit, ..
        } if e.id == line => Some((item, to, commit)),
        _ => None,
    });
    let Some((item, waiters, commit)) = landing else {
        return Err(format!("{line} is no `landed` event of the journal"));
    };
    let run = waiters
        .iter()
        .map(|r| &r.run)
        .find(|r| **r == to || item_of(&events, r) == Some(&to))
        .ok_or_else(|| format!("{line} reaches no run `{to}`"))?;
    let mine = wakes(&here.store, &events)
        .into_iter()
        .find(|w| w.line == line && w.run == *run);
    if state == "sending" {
        let Some(wake) = mine else {
            println!("nothing to send: `{run}` has read {line}, ended, or another sends it");
            return Ok(ExitCode::from(3));
        };
        let Some(address) = &wake.address else {
            println!(
                "`{run}` has no session handle in the journal: it reads {line} at its next call"
            );
            return Ok(ExitCode::from(3));
        };
        let message = format!(
            "[shuyi-landed] {item} merged{}: you wait on it; `shuyi-crew inbox` says what to do",
            commit
                .as_ref()
                .map_or_else(String::new, |c| format!(" {}", c.get(..12).unwrap_or(c)))
        );
        if json_out {
            println!("{}", json!({ "address": address, "message": message }));
        } else {
            println!("to {address}\n{message}");
        }
    }
    lock.append(
        Kind::Woke {
            line,
            to: run.clone(),
            state: state.to_owned(),
        },
        &here.writer,
    )?;
    Ok(ExitCode::SUCCESS)
}

/// A run's name for a line: its branch and item.
fn label(events: &[Event], branch: &str) -> String {
    match item_of(events, branch) {
        Some(i) => format!("{i} (`{branch}`)"),
        None => format!("`{branch}`"),
    }
}

/// The item of `branch`'s last start, if it had one.
fn item_of<'e>(events: &'e [Event], branch: &str) -> Option<&'e String> {
    events.iter().rev().find_map(|e| match &e.kind {
        Kind::Start { item, .. } if e.branch.as_deref() == Some(branch) => Some(item),
        _ => None,
    })
}

/// `run`'s reader, its footprint and the earlier fix claims that stand read.
fn reader_of<'r>(
    run: &'r Peer,
    predicted: &'r Predicted,
    standing: &'r BTreeSet<String>,
) -> Reader<'r> {
    Reader {
        run: &run.run,
        item: run.item.as_deref(),
        since: run.since,
        predicted,
        standing,
    }
}

fn main_run() -> Peer {
    Peer {
        run: MAIN.to_owned(),
        item: None,
        since: 0,
        worktree: None,
    }
}

/// The live run `given` names: `main`, a branch, or an item.
fn find_run(runs: &[Peer], given: &str) -> Result<Peer, String> {
    if given == MAIN {
        return Ok(main_run());
    }
    runs.iter()
        .find(|r| r.run == given)
        .or_else(|| runs.iter().find(|r| r.item.as_deref() == Some(given)))
        .cloned()
        .ok_or_else(|| {
            format!(
                "no live run is `{given}` here: name a run by its branch or its item, or \
                 `main` for the conductor"
            )
        })
}

/// Runs `work` in the worktree `root`.
pub fn run(root: &Path, config: &Config, work: Work) -> Result<ExitCode, String> {
    landed::sweep(root, config);
    let here = Here::reading(root, config)?;
    let events = here.store.events()?;
    let runs = here.runs(&events)?;
    if !matches!(work, Work::Journal(_)) {
        here.settle(&events, &runs)?;
    }
    match work {
        Work::Journal(filter) => journal_filtered(&here, &runs, &filter),
        Work::Woke { push, json } => woken(&here, push, json),
        Work::Inbox {
            since,
            budget,
            peek,
            pr_lines,
            pointer,
            common,
        } => {
            let events = here.store.events()?;
            let run = here.run_as(&events, &runs, common.as_run.as_deref(), peek)?;
            if pr_lines {
                for line in overlap_lines(&events, &run.run) {
                    println!("{line}");
                }
                return Ok(ExitCode::SUCCESS);
            }
            let unread: Vec<(&Event, String)> = here
                .unread(&events, &run)
                .into_iter()
                .filter(|(e, _)| since.is_none_or(|s| number(&e.id) > s))
                .collect();
            if pointer {
                let pairs: Vec<(String, String)> = unread
                    .iter()
                    .map(|(e, _)| (e.id.clone(), kind_word(&e.kind)))
                    .collect();
                let pairs: Vec<(&str, &str)> = pairs
                    .iter()
                    .map(|(a, b)| (a.as_str(), b.as_str()))
                    .collect();
                if let Some(line) = shuyi_crew::conduct::unread_pointer(&run.run, &pairs) {
                    println!("{line}");
                }
                return Ok(ExitCode::SUCCESS);
            }
            print_inbox(&here, &events, &run, &unread, budget, peek, common.json)
        }
        work => write(&here, &runs, work),
    }
}

/// `journal` with filters: each event that matches all of them, as it was
/// written.
fn journal_filtered(here: &Here<'_>, runs: &[Peer], f: &Filter) -> Result<ExitCode, String> {
    let events = here.store.events()?;
    let lines = here.store.lines()?;
    let reached: Option<BTreeSet<String>> = match &f.for_run {
        Some(given) => {
            let run = find_run(runs, given)?;
            let predicted = here.predicted(run.item.as_deref());
            let standing = here.standing(&events, &run, &BTreeSet::new());
            let reader = reader_of(&run, &predicted, &standing);
            // Its own events, and those that reach it.
            let mut ids: BTreeSet<String> = address::addressed(&events, &reader)
                .into_iter()
                .map(|(e, _)| e.id.clone())
                .collect();
            ids.extend(
                events
                    .iter()
                    .filter(|e| address::sender(e) == run.run)
                    .map(|e| e.id.clone()),
            );
            Some(ids)
        }
        None => None,
    };
    let paired = lines.len() == events.len();
    for (i, e) in events.iter().enumerate() {
        let keep = reached.as_ref().is_none_or(|r| r.contains(&e.id))
            && f.since.is_none_or(|s| number(&e.id) > s)
            && f.on.as_ref().is_none_or(|w| {
                let of = address::resources_of(&e.kind);
                of.contains(w) || of.contains(&resource_of(w))
            })
            && f.kind.as_ref().is_none_or(|k| kind_word(&e.kind) == *k)
            && f.tag
                .as_ref()
                .is_none_or(|t| matches!(&e.kind, Kind::Note { tags, .. } if tags.contains(t)));
        if keep {
            if paired {
                println!("{}", lines[i]);
            } else {
                println!("{}", serde_json::to_string(e).map_err(|e| e.to_string())?);
            }
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// An event's kind, as the journal names it.
fn kind_word(kind: &Kind) -> String {
    serde_json::to_value(kind)
        .ok()
        .and_then(|v| v["kind"].as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// The resources `on` names: a path's through the project's `resources`
/// command (as a claim maps it), a resource id as it is.
/// `given` are resource ids given with `--resource`, whatever their shape
/// (a project's ids need no `:`).
fn resources_for(
    here: &Here<'_>,
    on: &[String],
    given: &[String],
) -> Result<(Vec<String>, Vec<String>), String> {
    let (ids, paths): (Vec<&String>, Vec<&String>) = on.iter().partition(|w| w.contains(':'));
    let paths: Vec<String> = paths
        .into_iter()
        .map(|p| p.trim_start_matches("./").to_owned())
        .collect();
    let mut resources: BTreeSet<String> = ids.into_iter().cloned().collect();
    resources.extend(given.iter().cloned());
    if !paths.is_empty() {
        for w in crate::live::wanted_for(here.root, here.commands, &paths)? {
            resources.insert(w.resource);
        }
    }
    Ok((resources.into_iter().collect(), paths))
}

/// `say`, `reply`, `choice`, `agree` and `post`: the event journaled,
/// then who it reaches and why, and the run's unread count.
fn write(here: &Here<'_>, runs: &[Peer], work: Work) -> Result<ExitCode, String> {
    let events = here.store.events()?;
    let common = match &work {
        Work::Say { common, .. }
        | Work::Reply { common, .. }
        | Work::WaitFor { common, .. }
        | Work::Choice { common, .. }
        | Work::Agree { common, .. }
        | Work::Post { common, .. } => common.clone(),
        Work::Journal(_) | Work::Inbox { .. } | Work::Woke { .. } => {
            unreachable!("not a message")
        }
    };
    let me = here.run_as(&events, runs, common.as_run.as_deref(), false)?;
    if me.run == MAIN && !matches!(work, Work::Post { .. }) {
        return Err(
            "this worktree has no run: `say`, `reply`, `wait-for`, `choice` and `agree` speak for a run \
             (`shuyi-crew journal start <item>` first); the conductor only posts"
                .to_owned(),
        );
    }
    let kind = message(here, &events, runs, &me, work)?;
    let event = {
        let lock = here.store.lock()?;
        lock.append(kind, &here.writer)?
    };
    told(here, runs, &me, &event, common.json)
}

/// The event `work` journals for the run `me`.
fn message(
    here: &Here<'_>,
    events: &[Event],
    runs: &[Peer],
    me: &Peer,
    work: Work,
) -> Result<Kind, String> {
    Ok(match work {
        Work::Say { on, ids, why, .. } => {
            let (resources, paths) = resources_for(here, &on, &ids)?;
            Kind::Intent {
                run: me.run.clone(),
                resources,
                paths,
                why,
            }
        }
        Work::Reply {
            to,
            answer,
            on,
            why,
            ..
        } => {
            let resources = reply_on(events, &to, &on)?;
            Kind::Reply {
                to,
                run: me.run.clone(),
                answer,
                resources,
                why,
                with: None,
                with_item: None,
            }
        }
        Work::WaitFor {
            on,
            reply,
            reason,
            why,
            ..
        } => waits_kind(here, events, me, on, reply, reason, why)?,
        Work::Choice {
            on,
            ids,
            what,
            thread,
            ..
        } => Kind::Choice {
            run: me.run.clone(),
            resources: resources_for(here, &on, &ids)?.0,
            what,
            thread,
            owner: None,
            from: None,
        },
        Work::Agree {
            thread,
            owner,
            shape,
            ..
        } => {
            if !events.iter().any(|e| e.id == thread) {
                return Err(format!("the journal has no {thread} to agree on"));
            }
            Kind::Agree {
                thread,
                owner: find_run(runs, &owner)?.run,
                shape,
                run: me.run.clone(),
            }
        }
        Work::Post {
            on,
            ids,
            re,
            tags,
            to,
            text,
            ..
        } => {
            let to = to
                .iter()
                .map(|t| find_run(runs, t).map(|r| r.run))
                .collect::<Result<Vec<_>, _>>()?;
            Kind::Note {
                run: me.run.clone(),
                resources: resources_for(here, &on, &ids)?.0,
                re,
                tags,
                to,
                text,
            }
        }
        Work::Journal(_) | Work::Inbox { .. } | Work::Woke { .. } => {
            unreachable!("not a message")
        }
    })
}

/// The `waits` event of `me` on `on`: the event a reply answers, whose run's
/// item it is, else an item or a pull request.
fn waits_kind(
    here: &Here<'_>,
    events: &[Event],
    me: &Peer,
    on: String,
    reply: bool,
    reason: String,
    why: String,
) -> Result<Kind, String> {
    let (item, to) = if reply {
        let target = events
            .iter()
            .find(|e| e.id == on)
            .ok_or_else(|| format!("the journal has no {on} to answer"))?;
        let run = address::sender(target);
        let item = item_of(events, run)
            .ok_or_else(|| format!("{on}'s run `{run}` has no item to wait for"))?;
        (item.clone(), Some(on))
    } else {
        (waited_item(here, events, &on)?, None)
    };
    if me.item.as_ref() == Some(&item) {
        return Err(format!("{item} is this run's own item"));
    }
    if landed::is_in(&here.store, events, &item) {
        return Err(format!(
            "{item} is on main already: {}",
            landed::next_step(&reason, &here.main())
        ));
    }
    Ok(Kind::Waits {
        run: me.run.clone(),
        on: item,
        why,
        reason,
        to,
    })
}

/// The item `wait-for`'s `on` names: a pull request `#<n>`'s, or itself,
/// when a run or the project knows it.
fn waited_item(here: &Here<'_>, events: &[Event], on: &str) -> Result<String, String> {
    let known: BTreeSet<String> = here
        .graph()
        .iter()
        .flat_map(|g| &g.items)
        .map(|i| i.id.clone())
        .chain(events.iter().filter_map(start_item).cloned())
        .collect();
    if on
        .strip_prefix('#')
        .is_some_and(|n| n.parse::<u64>().is_ok())
    {
        return landed::item_of_pr(here.root, events, &known, on);
    }
    if !known.contains(on) && here.commands.graph.is_some() {
        return Err(format!(
            "`{on}` is no open item: `wait-for` takes an item's id, or its pull request `#<n>`"
        ));
    }
    Ok(on.to_owned())
}

/// What a reply to `to` is about: its resources named by `on`, all of
/// them when `on` is empty. A word naming one of them is that one (a
/// project's id needs no `:`); any other word is a path.
fn reply_on(events: &[Event], to: &str, on: &[String]) -> Result<Vec<String>, String> {
    let target = events
        .iter()
        .find(|e| e.id == to)
        .ok_or_else(|| format!("the journal has no {to} to answer"))?;
    let theirs = address::resources_of(&target.kind);
    if on.is_empty() {
        return Ok(theirs);
    }
    let on: Vec<String> = on
        .iter()
        .map(|r| {
            if theirs.contains(r) {
                r.clone()
            } else {
                resource_of(r)
            }
        })
        .collect();
    if let Some(r) = on.iter().find(|r| !theirs.contains(r)) {
        return Err(format!(
            "{to} isn't about `{r}`: `--on` names a part of its resources ({})",
            theirs.join(", ")
        ));
    }
    Ok(on)
}

/// What a message's writer is told: its id, each run it reaches and why,
/// and its own unread count.
fn told(
    here: &Here<'_>,
    runs: &[Peer],
    me: &Peer,
    event: &Event,
    json_out: bool,
) -> Result<ExitCode, String> {
    let events = here.store.events()?;
    let before: Vec<Event> = events
        .iter()
        .filter(|e| number(&e.id) < number(&event.id))
        .cloned()
        .collect();
    let mut to = Vec::new();
    let mut readers: Vec<Peer> = runs.iter().filter(|r| r.run != me.run).cloned().collect();
    if me.run != MAIN {
        readers.push(main_run());
    }
    for r in &readers {
        let predicted = here.predicted(r.item.as_deref());
        if let Some(why) = address::reaches(&before, event, &reader_of(r, &predicted, &NONE_STAND))
        {
            to.push((r.run.clone(), r.item.clone(), why));
        }
    }
    let inbox = here.piggyback(me)?;
    if json_out {
        let to: Vec<Value> = to
            .iter()
            .map(|(run, item, why)| json!({ "run": run, "item": item, "why": why }))
            .collect();
        println!("{}", json!({ "id": event.id, "to": to, "inbox": inbox }));
    } else {
        println!("{}", event.id);
        if to.is_empty() {
            println!("reaches no live run");
        }
        for (run, item, why) in &to {
            match item {
                Some(i) => println!("to {i} (`{run}`): {why}"),
                None => println!("to `{run}`: {why}"),
            }
        }
        println!("{}", inbox_line(&inbox));
    }
    Ok(ExitCode::SUCCESS)
}

/// The piggyback as a line.
fn inbox_line(inbox: &Value) -> String {
    match inbox["oldest"].as_str() {
        Some(oldest) => format!(
            "inbox: {} unread from {oldest}: shuyi-crew inbox",
            inbox["unread"]
        ),
        None => "inbox: nothing unread".to_owned(),
    }
}

/// What the inbox says of a `kind` with no line of its own, by `who`: a
/// `share` names what it shares, a `fix` its check, owner and state (ticket
/// 0168).
fn other_line(events: &[Event], kind: &Kind, who: &str) -> String {
    if let Kind::Fix {
        check,
        owner,
        state,
        ..
    } = kind
    {
        let owner = label(events, owner);
        return match state.as_str() {
            "claimed" => format!("fix claimed by {owner}: {check}"),
            "released" => format!("fix released by {owner}, landed: {check}"),
            _ => format!("fix given up by {owner}, nobody has it: {check}"),
        };
    }
    if let Kind::Waits {
        on, why, reason, ..
    } = kind
    {
        return format!("waits: {who} waits for {on} to land ({reason}): {why}");
    }
    let on = address::resources_of(kind);
    if matches!(kind, Kind::Refused { .. }) {
        let on = on.join(", ");
        return format!("refused: {who}'s claim of what this run holds on {on}");
    }
    if on.is_empty() {
        format!("{} by {who}", kind_word(kind))
    } else {
        format!("{} by {who} on {}", kind_word(kind), on.join(", "))
    }
}

/// What a `landed` event says to `reader`: what landed, why it hears, and
/// what it does next.
fn landed_line(kind: &Kind, reader: &str, main: &str) -> String {
    let Kind::Landed {
        item,
        pr,
        commit,
        title,
        to,
        ..
    } = kind
    else {
        return String::new();
    };
    let as_what: Vec<String> = [
        pr.clone(),
        commit.as_ref().map(|c| c.get(..12).unwrap_or(c).to_owned()),
    ]
    .into_iter()
    .flatten()
    .collect();
    let title = title.as_ref().map_or_else(String::new, |t| format!(" {t}"));
    let how = if as_what.is_empty() {
        String::new()
    } else {
        format!(" ({})", as_what.join(", "))
    };
    let why = to
        .iter()
        .find(|r| r.run == reader)
        .map_or_else(String::new, |r| {
            let next = landed::next_step(&r.reason, main);
            format!(": {}; {next}", r.why)
        });
    format!("landed {item}{title}{how}{why}")
}

/// One inbox line of `e` for the run `reader`, in thread `root`: its ref
/// first.
fn line(here: &Here<'_>, events: &[Event], e: &Event, root: &str, reader: &str) -> String {
    let by = |b: &Option<String>| label(events, b.as_deref().unwrap_or(MAIN));
    let on = |r: &[String]| {
        if r.is_empty() {
            String::new()
        } else {
            format!(" on {}", r.join(", "))
        }
    };
    let head = format!("{} [{root}]", e.id);
    match &e.kind {
        Kind::Intent { resources, why, .. } => {
            format!("{head} intent by {}{}: {why}", by(&e.branch), on(resources))
        }
        Kind::Reply {
            answer,
            resources,
            why,
            with: Some(with),
            with_item,
            run,
            ..
        } => format!(
            "{head} {answer} of {} and {}{} (synthesized: {why})",
            label(events, run),
            with_item
                .as_ref()
                .map_or_else(|| label(events, with), |i| format!("{i} (`{with}`)")),
            on(resources)
        ),
        Kind::Reply {
            to,
            answer,
            resources,
            why,
            ..
        } => format!(
            "{head} {answer} by {} to {to}{}: {why}",
            by(&e.branch),
            on(resources)
        ),
        Kind::Choice {
            resources, what, ..
        } => format!(
            "{head} choice by {}{}: {what}",
            by(&e.branch),
            on(resources)
        ),
        Kind::Agree { owner, shape, .. } => format!(
            "{head} agree by {}: {} builds the shared piece: {shape}",
            by(&e.branch),
            label(events, owner)
        ),
        Kind::Note {
            resources,
            tags,
            text,
            ..
        } => {
            let tags = tags.iter().fold(String::new(), |mut out, t| {
                let _ = write!(out, " #{t}");
                out
            });
            format!(
                "{head} note by {}{}{tags}: {text}",
                by(&e.branch),
                on(resources)
            )
        }
        Kind::Claim { resources } => {
            let branch = e.branch.as_deref().unwrap_or_default();
            let what = match item_of(events, branch) {
                Some(i) => match here.title(i) {
                    Some(t) => format!("{i} {t}"),
                    None => i.clone(),
                },
                None => "no item".to_owned(),
            };
            format!(
                "{head} claim by `{branch}` ({what}): its first claim{}",
                on(resources)
            )
        }
        Kind::Conflict { a, b, paths, .. } => format!(
            "{head} conflict of {} and {} on {}",
            label(events, a),
            label(events, b),
            paths.join(", ")
        ),
        Kind::Cleared { a, b, .. } => format!(
            "{head} cleared: {} and {} merge cleanly again",
            label(events, a),
            label(events, b)
        ),
        Kind::Landed { .. } => format!("{head} {}", landed_line(&e.kind, reader, &here.main())),
        other => format!("{head} {}", other_line(events, other, &by(&e.branch))),
    }
}

/// `inbox`: `unread` by thread, oldest first, within `budget` bytes; what
/// it printed is marked read unless `peek`.
fn print_inbox(
    here: &Here<'_>,
    events: &[Event],
    run: &Peer,
    unread: &[(&Event, String)],
    budget: usize,
    peek: bool,
    json_out: bool,
) -> Result<ExitCode, String> {
    let threads = address::Threads::of(events);
    let mut sorted: Vec<(u64, u64, &Event)> = unread
        .iter()
        .map(|(e, _)| (number(threads.root_of(&e.id)), number(&e.id), *e))
        .collect();
    sorted.sort_by_key(|(root, n, _)| (*root, *n));
    let mut printed = Vec::new();
    let mut cut = Vec::new();
    let mut used = 0;
    for (root, n, e) in sorted {
        let text = line(here, events, e, &format!("E{root}"), &run.run);
        if cut.is_empty() && used + text.len() < budget {
            used += text.len() + 1;
            printed.push((n, e, text));
        } else {
            cut.push(n);
        }
    }
    let ids: Vec<u64> = printed.iter().map(|(n, _, _)| *n).collect();
    let oldest_cut = cut.iter().min().map(|n| format!("E{n}"));
    let closing = match &oldest_cut {
        Some(o) => format!("{} more unread from {o}: shuyi-crew inbox", cut.len()),
        None if printed.is_empty() => "nothing unread".to_owned(),
        None => "nothing more unread".to_owned(),
    };
    if json_out {
        let lines: Vec<Value> = printed
            .iter()
            .map(|(_, e, text)| json!({ "id": e.id, "kind": kind_word(&e.kind), "line": text }))
            .collect();
        // The count once what this prints is marked.
        let left: Vec<(&Event, String)> = here
            .unread(events, run)
            .into_iter()
            .filter(|(e, _)| peek || !ids.contains(&number(&e.id)))
            .collect();
        let inbox = json!({
            "unread": left.len(),
            "oldest": left.first().map(|(e, _)| e.id.clone()),
        });
        println!(
            "{}",
            json!({ "run": run.run, "lines": lines, "cut": cut.len(), "oldest_cut": oldest_cut, "inbox": inbox })
        );
    } else {
        for (_, _, text) in &printed {
            println!("{text}");
        }
        println!("{closing}");
    }
    // Marked only once printed: a stop before this leaves them unread.
    std::io::Write::flush(&mut std::io::stdout()).map_err(|e| e.to_string())?;
    if !peek {
        here.mark(&run.run, &ids)?;
    }
    Ok(ExitCode::SUCCESS)
}

/// `inbox --pr-lines`: one `Overlap:` line per overlap thread `run` takes
/// part in, typed or synthesized, naming the other item and the
/// resources; one line for one text.
fn overlap_lines(events: &[Event], run: &str) -> Vec<String> {
    let threads = address::Threads::of(events);
    let mut by_thread: BTreeMap<(u64, String), BTreeSet<String>> = BTreeMap::new();
    for e in events {
        let Kind::Reply {
            to,
            run: from,
            answer,
            resources,
            with,
            with_item,
            ..
        } = &e.kind
        else {
            continue;
        };
        if answer != "overlap" {
            continue;
        }
        let root = threads.root_of(&e.id);
        // A typed overlap's other side is the run it answers.
        let other = match (with, threads.author(to)) {
            (Some(with), _) if from == run => with_item
                .as_ref()
                .map_or_else(|| label(events, with), Clone::clone),
            (Some(with), _) if with == run => label(events, from),
            (None, Some(a)) if from == run => label(events, a),
            (None, Some(a)) if a == run => label(events, from),
            _ => continue,
        };
        let key = if with.is_some() {
            number(&e.id)
        } else {
            number(root)
        };
        // Each peer of a thread keeps its own resources.
        by_thread
            .entry((key, other))
            .or_default()
            .extend(resources.iter().cloned());
    }
    let mut seen = BTreeSet::new();
    by_thread
        .into_iter()
        .map(|((_, other), resources)| {
            let other = other
                .split(" (`")
                .next()
                .unwrap_or(&other)
                .trim_matches('`')
                .to_owned();
            format!(
                "Overlap: {other} on {}",
                resources.into_iter().collect::<Vec<_>>().join(", ")
            )
        })
        .filter(|l| seen.insert(l.clone()))
        .collect()
}

/// The commit guard (ticket 3730), for `claim --staged`: the refusal of a
/// commit that writes `wanted`, when a concern addressed to this branch's
/// run on one of them has no `ack` or `agree` from it.
pub fn concern_refusal(
    root: &Path,
    commands: &Commands,
    wanted: &[Wanted],
) -> Result<Option<String>, String> {
    let here = Here::open(root, commands)?;
    let events = here.store.events()?;
    let runs = here.runs(&events)?;
    let me = here.here(&events, &runs)?;
    if me.run == MAIN {
        return Ok(None);
    }
    let writes: Vec<String> = wanted.iter().map(|w| w.resource.clone()).collect();
    let predicted = here.predicted(me.item.as_deref());
    let held = address::holding(&events, &reader_of(&me, &predicted, &NONE_STAND), &writes);
    let Some(first) = held.first() else {
        return Ok(None);
    };
    let lines: Vec<String> = held
        .iter()
        .map(|h| {
            format!(
                "  {} by {} on {}",
                h.concern,
                label(&events, &h.from),
                h.resources.join(", ")
            )
        })
        .collect();
    let thread = address::Threads::of(&events)
        .root_of(&first.concern)
        .to_owned();
    Ok(Some(crate::refusal::text(&format!(
        "a concern on what this commit writes has no answer from this run (thread {thread}):\n\
         {}\nRead it with `shuyi-crew inbox`, then answer it before you commit again: \
         `shuyi-crew reply {} --kind ack --why <text>` (or agree on its thread).",
        lines.join("\n"),
        first.concern
    ))))
}

/// A synthesized overlap to write: the other run, its item, the resource
/// and the event it answers.
struct Pair {
    other: String,
    other_item: Option<String>,
    resource: String,
    to: String,
}

/// After a claim (ticket 3730): for each resource it took that another
/// live run holds too, or was refused on, outside at least one of the
/// two runs' predicted footprints, a synthesized `overlap`, once a pair
/// and resource. Only a run with an item has a footprint to miss; a
/// holder in another clone with no item is counted outside its own.
/// Returns notes; it never fails the claim.
pub fn synthesize(
    root: &Path,
    commands: &Commands,
    taken: &[String],
    refused: &[Held],
) -> Vec<String> {
    match synthesize_or(root, commands, taken, refused) {
        Ok(()) => Vec::new(),
        Err(e) => vec![format!("no overlap was recorded: {e}")],
    }
}

fn synthesize_or(
    root: &Path,
    commands: &Commands,
    taken: &[String],
    refused: &[Held],
) -> Result<(), String> {
    if taken.is_empty() && refused.is_empty() {
        return Ok(());
    }
    let here = Here::open(root, commands)?;
    let events = here.store.events()?;
    let runs = here.runs(&events)?;
    let me = here.here(&events, &runs)?;
    if me.item.is_none() {
        return Ok(());
    }
    let pairs = pairs_of(&here, &events, &runs, &me, taken, refused)?;
    let mine = here.predicted(me.item.as_deref());
    let mut due = Vec::new();
    for p in pairs {
        if p.to.is_empty() || address::overlap_written(&events, &me.run, &p.other, &p.resource) {
            continue;
        }
        let theirs = here.predicted(p.other_item.as_deref());
        let outside: Vec<String> = [
            (!mine.covers(&p.resource)).then(|| me.item.clone().unwrap_or_default()),
            (!theirs.covers(&p.resource))
                .then(|| p.other_item.clone().unwrap_or_else(|| p.other.clone())),
        ]
        .into_iter()
        .flatten()
        .collect();
        if outside.is_empty() {
            continue;
        }
        due.push((p, outside.join(" and ")));
    }
    if due.is_empty() {
        return Ok(());
    }
    let lock = here.store.lock()?;
    let now = lock.events()?;
    for (p, outside) in due {
        if address::overlap_written(&now, &me.run, &p.other, &p.resource) {
            continue;
        }
        lock.append(
            Kind::Reply {
                to: p.to,
                run: me.run.clone(),
                answer: "overlap".to_owned(),
                resources: vec![p.resource.clone()],
                why: format!(
                    "both runs write `{}`, outside the predicted footprint of {outside}: a \
                     pair the planner let run together",
                    p.resource
                ),
                with: Some(p.other),
                with_item: p.other_item,
            },
            &here.writer,
        )?;
    }
    Ok(())
}

/// The pairs a claim makes: each resource of `taken` another run holds
/// too, and each of `refused`, with the event a synthesized overlap
/// answers.
fn pairs_of(
    here: &Here<'_>,
    events: &[Event],
    runs: &[Peer],
    me: &Peer,
    taken: &[String],
    refused: &[Held],
) -> Result<Vec<Pair>, String> {
    let last = events.last().map_or_else(String::new, |e| e.id.clone());
    let mut pairs = Vec::new();
    let claims = here.store.lock()?.claims()?;
    for r in taken {
        for c in claims
            .claims
            .iter()
            .filter(|c| c.resource == *r && c.branch != me.run && c.pending.is_none())
        {
            pairs.push(Pair {
                other: c.branch.clone(),
                other_item: runs
                    .iter()
                    .find(|x| x.run == c.branch)
                    .and_then(|x| x.item.clone()),
                resource: r.clone(),
                to: if c.event.is_empty() {
                    last.clone()
                } else {
                    c.event.clone()
                },
            });
        }
    }
    for h in refused {
        let other = h
            .branch
            .clone()
            .or_else(|| h.on_origin.as_ref().map(|r| r.name.clone()))
            .unwrap_or_default();
        let to = events
            .iter()
            .rev()
            .find(|e| {
                e.branch.as_deref() == Some(me.run.as_str())
                    && matches!(&e.kind, Kind::Refused { holder_branch, .. } if *holder_branch == other)
            })
            .map_or_else(|| last.clone(), |e| e.id.clone());
        pairs.push(Pair {
            other,
            other_item: h.holder_item.clone(),
            resource: h.resource.clone(),
            to,
        });
    }
    Ok(pairs)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(words: &[&str]) -> Result<Work, String> {
        parse(words).unwrap_or_else(|| panic!("not a work command: {words:?}"))
    }

    #[test]
    fn each_command_parses_its_flags_and_refuses_bad_ones() {
        assert_eq!(
            parsed(&["say", "a.rs", "registry:x", "--why", "w", "--as", "t1"]),
            Ok(Work::Say {
                on: vec!["a.rs".to_owned(), "registry:x".to_owned()],
                ids: vec![],
                why: "w".to_owned(),
                common: Common {
                    as_run: Some("t1".to_owned()),
                    json: false
                },
            })
        );
        assert!(parsed(&["say", "--why", "w"]).is_err());
        assert!(parsed(&["reply", "E3", "--kind", "maybe", "--why", "w"]).is_err());
        assert!(parsed(&["reply", "E03", "--kind", "ack", "--why", "w"]).is_err());
        let Ok(Work::Reply { answer, .. }) =
            parsed(&["reply", "E3", "--kind", "tell-me", "--why", "w"])
        else {
            panic!("not a reply");
        };
        assert_eq!(answer, "tell_me");
        assert!(parsed(&["post", "one", "two"]).is_err());
        assert!(parsed(&["inbox", "--pointer"]).is_err());
        assert!(parse(&["journal", "start", "0001"]).is_none());
        assert!(parse(&["journal"]).is_none());
        assert_eq!(
            parsed(&["journal", "--on", "a.rs", "--since", "E2"]),
            Ok(Work::Journal(Filter {
                on: Some("a.rs".to_owned()),
                since: Some(2),
                ..Filter::default()
            }))
        );
    }

    // CodeRabbit on PR #137: two peers' overlaps in one thread keep their
    // own resources.
    #[test]
    fn each_peer_of_an_overlap_thread_has_its_line() {
        let ev = |n: u64, branch: &str, kind: Kind| Event {
            v: 1,
            id: format!("E{n}"),
            at: n,
            branch: Some(branch.to_owned()),
            head: None,
            kind,
        };
        let reply = |run: &str, r: &str| Kind::Reply {
            to: "E1".to_owned(),
            run: run.to_owned(),
            answer: "overlap".to_owned(),
            resources: vec![r.to_owned()],
            why: "w".to_owned(),
            with: None,
            with_item: None,
        };
        let events = vec![
            ev(
                1,
                "a",
                Kind::Intent {
                    run: "a".to_owned(),
                    resources: vec!["x".to_owned(), "y".to_owned()],
                    paths: vec![],
                    why: "w".to_owned(),
                },
            ),
            ev(2, "b", reply("b", "x")),
            ev(3, "c", reply("c", "y")),
        ];
        assert_eq!(
            overlap_lines(&events, "a"),
            ["Overlap: b on x", "Overlap: c on y"]
        );
        assert_eq!(overlap_lines(&events, "b"), ["Overlap: a on x"]);
    }

    #[test]
    fn a_text_of_2048_bytes_is_kept_and_a_longer_one_refused_naming_the_limit() {
        let post = |n: usize| Work::Post {
            on: vec![],
            ids: vec![],
            re: None,
            tags: vec![],
            to: vec![],
            text: "x".repeat(n),
            common: Common::default(),
        };
        assert_eq!(post(WHY_BYTES).no_credential(), Ok(()));
        let e = post(WHY_BYTES + 1)
            .no_credential()
            .err()
            .unwrap_or_default();
        assert!(e.contains("at most 2048 bytes"), "{e}");
    }
}
