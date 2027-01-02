//! `cargo xtask <task>`: Shuyi Crew's own repository checks.

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use shuyi_crew::tickets::lint::Gh;
use shuyi_crew::tickets::pull_request::Named;
use xtask::ids::{self, Origin as _, Outcome};
use xtask::ticket_lint::{self, Pr};

const HELP: &str = "\
cargo xtask: Shuyi Crew's own repository checks

usage:
  cargo xtask next-id ticket [--count <n>] [--dry-run]
      print the next ticket id that neither origin/main, this checkout, an
      open PR (`gh pr list`) nor a reservation has taken, and reserve it
      for this branch's PR as refs/shuyi-crew/ids/ticket/NNNN on origin;
      --count takes 1 to 9 ids, --dry-run reserves nothing. Run it from
      the branch that will open the PR.
  cargo xtask next-id reserve ticket <NNNN> [--for <owner>/<repo>:<branch>]
      reserve an id chosen by hand for this branch, or for the PR head
      named (a fork's PR: a maintainer runs it from a clone whose origin
      is this repository), or fail naming who holds it
  cargo xtask ticket-lint [<tickets dir>] [--base <rev>] [--pr-title <title>]
                          [--pr-branch <branch>] [--pr-head-repo <owner>/<repo>]
      lint tickets/open/ and tickets/done/ (default: this repository's
      tickets/); engine# blockers are checked on GitHub with `gh`. Each
      ticket a PR adds whose id is new to the base needs that id reserved
      for the PR's head: with --base (CI) an error, else a warning. A
      ticket it adds that its finished tickets alone unblock needs a
      **Ready on landing:** line, and each finished ticket's Follow-ups
      items start with a written ticket's id, or say none. With --base it
      also holds the PR to its title and branch (`pull_requests` of
      shuyi-crew.ron, 0272): `[NNNN] …` finishes that ticket. In the
      repository it also checks CHANGELOG.md: a section `## X.Y.Z` whose tag
      vX.Y.Z exists reads as it did at that tag, and `## Unreleased` comes
      first while the newest section is tagged, and is empty: each entry is
      its ticket's own changelog/<NNNN>.md, whose form it checks (0206)
  cargo xtask changelog collect <version>
      a release's step (docs/releasing.md): write the section
      `## <version>` of CHANGELOG.md, under an empty `## Unreleased`, from
      every changelog/<NNNN>.md, by heading and then id, and remove those
      files. Exit 1, changing nothing, when the section exists or a file
      can't be read
  cargo xtask answer-schema <schemas dir> <answer.json>...
      check each JSON answer against the schema its `schema` field names
      (`<prefix>/<command>/v<N>` is <schemas dir>/<command>.v<N>.schema.json):
      the nightly run's check of the engine's answers; exit 1 when one fails
  cargo xtask tickets ready [--dir <tickets dir>]
      the ready tickets, one a line, its id first (tickets/README.md,
      Blockers), or `No ticket is ready.`: this repository's `items`.
      A ticket another session has taken (see `ticket taken`) is left out
  cargo xtask tickets graph [--dir <tickets dir>]
      every open ticket, ready or not, as graph v1 JSON: what it waits
      for, what it needs of Nick, whether it is parked or taken: this
      repository's `graph`
  cargo xtask tickets footprint <NNNN> [--dir <tickets dir>]
      the ticket's `**Touches:**` paths and the exclusive resources they
      write, as footprint v1 JSON: this repository's `footprint`
  cargo xtask tickets item <NNNN> [--dir <tickets dir>]
      the ticket's text and acceptance boxes, as item v1 JSON: this
      repository's `context.item`
  cargo xtask tickets amend <NNNN> <E<n>> [--dir <tickets dir>]
      write the user's words on standard input into the ticket's Scope,
      under an `**Amended (E<n>):**` line, once: this repository's
      `context.amend` (ticket 0158)
  cargo xtask tickets resources
      which exclusive resources the paths on standard input (one a line)
      write, as JSON: this repository's `resources`
  cargo xtask tickets sessions
      which ticket each session on standard input works, and whether it is
      done (shuyi-crew/sessions/v1 in, session-items/v1 out): this
      repository's `sessions`, which `shuyi-crew announce` asks
  cargo xtask tickets done
      the tickets in tickets/done/ on origin/main, as last fetched, an id
      a line: this repository's `done`, which `shuyi-crew watch --fetch`
      asks
  cargo xtask tickets conflicts <NNNN>...
      an answer with no pair: plan judges every pair by its footprints
  cargo xtask tickets overlaps <NNNN> <in-flight NNNN>... [--dir <tickets dir>]
      each in-flight ticket whose `**Touches:**` overlap <NNNN>'s, and why;
      exit 1 when one does (the work-ticket skill's step 1)
  cargo xtask tickets wait-landed <NNNN>... [--interval <secs>] [--timeout <secs>]
                                  [--json]
      poll origin/main and the PRs every --interval seconds (default 120,
      at least 30) until each ticket has landed (in tickets/done/ on
      origin/main, or its PR merged) or been dropped (its PRs closed
      unmerged): exit 0; exit 3 when 3 polls in a row failed, 4 when
      --timeout ran out. One line a ticket, or JSON with its PR and merge
      commit (the work-ticket skill's wait, ticket 0076)
  cargo xtask tickets watch-own <NNNN> [--interval <secs>]
      wait until the ticket's own open PR merges or closes, on GitHub's
      event stream (`gh event listen`), polling every --interval seconds
      (default 120, at least 30) where gh has none; prints `landed <sha>`
      or `dropped`, exit 0; `unknown: <why>`, exit 3, when 3 tries in a
      row failed or there is no PR (the work-ticket skill's step 6, 0113)
  cargo xtask tickets pr-ready <branch>
      whether the branch's pull request can be merged into its base as it
      is now: `ready`, `pending` or `not-ready` and why, `settling` on a
      second line when only GitHub's own answer is waited for: this
      repository's `land.pr_ready`, which `shuyi-crew pr` asks (0185)
  cargo xtask tickets landed <NNNN>
      remove this checkout's `tickets/open/<NNNN>-*.md` that git doesn't
      track, once the ticket is done on origin/main; any other is left and
      named: this repository's `land.landed` (0134)
  cargo xtask ticket start <NNNN> [--named]
      in this worktree: `git fetch --prune origin`, then `taken by <what>`
      (exit 3) when a branch t<NNNN>-* is checked out in another worktree,
      on origin, or an open PR is titled [NNNN]; else `resumed <branch>`
      (a local branch, or this worktree's), or `started <branch>`:
      t<NNNN>-<slug> from origin/main with `status: in-progress` committed
      with a claim token, or that commit on this worktree's own t<NNNN>-*
      branch while the ticket is still `todo` on it (a branch a
      conductor's step made, 0129) or on its branch of any name that
      carries the ticket (a given branch, 0149). --named (a ticket the user named) skips the
      origin and PR checks and resumes on origin's branch
  cargo xtask ticket taken <NNNN>
      `taken: origin/<branch>` or `in review: #<n>` (exit 3) when origin
      has a branch t<NNNN>-*, or one with the ticket in progress on it
      (as last fetched), or an open PR is titled
      [NNNN], unless that branch is checked out in a worktree of this
      clone; else `free`. Without `gh`, the PRs go unchecked, with a
      warning (the conduct skill's step 3, ticket 0078)
  cargo xtask ticket claim <NNNN>
      the claiming push, after AGENTS.md rule 9's checks: creates this
      worktree's ticket branch on origin only if origin has none of its
      name, or fast-forwards the one it builds on; `claimed <branch>`, or `taken by <what>` (exit 3)
  cargo xtask ticket done <NNNN> [--date <YYYY-MM-DD>]
      `status: done`, `completed:` (today, UTC), `git mv` into
      tickets/done/, then the ticket lint on this worktree's tickets/
  cargo xtask copies
      fail on two tracked files whose contents (line endings normalised)
      are equal and longer than 64 bytes, naming both: keep one and point
      at it. The files equal on purpose are listed in xtask/src/copies.rs
      with their reasons (ticket 0085)
  cargo xtask crew [--run <args>...]
      build this checkout's own `shuyi-crew` (`cargo build --locked`) and
      print its absolute path, one line; --run runs it with <args> instead
      and exits with its code. `shuyi-crew.ron`'s `crew` names this build,
      so the installed `shuyi-crew` hands each call to it (ticket 0115)
  cargo xtask test-touched [--base <rev>]
      run with nextest the tests this worktree's change touches, before a
      push (ticket 0231): the change since its merge base with <rev>
      (origin/main), uncommitted files too. The unit tests of each package
      it touches, each changed tests/*.rs, and the tests/<name>*.rs of a
      changed src/<name>; everything for Cargo.toml, Cargo.lock, the
      toolchain, .config/ or .cargo/. It says what it chose and why; CI
      runs them all
  cargo xtask nextest-git-config
      nextest's setup script (.config/nextest.toml), never run by hand:
      gives every test a GIT_CONFIG_GLOBAL file of their own that turns
      git's background maintenance off (ticket 0196)
";

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let words: Vec<&str> = args.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["ticket-lint", rest @ ..] => match LintArgs::parse(rest) {
            Some(lint) => ticket_lint(&lint),
            None => usage(&args),
        },
        ["next-id", "reserve", "ticket", id, rest @ ..] => match (ids::parse_id(id), rest) {
            (Some(id), []) => reserve(id, None),
            (Some(id), ["--for", owner]) if ids::is_owner(owner) => reserve(id, Some(owner)),
            _ => usage(&args),
        },
        ["next-id", "ticket", rest @ ..] => match next_flags(rest) {
            Some((count, dry_run)) => next_id(count, dry_run),
            None => usage(&args),
        },
        ["tickets", "sessions"] => sessions(),
        ["tickets", "done"] => hosted(xtask::tickets::done),
        ["tickets", "wait-landed", rest @ ..] => wait_landed(rest, &args),
        ["tickets", "watch-own", rest @ ..] => watch_own(rest, &args),
        ["tickets", "pr-ready", branch] => pr_ready(branch),
        ["tickets", "landed", id] if ids::parse_id(id).is_some() => {
            hosted(|root, runner| xtask::tickets::hosted::landed(root, id, runner))
        }
        ["tickets", rest @ ..] => tickets(rest).unwrap_or_else(|| usage(&args)),
        ["ticket", rest @ ..] => ticket(rest).unwrap_or_else(|| usage(&args)),
        ["crew", rest @ ..] => match xtask::crew::Crew::parse(rest) {
            Some(crew) => crew_command(&crew),
            None => usage(&args),
        },
        ["copies"] => copies(),
        ["changelog", "collect", version] => changelog_collect(version),
        ["test-touched"] => test_touched("origin/main"),
        ["test-touched", "--base", base] if !base.starts_with('-') => test_touched(base),
        ["nextest-git-config"] => match nextest_git_config() {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
        ["answer-schema", dir, files @ ..] if !files.is_empty() => answer_schema(dir, files),
        [] | ["--help" | "-h" | "help"] => {
            print!("{HELP}");
            ExitCode::SUCCESS
        }
        _ => usage(&args),
    }
}

/// `changelog collect <version>` (ticket 0206), on this repository.
fn changelog_collect(version: &str) -> ExitCode {
    match xtask::changelog::collect(&repository_root(), version) {
        Ok(count) => {
            println!(
                "CHANGELOG.md: the section `## {version}` holds {count} tickets' entries, and \
                 their files are gone; write its title and opening words"
            );
            ExitCode::SUCCESS
        }
        Err(errors) => {
            for error in errors {
                eprintln!("error: {error}");
            }
            ExitCode::FAILURE
        }
    }
}

/// `test-touched` (ticket 0231): says what it chose, then runs it.
fn test_touched(base: &str) -> ExitCode {
    use xtask::touched::{changed, choose, packages};
    let root = repository_root();
    let run = || -> Result<ExitCode, String> {
        let choice = choose(&changed(&root, base)?, &packages(&root)?);
        for line in choice.lines() {
            eprintln!("{line}");
        }
        let Some(args) = choice.nextest_args() else {
            return Ok(ExitCode::SUCCESS);
        };
        xtask::crew::run(Path::new(&xtask::crew::cargo()), &args).map(ExitCode::from)
    };
    run().unwrap_or_else(|e| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    })
}

/// The git configuration the tests run with, in place of the user's own.
/// Each commit, fetch and push of a test repository would start a `git
/// maintenance run` of its own (ticket 0196). A file, not
/// `GIT_CONFIG_COUNT`: git clears that one for the other repository of a
/// push, a bare `origin`.
const NEXTEST_GIT_CONFIG: &str = "[maintenance]\n\tauto = false\n[gc]\n\tauto = 0\n";

/// `cargo xtask nextest-git-config`: writes [`NEXTEST_GIT_CONFIG`] beside
/// this program, in the target folder, and names it to nextest's tests.
fn nextest_git_config() -> Result<(), String> {
    use std::io::Write as _;
    let env = std::env::var_os("NEXTEST_ENV")
        .ok_or("no NEXTEST_ENV: `cargo nextest run` runs this, as its setup script")?;
    let at = |path: &Path, e: std::io::Error| format!("{}: {e}", path.display());
    let file = std::env::current_exe()
        .map_err(|e| format!("this program's path can't be read: {e}"))?
        .with_file_name("nextest.gitconfig");
    // Left as it is when it says so already: another run's tests read it.
    if std::fs::read_to_string(&file).ok().as_deref() != Some(NEXTEST_GIT_CONFIG) {
        std::fs::write(&file, NEXTEST_GIT_CONFIG).map_err(|e| at(&file, e))?;
    }
    let env = PathBuf::from(env);
    std::fs::OpenOptions::new()
        .append(true)
        .create(true)
        .open(&env)
        .and_then(|mut f| writeln!(f, "GIT_CONFIG_GLOBAL={}", file.display()))
        .map_err(|e| at(&env, e))
}

/// `cargo xtask crew`: builds this checkout's `shuyi-crew`, then prints
/// its path or runs it.
fn crew_command(crew: &xtask::crew::Crew) -> ExitCode {
    use xtask::crew::{self, Crew};
    let path = match crew::build(&crew::cargo(), &repository_root()) {
        Ok(path) => path,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    match crew {
        Crew::Path => {
            if let Some(line) = crew::path_line(&path) {
                print!("{line}");
                ExitCode::SUCCESS
            } else {
                eprintln!(
                    "error: the path {} can't be printed as one line",
                    path.display()
                );
                ExitCode::FAILURE
            }
        }
        Crew::Run(args) => match crew::run(&path, args) {
            Ok(code) => ExitCode::from(code),
            Err(e) => {
                eprintln!("error: {e}");
                ExitCode::FAILURE
            }
        },
    }
}

/// `cargo xtask ticket start|taken|claim|done ...` in the current directory's
/// worktree; `None` on bad usage.
fn ticket(rest: &[&str]) -> Option<ExitCode> {
    use xtask::ticket::{self, Claim, Start, TAKEN_EXIT};
    let dir = match std::env::current_dir() {
        Ok(dir) => dir,
        Err(e) => {
            eprintln!("error: the current folder can't be read: {e}");
            return Some(ExitCode::FAILURE);
        }
    };
    let failed = |e: String| {
        eprintln!("error: {e}");
        ExitCode::FAILURE
    };
    Some(match rest {
        ["start", id, flags @ ..] => {
            let named = match flags {
                [] => false,
                ["--named"] => true,
                _ => return None,
            };
            // A test names another program; `gh` otherwise.
            let gh = std::env::var("XTASK_GH").unwrap_or_else(|_| "gh".to_owned());
            match ticket::start(&dir, id, named, &gh) {
                Ok((start, warnings)) => {
                    for warning in warnings {
                        eprintln!("warning: {warning}");
                    }
                    println!("{}", start.line());
                    match start {
                        Start::Taken(_) => ExitCode::from(TAKEN_EXIT),
                        _ => ExitCode::SUCCESS,
                    }
                }
                Err(e) => failed(e),
            }
        }
        ["taken", id] => {
            // A test names another program; `gh` otherwise.
            let gh = std::env::var("XTASK_GH").unwrap_or_else(|_| "gh".to_owned());
            match ticket::taken(&dir, id, &gh) {
                Ok((hold, warnings)) => {
                    for warning in warnings {
                        eprintln!("warning: {warning}");
                    }
                    if let Some(hold) = hold {
                        println!("{}", hold.reason());
                        ExitCode::from(TAKEN_EXIT)
                    } else {
                        println!("free");
                        ExitCode::SUCCESS
                    }
                }
                Err(e) => failed(e),
            }
        }
        ["claim", id] => match ticket::claim(&dir, id) {
            Ok(claim) => {
                println!("{}", claim.line());
                match claim {
                    Claim::Taken(_) => ExitCode::from(TAKEN_EXIT),
                    Claim::Claimed(_) => ExitCode::SUCCESS,
                }
            }
            Err(e) => failed(e),
        },
        ["done", id, flags @ ..] => {
            let date = match flags {
                [] => ticket::today(),
                ["--date", date] => (*date).to_owned(),
                _ => return None,
            };
            match ticket::done(&dir, id, &date, &Gh::default()) {
                Ok(done) => {
                    println!("done {}", done.path);
                    for warning in &done.lint.warnings {
                        eprintln!("warning: {warning}");
                    }
                    for error in &done.lint.errors {
                        eprintln!("error: {error}");
                    }
                    if done.lint.passes() {
                        println!("ticket-lint: passes");
                        ExitCode::SUCCESS
                    } else {
                        eprintln!("ticket-lint: {} error(s)", done.lint.errors.len());
                        ExitCode::FAILURE
                    }
                }
                Err(e) => failed(e),
            }
        }
        _ => return None,
    })
}

/// Checks each answer in `files` against the schema it names in `dir`.
fn answer_schema(dir: &str, files: &[&str]) -> ExitCode {
    let mut passed = true;
    for file in files {
        let result = std::fs::read_to_string(file)
            .map_err(|e| vec![format!("can't be read: {e}")])
            .and_then(|text| xtask::answer_schema::check(Path::new(dir), &text));
        match result {
            Ok(schema) => println!("ok    {file}: {schema}"),
            Err(errors) => {
                passed = false;
                for e in errors {
                    println!("fail  {file}: {e}");
                }
            }
        }
    }
    if passed {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// `cargo xtask tickets sessions`: `shuyi-crew announce`'s question on
/// standard input, answered for this repository.
fn sessions() -> ExitCode {
    use xtask::tickets::sessions;
    let mut input = String::new();
    if let Err(e) = std::io::Read::read_to_string(&mut std::io::stdin(), &mut input) {
        eprintln!("error: standard input can't be read: {e}");
        return ExitCode::FAILURE;
    }
    match sessions::run(&repository_root(), &input, &sessions::System) {
        Ok((out, warnings)) => {
            print!("{out}");
            for warning in warnings {
                eprintln!("warning: {warning}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `cargo xtask tickets wait-landed`: waits until the tickets named land
/// or are dropped.
fn wait_landed(rest: &[&str], args: &[String]) -> ExitCode {
    use xtask::tickets::wait::{self, Options, RealClock};
    let options = match Options::parse(rest) {
        Ok(options) => options,
        Err(why) => {
            eprintln!("error: {why}");
            return usage(args);
        }
    };
    let outcome = wait::wait_landed(
        &repository_root(),
        &options,
        &xtask::tickets::sessions::System,
        &RealClock::default(),
        &mut |warning| eprintln!("warning: {warning}"),
    );
    print!("{}", outcome.render(options.json));
    ExitCode::from(outcome.code)
}

/// `cargo xtask tickets watch-own`: waits until the ticket's own pull
/// request merges or closes (ticket 0113).
fn watch_own(rest: &[&str], args: &[String]) -> ExitCode {
    use xtask::tickets::wait::{self, RealClock, WatchOptions};
    let options = match WatchOptions::parse(rest) {
        Ok(options) => options,
        Err(why) => {
            eprintln!("error: {why}");
            return usage(args);
        }
    };
    let watched = wait::watch_own(
        &repository_root(),
        &options,
        &xtask::tickets::sessions::System,
        &RealClock::default(),
        &mut |warning| eprintln!("warning: {warning}"),
    );
    println!("{}", watched.line());
    ExitCode::from(watched.code())
}

/// `cargo xtask tickets pr-ready`: whether the branch's pull request can
/// be merged now (ticket 0185).
fn pr_ready(branch: &str) -> ExitCode {
    use xtask::tickets::{ready, sessions::System};
    match ready::run(&repository_root(), branch, &System) {
        Ok(verdict) => {
            println!("{}", verdict.text());
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `cargo xtask tickets landed` (ticket 0134) and `done` (ticket 0147):
/// what `run` says of this repository, a line each.
fn hosted(
    run: impl FnOnce(&Path, &dyn xtask::tickets::sessions::Runner) -> Result<Vec<String>, String>,
) -> ExitCode {
    match run(&repository_root(), &xtask::tickets::sessions::System) {
        Ok(lines) => {
            for line in lines {
                println!("{line}");
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The tickets another session has taken (ticket 0078), read in the
/// repository `root`, the tickets folder's. It fails open: what can't be
/// read is one warning on standard error, never a stalled plan.
fn held(root: &Path) -> std::collections::BTreeMap<String, xtask::ticket::Hold> {
    let gh = std::env::var("XTASK_GH").unwrap_or_else(|_| "gh".to_owned());
    match xtask::ticket::holds(root, &gh) {
        Ok((held, warnings)) => {
            for warning in warnings {
                eprintln!("warning: {warning}");
            }
            held
        }
        Err(e) => {
            eprintln!("warning: the taken tickets weren't checked: {e}");
            std::collections::BTreeMap::new()
        }
    }
}

/// The tickets of `dir`, in the checkout `root`, as graph v1.
fn graph(dir: &Path, root: &Path) -> Result<xtask::tickets::Answer<serde_json::Value>, String> {
    let on_main = xtask::tickets::done(root, &xtask::tickets::sessions::System);
    xtask::tickets::graph(dir, &Gh::default(), &held(root), &on_main)
}

/// `cargo xtask tickets ...`; `None` on bad usage.
fn tickets(rest: &[&str]) -> Option<ExitCode> {
    use xtask::tickets;
    // `--dir <tickets dir>` anywhere; the rest are the words.
    let mut dir = None;
    let mut words = Vec::new();
    let mut it = rest.iter();
    while let Some(word) = it.next() {
        if *word == "--dir" {
            dir = Some(PathBuf::from(it.next()?));
        } else if word.starts_with("--") {
            return None;
        } else {
            words.push(*word);
        }
    }
    let dir = dir.unwrap_or_else(|| repository_root().join("tickets"));
    let root = dir
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."))
        .to_path_buf();
    let is_id = |w: &str| ids::parse_id(w).is_some();
    let result: Result<(Vec<String>, Vec<String>, bool), String> = match words.as_slice() {
        ["ready"] => tickets::ready(&dir, &Gh::default(), &held(&root)).map(|a| {
            let lines = if a.value.is_empty() {
                vec![tickets::NONE_READY.to_owned()]
            } else {
                a.value
                    .iter()
                    .map(|(id, title)| format!("{id} {title}"))
                    .collect()
            };
            (lines, a.warnings, true)
        }),
        ["graph"] => graph(&dir, &root).map(|a| (vec![a.value.to_string()], a.warnings, true)),
        ["footprint", id] if is_id(id) => tickets::footprint(&dir, &root, id)
            .map(|a| (vec![a.value.to_string()], a.warnings, true)),
        ["item", id] if is_id(id) => {
            tickets::item(&dir, id).map(|a| (vec![a.value.to_string()], a.warnings, true))
        }
        ["amend", id, event] if is_id(id) && event.starts_with('E') => {
            let mut words = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut words)
                .map_err(|e| format!("standard input can't be read: {e}"))
                .and_then(|_| tickets::amend(&dir, id, event, &words))
                .map(|said| (vec![said], Vec::new(), true))
        }
        ["resources"] => {
            let mut input = String::new();
            std::io::Read::read_to_string(&mut std::io::stdin(), &mut input)
                .map_err(|e| format!("standard input can't be read: {e}"))
                .map(|_| {
                    let paths: Vec<String> = input
                        .lines()
                        .map(str::trim)
                        .filter(|l| !l.is_empty())
                        .map(str::to_owned)
                        .collect();
                    (
                        vec![tickets::resources(&paths).to_string()],
                        Vec::new(),
                        true,
                    )
                })
        }
        ["conflicts", ids @ ..] if ids.iter().all(|i| is_id(i)) => {
            Ok((vec![r#"{"pairs":[]}"#.to_owned()], Vec::new(), true))
        }
        ["overlaps", id, others @ ..] if is_id(id) && others.iter().all(|i| is_id(i)) => {
            let others: Vec<String> = others.iter().map(|o| (*o).to_owned()).collect();
            tickets::overlaps(&dir, id, &others).map(|found| {
                let lines = found
                    .iter()
                    .map(|(other, why)| format!("{other}  {why}"))
                    .collect::<Vec<_>>();
                let none = lines.is_empty();
                (lines, Vec::new(), none)
            })
        }
        _ => return None,
    };
    Some(match result {
        Ok((lines, warnings, passed)) => {
            for line in lines {
                println!("{line}");
            }
            for warning in warnings {
                eprintln!("warning: {warning}");
            }
            if passed {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            }
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    })
}

fn usage(args: &[String]) -> ExitCode {
    eprintln!(
        "cargo xtask: unknown arguments `{}`\n\n{HELP}",
        args.join(" ")
    );
    ExitCode::from(2)
}

/// `cargo xtask copies`: each copy no exception covers, on standard error;
/// exit 1 when there is one.
fn copies() -> ExitCode {
    use xtask::copies::{EXCEPTIONS, find};
    match find(&repository_root(), EXCEPTIONS) {
        Ok(copies) if copies.is_empty() => {
            println!("copies: no tracked file is a copy of another");
            ExitCode::SUCCESS
        }
        Ok(copies) => {
            for copy in &copies {
                eprintln!("error: {copy}");
            }
            ExitCode::FAILURE
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// The workspace root: the folder above this crate's.
fn repository_root() -> PathBuf {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    manifest.parent().unwrap_or(manifest).to_path_buf()
}

/// `--count <n>` (1 to 9) and `--dry-run`, in any order.
fn next_flags(rest: &[&str]) -> Option<(u32, bool)> {
    let mut count = 1;
    let mut dry_run = false;
    let mut flags = rest.iter();
    while let Some(flag) = flags.next() {
        match *flag {
            "--dry-run" => dry_run = true,
            "--count" => {
                count = flags.next()?.parse().ok()?;
                if !(1..=shuyi_crew::ids::MAX_COUNT).contains(&count) {
                    return None;
                }
            }
            _ => return None,
        }
    }
    Some((count, dry_run))
}

fn next_id(count: u32, dry_run: bool) -> ExitCode {
    let origin = match ids::origin(&repository_root()) {
        Ok(origin) => origin,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let owner = origin.checkout_owner();
    let out = ids::next(&origin, count, dry_run, owner);
    let code = print(&out);
    // Standard output stays the ids alone; what was skipped, and whose
    // it is, goes to standard error (ticket 0067).
    if out.errors.is_empty() {
        for line in ids::skipped(&origin, &out.lines) {
            eprintln!("{line}");
        }
    }
    code
}

fn reserve(id: u32, owner: Option<&str>) -> ExitCode {
    let origin = match ids::origin(&repository_root()) {
        Ok(origin) => origin,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
    };
    let owner = match owner {
        Some(owner) => Ok(owner.to_owned()),
        None => origin.checkout_owner(),
    };
    match owner {
        Ok(owner) => print(&ids::reserve(&origin, id, &owner)),
        Err(e) => {
            eprintln!("error: {e}; or name the PR's head with `--for <owner>/<repo>:<branch>`");
            ExitCode::FAILURE
        }
    }
}

/// Prints a run's lines on standard output, its warnings and errors on
/// standard error; fails on an error.
fn print(out: &Outcome) -> ExitCode {
    for line in &out.lines {
        println!("{line}");
    }
    for warning in &out.warnings {
        eprintln!("warning: {warning}");
    }
    for error in &out.errors {
        eprintln!("error: {error}");
    }
    if out.errors.is_empty() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

/// `ticket-lint`'s arguments.
struct LintArgs {
    /// The tickets folder, when one is named.
    dir: Option<PathBuf>,
    base: Option<String>,
    title: Option<String>,
    branch: Option<String>,
    head_repo: Option<String>,
}

impl LintArgs {
    fn parse(rest: &[&str]) -> Option<Self> {
        let mut lint = Self {
            dir: None,
            base: None,
            title: None,
            branch: None,
            head_repo: None,
        };
        let mut words = rest.iter();
        while let Some(word) = words.next() {
            let slot = match *word {
                "--base" => &mut lint.base,
                "--pr-title" => &mut lint.title,
                "--pr-branch" => &mut lint.branch,
                "--pr-head-repo" => &mut lint.head_repo,
                dir if !dir.starts_with("--") && lint.dir.is_none() => {
                    lint.dir = Some(PathBuf::from(dir));
                    continue;
                }
                _ => return None,
            };
            let value = words.next().filter(|v| !v.is_empty())?;
            if slot.replace((*value).to_owned()).is_some() {
                return None;
            }
        }
        Some(lint)
    }
}

fn ticket_lint(lint: &LintArgs) -> ExitCode {
    // The guard reads `<parent>/tickets/{open,done}`: with `--base`, a
    // folder of another name would be linted and its new ids never judged.
    if lint.base.is_some()
        && let Some(dir) = &lint.dir
        && dir.file_name().is_none_or(|name| name != "tickets")
    {
        eprintln!(
            "cargo xtask: `--base` judges a repository's `tickets/` folder; {} isn't one",
            dir.display()
        );
        return ExitCode::from(2);
    }
    let tickets = lint
        .dir
        .clone()
        .unwrap_or_else(|| repository_root().join("tickets"));
    let mut report = ticket_lint::lint(&tickets, &Gh::default());
    // The guard reads the repository the tickets folder is in; a folder
    // named without `--base` (a fixture) is linted alone.
    if lint.dir.is_none() || lint.base.is_some() {
        // `tickets` alone has the parent `""`, where no program starts.
        let root = tickets
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."));
        match ids::origin(root) {
            Ok(origin) => {
                let repo = lint.head_repo.clone().map_or_else(|| origin.repo(), Ok);
                let branch = lint.branch.clone().map_or_else(|| origin.branch(), Ok);
                let pr = Pr {
                    base: lint.base.clone(),
                    owner: repo.and_then(|repo| Ok(format!("{repo}:{}", branch?))),
                };
                let guard = ticket_lint::reservations(&origin, &pr);
                report.errors.extend(guard.errors);
                report.warnings.extend(guard.warnings);
                // Ticket 0079: what the PR adds and finishes, against its
                // base (where `HEAD` left `main` in a local run).
                let base = lint.base.clone().map_or_else(|| origin.merge_base(), Ok);
                match base.and_then(|rev| Ok((origin.tree(&rev)?, rev))) {
                    Ok((tree, rev)) => {
                        report.errors.extend(ticket_lint::landing(&tickets, &tree));
                        // What its title and branch say it does (ticket
                        // 0272). A local run without `--base` comes before
                        // the ticket is done, and isn't asked.
                        if lint.base.is_some() {
                            let branch = lint.branch.clone().or_else(|| origin.branch().ok());
                            let named = Named {
                                title: lint.title.as_deref(),
                                branch: branch.as_deref(),
                                wip: false,
                            };
                            let found = ticket_lint::pull_request(root, &tickets, &rev, named);
                            report.errors.extend(found.errors);
                            report.warnings.extend(found.warnings);
                        }
                        // A change to how Studio looks is Nick's to see
                        // (ticket 0132).
                        match xtask::looks::check(root, &rev, &tree) {
                            Ok(found) => report.errors.extend(found),
                            Err(e) => report.errors.push(format!(
                                "whether this branch changes how Studio looks can't be told: {e}"
                            )),
                        }
                    }
                    Err(e) if lint.base.is_some() => report
                        .errors
                        .push(format!("the base's tickets can't be read: {e}")),
                    Err(e) => report.warnings.push(format!(
                        "the base's tickets can't be read, so what this branch adds and \
                         finishes isn't checked: {e}"
                    )),
                }
            }
            Err(e) => report
                .errors
                .push(format!("the id reservations can't be read: {e}")),
        }
        // A released changelog section stays as released (ticket 0071),
        // and each entry is a file of its own (ticket 0206).
        report
            .errors
            .extend(xtask::changelog::check_repository(root));
        // Teammates get only released versions of Studio (ticket 0117).
        report
            .errors
            .extend(xtask::marketplace::check_repository(root));
    }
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
