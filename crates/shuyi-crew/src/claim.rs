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

use serde::Deserialize;

use crate::git;
use crate::refs::{self, NotCreated};
use crate::refusal;
use crate::store::{
    Claim, Event, Kind, Locked, RefAt, SharedRef, Writer, open_item, open_refusals, open_starts,
    parent_holder, start_item,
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
}

/// The resources writing `paths` needs: those the project's `resources`
/// command printed (`listed`, its JSON), then each path as its own
/// resource `path:<path>`, never exclusive.
pub fn wanted(paths: &[String], listed: Option<serde_json::Value>) -> Result<Vec<Wanted>, String> {
    let mut wanted = Vec::new();
    if let Some(listed) = listed {
        let listed: Listed = serde_json::from_value(listed).map_err(|e| {
            format!(
                "its JSON isn't `{{\"resources\": [{{\"id\", \"exclusive\", \"paths\", \"label\"}}]}}`: {e}"
            )
        })?;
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
    if !git::has_branch(root, branch)? {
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
    #[cfg_attr(
        not(test),
        expect(
            dead_code,
            reason = "0044's `claim --check --json` carries it as `user`"
        )
    )]
    pub fn user_text(&self, me: Option<&str>, them: Option<&str>) -> String {
        let me = me.map_or_else(|| "This piece of work".to_owned(), capitalized);
        let them = them.unwrap_or("another piece of work");
        let what = self
            .label
            .as_deref()
            .unwrap_or("a part of the project they share");
        let said = match self.how {
            How::Exclusive { .. } => format!("{me} is waiting for {them} to finish with {what}."),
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

#[cfg_attr(not(test), expect(dead_code, reason = "used by `Held::user_text`"))]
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
  1. commit what doesn't need it: unstage those paths (`git restore --staged <path>`) and commit the rest;
  2. if your item can't go on without it, report a blocking problem: `shuyi-crew problem <item> --kind other --what <text> --blocking --ack R<n>`;
  3. or wait for that run to land, then commit again.";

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

/// Claims `wanted` for `branch`, whose worktree is `worktree`, after
/// letting go of runs that are gone. Refused, claiming nothing, when
/// another run holds a wanted resource that is exclusive: the error is
/// [`refusal`]'s text.
pub fn claim(
    lock: &Locked<'_>,
    root: &Path,
    writer: &Writer,
    worktree: &str,
    wanted: &[Wanted],
) -> Result<Claimed, String> {
    let branch = writer.on_branch()?.to_owned();
    let mut done = Claimed {
        notes: sweep(lock, root, writer)?,
        ..Claimed::default()
    };
    let events = lock.events()?;
    // A sub-agent's branch claims as its parent (ticket 3708): one holder.
    let (branch, worktree) = match parent_holder(&events, &branch) {
        Some((parent, at)) => (parent, at),
        None => (branch, worktree.to_owned()),
    };
    let worktree = worktree.as_str();
    let open = open_starts(&events);
    let item = open_item(&open, &branch).cloned();
    let mut claims = lock.claims()?;

    let mut refusals = held_elsewhere(&claims.claims, wanted, &branch);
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
    let new: Vec<&Wanted> = wanted
        .iter()
        .filter(|w| {
            !claims
                .claims
                .iter()
                .any(|c| c.resource == w.resource && c.branch == branch)
        })
        .collect();
    let remote = git::has_remote(root, refs::REMOTE)?;
    let mut shared = BTreeMap::new();
    let mut left = Vec::new();
    if refusals.is_empty() && remote {
        match push_refs(root, &new, &branch, item.as_deref(), &mut done.notes)? {
            Ok(pushed) => shared = pushed,
            Err(lost) => {
                refusals = vec![lost.held];
                left = lost.left;
            }
        }
    }
    if !refusals.is_empty() {
        // Every note of the call (the sweep's, a run kept because its
        // liveness can't be read, a ref pushed local only) explains a
        // refusal too: none is dropped (tickets 0013 and 0016).
        let journaled = journal_refusals(lock, writer, &events, item.as_deref(), &refusals);
        return Err(refused(&refusals, &journaled, &left, &branch, &done.notes));
    }
    if remote {
        repush(
            root,
            &mut claims.claims,
            &branch,
            item.as_deref(),
            &mut done.notes,
        )?;
    }

    if !new.is_empty() {
        let resources: Vec<String> = new.iter().map(|w| w.resource.clone()).collect();
        let event = lock.append(
            Kind::Claim {
                resources: resources.clone(),
            },
            writer,
        )?;
        for w in new {
            claims.claims.push(Claim {
                resource: w.resource.clone(),
                exclusive: w.exclusive,
                branch: branch.clone(),
                worktree: worktree.to_owned(),
                event: event.id.clone(),
                shared: shared.remove(w.resource.as_str()),
            });
        }
        done.new = resources;
    }
    lock.write_claims(&claims)?;
    Ok(done)
}

/// What another branch than `branch` holds of `wanted`: each resource it
/// holds when its claim or this write is exclusive; and each `path:`
/// resource it holds exclusively, which only an older version could claim
/// (the project's `resources` command may since name that resource
/// otherwise, so no id here ties the two): until it lets go, no claim is
/// taken.
fn held_elsewhere(claims: &[Claim], wanted: &[Wanted], branch: &str) -> Vec<Held> {
    let mut held: Vec<Held> = claims
        .iter()
        .filter(|c| c.branch != branch && c.exclusive && c.resource.starts_with(PATH))
        .map(|c| Held {
            resource: c.resource.clone(),
            paths: Vec::new(),
            label: None,
            branch: Some(c.branch.clone()),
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
            if c.branch != branch && (c.exclusive || w.exclusive) {
                let worktree = c.worktree.clone();
                held.push(Held {
                    resource: w.resource.clone(),
                    paths: w.paths.clone(),
                    label: w.label.clone(),
                    branch: Some(c.branch.clone()),
                    how: if c.exclusive {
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

/// What [`push_refs`] found when another clone holds a resource.
struct Lost {
    /// The resource held.
    held: Held,
    /// The refs the rollback left on `origin`.
    left: Vec<Left>,
}

/// Pushes a ref for each exclusive resource of `new`, each naming `item`,
/// the run's (ticket 0016): `Ok` with each resource's ref, or, when another
/// clone holds one, `Err` with it, the refs this call made taken back, so a
/// refusal claims nothing, and those it couldn't take back. A push that
/// can't reach the remote leaves the ref local only, with a note; one
/// that timed out is an error, the refs taken back too, its own with them
/// (ticket 0024).
fn push_refs<'w>(
    root: &Path,
    new: &[&'w Wanted],
    branch: &str,
    item: Option<&str>,
    notes: &mut Vec<String>,
) -> Result<Result<BTreeMap<&'w str, SharedRef>, Lost>, String> {
    let mut shared = BTreeMap::new();
    let mut created: Vec<(String, String, &str)> = Vec::new();
    let mut lost = None;
    let mut timed_out = None;
    for w in new.iter().filter(|w| w.exclusive) {
        let name = refs::name(&w.resource);
        let commit = refs::commit_for(root, &name, &w.resource, branch, item)?;
        let pushed = match refs::create(root, &name, &commit) {
            Ok(()) => {
                created.push((name.clone(), commit.clone(), w.resource.as_str()));
                true
            }
            Err(NotCreated::Lost { commit: theirs }) => {
                let claim = refs::claim_of(root, &name, &theirs);
                match claim {
                    // Ours, from another clone of the same branch.
                    Some((h, _)) if h == branch => {
                        let r = SharedRef {
                            name,
                            commit: theirs,
                            pushed: true,
                        };
                        shared.insert(w.resource.as_str(), r);
                        continue;
                    }
                    claim => {
                        let (h, holder_item) = claim.unzip();
                        lost = Some(Held {
                            resource: w.resource.clone(),
                            paths: w.paths.clone(),
                            label: w.label.clone(),
                            branch: h,
                            how: How::OtherClone { name: name.clone() },
                            unread: None,
                            holder_item: holder_item.flatten(),
                            on_origin: Some(RefAt {
                                name,
                                commit: theirs,
                            }),
                        });
                        break;
                    }
                }
            }
            // A push that timed out may have reached the remote or not:
            // git can't answer, so nothing is claimed (ticket 0024), and
            // its ref is taken back too, leased on our own commit, in case
            // it did.
            Err(NotCreated::Refused(why)) if deadline::is_timed_out(&why) => {
                created.push((name, commit, w.resource.as_str()));
                timed_out = Some(why);
                break;
            }
            Err(NotCreated::Refused(why)) => {
                notes.push(format!(
                    "warning: {} is claimed in this clone only: {name} couldn't be pushed to {} ({why}); the next claim tries again",
                    w.resource,
                    refs::REMOTE
                ));
                false
            }
        };
        shared.insert(
            w.resource.as_str(),
            SharedRef {
                name,
                commit,
                pushed,
            },
        );
    }
    if lost.is_none() && timed_out.is_none() {
        return Ok(Ok(shared));
    }
    let mut left = Vec::new();
    for (name, commit, resource) in created {
        if let Err(why) = refs::delete(root, &name, &commit) {
            left.push(Left {
                name,
                resource: resource.to_owned(),
                why,
            });
        }
    }
    match (lost, timed_out) {
        (_, Some(why)) => {
            notes.extend(left.iter().map(|l| format!("warning: {}", l.why)));
            Err(refused_timed_out(&why, notes))
        }
        (Some(held), None) => Ok(Err(Lost { held, left })),
        (None, None) => Ok(Ok(shared)),
    }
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
) -> Vec<String> {
    let mut holders: BTreeMap<&str, Vec<&Held>> = BTreeMap::new();
    let mut lines = Vec::new();
    for h in held {
        match h.branch.as_deref() {
            Some(b) => holders.entry(b).or_default().push(h),
            None => lines.push(format!(
                "not journaled: the holder of {} names no branch that can be read",
                h.resource
            )),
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
    lines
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

/// The refusal of a claim a network call of which timed out (`why`):
/// whether `origin` took its ref is unknown, so nothing is claimed and the
/// commit is refused (ticket 0024). `notes` are said too.
fn refused_timed_out(why: &str, notes: &[String]) -> String {
    let mut text = format!(
        "refused: {why}. {} didn't answer in time, so whether it holds the claim is \
         unknown: nothing is claimed, and the commit is refused. Try again once {} \
         answers.",
        refs::REMOTE,
        refs::REMOTE
    );
    for n in notes {
        text.push('\n');
        text.push_str(n);
    }
    text
}

/// Pushes again each ref of `branch`'s claims that is local only, and
/// makes one for each exclusive claim taken while the clone had no
/// `origin`. A push that fails again is noted; one that timed out is an
/// error, so the claim is refused (ticket 0024).
fn repush(
    root: &Path,
    claims: &mut [Claim],
    branch: &str,
    item: Option<&str>,
    notes: &mut Vec<String>,
) -> Result<(), String> {
    for c in claims.iter_mut().filter(|c| c.branch == branch) {
        if c.shared.is_none() && c.exclusive && !c.resource.starts_with(PATH) {
            let name = refs::name(&c.resource);
            let commit = refs::commit_for(root, &name, &c.resource, branch, item)?;
            c.shared = Some(SharedRef {
                name,
                commit,
                pushed: false,
            });
        }
        let Some(r) = c.shared.as_mut().filter(|r| !r.pushed) else {
            continue;
        };
        match refs::create(root, &r.name, &r.commit) {
            Ok(()) => r.pushed = true,
            Err(NotCreated::Lost { .. }) => {
                notes.push(format!(
                    "warning: {} was claimed here while {} was out of reach, and another clone holds it now",
                    c.resource,
                    refs::REMOTE
                ));
                // Not ours on origin: nothing of it to delete there.
                c.shared = None;
            }
            Err(NotCreated::Refused(why)) if deadline::is_timed_out(&why) => {
                return Err(refused_timed_out(&why, notes));
            }
            Err(NotCreated::Refused(why)) => notes.push(format!(
                "warning: {} is still claimed in this clone only: {} couldn't be pushed to {} ({why}); the next claim tries again",
                c.resource,
                r.name,
                refs::REMOTE
            )),
        }
    }
    Ok(())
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
    /// Warnings.
    pub notes: Vec<String>,
}

/// Lets go of every claim of `holder`, deleting its refs on `origin`, and
/// journals why when it freed something. A ref the claim recorded as not
/// pushed is deleted too when `origin` has it at our own commit (a push
/// whose acknowledgement was lost): the lease on our commit makes that
/// safe. Each of `on_origin` that names `holder`, for a holder in another
/// clone, is deleted too. A delete that timed out is an error, and nothing
/// is released (ticket 0024); one deleted before it stays deleted, and the
/// next release's lease on it says so in a warning.
pub fn release(
    lock: &Locked<'_>,
    root: &Path,
    writer: &Writer,
    holder: &str,
    why: &str,
    on_origin: &[OriginRef],
) -> Result<Freed, String> {
    let mut freed = Freed::default();
    let mut claims = lock.claims()?;
    let (gone, kept): (Vec<Claim>, Vec<Claim>) =
        claims.claims.into_iter().partition(|c| c.branch == holder);
    claims.claims = kept;
    // A remote git can't read is a warning: the refs recorded as pushed
    // are still deleted, and the run is still let go of (ticket 0017).
    let remote = git::has_remote(root, refs::REMOTE).unwrap_or_else(|e| {
        freed.notes.push(format!("warning: {e}"));
        true
    });
    let mut deleted = Vec::new();
    for r in gone.iter().filter_map(|c| c.shared.as_ref()) {
        if !r.pushed && !remote {
            continue;
        }
        match refs::delete(root, &r.name, &r.commit) {
            Ok(()) => deleted.push(r.name.clone()),
            // Whether `origin` still holds it is unknown: nothing is
            // released, so the next release leases on it again.
            Err(e) if deadline::is_timed_out(&e) => return Err(e),
            // A ref recorded as not pushed is usually not there at all.
            Err(e) if r.pushed => freed.notes.push(format!("warning: {e}")),
            Err(_) => {}
        }
    }
    freed.claims = gone.len();
    let mut resources: Vec<String> = gone.into_iter().map(|c| c.resource).collect();
    for r in on_origin {
        if !deleted.contains(&r.name) && r.holder.as_deref() == Some(holder) {
            match refs::delete(root, &r.name, &r.commit) {
                Ok(()) => {
                    resources.push(r.name.clone());
                    deleted.push(r.name.clone());
                }
                Err(e) if deadline::is_timed_out(&e) => return Err(e),
                Err(e) => freed.notes.push(format!("warning: {e}")),
            }
        }
    }
    freed.refs = deleted.len();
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
    lock.write_claims(&claims)?;
    Ok(freed)
}

/// How `release --holder` frees another run's claims: only once this
/// clone sees the run is gone, or with `force`, the user's reason for
/// freeing a run they say is abandoned. Returns its report and warnings.
pub fn release_holder(
    lock: &Locked<'_>,
    root: &Path,
    writer: &Writer,
    holder: &str,
    force: Option<&str>,
) -> Result<(String, Vec<String>), String> {
    let claims = lock.claims()?.claims;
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
    if force.is_none() && !own {
        let unreadable = if let Some(c) = here.first() {
            match gone(root, holder, &c.worktree) {
                Ok(Some(_)) => None,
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
    let freed = release(
        lock,
        root,
        writer,
        holder,
        &why,
        on_origin.as_deref().unwrap_or_default(),
    )?;
    notes.extend(freed.notes.iter().cloned());
    let report = if freed.claims == 0 && freed.refs == 0 {
        let mut holders: Vec<String> = claims.iter().map(|c| c.branch.clone()).collect();
        holders.extend(on_origin.iter().flatten().filter_map(|r| r.holder.clone()));
        holders.sort();
        holders.dedup();
        let listed = if holders.is_empty() {
            "nobody holds a claim".to_owned()
        } else {
            let names: Vec<String> = holders.iter().map(|h| format!("`{h}`")).collect();
            format!("the holders are {}", names.join(", "))
        };
        format!(
            "`{holder}` holds no claim here or on {}; {listed}",
            refs::REMOTE
        )
    } else {
        released(holder, &freed)
    };
    Ok((report, notes))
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

/// Lets go of every run that is gone (its branch deleted or its worktree
/// removed): releases its claims, closes each of its open starts with an
/// `outcome-unknown` event, so the history never ends on an open start,
/// and clears each of its pairs still in conflict (ticket 0017).
/// Returns what it did, a line each.
///
/// A run whose liveness can't be read (git can't answer, the worktree's
/// path can't be checked) is kept, never released or closed, with a note
/// naming it and the error (ticket 0013): only a run known to be gone is
/// let go of. So is a gone run whose release timed out (ticket 0024): no
/// claim of it is released and no `outcome-unknown` journaled.
pub fn sweep(lock: &Locked<'_>, root: &Path, writer: &Writer) -> Result<Vec<String>, String> {
    let mut notes = Vec::new();
    for (branch, worktree) in runs(lock)? {
        let why = match gone(root, &branch, &worktree) {
            Ok(Some(why)) => why,
            Ok(None) => continue,
            Err(e) => {
                notes.push(format!(
                    "warning: kept the run on `{branch}`, whose liveness can't be read: {e}"
                ));
                continue;
            }
        };
        let freed = match release(lock, root, writer, &branch, &why, &[]) {
            Ok(freed) => freed,
            // A call that timed out can't say what `origin` holds: the run
            // is kept whole, its claims and its open starts (ticket 0024).
            Err(e) if deadline::is_timed_out(&e) => {
                notes.push(format!(
                    "warning: kept the run on `{branch}` ({why}): its release timed out: {e}"
                ));
                continue;
            }
            Err(e) => return Err(e),
        };
        notes.extend(freed.notes);
        let events = lock.events()?;
        for s in open_starts(&events)
            .into_iter()
            .filter(|s| s.branch.as_deref() == Some(branch.as_str()))
        {
            let item = start_item(s).cloned().unwrap_or_default();
            lock.append(
                Kind::OutcomeUnknown {
                    item,
                    start: s.id.clone(),
                    why: why.clone(),
                },
                writer,
            )?;
        }
        // Its branch is never merged again: each pair of it still in
        // conflict is cleared, saying why (ticket 0017).
        for e in crate::watch::clear(lock, writer, |side| (side == branch).then(|| why.clone()))? {
            if let Kind::Cleared { a, b, .. } = &e.kind {
                notes.push(format!("cleared the conflict of `{a}` / `{b}` ({})", e.id));
            }
        }
        notes.push(format!("let go of the run on `{branch}`: {why}"));
    }
    Ok(notes)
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
        ]
    }

    #[test]
    fn a_second_refusal_on_the_same_pair_and_resource_journals_nothing() {
        let dir =
            std::env::temp_dir().join(format!("shuyi-crew-claim-dedup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = crate::store::Store::at(dir.clone()).unwrap_or_else(|e| panic!("{e}"));
        let lock = store.lock().unwrap_or_else(|e| panic!("{e}"));
        let b = Writer {
            branch: Some("b".to_owned()),
            head: None,
            unreadable: None,
        };
        let on = |resource: &str, holder: &str| Held {
            resource: resource.to_owned(),
            paths: vec![],
            label: None,
            branch: Some(holder.to_owned()),
            how: How::Exclusive {
                worktree: "w".to_owned(),
            },
            unread: None,
            holder_item: Some(format!("item-{holder}")),
            on_origin: None,
        };
        let journal = |held: &[Held]| {
            let events = lock.events().unwrap_or_else(|e| panic!("{e}"));
            journal_refusals(&lock, &b, &events, Some("0002"), held)
        };
        // Two holders: two events.
        let lines = journal(&[on("x", "a"), on("y", "c")]);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].starts_with("journaled E1: `plan` has the edge item-a → 0002"));
        assert!(lines[1].starts_with("journaled E2: "));
        // Again: nothing new, each naming its event.
        let lines = journal(&[on("x", "a"), on("y", "c")]);
        assert!(
            lines[0].starts_with("already journaled as E1: "),
            "{lines:?}"
        );
        assert!(
            lines[1].starts_with("already journaled as E2: "),
            "{lines:?}"
        );
        // Another resource of the same holder is new.
        let lines = journal(&[on("z", "a")]);
        assert!(lines[0].starts_with("journaled E3: "), "{lines:?}");
        assert_eq!(lock.events().map(|e| e.len()), Ok(3));
        drop(lock);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_edge_line_names_the_edge_or_why_there_is_none() {
        assert_eq!(
            edge_line("a", Some("0001"), Some("0002")),
            "`plan` has the edge 0001 → 0002: 0002 waits for 0001 (branch `a`)"
        );
        assert!(edge_line("a", None, Some("0002")).contains("holds 0002 naming that branch"));
        assert!(edge_line("a", Some("0002"), Some("0002")).contains("works 0002 too"));
        assert!(edge_line("a", Some("0001"), None).contains("no open start"));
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
    fn the_refusal_gives_three_safe_steps_and_never_offers_force() {
        let text = refusal(&every_case(false), &["a note".to_owned()]);
        for step in [
            "This is not a question for the user",
            "1. commit what doesn't need it",
            "2. if your item can't go on without it, report a blocking problem: `shuyi-crew problem",
            "3. or wait for that run to land",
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
            notes: Vec::new(),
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
        };
        let wanted = wanted(&["other.txt".to_owned()], None).unwrap_or_else(|e| panic!("{e}"));
        let lines = held_elsewhere(&[held("path:rules.txt", true)], &wanted, "new");
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(
            lines[0]
                .line()
                .contains("path:rules.txt is held exclusively by branch `old`")
        );
        // Its own branch, or a `path:` claim that isn't exclusive, refuses
        // nothing.
        assert_eq!(
            held_elsewhere(&[held("path:rules.txt", true)], &wanted, "old"),
            Vec::<Held>::new()
        );
        assert_eq!(
            held_elsewhere(&[held("path:rules.txt", false)], &wanted, "new"),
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
        };
        let want = |exclusive: bool| Wanted {
            resource: "rules".to_owned(),
            exclusive,
            paths: vec!["rules.txt".to_owned()],
            label: None,
        };
        let how = |c: bool, w: bool| {
            held_elsewhere(&[held(c)], &[want(w)], "b")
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
        assert_eq!(how(false, true), [How::ThisWriteNeedsIt { worktree }]);
        assert_eq!(how(false, false), []);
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
