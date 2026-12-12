//! `shuyi-crew`, the program: runs many agent sessions on one repository's
//! tickets at once. Nothing works yet; it prints its version and its help.

use std::process::ExitCode;

const HELP: &str = "\
shuyi-crew: run many agent sessions on one repository's tickets at once

Nothing works yet: the commands come with Shuyi Crew's tickets.

usage:
  shuyi-crew --help       print this help
  shuyi-crew --version    print the version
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
        _ => {
            eprintln!(
                "shuyi-crew: unknown arguments `{}`\n\n{HELP}",
                args.join(" ")
            );
            ExitCode::from(2)
        }
    }
}
