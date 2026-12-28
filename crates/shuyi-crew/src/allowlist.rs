//! The allowlist Shuyi Crew proposes for a conductor's unattended workers
//! (ticket 0142): the `shuyi-crew` subcommands a worker's brief names, the
//! project's own checks, and git on the worker's own branch.
//!
//! It is a proposal: the user installs it in the harness's settings, and
//! only the user widens it. Shuyi Crew prints it (`shuyi-crew harness
//! allowlist <harness>`) and writes no settings file. It has no rule that
//! allows every call, no push, and nothing forced; a worker's branch is
//! pushed by `shuyi-crew land`, which checks it.

use serde_json::{Value, json};

/// The `shuyi-crew` subcommands a worker's brief names
/// ([`crate::conduct::worker_brief`]), and `charter` and `status`, which
/// its refusals and the hand-off after a compaction send it to. A test
/// reads the brief and fails on one this list lacks.
pub const CREW: [&str; 10] = [
    "context", "announce", "journal", "problem", "scope", "report", "sign-off", "land", "status",
    "charter",
];

/// Git on the worker's own branch: each acts on the branch its worktree
/// has checked out, or only reads. No `push` (`land` pushes), no
/// `checkout`, `switch`, `reset`, `rebase`, `branch`, `worktree`, `clean`
/// or `stash`, and no `config`.
pub const GIT: [&str; 8] = [
    "git status",
    "git diff",
    "git log",
    "git show",
    "git add",
    "git commit",
    "git merge origin/",
    "git rev-parse",
];

/// Git allowed only as written: a fetch updates only origin's
/// remote-tracking refs. With arguments after it, a fetch could write a
/// local branch (`git fetch origin main:other`, `+main:main`).
pub const GIT_EXACT: [&str; 2] = ["git fetch origin", "git fetch --prune origin"];

/// What a proposed rule may never hold: a rule with one of these words
/// could push, force, or run anything.
pub const NEVER: [&str; 6] = ["push", "--force", "-f", "sudo", "sh", "bash"];

/// One proposed rule: a command line allowed as written, or with any
/// arguments after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Rule {
    /// The command's words.
    pub words: String,
    /// Any arguments may follow; else the line is allowed only as it is.
    pub open: bool,
}

impl Rule {
    /// Whether this rule allows the one command `line` (no `&&`, `;` or
    /// pipe in it: [`covers`] splits those).
    #[must_use]
    pub fn allows(&self, line: &str) -> bool {
        let line = line.trim();
        if line == self.words {
            return true;
        }
        // `git merge origin/` is a prefix of a word; the rest are whole
        // words, so `git status` never allows `git statusx`.
        self.open
            && line.strip_prefix(&self.words).is_some_and(|rest| {
                self.words.ends_with('/') || rest.starts_with(char::is_whitespace)
            })
    }

    /// The rule in Claude Code's form: the line as written and, when
    /// arguments may follow, the line with any after it, each its own
    /// rule, so the bare command is allowed whatever a trailing `*` takes.
    #[must_use]
    pub fn claude_code(&self) -> Vec<String> {
        match (self.open, self.words.ends_with('/')) {
            (true, true) => vec![format!("Bash({}*)", self.words)],
            (true, false) => vec![
                format!("Bash({})", self.words),
                format!("Bash({} *)", self.words),
            ],
            (false, _) => vec![format!("Bash({})", self.words)],
        }
    }
}

/// The proposed rules: [`CREW`], [`GIT`], and each of the project's
/// `checks` (its rule 9, as its `shuyi-crew.ron` names them) and its
/// `build`, allowed only as written.
#[must_use]
pub fn proposed(checks: &[String], build: Option<&str>) -> Vec<Rule> {
    let open = |words: String| Rule { words, open: true };
    let mut rules: Vec<Rule> = CREW
        .iter()
        .map(|s| open(format!("shuyi-crew {s}")))
        .chain(GIT.iter().map(|g| open((*g).to_owned())))
        .chain(GIT_EXACT.iter().map(|g| Rule {
            words: (*g).to_owned(),
            open: false,
        }))
        .collect();
    for line in checks.iter().map(String::as_str).chain(build) {
        let line = line.trim();
        if !line.is_empty() && omitted_why(line).is_none() && rules.iter().all(|r| r.words != line)
        {
            // As it is, and on the session's share (ticket 0229): `run`
            // starts any command, so it is never allowed on its own.
            let words = line.to_owned();
            rules.push(Rule { words, open: false });
            // `run` takes a program, so a line that starts by setting a
            // variable, which only a shell reads, has no such form.
            let sets = line
                .split_whitespace()
                .next()
                .is_some_and(|w| w.contains('='));
            if !sets {
                let words = format!("shuyi-crew run -- {line}");
                rules.push(Rule { words, open: false });
            }
        }
    }
    rules
}

/// Why the check or build `line` has no rule of the proposal, `None` when
/// it is allowed as written. Each one left out is named in the proposal,
/// so the user knows which lines need a rule in their own words.
#[must_use]
pub fn omitted_why(line: &str) -> Option<&'static str> {
    if segments(line).len() != 1 {
        Some("a shell line of several commands: allow each in your own words")
    } else if line.contains("{jobs}") {
        Some("its `{jobs}` is a number only when it runs, so no rule written now matches it")
    } else {
        None
    }
}

/// The project's checks and build that have no rule of the proposal, each
/// with why ([`omitted_why`]).
#[must_use]
pub fn omitted(checks: &[String], build: Option<&str>) -> Vec<(String, &'static str)> {
    checks
        .iter()
        .map(String::as_str)
        .chain(build)
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .filter_map(|l| omitted_why(l).map(|why| (l.to_owned(), why)))
        .collect()
}

/// The commands of a shell line: split at `&&`, `||`, `;`, `|` and a new
/// line, as a harness checks each command of a compound line on its own.
/// It reads no quotes: a line it splits too often is only refused more.
fn segments(line: &str) -> Vec<&str> {
    line.split(['\n', ';', '|', '&'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect()
}

/// Whether `rules` allow every command of the shell line `line`. A line
/// with a substitution (`$(`, a backtick) or a redirection is never
/// allowed: what it runs or writes isn't in its words.
#[must_use]
pub fn covers(rules: &[Rule], line: &str) -> bool {
    if line.contains("$(") || line.contains(['`', '>', '<']) {
        return false;
    }
    let commands = segments(line);
    !commands.is_empty() && commands.iter().all(|c| rules.iter().any(|r| r.allows(c)))
}

/// The hook the user may install beside the rules: it denies a worker's
/// call that would otherwise wait at a permission prompt while the mode
/// is hands-off (`docs/studio-hooks.md`). Shuyi Studio's plugin doesn't
/// register it: a hook on permission requests is the user's to add.
pub const DENY_HOOK: &str = "shuyi-crew hook claude-code PermissionRequest";

/// The proposal for `harness`, as JSON: the commands, and for Claude Code
/// the fragment of the user's own settings that allows them.
#[must_use]
pub fn proposal(harness: &str, rules: &[Rule], omitted: &[(String, &str)]) -> Value {
    let commands: Vec<Value> = rules
        .iter()
        .map(|r| json!({ "command": r.words, "arguments": r.open }))
        .collect();
    let omitted: Vec<Value> = omitted
        .iter()
        .map(|(line, why)| json!({ "command": line, "why": why }))
        .collect();
    let mut out = json!({
        "harness": harness,
        "install": "Yours to add to your own settings for the harness, and yours alone to \
                    widen: Shuyi Crew writes no settings file, and no worker runs in a mode \
                    that allows every call. A call outside these rules is asked of you, or \
                    denied while you are away. A check under `omitted` has no rule here: \
                    without one of yours, a worker is denied it while you are away.",
        "commands": commands,
        "omitted": omitted,
    });
    if harness == "claude-code" {
        out["settings"] = json!({
            "permissions": {
                "allow": rules.iter().flat_map(Rule::claude_code).collect::<Vec<_>>(),
            },
            "hooks": {
                "PermissionRequest": [{
                    "hooks": [{ "type": "command", "command": DENY_HOOK, "timeout": 5 }],
                }],
            },
        });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::conduct::{Place, worker_brief};
    use crate::harness;
    use crate::roles::Role;

    fn rules() -> Vec<Rule> {
        proposed(
            &[
                "cargo fmt --all --check".to_owned(),
                "cargo nextest run --workspace".to_owned(),
                "make a && make b".to_owned(),
            ],
            Some("cargo xtask crew"),
        )
    }

    /// Every `shuyi-crew <word>` a text names.
    fn named(text: &str) -> Vec<String> {
        text.split("shuyi-crew ")
            .skip(1)
            .filter_map(|rest| {
                let word: String = rest
                    .chars()
                    .take_while(|c| c.is_ascii_lowercase() || *c == '-')
                    .collect();
                (!word.is_empty()).then_some(word)
            })
            .collect()
    }

    #[test]
    fn every_command_the_brief_names_is_on_the_list() {
        let matrix = harness::load().unwrap_or_else(|e| panic!("{e}"));
        let launch = harness::launch(
            &matrix,
            "claude-code",
            "0007",
            "opus-5.5 / gpt-6.1-sol",
            "high",
            Some(1),
            Role::Worker,
        )
        .unwrap_or_else(|e| panic!("{e}"));
        let brief = worker_brief(
            Place {
                item: "0007",
                start: "E12",
                worktree: "/w/.worktrees/0007",
                branch: "t0007-x",
                report: "/w/.git/shuyi-crew/reports/t0007-x.json",
                scored_against: &[],
                main: "main",
                ended: Some("E3 capped:context"),
                given: None,
                pull_request: false,
                side_by_side: false,
                merges: false,
            },
            &launch,
        );
        let names = named(&brief);
        assert!(names.len() >= 8, "{names:?}");
        for name in names {
            // `run` is allowed only before one of the project's checks.
            assert!(
                CREW.contains(&name.as_str()) || name == "run",
                "`shuyi-crew {name}`"
            );
        }
    }

    #[test]
    fn the_list_allows_a_workers_calls_and_nothing_past_them() {
        let rules = rules();
        for line in [
            "shuyi-crew context 0007",
            "shuyi-crew land 0007 --ack R12",
            "git status",
            "git add -A && git commit -m x",
            "git fetch origin",
            "git fetch --prune origin",
            "git merge origin/main",
            "cargo fmt --all --check",
            "shuyi-crew run -- cargo fmt --all --check",
            "cargo xtask crew",
        ] {
            assert!(covers(&rules, line), "{line}");
        }
        for line in [
            "",
            "shuyi-crew",
            "shuyi-crew watch",
            "shuyi-crew run -- rm -rf /",
            "shuyi-crew run -- cargo fmt --all --check --extra",
            "shuyi-crew release --force",
            "shuyi-crew-other context 1",
            "git push origin t0007-x",
            "git push --force",
            "git statusx",
            "git checkout main",
            "git fetch upstream",
            "git fetch origin main",
            "git fetch origin main:other",
            "git fetch origin +main:main",
            "git fetch --prune origin +main:main",
            "git merge other",
            "git commit -m x; rm -rf /",
            "git status && curl example.invalid",
            "git log $(rm x)",
            "git diff > /etc/x",
            "cargo fmt --all",
            "cargo fmt --all --check --extra",
            "make a && make b",
            "make a",
            "gh pr merge 1",
        ] {
            assert!(!covers(&rules, line), "{line}");
        }
    }

    #[test]
    fn no_rule_allows_every_call_pushes_or_forces() {
        let rules = rules();
        let proposal = proposal("claude-code", &rules, &[]);
        let allow = proposal["settings"]["permissions"]["allow"]
            .as_array()
            .unwrap_or_else(|| panic!("{proposal}"));
        assert!(allow.len() >= rules.len(), "{allow:?}");
        for rule in allow {
            let rule = rule.as_str().unwrap_or_default();
            let inner = rule
                .strip_prefix("Bash(")
                .and_then(|r| r.strip_suffix(')'))
                .unwrap_or_else(|| panic!("{rule}"));
            let words: Vec<&str> = inner.split_whitespace().collect();
            assert!(
                words.len() >= 2 && !words[0].contains('*') && !words[1].contains('*'),
                "{rule}"
            );
            for never in NEVER {
                assert!(!words.contains(&never), "{rule}");
            }
        }
        let text = proposal.to_string();
        for banned in [
            "bypassPermissions",
            "defaultMode",
            "skip-permissions",
            "\"ask\"",
        ] {
            assert!(!text.contains(banned), "{banned}");
        }
        // Another harness gets the commands, and no settings of Claude Code's.
        let other = super::proposal("codex", &rules, &[]);
        assert!(other.get("settings").is_none(), "{other}");
        assert_eq!(
            other["commands"].as_array().map(Vec::len),
            Some(rules.len())
        );
    }

    #[test]
    fn a_check_that_sets_a_variable_has_no_rule_run_could_not_start() {
        let rules = proposed(&["RUSTFLAGS=-Dwarnings cargo check".to_owned()], None);
        assert!(covers(&rules, "RUSTFLAGS=-Dwarnings cargo check"));
        assert!(!rules.iter().any(|r| r.words.starts_with("shuyi-crew run")));
    }

    #[test]
    fn a_check_with_no_rule_is_named_with_why() {
        let checks = [
            "cargo fmt --all --check".to_owned(),
            "cargo build --jobs {jobs}".to_owned(),
            "cargo fmt --all --check && cargo clippy".to_owned(),
        ];
        let rules = proposed(&checks, Some("cargo xtask crew"));
        assert!(covers(&rules, "cargo fmt --all --check"));
        assert!(
            !rules.iter().any(|r| r.words.contains("{jobs}")),
            "{rules:?}"
        );
        let left = omitted(&checks, Some("cargo xtask crew"));
        let lines: Vec<&str> = left.iter().map(|(l, _)| l.as_str()).collect();
        assert_eq!(
            lines,
            [
                "cargo build --jobs {jobs}",
                "cargo fmt --all --check && cargo clippy"
            ]
        );
        let proposal = proposal("claude-code", &rules, &left);
        assert_eq!(
            proposal["omitted"].as_array().map(Vec::len),
            Some(2),
            "{proposal}"
        );
        assert!(
            proposal["omitted"][0]["why"]
                .as_str()
                .is_some_and(|w| w.contains("{jobs}"))
        );
    }
}
