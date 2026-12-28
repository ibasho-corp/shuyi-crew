//! `shuyi-crew announce` (ticket 0066): which of the harness's sessions a
//! session tells what it starts on, the `[shuyi-intent]` message it sends
//! them, and the `Coordinated:` lines its pull request records. The
//! harness sends the messages: a program can't.
//!
//! The rule is Shuyi Engine's (its tickets 3729, 3754 and 3767), which
//! this repository's 0065 copied, split here at `AGENTS.md` rule 4. What
//! any project shares is decided here: the session list, the worktrees a
//! session's folder is in and the branch each is on, the asking session
//! itself, and the journal's open starts. Which item a session works, and
//! whether that item is done, is the project's own answer to its
//! `commands.sessions` ([`SessionsV1`] on its standard input,
//! [`SessionItemsV1`] its answer): no ticket file, branch convention or
//! pull request is read here.
//!
//! A session is told when its project says its item is open, or when its
//! branch (or its session handle) has an open `start` in its repository's
//! journal and the project doesn't say the item is done. It is left out,
//! with why, when it is in another repository ([`Reason::AnotherRepository`]),
//! works no item ([`Reason::NoItem`]), works a done one ([`Reason::Done`]),
//! is a run that only waits ([`Reason::Waiting`], ticket 0205: a message
//! would wake its ended worker to say nothing), or is the session asking
//! ([`Reason::Itself`]). One it can't place is
//! unknown, never told.
//!
//! A run of a course (ticket 0124), a worker whose harness can't list its
//! siblings or name its own session, finds its peers in the journal: its
//! own open start ([`own_start`]) gives its address, and every other open
//! start of the course is a session to judge at its handle
//! ([`journal_peers`]). The course's conductor is never its `me` nor told
//! ([`pick_me`], [`merge`], [`Reason::Conductor`]), and a run it can't
//! reach is named, never recorded as `no peers` ([`coordinated`]).
//!
//! Free text from the harness and the projects (a title, a folder, a
//! why, the words of a refused send) is data: the text this module prints
//! escapes it ([`escaped`]), and a line of its own (a message, a
//! `Coordinated:` line) never carries it raw.
//!
//! Everything here is pure: [`queries`] says what to ask each project,
//! [`eligible`] judges with the answers, [`report`] and [`render`] write
//! the result. `shuyi-crew announce` does the reading around them.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use crate::answers::Footprint;

/// The git config key that lists the other repositories whose sessions are
/// told, one value a repository's root. Off by default: another
/// repository's sessions are told only when the user names it.
pub const CONFIG_KEY: &str = "shuyi-crew.peers.repository";

/// `announce --json`'s schema.
pub const SCHEMA: &str = "shuyi-crew/announce/v1";

/// The schema of what `commands.sessions` reads on its standard input.
pub const SESSIONS_SCHEMA: &str = "shuyi-crew/sessions/v1";

/// The last line of every `[shuyi-intent]` message: how to answer it.
pub const ANSWER: &str = "answer: me too <files, what> | tell me <what> | concern <what>";

/// The announce step a project's `work-ticket` follows, printed by
/// `shuyi-crew announce --step`: the prose is the binary's, versioned with
/// the release a project pins.
pub const STEP: &str = include_str!("announce_step.md");

/// One session, as the harness lists it: the desktop app's `list_sessions`
/// shape. Any field may be missing; others are ignored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Session {
    /// The address to message it at (`local_…` in the desktop app).
    #[serde(default, alias = "sessionId")]
    pub id: Option<String>,
    /// A short handle, when the harness gives one.
    #[serde(default)]
    pub name: Option<String>,
    /// The folder it works in.
    #[serde(default)]
    pub cwd: Option<String>,
    /// The branch the harness names for it: its first, after a rename.
    #[serde(default)]
    pub branch: Option<String>,
    /// Its title.
    #[serde(default)]
    pub title: Option<String>,
    /// Its pull request, as the harness knows it (`prNumber`).
    #[serde(default, alias = "prNumber")]
    pub pr: Option<u32>,
}

impl Session {
    /// What a reader calls it: its title, else its name, else its id.
    fn label(&self) -> String {
        first_of(&[&self.title, &self.name, &self.id])
    }

    /// Where a message to it goes: its id, else its name.
    fn address(&self) -> String {
        first_of(&[&self.id, &self.name])
    }

    /// Whether `me` names it: its id, its name or its title.
    fn is(&self, me: &str) -> bool {
        [&self.id, &self.name, &self.title]
            .into_iter()
            .flatten()
            .any(|s| s == me)
    }
}

/// The first of `fields` that is given and not empty, or `""`.
fn first_of(fields: &[&Option<String>]) -> String {
    fields
        .iter()
        .filter_map(|f| f.as_deref())
        .find(|s| !s.is_empty())
        .unwrap_or_default()
        .to_owned()
}

/// A repository whose sessions may be told: the one asking, or one listed
/// in [`CONFIG_KEY`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Repository {
    /// How the report names it: `<owner>/<repo>`, or its root.
    pub name: String,
    /// Its worktrees' roots, the main one first.
    pub worktrees: Vec<String>,
    /// The branch each worktree is on, by its root as [`normalize`] gives
    /// it; a detached worktree has none.
    pub branches: BTreeMap<String, String>,
    /// Listed in [`CONFIG_KEY`], not the repository asking.
    pub listed: bool,
    /// The open starts of its journal.
    pub started: Vec<Started>,
}

/// An open `start` of a journal: an item a run works now.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Started {
    /// The item.
    pub item: String,
    /// The branch it was started on.
    pub branch: Option<String>,
    /// The worker's session handle now: its last `session` event's, else
    /// the start's own, when the conductor gave one.
    pub session: Option<String>,
    /// The worktree it was started in.
    pub worktree: Option<String>,
    /// What it only waits for, its session ended (ticket 0205); `None`
    /// for a run at work, or one that ended with work left.
    pub waits: Option<Wait>,
}

/// What a run that only waits is waiting for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Wait {
    /// Its pull request's merge.
    Merge,
    /// The land lock, which another landing holds.
    Lock,
    /// The end of its pause (ticket 0130).
    Paused,
}

impl Wait {
    fn text(self) -> &'static str {
        match self {
            Self::Merge => "its pull request's merge",
            Self::Lock => "the land lock",
            Self::Paused => "its pause to end",
        }
    }
}

impl Started {
    /// The run left out as [`Reason::Waiting`], `None` when it doesn't
    /// only wait. `address` and `name` are its session's.
    fn left_waiting(
        &self,
        address: String,
        name: String,
        repository: Option<String>,
    ) -> Option<Left> {
        let waits_for = self.waits?;
        let on = match &self.branch {
            Some(branch) => format!(" on {branch}"),
            None => String::new(),
        };
        Some(Left {
            reason: Reason::Waiting,
            line: Line {
                address,
                name,
                repository,
                item: Some(self.item.clone()),
                why: format!(
                    "{}{on} only waits for {}: a message would wake its ended session",
                    self.item,
                    waits_for.text()
                ),
            },
            waiting: Some(Waiting {
                branch: self.branch.clone(),
                waits_for,
                shared: None,
            }),
        })
    }

    /// Whether it is the start of the session at `address`, or the one on
    /// its `branch`.
    fn is_of(&self, address: &str, branch: Option<&str>) -> bool {
        self.session.as_deref() == Some(address)
            || (branch.is_some() && self.branch.as_deref() == branch)
    }

    /// How a reader calls the run: `<item> on <branch>`.
    fn label(&self) -> String {
        match &self.branch {
            Some(branch) => format!("{} on {branch}", self.item),
            None => self.item.clone(),
        }
    }
}

/// The open start of the run asking (ticket 0124): the one started in its
/// worktree `root`, else the one on its `branch`.
pub fn own_start<'a>(started: &'a [Started], root: &str, branch: &str) -> Option<&'a Started> {
    let root = normalize(root);
    started
        .iter()
        .find(|s| s.worktree.as_deref().is_some_and(|w| normalize(w) == root))
        .or_else(|| {
            started
                .iter()
                .find(|s| s.branch.as_deref() == Some(branch) && !branch.is_empty())
        })
}

/// The runs the run `own` tells, from its journal's open starts (ticket
/// 0124): every other open start, of the course's `course` items when
/// one runs and holds `own`'s item, else of the clone. Each with a handle
/// is a session to judge, at its handle, in its worktree, on its branch;
/// one without a handle the run can name is unreachable, with why, or
/// left out when it only waits (ticket 0205): nobody has to reach it.
pub fn journal_peers(
    started: &[Started],
    own: &Started,
    course: Option<&[String]>,
) -> (Vec<Session>, Vec<Line>, Vec<Left>) {
    let course = course.filter(|items| items.contains(&own.item));
    let mut sessions = Vec::new();
    let mut unreachable = Vec::new();
    let mut waiting = Vec::new();
    for start in started {
        if start == own || start.item == own.item {
            continue;
        }
        if course.is_some_and(|items| !items.contains(&start.item)) {
            continue;
        }
        let why = match start.session.as_deref() {
            Some(handle) if plain_address(handle) => {
                sessions.push(Session {
                    id: Some(handle.to_owned()),
                    name: Some(start.label()),
                    cwd: start.worktree.clone(),
                    branch: start.branch.clone(),
                    title: None,
                    pr: None,
                });
                continue;
            }
            Some(_) => "its session handle in the journal can't be named in a message",
            None => "its start in the journal has no session handle",
        };
        if let Some(left) = start.left_waiting(String::new(), start.label(), None) {
            waiting.push(left);
            continue;
        }
        unreachable.push(Line {
            address: String::new(),
            name: start.label(),
            repository: None,
            item: Some(start.item.clone()),
            why: why.to_owned(),
        });
    }
    (sessions, unreachable, waiting)
}

/// The addresses of `sessions` that are the course's conductor: the ones
/// whose folder is the conductor's worktree `worktree` itself (a run's
/// worktree may sit inside it, and is not it).
pub fn conductor_of(sessions: &[Session], worktree: Option<&str>) -> BTreeSet<String> {
    let Some(worktree) = worktree.map(normalize).filter(|w| !w.is_empty()) else {
        return BTreeSet::new();
    };
    sessions
        .iter()
        .filter(|s| s.cwd.as_deref().is_some_and(|c| normalize(c) == worktree))
        .map(Session::address)
        .filter(|a| !a.is_empty())
        .collect()
}

/// The sessions to judge (ticket 0124): the journal's runs first, then
/// each listed session at an address none of them has; a session at one
/// of the `conductor`'s addresses is left out, never told of a run's
/// files.
pub fn merge(
    journal: Vec<Session>,
    listed: Vec<Session>,
    conductor: &BTreeSet<String>,
) -> (Vec<Session>, Vec<Left>) {
    let taken: BTreeSet<String> = journal.iter().map(Session::address).collect();
    // A run's listed row lends it what the journal lacks: its title and
    // its pull request.
    let journal: Vec<Session> = journal
        .into_iter()
        .map(|mut run| {
            if let Some(row) = listed.iter().find(|s| s.address() == run.address()) {
                run.title = run.title.or_else(|| row.title.clone());
                run.pr = run.pr.or(row.pr);
            }
            run
        })
        .collect();
    let mut sessions = Vec::new();
    let mut left = Vec::new();
    for session in journal
        .into_iter()
        .chain(listed.into_iter().filter(|s| !taken.contains(&s.address())))
    {
        if conductor.contains(&session.address()) {
            left.push(Left {
                reason: Reason::Conductor,
                line: Line {
                    address: session.address(),
                    name: session.label(),
                    repository: None,
                    item: None,
                    why: "the course's conductor: never told of a run's files".to_owned(),
                },
                waiting: None,
            });
        } else {
            sessions.push(session);
        }
    }
    (sessions, left)
}

/// The session asking (ticket 0124): its run's handle when its start has
/// one, whatever `--me` says; else `--me`, unless it names the course's
/// conductor, which is never a run's `me`. With a note when `--me` was
/// set aside.
pub fn pick_me(
    me: Option<&str>,
    own: Option<&str>,
    conductor: &BTreeSet<String>,
) -> (Option<String>, Option<String>) {
    match (me, own) {
        (Some(me), Some(own)) if me != own => (
            Some(own.to_owned()),
            Some(format!(
                "--me {} isn't this run's handle in the journal: {own} is the session asking",
                escaped(me)
            )),
        ),
        (_, Some(own)) => (Some(own.to_owned()), None),
        (Some(me), None) if conductor.contains(me) => (
            None,
            Some(format!(
                "--me {} is the course's conductor, never a run's address: no session is `me`",
                escaped(me)
            )),
        ),
        (me, None) => (me.map(str::to_owned), None),
    }
}

/// Moves each unknown line at one of the journal's `peers` addresses to
/// `unreachable`: a run of the clone the announce couldn't place.
pub fn settle(verdicts: &mut Verdicts, peers: &BTreeSet<String>) {
    let (runs, rest): (Vec<Line>, Vec<Line>) = std::mem::take(&mut verdicts.unknown)
        .into_iter()
        .partition(|l| peers.contains(&l.address));
    verdicts.unknown = rest;
    verdicts.unreachable.extend(runs);
    let key = |l: &Line| (l.name.clone(), l.address.clone());
    verdicts.unreachable.sort_by_key(key);
    verdicts.left_out.sort_by_key(|l| (l.reason, key(&l.line)));
}

/// What Shuyi Crew asks a project about its sessions, on the standard input
/// of its `commands.sessions`: one row a session in one of its worktrees.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(title = "shuyi-crew/sessions/v1")]
pub struct SessionsV1 {
    /// `shuyi-crew/sessions/v1`.
    pub schema: String,
    /// The sessions, each once.
    pub sessions: Vec<SessionQuery>,
}

/// One session the project is asked about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SessionQuery {
    /// Its address, which the answer's row gives back.
    pub session: String,
    /// The branch it works on: its worktree's, read from git, when no other
    /// listed session works in that worktree; else the harness's.
    pub branch: Option<String>,
    /// `branch` is its worktree's own. The harness keeps a session's first
    /// branch name after a rename, and the pull request it ties to it may
    /// be an earlier item's: with its own branch, `pr` counts only for a
    /// pull request whose head is that branch (Shuyi Engine's 3767).
    pub worktree_branch: bool,
    /// Its title, as the harness gives it: free text, data.
    pub title: Option<String>,
    /// The pull request the harness ties to it.
    pub pr: Option<u32>,
}

/// A project's answer to `commands.sessions`: which item each session
/// works, and whether it is done. A field it doesn't name is ignored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(title = "shuyi-crew/session-items/v1")]
pub struct SessionItemsV1 {
    /// A row a session asked about; one it leaves out is unknown.
    pub sessions: Vec<SessionItem>,
}

/// Which item one session works.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct SessionItem {
    /// The session's address, as it was asked.
    pub session: String,
    /// The item: needed when `state` is `open` or `done`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// Whether it is told.
    pub state: ItemState,
    /// Why, in a line: what the project read.
    pub why: String,
}

/// A session's item, as its project says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "kebab-case")]
pub enum ItemState {
    /// It works an item not done: told.
    Open,
    /// Its item is done (or its pull request merged or closed): left out.
    Done,
    /// It works no item of the project: left out.
    None,
    /// The project can't tell (a call it needs failed): never told.
    Unknown,
}

/// A project's answer, each row by its session, once checked: an `open` or
/// `done` row names an item, an item is an id, and a row is given once.
///
/// # Errors
///
/// When `value` isn't [`SessionItemsV1`] or a row breaks one of those.
pub fn read_answer(value: &serde_json::Value) -> Result<BTreeMap<String, SessionItem>, String> {
    let answer: SessionItemsV1 = crate::answers::read(value)?;
    let mut rows = BTreeMap::new();
    for (i, row) in answer.sessions.into_iter().enumerate() {
        let at = format!("at `sessions[{i}]`");
        match (&row.item, row.state) {
            (None, ItemState::Open | ItemState::Done) => {
                return Err(format!(
                    "{at}: a row whose state is open or done names its item"
                ));
            }
            (Some(item), _) if !is_id(item) => {
                return Err(format!(
                    "{at}: `{}` isn't an item: letters, digits, `.`, `_` and `-`",
                    escaped(item)
                ));
            }
            _ => {}
        }
        if rows.contains_key(&row.session) {
            return Err(format!("{at}: its session is answered twice"));
        }
        rows.insert(row.session.clone(), row);
    }
    Ok(rows)
}

/// An id, as `shuyi-crew` takes one: letters, digits, `.`, `_` and `-`.
fn is_id(id: &str) -> bool {
    !id.is_empty()
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
}

/// Why a session is left out.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema,
)]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    /// Its folder is in no worktree of this repository or a listed one.
    AnotherRepository,
    /// Its project says it works no item.
    NoItem,
    /// Its project says its item is done, or its pull request merged or
    /// closed.
    Done,
    /// Its run only waits, for the land lock or its pull request's merge
    /// (ticket 0205): a message would wake its ended session.
    Waiting,
    /// The session `--me` names.
    Itself,
    /// The course's conductor (ticket 0124): never told of a run's files.
    Conductor,
}

impl Reason {
    const ALL: [Self; 6] = [
        Self::AnotherRepository,
        Self::NoItem,
        Self::Done,
        Self::Waiting,
        Self::Itself,
        Self::Conductor,
    ];

    fn heading(self) -> &'static str {
        match self {
            Self::AnotherRepository => "another repository",
            Self::NoItem => "no item",
            Self::Done => "done",
            Self::Waiting => "only waits, not told",
            Self::Itself => "itself",
            Self::Conductor => "the course's conductor",
        }
    }
}

/// One session's line of the report. Its `name` and `why` may hold anything
/// a harness or a project wrote: data, escaped wherever text is printed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Line {
    /// Where to message it.
    pub address: String,
    /// Its title, else its name.
    pub name: String,
    /// The repository it works in, when placed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub repository: Option<String>,
    /// The item it works, when known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub item: Option<String>,
    /// Why it is told, left out or unknown.
    pub why: String,
}

/// A session to tell, and what to send it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Told {
    /// The session.
    #[serde(flatten)]
    pub line: Line,
    /// The `[shuyi-intent]` message to send it, whole.
    pub message: String,
}

/// A session left out, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Left {
    /// Why.
    pub reason: Reason,
    /// The session.
    #[serde(flatten)]
    pub line: Line,
    /// For `waiting`: the run, what it waits for and what it shares.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waiting: Option<Waiting>,
}

/// A run that only waits (ticket 0205), for the session announcing to read
/// by itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
pub struct Waiting {
    /// Its branch, to read for a shared file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub branch: Option<String>,
    /// What it waits for.
    pub waits_for: Wait,
    /// The announced files its branch changes; left out when git couldn't
    /// say (a warning tells why) or it is another repository's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub shared: Option<Vec<String>>,
}

impl Left {
    /// Says which of the announced files this waiting run's branch
    /// changes: `shared`, in its `waiting` and its `why`.
    pub fn share(&mut self, shared: Vec<String>) {
        let Some(waiting) = &mut self.waiting else {
            return;
        };
        let what = if shared.is_empty() {
            "it changes no file announced".to_owned()
        } else {
            format!(
                "it changes {}: read its branch, write against it and land second",
                shared.join(", ")
            )
        };
        let _ = write!(self.line.why, "; {what}");
        waiting.shared = Some(shared);
    }
}

/// Who to tell, who is left out, and who could not be placed; each list by
/// name, then by address.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Verdicts {
    /// The sessions to message.
    pub tell: Vec<Line>,
    /// The sessions left out, each with its reason.
    pub left_out: Vec<Left>,
    /// The sessions it could not place: never told.
    pub unknown: Vec<Line>,
    /// The journal's open runs it couldn't tell (ticket 0124): no handle,
    /// or not placed.
    pub unreachable: Vec<Line>,
}

/// What the projects answered: for each of the repositories, in their
/// order, each asked session's row by its address, or why there is none
/// (the project names no `commands.sessions`, or it failed).
pub type Answers = Vec<Result<BTreeMap<String, SessionItem>, String>>;

/// Where a session goes before its project answers.
enum Placed {
    /// The session `--me` names.
    Itself,
    /// It can't be placed, and why.
    Unknown(String),
    /// Its folder is in no known worktree, and why.
    Another(String),
    /// Its project is asked: the repository's index, and the question.
    Ask(usize, SessionQuery),
}

/// Each of `sessions` placed among `repositories`, `me` the session asking.
fn place_all(sessions: &[Session], repositories: &[Repository], me: Option<&str>) -> Vec<Placed> {
    // The sessions in each worktree: a worktree's branch is a session's own
    // only when no other listed session works in it (the main checkout's
    // branch is the last switcher's).
    let worktree = |s: &Session| {
        s.cwd
            .as_deref()
            .and_then(|cwd| worktree_of(cwd, repositories))
    };
    let mut held: BTreeMap<(usize, String), usize> = BTreeMap::new();
    for key in sessions.iter().filter_map(worktree) {
        *held.entry(key).or_default() += 1;
    }
    let mut seen = BTreeSet::new();
    sessions
        .iter()
        .map(|session| {
            let own = worktree(session).and_then(|(i, root)| {
                let branch = repositories[i].branches.get(&root)?;
                (held.get(&(i, root)) == Some(&1)).then_some(branch.as_str())
            });
            let placed = place(session, own, repositories, me);
            // A second session at one address is never told twice.
            if let Placed::Ask(_, query) = &placed
                && !seen.insert(query.session.clone())
            {
                return Placed::Unknown("another listed session has its address".to_owned());
            }
            placed
        })
        .collect()
}

/// One session's place. `own` is the branch its worktree is on, when the
/// worktree is its alone.
fn place(
    session: &Session,
    own: Option<&str>,
    repositories: &[Repository],
    me: Option<&str>,
) -> Placed {
    if me.is_some_and(|me| session.is(me)) {
        return Placed::Itself;
    }
    let address = session.address();
    if address.is_empty() {
        return Placed::Unknown("no sessionId or name to message it at".to_owned());
    }
    if !plain_address(&address) {
        return Placed::Unknown(
            "its address holds a space, a control character or a backtick, so no message or \
             `Coordinated:` line can name it"
                .to_owned(),
        );
    }
    let Some(cwd) = session.cwd.as_deref().filter(|c| !c.trim().is_empty()) else {
        return Placed::Unknown("no cwd".to_owned());
    };
    let Some((i, _)) = worktree_of(cwd, repositories) else {
        return Placed::Another(format!(
            "{cwd} is in no worktree of this repository or a listed one"
        ));
    };
    let branch = own
        .or(session.branch.as_deref())
        .filter(|b| !b.is_empty())
        .map(str::to_owned);
    Placed::Ask(
        i,
        SessionQuery {
            session: address,
            branch,
            worktree_branch: own.is_some(),
            title: session.title.clone(),
            pr: session.pr,
        },
    )
}

/// What to ask each of `repositories`' projects, in their order: one row a
/// session placed in it. A repository with none is asked nothing.
pub fn queries(
    sessions: &[Session],
    repositories: &[Repository],
    me: Option<&str>,
) -> Vec<Vec<SessionQuery>> {
    let mut asked = vec![Vec::new(); repositories.len()];
    for placed in place_all(sessions, repositories, me) {
        if let Placed::Ask(i, query) = placed {
            asked[i].push(query);
        }
    }
    asked
}

/// The verdict on each of `sessions`: `repositories` holds this repository
/// and each listed one, `me` names the session asking, and `answers` is
/// what each repository's project answered to its [`queries`].
pub fn eligible(
    sessions: &[Session],
    repositories: &[Repository],
    me: Option<&str>,
    answers: &[Result<BTreeMap<String, SessionItem>, String>],
) -> Verdicts {
    let mut verdicts = Verdicts::default();
    for (session, placed) in sessions.iter().zip(place_all(sessions, repositories, me)) {
        // A run whose worktree is gone, or that names none, still only waits.
        if matches!(placed, Placed::Unknown(_) | Placed::Another(_))
            && let Some(left) = repositories.iter().find_map(|r| {
                waiting_start(r, &session.address(), None)?.left_waiting(
                    session.address(),
                    session.label(),
                    Some(r.name.clone()),
                )
            })
        {
            verdicts.left_out.push(left);
            continue;
        }
        let line = |repository: Option<&Repository>, item: Option<String>, why: String| Line {
            address: session.address(),
            name: session.label(),
            repository: repository.map(|r| r.name.clone()),
            item,
            why,
        };
        match placed {
            Placed::Itself => verdicts.left_out.push(Left {
                reason: Reason::Itself,
                line: line(None, None, "this session (--me)".to_owned()),
                waiting: None,
            }),
            Placed::Unknown(why) => verdicts.unknown.push(line(None, None, why)),
            Placed::Another(why) => verdicts.left_out.push(Left {
                reason: Reason::AnotherRepository,
                line: line(None, None, why),
                waiting: None,
            }),
            Placed::Ask(i, query) => {
                let repository = &repositories[i];
                let answer = answers.get(i).map_or_else(
                    || Err(format!("{}'s project wasn't asked", repository.name)),
                    |answer| match answer {
                        Ok(rows) => rows.get(&query.session).cloned().ok_or_else(|| {
                            format!(
                                "{}'s `commands.sessions` gave no row for it",
                                repository.name
                            )
                        }),
                        Err(why) => Err(why.clone()),
                    },
                );
                if let Some(left) = left_waiting(session, &query, repository, &answer) {
                    verdicts.left_out.push(left);
                    continue;
                }
                let (bucket, item, why) = judge(&query, repository, answer);
                let line = line(Some(repository), item, why);
                match bucket {
                    Bucket::Tell => verdicts.tell.push(line),
                    Bucket::Left(reason) => verdicts.left_out.push(Left {
                        reason,
                        line,
                        waiting: None,
                    }),
                    Bucket::Unknown => verdicts.unknown.push(line),
                }
            }
        }
    }
    let key = |l: &Line| (l.name.clone(), l.address.clone());
    verdicts.tell.sort_by_key(key);
    verdicts.unknown.sort_by_key(key);
    verdicts.unreachable.sort_by_key(key);
    verdicts.left_out.sort_by_key(|l| (l.reason, key(&l.line)));
    verdicts
}

/// The open start of `repository`'s journal that the session at `address`,
/// or on `branch`, has, when all it has only wait: with one at work, the
/// session is at work.
fn waiting_start<'a>(
    repository: &'a Repository,
    address: &str,
    branch: Option<&str>,
) -> Option<&'a Started> {
    let mut own = repository
        .started
        .iter()
        .filter(|s| s.is_of(address, branch))
        .peekable();
    let first = *own.peek()?;
    own.all(|s| s.waits.is_some()).then_some(first)
}

/// A placed session left out because its run only waits (ticket 0205),
/// whatever its project says but two things: its item is done, or it works
/// another item now.
fn left_waiting(
    session: &Session,
    query: &SessionQuery,
    repository: &Repository,
    answer: &Result<SessionItem, String>,
) -> Option<Left> {
    let start = waiting_start(repository, &query.session, query.branch.as_deref())?;
    if let Ok(row) = answer {
        let another = row.item.as_ref().is_some_and(|i| *i != start.item);
        if row.state == ItemState::Done || (row.state == ItemState::Open && another) {
            return None;
        }
    }
    start.left_waiting(
        session.address(),
        session.label(),
        Some(repository.name.clone()),
    )
}

/// Where a session's line goes.
enum Bucket {
    Tell,
    Left(Reason),
    Unknown,
}

/// A placed session's verdict from its project's `answer` and its
/// repository's journal: an `open` or `done` answer stands; else an open
/// start on its branch, or of its session, tells it; else the answer's
/// `none` leaves it out and anything else is unknown.
fn judge(
    query: &SessionQuery,
    repository: &Repository,
    answer: Result<SessionItem, String>,
) -> (Bucket, Option<String>, String) {
    if let Ok(row) = &answer {
        match row.state {
            ItemState::Open => return (Bucket::Tell, row.item.clone(), row.why.clone()),
            ItemState::Done => {
                return (
                    Bucket::Left(Reason::Done),
                    row.item.clone(),
                    row.why.clone(),
                );
            }
            ItemState::None | ItemState::Unknown => {}
        }
    }
    // One at work before one that only waits, when the session has both.
    let started = repository
        .started
        .iter()
        .filter(|s| s.is_of(&query.session, query.branch.as_deref()))
        .min_by_key(|s| s.waits.is_some());
    if let Some(start) = started {
        let why = match &start.branch {
            Some(branch) => format!(
                "{} is started on {branch} in {}'s journal",
                start.item, repository.name
            ),
            None => format!(
                "{} is started by this session in {}'s journal",
                start.item, repository.name
            ),
        };
        return (Bucket::Tell, Some(start.item.clone()), why);
    }
    match answer {
        Ok(row) if row.state == ItemState::None => {
            (Bucket::Left(Reason::NoItem), row.item, row.why)
        }
        Ok(row) => (Bucket::Unknown, row.item, row.why),
        Err(why) => (Bucket::Unknown, None, why),
    }
}

/// The deepest worktree of `repositories` that holds `cwd`: its
/// repository's index, and its root as [`normalize`] gives it.
pub fn worktree_of(cwd: &str, repositories: &[Repository]) -> Option<(usize, String)> {
    let cwd = normalize(cwd);
    repositories
        .iter()
        .enumerate()
        .flat_map(|(i, r)| r.worktrees.iter().map(move |w| (i, normalize(w))))
        .filter(|(_, w)| !w.is_empty() && (cwd == *w || cwd.starts_with(&format!("{w}/"))))
        .max_by_key(|(_, w)| w.len())
}

/// A path to compare: `/` for `\`, no `\\?\` prefix, no trailing `/`; and
/// lower case when it starts with a drive letter, as Windows' paths don't
/// tell case apart (`D:\a\b` and `d:/a/b` are one).
pub fn normalize(path: &str) -> String {
    let path = path.trim();
    let path = path.strip_prefix(r"\\?\").unwrap_or(path);
    let mut out = path.replace('\\', "/");
    while out.len() > 1 && out.ends_with('/') {
        out.pop();
    }
    let bytes = out.as_bytes();
    if bytes.len() >= 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        out = out.to_lowercase();
    }
    out
}

/// `git worktree list --porcelain`'s worktrees, the main one first, and the
/// branch each is on, by its root as [`normalize`] gives it (a `detached`
/// one has none).
pub fn parse_worktrees(porcelain: &str) -> (Vec<String>, BTreeMap<String, String>) {
    let mut worktrees: Vec<String> = Vec::new();
    let mut branches = BTreeMap::new();
    for line in porcelain.lines() {
        if let Some(w) = line.strip_prefix("worktree ") {
            worktrees.push(w.trim().to_owned());
        } else if let Some(branch) = line.strip_prefix("branch ")
            && let Some(w) = worktrees.last()
        {
            let branch = branch.trim();
            let branch = branch.strip_prefix("refs/heads/").unwrap_or(branch);
            branches.insert(normalize(w), branch.to_owned());
        }
    }
    (worktrees, branches)
}

/// A path the message names, and a few words on what changes in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// The path, from the project's root.
    pub path: String,
    /// What changes in it, when said.
    pub what: Option<String>,
}

impl Named {
    /// `<path>[:<what>]`, as `--file` and `--new` take it.
    ///
    /// # Errors
    ///
    /// When the path is empty, or either part isn't one line of text.
    pub fn parse(arg: &str) -> Result<Self, String> {
        let (path, what) = match arg.split_once(':') {
            Some((path, what)) => (path.trim(), Some(what.trim())),
            None => (arg.trim(), None),
        };
        if path.is_empty() {
            return Err(format!("`{}` names no path", escaped(arg)));
        }
        for part in std::iter::once(path).chain(what) {
            if !one_line(part) {
                return Err(format!(
                    "`{}` isn't one line of text: a newline or a control character",
                    escaped(part)
                ));
            }
        }
        Ok(Self {
            path: path.to_owned(),
            what: what.filter(|w| !w.is_empty()).map(str::to_owned),
        })
    }

    fn write(&self, out: &mut String) {
        out.push_str(&self.path);
        if let Some(what) = &self.what {
            let _ = write!(out, " ({what})");
        }
    }
}

/// What a session tells the others: its item, its branch, the files it
/// starts on and those it will add.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Intent {
    /// The item.
    pub item: String,
    /// The branch it works on.
    pub branch: String,
    /// The files already in the repository it changes.
    pub starting: Vec<Named>,
    /// The files it will add.
    pub adding: Vec<Named>,
}

impl Intent {
    /// `item`'s intent on `branch`: its footprint's paths (a `planned` one
    /// is added), then each of `files` (`--file`, a file it changes) and
    /// `new` (`--new`, a file it adds): one the footprint names gets its
    /// words, another is added to the list.
    ///
    /// # Errors
    ///
    /// When a path of the footprint isn't one line of text.
    pub fn new(
        item: &str,
        branch: &str,
        footprint: &Footprint,
        files: &[Named],
        new: &[Named],
    ) -> Result<Self, String> {
        let mut intent = Self {
            item: item.to_owned(),
            branch: branch.to_owned(),
            starting: Vec::new(),
            adding: Vec::new(),
        };
        for entry in &footprint.paths {
            if !one_line(&entry.path) {
                return Err(format!(
                    "the footprint of {item} names `{}`, which isn't one line of text",
                    escaped(&entry.path)
                ));
            }
            let named = Named {
                path: entry.path.clone(),
                what: None,
            };
            if entry.planned {
                intent.adding.push(named);
            } else {
                intent.starting.push(named);
            }
        }
        for (list, adds) in [(files, false), (new, true)] {
            for named in list {
                intent.name(named, adds);
            }
        }
        Ok(intent)
    }

    /// Says `named`'s words on its path where the intent names it, else
    /// adds it: to the files added when `adds`.
    fn name(&mut self, named: &Named, adds: bool) {
        let found = self
            .starting
            .iter_mut()
            .chain(self.adding.iter_mut())
            .find(|n| n.path == named.path);
        match found {
            Some(n) => {
                if named.what.is_some() {
                    n.what.clone_from(&named.what);
                }
            }
            None if adds => self.adding.push(named.clone()),
            None => self.starting.push(named.clone()),
        }
    }

    /// The `[shuyi-intent]` message, Shuyi Engine's shape: the item and its
    /// branch, the files it starts on, those it will add, and how to answer.
    pub fn message(&self) -> String {
        let list = |named: &[Named]| {
            let mut out = String::new();
            for (i, n) in named.iter().enumerate() {
                if i > 0 {
                    out.push_str("; ");
                }
                n.write(&mut out);
            }
            out
        };
        let mut out = format!("[shuyi-intent] {} on {}\n", self.item, self.branch);
        match (self.starting.is_empty(), self.adding.is_empty()) {
            (true, true) => {
                let _ = writeln!(
                    out,
                    "starting on: none: {}'s footprint names no file",
                    self.item
                );
            }
            (true, false) => out.push_str("starting on: none\n"),
            (false, _) => {
                let _ = writeln!(out, "starting on: {}", list(&self.starting));
            }
        }
        if !self.adding.is_empty() {
            let _ = writeln!(out, "will add: {}", list(&self.adding));
        }
        out.push_str(ANSWER);
        out
    }
}

/// A send the harness refused twice: where, and the harness's words.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failed {
    /// The session's address.
    pub address: String,
    /// What the harness said: data.
    pub words: String,
}

impl Failed {
    /// `<address>:<words>`, as `--failed` takes it.
    ///
    /// # Errors
    ///
    /// When the address isn't plain or no words are given.
    pub fn parse(arg: &str) -> Result<Self, String> {
        let Some((address, words)) = arg.split_once(':') else {
            return Err(format!(
                "`{}` is `<address>:<the harness's words>`",
                escaped(arg)
            ));
        };
        let (address, words) = (address.trim(), words.trim());
        if !plain_address(address) {
            return Err(format!(
                "`{}` isn't an address: no space, control character or backtick",
                escaped(address)
            ));
        }
        if words.is_empty() {
            return Err(format!(
                "`--failed {address}:` gives no words: say what the harness said"
            ));
        }
        Ok(Self {
            address: address.to_owned(),
            words: words.to_owned(),
        })
    }
}

/// `announce --json`: the message, who to tell, who is left out and why,
/// and the `Coordinated:` lines.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[schemars(title = "shuyi-crew/announce/v1")]
pub struct AnnounceV1 {
    /// `shuyi-crew/announce/v1`.
    pub schema: String,
    /// The item announced.
    pub item: String,
    /// The branch it is worked on.
    pub branch: String,
    /// The `[shuyi-intent]` message, whole: what each told session gets,
    /// and what a session sends by hand where no list is read.
    pub message: String,
    /// A session list was read. Without one (`--sessions` left out, as in a
    /// harness that lists none) no session is told.
    pub listed: bool,
    /// The journal's open starts were read as the run's peers (ticket
    /// 0124): this worktree's branch has an open start, so the other runs
    /// are told with no session list.
    #[serde(default)]
    pub journal: bool,
    /// The other repositories whose sessions are judged
    /// (`shuyi-crew.peers.repository`).
    pub repositories: Vec<String>,
    /// The sessions to message, each with its message.
    pub tell: Vec<Told>,
    /// The sessions left out, each with its reason.
    pub left_out: Vec<Left>,
    /// The sessions it could not place: never told.
    pub unknown: Vec<Line>,
    /// The journal's open runs it couldn't tell (ticket 0124): each named
    /// in the `Coordinated:` lines, never as `no peers`.
    #[serde(default)]
    pub unreachable: Vec<Line>,
    /// The lines for the pull request's body and the completion notes.
    pub coordinated: Vec<String>,
    /// The claims of checks that fail on `main` (`shuyi-crew fix`, ticket
    /// 0084): each one's owner fixes it, so this session waits for it and
    /// never fixes or suggests it. Facts, not a peer's text: the message
    /// gains no line for them. Empty when none, or when they can't be read
    /// (a warning says so).
    #[serde(default)]
    pub fixes: Vec<crate::fix::FixClaim>,
}

/// The report of announcing `intent`: `listed` says a session list was
/// read, `journal` that the journal's open starts were (ticket 0124),
/// `repositories` names the listed other repositories, `failed` the sends
/// the harness refused.
///
/// # Errors
///
/// When a `failed` address is no session the report tells.
pub fn report(
    intent: &Intent,
    (listed, journal): (bool, bool),
    repositories: &[Repository],
    verdicts: Verdicts,
    failed: &[Failed],
) -> Result<AnnounceV1, String> {
    for f in failed {
        if !verdicts.tell.iter().any(|l| l.address == f.address) {
            return Err(format!(
                "`--failed {}`: no session this announce tells is at that address; name one of \
                 `tell`'s",
                f.address
            ));
        }
    }
    let message = intent.message();
    let tell: Vec<Told> = verdicts
        .tell
        .into_iter()
        .map(|line| Told {
            line,
            message: message.clone(),
        })
        .collect();
    let waiting: Vec<&Line> = verdicts
        .left_out
        .iter()
        .filter(|l| l.reason == Reason::Waiting)
        .map(|l| &l.line)
        .collect();
    let coordinated = coordinated(
        listed || journal,
        &tell,
        failed,
        &verdicts.unreachable,
        &waiting,
    );
    Ok(AnnounceV1 {
        schema: SCHEMA.to_owned(),
        item: intent.item.clone(),
        branch: intent.branch.clone(),
        message,
        listed,
        journal,
        repositories: repositories
            .iter()
            .filter(|r| r.listed)
            .map(|r| r.name.clone())
            .collect(),
        tell,
        left_out: verdicts.left_out,
        unknown: verdicts.unknown,
        unreachable: verdicts.unreachable,
        coordinated,
        fixes: Vec::new(),
    })
}

/// The `Coordinated:` lines: whom it told, each send refused, each of the
/// journal's open runs it couldn't tell (`unreachable`, ticket 0124), each
/// run left out because it only waits (`waiting`, ticket 0205), or that
/// there was no one to tell (`no peers`, only when neither the list
/// nor the journal has one) or no source to tell from (`no peers
/// reachable`). `read` says a session list or the journal was read. An
/// address is in a code span; a harness's words too, each backtick in them
/// a `'`, so no line breaks or mentions anyone.
pub fn coordinated(
    read: bool,
    tell: &[Told],
    failed: &[Failed],
    unreachable: &[Line],
    waiting: &[&Line],
) -> Vec<String> {
    if !read {
        return vec!["Coordinated: no peers reachable".to_owned()];
    }
    let run = |l: &Line| {
        format!(
            "{} ({})",
            l.item.as_deref().unwrap_or("a run"),
            escaped(&l.why).replace('`', "'")
        )
    };
    if tell.is_empty() && waiting.is_empty() {
        if unreachable.is_empty() {
            return vec!["Coordinated: no peers".to_owned()];
        }
        let runs: Vec<String> = unreachable.iter().map(run).collect();
        return vec![format!(
            "Coordinated: no peers reachable: {}",
            runs.join(", ")
        )];
    }
    let refused = |l: &Line| failed.iter().any(|f| f.address == l.address);
    let reached: Vec<String> = tell
        .iter()
        .map(|t| &t.line)
        .filter(|l| !refused(l))
        .map(|l| {
            let item = l.item.as_deref().unwrap_or("an item");
            format!("{item} (`{}`)", l.address)
        })
        .collect();
    let mut lines = Vec::new();
    if let Some((last, rest)) = reached.split_last() {
        let all = if rest.is_empty() {
            last.clone()
        } else {
            format!("{} and {last}", rest.join(", "))
        };
        lines.push(format!("Coordinated: told {all} before the first edit"));
    }
    for f in failed {
        lines.push(format!(
            "Coordinated: `{}` unreachable (`{}`)",
            f.address,
            escaped(&f.words).replace('`', "'")
        ));
    }
    for l in unreachable {
        lines.push(format!("Coordinated: {} unreachable", run(l)));
    }
    for l in waiting {
        lines.push(format!(
            "Coordinated: {} only waits, not told",
            l.item.as_deref().unwrap_or("a run")
        ));
    }
    lines
}

/// The report as text: the message, then who is told, who is left out by
/// reason and who is unknown, then the `Coordinated:` lines. A name, a
/// folder or a why is printed [`escaped`], a name in quotes.
pub fn render(report: &AnnounceV1) -> String {
    let mut out = String::new();
    out.push_str(&report.message);
    out.push_str("\n\n");
    if report.repositories.is_empty() {
        let _ = writeln!(
            out,
            "other repositories: off (`git config --add {CONFIG_KEY} <root>` turns one on)"
        );
    } else {
        let names: Vec<String> = report.repositories.iter().map(|r| escaped(r)).collect();
        let _ = writeln!(
            out,
            "other repositories: {} ({CONFIG_KEY})",
            names.join(", ")
        );
    }
    let write_line = |out: &mut String, indent: &str, l: &Line| {
        let _ = writeln!(
            out,
            "{indent}{}  {}: {}",
            escaped(&l.address),
            quoted(&l.name),
            escaped(&l.why)
        );
    };
    if report.journal {
        out.push_str("peers: the journal's open runs");
        out.push_str(if report.listed {
            ", and the session list\n"
        } else {
            "\n"
        });
    }
    if report.listed || report.journal {
        let _ = writeln!(
            out,
            "\ntell ({}), each the message above:",
            report.tell.len()
        );
        for t in &report.tell {
            write_line(&mut out, "  ", &t.line);
        }
        let _ = writeln!(out, "\nleft out ({}):", report.left_out.len());
        for reason in Reason::ALL {
            let lines: Vec<&Line> = report
                .left_out
                .iter()
                .filter(|l| l.reason == reason)
                .map(|l| &l.line)
                .collect();
            if lines.is_empty() {
                continue;
            }
            let _ = writeln!(out, "  {} ({}):", reason.heading(), lines.len());
            for l in lines {
                write_line(&mut out, "    ", l);
            }
        }
        if !report.unknown.is_empty() {
            let _ = writeln!(out, "\nunknown ({}), not told:", report.unknown.len());
            for l in &report.unknown {
                write_line(&mut out, "  ", l);
            }
        }
        if !report.unreachable.is_empty() {
            let _ = writeln!(
                out,
                "\nunreachable ({}), runs of the journal not told:",
                report.unreachable.len()
            );
            for l in &report.unreachable {
                write_line(&mut out, "  ", l);
            }
        }
    } else {
        out.push_str(
            "\nno session list (--sessions): no session is told; send the message by hand only \
             to a session the user names\n",
        );
    }
    if report.fixes.is_empty() {
        out.push_str("\nfixes on main: none claimed (`shuyi-crew fix who`)\n");
    } else {
        let _ = writeln!(
            out,
            "\nfixes on main ({}), each claimed: wait for it (`shuyi-crew fix wait <check>`), \
             never fix or suggest it:",
            report.fixes.len()
        );
        for fix in &report.fixes {
            let _ = writeln!(out, "  {}", escaped(&fix.line()));
        }
    }
    out.push('\n');
    for line in &report.coordinated {
        out.push_str(line);
        out.push('\n');
    }
    out
}

/// `text`, from outside this program, as one line of plain text: a
/// backslash doubled, a newline, a return or a tab written `\n`, `\r` or
/// `\t`, and any other control or formatting character (a terminal's
/// escape, a right-to-left override) written `\u{…}`.
pub fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() || is_format(c) => {
                let _ = write!(out, "\\u{{{:x}}}", u32::from(c));
            }
            c => out.push(c),
        }
    }
    out
}

/// `text` [`escaped`] in double quotes, a quote in it escaped too.
fn quoted(text: &str) -> String {
    format!("\"{}\"", escaped(text).replace('"', "\\\""))
}

/// The invisible characters that reorder or hide text: zero-width ones,
/// the bidirectional overrides and isolates, and the byte-order mark.
fn is_format(c: char) -> bool {
    matches!(
        c,
        '\u{00ad}'
            | '\u{200b}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{feff}'
    )
}

/// Whether `text` is one line of text: no control or formatting character.
fn one_line(text: &str) -> bool {
    !text.chars().any(|c| c.is_control() || is_format(c))
}

/// Whether `address` can be named in a message and a `Coordinated:` line's
/// code span: not empty, no space, no control or formatting character, no
/// backtick, at most 200 bytes.
pub fn plain_address(address: &str) -> bool {
    !address.is_empty()
        && address.len() <= 200
        && !address
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || is_format(c) || c == '`')
}

#[cfg(test)]
mod tests;
