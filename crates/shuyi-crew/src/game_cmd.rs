//! `shuyi-crew new`, `list`, `ready` and `check`: a game's work items and
//! decisions (ticket 3709, `docs/game-items.md`); `touches` and
//! `overlaps`, their footprint and conflicts, and `init game`, which
//! writes a game's `shuyi-crew.ron` naming these (ticket 0111) and, as
//! `init studio` does, the project's Claude Code settings that offer Shuyi
//! Studio (ticket 0116). The
//! formats, the lint, the footprint and the conflicts are the library's
//! ([`shuyi_crew::game`]); this module reads the arguments, reserves a
//! new entry's id as every project's are ([`shuyi_crew::ids`]), writes and
//! prints.

use std::io::Write as _;
use std::path::Path;
use std::process::ExitCode;

use shuyi_crew::claude_settings;
use shuyi_crew::game::{self, Decision, Entry, Work};
use shuyi_crew::ids::{Ids, Says};
use shuyi_crew::secret;

use crate::config::{Config, FILE};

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
  shuyi-crew touches <id>         a work item's footprint (JSON): its own
                                  file and its `touches`; a game's
                                  `footprint` command. To see what `plan`
                                  reads, use `footprint`
  shuyi-crew overlaps <id>...     which work items may run together (JSON):
                                  apart when their `touches` can name one
                                  file; a game's `conflicts` command
  shuyi-crew init game            write a game's shuyi-crew.ron, naming the
                                  game commands above, its work/ and
                                  decisions/ folders, and what `init
                                  studio` writes. Needs no shuyi-crew.ron;
                                  exit 1, writing nothing, when one is
                                  there
  shuyi-crew init studio          add to .claude/settings.json the lines
                                  that offer Shuyi Studio to everyone who
                                  trusts the folder, kept up to date
                                  (docs/studio-plugins.md); every other
                                  key is kept. Exit 1, writing nothing,
                                  on a file that isn't JSON or that says
                                  otherwise
";

/// The `shuyi-crew.ron` `init game` writes: Shuyi Crew's own game
/// commands, and no check, which are the game's own (ticket 0111).
pub const GAME_RON: &str = r#"// A game's Shuyi Crew profile, written by `shuyi-crew init game`
// (Shuyi Crew's docs/game-items.md and docs/shuyi-crew-ron.md).
(
    version: 1,
    commands: (
        // The work items ready to start, from work/W-NNNN.md.
        items: "shuyi-crew ready",
        items_none: Some("No work item is ready."),
        // An item's footprint: its own file and its `touches`.
        footprint: "shuyi-crew touches {id}",
        // Two items are apart when their `touches` can name one file.
        conflicts: "shuyi-crew overlaps {ids}",
        // The checks a branch passes before it lands, each a command
        // whose exit 0 is a pass: this game's own build and tests, which
        // Shuyi Crew can't know. Name them here, e.g. "cargo test".
        checks: [],
    ),
)
"#;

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
    /// `touches <id>`.
    Touches(String),
    /// `overlaps <id>...`.
    Overlaps(Vec<String>),
}

impl Args {
    /// Refuses a credential in the text a new entry writes (ticket 0028).
    pub fn no_credential(&self) -> Result<(), String> {
        match self {
            Self::NewWork { title } => secret::refuse("the title", title),
            Self::NewDecision { rule, by, words } => secret::refuse("the rule", rule)
                .and_then(|()| secret::refuse("`--by`", by))
                .and_then(|()| secret::refuse("`--words`", words)),
            Self::List | Self::Ready | Self::Check | Self::Touches(_) | Self::Overlaps(_) => Ok(()),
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
        ["touches", id] => crate::run::check_id(id).map(|()| Args::Touches((*id).to_owned())),
        ["touches", ..] => Err("`touches` takes one work item's id".to_owned()),
        ["overlaps", ids @ ..] if !ids.is_empty() => ids
            .iter()
            .map(|id| crate::run::check_id(id).map(|()| (*id).to_owned()))
            .collect::<Result<_, _>>()
            .map(Args::Overlaps),
        ["overlaps"] => Err("`overlaps` takes one work item's id or more".to_owned()),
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
        Args::Touches(id) => {
            let game = read(root)?;
            let work = item(&game, id)?;
            json(&game::footprint(work, |path| root.join(path).exists()))
        }
        Args::Overlaps(ids) => {
            let game = read(root)?;
            let items = ids
                .iter()
                .map(|id| item(&game, id))
                .collect::<Result<Vec<_>, _>>()?;
            json(&game::conflicts(&items))
        }
    }
}

/// The work item `id` of `game`.
fn item<'g>(game: &'g game::Game, id: &str) -> Result<&'g Work, String> {
    game.work
        .iter()
        .map(|(_, w)| w)
        .find(|w| w.id == id)
        .ok_or_else(|| format!("no work item {id} in work/"))
}

/// Prints `value` as JSON, pretty.
fn json(value: &impl serde::Serialize) -> Result<ExitCode, String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    println!("{text}");
    Ok(ExitCode::SUCCESS)
}

/// `init game` in `root`: writes [`GAME_RON`] where no `shuyi-crew.ron`
/// is, then the `work/` and `decisions/` folders that aren't there, then
/// the Claude Code settings `init studio` writes; with one there, or
/// settings it would refuse, an error that writes nothing (tickets 0111,
/// 0116).
pub fn init(root: &Path) -> Result<ExitCode, String> {
    let file = root.join(FILE);
    if file.exists() {
        return Err(format!(
            "`{FILE}` is here already: nothing is written (edit it, or remove it first)"
        ));
    }
    // Read before anything is written, so a refusal writes nothing.
    let settings = claude_settings::plan(root)?;
    // `create_new`: a file another run writes meanwhile is never replaced.
    let mut out = match std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&file)
    {
        Ok(out) => out,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(format!(
                "`{FILE}` is here already: nothing is written (edit it, or remove it first)"
            ));
        }
        Err(e) => return Err(format!("`{FILE}` can't be written: {e}")),
    };
    out.write_all(GAME_RON.as_bytes())
        .map_err(|e| format!("`{FILE}` can't be written: {e}"))?;
    println!("{FILE}");
    for entry in [Entry::Work, Entry::Decision] {
        let folder = entry.folder();
        let path = root.join(folder);
        if !path.is_dir() {
            std::fs::create_dir_all(&path).map_err(|e| format!("{folder}/ can't be made: {e}"))?;
            println!("{folder}/");
        }
    }
    if settings.write()? {
        println!("{}", claude_settings::FILE);
    }
    println!("name this game's build and tests in `checks`");
    println!("{COMMIT_SETTINGS}");
    Ok(ExitCode::SUCCESS)
}

/// What to do with the settings once written.
const COMMIT_SETTINGS: &str = "commit .claude/settings.json: everyone who trusts the folder \
     is offered Shuyi Studio, kept up to date";

/// `init studio` in `root`, a project with its `shuyi-crew.ron`: adds the
/// settings entries that offer Shuyi Studio ([`claude_settings`]), or says
/// they are there (ticket 0116).
pub fn init_studio(root: &Path) -> Result<ExitCode, String> {
    if !root.join(FILE).is_file() {
        return Err(format!(
            "no `{FILE}` here: run this at the project's root (`init game` writes one for a game)"
        ));
    }
    let settings = claude_settings::plan(root)?;
    if settings.write()? {
        println!("{}", claude_settings::FILE);
        println!("{COMMIT_SETTINGS}");
    } else {
        println!(
            "{} offers Shuyi Studio already: nothing to write",
            claude_settings::FILE
        );
    }
    Ok(ExitCode::SUCCESS)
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
        assert!(matches!(parsed(&["touches", "W-0001"]), Ok(Args::Touches(id)) if id == "W-0001"));
        assert!(parsed(&["touches"]).is_err());
        assert!(parsed(&["touches", "W-0001", "W-0002"]).is_err());
        assert!(parsed(&["touches", "a b"]).is_err());
        assert!(matches!(
            parsed(&["overlaps", "W-0001", "W-0002"]),
            Ok(Args::Overlaps(ids)) if ids == ["W-0001", "W-0002"]
        ));
        assert!(parsed(&["overlaps"]).is_err());
        assert!(parsed(&["overlaps", "W-0001", "$x"]).is_err());
    }

    #[test]
    fn the_file_init_writes_reads_and_names_the_game_commands() {
        let config = crate::config::parse(GAME_RON).unwrap_or_else(|e| panic!("{e}"));
        let c = &config.commands;
        assert_eq!(c.items, "shuyi-crew ready");
        assert_eq!(c.items_none.as_deref(), Some(NONE_READY));
        assert_eq!(c.footprint, "shuyi-crew touches {id}");
        assert_eq!(c.conflicts, "shuyi-crew overlaps {ids}");
        assert_eq!(c.checks.len(), 0);
        // Each command it names is one this module takes.
        for line in [&c.items, &c.footprint, &c.conflicts] {
            let words: Vec<&str> = line
                .strip_prefix("shuyi-crew ")
                .unwrap_or_default()
                .split(' ')
                .map(|w| match w {
                    "{id}" | "{ids}" => "W-0001",
                    w => w,
                })
                .collect();
            assert!(matches!(parse(&words), Some(Ok(_))), "{line}");
        }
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
