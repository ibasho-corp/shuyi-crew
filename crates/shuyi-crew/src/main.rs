//! `shuyi-crew`, the program: runs many agent sessions on one repository's
//! tickets at once. It measures the machine for a run's cap (ticket 0003),
//! reads a project's `shuyi-crew.ron` and runs the commands it names
//! (ticket 0002), and keeps the live state every worktree of a clone
//! shares: the journal, the claims and the watcher (ticket 3703). `plan`
//! hands the planner the project's items and the live runs (ticket 0010).
//! `land` is the local merge queue (ticket 3704). `id` gives a project's
//! new ids, each reserved, and `land` refuses one that isn't (ticket 0034).
//! `status` rebuilds a chat's working memory in one answer, `charter`
//! prints the standing rules with a read id, and each state-changing call
//! quotes a fresh one or is refused (ticket 3705). `context` packs what
//! one item needs within a byte budget (ticket 3706). `pinned-by` says
//! which releases the projects that pin Shuyi Crew are green on (ticket
//! 0006). `announce` says which sessions to tell what an item starts on,
//! and prints the step a project's `work-ticket` follows (ticket 0066).
//! `fix` gives a check that fails on `main` one owner (ticket 0084).
//! `new`, `list`, `ready` and `check` keep a game's work items and
//! decisions, one file per entry (ticket 3709).

mod address;
mod adopt;
mod announce_cmd;
mod beside;
mod charter;
mod claim;
mod config;
mod context;
mod course;
mod detach;
mod effort;
mod endreport;
mod fix_cmd;
mod game_cmd;
mod gates_cmd;
mod github;
mod groups;
mod grown;
mod handoff;
mod harness_cmd;
mod hook;
mod hosted;
mod id;
mod joined;
mod kept;
mod land;
mod landed;
mod landing;
mod listen;
mod live;
mod mcp;
mod merged;
mod need_cmd;
mod next;
mod note;
mod now;
mod others;
mod output;
mod owed;
mod patch;
mod plan;
mod pr_size_cmd;
mod preview;
mod problem;
mod prose;
mod pull;
mod ready;
mod refusal;
mod rehydrate;
mod removal;
mod report;
mod rerun;
mod run;
mod scope;
mod share;
mod size_hook;
mod status;
mod stderr;
mod step;
mod stophook;
mod store;
mod studio;
mod tickets_cmd;
mod unwatched;
mod usage_cmd;
mod waiting;
mod watch;
mod work;

use shuyi_crew::cap_report;
use shuyi_crew::machine::ThisMachine;
use shuyi_crew::need::Need;
use shuyi_crew::{git, process, refs};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use config::{Commands, FILE};
use run::{ProjectCommand, check_id};

const HELP_TEMPLATE: &str = "\
shuyi-crew: run many agent sessions on one repository's tickets at once

It reaches a project only through the commands its shuyi-crew.ron names
(docs/shuyi-crew-ron.md), run in the current folder, the project's root,
and checks its ticket files where that names their rules (`tickets`), and
a pull request's size where it names its limits (`pr_size`).
Without a shuyi-crew.ron there, it says so and exits 0, doing nothing.

usage:
  shuyi-crew cap [--agents <n>] [--usage <file>]
                                  the run's cap: the building sessions this
                                  machine fits, at the need shuyi-crew.ron's
                                  `session` sets (its memory learned here
                                  when it sets none), slowed by the usage window
                                  `usage record` kept (or <file>), and at
                                  most <n> when you give a count, else the
                                  limit the course in force keeps
  shuyi-crew items                print the project's ready items, one a
                                  line, its id first, as its own command
                                  lists them: no live runs, no cap. To
                                  choose what to start, use `plan`
  shuyi-crew footprint <id>       print an item's footprint (JSON)
  shuyi-crew conflicts <id>...    print which items may run together (JSON)
  shuyi-crew plan [--agents <n>] [--usage <file>] [--json]
                                  what can run now: the items to run, the
                                  speculative ones, and each held item with
                                  why; up to the run's cap (as `cap`). The
                                  live runs and claims taken in: use it to
                                  choose what to start
  shuyi-crew checks               run the checks, each on this session's
                                  share as `run`; exit 1 when one fails
{RUN}  shuyi-crew pinned-by [--repo <owner/repo>]
                                  per project that pins Shuyi Crew, the
                                  newest release its commit status is
                                  `success` on, and how many releases behind
                                  the newest that is (docs/releasing.md).
                                  Needs no shuyi-crew.ron; exit 0 whatever
                                  it finds, 1 only when GitHub can't answer
{STATUS}{GAME}{CONTEXT}{CHARTER}{LIVE}{WORK}{LAND}{ID}{PROBLEM}{SCOPE}{REPORT}{TICKETS}{PR_SIZE}{GATES}{ANNOUNCE}{FIX}{PR}{PREVIEW}{USAGE}{HARNESS}{COURSE}{STEP}{GROUPS}{HOOK}{STUDIO}{MCP}{STOPHOOK}  shuyi-crew --verbose <subcommand> ...
                                  as <subcommand>, the project's commands'
                                  standard error shown as they write it.
                                  Without it, a command's standard error is
                                  kept in the store: one line per command
                                  says how many lines and where, and a
                                  failure's error carries its last 20
  shuyi-crew --help               print this help
  shuyi-crew --version            print the version

{GATE}
Exit: 0 done, 1 an error (the file, a command or its output), 2 bad usage,
3 refused: the call did nothing because the state says no (a claim, a
release, a journal start or finish, an --ack, a landing queued or held,
push-main), and the refusal's last line says what to do instead
(docs/live-state.md).
";

/// Every subcommand the dispatcher takes, by its leading words. A first
/// word not here is unknown, so a new subcommand is dispatched only once
/// it is listed, and the help-coverage test asks the help for each.
const SUBCOMMANDS: &[&str] = &[
    "cap",
    "items",
    "footprint",
    "conflicts",
    "plan",
    "checks",
    "gates",
    "run",
    "pinned-by",
    "status",
    "context",
    "charter",
    "journal",
    "journal start",
    "journal finish",
    "journal usage",
    "journal rework",
    "journal ask",
    "journal answered",
    "journal pause",
    "journal resume",
    "journal held",
    "journal sessions",
    "journal --compacted",
    "journal --handoff",
    "claim",
    "claim --staged",
    "claim --check",
    "release",
    "release --holder",
    "watch",
    "say",
    "reply",
    "wait-for",
    "woke",
    "choice",
    "agree",
    "post",
    "inbox",
    "watch --once",
    "watch --until-event",
    "watch --now",
    "land",
    "land --break",
    "floor push-main",
    "push-main",
    "id new",
    "id reserve",
    "id check",
    "harness",
    "harness launch",
    "problem",
    "scope",
    "scope amend",
    "scope accept",
    "scope decline",
    "pr",
    "pr --add",
    "pr --drop",
    "next",
    "preview",
    "preview --restore",
    "preview --decline",
    "preview --mod",
    "report",
    "tickets lint",
    "pr-size",
    "announce",
    "announce --step",
    "fix claim",
    "fix who",
    "fix release",
    "fix wait",
    "usage record",
    "course",
    "course --end",
    "course --report",
    "course --add",
    "mode",
    "retry",
    "clear-failed",
    "sign-off",
    "step",
    "groups",
    "hook",
    "studio install",
    "mcp",
    "stop-hook",
    "new work",
    "new decision",
    "list",
    "ready",
    "check",
    "touches",
    "overlaps",
    "init game",
    "init studio",
];

/// Whether `words` start with a subcommand [`SUBCOMMANDS`] lists, the
/// help or the version, or are none.
fn listed(words: &[&str]) -> bool {
    words.first().is_none_or(|first| {
        matches!(*first, "--help" | "-h" | "help" | "--version" | "-V")
            || SUBCOMMANDS
                .iter()
                .any(|s| s.split(' ').next() == Some(*first))
    })
}

/// The help, its live-state lines in.
fn help() -> String {
    HELP_TEMPLATE
        .replace("{RUN}", share::HELP)
        .replace("{STATUS}", status::HELP)
        .replace("{GAME}", game_cmd::HELP)
        .replace("{CONTEXT}", context::HELP)
        .replace("{CHARTER}", charter::HELP)
        .replace("{GATE}", charter::GATE_HELP)
        .replace("{LIVE}", live::HELP)
        .replace("{WORK}", work::HELP)
        .replace("{LAND}", land::HELP)
        .replace("{ID}", id::HELP)
        .replace("{HARNESS}", harness_cmd::HELP)
        .replace("{PROBLEM}", problem::HELP)
        .replace("{SCOPE}", scope::HELP)
        .replace("{REPORT}", report::HELP)
        .replace("{TICKETS}", tickets_cmd::HELP)
        .replace("{PR_SIZE}", pr_size_cmd::HELP)
        .replace("{GATES}", gates_cmd::HELP)
        .replace("{ANNOUNCE}", announce_cmd::HELP)
        .replace("{FIX}", fix_cmd::HELP)
        .replace("{PR}", &[ready::HELP, next::HELP].concat())
        .replace("{PREVIEW}", preview::HELP)
        .replace("{USAGE}", usage_cmd::HELP)
        .replace("{COURSE}", course::HELP)
        .replace("{STEP}", step::HELP)
        .replace("{GROUPS}", groups::HELP)
        .replace("{HOOK}", hook::HELP)
        .replace("{STUDIO}", studio::HELP)
        .replace("{MCP}", mcp::HELP)
        .replace("{STOPHOOK}", stophook::HELP)
}

/// A subcommand, its arguments checked.
enum Subcommand {
    Items,
    Footprint(String),
    Conflicts(Vec<String>),
    Checks,
    Plan(plan::Args),
    Status(status::Args),
    Context(context::Args),
    Charter(Option<String>),
    Live(live::Live),
    Land(land::Args),
    Id(id::Args),
    Problem(problem::Args),
    Scope(scope::Args),
    Report(report::Args),
    /// `tickets lint`, and what it checks.
    Tickets(tickets_cmd::Options),
    PrSize(pr_size_cmd::Options),
    Gates(gates_cmd::Options),
    Announce(announce_cmd::Args),
    Fix(fix_cmd::Args),
    Pr(ready::Args),
    /// `next <item>`, and whether it goes on (`--go-on`).
    Next(String, bool),
    Preview(preview::Args),
    Usage(usage_cmd::Args),
    Course(course::Args),
    Step(step::Parsed),
    Groups(groups::Args),
    Game(game_cmd::Args),
    Work(work::Work),
}

/// Whether `words` are a call that quotes a read id: a blocking problem and a
/// resolve are too, as they change the plan (ticket 3708).
fn is_gated(words: &[&str]) -> bool {
    charter::gated(words)
        || course::gated(words)
        || groups::gated(words)
        || scope::gated(words)
        || (words.first() == Some(&"problem")
            && (words.contains(&"--blocking") || words.contains(&"--resolve")))
}

fn main() -> ExitCode {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // A detached call's supervisor (ticket 0142): started by `land
    // --detach` from this very program, so it is never handed off.
    if args.len() == 1 && args[0] == detach::SUPERVISE {
        return if output::deletes() {
            // The deletion of finished work's build folders (ticket 0274).
            output::delete()
        } else if preview::serves() {
            // A preview's command, started the same way (ticket 0166).
            preview::serve()
        } else if beside::runs() && !detach::supervises() {
            // The watcher beside a course of chats (ticket 0258).
            beside::run()
        } else {
            detach::supervise()
        };
    }
    // A project that names its own build runs it (ticket 0115).
    if let Some(code) = handoff::run(&args) {
        return code;
    }
    // The landing a detached call's supervisor runs (ticket 0176): the
    // `detached-start` whose token stands for the read id's charged use.
    let mut accepted = None;
    if args.first().is_some_and(|a| a == detach::ACCEPTED) {
        if args.get(2).is_none_or(|a| a != detach::LAND) {
            return usage(&format!("`{}` is started by `land --detach`", args[0]));
        }
        accepted = args.drain(..2).nth(1);
    }
    // `--verbose` comes first, before the subcommand, so no free text a
    // subcommand takes is ever read as it (ticket 0026).
    if args.first().is_some_and(|a| a == "--verbose") {
        args.remove(0);
        stderr::set_verbose(true);
    }
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    // A state-changing call quotes a read id (ticket 3705): its flags are
    // taken out here, and checked once the project is read.
    let (words, gate) = if is_gated(&words) {
        match charter::take(&words) {
            Ok((rest, gate)) => (rest, Some(gate)),
            Err(e) => return usage(&e),
        }
    } else {
        (words, None)
    };
    let subcommand = match subcommand(&words, &args) {
        Ok(subcommand) => subcommand,
        Err(code) => return code,
    };

    let root = Path::new(".");
    let config = match config::load(root) {
        Ok(Some(config)) => config,
        Ok(None) => {
            eprintln!("shuyi-crew: no `{FILE}` here: nothing to do");
            return ExitCode::SUCCESS;
        }
        Err(e) => return error(&e),
    };
    shuyi_crew::deadline::set(config.deadlines.get());
    share::set(root, &config);
    // A credential in free text is refused before anything is written,
    // the read id's use included (ticket 0028). The work report is
    // checked as `report` reads it, before it writes anything.
    if let Err(e) = no_credential(&subcommand) {
        return error(&e);
    }
    if let Some(gate) = &gate
        && let Err(code) = pass_gate(root, &config, &subcommand, gate, accepted.as_deref())
    {
        return code;
    }
    let result = match subcommand {
        // The gate has passed: the landing starts detached, with the same
        // words (its read id among them) less `--detach`, and this call
        // returns (ticket 0142).
        Subcommand::Land(land::Args::Land {
            item, detach: true, ..
        }) => start_detached(root, &item, &args, gate.as_ref()),
        Subcommand::Live(live) => live::run(root, &config, live),
        Subcommand::Work(work) => {
            let (as_run, json) = gate
                .as_ref()
                .map_or((None, false), |g| (g.worker.clone(), g.json));
            work::run(root, &config, work.with_gate(as_run, json))
        }
        Subcommand::Checks => {
            pull::check_merge(root, &config).and_then(|()| checks(root, &config.commands.checks))
        }
        Subcommand::Plan(args) => plan::run(root, &config, &args),
        Subcommand::Status(args) => status::run(root, &config, &args),
        Subcommand::Context(args) => context::run(root, &config, &args),
        Subcommand::Charter(worker) => charter::charter(root, &config, worker.as_deref()),
        Subcommand::Land(args) => land::run(root, &config, args),
        Subcommand::Id(args) => id::run(root, &config, args),
        Subcommand::Problem(args) => problem::run(root, args),
        Subcommand::Scope(args) => scope::run(root, &config, &args),
        Subcommand::Report(args) => report::run(root, &config, &args),
        Subcommand::Tickets(options) => tickets_cmd::run(root, &config, &options),
        Subcommand::PrSize(options) => Ok(pr_size_cmd::run(root, &config, &options)),
        Subcommand::Gates(options) => gates_cmd::run(root, &config, &options),
        Subcommand::Announce(args) => announce_cmd::run(root, &config, &args),
        Subcommand::Fix(args) => fix_cmd::run(root, &config, &args),
        Subcommand::Pr(args) => ready::run(root, &config, &args),
        Subcommand::Next(item, go_on) => next::run(root, &item, go_on),
        Subcommand::Preview(args) => preview::run(root, &config, &args),
        Subcommand::Usage(args) => usage_cmd::run(root, &args),
        Subcommand::Course(args) => course::run(root, &config, args),
        Subcommand::Step(args) => step::run(root, &config, &args),
        Subcommand::Groups(args) => groups::run(root, &args),
        Subcommand::Game(args) => game_cmd::run(root, &config, &args),
        subcommand => run(root, &config.commands, &subcommand),
    };
    // Before the error, so a refusal's recovery stays the last line.
    stderr::print_summary();
    match result {
        Ok(code) => code,
        Err(e) => error(&e),
    }
}

/// Starts the landing of `item` detached: `args`, its words, less
/// `--detach`, with the read id its `gate` passed.
fn start_detached(
    root: &Path,
    item: &str,
    args: &[String],
    gate: Option<&charter::Gate>,
) -> Result<ExitCode, String> {
    let words: Vec<String> = args.iter().filter(|a| *a != "--detach").cloned().collect();
    detach::start(root, item, &words, gate.and_then(|g| g.ack.as_deref()))
}

/// The gate of a state-changing call: charges its read id, or, for the
/// landing of an accepted detached call (`accepted`, its `detached-start`),
/// takes that call's token in place of a second charge (ticket 0176).
fn pass_gate(
    root: &Path,
    config: &config::Config,
    subcommand: &Subcommand,
    gate: &charter::Gate,
    accepted: Option<&str>,
) -> Result<(), ExitCode> {
    if let Some(start) = accepted
        && let Subcommand::Land(land::Args::Land { item, .. }) = subcommand
    {
        return detach::accept(root, start, item, gate.ack.as_deref()).map_err(|e| error(&e));
    }
    let call = match subcommand {
        Subcommand::Land(land::Args::Land { item, .. }) => format!("land {item}"),
        Subcommand::Problem(args) => format!("problem {}", args.item()),
        Subcommand::Scope(args) => format!("scope amend {}", args.item()),
        Subcommand::Course(args) => args.call(),
        Subcommand::Groups(_) => "groups".to_owned(),
        Subcommand::Work(_) => "agree".to_owned(),
        _ => "claim".to_owned(),
    };
    charter::check(root, config, gate, &call)
}

/// `words` (`args`, its flags of a state-changing call taken out) as a
/// subcommand, or the exit code of one answered at once: the help, the
/// version, `cap`, or bad usage.
fn subcommand(words: &[&str], args: &[String]) -> Result<Subcommand, ExitCode> {
    let unknown = || usage(&format!("unknown arguments `{}`", args.join(" ")));
    if !listed(words) {
        return Err(unknown());
    }
    let subcommand = match words {
        [] | ["--help" | "-h" | "help"] => {
            print!("{}", help());
            return Err(ExitCode::SUCCESS);
        }
        ["--version" | "-V"] => {
            println!("shuyi-crew {}", env!("CARGO_PKG_VERSION"));
            return Err(ExitCode::SUCCESS);
        }
        ["cap", flags @ ..] => {
            return Err(match cap_flags(flags) {
                Ok((agents, file)) => cap(agents, file.as_deref()),
                Err(e) => usage(&e),
            });
        }
        ["pinned-by", flags @ ..] => return Err(pinned_by(flags)),
        ["init", rest @ ..] => return Err(init(rest)),
        // Any command on the session's share: it needs no project (ticket 0229).
        ["run", rest @ ..] => return Err(share::main(rest)),
        // The old name of the conductor's `Stop` hook (ticket 3732), kept until
        // the mod's hooks file names `hook` (ticket 0044).
        ["stop-hook"] => return Err(hook::legacy_stop()),
        ["hook", rest @ ..] => return Err(hook::main(rest)),
        // Shuyi Studio's MCP server for Codex (ticket 0048): it finds the
        // project itself, and without one offers nothing.
        ["mcp"] => return Err(mcp::main()),
        _ if let Some(parsed) = studio::parse(words) => {
            return Err(match parsed {
                Ok(only) => studio::run(only.as_deref()),
                Err(e) => usage(&e),
            });
        }
        // The step is the binary's text: it needs no project (ticket 0066).
        ["announce", "--step"] => {
            print!("{}", shuyi_crew::announce::STEP);
            return Err(ExitCode::SUCCESS);
        }
        _ if let Some(parsed) = harness_cmd::parse(words) => {
            return Err(match parsed {
                Ok(args) => match harness_cmd::run(args) {
                    Ok(code) => code,
                    Err(e) => error(&e),
                },
                Err(e) => usage(&e),
            });
        }
        ["items"] => Subcommand::Items,
        ["footprint", id] => Subcommand::Footprint((*id).to_owned()),
        ["conflicts", ids @ ..] if !ids.is_empty() => {
            Subcommand::Conflicts(ids.iter().map(|id| (*id).to_owned()).collect())
        }
        ["checks"] => Subcommand::Checks,
        ["plan", flags @ ..] => match plan::parse(flags) {
            Ok(args) => Subcommand::Plan(args),
            Err(e) => return Err(usage(&e)),
        },
        ["status", flags @ ..] => match status::parse(flags) {
            Ok(args) => Subcommand::Status(args),
            Err(e) => return Err(usage(&e)),
        },
        ["context", rest @ ..] => match context::parse(rest) {
            Ok(args) => Subcommand::Context(args),
            Err(e) => return Err(usage(&e)),
        },
        ["charter"] => Subcommand::Charter(None),
        ["charter", "--as", worker] => Subcommand::Charter(Some((*worker).to_owned())),
        ["charter", ..] => return Err(usage("`charter` takes nothing, or `--as <worker>`")),
        _ if let Some(parsed) = module(words) => match parsed {
            Ok(subcommand) => subcommand,
            Err(e) => return Err(usage(&e)),
        },
        _ => return Err(unknown()),
    };
    let ids: &[String] = match &subcommand {
        Subcommand::Footprint(id) => std::slice::from_ref(id),
        Subcommand::Conflicts(ids) => ids,
        _ => &[],
    };
    for id in ids {
        if let Err(e) = check_id(id) {
            return Err(usage(&e));
        }
    }
    Ok(subcommand)
}

/// `init <rest>`: `init game` writes the `shuyi-crew.ron` every other
/// subcommand reads, so it needs none (ticket 0111); `init studio` the
/// project's Claude Code settings that offer Shuyi Studio (ticket 0116).
fn init(rest: &[&str]) -> ExitCode {
    match rest {
        ["game"] => game_cmd::init(Path::new(".")).unwrap_or_else(|e| error(&e)),
        ["studio"] => game_cmd::init_studio(Path::new(".")).unwrap_or_else(|e| error(&e)),
        _ => usage("`init` takes `game` or `studio`"),
    }
}

/// Refuses a credential in `subcommand`'s free text (ticket 0028).
fn no_credential(subcommand: &Subcommand) -> Result<(), String> {
    match subcommand {
        Subcommand::Problem(args) => args.no_credential(),
        Subcommand::Scope(args) => args.no_credential(),
        Subcommand::Live(live) => live.no_credential(),
        Subcommand::Course(args) => args.no_credential(),
        Subcommand::Announce(args) => args.no_credential(),
        Subcommand::Fix(args) => args.no_credential(),
        Subcommand::Preview(args) => args.no_credential(),
        Subcommand::Groups(args) => args.no_credential(),
        Subcommand::Game(args) => args.no_credential(),
        Subcommand::Work(work) => work.no_credential(),
        _ => Ok(()),
    }
}

/// `words` as a subcommand a module parses: `None` when none takes them.
fn module(words: &[&str]) -> Option<Result<Subcommand, String>> {
    if let Some(parsed) = land::parse(words) {
        return Some(parsed.map(Subcommand::Land));
    }
    if let Some(parsed) = report::parse(words) {
        return Some(parsed.map(Subcommand::Report));
    }
    if let Some(parsed) = tickets_cmd::parse(words) {
        return Some(parsed.map(Subcommand::Tickets));
    }
    if let Some(parsed) = pr_size_cmd::parse(words) {
        return Some(parsed.map(Subcommand::PrSize));
    }
    if let Some(parsed) = gates_cmd::parse(words) {
        return Some(parsed.map(Subcommand::Gates));
    }
    if let Some(parsed) = announce_cmd::parse(words) {
        return Some(parsed.map(Subcommand::Announce));
    }
    if let Some(parsed) = fix_cmd::parse(words) {
        return Some(parsed.map(Subcommand::Fix));
    }
    if let Some(parsed) = ready::parse(words) {
        return Some(parsed.map(Subcommand::Pr));
    }
    if let Some(parsed) = next::parse(words) {
        return Some(parsed.map(|(item, go_on)| Subcommand::Next(item, go_on)));
    }
    if let Some(parsed) = preview::parse(words) {
        return Some(parsed.map(Subcommand::Preview));
    }
    if let Some(parsed) = problem::parse(words) {
        return Some(parsed.map(Subcommand::Problem));
    }
    if let Some(parsed) = scope::parse(words) {
        return Some(parsed.map(Subcommand::Scope));
    }
    if let Some(parsed) = usage_cmd::parse(words) {
        return Some(parsed.map(Subcommand::Usage));
    }
    if let Some(parsed) = course::parse(words) {
        return Some(parsed.map(Subcommand::Course));
    }
    if let Some(parsed) = step::parse(words) {
        return Some(parsed.map(Subcommand::Step));
    }
    if let Some(parsed) = groups::parse(words) {
        return Some(parsed.map(Subcommand::Groups));
    }
    if let Some(parsed) = id::parse(words) {
        return Some(parsed.map(Subcommand::Id));
    }
    if let Some(parsed) = game_cmd::parse(words) {
        return Some(parsed.map(Subcommand::Game));
    }
    if let Some(parsed) = work::parse(words) {
        return Some(parsed.map(Subcommand::Work));
    }
    live::parse(words).map(|parsed| parsed.map(Subcommand::Live))
}

/// Runs `subcommand` with `commands` in `root`.
fn run(root: &Path, commands: &Commands, subcommand: &Subcommand) -> Result<ExitCode, String> {
    match subcommand {
        Subcommand::Items => {
            let command = ProjectCommand::new("commands.items", &commands.items, &[]);
            for item in command.items(root, commands.items_none.as_deref())? {
                if item.rest.is_empty() {
                    println!("{}", item.id);
                } else {
                    println!("{}  {}", item.id, item.rest);
                }
            }
        }
        Subcommand::Footprint(id) => {
            let command =
                ProjectCommand::new("commands.footprint", &commands.footprint, &[("{id}", id)]);
            print_json(&command.json(root)?)?;
        }
        Subcommand::Conflicts(ids) => {
            let ids = ids.join(" ");
            let command = ProjectCommand::new(
                "commands.conflicts",
                &commands.conflicts,
                &[("{ids}", &ids)],
            );
            print_json(&command.json(root)?)?;
        }
        Subcommand::Checks
        | Subcommand::Plan(_)
        | Subcommand::Status(_)
        | Subcommand::Context(_)
        | Subcommand::Charter(_)
        | Subcommand::Live(_)
        | Subcommand::Land(_)
        | Subcommand::Id(_)
        | Subcommand::Problem(_)
        | Subcommand::Scope(_)
        | Subcommand::Report(_)
        | Subcommand::Tickets(_)
        | Subcommand::PrSize(_)
        | Subcommand::Gates(_)
        | Subcommand::Announce(_)
        | Subcommand::Fix(_)
        | Subcommand::Preview(_)
        | Subcommand::Pr(_)
        | Subcommand::Next(..)
        | Subcommand::Usage(_)
        | Subcommand::Course(_)
        | Subcommand::Step(_)
        | Subcommand::Groups(_)
        | Subcommand::Game(_)
        | Subcommand::Work(_) => {
            unreachable!("run by their modules")
        }
    }
    Ok(ExitCode::SUCCESS)
}

/// Runs every check, then says which passed: exit 1 when one failed. Each
/// runs on this session's share of the machine ([`share`]).
fn checks(root: &Path, checks: &[String]) -> Result<ExitCode, String> {
    let mut results = Vec::new();
    let watched = match (store_here(), git::current_branch(root)) {
        (Ok(Some(store)), Ok(Some(branch))) if !checks.is_empty() => {
            need_cmd::Watched::start(root, &store, &branch, None)
        }
        _ => None,
    };
    for (i, check) in checks.iter().enumerate() {
        let command = ProjectCommand::new(&format!("commands.checks[{i}]"), check, &[]);
        let result = command.status(root)?;
        results.push((command, result));
    }
    let mut passed = true;
    for (command, result) in &results {
        match result {
            Ok(()) => println!("pass  {}", command.line),
            Err(why) => {
                passed = false;
                // The exit on the line, its stderr's last lines after it.
                let (exit, tail) = why.split_once('\n').unwrap_or((why, ""));
                println!("fail  {}  ({exit})", command.line);
                if !tail.is_empty() {
                    println!("{tail}");
                }
            }
        }
    }
    Ok(if passed {
        if let Some(watched) = watched {
            watched.passed();
        }
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

fn print_json(value: &serde_json::Value) -> Result<(), String> {
    let text = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    println!("{text}");
    Ok(())
}

fn usage(why: &str) -> ExitCode {
    // The whole help is over 40 KB: an agent that got one flag wrong read it
    // all (ticket 0097).
    eprintln!("shuyi-crew: {why} (`shuyi-crew --help` lists every call)");
    ExitCode::from(2)
}

/// Prints `why` and exits: a refusal with its own code, anything else 1.
fn error(why: &str) -> ExitCode {
    eprintln!("shuyi-crew: {why}");
    refusal::exit_of(why)
}

/// `cap`'s flags: the user's count and a usage file.
fn cap_flags(mut flags: &[&str]) -> Result<(Option<u32>, Option<PathBuf>), String> {
    let (mut agents, mut file) = (None, None);
    loop {
        flags = match flags {
            [] => return Ok((agents, file)),
            ["--agents", n, rest @ ..] => {
                agents =
                    Some(n.parse::<u32>().ok().filter(|&n| n > 0).ok_or_else(|| {
                        format!("`--agents` takes a whole number from 1, not `{n}`")
                    })?);
                rest
            }
            ["--usage", f, rest @ ..] => {
                file = Some(PathBuf::from(f));
                rest
            }
            [other, ..] => return Err(format!("`cap` doesn't take `{other}`")),
        };
    }
}

/// Prints which releases each project that pins Shuyi Crew is green on;
/// `flags` may name another repository with `--repo <owner/repo>`.
fn pinned_by(flags: &[&str]) -> ExitCode {
    let repo = match flags {
        [] => shuyi_crew::pinned::REPO,
        ["--repo", repo] if shuyi_crew::pinned::is_repo(repo) => repo,
        _ => return usage("`pinned-by` takes nothing, or `--repo <owner/repo>`"),
    };
    let gh = shuyi_crew::pinned::Gh {
        repo: repo.to_owned(),
    };
    match shuyi_crew::pinned::report(&gh) {
        Ok(report) => {
            print!("{report}");
            ExitCode::SUCCESS
        }
        Err(e) => error(&e),
    }
}

/// The store here, if there is one: a folder outside a clone, or a clone
/// with no store, has none, and none is made for the look.
fn store_here() -> Result<Option<store::Store>, String> {
    match git::common_dir(Path::new(".")) {
        Ok(common) if common.join(store::DIR).is_dir() => {
            store::Store::at(common.join(store::DIR)).map(Some)
        }
        _ => Ok(None),
    }
}

/// The cap here at `need`, as `plan` measures it: under the count `agents`,
/// else the one the course in force keeps, with what the running workers
/// hold; with no store, neither.
fn cap_here(
    need: Need,
    agents: Option<u32>,
    file: Option<&Path>,
) -> Result<shuyi_crew::cap::Cap, String> {
    let root = Path::new(".");
    let (limit, at_work) = match store_here()? {
        None => (agents, plan::AtWork::default()),
        Some(store) => {
            let events = store.events()?;
            let awaiting = plan::kept_awaiting(&store, &events);
            (
                course::limit(&events, agents),
                plan::AtWork::of(root, &events, &awaiting).walked(
                    &ThisMachine,
                    root,
                    need.session,
                    &store,
                ),
            )
        }
    };
    plan::measure_cap(&ThisMachine, root, need, limit, file, &at_work)
}

/// Prints the run's cap. The worktrees are measured where the program
/// runs, at the need the `shuyi-crew.ron` there sets, or the default, its
/// memory as learned here where the file sets none (ticket 0189); the
/// usage window is `file`'s, or the one `usage record` kept, and the count
/// `agents`, or the one the course in force keeps (ticket 0193).
fn cap(agents: Option<u32>, file: Option<&Path>) -> ExitCode {
    let config = match config::load(Path::new(".")) {
        Ok(config) => config,
        Err(e) => return error(&e),
    };
    let whose = match &config {
        Some(config) if config.session_need().is_some() => format!("{FILE}'s `session`"),
        Some(_) => format!("the default; {FILE} sets none"),
        None => format!("the default; no {FILE} here"),
    };
    let need = need_cmd::here(Path::new("."), config.as_ref());
    let cap = match cap_here(need, agents, file) {
        Ok(cap) => cap,
        Err(e) => return error(&e),
    };
    let session = need.session;
    let commit = session
        .commit_mib
        .map_or(String::new(), |mib| format!(", {mib} MiB committed"));
    println!(
        "session:  {} cores, {} MiB disk{commit} ({whose})",
        session.cores, session.disk_mib
    );
    println!("memory:   {}", need.memory.words());
    print!("{}", cap_report(&cap));
    if cap.cap == 0 {
        ExitCode::FAILURE
    } else {
        ExitCode::SUCCESS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_usage_line_of_the_help_is_indented() {
        let help = help();
        let Some((_, rest)) = help.split_once("usage:\n") else {
            panic!("no usage line in the help");
        };
        let Some((usage, _)) = rest.split_once("\n\n") else {
            panic!("no end to the help's usage block");
        };
        for line in usage.lines() {
            assert!(line.starts_with("  "), "{line:?}");
            if line.trim_start().starts_with("shuyi-crew ") {
                assert!(line.starts_with("  shuyi-crew "), "{line:?}");
            }
        }
        for block in [
            share::HELP,
            status::HELP,
            game_cmd::HELP,
            context::HELP,
            charter::HELP,
            live::HELP,
            land::HELP,
            id::HELP,
            problem::HELP,
            report::HELP,
            gates_cmd::HELP,
            announce_cmd::HELP,
            fix_cmd::HELP,
            usage_cmd::HELP,
            harness_cmd::HELP,
            course::HELP,
            groups::HELP,
            hook::HELP,
            studio::HELP,
            stophook::HELP,
        ] {
            let first = block.lines().next().unwrap_or_default();
            assert!(first.starts_with("  shuyi-crew "), "{first:?}");
            assert!(usage.contains(block.trim_end()), "{first:?}");
        }
    }

    /// Every writer of free text, a `<text>` or `<reason>` flag or the
    /// work report, says in its help never to include a secret value or a
    /// file's contents (ticket 0028); one added later is held to it too.
    #[test]
    fn every_free_text_writer_says_never_a_secret() {
        let help = help();
        let mut entries: Vec<String> = Vec::new();
        for line in help.lines() {
            if line.starts_with("  shuyi-crew ") {
                entries.push(String::new());
            }
            if let Some(entry) = entries.last_mut() {
                entry.push(' ');
                entry.push_str(line.trim());
            }
        }
        let writers: Vec<&String> = entries
            .iter()
            .filter(|e| {
                e.contains("<text>")
                    || e.contains("<reason>")
                    || e.contains("report <item> [--file")
            })
            .collect();
        // problem, its resolve, journal finish, release --force, report,
        // fix claim; say, reply, choice, agree and post (ticket 3730);
        // scope amend and decline (ticket 0158); journal pause (0130);
        // journal owe and its --dropped (0136); preview --decline (0166);
        // wait-for and a `waits` reply (ticket 3752).
        assert_eq!(writers.len(), 19, "{writers:#?}");
        for entry in writers {
            assert!(
                entry.contains(shuyi_crew::secret::HELP_LINE),
                "{entry}: say `{}`",
                shuyi_crew::secret::HELP_LINE
            );
        }
    }

    /// The help's usage block.
    fn usage_block() -> String {
        let help = help();
        let rest = help.split_once("usage:\n").map_or("", |(_, r)| r);
        rest.split_once("\n\n").map_or(rest, |(u, _)| u).to_owned()
    }

    #[test]
    fn the_help_lists_every_subcommand_the_dispatcher_takes() {
        let usage = usage_block();
        for form in SUBCOMMANDS {
            assert!(
                usage.contains(&format!("  shuyi-crew {form}")),
                "the help doesn't list `{form}`"
            );
        }
        // And lists none the dispatcher doesn't take.
        for line in usage.lines() {
            if let Some(rest) = line.trim_start().strip_prefix("shuyi-crew ") {
                let first = rest.split(' ').next().unwrap_or_default();
                assert!(
                    first.starts_with('-')
                        || SUBCOMMANDS
                            .iter()
                            .any(|s| s.split(' ').next() == Some(first)),
                    "{line:?}"
                );
            }
        }
        // A first word not listed is unknown: bad usage, whatever a
        // module's parser would take.
        let words = ["frobnicate"];
        let args = ["frobnicate".to_owned()];
        assert!(matches!(subcommand(&words, &args), Err(c) if c == ExitCode::from(2)));
    }

    #[test]
    fn the_dispatcher_takes_each_listed_form() {
        // Each listed form, with its arguments, is taken (cap and harness
        // answer at once: they are left to their own tests).
        for words in [
            &["items"][..],
            &["footprint", "0001"],
            &["conflicts", "0001", "0002"],
            &["plan", "--json"],
            &["checks"],
            &["status"],
            &["context", "0001"],
            &["charter"],
            &["journal"],
            &["journal", "start", "0001"],
            &["journal", "finish", "0001", "landed"],
            &[
                "journal",
                "usage",
                "0001",
                "--harness",
                "h",
                "--role",
                "worker",
                "--effort",
                "low",
                "--file",
                "u.json",
            ],
            &["journal", "rework", "0001", "--caused-by", "0002"],
            &["journal", "held"],
            &["journal", "held", "no-review", "--from", "#7"],
            &["journal", "--compacted"],
            &["journal", "--handoff"],
            &["claim", "a.rs"],
            &["claim", "--staged"],
            &["claim", "--staged", "--json"],
            &["claim", "--check", "a.rs", "--json"],
            &["release"],
            &["release", "--holder", "b"],
            &["watch"],
            &["watch", "--once"],
            &["watch", "--until-event", "--after", "E1"],
            &["watch", "--now", "--prose"],
            &["pr", "0001", "--wait"],
            &["pr", "#7"],
            &["pr", "--add", "https://github.com/o/r/pull/7"],
            &["pr", "--drop", "7"],
            &["preview", "0001"],
            &["preview", "--decline", "0001", "--why", "w"],
            &["land", "0001"],
            &["land", "--break"],
            &["floor", "push-main", "yes"],
            &["push-main"],
            &["id", "new", "ticket"],
            &["id", "reserve", "ticket", "0001"],
            &["id", "check"],
            &["problem", "0001", "--kind", "env", "--what", "w"],
            &["report", "0001", "--file", "r.json"],
            &["announce", "0001", "--me", "local_a", "--sessions", "-"],
            &["fix", "claim", "a::b", "--seen", "abc", "--why", "w"],
            &["fix", "who"],
            &["fix", "release", "a::b", "--gave-up"],
            &["fix", "wait", "a::b"],
            &["usage", "record", "--harness", "claude-code"],
            &["course", "3D", "--fill"],
            &["course", "--end"],
            &["course", "--report"],
            &[
                "course", "--add", "0001", "--branch", "0001=b", "--pr", "0001=7",
            ],
            &["course", "--branch", "0001=b"],
            &["mode", "hands-off"],
            &["retry", "0001"],
            &["clear-failed", "0001"],
            &["sign-off", "0001"],
            &["groups", "--group", "lighting=0001"],
            &["groups", "--line", "lighting=after your answer"],
            &["new", "work", "Jump"],
            &["new", "decision", "r", "--by", "Nick", "--words", "w"],
            &["list"],
            &["ready"],
            &["check"],
            &["touches", "W-0001"],
            &["overlaps", "W-0001", "W-0002"],
        ] {
            let args: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
            assert!(subcommand(words, &args).is_ok(), "{words:?}");
        }
    }

    #[test]
    fn the_help_lists_every_outcome_finish_takes_and_says_an_unlisted_one_is_refused() {
        let usage: String = usage_block()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let words = store::Outcome::words();
        for word in &words {
            assert!(
                usage.contains(&format!("{word},")) || usage.contains(&format!("{word} ")),
                "the help doesn't list the outcome `{word}`"
            );
        }
        // The set is closed: the parser refuses an unlisted word, so the
        // help may not say it takes any.
        assert!(store::Outcome::parse("no-such-outcome").is_err());
        assert!(!usage.contains("any id"), "{usage}");
        assert!(usage.contains("any other word is bad usage"), "{usage}");
    }

    #[test]
    fn the_help_says_when_to_use_each_subcommand_rather_than_its_sibling() {
        let usage: String = usage_block()
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        for said in [
            "To choose what to start, use `plan`",
            "use it to choose what to start",
            "the pre-commit hook's, run before every commit, never an agent's to call",
            "before you write them",
            "once this clone sees that run is gone",
            "the user's, for a run they say is abandoned",
            "one pass, then exit 0",
            "the conductor's background loop",
        ] {
            assert!(usage.contains(said), "{said}");
        }
        let help = help();
        assert!(
            help.contains(&format!("{} refused", refusal::CODE)),
            "{help}"
        );
    }
}
