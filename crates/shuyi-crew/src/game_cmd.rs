//! `shuyi-crew new`, `list`, `ready` and `check`: a game's work items and
//! decisions (ticket 3709, `docs/game-items.md`). The formats and the lint
//! are the library's ([`shuyi_crew::game`]); this module reads the
//! arguments, reserves a new entry's id as every project's are
//! ([`shuyi_crew::ids`]), writes and prints.

use std::path::Path;
use std::process::ExitCode;

use shuyi_crew::game::{self, Decision, Entry, Work};
use shuyi_crew::ids::{Ids, Says};
use shuyi_crew::secret;

use crate::config::Config;

/// The help lines of these subcommands.
pub const HELP: &str = "\
\x20 shuyi-crew new work <title>     a game's new work item, work/W-NNNN.md,
                                  its id reserved for this branch as `id
                                  new` reserves one (docs/game-items.md);
                                  prints its path
  shuyi-crew new decision <rule> --by <who> --words <said>
                                  a game's new decision, D-NNNN.ron in
                                  decisions/, standing: <said> verbatim, as
                                  <who> gave it; prints its path
  shuyi-crew list                 every work item (open, or done and when)
                                  and decision (standing or not), one a line
  shuyi-crew ready                the work items that can start, one a line,
                                  its id first: not done, every blocker
                                  done; by rank, then id
  shuyi-crew check                lint work/ and decisions/: ids, cycles,
                                  dangling `assumes` and `supersedes`, a
                                  superseded decision still standing; exit 1
                                  on a problem
";

/// What `ready` prints when no item is ready: a game's `items_none`.
pub const NONE_READY: &str = "No work item is ready.";

/// A game subcommand, its arguments read.
pub enum Args {
    /// `new work`.
    NewWork {
        /// Its title.
        title: String,
    },
    /// `new decision`.
    NewDecision {
        /// The rule.
        rule: String,
        /// Who gave it.
        by: String,
        /// Their words.
        words: String,
    },
    /// `list`.
    List,
    /// `ready`.
    Ready,
    /// `check`.
    Check,
}

impl Args {
    /// Refuses a credential in the text a new entry writes (ticket 0028).
    pub fn no_credential(&self) -> Result<(), String> {
        match self {
            Self::NewWork { title } => secret::refuse("the title", title),
            Self::NewDecision { rule, by, words } => secret::refuse("the rule", rule)
                .and_then(|()| secret::refuse("`--by`", by))
                .and_then(|()| secret::refuse("`--words`", words)),
            Self::List | Self::Ready | Self::Check => Ok(()),
        }
    }
}

/// `words` as a game subcommand: `None` when they are another one, an
/// error when they are this one's, badly.
pub fn parse(words: &[&str]) -> Option<Result<Args, String>> {
    let nothing = |name: &str, rest: &[&str], args: Args| {
        if rest.is_empty() {
            Ok(args)
        } else {
            Err(format!("`{name}` takes nothing"))
        }
    };
    Some(match words {
        ["new", "work", title] => text("<title>", title).map(|title| Args::NewWork { title }),
        ["new", "decision", rule, flags @ ..] => decision(rule, flags),
        ["new", ..] => Err(
            "`new` takes `work <title>`, or `decision <rule> --by <who> --words <said>`".to_owned(),
        ),
        ["list", rest @ ..] => nothing("list", rest, Args::List),
        ["ready", rest @ ..] => nothing("ready", rest, Args::Ready),
        ["check", rest @ ..] => nothing("check", rest, Args::Check),
        _ => return None,
    })
}

/// `value` as one line of text that isn't blank.
fn text(what: &str, value: &str) -> Result<String, String> {
    if value.trim().is_empty() || value.contains(['\n', '\r']) {
        Err(format!("{what} is one line that isn't blank"))
    } else {
        Ok(value.trim().to_owned())
    }
}

fn decision(rule: &str, mut flags: &[&str]) -> Result<Args, String> {
    let (mut by, mut words) = (None, None);
    loop {
        flags = match flags {
            [] => break,
            ["--by", who, rest @ ..] if by.is_none() => {
                by = Some(text("`--by`", who)?);
                rest
            }
            // The words are kept verbatim: several lines are theirs.
            ["--words", said, rest @ ..] if words.is_none() && !said.trim().is_empty() => {
                words = Some((*said).to_owned());
                rest
            }
            _ => {
                return Err(
                    "`new decision` takes `<rule> --by <who> --words <said>`, each once".to_owned(),
                );
            }
        };
    }
    match (by, words) {
        (Some(by), Some(words)) => Ok(Args::NewDecision {
            rule: text("<rule>", rule)?,
            by,
            words,
        }),
        _ => Err("`new decision` needs `--by <who>` and `--words <said>`".to_owned()),
    }
}

/// Runs `args` in the game at `root`.
pub fn run(root: &Path, config: &Config, args: &Args) -> Result<ExitCode, String> {
    match args {
        Args::NewWork { title } => new(root, config, Entry::Work, |id| {
            Ok(Work::new(id, title).text())
        }),
        Args::NewDecision { rule, by, words } => new(root, config, Entry::Decision, |id| {
            Decision::new(id, rule, by, words).text()
        }),
        Args::List => {
            let game = read(root)?;
            for (_, w) in &game.work {
                let state = w
                    .done
                    .as_ref()
                    .map_or_else(|| "open".to_owned(), |d| format!("done {d}"));
                println!("{}  {state:<15}  {}", w.id, w.title);
            }
            for (_, d) in &game.decisions {
                let state = match (d.standing, d.provisional) {
                    (false, _) => "not standing",
                    (true, true) => "provisional",
                    (true, false) => "standing",
                };
                println!("{}  {state:<15}  {}", d.id, d.rule);
            }
            Ok(ExitCode::SUCCESS)
        }
        Args::Ready => {
            let game = read(root)?;
            let ready = game::ready(&game);
            if ready.is_empty() {
                println!("{NONE_READY}");
            }
            for w in ready {
                println!("{}  {}", w.id, w.title);
            }
            Ok(ExitCode::SUCCESS)
        }
        Args::Check => {
            let problems = game::lint(&game::read(root)?);
            for problem in &problems {
                println!("{problem}");
            }
            Ok(if problems.is_empty() {
                println!("check: passes");
                ExitCode::SUCCESS
            } else {
                println!("check: {} problems", problems.len());
                ExitCode::FAILURE
            })
        }
    }
}

/// The game at `root`, each file that didn't read a warning.
fn read(root: &Path) -> Result<game::Game, String> {
    let game = game::read(root)?;
    for problem in &game.unread {
        eprintln!("shuyi-crew: warning: {problem} (left out; `shuyi-crew check` lints it)");
    }
    Ok(game)
}

/// Takes `entry`'s next id, reserved for this branch, and writes its file
/// with the text `text` gives for it.
fn new(
    root: &Path,
    config: &Config,
    entry: Entry,
    text: impl Fn(&str) -> Result<String, String>,
) -> Result<ExitCode, String> {
    let kinds = game::kinds();
    let origin = crate::id::game_origin(root, config)?;
    let says = Says {
        new: "shuyi-crew new".to_owned(),
        ..Says::default()
    };
    let ids = Ids::new(&origin, &kinds, says);
    let kind = ids.kind(entry.kind())?;
    let out = ids.next(kind, 1, false, origin.checkout_owner());
    for warning in &out.warnings {
        eprintln!("shuyi-crew: warning: {warning}");
    }
    if !out.errors.is_empty() {
        return Err(out.errors.join("\n"));
    }
    let number = out
        .lines
        .first()
        .and_then(|line| kind.parse(line))
        .ok_or_else(|| format!("no {} id was given", entry.kind()))?;
    let path = entry.path(number);
    let file = root.join(&path);
    if file.exists() {
        return Err(format!("{path} is there already: nothing is written"));
    }
    let text = text(&entry.id(number))?;
    std::fs::create_dir_all(root.join(entry.folder()))
        .and_then(|()| std::fs::write(&file, text))
        .map_err(|e| format!("{path} can't be written: {e}"))?;
    println!("{path}");
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(words: &[&str]) -> Result<Args, String> {
        parse(words).unwrap_or_else(|| panic!("not a game subcommand: {words:?}"))
    }

    #[test]
    fn the_arguments_are_read_or_refused() {
        assert!(parse(&["id", "new", "work"]).is_none());
        assert!(matches!(
            parsed(&["new", "work", " Jump "]),
            Ok(Args::NewWork { title }) if title == "Jump"
        ));
        assert!(parsed(&["new", "work", " "]).is_err());
        assert!(parsed(&["new", "work", "a\nb"]).is_err());
        assert!(parsed(&["new", "work"]).is_err());
        assert!(parsed(&["new", "ticket", "x"]).is_err());
        assert!(matches!(
            parsed(&["new", "decision", "r", "--words", "a\nb", "--by", "Nick"]),
            Ok(Args::NewDecision { words, .. }) if words == "a\nb"
        ));
        assert!(parsed(&["new", "decision", "r", "--by", "Nick"]).is_err());
        assert!(parsed(&["new", "decision", "r", "--by", "A", "--by", "B"]).is_err());
        assert!(parsed(&["new", "decision", "r", "--by", "A", "--words", " "]).is_err());
        assert!(parsed(&["new", "decision", "r", "--by", "A", "--words", "w", "x"]).is_err());
        assert!(matches!(parsed(&["list"]), Ok(Args::List)));
        assert!(matches!(parsed(&["ready"]), Ok(Args::Ready)));
        assert!(matches!(parsed(&["check"]), Ok(Args::Check)));
        assert!(parsed(&["check", "--json"]).is_err());
    }

    #[test]
    fn a_credential_in_a_new_entry_is_refused() {
        let token = format!("ghp_{}", "a".repeat(36));
        let new = Args::NewWork {
            title: format!("use {token}"),
        };
        let e = new.no_credential().err().unwrap_or_default();
        assert!(!e.is_empty() && !e.contains(&token), "{e}");
        let decision = Args::NewDecision {
            rule: "r".to_owned(),
            by: "Nick".to_owned(),
            words: token,
        };
        assert!(decision.no_credential().is_err());
    }

    #[test]
    fn every_help_line_is_indented() {
        for line in HELP.lines() {
            assert!(line.starts_with("  "), "{line:?}");
        }
    }
}
