//! `cargo xtask <task>`: Shuyi Crew's own repository checks.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use xtask::ticket_lint::{self, GhEngineTickets};

const HELP: &str = "\
cargo xtask: Shuyi Crew's own repository checks

usage:
  cargo xtask ticket-lint [<tickets dir>]
      lint tickets/open/ and tickets/done/ (default: this repository's
      tickets/); engine# blockers are checked on GitHub with `gh`
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["ticket-lint"] => ticket_lint(&repository_root().join("tickets")),
        ["ticket-lint", dir] => ticket_lint(Path::new(dir)),
        [] | ["--help" | "-h" | "help"] => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        _ => {
            eprintln!(
                "cargo xtask: unknown arguments `{}`\n\n{HELP}",
                args.join(" ")
            );
            ExitCode::from(2)
        }
    }
}

/// The workspace root: the folder above this crate's.
fn repository_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap_or(manifest).to_path_buf()
}

fn ticket_lint(tickets: &Path) -> ExitCode {
    let report = ticket_lint::lint(tickets, &GhEngineTickets::default());
    for warning in &report.warnings {
        eprintln!("warning: {warning}");
    }
    for error in &report.errors {
        eprintln!("error: {error}");
    }
    if report.passes() {
        println!("ticket-lint: {} passes", tickets.display());
        ExitCode::SUCCESS
    } else {
        eprintln!("ticket-lint: {} error(s)", report.errors.len());
        ExitCode::FAILURE
    }
}
