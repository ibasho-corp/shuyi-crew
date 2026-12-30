//! Whether what merged since sends a pull request round again (ticket
//! 0212): a pull request whose checks passed on an older base keeps them,
//! unless they depend on what merged. The test is on paths, read from git's
//! objects with no worktree and no ref touched.
//!
//! What merged is the change from the merge base of the branch's pushed tip
//! and the base, to the base's tip. The checks depend on it when both sides
//! changed one path, even where git merges it cleanly (neither side's checks
//! saw the file as it will be), or when it changed a path the project names
//! in `land.rerun_on`. Shuyi Crew knows no project's files (`AGENTS.md` rule
//! 4), so a merge that breaks a branch it shares no path with is left to the
//! checks on the base.

use std::collections::BTreeSet;
use std::path::Path;
use std::time::Instant;

use shuyi_crew_plan::glob_matches;

use crate::config::Land;
use crate::prose::short;
use crate::{git, refs};

/// The most bytes of a path in a reason.
const PATH_BYTES: usize = 120;

/// The base and the branch as `origin` has them now, both commits here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tips {
    /// The tip of the base.
    pub base: String,
    /// The branch's pushed tip.
    pub branch: String,
}

/// `branch` and `land.main` on `origin`, a commit that isn't here fetched
/// by its id: no ref moves, as several of these run at once.
///
/// # Errors
///
/// `origin` can't be read, has no such branch, or a commit can't be had.
pub fn tips(root: &Path, land: &Land, branch: &str) -> Result<Tips, String> {
    tips_of(root, &land.main, branch, None)
}

/// [`tips`], the base `base`: a pull request's own, whatever the project
/// lands on, read by `end` where there is one.
///
/// # Errors
///
/// As [`tips`].
pub fn tips_of(
    root: &Path,
    base: &str,
    branch: &str,
    end: Option<Instant>,
) -> Result<Tips, String> {
    let text = |args: &[&str]| match end {
        Some(end) => git::text_by(root, args, end),
        None => git::text(root, args),
    };
    let names = [base, branch].map(|b| format!("refs/heads/{b}"));
    let args = ["ls-remote", refs::REMOTE, &names[0], &names[1]];
    let listed = text(&args)?;
    let of = |name: &str| {
        listed
            .lines()
            .filter_map(|l| l.split_once('\t'))
            .find(|(_, n)| n.trim() == name)
            .map(|(commit, _)| commit.trim().to_owned())
            .ok_or_else(|| format!("{} has no `{name}`", refs::REMOTE))
    };
    let tips = Tips {
        base: of(&names[0])?,
        branch: of(&names[1])?,
    };
    if !(here(root, &tips.base) && here(root, &tips.branch)) {
        // Whether it came is looked at below, whatever this says.
        let _ = text(&[
            "-c",
            "maintenance.auto=false",
            "fetch",
            "--quiet",
            "--no-tags",
            "--no-write-fetch-head",
            "--refmap=",
            refs::REMOTE,
            &tips.base,
            &tips.branch,
        ]);
    }
    present(root, &tips)?;
    Ok(tips)
}

fn here(root: &Path, commit: &str) -> bool {
    git::run(root, &["cat-file", "-e", &format!("{commit}^{{commit}}")])
        .is_ok_and(|out| out.status.success())
}

fn present(root: &Path, tips: &Tips) -> Result<(), String> {
    match [&tips.base, &tips.branch]
        .into_iter()
        .find(|c| !here(root, c))
    {
        Some(commit) => Err(format!("commit {commit} isn't in this clone")),
        None => Ok(()),
    }
}

/// Why the branch's checks have to run again on the base as it is now:
/// `None` when what merged since touches nothing they depend on, as when the
/// branch has the base in it already.
///
/// # Errors
///
/// A commit isn't here, the two share no history, or git failed: the
/// question isn't answered, and nothing is to be called ready on it.
pub fn needed(root: &Path, land: &Land, tips: &Tips) -> Result<Option<String>, String> {
    present(root, tips)?;
    let bases = git::text(root, &["merge-base", "--all", &tips.base, &tips.branch])
        .map_err(|_| format!("the branch and `{}` share no commit here", land.main))?;
    let (mut merged, mut own) = (BTreeSet::new(), BTreeSet::new());
    for fork in bases.lines() {
        merged.extend(changed(root, fork, &tips.base)?);
        own.extend(changed(root, fork, &tips.branch)?);
    }
    let hits: Vec<&String> = merged
        .iter()
        .filter(|path| {
            own.contains(*path) || land.rerun_on.iter().any(|glob| glob_matches(glob, path))
        })
        .collect();
    let Some(first) = hits.first() else {
        return Ok(None);
    };
    let more = match hits.len() - 1 {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    Ok(Some(format!(
        "take in the base: {} changed {}{more}, which its checks depend on",
        who(root, tips, first).unwrap_or_else(|| format!("`{}`", land.main)),
        short(first, PATH_BYTES),
    )))
}

/// Whether git can't merge the two by itself. `false` when it can't be
/// told: this only says who has work, never that a pull request is ready.
pub fn conflicts(root: &Path, tips: &Tips) -> bool {
    let args = [
        "merge-tree",
        "--write-tree",
        "--name-only",
        "--no-messages",
        &tips.base,
        &tips.branch,
    ];
    // Exit 1 with a tree: a conflict. Without one, git failed.
    git::run(root, &args).is_ok_and(|out| out.status.code() == Some(1) && !out.stdout.is_empty())
}

/// The paths that differ from `from` to `to`, a renamed file's both.
fn changed(root: &Path, from: &str, to: &str) -> Result<Vec<String>, String> {
    let args = ["diff-tree", "-r", "-z", "--no-renames", "--name-only"];
    let out = git::run(root, &[&args[..], &[from, to]].concat())?;
    if !out.status.success() {
        return Err(format!("`git diff-tree` failed: {}", git::reason(&out)));
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .split('\0')
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect())
}

/// What on the base last changed `path` since the branch left it: its pull
/// request, `#<n>`, when the commit's subject names one, else the commit.
fn who(root: &Path, tips: &Tips, path: &str) -> Option<String> {
    let said = git::text(
        root,
        &[
            "log",
            "--first-parent",
            "-m",
            "-1",
            "--format=%h %s",
            &tips.base,
            &format!("^{}", tips.branch),
            "--",
            &format!(":(top,literal){path}"),
        ],
    )
    .ok()?;
    let (commit, subject) = said.lines().next()?.split_once(' ')?;
    Some(pull_request(subject).unwrap_or_else(|| commit.to_owned()))
}

/// The pull request a commit's subject names, as hosts write it: `… (#12)`
/// for a squash, `Merge pull request #12 from …` for a merge.
fn pull_request(subject: &str) -> Option<String> {
    let number = subject
        .trim_end()
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once("(#"))
        .map(|(_, n)| n)
        .or_else(|| {
            subject
                .strip_prefix("Merge pull request #")
                .and_then(|s| s.split_whitespace().next())
        })?;
    (!number.is_empty() && number.bytes().all(|b| b.is_ascii_digit())).then(|| format!("#{number}"))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::PathBuf;

    use super::*;

    /// A repository of its own, gone with the test.
    struct Repo(PathBuf);

    impl Repo {
        /// On `main`, with `a.rs` (30 lines), `b.rs` and `lock`.
        fn new(name: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("crew-rerun-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&dir);
            fs::create_dir_all(&dir).unwrap_or_else(|e| panic!("{e}"));
            let repo = Self(dir);
            repo.git(&["init", "--quiet", "--initial-branch=main"]);
            for (key, value) in [
                ("user.name", "test"),
                ("user.email", "test@example.invalid"),
                ("commit.gpgsign", "false"),
                ("core.autocrlf", "false"),
            ] {
                repo.git(&["config", key, value]);
            }
            repo.commit(
                "start",
                &[("a.rs", &lines("", "")), ("b.rs", "b\n"), ("lock", "1\n")],
            );
            repo.git(&["branch", "item"]);
            repo
        }

        fn git(&self, args: &[&str]) -> String {
            git::text(&self.0, args).unwrap_or_else(|e| panic!("{args:?}: {e}"))
        }

        fn commit(&self, subject: &str, files: &[(&str, &str)]) {
            for (path, text) in files {
                fs::write(self.0.join(path), text).unwrap_or_else(|e| panic!("{e}"));
            }
            self.git(&["add", "--all"]);
            self.git(&["commit", "--quiet", "-m", subject]);
        }

        fn on(&self, branch: &str, subject: &str, files: &[(&str, &str)]) {
            self.git(&["switch", "--quiet", branch]);
            self.commit(subject, files);
        }

        fn tips(&self) -> Tips {
            Tips {
                base: self.git(&["rev-parse", "main"]),
                branch: self.git(&["rev-parse", "item"]),
            }
        }

        fn needed(&self, rerun_on: &[&str]) -> Option<String> {
            let land = Land {
                rerun_on: rerun_on.iter().map(|&g| g.to_owned()).collect(),
                ..Land::default()
            };
            needed(&self.0, &land, &self.tips()).unwrap_or_else(|e| panic!("{e}"))
        }
    }

    impl Drop for Repo {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// Thirty lines, `first` before and `last` after them.
    fn lines(first: &str, last: &str) -> String {
        format!("{first}{}{last}", "x\n".repeat(30))
    }

    #[test]
    fn a_file_both_changed_sends_it_round_again_though_git_merges_it() {
        let repo = Repo::new("both");
        repo.on("item", "mine", &[("a.rs", &lines("", "mine\n"))]);
        repo.on("main", "theirs (#161)", &[("a.rs", &lines("theirs\n", ""))]);
        assert!(!conflicts(&repo.0, &repo.tips()), "git merges it");
        assert_eq!(
            repo.needed(&[]).as_deref(),
            Some("take in the base: #161 changed a.rs, which its checks depend on")
        );
        // Taken in, what merged is empty: the new checks decide.
        repo.git(&["switch", "--quiet", "item"]);
        repo.git(&["merge", "--quiet", "--no-edit", "main"]);
        assert_eq!(repo.needed(&["*"]), None);
    }

    #[test]
    fn a_merge_that_shares_no_path_leaves_its_checks_unless_the_project_names_it() {
        let repo = Repo::new("apart");
        repo.on("item", "mine", &[("a.rs", "mine\n")]);
        repo.on("main", "other (#7)", &[("b.rs", "2\n"), ("lock", "2\n")]);
        assert_eq!(repo.needed(&[]), None);
        assert_eq!(repo.needed(&["toolchain"]), None);
        assert_eq!(
            repo.needed(&["lock"]).as_deref(),
            Some("take in the base: #7 changed lock, which its checks depend on")
        );
        repo.on("main", "by hand", &[("b.rs", "3\n")]);
        let by_hand = repo.git(&["log", "-1", "--format=%h"]);
        let said = repo.needed(&["*.rs", "lock"]).unwrap_or_default();
        assert_eq!(
            said,
            format!(
                "take in the base: {by_hand} changed b.rs and 1 more, which its checks depend on"
            )
        );
    }

    #[test]
    fn a_file_one_side_renamed_or_deleted_counts_under_its_old_name() {
        let repo = Repo::new("renamed");
        repo.git(&["switch", "--quiet", "item"]);
        repo.git(&["mv", "a.rs", "c.rs"]);
        repo.commit("moved", &[]);
        repo.on("main", "theirs (#9)", &[("a.rs", "theirs\n")]);
        let said = repo.needed(&[]).unwrap_or_default();
        assert!(said.contains("#9 changed a.rs"), "{said}");
    }

    #[test]
    fn a_conflict_is_seen_and_a_commit_that_isnt_here_is_never_an_answer() {
        let repo = Repo::new("conflict");
        repo.on("item", "mine", &[("b.rs", "mine\n")]);
        repo.on("main", "theirs", &[("b.rs", "theirs\n")]);
        let tips = repo.tips();
        assert!(conflicts(&repo.0, &tips));
        let gone = Tips {
            base: "1".repeat(40),
            ..tips
        };
        let said = needed(&repo.0, &Land::default(), &gone);
        assert!(
            said.as_ref()
                .is_err_and(|e| e.contains("isn't in this clone")),
            "{said:?}"
        );
        assert!(!conflicts(&repo.0, &gone));
    }

    #[test]
    fn a_pull_request_is_read_only_where_a_host_writes_it() {
        for (subject, want) in [
            ("[0131] A title (#211)", Some("#211")),
            ("Merge pull request #12 from a/b", Some("#12")),
            ("Fix (#x)", None),
            ("See #12", None),
        ] {
            assert_eq!(pull_request(subject).as_deref(), want, "{subject}");
        }
    }
}
