//! Claims that grow on first write: `shuyi-crew claim`, `release`, and the
//! sweep that lets go of a run that is gone (`docs/live-state.md`).
//!
//! A run is a branch: one item, one branch, one worktree. It is live while
//! its branch and its worktree both exist; a crashed chat leaves both, so
//! its claims hold until the branch lands or is deleted, or someone runs
//! `shuyi-crew release --holder <branch>`.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::git;
use crate::refs::{self, NotCreated};
use crate::store::{
    Claim, Kind, Locked, SharedRef, Writer, open_starts, parent_holder, start_item,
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
/// names each holder and `shuyi-crew release`.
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
    // A sub-agent's branch claims as its parent (ticket 3708): one holder.
    let (branch, worktree) = match parent_holder(&lock.events()?, &branch) {
        Some((parent, at)) => (parent, at),
        None => (branch, worktree.to_owned()),
    };
    let worktree = worktree.as_str();
    let mut claims = lock.claims()?;

    let mut refusals = held_elsewhere(&claims.claims, wanted, &branch);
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
    if refusals.is_empty() && remote {
        match push_refs(root, &new, &branch, &mut done.notes)? {
            Ok(pushed) => shared = pushed,
            Err(lost) => refusals = lost,
        }
    }
    if !refusals.is_empty() {
        // The sweep's notes (a run kept because its liveness can't be
        // read) explain a refusal too: they are never dropped.
        let notes: String = done.notes.iter().flat_map(|n| ["\n", n.as_str()]).collect();
        return Err(format!(
            "refused: this write needs what another live run holds:\n{}\n\
             Wait for that run to land, or, once it is over, free its claims with \
             `shuyi-crew release --holder <branch>`.{notes}",
            refusals.join("\n")
        ));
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

/// A line for each resource in `wanted` that another branch than
/// `branch` holds, when it or the claim is exclusive; and one for each
/// `path:` resource another branch holds exclusively, which only an
/// older version could claim (the project's `resources` command may since
/// name that resource otherwise, so no id here ties the two): until it
/// lets go, no claim is taken.
fn held_elsewhere(claims: &[Claim], wanted: &[Wanted], branch: &str) -> Vec<String> {
    let mut lines: Vec<String> = claims
        .iter()
        .filter(|c| c.branch != branch && c.exclusive && c.resource.starts_with("path:"))
        .map(|c| {
            format!(
                "  {} is held exclusively by branch `{}` (worktree {}), a claim only an \
                 older shuyi-crew made: no claim is taken until it lets go",
                c.resource, c.branch, c.worktree
            )
        })
        .collect();
    for w in wanted {
        for c in claims.iter().filter(|c| c.resource == w.resource) {
            if c.branch != branch && (c.exclusive || w.exclusive) {
                lines.push(format!(
                    "  {} ({}) is held exclusively by branch `{}` (worktree {})",
                    w.resource,
                    w.paths.join(", "),
                    c.branch,
                    c.worktree
                ));
            }
        }
    }
    lines
}

/// Pushes a ref for each exclusive resource of `new`: `Ok` with each
/// resource's ref, or, when another clone holds one, `Err` with a line for
/// it, the refs this call made taken back, so a refusal claims nothing. A
/// push that can't reach the remote leaves the ref local only, with a note.
fn push_refs<'w>(
    root: &Path,
    new: &[&'w Wanted],
    branch: &str,
    notes: &mut Vec<String>,
) -> Result<Result<BTreeMap<&'w str, SharedRef>, Vec<String>>, String> {
    let mut shared = BTreeMap::new();
    let mut created: Vec<(String, String)> = Vec::new();
    let mut lost = None;
    for w in new.iter().filter(|w| w.exclusive) {
        let name = refs::name(&w.resource);
        let commit = refs::commit_for(root, &name, &w.resource, branch)?;
        let pushed = match refs::create(root, &name, &commit) {
            Ok(()) => {
                created.push((name.clone(), commit.clone()));
                true
            }
            Err(NotCreated::Lost { commit: theirs }) => {
                match refs::holder(root, &name, &theirs) {
                    // Ours, from another clone of the same branch.
                    Some(h) if h == branch => {
                        let r = SharedRef {
                            name,
                            commit: theirs,
                            pushed: true,
                        };
                        shared.insert(w.resource.as_str(), r);
                        continue;
                    }
                    h => {
                        lost = Some(format!(
                            "  {} ({}) is held exclusively by branch `{}` in another clone ({name} on {})",
                            w.resource,
                            w.paths.join(", "),
                            h.as_deref().unwrap_or("unknown"),
                            refs::REMOTE
                        ));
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
    let Some(lost) = lost else {
        return Ok(Ok(shared));
    };
    for (name, commit) in &created {
        if let Err(e) = refs::delete(root, name, commit) {
            notes.push(format!("warning: {e}"));
        }
    }
    Ok(Err(vec![lost]))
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
        assert!(lines[0].contains("path:rules.txt is held exclusively by branch `old`"));
        // Its own branch, or a `path:` claim that isn't exclusive, refuses
        // nothing.
        assert_eq!(
            held_elsewhere(&[held("path:rules.txt", true)], &wanted, "old"),
            Vec::<String>::new()
        );
        assert_eq!(
            held_elsewhere(&[held("path:rules.txt", false)], &wanted, "new"),
            Vec::<String>::new()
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
