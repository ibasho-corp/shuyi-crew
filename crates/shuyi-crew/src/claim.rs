//! Claims that grow on first write: `shuyi-crew claim`, `release`, and the
//! sweep that lets go of a run that is gone (`docs/live-state.md`).
//!
//! A run is a branch: one item, one branch, one worktree. It is live while
//! its branch and its worktree both exist; a crashed chat leaves both, so
//! its claims hold until the branch lands or is deleted, or someone runs
//! `shuyi-crew release --holder <branch>`.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use serde::Deserialize;

use crate::git;
use crate::refs::{self, NotCreated};
use crate::store::{
    Claim, Event, Kind, Locked, RefAt, SharedRef, Writer, open_item, open_refusals, open_starts,
    parent_holder, start_item,
};

/// A resource a write needs, and the paths that need it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Wanted {
    /// The resource's id.
    pub resource: String,
    /// Whether no other run may write it at once.
    pub exclusive: bool,
    /// The paths written that fall in it.
    pub paths: Vec<String>,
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
}

/// The resources writing `paths` needs: those the project's `resources`
/// command printed (`listed`, its JSON), then each path as its own
/// resource `path:<path>`, never exclusive.
pub fn wanted(paths: &[String], listed: Option<serde_json::Value>) -> Result<Vec<Wanted>, String> {
    let mut wanted = Vec::new();
    if let Some(listed) = listed {
        let listed: Listed = serde_json::from_value(listed).map_err(|e| {
            format!(
                "its JSON isn't `{{\"resources\": [{{\"id\", \"exclusive\", \"paths\"}}]}}`: {e}"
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
            });
        }
    }
    wanted.extend(paths.iter().map(|p| Wanted {
        resource: format!("path:{p}"),
        exclusive: false,
        paths: vec![p.clone()],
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

/// Claims `wanted` for `branch`, whose worktree is `worktree`, after
/// letting go of runs that are gone. Refused, claiming nothing, when
/// another live run holds a wanted resource that is exclusive: the error
/// names each holder, the `refused` event journaled for it (ticket 0016)
/// and `shuyi-crew release`, each ref a rollback left on `origin`, and
/// every warning of the call.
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
    for r in &mut refusals {
        r.holder_item = open_item(&open, &r.holder).cloned();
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
                refusals = vec![lost.refusal];
                left = lost.left;
            }
        }
    }
    if !refusals.is_empty() {
        // Every note of the call (the sweep's, a run kept because its
        // liveness can't be read, a ref pushed local only) explains a
        // refusal too: none is dropped (tickets 0013 and 0016).
        let journaled = journal_refusals(lock, writer, &events, item.as_deref(), &refusals);
        return Err(refusal(&refusals, &journaled, &left, &branch, &done.notes));
    }
    if remote {
        repush(root, &mut claims.claims, &branch, &mut done.notes);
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

/// One resource a claim was refused on.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Refusal {
    /// The refusal's line.
    line: String,
    /// The resource.
    resource: String,
    /// The branch that holds it.
    holder: String,
    /// The item of the holder's open start, when known.
    holder_item: Option<String>,
    /// For a holder in another clone, its ref and the commit it is at.
    on_origin: Option<RefAt>,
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

/// What [`push_refs`] found when another clone holds a resource.
struct Lost {
    /// The refusal.
    refusal: Refusal,
    /// The refs the rollback left on `origin`.
    left: Vec<Left>,
}

/// The `refused` events of `refusals`, one per holder, for each the line
/// that names it: journaled now, or, when an open one of this writer's
/// branch already names the holder and every resource (and, in another
/// clone, the same ref at the same commit), that one, and nothing written.
fn journal_refusals(
    lock: &Locked<'_>,
    writer: &Writer,
    events: &[Event],
    item: Option<&str>,
    refusals: &[Refusal],
) -> Vec<String> {
    let mut holders: BTreeMap<&str, Vec<&Refusal>> = BTreeMap::new();
    for r in refusals {
        holders.entry(r.holder.as_str()).or_default().push(r);
    }
    let open = open_refusals(events);
    let mut lines = Vec::new();
    for (holder, held) in holders {
        let holder_item = held.iter().find_map(|r| r.holder_item.clone());
        let covered = |r: &Refusal| {
            open.iter().find(|e| {
                e.branch == writer.branch
                    && matches!(&e.kind, Kind::Refused { resources, holder_branch, refs, .. }
                        if holder_branch == holder
                            && resources.contains(&r.resource)
                            && r.on_origin.as_ref().is_none_or(|at| refs.contains(at)))
            })
        };
        let fresh: Vec<&Refusal> = held
            .iter()
            .copied()
            .filter(|r| covered(r).is_none())
            .collect();
        let edge = edge_line(holder, holder_item.as_deref(), item);
        if fresh.is_empty() {
            let ids: BTreeSet<&str> = held
                .iter()
                .filter_map(|r| covered(r).map(|e| e.id.as_str()))
                .collect();
            let ids: Vec<&str> = ids.into_iter().collect();
            lines.push(format!("already journaled as {}: {edge}", ids.join(", ")));
            continue;
        }
        let mut resources: Vec<String> = fresh.iter().map(|r| r.resource.clone()).collect();
        resources.dedup();
        let refs: Vec<RefAt> = fresh.iter().filter_map(|r| r.on_origin.clone()).collect();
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

/// The error of a refused claim of `branch`: each refusal's line, what
/// was journaled, how to go on, each ref left on `origin`, and the notes.
fn refusal(
    refusals: &[Refusal],
    journaled: &[String],
    left: &[Left],
    branch: &str,
    notes: &[String],
) -> String {
    let mut text = String::from("refused: this write needs what another live run holds:\n");
    for r in refusals {
        text.push_str(&r.line);
        text.push('\n');
    }
    for line in journaled {
        let _ = writeln!(text, "Recorded: {line}.");
    }
    text.push_str(
        "Wait for that run to land, or, once it is over, free its claims with \
         `shuyi-crew release --holder <branch>`.",
    );
    for l in left {
        let _ = write!(
            text,
            "\nLeft on {}: {} ({}), which this call pushed and couldn't take back ({}). \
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
        );
    }
    for note in notes {
        text.push('\n');
        text.push_str(note);
    }
    text
}

/// A refusal for each resource in `wanted` that another branch than
/// `branch` holds, when it or the claim is exclusive; and one for each
/// `path:` resource another branch holds exclusively, which only an
/// older version could claim (the project's `resources` command may since
/// name that resource otherwise, so no id here ties the two): until it
/// lets go, no claim is taken.
fn held_elsewhere(claims: &[Claim], wanted: &[Wanted], branch: &str) -> Vec<Refusal> {
    let refusal = |line: String, c: &Claim| Refusal {
        line,
        resource: c.resource.clone(),
        holder: c.branch.clone(),
        holder_item: None,
        on_origin: None,
    };
    let mut found: Vec<Refusal> = claims
        .iter()
        .filter(|c| c.branch != branch && c.exclusive && c.resource.starts_with("path:"))
        .map(|c| {
            refusal(
                format!(
                    "  {} is held exclusively by branch `{}` (worktree {}), a claim only an \
                     older shuyi-crew made: no claim is taken until it lets go",
                    c.resource, c.branch, c.worktree
                ),
                c,
            )
        })
        .collect();
    for w in wanted {
        for c in claims.iter().filter(|c| c.resource == w.resource) {
            if c.branch != branch && (c.exclusive || w.exclusive) {
                found.push(refusal(
                    format!(
                        "  {} ({}) is held exclusively by branch `{}` (worktree {})",
                        w.resource,
                        w.paths.join(", "),
                        c.branch,
                        c.worktree
                    ),
                    c,
                ));
            }
        }
    }
    found
}

/// Pushes a ref for each exclusive resource of `new`, each naming `item`,
/// the run's: `Ok` with each resource's ref, or, when another clone holds
/// one, `Err` with its refusal, the refs this call made taken back, so a
/// refusal claims nothing, and those it couldn't take back. A push that
/// can't reach the remote leaves the ref local only, with a note.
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
                    _ => {
                        let (holder, holder_item) = claim.unwrap_or_default();
                        lost = Some(Refusal {
                            line: format!(
                                "  {} ({}) is held exclusively by branch `{}` in another clone ({name} on {})",
                                w.resource,
                                w.paths.join(", "),
                                if holder.is_empty() {
                                    "unknown"
                                } else {
                                    &holder
                                },
                                refs::REMOTE
                            ),
                            resource: w.resource.clone(),
                            holder,
                            holder_item,
                            on_origin: Some(RefAt {
                                name,
                                commit: theirs,
                            }),
                        });
                        break;
                    }
                }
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
    let Some(refusal) = lost else {
        return Ok(Ok(shared));
    };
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
    Ok(Err(Lost { refusal, left }))
}

/// Pushes again each ref of `branch`'s claims that is local only.
fn repush(root: &Path, claims: &mut [Claim], branch: &str, notes: &mut Vec<String>) {
    for c in claims.iter_mut().filter(|c| c.branch == branch) {
        if let Some(r) = c.shared.as_mut().filter(|r| !r.pushed) {
            match refs::create(root, &r.name, &r.commit) {
                Ok(()) => r.pushed = true,
                Err(NotCreated::Lost { .. }) => notes.push(format!(
                    "warning: {} was claimed here while {} was out of reach, and another clone holds it now",
                    c.resource,
                    refs::REMOTE
                )),
                Err(NotCreated::Refused(_)) => {}
            }
        }
    }
}

/// Lets go of every claim of `holder`, deleting the refs it pushed, and
/// journals why. With `remote_too`, also deletes the refs on `origin`
/// whose commit names `holder`, for a holder in another clone. Returns
/// warnings.
pub fn release(
    lock: &Locked<'_>,
    root: &Path,
    writer: &Writer,
    holder: &str,
    why: &str,
    remote_too: bool,
) -> Result<Vec<String>, String> {
    let mut notes = Vec::new();
    let mut claims = lock.claims()?;
    let (gone, kept): (Vec<Claim>, Vec<Claim>) =
        claims.claims.into_iter().partition(|c| c.branch == holder);
    claims.claims = kept;
    let mut deleted = Vec::new();
    for c in &gone {
        if let Some(r) = c.shared.as_ref().filter(|r| r.pushed) {
            match refs::delete(root, &r.name, &r.commit) {
                Ok(()) => deleted.push(r.name.clone()),
                Err(e) => notes.push(format!("warning: {e}")),
            }
        }
    }
    let mut resources: Vec<String> = gone.into_iter().map(|c| c.resource).collect();
    if remote_too && git::has_remote(root, refs::REMOTE)? {
        for (name, commit) in refs::list(root, &format!("{}*", refs::PREFIX))? {
            if !deleted.contains(&name)
                && refs::holder(root, &name, &commit).as_deref() == Some(holder)
            {
                match refs::delete(root, &name, &commit) {
                    Ok(()) => resources.push(name),
                    Err(e) => notes.push(format!("warning: {e}")),
                }
            }
        }
    }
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
    Ok(notes)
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
/// removed): releases its claims, and closes each of its open starts with
/// an `outcome-unknown` event, so the history never ends on an open start.
/// Returns what it did, a line each.
///
/// A run whose liveness can't be read (git can't answer, the worktree's
/// path can't be checked) is kept, never released or closed, with a note
/// naming it and the error (ticket 0013): only a run known to be gone is
/// let go of.
pub fn sweep(lock: &Locked<'_>, root: &Path, writer: &Writer) -> Result<Vec<String>, String> {
    let mut notes = Vec::new();
    for (branch, worktree) in runs(lock)? {
        let gone = match git::has_branch(root, &branch) {
            Ok(false) => Ok(Some(format!("branch `{branch}` is gone"))),
            Ok(true) => match Path::new(&worktree).try_exists() {
                Ok(true) => Ok(None),
                Ok(false) => Ok(Some(format!("worktree {worktree} is gone"))),
                Err(e) => Err(format!("worktree {worktree} can't be checked: {e}")),
            },
            Err(e) => Err(e),
        };
        let why = match gone {
            Ok(Some(why)) => why,
            Ok(None) => continue,
            Err(e) => {
                notes.push(format!(
                    "warning: kept the run on `{branch}`, whose liveness can't be read: {e}"
                ));
                continue;
            }
        };
        notes.extend(release(lock, root, writer, &branch, &why, false)?);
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
                .line
                .contains("path:rules.txt is held exclusively by branch `old`")
        );
        assert_eq!(lines[0].holder, "old");
        // Its own branch, or a `path:` claim that isn't exclusive, refuses
        // nothing.
        assert_eq!(
            held_elsewhere(&[held("path:rules.txt", true)], &wanted, "old"),
            Vec::<Refusal>::new()
        );
        assert_eq!(
            held_elsewhere(&[held("path:rules.txt", false)], &wanted, "new"),
            Vec::<Refusal>::new()
        );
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
        let on = |resource: &str, holder: &str| Refusal {
            line: String::new(),
            resource: resource.to_owned(),
            holder: holder.to_owned(),
            holder_item: Some(format!("item-{holder}")),
            on_origin: None,
        };
        let journal = |refusals: &[Refusal]| {
            let events = lock.events().unwrap_or_else(|e| panic!("{e}"));
            journal_refusals(&lock, &b, &events, Some("0002"), refusals)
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
        assert!(edge_line("a", Some("0001"), None).contains("no open start"));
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
