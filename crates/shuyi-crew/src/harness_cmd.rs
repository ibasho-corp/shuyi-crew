//! `shuyi-crew harness`: prints the harnesses' capability matrix, and how
//! a conductor starts one session of an item (ticket 3708). It needs no
//! project: the matrix ships with the program.

use std::process::ExitCode;

use shuyi_crew::harness::{self, Launch};
use shuyi_crew::roles::Role;

use crate::run::check_id;

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew harness [<name>]     the harnesses' capability matrix
                                  (harnesses.ron), or one harness's rows
  shuyi-crew harness launch <harness> <item> --model <pair> --effort <word>
            [--agents <n>] [--role worker|validator|retro]
                                  how to start <role> on <item>: the model
                                  argument checked for <harness>, the effort,
                                  and the slots the item reserves (JSON); a
                                  model or effort word it doesn't know is an
                                  error naming the item and the known words
";

/// `harness`'s arguments.
pub enum Args {
    /// Print the matrix, or one harness's rows.
    Show(Option<String>),
    /// How to start a session.
    Launch {
        harness: String,
        item: String,
        model: String,
        effort: String,
        agents: Option<u32>,
        role: Role,
    },
}

/// `words` as `harness`'s arguments: `None` when they are another
/// subcommand's.
pub fn parse(words: &[&str]) -> Option<Result<Args, String>> {
    Some(match words {
        ["harness"] => Ok(Args::Show(None)),
        ["harness", "launch", harness, item, flags @ ..] => launch_flags(harness, item, flags),
        ["harness", "launch", ..] => {
            Err("`harness launch` takes <harness> <item> --model <pair> --effort <word>".to_owned())
        }
        ["harness", name] => Ok(Args::Show(Some((*name).to_owned()))),
        ["harness", ..] => Err("`harness` takes nothing, a harness's name, or `launch`".to_owned()),
        _ => return None,
    })
}

fn launch_flags(harness: &str, item: &str, mut flags: &[&str]) -> Result<Args, String> {
    check_id(item)?;
    let (mut model, mut effort, mut agents, mut role) = (None, None, None, Role::Worker);
    loop {
        flags = match flags {
            [] => break,
            ["--model", m, rest @ ..] => {
                model = Some((*m).to_owned());
                rest
            }
            ["--effort", e, rest @ ..] => {
                effort = Some((*e).to_owned());
                rest
            }
            ["--agents", n, rest @ ..] => {
                agents =
                    Some(n.parse().ok().filter(|&n| n > 0).ok_or_else(|| {
                        format!("`--agents` takes a whole number from 1, not `{n}`")
                    })?);
                rest
            }
            ["--role", r, rest @ ..] => {
                role = harness::role(r)?;
                rest
            }
            [other, ..] => return Err(format!("`harness launch` doesn't take `{other}`")),
        };
    }
    let (Some(model), Some(effort)) = (model, effort) else {
        return Err(
            "`harness launch` needs --model <pair> and --effort <word>, as the \
                    item's ticket writes them"
                .to_owned(),
        );
    };
    Ok(Args::Launch {
        harness: harness.to_owned(),
        item: item.to_owned(),
        model,
        effort,
        agents,
        role,
    })
}

/// Runs `harness`.
pub fn run(args: Args) -> Result<ExitCode, String> {
    let matrix = harness::load()?;
    match args {
        Args::Show(None) => print!("{}", harness::text(&matrix)),
        Args::Show(Some(name)) => {
            let one = matrix.harness(&name)?.clone();
            let only = harness::Harnesses {
                version: matrix.version,
                models: Vec::new(),
                harnesses: vec![one],
            };
            print!("{}", harness::text(&only));
            for m in &matrix.models {
                match m.args.iter().find(|a| a.harness == name) {
                    Some(a) => println!(
                        "  model {}: {} (checked {}, {})",
                        m.word, a.arg, a.checked, a.source
                    ),
                    None => println!("  model {}: none checked", m.word),
                }
            }
        }
        Args::Launch {
            harness,
            item,
            model,
            effort,
            agents,
            role,
        } => {
            let launch: Launch =
                harness::launch(&matrix, &harness, &item, &model, &effort, agents, role)?;
            let text = serde_json::to_string_pretty(&launch).map_err(|e| e.to_string())?;
            println!("{text}");
        }
    }
    Ok(ExitCode::SUCCESS)
}
