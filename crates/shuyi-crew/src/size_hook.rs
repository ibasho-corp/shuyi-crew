//! The line that Shuyi Studio's hook adds to a `git commit` or a `git push`
//! that takes its branch past a number of the project's `pr_size` section
//! (ticket 0273, `docs/pr-size.md`). It is said at the call that crosses the
//! number, never again at the next, and it never refuses one.

use std::path::{Path, PathBuf};

use shuyi_crew::changed::{Changed, Scratch, left_base};
use shuyi_crew::pr_size::{Level, OverLimit, Settings, size_line, thousands};

use crate::claim;
use crate::config::Config;
use crate::git;
use crate::hook::{GitCall, forced, pathspecs, short_or_long};

/// A git call of the command, in the worktree that is measured.
pub struct Here<'a> {
    /// The folder it runs in.
    pub dir: PathBuf,
    /// The call.
    pub call: &'a GitCall,
}

/// The line for the command whose git calls in the worktree `root` are
/// `calls`, in order: `None` when it crosses no number.
///
/// # Errors
///
/// It can't be measured: why.
pub fn line(root: &Path, config: &Config, calls: &[Here<'_>]) -> Result<Option<String>, String> {
    let Some(settings) = &config.pr_size else {
        return Ok(None);
    };
    // What comes after the last one changes nothing that it takes.
    let Some(last) = calls.iter().rposition(|c| takes(c.call)) else {
        return Ok(None);
    };
    let calls = &calls[..=last];
    only_plain(calls)?;
    let branch = git::current_branch(root)?;
    let branch = branch.as_deref();
    if branch == Some(&config.land.main) {
        // The project's own branch is no pull request.
        return Ok(None);
    }
    let taken = || calls.iter().filter(|c| takes(c.call));
    let commits = taken().any(|c| c.call.commits());
    let push = taken().find(|c| c.call.sub == "push");
    let remote = match push {
        Some(push) => match pushed_to(&push.call.args, branch) {
            Some(remote) if !redirected(root, &remote)? => Some(remote),
            _ => return Ok(None),
        },
        None => None,
    };
    let base = format!("origin/{}", config.land.main);
    let after = if commits {
        let index = recorded(root, calls)?;
        Changed::to_index(root, left_base(root, &base, "HEAD", true)?, index)
    } else {
        Changed::to_commit(root, left_base(root, &base, "HEAD", false)?, "HEAD")
    };
    let size = settings.measure(&after)?;
    let level = settings.level(size.counted);
    let rules = config.tickets.as_ref();
    let no_limit = || settings.no_limit(rules, None, branch, &size.paths);
    if level == Level::Under || no_limit().is_some() {
        return Ok(None);
    }
    // What a push adds to is what the remote has of the branch, and a
    // commit's is the commit before it.
    let before = match (&remote, branch) {
        (Some(remote), Some(branch)) => {
            let there = format!("refs/remotes/{remote}/{branch}");
            git::has_ref(root, &there)?.then_some(there)
        }
        _ => Some("HEAD".to_owned()),
    };
    let was = match before {
        Some(commit) => {
            let from = left_base(root, &base, &commit, false)?;
            let size = settings.measure(&Changed::to_commit(root, from, &commit))?;
            settings.level(size.counted)
        }
        None => Level::Under,
    };
    let what = if remote.is_some() { "push" } else { "commit" };
    Ok((level > was).then(|| said(settings, level, size.counted, what)))
}

/// Whether `call` commits or pushes, and not only says what it would do.
fn takes(call: &GitCall) -> bool {
    // A commit's `-n` skips its hooks.
    let dry = ["--dry-run", "--short", "--porcelain", "--long"];
    match call.sub.as_str() {
        "push" => !short_or_long(&call.args, 'n', "--dry-run"),
        _ => call.commits() && !call.args.iter().any(|a| dry.contains(&a.as_str())),
    }
}

/// Holds `calls` to the plain forms the hook foretells: `git add`s, then one
/// commit, one push, or both, among calls that only read. Anything else is
/// left to the push and to CI, which count the commits themselves.
///
/// # Errors
///
/// The call that is none of them.
fn only_plain(calls: &[Here<'_>]) -> Result<(), String> {
    /// The subcommands that leave `HEAD`, the index and the files alone.
    const READ: [&str; 8] = [
        "status",
        "diff",
        "log",
        "show",
        "fetch",
        "rev-parse",
        "ls-files",
        "grep",
    ];
    let (mut commits, mut pushes) = (0, 0);
    for Here { call, .. } in calls {
        match call.sub.as_str() {
            "push" => pushes += 1,
            _ if call.commits() => commits += 1,
            "add" => {}
            sub if READ.contains(&sub) => {}
            sub => return Err(format!("what `git {sub}` leaves isn't foretold")),
        }
    }
    if commits > 1 || pushes > 1 {
        return Err("more than one commit or push isn't foretold".to_owned());
    }
    Ok(())
}

/// The remote that a `git push` with `args` takes `branch`, the one checked
/// out, to, under its own name; `None` for any other push.
fn pushed_to(args: &[String], branch: Option<&str>) -> Option<String> {
    let branch = branch?;
    let mut names = Vec::new();
    for word in args.iter().map(String::as_str) {
        match word {
            "-u" | "--set-upstream" | "-f" | "--force" | "--force-with-lease" | "-q"
            | "--quiet" | "-v" | "--verbose" | "--no-verify" | "--progress" => {}
            // What follows is the shell's.
            w if w.contains(['>', '<']) => break,
            w if w.starts_with('-') => return None,
            w => names.push(w),
        }
    }
    let remote = match names.as_slice() {
        [] => "origin",
        [remote] => remote,
        [remote, name] if *name == "HEAD" || *name == branch => remote,
        _ => return None,
    };
    Some(remote.to_owned())
}

/// Whether git's settings may have a push to `remote` take something else than
/// the branch checked out, or take it under another name.
fn redirected(root: &Path, remote: &str) -> Result<bool, String> {
    let args = [
        "config",
        "-z",
        "--get-regexp",
        r"^(push\.default|remote\..*\.push)$",
    ];
    let out = git::run(root, &args)?;
    // 1 is that none is set.
    if !matches!(out.status.code(), Some(0 | 1)) {
        return Err("git's settings for a push can't be read".to_owned());
    }
    let text = String::from_utf8_lossy(&out.stdout);
    let set = || {
        text.split_terminator('\0')
            .filter_map(|s| s.split_once('\n'))
    };
    let refspec = format!("remote.{remote}.push");
    let default = set().rfind(|(key, _)| *key == "push.default");
    Ok(set().any(|(key, _)| key == refspec)
        || default.is_some_and(|(_, how)| !matches!(how, "simple" | "current")))
}

/// What is said of a `what` that takes the pull request to `counted` lines.
fn said(settings: &Settings, level: Level, counted: u64, what: &str) -> String {
    let past = |number: Option<u64>| thousands(number.unwrap_or_default());
    let start = format!(
        "Pull request size: this {what} takes the branch to {} counted lines, past",
        thousands(counted)
    );
    let end = "`shuyi-crew pr-size` shows the count. The call goes ahead, and this is not a \
               question for the user.";
    if level == Level::Over {
        let limit = past(settings.limit);
        let then = match settings.over_limit {
            OverLimit::Warn => String::new(),
            OverLimit::NeedsReason => format!(
                ", or say why not on a line of its ticket's notes, {}",
                size_line(counted)
            ),
        };
        return format!(
            "{start} the limit of {limit}: split off what can stand alone{then}. {end}"
        );
    }
    let limit = settings.limit.map_or(String::new(), |limit| {
        format!(" (the limit is {})", thousands(limit))
    });
    format!(
        "{start} {}{limit}: plan where to split it. {end}",
        past(settings.warn)
    )
}

/// The index as the last commit of `calls` in the worktree `root` leaves it:
/// each `git add` and each commit's own paths are added, in order, to a copy.
fn recorded(root: &Path, calls: &[Here<'_>]) -> Result<Scratch, String> {
    let index = Scratch::of(root)?;
    for here in calls {
        let args = &here.call.args;
        match here.call.sub.as_str() {
            "add" => {
                if short_or_long(args, 'n', "--dry-run") {
                    continue;
                }
                let by_hand = [
                    ('p', "--patch"),
                    ('i', "--interactive"),
                    ('e', "--edit"),
                    ('N', "--intent-to-add"),
                ];
                if by_hand.iter().any(|(s, l)| short_or_long(args, *s, l)) || from_file(args) {
                    return Err("what the `git add` stages isn't in its words".to_owned());
                }
                let mut flags = Vec::new();
                if forced(args) {
                    flags.push("--force");
                }
                if short_or_long(args, 'A', "--all") {
                    flags.push("--all");
                } else if short_or_long(args, 'u', "--update") {
                    flags.push("--update");
                }
                add(&index, &here.dir, &flags, &pathspecs(args))?;
            }
            "commit" => {
                let takes = Takes::of(args)?;
                if takes.all {
                    add(&index, root, &["--update"], &[])?;
                }
                // Without `--include` it records its paths alone, on top of
                // the commit before it.
                if !takes.paths.is_empty() && !takes.include {
                    index.git(root, &["read-tree", "HEAD"])?;
                }
                if !takes.paths.is_empty() {
                    add(&index, &here.dir, &["--force"], &takes.paths)?;
                }
            }
            _ => {}
        }
    }
    Ok(index)
}

/// `git add` of `specs` with `flags`, run in `dir` on `index`.
fn add(index: &Scratch, dir: &Path, flags: &[&str], specs: &[String]) -> Result<(), String> {
    if let Some(spec) = specs.iter().find(|s| claim::expansion_in(s).is_some()) {
        return Err(format!("`{spec}` is the shell's to expand"));
    }
    let mut args = vec!["add"];
    args.extend(flags);
    args.push("--");
    args.extend(specs.iter().map(String::as_str));
    index.git(dir, &args).map(drop)
}

/// Whether `args` take their paths from a file.
fn from_file(args: &[String]) -> bool {
    let mut options = args.iter().take_while(|a| *a != "--");
    options.any(|a| a.starts_with("--pathspec-from-file"))
}

/// What a `git commit` records beside the index.
#[derive(Debug, Default, PartialEq, Eq)]
struct Takes {
    /// Every tracked file (`-a`).
    all: bool,
    /// Its paths beside the index, not instead of it (`-i`).
    include: bool,
    /// The paths it names.
    paths: Vec<String>,
}

impl Takes {
    fn of(args: &[String]) -> Result<Self, String> {
        /// The long options whose value may be the next word.
        const VALUED: [&str; 11] = [
            "--author",
            "--cleanup",
            "--date",
            "--file",
            "--fixup",
            "--message",
            "--reedit-message",
            "--reuse-message",
            "--squash",
            "--template",
            "--trailer",
        ];
        let only = || Err("a commit with `--only` isn't foretold".to_owned());
        if from_file(args) {
            return Err("the commit's paths are in a file".to_owned());
        }
        let mut takes = Self::default();
        let mut words = args.iter().map(String::as_str);
        while let Some(word) = words.next() {
            match word {
                "--" => {
                    takes.paths.extend(words.by_ref().map(str::to_owned));
                }
                // What follows is the shell's.
                w if w.contains(['>', '<']) && !w.contains(char::is_whitespace) => break,
                "--all" => takes.all = true,
                "--include" => takes.include = true,
                "--only" => return only(),
                w if VALUED.contains(&w) => {
                    words.next();
                }
                w if w.starts_with("--") => {}
                w if w.starts_with('-') && w.len() > 1 => {
                    for (at, flag) in w.char_indices().skip(1) {
                        match flag {
                            'a' => takes.all = true,
                            'i' => takes.include = true,
                            'o' => return only(),
                            // The rest of the word is its value, or the next.
                            'm' | 'F' | 'C' | 'c' | 't' => {
                                if at + 1 == w.len() {
                                    words.next();
                                }
                                break;
                            }
                            // The rest of the word is its value, if any.
                            'u' | 'S' => break,
                            _ => {}
                        }
                    }
                }
                path => takes.paths.push(path.to_owned()),
            }
        }
        Ok(takes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_commits_words_say_what_it_takes_beside_the_index() {
        let takes = |line: &str| {
            let words: Vec<String> = line.split(' ').map(str::to_owned).collect();
            Takes::of(&words).map(|t| (t.all, t.include, t.paths.join(" ")))
        };
        for (line, all, include, paths) in [
            ("-m x", false, false, ""),
            ("-mx --amend", false, false, ""),
            ("-am x", true, false, ""),
            ("--all --message x", true, false, ""),
            ("-qm x a b", false, false, "a b"),
            ("-i a -m x", false, true, "a"),
            ("-m x -- -a", false, false, "-a"),
            ("-uno -Skey", false, false, ""),
            ("-F msg --author me --no-edit", false, false, ""),
            ("-m x >log a", false, false, ""),
        ] {
            let want = Ok((all, include, paths.to_owned()));
            assert_eq!(takes(line), want, "{line}");
        }
        assert!(takes("--pathspec-from-file=x").is_err());
        for only in ["--only --amend", "-om x"] {
            assert!(takes(only).is_err(), "{only}");
        }
    }

    #[test]
    fn a_push_is_foretold_only_of_the_branch_checked_out_under_its_name() {
        let to = |line: &str| {
            let words: Vec<String> = line.split_whitespace().map(str::to_owned).collect();
            pushed_to(&words, Some("a"))
        };
        for (line, want) in [
            ("", "origin"),
            ("-u origin a", "origin"),
            ("fork", "fork"),
            ("origin HEAD 2>&1", "origin"),
        ] {
            assert_eq!(to(line).as_deref(), Some(want), "{line}");
        }
        for line in [
            "--tags",
            "origin --delete a",
            "origin :a",
            "origin HEAD:review",
            "origin other:a",
            "origin other",
            "origin a b",
            "origin $b",
        ] {
            assert_eq!(to(line), None, "{line}");
        }
    }

    #[test]
    fn what_is_said_names_the_number_and_what_to_do() {
        let settings = Settings {
            warn: Some(1000),
            limit: Some(1500),
            over_limit: OverLimit::NeedsReason,
            ..Settings::default()
        };
        let warn = said(&settings, Level::Warn, 1001, "commit");
        assert!(warn.contains("this commit takes the branch to 1,001 counted lines, past 1,000"));
        assert!(warn.contains("(the limit is 1,500)"), "{warn}");
        let over = said(&settings, Level::Over, 1501, "push");
        assert!(over.contains("this push") && over.contains("the limit of 1,500"));
        assert!(over.contains("`Size: 1501 counted lines, <why"), "{over}");
        for line in [warn, over] {
            assert!(!line.contains('\n'), "{line}");
        }
    }
}
