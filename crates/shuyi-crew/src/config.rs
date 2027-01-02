//! `shuyi-crew.ron`, read from a project's root: the commands through which
//! Shuyi Crew reaches the project (`AGENTS.md`, rule 4). The schema is
//! `docs/shuyi-crew-ron.md`'s.

use std::fmt::Write as _;
use std::io::ErrorKind;
use std::path::Path;

use serde::Deserialize;
use shuyi_crew::cap::SessionNeed;
use shuyi_crew_plan::{Command, Target};

/// The file's name, at a project's root.
pub const FILE: &str = "shuyi-crew.ron";

/// The only schema version this program reads.
pub const VERSION: u32 = 1;

/// A project's `shuyi-crew.ron`.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Config {
    /// The schema's version: [`VERSION`].
    pub version: u32,
    /// The project's commands.
    pub commands: Commands,
    /// What one building session needs; [`SessionNeed::DEFAULT`] when
    /// left out.
    #[serde(default)]
    pub session: Option<Session>,
    /// How an item lands (`shuyi-crew land`); every field has a default.
    #[serde(default)]
    pub land: Land,
    /// The kinds of id the project numbers, reserved before they are used
    /// (`shuyi-crew id`, `docs/ids.md`); none when left out.
    #[serde(default)]
    pub ids: Option<Ids>,
    /// The commands behind `shuyi-crew context`'s sections (ticket 3706,
    /// `docs/context.md`); a section whose command is left out gets its
    /// paths only.
    #[serde(default)]
    pub context: Option<Context>,
    /// How long a call that may never return is waited for (ticket 0024,
    /// `docs/shuyi-crew-ron.md`'s *Deadlines*); every field has a default.
    #[serde(default)]
    pub deadlines: Deadlines,
    /// How often a failing item is retried before it is held (ticket
    /// 3732); every field has a default.
    #[serde(default)]
    pub retry: Retry,
    /// How a course grows (ticket 0055); every field has a default.
    #[serde(default)]
    pub course: CourseRules,
    /// The checkout's own build of `shuyi-crew`, which the installed one
    /// hands every call to (ticket 0115, `crate::handoff`); only Shuyi
    /// Crew's own repository names one.
    #[serde(default)]
    pub crew: Option<crate::handoff::Crew>,
    /// The rules of the project's tickets (`shuyi-crew tickets lint`,
    /// ticket 0271, `docs/tickets.md`); without it no ticket file is read.
    #[serde(default)]
    pub tickets: Option<shuyi_crew::tickets::Rules>,
    /// How big a pull request may be (`shuyi-crew pr-size`, ticket 0273,
    /// `docs/pr-size.md`); without it none is measured.
    #[serde(default)]
    pub pr_size: Option<shuyi_crew::pr_size::Settings>,
    /// The checks before a push (`shuyi-crew gates`, ticket 0275,
    /// `docs/gates.md`); without it none is run.
    #[serde(default)]
    pub gates: Option<shuyi_crew::gates::Gates>,
}

/// `retry`: the fix attempts an item gets after its first run fails,
/// before `plan` holds it with code `failed` (ticket 3732).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Retry {
    /// The fix attempts; 2 by default, 0 for none.
    #[serde(default = "default_bound")]
    pub bound: u32,
}

impl Default for Retry {
    fn default() -> Self {
        Self {
            bound: default_bound(),
        }
    }
}

/// The fix attempts an item gets by default (ticket 3732).
pub const RETRY_BOUND: u32 = 2;

const fn default_bound() -> u32 {
    RETRY_BOUND
}

/// `course`: how a course grows on its items' landings (ticket 0055).
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct CourseRules {
    /// The generations of follow-ups that run by themselves; 2 by default,
    /// 0 to hold every one.
    #[serde(default = "default_generations")]
    pub follow_up_generations: u32,
}

impl Default for CourseRules {
    fn default() -> Self {
        Self {
            follow_up_generations: default_generations(),
        }
    }
}

/// Two generations: a fix, and the cleanup it leaves.
const fn default_generations() -> u32 {
    2
}

/// `deadlines`: in whole seconds, each at least 1, each defaulting to
/// [`shuyi_crew::deadline::Deadlines::DEFAULT`]'s.
#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Deadlines {
    /// A network git call: `push`, `fetch`, `ls-remote`.
    #[serde(rename = "network_git_secs", default = "default_network_git")]
    pub network_git: u64,
    /// A push that runs the project's pre-push hook.
    #[serde(rename = "push_secs", default = "default_push")]
    pub push: u64,
    /// A project command that answers a question.
    #[serde(rename = "command_secs", default = "default_command")]
    pub command: u64,
    /// A project command that builds: the checks and `land`'s steps.
    #[serde(rename = "checks_secs", default = "default_checks")]
    pub checks: u64,
    /// The wait for the store's lock.
    #[serde(rename = "lock_wait_secs", default = "default_lock_wait")]
    pub lock_wait: u64,
}

impl Default for Deadlines {
    fn default() -> Self {
        Self {
            network_git: default_network_git(),
            push: default_push(),
            command: default_command(),
            checks: default_checks(),
            lock_wait: default_lock_wait(),
        }
    }
}

impl Deadlines {
    /// As the library has them.
    pub fn get(self) -> shuyi_crew::deadline::Deadlines {
        shuyi_crew::deadline::Deadlines {
            network_git: self.network_git,
            push: self.push,
            command: self.command,
            checks: self.checks,
            lock_wait: self.lock_wait,
        }
    }
}

fn default_network_git() -> u64 {
    shuyi_crew::deadline::Deadlines::DEFAULT.network_git
}

fn default_push() -> u64 {
    shuyi_crew::deadline::Deadlines::DEFAULT.push
}

fn default_command() -> u64 {
    shuyi_crew::deadline::Deadlines::DEFAULT.command
}

fn default_checks() -> u64 {
    shuyi_crew::deadline::Deadlines::DEFAULT.checks
}

fn default_lock_wait() -> u64 {
    shuyi_crew::deadline::Deadlines::DEFAULT.lock_wait
}

/// `context`: the project's commands for a context pack's sections. Each
/// is optional; what each prints is taken as given, never parsed but the
/// item's JSON.
#[derive(Debug, Clone, Default, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Context {
    /// The item and its acceptance, as JSON (`docs/schemas/item.v1.json`);
    /// `{id}` is the item.
    #[serde(default)]
    pub item: Option<String>,
    /// Writes the user's words of a journaled scope change, on its standard
    /// input, into the item's scope (`docs/scope.md`); `{id}` is the item,
    /// `{event}` the change's event. Run twice for one event, it writes once.
    #[serde(default)]
    pub amend: Option<String>,
    /// The decisions governing the item's paths, as text.
    #[serde(default)]
    pub decisions: Option<String>,
    /// The outlines of the item's files (items and line ranges), as text.
    #[serde(default)]
    pub outlines: Option<String>,
    /// The docs hits for the item at the pinned revision, as text.
    #[serde(default)]
    pub docs: Option<String>,
}

/// `ids`: what the project numbers, and the commands that say which paths
/// are ids and which changes are open.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Ids {
    /// Which paths are ids: the paths on its standard input, one a line;
    /// it prints `<kind> <number> <path>` for each that is one.
    pub of: String,
    /// Each kind of id.
    pub kinds: Vec<IdKind>,
    /// The open changes, as JSON (`docs/ids.md`); without it, a warning
    /// that they aren't read.
    #[serde(default)]
    pub open: Option<String>,
}

impl Ids {
    /// The kinds, as the library has them.
    pub fn kinds(&self) -> Vec<shuyi_crew::ids::Kind> {
        self.kinds
            .iter()
            .map(|k| shuyi_crew::ids::Kind::new(&k.name, k.digits, k.from, k.below))
            .collect()
    }
}

/// One kind of id: its name, its digits and the range new ones come from.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct IdKind {
    /// Its name, its refs' folder: `ticket`.
    pub name: String,
    /// The digits it is written with: 1 to 9.
    pub digits: u32,
    /// The first id given; 1 when left out.
    #[serde(default = "default_from")]
    pub from: u32,
    /// The first id past those given, if they stop before what `digits`
    /// writes: ids from there on are read, never given.
    #[serde(default)]
    pub below: Option<u32>,
}

fn default_from() -> u32 {
    1
}

impl Config {
    /// The project's need for one building session, if it sets one. A
    /// [`parse`]d file's is never refused.
    pub fn session_need(&self) -> Option<SessionNeed> {
        self.session.as_ref().and_then(|s| s.need().ok())
    }

    /// The folders a build writes again, `session.build_folders`.
    pub fn build_folders(&self) -> &[String] {
        self.session.as_ref().map_or(&[], |s| &s.build_folders)
    }

    /// Whether the file itself says what memory a session needs.
    pub fn sets_memory(&self) -> bool {
        self.session
            .as_ref()
            .is_some_and(|s| s.memory_mib.is_some())
    }
}

/// `session`: what one building session needs. A field left out is
/// [`SessionNeed::DEFAULT`]'s.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Session {
    /// Logical cores, at least 1.
    #[serde(default = "default_cores")]
    pub cores: u32,
    /// Memory, in MiB, at least 1; `None` when the file doesn't set it, and
    /// what was learned here stands before the default (ticket 0189).
    #[serde(default, deserialize_with = "set")]
    pub memory_mib: Option<u64>,
    /// Disk for a worktree and its build, in MiB, at least 1.
    #[serde(default = "default_disk_mib")]
    pub disk_mib: u64,
    /// Committed memory, in MiB, at least 1: weighed against Windows'
    /// commit limit, when set (ticket 0220).
    #[serde(default)]
    pub commit_mib: Option<u64>,
    /// The environment variables a command that builds hears its share of
    /// the cores in (ticket 0229); one already set stays.
    #[serde(default)]
    pub jobs_env: Vec<String>,
    /// The folders of a worktree that a build writes again, such as
    /// `target`: a finished run's are deleted (ticket 0274).
    #[serde(default)]
    pub build_folders: Vec<String>,
    /// The priority of a command that builds.
    #[serde(default)]
    pub priority: Priority,
}

/// `session.priority`: how a command that builds, and all it starts, is
/// weighed against the person's own programs.
#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
pub enum Priority {
    /// Left at the priority of the `shuyi-crew` that starts it.
    Normal,
    /// Windows' below-normal class; elsewhere `nice -n 5`.
    #[default]
    BelowNormal,
}

impl Session {
    /// The need it says, or which field is 0.
    fn need(&self) -> Result<SessionNeed, shuyi_crew::cap::ZeroNeed> {
        let memory_mib = self.memory_mib.unwrap_or(SessionNeed::DEFAULT.memory_mib);
        SessionNeed::new(self.cores, memory_mib, self.disk_mib, self.commit_mib)
    }
}

fn default_cores() -> u32 {
    SessionNeed::DEFAULT.cores
}

/// A field the file has, written as its plain value.
fn set<'de, D: serde::Deserializer<'de>>(from: D) -> Result<Option<u64>, D::Error> {
    u64::deserialize(from).map(Some)
}

fn default_disk_mib() -> u64 {
    SessionNeed::DEFAULT.disk_mib
}

/// `land`: how `shuyi-crew land` lands an item, and the project's own
/// steps, each optional. A project that names none rebases, runs
/// `commands.checks` and lands.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Land {
    /// Where an item lands: its local `main` (the default) or a pull
    /// request.
    #[serde(default)]
    pub to: Target,
    /// The main branch's name, `main` by default.
    #[serde(default = "default_main")]
    pub main: String,
    /// Renumbers an id, a version or an ADR number that `main` took
    /// without a reservation, and its links.
    #[serde(default)]
    pub renumber: Option<String>,
    /// Rewrites what the project generates.
    #[serde(default)]
    pub regenerate: Option<String>,
    /// Re-blesses the mechanical goldens and re-runs the check of each
    /// semantic set the item touches.
    #[serde(default)]
    pub bless: Option<String>,
    /// The item's checks; `commands.checks` when left out.
    #[serde(default)]
    pub checks: Option<String>,
    /// Which of the paths a rebase conflicts in (on its standard input,
    /// one a line) the steps above rewrite: it prints those, one a line,
    /// and their conflict is taken from `main`. Without it, any conflict
    /// fails the landing.
    #[serde(default)]
    pub mechanical: Option<String>,
    /// The state of the pull request of the branch `{branch}`: it prints
    /// `open`, `draft` (open, not to be merged yet), `merged` or `closed`
    /// (any case), or `none`. After `merged`, a second line `head <commit>`
    /// names the pull request's commit that merged, by which `land` tells a
    /// merge of a later push from one of an earlier (ticket 0252). A lander
    /// that sees a pushed lock runs it. Without it, Shuyi Crew reads the
    /// host itself where `origin` is on `github.com` ([`crate::pull`]), and
    /// elsewhere only `origin`.
    #[serde(default)]
    pub pr_state: Option<String>,
    /// Whether the pull request of the branch `{branch}` can be merged now:
    /// `ready`, `pending` or `not-ready` and a reason on the first line
    /// ([`crate::ready`]). Naming it makes the watcher, `step` and `status`
    /// answer for the course's open pull requests; on `github.com` they do
    /// without it, by a verdict of Shuyi Crew's own.
    #[serde(default)]
    pub pr_ready: Option<String>,
    /// Merges the pull request of the branch `{branch}` (of `{item}`, at
    /// the commit `{head}`) now,
    /// or fails: naming it has `land` merge a pull request it finds open
    /// and ready (ticket 0131). Never one that leaves a merge for the host
    /// to make later. Only by pull request, with [`Self::pr_ready`], and
    /// where Shuyi Crew can't read the host itself with [`Self::pr_state`]
    /// ([`crate::pull::check_merge`]).
    #[serde(default)]
    pub merge: Option<String>,
    /// Starts a private preview of an item the user signs off, in a tree
    /// of its branch merged with the main branch (ticket 0166): the first
    /// line it prints that is an address says where to look, a server's
    /// `http://localhost:<port>` or `private <address>` of an artifact only
    /// the user can open. Only by pull request, with [`Self::pr_ready`].
    #[serde(default)]
    pub preview: Option<String>,
    /// Waits until the pull request of the branch `{branch}` changes, or
    /// for a time of its own, then exits (ticket 0134): the watcher runs it
    /// beside each open pull request, and its exit says only to look at
    /// [`Self::pr_state`] again ([`crate::hosted`]).
    #[serde(default)]
    pub pr_wait: Option<String>,
    /// What the project does of its own once `{item}` landed (ticket 0134):
    /// `step` runs it once a landing, in the conductor's checkout.
    #[serde(default)]
    pub landed: Option<String>,
    /// The project's host runs its checks on each pull request (ticket
    /// 0211): items land side by side, each pushed as soon as it is
    /// finished with no land lock, and `land` runs `checks` alone, never
    /// `commands.checks`. Only by pull request.
    #[serde(default)]
    pub host_checks: bool,
    /// What every check rests on, such as the toolchain or the lockfile: a
    /// merge that changed a path one of these globs names sends each
    /// waiting pull request round again (ticket 0212, [`crate::rerun`]).
    /// Only with [`Self::host_checks`].
    #[serde(default)]
    pub rerun_on: Vec<String>,
    /// How many landings of this clone run project commands at the same
    /// time, with [`Self::host_checks`] (ticket 0212).
    #[serde(default = "one")]
    pub local_at_once: u32,
}

/// [`Land::local_at_once`] when it is left out.
const fn one() -> u32 {
    1
}

impl Default for Land {
    fn default() -> Self {
        Self {
            to: Target::default(),
            main: default_main(),
            renumber: None,
            regenerate: None,
            bless: None,
            checks: None,
            mechanical: None,
            pr_state: None,
            pr_ready: None,
            merge: None,
            preview: None,
            pr_wait: None,
            landed: None,
            host_checks: false,
            rerun_on: Vec::new(),
            local_at_once: one(),
        }
    }
}

impl Land {
    /// Whether items land side by side, no landing waiting for another's
    /// pull request (ticket 0211).
    pub fn side_by_side(&self) -> bool {
        self.host_checks && self.to == Target::PullRequest
    }

    /// What the planner's [`land_steps`](shuyi_crew_plan::land_steps)
    /// needs: where to, and which commands are named.
    pub fn plan(&self) -> shuyi_crew_plan::Land {
        let named = [
            (&self.renumber, Command::Renumber),
            (&self.regenerate, Command::Regenerate),
            (&self.bless, Command::Bless),
            (&self.checks, Command::Checks),
        ]
        .into_iter()
        .filter_map(|(line, command)| line.as_ref().map(|_| command))
        .collect();
        shuyi_crew_plan::Land {
            target: self.to,
            host_checks: self.host_checks,
            named,
        }
    }

    /// The commands asked about a branch's pull request, as [`check`] reads
    /// them: each field, its line and the placeholder it needs.
    fn of_a_branch(&self) -> impl Iterator<Item = (String, &str, Option<&'static str>)> {
        [
            ("pr_state", &self.pr_state, "{branch}"),
            ("pr_ready", &self.pr_ready, "{branch}"),
            ("merge", &self.merge, "{branch}"),
            ("pr_wait", &self.pr_wait, "{branch}"),
            ("landed", &self.landed, "{item}"),
        ]
        .into_iter()
        .filter_map(|(name, line, needs)| {
            Some((format!("land.{name}"), line.as_deref()?, Some(needs)))
        })
    }

    /// The line `command` names; `None` for `commands.checks`.
    pub fn line(&self, command: Command) -> Option<&str> {
        match command {
            Command::Renumber => self.renumber.as_deref(),
            Command::Regenerate => self.regenerate.as_deref(),
            Command::Bless => self.bless.as_deref(),
            Command::Checks => self.checks.as_deref(),
            Command::ProjectChecks => None,
        }
    }
}

fn default_main() -> String {
    "main".to_owned()
}

/// The project's commands, each run in its root by the platform's shell.
#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Commands {
    /// Lists the items ready to start, one a line, its id first.
    pub items: String,
    /// The line `items` prints when no item is ready: an output whose only
    /// non-blank line is this (trimmed) is no item.
    #[serde(default)]
    pub items_none: Option<String>,
    /// An item's footprint, as JSON; `{id}` is the item.
    pub footprint: String,
    /// Which items may run together, as JSON; `{ids}` is the items.
    pub conflicts: String,
    /// The doubts about the items' dependencies, warnings only.
    #[serde(default)]
    pub doubts: Option<String>,
    /// A new id, reserved for a branch; `{block}` is its block.
    #[serde(default)]
    pub new_id: Option<String>,
    /// The resources some paths write, as JSON; the paths come on its
    /// standard input, one a line.
    #[serde(default)]
    pub resources: Option<String>,
    /// The checks a branch passes before it lands; exit 0 is a pass.
    pub checks: Vec<String>,
    /// The standing rules, as text: `shuyi-crew charter` prints them
    /// verbatim with a read id (`docs/charter.md`). Without it, the charter
    /// is empty, and a read id still guards each state-changing call.
    #[serde(default)]
    pub charter: Option<String>,
    /// The project's brief (a game's) or north star line (the engine's),
    /// as text, the first thing `shuyi-crew status` shows.
    #[serde(default)]
    pub brief: Option<String>,
    /// Every open item, ready or not, as JSON (`shuyi-crew/graph/v1`,
    /// ticket 3732): what each waits for, what it needs of the user, and
    /// whether it is parked. `course` unfolds a goal through it, and
    /// `plan` reads each item's need from it; without it, no item needs
    /// the user and no course can be set.
    #[serde(default)]
    pub graph: Option<String>,
    /// Which item each of the harness's sessions works, and whether it is
    /// done, as JSON (`shuyi-crew/session-items/v1`, ticket 0066): the
    /// sessions come on its standard input (`shuyi-crew/sessions/v1`).
    /// `announce` tells only those whose item is open; without it, only a
    /// session its journal's open start names (`docs/announce.md`).
    #[serde(default)]
    pub sessions: Option<String>,
    /// The items done on the main branch, one a line, its id first (ticket
    /// 0147). `watch --fetch` takes a claim ref whose item it names for no
    /// live run; without it, only a pull request says a claim's run ended.
    #[serde(default)]
    pub done: Option<String>,
}

impl Context {
    /// Each command it names: its field, its line, the placeholder it
    /// needs.
    fn fields(&self) -> Vec<(String, &str, Option<&'static str>)> {
        [
            ("item", &self.item, Some("{id}")),
            ("amend", &self.amend, Some("{event}")),
            ("decisions", &self.decisions, None),
            ("outlines", &self.outlines, None),
            ("docs", &self.docs, None),
        ]
        .into_iter()
        .filter_map(|(name, line, placeholder)| {
            Some((format!("context.{name}"), line.as_deref()?, placeholder))
        })
        .collect()
    }
}

/// Reads `root`'s `shuyi-crew.ron`: `Ok(None)` when it has none.
pub fn load(root: &Path) -> Result<Option<Config>, String> {
    let path = root.join(FILE);
    match std::fs::read_to_string(&path) {
        Ok(text) => parse(&text).map(Some),
        Err(e) if e.kind() == ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{FILE}: {e}")),
    }
}

/// Parses a `shuyi-crew.ron`. An error starts with the file's name and the
/// field that is wrong (`commands.footprint`), then says where and why.
pub fn parse(text: &str) -> Result<Config, String> {
    let mut de = ron::Deserializer::from_str(text).map_err(|e| format!("{FILE}: {e}"))?;
    let config: Config = match serde_path_to_error::deserialize(&mut de) {
        Ok(config) => config,
        Err(e) => {
            // A syntax error between fields ends the path with `?`: the
            // struct it is in is the field to name.
            let path = e.path().to_string();
            let path = path.strip_suffix(".?").unwrap_or(&path).to_owned();
            let inner = e.into_inner();
            // The read id's expiry is part of the charter gate: an eval
            // arm's setting, never a project's (ticket 3705).
            if path.rsplit('.').next() == Some("read_id_uses") {
                return Err(format!(
                    "{FILE}: {path}: `read_id_uses` is an eval arm's setting, never a \
                     project's: a read id's uses are set only by an arm's config \
                     (docs/charter.md); leave it out"
                ));
            }
            let spanned = de.span_error(inner);
            return Err(if path == "." {
                format!("{FILE}: {spanned}")
            } else {
                format!("{FILE}: {path}: {spanned}")
            });
        }
    };
    de.end()
        .map_err(|e| format!("{FILE}: {}", de.span_error(e)))?;
    check(&config).map_err(|(field, why)| format!("{FILE}: {field}: {why}"))?;
    Ok(config)
}

/// `ids.kinds`: at least one, each name a ref's folder and given once,
/// `digits` 1 to 9, and `from` below `below` and what `digits` writes.
fn check_ids(ids: &Ids) -> Result<(), (String, String)> {
    if ids.kinds.is_empty() {
        return Err((
            "ids.kinds".to_owned(),
            "is empty: name a kind, or leave `ids` out".to_owned(),
        ));
    }
    for (i, kind) in ids.kinds.iter().enumerate() {
        let field = |name: &str| format!("ids.kinds[{i}].{name}");
        if !shuyi_crew::ids::is_kind_name(&kind.name) {
            return Err((
                field("name"),
                format!(
                    "`{}` isn't a kind's name: letters, digits, `_` and `-`",
                    kind.name
                ),
            ));
        }
        if ids.kinds[..i].iter().any(|k| k.name == kind.name) {
            return Err((field("name"), format!("`{}` is named twice", kind.name)));
        }
        if !(1..=9).contains(&kind.digits) {
            return Err((field("digits"), format!("is {}: 1 to 9", kind.digits)));
        }
        let written = 10_u64.pow(kind.digits);
        if let Some(below) = kind.below
            && (kind.from >= below || u64::from(below) > written)
        {
            return Err((
                field("below"),
                format!(
                    "is {below}: past `from` ({}) and at most {written}, the first number {} \
                     digits can't write",
                    kind.from, kind.digits
                ),
            ));
        }
        if u64::from(kind.from) >= written {
            return Err((
                field("from"),
                format!(
                    "is {}: {} digits write below {written}",
                    kind.from, kind.digits
                ),
            ));
        }
    }
    Ok(())
}

/// `crew`: its `path` and `build` say something (ticket 0115).
fn check_crew(config: &Config) -> Result<(), (String, String)> {
    let Some(crew) = &config.crew else {
        return Ok(());
    };
    for (field, value) in [("crew.path", &crew.path), ("crew.build", &crew.build)] {
        if value.trim().is_empty() {
            return Err((field.to_owned(), "is empty".to_owned()));
        }
    }
    Ok(())
}

/// Refuses a `session.build_folders` entry that is no plain path inside a
/// worktree: what it names is deleted (ticket 0274).
fn check_build_folder(folder: &str) -> Result<(), &'static str> {
    if folder.trim().is_empty() {
        return Err("is empty");
    }
    if folder.starts_with('/') || folder.contains(':') {
        return Err("is no relative path");
    }
    if folder.contains('\\') {
        return Err("has a `\\`, and its parts are parted by `/`");
    }
    if folder.contains(['*', '?', '[', ']', '{', '}', '!']) {
        return Err("is a glob");
    }
    for part in folder.split('/') {
        // Windows drops the dots and spaces a name ends in.
        let name = part.trim_end_matches(['.', ' ']).to_ascii_lowercase();
        if name.is_empty() {
            return Err("has a part that is empty, `.` or `..`");
        }
        if name == ".git" || name == "git~1" {
            return Err("is git's own");
        }
    }
    Ok(())
}

/// `session` and `deadlines`: each amount at least 1.
fn check_amounts(config: &Config) -> Result<(), (String, String)> {
    if let Some(session) = &config.session {
        if let Err(zero) = session.need() {
            return Err((
                format!("session.{}", zero.field),
                shuyi_crew::cap::ZeroNeed::WHY.to_owned(),
            ));
        }
        let named = |n: &String| {
            !n.starts_with(|c: char| c.is_ascii_digit())
                && !n.is_empty()
                && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        };
        if let Some(i) = session.jobs_env.iter().position(|n| !named(n)) {
            return Err((
                format!("session.jobs_env[{i}]"),
                format!(
                    "`{}` names no environment variable: letters, digits and `_`, no digit first",
                    session.jobs_env[i]
                ),
            ));
        }
        for (i, folder) in session.build_folders.iter().enumerate() {
            if let Err(why) = check_build_folder(folder) {
                let why =
                    format!("`{folder}` {why}: a folder inside the worktree, such as `target`");
                return Err((format!("session.build_folders[{i}]"), why));
            }
        }
    }
    let d = config.deadlines;
    for (field, secs) in [
        ("network_git_secs", d.network_git),
        ("push_secs", d.push),
        ("command_secs", d.command),
        ("checks_secs", d.checks),
        ("lock_wait_secs", d.lock_wait),
    ] {
        if secs == 0 {
            return Err((
                format!("deadlines.{field}"),
                "is 0: a deadline is at least 1 second; leave it out for the default".to_owned(),
            ));
        }
    }
    Ok(())
}

/// `land`'s `main` is a branch name, and `host_checks` goes with a pull
/// request alone.
fn check_land(land: &Land) -> Result<(), (String, String)> {
    let branch_char = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/');
    if land.main.is_empty()
        || !land.main.chars().all(branch_char)
        || land.main.starts_with(['-', '/'])
    {
        return Err((
            "land.main".to_owned(),
            format!(
                "`{}` isn't a branch name: letters, digits, `.`, `_`, `-` and `/`",
                land.main
            ),
        ));
    }
    if land.pr_wait.is_some() {
        let why = if land.to != Target::PullRequest {
            Some("waits on a pull request, and `land.to` is LocalMain")
        } else if land.pr_state.is_none() {
            Some("only says when to look: name `land.pr_state`, the look, too")
        } else {
            None
        };
        if let Some(why) = why {
            return Err(("land.pr_wait".to_owned(), why.to_owned()));
        }
    }
    if let Some(merge) = &land.merge {
        let why = if land.to != Target::PullRequest {
            Some("merges a pull request, and `land.to` is LocalMain")
        } else if land.pr_ready.is_none() {
            Some("needs `land.pr_ready`, to know that the pull request is green")
        } else if !merge.contains("{head}") {
            Some(
                "has no `{head}`, the commit `land` checked: the command must merge that one or fail",
            )
        } else {
            None
        };
        if let Some(why) = why {
            return Err(("land.merge".to_owned(), why.to_owned()));
        }
    }
    if land.preview.is_some() && (land.to != Target::PullRequest || land.pr_ready.is_none()) {
        return Err((
            "land.preview".to_owned(),
            "needs `to: PullRequest` and `land.pr_ready`: a preview is shown once the pull request is green"
                .to_owned(),
        ));
    }
    if land.host_checks && land.to != Target::PullRequest {
        return Err((
            "land.host_checks".to_owned(),
            "needs `to: PullRequest`: a landing on the local main has no host to run its checks"
                .to_owned(),
        ));
    }
    if !land.rerun_on.is_empty() && !land.host_checks {
        return Err((
            "land.rerun_on".to_owned(),
            "needs `host_checks: true`: only then do items wait side by side for their merge"
                .to_owned(),
        ));
    }
    if land.rerun_on.iter().any(|glob| glob.trim().is_empty()) {
        return Err((
            "land.rerun_on".to_owned(),
            "has an empty glob, which names no path".to_owned(),
        ));
    }
    if land.local_at_once == 0 {
        return Err((
            "land.local_at_once".to_owned(),
            "is 0: no landing would ever run".to_owned(),
        ));
    }
    Ok(())
}

/// What serde can't say: the version, empty commands, the placeholders
/// each command needs, a blank `items_none` and a 0 in `session` or
/// `deadlines`.
fn check(config: &Config) -> Result<(), (String, String)> {
    if config.version != VERSION {
        return Err((
            "version".to_owned(),
            format!(
                "{} is not a version this program reads (only {VERSION})",
                config.version
            ),
        ));
    }
    check_amounts(config)?;
    check_crew(config)?;
    if let Some(tickets) = &config.tickets {
        tickets.check()?;
    }
    if let Some(pr_size) = &config.pr_size {
        pr_size.check(config.tickets.is_some())?;
    }
    if let Some(gates) = &config.gates {
        gates.check()?;
    }
    let land = &config.land;
    check_land(land)?;
    let c = &config.commands;
    if let Some(none) = &c.items_none
        && none.trim().is_empty()
    {
        return Err((
            "commands.items_none".to_owned(),
            "is blank: a line is needed, or leave it out".to_owned(),
        ));
    }
    let mut fields: Vec<(String, &str, Option<&str>)> = vec![
        ("commands.items".to_owned(), &c.items, None),
        ("commands.footprint".to_owned(), &c.footprint, Some("{id}")),
        ("commands.conflicts".to_owned(), &c.conflicts, Some("{ids}")),
    ];
    if let Some(doubts) = &c.doubts {
        fields.push(("commands.doubts".to_owned(), doubts, None));
    }
    if let Some(new_id) = &c.new_id {
        fields.push(("commands.new_id".to_owned(), new_id, Some("{block}")));
    }
    if let Some(resources) = &c.resources {
        fields.push(("commands.resources".to_owned(), resources, None));
    }
    if let Some(charter) = &c.charter {
        fields.push(("commands.charter".to_owned(), charter, None));
    }
    if let Some(brief) = &c.brief {
        fields.push(("commands.brief".to_owned(), brief, None));
    }
    if let Some(graph) = &c.graph {
        fields.push(("commands.graph".to_owned(), graph, None));
    }
    if let Some(sessions) = &c.sessions {
        fields.push(("commands.sessions".to_owned(), sessions, None));
    }
    if let Some(done) = &c.done {
        fields.push(("commands.done".to_owned(), done, None));
    }
    for (i, check) in c.checks.iter().enumerate() {
        let mut field = "commands.checks".to_owned();
        let _ = write!(field, "[{i}]");
        fields.push((field, check, None));
    }
    for (name, line) in [
        ("renumber", &land.renumber),
        ("regenerate", &land.regenerate),
        ("bless", &land.bless),
        ("checks", &land.checks),
        ("mechanical", &land.mechanical),
    ] {
        if let Some(line) = line {
            fields.push((format!("land.{name}"), line, None));
        }
    }
    fields.extend(land.of_a_branch());
    if let Some(ids) = &config.ids {
        check_ids(ids)?;
        fields.push(("ids.of".to_owned(), &ids.of, None));
        if let Some(open) = &ids.open {
            fields.push(("ids.open".to_owned(), open, None));
        }
    }
    if let Some(context) = &config.context {
        fields.extend(context.fields());
    }
    for (field, command, placeholder) in fields {
        if command.trim().is_empty() {
            return Err((field, "is empty: a command is needed".to_owned()));
        }
        if let Some(placeholder) = placeholder
            && !command.contains(placeholder)
        {
            return Err((field, format!("has no `{placeholder}` placeholder")));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOOD: &str = r#"(
    version: 1,
    commands: (
        items: "list",
        items_none: Some("none"),
        footprint: "footprint {id}",
        conflicts: "conflicts {ids}",
        doubts: Some("doubt"),
        new_id: Some("next {block}"),
        resources: Some("resources"),
        checks: ["check a", "check b"],
    ),
)"#;

    /// `GOOD` with `from` replaced by `to`, which must be there.
    fn with(from: &str, to: &str) -> String {
        assert!(GOOD.contains(from), "{from}");
        GOOD.replacen(from, to, 1)
    }

    /// The error of `text`, which must fail.
    fn error(text: &str) -> String {
        match parse(text) {
            Ok(config) => panic!("parsed: {config:?}"),
            Err(e) => e,
        }
    }

    fn assert_names(text: &str, field: &str) {
        let e = error(text);
        assert!(
            e.starts_with(&format!("{FILE}: {field}: ")),
            "expected the error to name `{field}`: {e}"
        );
    }

    #[test]
    fn a_project_cant_set_the_read_ids_uses() {
        for text in [
            with("    version: 1,", "    version: 1,\n    read_id_uses: 100,"),
            with(
                "        checks:",
                "        read_id_uses: 100,\n        checks:",
            ),
        ] {
            let e = error(&text);
            assert!(
                e.contains("`read_id_uses` is an eval arm's setting, never a project's"),
                "{e}"
            );
        }
    }

    #[test]
    fn context_is_read_each_command_optional() {
        let config = parse(&with(
            "    ),\n)",
            "    ),\n    context: Some((\n        item: Some(\"item {id}\"),\n        \
             decisions: Some(\"adrs {paths}\"),\n    )),\n)",
        ))
        .unwrap_or_else(|e| panic!("{e}"));
        let context = config.context.unwrap_or_else(|| panic!("no context"));
        assert_eq!(context.item.as_deref(), Some("item {id}"));
        assert_eq!(context.decisions.as_deref(), Some("adrs {paths}"));
        assert_eq!(context.outlines, None);
        assert_eq!(parse(GOOD).map(|c| c.context), Ok(None));
    }

    #[test]
    fn context_errors_name_their_field() {
        assert_names(
            &with(
                "    ),\n)",
                "    ),\n    context: Some((item: Some(\"item\"))),\n)",
            ),
            "context.item",
        );
        assert_names(
            &with(
                "    ),\n)",
                "    ),\n    context: Some((docs: Some(\"  \"))),\n)",
            ),
            "context.docs",
        );
        assert_names(
            &with(
                "    ),\n)",
                "    ),\n    context: Some((outline: Some(\"x\"))),\n)",
            ),
            "context.outline",
        );
    }

    #[test]
    fn the_charter_and_brief_commands_are_optional_and_not_blank() {
        let config = parse(&with(
            "        checks:",
            "        charter: Some(\"rules\"),\n        brief: Some(\"brief\"),\n        checks:",
        ))
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.commands.charter.as_deref(), Some("rules"));
        assert_eq!(config.commands.brief.as_deref(), Some("brief"));
        assert_names(
            &with(
                "        checks:",
                "        charter: Some(\" \"),\n        checks:",
            ),
            "commands.charter",
        );
    }

    #[test]
    fn a_good_file_reads_every_field() {
        let config = parse(GOOD).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            config,
            Config {
                version: 1,
                commands: Commands {
                    items: "list".to_owned(),
                    items_none: Some("none".to_owned()),
                    footprint: "footprint {id}".to_owned(),
                    conflicts: "conflicts {ids}".to_owned(),
                    doubts: Some("doubt".to_owned()),
                    new_id: Some("next {block}".to_owned()),
                    resources: Some("resources".to_owned()),
                    checks: vec!["check a".to_owned(), "check b".to_owned()],
                    charter: None,
                    brief: None,
                    graph: None,
                    sessions: None,
                    done: None,
                },
                session: None,
                land: Land::default(),
                context: None,
                ids: None,
                deadlines: Deadlines::default(),
                retry: Retry::default(),
                course: CourseRules::default(),
                tickets: None,
                pr_size: None,
                gates: None,
                crew: None,
            }
        );
    }

    #[test]
    fn crew_names_the_checkouts_build_and_an_empty_one_is_refused() {
        let with = |crew: &str| GOOD.replacen("\n)", &format!("\n    crew: {crew},\n)"), 1);
        let config = parse(&with(
            "Some((path: \"target/debug/shuyi-crew\", sources: [\"crates\"], build: \"cargo xtask crew\"))",
        ))
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            config.crew.map(|c| (c.path, c.sources, c.build)),
            Some((
                "target/debug/shuyi-crew".to_owned(),
                vec!["crates".to_owned()],
                "cargo xtask crew".to_owned()
            ))
        );
        let empty = parse(&with("Some((path: \"\", build: \"cargo xtask crew\"))"));
        assert_eq!(empty.err(), Some(format!("{FILE}: crew.path: is empty")));
    }

    /// `GOOD` with `session` set to `session`.
    fn with_session(session: &str) -> String {
        GOOD.replacen("\n)", &format!("\n    session: {session},\n)"), 1)
    }

    #[test]
    fn session_is_read_and_left_out_is_the_default() {
        assert_eq!(
            parse(GOOD).unwrap_or_else(|e| panic!("{e}")).session_need(),
            None
        );
        let need = |c, m, d| SessionNeed::new(c, m, d, None).ok();
        for (session, expected) in [
            (
                "Some((cores: 4, memory_mib: 8192, disk_mib: 20480))",
                need(4, 8192, 20480),
            ),
            ("Some((memory_mib: 1))", need(2, 1, 10 * 1024)),
            (
                "Some((commit_mib: Some(12288)))",
                SessionNeed::new(2, 4096, 10 * 1024, Some(12288)).ok(),
            ),
            ("Some(())", Some(SessionNeed::DEFAULT)),
            ("None", None),
        ] {
            let config = parse(&with_session(session)).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(config.session_need(), expected, "{session}");
        }
    }

    /// Only `memory_mib` itself says the memory (ticket 0189).
    #[test]
    fn each_session_field_set_alone_leaves_the_memory_unset_but_its_own() {
        for (field, sets) in [
            ("cores: 4", false),
            ("memory_mib: 4096", true),
            ("disk_mib: 20480", false),
            ("commit_mib: Some(12288)", false),
            ("jobs_env: [\"JOBS\"]", false),
            ("priority: Normal", false),
        ] {
            let config =
                parse(&with_session(&format!("Some(({field}))"))).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(config.sets_memory(), sets, "{field}");
            let need = config.session_need().unwrap_or_else(|| panic!("no need"));
            assert_eq!(need.memory_mib, 4096, "{field}");
        }
        let none = parse(GOOD).unwrap_or_else(|e| panic!("{e}"));
        assert!(!none.sets_memory());
    }

    #[test]
    fn a_zero_in_session_is_refused_by_name() {
        for (field, zero) in [
            ("cores", "0"),
            ("memory_mib", "0"),
            ("disk_mib", "0"),
            ("commit_mib", "Some(0)"),
        ] {
            let text = with_session(&format!("Some(({field}: {zero}))"));
            assert_names(&text, &format!("session.{field}"));
            assert!(error(&text).ends_with("is 0; a session needs at least 1"));
        }
    }

    #[test]
    fn a_sessions_share_is_read_and_a_bad_variable_is_refused() {
        let read = |session: &str| {
            let config = parse(&with_session(session)).unwrap_or_else(|e| panic!("{e}"));
            let session = config.session.unwrap_or_else(|| panic!("no session"));
            (session.jobs_env, session.priority)
        };
        assert_eq!(read("Some(())"), (Vec::new(), Priority::BelowNormal));
        assert_eq!(
            read("Some((jobs_env: [\"A_1\", \"B\"], priority: Normal))"),
            (vec!["A_1".to_owned(), "B".to_owned()], Priority::Normal)
        );
        for bad in ["", "A B", "A=1", "1A"] {
            let text = with_session(&format!("Some((jobs_env: [\"OK\", {bad:?}]))"));
            assert_names(&text, "session.jobs_env[1]");
        }
        assert_names(&with_session("Some((priority: Low))"), "session.priority");
    }

    /// Ticket 0274: what a `build_folders` entry names is deleted.
    #[test]
    fn a_build_folder_is_a_plain_path_inside_the_worktree() {
        let none = parse(GOOD).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(none.build_folders(), Vec::<String>::new());
        let good = with_session("Some((build_folders: [\"target\", \"web/.cache\"]))");
        let good = parse(&good).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(good.build_folders(), ["target", "web/.cache"]);
        for bad in [
            "",
            " ",
            "/target",
            "C:/target",
            "C:target",
            "a\\b",
            "..",
            "../x",
            "a/../..",
            ".",
            "a/./b",
            "a//b",
            "target/",
            ".git",
            ".GIT",
            ".git.",
            "a/.git",
            ".git/worktrees",
            "git~1",
            "*",
            "tar?et",
            "[t]arget",
            "{a,b}",
            "...",
        ] {
            let text = with_session(&format!("Some((build_folders: [\"ok\", {bad:?}]))"));
            assert_names(&text, "session.build_folders[1]");
        }
    }

    #[test]
    fn session_errors_name_session() {
        assert_names(&with_session("Some((cores: \"4\"))"), "session.cores");
        assert_names(&with_session("Some((cores: -1))"), "session.cores");
        let e = error(&with_session("Some((threads: 4))"));
        assert!(e.starts_with(&format!("{FILE}: session")), "{e}");
        assert!(e.contains("threads"), "{e}");
        // An option is written `Some(...)`.
        assert_names(&with_session("(cores: 4)"), "session");
    }

    #[test]
    fn the_optional_commands_may_be_none_or_left_out() {
        let none = with("Some(\"doubt\")", "None");
        assert_eq!(
            parse(&none)
                .unwrap_or_else(|e| panic!("{e}"))
                .commands
                .doubts,
            None
        );
        let left_out = with("        new_id: Some(\"next {block}\"),\n", "");
        assert_eq!(
            parse(&left_out)
                .unwrap_or_else(|e| panic!("{e}"))
                .commands
                .new_id,
            None
        );
    }

    #[test]
    fn items_none_is_read_and_may_be_left_out_but_not_blank() {
        let left_out = with("        items_none: Some(\"none\"),\n", "");
        assert_eq!(
            parse(&left_out)
                .unwrap_or_else(|e| panic!("{e}"))
                .commands
                .items_none,
            None
        );
        assert_names(
            &with("Some(\"none\")", "Some(\"  \")"),
            "commands.items_none",
        );
        assert!(error(&with("Some(\"none\")", "Some(\"\")")).contains("is blank"));
        assert_names(&with("Some(\"none\")", "\"none\""), "commands.items_none");
    }

    /// `GOOD` with `land` set to `land`.
    fn with_land(land: &str) -> String {
        GOOD.replacen("\n)", &format!("\n    land: {land},\n)"), 1)
    }

    #[test]
    fn land_is_read_each_field_optional() {
        let config = parse(&with_land(
            "(to: PullRequest, main: \"trunk\", renumber: Some(\"r {item}\"), \
             bless: Some(\"b\"), mechanical: Some(\"m\"), \
             pr_state: Some(\"pr {branch}\"))",
        ))
        .unwrap_or_else(|e| panic!("{e}"));
        let land = &config.land;
        assert_eq!(land.to, Target::PullRequest);
        assert_eq!(land.main, "trunk");
        assert_eq!(land.line(Command::Renumber), Some("r {item}"));
        assert_eq!(land.line(Command::Regenerate), None);
        assert_eq!(land.line(Command::ProjectChecks), None);
        assert_eq!(land.plan().named, [Command::Renumber, Command::Bless]);
        assert_eq!(land.mechanical.as_deref(), Some("m"));
        assert_eq!(land.pr_state.as_deref(), Some("pr {branch}"));

        let config = parse(&with_land("()")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.land, Land::default());
        assert_eq!(config.land.to, Target::LocalMain);
        assert_eq!(config.land.main, "main");
        assert_eq!(config.land.plan().named, Vec::<Command>::new());
        assert!(!config.land.host_checks);

        let config = parse(&with_land("(to: PullRequest, host_checks: true)"))
            .unwrap_or_else(|e| panic!("{e}"));
        assert!(config.land.side_by_side());
        assert_eq!(config.land.local_at_once, 1);
        assert_eq!(config.land.rerun_on, Vec::<String>::new());
        assert!(config.land.plan().host_checks);
    }

    #[test]
    fn the_retry_bound_and_the_graph_command_are_read_and_may_be_left_out() {
        let config = parse(GOOD).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.retry.bound, 2);
        assert_eq!(config.course.follow_up_generations, 2);
        assert_eq!(config.commands.graph, None);
        let set = GOOD
            .replacen(
                "\n)",
                "\n    retry: (bound: 0),\n    course: (follow_up_generations: 1),\n)",
                1,
            )
            .replacen(
                "        checks:",
                "        graph: Some(\"graph --json\"),\n        checks:",
                1,
            );
        let config = parse(&set).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.retry.bound, 0);
        assert_eq!(config.course.follow_up_generations, 1);
        assert_eq!(config.commands.graph.as_deref(), Some("graph --json"));
        let blank = GOOD.replacen(
            "        checks:",
            "        graph: Some(\" \"),\n        checks:",
            1,
        );
        assert_names(&blank, "commands.graph");
    }

    /// `commands.sessions` (ticket 0066) is additive in version 1: a file
    /// without it reads as before, and one with it names a command.
    #[test]
    fn the_sessions_command_is_read_may_be_left_out_and_isnt_blank() {
        assert_eq!(
            parse(GOOD)
                .unwrap_or_else(|e| panic!("{e}"))
                .commands
                .sessions,
            None
        );
        let set = with(
            "        checks:",
            "        sessions: Some(\"tickets sessions\"),\n        checks:",
        );
        let config = parse(&set).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(
            config.commands.sessions.as_deref(),
            Some("tickets sessions")
        );
        assert_names(
            &with(
                "        checks:",
                "        sessions: Some(\" \"),\n        checks:",
            ),
            "commands.sessions",
        );
        assert_names(
            &with(
                "        checks:",
                "        sessions: \"s\",\n        checks:",
            ),
            "commands.sessions",
        );
    }

    /// `commands.done` (ticket 0147) is additive in version 1 too.
    #[test]
    fn the_done_command_is_read_may_be_left_out_and_isnt_blank() {
        let done = |value: &str| {
            with(
                "        checks:",
                &format!("        done: {value},\n        checks:"),
            )
        };
        let config = parse(GOOD).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.commands.done, None);
        let config = parse(&done("Some(\"list done\")")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.commands.done.as_deref(), Some("list done"));
        assert_names(&done("Some(\" \")"), "commands.done");
    }

    #[test]
    fn deadlines_are_read_each_field_optional_and_never_0() {
        let with = |d: &str| GOOD.replacen("\n)", &format!("\n    deadlines: {d},\n)"), 1);
        let config = parse(&with("(network_git_secs: 5, lock_wait_secs: 7)"))
            .unwrap_or_else(|e| panic!("{e}"));
        let d = config.deadlines.get();
        assert_eq!((d.network_git, d.lock_wait), (5, 7));
        let default = shuyi_crew::deadline::Deadlines::DEFAULT;
        assert_eq!((d.push, default.push), (1200, 1200));
        let config = parse(&with("(push_secs: 9)")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.deadlines.get().push, 9);
        assert_eq!((d.command, d.checks), (default.command, default.checks));
        let config = parse(GOOD).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.deadlines.get(), default);
        for field in [
            "network_git_secs",
            "push_secs",
            "command_secs",
            "checks_secs",
            "lock_wait_secs",
        ] {
            let e = error(&with(&format!("({field}: 0)")));
            assert!(e.contains(&format!("deadlines.{field}: is 0")), "{e}");
        }
        assert_names(&with("(network_secs: 5)"), "deadlines.network_secs");
    }

    #[test]
    fn land_errors_name_their_field() {
        assert_names(&with_land("(bless: Some(\" \"))"), "land.bless");
        assert_names(&with_land("(checks: \"c\")"), "land.checks");
        assert_names(&with_land("(pr_state: Some(\"pr\"))"), "land.pr_state");
        assert_names(&with_land("(pr_state: Some(\" \"))"), "land.pr_state");
        assert_names(&with_land("(main: \"a b\")"), "land.main");
        assert_names(&with_land("(main: \"\")"), "land.main");
        assert_names(&with_land("(main: \"-x\")"), "land.main");
        assert_names(&with_land("(to: Somewhere)"), "land.to");
        for wait in [
            "(to: LocalMain, pr_state: Some(\"s {branch}\"), pr_wait: Some(\"w {branch}\"))",
            "(to: PullRequest, pr_wait: Some(\"w {branch}\"))",
            "(to: PullRequest, pr_state: Some(\"s {branch}\"), pr_wait: Some(\"w\"))",
        ] {
            assert_names(&with_land(wait), "land.pr_wait");
        }
        assert_names(&with_land("(landed: Some(\"x\"))"), "land.landed");
        assert_names(&with_land("(host_checks: true)"), "land.host_checks");
        // The merge needs a pull request, its branch, its state and whether
        // it is green (ticket 0131).
        let state = "pr_state: Some(\"s {branch}\")";
        let ready = "pr_ready: Some(\"r {branch}\")";
        let merge = "merge: Some(\"m {branch} {head}\")";
        for land in [
            format!("(to: LocalMain, {state}, {ready}, {merge})"),
            format!("(to: PullRequest, {state}, {ready}, merge: Some(\"m {{head}}\"))"),
            format!("(to: PullRequest, {state}, {ready}, merge: Some(\"m {{branch}}\"))"),
            format!("(to: PullRequest, {state}, {merge})"),
        ] {
            assert_names(&with_land(&land), "land.merge");
        }
        let land = format!("(to: PullRequest, {state}, {ready}, {merge})");
        let config = parse(&with_land(&land)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.land.merge.as_deref(), Some("m {branch} {head}"));
        // Whether it can do without `pr_state` hangs on `origin` (0254).
        assert!(parse(&with_land(&format!("(to: PullRequest, {ready}, {merge})"))).is_ok());
        assert_eq!(Land::default().merge, None);
        // A preview needs a pull request that can be told green (0166).
        for land in [
            format!("(to: LocalMain, {ready}, preview: Some(\"p\"))"),
            "(to: PullRequest, preview: Some(\"p\"))".to_owned(),
        ] {
            assert_names(&with_land(&land), "land.preview");
        }
        assert_names(
            &with_land("(to: LocalMain, host_checks: true)"),
            "land.host_checks",
        );
        assert_names(
            &with_land("(to: PullRequest, rerun_on: [\"Cargo.lock\"])"),
            "land.rerun_on",
        );
        for (field, value) in [("rerun_on", "[\" \"]"), ("local_at_once", "0")] {
            assert_names(
                &with_land(&format!(
                    "(to: PullRequest, host_checks: true, {field}: {value})"
                )),
                &format!("land.{field}"),
            );
        }
        let e = error(&with_land("(bles: None)"));
        assert!(e.starts_with(&format!("{FILE}: land")), "{e}");
    }

    /// `GOOD` with `ids` set to `ids`.
    fn with_ids(ids: &str) -> String {
        GOOD.replacen("\n)", &format!("\n    ids: {ids},\n)"), 1)
    }

    #[test]
    fn ids_is_read_and_left_out_is_none() {
        assert_eq!(parse(GOOD).unwrap_or_else(|e| panic!("{e}")).ids, None);
        let config = parse(&with_ids(
            "Some((of: \"ids-of\", kinds: [(name: \"ticket\", digits: 4, from: 1, \
             below: Some(3700)), (name: \"adr\", digits: 4)], open: Some(\"open\")))",
        ))
        .unwrap_or_else(|e| panic!("{e}"));
        let ids = config.ids.unwrap_or_else(|| panic!("no ids"));
        assert_eq!(ids.of, "ids-of");
        assert_eq!(ids.open.as_deref(), Some("open"));
        assert_eq!(
            ids.kinds(),
            vec![
                shuyi_crew::ids::Kind::new("ticket", 4, 1, Some(3700)),
                shuyi_crew::ids::Kind::new("adr", 4, 1, None),
            ]
        );
        let no_open = parse(&with_ids(
            "Some((of: \"x\", kinds: [(name: \"t\", digits: 2)]))",
        ))
        .unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(no_open.ids.and_then(|i| i.open), None);
    }

    #[test]
    fn ids_errors_name_their_field() {
        let kind = |k: &str| with_ids(&format!("Some((of: \"x\", kinds: [{k}]))"));
        assert_names(
            &with_ids("Some((of: \" \", kinds: [(name: \"t\", digits: 4)]))"),
            "ids.of",
        );
        assert_names(
            &with_ids("Some((of: \"x\", kinds: [(name: \"t\", digits: 4)], open: Some(\"\")))"),
            "ids.open",
        );
        assert_names(&with_ids("Some((of: \"x\", kinds: []))"), "ids.kinds");
        assert_names(&kind("(name: \"a.b\", digits: 4)"), "ids.kinds[0].name");
        assert_names(&kind("(name: \"\", digits: 4)"), "ids.kinds[0].name");
        assert_names(
            &kind("(name: \"t\", digits: 4), (name: \"t\", digits: 2)"),
            "ids.kinds[1].name",
        );
        assert_names(&kind("(name: \"t\", digits: 0)"), "ids.kinds[0].digits");
        assert_names(&kind("(name: \"t\", digits: 10)"), "ids.kinds[0].digits");
        assert_names(
            &kind("(name: \"t\", digits: 4, from: 5, below: Some(5))"),
            "ids.kinds[0].below",
        );
        assert_names(
            &kind("(name: \"t\", digits: 2, below: Some(101))"),
            "ids.kinds[0].below",
        );
        assert_names(
            &kind("(name: \"t\", digits: 2, from: 100)"),
            "ids.kinds[0].from",
        );
        let e = error(&kind("(name: \"t\", digits: 4, size: 3)"));
        assert!(e.contains("size"), "{e}");
    }

    /// Ticket 0271: the section is optional, as every one added since
    /// version 1, and its own check runs with the file's.
    #[test]
    fn tickets_is_read_left_out_is_none_and_its_errors_name_their_field() {
        assert_eq!(parse(GOOD).map(|c| c.tickets), Ok(None));
        let with_tickets =
            |tickets: &str| with("commands: (", &format!("tickets: {tickets}, commands: ("));
        let read = parse(&with_tickets("Some((folder: \"work\", blocks: true))"));
        let read = read.map(|c| c.tickets.map(|t| (t.folder, t.blocks, t.either_order)));
        assert_eq!(read, Ok(Some(("work".to_owned(), true, false))));
        assert_names(&with_tickets("Some((folder: \"../x\"))"), "tickets.folder");
        assert_names(&with_tickets("Some((blocks: 3))"), "tickets.blocks");
        let error = error(&with_tickets("Some((block: true))"));
        assert!(error.contains("`block`"), "{error}");
    }

    /// Ticket 0273: as `tickets`, and one setting of it needs that section.
    #[test]
    fn pr_size_is_read_left_out_is_none_and_its_errors_name_their_field() {
        assert_eq!(parse(GOOD).map(|c| c.pr_size), Ok(None));
        let with_size = |size: &str| with("commands: (", &format!("{size}, commands: ("));
        let read = parse(&with_size("pr_size: Some((warn: Some(5)))"));
        let read = read.map(|c| c.pr_size.map(|s| (s.warn, s.limit, s.moved_once)));
        assert_eq!(read, Ok(Some((Some(5), None, false))));
        let below = with_size("pr_size: Some((warn: Some(5), limit: Some(4)))");
        assert_names(&below, "pr_size.limit");
        assert_names(
            &with_size("pr_size: Some((left_out: 3))"),
            "pr_size.left_out",
        );
        let reason = "pr_size: Some((over_limit: NeedsReason))";
        assert_names(&with_size(reason), "pr_size.over_limit");
        let read = parse(&with_size(&format!("tickets: Some(()), {reason}")));
        assert!(read.is_ok(), "{read:?}");
    }

    /// Ticket 0275: as `tickets`.
    #[test]
    fn gates_is_read_left_out_is_none_and_its_errors_name_their_field() {
        assert_eq!(parse(GOOD).map(|c| c.gates), Ok(None));
        let with_gates = |list: &str| {
            let section = format!("gates: Some((list: [{list}])), commands: (");
            with("commands: (", &section)
        };
        let read = parse(&with_gates(r#"(name: "a", run: ["x"])"#));
        let names = read.map(|c| c.gates.map(|g| g.list.len()));
        assert_eq!(names, Ok(Some(1)));
        assert_names(&with_gates(r#"(name: "a")"#), "gates.list[0]");
        assert_names(&with_gates(r#"(name: "a", run: "x")"#), "gates.list[0].run");
    }

    #[test]
    fn version_errors_name_version() {
        assert_names(&with("version: 1", "version: \"1\""), "version");
        assert_names(&with("version: 1", "version: 2"), "version");
        assert!(error(&with("version: 1", "version: 2")).contains("only 1"));
        // A field missing from the top level is named in the message.
        let e = error(&with("    version: 1,\n", ""));
        assert!(e.contains("`version`"), "{e}");
    }

    #[test]
    fn a_missing_field_is_named() {
        let e = error(&with("        items: \"list\",\n", ""));
        assert!(e.starts_with(&format!("{FILE}: commands: ")), "{e}");
        assert!(e.contains("items"), "{e}");
        let e = error(&with("        checks: [\"check a\", \"check b\"],\n", ""));
        assert!(e.contains("checks"), "{e}");
    }

    #[test]
    fn an_unknown_field_is_named() {
        let e = error(&with("items:", "itmes:"));
        assert!(e.starts_with(&format!("{FILE}: commands")), "{e}");
        assert!(e.contains("itmes"), "{e}");
    }

    #[test]
    fn items_errors_name_items() {
        assert_names(&with("items: \"list\"", "items: 3"), "commands.items");
        assert_names(&with("items: \"list\"", "items: \" \""), "commands.items");
    }

    #[test]
    fn footprint_errors_name_footprint() {
        assert_names(
            &with("footprint: \"footprint {id}\"", "footprint: [\"x\"]"),
            "commands.footprint",
        );
        let e = error(&with("footprint {id}", "footprint"));
        assert!(
            e.starts_with(&format!("{FILE}: commands.footprint: ")),
            "{e}"
        );
        assert!(e.contains("`{id}`"), "{e}");
    }

    #[test]
    fn conflicts_errors_name_conflicts() {
        assert_names(
            &with("conflicts: \"conflicts {ids}\"", "conflicts: None"),
            "commands.conflicts",
        );
        let e = error(&with("conflicts {ids}", "conflicts {id}"));
        assert!(
            e.starts_with(&format!("{FILE}: commands.conflicts: ")),
            "{e}"
        );
        assert!(e.contains("`{ids}`"), "{e}");
    }

    #[test]
    fn doubts_errors_name_doubts() {
        // An option is written `Some(...)`.
        assert_names(&with("Some(\"doubt\")", "\"doubt\""), "commands.doubts");
        assert_names(&with("Some(\"doubt\")", "Some(\"\")"), "commands.doubts");
    }

    #[test]
    fn new_id_errors_name_new_id() {
        assert_names(
            &with("Some(\"next {block}\")", "Some(1)"),
            "commands.new_id",
        );
        let e = error(&with("next {block}", "next"));
        assert!(e.starts_with(&format!("{FILE}: commands.new_id: ")), "{e}");
        assert!(e.contains("`{block}`"), "{e}");
    }

    #[test]
    fn resources_errors_name_resources() {
        assert_names(
            &with("Some(\"resources\")", "\"resources\""),
            "commands.resources",
        );
        assert_names(
            &with("Some(\"resources\")", "Some(\" \")"),
            "commands.resources",
        );
        let left_out = with("        resources: Some(\"resources\"),\n", "");
        assert_eq!(
            parse(&left_out)
                .unwrap_or_else(|e| panic!("{e}"))
                .commands
                .resources,
            None
        );
    }

    #[test]
    fn checks_errors_name_checks() {
        assert_names(
            &with("[\"check a\", \"check b\"]", "\"check a\""),
            "commands.checks",
        );
        assert_names(
            &with("[\"check a\", \"check b\"]", "[\"check a\", 2]"),
            "commands.checks[1]",
        );
        assert_names(
            &with("[\"check a\", \"check b\"]", "[\"check a\", \"\"]"),
            "commands.checks[1]",
        );
    }

    #[test]
    fn an_empty_check_list_is_allowed() {
        let config =
            parse(&with("[\"check a\", \"check b\"]", "[]")).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(config.commands.checks, Vec::<String>::new());
    }

    #[test]
    fn bad_ron_says_where() {
        let e = error(&with("items: \"list\",", "items: \"list\""));
        // The comma is missing at the end of line 4: the next field, line
        // 5, is where it is found missing.
        assert!(e.starts_with(&format!("{FILE}: commands: 5:")), "{e}");
        assert!(e.contains("comma"), "{e}");
        let e = error(&format!("{GOOD} trailing"));
        assert!(e.starts_with(&format!("{FILE}: ")), "{e}");
    }

    #[test]
    fn a_missing_file_is_none_and_a_folder_in_its_place_an_error() {
        let dir = std::env::temp_dir().join(format!("shuyi-crew-config-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(load(&dir), Ok(None));
        std::fs::write(dir.join(FILE), GOOD).unwrap_or_else(|e| panic!("{e}"));
        assert!(load(&dir).unwrap_or_else(|e| panic!("{e}")).is_some());
        std::fs::remove_file(dir.join(FILE)).unwrap_or_else(|e| panic!("{e}"));
        std::fs::create_dir(dir.join(FILE)).unwrap_or_else(|e| panic!("{e}"));
        assert!(
            load(&dir)
                .err()
                .unwrap_or_else(|| panic!("no error"))
                .starts_with(FILE)
        );
        std::fs::remove_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
    }

    /// `docs/profiles/shuyi-engine.ron`, the file the nightly job writes as
    /// Shuyi Engine's `shuyi-crew.ron` and `docs/shuyi-crew-ron.md` links
    /// (copying none of it, ticket 0085), parses and says what the page
    /// says.
    #[test]
    fn the_engine_profile_parses_and_reads() {
        let profile = include_str!("../../../docs/profiles/shuyi-engine.ron");
        let config = parse(profile).unwrap_or_else(|e| panic!("{e}"));
        // The engine's `tickets ready` on a day with none (ticket 0008).
        assert_eq!(
            config.commands.items_none.as_deref(),
            Some("No ticket is ready.")
        );
    }
}
