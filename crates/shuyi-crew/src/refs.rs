//! An exclusive claim's shared ref on `origin`,
//! `refs/shuyi-crew/claims/res/<h>`, created by compare-and-swap so that
//! two clones never hold one resource at once (ADR-0187 §1); the land
//! lock, `refs/shuyi-crew/land`, is taken the same way (ticket 3704), and
//! so are a project's reserved ids, `refs/shuyi-crew/ids/<kind>/<number>`
//! (tickets 0032 and 0034, [`crate::ids`]).
//!
//! Copied from Shuyi Engine's `crates/cli/src/refs.rs` (its `main` of
//! 2026-12-12) and cut to what a claim needs, its namespace Shuyi Crew's.
//!
//! A ref is created with an empty lease (`git push
//! --force-with-lease=<ref>: origin <commit>:<ref>`), which fails when the
//! ref exists. The commit is made for that one ref: the empty tree with no
//! parent, its message naming the ref, the resource, the branch, the item
//! of the run's open start when it has one (`Item:`, ticket 0016) and a
//! random nonce. It never carries `HEAD`'s tree, so a claim publishes no
//! file. A push git reports as up to date counts as lost. A ref is deleted
//! with a lease on its own commit, so a run never deletes another's. The
//! pushes skip the pre-push hook (`--no-verify`): they carry no code.

use std::collections::hash_map::RandomState;
use std::fmt::Write as _;
use std::hash::{BuildHasher as _, Hasher as _};
use std::path::Path;

use sha2::{Digest as _, Sha256};

use crate::git;

/// The remote the refs live on.
pub const REMOTE: &str = "origin";
/// Where the claim refs live.
pub const PREFIX: &str = "refs/shuyi-crew/claims/res/";

const BRANCH: &str = "Branch: ";
const ITEM: &str = "Item: ";
const IDENTITY: &str = "shuyi-crew refs";
const IDENTITY_EMAIL: &str = "refs@shuyi-crew.invalid";

/// The ref of `resource`: [`PREFIX`] and the first 16 hex digits of the
/// id's SHA-256, since a ref can't hold every character an id may.
pub fn name(resource: &str) -> String {
    let digest = Sha256::digest(resource.as_bytes());
    digest[..8].iter().fold(PREFIX.to_owned(), |mut name, b| {
        let _ = write!(name, "{b:02x}");
        name
    })
}

/// Why [`create`] made no ref.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotCreated {
    /// The ref exists at `commit`: another run holds the resource.
    Lost {
        /// The commit it points at.
        commit: String,
    },
    /// The push failed for another reason (offline, no rights): the reason.
    Refused(String),
}

/// Pushes `commit`, made by [`commit_for`], as `name` with an empty lease.
/// `Ok` too when `name` is found at `commit` already: the commit is made
/// for one ref and carries a nonce, so only an earlier push of ours put it
/// there.
pub fn create(root: &Path, name: &str, commit: &str) -> Result<(), NotCreated> {
    match push(
        root,
        &format!("--force-with-lease={name}:"),
        &format!("{commit}:{name}"),
        name,
    ) {
        Ok(()) => Ok(()),
        Err(Pushed::Lost) => match listed(root, name) {
            // Our own commit, made for this one push: an earlier push
            // reached the remote and its acknowledgement was lost.
            Ok(Some(found)) if found == commit => Ok(()),
            Ok(Some(found)) => Err(NotCreated::Lost { commit: found }),
            Ok(None) => Err(NotCreated::Refused(format!("{name} was not created"))),
            Err(why) => Err(NotCreated::Refused(why)),
        },
        Err(Pushed::Refused(why)) => Err(NotCreated::Refused(why)),
    }
}

/// Deletes `name` from [`REMOTE`] when it still points at `own`.
pub fn delete(root: &Path, name: &str, own: &str) -> Result<(), String> {
    push(
        root,
        &format!("--force-with-lease={name}:{own}"),
        &format!(":{name}"),
        name,
    )
    .map_err(|p| match p {
        Pushed::Lost => format!("{name} was not deleted: it no longer points at {own}"),
        Pushed::Refused(why) => format!("{name} was not deleted: {why}"),
    })
}

/// Moves `name` on [`REMOTE`] from `old` to `new`, only while it still
/// points at `old`.
pub fn replace(root: &Path, name: &str, old: &str, new: &str) -> Result<(), String> {
    push(
        root,
        &format!("--force-with-lease={name}:{old}"),
        // No `+`: it would force the update past a stale lease.
        &format!("{new}:{name}"),
        name,
    )
    .map_err(|p| match p {
        Pushed::Lost => format!("{name} was not moved: it no longer points at {old}"),
        Pushed::Refused(why) => format!("{name} was not moved: {why}"),
    })
}

/// The commit `name` (a full ref) points at on [`REMOTE`], if it exists
/// there. `ls-remote` matches a pattern's last components too
/// (`refs/heads/refs/shuyi-crew/land` for `refs/shuyi-crew/land`): only the
/// ref of that exact name counts.
pub fn listed(root: &Path, name: &str) -> Result<Option<String>, String> {
    Ok(exact(list(root, name)?, name))
}

/// Whether the ref `name`, where [`REMOTE`] is pushed to, holds `commit`:
/// at it, or at one that descends from it, fetched without writing a ref
/// when this clone doesn't have it. An error when that can't be told: it
/// can't be read, it is pushed to several places, or this clone is shallow
/// and may lack the commits between.
pub fn holds(root: &Path, name: &str, commit: &str) -> Result<bool, String> {
    // A `pushurl` may name another repository than the one fetched from.
    let urls = git::text(root, &["remote", "get-url", "--push", "--all", REMOTE])?;
    let mut urls = urls.lines();
    let (Some(url), None) = (urls.next(), urls.next()) else {
        return Err(format!("{REMOTE} is pushed to several places"));
    };
    let Some(now) = exact(list_at(root, url, name)?, name) else {
        return Ok(false);
    };
    if now == commit || is_ancestor(root, commit, &now)? == Some(true) {
        return Ok(true);
    }
    if is_ancestor(root, &now, commit)? == Some(true) {
        return Ok(false);
    }
    fetch_commits_from(root, url, &[name.to_owned()])?;
    match is_ancestor(root, commit, &now)? {
        Some(true) => Ok(true),
        Some(false) if git::text(root, &["rev-parse", "--is-shallow-repository"])? == "false" => {
            Ok(false)
        }
        _ => Err(format!(
            "whether {now}, its {name}, descends from {commit} can't be told in this clone"
        )),
    }
}

/// Whether `old` is an ancestor of `new`, as far as this clone's history
/// goes; `None` when it lacks one of them.
pub fn is_ancestor(root: &Path, old: &str, new: &str) -> Result<Option<bool>, String> {
    let out = git::run(root, &["merge-base", "--is-ancestor", old, new])?;
    Ok(match out.status.code() {
        Some(0) => Some(true),
        Some(1) => Some(false),
        _ => None,
    })
}

/// The commit of the ref named exactly `name` among `found`.
fn exact(found: Vec<(String, String)>, name: &str) -> Option<String> {
    found
        .into_iter()
        .find(|(found, _)| found == name)
        .map(|(_, commit)| commit)
}

/// The refs on [`REMOTE`] matching `pattern`, with their commits.
pub fn list(root: &Path, pattern: &str) -> Result<Vec<(String, String)>, String> {
    list_at(root, REMOTE, pattern)
}

/// The refs of the remote or URL `at` matching `pattern`, with their
/// commits.
fn list_at(root: &Path, at: &str, pattern: &str) -> Result<Vec<(String, String)>, String> {
    let out = git::text(root, &["ls-remote", at, pattern])?;
    Ok(out
        .lines()
        .filter_map(|l| {
            let (commit, name) = l.split_once('\t')?;
            Some((name.trim().to_owned(), commit.trim().to_owned()))
        })
        .collect())
}

/// The branch the commit `commit` of [`REMOTE`]'s `name` names, fetched
/// without writing a ref or `FETCH_HEAD`.
pub fn holder(root: &Path, name: &str, commit: &str) -> Option<String> {
    claim_of(root, name, commit).map(|(branch, _)| branch)
}

/// The branch and, when its run had an open start, the item the claim
/// commit `commit` of [`REMOTE`]'s `name` names (ticket 0016): `None` when
/// it can't be read or names no branch.
pub fn claim_of(root: &Path, name: &str, commit: &str) -> Option<(String, Option<String>)> {
    read_claim(&message(root, name, commit)?)
}

/// The branch and the item a claim commit's message names.
fn read_claim(message: &str) -> Option<(String, Option<String>)> {
    let field = |prefix: &str| {
        message
            .lines()
            .find_map(|l| l.strip_prefix(prefix))
            .map(|v| v.trim().to_owned())
            .filter(|v| !v.is_empty())
    };
    Some((field(BRANCH)?, field(ITEM)))
}

/// The message of the commit `commit` of [`REMOTE`]'s `name`, fetched
/// without writing a ref or `FETCH_HEAD`.
pub fn message(root: &Path, name: &str, commit: &str) -> Option<String> {
    fetch_commits(root, &[name.to_owned()]).ok()?;
    message_here(root, commit)
}

/// Fetches the commits [`REMOTE`]'s refs `names` point at, in one fetch,
/// without writing a ref or `FETCH_HEAD`, making a tag or fetching a
/// submodule. A name `origin` doesn't have fails the fetch.
pub fn fetch_commits(root: &Path, names: &[String]) -> Result<(), String> {
    fetch_commits_from(root, REMOTE, names)
}

/// [`fetch_commits`] from the remote or URL `from`.
fn fetch_commits_from(root: &Path, from: &str, names: &[String]) -> Result<(), String> {
    let mut args = vec![
        "fetch",
        "--quiet",
        "--no-tags",
        "--no-recurse-submodules",
        "--no-write-fetch-head",
        "--refmap=",
        from,
    ];
    args.extend(names.iter().map(String::as_str));
    git::text(root, &args).map(|_| ())
}

/// The branch and the item the claim commit `commit`, already in this
/// clone (its ref fetched by [`fetch_commits`]), names: `None` when it
/// can't be read or names no branch.
pub fn claim_here(root: &Path, commit: &str) -> Option<(String, Option<String>)> {
    read_claim(&message_here(root, commit)?)
}

/// The message of the commit `commit`, already in this clone.
fn message_here(root: &Path, commit: &str) -> Option<String> {
    let text = git::text(root, &["cat-file", "commit", commit]).ok()?;
    text.split_once("\n\n")
        .map(|(_, message)| message.to_owned())
}

/// How a push of one ref went wrong.
enum Pushed {
    /// The lease failed, or git found nothing to do.
    Lost,
    /// Anything else: the reason.
    Refused(String),
}

/// Pushes `refspec` to [`REMOTE`] with `lease`, and reads what
/// `--porcelain` says of `name`.
fn push(root: &Path, lease: &str, refspec: &str, name: &str) -> Result<(), Pushed> {
    let out = git::run(
        root,
        &["push", "--porcelain", "--no-verify", lease, REMOTE, refspec],
    )
    .map_err(Pushed::Refused)?;
    let text = String::from_utf8_lossy(&out.stdout);
    let line = text.lines().find_map(|line| {
        let mut fields = line.splitn(3, '\t');
        let flag = fields.next()?;
        let to = fields.next()?.rsplit_once(':')?.1;
        (to == name).then(|| {
            (
                flag.to_owned(),
                fields.next().unwrap_or("").trim().to_owned(),
            )
        })
    });
    match line {
        Some((flag, _)) if matches!(flag.as_str(), "*" | "-" | " " | "+") => Ok(()),
        Some((flag, _)) if flag == "=" => Err(Pushed::Lost),
        // Two pushes that both saw the ref absent: the remote rejects the
        // second one's update, and the caller looks at what is there.
        Some((_, summary))
            if summary.contains("stale info")
                || summary.contains("already exists")
                || summary.contains("fetch first") =>
        {
            Err(Pushed::Lost)
        }
        Some((_, summary)) => Err(Pushed::Refused(summary)),
        None => Err(Pushed::Refused(git::reason(&out))),
    }
}

/// A commit of the empty tree with no parent, made for `name`: its
/// message names the ref, `resource`, `branch`, the item of the run's open
/// start when it has one (ticket 0016), and a nonce.
pub fn commit_for(
    root: &Path,
    name: &str,
    resource: &str,
    branch: &str,
    item: Option<&str>,
) -> Result<String, String> {
    commit_with(root, &claim_message(name, resource, branch, item))
}

/// The message of a claim commit, before its nonce.
fn claim_message(name: &str, resource: &str, branch: &str, item: Option<&str>) -> String {
    let mut message = format!("Claim {name}\n\nResource: {resource}\n{BRANCH}{branch}");
    if let Some(item) = item {
        let _ = write!(message, "\n{ITEM}{item}");
    }
    message
}

/// A commit of the empty tree with no parent whose message is `message`
/// and a random nonce, so no two are the same commit.
pub fn commit_with(root: &Path, message: &str) -> Result<String, String> {
    commit_on(root, message, None)
}

/// [`commit_with`], a child of `parent` when given (a commit this clone
/// has), so that a push replacing `parent` with it is a fast-forward,
/// which a project's pre-push hook refusing forced updates lets through
/// (ticket 0181).
pub fn commit_on(root: &Path, message: &str, parent: Option<&str>) -> Result<String, String> {
    // Standard input is empty: the empty tree.
    let tree = git::text(root, &["hash-object", "-t", "tree", "-w", "--stdin"])?;
    let message = format!("{message}\nNonce: {:016x}\n", nonce());
    let mut args = vec!["commit-tree", &tree, "-m", &message];
    if let Some(parent) = parent {
        args.extend(["-p", parent]);
    }
    let out = git::finish(
        git::command(root)
            .args(&args)
            .env("GIT_AUTHOR_NAME", IDENTITY)
            .env("GIT_AUTHOR_EMAIL", IDENTITY_EMAIL)
            .env("GIT_COMMITTER_NAME", IDENTITY)
            .env("GIT_COMMITTER_EMAIL", IDENTITY_EMAIL),
        &args,
    )?;
    if !out.status.success() {
        return Err(format!("`git commit-tree` failed: {}", git::reason(&out)));
    }
    Ok(String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// A random number: `RandomState`'s keys come from the system's randomness.
fn nonce() -> u64 {
    let mut hasher = RandomState::new().build_hasher();
    hasher.write_u128(
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |t| t.as_nanos()),
    );
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_ref_of_that_exact_name_is_listed() {
        let pair = |n: &str, c: &str| (n.to_owned(), c.to_owned());
        // `ls-remote` lists a branch ending in the same components first.
        let found = vec![
            pair("refs/heads/refs/shuyi-crew/land", "old"),
            pair("refs/shuyi-crew/land", "new"),
        ];
        assert_eq!(
            exact(found.clone(), "refs/shuyi-crew/land").as_deref(),
            Some("new")
        );
        assert_eq!(exact(found[..1].to_vec(), "refs/shuyi-crew/land"), None);
    }

    // Ticket 0198: what a push reached is read where it was pushed, and a
    // history cut short is never read as "not there".
    #[test]
    fn what_origin_holds_is_read_where_it_is_pushed_and_never_guessed() {
        let base = std::env::temp_dir().join(format!("shuyi-crew-holds-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&base).unwrap_or_else(|e| panic!("{e}"));
        let run = |dir: &Path, args: &[&str]| {
            git::text(dir, args).unwrap_or_else(|e| panic!("git {args:?}: {e}"))
        };
        for name in ["read", "written"] {
            run(&base, &["init", "--quiet", "--bare", name]);
        }
        run(&base, &["init", "--quiet", "work"]);
        let (read, written, work) = (base.join("read"), base.join("written"), base.join("work"));
        let main = "refs/heads/main";
        let commit =
            |parent: Option<&str>| commit_on(&work, "x", parent).unwrap_or_else(|e| panic!("{e}"));
        let first = commit(None);
        let second = commit(Some(&first));
        let third = commit(Some(&second));
        let put = |to: &Path, what: &str| {
            let to = to.to_string_lossy();
            run(
                &work,
                &[
                    "push",
                    "--quiet",
                    "--no-verify",
                    &to,
                    &format!("{what}:{main}"),
                ],
            );
        };
        run(&work, &["remote", "add", REMOTE, &read.to_string_lossy()]);
        run(
            &work,
            &[
                "config",
                "remote.origin.pushurl",
                &written.to_string_lossy(),
            ],
        );
        put(&read, &third);
        assert_eq!(holds(&work, main, &second), Ok(false), "nothing written");
        put(&written, &first);
        assert_eq!(holds(&work, main, &second), Ok(false), "behind it");
        put(&written, &third);
        assert_eq!(holds(&work, main, &second), Ok(true), "past it");
        assert_eq!(holds(&work, main, &third), Ok(true), "at it");

        // A clone with both commits and no history between them.
        let url = format!("file://{}", if cfg!(windows) { "/" } else { "" })
            + &written.to_string_lossy().replace('\\', "/");
        run(
            &written,
            &["config", "uploadpack.allowAnySHA1InWant", "true"],
        );
        run(&base, &["init", "--quiet", "cut"]);
        let cut = base.join("cut");
        run(&cut, &["remote", "add", REMOTE, &url]);
        for one in [&first, &third] {
            run(&cut, &["fetch", "--quiet", "--depth=1", REMOTE, one]);
        }
        assert_ne!(holds(&cut, main, &first), Ok(false), "cut short");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn a_claim_commit_names_its_branch_and_its_item_when_it_has_one() {
        let with = claim_message("n", "rules", "a", Some("0001")) + "\nNonce: 1\n";
        assert_eq!(
            read_claim(&with),
            Some(("a".to_owned(), Some("0001".to_owned())))
        );
        // A ref an older version wrote, or a run with no start: no item.
        let without = claim_message("n", "rules", "a", None) + "\nNonce: 1\n";
        assert_eq!(read_claim(&without), Some(("a".to_owned(), None)));
        assert_eq!(read_claim("Claim n\n\nResource: rules\n"), None);
    }

    #[test]
    fn a_resources_ref_is_16_hex_digits_of_its_sha256() {
        let n = name("rules");
        let h = n.strip_prefix(PREFIX).unwrap_or_else(|| panic!("{n}"));
        assert_eq!(h.len(), 16);
        assert!(
            h.chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_ascii_uppercase())
        );
        assert_eq!(n, name("rules"));
        assert_ne!(n, name("rules2"));
        assert_eq!(
            name(""),
            format!("{PREFIX}e3b0c44298fc1c14"),
            "SHA-256 of nothing"
        );
    }
}
