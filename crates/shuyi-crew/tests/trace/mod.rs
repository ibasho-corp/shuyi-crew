//! Counting the git processes a `shuyi-crew` call starts (ticket 0196).
//!
//! Git writes one file a process into the folder `GIT_TRACE2_EVENT` names,
//! and one `start` event in it: so this counts processes, where
//! `GIT_TRACE`'s lines count two or more for each. A session id (`sid`)
//! with a `/` in it is of a process another git started.

// Each test file that counts uses its own part of this.
#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

/// One git process: whether another git started it, and its command line.
#[derive(Debug, Clone)]
pub struct Started {
    /// Another git started it.
    pub by_git: bool,
    /// Its arguments, joined by spaces.
    pub line: String,
}

/// The trace of the commands given [`Trace::on`].
pub struct Trace(PathBuf);

impl Trace {
    /// A trace kept in the folder `dir`, emptied.
    pub fn new(dir: &Path) -> Self {
        let _ = fs::remove_dir_all(dir);
        fs::create_dir_all(dir).unwrap_or_else(|e| panic!("{e}"));
        Self(dir.to_path_buf())
    }

    /// Traces every git `command` starts, and those they start.
    pub fn on<'a>(&self, command: &'a mut Command) -> &'a mut Command {
        command
            .env("GIT_TRACE2_EVENT", &self.0)
            .env_remove("GIT_TRACE2_PARENT_SID")
    }

    /// Every git process started, in order.
    pub fn all(&self) -> Vec<Started> {
        let mut found: Vec<(String, Started)> = Vec::new();
        for entry in fs::read_dir(&self.0).unwrap_or_else(|e| panic!("{e}")) {
            let path = entry.unwrap_or_else(|e| panic!("{e}")).path();
            let text = fs::read_to_string(&path).unwrap_or_else(|e| panic!("{e}"));
            for line in text.lines() {
                let event: Value =
                    serde_json::from_str(line).unwrap_or_else(|e| panic!("{e}: {line}"));
                if event["event"] != "start" {
                    continue;
                }
                let argv: Vec<&str> = event["argv"]
                    .as_array()
                    .unwrap_or_else(|| panic!("no argv: {line}"))
                    .iter()
                    .filter_map(Value::as_str)
                    .collect();
                // `git` itself is left out; a program of its own, such as
                // `git-receive-pack` on the other side of a push, isn't.
                let git = argv.first().map(Path::new).and_then(Path::file_stem);
                let skip = usize::from(git.is_some_and(|g| g.eq_ignore_ascii_case("git")));
                let sid = event["sid"].as_str().unwrap_or_default();
                found.push((
                    event["time"].as_str().unwrap_or_default().to_owned(),
                    Started {
                        by_git: sid.contains('/'),
                        line: argv[skip..].join(" "),
                    },
                ));
            }
        }
        found.sort_by(|a, b| a.0.cmp(&b.0));
        found.into_iter().map(|(_, s)| s).collect()
    }

    /// The command lines of the processes no other git started: Shuyi
    /// Crew's own, in a project whose commands run no git.
    pub fn own(&self) -> Vec<String> {
        self.all()
            .into_iter()
            .filter(|s| !s.by_git)
            .map(|s| s.line)
            .collect()
    }

    /// Asserts that `what` started exactly `limit` git processes of its
    /// own. Fewer fails too: the limit is the number reached, so a gain
    /// lowers it here.
    pub fn assert_own(&self, what: &str, limit: usize) {
        let own = self.own();
        assert!(
            own.len() == limit,
            "{what} started {} git processes, and its limit is {limit} (ticket 0196): ask git \
             each thing once, or lower the limit after a gain:\n{}",
            own.len(),
            own.join("\n")
        );
    }
}
