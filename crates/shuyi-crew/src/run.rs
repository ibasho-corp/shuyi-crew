//! Running a project's commands: in its root, by the platform's shell
//! (`sh -c` or `cmd /C`), with their placeholders replaced. Only a
//! command's exit code and standard output are read; its standard error
//! goes to ours, shown and never parsed (`docs/shuyi-crew-ron.md`).
//!
//! Each runs under a deadline (ticket 0024): a command that builds
//! ([`builds`]) under `deadlines.checks_secs`, any other under
//! `deadlines.command_secs`. Past it the command, and all it started, is
//! stopped, and the call is "timed out after <n>s: <its name>".

use std::io::Write as _;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};

use shuyi_crew::deadline;

/// One of a project's commands: the field that names it, for errors, and
/// its line once its placeholders are replaced.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectCommand {
    /// The field of `shuyi-crew.ron` it comes from (`commands.footprint`).
    pub field: String,
    /// The command line the shell runs.
    pub line: String,
}

impl ProjectCommand {
    /// `template`, from `field`, with each `(placeholder, value)` replaced.
    pub fn new(field: &str, template: &str, values: &[(&str, &str)]) -> Self {
        let line = values
            .iter()
            .fold(template.to_owned(), |line, (placeholder, value)| {
                line.replace(placeholder, value)
            });
        Self {
            field: field.to_owned(),
            line,
        }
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
        let started = |e| format!("{} didn't start: {e}", self.name());
        let mut child = shell(&self.line)
            .current_dir(root)
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .map_err(started)?;
        // Written from a thread, so a command that prints before it reads
        // never waits on us; one that never reads is no error.
        let writer = child.stdin.take().zip(input).map(|(mut stdin, input)| {
            let input = input.to_owned();
            std::thread::spawn(move || {
                let _ = stdin.write_all(input.as_bytes());
            })
        });
        let out = deadline::collect(child, self.deadline(), &self.name())?;
        // A writer still blocked (the command never read it all) is let go
        // of: the command has ended.
        if let Some(writer) = writer.filter(std::thread::JoinHandle::is_finished) {
            let _ = writer.join();
        }
        if !out.status.success() {
            return Err(format!("{} {}", self.name(), failed(out.status)));
        }
        String::from_utf8(out.stdout)
            .map_err(|e| format!("{} printed output that isn't UTF-8: {e}", self.name()))
    }

    /// Runs it in `root`, its output shown as it comes, and returns
    /// whether it passed (exit 0), or why it failed.
    pub fn status(&self, root: &Path) -> Result<Result<(), String>, String> {
        let mut child = shell(&self.line)
            .current_dir(root)
            .stdin(Stdio::null())
            .spawn()
            .map_err(|e| format!("{} didn't start: {e}", self.name()))?;
        let status = deadline::wait(&mut child, self.deadline(), &self.name())?;
        Ok(if status.success() {
            Ok(())
        } else {
            Err(failed(status))
        })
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
    /// is the project's `items_none` line.
    pub fn items(&self, root: &Path, none: Option<&str>) -> Result<Vec<Item>, String> {
        let out = self.output(root)?;
        items(&out, none).map_err(|e| format!("{} printed {e}", self.name()))
    }
}

/// Whether the command of `field` builds, and so runs under the checks'
/// deadline: `commands.checks` and `land`'s steps that rewrite or check
/// the tree. Every other command answers a question.
pub fn builds(field: &str) -> bool {
    field == "commands.checks"
        || field.starts_with("commands.checks[")
        || matches!(
            field,
            "land.renumber" | "land.regenerate" | "land.bless" | "land.checks"
        )
}

/// The shell command running `line`.
#[cfg(windows)]
pub fn shell(line: &str) -> Command {
    use std::os::windows::process::CommandExt as _;
    let mut command = Command::new("cmd");
    // `/S` strips only the outer quotes, so the line reaches cmd as it is.
    command
        .args(["/D", "/S", "/C"])
        .raw_arg(format!("\"{line}\""));
    command
}

/// The shell command running `line`.
#[cfg(not(windows))]
pub fn shell(line: &str) -> Command {
    let mut command = Command::new("sh");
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

/// The items of an `items` command's output: one a line, its id first, up
/// to the first blank line after them (what follows is not counted). An
/// output whose only non-blank line is `none` (both trimmed), the project's
/// `items_none`, is no item.
pub fn items(out: &str, none: Option<&str>) -> Result<Vec<Item>, String> {
    if let Some(none) = none {
        let mut lines = out.lines().map(str::trim).filter(|l| !l.is_empty());
        if lines.next() == Some(none.trim()) && lines.next().is_none() {
            return Ok(Vec::new());
        }
    }
    let mut items = Vec::new();
    for line in out.lines().map(str::trim) {
        if line.is_empty() {
            if items.is_empty() {
                continue;
            }
            break;
        }
        let (id, rest) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
        check_id(id).map_err(|e| format!("the line `{line}`, whose {e}"))?;
        items.push(Item {
            id: id.to_owned(),
            rest: rest.trim().to_owned(),
        });
    }
    Ok(items)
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
        ] {
            assert!(builds(field), "{field}");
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
        ] {
            assert!(!builds(field), "{field}");
        }
    }

    #[test]
    fn items_are_the_lines_up_to_the_first_blank_one() {
        let out = "\n3701  MVP  The planner\r\n3702  MVP  Claims\n\nWaiting:\n3703  x\n";
        assert_eq!(
            items(out, None).unwrap_or_else(|e| panic!("{e}")),
            [
                item("3701", "MVP  The planner"),
                item("3702", "MVP  Claims")
            ]
        );
        assert_eq!(items("", None).unwrap_or_else(|e| panic!("{e}")), []);
        assert_eq!(
            items("solo", None).unwrap_or_else(|e| panic!("{e}")),
            [item("solo", "")]
        );
        assert_eq!(
            items("  a\tb  \n", None).unwrap_or_else(|e| panic!("{e}")),
            [item("a", "b")]
        );
    }

    const NONE: &str = "No ticket is ready.";

    #[test]
    fn the_none_line_alone_is_no_item() {
        for out in [
            "No ticket is ready.\n",
            "\n  No ticket is ready.  \r\n\n",
            "No ticket is ready.",
        ] {
            assert_eq!(items(out, Some(NONE)), Ok(Vec::new()), "{out:?}");
        }
        // The field's own spaces are trimmed too.
        assert_eq!(items(NONE, Some("  No ticket is ready. ")), Ok(Vec::new()));
        assert_eq!(items("", Some(NONE)), Ok(Vec::new()));
    }

    #[test]
    fn the_none_line_among_items_or_unlike_it_is_read_as_items() {
        assert_eq!(
            items("3701 x\nNo ticket is ready.\n", Some(NONE)),
            Ok(vec![item("3701", "x"), item("No", "ticket is ready.")])
        );
        // After a blank line, what follows is not counted, the none line too.
        assert_eq!(
            items("No ticket is ready.\n\n3701 x\n", Some(NONE)),
            Ok(vec![item("No", "ticket is ready.")])
        );
        // Only the exact line: no other text, no guess.
        for other in [
            "No tickets are ready.",
            "no ticket is ready.",
            "No ticket is ready",
        ] {
            assert_eq!(items(other, Some(NONE)).map(|i| i.len()), Ok(1), "{other}");
        }
    }

    #[test]
    fn without_items_none_the_none_line_is_an_item_as_before() {
        assert_eq!(
            items("No ticket is ready.\n", None),
            Ok(vec![item("No", "ticket is ready.")])
        );
    }

    #[test]
    fn an_item_whose_id_needs_quoting_is_refused() {
        let e = items("ok\nrm;x y\n", None)
            .err()
            .unwrap_or_else(|| panic!("no error"));
        assert!(e.contains("`rm;x y`"), "{e}");
        for bad in ["", "a b", "a;b", "a$b", "a'b", "a\"b", "a#b", "a/b", "é"] {
            assert!(check_id(bad).is_err(), "{bad}");
        }
        for good in ["0001", "3701", "a.b_c-D"] {
            assert_eq!(check_id(good), Ok(()), "{good}");
        }
    }
}
