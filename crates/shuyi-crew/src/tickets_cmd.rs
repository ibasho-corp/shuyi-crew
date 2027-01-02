//! `shuyi-crew tickets lint` (ticket 0271, `docs/tickets.md`): the
//! project's ticket files, checked by the rules the `tickets` section of its
//! `shuyi-crew.ron` names, and with `--base` what the branch
//! does to them (ticket 0272). The checker is the library's
//! ([`shuyi_crew::tickets`]).

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;
use shuyi_crew::git;
use shuyi_crew::tickets::lint::{Gh, Report, lint};
use shuyi_crew::tickets::pull_request::{self, Change, Named};
use shuyi_crew::tickets::{Rules, Ticket};

use crate::config::{Config, FILE};
use crate::others::gh_program;

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew tickets lint [--json] [--base <rev> [--title <title>]
                          [--branch <branch>] [--wip]]
                                  check the project's ticket files by the
                                  rules shuyi-crew.ron's `tickets` names, one
                                  line a finding (docs/tickets.md); --base
                                  checks what this branch does to them since
                                  <rev> too, by its pull request's title and
                                  branch (this one's, when left out), a
                                  ticket not yet done only a warning with
                                  --wip; exit 1 on an error, 0 on a warning
                                  or without that section
";

/// What `tickets lint` was asked.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Options {
    json: bool,
    base: Option<String>,
    title: Option<String>,
    branch: Option<String>,
    wip: bool,
}

/// `words` as this subcommand: `None` when they are another one, an error
/// when they are this one's, badly.
pub fn parse(words: &[&str]) -> Option<Result<Options, String>> {
    let ["tickets", rest @ ..] = words else {
        return None;
    };
    Some(match rest {
        ["lint", flags @ ..] => options(flags),
        _ => Err("`tickets` takes `lint`".to_owned()),
    })
}

/// The flags of `tickets lint`.
fn options(flags: &[&str]) -> Result<Options, String> {
    let mut options = Options::default();
    let mut flags = flags.iter();
    while let Some(flag) = flags.next() {
        let slot = match *flag {
            "--json" => {
                options.json = true;
                continue;
            }
            "--wip" => {
                options.wip = true;
                continue;
            }
            "--base" => &mut options.base,
            "--title" => &mut options.title,
            "--branch" => &mut options.branch,
            other => return Err(format!("`tickets lint` takes no `{other}`")),
        };
        let value = flags
            .next()
            .filter(|value| !value.is_empty())
            .ok_or_else(|| format!("`{flag}` needs a value"))?;
        if slot.replace((*value).to_owned()).is_some() {
            return Err(format!("`{flag}` is given twice"));
        }
    }
    if options.base.is_none()
        && (options.title.is_some() || options.branch.is_some() || options.wip)
    {
        return Err("`--title`, `--branch` and `--wip` go with `--base <rev>`".to_owned());
    }
    if options
        .base
        .as_ref()
        .is_some_and(|base| base.starts_with('-'))
    {
        return Err("`--base` needs a revision".to_owned());
    }
    Ok(options)
}

/// What the branch checked out in `root` does to the tickets `read` since
/// `base`, by the rules that ask.
fn branch(
    root: &Path,
    rules: &Rules,
    read: &[Ticket],
    base: &str,
    options: &Options,
) -> Result<Report, String> {
    if rules.pull_requests.is_none() && !rules.ready_on_landing && !rules.written_follow_ups {
        return Ok(Report::default());
    }
    let change = Change::since(root, base, rules)?;
    let here = match &options.branch {
        Some(branch) => Some(branch.clone()),
        None => git::current_branch(root)?,
    };
    let named = Named {
        title: options.title.as_deref(),
        branch: here.as_deref(),
        wip: options.wip,
    };
    let mut report = pull_request::check(read, rules, &change, named);
    report
        .errors
        .extend(pull_request::landing(read, rules, &change.base));
    Ok(report)
}

/// Checks the tickets and prints what is wrong.
///
/// # Errors
///
/// The section's folder goes through a link.
pub fn run(root: &Path, config: &Config, options: &Options) -> Result<ExitCode, String> {
    let Some(rules) = &config.tickets else {
        eprintln!("shuyi-crew: `{FILE}` names no `tickets` section: no ticket is checked");
        return Ok(ExitCode::SUCCESS);
    };
    let gh = Gh {
        program: gh_program(),
    };
    let (mut report, read) = lint(&rules.folder_in(root)?, rules, &gh);
    if let Some(base) = &options.base {
        match branch(root, rules, &read, base, options) {
            Ok(found) => {
                report.errors.extend(found.errors);
                report.warnings.extend(found.warnings);
            }
            Err(e) => report.errors.push(format!(
                "what this branch does since `{base}` can't be told: {e}"
            )),
        }
    }
    if options.json {
        let answer = json!({
            "schema": "shuyi-crew/tickets-lint/v1",
            "tickets": read.len(),
            "errors": report.errors,
            "warnings": report.warnings,
        });
        println!("{answer:#}");
    } else {
        for error in &report.errors {
            println!("error: {error}");
        }
        for warning in &report.warnings {
            println!("warning: {warning}");
        }
        println!(
            "{} tickets in {}: {} errors, {} warnings",
            read.len(),
            rules.folder,
            report.errors.len(),
            report.warnings.len()
        );
    }
    Ok(if report.passes() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}
