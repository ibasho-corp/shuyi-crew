//! A project command's standard error, kept rather than pasted into every
//! answer (ticket 0026). It is never parsed (`AGENTS.md` rule 4): only
//! counted, kept and, for a failure, its last lines shown.
//!
//! Each call writes it straight into `stderr/<run>/<field>.log` in the
//! store (`<git common dir>/shuyi-crew/`), `<run>` this process's start
//! (`<seconds since the Unix epoch>-<pid>`), under a `== <line>` header,
//! so a call stopped at its deadline leaves it too, and none is held in
//! memory. A call that wrote nothing leaves nothing. A call that passed is
//! counted; [`print_summary`] then says one line per command: how many
//! lines, in how many calls, and the file. A call that failed carries
//! [`TAIL`] lines of it, colour codes stripped, in its error
//! ([`Call::finish`]). With `--verbose` ([`set_verbose`]) none of this
//! happens: standard error goes to ours as the command writes it.
//!
//! No two calls run at once (the commands are run one after the other),
//! so a call's text is whole between its header and the next.

use std::fs::{self, File, OpenOptions};
use std::io::{Read as _, Seek as _, SeekFrom, Write as _};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use shuyi_crew::git;

use crate::store;

/// How many of a failed command's last stderr lines its error carries.
pub const TAIL: usize = 20;

static VERBOSE: AtomicBool = AtomicBool::new(false);

/// The commands that passed having written to stderr, in the order each
/// first did, not yet said.
static KEPT: Mutex<Vec<Kept>> = Mutex::new(Vec::new());

/// What one command's passing calls wrote to stderr.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Kept {
    field: String,
    calls: u32,
    lines: usize,
    file: PathBuf,
}

/// Shows the commands' standard error as they write it (`--verbose`),
/// instead of keeping it.
pub fn set_verbose(on: bool) {
    VERBOSE.store(on, Ordering::SeqCst);
}

/// Whether `--verbose` is on.
pub fn verbose() -> bool {
    VERBOSE.load(Ordering::SeqCst)
}

/// This process's folder in the store, found once from `root`, the
/// project's root, which is the same for every command; made by [`open`].
fn folder(root: &Path) -> Result<PathBuf, String> {
    static FOLDER: OnceLock<Result<PathBuf, String>> = OnceLock::new();
    FOLDER
        .get_or_init(|| {
            let secs = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(0, |d| d.as_secs());
            Ok(git::common_dir(root)?
                .join(store::DIR)
                .join("stderr")
                .join(format!("{secs}-{}", std::process::id())))
        })
        .clone()
}

/// One call's standard error, going to its command's file.
#[derive(Debug)]
pub struct Call {
    field: String,
    file: PathBuf,
    /// Where its header starts in the file, and where its text does.
    header: u64,
    start: u64,
}

/// Starts keeping the standard error of a call of the command of `field`,
/// its line `line`, run in `root`: the call, and the `Stdio` to give it.
pub fn open(root: &Path, field: &str, line: &str) -> Result<(Call, Stdio), String> {
    let dir = folder(root)?;
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let file = dir.join(format!("{field}.log"));
    let at = |e: std::io::Error| format!("{}: {e}", file.display());
    let mut f = OpenOptions::new()
        .create(true)
        .append(true)
        .open(&file)
        .map_err(at)?;
    let header = f.metadata().map_err(at)?.len();
    let head = format!("== {line}\n");
    f.write_all(head.as_bytes()).map_err(at)?;
    let call = Call {
        field: field.to_owned(),
        start: header + head.len() as u64,
        header,
        file,
    };
    Ok((call, Stdio::from(f)))
}

impl Call {
    /// Ends the call, which `passed` or not: one that wrote nothing is
    /// taken out of the file (and the file, then empty, too); one that
    /// passed is counted for [`print_summary`]. What a failed call's error
    /// adds about its stderr: on lines of their own, after the error's
    /// first (a held line, a check's `fail` line), where it all is, then
    /// its last [`TAIL`] lines, indented, colour codes stripped. Empty for
    /// a call that passed or wrote nothing.
    pub fn finish(self, passed: bool) -> String {
        let bytes = match self.read() {
            Ok(bytes) => bytes,
            Err(e) => {
                let why = format!("its stderr can't be read back: {e}");
                if passed {
                    eprintln!("shuyi-crew: warning: `{}`: {why}", self.field);
                    return String::new();
                }
                return format!("\n{why}");
            }
        };
        if bytes.is_empty() {
            return String::new();
        }
        if !passed {
            return failure(&bytes, &self.file);
        }
        let lines = String::from_utf8_lossy(&bytes).lines().count();
        let mut kept = KEPT.lock().unwrap_or_else(PoisonError::into_inner);
        match kept.iter_mut().find(|k| k.field == self.field) {
            Some(k) => {
                k.calls += 1;
                k.lines += lines;
            }
            None => kept.push(Kept {
                field: self.field,
                calls: 1,
                lines,
                file: self.file,
            }),
        }
        String::new()
    }

    /// What the call wrote; when nothing, its header is taken back out,
    /// and its file and folders, left empty, too. Text that doesn't end a
    /// line is ended, so the next header starts its own.
    fn read(&self) -> std::io::Result<Vec<u8>> {
        let mut f = OpenOptions::new().read(true).write(true).open(&self.file)?;
        let len = f.metadata()?.len();
        if len <= self.start {
            f.set_len(self.header)?;
            drop(f);
            if self.header == 0 {
                fs::remove_file(&self.file)?;
                // Each only once empty: another run's are kept.
                let run = self.file.parent();
                for dir in [run, run.and_then(Path::parent)].into_iter().flatten() {
                    let _ = fs::remove_dir(dir);
                }
            }
            return Ok(Vec::new());
        }
        f.seek(SeekFrom::Start(self.start))?;
        let mut bytes = Vec::new();
        f.read_to_end(&mut bytes)?;
        if !bytes.ends_with(b"\n") {
            ended(f)?;
        }
        Ok(bytes)
    }
}

/// Ends `f`'s last line.
fn ended(mut f: File) -> std::io::Result<()> {
    f.seek(SeekFrom::End(0))?;
    f.write_all(b"\n")
}

/// One line per command whose passing calls wrote to stderr since the
/// last summary, and forgets them: `<field> wrote <n> stderr lines[ in
/// <calls> calls]: <file>`.
pub fn summary() -> Vec<String> {
    let kept = std::mem::take(&mut *KEPT.lock().unwrap_or_else(PoisonError::into_inner));
    kept.iter().map(line).collect()
}

fn line(k: &Kept) -> String {
    let lines = if k.lines == 1 {
        "1 stderr line".to_owned()
    } else {
        format!("{} stderr lines", k.lines)
    };
    let calls = if k.calls == 1 {
        String::new()
    } else {
        format!(" in {} calls", k.calls)
    };
    format!("{} wrote {lines}{calls}: {}", k.field, k.file.display())
}

/// Says [`summary`] on our stderr, a line each.
pub fn print_summary() {
    for line in summary() {
        eprintln!("shuyi-crew: {line}");
    }
}

/// [`Call::finish`]'s text for a failed call whose stderr, `bytes`, all
/// of it in `file`, isn't empty.
fn failure(bytes: &[u8], file: &Path) -> String {
    let text = String::from_utf8_lossy(bytes);
    let all = text.lines().count();
    let tail = tail(&text, TAIL);
    let which = if all > tail.len() {
        format!("its last {} of {all} stderr lines", tail.len())
    } else {
        "its stderr".to_owned()
    };
    let mut out = format!("\n{which} (all of it in {}):", file.display());
    for line in tail {
        out.push_str("\n  ");
        out.push_str(&line);
    }
    out
}

/// The last `n` lines of `text` as a terminal would leave them: colour
/// codes stripped, a line redrawn after a `\r` (a progress bar) only its
/// last drawing, trailing spaces and blank lines at the end dropped.
pub fn tail(text: &str, n: usize) -> Vec<String> {
    let plain = strip_colour(text);
    let mut lines: Vec<String> = plain
        .split('\n')
        .map(|l| {
            let l = l.trim_end_matches('\r');
            l.rsplit('\r').next().unwrap_or(l).trim_end().to_owned()
        })
        .collect();
    while lines.last().is_some_and(String::is_empty) {
        lines.pop();
    }
    let from = lines.len().saturating_sub(n);
    lines.split_off(from)
}

/// `text` without its ANSI escape sequences: CSI (`ESC [` ... a final
/// byte, colours and cursor moves), OSC (`ESC ]` ... `BEL` or `ESC \`,
/// titles and links), and any other `ESC` with its intermediates (` ` to
/// `/`, as in `ESC ( B`) and the character after them.
pub fn strip_colour(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            '\u{1b}' => match chars.next() {
                Some('[') => {
                    for c in chars.by_ref() {
                        if ('@'..='~').contains(&c) {
                            break;
                        }
                    }
                }
                Some(']') => {
                    while let Some(c) = chars.next() {
                        if c == '\u{7}' {
                            break;
                        }
                        if c == '\u{1b}' {
                            chars.next();
                            break;
                        }
                    }
                }
                // Intermediates (` ` to `/`), then one final character.
                Some(' '..='/') => {
                    for c in chars.by_ref() {
                        if !(' '..='/').contains(&c) {
                            break;
                        }
                    }
                }
                _ => {}
            },
            '\u{9b}' => {
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `n` lines, the `i`th `each(i)`, each ended.
    fn lines(n: usize, each: impl Fn(usize) -> String) -> String {
        (1..=n).map(|i| each(i) + "\n").collect::<Vec<_>>().concat()
    }

    #[test]
    fn colour_codes_and_links_are_stripped_and_the_text_kept() {
        assert_eq!(
            strip_colour("\u{1b}[1m\u{1b}[32m   Compiling\u{1b}[0m x v0.1.0"),
            "   Compiling x v0.1.0"
        );
        assert_eq!(strip_colour("a\u{1b}[38;5;196mb\u{1b}[Kc"), "abc");
        assert_eq!(
            strip_colour("\u{1b}]8;;https://x.invalid\u{7}link\u{1b}]8;;\u{1b}\\ done"),
            "link done"
        );
        assert_eq!(strip_colour("\u{1b}(Bplain é"), "plain é");
        assert_eq!(strip_colour("\u{9b}31mred"), "red");
        // An escape cut off at the end loses only itself.
        assert_eq!(strip_colour("end\u{1b}[3"), "end");
        assert_eq!(strip_colour("end\u{1b}"), "end");
        assert_eq!(strip_colour("nothing to strip"), "nothing to strip");
    }

    #[test]
    fn the_tail_is_the_last_lines_as_a_terminal_leaves_them() {
        let text = lines(30, |i| format!("line {i}"));
        let tail = tail(&text, TAIL);
        assert_eq!(tail.len(), 20);
        assert_eq!(tail[0], "line 11");
        assert_eq!(tail[19], "line 30");

        assert_eq!(
            super::tail(
                "\u{1b}[31merror\u{1b}[0m: x  \r\n  Building [==>  ] 1/9\r  Building [=====] 9/9\nlast\n\n\n",
                20
            ),
            ["error: x", "  Building [=====] 9/9", "last"]
        );
        assert_eq!(super::tail("one", 20), ["one"]);
        assert_eq!(super::tail("", 20), Vec::<String>::new());
        assert_eq!(super::tail("\n\n", 20), Vec::<String>::new());
    }

    #[test]
    fn a_failure_says_where_it_all_is_and_its_last_lines() {
        let text = lines(25, |i| format!("\u{1b}[1mw{i}\u{1b}[0m"));
        let e = failure(text.as_bytes(), Path::new("s/f.log"));
        assert!(
            e.starts_with("\nits last 20 of 25 stderr lines (all of it in s/f.log):\n  w6\n"),
            "{e}"
        );
        assert!(e.ends_with("\n  w25"), "{e}");
        assert!(!e.contains('\u{1b}'), "{e}");
        let e = failure(b"only\n", Path::new("f.log"));
        assert_eq!(e, "\nits stderr (all of it in f.log):\n  only");
    }

    #[test]
    fn a_summary_line_counts_lines_and_calls() {
        let mut k = Kept {
            field: "commands.footprint".to_owned(),
            calls: 1,
            lines: 1,
            file: PathBuf::from("f.log"),
        };
        assert_eq!(line(&k), "commands.footprint wrote 1 stderr line: f.log");
        k.calls = 3;
        k.lines = 300;
        assert_eq!(
            line(&k),
            "commands.footprint wrote 300 stderr lines in 3 calls: f.log"
        );
    }
}
