//! `shuyi-crew`, the program: runs many agent sessions on one repository's
//! tickets at once. It measures the machine for a run's cap; the rest
//! comes with Shuyi Crew's tickets.

use shuyi_crew::cap::{SessionNeed, building_sessions, run_cap};
use shuyi_crew::cap_report;
use shuyi_crew::machine::{Machine, ThisMachine};
use std::path::Path;
use std::process::ExitCode;

const HELP: &str = "\
shuyi-crew: run many agent sessions on one repository's tickets at once

usage:
  shuyi-crew cap [--agents <n>]   the run's cap: the lower of <n> and the
                                  building sessions this machine fits
  shuyi-crew --help               print this help
  shuyi-crew --version            print the version
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        [] | ["--help" | "-h" | "help"] => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        ["--version" | "-V"] => {
            println!("shuyi-crew {}", env!("CARGO_PKG_VERSION"));
            ExitCode::SUCCESS
        }
        ["cap"] => cap(None),
        ["cap", "--agents", n] => match n.parse::<u32>() {
            Ok(n) if n > 0 => cap(Some(n)),
            _ => usage(&format!(
                "`--agents` takes a whole number from 1, not `{n}`"
            )),
        },
        _ => usage(&format!("unknown arguments `{}`", args.join(" "))),
    }
}

/// Prints the run's cap. The worktrees are measured where the program
/// runs; the per-session need is the default until `shuyi-crew.ron` is
/// read (ticket 0002).
fn cap(agents: Option<u32>) -> ExitCode {
    let measures = match ThisMachine.measure(Path::new(".")) {
        Ok(m) => m,
        Err(e) => {
            eprintln!("shuyi-crew: can't measure the machine: {e}");
            return ExitCode::FAILURE;
        }
    };
    let cap = run_cap(agents, building_sessions(measures, SessionNeed::DEFAULT));
    print!("{}", cap_report(&cap));
    if cap.cap == 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

fn usage(problem: &str) -> ExitCode {
    eprintln!("shuyi-crew: {problem}\n\n{HELP}");
    ExitCode::from(2)
}
