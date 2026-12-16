//! `shuyi-crew pinned-by`: which of Shuyi Crew's releases each project
//! that pins it is green on (ticket 0006).
//!
//! A project that pins Shuyi Crew sets a commit status, its context the
//! project's name (`shuyi-engine`), on the Shuyi Crew commit it pins,
//! once its own `main` is green there (`engine#3772`). This reads those
//! statuses on each release tag and says, per project, the newest release
//! whose latest status is `success`, and how many releases behind the
//! newest it is. It reports: what it finds never fails it.
//!
//! GitHub is reached through [`Statuses`], so the tests feed it.

use std::fmt::Write as _;
use std::process::Command;

use crate::deadline;

/// The repository whose releases are read, unless `--repo` names another.
pub const REPO: &str = "ibasho-corp/shuyi-crew";

/// Whether `repo` is `owner/repo`, each part letters, digits, `-`, `_`
/// or `.`, as GitHub's names are.
pub fn is_repo(repo: &str) -> bool {
    let part = |p: &str| {
        !p.is_empty()
            && p != "."
            && p != ".."
            && p.chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'))
    };
    repo.split_once('/')
        .is_some_and(|(owner, name)| part(owner) && part(name))
}

/// One commit status: the project that set it, and its state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Status {
    /// The status's context: the project's name.
    pub context: String,
    /// `success`, `pending`, `failure` or `error`.
    pub state: String,
}

/// Where the releases and their statuses come from.
pub trait Statuses {
    /// The release tags, in any order; drafts left out.
    fn releases(&self) -> Result<Vec<String>, String>;
    /// The statuses on `tag`'s commit, newest first, as GitHub lists them.
    fn statuses(&self, tag: &str) -> Result<Vec<Status>, String>;
}

/// A release tag's version, `v<major>.<minor>.<patch>`; another shape is
/// no release of ours (`None`).
fn version(tag: &str) -> Option<(u64, u64, u64)> {
    let mut parts = tag.strip_prefix('v')?.split('.');
    let mut next = || parts.next()?.parse::<u64>().ok();
    let v = (next()?, next()?, next()?);
    parts.next().is_none().then_some(v)
}

/// The report: per project, the newest release it is green on and how
/// far behind the newest release that is.
pub fn report(source: &dyn Statuses) -> Result<String, String> {
    let mut tags: Vec<(String, (u64, u64, u64))> = Vec::new();
    let mut skipped = Vec::new();
    for tag in source.releases()? {
        match version(&tag) {
            Some(v) => tags.push((tag, v)),
            None => skipped.push(tag),
        }
    }
    tags.sort_by_key(|t| std::cmp::Reverse(t.1));
    tags.dedup_by(|a, b| a.1 == b.1);

    let mut out = String::new();
    for tag in &skipped {
        let _ = writeln!(out, "note: release `{tag}` is not vX.Y.Z; left out");
    }
    let Some((head, _)) = tags.first() else {
        let _ = writeln!(out, "no release yet: no project can be green on one");
        return Ok(out);
    };
    let _ = writeln!(out, "newest release: {head}");

    // Per project, in the order first seen: the index of its newest green
    // release, if any. Only a context's latest status on a tag counts.
    let mut projects: Vec<(String, Option<usize>)> = Vec::new();
    for (i, (tag, _)) in tags.iter().enumerate() {
        let mut seen: Vec<&str> = Vec::new();
        let statuses = source.statuses(tag)?;
        for status in &statuses {
            if seen.contains(&status.context.as_str()) {
                continue;
            }
            seen.push(&status.context);
            let at = if let Some(at) = projects.iter().position(|(p, _)| *p == status.context) {
                at
            } else {
                projects.push((status.context.clone(), None));
                projects.len() - 1
            };
            if status.state == "success" && projects[at].1.is_none() {
                projects[at].1 = Some(i);
            }
        }
    }
    if projects.is_empty() {
        let _ = writeln!(out, "no project has set a status on a release");
    }
    for (project, green) in &projects {
        let _ = match green {
            Some(0) => writeln!(out, "{project}: green on {head}, the newest"),
            Some(i) => writeln!(
                out,
                "{project}: green on {}, {i} release{} behind {head}",
                tags[*i].0,
                if *i == 1 { "" } else { "s" }
            ),
            None => writeln!(out, "{project}: green on no release"),
        };
    }
    Ok(out)
}

/// [`Statuses`] read from GitHub with `gh api`.
pub struct Gh {
    /// `owner/repo`.
    pub repo: String,
}

/// `gh api <path> --paginate --jq <jq>`'s lines.
fn gh_lines(path: &str, jq: &str) -> Result<Vec<String>, String> {
    let name = format!("`gh api {path}`");
    let mut command = Command::new("gh");
    command
        .args(["api", path, "--paginate", "--jq", jq])
        .stdin(std::process::Stdio::null());
    let out = deadline::output(&mut command, deadline::get().network_git, &name)?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("{name} failed: {}", err.trim()));
    }
    let text = String::from_utf8(out.stdout)
        .map_err(|e| format!("{name} printed output that isn't UTF-8: {e}"))?;
    Ok(text
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(str::to_owned)
        .collect())
}

impl Statuses for Gh {
    fn releases(&self) -> Result<Vec<String>, String> {
        gh_lines(
            &format!("repos/{}/releases?per_page=100", self.repo),
            ".[] | select(.draft | not) | .tag_name",
        )
    }

    fn statuses(&self, tag: &str) -> Result<Vec<Status>, String> {
        let lines = gh_lines(
            &format!("repos/{}/commits/{tag}/statuses?per_page=100", self.repo),
            r#".[] | "\(.state)\t\(.context)""#,
        )?;
        lines
            .iter()
            .map(|line| {
                let (state, context) = line
                    .split_once('\t')
                    .ok_or_else(|| format!("a status line not `state<TAB>context`: {line:?}"))?;
                Ok(Status {
                    context: context.to_owned(),
                    state: state.to_owned(),
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Releases and, per tag, its statuses newest first.
    struct Fed(Vec<(&'static str, Vec<(&'static str, &'static str)>)>);

    impl Statuses for Fed {
        fn releases(&self) -> Result<Vec<String>, String> {
            Ok(self.0.iter().map(|(t, _)| (*t).to_owned()).collect())
        }
        fn statuses(&self, tag: &str) -> Result<Vec<Status>, String> {
            let (_, s) = self.0.iter().find(|(t, _)| *t == tag).ok_or("no tag")?;
            Ok(s.iter()
                .map(|(context, state)| Status {
                    context: (*context).to_owned(),
                    state: (*state).to_owned(),
                })
                .collect())
        }
    }

    fn report_of(fed: &Fed) -> String {
        report(fed).unwrap_or_else(|e| panic!("report: {e}"))
    }

    #[test]
    fn no_release_says_so() {
        let r = report_of(&Fed(vec![]));
        assert_eq!(r, "no release yet: no project can be green on one\n");
    }

    #[test]
    fn no_status_says_so() {
        let r = report_of(&Fed(vec![("v0.1.0", vec![]), ("v0.2.0", vec![])]));
        assert!(r.contains("newest release: v0.2.0"), "{r}");
        assert!(
            r.contains("no project has set a status on a release"),
            "{r}"
        );
    }

    #[test]
    fn pending_and_failure_are_not_green() {
        let r = report_of(&Fed(vec![
            ("v0.1.0", vec![("shuyi-engine", "failure")]),
            ("v0.2.0", vec![("shuyi-engine", "pending")]),
        ]));
        assert!(r.contains("shuyi-engine: green on no release"), "{r}");
    }

    #[test]
    fn success_on_an_old_release_and_none_since() {
        let r = report_of(&Fed(vec![
            ("v0.3.0", vec![("shuyi-engine", "failure")]),
            ("v0.1.0", vec![("shuyi-engine", "success")]),
            ("v0.10.0", vec![]),
            ("v0.2.0", vec![("shuyi-engine", "pending")]),
        ]));
        assert!(r.contains("newest release: v0.10.0"), "{r}");
        assert!(
            r.contains("shuyi-engine: green on v0.1.0, 3 releases behind v0.10.0"),
            "{r}"
        );
    }

    #[test]
    fn only_the_latest_status_of_a_tag_counts() {
        // Newest first: a failure after an older success is not green.
        let r = report_of(&Fed(vec![
            ("v0.1.0", vec![("shuyi-engine", "success")]),
            (
                "v0.2.0",
                vec![("shuyi-engine", "failure"), ("shuyi-engine", "success")],
            ),
        ]));
        assert!(
            r.contains("shuyi-engine: green on v0.1.0, 1 release behind v0.2.0"),
            "{r}"
        );
    }

    #[test]
    fn each_project_is_reported_and_the_newest_is_said() {
        let r = report_of(&Fed(vec![
            ("v1.0.0", vec![("shuyi-engine", "success")]),
            ("v0.9.0", vec![("other", "success")]),
            ("nightly", vec![]),
        ]));
        assert!(r.contains("note: release `nightly` is not vX.Y.Z"), "{r}");
        assert!(
            r.contains("shuyi-engine: green on v1.0.0, the newest"),
            "{r}"
        );
        assert!(
            r.contains("other: green on v0.9.0, 1 release behind"),
            "{r}"
        );
    }

    #[test]
    fn a_repo_is_owner_slash_name() {
        assert!(is_repo("ibasho-corp/shuyi-crew"));
        assert!(is_repo("a_b/c.d"));
        for bad in [
            "shuyi-crew",
            "a/b/c",
            "/b",
            "a/",
            "a/..",
            "a/b?x=1",
            "a b/c",
        ] {
            assert!(!is_repo(bad), "{bad}");
        }
    }

    #[test]
    fn versions_read_only_vxyz() {
        assert_eq!(version("v1.2.3"), Some((1, 2, 3)));
        assert_eq!(version("1.2.3"), None);
        assert_eq!(version("v1.2"), None);
        assert_eq!(version("v1.2.3.4"), None);
        assert_eq!(version("v1.2.3-rc1"), None);
    }
}
