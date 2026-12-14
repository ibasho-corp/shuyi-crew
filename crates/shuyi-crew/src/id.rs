//! `shuyi-crew id new`, `id reserve` and `id check`: a project's new ids,
//! reserved before they are used, and the guard that refuses one that
//! isn't (ticket 0034, `docs/ids.md`). The allocator, the re-check and the
//! guard are the library's ([`shuyi_crew::ids`]); this module reads the
//! arguments, reaches the project through its `ids.of` and `ids.open`
//! commands, and prints.

use std::path::Path;
use std::process::ExitCode;

use shuyi_crew::ids::{
    self, Change, Found, GitOrigin, Ids, Kind, Of, Open, OpenList, Outcome, Says,
};

use crate::config::{Config, FILE};
use crate::run::{ProjectCommand, check_id};

/// The help lines of these subcommands.
pub const HELP: &str = "\
\x20 shuyi-crew id new <kind> [--count <n>] [--dry-run]
                                  print the next ids of <kind> that neither
                                  main, its history, this checkout, an open
                                  change nor a reservation has taken, each
                                  reserved for this branch (docs/ids.md);
                                  --count takes 1 to 9. With commands.new_id,
                                  runs it instead, <kind> its {block}
  shuyi-crew id reserve <kind> <number> [--for <owner>/<repo>:<branch>]
                                  reserve an id chosen by hand, for this
                                  branch or the head named (a fork's)
  shuyi-crew id check [--base <rev>] [--head <owner>/<repo>:<branch>]
                                  the guard: each id the change adds needs
                                  its reservation; with --base (CI) an error,
                                  else a warning
";

/// An `id` subcommand, its arguments read.
pub enum Args {
    /// `id new`.
    New {
        /// The kind, or the project's `{block}`.
        word: String,
        /// How many.
        count: Option<u32>,
        /// Reserve nothing.
        dry_run: bool,
    },
    /// `id reserve`.
    Reserve {
        /// The kind.
        kind: String,
        /// The number, as written.
        number: String,
        /// The head it is for; this branch's when `None`.
        owner: Option<String>,
    },
    /// `id check`.
    Check {
        /// The base revision.
        base: Option<String>,
        /// The change's head; this branch's when `None`.
        head: Option<String>,
    },
}

/// `words` as an `id` subcommand: `None` when they are another one, an
/// error when they are this one's, badly.
pub fn parse(words: &[&str]) -> Option<Result<Args, String>> {
    let ["id", rest @ ..] = words else {
        return None;
    };
    Some(match rest {
        ["new", word, flags @ ..] => new_flags(word, flags),
        ["reserve", kind, number, flags @ ..] => {
            let owner = match flags {
                [] => Ok(None),
                ["--for", owner] if ids::is_owner(owner) => Ok(Some((*owner).to_owned())),
                ["--for", owner] => Err(format!(
                    "`--for` takes `<owner>/<repo>:<branch>`, not `{owner}`"
                )),
                _ => Err("`id reserve` takes `<kind> <number> [--for <head>]`".to_owned()),
            };
            check_id(kind).and(owner).map(|owner| Args::Reserve {
                kind: (*kind).to_owned(),
                number: (*number).to_owned(),
                owner,
            })
        }
        ["check", flags @ ..] => check_flags(flags),
        _ => Err("`id` takes `new`, `reserve` or `check`".to_owned()),
    })
}

fn new_flags(word: &str, flags: &[&str]) -> Result<Args, String> {
    check_id(word)?;
    let (mut count, mut dry_run) = (None, false);
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        match *flag {
            "--dry-run" => dry_run = true,
            "--count" => {
                let n = flags.next().copied().unwrap_or("");
                count = Some(
                    n.parse()
                        .ok()
                        .filter(|n| (1..=ids::MAX_COUNT).contains(n))
                        .ok_or_else(|| {
                            format!("`--count` takes 1 to {}, not `{n}`", ids::MAX_COUNT)
                        })?,
                );
            }
            other => return Err(format!("`id new` takes no `{other}`")),
        }
    }
    Ok(Args::New {
        word: word.to_owned(),
        count,
        dry_run,
    })
}

fn check_flags(mut flags: &[&str]) -> Result<Args, String> {
    let (mut base, mut head) = (None, None);
    loop {
        flags = match flags {
            [] => return Ok(Args::Check { base, head }),
            ["--base", rev, rest @ ..] if !rev.is_empty() && !rev.starts_with('-') => {
                base = Some((*rev).to_owned());
                rest
            }
            ["--head", owner, rest @ ..] if ids::is_owner(owner) => {
                head = Some((*owner).to_owned());
                rest
            }
            _ => {
                return Err(
                    "`id check` takes `[--base <rev>] [--head <owner>/<repo>:<branch>]`".to_owned(),
                );
            }
        };
    }
}

/// The project's `ids.of`: the paths on its standard input.
struct CommandOf {
    root: std::path::PathBuf,
    line: String,
}

impl Of for CommandOf {
    fn of(&self, paths: &[String]) -> Result<Vec<Found>, String> {
        let command = ProjectCommand::new("ids.of", &self.line, &[]);
        let input = paths.join("\n") + "\n";
        let out = command.output_with(&self.root, Some(&input))?;
        ids::parse_of(&out, paths).map_err(|e| format!("{} printed {e}", command.name()))
    }
}

/// The project's `ids.open`.
struct CommandOpen {
    root: std::path::PathBuf,
    line: String,
}

impl Open for CommandOpen {
    fn open(&self) -> Result<OpenList, String> {
        let command = ProjectCommand::new("ids.open", &self.line, &[]);
        let out = command.output(&self.root)?;
        ids::parse_open(&out).map_err(|e| format!("{} {e}", command.name()))
    }

    fn by_hand(&self) -> String {
        self.line.clone()
    }
}

/// The checkout at `root`, reached through the project's `ids` commands.
pub fn origin(root: &Path, config: &Config, ids: &crate::config::Ids) -> GitOrigin {
    GitOrigin::new(
        root,
        &config.land.main,
        Box::new(CommandOf {
            root: root.to_path_buf(),
            line: ids.of.clone(),
        }),
        ids.open.as_ref().map(|line| {
            Box::new(CommandOpen {
                root: root.to_path_buf(),
                line: line.clone(),
            }) as Box<dyn Open>
        }),
    )
}

/// Runs `args` in the project at `root`.
pub fn run(root: &Path, config: &Config, args: Args) -> Result<ExitCode, String> {
    if let Args::New {
        word,
        count,
        dry_run,
    } = &args
        && let Some(line) = &config.commands.new_id
    {
        return project_new_id(root, line, word, *count, *dry_run);
    }
    let Some(section) = &config.ids else {
        if matches!(args, Args::Check { .. }) {
            eprintln!("shuyi-crew: {FILE} names no `ids`: no id to check");
            return Ok(ExitCode::SUCCESS);
        }
        return Err(format!(
            "{FILE} names no `ids` (docs/ids.md), and no `commands.new_id`"
        ));
    };
    let kinds = section.kinds();
    let origin = origin(root, config, section);
    let ids = Ids::new(&origin, &kinds, Says::default());
    match args {
        Args::New {
            word,
            count,
            dry_run,
        } => {
            let kind = ids.kind(&word)?;
            let owner = origin.checkout_owner();
            Ok(print(&ids.next(kind, count.unwrap_or(1), dry_run, owner)))
        }
        Args::Reserve {
            kind,
            number,
            owner,
        } => {
            let kind = ids.kind(&kind)?;
            let number = number_of(kind, &number)?;
            let owner = match owner {
                Some(owner) => owner,
                None => origin.checkout_owner().map_err(|e| {
                    format!("{e}; or name the change's head with `--for <owner>/<repo>:<branch>`")
                })?,
            };
            Ok(print(&ids.reserve(kind, number, &owner)))
        }
        Args::Check { base, head } => {
            let change = Change {
                base,
                owner: head.map_or_else(|| origin.checkout_owner(), Ok),
            };
            let report = ids.check(&change);
            for warning in &report.warnings {
                eprintln!("shuyi-crew: warning: {warning}");
            }
            for error in &report.errors {
                eprintln!("shuyi-crew: error: {error}");
            }
            Ok(if report.passes() {
                println!("id check: passes");
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            })
        }
    }
}

/// `number` as `kind` writes it, its digits exactly.
fn number_of(kind: &Kind, number: &str) -> Result<u32, String> {
    kind.parse(number).ok_or_else(|| {
        format!(
            "`{number}` isn't a {} id: {} digits, as `{}`",
            kind.name,
            kind.digits,
            kind.written(kind.from)
        )
    })
}

/// `commands.new_id`, the project's own allocator: `{block}` is the word
/// given, and `--count`, `--dry-run` follow its line as given. Its output
/// is the answer.
fn project_new_id(
    root: &Path,
    line: &str,
    word: &str,
    count: Option<u32>,
    dry_run: bool,
) -> Result<ExitCode, String> {
    let mut line = line.to_owned();
    if let Some(count) = count {
        line = format!("{line} --count {count}");
    }
    if dry_run {
        line.push_str(" --dry-run");
    }
    let command = ProjectCommand::new("commands.new_id", &line, &[("{block}", word)]);
    Ok(match command.status(root)? {
        Ok(()) => ExitCode::SUCCESS,
        Err(why) => {
            eprintln!("shuyi-crew: {} {why}", command.name());
            ExitCode::FAILURE
        }
    })
}

/// `land`'s guard: each id the branch adds over `base` (what it was
/// rebased on) is reserved for it. A project without `ids` passes. Gives
/// the warnings, or every error.
pub fn guard(root: &Path, config: &Config, base: &str) -> Result<Vec<String>, String> {
    let Some(section) = &config.ids else {
        return Ok(Vec::new());
    };
    let kinds = section.kinds();
    let origin = origin(root, config, section);
    let ids = Ids::new(&origin, &kinds, Says::default());
    let report = ids.check(&Change {
        base: Some(base.to_owned()),
        owner: origin.checkout_owner(),
    });
    if report.passes() {
        Ok(report.warnings)
    } else {
        Err(report.errors.join("\n"))
    }
}

/// Prints a run's lines on standard output, its warnings and errors on
/// standard error; fails on an error.
fn print(out: &Outcome) -> ExitCode {
    for line in &out.lines {
        println!("{line}");
    }
    for warning in &out.warnings {
        eprintln!("shuyi-crew: warning: {warning}");
    }
    for error in &out.errors {
        eprintln!("shuyi-crew: error: {error}");
    }
    if out.errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(words: &[&str]) -> Result<Args, String> {
        parse(words).unwrap_or_else(|| panic!("not an id subcommand: {words:?}"))
    }

    #[test]
    fn the_arguments_are_read_or_refused() {
        assert!(parse(&["land", "x"]).is_none());
        assert!(matches!(
            parsed(&["id", "new", "ticket", "--count", "3", "--dry-run"]),
            Ok(Args::New {
                count: Some(3),
                dry_run: true,
                ..
            })
        ));
        assert!(parsed(&["id", "new", "ticket", "--count", "10"]).is_err());
        assert!(parsed(&["id", "new", "ticket", "--count"]).is_err());
        assert!(parsed(&["id", "new", "a;b"]).is_err());
        assert!(matches!(
            parsed(&["id", "reserve", "ticket", "0032", "--for", "o/r:b"]),
            Ok(Args::Reserve { owner: Some(_), .. })
        ));
        assert!(parsed(&["id", "reserve", "ticket", "0032", "--for", "o:b"]).is_err());
        assert!(matches!(
            parsed(&["id", "check", "--base", "HEAD^1", "--head", "o/r:b"]),
            Ok(Args::Check {
                base: Some(_),
                head: Some(_)
            })
        ));
        assert!(parsed(&["id", "check", "--head", "nope"]).is_err());
        assert!(parsed(&["id", "check", "--base"]).is_err());
        assert!(parsed(&["id"]).is_err());
    }

    #[test]
    fn every_help_line_is_indented() {
        for line in HELP.lines() {
            assert!(line.starts_with("  "), "{line:?}");
        }
    }

    #[test]
    fn a_number_is_read_with_its_kinds_digits() {
        let kind = Kind::new("ticket", 4, 1, None);
        assert_eq!(number_of(&kind, "0032"), Ok(32));
        assert!(number_of(&kind, "32").is_err());
        assert!(number_of(&kind, "00032").is_err());
    }
}
