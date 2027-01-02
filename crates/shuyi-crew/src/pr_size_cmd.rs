//! `shuyi-crew pr-size` (ticket 0273, `docs/pr-size.md`): the size of the
//! checkout's pull request, and whether it is within the limits the
//! `pr_size` section of the project's `shuyi-crew.ron` names. The count is
//! the library's ([`shuyi_crew::pr_size`]).

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;
use shuyi_crew::changed::{Changed, left_base};
use shuyi_crew::git;
use shuyi_crew::pr_size::{Level, OverLimit, Settings, Size, reason, thousands};

use crate::config::{Config, FILE};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew pr-size [--base <rev>] [--title <title>]
                     [--branch <branch>] [--strict] [--json]
                                  count the lines this branch adds and
                                  removes since it left <rev> (origin's main
                                  branch, when left out), uncommitted and new
                                  files too, by the lists and the limits
                                  shuyi-crew.ron's `pr_size` names
                                  (docs/pr-size.md); the pull request's title
                                  and branch (this one's, when left out) say
                                  whether it has a limit; exit 1 only with
                                  --strict, for one past a limit that needs a
                                  reason and has none, or that can't be
                                  measured; 0 without that section
";

/// What `pr-size` was asked.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
    base: Option<String>,
    title: Option<String>,
    branch: Option<String>,
    strict: bool,
    json: bool,
}

/// `words` as this subcommand: `None` when they are another one, an error
/// when they are this one's, badly.
pub fn parse(words: &[&str]) -> Option<Result<Options, String>> {
    let ["pr-size", flags @ ..] = words else {
        return None;
    };
    Some(options(flags))
}

fn options(flags: &[&str]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        let slot = match *flag {
            "--json" => {
                options.json = true;
                continue;
            }
            "--strict" => {
                options.strict = true;
                continue;
            }
            "--base" => &mut options.base,
            "--title" => &mut options.title,
            "--branch" => &mut options.branch,
            other => return Err(format!("`pr-size` takes no `{other}`")),
        };
        let value = flags
            .next()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("`{flag}` needs a value"))?;
        if slot.replace((*value).to_owned()).is_some() {
            return Err(format!("`{flag}` is given twice"));
        }
    }
    let base = options.base.as_ref();
    if base.is_some_and(|base| base.starts_with('-')) {
        return Err("`--base` needs a revision".to_owned());
    }
    Ok(options)
}

/// What was found.
struct Found {
    /// The commit it is counted from.
    from: String,
    size: Size,
    /// Why it has no limit.
    no_limit: Option<String>,
    /// What is wrong with it: a line.
    problem: Option<String>,
    /// Whether that fails with `--strict`.
    fails: bool,
}

/// The size of the checkout `root`, and what it is past.
fn find(
    root: &Path,
    config: &Config,
    settings: &Settings,
    options: &Options,
) -> Result<Found, String> {
    let main = format!("origin/{}", config.land.main);
    let base = options.base.as_deref().unwrap_or(&main);
    let from = left_base(root, base, "HEAD", true)?;
    let changed = Changed::to_worktree(root, from)?;
    let size = settings.measure(&changed)?;
    let here = match &options.branch {
        Some(branch) => Some(branch.clone()),
        None => git::current_branch(root)?,
    };
    let (title, branch) = (options.title.as_deref(), here.as_deref());
    let rules = config.tickets.as_ref();
    let no_limit = settings.no_limit(rules, title, branch, &size.paths);
    let level = match no_limit {
        Some(_) => Level::Under,
        None => settings.level(size.counted),
    };
    let past = |what: &str, number: Option<u64>| {
        format!(
            "{} counted lines are past {what}, {}",
            thousands(size.counted),
            thousands(number.unwrap_or_default())
        )
    };
    let (problem, fails) = match level {
        Level::Under => (None, false),
        Level::Warn => {
            let line = past("where a pull request gets big", settings.warn);
            let then = settings.limit.map_or(String::new(), |limit| {
                format!(" (the limit is {})", thousands(limit))
            });
            (Some(format!("{line}{then}: plan where to split it")), false)
        }
        Level::Over => {
            let line = past("the limit of a pull request", settings.limit);
            match (settings.over_limit, rules) {
                (OverLimit::NeedsReason, Some(rules)) => {
                    let held = reason(root, rules, changed.from(), title, branch, size.counted);
                    (held.err().map(|why| format!("{line}, and {why}")), true)
                }
                _ => (
                    Some(format!("{line}: split off what can stand alone")),
                    false,
                ),
            }
        }
    };
    let from = changed.from().to_owned();
    Ok(Found {
        from,
        size,
        no_limit,
        problem,
        fails,
    })
}

/// Measures the pull request and prints its size. What can't be measured is a
/// line, and fails only with `--strict`.
pub fn run(root: &Path, config: &Config, options: &Options) -> ExitCode {
    let Some(settings) = &config.pr_size else {
        eprintln!("shuyi-crew: `{FILE}` names no `pr_size` section: no pull request is measured");
        return ExitCode::SUCCESS;
    };
    let found = match find(root, config, settings, options) {
        Ok(found) => found,
        Err(e) => {
            let why = e.split_whitespace().collect::<Vec<_>>().join(" ");
            eprintln!("shuyi-crew: the pull request's size couldn't be measured: {why}");
            return exit(options.strict);
        }
    };
    let fails = options.strict && found.fails && found.problem.is_some();
    if options.json {
        println!("{:#}", answer(settings, &found));
    } else {
        print(settings, &found, fails);
    }
    exit(fails)
}

fn exit(fails: bool) -> ExitCode {
    if fails {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

/// The JSON answer.
fn answer(settings: &Settings, found: &Found) -> serde_json::Value {
    let size = &found.size;
    let kinds: serde_json::Map<_, _> = size
        .by_kind(settings)
        .into_iter()
        .map(|(name, lines)| (name.to_owned(), json!(lines)))
        .collect();
    let largest: Vec<_> = size
        .largest()
        .iter()
        .map(|file| json!({"path": file.path, "lines": file.lines}))
        .collect();
    json!({
        "schema": "shuyi-crew/pr-size/v1",
        "from": found.from,
        "counted": size.counted,
        "left_out": size.left_out,
        "apart": size.apart,
        "moved": size.moved,
        "kinds": kinds,
        "largest": largest,
        "warn": settings.warn,
        "limit": settings.limit,
        "level": settings.level(size.counted).word(),
        "no_limit": found.no_limit,
        "problem": found.problem,
    })
}

/// The lines for a person.
fn print(settings: &Settings, found: &Found, fails: bool) {
    let size = &found.size;
    println!(
        "{} counted lines, added and removed, since {}",
        thousands(size.counted),
        found.from.get(..10).unwrap_or(&found.from)
    );
    let parts = |parts: &[(&str, u64)]| {
        let parts = parts.iter().filter(|(_, lines)| *lines > 0);
        let parts = parts.map(|(name, lines)| format!("{name} {}", thousands(*lines)));
        parts.collect::<Vec<_>>().join(", ")
    };
    let kinds = parts(&size.by_kind(settings));
    if !kinds.is_empty() {
        println!("  by kind: {kinds}");
    }
    let besides = parts(&[
        ("left out", size.left_out),
        ("counted apart", size.apart),
        ("moved, so counted once", size.moved),
    ]);
    if !besides.is_empty() {
        println!("  not in that: {besides}");
    }
    for file in size.largest() {
        println!("{:>9}  {}", thousands(file.lines), file.path);
    }
    if let Some(why) = &found.no_limit {
        println!("no limit: {why}");
    }
    if let Some(problem) = &found.problem {
        println!("{}: {problem}", if fails { "error" } else { "warning" });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_flags_are_read_and_a_bad_one_is_refused() {
        assert_eq!(parse(&["pr"]), None);
        assert_eq!(parse(&["pr-size"]), Some(Ok(Options::default())));
        let all = [
            "pr-size", "--base", "b", "--title", "t", "--branch", "c", "--strict", "--json",
        ];
        let want = Options {
            base: Some("b".to_owned()),
            title: Some("t".to_owned()),
            branch: Some("c".to_owned()),
            strict: true,
            json: true,
        };
        assert_eq!(parse(&all), Some(Ok(want)));
        for bad in [
            &["pr-size", "x"][..],
            &["pr-size", "--base"],
            &["pr-size", "--base", ""],
            &["pr-size", "--base", "--json"],
            &["pr-size", "--title", "a", "--title", "b"],
        ] {
            assert!(matches!(parse(bad), Some(Err(_))), "{bad:?}");
        }
    }
}
