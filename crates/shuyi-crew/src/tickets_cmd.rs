//! `shuyi-crew tickets lint` (ticket 0271, `docs/tickets.md`): the
//! project's ticket files, checked by the rules the `tickets` section of its
//! `shuyi-crew.ron` names. The checker is the library's
//! ([`shuyi_crew::tickets::lint`]).

use std::path::Path;
use std::process::ExitCode;

use serde_json::json;
use shuyi_crew::tickets::lint::{Gh, lint};

use crate::config::{Config, FILE};
use crate::others::gh_program;

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew tickets lint [--json]
                                  check the project's ticket files by the
                                  rules shuyi-crew.ron's `tickets` names, one
                                  line a finding (docs/tickets.md); exit 1 on
                                  an error, 0 on a warning or without that
                                  section
";

/// `words` as this subcommand, and whether it answers in JSON: `None` when
/// they are another one, an error when they are this one's, badly.
pub fn parse(words: &[&str]) -> Option<Result<bool, String>> {
    let ["tickets", rest @ ..] = words else {
        return None;
    };
    Some(match rest {
        ["lint"] => Ok(false),
        ["lint", "--json"] => Ok(true),
        _ => Err("`tickets` takes `lint [--json]`".to_owned()),
    })
}

/// Checks the tickets and prints what is wrong.
///
/// # Errors
///
/// The section's folder goes through a link.
pub fn run(root: &Path, config: &Config, json: bool) -> Result<ExitCode, String> {
    let Some(rules) = &config.tickets else {
        eprintln!("shuyi-crew: `{FILE}` names no `tickets` section: no ticket is checked");
        return Ok(ExitCode::SUCCESS);
    };
    let gh = Gh {
        program: gh_program(),
    };
    let (report, read) = lint(&rules.folder_in(root)?, rules, &gh);
    if json {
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
