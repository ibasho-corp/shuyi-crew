//! Where a branch's pull request stands, for every reader (ticket 0254):
//! by the project's `land.pr_state` where its `shuyi-crew.ron` names one,
//! else by Shuyi Crew itself where `origin` is on `github.com`
//! ([`crate::github`]), else not known. Nothing else reads
//! `config.land.pr_state` (the test below).

use std::path::Path;
use std::time::Instant;

use shuyi_crew_plan::Target;

use crate::config::Config;
use crate::github;

/// Who says where a project's pull requests stand.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reader {
    /// The project's `land.pr_state`, its line.
    Command(String),
    /// Shuyi Crew, of this `<owner>/<repo>` on `github.com`.
    GitHub(String),
    /// Nobody.
    Nobody,
}

/// Why nobody reads them, and what would.
pub const NOBODY: &str =
    "shuyi-crew.ron names no `land.pr_state`, and `origin` isn't on github.com";

/// How a reader runs the project's command line (first) for a branch: each
/// bounds and stops it in its own way.
pub type Ask<'a> = &'a (dyn Fn(&str, &str) -> Result<String, String> + Sync);

impl Reader {
    /// The one of a project that lands by pull request; one that doesn't
    /// has no pull requests for Shuyi Crew to look for.
    pub fn of(root: &Path, config: &Config) -> Self {
        match Self::command(config) {
            Some(command) => command,
            None if config.land.to == Target::PullRequest => Self::by_origin(root),
            None => Self::Nobody,
        }
    }

    /// The one for any branch, whatever the project lands by.
    pub fn any(root: &Path, config: &Config) -> Self {
        Self::command(config).unwrap_or_else(|| Self::by_origin(root))
    }

    fn command(config: &Config) -> Option<Self> {
        config.land.pr_state.clone().map(Self::Command)
    }

    fn by_origin(root: &Path) -> Self {
        github::repo(root).map_or(Self::Nobody, Self::GitHub)
    }

    /// Whether there is one.
    pub fn reads(&self) -> bool {
        *self != Self::Nobody
    }

    /// How a message names it.
    pub fn name(&self) -> &'static str {
        match self {
            Self::GitHub(_) => "GitHub",
            Self::Command(_) | Self::Nobody => "`land.pr_state`",
        }
    }

    /// What it says of each of `branches` by `end`, in the words of a
    /// `land.pr_state` (`docs/shuyi-crew-ron.md`), or why that isn't known.
    /// `main` is the branch the project lands on.
    pub fn said(
        &self,
        root: &Path,
        main: &str,
        branches: &[&str],
        end: Instant,
        ask: Ask<'_>,
    ) -> Vec<Result<String, String>> {
        match self {
            Self::Nobody => branches.iter().map(|_| Err(NOBODY.to_owned())).collect(),
            Self::GitHub(repo) => {
                let read = github::read(root, repo, branches, end);
                branches
                    .iter()
                    .map(|branch| {
                        let own = read
                            .get(*branch)
                            .cloned()
                            .unwrap_or_else(|| Err("GitHub's answer leaves it out".to_owned()))?;
                        Ok(github::current(&own)
                            .map_or_else(|| "none".to_owned(), |pr| pr.answer(main)))
                    })
                    .collect()
            }
            // Side by side, as each may take a while.
            Self::Command(line) => std::thread::scope(|scope| {
                let reads: Vec<_> = branches
                    .iter()
                    .map(|branch| {
                        scope.spawn(shuyi_crew::deadline::same(move || ask(line, branch)))
                    })
                    .collect();
                reads
                    .into_iter()
                    .map(|read| {
                        read.join()
                            .unwrap_or_else(|_| Err("its read failed".to_owned()))
                    })
                    .collect()
            }),
        }
    }

    /// [`Self::said`] of one branch.
    pub fn said_of(
        &self,
        root: &Path,
        main: &str,
        branch: &str,
        end: Instant,
        ask: Ask<'_>,
    ) -> Result<String, String> {
        self.said(root, main, &[branch], end, ask)
            .pop()
            .unwrap_or_else(|| Err(NOBODY.to_owned()))
    }
}

/// The `<owner>/<repo>` whose pull requests Shuyi Crew judges itself: on
/// `github.com`, for a project that names no `land.pr_ready`, whoever reads
/// where they stand.
pub fn judged(root: &Path, config: &Config) -> Option<String> {
    let own = config.land.pr_ready.is_none() && config.land.to == Target::PullRequest;
    own.then(|| github::repo(root)).flatten()
}

/// Refuses a `land.merge` that can't be used: `land` merges only a pull
/// request it can see is open and no draft. Only a call that knows `origin`
/// can tell, so `checks` and `land` ask it, not the file's reading.
pub fn check_merge(root: &Path, config: &Config) -> Result<(), String> {
    if config.land.merge.is_none() || Reader::of(root, config).reads() {
        return Ok(());
    }
    Err(format!(
        "{}: land.merge: needs `land.pr_state` here, to know that the pull request is open and \
         not a draft: `origin` isn't on github.com, the one host Shuyi Crew reads itself",
        crate::config::FILE
    ))
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::{Path, PathBuf};

    fn sources(dir: &Path, found: &mut Vec<PathBuf>) {
        let entries = fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display()));
        for entry in entries {
            let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
            if path.is_dir() {
                sources(&path, found);
            } else if path.extension().is_some_and(|e| e == "rs") {
                found.push(path);
            }
        }
    }

    /// Ticket 0254: eight readers each had an answer of their own for a
    /// project that names no `land.pr_state`, and four took a folder named
    /// after GitHub for it.
    #[test]
    fn nothing_else_reads_the_projects_command_or_guesses_the_host() {
        let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let mut files = Vec::new();
        sources(&src, &mut files);
        assert!(files.len() > 50, "{files:?}");
        let mut wrong = Vec::new();
        for file in files {
            let name = file.strip_prefix(&src).unwrap_or(&file).to_owned();
            // Where the field is, and the one function that reads it.
            if name == Path::new("config.rs") || name == Path::new("pull.rs") {
                continue;
            }
            let text = fs::read_to_string(&file).unwrap_or_else(|e| panic!("{e}"));
            for (n, line) in text.lines().enumerate() {
                // A message's `land.pr_state` is its name, not a read.
                let code = line
                    .split("//")
                    .next()
                    .unwrap_or_default()
                    .replace("`land.pr_state", "")
                    .replace("\"land.pr_state", "");
                if code.contains(".pr_state") || code.contains("contains(\"github.com\")") {
                    wrong.push(format!("{}:{}: {line}", name.display(), n + 1));
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "ask `pull::Reader` in place of these:\n{}",
            wrong.join("\n")
        );
    }
}
