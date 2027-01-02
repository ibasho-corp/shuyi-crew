//! Running a project's commands: in its root, by the platform's shell
//! (`sh -c` or `cmd /C`), with their placeholders replaced. Only a
//! command's exit code and standard output are read. Its standard error
//! is never parsed: it is kept in the store, one summary line said per
//! command, and a failure's error carries its last lines
//! ([`crate::stderr`], ticket 0026); with `--verbose` it goes to ours as
//! it comes (`docs/shuyi-crew-ron.md`).
//!
//! Each runs under a deadline (ticket 0024): a command that builds
//! ([`builds`]) under `deadlines.checks_secs`, any other under
//! `deadlines.command_secs`. Past it the command, and all it started, is
//! stopped, and the call is "timed out after <n>s: <its name>".
//!
//! A command that builds also runs on its share of the machine (ticket
//! 0229): [`ProjectCommand::new`] reads the [`Share`] by the command's
//! field, and [`ProjectCommand::shell`], the only way to start one, applies
//! it, so no caller can leave it out.

use std::collections::BTreeMap;
use std::io::Write as _;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

use shuyi_crew::cap::with_jobs;
use shuyi_crew::deadline;

use crate::handoff;
use crate::share::Share;
use crate::stderr;

/// One of a project's commands: the field that names it, for errors, and
/// its line once its placeholders are replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectCommand {
    /// The field of `shuyi-crew.ron` it comes from (`commands.footprint`).
    pub field: String,
    /// The command line the shell runs.
    pub line: String,
    /// What it may take of the machine, when it [`builds`].
    share: Option<Share>,
    /// The commit whose `shuyi-crew.ron` judges the item it is a step of.
    judge: Option<String>,
}

/// Names, to a step of a landing, the commit whose `shuyi-crew.ron` judges
/// the item: a `gates` there takes its list from it, never from the item's
/// branch, which could loosen it (tickets 0031 and 0275).
pub const JUDGE: &str = "SHUYI_CREW_JUDGED_BY";

impl ProjectCommand {
    /// `template`, from `field`, with each `(placeholder, value)` replaced,
    /// and `{jobs}` too when it [`builds`]: its share, read now.
    pub fn new(field: &str, template: &str, values: &[(&str, &str)]) -> Self {
        let share = || {
            if field.starts_with(GATE) {
                Share::given_or_here()
            } else {
                Share::here()
            }
        };
        Self::on(builds(field).then(share), field, template, values)
    }

    /// [`new`](Self::new), on `share`.
    fn on(share: Option<Share>, field: &str, template: &str, values: &[(&str, &str)]) -> Self {
        let template = share
            .as_ref()
            .map_or_else(|| template.to_owned(), |s| with_jobs(template, s.jobs));
        let line = values.iter().fold(template, |line, (placeholder, value)| {
            line.replace(placeholder, value)
        });
        Self {
            field: field.to_owned(),
            line,
            share,
            judge: None,
        }
    }

    /// It as a step of a landing onto `commit` ([`JUDGE`]).
    pub fn judged_by(mut self, commit: &str) -> Self {
        self.judge = Some(commit.to_owned());
        self
    }

    /// The shell command running it, on its share when it [`builds`].
    pub fn shell(&self) -> Command {
        let mut shell = self.share.as_ref().map_or_else(
            || shuyi_crew::process::command(SHELL),
            |share| share.command(SHELL),
        );
        // A `shuyi-crew` the line calls hands off as any other call: the
        // installed one may not know this project's settings yet.
        shell.env_remove(handoff::GUARD);
        if let Some(commit) = &self.judge {
            shell.env(JUDGE, commit);
        }
        with_line(shell, &self.line)
    }

    /// How errors name it: its field and its line.
    pub fn name(&self) -> String {
        format!("`{}` (`{}`)", self.field, self.line)
    }

    /// Its deadline, in seconds: the checks' when it [`builds`], else the
    /// commands'.
    pub fn deadline(&self) -> u64 {
        let d = deadline::get();
        if builds(&self.field) {
            d.checks
        } else {
            d.command
        }
    }

    /// Runs it in `root` and returns its standard output, which must be
    /// UTF-8; an exit other than 0 is an error.
    pub fn output(&self, root: &Path) -> Result<String, String> {
        self.output_with(root, None)
    }

    /// [`output`](Self::output), with `input` on its standard input.
    pub fn output_with(&self, root: &Path, input: Option<&str>) -> Result<String, String> {
        self.output_in(root, input, self.deadline())
    }

    /// [`output_with`](Self::output_with), under a deadline of `secs`
    /// seconds in place of its own.
    pub fn output_in(&self, root: &Path, input: Option<&str>, secs: u64) -> Result<String, String> {
        let (err, call) = self.stderr_to(root);
        let started = |e| format!("{} didn't start: {e}", self.name());
        let spawned = self
            .shell()
            .current_dir(root)
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(err)
            .spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(e) => {
                ended(call, false);
                return Err(started(e));
            }
        };
        // Written from a thread, so a command that prints before it reads
        // never waits on us; one that never reads is no error.
        let writer = child.stdin.take().zip(input).map(|(mut stdin, input)| {
            let input = input.to_owned();
            std::thread::spawn(move || {
                let _ = stdin.write_all(input.as_bytes());
            })
        });
        let out = deadline::collect(child, secs, &self.name());
        let about = ended(call, out.as_ref().is_ok_and(|o| o.status.success()));
        let out = out.map_err(|e| format!("{e}{about}"))?;
        // A writer still blocked (the command never read it all) is let go
        // of: the command has ended.
        if let Some(writer) = writer.filter(std::thread::JoinHandle::is_finished) {
            let _ = writer.join();
        }
        if !out.status.success() {
            return Err(format!("{} {}{about}", self.name(), failed(out.status)));
        }
        String::from_utf8(out.stdout)
            .map_err(|e| format!("{} printed output that isn't UTF-8: {e}", self.name()))
    }

    /// Runs it in `root`, its standard output shown as it comes (its
    /// standard error kept, as [`output`](Self::output)'s), and returns
    /// whether it passed (exit 0), or why it failed: the first line its
    /// exit, the lines after it its stderr's last.
    pub fn status(&self, root: &Path) -> Result<Result<(), String>, String> {
        let (err, call) = self.stderr_to(root);
        let spawned = self
            .shell()
            .current_dir(root)
            .stdin(Stdio::null())
            .stderr(err)
            .spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(e) => {
                ended(call, false);
                return Err(format!("{} didn't start: {e}", self.name()));
            }
        };
        let status = deadline::wait(&mut child, self.deadline(), &self.name());
        let about = ended(call, status.as_ref().is_ok_and(ExitStatus::success));
        let status = status.map_err(|e| format!("{e}{about}"))?;
        Ok(if status.success() {
            Ok(())
        } else {
            Err(format!("{}{about}", failed(status)))
        })
    }

    /// Runs it in `dir` with the variables `env`, all it prints shown on our
    /// standard error as it comes.
    ///
    /// # Errors
    ///
    /// It didn't pass: why, naming its line.
    pub fn shown(&self, dir: &Path, env: &BTreeMap<String, String>) -> Result<(), String> {
        let mut child = self
            .shell()
            .current_dir(dir)
            .envs(env)
            .stdin(Stdio::null())
            .stdout(std::io::stderr())
            .spawn()
            .map_err(|e| format!("`{}` didn't start in {}: {e}", self.line, dir.display()))?;
        let name = format!("`{}`", self.line);
        let status = deadline::wait(&mut child, self.deadline(), &name)?;
        if status.success() {
            Ok(())
        } else {
            Err(format!("{name} {}", failed(status)))
        }
    }

    /// Where its standard error goes: into the store ([`stderr::open`]),
    /// or to ours with `--verbose`, or when it can't be kept (said once
    /// a call), so none is lost.
    fn stderr_to(&self, root: &Path) -> (Stdio, Option<stderr::Call>) {
        if stderr::verbose() {
            return (Stdio::inherit(), None);
        }
        match stderr::open(root, &self.field, &self.line) {
            Ok((call, to)) => (to, Some(call)),
            Err(why) => {
                eprintln!(
                    "shuyi-crew: warning: {}'s stderr isn't kept ({why}): shown as it comes",
                    self.name()
                );
                (Stdio::inherit(), None)
            }
        }
    }

    /// Its standard output, run in `root`, read as JSON.
    pub fn json(&self, root: &Path) -> Result<serde_json::Value, String> {
        self.json_with(root, None)
    }

    /// [`json`](Self::json), with `input` on its standard input.
    pub fn json_with(&self, root: &Path, input: Option<&str>) -> Result<serde_json::Value, String> {
        let out = self.output_with(root, input)?;
        serde_json::from_str(&out)
            .map_err(|e| format!("{} printed output that isn't JSON: {e}", self.name()))
    }

    /// Its standard output, run in `root`, read as a list of items; `none`
    /// is the project's `items_none` line. Each note [`items`] gives is
    /// said on stderr, naming the command.
    pub fn items(&self, root: &Path, none: Option<&str>) -> Result<Vec<Item>, String> {
        let out = self.output(root)?;
        let listing = items(&out, none).map_err(|e| format!("{} printed {e}", self.name()))?;
        for note in &listing.notes {
            eprintln!("shuyi-crew: warning: {} printed {note}", self.name());
        }
        Ok(listing.items)
    }
}

/// Ends `call`, if its stderr was kept, which `passed` or not: what a
/// failure's error adds ([`stderr::Call::finish`]).
fn ended(call: Option<stderr::Call>, passed: bool) -> String {
    call.map_or_else(String::new, |call| call.finish(passed))
}

/// How the field of a step of `gates` starts.
const GATE: &str = "gates.list[";

/// Whether the command of `field` builds, and so runs under the checks'
/// deadline: `commands.checks`, the steps of `gates` and `land`'s steps that rewrite or check
/// the tree. Every other command answers a question.
pub fn builds(field: &str) -> bool {
    field == "commands.checks"
        || field.starts_with("commands.checks[")
        || field.starts_with(GATE)
        || matches!(
            field,
            "land.renumber" | "land.regenerate" | "land.bless" | "land.checks"
        )
}

/// The platform's shell.
const SHELL: &str = if cfg!(windows) { "cmd" } else { "sh" };

/// `command`, the shell, running `line`.
#[cfg(windows)]
fn with_line(mut command: Command, line: &str) -> Command {
    use std::os::windows::process::CommandExt as _;
    // `/S` strips only the outer quotes, so the line reaches cmd as it is.
    command
        .args(["/D", "/S", "/C"])
        .raw_arg(format!("\"{line}\""));
    command
}

/// `command`, the shell, running `line`.
#[cfg(not(windows))]
fn with_line(mut command: Command, line: &str) -> Command {
    command.arg("-c").arg(line);
    command
}

/// Why a command whose exit was `status` failed.
fn failed(status: ExitStatus) -> String {
    match status.code() {
        Some(code) => format!("exited with {code}"),
        None => "was stopped by a signal".to_owned(),
    }
}

/// One line of an `items` command's output.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Its id, the line's first word.
    pub id: String,
    /// The rest of the line.
    pub rest: String,
}

/// What an `items` command's output says: its items, and a note for each
/// thing in it that looks wrong but leaves the rest readable.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    /// The items.
    pub items: Vec<Item>,
    /// A line each, to follow "printed": an empty output read as no item,
    /// a line whose id isn't one.
    pub notes: Vec<String>,
}

/// The items of an `items` command's output: one a line, its id first, up
/// to the first blank line after them (what follows is not counted). An
/// output whose only non-blank line is `none` (both trimmed), the project's
/// `items_none`, is no item.
///
/// An empty output (blank lines only) is an error when `none` is given:
/// the project said what "none" looks like, and this isn't it (a command
/// that now writes to stderr, a wrapper that drops its output). Without
/// `none` it is no item, with a note. A line whose id isn't one is left
/// out with a note, and the others are read; when no line is an item, it
/// is an error naming the first (ticket 0018).
pub fn items(out: &str, none: Option<&str>) -> Result<Listing, String> {
    let mut lines = out.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next();
    let Some(first) = first else {
        return match none {
            Some(none) => Err(format!(
                "nothing, while its `items_none` says no item is the line `{}`: \
                 an empty output isn't a none answer",
                none.trim()
            )),
            None => Ok(Listing {
                items: Vec::new(),
                notes: vec![
                    "nothing: an empty output was read as no item (`items_none` \
                     names the line that says none)"
                        .to_owned(),
                ],
            }),
        };
    };
    if none.is_some_and(|none| first == none.trim()) && lines.next().is_none() {
        return Ok(Listing::default());
    }
    let mut listing = Listing::default();
    let mut bad: Option<String> = None;
    let mut counted = false;
    for line in out.lines().map(str::trim) {
        if line.is_empty() {
            if !counted {
                continue;
            }
            break;
        }
        counted = true;
        let (id, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        match check_id(id) {
            Ok(()) => listing.items.push(Item {
                id: id.to_owned(),
                rest: rest.trim().to_owned(),
            }),
            Err(e) => {
                let why = format!("the line `{line}`, whose {e}");
                listing
                    .notes
                    .push(format!("{why}: left out, the other lines read"));
                bad.get_or_insert(why);
            }
        }
    }
    match bad {
        Some(why) if listing.items.is_empty() => Err(format!("no item: {why}")),
        _ => Ok(listing),
    }
}

/// An id is letters, digits, `.`, `_` and `-`, so that it never needs
/// quoting in a shell.
pub fn check_id(id: &str) -> Result<(), String> {
    let good = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-');
    if !id.is_empty() && id.chars().all(good) {
        Ok(())
    } else {
        Err(format!(
            "id `{id}` isn't one: an id is letters, digits, `.`, `_` and `-`"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The items of `out`, which must read.
    fn ids(out: &str, none: Option<&str>) -> Vec<Item> {
        items(out, none).unwrap_or_else(|e| panic!("{e}")).items
    }

    fn item(id: &str, rest: &str) -> Item {
        Item {
            id: id.to_owned(),
            rest: rest.to_owned(),
        }
    }

    #[test]
    fn placeholders_are_replaced_and_the_rest_kept() {
        let c = ProjectCommand::new(
            "commands.conflicts",
            "x {ids} --json {other}",
            &[("{ids}", "1 2")],
        );
        assert_eq!(c.line, "x 1 2 --json {other}");
        assert_eq!(c.name(), "`commands.conflicts` (`x 1 2 --json {other}`)");
    }

    #[test]
    fn only_the_checks_and_lands_steps_build() {
        for field in [
            "commands.checks[0]",
            "commands.checks[12]",
            "land.renumber",
            "land.regenerate",
            "land.bless",
            "land.checks",
            "gates.list[3].run[0]",
        ] {
            assert!(builds(field), "{field}");
            let command = ProjectCommand::new(field, "make -j{jobs}", &[]);
            // These tests may run inside a `gates` too.
            let share = if field.starts_with(GATE) {
                Share::given_or_here()
            } else {
                Share::here()
            };
            let jobs = share.jobs;
            assert!(command.share.is_some(), "{field}");
            assert_eq!(command.line, format!("make -j{jobs}"), "{field}");
        }
        for field in [
            "commands.items",
            "commands.footprint",
            "commands.conflicts",
            "commands.resources",
            "commands.new_id",
            "land.mechanical",
            "land.pr_state",
            "ids.of",
            "context.item",
            "commands.checksum",
            "gates.groups",
        ] {
            assert!(!builds(field), "{field}");
            assert_eq!(ProjectCommand::new(field, "x", &[]).share, None, "{field}");
        }
    }

    #[test]
    fn items_are_the_lines_up_to_the_first_blank_one() {
        let out = "\n3701  MVP  The planner\r\n3702  MVP  Claims\n\nWaiting:\n3703  x\n";
        assert_eq!(
            ids(out, None),
            [
                item("3701", "MVP  The planner"),
                item("3702", "MVP  Claims")
            ]
        );
        assert_eq!(ids("solo", None), [item("solo", "")]);
        assert_eq!(ids("  a\tb  \n", None), [item("a", "b")]);
    }

    const NONE: &str = "No ticket is ready.";

    #[test]
    fn the_none_line_alone_is_no_item() {
        for out in [
            "No ticket is ready.\n",
            "\n  No ticket is ready.  \r\n\n",
            "No ticket is ready.",
        ] {
            assert_eq!(items(out, Some(NONE)), Ok(Listing::default()), "{out:?}");
        }
        // The field's own spaces are trimmed too.
        assert_eq!(
            items(NONE, Some("  No ticket is ready. ")),
            Ok(Listing::default())
        );
    }

    /// An empty output isn't the none line: with `items_none` it is an
    /// error naming the line; without it, no item and a note (ticket
    /// 0018).
    #[test]
    fn an_empty_output_is_an_error_with_items_none_and_a_note_without() {
        for empty in ["", "\n", "  \r\n\n"] {
            let e = items(empty, Some(NONE))
                .err()
                .unwrap_or_else(|| panic!("no error for {empty:?}"));
            assert!(e.contains("`No ticket is ready.`"), "{e}");
            assert!(e.contains("empty output"), "{e}");
            let listing = items(empty, None).unwrap_or_else(|e| panic!("{e}"));
            assert_eq!(listing.items, []);
            assert_eq!(listing.notes.len(), 1, "{listing:?}");
            assert!(listing.notes[0].contains("empty output"), "{listing:?}");
        }
    }

    #[test]
    fn the_none_line_among_items_or_unlike_it_is_read_as_items() {
        assert_eq!(
            ids("3701 x\nNo ticket is ready.\n", Some(NONE)),
            [item("3701", "x"), item("No", "ticket is ready.")]
        );
        // After a blank line, what follows is not counted, the none line too.
        assert_eq!(
            ids("No ticket is ready.\n\n3701 x\n", Some(NONE)),
            [item("No", "ticket is ready.")]
        );
        // Only the exact line: no other text, no guess.
        for other in [
            "No tickets are ready.",
            "no ticket is ready.",
            "No ticket is ready",
        ] {
            assert_eq!(ids(other, Some(NONE)).len(), 1, "{other}");
        }
    }

    #[test]
    fn without_items_none_the_none_line_is_an_item_as_before() {
        assert_eq!(
            ids("No ticket is ready.\n", None),
            [item("No", "ticket is ready.")]
        );
    }

    /// One bad line is left out with a note naming it; when every line
    /// is bad, the output is an error naming the first (ticket 0018).
    #[test]
    fn a_line_whose_id_needs_quoting_is_left_out_and_all_bad_is_refused() {
        let listing = items("ok\nrm;x y\nfine\n", None).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!(listing.items, [item("ok", ""), item("fine", "")]);
        assert_eq!(listing.notes.len(), 1, "{listing:?}");
        assert!(listing.notes[0].contains("`rm;x y`"), "{listing:?}");
        let e = items("a;b\nrm;x y\n", Some(NONE))
            .err()
            .unwrap_or_else(|| panic!("no error"));
        assert!(e.contains("`a;b`") && !e.contains("rm;x"), "{e}");
        for bad in ["", "a b", "a;b", "a$b", "a'b", "a\"b", "a#b", "a/b", "é"] {
            assert!(check_id(bad).is_err(), "{bad}");
        }
        for good in ["0001", "3701", "a.b_c-D"] {
            assert_eq!(check_id(good), Ok(()), "{good}");
        }
    }
}
