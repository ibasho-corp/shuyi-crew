//! `shuyi-crew gates` (ticket 0275, `docs/gates.md`): runs the checks that
//! the `gates` section of the project's `shuyi-crew.ron` lists, in its
//! order, until one fails. Which ones is the library's
//! ([`shuyi_crew::gates`]).

use std::path::Path;
use std::process::ExitCode;

use shuyi_crew::changed;
use shuyi_crew::gates::{Asked, Changes, Check, Choice, Gates, On, When, named};
use shuyi_crew::git;

use crate::config::{self, Config, FILE};
use crate::run::{JUDGE, ProjectCommand};
use crate::{handoff, share};

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew gates [--fast] [--push] [--all] [--base <rev>]
  shuyi-crew gates <name>... | --list
                                  the project's checks before a push, as
                                  shuyi-crew.ron's `gates` lists them
                                  (docs/gates.md), one after another until
                                  one fails; one that nothing changed since
                                  <rev> (origin's main branch, when left out)
                                  can affect is skipped. --fast: only those
                                  marked so; --push: those for a push alone
                                  too; --all: whatever changed; a name: that
                                  one alone; --list runs nothing. A table of
                                  the results on standard output, what the
                                  checks print on standard error; exit 1 when
                                  one fails, 0 without that section
";

/// What `gates` was asked.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
    asked: Asked,
    list: bool,
    base: Option<String>,
}

/// `words` as this subcommand: `None` when they are another one, an error
/// when they are this one's, badly.
pub fn parse(words: &[&str]) -> Option<Result<Options, String>> {
    let ["gates", rest @ ..] = words else {
        return None;
    };
    Some(options(rest))
}

fn options(words: &[&str]) -> Result<Options, String> {
    let mut options = Options::default();
    let asked = &mut options.asked;
    let mut words = words.iter();
    while let Some(word) = words.next() {
        match *word {
            "--fast" => asked.fast = true,
            "--push" => asked.push = true,
            "--all" => asked.all = true,
            "--list" => options.list = true,
            "--base" => {
                let base = words
                    .next()
                    .filter(|base| !base.is_empty() && !base.starts_with('-'))
                    .ok_or("`--base` needs a revision")?;
                if options.base.replace((*base).to_owned()).is_some() {
                    return Err("`--base` is given twice".to_owned());
                }
            }
            flag if flag.starts_with('-') => return Err(format!("`gates` takes no `{flag}`")),
            name => asked.names.push(name.to_owned()),
        }
    }
    let has_flag = asked.fast || asked.push || asked.all || options.base.is_some();
    if options.list && (has_flag || !asked.names.is_empty()) {
        return Err("`gates --list` shows the whole list: it takes nothing else".to_owned());
    }
    if has_flag && !asked.names.is_empty() {
        let why = "a check `gates` is given by name runs whatever changed: it takes no flag";
        return Err(why.to_owned());
    }
    Ok(options)
}

/// Runs the checks, and prints what became of each.
///
/// # Errors
///
/// A name is no check's, or the file that judges a landing doesn't read.
pub fn run(root: &Path, config: &Config, options: &Options) -> Result<ExitCode, String> {
    let judge = judge(root)?;
    let config = judge.as_ref().unwrap_or(config);
    let Some(gates) = &config.gates else {
        eprintln!("shuyi-crew: `{FILE}` names no `gates` section: no check is run");
        return Ok(ExitCode::SUCCESS);
    };
    if options.list {
        print!("{}", list(gates));
        return Ok(ExitCode::SUCCESS);
    }
    let asked = &options.asked;
    if let Some(name) = gates.unknown(&asked.names) {
        return Err(format!(
            "no check is called `{name}`: `gates` of `{FILE}` has {}",
            named(gates.list.iter().map(|check| &check.name))
        ));
    }
    let main = format!("origin/{}", config.land.main);
    let base = options.base.as_deref().unwrap_or(&main);
    let changes = if gates.choose(asked, None) == gates.choose(asked, Some(&Changes::default())) {
        // None of those that would run goes by what changed.
        None
    } else {
        match changes(root, gates, asked, base) {
            Ok(changes) => Some(changes),
            Err(why) => {
                let why = why.split_whitespace().collect::<Vec<_>>().join(" ");
                println!("No check is skipped for what changed, as that isn't known: {why}\n");
                None
            }
        }
    };
    if let Some(crew) = &config.crew {
        // A check may rebuild the program this call runs from.
        handoff::keep_name(root, crew, &share::attempt());
    }
    let mut rows = Vec::new();
    let mut failed: Option<(&Check, String)> = None;
    let mut left = Vec::new();
    for (check, choice) in gates.choose(asked, changes.as_ref()) {
        let result = match choice {
            Choice::Skip(why) => format!("skipped: {why}"),
            Choice::CiOnly(why) => format!("only in CI: {why}"),
            Choice::Run if failed.is_some() => {
                left.push(&check.name);
                "not run".to_owned()
            }
            Choice::Run => match steps(root, gates, check) {
                Ok(()) => "passed".to_owned(),
                Err(why) => {
                    failed = Some((check, why));
                    "**failed**".to_owned()
                }
            },
        };
        rows.push([check.name.clone(), result, job(check)]);
    }
    print!("{}", table(["Check", "Result", "CI job"], &rows));
    let Some((check, why)) = failed else {
        return Ok(ExitCode::SUCCESS);
    };
    println!("\n`{}` failed: {why}", check.name);
    if let Some(hint) = &check.hint {
        println!("What to do: {hint}");
    }
    if !left.is_empty() {
        println!("Not run: {}", named(left));
    }
    Ok(ExitCode::FAILURE)
}

/// In a step of a landing, the `shuyi-crew.ron` of the commit it lands on.
fn judge(root: &Path) -> Result<Option<Config>, String> {
    let Ok(commit) = std::env::var(JUDGE) else {
        return Ok(None);
    };
    let text = git::text(root, &["cat-file", "blob", &format!("{commit}:./{FILE}")])?;
    let config = config::parse(&text).map_err(|e| format!("{commit}'s {e}"))?;
    Ok(Some(config))
}

/// What the branch changed since it left `base`, and, where a check that may
/// run asks for them, the groups that is in.
fn changes(root: &Path, gates: &Gates, asked: &Asked, base: &str) -> Result<Changes, String> {
    let paths = changed::paths(root, base)?;
    let by_group = |(check, choice): &(&Check, Choice)| {
        *choice == Choice::Run && matches!(check.when, When::Groups(_))
    };
    let mut changes = Changes {
        paths,
        ..Changes::default()
    };
    let Some(groups) = &gates.groups else {
        return Ok(changes);
    };
    if changes.paths.is_empty() || !gates.choose(asked, None).iter().any(by_group) {
        return Ok(changes);
    }
    if let Some(path) = changes
        .paths
        .iter()
        .find(|path| path.contains(['\n', '\r']))
    {
        return Err(format!("the path {path:?} can't be given on a line"));
    }
    let input = changes.paths.iter().map(|path| format!("{path}\n"));
    let input: String = input.collect();
    let command = ProjectCommand::new("gates.groups", groups, &[]);
    let printed = command.output_with(root, Some(&input))?;
    let read = gates.read_groups(&printed);
    changes.groups = read.map_err(|e| format!("{}: {e}", command.name()))?;
    Ok(changes)
}

/// Runs the steps of `check`, up to the first that fails: why it did.
fn steps(root: &Path, gates: &Gates, check: &Check) -> Result<(), String> {
    let at = gates.list.iter().position(|other| other == check);
    let dir = check.dir.as_ref().map_or(root.to_owned(), |d| root.join(d));
    for (i, step) in check.run.iter().enumerate() {
        let field = format!("gates.list[{}].run[{i}]", at.unwrap_or_default());
        let command = ProjectCommand::new(&field, step, &[]);
        eprintln!("shuyi-crew: `{}`: {}", check.name, command.line);
        command.shown(&dir, &check.env)?;
    }
    Ok(())
}

fn job(check: &Check) -> String {
    check.job.clone().unwrap_or_default()
}

/// Every check, what it runs and when.
fn list(gates: &Gates) -> String {
    let rows: Vec<_> = gates
        .list
        .iter()
        .map(|check| {
            let runs = match &check.ci_only {
                Some(why) => format!("only in CI: {why}"),
                None => named(&check.run),
            };
            let on = match &check.when {
                When::Always => "every change".to_owned(),
                When::Paths(globs) => named(globs),
                When::Groups(groups) => format!("the groups {}", named(groups)),
            };
            let marks = match (check.fast, check.on) {
                (true, On::Push) => "fast, push",
                (true, On::Any) => "fast",
                (false, On::Push) => "push",
                (false, On::Any) => "",
            };
            [check.name.clone(), runs, on, marks.to_owned(), job(check)]
        })
        .collect();
    table(
        ["Check", "Runs", "On a change of", "Marked", "CI job"],
        &rows,
    )
}

/// A Markdown table.
fn table<const N: usize>(head: [&str; N], rows: &[[String; N]]) -> String {
    let line = |cells: Vec<String>| format!("| {} |\n", cells.join(" | "));
    let cell = |text: &String| text.replace('|', "\\|").replace(['\r', '\n'], " ");
    let mut text = line(head.map(str::to_owned).to_vec());
    text += &line(vec!["---".to_owned(); N]);
    for row in rows {
        text += &line(row.iter().map(cell).collect());
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn its_words_are_read_and_a_bad_one_is_refused() {
        assert_eq!(parse(&["groups"]), None);
        assert_eq!(parse(&["gates"]), Some(Ok(Options::default())));
        let want = Options {
            asked: Asked {
                fast: true,
                push: true,
                all: true,
                names: Vec::new(),
            },
            list: false,
            base: Some("b".to_owned()),
        };
        let words = ["gates", "--fast", "--push", "--all", "--base", "b"];
        assert_eq!(parse(&words), Some(Ok(want)));
        for bad in [
            &["gates", "--quick"][..],
            &["gates", "--base"],
            &["gates", "--base", "--all"],
            &["gates", "--base", "a", "--base", "b"],
            &["gates", "--list", "fmt"],
            &["gates", "--list", "--fast"],
            &["gates", "--fast", "fmt"],
        ] {
            assert!(matches!(parse(bad), Some(Err(_))), "{bad:?}");
        }
    }

    #[test]
    fn a_cell_keeps_to_its_row() {
        let rows = [["a|b\nc".to_owned()]];
        assert_eq!(table(["x"], &rows), "| x |\n| --- |\n| a\\|b c |\n");
    }
}
