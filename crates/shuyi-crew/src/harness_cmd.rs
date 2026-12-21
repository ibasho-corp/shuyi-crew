//! `shuyi-crew harness`: prints the harnesses' capability matrix, and how
//! a conductor starts one session of an item (ticket 3708). It needs no
//! project: the matrix ships with the program.

use std::process::ExitCode;

use shuyi_crew::harness::{self, Launch};
use shuyi_crew::roles::Role;

use crate::run::check_id;

/// The help lines of this subcommand.
pub const HELP: &str = "\
\x20 shuyi-crew harness [<name>] [--json]
                                  the harnesses' capability matrix
                                  (harnesses.ron), or one harness's rows;
                                  --json: as JSON, for Shuyi Studio's
                                  plugin (cursor names grok-build)
  shuyi-crew harness launch <harness> <item> --model <pair> --effort <word>
            [--agents <n>] [--role worker|validator|retro]
                                  how to start <role> on <item>: the model
                                  argument checked for <harness>, the effort,
                                  and the slots the item reserves (JSON); a
                                  pair word it doesn't know is passed over,
                                  named in `note`; a pair with no word for
                                  <harness>, or an unknown effort, is an
                                  error naming the item and the known words
  shuyi-crew harness allowlist <harness>
                                  the allowlist proposed for a conductor's
                                  unattended workers (JSON): the shuyi-crew
                                  subcommands their brief names, git on
                                  their own branch and, in a project, its
                                  checks. Yours to install and to widen:
                                  it writes no settings file
";

/// `harness`'s arguments.
pub enum Args {
    /// Print the matrix, or one harness's rows; in JSON when json.
    Show {
        /// The harness; None is every one.
        name: Option<String>,
        /// As JSON (ticket 0044).
        json: bool,
    },
    /// The allowlist proposed for unattended workers (ticket 0142).
    Allowlist(String),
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
        ["harness"] => Ok(Args::Show {
            name: None,
            json: false,
        }),
        ["harness", "--json"] => Ok(Args::Show {
            name: None,
            json: true,
        }),
        ["harness", name, "--json"] if *name != "launch" => Ok(Args::Show {
            name: Some((*name).to_owned()),
            json: true,
        }),
        ["harness", "allowlist", name] => Ok(Args::Allowlist((*name).to_owned())),
        ["harness", "allowlist", ..] => Err("`harness allowlist` takes a harness".to_owned()),
        ["harness", "launch", harness, item, flags @ ..] => launch_flags(harness, item, flags),
        ["harness", "launch", ..] => {
            Err("`harness launch` takes <harness> <item> --model <pair> --effort <word>".to_owned())
        }
        ["harness", name] => Ok(Args::Show {
            name: Some((*name).to_owned()),
            json: false,
        }),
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

/// The matrix cut to the harness `name`: its row, and each model word
/// with its argument there alone.
fn one_harness(matrix: &harness::Harnesses, name: &str) -> Result<harness::Harnesses, String> {
    let name = harness::canonical(name);
    let one = matrix.harness(name)?.clone();
    let models = matrix
        .models
        .iter()
        .map(|m| harness::ModelWord {
            args: m
                .args
                .iter()
                .filter(|a| a.harness == name)
                .cloned()
                .collect(),
            ..m.clone()
        })
        .collect();
    Ok(harness::Harnesses {
        version: matrix.version,
        models,
        harnesses: vec![one],
    })
}

fn print_json(value: &impl serde::Serialize) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    println!("{text}");
    Ok(())
}

/// Runs `harness`.
pub fn run(args: Args) -> Result<ExitCode, String> {
    let matrix = harness::load()?;
    match args {
        Args::Show { name: None, json } => {
            if json {
                print_json(&matrix)?;
            } else {
                print!("{}", harness::text(&matrix));
            }
        }
        Args::Show {
            name: Some(name),
            json: true,
        } => print_json(&one_harness(&matrix, &name)?)?,
        Args::Show {
            name: Some(name),
            json: false,
        } => {
            let name = harness::canonical(&name).to_owned();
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
        Args::Allowlist(name) => {
            let name = harness::canonical(&name).to_owned();
            matrix.harness(&name)?;
            // In a project, its own checks and build join the list; the
            // matrix and the rest need none.
            let config = shuyi_crew::git::toplevel(std::path::Path::new("."))
                .ok()
                .and_then(|root| {
                    crate::config::load(std::path::Path::new(&root))
                        .ok()
                        .flatten()
                });
            let (checks, build) = config.as_ref().map_or((&[][..], None), |c| {
                (
                    c.commands.checks.as_slice(),
                    c.crew.as_ref().map(|crew| crew.build.as_str()),
                )
            });
            let rules = shuyi_crew::allowlist::proposed(checks, build);
            let omitted = shuyi_crew::allowlist::omitted(checks, build);
            print_json(&shuyi_crew::allowlist::proposal(&name, &rules, &omitted))?;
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
