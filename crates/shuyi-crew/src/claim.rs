//! Claims that grow on first write: `shuyi-crew claim`, `release`, and the
//! sweep that lets go of a run that is gone (`docs/live-state.md`).
//!
//! A run is a branch: one item, one branch, one worktree. It is live while
//! its branch and its worktree both exist; a crashed chat leaves both, so
//! its claims hold until the branch lands or is deleted, or the user says
//! the run is abandoned and frees it with `shuyi-crew release --holder
//! <branch> --force --why <reason>` (ticket 0015). `--force` is the
//! user's: no refusal an agent reads offers it.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::time::{Duration, Instant};

use serde::Deserialize;

use crate::git::{self, Refs};
use crate::refs::{self, NotCreated};
use crate::refusal;
use crate::store::{
    Claim, Event, Kind, Locked, Op, Pending, RefAt, SharedRef, Shares, Store, Writer,
    landed_branches, open_item, open_refusals, open_starts, parent_holder, start_item,
};
use shuyi_crew::deadline;

/// A resource a write needs, and the paths that need it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    /// The resource's id.
    pub resource: String,
    /// Whether no other run may write it at once.
    pub exclusive: bool,
    /// The paths written that fall in it.
    pub paths: Vec<String>,
    /// Its plain name for the user, from the `resources` command, if any.
    pub label: Option<String>,
}

/// The JSON a project's `resources` command prints.
#[derive(Deserialize)]
struct Listed {
    resources: Vec<ListedResource>,
}

#[derive(Deserialize)]
struct ListedResource {
    id: String,
    #[serde(default)]
    exclusive: bool,
    #[serde(default)]
    paths: Vec<String>,
    #[serde(default)]
    label: Option<String>,
    /// Rewritten at land (`land.regenerate`), so a conflict in it is
    /// mechanical (ticket 0019): added in the `resources` answer v1.1; an
    /// older answer, which never says it, reads unchanged.
    #[serde(default)]
    regenerated: bool,
}

/// Of `paths`, those the project's `resources` command (`listed`, its
/// JSON) puts in a resource marked `regenerated`, in `paths`' order.
pub fn regenerated(paths: &[String], listed: serde_json::Value) -> Result<Vec<String>, String> {
    let listed = read_listed(listed)?;
    let marked: std::collections::BTreeSet<&str> = listed
        .resources
        .iter()
        .filter(|r| r.regenerated)
        .flat_map(|r| r.paths.iter().map(String::as_str))
        .collect();
    Ok(paths
        .iter()
        .filter(|p| marked.contains(p.as_str()))
        .cloned()
        .collect())
}

fn read_listed(listed: serde_json::Value) -> Result<Listed, String> {
    serde_json::from_value(listed).map_err(|e| {
        format!(
            "its JSON isn't `{{\"resources\": [{{\"id\", \"exclusive\", \"paths\", \"label\", \"regenerated\"}}]}}`: {e}"
        )
    })
}

/// The resources writing `paths` needs: those the project's `resources`
/// command printed (`listed`, its JSON), then each path as its own
/// resource `path:<path>`, never exclusive.
pub fn wanted(paths: &[String], listed: Option<serde_json::Value>) -> Result<Vec<Wanted>, String> {
    let mut wanted = Vec::new();
    if let Some(listed) = listed {
        let listed = read_listed(listed)?;
        for r in listed.resources {
            if r.id.trim().is_empty() {
                return Err("it named a resource whose id is blank".to_owned());
            }
            // `path:` is every path's own resource, never exclusive: a
            // listed one would be read as a path, its exclusivity lost.
            if r.id.starts_with("path:") {
                return Err(format!(
                    "it named a resource `{}`, whose id starts `path:`, which names a path",
                    r.id
                ));
            }
            wanted.push(Wanted {
                resource: r.id,
                exclusive: r.exclusive,
                paths: r.paths,
                label: r.label.filter(|l| !l.trim().is_empty()),
            });
        }
    }
    wanted.extend(paths.iter().map(|p| Wanted {
        resource: format!("path:{p}"),
        exclusive: false,
        paths: vec![p.clone()],
        label: None,
    }));
    Ok(wanted)
}

/// The shell expansion `path` holds, if any (ticket 0128): a `$` (POSIX,
/// PowerShell), a backtick (POSIX's command substitution, PowerShell's
/// escape) or cmd's `%NAME%`. Such a text is a command's word nobody
/// expanded, unless a file is really named so, which git says ([`claim`]
/// asks it, ticket 0154).
pub fn expansion_in(path: &str) -> Option<&'static str> {
    if path.contains('$') {
        return Some("`$`");
    }
    if path.contains('`') {
        return Some("a backtick");
    }
    // `%NAME%`: two `%` in one part of the path, a name between them.
    path.split(['/', '\\'])
        .any(|part| {
            let pieces: Vec<&str> = part.split('%').collect();
            pieces.len() > 2 && pieces[1..pieces.len() - 1].iter().any(|n| !n.is_empty())
        })
        .then_some("`%…%`")
}

/// The paths of `wanted`'s `path:` resources, or of claims', that hold a
/// shell expansion ([`expansion_in`]).
fn expansions<'r>(resources: impl Iterator<Item = &'r str>) -> BTreeSet<String> {
    resources
        .filter_map(|r| r.strip_prefix(PATH))
        .filter(|p| expansion_in(p).is_some())
        .map(str::to_owned)
        .collect()
}

/// Takes from `paths` each one git prints for `args` in `root`, given the
/// paths as literal pathspecs: `$`, a backtick and `%` are a name's own
/// characters to it, and no shell reads them. A folder's name matches no
/// file, so it is left.
fn take_named(root: &Path, args: &[&str], paths: &mut BTreeSet<String>) -> Result<(), String> {
    // Some at a time: a command line has a length limit.
    let all: Vec<String> = paths.iter().cloned().collect();
    for some in all.chunks(50) {
        let mut words = vec!["--literal-pathspecs"];
        words.extend(args);
        words.push("--");
        words.extend(some.iter().map(String::as_str));
        let out = git::run(root, &words)?;
        if !out.status.success() {
            return Err(format!(
                "`git {}` failed: {}",
                args.join(" "),
                git::reason(&out)
            ));
        }
        for name in String::from_utf8_lossy(&out.stdout).split('\0') {
            paths.remove(name.trim_start_matches('\n'));
        }
    }
    Ok(())
}

/// Takes from `paths` each one that is a file of the worktree `root`
/// (ticket 0154): in its index, on its disk (ignored or not), or in its
/// `HEAD`, as a file whose deletion is staged is.
fn take_files(root: &Path, paths: &mut BTreeSet<String>) -> Result<(), String> {
    if paths.is_empty() {
        return Ok(());
    }
    take_named(
        root,
        &["ls-files", "-z", "--cached", "--others", "--full-name"],
        paths,
    )?;
    if paths.is_empty() || git::head(root)?.is_none() {
        return Ok(());
    }
    take_named(
        root,
        &["ls-tree", "-r", "-z", "--name-only", "--full-tree", "HEAD"],
        paths,
    )
}

/// Refuses `wanted` when one of its `path:` resources holds a shell
/// expansion ([`expansion_in`]) and is no file of the worktree `root`
/// ([`take_files`]), naming the first.
fn refuse_expansions(root: &Path, wanted: &[Wanted]) -> Result<(), ClaimError> {
    let mut unknown = expansions(wanted.iter().map(|w| w.resource.as_str()));
    take_files(root, &mut unknown)?;
    let found = wanted.iter().find_map(|w| {
        let path = w.resource.strip_prefix(PATH)?;
        let what = expansion_in(path)?;
        unknown.contains(path).then_some((path, what))
    });
    match found {
        Some((path, what)) => Err(ClaimError::NotClaimed(refusal::text(&format!(
            "the path `{path}` holds {what}, and no file of this worktree is named so: \
             it reads as a shell expansion nobody expanded, and nothing is claimed.\n\
             Claim the file's real path. If the file is to have that very name, create \
             it first."
        )))),
        None => Ok(()),
    }
}

/// Takes from `paths`, those of `holder`'s stored claims, each one that is
/// or was a real file (ticket 0154): a file of `root` or of another
/// worktree of the clone, as a sub-agent's claim is its parent's while its
/// file is in its own worktree (ticket 3708), or one the history of `HEAD`
/// or of `holder` names, as a file the run's own commit deleted.
fn take_real(root: &Path, holder: &str, paths: &mut BTreeSet<String>) -> Result<(), String> {
    take_files(root, paths)?;
    if paths.is_empty() {
        return Ok(());
    }
    let listed = git::text(root, &["worktree", "list", "--porcelain"])?;
    let (worktrees, _) = shuyi_crew::announce::parse_worktrees(&listed);
    for w in worktrees.iter().map(Path::new).filter(|w| w.is_dir()) {
        take_files(w, paths)?;
    }
    if paths.is_empty() {
        return Ok(());
    }
    let mut args = vec!["log", "-z", "--format=", "--name-only", "--no-renames"];
    let branch = format!("refs/heads/{holder}");
    if git::head(root)?.is_some() {
        args.push("HEAD");
    }
    if git::has_ref(root, &branch)? {
        args.push(&branch);
    }
    if args.len() == 5 {
        // No commit yet, so no history.
        return Ok(());
    }
    take_named(root, &args, paths)
}

/// Lets go, under `lock`, of each `path:` claim of `holder` that holds a
/// shell expansion and never was a real file ([`take_real`]), which a
/// version before ticket 0128 wrote from a word nobody expanded. The
/// release is journaled and noted. A pending one, or one with a ref, is
/// another step's to remove. Where git can't say, the claims stay: the
/// next claim asks again.
fn let_go_of_expansions(
    lock: &Locked<'_>,
    root: &Path,
    writer: &Writer,
    claims: &mut crate::store::Claims,
    holder: &str,
    notes: &mut Vec<String>,
) -> Result<(), String> {
    let settled = |c: &Claim| c.branch == holder && c.pending.is_none() && c.shared.is_none();
    let mut unreal = expansions(
        claims
            .claims
            .iter()
            .filter(|c| settled(c))
            .map(|c| c.resource.as_str()),
    );
    if unreal.is_empty() || take_real(root, holder, &mut unreal).is_err() {
        return Ok(());
    }
    let stale = |c: &Claim| {
        settled(c)
            && c.resource
                .strip_prefix(PATH)
                .is_some_and(|p| unreal.contains(p))
    };
    let gone: Vec<String> = claims
        .claims
        .iter()
        .filter(|c| stale(c))
        .map(|c| c.resource.clone())
        .collect();
    if gone.is_empty() {
        return Ok(());
    }
    claims.claims.retain(|c| !stale(c));
    notes.push(format!(
        "let go of {} of `{holder}` that held a shell expansion: {}",
        count(gone.len(), "claim"),
        gone.join(", ")
    ));
    lock.append(
        Kind::Release {
            holder: holder.to_owned(),
            resources: gone,
            why: "its path held a shell expansion, so it named no file".to_owned(),
        },
        writer,
    )?;
    lock.write_claims(claims)
}

/// What [`claim`] did.
#[derive(Debug, Default)]
pub struct Claimed {
    /// The resources newly claimed.
    pub new: Vec<String>,
    /// Warnings: a ref left local only, a run let go.
    pub notes: Vec<String>,
}

/// A resource a write needs that another run holds: one line of a
/// refusal.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Held {
    /// The resource's id.
    pub resource: String,
    /// The paths of this write that fall in it.
    pub paths: Vec<String>,
    /// Its plain name for the user, from the `resources` command, if any.
    pub label: Option<String>,
    /// The holder's branch, when it can be read.
    pub branch: Option<String>,
    /// Whether the holder's claim is exclusive (ticket 0044's JSON).
    pub exclusive: bool,
    /// How it is held: one wording case each.
    pub how: How,
    /// For a holder in this clone, why its liveness can't be read (a git
    /// probe that failed, ticket 0013); `None` when it is live.
    pub unread: Option<String>,
    /// The item of the holder's open start, from this clone's journal or
    /// its claim ref's `Item:` line, when known (ticket 0016).
    pub holder_item: Option<String>,
    /// For a holder in another clone, its ref and the commit it is at
    /// (ticket 0016).
    pub on_origin: Option<RefAt>,
}

/// How a [`Held`] resource is held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum How {
    /// The holder's claim is exclusive. It is in this clone, so live: the
    /// sweep has let go of every run whose branch or worktree is gone.
    Exclusive {
        /// The holder's worktree.
        worktree: String,
    },
    /// The holder's claim isn't exclusive, but this write needs the
    /// resource exclusively.
    ThisWriteNeedsIt {
        /// The holder's worktree.
        worktree: String,
    },
    /// The holder's claim is pending: its ref's push to `origin` is in
    /// flight, and it holds until that is done (ticket 0059).
    Pending {
        /// The holder's worktree.
        worktree: String,
    },
    /// An exclusive `path:` claim, which only an older version made.
    OlderPathClaim {
        /// The holder's worktree.
        worktree: String,
    },
    /// Its ref on `origin`, pushed by another clone, whose run's liveness
    /// can't be read here.
    OtherClone {
        /// The ref.
        name: String,
    },
}

impl How {
    /// The holder's worktree, for a holder in this clone.
    fn worktree(&self) -> Option<&str> {
        match self {
            How::Exclusive { worktree }
            | How::ThisWriteNeedsIt { worktree }
            | How::Pending { worktree }
            | How::OlderPathClaim { worktree } => Some(worktree),
            How::OtherClone { .. } => None,
        }
    }
}

/// Whether the run on `branch`, in `worktree`, is gone: `Ok(Some)` with
/// what is gone, `Ok(None)` while its branch and its worktree both exist,
/// or an error when git or the file system can't say (ticket 0013), which
/// counts as live.
pub fn gone(root: &Path, branch: &str, worktree: &str) -> Result<Option<String>, String> {
    gone_in(&Refs::default(), root, branch, worktree)
}

/// [`gone`], the branch looked for in `refs` first.
fn gone_in(
    refs: &Refs,
    root: &Path,
    branch: &str,
    worktree: &str,
) -> Result<Option<String>, String> {
    // Its chat hasn't said yet where the app put it (ticket 0097).
    if crate::adopt::awaits(branch) {
        return Ok(None);
    }
    if !refs.has_branch(root, branch)? {
        return Ok(Some(format!("branch `{branch}` is gone")));
    }
    match Path::new(worktree).try_exists() {
        Ok(true) => Ok(None),
        Ok(false) => Ok(Some(format!("worktree {worktree} is gone"))),
        Err(e) => Err(format!("worktree {worktree} can't be checked: {e}")),
    }
}

/// Why a run this clone sees counts as live.
const LIVE: &str = "a live run: its branch and its worktree exist";

impl Held {
    /// Its line in the agent's refusal.
    pub fn line(&self) -> String {
        let r = &self.resource;
        let paths = if self.paths.is_empty() {
            String::new()
        } else {
            format!(" ({})", self.paths.join(", "))
        };
        let b = self.branch.as_deref().unwrap_or("unknown");
        let state = self.unread.as_ref().map_or_else(
            || LIVE.to_owned(),
            |why| format!("a run whose liveness can't be read here ({why})"),
        );
        match &self.how {
            How::Exclusive { worktree } => format!(
                "  {r}{paths} is held exclusively by branch `{b}` (worktree {worktree}), {state}"
            ),
            How::ThisWriteNeedsIt { worktree } => format!(
                "  {r}{paths} is held by branch `{b}` (worktree {worktree}); this write needs it \
                 exclusively; `{b}` is {state}"
            ),
            How::Pending { worktree } => format!(
                "  {r}{paths} is being claimed by branch `{b}` (worktree {worktree}), its push \
                 to {} in flight: it holds until that is done; `{b}` is {state}",
                refs::REMOTE
            ),
            How::OlderPathClaim { worktree } => format!(
                "  {r} is held exclusively by branch `{b}` (worktree {worktree}), a claim only an \
                 older shuyi-crew made: no claim is taken until it lets go; `{b}` is {state}"
            ),
            How::OtherClone { name } => format!(
                "  {r}{paths} is held exclusively by branch `{b}` in another clone ({name} on {}): \
                 its liveness can't be read here",
                refs::REMOTE
            ),
        }
    }

    /// The user's text: one calm sentence in plain words, with no id,
    /// branch, path or hold code in it. `me` names the refused work and
    /// `them` the holder's (the groups the conductor put them in, or
    /// their items' titles); the resource is named by its `label`.
    pub fn user_text(&self, me: Option<&str>, them: Option<&str>) -> String {
        let me = me.map_or_else(|| "This piece of work".to_owned(), capitalized);
        let them = them.unwrap_or("another piece of work");
        let what = self
            .label
            .as_deref()
            .unwrap_or("a part of the project they share");
        let said = match self.how {
            How::Exclusive { .. } | How::Pending { .. } => {
                format!("{me} is waiting for {them} to finish with {what}.")
            }
            How::ThisWriteNeedsIt { .. } => format!(
                "{me} needs {what} to itself, so it is waiting for {them} to finish with it."
            ),
            How::OlderPathClaim { .. } => {
                format!("{me} is waiting for {them} to let go of {what}.")
            }
            How::OtherClone { .. } => {
                format!("{me} is waiting for work on another computer to finish with {what}.")
            }
        };
        format!("{said} Nothing for you to do.")
    }
}

fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

/// The safe next steps a refused agent has, none of them freeing another
/// run's claims.
const NEXT_STEPS: &str = "\
This is not a question for the user. Your next steps:
  1. go on with what doesn't need it, and commit as you work: no commit is refused for another run's claim, only the landing waits for that run's;
  2. if the two edits can stand side by side, agree on them with that run and ask it to share: it runs `shuyi-crew claim --share <resource> --with <your item> --ack R<n>`;
  3. if your item can't go on without it, report a blocking problem: `shuyi-crew problem <item> --kind other --what <text> --blocking --ack R<n>`;
  4. or wait for that run to land, then try again.";

/// The agent's text of a claim refused on `held`: each line, then
/// `notes` (the sweep's), `release --holder` only for a run the user says
/// is abandoned, and the next steps last, so its last line names the
/// recovery (ticket 0029). It never offers `--force`: the pre-commit hook
/// shows it to unattended workers.
pub fn refusal(held: &[Held], notes: &[String]) -> String {
    let lines: Vec<String> = held.iter().map(Held::line).collect();
    let notes: String = notes.iter().flat_map(|n| [n.as_str(), "\n"]).collect();
    refusal::text(&format!(
        "this write needs what another run holds:\n{}\n{notes}\
         `shuyi-crew release --holder <branch>` is only for a run the user says is abandoned.\n\
         {NEXT_STEPS}",
        lines.join("\n")
    ))
}

/// Why [`claim`] claimed nothing.
#[derive(Debug)]
pub enum ClaimError {
    /// Another run holds what the write needs: each resource it holds, and
    /// the agent's text ([`refusal`]'s).
    Refused {
        /// What another run holds.
        held: Vec<Held>,
        /// The agent's text, a refusal.
        text: String,
        /// Those of `held` no open `refused` event named before.
        fresh: Vec<Held>,
        /// What was journaled of it, a line a holder.
        recorded: Vec<String>,
        /// The call's warnings, which `text` holds too.
        notes: Vec<String>,
    },
    /// Nothing was claimed, and whether the write may go on is unknown or
    /// no: a push that timed out, a pending claim that never finished, or a
    /// release while it pushed. Its text ends on the recovery; a refusal
    /// keeps its code, a timeout is an error (ticket 0062). The commit it
    /// guards is refused (ticket 0044).
    NotClaimed(String),
    /// Anything else: its text.
    Other(String),
}

impl From<String> for ClaimError {
    fn from(e: String) -> Self {
        Self::Other(e)
    }
}

impl ClaimError {
    /// Its text, as the CLI prints it.
    pub fn text(self) -> String {
        match self {
            Self::Refused { text, .. } | Self::NotClaimed(text) | Self::Other(text) => text,
        }
    }
}

/// Claims `wanted` for `branch`, whose worktree is `worktree`, after
/// letting go of runs that are gone. Refused, claiming nothing, when
/// another run holds a wanted resource that is exclusive: the error is
/// [`ClaimError::Refused`], its text [`refusal`]'s.
///
/// The store's lock is never held through a network call (ticket 0059).
/// Under it, the claim checks the local claims and records each new
/// resource as pending for its holder, so a claim of the same resource in
/// another worktree of the clone is refused, naming it. Without it, the
/// refs are pushed. Under it again, the pending claims are made held, or
/// removed when another clone holds one or a push timed out. A claim
/// that needs no network call is one step under the lock, as before.
pub fn claim(
    store: &Store,
    root: &Path,
    writer: &Writer,
    worktree: &str,
    wanted: &[Wanted],
) -> Result<Claimed, ClaimError> {
    writer.on_branch()?;
    // Every writer of a claim comes through here (ticket 0128).
    refuse_expansions(root, wanted)?;
    let mut done = Claimed {
        notes: sweep(store, root, writer)?,
        ..Claimed::default()
    };
    let remote = git::has_remote(root, refs::REMOTE)?;
    let me = Pending::me(Op::Claim);
    let since = Instant::now();
    let first = loop {
        let lock = store.lock()?;
        match first_phase(&lock, root, writer, worktree, wanted, remote, me, &mut done)? {
            First::Wait(c) => {
                drop(lock);
                let secs = deadline::get().lock_wait;
                if since.elapsed() >= Duration::from_secs(secs) {
                    return Err(ClaimError::NotClaimed(refusal::text(&format!(
                        "{} is pending for `{}` in process {}, which hasn't finished with \
                         it in {secs}s: nothing is claimed.\nTry again.",
                        c.resource,
                        c.branch,
                        c.pending.map_or(0, |p| p.pid)
                    ))));
                }
                std::thread::sleep(Duration::from_millis(100));
            }
            First::Done => return Ok(done),
            First::Push(first) => break first,
        }
    };

    let pushed = push_refs(root, &first, &mut done.notes);

    let lock = store.lock()?;
    let mut claims = lock.claims()?;
    let ours = |c: &Claim| c.branch == first.holder && c.pending == Some(me);
    let pushed = match pushed {
        Pushed::Won(pushed) => pushed,
        Pushed::Lost(lost, left) => {
            claims.claims.retain(|c| !ours(c));
            lock.write_claims(&claims)?;
            return Err(refused_on_origin(
                &lock, writer, &first, lost, &left, &done,
            )?);
        }
        Pushed::TimedOut(why) => {
            claims.claims.retain(|c| !ours(c));
            lock.write_claims(&claims)?;
            return Err(ClaimError::NotClaimed(claim_timed_out(&why, &done.notes)));
        }
    };
    if claims.claims.iter().filter(|c| ours(c)).count() != first.new.len() {
        // A release let go of some of them while the push ran: the claim
        // can't say it holds what it was told to let go of.
        claims.claims.retain(|c| !ours(c));
        lock.write_claims(&claims)?;
        drop(lock);
        take_back_noting(root, &pushed.created, &mut done.notes);
        let notes: String = done.notes.iter().flat_map(|n| [n.as_str(), "\n"]).collect();
        return Err(ClaimError::NotClaimed(refusal::text(&format!(
            "`{}`'s claims were released while this claim pushed its refs: nothing is \
             claimed.\n{notes}Try again.",
            first.holder
        ))));
    }
    let mut shared = pushed.shared;
    if !first.new.is_empty() {
        let event = lock.append(
            Kind::Claim {
                resources: first.new.clone(),
            },
            writer,
        )?;
        for c in claims.claims.iter_mut().filter(|c| ours(c)) {
            c.pending = None;
            c.event.clone_from(&event.id);
            if let Some(r) = shared.remove(&c.resource) {
                c.shared = Some(r);
            }
        }
        done.new.clone_from(&first.new);
    }
    for (name, commit, again) in pushed.again {
        let held = claims.claims.iter_mut().find(|c| {
            c.branch == first.holder
                && c.pending.is_none()
                && c.shared
                    .as_ref()
                    .is_some_and(|r| r.name == name && r.commit == commit)
        });
        if let Some(c) = held {
            match again {
                Again::Pushed => {
                    if let Some(r) = c.shared.as_mut() {
                        r.pushed = true;
                    }
                }
                // Not ours on origin: nothing of it to delete there.
                Again::Lost => c.shared = None,
            }
        }
    }
    lock.write_claims(&claims)?;
    Ok(done)
}

/// What a commit's claim did ([`claim_commit`]).
#[derive(Debug, Default)]
pub struct Committed {
    /// What it claimed, and its warnings.
    pub claimed: Claimed,
    /// What other runs hold of what it writes: the branch can't land
    /// before they do.
    pub waits: Vec<Held>,
    /// Those of `waits` not said before: once per resource and holder.
    pub fresh: Vec<Held>,
    /// The agent's text of `fresh`; empty when there is none.
    pub text: String,
}

/// Claims `wanted` for a commit of `branch`, which another run's claim
/// never refuses (ticket 0151): what others hold is left out and journaled
/// as a wait, once per resource and holder, and the rest is claimed. What
/// holds then is the landing, whose own check refuses the branch while the
/// other run holds it. An error only where [`claim`] can't say what it
/// claimed.
pub fn claim_commit(
    store: &Store,
    root: &Path,
    writer: &Writer,
    worktree: &str,
    wanted: &[Wanted],
) -> Result<Committed, ClaimError> {
    let mut rest = wanted.to_vec();
    let mut done = Committed::default();
    let mut recorded = Vec::new();
    while !rest.is_empty() {
        match claim(store, root, writer, worktree, &rest) {
            Ok(claimed) => {
                done.claimed.new = claimed.new;
                done.claimed.notes.extend(claimed.notes);
                break;
            }
            Err(ClaimError::Refused {
                held,
                fresh,
                recorded: lines,
                notes,
                ..
            }) => {
                // An older version's path claim ties to no resource named
                // now, so nothing is claimed beside it.
                if held
                    .iter()
                    .any(|h| matches!(h.how, How::OlderPathClaim { .. }))
                {
                    rest.clear();
                }
                // Each refusal names one of `rest` at least, so this ends.
                rest.retain(|w| held.iter().all(|h| h.resource != w.resource));
                done.waits.extend(held);
                done.fresh.extend(fresh);
                recorded.extend(lines);
                done.claimed.notes.extend(notes);
            }
            Err(e) => return Err(e),
        }
    }
    if !done.fresh.is_empty() {
        done.text = wait_text(&done.fresh, &recorded);
    }
    Ok(done)
}

/// The agent's text of a commit that goes ahead on what other runs hold
/// (ticket 0151): each line, what was `recorded`, what the wait means, and
/// the next steps.
fn wait_text(held: &[Held], recorded: &[String]) -> String {
    let lines: Vec<String> = held.iter().map(Held::line).collect();
    let recorded: Vec<String> = recorded
        .iter()
        .map(|line| format!("Recorded: {line}."))
        .collect();
    format!(
        "the commit goes ahead, and this branch now waits: it writes what another run holds, \
         so it can't land before that run does:\n{}\n{}\n\
         This is said once. Go on and commit as you work: only the landing waits.\n\
         This is not a question for the user. Your next steps:\n  \
         1. if the two edits can stand side by side, agree on them with that run and ask it to share: it runs `shuyi-crew claim --share <resource> --with <your item> --ack R<n>`, and neither waits for the other;\n  \
         2. or, once that run has landed, merge main, then land.",
        lines.join("\n"),
        recorded.join("\n")
    )
}

/// Lets the open run of `item` in on `resource`, which this branch's run
/// holds (ticket 0151): both hold it from then on, and neither's claim
/// refuses the other. Only a run of this clone can be let in: a claim's
/// ref on `origin` names one holder. Its ref stays the sharer's; once that
/// run lets go, the other's next claim pushes its own. Returns what it
/// did, a line.
pub fn share(
    store: &Store,
    root: &Path,
    writer: &Writer,
    resource: &str,
    item: &str,
) -> Result<(String, Vec<String>), String> {
    let branch = writer.on_branch()?.to_owned();
    let notes = sweep(store, root, writer)?;
    let lock = store.lock()?;
    let events = lock.events()?;
    let holder = parent_holder(&events, &branch).map_or(branch, |(parent, _)| parent);
    let mut claims = lock.claims()?;
    let Some(mine) = claims
        .claims
        .iter()
        .find(|c| c.branch == holder && c.resource == resource)
        .cloned()
    else {
        return Err(refusal::text(&format!(
            "`{holder}` doesn't hold {resource}, and only a run that holds a resource can \
             share it: nothing is shared.\n\
             Ask the run that holds it: `shuyi-crew claim --check <path>` names it."
        )));
    };
    if mine.pending.is_some() {
        return Err(refusal::text(&format!(
            "{resource} is being claimed or released by `{holder}` now: nothing is shared.\n\
             Try again once that is done."
        )));
    }
    let open = open_starts(&events);
    let peer = open.iter().rev().find_map(|s| match &s.kind {
        Kind::Start {
            item: i,
            worktree,
            parent: None,
            ..
        } if i == item => s.branch.clone().map(|b| (b, worktree.clone())),
        _ => None,
    });
    let Some((with, worktree)) = peer else {
        return Err(refusal::text(&format!(
            "{item} has no open run in this clone: nothing is shared.\n\
             Name the item of a run that is started here: `shuyi-crew status` lists them."
        )));
    };
    if with == holder {
        return Err(refusal::text(&format!(
            "{item} is this branch's own item, which holds {resource} already: nothing is \
             shared.\nName the item of the run to let in."
        )));
    }
    let theirs = claims
        .claims
        .iter()
        .position(|c| c.branch == with && c.resource == resource);
    if theirs.is_some() && Shares::of(&events).both(resource, &holder, &with) {
        return Ok((
            format!("{resource} is shared with {item} (branch `{with}`) already"),
            notes,
        ));
    }
    let event = lock.append(
        Kind::Share {
            resources: vec![resource.to_owned()],
            holder,
            with: with.clone(),
            with_item: item.to_owned(),
        },
        writer,
    )?;
    match theirs {
        Some(at) => claims.claims[at].exclusive |= mine.exclusive,
        None => claims.claims.push(Claim {
            resource: resource.to_owned(),
            exclusive: mine.exclusive,
            branch: with.clone(),
            worktree,
            event: event.id.clone(),
            shared: None,
            pending: None,
        }),
    }
    lock.write_claims(&claims)?;
    Ok((
        format!(
            "shared {resource} with {item} (branch `{with}`, {}): both hold it, and the \
             second to land merges main first",
            event.id
        ),
        notes,
    ))
}

/// The refusal of a claim another clone's ref refused, under `lock`: its
/// `refused` event journaled, and the refs its rollback left on `origin`
/// named (ticket 0016).
fn refused_on_origin(
    lock: &Locked<'_>,
    writer: &Writer,
    first: &ToPush,
    held: Held,
    left: &[Left],
    done: &Claimed,
) -> Result<ClaimError, String> {
    let held = vec![held];
    let journaled = journal_refusals(lock, writer, &lock.events()?, first.item.as_deref(), &held);
    let text = refused(&held, &journaled.lines, left, &first.holder, &done.notes);
    Ok(ClaimError::Refused {
        held,
        text,
        fresh: journaled.fresh,
        recorded: journaled.lines,
        notes: done.notes.clone(),
    })
}

/// What a claim's first step under the lock left to do.
enum First {
    /// The claim is done (refused, or claimed with no network call).
    Done,
    /// A resource it wants is pending for its own holder in another
    /// process (a sub-agent's claim and its parent's): it waits for it.
    Wait(Claim),
    /// Its refs to push, its new claims recorded as pending.
    Push(ToPush),
}

/// What a claim pushes outside the lock.
struct ToPush {
    /// The holder: the branch, or its parent's (ticket 3708).
    holder: String,
    /// The item of the holder's open start, which its refs name (ticket
    /// 0016).
    item: Option<String>,
    /// The resources newly claimed, pending.
    new: Vec<String>,
    /// Each new exclusive resource's ref: the resource, its paths and
    /// label, and the ref it pushes.
    refs: Vec<(Wanted, SharedRef)>,
    /// Each of the holder's held claims whose ref is local only, pushed
    /// again: its resource and its ref.
    again: Vec<(String, SharedRef)>,
}

/// The claim's first step, under `lock`: the claims of other runs are
/// checked, and the new ones written, pending when a push is to follow.
#[expect(
    clippy::too_many_arguments,
    reason = "one step of `claim`, which hands it its own state"
)]
fn first_phase(
    lock: &Locked<'_>,
    root: &Path,
    writer: &Writer,
    worktree: &str,
    wanted: &[Wanted],
    remote: bool,
    me: Pending,
    done: &mut Claimed,
) -> Result<First, ClaimError> {
    let branch = writer.on_branch()?.to_owned();
    let events = lock.events()?;
    // A sub-agent's branch claims as its parent (ticket 3708): one holder.
    let (holder, worktree) = match parent_holder(&events, &branch) {
        Some((parent, at)) => (parent, at),
        None => (branch, worktree.to_owned()),
    };
    let open = open_starts(&events);
    let item = open_item(&open, &holder).cloned();
    let mut claims = lock.claims()?;
    let_go_of_expansions(lock, root, writer, &mut claims, &holder, &mut done.notes)?;

    let shares = Shares::of(&events);
    let mut refusals = held_elsewhere(&claims.claims, wanted, &holder, &shares);
    for h in &mut refusals {
        h.holder_item = h
            .branch
            .as_deref()
            .and_then(|b| open_item(&open, b))
            .cloned();
        if let (Some(b), Some(worktree)) = (&h.branch, h.how.worktree()) {
            h.unread = match gone(root, b, worktree) {
                Ok(None) => None,
                Ok(Some(why)) | Err(why) => Some(why),
            };
        }
    }
    if !refusals.is_empty() {
        let journaled = journal_refusals(lock, writer, &events, item.as_deref(), &refusals);
        let text = refused(&refusals, &journaled.lines, &[], &holder, &done.notes);
        return Err(ClaimError::Refused {
            held: refusals,
            text,
            fresh: journaled.fresh,
            recorded: journaled.lines,
            notes: std::mem::take(&mut done.notes),
        });
    }
    if let Some(c) = claims.claims.iter().find(|c| {
        c.branch == holder && c.pending.is_some() && wanted.iter().any(|w| w.resource == c.resource)
    }) {
        return Ok(First::Wait(c.clone()));
    }

    let new: Vec<&Wanted> = wanted
        .iter()
        .filter(|w| {
            !claims
                .claims
                .iter()
                .any(|c| c.resource == w.resource && c.branch == holder)
        })
        .collect();
    let (refs, again) = if remote {
        refs_to_push(root, &mut claims.claims, &new, &holder, item.as_deref())?
    } else {
        (Vec::new(), Vec::new())
    };
    let push = !refs.is_empty() || !again.is_empty();

    let resources: Vec<String> = new.iter().map(|w| w.resource.clone()).collect();
    let event = if push || new.is_empty() {
        None
    } else {
        Some(
            lock.append(
                Kind::Claim {
                    resources: resources.clone(),
                },
                writer,
            )?
            .id,
        )
    };
    for w in &new {
        claims.claims.push(Claim {
            resource: w.resource.clone(),
            exclusive: w.exclusive,
            branch: holder.clone(),
            worktree: worktree.clone(),
            event: event.clone().unwrap_or_default(),
            shared: refs
                .iter()
                .find(|(r, _)| r.resource == w.resource)
                .map(|(_, r)| r.clone()),
            pending: push.then_some(me),
        });
    }
    lock.write_claims(&claims)?;
    if !push {
        done.new = resources;
        return Ok(First::Done);
    }
    Ok(First::Push(ToPush {
        holder,
        item,
        new: resources,
        refs,
        again,
    }))
}

/// The refs a claim of `new` for `holder` pushes: a ref made for each
/// exclusive one, and each of the holder's held `claims` whose ref is
/// local only; an exclusive claim taken while the clone had no `origin`
/// gets its ref now, unless a run it shares the resource with has one,
/// which speaks for both (ticket 0151). Each names `item`, the run's
/// (ticket 0016).
#[expect(
    clippy::type_complexity,
    reason = "the two lists of `ToPush`, which this fills"
)]
fn refs_to_push(
    root: &Path,
    claims: &mut [Claim],
    new: &[&Wanted],
    holder: &str,
    item: Option<&str>,
) -> Result<(Vec<(Wanted, SharedRef)>, Vec<(String, SharedRef)>), String> {
    let mut refs = Vec::new();
    for w in new.iter().filter(|w| w.exclusive) {
        let name = refs::name(&w.resource);
        let commit = refs::commit_for(root, &name, &w.resource, holder, item)?;
        refs.push((
            (*w).clone(),
            SharedRef {
                name,
                commit,
                pushed: false,
            },
        ));
    }
    let sharers: BTreeSet<String> = claims
        .iter()
        .filter(|c| c.branch != holder && c.shared.is_some())
        .map(|c| c.resource.clone())
        .collect();
    let mut again = Vec::new();
    for c in claims
        .iter_mut()
        .filter(|c| c.branch == holder && c.pending.is_none())
    {
        if c.shared.is_none()
            && c.exclusive
            && !c.resource.starts_with(PATH)
            && !sharers.contains(&c.resource)
        {
            let name = refs::name(&c.resource);
            let commit = refs::commit_for(root, &name, &c.resource, holder, item)?;
            c.shared = Some(SharedRef {
                name,
                commit,
                pushed: false,
            });
        }
        if let Some(r) = c.shared.as_ref().filter(|r| !r.pushed) {
            again.push((c.resource.clone(), r.clone()));
        }
    }
    Ok((refs, again))
}

/// What another branch than `branch` holds of `wanted`: each resource it
/// holds when its claim or this write is exclusive; and each `path:`
/// resource it holds exclusively, which only an older version could claim
/// (the project's `resources` command may since name that resource
/// otherwise, so no id here ties the two): until it lets go, no claim is
/// taken. What `shares` says both hold is no hold of the other's (ticket
/// 0151).
fn held_elsewhere(claims: &[Claim], wanted: &[Wanted], branch: &str, shares: &Shares) -> Vec<Held> {
    let mut held: Vec<Held> = claims
        .iter()
        .filter(|c| c.branch != branch && c.exclusive && c.resource.starts_with(PATH))
        .map(|c| Held {
            resource: c.resource.clone(),
            paths: Vec::new(),
            label: None,
            branch: Some(c.branch.clone()),
            exclusive: true,
            how: How::OlderPathClaim {
                worktree: c.worktree.clone(),
            },
            unread: None,
            holder_item: None,
            on_origin: None,
        })
        .collect();
    for w in wanted {
        for c in claims.iter().filter(|c| c.resource == w.resource) {
            if c.branch != branch
                && (c.exclusive || w.exclusive)
                && !shares.both(&w.resource, branch, &c.branch)
            {
                let worktree = c.worktree.clone();
                held.push(Held {
                    resource: w.resource.clone(),
                    paths: w.paths.clone(),
                    label: w.label.clone(),
                    branch: Some(c.branch.clone()),
                    exclusive: c.exclusive,
                    how: if c.pending.is_some_and(|p| p.op == Op::Claim) {
                        How::Pending { worktree }
                    } else if c.exclusive {
                        How::Exclusive { worktree }
                    } else {
                        How::ThisWriteNeedsIt { worktree }
                    },
                    unread: None,
                    holder_item: None,
                    on_origin: None,
                });
            }
        }
    }
    held
}

/// Every resource id that names a path starts with this.
const PATH: &str = "path:";

/// How a claim's pushes went.
enum Pushed {
    /// Every new ref is `origin`'s now, or local only with a note.
    Won(Won),
    /// Another clone holds one: the refs this claim made are taken back,
    /// with those it couldn't take back (ticket 0016).
    Lost(Held, Vec<Left>),
    /// A push timed out (ticket 0024): the refs this claim made are taken
    /// back, its own with them.
    TimedOut(String),
}

/// The refs of a claim that won.
struct Won {
    /// Each new exclusive resource's ref.
    shared: BTreeMap<String, SharedRef>,
    /// The refs it pushed itself, each with its commit and its resource.
    created: Vec<(String, String, String)>,
    /// Each ref pushed again: its name, its commit, and how it went.
    again: Vec<(String, String, Again)>,
}

/// How a ref pushed again went.
enum Again {
    /// `origin` has it.
    Pushed,
    /// Another clone holds it now.
    Lost,
}

/// Pushes the refs of `first`, with no lock held: a ref for each new
/// exclusive resource, then each held one that is local only. When
/// another clone holds a new one, or a push timed out, the refs this call
/// made are taken back, so a refusal claims nothing. A push that can't
/// reach the remote leaves the ref local only, with a note (ticket 0024).
fn push_refs(root: &Path, first: &ToPush, notes: &mut Vec<String>) -> Pushed {
    let mut won = Won {
        shared: BTreeMap::new(),
        created: Vec::new(),
        again: Vec::new(),
    };
    let mut failed = None;
    for (w, r) in &first.refs {
        let pushed = match refs::create(root, &r.name, &r.commit) {
            Ok(()) => {
                won.created
                    .push((r.name.clone(), r.commit.clone(), w.resource.clone()));
                true
            }
            Err(NotCreated::Lost { commit: theirs }) => {
                let claim = refs::claim_of(root, &r.name, &theirs);
                match claim {
                    // Ours, from another clone of the same branch.
                    Some((h, _)) if h == first.holder => {
                        let ours = SharedRef {
                            name: r.name.clone(),
                            commit: theirs,
                            pushed: true,
                        };
                        won.shared.insert(w.resource.clone(), ours);
                        continue;
                    }
                    claim => {
                        let (h, holder_item) = claim.unzip();
                        failed = Some(Pushed::Lost(
                            Held {
                                resource: w.resource.clone(),
                                paths: w.paths.clone(),
                                label: w.label.clone(),
                                branch: h,
                                exclusive: true,
                                how: How::OtherClone {
                                    name: r.name.clone(),
                                },
                                unread: None,
                                holder_item: holder_item.flatten(),
                                on_origin: Some(RefAt {
                                    name: r.name.clone(),
                                    commit: theirs,
                                }),
                            },
                            Vec::new(),
                        ));
                        break;
                    }
                }
            }
            // A push that timed out may have reached the remote or not:
            // git can't answer, so nothing is claimed (ticket 0024), and
            // its ref is taken back too, leased on our own commit, in case
            // it did.
            Err(NotCreated::Refused(why)) if deadline::is_timed_out(&why) => {
                won.created
                    .push((r.name.clone(), r.commit.clone(), w.resource.clone()));
                failed = Some(Pushed::TimedOut(why));
                break;
            }
            Err(NotCreated::Refused(why)) => {
                notes.push(format!(
                    "warning: {} is claimed in this clone only: {} couldn't be pushed to {} ({why}); the next claim tries again",
                    w.resource,
                    r.name,
                    refs::REMOTE
                ));
                false
            }
        };
        won.shared.insert(
            w.resource.clone(),
            SharedRef {
                pushed,
                ..r.clone()
            },
        );
    }
    if failed.is_none() {
        failed = push_again(root, &first.again, &mut won, notes);
    }
    match failed {
        None => Pushed::Won(won),
        // What the rollback couldn't take back, the refusal names (ticket
        // 0016).
        Some(Pushed::Lost(held, _)) => Pushed::Lost(held, take_back(root, &won.created)),
        Some(failed) => {
            take_back_noting(root, &won.created, notes);
            failed
        }
    }
}

/// Pushes again each of `again`, a held claim's ref that is local only,
/// noting how it went in `won`. A push that fails again is noted; one that
/// timed out refuses the claim (ticket 0024).
fn push_again(
    root: &Path,
    again: &[(String, SharedRef)],
    won: &mut Won,
    notes: &mut Vec<String>,
) -> Option<Pushed> {
    for (resource, r) in again {
        match refs::create(root, &r.name, &r.commit) {
            Ok(()) => won
                .again
                .push((r.name.clone(), r.commit.clone(), Again::Pushed)),
            Err(NotCreated::Lost { .. }) => {
                notes.push(format!(
                    "warning: {} was claimed here while {} was out of reach, and another clone holds it now",
                    resource,
                    refs::REMOTE
                ));
                won.again
                    .push((r.name.clone(), r.commit.clone(), Again::Lost));
            }
            Err(NotCreated::Refused(why)) if deadline::is_timed_out(&why) => {
                return Some(Pushed::TimedOut(why));
            }
            Err(NotCreated::Refused(why)) => notes.push(format!(
                "warning: {} is still claimed in this clone only: {} couldn't be pushed to {} ({why}); the next claim tries again",
                resource,
                r.name,
                refs::REMOTE
            )),
        }
    }
    None
}

/// [`take_back`], each ref it couldn't delete a warning in `notes`.
fn take_back_noting(root: &Path, created: &[(String, String, String)], notes: &mut Vec<String>) {
    notes.extend(
        take_back(root, created)
            .into_iter()
            .map(|l| format!("warning: {}", l.why)),
    );
}

/// Deletes each of `created` from `origin`, leased on its own commit:
/// those it couldn't delete, each with why (its text names the ref).
fn take_back(root: &Path, created: &[(String, String, String)]) -> Vec<Left> {
    created
        .iter()
        .filter_map(|(name, commit, resource)| {
            refs::delete(root, name, commit).err().map(|why| Left {
                name: name.clone(),
                resource: resource.clone(),
                why,
            })
        })
        .collect()
}

/// A ref this call pushed that its rollback couldn't delete.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Left {
    /// The ref.
    name: String,
    /// Its resource.
    resource: String,
    /// Why it wasn't deleted.
    why: String,
}

/// What [`journal_refusals`] did.
struct Journaled {
    /// A line a holder.
    lines: Vec<String>,
    /// Each held resource no open event named before.
    fresh: Vec<Held>,
}

/// The `refused` events of `held`, one per holder (ticket 0016), for each
/// the line that names it: journaled now, or, when an open one of this
/// writer's branch already names the holder and every resource (and, in
/// another clone, the same ref at the same commit), that one, and nothing
/// written. A holder whose branch can't be read is journaled under none.
fn journal_refusals(
    lock: &Locked<'_>,
    writer: &Writer,
    events: &[Event],
    item: Option<&str>,
    held: &[Held],
) -> Journaled {
    let mut holders: BTreeMap<&str, Vec<&Held>> = BTreeMap::new();
    let mut lines = Vec::new();
    let mut said_now: Vec<Held> = Vec::new();
    for h in held {
        if let Some(b) = h.branch.as_deref() {
            holders.entry(b).or_default().push(h);
        } else {
            said_now.push(h.clone());
            lines.push(format!(
                "not journaled: the holder of {} names no branch that can be read",
                h.resource
            ));
        }
    }
    let open = open_refusals(events);
    for (holder, held) in holders {
        let holder_item = held.iter().find_map(|h| h.holder_item.clone());
        let covered = |h: &Held| {
            open.iter().find(|e| {
                e.branch == writer.branch
                    && matches!(&e.kind, Kind::Refused { resources, holder_branch, refs, .. }
                        if holder_branch == holder
                            && resources.contains(&h.resource)
                            && h.on_origin.as_ref().is_none_or(|at| refs.contains(at)))
            })
        };
        let fresh: Vec<&Held> = held
            .iter()
            .copied()
            .filter(|h| covered(h).is_none())
            .collect();
        let edge = edge_line(holder, holder_item.as_deref(), item);
        if fresh.is_empty() {
            let ids: BTreeSet<&str> = held
                .iter()
                .filter_map(|h| covered(h).map(|e| e.id.as_str()))
                .collect();
            let ids: Vec<&str> = ids.into_iter().collect();
            lines.push(format!("already journaled as {}: {edge}", ids.join(", ")));
            continue;
        }
        said_now.extend(fresh.iter().map(|h| (*h).clone()));
        let mut resources: Vec<String> = fresh.iter().map(|h| h.resource.clone()).collect();
        resources.dedup();
        let refs: Vec<RefAt> = fresh.iter().filter_map(|h| h.on_origin.clone()).collect();
        let kind = Kind::Refused {
            resources,
            holder_branch: holder.to_owned(),
            holder_item,
            refs,
        };
        lines.push(match lock.append(kind, writer) {
            Ok(event) => format!("journaled {}: {edge}", event.id),
            Err(e) => format!("not journaled ({e}): {edge}"),
        });
    }
    Journaled {
        lines,
        fresh: said_now,
    }
}

/// What `plan` reads of a refusal by `holder`: the edge from its item to
/// this run's, or why it draws none.
pub fn edge_line(holder: &str, holder_item: Option<&str>, item: Option<&str>) -> String {
    match (holder_item, item) {
        (Some(on), Some(item)) if on != item => {
            format!("`plan` has the edge {on} → {item}: {item} waits for {on} (branch `{holder}`)")
        }
        (_, None) => {
            format!("this branch has no open start, so `plan` draws no edge from branch `{holder}`")
        }
        (Some(_), Some(item)) => format!(
            "branch `{holder}` works {item} too, so `plan` holds {item} naming that branch, \
             with no edge"
        ),
        (None, Some(item)) => format!(
            "branch `{holder}`'s item isn't known here, so `plan` holds {item} naming that \
             branch, with no edge"
        ),
    }
}

/// The error of a claim of `branch` refused on `held`: [`refusal`]'s
/// text, its notes first what was journaled, then each ref the rollback
/// left on `origin` and how it goes, then the call's notes (ticket 0016),
/// so the next steps stay its last lines (ticket 0029). It never offers
/// `--force` (ticket 0015).
fn refused(
    held: &[Held],
    journaled: &[String],
    left: &[Left],
    branch: &str,
    notes: &[String],
) -> String {
    let mut said: Vec<String> = journaled
        .iter()
        .map(|line| format!("Recorded: {line}."))
        .collect();
    said.extend(left.iter().map(|l| {
        format!(
            "Left on {}: {} ({}), which this call pushed and couldn't take back ({}). \
             It names branch `{branch}`, so this branch's next claim of {} takes it as \
             its claim, and its release deletes it; if this branch never claims {} \
             again, the ref outlives the run and needs the user's release of branch \
             `{branch}`.",
            refs::REMOTE,
            l.name,
            l.resource,
            l.why,
            l.resource,
            l.resource
        )
    }));
    said.extend(notes.iter().cloned());
    refusal(held, &said)
}

/// The error of a claim a network call of which timed out (`why`):
/// whether `origin` took its ref is unknown, so nothing is claimed and the
/// commit is refused (ticket 0024). It is an error, not a refusal
/// (ticket 0062): `notes` are said, then the recovery on the last line.
fn claim_timed_out(why: &str, notes: &[String]) -> String {
    let mut text = format!(
        "{why}. {} didn't answer in time, so whether it holds the claim is \
         unknown: nothing is claimed, and the commit is refused.",
        refs::REMOTE
    );
    for n in notes {
        text.push('\n');
        text.push_str(n);
    }
    text.push_str("\nTry again once ");
    text.push_str(refs::REMOTE);
    text.push_str(" answers.");
    text
}

/// A claim ref on `origin`, and the branch its commit names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OriginRef {
    /// The ref's full name.
    pub name: String,
    /// The commit it points at.
    pub commit: String,
    /// The branch its commit names, if it can be read.
    pub holder: Option<String>,
}

/// Every claim ref on `origin`; none when the clone has no `origin`.
pub fn origin_refs(root: &Path) -> Result<Vec<OriginRef>, String> {
    if !git::has_remote(root, refs::REMOTE)? {
        return Ok(Vec::new());
    }
    Ok(refs::list(root, &format!("{}*", refs::PREFIX))?
        .into_iter()
        .map(|(name, commit)| OriginRef {
            holder: refs::holder(root, &name, &commit),
            name,
            commit,
        })
        .collect())
}

/// What [`release`] let go of.
#[derive(Debug, Default)]
pub struct Freed {
    /// The claims released in this clone.
    pub claims: usize,
    /// The refs deleted on `origin`.
    pub refs: usize,
    /// The claims kept because another process is claiming or releasing
    /// them now (ticket 0059).
    pub kept: usize,
    /// For a run that is gone: whether it was let go of, no claim of it
    /// left and its open starts closed.
    pub let_go: bool,
    /// Warnings.
    pub notes: Vec<String>,
}

/// Which of a holder's claims a release takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pick {
    /// Every one.
    All,
    /// Each pending one whose process is gone.
    DeadPending,
    /// Every one, only while the holder is [`landed`], read again under the
    /// lock that marks them: a run started on the branch since keeps its
    /// own (ticket 0134). A ref `origin` still has keeps its claim, so the
    /// next call tries it again.
    Landed,
}

/// Lets go of every claim of `holder`, deleting its refs on `origin`, and
/// journals why when it freed something. A ref the claim recorded as not
/// pushed is deleted too when `origin` has it at our own commit (a push
/// whose acknowledgement was lost): the lease on our commit makes that
/// safe. Each of `on_origin` that names `holder`, for a holder in another
/// clone, is deleted too. A delete that timed out is an error, and nothing
/// is released (ticket 0024); one deleted before it stays deleted, and the
/// next release's lease on it says so in a warning. A claim another
/// process is claiming or releasing now is kept, and counted.
pub fn release(
    store: &Store,
    root: &Path,
    writer: &Writer,
    holder: &str,
    why: &str,
    on_origin: &[OriginRef],
) -> Result<Freed, String> {
    release_where(
        store,
        root,
        writer,
        holder,
        why,
        on_origin,
        Pick::All,
        false,
    )
}

/// [`release`] of `holder`'s claims that `pick` takes, in three steps so
/// that no network call holds the store's lock (ticket 0059): under the
/// lock, the claims are marked pending release, so they hold until they
/// are gone and no other release takes them; without it, their refs are
/// deleted on `origin`; under it again, they are removed and the release
/// journaled, or, when a delete timed out, held again as they were. When
/// `gone` (the sweep's run that is gone), the run's open starts are closed
/// once it holds no claim, in that last step.
#[expect(
    clippy::too_many_arguments,
    reason = "the one release every caller shares"
)]
fn release_where(
    store: &Store,
    root: &Path,
    writer: &Writer,
    holder: &str,
    why: &str,
    on_origin: &[OriginRef],
    pick: Pick,
    gone: bool,
) -> Result<Freed, String> {
    let me = Pending::me(Op::Release);
    let mut freed = Freed::default();
    // Each claim marked, with its state before.
    let mut was: Vec<(String, Option<Pending>)> = Vec::new();
    let mut doomed: Vec<SharedRef> = Vec::new();
    {
        let lock = store.lock()?;
        if pick == Pick::Landed && !landed(&lock.events()?).contains(holder) {
            return Ok(freed);
        }
        let mut claims = lock.claims()?;
        for c in claims.claims.iter_mut().filter(|c| c.branch == holder) {
            let take = match c.pending {
                Some(p) if p.alive() => {
                    freed.kept += 1;
                    false
                }
                p => pick != Pick::DeadPending || p.is_some(),
            };
            if take {
                was.push((c.resource.clone(), c.pending));
                doomed.extend(c.shared.clone());
                c.pending = Some(me);
            }
        }
        if !was.is_empty() {
            lock.write_claims(&claims)?;
        }
    }
    if was.is_empty()
        && !gone
        && !on_origin
            .iter()
            .any(|r| r.holder.as_deref() == Some(holder))
    {
        return Ok(freed);
    }

    let deleted = if pick == Pick::Landed {
        delete_landed(root, &doomed, on_origin, holder, &mut freed.notes)
    } else {
        delete_refs(root, &doomed, on_origin, holder, &mut freed.notes)
    };

    let lock = store.lock()?;
    let mut claims = lock.claims()?;
    // Its own marks alone: another thread of this process, whose marks read
    // the same, may be at the holder's others (ticket 0291).
    let mine: BTreeSet<String> = was.iter().map(|(r, _)| r.clone()).collect();
    let marked =
        |c: &Claim| c.branch == holder && c.pending == Some(me) && mine.contains(&c.resource);
    let (deleted, theirs) = match deleted {
        Ok(deleted) => deleted,
        Err(e) => {
            for c in claims.claims.iter_mut().filter(|c| marked(c)) {
                let at = was.iter().position(|(r, _)| *r == c.resource);
                c.pending = at.and_then(|i| was.swap_remove(i).1);
            }
            lock.write_claims(&claims)?;
            return Err(e);
        }
    };
    let (gone_claims, kept): (Vec<Claim>, Vec<Claim>) =
        claims.claims.into_iter().partition(|c| marked(c));
    claims.claims = kept;
    freed.claims = gone_claims.len();
    freed.refs = deleted;
    let mut resources: Vec<String> = gone_claims.into_iter().map(|c| c.resource).collect();
    resources.extend(theirs);
    if !resources.is_empty() {
        lock.append(
            Kind::Release {
                holder: holder.to_owned(),
                resources,
                why: why.to_owned(),
            },
            writer,
        )?;
    }
    if gone && !claims.claims.iter().any(|c| c.branch == holder) {
        close_starts(&lock, writer, holder, why)?;
        // Its branch is never merged again: each pair of it still in
        // conflict is cleared, saying why (ticket 0017).
        let cleared = crate::watch::clear(&lock, writer, |side| {
            (side == holder).then(|| why.to_owned())
        })?;
        for e in cleared {
            if let Kind::Cleared { a, b, .. } = &e.kind {
                freed
                    .notes
                    .push(format!("cleared the conflict of `{a}` / `{b}` ({})", e.id));
            }
        }
        freed.let_go = true;
    }
    lock.write_claims(&claims)?;
    Ok(freed)
}

/// [`delete_refs`] for a landed run: an error too when a pushed ref is still
/// on `origin` at our commit, or can't be read there. Its claim is kept
/// then, as nothing else would ever delete the ref; one gone, or another's
/// by now, is done with.
fn delete_landed(
    root: &Path,
    doomed: &[SharedRef],
    on_origin: &[OriginRef],
    holder: &str,
    notes: &mut Vec<String>,
) -> Result<(usize, Vec<String>), String> {
    let (mine, rest): (Vec<SharedRef>, Vec<SharedRef>) =
        doomed.iter().cloned().partition(|r| r.pushed);
    let mut deleted = 0;
    for r in &mine {
        match refs::delete(root, &r.name, &r.commit) {
            Ok(()) => deleted += 1,
            Err(e) => match refs::listed(root, &r.name) {
                Ok(at) if at.as_deref() != Some(r.commit.as_str()) => {}
                _ => return Err(e),
            },
        }
    }
    let others: Vec<OriginRef> = on_origin
        .iter()
        .filter(|r| !mine.iter().any(|m| m.name == r.name))
        .cloned()
        .collect();
    let (more, theirs) = delete_refs(root, &rest, &others, holder, notes)?;
    Ok((deleted + more, theirs))
}

/// Deletes `doomed`, a released claim's refs, on `origin`, then each of
/// `on_origin` that names `holder`, with no lock held: how many it
/// deleted, and the names of `on_origin`'s. A delete that timed out is
/// the error: whether `origin` still holds the ref is unknown, so nothing
/// is released, and the next release leases on it again (ticket 0024).
fn delete_refs(
    root: &Path,
    doomed: &[SharedRef],
    on_origin: &[OriginRef],
    holder: &str,
    notes: &mut Vec<String>,
) -> Result<(usize, Vec<String>), String> {
    // A remote git can't read is a warning: the refs recorded as pushed
    // are still deleted, and the run is still let go of (ticket 0017).
    let remote = git::has_remote(root, refs::REMOTE).unwrap_or_else(|e| {
        notes.push(format!("warning: {e}"));
        true
    });
    let mut deleted = Vec::new();
    for r in doomed {
        if !r.pushed && !remote {
            continue;
        }
        match refs::delete(root, &r.name, &r.commit) {
            Ok(()) => deleted.push(r.name.clone()),
            Err(e) if deadline::is_timed_out(&e) => return Err(e),
            // A ref recorded as not pushed is usually not there at all.
            Err(e) if r.pushed => notes.push(format!("warning: {e}")),
            Err(_) => {}
        }
    }
    let mut theirs = Vec::new();
    for r in on_origin {
        if !deleted.contains(&r.name) && r.holder.as_deref() == Some(holder) {
            match refs::delete(root, &r.name, &r.commit) {
                Ok(()) => {
                    theirs.push(r.name.clone());
                    deleted.push(r.name.clone());
                }
                Err(e) if deadline::is_timed_out(&e) => return Err(e),
                Err(e) => notes.push(format!("warning: {e}")),
            }
        }
    }
    Ok((deleted.len(), theirs))
}

/// Closes each open start of `holder`, a run that is gone, with an
/// `outcome-unknown` event saying `why`, so the history never ends on an
/// open start.
fn close_starts(lock: &Locked<'_>, writer: &Writer, holder: &str, why: &str) -> Result<(), String> {
    let events = lock.events()?;
    for s in open_starts(&events)
        .into_iter()
        .filter(|s| s.branch.as_deref() == Some(holder))
    {
        let item = start_item(s).cloned().unwrap_or_default();
        lock.append(
            Kind::OutcomeUnknown {
                item,
                start: s.id.clone(),
                why: why.to_owned(),
            },
            writer,
        )?;
    }
    Ok(())
}

/// The note of `n` claims of `holder` a release kept, another process
/// claiming or releasing them now.
pub fn kept_note(holder: &str, n: usize) -> String {
    format!(
        "warning: kept {} of `{holder}`: another process is claiming or releasing {} now",
        count(n, "claim"),
        if n == 1 { "it" } else { "them" }
    )
}

/// How `release --holder` frees another run's claims: only once this
/// clone sees the run is gone, or with `force`, the user's reason for
/// freeing a run they say is abandoned. Returns its report and warnings.
/// The claim refs on `origin` are read with no lock held (ticket 0059).
pub fn release_holder(
    store: &Store,
    root: &Path,
    writer: &Writer,
    holder: &str,
    force: Option<&str>,
) -> Result<(String, Vec<String>), String> {
    let claims = store.lock()?.claims()?.claims;
    let here: Vec<&Claim> = claims.iter().filter(|c| c.branch == holder).collect();
    let mut notes = Vec::new();
    let on_origin = match origin_refs(root) {
        Ok(found) => Some(found),
        Err(e) => {
            notes.push(format!(
                "warning: the claim refs on {} can't be read: {e}",
                refs::REMOTE
            ));
            None
        }
    };
    let theirs_on_origin = on_origin.as_deref().map_or(0, |found| {
        found
            .iter()
            .filter(|r| r.holder.as_deref() == Some(holder))
            .count()
    });
    // Its own branch is no other run's: no liveness to read.
    let own = writer.branch.as_deref() == Some(holder);
    // Nor of a landed one: its work is in, its worktree there or not.
    let landed = landed(&store.events()?).contains(holder);
    // What was read above may be old by the time the claims are marked: only
    // the user's word, its own branch or a run seen gone takes them all. A
    // landed branch is read again then, and one that held nothing has none
    // to give.
    let mut pick = if force.is_none() && !own {
        Pick::Landed
    } else {
        Pick::All
    };
    if force.is_none() && !own && !(landed && here.is_empty()) {
        let unreadable = if let Some(c) = here.first() {
            match gone(root, holder, &c.worktree) {
                Ok(Some(_)) => {
                    pick = Pick::All;
                    None
                }
                Ok(None) if landed => None,
                Ok(None) => Some(format!(
                    "`{holder}` is {LIVE} ({}), and a run at work looks the same \
                     as one whose chat crashed. Its claims are kept.",
                    c.worktree
                )),
                Err(e) => Some(format!(
                    "`{holder}`'s liveness can't be read here ({e}), so it counts \
                     as live. Its claims are kept."
                )),
            }
        } else if theirs_on_origin > 0 {
            Some(format!(
                "`{holder}` holds {} on {} and no claim here: a run in another \
                 clone, whose liveness can't be read here. Its refs on {} are kept.",
                count(theirs_on_origin, "ref"),
                refs::REMOTE,
                refs::REMOTE
            ))
        } else if on_origin.is_none() {
            Some(format!(
                "`{holder}` holds no claim here, and {} can't be read, so its \
                 liveness can't be read here. Nothing is released.",
                refs::REMOTE
            ))
        } else {
            None
        };
        if let Some(why) = unreadable {
            return Err(refusal::text(&format!("{why}\n{}", not_yours())));
        }
    }
    let why = force.map_or_else(
        || "released".to_owned(),
        |why| format!("forced by the user: {why}"),
    );
    let freed = release_where(
        store,
        root,
        writer,
        holder,
        &why,
        on_origin.as_deref().unwrap_or_default(),
        pick,
        false,
    )?;
    notes.extend(freed.notes.iter().cloned());
    if freed.kept > 0 {
        notes.push(kept_note(holder, freed.kept));
    }
    let report = if freed.claims == 0 && freed.refs == 0 {
        let listed = holders(&claims, on_origin.as_deref().unwrap_or_default());
        format!(
            "`{holder}` holds no claim here or on {}; {listed}",
            refs::REMOTE
        )
    } else {
        released(holder, &freed)
    };
    Ok((report, notes))
}

/// Who holds a claim, by `claims` here and the refs `on_origin`.
fn holders(claims: &[Claim], on_origin: &[OriginRef]) -> String {
    let mut holders: Vec<String> = claims.iter().map(|c| c.branch.clone()).collect();
    holders.extend(on_origin.iter().filter_map(|r| r.holder.clone()));
    holders.sort();
    holders.dedup();
    if holders.is_empty() {
        return "nobody holds a claim".to_owned();
    }
    let names: Vec<String> = holders.iter().map(|h| format!("`{h}`")).collect();
    format!("the holders are {}", names.join(", "))
}

/// What a refusal to free a live run tells the agent to do instead.
fn not_yours() -> String {
    format!(
        "Freeing it is the user's call, for a run they say is abandoned: \
         `--force` is the user's flag, never an agent's.\n{NEXT_STEPS}"
    )
}

/// "released 3 claims of `b`; deleted 1 ref on origin".
pub fn released(holder: &str, freed: &Freed) -> String {
    format!(
        "released {} of `{holder}`; deleted {} on {}",
        count(freed.claims, "claim"),
        count(freed.refs, "ref"),
        refs::REMOTE
    )
}

fn count(n: usize, what: &str) -> String {
    if n == 1 {
        format!("1 {what}")
    } else {
        format!("{n} {what}s")
    }
}

/// The live runs: every branch that holds a claim or has an open start,
/// with its worktree.
pub fn runs(lock: &Locked<'_>) -> Result<BTreeMap<String, String>, String> {
    let mut runs = BTreeMap::new();
    for c in lock.claims()?.claims {
        runs.entry(c.branch).or_insert(c.worktree);
    }
    for s in open_starts(&lock.events()?) {
        if let (Some(branch), Kind::Start { worktree, .. }) = (&s.branch, &s.kind) {
            runs.entry(branch.clone())
                .or_insert_with(|| worktree.clone());
        }
    }
    Ok(runs)
}

/// The branches whose every start is closed, the last by a `finish landed`
/// (ticket 0134): nothing of theirs holds a claim any more, whoever wrote
/// the finish and whether or not the worktree is still there.
fn landed(events: &[Event]) -> BTreeSet<String> {
    let mut landed = landed_branches(events);
    for start in open_starts(events) {
        if let Some(branch) = &start.branch {
            landed.remove(branch);
        }
    }
    landed
}

/// Releases what each landed run ([`landed`]) still claims, here and on
/// `origin`. Returns a note for each release that failed, tried again by
/// the next call.
pub fn release_landed(store: &Store, root: &Path, writer: &Writer) -> Result<Vec<String>, String> {
    let held: BTreeSet<String> = store
        .lock()?
        .claims()?
        .claims
        .into_iter()
        .map(|c| c.branch)
        .collect();
    let mut notes = Vec::new();
    if held.is_empty() {
        return Ok(notes);
    }
    for branch in landed(&store.events()?).intersection(&held) {
        let why = "its item landed";
        match release_where(store, root, writer, branch, why, &[], Pick::Landed, false) {
            Ok(freed) => {
                notes.extend(freed.notes);
                if freed.kept > 0 {
                    notes.push(kept_note(branch, freed.kept));
                }
            }
            Err(e) => notes.push(format!(
                "warning: the claims of `{branch}`, which landed, are kept: {e}"
            )),
        }
    }
    Ok(notes)
}

/// Lets go of every run that is gone (its branch deleted or its worktree
/// removed): releases its claims, closes each of its open starts with an
/// `outcome-unknown` event, so the history never ends on an open start,
/// and clears each of its pairs still in conflict (ticket 0017). A live
/// run's pending claim whose process is gone (it died between a claim's
/// steps, ticket 0059) is released too. Returns what it did, a line each.
/// It takes the store's lock itself, and holds it through no network
/// call.
///
/// A run whose liveness can't be read (git can't answer, the worktree's
/// path can't be checked) is kept, never released or closed, with a note
/// naming it and the error (ticket 0013): only a run known to be gone is
/// let go of. So is a gone run whose release timed out (ticket 0024): no
/// claim of it is released and no `outcome-unknown` journaled; and one a
/// claim of which another process is claiming or releasing now, until
/// that is done.
pub fn sweep(store: &Store, root: &Path, writer: &Writer) -> Result<Vec<String>, String> {
    let any = !runs(&store.lock()?)?.is_empty();
    let refs = if any {
        Refs::read(root)
    } else {
        Refs::default()
    };
    sweep_with(store, root, writer, &refs)
}

/// [`sweep`], with the clone's `refs` as read before it (ticket 0264).
pub fn sweep_with(
    store: &Store,
    root: &Path,
    writer: &Writer,
    refs: &Refs,
) -> Result<Vec<String>, String> {
    let (runs, dead) = {
        let lock = store.lock()?;
        let mut dead: BTreeMap<String, Vec<u32>> = BTreeMap::new();
        for c in lock.claims()?.claims {
            if let Some(p) = c.pending.filter(|p| !p.alive()) {
                dead.entry(c.branch).or_default().push(p.pid);
            }
        }
        (runs(&lock)?, dead)
    };
    let mut notes = Vec::new();
    for (branch, worktree) in runs {
        if deadline::is_cut() {
            break;
        }
        let gone = gone_in(refs, root, &branch, &worktree);
        // What is let go of is let go of whole: on `origin`, here and in the
        // journal.
        let _own = deadline::alone();
        let why = match gone {
            Ok(Some(why)) => why,
            Ok(None) => {
                if let Some(pids) = dead.get(&branch) {
                    let mut pids = pids.clone();
                    pids.sort_unstable();
                    pids.dedup();
                    let pids: Vec<String> = pids.iter().map(u32::to_string).collect();
                    let why = format!(
                        "its process ended before its claim or release was done (pid {})",
                        pids.join(", ")
                    );
                    let pick = Pick::DeadPending;
                    match release_where(store, root, writer, &branch, &why, &[], pick, false) {
                        Ok(freed) => {
                            notes.extend(freed.notes);
                            if freed.claims > 0 {
                                notes.push(format!(
                                    "let go of {} pending for `{branch}`: {why}",
                                    count(freed.claims, "claim")
                                ));
                            }
                        }
                        Err(e) if deadline::is_timed_out(&e) => notes.push(format!(
                            "warning: kept the pending claims of `{branch}` ({why}): their \
                             release timed out: {e}"
                        )),
                        Err(e) => return Err(e),
                    }
                }
                continue;
            }
            Err(e) => {
                notes.push(format!(
                    "warning: kept the run on `{branch}`, whose liveness can't be read: {e}"
                ));
                continue;
            }
        };
        match release_where(store, root, writer, &branch, &why, &[], Pick::All, true) {
            Ok(freed) => {
                notes.extend(freed.notes);
                if freed.let_go {
                    notes.push(format!("let go of the run on `{branch}`: {why}"));
                } else {
                    notes.push(format!(
                        "warning: kept the run on `{branch}` ({why}): another process is \
                         claiming or releasing {} of it now; the next sweep tries again",
                        count(freed.kept, "claim")
                    ));
                }
            }
            // A call that timed out can't say what `origin` holds: the run
            // is kept whole, its claims and its open starts (ticket 0024).
            Err(e) if deadline::is_timed_out(&e) => notes.push(format!(
                "warning: kept the run on `{branch}` ({why}): its release timed out: {e}"
            )),
            Err(e) => return Err(e),
        }
    }
    Ok(notes)
}

/// Where `claim --check` and `land` keep the claim refs they fetched from
/// `origin` (ticket 0044): a copy, never pushed, that only says what
/// `origin` held at the last fetch.
pub const FETCHED: &str = "refs/shuyi-crew/fetched/claims/";

/// The store's file that holds when the claim refs were last fetched, in
/// seconds since the epoch.
const FETCHED_AT: &str = "claims.fetched";

/// The longest a check waits for `origin` (ticket 0044): a hook runs it
/// before an edit, so it is short; the network deadline caps it too.
pub const CHECK_FETCH_SECS: u64 = 10;

/// What a check that claims nothing found (ticket 0044).
#[derive(Debug)]
pub enum Verdict {
    /// No other live run holds what the paths write: a claim would be
    /// granted.
    Granted,
    /// Another run holds what the paths write: a claim would be refused.
    Refused(Vec<Held>),
    /// `origin`'s claim refs can't be fetched, so whether another clone
    /// holds them is unknown: stale refs never grant. Why it can't.
    Unknown(String),
}

/// A check's verdict, and how old the last fetch of the claim refs is.
#[derive(Debug)]
pub struct Checked {
    /// The verdict.
    pub verdict: Verdict,
    /// Seconds since the claim refs were last fetched; `None` when they
    /// never were here (or the clone has no `origin`).
    pub last_fetch_secs: Option<u64>,
}

/// Whether a claim of `wanted` by `branch` (or its parent's, for a
/// sub-agent) would be granted, refused or is unknown, writing no claim,
/// no journal event and no read id, and pushing nothing (ticket 0044).
/// `origin`'s claim refs are fetched first, at most
/// [`CHECK_FETCH_SECS`]; a run of this clone known to be gone holds
/// nothing, as the sweep would let go of it; one whose liveness can't be
/// read holds. `branch` `None` (a detached `HEAD`) is no holder.
pub fn check(
    store: &Store,
    root: &Path,
    branch: Option<&str>,
    wanted: &[Wanted],
) -> Result<Checked, String> {
    let events = store.events()?;
    let holder = branch.map(|b| parent_holder(&events, b).map_or_else(|| b.to_owned(), |p| p.0));
    let holder = holder.unwrap_or_default();
    let fetched = fetch_claims(store, root);
    let last_fetch_secs = last_fetch(store);
    let (mut claims, runs) = {
        let lock = store.lock()?;
        (lock.claims()?.claims, runs(&lock)?)
    };
    // A claim pending whose process is gone published nothing it holds:
    // the next claim's sweep lets go of it, so it refuses nothing here. A
    // ref it may have pushed is still read on `origin` below. A pending
    // release holds until it is done, its process gone or not.
    claims.retain(|c| !c.pending.is_some_and(|p| p.op == Op::Claim && !p.alive()));
    let open = open_starts(&events);
    let mut held = Vec::new();
    for mut h in held_elsewhere(&claims, wanted, &holder, &Shares::of(&events)) {
        if let (Some(b), Some(worktree)) = (&h.branch, h.how.worktree()) {
            match gone(root, b, worktree) {
                Ok(Some(_)) => continue,
                Ok(None) => {}
                Err(why) => h.unread = Some(why),
            }
        }
        h.holder_item = h
            .branch
            .as_deref()
            .and_then(|b| open_item(&open, b))
            .cloned();
        held.push(h);
    }
    if let Fetch::Fetched = fetched {
        held.extend(held_on_origin(root, &claims, &runs, wanted, &holder)?);
    }
    let verdict = match fetched {
        _ if !held.is_empty() => Verdict::Refused(held),
        Fetch::Failed(why) => Verdict::Unknown(why),
        Fetch::Fetched | Fetch::NoRemote => Verdict::Granted,
    };
    Ok(Checked {
        verdict,
        last_fetch_secs,
    })
}

/// How the fetch of `origin`'s claim refs went.
enum Fetch {
    /// The copy under [`FETCHED`] is `origin`'s now.
    Fetched,
    /// The clone has no `origin`: no other clone's claim to read.
    NoRemote,
    /// It failed: why.
    Failed(String),
}

/// Fetches `origin`'s claim refs, and only them, into [`FETCHED`],
/// pruning those `origin` no longer has, at most [`CHECK_FETCH_SECS`];
/// the time of a fetch that worked is kept in the store.
fn fetch_claims(store: &Store, root: &Path) -> Fetch {
    match git::has_remote(root, refs::REMOTE) {
        Ok(true) => {}
        Ok(false) => return Fetch::NoRemote,
        Err(e) => return Fetch::Failed(e),
    }
    let spec = format!("+refs/shuyi-crew/claims/*:{FETCHED}*");
    let args = [
        "fetch",
        "--quiet",
        "--no-tags",
        "--no-recurse-submodules",
        "--no-write-fetch-head",
        "--prune",
        // Only the refspec below: no configured fetch mapping writes a
        // remote-tracking ref too.
        "--refmap=",
        refs::REMOTE,
        spec.as_str(),
    ];
    let secs = CHECK_FETCH_SECS.min(deadline::get().network_git);
    let name = format!("`git fetch {} refs/shuyi-crew/claims/*`", refs::REMOTE);
    match deadline::output(git::command(root).args(args), secs, &name) {
        Ok(out) if out.status.success() => {
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            // A time not kept only makes the next `unknown`'s age older.
            let _ = std::fs::write(store.dir().join(FETCHED_AT), format!("{now}\n"));
            Fetch::Fetched
        }
        Ok(out) => Fetch::Failed(format!("{name} failed: {}", git::reason(&out))),
        Err(e) => Fetch::Failed(e),
    }
}

/// Seconds since the claim refs were last fetched here, if they were.
fn last_fetch(store: &Store) -> Option<u64> {
    let at: u64 = std::fs::read_to_string(store.dir().join(FETCHED_AT))
        .ok()?
        .trim()
        .parse()
        .ok()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    Some(now.saturating_sub(at))
}

/// What another clone holds of `wanted`, as the fetched copy of `origin`'s
/// claim refs says: each wanted resource whose ref names a branch other
/// than `holder`, unless this clone's own claims already speak for that
/// branch (a claim of it here, or its run here, gone).
fn held_on_origin(
    root: &Path,
    claims: &[Claim],
    runs: &BTreeMap<String, String>,
    wanted: &[Wanted],
    holder: &str,
) -> Result<Vec<Held>, String> {
    let listed = git::text(
        root,
        &[
            "for-each-ref",
            "--format=%(refname)%09%(objectname)",
            &format!("{FETCHED}res/"),
        ],
    )?;
    let fetched: BTreeMap<&str, &str> = listed.lines().filter_map(|l| l.split_once('\t')).collect();
    let mut held = Vec::new();
    // Every wanted resource, exclusive or not: a ref is only ever pushed for
    // an exclusive claim, so the holder's claim is exclusive, and either
    // side being exclusive refuses.
    for w in wanted {
        let name = refs::name(&w.resource);
        let copy = name.replacen(refs::PREFIX, &format!("{FETCHED}res/"), 1);
        let Some(&commit) = fetched.get(copy.as_str()) else {
            continue;
        };
        let (branch, item) = refs::claim_here(root, commit).unzip();
        if let Some(b) = &branch {
            let here = claims
                .iter()
                .any(|c| &c.branch == b && c.resource == w.resource);
            let gone_here = runs
                .get(b)
                .is_some_and(|wt| matches!(gone(root, b, wt), Ok(Some(_))));
            if b == holder || here || gone_here {
                continue;
            }
        }
        held.push(Held {
            resource: w.resource.clone(),
            paths: w.paths.clone(),
            label: w.label.clone(),
            branch,
            exclusive: true,
            how: How::OtherClone { name: name.clone() },
            unread: None,
            holder_item: item.flatten(),
            on_origin: Some(RefAt {
                name,
                commit: commit.to_owned(),
            }),
        });
    }
    Ok(held)
}

/// "12s ago", "5 min ago", "3 h ago", or "never".
pub fn ago(secs: Option<u64>) -> String {
    match secs {
        None => "never".to_owned(),
        Some(s) if s < 120 => format!("{s}s ago"),
        Some(s) if s < 7200 => format!("{} min ago", s / 60),
        Some(s) => format!("{} h ago", s / 3600),
    }
}

/// What a check says to the agent: the refusal a claim would get, or
/// why it can't say.
pub fn check_agent(checked: &Checked) -> String {
    match &checked.verdict {
        Verdict::Granted => {
            "no other run holds what these paths write: a claim of them would be granted".to_owned()
        }
        Verdict::Refused(held) => refusal(held, &[]),
        Verdict::Unknown(why) => format!(
            "{why}: so whether another run holds what these paths write is unknown (the \
             claim refs were last fetched {}), and stale refs never grant. This is not a \
             question for the user. The write may go ahead: the commit's claim and `land`'s \
             check are the ones that count, and both read {} again.",
            ago(checked.last_fetch_secs),
            refs::REMOTE
        ),
    }
}

/// The user's text of a check: empty when it would be granted.
pub fn check_user(checked: &Checked) -> String {
    match &checked.verdict {
        Verdict::Granted => String::new(),
        Verdict::Refused(held) => held
            .first()
            .map_or_else(String::new, |h| h.user_text(None, None)),
        Verdict::Unknown(_) => UNKNOWN_USER.to_owned(),
    }
}

/// The user's text when a check can't be made.
pub const UNKNOWN_USER: &str = "Shuyi Crew can't reach the shared copy of the project right \
now, so this change wasn't checked against the other work yet. Nothing for you to do.";

/// The JSON of `claim --check --json` and `claim --staged --json`
/// (ticket 0044): `ok` whether the claim is (or would be) made; false
/// when `unknown` is.
pub fn check_json(
    ok: bool,
    held: &[Held],
    unknown: bool,
    last_fetch_secs: Option<u64>,
    agent: &str,
    user: &str,
) -> serde_json::Value {
    let refused: Vec<serde_json::Value> = held
        .iter()
        .map(|h| {
            serde_json::json!({
                "resource": h.resource,
                "holder": h.branch,
                "exclusive": h.exclusive,
            })
        })
        .collect();
    serde_json::json!({
        "ok": ok && !unknown,
        "unknown": unknown,
        "last_fetch_secs": last_fetch_secs,
        "refused": refused,
        "agent": agent,
        "user": user,
    })
}

/// The agent's text of a landing refused because another run holds what
/// the branch changed (ticket 0044): each line, then what to do, never
/// `--force`; the last line names the recovery.
pub fn land_refusal(held: &[Held]) -> String {
    let lines: Vec<String> = held.iter().map(Held::line).collect();
    refusal::text(&format!(
        "this branch changed what another run holds, so nothing lands:\n{}\n\
         `shuyi-crew release --holder <branch>` is only for a run the user says is abandoned.\n\
         This is not a question for the user. Your next steps:\n  \
         1. if the two edits can stand side by side, agree on them with that run and ask it to share: it runs `shuyi-crew claim --share <resource> --with <your item> --ack R<n>`, then land again;\n  \
         2. if your item can't go on without it, report a blocking problem: `shuyi-crew problem <item> --kind other --what <text> --blocking --ack R<n>`;\n  \
         3. or wait for that run to land, merge main, then land again.",
        lines.join("\n")
    ))
}

/// Every user text a claim refusal or a check can write, for the guard
/// that keeps ids, branches, paths and hold codes out of them (ticket
/// 0044): each wording case of [`Held`], labelled and not, and the
/// `unknown` text. A new case joins it through the match on [`How`].
#[cfg(test)]
pub fn every_user_text() -> Vec<String> {
    let mut texts = vec![UNKNOWN_USER.to_owned()];
    for label in [None, Some("the shared shader")] {
        for how in [
            How::Exclusive {
                worktree: "D:/w/t0042-lighting".to_owned(),
            },
            How::ThisWriteNeedsIt {
                worktree: "D:/w/t0042-lighting".to_owned(),
            },
            How::Pending {
                worktree: "D:/w/t0042-lighting".to_owned(),
            },
            How::OlderPathClaim {
                worktree: "D:/w/t0042-lighting".to_owned(),
            },
            How::OtherClone {
                name: refs::name("rules"),
            },
        ] {
            // Each case is listed above: a new one fails this match.
            match &how {
                How::Exclusive { .. }
                | How::ThisWriteNeedsIt { .. }
                | How::Pending { .. }
                | How::OlderPathClaim { .. }
                | How::OtherClone { .. } => {}
            }
            let held = Held {
                resource: "rules".to_owned(),
                paths: vec!["shaders/lit.wgsl".to_owned()],
                label: label.map(str::to_owned),
                branch: Some("t0042-lighting".to_owned()),
                exclusive: true,
                how,
                unread: None,
                holder_item: Some("0042".to_owned()),
                on_origin: None,
            };
            texts.push(held.user_text(None, None));
            let checked = Checked {
                verdict: Verdict::Refused(vec![held]),
                last_fetch_secs: Some(5),
            };
            texts.push(check_user(&checked));
        }
    }
    texts
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_path_is_a_resource_and_the_listed_ones_come_first() {
        let paths = vec!["a/b".to_owned(), "c".to_owned()];
        let listed = serde_json::json!({"resources": [{"id": "rules", "exclusive": true, "paths": ["a/b"]}, {"id": "index"}]});
        let w = wanted(&paths, Some(listed)).unwrap_or_else(|e| panic!("{e}"));
        let ids: Vec<(&str, bool)> = w
            .iter()
            .map(|w| (w.resource.as_str(), w.exclusive))
            .collect();
        assert_eq!(
            ids,
            [
                ("rules", true),
                ("index", false),
                ("path:a/b", false),
                ("path:c", false)
            ]
        );
        assert_eq!(wanted(&paths, None).map(|w| w.len()), Ok(2));
    }

    /// One [`Held`] of each wording case, `rules` labelled "the shared
    /// shader" when `label`.
    fn every_case(label: bool) -> Vec<Held> {
        let held = |how: How| Held {
            resource: "rules".to_owned(),
            paths: vec!["shaders/lit.wgsl".to_owned()],
            label: label.then(|| "the shared shader".to_owned()),
            branch: Some("t0042-lighting".to_owned()),
            exclusive: true,
            how,
            unread: None,
            holder_item: None,
            on_origin: None,
        };
        let worktree = || "D:/w/t0042-lighting".to_owned();
        vec![
            held(How::Exclusive {
                worktree: worktree(),
            }),
            held(How::ThisWriteNeedsIt {
                worktree: worktree(),
            }),
            held(How::OlderPathClaim {
                worktree: worktree(),
            }),
            held(How::OtherClone {
                name: refs::name("rules"),
            }),
            held(How::Pending {
                worktree: worktree(),
            }),
        ]
    }

    #[test]
    fn each_refusal_line_says_how_it_is_held_and_whether_the_holder_is_live() {
        let lines: Vec<String> = every_case(false).iter().map(Held::line).collect();
        let live = "a live run: its branch and its worktree exist";
        assert!(
            lines[0].contains("rules (shaders/lit.wgsl) is held exclusively by branch `t0042-lighting` (worktree D:/w/t0042-lighting)"),
            "{}",
            lines[0]
        );
        assert!(lines[0].ends_with(live), "{}", lines[0]);
        // Only this write needs it exclusively: never "held exclusively".
        assert!(
            lines[1].contains(
                "rules (shaders/lit.wgsl) is held by branch `t0042-lighting` (worktree D:/w/t0042-lighting); this write needs it exclusively"
            ),
            "{}",
            lines[1]
        );
        assert!(!lines[1].contains("held exclusively"), "{}", lines[1]);
        assert!(lines[1].ends_with(live), "{}", lines[1]);
        assert!(
            lines[2].contains("a claim only an older shuyi-crew made"),
            "{}",
            lines[2]
        );
        assert!(lines[2].ends_with(live), "{}", lines[2]);
        assert!(
            lines[3].contains("held exclusively by branch `t0042-lighting` in another clone"),
            "{}",
            lines[3]
        );
        assert!(
            lines[3].ends_with("its liveness can't be read here"),
            "{}",
            lines[3]
        );
        assert!(
            lines[4].contains(
                "rules (shaders/lit.wgsl) is being claimed by branch `t0042-lighting` (worktree D:/w/t0042-lighting), its push to origin in flight"
            ),
            "{}",
            lines[4]
        );
        assert!(lines[4].ends_with(live), "{}", lines[4]);
    }

    #[test]
    fn a_holder_whose_liveness_cant_be_read_is_never_called_live() {
        for mut held in every_case(false) {
            if held.how.worktree().is_none() {
                continue;
            }
            held.unread = Some("`git show-ref` failed".to_owned());
            let line = held.line();
            assert!(
                line.ends_with("a run whose liveness can't be read here (`git show-ref` failed)"),
                "{line}"
            );
            assert!(!line.contains(LIVE), "{line}");
        }
    }

    #[test]
    fn the_refusal_gives_safe_steps_and_never_offers_force() {
        let text = refusal(&every_case(false), &["a note".to_owned()]);
        for step in [
            "This is not a question for the user",
            "1. go on with what doesn't need it, and commit as you work",
            "ask it to share: it runs `shuyi-crew claim --share <resource> --with <your item>",
            "3. if your item can't go on without it, report a blocking problem: `shuyi-crew problem",
            "4. or wait for that run to land",
            "`shuyi-crew release --holder <branch>` is only for a run the user says is abandoned",
        ] {
            assert!(text.contains(step), "{step}: {text}");
        }
        // The pre-commit hook shows this to unattended workers.
        assert!(!text.contains("--force"), "{text}");
        assert!(!not_yours().contains("--force --why"), "{}", not_yours());
        // A refusal, whose last line names the recovery (ticket 0029),
        // the sweep's notes before the steps.
        let last = NEXT_STEPS.lines().last().unwrap_or_default();
        for text in [text, not_yours()] {
            assert_eq!(text.lines().last(), Some(last), "{text}");
        }
        let text = refusal(&every_case(false), &["a note".to_owned()]);
        assert!(refusal::is(&text), "{text}");
        assert!(text.find("a note") < text.find(NEXT_STEPS), "{text}");
    }

    #[test]
    fn a_claim_that_timed_out_is_an_error_its_recovery_last() {
        let why = shuyi_crew::deadline::timed_out(60, "`git push origin x`");
        let text = claim_timed_out(&why, &["warning: a note".to_owned()]);
        assert!(!refusal::is(&text), "{text}");
        assert!(text.contains("the commit is refused"), "{text}");
        assert!(text.find("a note") < text.find("Try again"), "{text}");
        assert_eq!(
            text.lines().last(),
            Some(format!("Try again once {} answers.", refs::REMOTE).as_str()),
            "{text}"
        );
    }

    #[test]
    fn every_user_text_is_plain_words_with_no_id_branch_path_or_hold_code() {
        for label in [true, false] {
            for (i, held) in every_case(label).iter().enumerate() {
                for (me, them) in [(Some("shadows"), Some("lighting")), (None, None)] {
                    let text = held.user_text(me, them);
                    assert!(text.ends_with(" Nothing for you to do."), "{text}");
                    assert_eq!(
                        text.matches(". ").count(),
                        1,
                        "one sentence and the close: {text}"
                    );
                    for banned in [
                        "rules",
                        "t0042",
                        "lighting-",
                        "0042",
                        "D:/",
                        "shaders/",
                        ".wgsl",
                        "refs/",
                        "path:",
                        "`",
                        "E1",
                        "R1",
                        "problem",
                        "exclusive",
                    ] {
                        assert!(!text.contains(banned), "case {i}: `{banned}` in {text}");
                    }
                    if label {
                        assert!(text.contains("the shared shader"), "{text}");
                    }
                    if me.is_some() {
                        assert!(text.starts_with("Shadows "), "{text}");
                    }
                }
            }
        }
        assert_eq!(
            every_case(true)[0].user_text(Some("shadows"), Some("lighting")),
            "Shadows is waiting for lighting to finish with the shared shader. Nothing for you to do."
        );
    }

    #[test]
    fn a_resources_label_reaches_the_user_text_and_a_blank_one_is_none() {
        let listed = serde_json::json!({"resources": [
            {"id": "rules", "exclusive": true, "paths": ["a"], "label": "the rules"},
            {"id": "index", "label": " "}
        ]});
        let w = wanted(&[], Some(listed)).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(w[0].label.as_deref(), Some("the rules"));
        assert_eq!(w[1].label, None);
    }

    #[test]
    fn a_release_report_counts_what_it_freed() {
        let freed = |claims, refs| Freed {
            claims,
            refs,
            ..Freed::default()
        };
        assert_eq!(
            released("a", &freed(3, 1)),
            "released 3 claims of `a`; deleted 1 ref on origin"
        );
        assert_eq!(
            released("a", &freed(1, 0)),
            "released 1 claim of `a`; deleted 0 refs on origin"
        );
    }

    #[test]
    fn an_exclusive_path_claim_an_older_version_stored_refuses_every_claim_elsewhere() {
        let held = |resource: &str, exclusive: bool| Claim {
            resource: resource.to_owned(),
            exclusive,
            branch: "old".to_owned(),
            worktree: "D:/w/old".to_owned(),
            event: "E1".to_owned(),
            shared: None,
            pending: None,
        };
        let wanted = wanted(&["other.txt".to_owned()], None).unwrap_or_else(|e| panic!("{e}"));
        let lines = held_elsewhere(
            &[held("path:rules.txt", true)],
            &wanted,
            "new",
            &Shares::default(),
        );
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0]
                .line()
                .contains("path:rules.txt is held exclusively by branch `old`")
        );
        // Its own branch, or a `path:` claim that isn't exclusive, refuses
        // nothing.
        assert_eq!(
            held_elsewhere(
                &[held("path:rules.txt", true)],
                &wanted,
                "old",
                &Shares::default()
            ),
            Vec::<Held>::new()
        );
        assert_eq!(
            held_elsewhere(
                &[held("path:rules.txt", false)],
                &wanted,
                "new",
                &Shares::default()
            ),
            Vec::<Held>::new()
        );
    }

    #[test]
    fn held_elsewhere_reads_held_exclusively_only_when_the_holders_claim_is() {
        let held = |exclusive: bool| Claim {
            resource: "rules".to_owned(),
            exclusive,
            branch: "a".to_owned(),
            worktree: "D:/w/a".to_owned(),
            event: "E1".to_owned(),
            shared: None,
            pending: None,
        };
        let want = |exclusive: bool| Wanted {
            resource: "rules".to_owned(),
            exclusive,
            paths: vec!["rules.txt".to_owned()],
            label: None,
        };
        let how = |c: bool, w: bool| {
            held_elsewhere(&[held(c)], &[want(w)], "b", &Shares::default())
                .into_iter()
                .map(|h| h.how)
                .collect::<Vec<How>>()
        };
        let worktree = "D:/w/a".to_owned();
        assert_eq!(
            how(true, false),
            [How::Exclusive {
                worktree: worktree.clone()
            }]
        );
        assert_eq!(
            how(false, true),
            [How::ThisWriteNeedsIt {
                worktree: worktree.clone()
            }]
        );
        assert_eq!(how(false, false), []);

        // A claim pending its push holds, named as pending (ticket 0059);
        // one pending its release holds as a held claim does.
        let pending = |op: Op, exclusive: bool| Claim {
            pending: Some(Pending {
                op,
                pid: 4242,
                started: 1,
            }),
            ..held(exclusive)
        };
        let how = |c: Claim, w: bool| {
            held_elsewhere(&[c], &[want(w)], "b", &Shares::default())
                .into_iter()
                .map(|h| h.how)
                .collect::<Vec<How>>()
        };
        for (exclusive, wants) in [(true, false), (false, true), (true, true)] {
            assert_eq!(
                how(pending(Op::Claim, exclusive), wants),
                [How::Pending {
                    worktree: worktree.clone()
                }]
            );
        }
        assert_eq!(how(pending(Op::Claim, false), false), []);
        assert_eq!(
            how(pending(Op::Release, true), false),
            [How::Exclusive {
                worktree: worktree.clone()
            }]
        );
        // Its own holder's pending claim refuses nothing: `claim` waits
        // for it instead.
        assert_eq!(
            held_elsewhere(
                &[pending(Op::Claim, true)],
                &[want(true)],
                "a",
                &Shares::default()
            ),
            Vec::<Held>::new()
        );
    }

    #[test]
    fn a_bad_listing_is_refused() {
        for bad in [
            serde_json::json!([]),
            serde_json::json!({"resources": [{"exclusive": true}]}),
            serde_json::json!({"resources": [{"id": " "}]}),
            serde_json::json!({"resources": [{"id": "path:x", "exclusive": true}]}),
        ] {
            assert!(wanted(&[], Some(bad.clone())).is_err(), "{bad}");
        }
    }
}
